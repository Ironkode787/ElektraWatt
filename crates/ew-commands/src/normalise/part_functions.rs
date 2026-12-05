// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `part_functions` (doc 07 §5.11): a device whose part is replaced by one drawn otherwise is drawn as its
//! new part draws it, whichever command replaced the part (`part.assign`, `fields.set` of `parts`), in the same step.
//!
//! - **Trigger.** A device of the transaction whose `parts` differ from the base snapshot where one part copy left and
//!   one joined (a replacement, as `part_placements` reads it), the joined one with a function template, and which has
//!   no valve part (N-FL-1 `valve_functions` makes a valve's functions follow its part).
//! - **Which functions.** Each normal function of the device that followed an entry of the copy that left in the base
//!   snapshot (`template_entry_of`) and that no part use of the device follows now: the main function follows the
//!   joined part's main entry, another one the entry at its own index where that entry is no main entry. A function the
//!   joined part has no such entry for, or whose entry is a black box, stays as it is.
//! - **Effect.** The function takes the entry's FnDef and index (`def`, `template_entry`). Its CPs are matched by their
//!   designation (ASCII case-insensitive) with the CPs the entry gives it (`TemplateFn::function_cps`), and what is
//!   attached at a CP (connections, potential definitions, bonds, channel bindings) follows it to its new index
//!   (`apply_remap`); its CP overrides follow too, those of a CP the new part lacks go. Each representation of the
//!   function takes the entry's own symbol where it names one the project holds, else the held symbol that draws the
//!   FnDef with the representation's type on its page's grid (the first by key, then by ID), variant 0, no pin map,
//!   and the text overrides of the slots the new symbol still has; the wires at a CP the new drawing moves follow it
//!   (`follow_moved_cps`).
//! - **Kept, with a notice** that says why the device is still drawn as before: a function with something attached at
//!   a pin whose designation the new part lacks (the part dialog offers such a part as one that cannot stand there,
//!   doc 07 §4.3); a function with a representation no held symbol can draw, or one that draws several functions.
//! - **Refused**, as `library.update` refuses it: where the joined part follows the function with the same FnDef, its
//!   CPs follow the part by the CP derivation alone, so something attached at a pin the new part lacks would be left
//!   on no pin.
//!
//! Idempotent: a function that followed follows an entry of a part use of its device, so it is not taken again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    ContactKind, Device, FnDef, FnRole, Function, FunctionKind, KeyedList, Kind, LibCopy, Page, Part,
    Representation, SymbolDef, TemplateFn, template_entry_of,
};
use ew_units::Pt2;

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
        for key in tx.changed_of(Kind::Device) {
            let Some(dev) = tx.get::<Device>(key.1.cast()) else {
                continue;
            };
            let Some(before) = tx.base_row(&key).and_then(|r| r.get::<Device>().cloned()) else {
                continue;
            };
            let was: BTreeSet<Id<Part>> = before.parts.iter().map(|u| u.part.copy).collect();
            let now: BTreeSet<Id<Part>> = dev.parts.iter().map(|u| u.part.copy).collect();
            let (left, joined): (Vec<_>, Vec<_>) = (
                was.difference(&now).copied().collect(),
                now.difference(&was).copied().collect(),
            );
            let ([left], [joined]) = (left.as_slice(), joined.as_slice()) else {
                continue;
            };
            let (Some(old), Some(new)) = (tx.get::<LibCopy<Part>>(*left), tx.get::<LibCopy<Part>>(*joined))
            else {
                continue;
            };
            if new.item.function_template.is_empty()
                || crate::normalise::valve_functions::valve_part(tx, &dev).is_some()
            {
                continue;
            }
            let mut functions = tx.functions_of_device(dev.id);
            functions.sort();
            let mut taken: BTreeSet<usize> = BTreeSet::new();
            for f in functions {
                changed |= follow(tx, &dev, f, (&old, &new), &mut taken)?;
            }
        }
        Ok(changed)
    }
}

/// The FnDef copy a template entry names.
fn entry_def(t: &TemplateFn) -> Id<FnDef> {
    ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid())
}

/// The entry of `func` (a function of `dev`) among the part uses `parts`, as the CP derivation reads it.
fn followed(tx: &TxBuilder<'_>, parts: &[ew_schema::PartUse], func: &Function) -> Option<(Id<Part>, usize)> {
    let held: Vec<(Id<Part>, Arc<LibCopy<Part>>)> = parts
        .iter()
        .filter_map(|u| tx.get::<LibCopy<Part>>(u.part.copy).map(|c| (u.part.copy, c)))
        .collect();
    template_entry_of(
        held.iter().map(|(id, c)| (*id, &c.item)),
        func.template_entry,
        |t| entry_def(t) == func.def,
    )
    .map(|(id, _, n)| (id, n))
}

/// The ASCII-folded designation of a CP.
fn fold(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// Function `f` of `dev` made to follow the joined part `new` where it followed the part `old` that left; whether it
/// changed. `taken` holds the entries of `new` other functions of the device follow already.
fn follow(
    tx: &mut TxBuilder<'_>,
    dev: &Device,
    f: Id<Function>,
    (old, new): (&LibCopy<Part>, &LibCopy<Part>),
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
    if func.kind != FunctionKind::Normal || followed(tx, &base_parts, &base).map(|(p, _)| p) != Some(old.id) {
        return Ok(false);
    }
    // The entry it follows now: the joined part's entry of its FnDef where it has one (its pins are checked below),
    // else the main one for the main function, else the entry at its own index.
    let template = &new.item.function_template;
    let (n, same) = match followed(tx, &dev.parts, &func) {
        Some((p, n)) if p == new.id => (Some(n), true),
        Some(_) => return Ok(false),
        None if func.role == FnRole::Main => (
            template
                .iter()
                .position(|t| t.main)
                .or((!template.is_empty()).then_some(0)),
            false,
        ),
        None => (
            base.template_entry
                .map(usize::from)
                .filter(|i| template.get(*i).is_some_and(|t| !t.main)),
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
    // The CPs before, from the base snapshot, and those the entry gives, each with its designation.
    let before: Vec<(u16, String)> = {
        let q = ew_derive::Q::new(tx.base_model());
        q.get::<ew_derive::FunctionCps>(f)
            .iter()
            .map(|c| (c.idx, c.designation.to_string()))
            .collect()
    };
    let pattern: Vec<u16> = new.item.cp_pattern.iter().map(|c| c.idx).collect();
    let def_cps: Vec<u16> = def_copy.item.cps.iter().map(|c| c.idx).collect();
    let mut after: Vec<(u16, String)> = entry
        .function_cps(&pattern, &def_cps)
        .into_iter()
        .filter_map(|t| {
            let d = new.item.cp_pattern.iter().find(|c| c.idx == t.pattern)?;
            Some((t.idx, d.designation.as_str().to_owned()))
        })
        .collect();
    if after.is_empty() {
        after = def_copy
            .item
            .cps
            .iter()
            .map(|c| (c.idx, c.designation.as_str().to_owned()))
            .collect();
    }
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
    let mut held: Vec<Arc<LibCopy<SymbolDef>>> = tx
        .iter::<LibCopy<SymbolDef>>()
        .into_iter()
        .filter(|s| {
            let draws: Id<FnDef> =
                ew_ids::v5::lib_copy_id(s.item.fndef.library.as_uuid(), s.item.fndef.item.as_uuid());
            draws == def && s.item.rep_type == rep.rep_type && s.item.grid == page.grid
        })
        .collect();
    held.sort_by(|a, b| {
        let key = |s: &LibCopy<SymbolDef>| s.item.meta.key.as_ref().map(|k| k.as_str().to_owned());
        key(a).cmp(&key(b)).then_with(|| a.id.cmp(&b.id))
    });
    held.first().map(|s| s.id)
}
