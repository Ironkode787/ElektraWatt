// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Signal group (doc 10-window "Following a signal"): for a selection that lies on the way of a traced signal, one
//! row per station of the way in its order from the card, Channel, Wire, Terminal, Cable core, Device, each a link to
//! that station's place; the row of what is selected is plain. Read from `ew_derive::ways_of`, nothing stored.

use ew_derive::{Q, WayStation, cp_label};
use ew_ids::Id;
use ew_schema::{Channel, Connection, Device};

use super::sections::{Built, derived};
use super::{DerivedRow, Provenance, RowValue};
use crate::output::fields::{Category, FieldType};

/// The Signal rows of `kind`'s selection, the one device, connection or channel it is: the first way it lies on.
pub(super) fn signal_rows(
    q: &Q,
    kind: &str,
    device: Option<Id<Device>>,
    connection: Option<Id<Connection>>,
    channel: Option<Id<Channel>>,
) -> Vec<Built> {
    let Some(way) = ew_derive::ways_of(q, device, connection, channel)
        .into_iter()
        .next()
    else {
        return Vec::new();
    };
    let device_of = |pin: &ew_derive::CpRef| q.functions().get(pin.function).and_then(|f| f.device);
    let carries = |wire: Id<Connection>| {
        connection.is_some_and(|c| {
            q.get::<ew_derive::WireRecordSet>(())
                .iter()
                .find(|r| r.wire.id == wire)
                .is_some_and(|r| r.wire.constituents.contains(&c))
        })
    };
    // A station's place: the page of its drawing, what to select there and the pin to land on.
    let at_pin = |pin: &ew_derive::CpRef| {
        let rep = q
            .idx()
            .reps_of_function(pin.function)
            .find_map(|r| q.reps().get(r).map(|x| (r, x.page)));
        rep.map(|(r, page)| {
            serde_json::json!({ "page": page.as_uuid().to_string(), "select": [r.as_uuid().to_string()],
                "pin": [pin.function.as_uuid().to_string(), pin.idx] })
        })
    };
    let at_wire = |wire: Id<Connection>| {
        q.connections().get(wire).and_then(|c| c.page).map(|page| {
            serde_json::json!({ "page": page.as_uuid().to_string(), "select": [wire.as_uuid().to_string()] })
        })
    };
    let count = |f: fn(&WayStation) -> bool| way.iter().filter(|s| f(s)).count();
    let (wires, terminals, cores) = (
        count(|s| matches!(s, WayStation::Wire { .. })),
        count(|s| matches!(s, WayStation::Terminal { .. })),
        count(|s| matches!(s, WayStation::Core { .. })),
    );
    let name = |member: &str, k: usize, of: usize| {
        if of > 1 {
            format!("signal.{member}[{k}]")
        } else {
            format!("signal.{member}")
        }
    };
    let (mut w, mut t, mut c) = (0, 0, 0);
    let mut out = Vec::new();
    for station in &way {
        let (name, text, place, here) = match station {
            WayStation::Channel {
                channel: ch,
                pin,
                address,
            } => {
                let pin_text = cp_label(q, *pin);
                let text = if address.is_empty() {
                    pin_text
                } else {
                    format!("{address} \u{b7} {pin_text}")
                };
                (
                    "signal.channel".to_owned(),
                    text,
                    at_pin(pin),
                    channel == Some(*ch),
                )
            }
            WayStation::Wire { wire, number } => {
                w += 1;
                let text = number.clone().unwrap_or_else(|| "\u{2014}".to_owned());
                (name("wire", w - 1, wires), text, at_wire(*wire), carries(*wire))
            }
            WayStation::Terminal { pin } => {
                t += 1;
                (
                    name("terminal", t - 1, terminals),
                    cp_label(q, *pin),
                    at_pin(pin),
                    device.is_some() && device_of(pin) == device,
                )
            }
            WayStation::Core { wire, core } => {
                c += 1;
                let text = q
                    .conductors()
                    .get(*core)
                    .map(|k| format!("{} {}", ew_derive::short_tag(q, k.cable), k.core.as_str()))
                    .unwrap_or_default();
                (
                    name("cable_core", c - 1, cores),
                    text,
                    at_wire(*wire),
                    carries(*wire),
                )
            }
            WayStation::Device { pin } => (
                "signal.device".to_owned(),
                cp_label(q, *pin),
                at_pin(pin),
                device.is_some() && device_of(pin) == device,
            ),
        };
        // What is selected is plain; every other station a link to its place.
        let (ty, json) = match place.filter(|_| !here) {
            Some(json) => (FieldType::Link { kind: "place".into() }, json),
            None => (FieldType::Text, serde_json::Value::String(text.clone())),
        };
        out.push(derived(DerivedRow {
            kind,
            name: &name,
            partner: None,
            category: Category::Signal,
            ty,
            value: RowValue::One { json, text },
            provenance: Provenance::Derived {
                via: text!("via-signal"),
            },
            actions: Vec::new(),
        }));
    }
    out
}
