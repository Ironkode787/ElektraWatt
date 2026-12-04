// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The side of a terminal a wire wants to land on (doc 08 §6.3): the strip's internal side for a wire to a device of
//! the cabinet, its field side for one to the field.

use ew_ids::Id;
use ew_schema::{Device, Endpoint, Side};

use crate::Q;
use crate::layout::location_of;

/// The side of `terminal` that a wire from it to `other` wants (doc 08 §6.3): the strip's internal side when the
/// device at `other` has the strip's location (both none counts), its field side when both have a location and they
/// differ, or when `core` (a cable's core goes to the field); `None` when it cannot be told (one of the two without a
/// location, an end that is no device's).
pub fn wanted_side(q: &Q, terminal: Id<Device>, other: &Endpoint, core: bool) -> Option<Side> {
    let strip = q.devices().get(terminal)?.aspects.terminal.as_ref()?.strip;
    let field = q.devices().get(strip)?.aspects.strip.as_ref()?.field_side.clone();
    let internal = match field {
        Side::Side1 => Side::Side2,
        _ => Side::Side1,
    };
    if core {
        return Some(field);
    }
    let Endpoint::Cp(f, _) = other else { return None };
    let device = q.functions().get(*f)?.device?;
    match (location_of(q, strip), location_of(q, device)) {
        (a, b) if a == b => Some(internal),
        (Some(_), Some(_)) => Some(field),
        _ => None,
    }
}
