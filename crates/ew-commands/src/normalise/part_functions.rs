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
//!   function takes the symbol that draws the entry (`ew_derive::placed_symbol`), variant 0, no pin map,
//!   and the text overrides of the slots the new symbol still has; the wires at a CP the new drawing moves follow it
//!   (`follow_moved_cps`).
//! - **Kept, with a notice** that says why the device is still drawn as before: a replaced part's function with
//!   something attached at a pin whose designation the new part lacks (the part dialog offers such a part as one that
//!   cannot stand there, doc 07 §4.3); a function with a representation no held symbol can draw on its page's grid
//!   (the entry's own symbol stands on another), or one that draws several functions.
//! - **Refused**: a changed copy whose new drawing lacks a pin with something attached, in the words of
//!   `library.update` (an update is one step over every device that uses the copy; `library.update` and
//!   `part.edit_copy` refuse it already, by [`lacking`], before anything moves); a replacement by a part that follows
//!   the function with the same FnDef, whose CPs then follow the part by the CP derivation alone, so that something
//!   attached at a pin the new part lacks would be left on no pin.
//!
//! **The first part of a device** (doc 07 §3.3 rule 3, [`take_entries`]): a device drawn or imported before it had a
//! part, or whose functions followed none of its old part's entries, gets one. Each of its own functions takes the entry
//! that `ew_derive::part_pins` finds for it, each of its points the pin found there; what the part has more is made
//! undrawn, and so offered. Its drawing stays: a representation keeps its symbol, with a pin map where the indices
//! differ. A valve is N-FL-1's; a terminal takes its entry and gets no further function, its levels being its part's.
//! Where a part replaces another, a contact beyond the old part's takes a piece left in the same way ([`settle`]). A pin
//! name the program gave goes with the old piece, and one a person typed stays, with a notice (doc 07 §3.3.1).
//!
//! Idempotent: a function that followed follows an entry of a part use of its device, so it is not taken again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_derive::part_lay::{self, entry_after};
use ew_derive::{OwnFunction, TakenPiece};
use ew_ids::Id;
use ew_schema::{
    ContactKind, Device, FnDef, FnRole, Function, FunctionKind, KeyedList, Kind, LibCopy, Page, Part,
    PinMapEntry, RepType, Representation, SymbolDef, TemplateFn, template_entry_of_function,
};
use ew_units::{Grid, Pt2};

use crate::commands::added_part::{
    HeldBy, Hold, drop_marked_names, function_hold, name_pins, pins_double, unmarked,
};
use crate::commands::connection::follow_moved_cps;
use crate::commands::library_update::{apply_remap, attached, attached_except_module};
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
            changed |= keep_box_pin_names(tx, &before, &dev)?;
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
                if group.is_some() || followed_own(tx, &before) {
                    changed |= settle(tx, &dev, (&old, &new), group)?;
                }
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

/// Whether function `f` is a bare box: its function definition defines no connection points of its own (`ew.fn.blackbox`).
/// A supply has points in its definition and is not a bare box.
pub(crate) fn is_bare_box(tx: &TxBuilder<'_>, f: &Function) -> bool {
    tx.get::<LibCopy<FnDef>>(f.def)
        .is_some_and(|d| d.item.cps.is_empty())
}

/// D4: where a box's part (own or added) leaves or names no pins (Remove part, Type not known yet), each drawn box pin
/// takes the base name it printed before the change (`BoxCp.name`) so a later part can still pair the box's pins by
/// name; the old `template_entry` is cleared. Whether anything changed.
fn keep_box_pin_names(tx: &mut TxBuilder<'_>, before: &Device, dev: &Device) -> Result<bool, CmdError> {
    let groups: BTreeSet<Option<u16>> = before.parts.iter().map(|u| u.added).collect();
    let mut losing_groups: BTreeSet<Option<u16>> = BTreeSet::new();
    for group in groups {
        let old_copy = before
            .parts
            .iter()
            .find(|u| u.added == group)
            .map(|u| u.part.copy);
        let new_copy = dev.parts.iter().find(|u| u.added == group).map(|u| u.part.copy);
        if old_copy == new_copy {
            continue;
        }
        let had_pins = old_copy
            .and_then(|p| {
                tx.base_row(&(Kind::Part, p.cast()))
                    .and_then(|r| r.get::<LibCopy<Part>>().cloned())
            })
            .is_some_and(|p| !p.item.cp_pattern.is_empty());
        let now_pins = new_copy
            .and_then(|p| tx.get::<LibCopy<Part>>(p))
            .is_some_and(|p| !p.item.cp_pattern.is_empty());
        if had_pins && !now_pins {
            losing_groups.insert(group);
        }
    }
    if losing_groups.is_empty() {
        return Ok(false);
    }
    let base_q = ew_derive::Q::new(tx.base_model());
    let mut changed = false;
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    for f in functions {
        let Some(func) = tx.get::<Function>(f) else {
            continue;
        };
        if !losing_groups.contains(&group_of(&func, &before.parts))
            || func.kind != FunctionKind::BlackBox
            || !is_bare_box(tx, &func)
        {
            continue;
        }
        for rid in tx.reps_of_function(f) {
            let Some(rep) = tx.get::<Representation>(rid) else {
                continue;
            };
            let drawn_by_box = tx
                .get::<LibCopy<SymbolDef>>(rep.symbol)
                .is_some_and(|s| s.item.cps.is_empty());
            if !rep
                .box_
                .as_ref()
                .is_some_and(|b| b.slots.is_none() && drawn_by_box)
                || rep.functions.first() != Some(&f)
            {
                continue;
            }
            let mut next = (*rep).clone();
            let mut rep_changed = false;
            if let Some(box_) = next.box_.as_mut() {
                for cp in &mut box_.cps {
                    if let Some(name) = ew_derive::base_cp_designation(&base_q, f, cp.idx)
                        .and_then(|s| ew_mltext::Ident::from_input(&s).ok())
                        && cp.name.as_ref() != Some(&name)
                    {
                        cp.name = Some(name);
                        rep_changed = true;
                    }
                }
            }
            if rep_changed {
                tx.put(next);
                changed = true;
            }
        }
        if func.template_entry.is_some() {
            tx.update::<Function>(f, |x| x.template_entry = None)?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Whether a function of `before`, a device of the base snapshot, followed an entry of its own part there.
fn followed_own(tx: &TxBuilder<'_>, before: &Device) -> bool {
    let q = ew_derive::Q::new(tx.base_model());
    (q.idx().functions_of_device(before.id))
        .filter_map(|f| q.functions().get(f))
        .filter(|f| group_of(f, &before.parts).is_none())
        .any(|f| followed(tx, &before.parts, f, None).is_some())
}

/// A function of a device, with the piece of its part it has already.
type Follower = (Arc<Function>, Option<usize>);

/// Function `f` as `ew_derive::part_pins` reads it, with the names it prints before the transaction; one the transaction
/// made prints its definition's. `None` where the project does not hold its definition: no piece can be found for it.
fn own_function(tx: &TxBuilder<'_>, base: &ew_derive::Q, (f, piece): &Follower) -> Option<OwnFunction> {
    if base.functions().contains(f.id) {
        return ew_derive::own_function(base, f.id, *piece);
    }
    let def = tx.get::<LibCopy<FnDef>>(f.def)?.item.clone();
    let name = |c: &ew_schema::CpDef| c.designation.to_string();
    Some(OwnFunction {
        main: f.role == FnRole::Main,
        piece: *piece,
        points: def.cps.iter().map(|c| (c.idx, name(c), name(c))).collect(),
        def,
    })
}

/// What [`take_pieces`] did.
struct Taken {
    /// The entries of the part that have a function now.
    entries: BTreeSet<usize>,
    /// The functions that have none.
    left: Vec<Id<Function>>,
    /// Whether anything changed.
    changed: bool,
}

/// Each of `functions` (in ID order) that has no piece given the one of `part` that `ew_derive::part_pins` finds for it,
/// where that has a pin for each of its points ([`take_entry`]).
fn take_pieces(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    functions: &[Follower],
    part_ref: &ew_schema::PartRef,
    part: &Part,
) -> Result<Taken, CmdError> {
    let base = ew_derive::Q::new(tx.base_model());
    let (functions, own): (Vec<&Follower>, Vec<OwnFunction>) = (functions.iter())
        .filter_map(|f| Some((f, own_function(tx, &base, f)?)))
        .unzip();
    let pieces = ew_derive::part_pins(&own, part, &|r| {
        let def: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        tx.get::<LibCopy<FnDef>>(def).map(|c| c.item.clone())
    });
    let mut out = Taken {
        entries: functions.iter().filter_map(|(_, piece)| *piece).collect(),
        left: Vec::new(),
        changed: false,
    };
    for ((f, _), found) in (functions.into_iter().zip(pieces)).filter(|((_, piece), _)| piece.is_none()) {
        match found.filter(|t| t.whole) {
            Some(found) => {
                out.entries.insert(found.entry);
                out.changed |= take_entry(tx, device, f, part_ref, part, &found)?;
            }
            None => out.left.push(f.id),
        }
    }
    Ok(out)
}

/// Device `dev`'s own functions made those of its own part (doc 07 §3.3 rule 3; the module's *The first part of a
/// device*): each that follows no entry takes one, and each entry without a function gets an undrawn one. `part.assign`
/// calls it where the part chosen again is the device's own already. Whether anything changed.
pub(crate) fn take_entries(tx: &mut TxBuilder<'_>, dev: &Device) -> Result<bool, CmdError> {
    let Some(own) = dev.own_part() else {
        return Ok(false);
    };
    let Some(part) = tx.get::<LibCopy<Part>>(own.part.copy) else {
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
    functions.sort_by_key(|f| f.id);
    // What names its entry already keeps it; a bare box maps its pins by name once per transaction.
    let named = ew_derive::piece_owners(functions.iter().filter_map(|f| {
        if is_bare_box(tx, f) && !tx.box_settled(f.id) {
            return None;
        }
        let n = f.template_entry.map(usize::from)?;
        let names = template.get(n).is_some_and(|t| entry_def(t) == f.def);
        names.then_some((f.id, n, &**f))
    }));
    let functions: Vec<Follower> = (functions.into_iter())
        .map(|f| (f.clone(), named.get(&f.id).copied()))
        .collect();
    let taken = take_pieces(tx, dev.id, &functions, &own.part, &part.item)?;
    let mut changed = name_again(tx, dev, &functions, &taken.left)? || taken.changed;
    if dev.aspects.terminal.is_some() {
        return Ok(changed);
    }
    for (n, def) in defs
        .iter()
        .enumerate()
        .filter(|(n, _)| !taken.entries.contains(n))
    {
        let Some(def) = def else { continue };
        // A function without a pin of its own (a mark) is drawn, never placed.
        if def.item.is_mark() {
            continue;
        }
        changed |= insert_entry(tx, dev.id, n, def, FnRole::Aux, KeyedList::default())?;
    }
    Ok(changed)
}

/// Function `f` of `device` made to follow the piece `piece` of `part`: it takes the piece's definition and index, and
/// what is attached at each of its points goes to that point's pin there. A name the program gave it goes, and one a person
/// typed stays on its pin; a name that is the part's own is none. A box keeps its definition, whose pins are its own.
/// Whether it changed.
fn take_entry(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    f: &Function,
    part_ref: &ew_schema::PartRef,
    part: &Part,
    piece: &TakenPiece,
) -> Result<bool, CmdError> {
    let n = piece.entry;
    let def = tx.require::<LibCopy<FnDef>>(entry_def(&part.function_template[n]))?;
    let bare = def.item.cps.is_empty();
    if bare && def.id != f.def {
        return Ok(false);
    }
    if bare && tx.box_settled(f.id) {
        return Ok(false);
    }
    let to: BTreeMap<u16, u16> = (piece.pins.iter())
        .filter_map(|(from, to)| Some((*from, (*to)?.0)))
        .collect();
    let remap: BTreeMap<(Id<Function>, u16), u16> = (to.iter())
        .filter(|(from, to)| from != to)
        .map(|(from, to)| ((f.id, *from), *to))
        .collect();
    if bare {
        if !part.cp_pattern.is_empty() {
            let before = base_names(tx, f.id);
            let old_name = |idx: u16| {
                before
                    .iter()
                    .find(|(i, _)| *i == idx)
                    .map(|(_, d)| d.clone())
                    .unwrap_or_else(|| idx.to_string())
            };
            for (from, target) in &piece.pins {
                if target.is_some() {
                    continue;
                }
                if let Some(what) = attached_except_module(tx, Some(device), f.id, *from)
                    .into_iter()
                    .next()
                {
                    return tx.reject(text!(
                        "refusal-assign-pin-wired",
                        words::part_use(tx, part_ref),
                        old_name(*from),
                        words::device(tx, device),
                        what
                    ));
                }
            }
            // Drop overrides of pins that leave BEFORE `apply_remap` so they never land on another pin or collide.
            let dev_name = words::device(tx, device);
            let mut drop_any = false;
            for o in f.cp_overrides.iter() {
                if !to.contains_key(&o.idx) {
                    drop_any = true;
                    if let (Some(renamed), false) = (&o.designation, o.by_program) {
                        tx.notice(text!(
                            "notice-pin-name-gone",
                            dev_name.clone(),
                            old_name(o.idx),
                            renamed.as_str()
                        ));
                    }
                }
            }
            if drop_any {
                let kept: Vec<_> = f
                    .cp_overrides
                    .iter()
                    .filter(|o| to.contains_key(&o.idx))
                    .cloned()
                    .collect();
                let kept = KeyedList::from_vec(kept).map_err(|e| {
                    CmdError::internal(format!("part_functions: CP overrides of {}: {e}", f.id))
                })?;
                tx.update::<Function>(f.id, |x| x.cp_overrides = kept)?;
            }
        }
    } else {
        for r in tx.reps_of_function(f.id) {
            keep_drawing(tx, r, f.id, &|i| to.get(&i).copied())?;
        }
    }
    // A PLC module's channels were already carried by `module_pin_binding` earlier in the pass: keep their bindings.
    let module_channels: Vec<(Id<ew_schema::Channel>, Option<ew_schema::Endpoint>)> = if bare {
        tx.channels_of_module(device)
            .into_iter()
            .filter_map(|cid| {
                tx.get::<ew_schema::Channel>(cid)
                    .map(|c| (cid, c.binding.clone()))
            })
            .collect()
    } else {
        Vec::new()
    };
    apply_remap(tx, &remap)?;
    for (cid, binding) in module_channels {
        if tx
            .get::<ew_schema::Channel>(cid)
            .is_some_and(|c| c.binding != binding)
        {
            tx.update::<ew_schema::Channel>(cid, |c| c.binding = binding)?;
        }
    }
    let names = entry_cps(part, n, &def.item);
    tx.update::<Function>(f.id, |x| {
        x.def = def.id;
        x.template_entry = u16::try_from(n).ok();
        let kept = (x.cp_overrides.iter().cloned()).filter_map(|mut o| {
            let own = names
                .iter()
                .find(|(i, _)| *i == o.idx)
                .map(|(_, name)| fold(name));
            if o.designation.as_ref().map(|d| fold(d.as_str())) == own {
                o.designation = None;
            }
            unmarked(o)
        });
        if let Ok(kept) = KeyedList::from_vec(kept.collect()) {
            x.cp_overrides = kept;
        }
    })?;
    if bare && !part.cp_pattern.is_empty() {
        let dev = tx.require::<Device>(device)?;
        crate::commands::box_follow::follow_function_boxes(tx, &dev, f.id, &|i| to.get(&i).copied())?;
    }
    typed_names_stay(tx, device, f.id, part_ref, &names);
    if bare {
        tx.settle_box(f.id);
    }
    Ok(true)
}

/// Says that function `f` of `device` keeps the names a person typed at its pins, where its new piece of `part` prints
/// `names` there.
fn typed_names_stay(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    f: Id<Function>,
    part_ref: &ew_schema::PartRef,
    names: &[(u16, String)],
) {
    let typed: Vec<(String, String)> = (tx.get::<Function>(f).iter())
        .flat_map(|x| x.cp_overrides.iter())
        .filter(|o| !o.by_program)
        .filter_map(|o| {
            let (_, prints) = names.iter().find(|(i, _)| *i == o.idx)?;
            let typed = o.designation.as_ref()?.to_string();
            (fold(&typed) != fold(prints)).then(|| (typed, prints.clone()))
        })
        .collect();
    if typed.is_empty() {
        return;
    }
    let one = typed.len() == 1;
    let (typed, prints): (Vec<_>, Vec<_>) = typed.into_iter().unzip();
    let list = |v: Vec<String>| words::and_list(v.into_iter().map(ew_l10n::TextArg::Plain).collect());
    let (device, number) = (words::device(tx, device), words::part_use(tx, part_ref));
    tx.notice(if one {
        text!(
            "notice-pin-name-stays-one",
            device,
            list(typed),
            number,
            list(prints)
        )
    } else {
        text!(
            "notice-pin-name-stays-many",
            device,
            list(typed),
            number,
            list(prints)
        )
    });
}

/// The pin names of `dev` after a part of it became another (doc 07 §3.3.1): the names the program gave go from the
/// part's functions `of_it`; then what still doubles is named again: a contact of `left`, those of them without a piece
/// (never the main function), and the functions of each added part. What printed a name
/// twice before the transaction, without the program having named it, does so still. Whether a name changed.
fn name_again(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    of_it: &[Follower],
    left: &[Id<Function>],
) -> Result<bool, CmdError> {
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    let aux = |f: &&Id<Function>| tx.get::<Function>(**f).is_some_and(|x| x.role != FnRole::Main);
    let mut arrive: Vec<Vec<Id<Function>>> = left.iter().filter(aux).map(|f| vec![*f]).collect();
    for n in dev.parts.iter().filter_map(|u| u.added) {
        let theirs = |f: &Id<Function>| tx.get::<Function>(*f).is_some_and(|x| x.added == Some(n));
        arrive.push(functions.iter().copied().filter(theirs).collect());
    }
    let names = |tx: &TxBuilder<'_>, functions: &[Id<Function>]| -> Vec<KeyedList<ew_schema::CpOverride>> {
        (functions.iter())
            .filter_map(|f| tx.get::<Function>(*f).map(|x| x.cp_overrides.clone()))
            .collect()
    };
    let start = names(tx, &functions);
    let of_arriving: Vec<_> = arrive.iter().map(|a| names(tx, a)).collect();
    for (f, _) in of_it {
        drop_marked_names(tx, f.id)?;
    }
    for (group, before) in arrive.iter().zip(of_arriving) {
        let by_program = before.iter().any(|o| o.iter().any(|o| o.by_program));
        let doubled = pins_double(&ew_derive::Q::new(tx.base_model()), dev.id, group);
        if doubled && !by_program || !pins_double(&ew_derive::Q::new(tx.planning_model()?), dev.id, group) {
            continue;
        }
        let said = name_pins(tx, dev.id, group)?;
        if names(tx, group) != before {
            said.into_iter().for_each(|said| tx.notice(said));
        }
    }
    Ok(names(tx, &functions) != start)
}

/// The part use of `dev` in `group` carrying copy `copy` (or a bare `PartRef` when none names it).
fn part_ref_of(dev: &Device, group: Option<u16>, copy: Id<Part>) -> ew_schema::PartRef {
    dev.parts
        .iter()
        .find(|u| u.added == group && u.part.copy == copy)
        .map_or_else(|| ew_schema::PartRef::new(copy), |u| u.part.clone())
}

/// Another part `new` in the place of `old` among `dev`'s part uses `group`, its functions made to follow it
/// ([`follow_device`]): an own contact beyond the old part's, whose piece another function had, takes a piece left; the
/// names the program gave are given again, and one a person typed is said to stay. Whether anything changed.
fn settle(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    (old, new): (&LibCopy<Part>, &LibCopy<Part>),
    group: Option<u16>,
) -> Result<bool, CmdError> {
    if new.item.function_template.is_empty()
        || crate::normalise::valve_functions::valve_part(tx, dev).is_some()
    {
        return Ok(false);
    }
    let new_ref = part_ref_of(dev, group, new.id);
    let mut functions: Vec<Arc<Function>> = (tx.functions_of_device(dev.id).into_iter())
        .filter_map(|f| tx.get::<Function>(f))
        .filter(|f| {
            group_of(f, &dev.parts) == group
                && matches!(f.kind, FunctionKind::Normal | FunctionKind::BlackBox)
        })
        .collect();
    functions.sort_by_key(|f| f.id);
    // A bare box (a definition without points of its own) always pairs its pins by name, also when a fork replaces
    // its original (`is_version_of`) or when an added part is replaced.
    if part_lay::is_version_of(old, &new.item) {
        let boxes: Vec<Follower> = functions
            .into_iter()
            .filter(|f| is_bare_box(tx, f) && !tx.box_settled(f.id))
            .map(|f| (f, None))
            .collect();
        if boxes.is_empty() {
            return Ok(false);
        }
        return Ok(take_pieces(tx, dev.id, &boxes, &new_ref, &new.item)?.changed);
    }
    let follows: Vec<Option<(Id<Part>, usize)>> = (functions.iter())
        .map(|f| followed(tx, &dev.parts, f, None))
        .collect();
    let has = ew_derive::piece_owners((functions.iter().zip(&follows)).filter_map(|(f, now)| {
        if is_bare_box(tx, f) && !tx.box_settled(f.id) {
            return None;
        }
        let (_, n) = now.filter(|(p, _)| *p == new.id)?;
        Some((f.id, n, &**f))
    }));
    for (f, n) in &has {
        if tx.box_settled(*f) {
            continue;
        }
        let def = tx.require::<LibCopy<FnDef>>(entry_def(&new.item.function_template[*n]))?;
        typed_names_stay(tx, dev.id, *f, &new_ref, &entry_cps(&new.item, *n, &def.item));
    }
    if group.is_some() {
        let boxes: Vec<Follower> = functions
            .iter()
            .filter(|f| is_bare_box(tx, f) && !tx.box_settled(f.id))
            .cloned()
            .map(|f| (f, None))
            .collect();
        let taken = if boxes.is_empty() {
            false
        } else {
            take_pieces(tx, dev.id, &boxes, &new_ref, &new.item)?.changed
        };
        let functions: Vec<Follower> = functions.into_iter().map(|f| (f, None)).collect();
        return Ok(name_again(tx, dev, &functions, &[])? || taken);
    }
    // One that had a piece of the old part and follows none of the new stays as it was: its pins decided that.
    let base = (tx.base_row(&(Kind::Device, dev.id.cast()))).and_then(|r| r.get::<Device>().cloned());
    let had: Vec<(Id<Function>, usize, Arc<Function>)> = (functions.iter())
        .filter_map(|f| {
            tx.base_row(&(Kind::Function, f.id.cast()))?
                .get::<Function>()
                .cloned()
        })
        .filter_map(|f| {
            let (_, n) = followed(tx, &base.as_ref()?.parts, &f, None).filter(|(p, _)| *p == old.id)?;
            Some((f.id, n, f))
        })
        .collect();
    let had = ew_derive::piece_owners(had.iter().map(|(id, n, f)| (*id, *n, &**f)));
    let functions: Vec<_> = (functions.into_iter().zip(follows))
        .filter(|(f, now)| match now {
            Some((p, _)) => *p == new.id,
            None => !had.contains_key(&f.id),
        })
        .map(|(f, _)| (f.clone(), has.get(&f.id).copied()))
        .collect();
    let taken = take_pieces(tx, dev.id, &functions, &new_ref, &new.item)?;
    Ok(name_again(tx, dev, &functions, &taken.left)? || taken.changed)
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
    // A box draws its function's pins itself.
    let mut drawn = rep.box_.clone().filter(|_| rep.functions.first() == Some(&f));
    for c in drawn.iter_mut().flat_map(|b| &mut b.cps) {
        c.idx = to(c.idx).unwrap_or(c.idx);
    }
    if pins != rep.pin_map || drawn.is_some() && drawn != rep.box_ {
        tx.update::<Representation>(r, |x| {
            x.pin_map = pins;
            x.box_ = drawn.or_else(|| x.box_.take());
        })?;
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
    let left: BTreeMap<u16, &ew_schema::PartRef> = (before.parts.iter())
        .filter_map(|u| u.added.filter(|n| !now.contains(n)).map(|n| (n, &u.part)))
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
        let number = words::part_use(tx, part);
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
    if same && matches!(change, Change::Updated(..))
        || !matches!(func.kind, FunctionKind::Normal | FunctionKind::BlackBox)
        || is_bare_box(tx, &func)
    {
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
    if def_copy.item.cps.is_empty() {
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
    let mut renamed: Vec<ew_l10n::TextArg> = Vec::new();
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
            Some((n, now_name)) => {
                kept.insert(*idx, *n);
                if n != idx {
                    remap.insert((f, *idx), *n);
                }
                // D3: a symbol keeps its points; where a wired point prints another number (and no typed override
                // hides it), say so.
                if same
                    && now_name != designation
                    && !func
                        .cp_overrides
                        .iter()
                        .any(|o| o.idx == *idx && o.designation.is_some() && !o.by_program)
                    && !attached(tx, f, *idx).is_empty()
                {
                    renamed.push(
                        text!(
                            "notice-library-update-pin-renamed",
                            designation.clone(),
                            now_name.clone()
                        )
                        .into(),
                    );
                }
            }
            None => {
                // Something on a pin the new part lacks: with the same FnDef it would be left on no pin, so the change
                // is refused, as `library.update` refuses it; with another the function stays as it was.
                if let Some(what) = attached(tx, f, *idx).into_iter().next() {
                    let number = words::part_use(tx, &part_ref_of(dev, group, new.id));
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
        if !renamed.is_empty() {
            tx.notice(text!(
                "notice-library-update-pins-by-position",
                words::function(tx, f),
                words::comma_list(renamed)
            ));
        }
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
            .then(|| symbol_for(tx, Some(entry), def, &rep.rep_type, page.grid))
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
        if let (None, Some(renamed), false) = (kept.get(&o.idx), &o.designation, o.by_program) {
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

/// The symbol a command draws a function of FnDef `def`, following `entry` (`None`: none), with as `rep_type` on a page
/// of grid `grid`: of the project's symbols the one that draws the piece (`ew_derive::placed_symbol`); `None` where there
/// is none, and where the piece's own symbol stands on another grid, as a command makes no copy on the page's.
pub(crate) fn symbol_for(
    tx: &TxBuilder<'_>,
    entry: Option<&TemplateFn>,
    def: Id<FnDef>,
    rep_type: &RepType,
    grid: Grid,
) -> Option<Id<SymbolDef>> {
    let held: Vec<Arc<LibCopy<SymbolDef>>> = tx.iter::<LibCopy<SymbolDef>>();
    let kinds = std::slice::from_ref(rep_type);
    ew_derive::placed_symbol(
        entry,
        def,
        Some(kinds),
        Some(grid),
        held.iter().map(AsRef::as_ref),
    )
    .filter(|s| s.item.grid == grid)
    .map(|s| s.id)
}

/// Says that `device` is not drawn on a page of grid `grid` because its piece's own symbol stands on another, where that
/// is so: [`symbol_for`] gave none.
pub(crate) fn says_other_grid(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    entry: Option<&TemplateFn>,
    grid: Grid,
) -> bool {
    let own = (entry.and_then(ew_derive::piece_symbol_copy))
        .and_then(|c| tx.get::<LibCopy<SymbolDef>>(Id::from_uuid(c)));
    let other = own.is_some_and(|s| s.item.grid != grid);
    if other {
        tx.notice_naming(device, |tag| text!("notice-own-symbol-other-grid", tag));
    }
    other
}
