// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Air consumption and force (doc 11 §5.7) on small circuits of parts a person made: the forces, the air per cycle and
//! per minute of a cylinder and its tubes, a supply's total and the share each unit passes, the flow a speed needs
//! against the valve's, a valve terminal module's entry for its position, a single-acting cylinder, an actuator not
//! sized or without a medium, the pressure behind a regulator, and doc 11's story of station 2 whole.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{AirRows, NotCounted, Q, litres, newtons};
use ew_units::Dec3;
use serde_json::{Value, json};

const SRC: u128 = 0x800;
const UNIT: u128 = 0x801;
const VALVE: u128 = 0x802;
const CYL: u128 = 0x803;
const CYL_A: u128 = 0x804;
const REG: u128 = 0x805;
const AIR_PART: u128 = 0x810;
const UNIT_PART: u128 = 0x811;
const VALVE_PART: u128 = 0x812;
const CYL_63: u128 = 0x813;
const CYL_32: u128 = 0x814;
const CYL_SINGLE: u128 = 0x815;
const GRIPPER: u128 = 0x816;
const MODULE_PART: u128 = 0x817;
const REG_4: u128 = 0x818;
const REG_8: u128 = 0x819;
const PUSH_IN_MODULE: u128 = 0x81a;
const CYL_PLAIN: u128 = 0x81b;
const AIR: u128 = 0x820;
const PAGE: u128 = 0x10;

const AS1: u128 = 0x900;
const A1: u128 = 0x901;
const Q1: u128 = 0x902;
const Q2: u128 = 0x903;
const Q3: u128 = 0x904;
const M1: u128 = 0x905;
const M2: u128 = 0x906;
const M3: u128 = 0x907;
const M4: u128 = 0x908;
const M5: u128 = 0x909;
const K1: u128 = 0x90a;
const R1: u128 = 0x90b;

fn port(idx: u16, designation: &str, role: &str) -> Value {
    json!({"idx": idx, "designation": designation, "discipline": "pneumatic", "port_role": role})
}

fn flow(from: u16, to: u16) -> Value {
    json!({"flow": {"from": from, "to": to}})
}

fn part(fx: &mut Fx, n: u128, number: &str, fluid: Value) {
    fx.lib_item(
        "part",
        n,
        json!({
            "meta": {}, "kind": "device", "part_number": number, "sections": {"fluid": fluid},
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        }),
    );
}

fn mm(n: i64) -> i64 {
    n * 1_000_000
}

/// The definitions, the parts a person made, the medium (6 bar, tubes 8/6 mm) and page 0x10.
fn base() -> Fx {
    let mut fx = Fx::new();
    let def = |fx: &mut Fx, n: u128, category: [&str; 3], kind: &str, cps: Value, extra: Value| {
        let mut item = json!({"meta": {}, "category": category, "contact_kind": kind, "cps": cps});
        for (k, v) in extra.as_object().expect("an object") {
            item[k] = v.clone();
        }
        fx.lib_item("fndef", n, item);
    };
    def(
        &mut fx,
        SRC,
        ["Fluid", "Source", "Test"],
        "pole",
        json!([port(0, "1", "generic")]),
        json!({}),
    );
    def(
        &mut fx,
        UNIT,
        ["Fluid", "AirPreparation", "Test"],
        "pole",
        json!([port(0, "1", "supply1"), port(1, "2", "working2")]),
        json!({"valve_model": {"sections": [{"positions": [{"label": "0", "paths": [flow(0, 1)]}]}]}}),
    );
    def(
        &mut fx,
        VALVE,
        ["Fluid", "Valve", "Test"],
        "valve",
        json!([
            port(0, "1", "supply1"),
            port(1, "2", "working2"),
            port(2, "3", "exhaust3"),
            port(3, "4", "working4"),
            port(4, "5", "exhaust5")
        ]),
        json!({"valve_model": {"sections": [{"positions": [
            {"label": "a", "paths": [flow(0, 3), flow(1, 2)]},
            {"label": "b", "paths": [flow(0, 1), flow(3, 4)]}], "rest": 1}]}}),
    );
    def(
        &mut fx,
        CYL,
        ["CylinderFluid", "Fluid", "Test"],
        "pole",
        json!([port(0, "A", "consumer"), port(1, "B", "consumer")]),
        json!({}),
    );
    def(
        &mut fx,
        CYL_A,
        ["CylinderFluid", "Fluid", "Test"],
        "pole",
        json!([port(0, "A", "consumer")]),
        json!({}),
    );
    def(
        &mut fx,
        REG,
        ["Fluid", "AirPreparation", "Test"],
        "pole",
        json!([
            port(0, "1", "supply1"),
            port(1, "2", "working2"),
            port(2, "3", "exhaust3")
        ]),
        json!({"valve_model": {"sections": [{"positions": [{"label": "0", "paths": [flow(0, 1), flow(1, 2)]}]}]}}),
    );
    part(
        &mut fx,
        AIR_PART,
        "OWN-AIR",
        json!({"ports": [{"designation": "1", "qn": "1500"}]}),
    );
    part(
        &mut fx,
        UNIT_PART,
        "OWN-FRL",
        json!({"ports": [{"designation": "2", "qn": "300"}]}),
    );
    part(
        &mut fx,
        VALVE_PART,
        "OWN-VLV",
        json!({"ports": [{"designation": "2", "qn": "400"}, {"designation": "4", "qn": "400"}]}),
    );
    let cylinder = |d: i64, r: i64, s: i64| json!({"cylinder": {"piston": mm(d), "rod": mm(r), "stroke": mm(s), "acting": "double"}});
    part(&mut fx, CYL_63, "OWN-LIFT", cylinder(63, 20, 200));
    part(&mut fx, CYL_32, "OWN-PUSH", cylinder(32, 12, 100));
    part(
        &mut fx,
        CYL_SINGLE,
        "OWN-CLAMP",
        json!({"cylinder": {"piston": mm(32), "stroke": mm(100)}}),
    );
    part(
        &mut fx,
        GRIPPER,
        "OWN-GRIP",
        json!({"cylinder": {"acting": "double"}}),
    );
    part(
        &mut fx,
        MODULE_PART,
        "OWN-ISLAND",
        json!({"ports": [
            {"designation": "2", "position": 1, "qn": "700"},
            {"designation": "4", "position": 1, "qn": "700"}
        ]}),
    );
    // A terminal whose base is push-in and names no flow, as the starter terminals' entries are.
    part(
        &mut fx,
        PUSH_IN_MODULE,
        "OWN-ISLAND-PUSH-IN",
        json!({"ports": [
            {"designation": "2", "position": 1, "push_in_od": 6_000_000},
            {"designation": "4", "position": 1, "push_in_od": 6_000_000}
        ]}),
    );
    for (n, p) in [(REG_4, "4"), (REG_8, "8")] {
        part(
            &mut fx,
            n,
            &format!("OWN-REG-{p}"),
            json!({"transform": {"regulator": {"outlet": "2", "p_set": p}}}),
        );
    }
    fx.push(json!({
        "$k": "medium", "id": uid(AIR), "name": {"en": "Compressed air"}, "p_nom": "6",
        "default_tube": {"od": mm(8), "id": mm(6)}, "colour": ["BU"],
    }));
    fx.page(PAGE, 1, None, "fluid", &[], "fluid");
    fx
}

/// A device `n` (`-<letter><counter>`) with one function `n + 0x100` of definition `def` and, where given, its part.
fn dev(fx: &mut Fx, n: u128, letter: &str, counter: u32, def: u128, part: Option<u128>) {
    fx.device(n, letter, Some(counter))
        .function(n + 0x100, Some(n), def, true);
    if let Some(p) = part {
        fx.record(n)["parts"] = json!([{"part": {"copy": uid(p)}, "qty": "1"}]);
    }
}

/// Port `idx` of the function of device `n`.
fn at(n: u128, idx: u16) -> Value {
    json!({"cp": [uid(n + 0x100), idx]})
}

/// A line from `a` to `b`, typed `length` (mm) where given.
fn line(fx: &mut Fx, n: u128, a: Value, b: Value, length: Option<i64>) {
    let fluid = match length {
        Some(l) => json!({"length": {"manual": mm(l)}}),
        None => json!({}),
    };
    fx.push(json!({"$k": "connection", "id": uid(n), "page": uid(PAGE), "a": a, "b": b, "kind": {"fluid": fluid}}));
}

/// The air supply -AS1 (qn 1 500 l/min) with the medium, the service unit -A1 (qn 300 l/min) behind it.
fn supply(fx: &mut Fx) {
    dev(fx, AS1, "AS", 1, SRC, Some(AIR_PART));
    dev(fx, A1, "A", 1, UNIT, Some(UNIT_PART));
    fx.push(json!({"$k": "medium_def", "id": uid(0xc00), "at": at(AS1, 0), "medium": uid(AIR)}));
    line(fx, 0xb00, at(AS1, 0), at(A1, 0), None);
}

/// The valve `q` fed from -A1, its working ports 4 and 2 to the ports A and B of `m`, each tube `length` mm long.
fn drive(fx: &mut Fx, q: u128, m: u128, n: u128, length: Option<i64>) {
    line(fx, n, at(A1, 1), at(q, 0), None);
    line(fx, n + 1, at(q, 3), at(m, 0), length);
    line(fx, n + 2, at(q, 1), at(m, 1), length);
}

fn dec(s: &str) -> Dec3 {
    Dec3::parse_lenient(s).expect("a number")
}

/// Doc 11 §5.7 rules 4, 6 to 10 and 12, on an own cylinder 63/20 × 200 mm at 6 bar with 8/6 mm tubes of 3 m a side,
/// 20 cycles a minute at 500 mm/s, and a second one whose tubes have no length, behind an own service unit of
/// 300 l/min after an own air supply of 1 500 l/min.
#[test]
fn an_own_cylinder_takes_the_data_sheets_force_and_air_and_its_unit_passes_the_supply() {
    let mut fx = base();
    supply(&mut fx);
    dev(&mut fx, Q1, "Q", 1, VALVE, Some(VALVE_PART));
    dev(&mut fx, M1, "M", 1, CYL, Some(CYL_63));
    fx.record(M1)["duty"] = json!({"cycles": "20", "speed": "500"});
    drive(&mut fx, Q1, M1, 0xb10, Some(3000));
    dev(&mut fx, Q2, "Q", 2, VALVE, Some(VALVE_PART));
    dev(&mut fx, M2, "M", 2, CYL, Some(CYL_63));
    fx.record(M2)["duty"] = json!({"cycles": "20"});
    drive(&mut fx, Q2, M2, 0xb20, None);
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    let a = &rows.actuators[&id(M1)];
    // F⁺ = 0.6 N/mm² × π/4 × 63² = 1 870.3 N; F⁻ = 0.6 × π/4 × (63² − 20²) = 1 681.9 N.
    assert_eq!(a.force_adv.map(newtons), Some(dec("1870")));
    assert_eq!(a.force_retr.map(newtons), Some(dec("1682")));
    // (π/4 × 63² + π/4 × (63² − 20²)) × 200 mm × 7.013/1.013 = 8.1973 Nl; a tube π/4 × 6² × 3 000 mm × 6/1.013 =
    // 0.5024 Nl, two of them 1.0048 Nl; together 9.2021 Nl; × 20/min = 184.04 Nl/min.
    assert_eq!(a.cylinder.map(|n| litres(n, 3)), Some(dec("8.197")));
    assert_eq!(a.tubes.map(|n| litres(n, 3)), Some(dec("1.005")));
    assert_eq!(a.per_cycle.map(|n| litres(n, 3)), Some(dec("9.202")));
    assert_eq!(a.per_minute.map(|n| litres(n, 1)), Some(dec("184.0")));
    assert!(!a.approx, "typed lengths are exact");
    assert_eq!(a.not_counted, None);
    // π/4 × 63² × 500 mm/s × 60 × 7.013/1.013 = 647.4 Nl/min against the valve's 400 l/min.
    assert_eq!(a.flow_needed.map(|n| litres(n, 0)), Some(dec("647")));
    let short: Vec<_> = a.short_valves().map(|v| (v.valve, v.qn)).collect();
    assert_eq!(short, [(id(Q1), Some(dec("400")))]);
    let b = &rows.actuators[&id(M2)];
    // Its tubes have no length: the cylinder alone, 8.1973 Nl × 20 = 163.95 Nl/min, marked "≈".
    assert_eq!(b.per_minute.map(|n| litres(n, 1)), Some(dec("163.9")));
    assert!(b.approx);
    let s = rows.supply(id(AIR)).expect("the supply");
    // (184.04 + 163.95) × 1.10 = 382.79 Nl/min.
    assert_eq!(litres(s.total, 1), dec("382.8"));
    assert!(s.approx);
    assert_eq!(s.counted, 2);
    let (_, unit) = rows.unit(id(A1)).expect("the service unit");
    // 382.79 / 300 = 127.6 %: above its nominal flow.
    assert_eq!((unit.share(), unit.over()), (Some(dec("128")), true));
    let (_, source) = rows.unit(id(AS1)).expect("the air supply");
    // 382.79 / 1 500 = 25.5 %.
    assert_eq!((source.share(), source.over()), (Some(dec("26")), false));
}

/// Doc 11 §5.7 rule 12: a valve of a valve terminal reads its module part's entry for its position before its own part.
#[test]
fn a_modules_entry_for_the_valves_position_gives_the_valve_flow() {
    let mut fx = base();
    supply(&mut fx);
    fx.device(K1, "K", Some(1));
    fx.record(K1)["parts"] = json!([{"part": {"copy": uid(MODULE_PART)}, "qty": "1"}]);
    dev(&mut fx, Q1, "Q", 1, VALVE, Some(VALVE_PART));
    fx.record(Q1)["parent"] = json!(uid(K1));
    fx.record(Q1)["position"] = json!(1);
    dev(&mut fx, M1, "M", 1, CYL, Some(CYL_63));
    fx.record(M1)["duty"] = json!({"speed": "500"});
    drive(&mut fx, Q1, M1, 0xb10, Some(3000));
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    let a = &rows.actuators[&id(M1)];
    assert_eq!(
        a.valves.iter().map(|v| v.qn).collect::<Vec<_>>(),
        [Some(dec("700"))]
    );
    assert_eq!(
        a.short_valves().count(),
        0,
        "700 l/min covers the 647 its speed needs"
    );
    assert_eq!(a.not_counted, Some(NotCounted::NoCycles));
}

/// Doc 11 §2.6 and §5.7 rule 12: a terminal whose entry for the position gives the push-in size and no flow still
/// passes the flow of the valve on it, its own part's 400 l/min, below the 647 the speed needs; the port keeps the
/// base's push-in size, and no thread of the valve's is read through it.
#[test]
fn a_push_in_terminal_passes_the_flow_of_its_valves_own_part() {
    let mut fx = base();
    supply(&mut fx);
    fx.device(K1, "K", Some(1));
    fx.record(K1)["parts"] = json!([{"part": {"copy": uid(PUSH_IN_MODULE)}, "qty": "1"}]);
    dev(&mut fx, Q1, "Q", 1, VALVE, Some(VALVE_PART));
    fx.record(Q1)["parent"] = json!(uid(K1));
    fx.record(Q1)["position"] = json!(1);
    dev(&mut fx, M1, "M", 1, CYL, Some(CYL_63));
    fx.record(M1)["duty"] = json!({"speed": "500"});
    drive(&mut fx, Q1, M1, 0xb10, Some(3000));
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    let a = &rows.actuators[&id(M1)];
    assert_eq!(
        a.valves.iter().map(|v| v.qn).collect::<Vec<_>>(),
        [Some(dec("400"))]
    );
    assert_eq!(a.short_valves().count(), 1, "400 l/min is below the 647 it needs");
    let port = ew_derive::port_data(&q, id(Q1 + 0x100), "2").expect("the base's port 2");
    assert_eq!(
        (port.push_in_od.map(|o| o.0), port.thread, port.qn),
        (Some(6_000_000), None, Some(dec("400")))
    );
}

/// Doc 11 §5.7 rule 2: an actuator of a definition whose ports are named 1 and 2 and have no role reads its force and
/// its air as one with the ports A and B does.
#[test]
fn an_actuator_s_ports_are_known_by_what_they_are() {
    let mut fx = base();
    supply(&mut fx);
    let plain = |i: u16, name: &str| json!({"idx": i, "designation": name, "discipline": "pneumatic"});
    fx.lib_item(
        "fndef",
        CYL_PLAIN,
        json!({"meta": {}, "category": ["CylinderFluid", "Own", "Test"], "contact_kind": "pole",
            "cps": [plain(0, "1"), plain(1, "2")]}),
    );
    for (q, m, def, lines) in [(Q1, M1, CYL, 0xb10), (Q2, M2, CYL_PLAIN, 0xb20)] {
        dev(&mut fx, q, "Q", (q - A1) as u32, VALVE, Some(VALVE_PART));
        dev(&mut fx, m, "M", (m - Q3) as u32, def, Some(CYL_63));
        fx.record(m)["duty"] = json!({"cycles": "20", "speed": "500"});
        drive(&mut fx, q, m, lines, Some(3000));
    }
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    let figures = |d: u128| {
        let a = &rows.actuators[&id(d)];
        (a.a, a.b, a.force_adv, a.force_retr, a.per_minute, a.flow_needed)
    };
    assert!(figures(M1).2.is_some() && figures(M1).4.is_some());
    assert_eq!(figures(M2), figures(M1));
    assert_eq!(rows.supply(id(AIR)).expect("the supply").counted, 2);
}

/// Doc 11 §5.7 rules 3, 4, 6 and 11: a cylinder part without a mode of operation on a piece with port A alone is
/// single-acting, with no retracting force and air for its advancing half; a gripper part giving no sizes is listed
/// and not counted, naming what it lacks; an actuator no medium reaches stands under No medium.
#[test]
fn single_acting_not_sized_and_no_medium_actuators() {
    let mut fx = base();
    supply(&mut fx);
    dev(&mut fx, Q3, "Q", 3, VALVE, Some(VALVE_PART));
    dev(&mut fx, M3, "M", 3, CYL_A, Some(CYL_SINGLE));
    line(&mut fx, 0xb30, at(A1, 1), at(Q3, 0), None);
    line(&mut fx, 0xb31, at(Q3, 3), at(M3, 0), None);
    dev(&mut fx, Q1, "Q", 1, VALVE, Some(VALVE_PART));
    dev(&mut fx, M4, "M", 4, CYL, Some(GRIPPER));
    fx.record(M4)["duty"] = json!({"cycles": "30"});
    drive(&mut fx, Q1, M4, 0xb40, Some(1000));
    dev(&mut fx, M5, "M", 5, CYL, Some(CYL_32));
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    let single = &rows.actuators[&id(M3)];
    assert!(!single.double);
    assert_eq!(single.force_retr, None);
    // π/4 × 32² × 100 mm × 7.013/1.013 = 0.5568 Nl, the advancing half alone.
    assert_eq!(single.cylinder.map(|n| litres(n, 3)), Some(dec("0.557")));
    assert_eq!(single.not_counted, Some(NotCounted::NoCycles));
    let gripper = &rows.actuators[&id(M4)];
    assert_eq!(
        gripper.not_counted,
        Some(NotCounted::NotSized(vec![
            ew_derive::air::PISTON,
            ew_derive::air::STROKE,
            ew_derive::air::ROD
        ]))
    );
    assert_eq!((gripper.force_adv, gripper.per_minute), (None, None));
    let s = rows.supply(id(AIR)).expect("the supply");
    assert!(s.actuators.contains(&id(M4)) && s.counted == 0, "{s:?}");
    assert_eq!(rows.actuators[&id(M5)].not_counted, Some(NotCounted::NoMedium));
    assert_eq!(rows.no_medium, [id(M5)]);
}

/// Doc 11 §5.7 rules 2, 9 and 11: a pneumatic medium of -0.9 bar (the usual Vacuum) gives no working pressure, so it is
/// no supply, with no row, leakage or unit, and the cylinder it reaches stands under No medium saying that its medium
/// gives no pressure, not that none reaches it.
#[test]
fn a_medium_without_pressure_is_no_supply_and_its_cylinder_says_so() {
    let mut fx = base();
    supply(&mut fx);
    fx.record(AIR)["p_nom"] = json!("-0.9");
    dev(&mut fx, Q1, "Q", 1, VALVE, Some(VALVE_PART));
    dev(&mut fx, M1, "M", 1, CYL, Some(CYL_32));
    fx.record(M1)["duty"] = json!({"cycles": "12"});
    drive(&mut fx, Q1, M1, 0xb10, Some(1000));
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    assert!(rows.supplies.is_empty(), "{:?}", rows.supplies);
    assert_eq!(rows.actuators[&id(M1)].not_counted, Some(NotCounted::NoPressure));
    assert_eq!(rows.no_medium, [id(M1)]);
}

/// Doc 11 §5.3 and §5.7 rule 2: behind a regulator set to 4 bar after a 6 bar supply the force is at 4 bar; one set to
/// 8 bar passes the supply's 6.
#[test]
fn the_force_behind_a_regulator_is_at_the_lower_of_its_set_and_inlet_pressure() {
    let force = |reg: u128| {
        let mut fx = base();
        dev(&mut fx, AS1, "AS", 1, SRC, Some(AIR_PART));
        fx.push(json!({"$k": "medium_def", "id": uid(0xc00), "at": at(AS1, 0), "medium": uid(AIR)}));
        dev(&mut fx, R1, "R", 1, REG, Some(reg));
        dev(&mut fx, Q1, "Q", 1, VALVE, Some(VALVE_PART));
        dev(&mut fx, M1, "M", 1, CYL, Some(CYL_32));
        line(&mut fx, 0xb00, at(AS1, 0), at(R1, 0), None);
        line(&mut fx, 0xb01, at(R1, 1), at(Q1, 0), None);
        line(&mut fx, 0xb02, at(Q1, 3), at(M1, 0), None);
        line(&mut fx, 0xb03, at(Q1, 1), at(M1, 1), None);
        let m = fx.build();
        let q = Q::new(&m);
        let rows = q.get::<AirRows>(());
        rows.actuators[&id(M1)].force_adv.map(newtons)
    };
    // 0.4 N/mm² × π/4 × 32² = 321.7 N; at 6 bar 482.5 N.
    assert_eq!(force(REG_4), Some(dec("322")));
    assert_eq!(force(REG_8), Some(dec("483")));
}

/// Doc 11 §5.7's story of station 2, whole, from the document's numbers: the lift cylinder 63/20 × 200 mm at 20 cycles
/// and 500 mm/s, two pushers 50/20 × 50 mm and the stop cylinder 32/12 × 50 mm at 30 cycles, each on 8/6 mm tubes of
/// 3 m a side by the estimate of +CAB and +FLD, a rotary drive and a gripper without sizes, behind a service unit of
/// 300 l/min after an air supply of 1 500 l/min. Each row is rounded once where it is printed and the total is taken of
/// the values before (rule 15), so the printed rows add up to 401.6 and the total prints 401.5.
#[test]
fn the_story_of_station_2_computes_whole_from_the_documents_numbers() {
    const CAB: u128 = 0x60;
    const FLD: u128 = 0x61;
    const CYL_50: u128 = 0x81b;
    const CYL_STOP: u128 = 0x81c;
    const ROTARY: u128 = 0x81d;
    const Q4: u128 = 0x90c;
    const Q5: u128 = 0x90d;
    const Q6: u128 = 0x90e;
    const M6: u128 = 0x90f;
    let mut fx = base();
    fx.node(CAB, "location", "CAB", None)
        .node(FLD, "location", "FLD", None);
    fx.project_set(
        "settings",
        json!({"fluid": {"estimates": [{"a": uid(CAB), "b": uid(FLD), "length": 3_000_000_000_i64}]}}),
    );
    let cylinder = |d: i64, r: i64, s: i64| json!({"cylinder": {"piston": mm(d), "rod": mm(r), "stroke": mm(s), "acting": "double"}});
    part(&mut fx, CYL_50, "OWN-PUSHER", cylinder(50, 20, 50));
    part(&mut fx, CYL_STOP, "OWN-STOP", cylinder(32, 12, 50));
    part(&mut fx, ROTARY, "OWN-ROTARY", json!({}));
    supply(&mut fx);
    let station = [
        (Q1, M1, CYL_63, Some(json!({"cycles": "20", "speed": "500"}))),
        (Q2, M2, CYL_50, Some(json!({"cycles": "30"}))),
        (Q3, M3, CYL_50, Some(json!({"cycles": "30"}))),
        (Q4, M4, CYL_STOP, Some(json!({"cycles": "30"}))),
        (Q5, M5, ROTARY, None),
        (Q6, M6, GRIPPER, None),
    ];
    for (n, (valve, actuator, cylinder, duty)) in (1..).zip(station) {
        dev(&mut fx, valve, "Q", n, VALVE, Some(VALVE_PART));
        fx.record(valve)["structure"] = json!({"location": uid(CAB)});
        dev(&mut fx, actuator, "M", n, CYL, Some(cylinder));
        fx.record(actuator)["structure"] = json!({"location": uid(FLD)});
        if let Some(duty) = duty {
            fx.record(actuator)["duty"] = duty;
        }
        drive(&mut fx, valve, actuator, 0xb00 + 0x10 * u128::from(n), None);
    }
    let m = fx.build();
    let q = Q::new(&m);
    let rows = q.get::<AirRows>(());
    // The rows as the Air consumption list prints them, each after "≈": its tubes' lengths are the estimate's.
    let printed: Vec<(Dec3, bool)> = [M1, M2, M3, M4]
        .iter()
        .map(|m| {
            let a = &rows.actuators[&id(*m)];
            (litres(a.per_minute.expect("counted"), 1), a.approx)
        })
        .collect();
    let story = [("184.0", true), ("67.7", true), ("67.7", true), ("45.7", true)];
    assert_eq!(printed, story.map(|(v, approx)| (dec(v), approx)));
    for m in [M5, M6] {
        assert!(
            matches!(rows.actuators[&id(m)].not_counted, Some(NotCounted::NotSized(_))),
            "listed, not counted"
        );
    }
    let s = rows.supply(id(AIR)).expect("the supply");
    assert_eq!((s.counted, s.actuators.len()), (4, 6));
    assert_eq!(litres(s.leakage, 1), dec("36.5"), "Leakage 10 %");
    assert_eq!(
        (litres(s.total, 1), s.approx),
        (dec("401.5"), true),
        "≈ 401.5 Nl/min"
    );
    let rows_printed = printed
        .iter()
        .map(|r| r.0)
        .chain([litres(s.leakage, 1)])
        .try_fold(Dec3::ZERO, Dec3::checked_add);
    assert_eq!(
        rows_printed,
        Some(dec("401.6")),
        "the printed rows differ from the total in the last digit"
    );
    // 401.54 / 1 500 = 26.8 % and 401.54 / 300 = 133.8 %, above its nominal flow (EW-FL-019).
    let (_, source) = rows.unit(id(AS1)).expect("the air supply");
    assert_eq!((source.share(), source.over()), (Some(dec("27")), false));
    let (_, unit) = rows.unit(id(A1)).expect("the service unit");
    assert_eq!((unit.share(), unit.over()), (Some(dec("134")), true));
    // EW-FL-020: the lift needs 647 Nl/min at 500 mm/s, its valve gives 400 l/min.
    let lift = &rows.actuators[&id(M1)];
    assert_eq!(lift.flow_needed.map(|n| litres(n, 0)), Some(dec("647")));
    let short: Vec<_> = lift.short_valves().map(|v| (v.valve, v.qn)).collect();
    assert_eq!(short, [(id(Q1), Some(dec("400")))]);
}
