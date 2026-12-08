// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_functions` (doc 07 §5.11): a device is drawn as its part draws it, whichever way the part came to
//! be drawn otherwise, in the same step: its part replaced by one drawn otherwise (`part.assign`, `fields.set` of
//! `parts`, a Save that forks the part), or the copy it uses changed to draw otherwise (`library.update`, Save of a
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
//!   added part never the main function). The main function follows the new part's main entry, another own one the
//!   entry at its own index where that entry is no main entry, a function of an added part the entry at its own index
//!   whatever its main flag ([`entry_for`]). A function the new part has no such entry for, or whose entry is a black
//!   box, stays as it is.
//! - **Effect.** The function takes the entry's FnDef and index (`def`, `template_entry`). Its CPs are matched by the
//!   name its part gives each (ASCII case-insensitive; a rename on the device belongs to the pin,
//!   `ew_derive::base_cp_designation`) with the CPs the entry gives it (`TemplateFn::function_cps`), and what is
//!   attached at a CP (connections, potential definitions, bonds, channel bindings) follows it to its new index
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
//! Idempotent: a function that followed follows an entry of a part use of its device, so it is not taken again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    ContactKind, Device, FnDef, FnRole, Function, FunctionKind, KeyedList, Kind, LibCopy, Page, Part,
    RepType, Representation, SymbolDef, TemplateFn, template_entry_of_function,
};
use ew_units::{Grid, Pt2};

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
/// refuses the whole step, in words. Its placements (those naming its copy and number) go with it, each with a notice,
/// so that a part added later under the freed number never stands where this one was put. Whether anything went.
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
        // The function's pins as its symbol prints them (`1.1-1.2`), and whether they are one pin or more.
        let (pins, one) = {
            let q = ew_derive::Q::new(tx.base_model());
            let names: Vec<String> = (q.get::<ew_derive::FunctionCps>(f).iter())
                .map(|c| c.designation.to_string())
                .collect();
            (names.join("-"), names.len() == 1)
        };
        if let Some(rep) = tx.reps_of_function(f).first().copied() {
            let place = {
                let q = ew_derive::Q::new(tx.base_model());
                let cell = q.get::<ew_derive::RepAnchorCell>(rep).as_ref().clone();
                let folio = tx
                    .get::<ew_schema::Representation>(rep)
                    .and_then(|r| words::folio(tx, r.page));
                match (folio, cell) {
                    (Some(folio), Some(cell)) => format!("{folio}-{cell}"),
                    (Some(folio), None) => folio,
                    (None, _) => String::new(),
                }
            };
            return tx.reject(if one {
                text!("refusal-added-part-drawn-one", number, pins, place)
            } else {
                text!("refusal-added-part-drawn-many", number, pins, place)
            });
        }
        let cps: Vec<u16> = {
            let q = ew_derive::Q::new(tx.base_model());
            q.get::<ew_derive::FunctionCps>(f).iter().map(|c| c.idx).collect()
        };
        if let Some(what) = cps
            .iter()
            .find_map(|idx| attached(tx, f, *idx).into_iter().next())
        {
            return tx.reject(if one {
                text!("refusal-added-part-wired-one", number, pins, what)
            } else {
                text!("refusal-added-part-wired-many", number, pins, what)
            });
        }
        tx.delete((Kind::Function, f.cast()))?;
        gone = true;
    }
    // Its placements in the cabinet layout go with it, which a notice says (doc 12 §3.5).
    let mut placements = tx.placements_of_device(dev.id);
    placements.sort();
    for p in placements {
        let Some(pl) = tx.get::<ew_schema::Placement>(p) else {
            continue;
        };
        let (Some(part), Some(n)) = (pl.part.as_ref(), pl.added) else {
            continue;
        };
        if left.get(&n) != Some(&part.copy) {
            continue;
        }
        let name = {
            let q = ew_derive::Q::new(tx.base_model());
            ew_derive::layout::use_name(&q, before, part, Some(n))
        };
        tx.delete((Kind::Placement, p.cast()))?;
        tx.notice(text!(
            "notice-added-part-unplaced",
            words::device(tx, dev.id),
            name
        ));
        gone = true;
    }
    Ok(gone)
}

/// The functions of `dev` made to follow `change`; whether one changed.
fn follow_device(tx: &mut TxBuilder<'_>, dev: &Device, change: Change<'_>) -> Result<bool, CmdError> {
    if change.part().item.function_template.is_empty()
        || crate::normalise::valve_functions::valve_part(tx, dev).is_some()
    {
        return Ok(false);
    }
    let mut functions = tx.functions_of_device(dev.id);
    functions.sort();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let mut changed = false;
    for f in functions {
        changed |= follow(tx, dev, f, change, &mut taken)?;
    }
    Ok(changed)
}

/// The FnDef copy a template entry names.
fn entry_def(t: &TemplateFn) -> Id<FnDef> {
    ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid())
}

/// The entry of `func` among the part uses `parts`, as the CP derivation reads it, with the copy `instead` read as the
/// part it was (a copy the transaction changed, read as in the base snapshot).
fn followed(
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

/// The entry a function follows once its part draws otherwise: a function of an added part (`added`) the entry at its
/// own index (`template_entry` in the base snapshot) whatever that entry's `main` flag; else the main one for the main
/// function, and for another the entry at its own index where that entry is no main entry. The one rule: the
/// normaliser follows it, and `ew-api` reads it to know which symbols a part's command carries.
pub fn entry_for(template: &[TemplateFn], main: bool, at: Option<u16>, added: bool) -> Option<usize> {
    if added {
        at.map(usize::from).filter(|i| *i < template.len())
    } else if main {
        template
            .iter()
            .position(|t| t.main)
            .or((!template.is_empty()).then_some(0))
    } else {
        at.map(usize::from)
            .filter(|i| template.get(*i).is_some_and(|t| !t.main))
    }
}

/// The CPs of a function following entry `n` of part `new` with the FnDef copy `def`, each with its designation (the
/// pattern entry's, else the FnDef's where the entry draws no pattern).
fn entry_cps(new: &Part, n: usize, def: &FnDef) -> Vec<(u16, String)> {
    let pattern: Vec<u16> = new.cp_pattern.iter().map(|c| c.idx).collect();
    let def_cps: Vec<u16> = def.cps.iter().map(|c| c.idx).collect();
    let cps: Vec<(u16, String)> = new.function_template[n]
        .function_cps(&pattern, &def_cps)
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

/// The pins of function `f` with something attached that the new version `new` of the part copy `held` would leave
/// without a pin where the function follows it drawn otherwise: each CP index with what is attached, in words. `None`
/// where the function would not follow: it follows another part use of its device in the base snapshot (a device of
/// two parts that share a FnDef), an entry still names its FnDef, it would take none, a black box, a FnDef the project
/// lacks. `library.update` and `part.edit_copy` refuse such a pin before anything moves, as this normaliser would.
pub(crate) fn lacking(
    tx: &TxBuilder<'_>,
    f: Id<Function>,
    held: &LibCopy<Part>,
    new: &Part,
) -> Option<Vec<(u16, Vec<ew_l10n::Text>)>> {
    let func = tx
        .base_row(&(Kind::Function, f.cast()))
        .and_then(|r| r.get::<Function>().cloned())?;
    if func.kind != FunctionKind::Normal || new.function_template.iter().any(|t| entry_def(t) == func.def) {
        return None;
    }
    // Only a function that follows the held copy follows its new version ([`follow`]'s rule).
    let parts = tx
        .base_row(&(Kind::Device, func.device?.cast()))
        .and_then(|r| r.get::<Device>().map(|d| d.parts.clone()))?;
    if followed(tx, &parts, &func, Some((held.id, &held.item))).map(|(p, _)| p) != Some(held.id) {
        return None;
    }
    let n = entry_for(
        &new.function_template,
        func.role == FnRole::Main,
        func.template_entry,
        group_of(&func, &parts).is_some(),
    )?;
    let def = tx.get::<LibCopy<FnDef>>(entry_def(&new.function_template[n]))?;
    if def.item.contact_kind == ContactKind::BlackBox {
        return None;
    }
    let after = entry_cps(new, n, &def.item);
    let before = base_names(tx, f);
    Some(
        before
            .into_iter()
            .filter(|(_, d)| !after.iter().any(|(_, a)| fold(a) == fold(d)))
            .map(|(idx, _)| (idx, attached(tx, f, idx)))
            .filter(|(_, what)| !what.is_empty())
            .collect(),
    )
}

/// Function `f` of `dev` made to follow its part drawn otherwise (`change`); whether it changed. `taken` holds the
/// entries of the new part other functions of the device follow already.
fn follow(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    f: Id<Function>,
    change: Change<'_>,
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
    if func.kind != FunctionKind::Normal
        || matches!(change, Change::Replaced(_, _, g) if g != group)
        || followed(tx, &base_parts, &base, instead).map(|(p, _)| p) != Some(was)
    {
        return Ok(false);
    }
    // The entry it follows now: the new part's entry of its FnDef where it has one (a replacement's pins are checked
    // below; an update moved them already), else the entry it takes.
    let template = &new.item.function_template;
    let (n, same) = match (followed(tx, &dev.parts, &func, None), change) {
        (Some(_), Change::Updated(..)) => return Ok(false),
        (Some((p, n)), _) if p == new.id => (Some(n), true),
        (Some(_), _) => return Ok(false),
        (None, _) => (
            entry_for(
                template,
                func.role == FnRole::Main,
                base.template_entry,
                group.is_some(),
            ),
            false,
        ),
    };
    let Some(n) = n.filter(|n| same || !taken.contains(n)) else {
        return Ok(false);
    };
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
    let mut remap: BTreeMap<(Id<Function>, u16), u16> = BTreeMap::new();
    let mut kept: BTreeMap<u16, u16> = BTreeMap::new();
    for (idx, designation) in &before {
        // With the same FnDef a CP keeps its index (a command that renamed a pin moved what is on it already); with
        // another, a CP is matched by its designation.
        let to = if same {
            after.iter().find(|(n, _)| n == idx)
        } else {
            after.iter().find(|(_, d)| fold(d) == fold(designation))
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
    // The same FnDef: its CPs follow the part by the CP derivation; only its pins were checked.
    if same {
        return Ok(false);
    }
    // Each representation with the symbol that draws the new FnDef, and where its CPs stand now.
    let mut drawn: Vec<(Arc<Representation>, Id<SymbolDef>)> = Vec::new();
    for r in tx.reps_of_function(f) {
        let Some(rep) = tx.get::<Representation>(r) else {
            continue;
        };
        let page = tx.require::<Page>(rep.page)?;
        let symbol = (rep.functions.len() == 1)
            .then(|| symbol_for(tx, entry, def, &rep, &page))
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
        let slots = tx
            .get::<LibCopy<SymbolDef>>(symbol)
            .map_or(0, |s| u16::try_from(s.item.text_slots.len()).unwrap_or(u16::MAX));
        let mut next = (*rep).clone();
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
            let Some(b) = before.iter().find(|b| {
                b.function == a.function && remap.get(&(b.function, b.idx)).copied().unwrap_or(b.idx) == a.idx
            }) else {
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
    }
    Ok(true)
}

/// The symbol a representation `rep` on `page` of a function following `entry` (FnDef `def`) is drawn with: the
/// entry's own symbol where the project holds it, else the held symbol of `def` with the representation's type on the
/// page's grid, the first by key, then by ID; `None` where there is none.
fn symbol_for(
    tx: &TxBuilder<'_>,
    entry: &TemplateFn,
    def: Id<FnDef>,
    rep: &Representation,
    page: &Page,
) -> Option<Id<SymbolDef>> {
    if let Some(r) = &entry.symbol {
        let own: Id<SymbolDef> = ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
        if tx.exists::<LibCopy<SymbolDef>>(own) {
            return Some(own);
        }
    }
    let held: Vec<Arc<LibCopy<SymbolDef>>> = tx.iter::<LibCopy<SymbolDef>>();
    drawing_symbol(held.iter().map(AsRef::as_ref), def, &rep.rep_type, page.grid).map(|s| s.id)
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
