// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A protective conductor is PE or PEN, never FE: the one answer (`ew_derive::is_protective`) every place reads, the
//! cable's green-yellow core, the colour a wire is drawn in and the check of a green-yellow wire.

use crate::common;
use crate::joined_contacts::{drawn, place};
use crate::pins_of_a_part::{connect, devices, newest};
use crate::qet_elements::functions;

use ew_api::Session;
use ew_api::window::CorePlace;
use ew_ids::Id;
use ew_schema::{Connection, Function};
use serde_json::json;

const HEATER: &str = "ew.iec.heater@qet10";

/// A heater placed at column `col`; its function.
fn heater(s: &mut Session, col: i64) -> Id<Function> {
    let known = devices(s);
    place(s, HEATER, col, &json!({"new_device": {"letter": "E"}}));
    let device = newest(s, &known);
    functions(s, device)[0].0
}

/// A wire between two heaters of its own on a potential of the type `ptype`, drawn in the columns from `col`.
fn wire_of(s: &mut Session, col: i64, ptype: &str) -> Id<Connection> {
    let (a, b) = (heater(s, col), heater(s, col + 10));
    let known: Vec<Id<Connection>> = s.query().connections().ids().collect();
    connect(s, (a, 0), (b, 0));
    let wire = (s.query().connections().ids())
        .find(|c| !known.contains(c))
        .expect("the wire");
    let at = json!({"cp": {"function": a.to_string(), "idx": 0}});
    let params = json!({"at": at, "name": ptype.to_uppercase(), "ptype": ptype});
    common::run_cmd(s, "potential.define", params);
    wire
}

/// The colour `wire` is drawn in, as its codes are written.
fn colour_of(s: &Session, wire: Id<Connection>) -> String {
    let q = s.query();
    let props = q.get::<ew_derive::ConnWireProps>(wire);
    let colour = props.first().and_then(|(_, p)| p.colour.as_ref());
    colour.map_or_else(String::new, |c| ew_derive::text::colour_text(&c.value))
}

/// Whether EW-POT-004 (green-yellow is for PE and PEN only) is about `wire`.
fn said_green_yellow(s: &Session, wire: Id<Connection>) -> bool {
    (ew_checks::run(&s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online).findings)
        .iter()
        .any(|f| f.rule == "EW-POT-004" && f.targets.iter().any(|t| t.id == wire.cast()))
}

/// Each kind of conductor: its potential type, the core it needs in a cable, the colour it is drawn in, and whether a
/// green-yellow wire of it is a finding.
const KINDS: [(&str, CorePlace, &str, bool); 5] = [
    ("pe", CorePlace::GreenYellow, "GNYE", false),
    ("pen", CorePlace::GreenYellow, "GNYE", false),
    ("fe", CorePlace::Core, "PK", true),
    ("n", CorePlace::Core, "BU", true),
    ("l1", CorePlace::Core, "BK", true),
];

#[test]
fn pe_and_pen_are_protective_conductors_and_fe_is_none() {
    let (mut s, _) = drawn();
    let wires: Vec<Id<Connection>> = (KINDS.iter().zip(0i64..))
        .map(|((ptype, ..), i)| wire_of(&mut s, 40 + 30 * i, ptype))
        .collect();
    let ids: Vec<_> = wires.iter().map(|w| w.as_uuid()).collect();
    let places = s.core_places(&ids);
    let mut wrong = Vec::new();
    for ((ptype, place, colour, _), (wire, got)) in KINDS.iter().zip(wires.iter().zip(&places)) {
        let drawn = colour_of(&s, *wire);
        if got != place || drawn != *colour {
            wrong.push(format!("{ptype}: {got:?}, drawn {drawn}"));
        }
    }
    // A new cable of 3G1.5 over a phase, the neutral and the PEN: the PEN takes the green-yellow core.
    let (l1, n, pen) = (ids[4], ids[3], ids[1]);
    let (cores, _) = s
        .cable_type(None, &[l1, n, pen], "3G1.5")
        .expect("a written type");
    let rows: Vec<_> = [l1, n, pen].map(|w| (w, String::new())).into();
    let given: Vec<String> = s.assign_cores(&cores, &rows).into_iter().map(|r| r.1).collect();
    if given != ["BN", "BU", "GNYE"] {
        wrong.push(format!("3G1.5 over L1, N and PEN: {given:?}"));
    }
    // Every wire coloured green-yellow by hand: the check says the ones that are no protective conductor.
    for w in &wires {
        let params = json!({
            "kind": "connection", "targets": [w.to_string()], "path": "overrides.colour", "value": ["GN", "YE"],
        });
        common::run_cmd(&mut s, "fields.set", params);
    }
    for ((ptype, .., found), wire) in KINDS.iter().zip(&wires) {
        if said_green_yellow(&s, *wire) != *found {
            wrong.push(format!("{ptype}: the green-yellow finding"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
