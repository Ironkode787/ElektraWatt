// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The steps a project saved by an earlier version takes once, when it is read, before any session shows it (ADR-0011
//! amendment 10): no undo step, nothing marked as changed; the keys they changed are written with the next save that
//! writes an edit. Each step changes nothing in a project the current version saved, so every reading takes them all:
//!
//! - its wires take the numbers they printed ([`super::number_on_open`], doc 08 §5.7);
//! - its part uses are told apart (doc 12 §2.3): the second use of a part copy without a number takes the lowest free
//!   number, in the order of the device's uses, and each placement keeps the use it realised by the steps the project
//!   was saved with, taking that use's number;
//! - a legend list holds no first folio and no section: its pages follow its layout page (doc 09 §2.2);
//! - the project settings hold no `wire_default`, which no version wrote.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_derive::Q;
use ew_ids::Id;
use ew_model::{AnyKey, AnyRow, ApplyOptions, Model, Op};
use ew_schema::{Device, Placement, ReportBlock};

use super::part_numbers::numbered_uses;

/// The member of the project settings no version wrote, which a reader dropped on open (FT-2529).
const WIRE_DEFAULT: &str = "wire_default";

/// The steps on open of a project of an earlier version (see the module), on the model itself. Returns the model and
/// the keys the steps changed, which the next save writes. A batch the model refuses leaves it as it was read.
pub fn steps_on_open(model: Model) -> (Model, Vec<AnyKey>) {
    let (model, mut keys) = super::number_on_open(model);
    let q = Q::new(&model);
    let mut ops = part_use_ops(&q);
    for (_, b) in q.table::<ReportBlock>().iter() {
        if b.layout_page.is_some() && (b.first_folio.is_some() || b.section.is_some()) {
            let mut after = ReportBlock::clone(b);
            after.first_folio = None;
            after.section = None;
            ops.push(Op::update(AnyRow::of(ReportBlock::clone(b)), AnyRow::of(after)));
        }
    }
    let project = Arc::clone(q.project());
    if project.settings.extra.contains_key(WIRE_DEFAULT) {
        let mut after = (*project).clone();
        after.settings.extra.remove(WIRE_DEFAULT);
        ops.push(Op::update(
            AnyRow::Project(project),
            AnyRow::Project(Arc::new(after)),
        ));
    }
    drop(q);
    if ops.is_empty() {
        return (model, keys);
    }
    match model.apply_with(&ops, model.rev().next(), &ApplyOptions::default()) {
        Ok(stepped) => {
            keys.extend(ops.iter().map(Op::key));
            (stepped, keys)
        }
        Err(_) => (model, keys),
    }
}

/// The ops that tell a device's part uses apart (doc 12 §2.3): each device whose uses without a number share a copy
/// numbered ([`numbered_uses`]), and each placement that names a part and no number takes the number of the use it
/// realised by the steps the project was saved with ([`realised_before`]), where that use has one now.
fn part_use_ops(q: &Q) -> Vec<Op> {
    let mut of_device: BTreeMap<Id<Device>, Vec<&Placement>> = BTreeMap::new();
    for (_, p) in q.table::<Placement>().iter() {
        of_device.entry(p.device).or_default().push(&**p);
    }
    let mut ops = Vec::new();
    for (_, device) in q.devices().iter() {
        let parts = numbered_uses(device);
        let placements = of_device.get(&device.id).map_or(&[][..], Vec::as_slice);
        if placements.iter().any(|p| p.part.is_some() && p.added.is_none()) {
            let primary = ew_derive::layout::primary_use(q, device)
                .and_then(|u| device.parts.iter().position(|v| *v == u));
            let now = parts.as_deref().unwrap_or(&device.parts);
            for (pl, i) in placements
                .iter()
                .zip(realised_before(device, placements, primary))
            {
                let Some(added) = i.and_then(|i| now[i].added) else {
                    continue;
                };
                if pl.part.is_some() && pl.added.is_none() {
                    let mut after = Placement::clone(pl);
                    after.added = Some(added);
                    ops.push(Op::update(AnyRow::of(Placement::clone(pl)), AnyRow::of(after)));
                }
            }
        }
        if let Some(parts) = parts {
            let mut after = Device::clone(device);
            after.parts = parts;
            ops.push(Op::update(AnyRow::of(Device::clone(device)), AnyRow::of(after)));
        }
    }
    ops
}

/// The part use each of `placements` realised by the steps a project was saved with before its part uses were told
/// apart (doc 12 §2.3 as it stood): one assignment over the device's placements by ID, a use taken once per function;
/// 1. a placement with an added-part number took the use of that number where its copy is the placement's part;
/// 2. one without took the device's own use where its copy is the placement's part;
/// 3. one naming no part took the primary use where that had no number (the device's place, never a use here);
/// 4. one without a number naming a copy other than the own part's took the first use of that copy not taken yet.
///
/// Kept only to read such a project; `None` where a placement realised no use.
fn realised_before(device: &Device, placements: &[&Placement], primary: Option<usize>) -> Vec<Option<usize>> {
    let mut order: Vec<usize> = (0..placements.len()).collect();
    order.sort_by_key(|k| placements[*k].id);
    let parts = &device.parts;
    let own = parts.iter().position(|u| u.added.is_none());
    let of_copy = |i: usize, pl: &Placement| pl.part.as_ref().is_some_and(|r| parts[i].part.copy == r.copy);
    let primary = primary.filter(|i| parts.get(*i).is_some_and(|u| u.added.is_none()));
    let mut out = vec![None; placements.len()];
    let mut taken: Vec<(Option<usize>, Option<Id<ew_schema::Function>>)> = Vec::new();
    for step in 1..=4 {
        for &k in &order {
            let pl = placements[k];
            let free = |i: &Option<usize>| !taken.contains(&(*i, pl.function));
            let want = match (step, pl.part.is_some(), pl.added) {
                (1, true, Some(n)) => (0..parts.len())
                    .find(|i| parts[*i].added == Some(n) && of_copy(*i, pl))
                    .map(Some),
                (2, true, None) => own.filter(|i| of_copy(*i, pl)).map(Some),
                (3, false, _) => Some(primary),
                (4, true, None) if own.is_none_or(|i| !of_copy(i, pl)) => (0..parts.len())
                    .map(Some)
                    .find(|i| i.is_some_and(|i| of_copy(i, pl)) && free(i)),
                _ => None,
            };
            if let Some(i) = want.filter(free) {
                taken.push((i, pl.function));
                out[k] = i;
            }
        }
    }
    out
}
