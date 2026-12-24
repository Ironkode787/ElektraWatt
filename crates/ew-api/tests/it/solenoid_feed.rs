// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What feeds a solenoid inside a valve terminal (EW-FL-009, doc 11 §3.2): the terminal's L+ with a bus node, its plug
//! pin on a multipin. The starter's terminals with its valve for 24 V DC on position 1.

use ew_api::Session;
use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_ids::{Id, Uuid};
use serde_json::json;

use crate::common::library_part;
use crate::valve_count::{fluid_page, own_terminal, place, project, run, set_positions, valve};

/// The starter's terminal `number` on page 201 with a valve on its first position.
fn terminal(number: &str) -> (Session, Uuid) {
    let mut s = project(2650);
    let part = library_part(&s, number);
    let key = "ew.gen.blackbox";
    let embed = s.starter_embed_part(part, key).expect("its closure");
    let copies = embed.map_or_else(Vec::new, |e| e.copies);
    let symbol = s.starter_symbol_copy(key).expect("the box");
    let page = fluid_page(&s);
    let (pos, b) = s.slot_box(page, (80_000_000, 80_000_000), 4).expect("a box");
    let params = json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [pos.0, pos.1], "box": b,
        "target": {"from_part": {"part": part.to_string(), "template": 0, "letter": "K"}}, "copies": copies});
    run(&mut s, "box.black", params).expect("placed");
    let t = {
        let q = s.query();
        let id = q.devices().ids().next().expect("the terminal");
        id.as_uuid()
    };
    let one = valve(&s);
    set_positions(&mut s, t, &[(1, one)]).expect("a valve");
    (s, t)
}

/// The voltage `voltage` of `current` defined at pin `pin` of terminal `t`.
fn feed(s: &mut Session, t: Uuid, pin: &str, (voltage, current): (&str, &str)) {
    let (f, idx) = {
        let q = s.query();
        let main = (*q.get::<ew_derive::MainFunction>(Id::from_uuid(t))).expect("its function");
        let cps = q.get::<ew_derive::FunctionCps>(main);
        let cp = cps.iter().find(|c| c.designation == pin).expect("the pin");
        (main.to_string(), cp.idx)
    };
    let params = json!({"at": {"cp": {"function": f, "idx": idx}}, "name": format!("P{pin}"),
        "voltage": voltage, "env": {"ac_dc": current}});
    run(s, "potential.define", params).expect("defined");
}

fn found(s: &Session) -> Vec<String> {
    let report = s.check(&PRE_DELIVERY, CheckMode::Online);
    let of = report.findings.iter().filter(|f| f.rule == "EW-FL-009");
    of.map(|f| f.message()).collect()
}

const V24: (&str, &str) = ("24", "dc");
const V48: (&str, &str) = ("48", "dc");
const V230: (&str, &str) = ("230", "ac");

/// A bus node feeds its solenoids from its L+.
#[test]
fn the_l_plus_of_a_bus_node_feeds_its_solenoids() {
    for (given, said) in [(V24, None), (V48, Some("48 V DC")), (V230, Some("230 V AC"))] {
        let (mut s, t) = terminal("EW-GEN-VTM-1");
        feed(&mut s, t, "L+", given);
        let found = found(&s);
        match said {
            None => assert_eq!(found, Vec::<String>::new()),
            Some(v) => {
                assert_eq!(found.len(), 1, "{v}: {found:?}");
                assert!(found[0].contains("the coil is for 24 V DC, but "), "{found:?}");
                assert!(found[0].contains(&format!(":L+ ({v}) feeds it")), "{found:?}");
            }
        }
    }
}

/// A multipin's solenoid is fed at its own pin of the plug: pin 1 is the 14 of position 1; pin 4, of the empty
/// position 2, feeds nothing.
#[test]
fn the_plug_pin_of_a_multipin_feeds_its_solenoid() {
    for (pin, given, said) in [("1", V24, false), ("4", V230, false), ("1", V230, true)] {
        let (mut s, t) = terminal("EW-GEN-VTP-1");
        feed(&mut s, t, pin, given);
        let found = found(&s);
        assert_eq!(found.len(), usize::from(said), "{pin} {given:?}: {found:?}");
        assert!(
            found.iter().all(|f| f.contains(":1 (230 V AC) feeds it")),
            "{found:?}"
        );
    }
}

/// Of two L+ pins the program does not know which feeds the valves: one of the coil's voltage is enough.
#[test]
fn one_l_plus_of_two_that_fits_is_enough() {
    for (first, said) in [(V24, 0), (V230, 1)] {
        let mut s = project(2651);
        let (_, mut doc) = own_terminal(&s, "OWN-VTM-2L", None, 4);
        let pins = doc["cp_pattern"].as_array_mut().expect("its pins");
        let m = pins.iter_mut().find(|p| p["designation"] == "M").expect("M");
        m["potential_role"] = json!("l_plus");
        let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part");
        doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
        let t = place(&mut s, &doc, None, (80_000_000, 80_000_000)).expect("placed");
        let one = valve(&s);
        set_positions(&mut s, t, &[(1, one)]).expect("a valve");
        feed(&mut s, t, "L+", first);
        feed(&mut s, t, "M", V48);
        let found = found(&s);
        assert_eq!(found.len(), said, "{first:?}: {found:?}");
    }
}
