// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The steps a project saved by an earlier version takes once, when it is read, before any session shows it (ADR-0011
//! amendment 10): no undo step, nothing marked as changed; the keys they changed are written with the next save that
//! writes an edit. Each step changes nothing in a project the current version saved, so every reading takes them all:
//!
//! - its wires take the numbers they printed ([`super::number_on_open`], doc 08 §5.7);
//! - its part uses are told apart (doc 12 §2.3, EW-INV-027): the second use of a part copy without a number, and a use
//!   whose added-part number an earlier use of the device carries, takes the lowest free number, in the order of the
//!   device's uses, and each placement keeps the use it realised by the steps the project was saved with, taking that
//!   use's number;
//! - a legend list holds no first folio and no section: its pages follow its layout page (doc 09 §2.2);
//! - the project settings hold no `wire_default`, which no version wrote;
//! - an accessory part copy that says no accessory kind takes the kind its library item says, where a library the
//!   program holds has that item (doc 07 §2.5): a copy saved before the member existed. Its hash follows its item, as
//!   after a migration; nothing else of it changes, and every reader then reads the copy's own member;
//! - an enclosure without its own section (`Enclosure.section`, doc 12 §2.8) takes that of its device's first part use
//!   whose part copy has one, as the project holds the copy, without the plate: the size it was drawn with, which every
//!   reader then reads from the enclosure; where no part of its device has one, it stays without (not known);
//! - an element imported from QElectroTech is written as the program's own function it stands for
//!   ([`ew_schema::starter::as_own`], doc 14 §4.18): each FnDef of the project's own import library that is still in
//!   QElectroTech's words, as the importer writes it now; its hash follows its item. Drawings, tags and wires stay;
//! - the starter's heater whose points say L and N takes the starter's item as it is now, whose points name no conductor
//!   (doc 07 §2.4); its hash and version follow. A copy changed in the project is an item of its own and stays;
//! - a sensor mounted on an actuator holds no structure slot of its own, which nothing reads while the mount holds
//!   (doc 11 §3.4 rule 14);
//! - no bond stands without its wire, and one wire is one bond (doc 08 §3.7): a record without a wire goes, and of
//!   several on one wire all but the first by ID.
//!
//! Each step is a batch of its own, judged as the file was when it loaded ([`Model::apply_history`]: the structural
//! invariants of a loaded file, which it passed): a step changes numbers, a placement's number, an enclosure's own
//! section, members nothing else reads and bonds nothing refers to, none of which an invariant judges, so no step is
//! refused, and one that were would leave the others standing. After the steps every device holds EW-INV-027, which the
//! edit path then judges.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_model::{AnyKey, AnyRow, Model, Op};
use ew_schema::starter::FN_HEATER;
use ew_schema::{
    AccessoryKind, Bond, Device, Enclosure, FnDef, LibCopy, LibDocument, Part, PartKind, Placement,
    PotentialType, ReportBlock, Sha256,
};

use super::part_numbers::numbered_uses;

/// One step on open: the ops that bring the model as read to the new form, none where it is there.
type Step<'a> = dyn Fn(&Q) -> Vec<Op> + 'a;

/// The member of the project settings no version wrote, which a reader dropped on open (FT-2529).
const WIRE_DEFAULT: &str = "wire_default";

/// The steps on open of a project of an earlier version (see the module), on the model itself. `item_kind` is the
/// accessory kind the library item `(library, item)` says, where a library the program holds has it; `starter` the
/// starter's copy of the function definition of a key. Returns the model and the keys the steps changed, which the next
/// save writes.
pub fn steps_on_open(
    model: Model,
    item_kind: &dyn Fn(Uuid, Uuid) -> Option<AccessoryKind>,
    starter: &dyn Fn(&str) -> Option<&'static LibCopy<FnDef>>,
) -> (Model, Vec<AnyKey>) {
    let (mut model, mut keys) = super::number_on_open(model);
    let accessory_kinds = |q: &Q| accessory_kind_ops(q, item_kind);
    let imported = |q: &Q| imported_function_ops(q, starter);
    let heater = |q: &Q| heater_ops(q, starter);
    let steps: [&Step; 9] = [
        &part_use_ops,
        &legend_list_ops,
        &wire_default_ops,
        &accessory_kinds,
        &enclosure_section_ops,
        &imported,
        &heater,
        &mounted_sensor_ops,
        &bond_ops,
    ];
    for step in steps {
        let ops = step(&Q::new(&model));
        if ops.is_empty() {
            continue;
        }
        if let Ok(stepped) = model.apply_history(&ops, model.rev().next()) {
            keys.extend(ops.iter().map(Op::key));
            model = stepped;
        }
    }
    (model, keys)
}

/// The ops that give each legend list its pages after its layout page: no first folio, no section (doc 09 §2.2).
fn legend_list_ops(q: &Q) -> Vec<Op> {
    let mut ops = Vec::new();
    for (_, b) in q.table::<ReportBlock>().iter() {
        if b.layout_page.is_some() && (b.first_folio.is_some() || b.section.is_some()) {
            let mut after = ReportBlock::clone(b);
            after.first_folio = None;
            after.section = None;
            ops.push(Op::update(AnyRow::of(ReportBlock::clone(b)), AnyRow::of(after)));
        }
    }
    ops
}

/// The ops that give each accessory part copy that says no accessory kind the kind its library item says
/// (`item_kind` of its library and item, as Libraries ▸ Update finds the item behind a copy): a copy saved before
/// `Part.accessory_kind` existed. Its `sha256` becomes the hash of its item, as after a migration (doc 05 §10.2); a
/// copy that says a kind, a part of another kind and a copy whose item is not found or says none are left as they are.
fn accessory_kind_ops(q: &Q, item_kind: &dyn Fn(Uuid, Uuid) -> Option<AccessoryKind>) -> Vec<Op> {
    let mut ops = Vec::new();
    for (_, copy) in q.parts().iter() {
        if copy.item.kind != PartKind::Accessory || copy.item.accessory_kind.is_some() {
            continue;
        }
        let Some(kind) = item_kind(copy.library_id.as_uuid(), copy.item_id.as_uuid()) else {
            continue;
        };
        let mut after = LibCopy::<Part>::clone(copy);
        after.item.accessory_kind = Some(kind);
        if let Some(hash) = ew_format::library_copy_hash(&LibDocument::Part(after.clone())) {
            after.sha256 = Sha256(hash);
        }
        ops.push(Op::update(
            AnyRow::of(LibCopy::<Part>::clone(copy)),
            AnyRow::of(after),
        ));
    }
    ops
}

/// The ops that write each FnDef the project's QElectroTech import made, where it is still in QElectroTech's words, as
/// the program's own function (`starter` gives it by its key). Its `sha256` becomes the hash of its item.
fn imported_function_ops(q: &Q, starter: &dyn Fn(&str) -> Option<&'static LibCopy<FnDef>>) -> Vec<Op> {
    let library = q.project().id.as_uuid();
    let mut ops = Vec::new();
    for (_, copy) in q
        .fndefs()
        .iter()
        .filter(|(_, c)| c.library_id.as_uuid() == library)
    {
        let Some(item) = ew_schema::starter::as_own(&copy.item, |key| starter(key).map(|c| c.item.clone()))
        else {
            continue;
        };
        let mut after = LibCopy::<FnDef>::clone(copy);
        after.item = item;
        if let Some(hash) = ew_format::library_copy_hash(&LibDocument::Fndef(after.clone())) {
            after.sha256 = Sha256(hash);
        }
        ops.push(Op::update(
            AnyRow::of(LibCopy::<FnDef>::clone(copy)),
            AnyRow::of(after),
        ));
    }
    ops
}

/// The op that gives the project's copy of the starter's heater the starter's item, where a point of it says L or N, as
/// the starter's did (doc 07 §2.4).
fn heater_ops(q: &Q, starter: &dyn Fn(&str) -> Option<&'static LibCopy<FnDef>>) -> Vec<Op> {
    let says = |c: &LibCopy<FnDef>| {
        (c.item.cps.iter()).any(|c| matches!(c.potential_role, Some(PotentialType::L | PotentialType::N)))
    };
    let held = starter(FN_HEATER).and_then(|now| Some((q.fndefs().get(now.id)?, now)));
    (held.into_iter())
        .filter(|(held, _)| says(held))
        .map(|(held, now)| {
            Op::update(
                AnyRow::of(LibCopy::<FnDef>::clone(held)),
                AnyRow::of(LibCopy::<FnDef>::clone(now)),
            )
        })
        .collect()
}

/// The ops that give each enclosure without its own section that of its device's first part use whose copy has one,
/// without the plate ([`ew_derive::layout::own_section`]); none where no part of its device has one.
fn enclosure_section_ops(q: &Q) -> Vec<Op> {
    let copies = q.table::<LibCopy<Part>>();
    let mut ops = Vec::new();
    for (_, e) in q.table::<Enclosure>().iter() {
        if e.section.is_some() {
            continue;
        }
        let section = (q.devices().get(e.device).into_iter())
            .flat_map(|d| d.parts.iter())
            .find_map(|u| copies.get(u.part.copy)?.item.sections.enclosure.clone());
        if let Some(section) = section {
            let mut after = Enclosure::clone(e);
            after.section = Some(ew_derive::layout::own_section(&section));
            ops.push(Op::update(AnyRow::of(Enclosure::clone(e)), AnyRow::of(after)));
        }
    }
    ops
}

/// The ops that take the structure slots off each sensor mounted on an actuator (doc 11 §3.4 rule 14).
fn mounted_sensor_ops(q: &Q) -> Vec<Op> {
    (q.devices().iter())
        .filter(|(id, _)| ew_derive::mount_of(q, *id).is_some())
        .filter_map(|(_, d)| {
            let mut after = Device::clone(d);
            crate::commands::sensor::drop_slots(&mut after);
            (after != **d).then(|| Op::update(AnyRow::of(Device::clone(d)), AnyRow::of(after)))
        })
        .collect()
}

/// The ops that remove each bond without a wire, and each on a wire that a bond of a smaller ID is on (doc 08 §3.7).
fn bond_ops(q: &Q) -> Vec<Op> {
    let mut wires = BTreeSet::new();
    (q.bonds().iter())
        .filter(|(_, b)| !b.via.is_some_and(|via| wires.insert(via)))
        .map(|(_, b)| Op::delete(AnyRow::of(Bond::clone(b))))
        .collect()
}

/// The op that drops `wire_default` from the project settings.
fn wire_default_ops(q: &Q) -> Vec<Op> {
    let project = Arc::clone(q.project());
    if !project.settings.extra.contains_key(WIRE_DEFAULT) {
        return Vec::new();
    }
    let mut after = (*project).clone();
    after.settings.extra.remove(WIRE_DEFAULT);
    vec![Op::update(
        AnyRow::Project(project),
        AnyRow::Project(Arc::new(after)),
    )]
}

/// The ops that tell a device's part uses apart (doc 12 §2.3): each device numbered ([`numbered_uses`], a number given
/// twice as well), and each placement that names a part takes the number of the use it realised by the steps the
/// project was saved with ([`realised_before`]), where that use's number is another now.
fn part_use_ops(q: &Q) -> Vec<Op> {
    let mut of_device: BTreeMap<Id<Device>, Vec<&Placement>> = BTreeMap::new();
    for (_, p) in q.table::<Placement>().iter() {
        of_device.entry(p.device).or_default().push(&**p);
    }
    let mut ops = Vec::new();
    for (_, device) in q.devices().iter() {
        let parts = numbered_uses(device, true);
        let placements = of_device.get(&device.id).map_or(&[][..], Vec::as_slice);
        if placements.iter().any(|p| p.part.is_some()) {
            let primary = ew_derive::layout::primary_use(q, device)
                .and_then(|u| device.parts.iter().position(|v| *v == u));
            let now = parts.as_deref().unwrap_or(&device.parts);
            for (pl, i) in placements
                .iter()
                .zip(realised_before(device, placements, primary))
            {
                let Some(i) = i else {
                    continue;
                };
                if pl.part.is_some() && pl.added != now[i].added {
                    let mut after = Placement::clone(pl);
                    after.added = now[i].added;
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
