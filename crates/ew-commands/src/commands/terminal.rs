// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal and cable commands (doc 03 §11–§12): `terminal.add`, `terminal.designate`, `terminal.insert`,
//! `terminal.move`, `cable.create`, `cable.delete`, `conductor.add`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{Ident, MlText};
use ew_schema::{
    Cable, ColourSpec, Conductor, Connection, ConnectionKind, Csa, Device, DeviceAspects, DeviceKind, Extra,
    FnDef, FnRole, FrozenTag, Function, FunctionKind, Kind, LevelSpec, LibCopy, Part, PartUse, Strip,
    StructureAssignment, TagSpec, Terminal, next_terminal_number,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::assign::embed_closure;
use crate::commands::device::CreateDevice;
use crate::commands::layout::push_after_growth;
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::normalise::used_on_strip;
use crate::proxy::{IdentS, MlTextS, UuidS};
use crate::tx::TxBuilder;
use ew_l10n::Text;

/// One terminal of `terminal.add`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TerminalSpec {
    /// The designation, unique within the strip.
    #[schemars(with = "IdentS")]
    pub designation: Ident,
    /// The drawn and mounting order; default one more than the highest in the strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u32>,
    /// The function text ("1+").
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub function_text: MlText,
    /// Levels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<LevelSpec>,
    /// Bonded to the rail.
    #[serde(default)]
    pub rail_bonded: bool,
}

/// One assignment of [`DesignateTerminals`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TerminalDesignation {
    /// The terminal device.
    #[schemars(with = "UuidS")]
    pub terminal: Id<Device>,
    /// Its new designation (non-empty NFC plain string, never translated).
    #[schemars(with = "IdentS")]
    pub designation: Ident,
}

/// `terminal.designate`: sets the designations of one or more terminals in one transaction (doc 03 §11).
///
/// Rejected: no assignment; a terminal listed twice; a device that is not a terminal (no terminal
/// aspect). A missing device is `NotFound`; an assignment equal to the current designation changes
/// nothing. Uniqueness within the strip is not checked here: it is the prevent rule EW-TERM-002,
/// evaluated on the candidate at the end of the transaction, so a swap or a re-designation needs no
/// temporary names (doc 08 §6.8, FR-TRM-022). Cost Interactive, Outcome none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DesignateTerminals {
    /// The assignments, at least one; each terminal at most once.
    #[schemars(length(min = 1))]
    pub assignments: Vec<TerminalDesignation>,
}

impl Command for DesignateTerminals {
    const NAME: &'static str = "terminal.designate";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.assignments.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/assignments",
                text!("refusal-params-no-assignment"),
            ));
        }
        let mut seen: BTreeSet<Id<Device>> = BTreeSet::new();
        for (i, a) in self.assignments.iter().enumerate() {
            if !seen.insert(a.terminal) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/assignments/{i}/terminal"),
                    text!("refusal-params-terminal-twice"),
                ));
            }
        }
        for (i, a) in self.assignments.iter().enumerate() {
            let device = tx.require::<Device>(a.terminal)?;
            let Some(mut terminal) = device.aspects.terminal.clone() else {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/assignments/{i}/terminal"),
                    text!("refusal-terminal-not-terminal"),
                ));
            };
            terminal.designation = a.designation.clone();
            tx.update::<Device>(a.terminal, |d| d.aspects.terminal = Some(terminal))?;
        }
        Ok(Outcome::default())
    }
}

/// `terminal.add`: terminals of a strip; a terminal is a device with the terminal aspect (doc 03 §11).
///
/// For each terminal in order: a device `{tag: {letter: the strip's letter, counter: seq}, kind:
/// terminal, structure: the strip's structure, function_text, terminal: {strip, seq, designation, levels,
/// rail_bonded}}` and its main function `{def: fndef}`. Rejected: the strip is not a device with the strip
/// aspect; a designation already used in the strip or twice in the list; a sequence number already used.
/// Outcome: the first new terminal device.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddTerminals {
    /// The strip device.
    #[schemars(with = "UuidS")]
    pub strip: Id<Device>,
    /// The terminal FnDef copy.
    #[schemars(with = "UuidS")]
    pub fndef: Id<FnDef>,
    /// The terminals, at least one.
    pub terminals: Vec<TerminalSpec>,
}

impl Command for AddTerminals {
    const NAME: &'static str = "terminal.add";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let strip = tx.require::<Device>(self.strip)?;
        if strip.aspects.strip.is_none() {
            return tx.reject(text!("refusal-terminal-not-strip"));
        }
        tx.require::<LibCopy<FnDef>>(self.fndef)?;
        if self.terminals.is_empty() {
            return tx.reject(text!("refusal-terminal-add-none"));
        }
        let (mut designations, mut seqs) = strip_usage(tx, self.strip);
        let mut next = seqs.last().copied().unwrap_or(0).saturating_add(1);
        let mut first = None;
        for spec in &self.terminals {
            let seq = match spec.seq {
                Some(seq) => seq,
                None => {
                    let seq = next;
                    next = next.saturating_add(1);
                    seq
                }
            };
            if !designations.insert(spec.designation.clone()) {
                return tx.reject(text!(
                    "refusal-terminal-designation-used",
                    spec.designation.as_str()
                ));
            }
            if !seqs.insert(seq) {
                return tx.reject(text!("refusal-terminal-seq-used", seq.to_string()));
            }
            let (device, _) = insert_terminal(tx, self.strip, &strip, self.fndef, spec, seq, Vec::new())?;
            first.get_or_insert(device);
        }
        Ok(Outcome {
            primary: first.map(|d| (Kind::Device, d.cast())),
            counts: None,
            notices: Vec::new(),
        })
    }
}

/// The designations and sequence numbers the terminals of `strip` use.
pub(crate) fn strip_usage(tx: &TxBuilder<'_>, strip: Id<Device>) -> (BTreeSet<Ident>, BTreeSet<u32>) {
    let mut designations: BTreeSet<Ident> = BTreeSet::new();
    let mut seqs: BTreeSet<u32> = BTreeSet::new();
    for id in tx.terminals_of_strip(strip) {
        if let Some(t) = tx.get::<Device>(id).and_then(|d| d.aspects.terminal.clone()) {
            designations.insert(t.designation);
            seqs.insert(t.seq);
        }
    }
    (designations, seqs)
}

/// Inserts one terminal of `strip` as `terminal.add` creates it: a device `{tag: {letter: the strip's letter,
/// counter: seq}, kind: terminal, structure: the strip's structure, function_text, terminal: {strip, seq,
/// designation, levels, rail_bonded}, parts}` and its main function `{def: fndef}` (`parts` is empty for
/// `terminal.add`; a part-first `new_terminal` passes its part use). The caller checks the designation, the sequence
/// number and the parts. Returns the device and the function.
pub(crate) fn insert_terminal(
    tx: &mut TxBuilder<'_>,
    strip_id: Id<Device>,
    strip: &Device,
    fndef: Id<FnDef>,
    spec: &TerminalSpec,
    seq: u32,
    parts: Vec<PartUse>,
) -> Result<(Id<Device>, Id<Function>), CmdError> {
    let device: Id<Device> = tx.mint();
    tx.insert(Device {
        id: device,
        v: 1,
        tag: TagSpec::new(strip.tag.letter.clone(), Some(seq)),
        kind: Some(DeviceKind::Terminal),
        parent: None,
        position: None,
        structure: strip.structure.clone(),
        parts,
        accessory_choices: Vec::new(),
        function_text: spec.function_text.clone(),
        process_tag: None,
        tech_data: Default::default(),
        state: Default::default(),
        source_ref: None,
        aspects: DeviceAspects {
            terminal: Some(Terminal {
                strip: strip_id,
                seq,
                designation: spec.designation.clone(),
                levels: spec.levels.clone(),
                rail_bonded: spec.rail_bonded,
                extra: Extra::new(),
            }),
            ..DeviceAspects::default()
        },
        gland: None,
        duty: None,
        extra: Extra::new(),
    })?;
    let function: Id<Function> = tx.mint();
    tx.insert(Function {
        id: function,
        v: 1,
        device: Some(device),
        def: fndef,
        role: FnRole::Main,
        kind: FunctionKind::Normal,
        cp_overrides: Default::default(),
        source_ref: None,
        template_entry: None,
        bus_port: None,
        added: None,
        extra: Extra::new(),
    })?;
    Ok((device, function))
}

/// The bridge groups of a strip (doc 08 §2.3): per `BridgeSpec.group`, the terminals of the strip its bridge
/// connections end at. A bridge belongs to a terminal by its connection, so the group follows its terminals through
/// any reorder.
fn bridge_groups(tx: &TxBuilder<'_>, strip: Id<Device>) -> BTreeMap<u16, BTreeSet<Id<Device>>> {
    let mut groups: BTreeMap<u16, BTreeSet<Id<Device>>> = BTreeMap::new();
    let terminal_of = |f: Id<Function>| -> Option<Id<Device>> {
        let d = tx.get::<Function>(f)?.device?;
        let on_strip = tx
            .get::<Device>(d)?
            .aspects
            .terminal
            .as_ref()
            .is_some_and(|t| t.strip == strip);
        on_strip.then_some(d)
    };
    for t in tx.terminals_of_strip(strip) {
        for f in tx.functions_of_device(t) {
            for c in tx.connections_of_function(f) {
                let Some(conn) = tx.get::<Connection>(c) else {
                    continue;
                };
                let ConnectionKind::Bridge(spec) = &conn.kind else {
                    continue;
                };
                let members = groups.entry(spec.group).or_default();
                for end in [&conn.a, &conn.b] {
                    if let Some(d) = end.function().and_then(terminal_of) {
                        members.insert(d);
                    }
                }
            }
        }
    }
    groups
}

/// Whether the members of `group` sit at consecutive places of `order`.
fn consecutive<T: PartialEq>(order: &[T], group: impl Fn(&T) -> bool) -> bool {
    let at: Vec<usize> = order
        .iter()
        .enumerate()
        .filter(|(_, x)| group(x))
        .map(|(i, _)| i)
        .collect();
    at.windows(2).all(|w| w[1] == w[0] + 1)
}

/// A terminal of a bridge with its number on the level the bridge is at.
type Numbered = (Id<Device>, String);

/// The first bridge group (by number) whose terminals are consecutive in `before` but not in `after` (CI-06):
/// its number and its terminals in `before` order, each with its number on the level the bridge is at. A group that was not consecutive already (a lenient
/// import's) is EW-TERM-004's finding, not a refusal here.
fn split_bridge_group(
    tx: &TxBuilder<'_>,
    strip: Id<Device>,
    before: &[Id<Device>],
    after: &[Option<Id<Device>>],
) -> Option<(u16, Vec<Numbered>)> {
    for (group, members) in bridge_groups(tx, strip) {
        let was = consecutive(before, |t| members.contains(t));
        let is = consecutive(after, |t| t.is_some_and(|t| members.contains(&t)));
        if was && !is {
            let q = ew_derive::Q::new(tx.base_model());
            let bridge = named_bridge(&q, strip, group);
            let number = |t| (bridge.as_ref()).map_or_else(String::new, |(_, g)| g.designation(&q, t));
            let names = (before.iter().copied())
                .filter(|t| members.contains(t))
                .map(|t| (t, number(t)))
                .collect();
            return Some((group, names));
        }
    }
    None
}

/// The bridge of group `group` on `strip` as the project before the step has it, with its label (`BR1`): what a refusal
/// names it and its terminals by.
fn named_bridge(q: &ew_derive::Q, strip: Id<Device>, group: u16) -> Option<(String, ew_derive::BridgeGroup)> {
    (ew_derive::bridge_groups(q).into_iter())
        .find(|(_, s, g)| *s == strip && g.group == group)
        .map(|(label, _, g)| (label, g))
}

/// The terminals of `strip` in its order (`seq`, ID).
pub(crate) fn strip_order(tx: &TxBuilder<'_>, strip: Id<Device>) -> Vec<(u32, Id<Device>)> {
    let mut order: Vec<(u32, Id<Device>)> = tx
        .terminals_of_strip(strip)
        .into_iter()
        .filter_map(|id| Some((tx.get::<Device>(id)?.aspects.terminal.as_ref()?.seq, id)))
        .collect();
    order.sort_unstable();
    order
}

/// Refuses a `before` that is no terminal of `strip` (command `name`).
fn refuse_before_elsewhere(
    tx: &TxBuilder<'_>,
    name: &'static str,
    strip: Id<Device>,
    before: Option<Id<Device>>,
) -> Result<(), CmdError> {
    let Some(b) = before else { return Ok(()) };
    let device = tx.require::<Device>(b)?;
    if device.aspects.terminal.as_ref().is_none_or(|t| t.strip != strip) {
        let text = text!("refusal-terminal-not-of-strip");
        return Err(CmdError::invalid_params(name, "/before", text));
    }
    Ok(())
}

/// Makes room for `count` terminals that come to `strip` before its terminal `before` (absent: after its last), new
/// ones and ones from another strip alike: let s be the `seq` of `before` (absent: one more than the strip's highest, 1
/// for an empty strip); every terminal, group bound and accessory of the strip at or above s moves up by `count`.
/// Returns s, the place of the first. Refused: a place inside a bridge group whose terminals stand together, a
/// sequence number beyond 4294967295 (command `name`).
fn make_room(
    tx: &mut TxBuilder<'_>,
    name: &'static str,
    strip: Id<Device>,
    before: Option<Id<Device>>,
    count: usize,
) -> Result<u32, CmdError> {
    let overflow = || CmdError::invalid_params(name, "/terminals", text!("refusal-terminal-seq-overflow"));
    let order = strip_order(tx, strip);
    let place = before.and_then(|b| order.iter().position(|(_, t)| *t == b));
    // Terminals inside a bridge group would split it.
    if let (Some(b), Some(k)) = (before, place) {
        let current: Vec<Id<Device>> = order.iter().map(|(_, id)| *id).collect();
        let mut after: Vec<Option<Id<Device>>> = current.iter().copied().map(Some).collect();
        after.insert(k, None);
        if let Some((group, members)) = split_bridge_group(tx, strip, &current, &after) {
            // The place is inside the group, so the terminal there is one of its own.
            let at = (members.iter().find(|(t, _)| *t == b)).map(|(_, n)| n.clone());
            let names: Vec<String> = members.into_iter().map(|(_, n)| n).collect();
            let (first, last) = (names.first().cloned(), names.last().cloned());
            return tx.reject(text!(
                "refusal-terminal-insert-splits-group",
                at.unwrap_or_default(),
                group.to_string(),
                names.join(", "),
                first.unwrap_or_default(),
                last.unwrap_or_default(),
            ));
        }
    }
    let s = match (place, order.last()) {
        (Some(k), _) => order[k].0,
        (None, Some((last, _))) => last.checked_add(1).ok_or_else(overflow)?,
        (None, None) => 1,
    };
    let n = u32::try_from(count).map_err(|_| overflow())?;
    // Those that come take s … s + n − 1.
    s.checked_add(n.saturating_sub(1)).ok_or_else(overflow)?;
    let shift = |v: u32| match v >= s {
        true => v.checked_add(n).ok_or_else(overflow),
        false => Ok(v),
    };
    // The terminals at or after s move up by n (only the sequence number changes), and the groups and accessories
    // there with them.
    for (old, id) in order {
        let new = shift(old)?;
        if new != old {
            tx.update::<Device>(id, |d| {
                if let Some(t) = d.aspects.terminal.as_mut() {
                    t.seq = new;
                }
            })?;
        }
    }
    let mut aspect = tx.require::<Device>(strip)?.aspects.strip.clone();
    if let Some(aspect) = aspect.as_mut() {
        for g in &mut aspect.groups {
            g.from_seq = shift(g.from_seq)?;
            g.to_seq = shift(g.to_seq)?;
        }
        for a in &mut aspect.accessories {
            a.after_seq = shift(a.after_seq)?;
        }
    }
    tx.update::<Device>(strip, |d| d.aspects.strip = aspect)?;
    Ok(s)
}

/// `terminal.insert`: new terminals of a strip at a position, the following terminals moved up.
///
/// Let s be the `seq` of `before` (absent: one more than the strip's highest `seq`, or 1 for an empty strip) and n
/// the number of terminals. In one transaction every terminal of the strip with `seq ≥ s` gets `seq + n` (its tag
/// and designation stay), every group bound (`from_seq`, `to_seq`) and every accessory `after_seq` at or above s is
/// raised by n, and the new terminals are inserted as `terminal.add` inserts them, with `seq` s, s + 1, … in list
/// order and `parts` on each. A placement of the strip on a rail that grows pushes the items after it by the overlap,
/// cascading; a placement turned 180° grows left and pushes the items before it. Rejected: the
/// strip is not a device with the strip aspect; `before` is not a terminal of
/// the strip; new terminals between two terminals of one consecutive bridge group (CI-06: the message names
/// the group and the places outside it); no terminal; a spec with `seq`; a designation already used in the strip or twice in the list; a
/// sequence number beyond 4294967295. A missing strip, `before`, function definition or part copy is `NotFound`.
/// Cost Interactive. Outcome: the first new terminal device.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InsertTerminals {
    /// The strip device.
    #[schemars(with = "UuidS")]
    pub strip: Id<Device>,
    /// The terminal of the strip the new terminals go before; absent or null: after the last terminal.
    #[serde(default)]
    #[schemars(with = "Option<UuidS>")]
    pub before: Option<Id<Device>>,
    /// The terminal FnDef copy.
    #[schemars(with = "UuidS")]
    pub fndef: Id<FnDef>,
    /// The terminals, at least one, in mounting order; their position follows from `before`, so `seq` is not
    /// allowed.
    #[schemars(length(min = 1))]
    pub terminals: Vec<TerminalSpec>,
    /// The part uses each new terminal gets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartUse>,
}

impl InsertTerminals {
    /// A rejection of the parameters at the JSON Pointer `path`.
    fn bad<T>(path: impl Into<String>, message: Text) -> Result<T, CmdError> {
        Err(CmdError::invalid_params(Self::NAME, path, message))
    }
}

impl Command for InsertTerminals {
    const NAME: &'static str = "terminal.insert";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let strip = tx.require::<Device>(self.strip)?;
        if strip.aspects.strip.is_none() {
            return Self::bad("/strip", text!("refusal-terminal-not-strip"));
        }
        tx.require::<LibCopy<FnDef>>(self.fndef)?;
        for part in &self.parts {
            tx.require::<LibCopy<Part>>(part.part.copy)?;
        }
        refuse_before_elsewhere(tx, Self::NAME, self.strip, self.before)?;
        if self.terminals.is_empty() {
            return Self::bad("/terminals", text!("refusal-params-no-terminal-to-insert"));
        }
        for (i, spec) in self.terminals.iter().enumerate() {
            if spec.seq.is_some() {
                return Self::bad(
                    format!("/terminals/{i}/seq"),
                    text!("refusal-terminal-insert-seq"),
                );
            }
        }
        let (existing, _) = strip_usage(tx, self.strip);
        let mut listed: BTreeSet<&Ident> = BTreeSet::new();
        for (i, spec) in self.terminals.iter().enumerate() {
            if existing.contains(&spec.designation) {
                return Self::bad(
                    format!("/terminals/{i}/designation"),
                    text!("refusal-terminal-designation-used", spec.designation.as_str()),
                );
            }
            if !listed.insert(&spec.designation) {
                return Self::bad(
                    format!("/terminals/{i}/designation"),
                    text!("refusal-terminal-designation-twice", spec.designation.as_str()),
                );
            }
        }
        let s = make_room(tx, Self::NAME, self.strip, self.before, self.terminals.len())?;
        let mut first = None;
        for (seq, spec) in (s..).zip(&self.terminals) {
            let (device, _) =
                insert_terminal(tx, self.strip, &strip, self.fndef, spec, seq, self.parts.clone())?;
            first.get_or_insert(device);
        }
        // The grown strip pushes the items after it on its rail.
        push_after_growth(tx, self.strip)?;
        Ok(Outcome {
            primary: first.map(|d| (Kind::Device, d.cast())),
            counts: None,
            notices: Vec::new(),
        })
    }
}

/// `terminal.move`: terminals put before another terminal of their strip or at its end, or brought to another strip
/// (doc 08 §6.11): the one way a terminal changes its strip.
///
/// **On their own strip** (no `strip`, or the strip they are on). Let T be the strip's terminals in (`seq`, ID) order.
/// The new order O is T without the moved terminals, with them (in their T order) inserted directly before `before`
/// (absent: at the end). For every index i from the first to the last where T and O differ, the terminal at index i of O
/// takes the old `seq` of the one at index i of T: the sequence values of the changed range are permuted (the rule of
/// `page.reorder`). Groups, accessories and designations stay, so a moved terminal takes the group of its new place.
/// Bridges belong to their terminals (they are connections), so a bridge group follows its terminals: a move that keeps
/// every bridge group consecutive is accepted, one that splits a group that was consecutive is refused with a message
/// naming the group and the way out (CI-06).
///
/// **To another strip** (`strip`, or `new_strip`): [`move_to_strip`]. Terminals of several strips come in the order of
/// `terminals`' strips, each strip's in its own order; those that stand on `strip` already stay where they stand.
///
/// Rejected: no terminal; a terminal listed twice; a device that is not a terminal; terminals of two strips without
/// `strip` or `new_strip`, or with both; `designations` for terminals that stay on their strip (`terminal.designate`
/// gives those their number) or another count than the terminals; a `before` that is one of the moved terminals or not a
/// terminal of the strip; an order that does not change; and what [`move_to_strip`] refuses. A missing device is
/// `NotFound`. Cost Interactive, Outcome none; the notices name a strip that went.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveTerminals {
    /// The terminal devices to move, at least one, in any order (they are taken in strip order).
    #[schemars(with = "Vec<UuidS>", length(min = 1))]
    pub terminals: Vec<Id<Device>>,
    /// The terminal they are put before; absent or null: after the last terminal of the strip.
    #[serde(default)]
    #[schemars(with = "Option<UuidS>")]
    pub before: Option<Id<Device>>,
    /// The strip they go to; absent or null: they stay on their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<UuidS>")]
    pub strip: Option<Id<Device>>,
    /// Whether they go to a new strip, made with the settings of the first terminal's strip and a tag of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_strip: bool,
    /// Their designations on the other strip, one per terminal of `terminals`; empty: by [`move_to_strip`]'s rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<IdentS>")]
    pub designations: Vec<Ident>,
}

impl MoveTerminals {
    /// A rejection of the parameters at the JSON Pointer `path`.
    fn bad<T>(path: impl Into<String>, message: Text) -> Result<T, CmdError> {
        Err(CmdError::invalid_params(Self::NAME, path, message))
    }

    /// The new strip of `new_strip`: the settings of the strip `like` and its letter, its structure, no accessories, no
    /// groups and no tag of its own.
    fn make_strip(tx: &mut TxBuilder<'_>, like: Id<Device>) -> Result<Id<Device>, CmdError> {
        let like = tx.require::<Device>(like)?;
        let strip = CreateDevice {
            strip: like.aspects.strip.clone().map(|s| Strip {
                accessories: Vec::new(),
                groups: Vec::new(),
                extra: Extra::new(),
                ..s
            }),
            structure: like.structure.clone(),
            letter: like.tag.letter.clone(),
            counter: None,
            kind: None,
            parts: Vec::new(),
            function_text: MlText::default(),
            main_fndef: None,
            frozen_tag: None,
        };
        match strip.run(tx)?.primary {
            Some((_, id)) => Ok(id.cast()),
            None => Err(CmdError::internal("a new strip has no ID")),
        }
    }
}

impl Command for MoveTerminals {
    const NAME: &'static str = "terminal.move";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.terminals.is_empty() {
            return Self::bad("/terminals", text!("refusal-params-no-terminal"));
        }
        let mut seen: BTreeSet<Id<Device>> = BTreeSet::new();
        for (i, id) in self.terminals.iter().enumerate() {
            if !seen.insert(*id) {
                return Self::bad(
                    format!("/terminals/{i}"),
                    text!("refusal-terminal-move-twice", crate::words::device(tx, *id)),
                );
            }
        }
        let elsewhere = self.new_strip || self.strip.is_some();
        // Their strips, in the order of `terminals`.
        let mut strips: Vec<Id<Device>> = Vec::new();
        for (i, id) in self.terminals.iter().enumerate() {
            let device = tx.require::<Device>(*id)?;
            let Some(t) = device.aspects.terminal.as_ref() else {
                return Self::bad(format!("/terminals/{i}"), text!("refusal-terminal-not-terminal"));
            };
            if !strips.contains(&t.strip) {
                if !strips.is_empty() && !elsewhere {
                    return Self::bad(
                        format!("/terminals/{i}"),
                        text!("refusal-terminal-move-other-strip"),
                    );
                }
                strips.push(t.strip);
            }
        }
        let Some(&own) = strips.first() else {
            return Err(CmdError::internal("a named terminal has no strip"));
        };
        if self.before.is_some_and(|b| seen.contains(&b)) {
            return Self::bad("/before", text!("refusal-terminal-move-before-moved"));
        }
        if self.new_strip && (self.strip.is_some() || self.before.is_some()) {
            return Self::bad("/new_strip", text!("refusal-terminal-move-new-and-named"));
        }
        let stays = strips.len() == 1 && self.strip.is_none_or(|s| s == own) && !self.new_strip;
        let count = self.designations.len();
        if count > 0 && (stays || count != self.terminals.len()) {
            return Self::bad("/designations", text!("refusal-terminal-move-designations"));
        }
        if stays {
            reorder(tx, own, &seen, self.before)?;
            return Ok(Outcome::default());
        }
        let strip = match self.strip {
            Some(strip) => {
                if tx.require::<Device>(strip)?.aspects.strip.is_none() {
                    return Self::bad("/strip", text!("refusal-terminal-not-strip"));
                }
                refuse_before_elsewhere(tx, Self::NAME, strip, self.before)?;
                strip
            }
            None => Self::make_strip(tx, own)?,
        };
        // Each strip's terminals in its own order; those of `strip` stay.
        let coming: Vec<Id<Device>> = strips
            .iter()
            .filter(|s| **s != strip)
            .flat_map(|s| strip_order(tx, *s))
            .map(|(_, t)| t)
            .filter(|t| seen.contains(t))
            .collect();
        let given: BTreeMap<Id<Device>, Ident> = (self.terminals.iter().copied())
            .zip(self.designations.iter().cloned())
            .collect();
        move_to_strip(tx, Self::NAME, &coming, strip, self.before, &given)?;
        Ok(Outcome::default())
    }
}

/// `terminal.move` on the terminals' own strip `strip`: `seen` put before `before`, or at its end.
fn reorder(
    tx: &mut TxBuilder<'_>,
    strip: Id<Device>,
    seen: &BTreeSet<Id<Device>>,
    before: Option<Id<Device>>,
) -> Result<(), CmdError> {
    if let Some(b) = before {
        let device = tx.require::<Device>(b)?;
        if device.aspects.terminal.as_ref().is_none_or(|t| t.strip != strip) {
            return MoveTerminals::bad("/before", text!("refusal-terminal-not-same-strip"));
        }
    }
    // T: the strip's terminals in (seq, ID) order.
    let current = strip_order(tx, strip);
    // O: T without the moved terminals, which go in as one block (in T order) before `before`, or at the end.
    let (moved, mut order): (Vec<Id<Device>>, Vec<Id<Device>>) = current
        .iter()
        .map(|(_, id)| *id)
        .partition(|id| seen.contains(id));
    let at = match before {
        Some(b) => order.iter().position(|id| *id == b).ok_or_else(|| {
            CmdError::internal("the terminal to put the terminals before is not in its strip")
        })?,
        None => order.len(),
    };
    order.splice(at..at, moved);
    let changed: Vec<usize> = (0..order.len()).filter(|&k| order[k] != current[k].1).collect();
    let (Some(&first), Some(&last)) = (changed.first(), changed.last()) else {
        return MoveTerminals::bad("/terminals", text!("refusal-terminal-move-unchanged"));
    };
    // A bridge group follows its terminals, so a move that keeps every group consecutive is
    // allowed; one that splits a group is refused, naming the group and the way out.
    let before_ids: Vec<Id<Device>> = current.iter().map(|(_, id)| *id).collect();
    let after_ids: Vec<Option<Id<Device>>> = order.iter().copied().map(Some).collect();
    if let Some((group, members)) = split_bridge_group(tx, strip, &before_ids, &after_ids) {
        let moved_names: Vec<String> = (members.iter())
            .filter(|(t, _)| seen.contains(t))
            .map(|(_, n)| n.clone())
            .collect();
        let names: Vec<String> = members.into_iter().map(|(_, n)| n).collect();
        let remedy = if moved_names.is_empty() {
            text!(
                "refusal-terminal-move-remedy-outside",
                names.first().cloned().unwrap_or_default(),
                names.last().cloned().unwrap_or_default()
            )
        } else {
            text!("refusal-terminal-move-remedy-remove", moved_names.join(", "))
        };
        return tx.reject(text!(
            "refusal-terminal-move-splits-group",
            group.to_string(),
            names.join(", "),
            remedy
        ));
    }
    // The terminal that comes to position k takes the sequence number of the terminal that held k.
    for k in first..=last {
        if order[k] == current[k].1 {
            continue;
        }
        let seq = current[k].0;
        tx.update::<Device>(order[k], |d| {
            if let Some(t) = d.aspects.terminal.as_mut() {
                t.seq = seq;
            }
        })?;
    }
    Ok(())
}

/// The terminals `terminals` (in the order they are to stand, none of them on `strip`) come to the strip `strip`, before
/// its terminal `before` or at its end (doc 08 §6.11): the one function by which a terminal changes its strip, for
/// `terminal.move` and for a paste that goes on with a strip.
///
/// - **Number.** `given` names a terminal's designation; one that is taken, or given to another of them too, is refused,
///   naming the terminal that has it. The others keep theirs, their levels' too, by [`numbers_there`].
/// - **Place.** [`make_room`], so it takes the group of that place; the structure of the strip; the strip pushes what
///   stands after it on its rail.
/// - **Bridges.** One between moved terminals comes along under the lowest group number `strip` does not use; one to a
///   terminal that stays is refused by its name.
/// - Parts, wires, cores, texts and symbols stay as they are. A terminal with a wire that only its strip's segment draws
///   is refused: its wire would lose its point.
/// - **The strip left behind** keeps its tag and its accessories; with no terminal, symbol, part, accessory or place in
///   the cabinet left it goes, and a notice says so (not of a strip this same step made, as a paste does).
pub(crate) fn move_to_strip(
    tx: &mut TxBuilder<'_>,
    name: &'static str,
    terminals: &[Id<Device>],
    strip: Id<Device>,
    before: Option<Id<Device>>,
    given: &BTreeMap<Id<Device>, Ident>,
) -> Result<(), CmdError> {
    let there = tx.require::<Device>(strip)?;
    let mut coming: Vec<Terminal> = Vec::new();
    for t in terminals {
        coming.extend(tx.require::<Device>(*t)?.aspects.terminal.clone());
    }
    let left: BTreeSet<Id<Device>> = coming.iter().map(|t| t.strip).collect();
    for (t, own) in terminals.iter().zip(&coming) {
        if drawn_by_segment_alone(tx, *t, own.strip) {
            return tx.reject(text!(
                "refusal-terminal-strip-segment",
                crate::words::device(tx, *t),
                crate::words::device(tx, own.strip)
            ));
        }
        if let Some(d) = given.get(t) {
            let on_strip = strip_order(tx, strip).into_iter().map(|(_, h)| h).find(|h| {
                (tx.get::<Device>(*h).and_then(|h| h.aspects.terminal.clone()))
                    .is_some_and(|h| h.designations().any(|n| n == d))
            });
            let given_before = || {
                terminals
                    .iter()
                    .take_while(|o| *o != t)
                    .find(|o| given.get(o) == Some(d))
            };
            if let Some(holder) = on_strip.or_else(|| given_before().copied()) {
                let used = used_on_strip(tx, strip);
                let used = used
                    .iter()
                    .map(String::as_str)
                    .chain(given.values().map(Ident::as_str));
                return tx.reject(text!(
                    "refusal-terminal-strip-number-used",
                    crate::words::device(tx, holder),
                    next_terminal_number(used)
                ));
            }
        }
    }
    let bridges = bridges_along(tx, terminals, strip)?;
    let mut numbered = Vec::new();
    for (t, own) in terminals.iter().zip(coming) {
        let designation = given.get(t).cloned().unwrap_or_else(|| own.designation.clone());
        numbered.push(Terminal {
            strip,
            designation,
            ..own
        });
    }
    numbers_there(&used_on_strip(tx, strip), &mut numbered, given.is_empty());
    let first = make_room(tx, name, strip, before, terminals.len())?;
    for ((seq, id), terminal) in (first..).zip(terminals).zip(numbered) {
        tx.update::<Device>(*id, |d| {
            d.tag = TagSpec::new(there.tag.letter.clone(), Some(seq));
            d.structure = there.structure.clone();
            d.aspects.terminal = Some(Terminal { seq, ..terminal });
        })?;
    }
    for (connection, group) in bridges {
        tx.update::<Connection>(connection, |c| {
            if let ConnectionKind::Bridge(spec) = &mut c.kind {
                spec.group = group;
            }
        })?;
    }
    push_after_growth(tx, strip)?;
    for strip in left {
        drop_emptied_strip(tx, strip)?;
    }
    Ok(())
}

/// The numbers the terminals `coming` (in order) have on a strip whose terminals and levels hold `used`: theirs, where
/// the strip has none of them; where one of their whole numbers is taken, all of them count on from the strip's highest,
/// so that a block of three reads 4, 5, 6. A name that is no number (PE) stays where it is free and takes the next
/// number where it is not. A level's own number follows the same rule. With `all` off (the terminals' numbers are
/// typed) only a taken one, a level's, gives way.
pub fn numbers_there(used: &[String], coming: &mut [Terminal], all: bool) {
    let whole = |d: &str| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit());
    let names =
        |t: &Terminal| -> BTreeSet<String> { t.designations().map(|d| d.as_str().to_owned()).collect() };
    let mut held: BTreeSet<String> = used.iter().cloned().collect();
    let mut met = held.clone();
    let mut taken = false;
    for t in coming.iter() {
        taken |= names(t).into_iter().filter(|d| whole(d)).any(|d| !met.insert(d));
    }
    let on = all && taken;
    let own: Vec<String> = coming.iter().flat_map(&names).filter(|_| !on).collect();
    let mut counted: Vec<String> = used.iter().chain(&own).cloned().collect();
    for t in coming {
        // Two names alike within one terminal stay alike.
        let mut now: BTreeMap<String, Ident> = BTreeMap::new();
        let levels = t.levels.iter_mut().filter_map(|l| l.designation.as_mut());
        for d in std::iter::once(&mut t.designation).chain(levels) {
            if let Some(n) = now.get(d.as_str()) {
                d.clone_from(n);
                continue;
            }
            let mut n = d.clone();
            if (on && whole(d.as_str())) || held.contains(d.as_str()) {
                let next = next_terminal_number(counted.iter().map(String::as_str));
                if let Ok(number) = next.parse() {
                    n = number;
                }
                counted.push(next);
            }
            held.insert(n.as_str().to_owned());
            now.insert(d.as_str().to_owned(), n.clone());
            *d = n;
        }
    }
}

/// Whether `terminal` has a wire that is drawn on the segment of its strip `strip` alone: no symbol of its own.
fn drawn_by_segment_alone(tx: &TxBuilder<'_>, terminal: Id<Device>, strip: Id<Device>) -> bool {
    let drawn =
        |d: Id<Device>| (tx.functions_of_device(d).into_iter()).any(|f| !tx.reps_of_function(f).is_empty());
    let wired = (tx.functions_of_device(terminal).into_iter())
        .flat_map(|f| tx.connections_of_function(f))
        .filter_map(|c| tx.get::<Connection>(c))
        .any(|c| !matches!(c.kind, ConnectionKind::Bridge(_)));
    wired && !drawn(terminal) && drawn(strip)
}

/// The bridge connections that come along with `terminals` to `strip`, each with the group number it has there: the
/// lowest `strip` does not use, one per group. Refused: a bridge that also joins a terminal that stays, by its name.
fn bridges_along(
    tx: &TxBuilder<'_>,
    terminals: &[Id<Device>],
    strip: Id<Device>,
) -> Result<BTreeMap<Id<Connection>, u16>, CmdError> {
    let mut found: BTreeMap<Id<Connection>, (Id<Device>, u16)> = BTreeMap::new();
    for t in terminals {
        let Some(own) = tx
            .get::<Device>(*t)
            .and_then(|d| Some(d.aspects.terminal.as_ref()?.strip))
        else {
            continue;
        };
        for id in (tx.functions_of_device(*t).into_iter()).flat_map(|f| tx.connections_of_function(f)) {
            let Some(conn) = tx.get::<Connection>(id) else {
                continue;
            };
            let ConnectionKind::Bridge(spec) = &conn.kind else {
                continue;
            };
            let stays = [&conn.a, &conn.b].into_iter().any(|e| {
                (e.function().and_then(|f| tx.get::<Function>(f)?.device))
                    .is_none_or(|d| !terminals.contains(&d))
            });
            if stays {
                let q = ew_derive::Q::new(tx.base_model());
                let (label, joined) = named_bridge(&q, own, spec.group).map_or_else(
                    || (spec.group.to_string(), Vec::new()),
                    |(label, g)| {
                        let joined = g.terminals.iter().map(|t| g.designation(&q, *t).into());
                        (label, joined.collect())
                    },
                );
                return tx.reject(text!(
                    "refusal-terminal-strip-bridge",
                    crate::words::device(tx, *t),
                    label,
                    crate::words::and_list(joined),
                    crate::words::device(tx, own)
                ));
            }
            found.insert(id, (own, spec.group));
        }
    }
    let held = bridge_groups(tx, strip);
    let mut free = (1..=u16::MAX).filter(|g| !held.contains_key(g));
    let mut groups: BTreeMap<(Id<Device>, u16), u16> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (id, group) in found {
        let there = match groups.get(&group) {
            Some(g) => *g,
            None => {
                let g =
                    (free.next()).ok_or_else(|| CmdError::internal("a strip has no free bridge group"))?;
                groups.insert(group, g);
                g
            }
        };
        out.insert(id, there);
    }
    Ok(out)
}

/// Removes the strip `strip` where nothing of it is left: no terminal, no symbol, no part or accessory, no place in the
/// cabinet and no device under it. A notice says so, unless the step made the strip itself.
fn drop_emptied_strip(tx: &mut TxBuilder<'_>, strip: Id<Device>) -> Result<(), CmdError> {
    let Some(device) = tx.get::<Device>(strip) else {
        return Ok(());
    };
    let carries = (device.aspects.strip.as_ref()).is_some_and(|s| !s.accessories.is_empty());
    let drawn = (tx.functions_of_device(strip).into_iter()).any(|f| !tx.reps_of_function(f).is_empty());
    // A strip this same step made (a paste's copy) goes whatever it carries: its accessories are the first strip's.
    let key = (Kind::Device, strip.cast());
    let made = tx.inserted().contains(&key);
    if (!made && (carries || !device.parts.is_empty()))
        || drawn
        || !tx.terminals_of_strip(strip).is_empty()
        || !tx.placements_of_device(strip).is_empty()
        || tx.iter::<Device>().iter().any(|d| d.parent == Some(strip))
    {
        return Ok(());
    }
    if !made {
        tx.notice(text!("notice-strip-gone", crate::words::device(tx, strip)));
    }
    tx.delete(key)
}

/// One conductor of `cable.create` and `conductor.add`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConductorSpec {
    /// Core identification ("1", "BK", "A").
    #[schemars(with = "IdentS")]
    pub core: Ident,
    /// Core colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ColourSpec>,
    /// Core cross-section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csa: Option<Csa>,
    /// A shield rather than a core.
    #[serde(default)]
    pub shield: bool,
    /// Twisted pair number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair: Option<u8>,
    /// The drawn connections that become this core, in the same transaction (the Cable form): each a
    /// wire, or a core of any cable, which then leaves its core.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(with = "Vec<UuidS>")]
    pub wires: Vec<Id<Connection>>,
}

/// `cable.create`: a cable device with its conductors (doc 03 §12).
///
/// Creates `Device {tag: {letter, counter, frozen}, parts, function_text, structure, cable}` (no function) and one
/// `Conductor {cable, core, colour, csa, shield, pair}` per spec, in order; the `wires` of a spec become that core, and
/// each page they lie on gets the cable's mark (a wire marker listing them, placed where they run side by side).
///
/// Rejected: two specs with the same core; a listed connection that is neither a wire nor a core, or listed twice.
/// Outcome: the cable device.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CreateCable {
    /// The letter code; default "W".
    #[schemars(with = "IdentS")]
    pub letter: Ident,
    /// An explicit counter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter: Option<u32>,
    /// Part uses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartUse>,
    /// Manual function text.
    #[serde(default, skip_serializing_if = "MlText::is_empty")]
    #[schemars(with = "MlTextS")]
    pub function_text: MlText,
    /// Own structure assignment.
    #[serde(default, skip_serializing_if = "StructureAssignment::is_empty")]
    pub structure: StructureAssignment,
    /// The cable aspect.
    #[serde(default)]
    pub cable: Cable,
    /// The conductors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conductors: Vec<ConductorSpec>,
    /// The library documents to embed first, in the same transaction (`lib/` JSON form): the
    /// cable part and its closure; empty when the project holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
    /// A frozen product designation, set in the creating commit (a tag typed in the Cable form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen_tag: Option<FrozenTag>,
}

/// What a submission with no parameters reads as, and the value of every member it leaves out (`serde(default)` on
/// the struct): letter "W", nothing else.
impl Default for CreateCable {
    fn default() -> CreateCable {
        CreateCable {
            letter: Ident::from_input("W").unwrap_or_else(|_| unreachable!("`W` is an identifier")),
            counter: None,
            parts: Vec::new(),
            function_text: MlText::default(),
            structure: StructureAssignment::default(),
            cable: Cable::default(),
            conductors: Vec::new(),
            copies: Vec::new(),
            frozen_tag: None,
        }
    }
}

impl Command for CreateCable {
    const NAME: &'static str = "cable.create";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        // The copies first, so that the part they bring resolves below.
        embed_closure(Self::NAME, tx, &self.copies)?;
        for part in &self.parts {
            tx.require::<LibCopy<Part>>(part.part.copy)?;
        }
        check_distinct_cores(tx, &self.conductors, &[])?;
        let id: Id<Device> = tx.mint();
        tx.insert(Device {
            id,
            v: 1,
            tag: TagSpec {
                frozen: self.frozen_tag.clone(),
                ..TagSpec::new(self.letter.clone(), self.counter)
            },
            kind: None,
            parent: None,
            position: None,
            structure: self.structure.clone(),
            parts: self.parts.clone(),
            accessory_choices: Vec::new(),
            function_text: self.function_text.clone(),
            process_tag: None,
            tech_data: Default::default(),
            state: Default::default(),
            source_ref: None,
            aspects: DeviceAspects {
                cable: Some(self.cable.clone()),
                ..DeviceAspects::default()
            },
            gland: None,
            duty: None,
            extra: Extra::new(),
        })?;
        insert_conductors(tx, id, &self.conductors)?;
        Ok(Outcome::primary((Kind::Device, id.cast())))
    }
}

/// `cable.delete`: removes a cable designation from its wires without deleting the wires.
///
/// Converts all `ConnectionKind::Core` connections of the cable back to `ConnectionKind::Wire` (keeping their
/// endpoints, routes, overrides and wire numbers), clears any bus cable reference to the cable, deletes the cable's
/// `Conductor` records and any cable-only wire-marker `PageItem`s, and deletes the cable `Device` in one undoable
/// transaction.
///
/// Rejected: the device does not exist or has no cable aspect. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteCable {
    /// The cable device to remove.
    #[schemars(with = "UuidS")]
    pub cable: Id<Device>,
}

impl Command for DeleteCable {
    const NAME: &'static str = "cable.delete";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let device = tx.require::<Device>(self.cable)?;
        if device.aspects.cable.is_none() {
            return tx.reject(text!(
                "refusal-cable-delete-not-cable",
                crate::words::device(tx, self.cable)
            ));
        }
        let conductors = tx.conductors_of_cable(self.cable);
        let conductor_set: BTreeSet<Id<Conductor>> = conductors.iter().copied().collect();
        let mut affected = Vec::new();
        for conn in tx.iter::<Connection>() {
            match &conn.kind {
                ConnectionKind::Core(k) if conductor_set.contains(k) => {
                    tx.update::<Connection>(conn.id, |c| c.kind = ConnectionKind::Wire)?;
                    affected.push(conn.id);
                }
                ConnectionKind::Bus(b) if b.cable == Some(self.cable) => {
                    tx.update::<Connection>(conn.id, |c| {
                        if let ConnectionKind::Bus(bus) = &mut c.kind {
                            bus.cable = None;
                        }
                    })?;
                    affected.push(conn.id);
                }
                _ => {}
            }
        }
        if !affected.is_empty() {
            crate::commands::cable_mark::follow_kinds(tx, &affected)?;
        }
        let mut keys: Vec<ew_model::AnyKey> = conductors
            .into_iter()
            .map(|c| (Kind::Conductor, c.cast()))
            .collect();
        keys.push((Kind::Device, self.cable.cast()));
        tx.delete_many(&keys)?;
        Ok(Outcome::default())
    }
}

/// `conductor.add`: conductors of an existing cable; the `wires` of a spec become that core and join the cable's mark on
/// their page (or get one, as `cable.create`'s do). Rejected: the device has no cable aspect; a core already used in
/// the cable or twice in the list; a listed connection that is neither a wire nor a core, or listed twice. Outcome: the
/// first new conductor.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddConductors {
    /// The cable device.
    #[schemars(with = "UuidS")]
    pub cable: Id<Device>,
    /// The conductors, at least one.
    pub conductors: Vec<ConductorSpec>,
}

impl Command for AddConductors {
    const NAME: &'static str = "conductor.add";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let device = tx.require::<Device>(self.cable)?;
        if device.aspects.cable.is_none() {
            return tx.reject(text!("refusal-conductor-not-cable"));
        }
        if self.conductors.is_empty() {
            return tx.reject(text!("refusal-conductor-add-none"));
        }
        let existing: Vec<Ident> = tx
            .conductors_of_cable(self.cable)
            .into_iter()
            .filter_map(|c| tx.get::<Conductor>(c).map(|c| c.core.clone()))
            .collect();
        check_distinct_cores(tx, &self.conductors, &existing)?;
        let first = insert_conductors(tx, self.cable, &self.conductors)?;
        Ok(Outcome {
            primary: first.map(|c| (Kind::Conductor, c.cast())),
            counts: None,
            notices: Vec::new(),
        })
    }
}

/// A cable given a cable part takes its cores from the part: their number, designations, cross-sections and
/// colours. A conductor whose core the part names keeps it; the other conductors that carry wires take the part's
/// other cores by their kind (`CorePlace`: shield to shield, PE to green-yellow, others to non-PE cores;
/// [`ew_derive::core_needs`], [`ew_derive::cable_room`]); the conductors left without a core of the part and without
/// wires go, and the part's cores no conductor took are added. Nothing happens for a device without a cable aspect or
/// a part that is no cable part with cores. Rejected when any wired conductor has no place in the part (`room.short`),
/// with the same reason as the part dialog. The one rule, with one caller: `cable_cores::take`.
pub(crate) fn cores_from_part(
    tx: &mut TxBuilder<'_>,
    cable: Id<Device>,
    part: &ew_schema::PartRef,
) -> Result<(), CmdError> {
    if tx.get::<Device>(cable).is_none_or(|d| d.aspects.cable.is_none()) {
        return Ok(());
    }
    let Some(copy) = tx.get::<LibCopy<Part>>(part.copy) else {
        return Ok(());
    };
    let cores = &copy.item.sections.cable_cores;
    if copy.item.kind != ew_schema::PartKind::Cable || cores.is_empty() {
        return Ok(());
    }
    let (conductors, wired, room) = wires_room(tx, cable, part, &copy)?;
    let (in_use, spare): (Vec<_>, Vec<_>) = conductors.iter().partition(|c| wired.contains(&c.id));
    let mut taken = vec![false; cores.len()];
    let mut given: Vec<(Id<Conductor>, usize)> = Vec::new();
    for (c, i) in in_use.iter().zip(&room) {
        if let Some(i) = *i {
            taken[i] = true;
            given.push((c.id, i));
        }
    }
    for c in spare {
        if let Some(i) = (0..cores.len()).find(|&i| !taken[i] && cores[i].core == c.core) {
            taken[i] = true;
            given.push((c.id, i));
        }
    }
    for c in conductors
        .iter()
        .filter(|c| !given.iter().any(|(g, _)| *g == c.id))
    {
        tx.delete((Kind::Conductor, c.id.cast()))?;
    }
    for (c, i) in given {
        let k = &cores[i];
        tx.update::<Conductor>(c, |r| {
            r.core = k.core.clone();
            r.colour = k.colour.clone();
            r.csa = k.csa.clone();
            r.shield = k.shield;
            r.pair = k.pair;
        })?;
    }
    for k in cores.iter().zip(&taken).filter(|(_, t)| !**t).map(|(k, _)| k) {
        let id: Id<Conductor> = tx.mint();
        tx.insert(Conductor {
            id,
            v: 1,
            cable,
            core: k.core.clone(),
            colour: k.colour.clone(),
            csa: k.csa.clone(),
            shield: k.shield,
            pair: k.pair,
            source_ref: None,
            extra: Extra::new(),
        })?;
    }
    Ok(())
}

/// A cable's conductors in core order, those of them with wires, and the core of a part each of the wired takes.
pub(crate) type WiresRoom = (Vec<Arc<Conductor>>, BTreeSet<Id<Conductor>>, Vec<Option<usize>>);

/// How `cable`'s wires fit the cores of the part `copy`, by the cores they are on now: the count the part dialog and
/// the Cable form grey a part by ([`ew_derive::core_needs`], [`ew_derive::cable_room`]). Rejected where a wire has
/// no place in `copy`.
pub(crate) fn wires_room(
    tx: &mut TxBuilder<'_>,
    cable: Id<Device>,
    part: &ew_schema::PartRef,
    copy: &LibCopy<Part>,
) -> Result<WiresRoom, CmdError> {
    let mut conductors: Vec<Arc<Conductor>> = tx
        .conductors_of_cable(cable)
        .into_iter()
        .filter_map(|c| tx.get::<Conductor>(c))
        .collect();
    conductors.sort_by(|a, b| a.core.natural_cmp(&b.core));
    let mut wired_by_cond: BTreeMap<Id<Conductor>, Vec<Id<Connection>>> = BTreeMap::new();
    for c in tx.iter::<Connection>() {
        if let ConnectionKind::Core(k) = c.kind {
            wired_by_cond.entry(k).or_default().push(c.id);
        }
    }
    let entries: Vec<(&[Id<Connection>], Option<&str>)> = (conductors.iter())
        .filter_map(|c| Some((wired_by_cond.get(&c.id)?.as_slice(), Some(c.core.as_str()))))
        .collect();
    let model = tx.planning_model()?;
    let q = ew_derive::Q::new(model);
    let needs = ew_derive::core_needs(&q, &entries);
    let room = ew_derive::cable_room(&copy.item.sections.cable_cores, &needs);
    if room.short == Some(ew_derive::CableShort::ShieldFree) {
        // Which wire is the shield's is the person's to say, and the Cable form asks it.
        return tx.reject(text!(
            "refusal-cable-part-shield-free",
            crate::words::device(tx, cable),
            crate::words::part_use(tx, part)
        ));
    }
    if let Some(short) = room.short {
        return tx.reject(text!(
            "refusal-cable-part-misfit",
            crate::words::device(tx, cable),
            crate::words::part_use(tx, part),
            short.text()
        ));
    }
    Ok((conductors, wired_by_cond.into_keys().collect(), room.given))
}

/// Rejects a core that is used twice in `specs` or already in `existing`.
fn check_distinct_cores(
    tx: &TxBuilder<'_>,
    specs: &[ConductorSpec],
    existing: &[Ident],
) -> Result<(), CmdError> {
    let mut seen: BTreeSet<&Ident> = existing.iter().collect();
    for spec in specs {
        if !seen.insert(&spec.core) {
            return tx.reject(text!("refusal-conductor-core-used", spec.core.as_str()));
        }
    }
    Ok(())
}

/// Inserts one conductor of `cable` per spec, in order, and makes each spec's `wires` that core; returns the first
/// new one.
fn insert_conductors(
    tx: &mut TxBuilder<'_>,
    cable: Id<Device>,
    specs: &[ConductorSpec],
) -> Result<Option<Id<Conductor>>, CmdError> {
    let mut listed = BTreeSet::new();
    for wire in specs.iter().flat_map(|s| &s.wires) {
        let conn = tx.require::<Connection>(*wire)?;
        if !matches!(conn.kind, ConnectionKind::Wire | ConnectionKind::Core(_)) {
            return tx.reject(text!("refusal-conductor-wire-kind"));
        }
        if !listed.insert(*wire) {
            return tx.reject(text!("refusal-conductor-wire-twice"));
        }
    }
    let mut first = None;
    for spec in specs {
        let id: Id<Conductor> = tx.mint();
        tx.insert(Conductor {
            id,
            v: 1,
            cable,
            core: spec.core.clone(),
            colour: spec.colour.clone(),
            csa: spec.csa.clone(),
            shield: spec.shield,
            pair: spec.pair,
            source_ref: None,
            extra: Extra::new(),
        })?;
        for wire in &spec.wires {
            tx.update::<Connection>(*wire, |c| c.kind = ConnectionKind::Core(id))?;
        }
        first.get_or_insert(id);
    }
    // Wires made cores get the cable's mark on their pages at once.
    let wires: Vec<Id<Connection>> = specs.iter().flat_map(|s| s.wires.iter().copied()).collect();
    if !wires.is_empty() {
        crate::commands::cable_mark::mark_cores(tx, cable, &wires)?;
    }
    Ok(first)
}
