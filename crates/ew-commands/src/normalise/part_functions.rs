// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_functions` (doc 07 §5.11): a device is drawn as its part draws it, whichever way the part came to
//! be drawn otherwise, in the same step: its part replaced by one drawn otherwise (`part.assign`, `fields.set` of
//! `parts`), or the copy it uses changed to draw otherwise (`library.update`, Save of a
//! part in Parts, `part.edit_copy`).
//!
//! - **Trigger.** (a) A device of the transaction whose `parts` differ from the base snapshot where, within one group of
//!   part uses (the device's own, or one added part by its number, `PartUse.added`), one part copy left and one joined
//!   (a replacement, as `part_placements` reads it); (b) a part copy of the transaction whose function template differs
//!   from the base snapshot, for each device that uses it. In both the new part has a function template, and the device
//!   has no valve part (N-FL-1 `valve_functions` makes a valve's functions follow its part).
//! - **Which functions.** Each normal function of the device that followed an entry of the old part in the base
//!   snapshot (`ew_schema::template_entry_of_function`) and that no part use of the device follows now; a replacement
//!   takes only the functions of its own group (a replaced own part never touches an added part's functions, a replaced
//!   added part never the main function). Where the new part is a version of the old (its copy changed, one of
//!   its maker and number), a function follows its piece as `ew_derive::part_lay::pairs` pairs them. Of another part,
//!   and for a piece that pairs with none, the main function follows the new part's main entry, another own one the
//!   entry at its own index where that entry is no main entry, a function of an added part the entry at its own index
//!   whatever its main flag ([`entry_after`]). A function the new part has no such entry for, or whose entry is a black
//!   box, stays as it is.
//! - **Effect.** The function takes the entry's FnDef and index (`def`, `template_entry`); one that keeps its FnDef takes
//!   the index alone. Its CPs are matched by the
//!   name its part gives each (ASCII case-insensitive; a rename on the device belongs to the pin,
//!   `ew_derive::base_cp_designation`) with the CPs the entry gives it (`TemplateFn::function_cps`), between two versions
//!   of a part also by the pin's index where it was renamed (`ew_derive::part_lay::follow_ends`), and what is attached at a CP (connections, potential definitions, bonds, channel bindings) follows it to its new index
//!   (`apply_remap`); its CP overrides follow too, those of a CP the new part lacks go, a rename among them with a
//!   notice.
//! - **An added part that leaves** the device (its number gone from `parts`, by `fields.set`, `part.assign`
//!   `replace_all` or Remove part) takes its functions along where none is drawn or wired; one that is, refuses the step
//!   in words. Its placements go with it, each with a notice. Each representation of the
//!   function takes the entry's own symbol where it names one the project holds, else the held symbol that draws the
//!   FnDef with the representation's type on its page's grid (the first by key, then by ID), variant 0, no pin map,
//!   and the text overrides of the slots the new symbol still has; the wires at a CP the new drawing moves follow it
//!   (`follow_moved_cps`).
//! - **Kept, with a notice** that says why the device is still drawn as before: a replaced part's function with
//!   something attached at a pin whose designation the new part lacks (the part dialog offers such a part as one that
//!   cannot stand there, doc 07 §4.3); a function with a representation no held symbol can draw, or one that draws
//!   several functions.
//! - **Refused**: a changed copy whose new drawing lacks a pin with something attached, in the words of
//!   `library.update` (an update is one step over every device that uses the copy; `library.update` and
//!   `part.edit_copy` refuse it already, by [`lacking`], before anything moves); a replacement by a part that follows
//!   the function with the same FnDef, whose CPs then follow the part by the CP derivation alone, so that something
//!   attached at a pin the new part lacks would be left on no pin.
//!
//! **The first part of a device** (doc 07 §3.3 rule 3, [`take_entries`]): a device drawn or imported before it had a
//! part, or whose functions followed none of its old part's entries, gets one. Each of its own functions takes the entry
//! of its category and contact kind whose pin names are its own, else the first left; what the part has more is made
//! undrawn, and so offered. Its drawing stays: a representation keeps its symbol, with a pin map where the indices
//! differ. A valve is N-FL-1's; a terminal takes its entry and gets no further function, its levels being its part's.
//!
//! Idempotent: a function that followed follows an entry of a part use of its device, so it is not taken again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_derive::part_lay;
use ew_ids::Id;
use ew_schema::{
    ContactKind, Device, FnDef, FnRole, Function, FunctionKind, KeyedList, Kind, LibCopy, Page, Part,
    PinMapEntry, RepType, Representation, SymbolDef, TemplateFn, template_entry_of_function,
};
use ew_units::{Grid, Pt2};

use crate::commands::added_part::{HeldBy, Hold, function_hold};
use crate::commands::connection::follow_moved_cps;
use crate::commands::library_update::{apply_remap, attached};
use crate::error::CmdError;
use crate::geometry::{rep_cps, rep_cps_checked, sub};
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;
use crate::words;

/// Normaliser `part_functions`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PartFunctions;

impl Normaliser for PartFunctions {
    fn id(&self) -> &'static str {
        "part_functions"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut changed = false;
        // (a) A part replaced by another.
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            let Some(before) = tx.base_row(&key).and_then(|r| r.get::<Device>().cloned()) else {
                continue;
            };
            changed |= drop_left_added(tx, &before, &dev)?;
            // Per group of part uses: the device's own ones, and each added part by its number.
            let groups: BTreeSet<Option<u16>> = before.parts.iter().map(|u| u.added).collect();
            for group in groups {
                let copies = |d: &Device| -> BTreeSet<Id<Part>> {
                    (d.parts.iter())
                        .filter(|u| u.added == group)
                        .map(|u| u.part.copy)
                        .collect()
                };
                let (was, now) = (copies(&before), copies(&dev));
                let (left, joined): (Vec<_>, Vec<_>) = (
                    was.difference(&now).copied().collect(),
                    now.difference(&was).copied().collect(),
                );
                let ([left], [joined]) = (left.as_slice(), joined.as_slice()) else {
                    continue;
                };
                let (Some(old), Some(new)) =
                    (tx.get::<LibCopy<Part>>(*left), tx.get::<LibCopy<Part>>(*joined))
                else {
                    continue;
                };
                changed |= follow_device(tx, &dev, Change::Replaced(&old, &new, group))?;
            }
            let own = |d: &Device| d.own_part().map(|u| u.part.copy);
            if own(&dev).is_some() && own(&dev) != own(&before) && !followed_own(tx, &before) {
                changed |= take_entries(tx, &dev)?;
            }
        }
        // (b) A part copy that draws otherwise now.
        for key in tx.changed_of(Kind::Part) {
            let Some(new) = tx.get::<LibCopy<Part>>(key.1.cast()) else {
                continue;
            };
            let Some(old) = tx.base_row(&key).and_then(|r| r.get::<LibCopy<Part>>().cloned()) else {
                continue;
            };
            if old.item.function_template == new.item.function_template {
                continue;
            }
            let mut users: Vec<Arc<Device>> = tx
                .iter::<Device>()
                .into_iter()
                .filter(|d| d.parts.iter().any(|u| u.part.copy == new.id))
                .collect();
            users.sort_by_key(|d| d.id);
            for dev in users {
                changed |= follow_device(tx, &dev, Change::Updated(&old.item, &new))?;
            }
        }
        Ok(changed)
    }
}

/// Whether a function of `before`, a device of the base snapshot, followed an entry of its own part there.
fn followed_own(tx: &TxBuilder<'_>, before: &Device) -> bool {
    let q = ew_derive::Q::new(tx.base_model());
    (q.idx().functions_of_device(before.id))
        .filter_map(|f| q.functions().get(f))
        .filter(|f| group_of(f, &before.parts).is_none())
        .any(|f| followed(tx, &before.parts, f, None).is_some())
}

/// The names function `f` of definition `def` prints at its connection points before the transaction, each with its
/// index; those of its definition where the transaction made it.
fn printed(tx: &TxBuilder<'_>, f: &Function, def: &FnDef) -> Vec<(u16, String)> {
    let q = ew_derive::Q::new(tx.base_model());
    let before = q.get::<ew_derive::FunctionCps>(f.id);
    if q.functions().contains(f.id) {
        (before.iter())
            .map(|c| (c.idx, c.designation.to_string()))
            .collect()
    } else {
        (def.cps.iter())
            .map(|c| (c.idx, c.designation.as_str().to_owned()))
            .collect()
    }
}

/// Device `dev`'s own functions made those of its own part (doc 07 §3.3 rule 3; the module's *The first part of a
/// device*): each that follows no entry takes one, and each entry without a function gets an undrawn one. `part.assign`
/// calls it where the part chosen again is the device's own already. Whether anything changed.
pub(crate) fn take_entries(tx: &mut TxBuilder<'_>, dev: &Device) -> Result<bool, CmdError> {
    let Some(part) = dev.own_part().and_then(|u| tx.get::<LibCopy<Part>>(u.part.copy)) else {
        return Ok(false);
    };
    if dev.aspects.strip.is_some()
        || dev.aspects.cable.is_some()
        || crate::normalise::valve_functions::valve_part(tx, dev).is_some()
    {
        return Ok(false);
    }
    let template = &part.item.function_template;
    let defs: Vec<Option<Arc<LibCopy<FnDef>>>> = (template.iter())
        .map(|t| tx.get::<LibCopy<FnDef>>(entry_def(t)))
        .collect();
    let mut functions: Vec<Arc<Function>> = (tx.functions_of_device(dev.id).into_iter())
        .filter_map(|f| tx.get::<Function>(f))
        .filter(|f| {
            group_of(f, &dev.parts).is_none()
                && matches!(f.kind, FunctionKind::Normal | FunctionKind::BlackBox)
        })
        .collect();
    if !functions.iter().any(|f| f.role == FnRole::Main) {
        return Ok(false);
    }
    functions.sort_by_key(|f| (f.role != FnRole::Main, f.id));
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    // What names its entry already keeps it.
    functions.retain(|f| {
        let at = f.template_entry.map(usize::from);
        let follows = at.filter(|n| template.get(*n).is_some_and(|t| entry_def(t) == f.def));
        follows.is_none_or(|n| !taken.insert(n))
    });
    let mut changed = false;
    for by_name in [true, false] {
        let mut left = Vec::new();
        for f in functions {
            let Some(own) = tx.get::<LibCopy<FnDef>>(f.def) else {
                continue;
            };
            let names = printed(tx, &f, &own.item);
            let of_its_kind = |n: &usize| {
                !taken.contains(n)
                    && defs[*n].as_ref().is_some_and(|d| {
                        let ((a, b, _), (x, y, _)) = (&d.item.category, &own.item.category);
                        a == x && b == y && d.item.contact_kind == own.item.contact_kind
                    })
            };
            let same_names = |n: &usize| {
                let sorted = |v: Vec<(u16, String)>| -> Vec<String> {
                    let mut v: Vec<String> = v.iter().map(|(_, s)| fold(s)).collect();
                    v.sort();
                    v
                };
                defs[*n]
                    .as_ref()
                    .is_some_and(|d| sorted(entry_cps(&part.item, *n, &d.item)) == sorted(names.clone()))
            };
            // The main function the part's main entry, where that is of its kind.
            let mut entries: Vec<usize> = (0..template.len()).filter(of_its_kind).collect();
            entries.sort_by_key(|n| (template[*n].main != (f.role == FnRole::Main), *n));
            let entry = entries.into_iter().find(|n| !by_name || same_names(n));
            match (entry, &entry.and_then(|n| defs[n].clone())) {
                (Some(n), Some(def)) => {
                    taken.insert(n);
                    changed |= take_entry(tx, &f, &names, (&part.item, n), def)?;
                }
                _ => left.push(f),
            }
        }
        functions = left;
    }
    if dev.aspects.terminal.is_some() {
        return Ok(changed);
    }
    for (n, def) in defs.iter().enumerate().filter(|(n, _)| !taken.contains(n)) {
        let Some(def) = def else { continue };
        // A function without a pin of its own (a mark) is drawn, never placed.
        if def.item.is_mark() {
            continue;
        }
        changed |= insert_entry(tx, dev.id, n, def, FnRole::Aux, KeyedList::default())?;
    }
    Ok(changed)
}

/// Function `f`, which prints `names`, made to follow entry `n` of `part` with the FnDef copy `def`: it takes the
/// definition and the index, each connection point its pin of the entry ([`ew_schema::starter::pins_of`]) and what is
/// attached there with it; a rename the entry's own name makes needless goes. A box keeps its definition, whose pins are
/// its own, and so does a function with a point the entry has no pin for. Whether it changed.
fn take_entry(
    tx: &mut TxBuilder<'_>,
    f: &Function,
    names: &[(u16, String)],
    (part, n): (&Part, usize),
    def: &LibCopy<FnDef>,
) -> Result<bool, CmdError> {
    let entry = u16::try_from(n).ok();
    let pins = entry_cps(part, n, &def.item);
    let to: BTreeMap<u16, (u16, String)> = if def.id == f.def {
        pins.iter().map(|p| (p.0, p.clone())).collect()
    } else if def.item.contact_kind == ContactKind::BlackBox {
        return Ok(false);
    } else {
        let points: Vec<&str> = names.iter().map(|(_, s)| s.as_str()).collect();
        let named: Vec<&str> = pins.iter().map(|(_, s)| s.as_str()).collect();
        let contact = matches!(
            def.item.contact_kind,
            ContactKind::No | ContactKind::Nc | ContactKind::Co
        );
        let at = ew_schema::starter::pins_of(&points, &named, contact);
        if at.contains(&None) {
            return Ok(false);
        }
        (names.iter().zip(at))
            .filter_map(|((i, _), k)| Some((*i, pins.get(k?)?.clone())))
            .collect()
    };
    let remap: BTreeMap<(Id<Function>, u16), u16> = (to.iter())
        .filter(|(from, (to, _))| *from != to)
        .map(|(from, (to, _))| ((f.id, *from), *to))
        .collect();
    for r in tx.reps_of_function(f.id) {
        keep_drawing(tx, r, f.id, &|i| to.get(&i).map(|(t, _)| *t))?;
    }
    apply_remap(tx, &remap)?;
    tx.update::<Function>(f.id, |x| {
        x.def = def.id;
        x.template_entry = entry;
        let kept = (x.cp_overrides.iter().cloned()).filter_map(|mut o| {
            let own = to.values().find(|(i, _)| *i == o.idx).map(|(_, name)| fold(name));
            if o.designation.as_ref().map(|d| fold(d.as_str())) == own {
                o.designation = None;
            }
            let plain = ew_schema::CpOverride {
                idx: o.idx,
                designation: None,
                alias: None,
                description: None,
                unused: false,
                closure: None,
                extra: ew_schema::Extra::new(),
            };
            (o != plain).then_some(o)
        });
        if let Ok(kept) = KeyedList::from_vec(kept.collect()) {
            x.cp_overrides = kept;
        }
    })?;
    Ok(true)
}

/// Representation `r` keeps its symbol while function `f` takes a definition whose connection points stand at other
/// indices (`to`: where a point stands now): a symbol CP that draws one of them gets a pin-map entry, and an entry it has
/// follows.
pub(crate) fn keep_drawing(
    tx: &mut TxBuilder<'_>,
    r: Id<Representation>,
    f: Id<Function>,
    to: &dyn Fn(u16) -> Option<u16>,
) -> Result<(), CmdError> {
    let Some(rep) = tx.get::<Representation>(r) else {
        return Ok(());
    };
    let Some(symbol) = tx.get::<LibCopy<SymbolDef>>(rep.symbol) else {
        return Ok(());
    };
    let mut pins: Vec<PinMapEntry> = rep.pin_map.iter().cloned().collect();
    for p in pins.iter_mut().filter(|p| p.function == f) {
        if let Some(n) = to(p.idx) {
            p.idx = n;
        }
    }
    for s in symbol.item.cps.iter() {
        if pins.iter().any(|p| p.symbol_cp == s.idx) {
            continue;
        }
        if let Some(idx) = to(s.fn_cp).filter(|n| *n != s.fn_cp) {
            pins.push(PinMapEntry {
                symbol_cp: s.idx,
                function: f,
                idx,
                extra: ew_schema::Extra::new(),
            });
        }
    }
    let pins = KeyedList::from_vec(pins)
        .map_err(|e| CmdError::internal(format!("part_functions: the pin map of {r}: {e}")))?;
    if pins != rep.pin_map {
        tx.update::<Representation>(r, |x| x.pin_map = pins)?;
    }
    Ok(())
}

/// The most derived IDs a new function tries past `v5(device, entry)`.
const FRESH_TRIES: usize = 8;

/// The undrawn function of `device` for entry `n` of its own part, on the FnDef copy `def`: its ID `v5(device, entry)`,
/// or, when that is a kept record, `v5` of it and the entry again, until a free one. Whether one was made: `false` where
/// no ID was free.
pub(crate) fn insert_entry(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    n: usize,
    def: &LibCopy<FnDef>,
    role: FnRole,
    cp_overrides: KeyedList<ew_schema::CpOverride>,
) -> Result<bool, CmdError> {
    let index = u32::try_from(n).unwrap_or(u32::MAX);
    let mut id: Id<Function> = ew_ids::v5::template_function_id(device, index);
    for _ in 0..FRESH_TRIES {
        if !tx.exists::<Function>(id) {
            break;
        }
        id = ew_ids::v5::template_function_id(id.cast::<Device>(), index);
    }
    if tx.exists::<Function>(id) {
        return Ok(false);
    }
    tx.insert(Function {
        id,
        v: 1,
        device: Some(device),
        def: def.id,
        role,
        kind: if def.item.contact_kind == ContactKind::BlackBox {
            FunctionKind::BlackBox
        } else {
            FunctionKind::Normal
        },
        cp_overrides,
        source_ref: None,
        template_entry: u16::try_from(n).ok(),
        bus_port: None,
        added: None,
        extra: ew_schema::Extra::new(),
    })?;
    Ok(true)
}

/// How a device's part came to be drawn otherwise: replaced (the copy that left, the one that joined, and the group of
/// part uses it was replaced in: `None` the device's own, `Some(n)` the added part `n`), or its copy changed (its item
/// in the base snapshot, the copy now).
#[derive(Clone, Copy)]
enum Change<'a> {
    Replaced(&'a LibCopy<Part>, &'a LibCopy<Part>, Option<u16>),
    Updated(&'a Part, &'a LibCopy<Part>),
}

impl Change<'_> {
    /// The part the device uses now.
    fn part(&self) -> &LibCopy<Part> {
        match self {
            Change::Replaced(_, new, _) | Change::Updated(_, new) => new,
        }
    }
}

/// The group of part uses function `func` belongs to among `parts`: the added part its number names where a use
/// carries it, else the device's own (`None`), as `template_entry_of_function` reads it.
fn group_of(func: &Function, parts: &[ew_schema::PartUse]) -> Option<u16> {
    func.added.filter(|n| parts.iter().any(|u| u.added == Some(*n)))
}

/// An added part that left `dev` (`before` its base snapshot) by any path (`fields.set` of `parts`, `part.assign`
/// `replace_all`, Remove part) takes its functions with it where none is drawn or wired; one that is drawn or wired
/// refuses the whole step, in words. Its placements go with it in the normaliser `part_placements`, each with a
/// notice, so that a part added later under the freed number never stands where this one was put. Whether anything
/// went.
fn drop_left_added(tx: &mut TxBuilder<'_>, before: &Device, dev: &Device) -> Result<bool, CmdError> {
    let now: BTreeSet<u16> = dev.parts.iter().filter_map(|u| u.added).collect();
    let left: BTreeMap<u16, Id<Part>> = (before.parts.iter())
        .filter_map(|u| u.added.filter(|n| !now.contains(n)).map(|n| (n, u.part.copy)))
        .collect();
    if left.is_empty() {
        return Ok(false);
    }
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    let mut gone = false;
    for f in functions {
        let Some(part) = tx
            .get::<Function>(f)
            .and_then(|x| x.added)
            .and_then(|n| left.get(&n).copied())
        else {
            continue;
        };
        let number = words::part(tx, part);
        // The function's pins as its symbol prints them (`1.1-1.2`), one pin or more, where it is drawn or wired.
        if let Some(Hold { pins, one, by, .. }) = function_hold(tx, f) {
            return tx.reject(match (by, one) {
                (HeldBy::Drawn(place), true) => text!("refusal-added-part-drawn-one", number, pins, place),
                (HeldBy::Drawn(place), false) => text!("refusal-added-part-drawn-many", number, pins, place),
                (HeldBy::Wired(what), true) => text!("refusal-added-part-wired-one", number, pins, what),
                (HeldBy::Wired(what), false) => text!("refusal-added-part-wired-many", number, pins, what),
            });
        }
        tx.delete((Kind::Function, f.cast()))?;
        gone = true;
    }
    Ok(gone)
}

/// The functions of `dev` made to follow `change`; whether one changed.
fn follow_device(tx: &mut TxBuilder<'_>, dev: &Device, change: Change<'_>) -> Result<bool, CmdError> {
    // A valve's functions follow a part that takes another's place by N-FL-1.
    let valve = crate::normalise::valve_functions::valve_part(tx, dev).is_some();
    if change.part().item.function_template.is_empty() || valve && matches!(change, Change::Replaced(..)) {
        return Ok(false);
    }
    let pairs = match change {
        Change::Updated(old, new) => Some(piece_pairs(tx, old, &new.item)),
        Change::Replaced(old, new, _) => {
            part_lay::is_version_of(old, &new.item).then(|| piece_pairs(tx, &old.item, &new.item))
        }
    };
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let mut changed = false;
    for f in functions {
        changed |= follow(tx, dev, f, change, pairs.as_deref(), &mut taken)?;
    }
    Ok(changed)
}

/// The piece of `new` each piece of its version `old` is now, by the project's function definitions.
pub(crate) fn piece_pairs(tx: &TxBuilder<'_>, old: &Part, new: &Part) -> Vec<Option<usize>> {
    part_lay::pairs(old, new, &|r| {
        let def: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        tx.get::<LibCopy<FnDef>>(def).map(|c| c.item.clone())
    })
}

/// The FnDef copy a template entry names.
fn entry_def(t: &TemplateFn) -> Id<FnDef> {
    ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid())
}

/// The entry of `func` among the part uses `parts`, as the CP derivation reads it, with the copy `instead` read as the
/// part it was (a copy the transaction changed, read as in the base snapshot).
pub(crate) fn followed(
    tx: &TxBuilder<'_>,
    parts: &[ew_schema::PartUse],
    func: &Function,
    instead: Option<(Id<Part>, &Part)>,
) -> Option<(Id<Part>, usize)> {
    // Each part use: its copy's ID, its added-part number and the copy.
    type Use = (Id<Part>, Option<u16>, Arc<LibCopy<Part>>);
    let held: Vec<Use> = parts
        .iter()
        .filter_map(|u| {
            tx.get::<LibCopy<Part>>(u.part.copy)
                .map(|c| (u.part.copy, u.added, c))
        })
        .collect();
    let item = |id: Id<Part>, c: &'_ Arc<LibCopy<Part>>| -> Part {
        match instead {
            Some((i, p)) if i == id => p.clone(),
            _ => c.item.clone(),
        }
    };
    let items: Vec<(Id<Part>, Option<u16>, Part)> = held
        .iter()
        .map(|(id, added, c)| (*id, *added, item(*id, c)))
        .collect();
    template_entry_of_function(
        items.iter().map(|(id, added, p)| (*id, *added, p)),
        func.added,
        func.template_entry,
        |t| entry_def(t) == func.def,
    )
    .map(|(id, _, n)| (id, n))
}

/// The ASCII-folded designation of a CP.
fn fold(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// The CPs of function `f` in the base snapshot, each with the name its part (or FnDef) gives it, a rename on the
/// device left out (`ew_derive::base_cp_designation`): a pin is found by that name across a part change, so that a
/// rename never blocks the change and never goes while its pin stays.
fn base_names(tx: &TxBuilder<'_>, f: Id<Function>) -> Vec<(u16, String)> {
    let q = ew_derive::Q::new(tx.base_model());
    (q.get::<ew_derive::FunctionCps>(f).iter())
        .map(|c| {
            let base = ew_derive::base_cp_designation(&q, f, c.idx);
            (c.idx, base.unwrap_or_else(|| c.designation.to_string()))
        })
        .collect()
}

/// The entry a function follows once its part draws otherwise. Between two versions of a part (`pairs`, of
/// `ew_derive::part_lay::pairs`) the one its piece `was` pairs with; else, where no piece pairs with it, by its place: a
/// function of an added part (`added`) the entry at its own index whatever that entry's `main` flag; the main one for
/// the main function, and for another the entry at its own index where that entry is no main entry. The one rule: the
/// normaliser follows it, and `ew-api` reads it to know which symbols a part's command carries.
pub fn entry_after(
    template: &[TemplateFn],
    pairs: Option<&[Option<usize>]>,
    was: usize,
    main: bool,
    added: bool,
) -> Option<usize> {
    let pair = pairs.and_then(|p| p.get(was).copied().flatten());
    pair.or_else(|| {
        entry_for(template, main, Some(was), added).filter(|n| pairs.is_none_or(|p| !p.contains(&Some(*n))))
    })
}

/// The entry of a function by its place ([`entry_after`]).
fn entry_for(template: &[TemplateFn], main: bool, at: Option<usize>, added: bool) -> Option<usize> {
    if added {
        at.filter(|i| *i < template.len())
    } else if main {
        template
            .iter()
            .position(|t| t.main)
            .or((!template.is_empty()).then_some(0))
    } else {
        at.filter(|i| template.get(*i).is_some_and(|t| !t.main))
    }
}

/// The CPs of a function following entry `n` of part `new` with the FnDef copy `def`, each with its designation (the
/// pattern entry's, else the FnDef's where the entry draws no pattern).
fn entry_cps(new: &Part, n: usize, def: &FnDef) -> Vec<(u16, String)> {
    let pattern: Vec<u16> = new.cp_pattern.iter().map(|c| c.idx).collect();
    let cps: Vec<(u16, String)> = new.function_template[n]
        .function_cps(&pattern, Some(def))
        .into_iter()
        .filter_map(|t| {
            let d = new.cp_pattern.iter().find(|c| c.idx == t.pattern)?;
            Some((t.idx, d.designation.as_str().to_owned()))
        })
        .collect();
    if cps.is_empty() {
        def.cps
            .iter()
            .map(|c| (c.idx, c.designation.as_str().to_owned()))
            .collect()
    } else {
        cps
    }
}

/// The connection points of a function in two versions of its part's piece, and where each of the old is among the new.
pub(crate) struct FollowedEnds {
    /// Whether the function keeps its FnDef.
    pub(crate) same: bool,
    pub(crate) old: Vec<part_lay::End>,
    pub(crate) new: Vec<part_lay::End>,
    pub(crate) to: Vec<Option<usize>>,
}

/// The connection points of function `func`, which follows piece `was` of `old`, when it follows piece `n` of the version
/// `new` (`n` from [`entry_after`]). A box and a function whose new piece is a box are not redrawn: the box has the pins
/// of the part, the other none.
pub(crate) fn followed_ends(
    tx: &TxBuilder<'_>,
    func: &Function,
    (old, was): (&Part, usize),
    (new, n): (&Part, Option<usize>),
) -> FollowedEnds {
    let def_of = |p: &Part, n: usize| tx.get::<LibCopy<FnDef>>(entry_def(&p.function_template[n]));
    let same = n.is_some_and(|n| entry_def(&new.function_template[n]) == func.def);
    let before = part_lay::ends(old, was, def_of(old, was).as_ref().map(|d| &d.item));
    let after = match n.map(|n| (n, def_of(new, n))) {
        Some((n, def)) if same => part_lay::ends(new, n, def.as_ref().map(|d| &d.item)),
        _ if func.kind == FunctionKind::BlackBox => (new.cp_pattern.iter())
            .map(|c| part_lay::End {
                idx: c.idx,
                pin: Some(c.idx),
                def: None,
                name: c.designation.to_string(),
            })
            .collect(),
        Some((n, Some(def))) if def.item.contact_kind != ContactKind::BlackBox => {
            part_lay::ends(new, n, Some(&def.item))
        }
        _ => Vec::new(),
    };
    let to = part_lay::follow_ends(&before, &after, same);
    FollowedEnds {
        same,
        old: before,
        new: after,
        to,
    }
}

/// Function `f` of `dev` made to follow its part drawn otherwise (`change`); whether it changed. `taken` holds the
/// entries of the new part other functions of the device follow already.
fn follow(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    f: Id<Function>,
    change: Change<'_>,
    pairs: Option<&[Option<usize>]>,
    taken: &mut BTreeSet<usize>,
) -> Result<bool, CmdError> {
    let Some(func) = tx.get::<Function>(f) else {
        return Ok(false);
    };
    let Some(base) = tx
        .base_row(&(Kind::Function, f.cast()))
        .and_then(|r| r.get::<Function>().cloned())
    else {
        return Ok(false);
    };
    let base_parts = tx
        .base_row(&(Kind::Device, dev.id.cast()))
        .and_then(|r| r.get::<Device>().map(|d| d.parts.clone()))
        .unwrap_or_default();
    let new = change.part();
    // It followed the old part in the base snapshot.
    let (was, instead) = match change {
        Change::Replaced(old, ..) => (old.id, None),
        Change::Updated(old, new) => (new.id, Some((new.id, old))),
    };
    // Rule of the groups: a replacement of the device's own part follows its own functions only, one of an added
    // part only the functions of that part.
    let group = group_of(&base, &base_parts);
    if matches!(change, Change::Replaced(_, _, g) if g != group) {
        return Ok(false);
    }
    let Some(was) = followed(tx, &base_parts, &base, instead)
        .filter(|(p, _)| *p == was)
        .map(|(_, n)| n)
    else {
        return Ok(false);
    };
    // The entry it follows now: its piece's in another version of the part; of another part its entry of the function's
    // FnDef where it has one, else the entry it takes.
    let template = &new.item.function_template;
    let after = entry_after(template, pairs, was, func.role == FnRole::Main, group.is_some());
    let now = followed(tx, &dev.parts, &func, None);
    let n = match (pairs, now) {
        (None, Some((p, n))) if p == new.id => Some(n),
        (_, Some((p, _))) if p != new.id => return Ok(false),
        _ => after,
    };
    let Some(n) = n else {
        return Ok(false);
    };
    let same = entry_def(&template[n]) == func.def;
    // One that keeps its FnDef takes the place its piece has now; the command that changed the copy moved its pins.
    let moved = same && now != Some((new.id, n));
    if moved && matches!(change, Change::Updated(..)) {
        tx.update::<Function>(f, |x| x.template_entry = u16::try_from(n).ok())?;
        return Ok(true);
    }
    if same && matches!(change, Change::Updated(..)) || func.kind != FunctionKind::Normal {
        return Ok(false);
    }
    // Two functions of one piece both follow it to the piece it pairs with.
    let paired = pairs.is_some_and(|p| p.contains(&Some(n)));
    if !same && !paired && taken.contains(&n) {
        return Ok(false);
    }
    let entry = &template[n];
    let def = entry_def(entry);
    let Some(def_copy) = tx.get::<LibCopy<FnDef>>(def) else {
        return Ok(false);
    };
    if def_copy.item.contact_kind == ContactKind::BlackBox {
        return Ok(false);
    }
    let name = words::device(tx, dev.id);
    // The CPs before, from the base snapshot, each with the name its part gives it (a rename belongs to the pin and
    // follows it), and those the entry gives.
    let before = base_names(tx, f);
    let after = entry_cps(&new.item, n, &def_copy.item);
    // Between two versions of a part a pin that was renamed is its index.
    let ends = pairs.map(|_| {
        let old = match change {
            Change::Replaced(old, ..) => &old.item,
            Change::Updated(old, _) => old,
        };
        followed_ends(tx, &base, (old, was), (&new.item, Some(n)))
    });
    let mut remap: BTreeMap<(Id<Function>, u16), u16> = BTreeMap::new();
    let mut kept: BTreeMap<u16, u16> = BTreeMap::new();
    for (idx, designation) in &before {
        // With the same FnDef a CP keeps its index (a command that renamed a pin moved what is on it already); with
        // another, a CP is matched by its designation.
        let to = match &ends {
            _ if same => after.iter().find(|(n, _)| n == idx),
            Some(e) => (e.old.iter().position(|o| o.idx == *idx))
                .and_then(|k| e.to[k])
                .and_then(|k| after.iter().find(|(n, _)| *n == e.new[k].idx)),
            None => after.iter().find(|(_, d)| fold(d) == fold(designation)),
        };
        match to {
            Some((n, _)) => {
                kept.insert(*idx, *n);
                if n != idx {
                    remap.insert((f, *idx), *n);
                }
            }
            None => {
                // Something on a pin the new part lacks: with the same FnDef it would be left on no pin, so the change
                // is refused, as `library.update` refuses it; with another the function stays as it was.
                if let Some(what) = attached(tx, f, *idx).into_iter().next() {
                    let number = new.item.part_number.as_str();
                    if let Change::Updated(..) = change {
                        let pin: ew_l10n::TextArg =
                            text!("refusal-library-update-blocked-pin", words::cp(tx, f, *idx), what).into();
                        return tx.reject(text!("refusal-library-update-blocked", words::list(vec![pin])));
                    }
                    if same {
                        return tx.reject(text!(
                            "refusal-assign-pin-wired",
                            number,
                            designation.clone(),
                            name,
                            what
                        ));
                    }
                    tx.notice(text!(
                        "notice-part-drawing-kept-pin",
                        name,
                        number,
                        designation.clone(),
                        what
                    ));
                    return Ok(false);
                }
            }
        }
    }
    // The same FnDef: its CPs follow the part by the CP derivation; only its pins were checked, and its place told.
    if same {
        if moved {
            tx.update::<Function>(f, |x| x.template_entry = u16::try_from(n).ok())?;
        }
        return Ok(moved);
    }
    // Each representation with the symbol that draws the new FnDef, and where its CPs stand now.
    let mut drawn: Vec<(Arc<Representation>, Id<SymbolDef>)> = Vec::new();
    for r in tx.reps_of_function(f) {
        let Some(rep) = tx.get::<Representation>(r) else {
            continue;
        };
        let page = tx.require::<Page>(rep.page)?;
        let symbol = (rep.functions.len() == 1)
            .then(|| symbol_for(tx, entry, def, &rep.rep_type, page.grid))
            .flatten();
        let Some(symbol) = symbol else {
            tx.notice(text!(
                "notice-part-drawing-kept-symbol",
                name,
                words::page(tx, rep.page)
            ));
            return Ok(false);
        };
        drawn.push((rep, symbol));
    }
    taken.insert(n);
    let stood: Vec<Vec<crate::geometry::RepCp>> = drawn.iter().map(|(rep, _)| rep_cps(tx, rep)).collect();
    apply_remap(tx, &remap)?;
    // A rename goes only with its pin, which the outcome says.
    for o in func.cp_overrides.iter() {
        if let (None, Some(renamed)) = (kept.get(&o.idx), &o.designation) {
            let pin = before
                .iter()
                .find(|(i, _)| *i == o.idx)
                .map(|(_, d)| d.clone())
                .unwrap_or_default();
            tx.notice(text!("notice-pin-name-gone", name.clone(), pin, renamed.as_str()));
        }
    }
    let overrides: Vec<_> = func
        .cp_overrides
        .iter()
        .filter_map(|o| {
            kept.get(&o.idx)
                .map(|n| ew_schema::CpOverride { idx: *n, ..o.clone() })
        })
        .collect();
    let overrides = KeyedList::from_vec(overrides)
        .map_err(|e| CmdError::internal(format!("part_functions: CP overrides of {f}: {e}")))?;
    tx.update::<Function>(f, |x| {
        x.def = def;
        x.template_entry = u16::try_from(n).ok();
        x.cp_overrides = overrides;
    })?;
    for ((rep, symbol), before) in drawn.into_iter().zip(stood) {
        redraw(tx, &rep, symbol, &before, |g, i| {
            Some(remap.get(&(g, i)).copied().unwrap_or(i))
        })?;
    }
    Ok(true)
}

/// Representation `rep` drawn with `symbol` in its place: variant 0, no pin map, the text overrides of the slots the
/// new symbol still has; the wires at a CP the new drawing moves follow it (`follow_moved_cps`). `before` is where its
/// CPs stood, and `now_at` the index the CP of a function at an index has now (`None`: it went). N-FL-1 redraws a
/// valve of another valve function with it.
pub(crate) fn redraw(
    tx: &mut TxBuilder<'_>,
    rep: &Representation,
    symbol: Id<SymbolDef>,
    before: &[crate::geometry::RepCp],
    now_at: impl Fn(Id<Function>, u16) -> Option<u16>,
) -> Result<(), CmdError> {
    let slots = tx
        .get::<LibCopy<SymbolDef>>(symbol)
        .map_or(0, |s| u16::try_from(s.item.text_slots.len()).unwrap_or(u16::MAX));
    let mut next = rep.clone();
    next.symbol = symbol;
    next.variant = 0;
    next.pin_map = KeyedList::default();
    next.text_slots = KeyedList::from_vec(
        rep.text_slots
            .iter()
            .filter(|o| o.slot < slots)
            .cloned()
            .collect(),
    )
    .map_err(|e| CmdError::internal(format!("part_functions: text slots ({e})")))?;
    let Ok(now) = rep_cps_checked(tx, &next) else {
        return tx.reject(text!("refusal-exchange-out-of-range"));
    };
    let mut moves: BTreeMap<(Id<Function>, u16), Pt2> = BTreeMap::new();
    for a in &now {
        let Some(b) = before
            .iter()
            .find(|b| b.function == a.function && now_at(b.function, b.idx) == Some(a.idx))
        else {
            continue;
        };
        if let Ok(d) = sub(a.pos, b.pos)
            && d != Pt2::ORIGIN
        {
            moves.entry((a.function, a.idx)).or_insert(d);
        }
    }
    let page = rep.page;
    tx.put(next);
    if !moves.is_empty() {
        let grid = tx.require::<Page>(page)?.grid;
        follow_moved_cps(tx, page, grid, &moves, text!("refusal-move-what-part"))?;
    }
    Ok(())
}

/// The symbol a representation of type `rep_type` on a page of grid `grid` of a function following `entry` (FnDef
/// `def`) is drawn with: the entry's own symbol where the project holds it, else the held symbol of `def` with that
/// type on that grid, the first by key, then by ID; `None` where there is none. Normaliser N-FL-6 draws a sensor's mark
/// with it too.
pub(crate) fn symbol_for(
    tx: &TxBuilder<'_>,
    entry: &TemplateFn,
    def: Id<FnDef>,
    rep_type: &RepType,
    grid: Grid,
) -> Option<Id<SymbolDef>> {
    if let Some(r) = &entry.symbol {
        let own: Id<SymbolDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        if tx.exists::<LibCopy<SymbolDef>>(own) {
            return Some(own);
        }
    }
    let held: Vec<Arc<LibCopy<SymbolDef>>> = tx.iter::<LibCopy<SymbolDef>>();
    drawing_symbol(held.iter().map(AsRef::as_ref), def, rep_type, grid).map(|s| s.id)
}

/// The symbol among `symbols` that draws FnDef `def` as a representation of type `rep_type` on a page of grid `grid`:
/// the first by key, then by ID; `None` where none does. The one rule: the normaliser chooses among the project's
/// symbols with it, and `ew-api` among the libraries' where the project holds none, so that a part's command carries
/// the symbol the normaliser then draws with.
pub fn drawing_symbol<'a>(
    symbols: impl IntoIterator<Item = &'a LibCopy<SymbolDef>>,
    def: Id<FnDef>,
    rep_type: &RepType,
    grid: Grid,
) -> Option<&'a LibCopy<SymbolDef>> {
    let key = |s: &LibCopy<SymbolDef>| s.item.meta.key.as_ref().map(|k| k.as_str().to_owned());
    symbols
        .into_iter()
        .filter(|s| {
            let draws: Id<FnDef> =
                ew_ids::v5::lib_copy_id(s.item.fndef.library.as_uuid(), s.item.fndef.item.as_uuid());
            draws == def && s.item.rep_type == *rep_type && s.item.grid == grid
        })
        .min_by(|a, b| key(a).cmp(&key(b)).then_with(|| a.id.cmp(&b.id)))
}
