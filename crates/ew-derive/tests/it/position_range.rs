// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's count of positions (doc 11 §3.2): rule 1 (the device's own count where its part's range holds
//! it, else the part's; a sub-base's range not read), rule 6 (its outputs and I/O width follow the count), rule 7 (a
//! multipin plug's pins above the count print nothing, its common stays) and the ranges Parts refuses.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{PlugPin, Q};
use serde_json::{Value, json};

const STATION: u128 = 0x51;
const UNDER: u128 = 0x52;
const MULTI: u128 = 0x53;
const PART: u128 = 0x61;
const PLUG: u128 = 0x62;
const BOX_FNDEF: u128 = 0x71;
const MAIN: u128 = 0x81;
const CFG: u128 = 0x91;

/// A terminal part of 4 positions made in 4 to 24, two outputs a position: its JSON.
fn terminal_part() -> Value {
    json!({
        "meta": {},
        "kind": "device",
        "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        "part_number": "OWN-VT",
        "sections": {
            "fluid": {"positions": 4, "position_range": {"min": 4, "max": 24}},
            "plc": {
                "role": "station",
                "io": [{"dir": "out", "bits": 8}],
                "channels": {"count": 8, "kind": "do"},
                "positions": {"count": 4, "map": [{"solenoid": "14", "channel": "2p"}, {"solenoid": "12", "channel": "2p+1"}]},
            },
        },
    })
}

/// The pins `1` … `25` of a 25-pin plug.
fn plug_pattern() -> Value {
    Value::Array(
        (0..25u16)
            .map(|i| json!({"idx": i, "designation": (i + 1).to_string()}))
            .collect(),
    )
}

/// A multipin terminal part of 8 positions made in 4 to 12 on a 25-pin plug (14 on pin 2p+1, 12 on 2p+2, p from 0).
fn plug_part() -> Value {
    json!({
        "meta": {},
        "kind": "device",
        "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        "part_number": "OWN-VTP",
        "cp_pattern": plug_pattern(),
        "sections": {"fluid": {"positions": 8, "position_range": {"min": 4, "max": 12},
            "pins": [{"solenoid": "14", "pin": "2p+1"}, {"solenoid": "12", "pin": "2p+2"}]}},
    })
}

/// A station of `TERMINAL_PART` with the own count `own`, a module of it under the station (a sub-base) with the count
/// 8 stored, and a multipin terminal of `plug_part` at 6 positions.
fn fixture(own: Option<u16>) -> Fx {
    let mut fx = Fx::new();
    fx.lib_item("part", PART, terminal_part());
    fx.lib_item("part", PLUG, plug_part());
    let cps: Vec<Value> = (0..25u16)
        .map(|i| json!({"idx": i, "designation": (i + 1).to_string()}))
        .collect();
    fx.lib_item(
        "fndef",
        BOX_FNDEF,
        json!({"meta": {}, "category": ["Overview", "Box", "Plug"], "contact_kind": "black_box", "cps": cps}),
    );
    fx.push(json!({"$k": "plc_config_project", "id": uid(CFG), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}));
    let station = fx
        .device(STATION, "K", Some(1))
        .with("parts", json!([{"part": {"copy": uid(PART)}, "qty": "1"}]))
        .with(
            "plc_station",
            json!({"config_project": uid(CFG), "role": "valve_terminal"}),
        );
    if let Some(n) = own {
        station.with("valve_terminal", json!({"positions": n}));
    }
    fx.device(UNDER, "K", Some(2))
        .with("parent", json!(uid(STATION)))
        .with("position", json!(1))
        .with("parts", json!([{"part": {"copy": uid(PART)}, "qty": "1"}]))
        .with("plc_module", json!({}))
        .with("valve_terminal", json!({"positions": 8}));
    fx.device(MULTI, "K", Some(3))
        .with("parts", json!([{"part": {"copy": uid(PLUG)}, "qty": "1"}]))
        .with("valve_terminal", json!({"positions": 6}));
    fx.function(MAIN, Some(MULTI), BOX_FNDEF, true);
    fx
}

/// Rule 1: the own count where the range holds it, else the part's; a sub-base has its part's count.
#[test]
fn the_count_is_the_devices_where_the_range_holds_it() {
    for (own, read) in [(None, 4), (Some(12), 12), (Some(30), 4), (Some(4), 4)] {
        let m = fixture(own).build();
        let q = Q::new(&m);
        assert_eq!(ew_derive::valve_positions(&q, id(STATION)), Some(read), "{own:?}");
    }
    let m = fixture(Some(12)).build();
    let q = Q::new(&m);
    let under = ew_derive::valve_count(&q, id(UNDER)).expect("a count");
    assert_eq!(
        (under.own, under.range),
        (4, None),
        "a sub-base's range is not read"
    );
}

/// Rule 6: at 12 positions the station gives 24 outputs in 24 bits, its map at 12 positions.
#[test]
fn the_outputs_follow_the_count() {
    let m = fixture(Some(12)).build();
    let q = Q::new(&m);
    let (_, plc) = ew_derive::module_part(&q, id(STATION)).expect("the PLC section");
    assert_eq!(plc.channel_count(), 24);
    assert_eq!(plc.io.iter().map(|r| r.bits).sum::<u32>(), 24);
    assert_eq!(plc.positions.as_ref().map(|p| p.count), Some(12));
    let m = fixture(None).build();
    let q = Q::new(&m);
    let (_, plc) = ew_derive::module_part(&q, id(STATION)).expect("the PLC section");
    assert_eq!(plc.channel_count(), 8, "at the part's count, the part's");
}

/// Rule 7 (FT-1773): at 6 of 4 to 12 positions, pins 1 to 12 carry solenoids, the pins 13 to 24 that only positions
/// above the count take print nothing, and pin 25, which no position of the range takes, is the common.
#[test]
fn a_multipin_plug_prints_the_pins_up_to_its_count() {
    let m = fixture(None).build();
    let q = Q::new(&m);
    let pins = ew_derive::plug_pins(&q, id(MULTI));
    let pin = |d: &str| pins.iter().find(|(p, _)| p == d).map(|(_, x)| x.clone());
    assert!(matches!(
        pin("12"),
        Some(PlugPin::Solenoid { position: 6, ref solenoid, .. }) if solenoid == "12"
    ));
    for d in ["13", "18", "24"] {
        assert_eq!(pin(d), None, "pin {d} prints nothing");
    }
    assert_eq!(pin("25"), Some(PlugPin::Common));
}

fn part(v: Value) -> ew_schema::Part {
    let mut doc = v;
    doc["$k"] = json!("part");
    doc["id"] = json!(uid(0x99));
    doc["library_id"] = json!(uid(LIBRARY));
    doc["item_id"] = json!(uid(0x98));
    doc["version"] = json!("1.0.0");
    doc["sha256"] = json!(format!("sha256:{}", "0".repeat(64)));
    match ew_schema::LibDocument::from_value(doc).expect("a part document") {
        ew_schema::LibDocument::Part(c) => c.item,
        _ => unreachable!(),
    }
}

fn refusal(v: Value) -> Option<(&'static str, String)> {
    ew_derive::position_range_refusal(&part(v)).map(|(f, t)| (f, t.english()))
}

/// What Parts shows: a range Saving refuses, at its field, in words; a range a terminal can be made in passes.
#[test]
fn parts_refuses_a_range_a_terminal_cannot_be_made_in() {
    assert_eq!(refusal(terminal_part()), None);
    assert_eq!(refusal(plug_part()), None);
    let mut v = terminal_part();
    v["sections"]["fluid"]["position_range"] = json!({"min": 8, "max": 32});
    assert_eq!(
        refusal(v),
        Some((
            "sections.fluid.positions",
            "The part has 4 positions. That is outside the range of 8 to 32. Choose a range that includes it."
                .into()
        ))
    );
    // Positions 8 in 8 to 32, the PLC data still written for its four positions: two outputs a position, as before.
    let mut v = terminal_part();
    v["sections"]["fluid"]["position_range"] = json!({"min": 8, "max": 32});
    v["sections"]["fluid"]["positions"] = json!(8);
    assert_eq!(refusal(v), None);
    let mut v = terminal_part();
    v["sections"]["fluid"]["position_range"] = json!({"min": 6, "max": 4});
    assert_eq!(
        refusal(v).map(|(f, _)| f),
        Some("sections.fluid.position_range.min")
    );
    let mut v = terminal_part();
    v["sections"]["plc"]["channels"]["count"] = json!(10);
    v["sections"]["plc"]["io"][0]["bits"] = json!(10);
    assert_eq!(
        refusal(v).map(|(_, t)| t),
        Some(
            "For a range of positions, every position must have the same number of outputs. 10 outputs cannot be divided over 4 positions."
                .into()
        )
    );
    let mut v = terminal_part();
    v["sections"]["plc"]["channels"]["count"] = json!(12);
    v["sections"]["plc"]["io"][0]["bits"] = json!(12);
    assert!(
        refusal(v).is_some_and(|(_, t)| t.ends_with("12 outputs do not match the solenoids of 4 positions.")),
        "three outputs a position for two solenoids"
    );
    let mut v = plug_part();
    v["sections"]["fluid"]["position_range"] = json!({"min": 4, "max": 13});
    assert_eq!(
        refusal(v).map(|(_, t)| t),
        Some("With 13 positions, solenoid 12 needs plug pin 26, but the plug has only 25 pins.".into())
    );
}
