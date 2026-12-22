// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pre-assembled cables (doc 08 §7.3): [`pre_assembled`], the one reading of whether a cable's maker made its ends (a
//! lead moulded on a sensor, a connecting cable with a plug, a patch cable), and [`lead_device`], the device such a
//! cable belongs to. The cut list, the treatment and the marker of an end, the glands, the accessories, the lists, the
//! checks and the Cable form ask these two and nothing else.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{Device, LengthSource};

use crate::layout::{EndPlace, device_place, laid_locations};
use crate::potentials::PotentialPartition;
use crate::q::Q;
use crate::query::{Policy, Query};
use crate::wires::{EndKind, PhysicalWiresOf, WireEnd};

/// Whether `cable` is pre-assembled: its row Pre-assembled is ticked, or its length is its part's. `false` for a device
/// that is no cable.
pub fn pre_assembled(q: &Q, cable: Id<Device>) -> bool {
    q.devices()
        .get(cable)
        .and_then(|d| d.aspects.cable.as_ref())
        .is_some_and(|c| c.pre_assembled || c.length == LengthSource::FromPart)
}

/// The device the pre-assembled cable `cable` belongs to (a sensor and its lead): the one device, no terminal, at which
/// all its connected cores end; of two such, the one outside the cabinet the other stands in. `None` for one that
/// belongs to none, and for a cable that is not pre-assembled.
pub fn lead_device(q: &Q, cable: Id<Device>) -> Option<Id<Device>> {
    q.get::<LeadDevices>(()).get(&cable).copied()
}

/// Whether a pre-assembled cable with a part of its own belongs to `device`: that cable is ordered as itself, so the
/// cable among the accessories of the device's part is not counted beside it (doc 08 §7.3 rule 3). A lead without a part
/// is that accessory.
pub(crate) fn has_ordered_lead(q: &Q, device: Id<Device>) -> bool {
    q.get::<LeadDevices>(())
        .iter()
        .any(|(cable, d)| *d == device && q.devices().get(*cable).is_some_and(|c| c.own_part().is_some()))
}

/// The device that brings `cable`, a pre-assembled cable without a part of its own, with it (doc 08 §7.3 rule 3): the one
/// it belongs to. `None` for a cable with a part, one that belongs to no device, and any other device.
pub fn comes_with(q: &Q, cable: Id<Device>) -> Option<Id<Device>> {
    q.devices()
        .get(cable)
        .filter(|d| d.own_part().is_none())
        .and_then(|_| lead_device(q, cable))
}

/// The pre-assembled cable's core end `end` of the cable `cable` that its maker made: the one at the device the cable
/// belongs to.
pub(crate) fn makers_end(q: &Q, cable: Id<Device>, end: &WireEnd) -> bool {
    end.kind == EndKind::Device
        && lead_device(q, cable)
            .is_some_and(|d| q.functions().get(end.cp.function).and_then(|f| f.device) == Some(d))
}

/// `lead_devices()`: the device of every pre-assembled cable that belongs to one ([`lead_device`]).
#[derive(Debug)]
pub struct LeadDevices;

impl Query for LeadDevices {
    type Key = ();
    type Value = BTreeMap<Id<Device>, Id<Device>>;
    const FAMILY: &'static str = "lead_devices";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<BTreeMap<Id<Device>, Id<Device>>> {
        let cables: BTreeSet<Id<Device>> = q
            .devices()
            .iter()
            .map(|(id, _)| id)
            .filter(|id| pre_assembled(q, *id))
            .collect();
        if cables.is_empty() {
            return Arc::default();
        }
        // Per cable the devices, no terminal, at which every core seen so far ends.
        let mut at: BTreeMap<Id<Device>, BTreeSet<Id<Device>>> = BTreeMap::new();
        for p in q.get::<PotentialPartition>(()).potentials() {
            for w in &q.get::<PhysicalWiresOf>(p.id).wires {
                let Some(cable) = (w.core.and_then(|c| q.conductors().get(c)))
                    .map(|c| c.cable)
                    .filter(|c| cables.contains(c))
                else {
                    continue;
                };
                let ends: BTreeSet<Id<Device>> = (w.ends.iter())
                    .filter(|e| e.kind == EndKind::Device)
                    .filter_map(|e| q.functions().get(e.cp.function)?.device)
                    .filter(|d| q.devices().get(*d).is_some_and(|d| d.aspects.terminal.is_none()))
                    .collect();
                at.entry(cable)
                    .and_modify(|held| held.retain(|d| ends.contains(d)))
                    .or_insert(ends);
            }
        }
        let laid = laid_locations(q);
        // Whether `a` stands outside the cabinet `b` stands in: on the machine, or in another location than the one
        // laid out that holds `b`.
        let outside = |a: Id<Device>, b: Id<Device>| {
            let home = crate::layout::location_of(q, b);
            device_place(q, Some(b), home) == EndPlace::Inside
                && match device_place(q, Some(a), home) {
                    EndPlace::OnMachine(_) => true,
                    EndPlace::Outside(_) => home.is_some_and(|l| laid.contains(&l)),
                    EndPlace::Inside | EndPlace::Unknown => false,
                }
        };
        Arc::new(
            at.into_iter()
                .filter_map(|(cable, devices)| {
                    let all: Vec<Id<Device>> = devices.into_iter().collect();
                    let device = match all[..] {
                        [one] => one,
                        [a, b] => match (outside(a, b), outside(b, a)) {
                            (true, false) => a,
                            (false, true) => b,
                            _ => return None,
                        },
                        _ => return None,
                    };
                    Some((cable, device))
                })
                .collect(),
        )
    }
}
