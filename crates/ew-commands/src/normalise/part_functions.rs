// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_functions` (doc 07 §5.11): a device is drawn as its part draws it, whichever way the part came to
//! be drawn otherwise, in the same step: its part replaced by one drawn otherwise (`part.assign`, `fields.set` of
//! `parts`), or the copy it uses changed to draw otherwise (`library.update`, Save of a
//! part in Parts, `part.edit_copy`).
//!
//! - **Trigger.** (a) A device of the transaction whose `parts` differ from the base snapshot where, within one group of
//!   part uses (the device's own, or one added part by its number, `PartUse.added`), one part copy left and one joined
//!   (a replacement, as `part_placements` reads it), or its own part left and none joined; (b) a part copy of the
//!   transaction whose function template differs from the base snapshot, for each device that uses it. A valve whose
//!   part is replaced is N-FL-1's (`valve_functions` makes a valve's functions follow its part).
//! - **Which piece** (`ew_derive::pieces_after`, the one answer of this and of what the part dialog judges). Each
//!   function that had a piece of the old part in the base snapshot (`ew_derive::formers`; a replacement takes only those
//!   of its own group) takes the piece that one gives: of a corrected part its paired piece, of another part one of its
//!   category and contact kind, by the pins it prints, then the first left, the drawn and wired ones first.
//! - **No piece left** (one step, [`leave`]): a function neither drawn nor wired goes; any other stays as it was drawn,
//!   names no piece and keeps the pins it printed, with a line that names those a symbol draws. The main function takes
//!   the new main entry instead.
//! - **Every other function** of the group takes a piece left ([`settle`]), and each piece without a function, of a
//!   corrected part only one the correction added, gets an undrawn one.
//! - **Effect.** The function takes the piece's FnDef and index (`def`, `template_entry`); one that keeps its FnDef takes
//!   the index alone. Its CPs are matched by the
//!   names each goes by (`ew_derive::pin_names`, ASCII case-insensitive; a typed rename on the device belongs to the pin)
//!   with the CPs the entry gives it (`TemplateFn::function_cps`), between two versions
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
//!
//! **Pin names** (doc 07 §3.3.1, [`name_again`], once for each device the step changes): a name the program gave goes
//! when the function's part names its pins otherwise than before, and what would then print the same is numbered on;
//! one a person typed stays, with a notice. A change of a part's pins alone brings its devices here too.
//!
//! Idempotent: a function that followed follows an entry of a part use of its device, so it is not taken again, and one
//! left without a piece is left the same way again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_derive::part_lay;
use ew_derive::{OwnFunction, TakenPiece};
use ew_ids::Id;
use ew_mltext::{Ident, natural_key};
use ew_schema::{
    ContactKind, Device, FnDef, FnRole, Function, FunctionKind, KeyedList, Kind, LibCopy, LibRef, Page, Part,
    PinMapEntry, RepType, Representation, SymbolDef, TemplateFn, template_entry_of_function,
};
use ew_units::{Grid, Pt2};

use crate::commands::added_part::{
    HeldBy, Hold, drop_marked_names, function_hold, name_pins, numbered, printed, printed_beside,
    program_name, unmarked,
};
use crate::commands::connection::follow_moved_cps;
use crate::commands::library_update::{apply_remap, attached, attached_except_module, say_renamed};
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
        // The devices whose parts, or whose parts' pins, this step changes: their pins are named at the end.
        let mut named: BTreeSet<Id<Device>> = BTreeSet::new();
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
            // A use that joined, left or changed its part, the first own part included: the pins are named at the end.
            let uses = |d: &Device| -> BTreeSet<(Option<u16>, Id<Part>)> {
                d.parts.iter().map(|u| (u.added, u.part.copy)).collect()
            };
            if uses(&before) != uses(&dev) {
                named.insert(dev.id);
            }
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
                    // Its own part removed: nothing takes the place of its pieces.
                    if let ([left], [], None) = (left.as_slice(), joined.as_slice(), group) {
                        changed |= leave_removed(tx, &dev, *left)?;
                    }
                    continue;
                };
                let (Some(old), Some(new)) =
                    (tx.get::<LibCopy<Part>>(*left), tx.get::<LibCopy<Part>>(*joined))
                else {
                    continue;
                };
                let change = Change::Replaced(&old, &new);
                let followed = follow_device(tx, &dev, change, group)?;
                changed |= followed.changed;
                if group.is_some() || followed_own(tx, &before) {
                    changed |= settle(tx, &dev, change, group, &followed.had)?;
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
            let drawn_anew = old.item.function_template != new.item.function_template;
            if !drawn_anew && old.item.cp_pattern == new.item.cp_pattern {
                continue;
            }
            let mut users: Vec<Arc<Device>> = tx
                .iter::<Device>()
                .into_iter()
                .filter(|d| d.parts.iter().any(|u| u.part.copy == new.id))
                .collect();
            users.sort_by_key(|d| d.id);
            named.extend(users.iter().map(|d| d.id));
            // Pins alone: nothing is drawn anew.
            if !drawn_anew {
                continue;
            }
            let change = Change::Updated(&old.item, &new);
            for dev in users {
                let groups: BTreeSet<Option<u16>> = (dev.parts.iter())
                    .filter(|u| u.part.copy == new.id)
                    .map(|u| u.added)
                    .collect();
                for group in groups {
                    let followed = follow_device(tx, &dev, change, group)?;
                    changed |= followed.changed;
                    // A part that had no pieces gave none to follow: as the device's own part or an added one it
                    // takes them all the same. Else a use none of whose functions had a piece is left alone.
                    let first = old.item.function_template.is_empty()
                        && (group.is_some() || dev.own_part().is_some_and(|u| u.part.copy == new.id));
                    if first || !followed.had.is_empty() {
                        changed |= settle(tx, &dev, change, group, &followed.had)?;
                    }
                }
            }
        }
        for id in named {
            if let Some(dev) = tx.get::<Device>(id) {
                changed |= name_again(tx, &dev)?;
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
        behind: Vec::new(),
        def,
    })
}

/// What [`take_pieces`] did.
struct Taken {
    /// The entries of the part that have a function now.
    entries: BTreeSet<usize>,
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
    let pieces = ew_derive::part_pins(&own, part, &|r| def_of(tx, r));
    let mut out = Taken {
        entries: functions.iter().filter_map(|(_, piece)| *piece).collect(),
        changed: false,
    };
    for ((f, _), found) in (functions.into_iter().zip(pieces)).filter(|((_, piece), _)| piece.is_none()) {
        if let Some(found) = found.filter(|t| t.whole) {
            out.entries.insert(found.entry);
            out.changed |= take_entry(tx, device, f, part_ref, part, &found)?;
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
    let named = ew_model::piece_owners(functions.iter().filter_map(|f| {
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
    let mut changed = taken.changed;
    if dev.aspects.terminal.is_none() {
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
            changed |= insert_entry(tx, dev.id, n, def, FnRole::Aux, KeyedList::default(), None)?;
        }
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
                    .and_then(|(_, names)| names.first().cloned())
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
                o.by_program = false;
            }
            // A number stays here: `name_again` says whether it goes.
            if o.by_program { Some(o) } else { unmarked(o) }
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

/// A function of a device as [`name_again`] settles it.
struct Printed {
    f: Id<Function>,
    /// Never numbered: the main function, a port, what is no contact or box, and a contact left without a piece.
    fixed: bool,
    /// Left without a piece ([`ew_model::left_over`]).
    kept: bool,
    /// The group of part uses it belongs to, and the copy whose piece it has.
    group: Option<u16>,
    of: Option<Id<Part>>,
    used: bool,
    numbered: bool,
    /// The names it prints, folded: those a person typed, and the others.
    typed: Vec<String>,
    names: Vec<String>,
    /// Whether it prints what it did before the step.
    stood: bool,
    /// Those of its names before the step that another function printed too, where the program had given it none.
    twice: BTreeSet<String>,
}

impl Printed {
    /// Its place in the order: in use and named by its part, then free and named by its part, then in use with a number,
    /// then free with one; of the first, what prints what it did; the device's own part before the added ones.
    fn order(&self) -> (u8, bool, Option<u16>, bool, Id<Function>) {
        let rank = u8::from(!self.used) + 2 * u8::from(self.numbered);
        (
            rank,
            rank == 0 && !self.stood,
            self.group,
            self.of.is_none(),
            self.f,
        )
    }

    /// Whether `name` is taken for `self` by another function: one a person typed, or one of a function `settled`
    /// already. What one part use prints twice by its own names is the part's business, and a contact the device's own
    /// part names does not give way to one left without a piece, which EW-CORE-045 reports beside it.
    fn taken(&self, name: &str, all: &[Printed], settled: &BTreeSet<Id<Function>>) -> bool {
        let own_use = |o: &Printed| {
            self.of.is_some() && (o.group, o.of) == (self.group, self.of) && !o.numbered && !self.numbered
        };
        let beside = |o: &Printed| o.kept && self.group.is_none() && self.of.is_some();
        all.iter().filter(|o| o.f != self.f).any(|o| {
            o.typed.iter().any(|n| n == name)
                || settled.contains(&o.f) && !own_use(o) && !beside(o) && o.names.iter().any(|n| n == name)
        })
    }
}

/// The pin names of the functions of `dev` once its parts and their pins are in place (doc 07 §3.3.1), asked once for
/// each device of the step. A name the program gave stands while its part calls the pins what it did before the step,
/// else it goes. Settled in the order of [`Printed::order`], a function that would print a name taken is numbered on
/// ([`name_pins`], which says what its pins printed): the device's own free contacts one by one, an added part's free
/// ones together. What printed a name twice before the step without a number does so still, and a typed name stays.
/// What changes at a wire without a number is said as matched by pin order. A terminal's, a strip's, a cable's and a
/// valve's functions are named by other rules. Whether a name changed.
pub(crate) fn name_again(tx: &mut TxBuilder<'_>, dev: &Device) -> Result<bool, CmdError> {
    if other_rules(tx, dev) {
        return Ok(false);
    }
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    let overrides = |tx: &TxBuilder<'_>| -> Vec<KeyedList<ew_schema::CpOverride>> {
        (functions.iter())
            .filter_map(|f| tx.get::<Function>(*f).map(|x| x.cp_overrides.clone()))
            .collect()
    };
    let start = overrides(tx);
    let base = ew_derive::Q::new(tx.base_model());
    let redone = redone_names(tx, &base, dev, &functions)?;
    let all = printed_names(tx, &base, dev, &functions)?;

    let mut order: Vec<&Printed> = all.iter().filter(|p| !p.fixed).collect();
    order.sort_by_key(|p| p.order());
    let mut settled: BTreeSet<Id<Function>> = all.iter().filter(|p| p.fixed).map(|p| p.f).collect();
    let mut aside: Vec<&Printed> = Vec::new();
    for p in &order {
        let doubled: Vec<&String> = (p.names.iter()).filter(|n| p.taken(n, &all, &settled)).collect();
        if doubled.iter().all(|n| p.twice.contains(*n)) {
            settled.insert(p.f);
        } else {
            aside.push(p);
        }
    }
    let mut done: BTreeSet<Id<Function>> = BTreeSet::new();
    for p in &aside {
        if done.contains(&p.f) {
            continue;
        }
        let group: Vec<Id<Function>> = if p.used || p.group.is_none() {
            vec![p.f]
        } else {
            (order.iter())
                .filter(|o| o.group == p.group && !o.used)
                .filter(|o| !o.numbered || aside.iter().any(|a| a.f == o.f))
                .map(|o| o.f)
                .collect()
        };
        for f in &group {
            settled.remove(f);
        }
        let (others, before) = {
            let now = ew_derive::Q::new(tx.planning_model()?);
            let mut others: Vec<String> = settled.iter().flat_map(|f| printed(&now, *f)).collect();
            others.extend(all.iter().filter(|o| o.f != p.f).flat_map(|o| o.typed.clone()));
            let mut before = BTreeMap::new();
            for f in group.iter().filter(|f| base.functions().contains(**f)) {
                let was = base.get::<ew_derive::FunctionCps>(*f);
                let is = now.get::<ew_derive::FunctionCps>(*f);
                before.extend((was.iter().zip(is.iter())).map(|(a, b)| ((*f, b.idx), a.designation.clone())));
            }
            (others, before)
        };
        if let Some(said) = name_pins(tx, dev.id, &group, Some((&others, &before)))? {
            tx.notice(said);
        }
        done.extend(group.iter().copied());
        settled.extend(group);
    }

    // What prints its part's new names with no line of its own yet.
    let mut renamed = Vec::new();
    for f in redone.into_iter().filter(|f| !done.contains(f)) {
        if tx.get::<Function>(f).is_none_or(|x| numbered(&x)) {
            continue;
        }
        let moved: Vec<(u16, String, String)> = {
            let now = ew_derive::Q::new(tx.planning_model()?);
            let was = base.get::<ew_derive::FunctionCps>(f);
            let is = now.get::<ew_derive::FunctionCps>(f);
            (was.iter().zip(is.iter()))
                .filter(|(a, b)| a.designation != b.designation)
                .map(|(a, b)| (b.idx, a.designation.clone(), b.designation.clone()))
                .collect()
        };
        renamed.extend(
            (moved.into_iter())
                .filter(|(idx, _, _)| !attached(tx, f, *idx).is_empty())
                .map(|(_, was, is)| (f, was, is)),
        );
    }
    if let Some((first, _, _)) = renamed.first() {
        say_renamed(tx, vec![(*first, renamed)], true);
    }
    Ok(overrides(tx) != start)
}

/// The names the program gave go from each function of `functions` whose part calls its pins otherwise than before the
/// step (`base`), and from a contact that had no piece and has one now, unless a part or a person gives one of its
/// part's names to another function: that one is numbered still. Those functions. One named again in this step keeps
/// what it was given.
fn redone_names(
    tx: &mut TxBuilder<'_>,
    base: &ew_derive::Q,
    dev: &Device,
    functions: &[Id<Function>],
) -> Result<Vec<Id<Function>>, CmdError> {
    let given = |x: &Function| -> BTreeSet<String> {
        (x.cp_overrides.iter())
            .filter(|o| o.by_program)
            .filter_map(|o| o.designation.as_ref().map(|d| fold(d.as_str())))
            .collect()
    };
    let part_names = |q: &ew_derive::Q, f: Id<Function>| -> Vec<String> {
        let mut names: Vec<String> = (q.get::<ew_derive::FunctionCps>(f).iter())
            .filter_map(|c| ew_derive::base_cp_designation(q, f, c.idx))
            .map(|n| fold(&n))
            .collect();
        names.sort();
        names
    };
    let mut redone = Vec::new();
    let drop: Vec<Id<Function>> = {
        let now = ew_derive::Q::new(tx.planning_model()?);
        // Whether a function other than `f` prints `name` as its part or a person gives it.
        let held = |f: Id<Function>, name: &str| {
            functions.iter().filter(|o| **o != f).any(|&o| {
                let marked = |idx| {
                    let x = now.functions().get(o);
                    x.is_some_and(|x| x.cp_overrides.iter().any(|v| v.idx == idx && v.by_program))
                };
                let cps = now.get::<ew_derive::FunctionCps>(o);
                cps.iter().any(|c| fold(&c.designation) == name && !marked(c.idx))
            })
        };
        let mut drop = Vec::new();
        for &f in functions {
            let (Some(was), Some(is)) = (base.functions().get(f), now.functions().get(f)) else {
                continue;
            };
            if was.device != Some(dev.id) || given(was).is_empty() || ew_model::left_over(is) {
                continue;
            }
            if ew_model::left_over(was) && part_names(&now, f).iter().any(|n| held(f, n)) {
                continue;
            }
            if ew_model::left_over(was) || part_names(base, f) != part_names(&now, f) {
                redone.push(f);
                if given(is).is_subset(&given(was)) {
                    drop.push(f);
                }
            }
        }
        drop
    };
    for f in drop {
        drop_marked_names(tx, f)?;
    }
    Ok(redone)
}

/// Each function of `functions` of `dev` as [`name_again`] settles it.
fn printed_names(
    tx: &mut TxBuilder<'_>,
    base: &ew_derive::Q,
    dev: &Device,
    functions: &[Id<Function>],
) -> Result<Vec<Printed>, CmdError> {
    let held: Vec<(Arc<Function>, Option<Id<Part>>)> = (functions.iter())
        .filter_map(|f| tx.get::<Function>(*f))
        .map(|x| {
            let of = followed(tx, &dev.parts, &x, None).map(|(part, _)| part);
            (x, of)
        })
        .collect();
    let now = ew_derive::Q::new(tx.planning_model()?);
    let sorted = |mut names: Vec<String>| {
        names.sort();
        names
    };
    Ok((held.into_iter())
        .map(|(x, of)| {
            let f = x.id;
            let (typed, names): (Vec<_>, Vec<_>) = (now.get::<ew_derive::FunctionCps>(f).iter())
                .map(|c| {
                    let typed = (x.cp_overrides.iter())
                        .any(|o| o.idx == c.idx && o.designation.is_some() && !o.by_program);
                    (typed, fold(&c.designation))
                })
                .partition(|(typed, _)| *typed);
            let was = base.functions().get(f);
            let before: Vec<String> = was
                .map(|_| printed(base, f).iter().map(|n| fold(n)).collect())
                .unwrap_or_default();
            let twice = match was {
                Some(was) if was.device == Some(dev.id) && !numbered(was) => {
                    let beside = printed_beside(base, dev.id, &[f]);
                    (before.iter().filter(|n| beside.iter().any(|b| fold(b) == **n)))
                        .cloned()
                        .collect()
                }
                _ => BTreeSet::new(),
            };
            let names: Vec<String> = names.into_iter().map(|(_, n)| n).collect();
            let typed: Vec<String> = typed.into_iter().map(|(_, n)| n).collect();
            let all = names.iter().chain(&typed).cloned().collect();
            let kept = ew_model::left_over(&x);
            Printed {
                f,
                fixed: x.role == FnRole::Main
                    || !matches!(x.kind, FunctionKind::Normal | FunctionKind::BlackBox)
                    || x.bus_port.is_some()
                    || kept,
                kept,
                group: group_of(&x, &dev.parts),
                of,
                used: now.idx().reps_of_function(f).next().is_some()
                    || !now.idx().connected_cps_of_function(f).is_empty(),
                numbered: numbered(&x),
                typed,
                names,
                stood: sorted(all) == sorted(before),
                twice,
            }
        })
        .collect())
}

/// The part use of `dev` in `group` carrying copy `copy` (or a bare `PartRef` when none names it).
fn part_ref_of(dev: &Device, group: Option<u16>, copy: Id<Part>) -> ew_schema::PartRef {
    dev.parts
        .iter()
        .find(|u| u.added == group && u.part.copy == copy)
        .map_or_else(|| ew_schema::PartRef::new(copy), |u| u.part.clone())
}

/// What follows once the functions of the group `group` of `dev` that had a piece of the part before took theirs
/// (`had`, [`follow_device`]): every other function of the group takes a piece left, one a person typed is said to
/// stay, and each piece without a function gets an undrawn one, of a corrected part only a piece the correction added.
/// Whether anything changed.
fn settle(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    change: Change<'_>,
    group: Option<u16>,
    had: &BTreeMap<Id<Function>, Option<usize>>,
) -> Result<bool, CmdError> {
    let new = change.part();
    let template = &new.item.function_template;
    if template.is_empty() || crate::normalise::valve_functions::valve_part(tx, dev).is_some() {
        return Ok(false);
    }
    let updated = matches!(change, Change::Updated(..));
    let version = change.version();
    let new_ref = part_ref_of(dev, group, new.id);
    let mut functions: Vec<Arc<Function>> = (tx.functions_of_device(dev.id).into_iter())
        .filter_map(|f| tx.get::<Function>(f))
        .filter(|f| {
            group_of(f, &dev.parts) == group
                && matches!(f.kind, FunctionKind::Normal | FunctionKind::BlackBox)
        })
        .collect();
    functions.sort_by_key(|f| f.id);
    // The others that name an entry nobody took keep it.
    let taken_had: BTreeSet<usize> = had.values().copied().flatten().collect();
    let others = (functions.iter()).filter(|f| !had.contains_key(&f.id) && !is_bare_box(tx, f));
    let named = ew_model::piece_owners(others.filter_map(|f| {
        let n = f.template_entry.map(usize::from)?;
        let names = template.get(n).is_some_and(|t| entry_def(t) == f.def);
        (names && !taken_had.contains(&n)).then_some((f.id, n, &**f))
    }));
    let followers: Vec<Follower> = (functions.iter())
        .filter_map(|f| {
            // A bare box (a definition without points of its own) always pairs its pins by name, also when a fork
            // replaces its original (`is_version_of`) or when an added part is replaced.
            if is_bare_box(tx, f) {
                return (!updated && !tx.box_settled(f.id)).then(|| (f.clone(), None));
            }
            let piece = match had.get(&f.id) {
                // One the part has no piece for stays as [`follow_device`] left it.
                Some(n) => Some((*n)?),
                None => named.get(&f.id).copied(),
            };
            Some((f.clone(), piece))
        })
        .collect();
    let taken = take_pieces(tx, dev.id, &followers, &new_ref, &new.item)?;
    let mut changed = taken.changed;
    // A terminal's levels, a strip and a cable are their parts' by other rules.
    if dev.aspects.terminal.is_none() && dev.aspects.strip.is_none() && dev.aspects.cable.is_none() {
        let mut filled = taken.entries;
        filled.extend(taken_had);
        let boxed = functions.iter().any(|f| is_bare_box(tx, f));
        let pieces = if version {
            ew_derive::new_pieces(change.was().0, &new.item, &|r| def_of(tx, r))
        } else {
            (0..template.len()).collect()
        };
        for n in pieces.into_iter().filter(|n| !filled.contains(n)) {
            let Some(def) = tx.get::<LibCopy<FnDef>>(entry_def(&template[n])) else {
                continue;
            };
            // A function without a pin of its own (a mark) is drawn, never placed; a box that stays is the box piece.
            if def.item.is_mark() || boxed && def.item.cps.is_empty() {
                continue;
            }
            changed |= insert_entry(tx, dev.id, n, &def, FnRole::Aux, KeyedList::default(), group)?;
        }
    }
    Ok(changed)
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

/// The undrawn function of `device` for entry `n` of its own part, or of its added part `added`, on the FnDef copy
/// `def`: its ID `v5(device, entry)` (an added part's as [`ew_ids::v5::added_function_id`] makes it), or, when that is
/// a kept record, `v5` of it and the entry again, until a free one. Whether one was made: `false` where no ID was free.
pub(crate) fn insert_entry(
    tx: &mut TxBuilder<'_>,
    device: Id<Device>,
    n: usize,
    def: &LibCopy<FnDef>,
    role: FnRole,
    cp_overrides: KeyedList<ew_schema::CpOverride>,
    added: Option<u16>,
) -> Result<bool, CmdError> {
    let index = u32::try_from(n).unwrap_or(u32::MAX);
    let mut id: Id<Function> = match added {
        Some(part) => ew_ids::v5::added_function_id(device, part, index),
        None => ew_ids::v5::template_function_id(device, index),
    };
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
        added,
        extra: ew_schema::Extra::new(),
    })?;
    Ok(true)
}

/// How a device's part came to be drawn otherwise: replaced (the copy that left and the one that joined), or its copy
/// changed (its item in the base snapshot, the copy now).
#[derive(Clone, Copy)]
enum Change<'a> {
    Replaced(&'a LibCopy<Part>, &'a LibCopy<Part>),
    Updated(&'a Part, &'a LibCopy<Part>),
}

impl<'a> Change<'a> {
    /// The part the device uses now.
    fn part(&self) -> &'a LibCopy<Part> {
        match *self {
            Change::Replaced(_, new) | Change::Updated(_, new) => new,
        }
    }

    /// The part it used before, as it was, and its copy.
    fn was(&self) -> (&'a Part, Id<Part>) {
        match *self {
            Change::Replaced(old, _) => (&old.item, old.id),
            Change::Updated(old, new) => (old, new.id),
        }
    }

    /// Whether the part is the one before, corrected.
    fn version(&self) -> bool {
        match *self {
            Change::Replaced(old, new) => part_lay::is_version_of(old, &new.item),
            Change::Updated(..) => true,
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

/// What [`follow_device`] did for one group of part uses.
struct Followed {
    /// The functions that had a piece of the part before, each with the piece it takes; `None`: there is none for it.
    had: BTreeMap<Id<Function>, Option<usize>>,
    changed: bool,
}

/// Whether the functions of `dev` are made by other rules, so that none of them is left without a piece here.
fn other_rules(tx: &TxBuilder<'_>, dev: &Device) -> bool {
    dev.aspects.terminal.is_some()
        || dev.aspects.strip.is_some()
        || dev.aspects.cable.is_some()
        || crate::normalise::valve_functions::valve_part(tx, dev).is_some()
}

/// The functions of the group `group` of `dev` that had a piece of the part before made to take theirs
/// (`ew_derive::pieces_after`), and those the part has none for left ([`leave`]), with a line that names the drawn ones.
fn follow_device(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    change: Change<'_>,
    group: Option<u16>,
) -> Result<Followed, CmdError> {
    let mut out = Followed {
        had: BTreeMap::new(),
        changed: false,
    };
    // A valve's functions follow a part that takes another's place by N-FL-1.
    if matches!(change, Change::Replaced(..))
        && crate::normalise::valve_functions::valve_part(tx, dev).is_some()
    {
        return Ok(out);
    }
    let new = change.part();
    let (old, copy) = change.was();
    let had = ew_derive::formers(&ew_derive::Q::new(tx.base_model()), dev.id, group, copy);
    let pieces = ew_derive::pieces_after(&had, old, &new.item, change.version(), &|r| def_of(tx, r));
    let other = other_rules(tx, dev);
    let mut drawn = Vec::new();
    let mut wired = Vec::new();
    for (former, n) in had.into_iter().zip(pieces) {
        let f = former.f;
        // A bare box maps its pins by its own rule.
        let bare = former.own.def.cps.is_empty();
        let may_leave = !former.own.main && !bare && !other;
        if !bare && tx.box_settled(f) {
            // An earlier pass dealt with it. Where it went, a new function may stand under its ID since.
            let now = tx.get::<Function>(f);
            let new_one = n.is_none() && now.as_ref().is_some_and(|x| !ew_model::left_over(x));
            if !new_one {
                let kept = now.as_ref().is_some_and(|x| ew_model::left_over(x));
                out.had.insert(f, if kept { None } else { n });
            }
            continue;
        }
        // One the command has made anew already follows the part.
        let was_def = tx.base_row(&(Kind::Function, f.cast()));
        let was_def = was_def.and_then(|r| r.get::<Function>().map(|x| x.def));
        if let Some(now) = tx.get::<Function>(f).filter(|x| Some(x.def) != was_def) {
            let entry = followed(tx, &dev.parts, &now, None).filter(|(p, _)| *p == new.id);
            out.had.insert(f, entry.map(|(_, n)| n));
            continue;
        }
        // The own part's contacts and an added part's alike, as the dialog judges both (`use_fit`).
        let took = match n {
            Some(n) => Some((n, follow(tx, dev, f, change, former.was, n, may_leave)?)),
            None => None,
        };
        match took {
            Some((n, Follow::Done(changed))) => {
                out.had.insert(f, Some(n));
                out.changed |= changed;
            }
            Some((_, Follow::Kept)) if may_leave => {
                out.had.insert(f, None);
                out.changed |= leave(tx, f)?.1;
            }
            Some((n, Follow::Kept)) => {
                out.had.insert(f, Some(n));
            }
            // The part has no piece for it, or none with the pins something is on.
            None | Some((_, Follow::Lost)) if may_leave => {
                out.had.insert(f, None);
                let (said, changed) = leave(tx, f)?;
                match said {
                    Some(Said::Drawn(pins, place)) => drawn.push((pins, place)),
                    Some(Said::Wired(pins)) => wired.extend(pins),
                    None => {}
                }
                out.changed |= changed;
            }
            None | Some((_, Follow::Lost)) => {
                out.had.insert(f, None);
            }
        }
        if !bare {
            tx.settle_box(f);
        }
    }
    // A part without pieces (a placeholder) has no contact at all, which needs no line.
    if new.item.function_template.is_empty() || drawn.is_empty() && wired.is_empty() {
        return Ok(out);
    }
    let device = words::device(tx, dev.id);
    let number = words::part_use(tx, &part_ref_of(dev, group, new.id));
    if !drawn.is_empty() {
        drawn.sort();
        let one = drawn.len() == 1;
        let at = |(pins, place): (String, String)| {
            text!("notice-part-drawing-kept-contact-at", pins, place).into()
        };
        let list = words::and_list(drawn.into_iter().map(at).collect());
        let (device, number) = (device.clone(), number.clone());
        tx.notice(if one {
            text!("notice-part-drawing-kept-contact-one", device, list, number)
        } else {
            text!("notice-part-drawing-kept-contact-many", device, list, number)
        });
    }
    // The wires on contacts nothing draws, which the drawn line cannot name.
    if !wired.is_empty() {
        wired.sort_by_key(|p| natural_key(p));
        wired.dedup();
        let one = wired.len() == 1;
        let pins = words::and_list(wired.into_iter().map(Into::into).collect());
        tx.notice(if one {
            text!("notice-part-drawing-kept-contact-wired-one", device, pins, number)
        } else {
            text!(
                "notice-part-drawing-kept-contact-wired-many",
                device,
                pins,
                number
            )
        });
    }
    Ok(out)
}

/// The functions of `dev` that had a piece of its own part `left`, which it has no longer, left without one ([`leave`]).
fn leave_removed(tx: &mut TxBuilder<'_>, dev: &Device, left: Id<Part>) -> Result<bool, CmdError> {
    // A valve's functions are told by the part that is gone, which the device had before.
    let before = tx.base_row(&(Kind::Device, dev.id.cast()));
    if (before.and_then(|r| r.get::<Device>().cloned())).is_none_or(|before| other_rules(tx, &before)) {
        return Ok(false);
    }
    let had = ew_derive::formers(&ew_derive::Q::new(tx.base_model()), dev.id, None, left);
    let mut changed = false;
    for former in had
        .into_iter()
        .filter(|f| !f.own.main && !f.own.def.cps.is_empty())
    {
        changed |= leave(tx, former.f)?.1;
    }
    Ok(changed)
}

/// What a function left without a piece is said with: where a symbol draws it and its pins, or, where none does, the
/// pins something is on.
enum Said {
    Drawn(String, String),
    Wired(Vec<String>),
}

/// Function `f`, for which its part has no piece any more (doc 07 §3.3.1 rule 5): one neither drawn nor wired goes; any
/// other stays as it was drawn, names no piece and keeps the pins it printed, as names the program gave. What is said of
/// it, and whether anything changed.
fn leave(tx: &mut TxBuilder<'_>, f: Id<Function>) -> Result<(Option<Said>, bool), CmdError> {
    if !tx.exists::<Function>(f) {
        return Ok((None, false));
    }
    let Some(hold) = function_hold(tx, f) else {
        tx.delete((Kind::Function, f.cast()))?;
        return Ok((None, true));
    };
    let base = ew_derive::Q::new(tx.base_model());
    let printed: Vec<(u16, String)> = (base.get::<ew_derive::FunctionCps>(f).iter())
        .map(|c| (c.idx, c.designation.clone()))
        .collect();
    let said = Some(match hold.by {
        HeldBy::Drawn(place) => Said::Drawn(hold.pins, place),
        HeldBy::Wired(_) => Said::Wired(
            (printed.iter())
                .filter(|(idx, _)| !attached(tx, f, *idx).is_empty())
                .map(|(_, name)| name.clone())
                .collect(),
        ),
    });
    let Some(was) = base.functions().get(f) else {
        return Ok((said, false));
    };
    let mut overrides: Vec<ew_schema::CpOverride> = was.cp_overrides.iter().cloned().collect();
    for (idx, name) in &printed {
        if let Ok(name) = Ident::from_input(name) {
            program_name(&mut overrides, *idx, name);
        }
    }
    let overrides = KeyedList::from_vec(overrides)
        .map_err(|e| CmdError::internal(format!("part_functions: the pin names of {f}: {e}")))?;
    let now = tx.require::<Function>(f)?;
    if now.template_entry.is_none() && now.cp_overrides == overrides {
        return Ok((said, false));
    }
    tx.update::<Function>(f, |x| {
        x.template_entry = None;
        x.cp_overrides = overrides;
    })?;
    // Its definition's points may stand at other indices than its piece drew them: what is on them follows.
    let after: BTreeSet<u16> = {
        let q = ew_derive::Q::new(tx.planning_model()?);
        q.get::<ew_derive::FunctionCps>(f).iter().map(|c| c.idx).collect()
    };
    let before: BTreeSet<u16> = printed.iter().map(|(idx, _)| *idx).collect();
    if before.len() == after.len() {
        let moved = before.into_iter().zip(after).filter(|(a, b)| a != b);
        apply_remap(tx, &moved.map(|(a, b)| ((f, a), b)).collect())?;
    }
    Ok((said, true))
}

/// The definition a template entry names, of those the transaction holds.
pub(crate) fn def_of(tx: &TxBuilder<'_>, r: &LibRef) -> Option<FnDef> {
    let def: Id<FnDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
    tx.get::<LibCopy<FnDef>>(def).map(|c| c.item.clone())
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

/// The CPs of function `f` in the base snapshot, each with the names it goes by (`ew_derive::pin_names`), the one it
/// prints first: a pin is found by one of them across a part change, so that a rename a person typed never blocks the
/// change and never goes while its pin stays.
fn base_names(tx: &TxBuilder<'_>, f: Id<Function>) -> Vec<(u16, Vec<String>)> {
    let q = ew_derive::Q::new(tx.base_model());
    (q.get::<ew_derive::FunctionCps>(f).iter())
        .map(|c| {
            let mut names = ew_derive::pin_names(&q, f, c.idx);
            if names.is_empty() {
                names.push(c.designation.to_string());
            }
            (c.idx, names)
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
/// `new` (`n` from [`ew_derive::pieces_after`]). A box and a function whose new piece is a box are not redrawn: the box
/// has the pins of the part, the other none.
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

/// What [`follow`] did: whether the function changed, or that it could not take its piece, with a line that says why,
/// or that something is on a pin the piece has not.
enum Follow {
    Done(bool),
    Kept,
    Lost,
}

/// Function `f` of `dev`, which had piece `was` of the part before, made to take piece `n` of the part now (`change`).
/// One that `keeps_wired` gets no other pins under something on them from another part.
fn follow(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    f: Id<Function>,
    change: Change<'_>,
    was: usize,
    n: usize,
    keeps_wired: bool,
) -> Result<Follow, CmdError> {
    let (Some(func), Some(base)) = (
        tx.get::<Function>(f),
        tx.base_row(&(Kind::Function, f.cast()))
            .and_then(|r| r.get::<Function>().cloned()),
    ) else {
        return Ok(Follow::Done(false));
    };
    let new = change.part();
    // One that follows another part of the device now stays with it.
    if followed(tx, &dev.parts, &func, None).is_some_and(|(p, _)| p != new.id) {
        return Ok(Follow::Done(false));
    }
    let template = &new.item.function_template;
    let same = entry_def(&template[n]) == func.def;
    // One that keeps its FnDef takes the place its piece has now; the command that changed the copy moved its pins.
    let moved = same && func.template_entry != u16::try_from(n).ok();
    if moved && matches!(change, Change::Updated(..)) {
        tx.update::<Function>(f, |x| x.template_entry = u16::try_from(n).ok())?;
        return Ok(Follow::Done(true));
    }
    if same && matches!(change, Change::Updated(..)) || is_bare_box(tx, &func) {
        return Ok(Follow::Done(false));
    }
    let entry = &template[n];
    let def = entry_def(entry);
    let Some(def_copy) = tx.get::<LibCopy<FnDef>>(def) else {
        return Ok(Follow::Done(false));
    };
    if def_copy.item.cps.is_empty() {
        return Ok(Follow::Done(false));
    }
    let name = words::device(tx, dev.id);
    let group = group_of(&func, &dev.parts);
    // The CPs before, from the base snapshot, each with the names it goes by (a typed rename belongs to the pin and
    // follows it), and those the entry gives.
    let before = base_names(tx, f);
    let after = entry_cps(&new.item, n, &def_copy.item);
    // With the same FnDef a CP goes to its index, which under another part may be another pin: where something is on a
    // pin and the piece has none of its name, the command (several devices, a script) leaves the contact as it stands.
    let has = |pin: &str| after.iter().any(|(_, d)| natural_key(d) == natural_key(pin));
    if keeps_wired
        && same
        && !change.version()
        && (before.iter())
            .any(|(idx, names)| !names.iter().any(|pin| has(pin)) && !attached(tx, f, *idx).is_empty())
    {
        return Ok(Follow::Lost);
    }
    // Between two versions of a part a pin that was renamed is its index.
    let ends = change
        .version()
        .then(|| followed_ends(tx, &base, (change.was().0, was), (&new.item, Some(n))));
    let mut remap: BTreeMap<(Id<Function>, u16), u16> = BTreeMap::new();
    let mut kept: BTreeMap<u16, u16> = BTreeMap::new();
    let mut renamed: Vec<(Id<Function>, String, String)> = Vec::new();
    // A contact with a number is judged and said by `name_again`.
    let has_number = numbered(&func);
    for (idx, names) in &before {
        let designation = &names[0];
        // With the same FnDef a CP keeps its index (a command that renamed a pin moved what is on it already); with
        // another, a CP is matched by its designation.
        let to = match &ends {
            _ if same => after.iter().find(|(n, _)| n == idx),
            Some(e) => (e.old.iter().position(|o| o.idx == *idx))
                .and_then(|k| e.to[k])
                .and_then(|k| after.iter().find(|(n, _)| *n == e.new[k].idx)),
            None => names
                .iter()
                .find_map(|name| after.iter().find(|(_, d)| fold(d) == fold(name))),
        };
        match to {
            Some((n, now_name)) => {
                kept.insert(*idx, *n);
                if n != idx {
                    remap.insert((f, *idx), *n);
                }
                // D3: a symbol keeps its points; where a wired point prints another number (and no typed override
                // hides it), say so, from the part's name for it.
                if same
                    && !has_number
                    && !names.contains(now_name)
                    && !func
                        .cp_overrides
                        .iter()
                        .any(|o| o.idx == *idx && o.designation.is_some())
                    && !attached(tx, f, *idx).is_empty()
                {
                    let was = names.last().unwrap_or(designation).clone();
                    renamed.push((f, was, now_name.clone()));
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
                    return Ok(Follow::Kept);
                }
            }
        }
    }
    // The same FnDef: its CPs follow the part by the CP derivation; only its pins were checked, and its place told.
    if same {
        if !renamed.is_empty() {
            say_renamed(tx, vec![(f, renamed)], false);
        }
        if moved {
            tx.update::<Function>(f, |x| x.template_entry = u16::try_from(n).ok())?;
        }
        if !change.version() {
            typed_names_stay(tx, dev.id, f, &part_ref_of(dev, group, new.id), &after);
        }
        return Ok(Follow::Done(moved));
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
            return Ok(Follow::Kept);
        };
        drawn.push((rep, symbol));
    }
    let stood: Vec<Vec<crate::geometry::RepCp>> = drawn.iter().map(|(rep, _)| rep_cps(tx, rep)).collect();
    apply_remap(tx, &remap)?;
    // A rename goes only with its pin, which the outcome says.
    for o in func.cp_overrides.iter() {
        if let (None, Some(renamed), false) = (kept.get(&o.idx), &o.designation, o.by_program) {
            let pin = before
                .iter()
                .find(|(i, _)| *i == o.idx)
                .map(|(_, names)| names[0].clone())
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
    if !change.version() {
        typed_names_stay(tx, dev.id, f, &part_ref_of(dev, group, new.id), &after);
    }
    Ok(Follow::Done(true))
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
