// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Doc 08 §3.5 step 2a: a potential that nobody named and that carries a PLC channel's signal is named by the
//! channel's address, whatever the program would build else (the supply's name, a member's pin). A person's name stands,
//! and so does the supply's name of a potential an input only watches.
//!
//! The fixture: a supply "24V" on fuse -F1, behind it the switch -S1; an input card whose pins are wired to, in the
//! order of its channels: the switch, the fuse's output (watched), a lamp, a lamp whose potential is defined "START",
//! a lamp whose potential an interruption point names "SIG", and a power supply's plus.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{NameSource, PotentialNameOf, PotentialPartition, Q};
use ew_ids::v5;
use ew_model::EndpointKey;
use ew_schema::Device;
use serde_json::{Value, json};

const PAGE: u128 = 0x100;
const CARD: u128 = 0x3001;
/// The card's function, its pin n the channel n.
const PINS: u128 = 0x3101;
const PIN_COUNT: u16 = 6;

fn cp(f: u128, idx: u16) -> Value {
    json!({"cp": [uid(f), idx]})
}

fn fixture() -> Fx {
    let mut fx = Fx::new();
    fx.page(PAGE, 1, None, "multi_line", &[], "one");
    let plain: Vec<(u16, String)> = (0..PIN_COUNT).map(|n| (n, (n + 1).to_string())).collect();
    let plain: Vec<(u16, &str)> = plain.iter().map(|(n, d)| (*n, d.as_str())).collect();
    fx.fndef(0x500, ["Misc", "Misc", "Plain"], &plain);
    fx.fndef(0x501, ["Misc", "Misc", "Ip"], &[(0, "1")]);
    fx.symbol(0x511, 0x501, json!("origin"), &[(0, 0, 0, 0)]);
    for (def, category) in [
        (0x502, ["ProtectionOvercurrent", "Fuse", "Fuse"]),
        (0x503, ["Misc", "Misc", "Switch"]),
    ] {
        fx.lib_item(
            "fndef",
            def,
            json!({
                "meta": {}, "category": category, "contact_kind": "pole",
                "cps": [{"idx": 0, "designation": "1"}, {"idx": 1, "designation": "2"}],
                "internal": [{"a": 0, "b": 1, "kind": {"pass_through": {"opens": true}}}],
            }),
        );
    }
    fx.lib_item(
        "fndef",
        0x504,
        json!({
            "meta": {}, "category": ["Misc", "Misc", "Supply"], "contact_kind": "none",
            "cps": [{"idx": 0, "designation": "+", "potential_role": "l_plus"}],
        }),
    );
    fx.lib_item(
        "part",
        0x600,
        json!({
            "meta": {}, "kind": "device",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "part_number": "DI-8",
            "sections": {"plc": {
                "role": "module",
                "io": [{"dir": "in", "bits": 8}],
                "channels": {"count": 8, "kind": "di", "data_type": "Bool", "designation": "{n}"},
                "bit_of": "n",
            }},
        }),
    );
    fx.push(
        json!({"$k": "plc_config_project", "id": uid(0x50), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}),
    );
    fx.device(0x3000, "K", Some(1))
        .with("plc_station", json!({"config_project": uid(0x50), "role": "cpu"}));
    fx.device(CARD, "A", Some(2))
        .with("parent", json!(uid(0x3000)))
        .with("position", json!(1))
        .with("parts", json!([{"part": {"copy": uid(0x600)}, "qty": "1"}]))
        .with("plc_module", json!({}));
    fx.function(PINS, Some(CARD), 0x500, true);
    for n in 0..PIN_COUNT {
        fx.push(json!({
            "$k": "channel", "id": v5::plc_channel_id::<Device, ()>(id(CARD), n).as_uuid().to_string(),
            "module": uid(CARD), "number": n, "kind": "di", "binding": cp(PINS, n),
        }));
    }
    for (f, def, letter) in [
        (0x1001, 0x502, "F"),
        (0x1002, 0x503, "S"),
        (0x1003, 0x500, "P"),
        (0x1004, 0x500, "P"),
        (0x1005, 0x500, "P"),
        (0x1006, 0x504, "G"),
    ] {
        fx.device(f + 0x20_000, letter, Some(1));
        fx.function(f, Some(f + 0x20_000), def, true);
    }
    for (f, name, direction) in [(0x1101, "24V", "source"), (0x1102, "SIG", "target")] {
        fx.push(json!({
            "$k": "function", "id": uid(f), "def": uid(0x501), "kind": {"ip": {"name": name, "direction": direction}},
        }));
        fx.rep(
            f + 0x10_000,
            PAGE,
            0x511,
            &[f],
            0,
            i64::try_from(f - 0x1100).expect("a row") * 8_000_000,
        );
    }
    let wires = [
        (cp(0x1101, 0), cp(0x1001, 0)),
        (cp(0x1001, 1), cp(0x1002, 0)),
        (cp(0x1002, 1), cp(PINS, 0)),
        (cp(0x1001, 1), cp(PINS, 1)),
        (cp(0x1003, 0), cp(PINS, 2)),
        (cp(0x1004, 0), cp(PINS, 3)),
        (cp(0x1005, 0), cp(PINS, 4)),
        (cp(0x1005, 0), cp(0x1102, 0)),
        (cp(0x1006, 0), cp(PINS, 5)),
    ];
    for (n, (a, b)) in (0x2001..).zip(wires) {
        fx.push(json!({"$k": "connection", "id": uid(n), "page": uid(PAGE), "a": a, "b": b}));
    }
    fx.push(json!({"$k": "potential_def", "id": uid(0x5001), "at": cp(0x1004, 0), "name": "START"}));
    fx
}

/// The name of the potential at each pin of the card, and whether a channel gives it.
fn names(fx: &Fx) -> Vec<(String, bool)> {
    let m = fx.build();
    let q = Q::new(&m);
    let part = q.get::<PotentialPartition>(());
    (0..PIN_COUNT)
        .map(|n| {
            let p = part
                .potential_at(EndpointKey::Cp(id(PINS), n))
                .expect("a potential");
            let name = &q.get::<PotentialNameOf>(p.id).name;
            (name.text.clone(), matches!(name.source, NameSource::Channel(_)))
        })
        .collect()
}

#[test]
fn a_signal_nobody_named_is_named_by_its_channel() {
    let seen = names(&fixture());
    let texts: Vec<&str> = seen.iter().map(|(t, _)| t.as_str()).collect();
    let [switch, _, lamp, defined, point, _] = texts.as_slice() else {
        panic!("{texts:?}")
    };
    assert_eq!((*switch, *lamp), ("I0.0", "I0.2"), "nobody's name");
    assert_eq!((*defined, *point), ("START", "SIG"), "a person's name stands");
    // The fuse's output and the power supply's plus feed more than the input that watches them.
    let by_channel: Vec<bool> = seen.iter().map(|(_, c)| *c).collect();
    assert_eq!(by_channel, [true, false, true, false, false, false]);
}

/// Two controllers may both have an I0.0: the card's tag then tells them apart.
#[test]
fn two_configuration_projects_name_the_card_before_the_address() {
    let mut fx = fixture();
    fx.push(
        json!({"$k": "plc_config_project", "id": uid(0x51), "name": "PLC2", "profile": "siemens-tia-intl@2027.1"}),
    );
    let (name, by_channel) = names(&fx).remove(0);
    assert!(by_channel);
    let card = name.strip_suffix("/I0.0").unwrap_or_else(|| panic!("{name}"));
    assert!(card.contains('A') && !card.starts_with('-'), "{name}");
}
