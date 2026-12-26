// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The devices a deletion leaves without a drawing (doc 06 §3.4): the one answer for `page.delete` with
//! `delete_devices`, for the card of a delete of pages and for Delete on a page.
//!
//! A symbol of one of its functions draws a device, and a cable is drawn by the wires its cores are on too
//! (`cable_connects`, doc 08 §7.8). A strip is drawn by what its terminals are drawn by, and a PLC or a valve terminal
//! that has no symbol of its own by what its modules are drawn by.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{Q, cable_connections};
use ew_ids::Id;
use ew_model::{AnyKey, Model, ModelError};
use ew_schema::{Device, Kind};

/// The devices a deletion takes the last drawing from.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LeftUndrawn {
    /// Those the same delete can take, in ID order.
    pub goes: Vec<Id<Device>>,
    /// Those a record that stays still needs (a module that is drawn nowhere, an enclosure), each with that record.
    pub stays: Vec<(Id<Device>, AnyKey)>,
}

/// What deleting the records `keys` of `model` leaves without a drawing.
pub fn left_undrawn(model: &Model, keys: &[AnyKey]) -> Result<LeftUndrawn, ModelError> {
    let removed: BTreeSet<AnyKey> = (model.delete_plan_many(keys)?.iter())
        .filter(|op| op.after().is_none())
        .map(|op| op.key())
        .collect();
    let q = Q::new(model);
    // Each device something draws now, `true` where a drawing of it stays.
    let mut drawn: BTreeMap<Id<Device>, bool> = BTreeMap::new();
    for (id, rep) in q.reps().iter() {
        let stays = !removed.contains(&(Kind::Representation, id.cast()));
        for device in (rep.functions.iter()).filter_map(|f| q.functions().get(*f)?.device) {
            *drawn.entry(device).or_default() |= stays;
        }
    }
    for (id, _) in q.devices().iter().filter(|(_, d)| d.aspects.cable.is_some()) {
        for (wire, _) in cable_connections(&q, id) {
            *drawn.entry(id).or_default() |= !removed.contains(&(Kind::Connection, wire.cast()));
        }
    }
    // What draws a terminal draws its strip. What draws a module draws its PLC, unless that has a symbol of its own:
    // it is not drawn once that goes, and the modules that stay still need it.
    let own: BTreeSet<Id<Device>> = drawn.keys().copied().collect();
    let mut under: Vec<(Id<Device>, bool)> = drawn.iter().map(|(d, stays)| (*d, *stays)).collect();
    while let Some((id, stays)) = under.pop() {
        let Some(device) = q.devices().get(id) else {
            continue;
        };
        let strip = device.aspects.terminal.as_ref().map(|t| t.strip);
        let parent = device.parent.filter(|p| !own.contains(p));
        for over in [parent, strip].into_iter().flatten() {
            // Walked on only where it says something new, so that a hostile parent cycle ends.
            if drawn.get(&over).is_none_or(|had| stays && !had) {
                drawn.insert(over, stays);
                under.push((over, stays));
            }
        }
    }
    let mut goes: BTreeSet<Id<Device>> = (drawn.into_iter())
        .filter(|(d, stays)| !stays && !removed.contains(&(Kind::Device, d.cast())))
        .map(|(d, _)| d)
        .collect();
    // The delete plan says which of them a record that stays still names.
    let mut stays = Vec::new();
    loop {
        let devices = goes.iter().map(|d| (Kind::Device, d.cast()));
        let all: Vec<AnyKey> = keys.iter().copied().chain(devices).collect();
        match model.delete_plan_many(&all) {
            Ok(_) => break,
            Err(ModelError::Referenced { target, referrer, .. })
                if target.0 == Kind::Device && goes.remove(&target.1.cast()) =>
            {
                stays.push((target.1.cast(), referrer));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(LeftUndrawn {
        goes: goes.into_iter().collect(),
        stays,
    })
}
