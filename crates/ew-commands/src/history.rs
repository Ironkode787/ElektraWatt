// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The project-wide undo stack (ADR-0008, ARCH §5.3).
//!
//! - One stack for the whole project, bounded at 500 steps or 256 MB of the rows the history alone keeps
//!   alive, counted as their compact JSON (see "Memory accounting"); the oldest entries are dropped first, but the
//!   newest entry is always kept.
//! - Undo applies the inverse ops of a step as a **new** revision; redo applies the step's ops again, also
//!   as a new revision (the session does both; this type only keeps the entries and the cursor).
//! - Non-undoable transactions are **marker lines**. A marker without ops (an export) is transparent:
//!   undo and redo pass over it. A marker with ops (an empty-project import checkpoint) is a barrier: undo
//!   stops at it.
//! - A saved marker drives [`History::is_dirty`]. Every entry that changed the model carries a unique state
//!   number; the model is clean when the state below the cursor is the saved one.
//!
//! # Memory accounting
//!
//! The bound counts what the history **alone** keeps alive, each row by the length of its compact JSON (its record
//! bytes) and each op by its own fixed size: a measure of the rows' size, not of the memory they take. Each entry
//! keeps two figures:
//!
//! - `before_bytes`: the `before` rows of its ops plus the ops themselves. The live model no longer valids
//!   these rows once the step is applied, so they always count (also while the step is undone: a
//!   simplification, the model shares them then, but the figure stays stable while the cursor moves).
//! - `after_bytes`: the `after` rows. While the step is applied they are the live model's rows (the same
//!   `Arc`s) and do not count; once the step is undone (in the redo branch) the model has dropped them and
//!   they count.
//!
//! [`History::bytes`] is the sum of `before_bytes` over all entries plus the sum of `after_bytes` over the
//! entries at and above the cursor. It is kept incrementally: a push adds `before_bytes`, [`History::undone`]
//! adds the `after_bytes` of the steps that cross into the redo branch, [`History::redone`] subtracts them,
//! and dropping an entry subtracts what it counts. A single step larger than the budget is still kept, alone
//! (the newest entry is never trimmed); this is how a huge import or replace stays undoable.

use std::sync::Arc;

use ew_model::{Op, Rev};

use crate::diff::ModelDiff;
use crate::error::CmdError;
use crate::meta::{Exposure, Origin};
use crate::registry::AnyCommand;
use crate::rows::{after_bytes, before_bytes};
use crate::transaction::Transaction;

/// The bounds of the undo stack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HistoryLimits {
    /// The maximum number of entries (steps and marker lines).
    pub max_steps: usize,
    /// The maximum size of the rows only the history keeps alive, in bytes of their compact JSON (see the module doc).
    pub max_bytes: usize,
}

impl Default for HistoryLimits {
    /// 500 steps or 256 MB (ARCH §5.3).
    fn default() -> HistoryLimits {
        HistoryLimits {
            max_steps: 500,
            max_bytes: 256 * 1024 * 1024,
        }
    }
}

/// One history entry: an undo step or a marker line.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
    tx: Arc<Transaction>,
    rev: Rev,
    before_bytes: usize,
    after_bytes: usize,
    state: u64,
}

impl HistoryEntry {
    /// The transaction (a debug build only: its ops carry whole rows, F9).
    #[cfg(debug_assertions)]
    pub fn transaction(&self) -> &Transaction {
        &self.tx
    }

    /// The transaction.
    pub(crate) fn tx(&self) -> &Transaction {
        &self.tx
    }

    /// The history panel's label: the command name.
    pub fn label(&self) -> &str {
        &self.tx.label
    }

    /// Who submitted the transaction.
    pub fn origin(&self) -> &Origin {
        &self.tx.origin
    }

    /// The command in its JSON form.
    pub fn command(&self) -> &AnyCommand {
        &self.tx.command
    }

    /// The exposure class of the command, recorded at commit: `undo` and
    /// `redo` refuse a `HumanOnly` step from an origin that [`Exposure::allows_history`] does not admit.
    pub fn exposure(&self) -> Exposure {
        self.tx.exposure
    }

    /// The number of ops of the step.
    pub fn op_count(&self) -> usize {
        self.tx.ops.len()
    }

    /// The records the step changes: change kind, key and changed member paths (no row values, F9).
    pub fn changes(&self) -> Result<ModelDiff, CmdError> {
        ModelDiff::of_ops(&self.tx.ops)
    }

    /// The pages the step changes, read in `model` (the project as it stands now), in ID order: the pages a commit's
    /// change feed names for its ops ([`crate::affected_pages`]).
    pub fn touched_pages(&self, model: &ew_model::Model) -> Vec<ew_ids::Id<ew_schema::Page>> {
        crate::affected_pages(model, model, &self.tx.ops)
    }

    /// The revision that committed it.
    pub fn rev(&self) -> Rev {
        self.rev
    }

    /// The size in bytes of the entry's `before` rows (their compact JSON) and ops: what it counts towards the bound
    /// while it is applied.
    pub fn bytes(&self) -> usize {
        self.before_bytes
    }

    /// The size in bytes of the entry's `after` rows (their compact JSON): counted too while the entry is in the redo
    /// branch.
    pub fn after_bytes(&self) -> usize {
        self.after_bytes
    }

    /// Whether this is an undo step (not a marker line).
    pub fn is_step(&self) -> bool {
        self.tx.undoable
    }

    /// Whether this is a marker line that changed the model: undo cannot pass it.
    pub fn is_barrier(&self) -> bool {
        !self.tx.undoable && !self.tx.ops.is_empty()
    }

    /// Whether the entry changed the model.
    fn effective(&self) -> bool {
        !self.tx.ops.is_empty()
    }
}

/// The undo stack.
#[derive(Clone, Debug)]
pub struct History {
    limits: HistoryLimits,
    entries: Vec<HistoryEntry>,
    cursor: usize,
    bytes: usize,
    next_state: u64,
    floor_state: u64,
    saved: Option<u64>,
}

impl Default for History {
    fn default() -> History {
        History::new(HistoryLimits::default())
    }
}

impl History {
    /// An empty stack whose initial state is saved (a freshly loaded project is clean).
    pub fn new(limits: HistoryLimits) -> History {
        History {
            limits,
            entries: Vec::new(),
            cursor: 0,
            bytes: 0,
            next_state: 1,
            floor_state: 0,
            saved: Some(0),
        }
    }

    /// The bounds.
    pub fn limits(&self) -> HistoryLimits {
        self.limits
    }

    /// Every entry, oldest first; entries at and above [`History::cursor`] are the redo branch.
    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    /// The number of entries below the cursor (applied).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Every asset hash that an undo or redo entry may bring back: the SHA-256 texts mentioned in the JSON of the
    /// `before` and `after` rows of every op of every entry ([`ew_schema::sha256_mentions`]: any 64 hex digits, so
    /// a bare hash, a reference of a newer writer or an unknown member counts). The asset purge keeps the files of
    /// these hashes ("in no undo entry", doc 05 §13.3), so that an undo never names an asset whose file a
    /// purge deleted. An over-approximation by design. O(the rows the history keeps).
    ///
    /// # Errors
    ///
    /// [`CmdError::Internal`] for a row without a JSON form.
    pub fn asset_mentions(&self) -> Result<std::collections::BTreeSet<ew_schema::Sha256>, CmdError> {
        let mut out = std::collections::BTreeSet::new();
        for entry in &self.entries {
            for op in &entry.tx.ops {
                let Op::Put { before, after, .. } = op;
                for row in [before, after].into_iter().flatten() {
                    let text = crate::rows::row_json(row)?.to_string();
                    ew_schema::sha256_mentions(text.as_bytes(), &mut out);
                }
            }
        }
        Ok(out)
    }

    /// The size in bytes of what the history alone keeps alive: the `before` rows of every entry and the `after`
    /// rows of the entries at and above the cursor, as their compact JSON (module doc).
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Records a committed transaction at revision `rev`: drops the redo branch, pushes a new entry and
    /// enforces the bounds.
    pub fn push(&mut self, tx: Transaction, rev: Rev) {
        for dropped in self.entries.drain(self.cursor..) {
            self.bytes -= dropped.before_bytes + dropped.after_bytes;
        }
        let state = self.next_state;
        self.next_state += 1;
        let before_bytes = tx.ops.iter().map(before_bytes).sum();
        let after_bytes = tx.ops.iter().map(after_bytes).sum();
        self.bytes += before_bytes;
        self.entries.push(HistoryEntry {
            tx: Arc::new(tx),
            rev,
            before_bytes,
            after_bytes,
            state,
        });
        self.cursor = self.entries.len();
        self.trim();
    }

    /// Names the newest entry `label` in place of its command's name (the window's word for what the person did: "Add
    /// accessory" for a `fields.set` of a strip's accessories). Nothing when the newest entry is not an applied step.
    pub fn label_last(&mut self, label: &str) -> bool {
        let n = self.entries.len();
        if n == 0 || self.cursor != n || !self.entries[n - 1].is_step() {
            return false;
        }
        Arc::make_mut(&mut self.entries[n - 1].tx).label = label.to_owned();
        true
    }

    /// Folds the newest entry into the step below it, as if both were one transaction (the save's edited date, which
    /// one undo takes back with the edit it follows): one op per key in key order, the key both change from the
    /// step's `before` to the newest `after`; the step keeps its command, origin and label and takes the newest
    /// entry's revision and state. Nothing when the newest entry is not an applied step with an applied step below it.
    pub fn fold_last(&mut self) -> bool {
        let n = self.entries.len();
        if n < 2 || self.cursor != n || !self.entries[n - 1].is_step() || !self.entries[n - 2].is_step() {
            return false;
        }
        let Some(last) = self.entries.pop() else {
            return false;
        };
        // The folded entry is applied, so it counted its `before` rows alone; the step below counts the merged ones.
        self.bytes -= last.before_bytes;
        self.cursor = self.entries.len();
        let Some(below) = self.entries.last_mut() else {
            return false;
        };
        let mut ops: std::collections::BTreeMap<ew_model::AnyKey, Op> =
            below.tx.ops.iter().map(|o| (o.key(), o.clone())).collect();
        for op in &last.tx.ops {
            let merged = match ops.remove(&op.key()) {
                None => Some(op.clone()),
                Some(first) => match (first.before(), op.after()) {
                    (Some(a), Some(b)) => Some(Op::update(a.clone(), b.clone())),
                    (None, Some(b)) => Some(Op::insert(b.clone())),
                    (Some(a), None) => Some(Op::delete(a.clone())),
                    (None, None) => None,
                },
            };
            if let Some(m) = merged {
                ops.insert(m.key(), m);
            }
        }
        let tx = Arc::make_mut(&mut below.tx);
        tx.ops = ops.into_values().collect();
        self.bytes -= below.before_bytes;
        below.before_bytes = tx.ops.iter().map(before_bytes).sum();
        below.after_bytes = tx.ops.iter().map(after_bytes).sum();
        self.bytes += below.before_bytes;
        below.rev = last.rev;
        below.state = last.state;
        true
    }

    /// Records a save's edited-date stamp (`op` updating the project row to `today`) without pushing an entry or
    /// dropping the redo branch: folds `op` into the step below the cursor when there is one (so one undo takes the
    /// date back with that edit) and keeps every redo entry's project op aligned with `today` so Redo never meets a
    /// stale `before` row.
    pub fn stamp_edited(&mut self, today: ew_schema::Date, op: &Op) {
        if let Ok(i) = self.undo_index() {
            let entry = &mut self.entries[i];
            self.bytes -= entry.before_bytes;
            let tx = Arc::make_mut(&mut entry.tx);
            merge_op(&mut tx.ops, op);
            entry.before_bytes = tx.ops.iter().map(before_bytes).sum();
            entry.after_bytes = tx.ops.iter().map(after_bytes).sum();
            self.bytes += entry.before_bytes;
        }
        for entry in &mut self.entries[self.cursor..] {
            if !entry.tx.ops.iter().any(|o| o.key().0 == ew_schema::Kind::Project) {
                continue;
            }
            self.bytes -= entry.before_bytes + entry.after_bytes;
            let tx = Arc::make_mut(&mut entry.tx);
            tx.ops.retain_mut(|o| {
                if o.key().0 != ew_schema::Kind::Project {
                    return true;
                }
                let Op::Put { before, after, .. } = o;
                if let Some(row) = before.as_mut() {
                    *row = with_edited_date(row, today);
                }
                if let Some(row) = after.as_mut() {
                    *row = with_edited_date(row, today);
                }
                !matches!((before.as_ref(), after.as_ref()), (Some(a), Some(b)) if a.same(b))
            });
            entry.before_bytes = tx.ops.iter().map(before_bytes).sum();
            entry.after_bytes = tx.ops.iter().map(after_bytes).sum();
            self.bytes += entry.before_bytes + entry.after_bytes;
        }
    }

    /// Folds the newest entry into the step below it as [`History::fold_last`] does, the step then named as the newest
    /// entry is (its command and label): a layout moved to the node made for it is undone as the move.
    pub fn fold_last_named_newest(&mut self) -> bool {
        let Some(named) = self
            .entries
            .last()
            .map(|e| (e.tx.command.clone(), e.tx.label.clone()))
        else {
            return false;
        };
        if !self.fold_last() {
            return false;
        }
        if let Some(step) = self.entries.last_mut() {
            let tx = Arc::make_mut(&mut step.tx);
            (tx.command, tx.label) = named;
        }
        true
    }

    /// Drops the oldest entries while a bound is exceeded, keeping at least the newest one.
    fn trim(&mut self) {
        while self.entries.len() > 1
            && (self.entries.len() > self.limits.max_steps || self.bytes > self.limits.max_bytes)
        {
            let old = self.entries.remove(0);
            self.bytes -= old.before_bytes + if self.cursor == 0 { old.after_bytes } else { 0 };
            self.cursor = self.cursor.saturating_sub(1);
            if old.effective() {
                self.floor_state = old.state;
            }
        }
        if let Some(saved) = self.saved {
            let reachable =
                saved == self.floor_state || self.entries.iter().any(|e| e.effective() && e.state == saved);
            if !reachable {
                self.saved = None;
            }
        }
    }

    /// The state number of the model below the cursor.
    pub fn current_state(&self) -> u64 {
        self.entries[..self.cursor]
            .iter()
            .rev()
            .find(|e| e.effective())
            .map_or(self.floor_state, |e| e.state)
    }

    /// Marks the current state as saved.
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.current_state());
    }

    /// Whether the model differs from the last saved state.
    pub fn is_dirty(&self) -> bool {
        self.saved != Some(self.current_state())
    }

    /// The index of the step the next undo reverts: transparent markers directly below the cursor are
    /// passed; a barrier or the bottom of the stack is an error.
    pub fn undo_index(&self) -> Result<usize, CmdError> {
        for i in (0..self.cursor).rev() {
            let e = &self.entries[i];
            if e.is_step() {
                return Ok(i);
            }
            if e.is_barrier() {
                return Err(CmdError::History {
                    reason: format!(
                        "`{}` is a non-undoable checkpoint; nothing before it can be undone",
                        e.tx.label
                    ),
                    block: crate::error::HistoryBlock::Checkpoint {
                        label: e.tx.label.clone(),
                    },
                });
            }
        }
        Err(CmdError::History {
            reason: "nothing to undo".into(),
            block: crate::error::HistoryBlock::NothingToUndo,
        })
    }

    /// The index of the step the next redo re-applies.
    pub fn redo_index(&self) -> Result<usize, CmdError> {
        (self.cursor..self.entries.len())
            .find(|i| self.entries[*i].is_step())
            .ok_or_else(|| CmdError::History {
                reason: "nothing to redo".into(),
                block: crate::error::HistoryBlock::NothingToRedo,
            })
    }

    /// Whether an undo is possible.
    pub fn can_undo(&self) -> bool {
        self.undo_index().is_ok()
    }

    /// Whether a redo is possible.
    pub fn can_redo(&self) -> bool {
        self.redo_index().is_ok()
    }

    /// The entry at an index.
    pub fn entry(&self, index: usize) -> Option<&HistoryEntry> {
        self.entries.get(index)
    }

    /// Moves the cursor below the undone step `index` (after the session applied its inverse).
    pub fn undone(&mut self, index: usize) {
        if index < self.cursor {
            // The model no longer valids the `after` rows of the steps that leave the applied part.
            self.bytes += self.entries[index..self.cursor]
                .iter()
                .map(|e| e.after_bytes)
                .sum::<usize>();
            self.cursor = index;
        }
    }

    /// Moves the cursor above the redone step `index` and the transparent markers that follow it.
    pub fn redone(&mut self, index: usize) {
        let mut cursor = index + 1;
        while cursor < self.entries.len()
            && !self.entries[cursor].is_step()
            && !self.entries[cursor].is_barrier()
        {
            cursor += 1;
        }
        if cursor > self.cursor {
            // The `after` rows are the live model's again.
            self.bytes -= self.entries[self.cursor..cursor]
                .iter()
                .map(|e| e.after_bytes)
                .sum::<usize>();
            self.cursor = cursor;
        }
    }
}

/// Folds `op` into `ops`, merging with an existing op for the same key and dropping a resulting no-op.
fn merge_op(ops: &mut Vec<Op>, op: &Op) {
    let key = op.key();
    if let Some(pos) = ops.iter().position(|o| o.key() == key) {
        let merged = match (ops[pos].before(), op.after()) {
            (Some(a), Some(b)) if a.same(b) => None,
            (Some(a), Some(b)) => Some(Op::update(a.clone(), b.clone())),
            (None, Some(b)) => Some(Op::insert(b.clone())),
            (Some(a), None) => Some(Op::delete(a.clone())),
            (None, None) => None,
        };
        match merged {
            Some(m) => ops[pos] = m,
            None => {
                ops.remove(pos);
            }
        }
    } else {
        ops.push(op.clone());
        ops.sort_by_key(Op::key);
    }
}

/// Returns `row` with `master.edited` set to `today` when it is the project row.
fn with_edited_date(row: &ew_model::AnyRow, today: ew_schema::Date) -> ew_model::AnyRow {
    match row {
        ew_model::AnyRow::Project(p) => {
            let mut next = (**p).clone();
            next.master.edited = Some(today);
            ew_model::AnyRow::Project(Arc::new(next))
        }
        other => other.clone(),
    }
}
