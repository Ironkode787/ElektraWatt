// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pre-assembled cables (doc 08 §7.3): [`pre_assembled`], the one reading of whether a cable's maker made its ends (a
//! lead moulded on a sensor, a connecting cable with a plug, a patch cable), and [`lead_device`], the device such a
//! cable belongs to. The cut list, the treatment and the marker of an end, the glands, the accessories, the lists, the
//! checks and the Cable form ask these two and nothing else.
//!
//! [`maker_made`] is the one reading of what the data say of a cable not made yet: what the Cable form ticks
//! Pre-assembled by.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    ColourCode, ColourSpec, CpData, Device, IecColour, LengthSource, LibCopy, OrderUnit, Part, PartKind,
};

use crate::layout::{EndPlace, cabinet_of, device_place};
use crate::cps::FunctionCps;
use crate::nets::CpRef;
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

/// The part of `cable` where it is sold by the metre, cut from the reel: a cable no maker made the ends of.
pub fn part_by_the_metre(q: &Q, cable: Id<Device>) -> Option<Arc<LibCopy<Part>>> {
    crate::part_text::main_part(q, cable).filter(|p| by_the_metre(&p.item))
}

fn by_the_metre(p: &Part) -> bool {
    p.unit == OrderUnit::Metre
}

/// Whether the data say that the maker made the ends of the cable part `cable` (`None`: a cable without a part) on the
/// wires of `device`, the device whose lead they are (`None`: of no device), doc 08 §7.3. A part sold by the metre says
/// no, whatever else says yes. Else its part says it (Pre-assembled in Parts), or the device's part does: it names that
/// cable among what comes with it, or, of a cable without a part, any cable not sold by the metre or one moulded on it;
/// or the last lead of another device of the same part, which a person ticked, is such a cable ([`last_lead`]). The unit
/// Piece says nothing: it is also what a part without a unit reads as.
pub fn maker_made(q: &Q, device: Option<Id<Device>>, cable: Option<&LibCopy<Part>>) -> bool {
    if cable.is_some_and(|c| by_the_metre(&c.item)) {
        return false;
    }
    if (cable.and_then(|c| c.item.sections.cable.as_ref())).is_some_and(|s| s.pre_assembled) {
        return true;
    }
    let Some(device) = device else { return false };
    let named = (q.get::<crate::PartAccessories>(device).iter()).any(|a| {
        cable.is_none_or(|c| c.id == a.part.copy)
            && (q.parts().get(a.part.copy))
                .is_some_and(|p| p.item.kind == PartKind::Cable && !by_the_metre(&p.item))
    });
    let moulded = || {
        cable.is_none()
            && crate::part_text::main_part(q, device)
                .and_then(|p| p.item.sections.lead.as_ref().map(|l| l.moulded))
                .unwrap_or_default()
    };
    let before = || {
        last_lead(q, device).is_some_and(|l| {
            let part = q.devices().get(l).and_then(|d| Some(d.own_part()?.part.copy));
            part == cable.map(|c| c.id)
        })
    };
    named || moulded() || before()
}

/// The last pre-assembled cable, by its tag, that belongs to another device of the part of `device`.
pub fn last_lead(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    last_wired(q, device, |c| pre_assembled(q, c))
}

/// The last cable, by its tag, wired as the lead of another device of the part of `device` ([`wired_as_lead_of`]),
/// pre-assembled or cut from the reel.
pub fn last_wired_alike(q: &Q, device: Id<Device>) -> Option<Id<Device>> {
    last_wired(q, device, |_| true)
}

fn last_wired(q: &Q, device: Id<Device>, takes: impl Fn(Id<Device>) -> bool) -> Option<Id<Device>> {
    let part = |d: Id<Device>| Some(q.devices().get(d)?.own_part()?.part.copy);
    let own = part(device)?;
    (q.get::<LeadDevices>(()).iter())
        .filter(|(c, d)| **d != device && part(**d) == Some(own) && takes(**c))
        .map(|(cable, _)| *cable)
        .max_by_key(|c| ew_mltext::natural_key(&crate::short_tag(q, *c)))
}

/// The colour a core or a pin named by its IEC 60757 colour code has (`GNYE` is green and yellow).
pub fn core_colour(code: &str) -> Option<ColourSpec> {
    let iec = |c: &str| c.parse::<IecColour>().ok().map(ColourCode::Iec);
    match code {
        "GNYE" => Some(ColourSpec::two(iec("GN")?, iec("YE")?)),
        _ => iec(code).map(ColourSpec::one),
    }
}

/// Whether pin `pin` of part `part` is a wire of the cable moulded on it (Cable moulded on in Parts, doc 07 §5.14.2): the
/// maker landed it, so it is no clamp and nothing asks or checks one of it. The pins of a moulded cable are those named
/// by a conductor's colour, as the tick is asked of.
pub(crate) fn moulded_pin(part: &Part, pin: &CpData) -> bool {
    moulded_on(part) && core_colour(pin.designation.as_str()).is_some()
}

/// Whether a cable is moulded on `part` (Cable moulded on in Parts).
pub(crate) fn moulded_on(part: &Part) -> bool {
    part.sections.lead.as_ref().is_some_and(|l| l.moulded)
}

/// Whether connection point `cp` is a wire of the cable moulded on its device ([`moulded_pin`]): its end there is the
/// maker's, whatever wire is drawn to it. Of a piece without named pins, every pin is one, as Parts asks no clamp of it.
fn moulded_end(q: &Q, cp: CpRef) -> bool {
    let device = q.functions().get(cp.function).and_then(|f| f.device);
    let Some(device) = device.and_then(|d| q.devices().get(d)) else {
        return false;
    };
    let cps = q.get::<FunctionCps>(cp.function);
    let Some(at) = cps.iter().find(|c| c.idx == cp.idx) else {
        return false;
    };
    (device.parts.iter().filter(|u| u.added.is_none()))
        .filter_map(|u| q.parts().get(u.part.copy))
        .any(|p| match at.pin {
            Some((pin, _)) => (p.item.cp_pattern.iter()).any(|c| c.idx == pin && moulded_pin(&p.item, c)),
            None => moulded_on(&p.item),
        })
}

/// The device whose lead `cable` is by its wiring, pre-assembled or not: the one device, no terminal, at which all its
/// connected cores end; of two such, the one outside the cabinet the other stands in. `None` where there is none.
pub fn wired_as_lead_of(q: &Q, cable: Id<Device>) -> Option<Id<Device>> {
    q.get::<LeadDevices>(()).get(&cable).copied()
}

/// The device the pre-assembled cable `cable` belongs to (a sensor and its lead, [`wired_as_lead_of`]). `None` for one
/// that belongs to none, and for a cable that is not pre-assembled.
pub fn lead_device(q: &Q, cable: Id<Device>) -> Option<Id<Device>> {
    wired_as_lead_of(q, cable).filter(|_| pre_assembled(q, cable))
}

/// Whether a pre-assembled cable with a part of its own belongs to `device`: that cable is ordered as itself, so the
/// cable among the accessories of the device's part is not counted beside it (doc 08 §7.3 rule 3). A lead without a part
/// is that accessory.
pub(crate) fn has_ordered_lead(q: &Q, device: Id<Device>) -> bool {
    q.get::<LeadDevices>(()).iter().any(|(cable, d)| {
        *d == device
            && pre_assembled(q, *cable)
            && q.devices().get(*cable).is_some_and(|c| c.own_part().is_some())
    })
}

/// The device that brings `cable`, a pre-assembled cable without a part of its own, with it (doc 08 §7.3 rule 3): the one
/// it belongs to. `None` for a cable with a part, one that belongs to no device, and any other device.
pub fn comes_with(q: &Q, cable: Id<Device>) -> Option<Id<Device>> {
    q.devices()
        .get(cable)
        .filter(|d| d.own_part().is_none())
        .and_then(|_| lead_device(q, cable))
}

/// Whether a maker made the end `end` of a wire, a core of `cable` where it is one: a pre-assembled cable's at the
/// device it belongs to, and any wire's at a wire of a cable moulded on its device ([`moulded_end`]).
pub(crate) fn makers_end(q: &Q, cable: Option<Id<Device>>, end: &WireEnd) -> bool {
    let device = |d| q.functions().get(end.cp.function).and_then(|f| f.device) == Some(d);
    end.kind == EndKind::Device
        && (cable.and_then(|c| lead_device(q, c)).is_some_and(device) || moulded_end(q, end.cp))
}

/// `lead_devices()`: the device of every cable wired as the lead of one ([`wired_as_lead_of`]).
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
            .filter(|(_, d)| d.aspects.cable.is_some())
            .map(|(id, _)| id)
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
        // Whether `a` stands outside the cabinet `b` stands in: on the machine, or in another location than those
        // of the cabinet that holds `b`.
        let outside = |a: Id<Device>, b: Id<Device>| {
            let home = crate::layout::location_of(q, b);
            device_place(q, Some(b), home) == EndPlace::Inside
                && match device_place(q, Some(a), home) {
                    EndPlace::OnMachine(_) => true,
                    EndPlace::Outside(_) => home.is_some_and(|l| cabinet_of(q, l).is_some()),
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
