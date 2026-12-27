// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-FL rules of air consumption and force (doc 11 §5.7, §6): EW-FL-018 (a load above the warning share),
//! EW-FL-019 (a unit too small for its air) and EW-FL-020 (a valve flow below a speed's need), on parts a person made,
//! each made to report and kept silent by the value that answers it.

use crate::common;

use common::{Ep, Fx, P1};
use common::{dutch, findings_of, us};
use serde_json::{Value, json};

const SRC_DEF: u128 = 0x540;
const SRC_SYM: u128 = 0x541;
const UNIT_DEF: u128 = 0x542;
const UNIT_SYM: u128 = 0x543;
const VALVE_DEF: u128 = 0x544;
const VALVE_SYM: u128 = 0x545;
const CYL_DEF: u128 = 0x546;
const CYL_SYM: u128 = 0x547;
const AIR_PART: u128 = 0x650;
const UNIT_PART: u128 = 0x651;
const VALVE_PART: u128 = 0x652;
const CYL_32: u128 = 0x653;
const CYL_63: u128 = 0x654;
const MODULE_PART: u128 = 0x655;
const AIR: u128 = 0x660;

const AS1: u128 = 0x7101;
const A1: u128 = 0x7102;
const Q1: u128 = 0x7103;
const Q2: u128 = 0x7104;
const M1: u128 = 0x7105;
const M2: u128 = 0x7106;
const K1: u128 = 0x7107;

fn port(role: &str) -> Value {
    json!({"discipline": "pneumatic", "port_role": role})
}

fn mm(n: i64) -> i64 {
    n * 1_000_000
}

/// An own air supply -1AS1 (1 500 l/min) with the medium at 6 bar, an own service unit -1A1 of 300 l/min behind it,
/// and two own cylinders on own valves of 400 l/min: -1M1 32/12 × 100 mm moving 400 N, and -1M2 63/20 × 200 mm at
/// 40 cycles a minute and 500 mm/s, its tubes without a length.
fn plant() -> Fx {
    let mut fx = Fx::base();
    let flow = |from: u16, to: u16| json!({"flow": {"from": from, "to": to}});
    fx.fndef_with(
        SRC_DEF,
        SRC_SYM,
        &[(0, "1", port("generic"))],
        &json!([]),
        &json!({"category": ["Fluid", "Source", "Test"]}),
    );
    fx.fndef_with(
        UNIT_DEF,
        UNIT_SYM,
        &[(0, "1", port("supply1")), (1, "2", port("working2"))],
        &json!([]),
        &json!({"category": ["Fluid", "AirPreparation", "Test"],
            "valve_model": {"sections": [{"positions": [{"label": "0", "paths": [flow(0, 1)]}]}]}}),
    );
    fx.fndef_with(
        VALVE_DEF,
        VALVE_SYM,
        &[
            (0, "1", port("supply1")),
            (1, "2", port("working2")),
            (2, "3", port("exhaust3")),
            (3, "4", port("working4")),
            (4, "5", port("exhaust5")),
        ],
        &json!([]),
        &json!({"contact_kind": "valve", "valve_model": {"sections": [{"positions": [
            {"label": "a", "paths": [flow(0, 3), flow(1, 2)]},
            {"label": "b", "paths": [flow(0, 1), flow(3, 4)]}], "rest": 1}]}}),
    );
    fx.fndef_with(
        CYL_DEF,
        CYL_SYM,
        &[(0, "A", port("consumer")), (1, "B", port("consumer"))],
        &json!([]),
        &json!({"category": ["CylinderFluid", "Fluid", "Test"]}),
    );
    let fluid = |data: Value| json!({"sections": {"fluid": data}});
    fx.part(
        AIR_PART,
        "OWN-AIR",
        &fluid(json!({"ports": [{"designation": "1", "qn": "1500"}]})),
    );
    fx.part(
        UNIT_PART,
        "OWN-FRL",
        &fluid(json!({"ports": [{"designation": "2", "qn": "300"}]})),
    );
    fx.part(
        VALVE_PART,
        "OWN-VLV",
        &fluid(json!({"ports": [{"designation": "2", "qn": "400"}, {"designation": "4", "qn": "400"}]})),
    );
    fx.part(
        MODULE_PART,
        "OWN-ISLAND",
        &fluid(json!({"ports": [
            {"designation": "2", "position": 1, "qn": "700"},
            {"designation": "4", "position": 1, "qn": "700"}
        ]})),
    );
    let cylinder = |d: i64, r: i64, s: i64| {
        fluid(json!({"cylinder": {"piston": mm(d), "rod": mm(r), "stroke": mm(s), "acting": "double"}}))
    };
    fx.part(CYL_32, "OWN-PUSH", &cylinder(32, 12, 100));
    fx.part(CYL_63, "OWN-LIFT", &cylinder(63, 20, 200));
    fx.push(json!({"$k": "medium", "id": us(AIR), "name": {"en": "air", "nl": "lucht"}, "p_nom": "6"}));
    for (n, letter, counter, def, part) in [
        (AS1, "AS", 1, (SRC_DEF, SRC_SYM), AIR_PART),
        (A1, "A", 1, (UNIT_DEF, UNIT_SYM), UNIT_PART),
        (Q1, "Q", 1, (VALVE_DEF, VALVE_SYM), VALVE_PART),
        (Q2, "Q", 2, (VALVE_DEF, VALVE_SYM), VALVE_PART),
        (M1, "M", 1, (CYL_DEF, CYL_SYM), CYL_32),
        (M2, "M", 2, (CYL_DEF, CYL_SYM), CYL_63),
    ] {
        fx.device(n, letter, Some(counter));
        fx.push(json!({"$k": "function", "id": us(n + 0x100), "device": us(n), "def": us(def.0)}));
        fx.push(json!({
            "$k": "representation", "id": us(n + 0x200), "functions": [us(n + 0x100)], "page": us(P1),
            "symbol": us(def.1), "pos": [i64::from(counter) * 40_000_000, i64::from(counter) * 40_000_000],
        }));
        fx.with_parts(n, &[part]);
    }
    fx.rec_mut(&us(M1))["duty"] = json!({"load": "400"});
    fx.rec_mut(&us(M2))["duty"] = json!({"cycles": "40", "speed": "500"});
    fx.push(
        json!({"$k": "medium_def", "id": us(0x4100), "at": {"cp": [us(AS1 + 0x100), 0]}, "medium": us(AIR)}),
    );
    let mut line = |n: u128, a: (u128, u16), b: (u128, u16)| {
        fx.conn(
            n,
            P1,
            Ep::Cp(a.0 + 0x100, a.1),
            Ep::Cp(b.0 + 0x100, b.1),
            &json!({"kind": {"fluid": {}}}),
        );
    };
    line(0x4001, (AS1, 0), (A1, 0));
    for (n, q, m) in [(0x4010, Q1, M1), (0x4020, Q2, M2)] {
        line(n, (A1, 1), (q, 0));
        line(n + 1, (q, 3), (m, 0));
        line(n + 2, (q, 1), (m, 1));
    }
    fx
}

fn messages(fx: &Fx, rule: &str) -> Vec<String> {
    let mut out: Vec<String> = findings_of(&fx.build(), rule)
        .into_iter()
        .map(|f| f.message())
        .collect();
    out.sort();
    out
}

/// EW-FL-018 (doc 11 §5.7 rule 5): 400 N is 83 % of a 32 mm piston's 483 N at 6 bar (0.6 N/mm² × π/4 × 32² =
/// 482.5 N), above the 70 % of a project that sets none; a project warning above 90 % says nothing.
#[test]
fn ew_fl_018_warns_a_load_above_the_projects_share() {
    let fx = plant();
    assert_eq!(
        messages(&fx, "EW-FL-018"),
        [
            "-1M1 moves 400 N. This is 83 % of its 483 N when advancing at 6 bar, above the project limit of 70 %. Choose a larger piston or a higher pressure."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-018"),
        [
            "-1M1 beweegt 400 N. Dat is 83 % van de 483 N bij uitschuiven op 6 bar, boven de projectgrens van 70 %. Kies een grotere zuiger of een hogere druk."
        ]
    );
    let mut fx = plant();
    fx.settings = json!({"fluid": {"load_warning": "90"}});
    assert_eq!(messages(&fx, "EW-FL-018"), Vec::<String>::new());
}

/// EW-FL-019 (doc 11 §5.7 rule 10): -1M2 takes (π/4 × 63² + π/4 × (63² − 20²)) × 200 mm × 7.013/1.013 = 8.197 Nl a
/// cycle, its tubes without a length marking it "≈"; × 40/min × 1.10 = 360.7 Nl/min, above the own unit's 300 l/min
/// and not the air supply's 1 500.
#[test]
fn ew_fl_019_names_the_unit_that_passes_more_than_its_flow() {
    let fx = plant();
    assert_eq!(
        messages(&fx, "EW-FL-019"),
        [
            "-1A1 passes ≈ 360.7 Nl/min including 10 % leakage, above its nominal flow of 300 l/min. Choose a unit with a larger nominal flow, or lower the cycles."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-019"),
        [
            "-1A1 laat ≈ 360.7 Nl/min door inclusief 10 % lektoeslag, meer dan het nominale debiet van 300 l/min. Kies een eenheid met een groter nominaal debiet, of verlaag de cycli."
        ]
    );
}

/// EW-FL-020 (doc 11 §5.7 rule 12): -1M2 at 500 mm/s needs π/4 × 63² × 500 mm/s × 60 × 7.013/1.013 = 647 Nl/min, its
/// own valve gives 400 l/min; on a module whose entry for the valve's position gives 700 l/min it says nothing.
#[test]
fn ew_fl_020_tells_a_valve_flow_below_the_speeds_need() {
    let fx = plant();
    assert_eq!(
        messages(&fx, "EW-FL-020"),
        [
            "-1M2 needs 647 Nl/min to move at 500 mm/s at 6 bar, but valve -1Q2 has a nominal flow of 400 l/min. Choose a valve with a larger flow, or a lower speed."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-020"),
        [
            "-1M2 heeft 647 Nl/min nodig om met 500 mm/s te bewegen bij 6 bar, maar ventiel -1Q2 heeft een nominaal debiet van 400 l/min. Kies een ventiel met een groter debiet, of een lagere snelheid."
        ]
    );
    let mut fx = plant();
    fx.device(K1, "K", Some(1));
    fx.with_parts(K1, &[MODULE_PART]);
    fx.rec_mut(&us(Q2))["parent"] = json!(us(K1));
    fx.rec_mut(&us(Q2))["position"] = json!(1);
    assert_eq!(messages(&fx, "EW-FL-020"), Vec::<String>::new());
}
