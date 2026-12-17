// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser N-FL-1 `valve_functions` (doc 06 §3.2 row 1, doc 11 §4.2, FR-FLU-003): a valve's functions
//! follow its valve part.
//!
//! - **Trigger.** A device of the transaction that has a **valve part** (the first part use whose copy has a fluid
//!   section with solenoids, `ew_derive::valve_solenoids`) and is new or had another valve part, or none, before the
//!   transaction: an accessory part added or a quantity changed leaves its functions alone. A part without a fluid
//!   section changes nothing.
//! - **The template.** The valve part's `function_template`: its valve entry is the first on a FnDef of contact kind
//!   `valve`; its coil entries are those on a FnDef of contact kind `coil`, the k-th being solenoid k of
//!   `fluid.solenoids`. Every entry's FnDef copy must be embedded (else the transaction is refused, as
//!   part-first placement refuses it).
//! - **Effect.** (a) A device without a function on a FnDef of contact kind `valve` gets one from the valve entry; (b)
//!   each coil entry without its function gets one; a new function has the ID `v5(device, template_index)` (ADR-0004
//!   amendment 2), or, when that ID is a kept record, `v5(that ID, template_index)` and so on, the entry's role (auxiliary when the device already has a main function, EW-INV-002) and its index
//!   as `template_entry`; an internal coil whose solenoid differs from its FnDef CP's designation gets a designation
//!   override on that CP. (c) A coil function of the device that is no entry of the valve part's template (the old
//!   part's, after a part change) is removed; a channel bound to it is unbound with the notice `solenoid <s> of <valve>
//!   went with the old part; <channel> is unbound`, unless N2 binds the channel again in the same step. (d) A valve
//!   part whose valve entry names another FnDef **replaces the valve function's definition in place**: the
//!   function keeps its ID, its representations and its role; every CP is matched by designation to the new FnDef's
//!   CP, and the connections, closures and medium definitions at a CP follow it to the new index; those at a port the
//!   new valve lacks are deleted, each listed in a notice; of two old ports with one designation, which become one new
//!   port, the first (by index) keeps its override and its medium definition and the other's go, with a notice. Each
//!   representation is drawn in its place with the symbol that draws the new FnDef, as the part normaliser chooses
//!   and redraws it (`part_functions::symbol_for`, `part_functions::redraw`); where none does, it keeps its graphics,
//!   a symbol CP that draws a CP at another index than the new FnDef's gets a pin-map entry to it, and a notice says
//!   it is still drawn as before. A valve on a position of a terminal is then seated as the positions table seats it
//!   (`valve_terminal::seat_with_room`): a wider valve widens its cell and the valves to its right move with their
//!   tubes; where its part then leaves its page, EW-FL-021 says so (doc 11 §3.2, *A terminal over several pages*).
//!   The preview of the part change (`Engine::preview`) shows the notices before the commit.
//! - **Entries and functions.** A coil function is the function of an entry when its `template_entry` names that entry
//!   and its FnDef is the entry's; the others then take, in ID order, the first entry left with their FnDef.
//!
//! Idempotent: after a run every entry has its function and no coil function is left over. Notices name records in
//! words.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_mltext::Ident;
use ew_schema::{
    Connection, ContactKind, CpOverride, Device, Endpoint, Extra, FnDef, FnRole, Function, FunctionKind,
    KeyedList, Kind, LibCopy, MediumDef, Page, Part, PinMapEntry, Representation, SymbolDef, TemplateFn,
};

use crate::error::CmdError;
use crate::geometry::{RepCp, rep_cps};
use crate::normalise::Normaliser;
use crate::normalise::part_functions::{redraw, symbol_for};
use crate::tx::TxBuilder;
use crate::words;

/// The most derived IDs a new function tries past `v5(device, entry)` before the transaction is refused.
const FRESH_TRIES: usize = 8;

/// A representation of a replaced valve function: itself, the symbol that draws the new FnDef (`None` where none does)
/// and where its CPs stand before.
type Drawn = (std::sync::Arc<Representation>, Option<Id<SymbolDef>>, Vec<RepCp>);

/// Normaliser N-FL-1.
#[derive(Clone, Copy, Debug, Default)]
pub struct ValveFunctions;

/// The valve part of a device: the copy of its first part use that has a fluid section with solenoids.
pub(crate) fn valve_part(tx: &TxBuilder<'_>, dev: &Device) -> Option<std::sync::Arc<LibCopy<Part>>> {
    dev.parts
        .iter()
        .filter_map(|u| tx.get::<LibCopy<Part>>(u.part.copy))
        .find(|c| ew_derive::valve_solenoids(&c.item).is_some())
}

/// Whether a device of the transaction is new or had another valve part (or none) before it.
fn valve_part_changed(tx: &TxBuilder<'_>, dev: &Device, part: Id<Part>) -> bool {
    tx.base_row(&(Kind::Device, dev.id.cast()))
        .and_then(|r| r.get::<Device>().cloned())
        .is_none_or(|b| valve_part(tx, &b).map(|c| c.id) != Some(part))
}

/// The designation that a coil function's first non-physical CP prints: its override, else the FnDef CP's.
fn coil_solenoid(def: &FnDef, func: &Function) -> Option<Ident> {
    let cp = def.cps.iter().find(|c| !c.physical)?;
    let over = func
        .cp_overrides
        .iter()
        .find(|o| o.idx == cp.idx)
        .and_then(|o| o.designation.clone());
    Some(over.unwrap_or_else(|| cp.designation.clone()))
}

impl Normaliser for ValveFunctions {
    fn id(&self) -> &'static str {
        "valve_functions"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut changed = false;
        // The modules or terminals whose valve on a position was replaced: seated again once every device follows.
        let mut seat: BTreeSet<Id<Device>> = BTreeSet::new();
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            let Some(part) = valve_part(tx, &dev) else {
                continue; // no valve part: nothing changes
            };
            if !valve_part_changed(tx, &dev, part.id) {
                continue;
            }
            let (followed, replaced) = follow_part(tx, &dev, &part)?;
            changed |= followed;
            if replaced
                && dev.position.is_some()
                && let Some(parent) = dev.parent
            {
                seat.insert(parent);
            }
        }
        for parent in seat {
            crate::commands::valve_terminal::seat_with_room(tx, parent, None)?;
        }
        Ok(changed)
    }
}

/// One device's functions made to follow its valve part: whether anything changed, and whether its valve function was
/// replaced (d).
fn follow_part(tx: &mut TxBuilder<'_>, dev: &Device, part: &LibCopy<Part>) -> Result<(bool, bool), CmdError> {
    let solenoids = ew_derive::valve_solenoids(&part.item)
        .unwrap_or_default()
        .to_vec();
    let number = part.item.part_number.as_str().to_owned();
    // (entry index, FnDef copy, contact kind, main)
    let mut entries: Vec<(usize, Id<FnDef>, ContactKind, bool)> = Vec::new();
    for (i, e) in part.item.function_template.iter().enumerate() {
        let def: Id<FnDef> = ew_ids::v5::lib_copy_id(e.fndef.library.as_uuid(), e.fndef.item.as_uuid());
        let Some(copy) = tx.get::<LibCopy<FnDef>>(def) else {
            return tx.reject(text!("refusal-part-entry-fndef-missing", i.to_string(), number));
        };
        entries.push((i, def, copy.item.contact_kind.clone(), e.main));
    }
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    // (function, FnDef copy, contact kind)
    let mut held: Vec<(std::sync::Arc<Function>, std::sync::Arc<LibCopy<FnDef>>)> = Vec::new();
    for f in functions {
        if let Some(func) = tx.get::<Function>(f)
            && let Some(def) = tx.get::<LibCopy<FnDef>>(func.def)
        {
            held.push((func, def));
        }
    }
    let mut has_main = held.iter().any(|(f, _)| f.role == FnRole::Main);
    let mut changed = false;
    let mut replaced = false;
    // The device is named in a notice as the transaction leaves it (`TxBuilder::notice_naming`), a refusal now.
    let device = dev.id;

    // (a) and (d): the valve function
    let valve_entry = entries.iter().find(|e| e.2 == ContactKind::Valve);
    let valves: Vec<&Id<FnDef>> = held
        .iter()
        .filter(|(_, d)| d.item.contact_kind == ContactKind::Valve)
        .map(|(f, _)| &f.def)
        .collect();
    let mut create: Vec<(usize, Id<FnDef>, bool, Option<Ident>)> = Vec::new();
    if let Some((i, def, _, main)) = valve_entry {
        if valves.is_empty() {
            create.push((*i, *def, *main, None));
        } else if !valves.contains(&def) {
            let old: Vec<std::sync::Arc<Function>> = held
                .iter()
                .filter(|(_, d)| d.item.contact_kind == ContactKind::Valve)
                .map(|(f, _)| f.clone())
                .collect();
            for f in old {
                replace_valve(tx, &f, (*def, &part.item.function_template[*i]), device)?;
            }
            changed = true;
            replaced = true;
        }
    }

    // (b) and (c): the coil functions against the coil entries
    let coil_entries: Vec<(usize, Id<FnDef>, bool)> = entries
        .iter()
        .filter(|e| e.2 == ContactKind::Coil)
        .map(|e| (e.0, e.1, e.3))
        .collect();
    let coils: Vec<&(std::sync::Arc<Function>, std::sync::Arc<LibCopy<FnDef>>)> = held
        .iter()
        .filter(|(_, d)| d.item.contact_kind == ContactKind::Coil)
        .collect();
    let mut claimed: BTreeSet<usize> = BTreeSet::new();
    let mut matched: BTreeSet<Id<Function>> = BTreeSet::new();
    for (f, _) in &coils {
        if let Some((i, _, _)) = coil_entries
            .iter()
            .find(|(i, def, _)| f.template_entry.map(usize::from) == Some(*i) && *def == f.def)
            && claimed.insert(*i)
        {
            matched.insert(f.id);
        }
    }
    for (f, _) in &coils {
        if matched.contains(&f.id) {
            continue;
        }
        if let Some((i, _, _)) = coil_entries
            .iter()
            .find(|(i, def, _)| !claimed.contains(i) && *def == f.def)
        {
            claimed.insert(*i);
            matched.insert(f.id);
        }
    }
    for (k, (i, def, main)) in coil_entries.iter().enumerate() {
        if !claimed.contains(i) {
            create.push((*i, *def, *main, solenoids.get(k).cloned()));
        }
    }
    for (f, def) in &coils {
        if matched.contains(&f.id) {
            continue;
        }
        let solenoid = coil_solenoid(&def.item, f)
            .map(|s| s.as_str().to_owned())
            .unwrap_or_default();
        let mut bound: Vec<Id<ew_schema::Channel>> = def
            .item
            .cps
            .iter()
            .flat_map(|cp| tx.channels_at_cp(f.id, cp.idx))
            .collect();
        bound.sort();
        bound.dedup();
        for c in &bound {
            tx.update::<ew_schema::Channel>(*c, |c| c.binding = None)?;
        }
        if f.role == FnRole::Main {
            has_main = false;
        }
        tx.delete((Kind::Function, f.id.cast()))?;
        // N2 may bind the new coil to the same channel in this step; the notice then goes.
        for id in bound {
            let solenoid = solenoid.clone();
            tx.notice_while_unbound(id, move |tx| {
                text!(
                    "notice-valve-solenoid-gone",
                    solenoid.clone(),
                    words::device(tx, device),
                    words::channel(tx, id)
                )
            });
        }
        changed = true;
    }

    create.sort_by_key(|c| c.0);
    for (i, def, main, solenoid) in create {
        let copy = tx.require::<LibCopy<FnDef>>(def)?;
        let kind = if copy.item.contact_kind == ContactKind::BlackBox {
            FunctionKind::BlackBox
        } else {
            FunctionKind::Normal
        };
        let role = if main && !has_main {
            has_main = true;
            FnRole::Main
        } else {
            FnRole::Aux
        };
        let mut overrides = Vec::new();
        if let (Some(s), Some(cp)) = (solenoid, copy.item.cps.iter().find(|c| !c.physical))
            && cp.designation != s
        {
            overrides.push(CpOverride {
                idx: cp.idx,
                designation: Some(s),
                alias: None,
                description: None,
                unused: false,
                closure: None,
                extra: Extra::new(),
            });
        }
        // The ID `v5(device, entry)`; when that is a kept record (the old part's valve function at another
        // entry), `v5` of it and the entry again, until a free one.
        let index = u32::try_from(i).unwrap_or(u32::MAX);
        let mut id: Id<Function> = ew_ids::v5::template_function_id(dev.id, index);
        for _ in 0..FRESH_TRIES {
            if !tx.exists::<Function>(id) {
                break;
            }
            id = ew_ids::v5::template_function_id(id.cast::<Device>(), index);
        }
        if tx.exists::<Function>(id) {
            return tx.reject(text!(
                "refusal-valve-functions-no-id",
                words::device(tx, device),
                number
            ));
        }
        tx.insert(Function {
            id,
            v: 1,
            device: Some(dev.id),
            def,
            role,
            kind,
            cp_overrides: KeyedList::from_vec(overrides).expect("one override"),
            source_ref: None,
            template_entry: u16::try_from(i).ok(),
            bus_port: None,
            added: None,
            extra: Extra::new(),
        })?;
        changed = true;
    }
    Ok((changed, replaced))
}

/// N-FL-1 (d): the valve function `f` takes the FnDef `def` of the valve part's template entry `entry` in place; its
/// CPs follow by designation, and each of its representations is drawn with the symbol that draws the new FnDef.
fn replace_valve(
    tx: &mut TxBuilder<'_>,
    f: &Function,
    (def, entry): (Id<FnDef>, &TemplateFn),
    device: Id<Device>,
) -> Result<(), CmdError> {
    let old_def = tx.require::<LibCopy<FnDef>>(f.def)?;
    let new_def = tx.require::<LibCopy<FnDef>>(def)?;
    // Each representation with the symbol the part normaliser would draw the new FnDef with, and where its CPs stand
    // now; `None` where none draws it (or it draws several functions): it keeps its graphics.
    let mut drawn: Vec<Drawn> = Vec::new();
    for r in tx.reps_of_function(f.id) {
        let Some(rep) = tx.get::<Representation>(r) else {
            continue;
        };
        let grid = tx.require::<Page>(rep.page)?.grid;
        let symbol = (rep.functions.len() == 1)
            .then(|| symbol_for(tx, entry, def, &rep.rep_type, grid))
            .flatten();
        let before = rep_cps(tx, &rep);
        drawn.push((rep, symbol, before));
    }
    // Old CP index -> new CP index, by the FnDef designation.
    let map = |idx: u16| -> Option<u16> {
        let d = &old_def.item.cps.iter().find(|c| c.idx == idx)?.designation;
        new_def
            .item
            .cps
            .iter()
            .find(|c| &c.designation == d)
            .map(|c| c.idx)
    };
    let designation = |idx: u16| {
        old_def
            .item
            .cps
            .iter()
            .find(|c| c.idx == idx)
            .map(|c| c.designation.as_str().to_owned())
            .unwrap_or_default()
    };
    // Connections.
    let mut lines = tx.connections_of_function(f.id);
    lines.sort();
    lines.dedup();
    let mut dropped: Vec<String> = Vec::new();
    for c in lines {
        let Some(conn) = tx.get::<Connection>(c) else {
            continue;
        };
        let follow = |e: &Endpoint| match e {
            Endpoint::Cp(g, idx) if *g == f.id => map(*idx).map(|n| Endpoint::Cp(*g, n)),
            other => Some(other.clone()),
        };
        match (follow(&conn.a), follow(&conn.b)) {
            (Some(a), Some(b)) => {
                if a != conn.a || b != conn.b {
                    tx.update::<Connection>(c, |x| {
                        x.a = a;
                        x.b = b;
                    })?;
                }
            }
            _ => {
                let port = [&conn.a, &conn.b]
                    .into_iter()
                    .find_map(|e| match e {
                        Endpoint::Cp(g, idx) if *g == f.id && map(*idx).is_none() => Some(designation(*idx)),
                        _ => None,
                    })
                    .unwrap_or_default();
                tx.delete((Kind::Connection, c.cast()))?;
                dropped.push(port);
            }
        }
    }
    // Medium definitions.
    let defs: Vec<std::sync::Arc<MediumDef>> = tx
        .iter::<MediumDef>()
        .into_iter()
        .filter(|d| matches!(d.at, Endpoint::Cp(g, _) if g == f.id))
        .collect();
    let mut defs: Vec<(u16, std::sync::Arc<MediumDef>)> = defs
        .into_iter()
        .filter_map(|d| match d.at {
            Endpoint::Cp(_, idx) => Some((idx, d)),
            _ => None,
        })
        .collect();
    defs.sort_by_key(|(idx, d)| (*idx, d.id));
    let mut defined: BTreeSet<u16> = BTreeSet::new();
    // Each notice worded with the device's tag ([`TxBuilder::notice_naming`]).
    let mut notices: Vec<Box<dyn Fn(ew_l10n::TextArg) -> ew_l10n::Text>> = Vec::new();
    for (idx, d) in defs {
        match map(idx) {
            // Two old ports of one designation become one new port: it keeps one definition (FI-04).
            Some(n) if !defined.insert(n) => {
                tx.delete((Kind::MediumDef, d.id.cast()))?;
                let port = designation(idx);
                notices.push(Box::new(move |name| {
                    text!("notice-valve-second-definition", port.clone(), name)
                }));
            }
            Some(n) if n != idx => tx.update::<MediumDef>(d.id, |x| x.at = Endpoint::Cp(f.id, n))?,
            Some(_) => {}
            None => {
                tx.delete((Kind::MediumDef, d.id.cast()))?;
                let port = designation(idx);
                notices.push(Box::new(move |name| {
                    text!("notice-valve-definition-gone", port.clone(), name)
                }));
            }
        }
    }
    // A representation that keeps its graphics: a symbol CP drawing a CP at another index gets a pin-map entry, and a
    // notice says it is still drawn as before.
    for (rep, _, _) in drawn.iter().filter(|(_, s, _)| s.is_none()) {
        let r = rep.id;
        let page = words::page(tx, rep.page);
        tx.notice_naming(device, move |name| {
            text!("notice-part-drawing-kept-symbol", name, page.clone())
        });
        let Some(symbol) = tx.get::<LibCopy<SymbolDef>>(rep.symbol) else {
            continue;
        };
        let mut pins: Vec<PinMapEntry> = rep.pin_map.iter().cloned().collect();
        for s in symbol.item.cps.iter() {
            if pins.iter().any(|p| p.symbol_cp == s.idx) {
                continue;
            }
            if let Some(n) = map(s.fn_cp).filter(|n| *n != s.fn_cp) {
                pins.push(PinMapEntry {
                    symbol_cp: s.idx,
                    function: f.id,
                    idx: n,
                    extra: Extra::new(),
                });
            }
        }
        for p in pins.iter_mut().filter(|p| p.function == f.id) {
            if let Some(n) = map(p.idx) {
                p.idx = n;
            }
        }
        let pins = KeyedList::from_vec(pins).expect("one entry per symbol CP");
        if pins != rep.pin_map {
            tx.update::<Representation>(r, |x| x.pin_map = pins)?;
        }
    }
    // The function: its definition, its overrides of ports that remain, the first of two that become one port.
    let mut overrides: KeyedList<CpOverride> = KeyedList::default();
    for o in f.cp_overrides.iter() {
        let port = designation(o.idx);
        match map(o.idx) {
            Some(n) if overrides.get(&n).is_some() => {
                notices.push(Box::new(move |name| {
                    text!("notice-valve-second-settings", port.clone(), name)
                }));
            }
            Some(n) => {
                overrides.insert(CpOverride { idx: n, ..o.clone() });
            }
            None if o.closure.is_some() => {
                notices.push(Box::new(move |name| {
                    text!("notice-valve-closure-gone", port.clone(), name)
                }));
            }
            None => {}
        }
    }
    tx.update::<Function>(f.id, |x| {
        x.def = def;
        x.cp_overrides = overrides;
    })?;
    // A representation that a symbol of the new FnDef draws: redrawn in its place, as the part normaliser redraws.
    for (rep, symbol, before) in drawn {
        if let Some(symbol) = symbol {
            redraw(tx, &rep, symbol, &before, |g, i| {
                if g == f.id { map(i) } else { Some(i) }
            })?;
        }
    }
    for port in dropped {
        tx.notice_naming(device, move |name| {
            text!("notice-valve-line-gone", port.clone(), name)
        });
    }
    for n in notices {
        tx.notice_naming(device, n);
    }
    Ok(())
}
