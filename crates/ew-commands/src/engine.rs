// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The commit pipeline (ARCH §5.2), undo and redo (§5.3) and previews (§5.4): the engine behind
//! `ew_api::Session`.
//!
//! ```text
//! resolve   an AnyCommand is validated once against the engine's registry into its typed command
//! run       Command::run against a TxBuilder on the current snapshot (exposure checked first)
//! points    a cable's mark follows the cores a move took to another page; the DrawnPages hook, where the session has
//!           one: the interruption points and the marks the move made take their places on the drawn pages (doc 06a §6.1)
//! normalise the normaliser registry, passes until quiet: at most three productive passes and a
//!           confirming one
//! validate  Model::apply_with: structural invariants, the delete-time rule EW-INV-021, the PreventHook
//! texts     the HoldTexts hook, where the session has one: the places the edit makes the program keep for the texts
//!           of the pages it changed join the transaction (doc 06a §5.5); a page a move left with more faults than it
//!           had is said (§6.1)
//! commit    swap in the candidate Model, Rev + 1, push to History
//! notify    append a Change {rev, touched keys, touched pages} to the change feed
//! ```
//!
//! The engine is the only place that constructs a [`TxBuilder`]. It runs synchronously: a job pool
//! will run previews on forks, with the same [`Preview`] and rebase check.
//!
//! **Prevent rules.** The hook is a `Box<dyn PreventHook>`; the default [`NoPrevent`] accepts everything,
//! because no prevent rule exists yet. `ew-checks` plugs in later: its hook builds the tracked query context
//! of `ew-derive` from the candidate and evaluates the project's prevent rules in its strictness (ADR-0009).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use ew_ids::{Id, IdSource};
use ew_model::{
    AnyKey, AnyRow, ApplyOptions, Asset, Model, Op, PreventHook, PreventViolation, Rev, invert_batch,
};
use ew_schema::{Page, Representation};

use crate::command::{DynCommand, Outcome};
use crate::diff::ModelDiff;
use crate::error::CmdError;
use crate::history::{History, HistoryEntry, HistoryLimits};
use crate::kept::{DrawnPages, HoldTexts};
use crate::meta::{CommandMeta, Cost, Exposure, Origin};
use crate::normalise::{Normaliser, normalise};
use crate::registry::{AnyCommand, CommandRegistry};
use crate::transaction::{Submit, Transaction};
use crate::tx::{MovedCps, ReadSet, TxBuilder};

/// The prevent hook used when none is plugged in: accepts every candidate.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPrevent;

impl PreventHook for NoPrevent {
    fn check(&self, _base: &Model, _candidate: &Model, _touched: &[AnyKey]) -> Result<(), PreventViolation> {
        Ok(())
    }
}

/// The current snapshot handed to readers: O(1) to take (ARCH §5.1 `Session::world`). The memo snapshot
/// will join it.
#[derive(Clone, Debug)]
pub struct World {
    /// The model.
    pub model: Model,
    /// Its revision.
    pub rev: Rev,
}

/// One entry of the change feed (ARCH §5.2 step 5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    /// The revision that made the change.
    pub rev: Rev,
    /// The keys of every row put, in key order.
    pub touched_keys: Vec<AnyKey>,
    /// The pages whose content changed, in ID order: pages put, pages of representations, connections,
    /// junctions, page items, structure boxes and embedded report blocks put (old and new rows), a legend's layout
    /// page, the pages of every representation of a function or device put, and the panel layout pages that show a
    /// mounting surface, a rail or duct on it or a placement on either.
    pub touched_pages: Vec<Id<Page>>,
}

/// What a committed command reports.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Receipt {
    /// The new revision; the current one when the command changed nothing.
    pub rev: Rev,
    /// The command's outcome.
    pub outcome: Outcome,
    /// Every key the transaction inserted (command and normalisers), in insertion order.
    pub created: Vec<AnyKey>,
    /// The number of normaliser passes (1: the command's output was already normal).
    pub passes: usize,
    /// Where what stood at a connection point went.
    pub moved: MovedCps,
}

/// What undo or redo restored.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Restored {
    /// The new revision.
    pub rev: Rev,
    /// The step's label.
    pub label: String,
}

/// The source of engine identities: every [`Engine`] gets a fresh one at construction.
static NEXT_ENGINE: AtomicU64 = AtomicU64::new(1);

/// The snapshot a [`Preview`] was computed on: the engine that computed it, that engine's model
/// generation and the base revision. A preview is committed as prepared only on the same engine and
/// generation (F4); otherwise its command is re-run on the committing engine's current model.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct PreviewBase {
    engine: u64,
    generation: u64,
    rev: Rev,
}

/// A prepared transaction on a fork (ADR-0008 "preview is a fork"): the candidate snapshot, its ops, the
/// read set for the rebase check, the entity and field diff and the affected pages. Nothing is committed
/// until [`Engine::commit`].
///
/// A preview remembers the engine and the model generation it was computed on. [`Engine::commit`] uses
/// its candidate and ops only on that engine; a preview from another engine or session, or from before
/// the model was replaced, is re-run on the current model.
///
/// The prepared ops are not public (F9): they carry whole rows, and the crates above `ew-commands` read
/// records only through tracked queries (ARCH §3 rule 1). [`Preview::diff`] summarises them.
#[derive(Clone, Debug)]
pub struct Preview {
    candidate: Model,
    ops: Vec<Op>,
    read_set: ReadSet,
    diff: ModelDiff,
    affected_pages: Vec<Id<Page>>,
    base: PreviewBase,
    command: AnyCommand,
    meta: CommandMeta,
    submit: Submit,
    outcome: Outcome,
    created: Vec<AnyKey>,
    passes: usize,
    moved: MovedCps,
    assets: Vec<Asset>,
}

impl Preview {
    /// The candidate snapshot.
    pub fn candidate(&self) -> &Model {
        &self.candidate
    }

    /// The prepared ops (a debug build only: they carry whole rows).
    #[cfg(debug_assertions)]
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// The number of prepared ops (one per changed key).
    pub fn op_count(&self) -> usize {
        self.ops.len()
    }

    /// The base reads of the command and the normalisers.
    pub fn read_set(&self) -> &ReadSet {
        &self.read_set
    }

    /// The entity and field changes (summaries: change kind, key, changed member paths).
    pub fn diff(&self) -> &ModelDiff {
        &self.diff
    }

    /// The pages whose content changes.
    pub fn affected_pages(&self) -> &[Id<Page>] {
        &self.affected_pages
    }

    /// The revision of the snapshot the preview ran on.
    pub fn base_rev(&self) -> Rev {
        self.base.rev
    }

    /// The command in its JSON form.
    pub fn command(&self) -> &AnyCommand {
        &self.command
    }

    /// The origin the preview was submitted from (its exposure was judged by it).
    pub fn origin(&self) -> &Origin {
        &self.submit.origin
    }

    /// The command's outcome.
    pub fn outcome(&self) -> &Outcome {
        &self.outcome
    }

    /// The keys the transaction would insert.
    pub fn created(&self) -> &[AnyKey] {
        &self.created
    }
}

/// Options of [`Engine::new`].
pub struct EngineOptions {
    /// The bounds of the undo stack.
    pub history: HistoryLimits,
    /// The origin of submissions that name none (`execute`, `preview`).
    pub origin: Origin,
    /// The source of new IDs; the system clock and OS entropy when `None`.
    pub ids: Option<Box<dyn IdSource + Send>>,
    /// The prevent hook; [`NoPrevent`] when `None`.
    pub prevent: Option<Box<dyn PreventHook>>,
    /// The command registry; the built-in one when `None`.
    pub registry: Option<CommandRegistry>,
}

impl Default for EngineOptions {
    fn default() -> EngineOptions {
        EngineOptions {
            history: HistoryLimits::default(),
            origin: Origin::Gui,
            ids: None,
            prevent: None,
            registry: None,
        }
    }
}

impl std::fmt::Debug for EngineOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineOptions")
            .field("history", &self.history)
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

/// A transaction prepared on the current snapshot.
struct Prepared {
    candidate: Model,
    ops: Vec<Op>,
    read_set: ReadSet,
    outcome: Outcome,
    created: Vec<AnyKey>,
    passes: usize,
    moved: MovedCps,
    /// The assets the transaction brings (already in `candidate`).
    assets: Vec<Asset>,
}

/// The editing engine: the current model, the history, the registry, the ID source, the prevent hook,
/// the normalisers and the change feed.
pub struct Engine {
    /// This engine's identity (from [`NEXT_ENGINE`]).
    id: u64,
    /// Bumped whenever the model is replaced other than by applying a batch ([`Engine::reload`]), so that a preview of
    /// the old model is never committed as prepared.
    generation: u64,
    model: Model,
    history: History,
    registry: CommandRegistry,
    ids: Box<dyn IdSource + Send>,
    prevent: Box<dyn PreventHook>,
    texts: Option<Box<dyn HoldTexts>>,
    drawn: Option<Box<dyn DrawnPages>>,
    normalisers: Vec<Box<dyn Normaliser>>,
    changes: Vec<Change>,
    origin: Origin,
    /// Whether a transaction without ops brought an asset the model did not hold since the last save (a logo
    /// whose file was lost, picked again): the project is unsaved although no step changed it.
    assets_unsaved: bool,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("rev", &self.model.rev())
            .field("history", &self.history.entries().len())
            .field("changes", &self.changes.len())
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// An engine over a loaded model.
    pub fn new(model: Model, options: EngineOptions) -> Engine {
        Engine {
            id: NEXT_ENGINE.fetch_add(1, Ordering::Relaxed),
            generation: 0,
            model,
            history: History::new(options.history),
            registry: options
                .registry
                .unwrap_or_else(|| CommandRegistry::builtin().clone()),
            // mint: an engine given no source of new IDs is a scratch one whose new records no project keeps (a preview,
            // the damaged copies' update, which writes the copies alone, a tool's); a session's engine is given the
            // session's source (`ew_api::Session::ids`).
            ids: options.ids.unwrap_or_else(|| Box::new(ew_ids::SystemSource)),
            prevent: options.prevent.unwrap_or_else(|| Box::new(NoPrevent)),
            texts: None,
            drawn: None,
            normalisers: crate::normalise::registry(),
            changes: Vec::new(),
            origin: options.origin,
            assets_unsaved: false,
        }
    }

    /// The current snapshot.
    pub fn world(&self) -> World {
        World {
            model: self.model.clone(),
            rev: self.model.rev(),
        }
    }

    /// The current model.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The command registry.
    pub fn registry(&self) -> &CommandRegistry {
        &self.registry
    }

    /// The undo stack.
    pub fn history(&self) -> &History {
        &self.history
    }

    /// From here on the engine holds the texts of a page where they stood, as `texts` says (doc 06a §5.5); without a
    /// hook it holds none.
    pub fn hold_texts(&mut self, texts: Box<dyn HoldTexts>) {
        self.texts = Some(texts);
    }

    /// From here on the interruption points of a move to another page take their places on the pages `drawn` reads (doc
    /// 06a §6.1).
    pub fn read_drawn_pages(&mut self, drawn: Box<dyn DrawnPages>) {
        self.drawn = Some(drawn);
    }

    /// Replaces the model by one reopened from disk (a read-only session's reload): the history starts
    /// again, and a preview of the old model is never committed as prepared.
    ///
    /// The model becomes `model` as one new revision of the old one (its changed rows as ops), so that a view keyed by
    /// the revision follows it and keeps its place; where the ops do not apply, `model` replaces it as it is.
    pub fn reload(&mut self, model: Model) {
        self.generation += 1;
        self.history = History::new(self.history.limits());
        let old = &self.model;
        let keys: std::collections::BTreeSet<AnyKey> = old.keys().into_iter().chain(model.keys()).collect();
        let ops: Vec<Op> = keys
            .iter()
            .filter_map(|k| match (old.row(k), model.row(k)) {
                (Some(a), Some(b)) if !a.same(&b) => Some(Op::update(a, b)),
                (None, Some(b)) => Some(Op::insert(b)),
                (Some(a), None) => Some(Op::delete(a)),
                _ => None,
            })
            .collect();
        let mut next = if ops.is_empty() {
            Ok(old.clone())
        } else {
            old.apply_history(&ops, old.rev().next())
        }
        .unwrap_or_else(|_| model.clone());
        for asset in model.assets() {
            next.put_asset(asset.clone());
        }
        self.model = next;
        self.changes.clear();
        self.assets_unsaved = false;
    }

    /// Names the newest undo step `label` ([`History::label_last`]); `false` when the newest entry is no applied step.
    pub fn label_last_step(&mut self, label: &str) -> bool {
        self.history.label_last(label)
    }

    /// Folds the newest undo step into the one below it ([`History::fold_last`]): the save's edited date, which an undo
    /// takes back with the edit it follows. `false` when there is no step below it.
    pub fn fold_last_step(&mut self) -> bool {
        self.history.fold_last()
    }

    /// Stamps `master.edited` on the project row to `today` for a save without pushing a history step or dropping the
    /// redo branch ([`History::stamp_edited`]). Returns `true` when the date changed.
    pub fn stamp_edited(&mut self, today: ew_schema::Date) -> bool {
        let current = self.model.project();
        if current.master.edited == Some(today) {
            return false;
        }
        let mut updated = (**current).clone();
        updated.master.edited = Some(today);
        let op = Op::update(
            AnyRow::Project(std::sync::Arc::clone(current)),
            AnyRow::Project(std::sync::Arc::new(updated)),
        );
        let rev = self.model.rev().next();
        let Ok(next) = self.model.apply_history(std::slice::from_ref(&op), rev) else {
            return false;
        };
        let key = op.key();
        self.model = next;
        self.changes.push(Change {
            rev,
            touched_keys: vec![key],
            touched_pages: Vec::new(),
        });
        self.history.stamp_edited(today, &op);
        true
    }

    /// [`Engine::fold_last_step`], the step named as the newest one is ([`History::fold_last_named_newest`]).
    pub fn fold_last_step_named_newest(&mut self) -> bool {
        self.history.fold_last_named_newest()
    }

    /// Marks the current state as saved (the dirty flag, ARCH §5.3).
    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
        self.assets_unsaved = false;
    }

    /// Whether the model differs from the last saved state: a step since the save, or an asset that arrived in a
    /// transaction without ops.
    pub fn is_dirty(&self) -> bool {
        self.history.is_dirty() || self.assets_unsaved
    }

    /// Takes the change feed's entries since the last call.
    pub fn drain_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// A submission from the engine's default origin.
    fn default_submit(&self) -> Submit {
        Submit::from(self.origin.clone())
    }

    /// Resolves an untyped command against this engine's registry.
    pub fn resolve(&self, cmd: &AnyCommand) -> Result<Box<dyn DynCommand>, CmdError> {
        self.registry.resolve(cmd)
    }

    /// The door of every submission: the typed command and its JSON form, which the preview and the history keep. An
    /// [`AnyCommand`] is validated once against **this** engine's registry and deserialised (F6, F17); a typed
    /// command is used as it is, and its JSON form is held to the same size limits with the same refusal. A command
    /// with no JSON form (a coordinate beyond ±(2⁵³ − 1)) is not refused here: the caller runs it first, so that the
    /// command refuses the value in words, and the missing form is the error only when the command does not.
    fn admit<'c>(
        &self,
        cmd: &'c dyn DynCommand,
    ) -> Result<(Typed<'c>, Result<AnyCommand, CmdError>), CmdError> {
        match cmd.as_any_command() {
            Some(any) => {
                let typed = self.registry.resolve(any)?;
                let command = AnyCommand::of(typed.as_ref());
                Ok((Typed::Owned(typed), command))
            }
            None => {
                let command = AnyCommand::of(cmd);
                if let Ok(json) = &command {
                    crate::limits::refuse_over_limits(cmd.name(), &json.params)?;
                }
                Ok((Typed::Borrowed(cmd), command))
            }
        }
    }

    fn base(&self) -> PreviewBase {
        PreviewBase {
            engine: self.id,
            generation: self.generation,
            rev: self.model.rev(),
        }
    }

    /// Runs, normalises and validates a command on the current snapshot.
    fn prepare(&mut self, cmd: &dyn DynCommand, submit: &Submit) -> Result<Prepared, CmdError> {
        let meta = cmd.meta();
        if !meta.exposure.allows(&submit.origin) {
            return Err(CmdError::Exposure {
                command: meta.name.into(),
                exposure: meta.exposure,
                origin: submit.origin.clone(),
            });
        }
        let base = &self.model;
        let mut tx = TxBuilder::new(base, &mut *self.ids);
        tx.set_source(meta.name);
        let mut outcome = cmd.run(&mut tx)?;
        let (marks, moved_wires) = crate::commands::cable_mark::follow_moves(&mut tx)?;
        let drawn = (self.drawn.as_ref()).filter(|_| !tx.moved_pages().is_empty());
        if let Some(drawn) = drawn {
            tx.read_everything();
            crate::commands::move_keep::settle(&mut tx, &**drawn, marks)?;
        }
        // An `Internal` command (an external change) takes a state another build saved as it is: no
        // normaliser rewrites it and no prevent rule judges it; the structural invariants hold.
        let internal = meta.exposure == Exposure::Internal;
        let passes = if internal {
            1
        } else {
            normalise(&mut tx, &self.normalisers)?
        };
        if !internal {
            cmd.after_normalise(&mut tx)?;
        }
        let wired_seats = if internal {
            Vec::new()
        } else {
            crate::commands::assembly::wired_seats(&tx)
        };
        // the normalisers' notices follow the command's own
        for notice in tx.take_notices()? {
            if !outcome.notices.contains(&notice) {
                outcome.notices.push(notice);
            }
        }
        let (anew, moved_pages) = (tx.texts_anew().clone(), tx.moved_pages().clone());
        let moved = tx.moved_cps().clone();
        let (mut ops, read_set, created, assets) = tx.finish();
        if !wired_seats.is_empty() {
            let mut before = TxBuilder::new(base, &mut *self.ids);
            before.set_source(meta.name);
            crate::commands::assembly::refuse_wired_seats(&before, &wired_seats)?;
        }
        let mut candidate = if ops.is_empty() {
            base.clone()
        } else {
            base.apply_with(
                &ops,
                base.rev().next(),
                &ApplyOptions {
                    prevent: (!internal && cmd.prevent()).then_some(&*self.prevent),
                    reproduces: meta.reproduces,
                },
            )
            .map_err(|e| crate::error::worded(e, &TxBuilder::new(base, &mut *self.ids)))?
        };
        // The pages' texts stay where they stood: what that keeps is part of the edit. An external change is taken as
        // it is.
        let texts = (self.texts.as_ref()).filter(|_| !internal && !ops.is_empty());
        if let Some(texts) = texts {
            let held = texts.hold(base, &candidate, &ops, &anew);
            if crate::kept::store(&candidate, &mut ops, held.kept) {
                // (Judged above; a kept place breaks no rule.)
                candidate = base.apply_unchecked(&ops, base.rev().next()).map_err(|e| {
                    CmdError::internal(format!("the kept text places cannot be written ({e})"))
                })?;
            }
            outcome.notices.extend(held.notices);
        }
        let mut faults: BTreeMap<Id<Page>, usize> = BTreeMap::new();
        if let Some(drawn) = drawn {
            for w in drawn.worse(base, &candidate, &ops, &moved_pages) {
                if w.faults > 0 {
                    faults.insert(w.page, w.faults);
                }
            }
        }
        let unmarked = if moved_wires.is_empty() {
            BTreeMap::new()
        } else {
            crate::commands::cable_mark::unmarked(base, &candidate, &moved_wires)
        };
        if !faults.is_empty() || !unmarked.is_empty() {
            let view = TxBuilder::new(&candidate, &mut *self.ids);
            let q = ew_derive::Q::new(&candidate);
            let ordered: Vec<Id<Page>> = q
                .get::<ew_derive::PageOrder>(())
                .entries
                .iter()
                .filter_map(|e| match e.page {
                    ew_derive::PageRef::Drawn(page)
                        if faults.contains_key(&page) || unmarked.contains_key(&page) =>
                    {
                        Some(page)
                    }
                    _ => None,
                })
                .collect();
            for page in ordered {
                let f = faults.get(&page).copied().unwrap_or(0);
                let u = unmarked.get(&page).copied().unwrap_or(0);
                outcome
                    .notices
                    .extend(crate::commands::move_keep::said(&view, page, f, u));
            }
        }
        for asset in &assets {
            candidate.put_asset(asset.clone());
        }
        Ok(Prepared {
            candidate,
            ops,
            read_set,
            outcome,
            created,
            passes,
            moved,
            assets,
        })
    }

    /// Swaps in a prepared candidate, records the transaction and notifies.
    fn finalize(
        &mut self,
        prepared: Prepared,
        command: AnyCommand,
        meta: CommandMeta,
        submit: Submit,
    ) -> Receipt {
        let Prepared {
            candidate,
            ops,
            outcome,
            created,
            passes,
            moved,
            assets,
            ..
        } = prepared;
        let changed = !ops.is_empty();
        if !changed {
            // Assets of a transaction without ops (a reference that was there already, its bytes lost): the store
            // keeps them, and a new one leaves the project unsaved.
            for asset in assets {
                if self.model.asset(asset.sha256()).is_none() {
                    self.assets_unsaved = true;
                }
                self.model.put_asset(asset);
            }
        }
        let rev = if changed {
            candidate.rev()
        } else {
            self.model.rev()
        };
        if changed {
            let change = Change {
                rev,
                touched_keys: ops.iter().map(Op::key).collect(),
                touched_pages: affected_pages(&self.model, &candidate, &ops),
            };
            // In every debug build (every test build) the whole project's structural check follows each changing
            // command, so a command that leaves a record its next reader trips over fails where it is made. It judges
            // the command: a project that failed the check before it (damaged copies embedded again one by one) is
            // not the command's doing. A shipped program, a release build, never builds it.
            #[cfg(debug_assertions)]
            if let Err(e) = candidate.integrity_check()
                && self.model.integrity_check().is_ok()
            {
                panic!(
                    "`{}` left the project failing its structural check: {e}",
                    meta.name
                );
            }
            self.model = candidate;
            self.changes.push(change);
        }
        if changed || !meta.undoable {
            self.history.push(
                Transaction {
                    ops,
                    command,
                    origin: submit.origin,
                    undoable: meta.undoable,
                    exposure: meta.exposure,
                    label: meta.name.into(),
                },
                rev,
            );
        }
        Receipt {
            rev,
            outcome,
            created,
            passes,
            moved,
        }
    }

    /// Runs an interactive command through the whole pipeline (ARCH §5.2) from the default origin.
    pub fn execute(&mut self, cmd: &dyn DynCommand) -> Result<Receipt, CmdError> {
        let submit = self.default_submit();
        self.execute_with(cmd, submit)
    }

    /// Runs an interactive command through the whole pipeline with an explicit submission. A
    /// `Cost::Bulk` command is refused with [`CmdError::NeedsPreview`]: bulk commands always preview
    /// (ADR-0008).
    pub fn execute_with(&mut self, cmd: &dyn DynCommand, submit: Submit) -> Result<Receipt, CmdError> {
        let (typed, command) = self.admit(cmd)?;
        let cmd = typed.get();
        if cmd.cost(&self.model) == Cost::Bulk {
            return Err(CmdError::NeedsPreview {
                command: cmd.name().into(),
            });
        }
        let prepared = self.prepare(cmd, &submit)?;
        Ok(self.finalize(prepared, command?, cmd.meta(), submit))
    }

    /// Prepares a command on a fork of the current snapshot from the default origin (synchronously in v0).
    pub fn preview(&mut self, cmd: &dyn DynCommand) -> Result<Preview, CmdError> {
        let submit = self.default_submit();
        self.preview_with(cmd, submit)
    }

    /// Prepares a command on a fork of the current snapshot with an explicit submission.
    pub fn preview_with(&mut self, cmd: &dyn DynCommand, submit: Submit) -> Result<Preview, CmdError> {
        let (typed, command) = self.admit(cmd)?;
        let cmd = typed.get();
        let base = self.base();
        let prepared = self.prepare(cmd, &submit)?;
        let diff = ModelDiff::of_ops(&prepared.ops)?;
        let affected = affected_pages(&self.model, &prepared.candidate, &prepared.ops);
        Ok(Preview {
            candidate: prepared.candidate,
            ops: prepared.ops,
            read_set: prepared.read_set,
            diff,
            affected_pages: affected,
            base,
            command: command?,
            meta: cmd.meta(),
            submit,
            outcome: prepared.outcome,
            created: prepared.created,
            passes: prepared.passes,
            moved: prepared.moved,
            assets: prepared.assets,
        })
    }

    /// Commits a preview after the rebase check (ADR-0008): on an unchanged snapshot the candidate is
    /// swapped in; if the snapshot moved on but none of the preview's reads changed, the prepared ops are
    /// applied to the current snapshot (not in an engine that holds texts, [`Engine::hold_texts`]);
    /// otherwise (or if that apply fails) the command is re-run deterministically on the current snapshot.
    ///
    /// The first two paths require the preview to come from this engine and model generation (F4). A
    /// preview from another engine or session, or from before the model was replaced, always takes the
    /// re-run path: its command is validated against this engine's registry and run on the current model,
    /// so a foreign candidate never replaces the model.
    ///
    /// The commit is submitted as the preview was for a preview of this engine and generation; a foreign
    /// preview is committed from this engine's default origin (its own origin means nothing
    /// here), so exposure is judged by the committing side. [`Engine::commit_with`] names the submission.
    pub fn commit(&mut self, preview: Preview) -> Result<Receipt, CmdError> {
        let ours = preview.base.engine == self.id && preview.base.generation == self.generation;
        let submit = if ours {
            preview.submit.clone()
        } else {
            self.default_submit()
        };
        self.commit_with(preview, submit)
    }

    /// [`Engine::commit`] with an explicit submission of the committing side: the exposure of the command
    /// is judged by `submit.origin` (also on the paths that apply a prepared candidate, where the
    /// preview's own origin is not trusted), and `submit` is what the history step records.
    pub fn commit_with(&mut self, preview: Preview, submit: Submit) -> Result<Receipt, CmdError> {
        let Preview {
            candidate,
            ops,
            read_set,
            base,
            command,
            meta,
            outcome,
            created,
            passes,
            moved,
            assets,
            ..
        } = preview;
        let base_rev = base.rev;
        let ours = base.engine == self.id && base.generation == self.generation;
        if ours && !meta.exposure.allows(&submit.origin) {
            return Err(CmdError::Exposure {
                command: meta.name.into(),
                exposure: meta.exposure,
                origin: submit.origin,
            });
        }
        if ours && base_rev == self.model.rev() {
            let prepared = Prepared {
                candidate,
                ops,
                read_set,
                outcome,
                created,
                passes,
                moved,
                assets,
            };
            return Ok(self.finalize(prepared, command, meta, submit));
        }
        // (What keeps the texts where they stood was judged on the pages as they were: it is judged again.)
        if ours && self.texts.is_none() && read_set.unchanged_since(&self.model, base_rev) {
            let applied = if ops.is_empty() {
                Ok(self.model.clone())
            } else {
                self.model.apply_with(
                    &ops,
                    self.model.rev().next(),
                    &ApplyOptions {
                        prevent: Some(&*self.prevent),
                        reproduces: meta.reproduces,
                    },
                )
            };
            if let Ok(mut candidate) = applied {
                for asset in &assets {
                    candidate.put_asset(asset.clone());
                }
                let prepared = Prepared {
                    candidate,
                    ops,
                    read_set,
                    outcome,
                    created,
                    passes,
                    moved,
                    assets,
                };
                return Ok(self.finalize(prepared, command, meta, submit));
            }
        }
        // Re-run. Our own preview's command came from a typed command of this registry: deserialise it
        // without validating it again. A foreign one is validated like any untyped submission.
        let cmd = if ours {
            self.registry.parse_trusted(&command)?
        } else {
            self.registry.resolve(&command)?
        };
        let meta = if ours { meta } else { cmd.meta() };
        let prepared = self.prepare(cmd.as_ref(), &submit)?;
        Ok(self.finalize(prepared, command, meta, submit))
    }

    /// Reverts the step below the cursor by applying its inverse ops as a new revision (ARCH §5.3), on the
    /// history path (`Model::apply_history`): structural invariants are checked; prevent rules are not (the
    /// restored state passed them), nor is the model's delete-time rule EW-INV-021, so the undo of
    /// `library.embed` restores the state before it even where records name the copies through a `LibRef`.
    ///
    /// `origin` is who asks for the undo: a step that holds a `HumanOnly` command is undone only from the GUI and a
    /// confirmed CLI subcommand (ADR-0008 amendment 3's note).
    ///
    /// # Errors
    ///
    /// [`CmdError::History`] when there is nothing to undo, a checkpoint blocks it or the model changed under the
    /// step; [`CmdError::Exposure`] (the step's label, its recorded class and `origin`) when `origin` may not undo
    /// the step. A refused undo leaves the session unchanged.
    pub fn undo(&mut self, origin: &Origin) -> Result<Restored, CmdError> {
        let index = self.history.undo_index()?;
        let entry = self.history.entry(index).expect("undo index is in range");
        check_history_exposure(entry, origin)?;
        let tx = entry.tx().clone();
        let inverse = invert_batch(&tx.ops);
        let rev = self.apply_history_ops(&inverse, &tx.label)?;
        self.history.undone(index);
        Ok(Restored { rev, label: tx.label })
    }

    /// Re-applies the step above the cursor as a new revision, on the history path like [`Engine::undo`], with
    /// the same origin rule.
    ///
    /// # Errors
    ///
    /// [`CmdError::History`] when there is nothing to redo or the model changed under the step;
    /// [`CmdError::Exposure`] when `origin` may not redo the step.
    pub fn redo(&mut self, origin: &Origin) -> Result<Restored, CmdError> {
        let index = self.history.redo_index()?;
        let entry = self.history.entry(index).expect("redo index is in range");
        check_history_exposure(entry, origin)?;
        let tx = entry.tx().clone();
        let rev = self.apply_history_ops(&tx.ops, &tx.label)?;
        self.history.redone(index);
        Ok(Restored { rev, label: tx.label })
    }

    fn apply_history_ops(&mut self, ops: &[Op], label: &str) -> Result<Rev, CmdError> {
        let rev = self.model.rev().next();
        let next = self
            .model
            .apply_history(ops, rev)
            .map_err(|e| CmdError::History {
                reason: format!("the model changed under the step `{label}`: {e}"),
                block: crate::error::HistoryBlock::Changed {
                    label: label.to_owned(),
                },
            })?;
        let change = Change {
            rev,
            touched_keys: ops
                .iter()
                .map(Op::key)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            touched_pages: affected_pages(&self.model, &next, ops),
        };
        self.model = next;
        self.changes.push(change);
        Ok(rev)
    }
}

/// Refuses an undo or redo of a step whose recorded exposure class `origin` may not take back or re-apply.
fn check_history_exposure(entry: &HistoryEntry, origin: &Origin) -> Result<(), CmdError> {
    let exposure = entry.exposure();
    if exposure.allows_history(origin) {
        Ok(())
    } else {
        Err(CmdError::Exposure {
            command: entry.label().to_owned(),
            exposure,
            origin: origin.clone(),
        })
    }
}

/// A submitted command or the typed command an [`AnyCommand`] resolved to.
enum Typed<'c> {
    Borrowed(&'c dyn DynCommand),
    Owned(Box<dyn DynCommand>),
}

impl Typed<'_> {
    fn get(&self) -> &dyn DynCommand {
        match self {
            Typed::Borrowed(c) => *c,
            Typed::Owned(c) => c.as_ref(),
        }
    }
}

/// The pages whose content a batch changes, in ID order (see [`Change::touched_pages`]).
pub fn affected_pages(before: &Model, after: &Model, ops: &[Op]) -> Vec<Id<Page>> {
    let mut pages: BTreeSet<Id<Page>> = BTreeSet::new();
    let reps_pages = |m: &Model, f: Id<ew_schema::Function>, out: &mut BTreeSet<Id<Page>>| {
        for r in m.indexes().reps_by_function().get(&f) {
            if let Some(rep) = m.table::<Representation>().get(r) {
                out.insert(rep.page);
            }
        }
    };
    let endpoint_pages = |e: &ew_schema::Endpoint, out: &mut BTreeSet<Id<Page>>| match e {
        ew_schema::Endpoint::Cp(f, _) => {
            reps_pages(before, *f, out);
            reps_pages(after, *f, out);
        }
        ew_schema::Endpoint::Junction(j) => {
            for m in [before, after] {
                if let Some(j) = m.table::<ew_schema::Junction>().get(j) {
                    out.insert(j.page);
                }
            }
        }
        _ => {}
    };
    let connection_page = |id: &Id<ew_schema::Connection>, out: &mut BTreeSet<Id<Page>>| {
        for m in [before, after] {
            if let Some(c) = m.table::<ew_schema::Connection>().get(id) {
                out.extend(c.page);
            }
        }
    };
    let device_pages = |d: Id<ew_schema::Device>, out: &mut BTreeSet<Id<Page>>| {
        for m in [before, after] {
            for f in m.indexes().functions_by_device().get(&d) {
                reps_pages(m, *f, out);
            }
        }
    };
    // A mounting surface's pages: the panel layout pages whose surface view shows it.
    let surface_pages = |s: Id<ew_schema::MountingSurface>, out: &mut BTreeSet<Id<Page>>| {
        for m in [before, after] {
            for (_, item) in m.table::<ew_schema::PageItem>().iter() {
                if matches!(&item.kind, ew_schema::PageItemKind::SurfaceView(v) if v.surface == s) {
                    out.insert(item.page);
                }
            }
        }
    };
    let carrier_pages = |c: Id<ew_schema::Carrier>, out: &mut BTreeSet<Id<Page>>| {
        for m in [before, after] {
            if let Some(c) = m.table::<ew_schema::Carrier>().get(&c) {
                surface_pages(c.surface, out);
            }
        }
    };
    for op in ops {
        for row in [op.before(), op.after()].into_iter().flatten() {
            match row {
                AnyRow::PotentialDef(d) => endpoint_pages(&d.at, &mut pages),
                AnyRow::MediumDef(d) => endpoint_pages(&d.at, &mut pages),
                AnyRow::Bond(b) => {
                    endpoint_pages(&b.a, &mut pages);
                    endpoint_pages(&b.b, &mut pages);
                    if let Some(via) = &b.via {
                        connection_page(via, &mut pages);
                    }
                }
                AnyRow::Conductor(c) => {
                    device_pages(c.cable, &mut pages);
                    // The connection the conductor is assigned to: a core connection naming it.
                    for m in [before, after] {
                        for (id, conn) in m.table::<ew_schema::Connection>().iter() {
                            if conn.kind == ew_schema::ConnectionKind::Core(c.id) {
                                connection_page(id, &mut pages);
                            }
                        }
                    }
                }
                AnyRow::Page(p) => {
                    pages.insert(p.id);
                }
                AnyRow::Representation(r) => {
                    pages.insert(r.page);
                }
                AnyRow::Connection(c) => pages.extend(c.page),
                AnyRow::Junction(j) => {
                    pages.insert(j.page);
                }
                AnyRow::ReportBlock(b) => {
                    pages.extend(b.embedded.as_ref().map(|e| e.page));
                    // A legend list stands beside its layout page's plate.
                    pages.extend(b.layout_page);
                }
                AnyRow::PageItem(i) => {
                    pages.insert(i.page);
                }
                AnyRow::StructureBox(b) => {
                    pages.insert(b.page);
                }
                // What a panel layout page draws: its plate, the rails and ducts on it and what is placed there.
                AnyRow::MountingSurface(s) => surface_pages(s.id, &mut pages),
                AnyRow::Carrier(c) => surface_pages(c.surface, &mut pages),
                AnyRow::Placement(p) => match &p.carrier {
                    ew_schema::CarrierRef::Carrier(c) => carrier_pages(*c, &mut pages),
                    ew_schema::CarrierRef::Surface(s) => surface_pages(*s, &mut pages),
                    ew_schema::CarrierRef::Unknown(_) => {}
                },
                AnyRow::Function(f) => {
                    reps_pages(before, f.id, &mut pages);
                    reps_pages(after, f.id, &mut pages);
                }
                AnyRow::Device(d) => device_pages(d.id, &mut pages),
                _ => {}
            }
        }
    }
    pages.into_iter().collect()
}
