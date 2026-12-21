// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The side of a terminal a wire wants to land on (doc 08 §6.3): the strip's internal side for a wire to a device of
//! the cabinet, its field side for one to the field; and what a strip's two sides are by its wires.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_schema::{Device, Side};

use crate::layout::{EndPlace, device_place, location_of};
use crate::wires::{EndKind, PhysicalWire, WireEnd};
use crate::{CpRef, FunctionCps, Q, WireRecordSet};

/// The side of `terminal` that a wire from it wants (doc 08 §6.3), read from where the wire's far end `far` (the physical
/// wire's other end) lies for the strip's cabinet ([`device_place`]): the strip's internal side when the far end's
/// device stands in it (none on both counts as the same location); its field side when it stands outside, on the machine
/// or in another location, when the far end is an external point (a supply that comes in from outside the drawing), or
/// when `core` (a cable's core goes to the field); `None` when it cannot be told (one of the two without a location, a
/// point without a partner).
pub fn wanted_side(q: &Q, terminal: Id<Device>, far: &WireEnd, core: bool) -> Option<Side> {
    let strip = q.devices().get(terminal)?.aspects.terminal.as_ref()?.strip;
    let field = q.devices().get(strip)?.aspects.strip.as_ref()?.field_side.clone();
    let internal = match field {
        Side::Side1 => Side::Side2,
        _ => Side::Side1,
    };
    if core || far.kind == EndKind::External {
        return Some(field);
    }
    if far.kind != EndKind::Device {
        return None;
    }
    let device = q.functions().get(far.cp.function)?.device;
    match device_place(q, device, location_of(q, strip)) {
        EndPlace::Inside => Some(internal),
        EndPlace::Outside(_) | EndPlace::OnMachine(_) => Some(field),
        EndPlace::Unknown => None,
    }
}

/// The side of `terminal` that the physical wire `wire`, which ends at its clamp `here`, asks for (doc 08 §6.3): what
/// [`wanted_side`] reads from its other end, reached without a point, or outside the project where a supply comes in; a
/// point to another page tells nothing. The turn of a terminal to its first wire and EW-TERM-007 both ask it.
pub fn asked_side(q: &Q, terminal: Id<Device>, here: CpRef, wire: &PhysicalWire) -> Option<Side> {
    let far = wire.ends.iter().find(|e| e.cp != here)?;
    (far.kind == EndKind::External || wire.ips.is_empty())
        .then(|| wanted_side(q, terminal, far, wire.core.is_some()))
        .flatten()
}

/// What a strip's two sides are by its wires (doc 08 §6.1, doc 13 §3.1): the one reading of them, which the papers'
/// legend and the window's hint say.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum StripSides {
    /// The cabinet's wiring on one side and the field on the other: the field on side 2 (`true`) or on side 1.
    Field(bool),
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
            Self::Field(on_2) => Some(on_2),
            Self::Open { field, on_2 } => Some(field == on_2),
            Self::Cabinet | Self::Mixed | Self::BothField => None,
        }
    }
}

/// Every strip with terminals and what its two sides are (doc 08 §6.1, doc 13 §3.1). Per side: the field where a wire
/// on it has its other end made on site, the cabinet's wiring where it has wires and none so, and for a strip without a
/// wire what its field side setting says (the field cable not drawn yet).
pub fn strip_sides(q: &Q) -> BTreeMap<Id<Device>, StripSides> {
    let devices = q.devices();
    // Per strip, per terminal: (internal !site wire on side 1, on side 2, field site wire on side 1, on side 2).
    let mut terminals: BTreeMap<Id<Device>, BTreeMap<Id<Device>, [bool; 4]>> = BTreeMap::new();
    for (id, d) in devices.iter() {
        if let Some(t) = &d.aspects.terminal {
            terminals.entry(t.strip).or_default().entry(id).or_default();
        }
    }
    for r in q.get::<WireRecordSet>(()).iter() {
        for (i, end) in r.wire.ends.iter().enumerate() {
            let Some((terminal, strip)) = q
                .functions()
                .get(end.cp.function)
                .and_then(|f| f.device)
                .and_then(|d| Some((d, devices.get(d)?.aspects.terminal.as_ref()?.strip)))
            else {
                continue;
            };
            let side2 = q
                .get::<FunctionCps>(end.cp.function)
                .iter()
                .any(|c| c.idx == end.cp.idx && c.side == Some(Side::Side2));
            let k = usize::from(side2);
            let seen = terminals.entry(strip).or_default().entry(terminal).or_default();
            if r.ends[1 - i].site {
                seen[2 + k] = true;
            } else {
                seen[k] = true;
            }
        }
    }
    let mut out = BTreeMap::new();
    for (strip, of) in terminals {
        let Some(setting) = devices.get(strip).and_then(|d| d.aspects.strip.as_ref()) else {
            continue;
        };
        let any = |k: usize| of.values().any(|t| t[k]);
        let (int_1, int_2, fld_1, fld_2) = (any(0), any(1), any(2), any(3));
        let (wired_1, wired_2) = (int_1 || fld_1, int_2 || fld_2);
        let field_on_1 = matches!(setting.field_side, ew_schema::Side::Side1);
        let kind = match (wired_1, wired_2) {
            (false, false) => StripSides::Field(!field_on_1),
            (true, false) | (false, true) => {
                let on_2 = !wired_1;
                let (has_int, has_fld) = if on_2 { (int_2, fld_2) } else { (int_1, fld_1) };
                if has_int && has_fld {
                    StripSides::Mixed
                } else {
                    StripSides::Open { field: has_fld, on_2 }
                }
            }
            (true, true) => match (int_1, int_2, fld_1, fld_2) {
                (true, false, false, true) => StripSides::Field(true),
                (false, true, true, false) => StripSides::Field(false),
                (true, true, false, false) => StripSides::Cabinet,
                (false, false, true, true) => {
                    let on = |k: usize| -> BTreeSet<Id<Device>> {
                        of.iter().filter(|(_, t)| t[k]).map(|(id, _)| *id).collect()
                    };
                    if on(2) == on(3) {
                        StripSides::BothField
                    } else {
                        StripSides::Mixed
                    }
                }
                _ => StripSides::Mixed,
            },
        };
        out.insert(strip, kind);
    }
    out
}
