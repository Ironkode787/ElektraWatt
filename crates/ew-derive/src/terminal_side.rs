// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The side of a terminal a wire wants to land on (doc 08 §6.3): the strip's internal side for a wire to a device of
//! the cabinet, its field side for one to the field; and what a strip's two sides are by its wires.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_schema::{Device, Side};

use crate::layout::{EndPlace, device_place, location_of};
use crate::wires::{EndKind, PhysicalWire, WireEnd};
use crate::{CpRef, FunctionCps, PhysicalWiresOf, PotentialPartition, Q, WireRecordSet};

/// The side of a strip's terminals that faces the field by its setting (`Strip.field_side`, side 2 unless it says
/// otherwise): the side a wire to the field belongs on. `None` for a device that is no strip.
pub fn field_side(q: &Q, strip: Id<Device>) -> Option<Side> {
    Some(q.devices().get(strip)?.aspects.strip.as_ref()?.field_side.clone())
}

/// The strip of the terminal the CP `cp` is on, and the terminal; `None` for a CP of another device.
fn terminal_of(q: &Q, cp: CpRef) -> Option<(Id<Device>, Id<Device>)> {
    let terminal = q.functions().get(cp.function)?.device?;
    Some((
        q.devices().get(terminal)?.aspects.terminal.as_ref()?.strip,
        terminal,
    ))
}

/// The physical side of the CP `cp`, as its part or definition names it.
fn side_of(q: &Q, cp: CpRef) -> Option<Side> {
    q.get::<FunctionCps>(cp.function)
        .iter()
        .find(|c| c.idx == cp.idx)?
        .side
        .clone()
}

/// Whether a wire of `strip` with the far end `far` goes to the field, read from where that end lies for the strip's
/// cabinet ([`device_place`]): `Some(true)` for a cable's core (`core`), an external point (a supply that comes in from
/// outside the drawing), a device on the machine or in another location; `Some(false)` for a device in the strip's own
/// cabinet; `None` when nothing tells it: an open end, or a location missing at the device, at the strip or at both.
fn to_the_field(q: &Q, strip: Id<Device>, far: &WireEnd, core: bool) -> Option<bool> {
    if core || far.kind == EndKind::External {
        return Some(true);
    }
    if far.kind != EndKind::Device {
        return None;
    }
    let home = location_of(q, strip);
    match device_place(q, q.functions().get(far.cp.function)?.device, home) {
        EndPlace::Outside(_) | EndPlace::OnMachine(_) => Some(true),
        EndPlace::Inside => home.map(|_| false),
        EndPlace::Unknown => None,
    }
}

/// The side of `strip` most of the wires of `device` lie on: two of its terminals at least, and more than on the other
/// side. `None` when they tell nothing.
fn side_beside(q: &Q, strip: Id<Device>, device: Id<Device>) -> Option<Side> {
    let partition = q.get::<PotentialPartition>(());
    let mut on: [BTreeSet<Id<Device>>; 2] = Default::default();
    for f in q.idx().functions_of_device(device) {
        for cp in q.get::<FunctionCps>(f).iter() {
            let here = CpRef::new(f, cp.idx);
            let Some(potential) = partition.potential_at(here.key()) else {
                continue;
            };
            for w in &q.get::<PhysicalWiresOf>(potential.id).wires {
                if !w.ends.iter().any(|e| e.cp == here) {
                    continue;
                }
                let Some(far) = w.ends.iter().find(|e| e.cp != here) else {
                    continue;
                };
                if let (Some((s, terminal)), Some(side)) = (terminal_of(q, far.cp), side_of(q, far.cp))
                    && s == strip
                {
                    on[usize::from(side != Side::Side1)].insert(terminal);
                }
            }
        }
    }
    match (on[0].len(), on[1].len()) {
        (one, two) if one >= 2 && one > two => Some(Side::Side1),
        (one, two) if two >= 2 && two > one => Some(Side::Side2),
        _ => None,
    }
}

/// The side of `terminal` that the physical wire `wire`, which ends at its clamp `here`, asks for by what its other end
/// is (doc 08 §6.3): the strip's field side where a sign says that it goes to the field and its internal side where it
/// stays in the cabinet ([`to_the_field`]), and also for a device and a strip that both have no location, which count
/// as in one place; `None` when nothing tells it. EW-TERM-007 asks this one: without a sign of the field it has nothing
/// to say.
pub fn told_side(q: &Q, terminal: Id<Device>, here: CpRef, wire: &PhysicalWire) -> Option<Side> {
    let far = wire.ends.iter().find(|e| e.cp != here)?;
    let strip = q.devices().get(terminal)?.aspects.terminal.as_ref()?.strip;
    let field = field_side(q, strip)?;
    let internal = match field {
        Side::Side1 => Side::Side2,
        _ => Side::Side1,
    };
    match to_the_field(q, strip, far, wire.core.is_some()) {
        Some(true) => Some(field),
        Some(false) => Some(internal),
        None => {
            let device = device_at(q, far)?;
            (location_of(q, strip).is_none() && location_of(q, device).is_none()).then_some(internal)
        }
    }
}

/// The side of `terminal` a new wire is given (doc 08 §6.3), the one its turn to its first wire asks: as
/// [`told_side`], but where no location tells it, first the side the other wires of the far device lie on (a motor's
/// earth goes beside its phases). That is a habit to follow while placing, not a sign that a terminal lies wrong.
pub fn asked_side(q: &Q, terminal: Id<Device>, here: CpRef, wire: &PhysicalWire) -> Option<Side> {
    let far = wire.ends.iter().find(|e| e.cp != here)?;
    let strip = q.devices().get(terminal)?.aspects.terminal.as_ref()?.strip;
    (to_the_field(q, strip, far, wire.core.is_some()).is_none())
        .then(|| side_beside(q, strip, device_at(q, far)?))
        .flatten()
        .or_else(|| told_side(q, terminal, here, wire))
}

/// The device the wire end `end` lies at; `None` for an end that is at none.
fn device_at(q: &Q, end: &WireEnd) -> Option<Id<Device>> {
    (end.kind == EndKind::Device)
        .then(|| q.functions().get(end.cp.function)?.device)
        .flatten()
}

/// What a strip's two sides are by its wires (doc 08 §6.1, doc 13 §3.1): the one reading of them, which the papers'
/// legend and the window's hint say.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum StripSides {
    /// The cabinet's wiring on one side and the field on the other.
    Field {
        /// The field is on side 2 (`true`) or on side 1.
        on_2: bool,
        /// Wires that stay in the cabinet lie on the field's side too, at some terminals.
        shared: bool,
    },
    /// The cabinet's wires on both sides.
    Cabinet,
    /// The field on side 1 of one terminal and on side 2 of another.
    Mixed,
    /// The field on both sides of the same terminals.
    BothField,
    /// One side wired; the other side holds no wire.
    Open {
        /// The wired side is the field's (`true`) or the cabinet's.
        field: bool,
        /// The wired side is side 2 (`true`) or side 1.
        on_2: bool,
    },
}

impl StripSides {
    /// Whether the field is on side 2 where one side is the cabinet's and the other the field's, an open side taken
    /// as the other of the wired one; `None` for a strip whose sides are not one of each.
    pub fn field_on_2(self) -> Option<bool> {
        match self {
            Self::Field { on_2, .. } => Some(on_2),
            Self::Open { field, on_2 } => Some(field == on_2),
            Self::Cabinet | Self::Mixed | Self::BothField => None,
        }
    }
}

/// Every strip with terminals and what its two sides are (doc 08 §6.1, doc 13 §3.1). The field is the side the wires to
/// the field lie on ([`to_the_field`], as [`told_side`] reads it), the cabinet's wiring the side only wires within the
/// cabinet lie on; what no wire tells (a strip without a wire, or whose devices have no location) is what the strip's
/// field side setting says.
pub fn strip_sides(q: &Q) -> BTreeMap<Id<Device>, StripSides> {
    /// The terminals of one side with a wire, with a wire to the field, and with a wire that stays in the cabinet.
    #[derive(Default)]
    struct On {
        wired: BTreeSet<Id<Device>>,
        field: BTreeSet<Id<Device>>,
        cabinet: BTreeSet<Id<Device>>,
    }
    let mut strips: BTreeMap<Id<Device>, [On; 2]> = BTreeMap::new();
    for (_, d) in q.devices().iter() {
        if let Some(t) = &d.aspects.terminal {
            strips.entry(t.strip).or_default();
        }
    }
    for r in q.get::<WireRecordSet>(()).iter() {
        for (i, end) in r.wire.ends.iter().enumerate() {
            let Some((strip, terminal)) = terminal_of(q, end.cp) else {
                continue;
            };
            let on = &mut strips.entry(strip).or_default()
                [usize::from(side_of(q, end.cp).is_some_and(|s| s != Side::Side1))];
            on.wired.insert(terminal);
            match to_the_field(q, strip, &r.wire.ends[1 - i], r.wire.core.is_some()) {
                Some(true) => on.field.insert(terminal),
                Some(false) => on.cabinet.insert(terminal),
                None => false,
            };
        }
    }
    strips
        .into_iter()
        .filter_map(|(strip, [one, two])| {
            let setting_on_2 = field_side(q, strip)? != Side::Side1;
            let field = |on_2: bool| StripSides::Field {
                on_2,
                shared: !(if on_2 { &two } else { &one }).cabinet.is_empty(),
            };
            let open = match (one.wired.is_empty(), two.wired.is_empty()) {
                (false, true) => Some((false, &one)),
                (true, false) => Some((true, &two)),
                _ => None,
            };
            let kind = match (one.field.is_empty(), two.field.is_empty()) {
                _ if let Some((on_2, side)) = open => StripSides::Open {
                    field: !side.field.is_empty() || (side.cabinet.is_empty() && on_2 == setting_on_2),
                    on_2,
                },
                (false, false)
                    if one.field == two.field && one.cabinet.is_empty() && two.cabinet.is_empty() =>
                {
                    StripSides::BothField
                }
                (false, false) => StripSides::Mixed,
                (true, false) => field(true),
                (false, true) => field(false),
                (true, true) => match (one.cabinet.is_empty(), two.cabinet.is_empty()) {
                    (false, false) => StripSides::Cabinet,
                    (false, true) => field(true),
                    (true, false) => field(false),
                    (true, true) => field(setting_on_2),
                },
            };
            Some((strip, kind))
        })
        .collect()
}
