// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The MVP rules of the EW-BUS pack: EW-BUS-001 (a TBD or duplicate station address in a
//! logical net, superseding EW-CORE-044) and EW-BUS-004 (the termination at the segment ends), on a PROFIBUS line of
//! three ports `-1K8193` — `-1K8194` — `-1K8195` (bus connections, no cable) on one physical and one logical net: the
//! master at address 1 and the two slaves at 2 and 3, the end ports terminated On, the middle one Off.

use crate::common;

use common::*;
use ew_checks::{Finding, Severity};
use ew_schema::Kind;
use serde_json::{Value, json};

const PNET: u128 = 0x40;
const LNET: u128 = 0x41;
const A: u128 = 0x2001;
pub(crate) const B: u128 = 0x2002;
const C: u128 = 0x2003;

/// The port names as the rules print them.
const NAME_A: &str = "-1K8193:DP";
const NAME_B: &str = "-1K8194:DP";
const NAME_C: &str = "-1K8195:DP";

fn port(role: &str, address: Value, termination: Option<&str>) -> Value {
    let mut p = json!({
        "interface": "DP", "bus": "profibus_dp", "role": role, "address": address,
        "logical_net": us(LNET), "physical_net": us(PNET),
    });
    if let Some(t) = termination {
        p["termination"] = json!(t);
    }
    p
}

/// The line with the ports `(role, address, termination)` of A, B and C.
pub(crate) fn line(ports: [(&str, Value, Option<&str>); 3]) -> Fx {
    let mut fx = Fx::base();
    fx.push(json!({"$k": "physical_net", "id": us(PNET), "name": "DP", "medium": "copper"}));
    fx.push(
        json!({"$k": "logical_net", "id": us(LNET), "bus": "profibus_dp", "name": "DP",
        "master": {"cp": [us(A), 0]}}),
    );
    for (n, (role, address, termination)) in [A, B, C].into_iter().zip(ports) {
        fx.func(n, P1);
        fx.rec_mut(&us(n))["bus_port"] = port(role, address, termination);
    }
    fx.conn(
        0x3001,
        P1,
        Ep::Cp(A, 1),
        Ep::Cp(B, 0),
        &json!({"kind": {"bus": {}}}),
    );
    fx.conn(
        0x3002,
        P1,
        Ep::Cp(B, 1),
        Ep::Cp(C, 0),
        &json!({"kind": {"bus": {}}}),
    );
    fx
}

pub(crate) fn consistent() -> [(&'static str, Value, Option<&'static str>); 3] {
    [
        ("master", json!({"value": {"profibus": 1}}), Some("on")),
        ("slave", json!({"value": {"profibus": 2}}), Some("off")),
        ("slave", json!({"value": {"profibus": 3}}), Some("on")),
    ]
}

/// (severity, discriminator, subject) of each finding.
fn rows(f: &[Finding]) -> Vec<(Severity, String, String)> {
    let mut out: Vec<(Severity, String, String)> = f
        .iter()
        .map(|f| (f.severity, f.discriminator.clone(), f.subject_english().clone()))
        .collect();
    out.sort();
    out
}

fn row(severity: Severity, discriminator: &str, subject: &str) -> (Severity, String, String) {
    (severity, discriminator.to_owned(), subject.to_owned())
}

#[test]
fn a_consistent_line_has_no_bus_finding() {
    let m = line(consistent()).build();
    for rule in ["EW-BUS-001", "EW-BUS-004", "EW-CORE-044"] {
        assert!(
            findings_of(&m, rule).is_empty(),
            "{rule}: {:#?}",
            findings_of(&m, rule)
        );
    }
}

/// EW-BUS-004: an end element Off is an error at that end (`end`); an element inside the segment On is an
/// error (`middle`); each with the port as target.
#[test]
fn ew_bus_004_reports_an_end_off_and_a_middle_on() {
    let mut ports = consistent();
    ports[2].2 = Some("off");
    let f = findings_of(&line(ports).build(), "EW-BUS-004");
    assert_eq!(rows(&f), [row(Severity::Error, "end", NAME_C)], "{f:#?}");
    assert_eq!(
        f[0].message(),
        format!("{NAME_C}: the termination is off at the end of the segment. Switch it on.")
    );
    assert_eq!(f[0].targets.len(), 1);
    assert_eq!(f[0].targets[0].kind, Kind::Function);

    let mut ports = consistent();
    ports[1].2 = Some("on");
    let f = findings_of(&line(ports).build(), "EW-BUS-004");
    assert_eq!(rows(&f), [row(Severity::Error, "middle", NAME_B)], "{f:#?}");
}

/// EW-BUS-004: an end walks inward to the nearest unclaimed terminating element; with one switch in the segment the
/// second end has none left (`missing`, an error at that end). A switch state of a newer format is an info
/// (`unknown`).
#[test]
fn ew_bus_004_reports_a_missing_termination_and_an_unknown_state() {
    let ports = [
        ("master", json!({"value": {"profibus": 1}}), None),
        ("slave", json!({"value": {"profibus": 2}}), None),
        ("slave", json!({"value": {"profibus": 3}}), Some("on")),
    ];
    let f = findings_of(&line(ports).build(), "EW-BUS-004");
    assert_eq!(rows(&f), [row(Severity::Error, "missing", NAME_C)], "{f:#?}");

    let mut ports = consistent();
    ports[2].2 = Some("auto");
    let f = findings_of(&line(ports).build(), "EW-BUS-004");
    assert_eq!(rows(&f), [row(Severity::Info, "unknown", NAME_C)], "{f:#?}");
}

/// EW-BUS-001 (EF-03): a TBD station address is one error on its port (`address`) and supersedes
/// EW-CORE-044's finding for the same port; a port without an address is not checked.
#[test]
fn ew_bus_001_reports_a_tbd_address_and_supersedes_ew_core_044() {
    let mut ports = consistent();
    ports[1].1 = json!("tbd");
    ports[2].1 = json!("not_applicable");
    let m = line(ports).build();
    let f = findings_of(&m, "EW-BUS-001");
    assert_eq!(rows(&f), [row(Severity::Error, "address", NAME_B)], "{f:#?}");
    assert_eq!(
        f[0].message(),
        format!("{NAME_B}: the station address is TBD. Enter it before release.")
    );
    assert!(findings_of(&m, "EW-CORE-044").is_empty(), "superseded");
}

/// EW-BUS-001 (FT-2208): an open PROFIBUS address's quick fix gives the port the next free station address, counted on
/// from the highest the net holds; two open ports are given two addresses, so applying both makes no duplicate.
#[test]
fn ew_bus_001_offers_the_next_free_address_for_a_tbd_port() {
    let fixes = |ports| {
        let mut f = findings_of(&line(ports).build(), "EW-BUS-001");
        f.sort_by_key(|f| f.subject_english().clone());
        f.iter()
            .map(|f| {
                let fix = f.fix.as_ref().expect("a quick fix");
                assert_eq!(
                    (fix.command.as_str(), &fix.params["path"]),
                    ("fields.set", &json!("bus_port.address"))
                );
                (
                    f.subject_english().clone(),
                    fix.params["value"].clone(),
                    ew_checks::messages::fix_label(fix, "en-GB"),
                )
            })
            .collect::<Vec<_>>()
    };
    let mut ports = consistent();
    ports[1].1 = json!("tbd");
    assert_eq!(
        fixes(ports),
        [(
            NAME_B.to_owned(),
            json!({"value": {"profibus": 4}}),
            "Use the next free address, 4".to_owned()
        )]
    );
    let mut ports = consistent();
    ports[1].1 = json!("tbd");
    ports[2].1 = json!("tbd");
    let given: Vec<Value> = fixes(ports).into_iter().map(|(_, v, _)| v).collect();
    assert_eq!(
        given,
        [
            json!({"value": {"profibus": 2}}),
            json!({"value": {"profibus": 3}})
        ]
    );
}

/// EW-BUS-001: two ports on one PROFIBUS address are one `duplicate` finding with both ports as targets.
#[test]
fn ew_bus_001_reports_a_duplicate_address_once() {
    let mut ports = consistent();
    ports[2].1 = json!({"value": {"profibus": 1}});
    let f = findings_of(&line(ports).build(), "EW-BUS-001");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].discriminator, "duplicate");
    assert_eq!(f[0].targets.len(), 2);
    assert_eq!(
        f[0].message(),
        format!(
            "{NAME_A}, {NAME_C}: station address 1 is used more than once in logical net DP. Give each port its own \
             address."
        )
    );
}

/// EW-BUS-004: a port without a termination switch takes the switch of the plug at its end of the bus line (doc 10
/// §2.7); the plug at the other end of that line, on the port inside the segment, is not the end's.
#[test]
fn ew_bus_004_reads_the_plug_at_a_bus_line_s_end() {
    for (state, want) in [
        ("on", Vec::new()),
        ("off", vec![row(Severity::Error, "end", NAME_C)]),
    ] {
        // B and C without a switch of their own.
        let mut ports = consistent();
        ports[1].2 = None;
        ports[2].2 = None;
        let mut fx = line(ports);
        let plug = json!({"part": {"copy": us(0x5001)}, "termination": state});
        fx.rec_mut(&us(0x3002))["kind"] = json!({"bus": {"plug_b": plug}});
        let f = findings_of(&fx.build(), "EW-BUS-004");
        assert_eq!(rows(&f), want, "{state}: {f:#?}");
    }
}

/// EW-BUS-004 reads the bus as built (doc 10 §3.8): behind a line that is not laid there is no bus, so the station
/// before it is the end, and a station that such lines cut off from every other is not judged.
#[test]
fn ew_bus_004_reads_the_bus_as_built() {
    const CABLE_1: u128 = 0x6000;
    const CABLE_2: u128 = 0x6010;
    const CABLE_3: u128 = 0x6020;
    const D: u128 = 0x2004;
    // Which lines have a cable, what is not fitted, B's switch and the findings; A and C are switched on.
    let off = || vec![row(Severity::Error, "end", NAME_B)];
    for (case, cables, out, b, want) in [
        ("the last cable", true, CABLE_2, "off", off()),
        ("the last cable", true, CABLE_2, "on", Vec::new()),
        ("the last station, no cable", false, C + 0x20_000, "off", off()),
        (
            "the last station, no cable",
            false,
            C + 0x20_000,
            "on",
            Vec::new(),
        ),
    ] {
        let mut ports = consistent();
        ports[1].2 = Some(b);
        let mut fx = line(ports);
        if cables {
            for (line, cable, counter) in [(0x3001, CABLE_1, 1), (0x3002, CABLE_2, 2)] {
                fx.cable(cable, counter);
                fx.rec_mut(&us(line))["kind"] = json!({"bus": {"cable": us(cable)}});
            }
        }
        fx.rec_mut(&us(out))["state"] = json!("not_fitted");
        let f = findings_of(&fx.build(), "EW-BUS-004");
        assert_eq!(rows(&f), want, "{case} not fitted, B {b}: {f:#?}");
    }
    // Plug termination on the built end: the unlaid cable's plug on B is ignored even when switched on.
    for (plug_b, want) in [("off", off()), ("on", Vec::new())] {
        let mut ports = consistent();
        ports[1].2 = None;
        ports[2].2 = None;
        let mut fx = line(ports);
        for (conn, cable, counter, a_t, b_t) in [
            (0x3001, CABLE_1, 1, "on", plug_b),
            (0x3002, CABLE_2, 2, "on", "on"),
        ] {
            fx.cable(cable, counter);
            fx.rec_mut(&us(conn))["kind"] = json!({"bus": {
                "cable": us(cable),
                "plug_a": {"part": {"copy": us(0x5001)}, "termination": a_t},
                "plug_b": {"part": {"copy": us(0x5001)}, "termination": b_t},
            }});
        }
        fx.rec_mut(&us(CABLE_2))["state"] = json!("not_fitted");
        let f = findings_of(&fx.build(), "EW-BUS-004");
        assert_eq!(rows(&f), want, "plug on built end B {plug_b}: {f:#?}");
    }
    // Four stations A—B—C—D: middle cable not fitted splits into [A, B] and [C, D]; without cables, C not fitted cuts D
    // off without judging D's own switch.
    let four = |cables: bool, b: &str| {
        let mut ports = consistent();
        ports[1].2 = Some(b);
        ports[2].2 = Some("off");
        let mut fx = line(ports);
        fx.func(D, P1);
        fx.rec_mut(&us(D))["bus_port"] = port("slave", json!({"value": {"profibus": 4}}), Some("on"));
        fx.conn(
            0x3003,
            P1,
            Ep::Cp(C, 1),
            Ep::Cp(D, 0),
            &json!({"kind": {"bus": {}}}),
        );
        if cables {
            for (conn, cable, counter) in [(0x3001, CABLE_1, 1), (0x3002, CABLE_2, 2), (0x3003, CABLE_3, 3)] {
                fx.cable(cable, counter);
                fx.rec_mut(&us(conn))["kind"] = json!({"bus": {"cable": us(cable)}});
            }
        }
        fx
    };
    let mut split = four(true, "off");
    split.rec_mut(&us(CABLE_2))["state"] = json!("not_fitted");
    let f = findings_of(&split.build(), "EW-BUS-004");
    assert_eq!(
        rows(&f),
        [
            row(Severity::Error, "end", NAME_B),
            row(Severity::Error, "end", NAME_C),
        ],
        "middle cable not fitted: {f:#?}"
    );
    for (b, want) in [("off", off()), ("on", Vec::new())] {
        let mut cut = four(false, b);
        cut.rec_mut(&us(C + 0x20_000))["state"] = json!("not_fitted");
        let f = findings_of(&cut.build(), "EW-BUS-004");
        assert_eq!(rows(&f), want, "four stations, C not fitted, B {b}: {f:#?}");
    }
}

/// EW-BUS-004: a ring has no end, so only a switch that is on inside it is reported.
#[test]
fn ew_bus_004_reports_only_a_switch_on_in_a_ring() {
    let mut ports = consistent();
    ports[2].2 = Some("off");
    let mut fx = line(ports);
    fx.conn(
        0x3003,
        P1,
        Ep::Cp(C, 1),
        Ep::Cp(A, 0),
        &json!({"kind": {"bus": {}}}),
    );
    let f = findings_of(&fx.build(), "EW-BUS-004");
    assert_eq!(rows(&f), [row(Severity::Error, "middle", NAME_A)], "{f:#?}");
}
