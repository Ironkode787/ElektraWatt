// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-FL 1.0 rules that compare what a circuit joins (doc 11 §6): EW-FL-005, -006, -009 and -012, and the three that
//! find what a circuit lacks, EW-FL-007 (a tube's specification), EW-FL-010 (a supply) and EW-FL-016 (a tube's
//! length), each made to report on a small circuit and kept silent on the correct one beside it.

use crate::common;

use common::{Ep, Fx, P1};
use common::{dutch, findings_of, us};
use serde_json::{Value, json};

pub(crate) const VALVE_DEF: u128 = 0x540;
pub(crate) const VALVE_SYM: u128 = 0x541;
const QE_DEF: u128 = 0x542;
const QE_SYM: u128 = 0x543;
const ONE_DEF: u128 = 0x544;
const ONE_SYM: u128 = 0x545;
const CYL_DEF: u128 = 0x546;
const CYL_SYM: u128 = 0x547;
const REG_DEF: u128 = 0x548;
const REG_SYM: u128 = 0x549;
const COIL_DEF: u128 = 0x54a;
const COIL_SYM: u128 = 0x54b;
const PLATE_DEF: u128 = 0x54c;
const PLATE_SYM: u128 = 0x54d;
const REG_PART: u128 = 0x650;
const TUBE_PART: u128 = 0x651;
const VALVE_PART: u128 = 0x652;
const PLATE_PART: u128 = 0x653;
const AIR: u128 = 0x660;
const AIR_4: u128 = 0x661;

fn id<T>(n: u128) -> ew_ids::Id<T> {
    ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(n))
}

fn port(role: &str) -> Value {
    json!({"discipline": "pneumatic", "port_role": role})
}

/// The definitions: a 5/2 valve (ports 1 to 5, a model 1→4, 2→3 / 1→2, 4→5), a quick-exhaust valve (1, 2, 3), a
/// one-port end (a silencer, an air supply), a cylinder (A, B), a regulator (1→2, 2→3), a physical coil (A1, A2)
/// and a supply plate (1, 3, 5); the parts: a regulator setting 4 bar, a tube rated 4 bar of 6 mm, a valve with a
/// 24 V DC coil and a supply plate tapping gallery 1; the media air at 6 bar and air at 4 bar.
pub(crate) fn base() -> Fx {
    let mut fx = Fx::base();
    let flow = |from: u16, to: u16| json!({"flow": {"from": from, "to": to}});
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
        QE_DEF,
        QE_SYM,
        &[(0, "1", port("supply1")), (1, "2", port("working2")), (2, "3", port("exhaust3"))],
        &json!([]),
        &json!({"valve_model": {"sections": [{"positions": [{"label": "0", "paths": [flow(0, 1), flow(1, 2)]}]}]}}),
    );
    fx.fndef_with(
        ONE_DEF,
        ONE_SYM,
        &[(0, "1", port("generic"))],
        &json!([]),
        &json!({}),
    );
    fx.fndef_with(
        CYL_DEF,
        CYL_SYM,
        &[(0, "A", port("consumer")), (1, "B", port("consumer"))],
        &json!([]),
        &json!({}),
    );
    fx.fndef_with(
        REG_DEF,
        REG_SYM,
        &[(0, "1", port("supply1")), (1, "2", port("working2")), (2, "3", port("exhaust3"))],
        &json!([]),
        &json!({"valve_model": {"sections": [{"positions": [{"label": "0", "paths": [flow(0, 1), flow(1, 2)]}]}]}}),
    );
    fx.fndef_with(
        COIL_DEF,
        COIL_SYM,
        &[(0, "A1", Value::Null), (1, "A2", Value::Null)],
        &json!([]),
        &json!({"contact_kind": "coil"}),
    );
    fx.fndef_with(
        PLATE_DEF,
        PLATE_SYM,
        &[
            (0, "1", port("supply1")),
            (1, "3", port("exhaust3")),
            (2, "5", port("exhaust5")),
        ],
        &json!([]),
        &json!({"category": ["ValveTerminal", "SupplyPlate", "Generic"]}),
    );
    fx.part(
        REG_PART,
        "REG-4",
        &json!({"sections": {"fluid": {"transform": {"regulator": {"outlet": "2", "p_set": "4"}}}}}),
    );
    fx.part(
        TUBE_PART,
        "PUN-6",
        &json!({"sections": {"fluid": {"tube": {"od": 6_000_000, "id": 4_000_000, "material": "pu", "p_rating": "4"}}}}),
    );
    fx.part(
        VALVE_PART,
        "VLV-24",
        &json!({"sections": {"fluid": {"solenoids": ["14"], "coil": {"voltage": "24", "env": "dc"}}}}),
    );
    fx.part(
        PLATE_PART,
        "PLATE-1",
        &json!({"sections": {"fluid": {"galleries": [{"gallery": "supply1", "tap": "1"}]}}}),
    );
    for (n, name, p) in [(AIR, "air 6 bar", "6"), (AIR_4, "air 4 bar", "4")] {
        fx.push(json!({"$k": "medium", "id": us(n), "name": {"en": name, "nl": name}, "p_nom": p}));
    }
    fx
}

/// A device `n` (tag `-<letter><counter>`) with one function `n + 0x100` of `def`, drawn on P1.
pub(crate) fn part_of(fx: &mut Fx, n: u128, letter: &str, counter: u32, (def, sym): (u128, u128)) {
    fx.device(n, letter, Some(counter));
    fx.push(json!({"$k": "function", "id": us(n + 0x100), "device": us(n), "def": us(def)}));
    fx.push(json!({
        "$k": "representation", "id": us(n + 0x200), "functions": [us(n + 0x100)], "page": us(P1),
        "symbol": us(sym), "pos": [counter as i64 * 40_000_000, 0],
    }));
}

/// Port `idx` of the function of device `n`.
fn at(n: u128, idx: u16) -> Ep {
    Ep::Cp(n + 0x100, idx)
}

fn line(fx: &mut Fx, n: u128, a: Ep, b: Ep) {
    fx.conn(n, P1, a, b, &json!({"kind": {"fluid": {}}}));
}

fn medium_def(fx: &mut Fx, n: u128, a: Ep, medium: u128) {
    let Ep::Cp(f, idx) = a else { unreachable!() };
    fx.push(json!({"$k": "medium_def", "id": us(n), "at": {"cp": [us(f), idx]}, "medium": us(medium)}));
}

fn messages(fx: &Fx, rule: &str) -> Vec<String> {
    let mut out: Vec<String> = findings_of(&fx.build(), rule)
        .into_iter()
        .map(|f| f.message())
        .collect();
    out.sort();
    out
}

pub(crate) const V1: u128 = 0x7101;
const V2: u128 = 0x7102;
const QE: u128 = 0x7103;
const SIL: u128 = 0x7104;
const CYL: u128 = 0x7105;
const SRC: u128 = 0x7106;
const REG: u128 = 0x7107;
const VT: u128 = 0x7108;
const PLATE: u128 = 0x7109;
const TEE: u128 = 0x710a;
const CFG: u128 = 0x710b;

/// EW-FL-012 (FR-FLU-032): a valve's working port into another valve's exhaust and two ports of one valve joined
/// report; a working port into a quick-exhaust valve's inlet, an on/off valve into a manifold's port 1 and the two
/// exhausts of one valve teed into one silencer are correct circuits and report nothing.
#[test]
fn ew_fl_012_reports_a_real_port_conflict_only() {
    let valves = |fx: &mut Fx| {
        part_of(fx, V1, "Q", 1, (VALVE_DEF, VALVE_SYM));
        part_of(fx, V2, "Q", 2, (VALVE_DEF, VALVE_SYM));
    };
    // V1:2 into V2's exhaust 3; V1:4 joined to its own port 1.
    let mut fx = base();
    valves(&mut fx);
    line(&mut fx, 0x4001, at(V1, 1), at(V2, 2));
    line(&mut fx, 0x4002, at(V1, 3), at(V1, 0));
    assert_eq!(
        messages(&fx, "EW-FL-012"),
        [
            "-1Q1:1 and -1Q1:4 are ports of the same valve and are connected to each other",
            "working port -1Q1:2 is connected to -1Q2:3 without a valve in between",
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-012"),
        [
            "-1Q1:1 en -1Q1:4 zijn poorten van hetzelfde ventiel en zijn met elkaar verbonden",
            "werkpoort -1Q1:2 is verbonden met -1Q2:3 zonder ventiel ertussen",
        ]
    );

    let mut fx = base();
    valves(&mut fx);
    // V1:2 into the quick-exhaust valve's inlet, its outlet to the cylinder.
    part_of(&mut fx, QE, "V", 1, (QE_DEF, QE_SYM));
    part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
    line(&mut fx, 0x4001, at(V1, 1), at(QE, 0));
    line(&mut fx, 0x4002, at(QE, 1), at(CYL, 0));
    // V1's exhausts 3 and 5 teed into one silencer.
    part_of(&mut fx, SIL, "R", 1, (ONE_DEF, ONE_SYM));
    fx.junction(TEE, P1, &[0x4003, 0x4004, 0x4005]);
    line(&mut fx, 0x4003, at(V1, 2), Ep::J(TEE));
    line(&mut fx, 0x4004, at(V1, 4), Ep::J(TEE));
    line(&mut fx, 0x4005, Ep::J(TEE), at(SIL, 0));
    // V2 as an on/off valve feeding port 1 of a manifold: its supply plate taps gallery 1 of a terminal whose valve
    // V3 joins it with its own port 1.
    fx.push(json!({"$k": "plc_config_project", "id": us(CFG), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}));
    fx.device(VT, "U", Some(1)).with(
        "plc_station",
        json!({"config_project": us(CFG), "role": "valve_terminal"}),
    );
    part_of(&mut fx, PLATE, "U", 2, (PLATE_DEF, PLATE_SYM));
    fx.with_parts(PLATE, &[PLATE_PART]);
    fx.rec_mut(&us(PLATE))["parent"] = json!(us(VT));
    fx.rec_mut(&us(PLATE))["position"] = json!(1);
    part_of(&mut fx, 0x710c, "Q", 3, (VALVE_DEF, VALVE_SYM));
    fx.rec_mut(&us(0x710c))["parent"] = json!(us(VT));
    fx.rec_mut(&us(0x710c))["position"] = json!(2);
    line(&mut fx, 0x4006, at(V2, 1), at(PLATE, 0));
    assert_eq!(messages(&fx, "EW-FL-012"), Vec::<String>::new());
    // A working port joined to the plate's exhaust tap 5, the valves' exhaust gallery, conflicts.
    line(&mut fx, 0x4007, at(V2, 3), at(PLATE, 2));
    assert_eq!(
        messages(&fx, "EW-FL-012"),
        ["working port -1Q2:4 is connected to -1U2:5 without a valve in between"]
    );
}

/// EW-FL-008 (FR-FLU-021): an exhaust port with no line and no closure is open, one finding per net with the port's
/// function as target; a silencer (a closure) or a line to a collector closes it.
#[test]
fn ew_fl_008_reports_an_open_exhaust_only() {
    let count = |fx: &Fx| findings_of(&fx.build(), "EW-FL-008").len();
    let mut fx = base();
    part_of(&mut fx, V1, "Q", 1, (VALVE_DEF, VALVE_SYM));
    let f = findings_of(&fx.build(), "EW-FL-008");
    assert_eq!(f.len(), 2, "exhausts 3 and 5: {f:#?}");
    assert!(f.iter().all(|f| f.targets.len() == 1), "{f:#?}");
    // A silencer on port 3.
    fx.rec_mut(&us(V1 + 0x100))["cp_overrides"] = json!([{"idx": 2, "closure": {"kind": "silencer"}}]);
    assert_eq!(count(&fx), 1);
    // Port 5 piped to a collector.
    part_of(&mut fx, SIL, "R", 1, (ONE_DEF, ONE_SYM));
    line(&mut fx, 0x4001, at(V1, 4), at(SIL, 0));
    assert_eq!(count(&fx), 0);
}

/// EW-FL-005 (FR-FLU-019): two media defined in one net report; a medium defined at a regulator's outlet replaces the
/// regulated air there (doc 11 §2.5), so the outlet net carries one medium and nothing reports.
#[test]
fn ew_fl_005_reports_two_media_and_a_defined_outlet_replaces_the_regulated_one() {
    let circuit = || {
        let mut fx = base();
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, REG, "V", 1, (REG_DEF, REG_SYM));
        fx.with_parts(REG, &[REG_PART]);
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        line(&mut fx, 0x4001, at(SRC, 0), at(REG, 0));
        line(&mut fx, 0x4002, at(REG, 1), at(CYL, 0));
        medium_def(&mut fx, 0x5001, at(SRC, 0), AIR);
        fx
    };
    // Two media in front of the regulator, set to 4 bar: the air of 4 bar passes it as it is, so the net behind it repeats
    // nothing.
    let mut fx = circuit();
    medium_def(&mut fx, 0x5002, at(REG, 0), AIR_4);
    assert_eq!(
        messages(&fx, "EW-FL-005"),
        [
            "the fluid net at -1AS1:1 has more than one medium: air 4 bar and air 6 bar. Keep one medium per net."
        ]
    );
    // The supply's own medium behind it too, set to 2.5 bar: the pressure has the project's decimal mark in every
    // language it is read in, this one's print language writing a point.
    let mut fx = circuit();
    fx.rec_mut(&us(REG))["duty"] = json!({"set_pressure": "2.5"});
    medium_def(&mut fx, 0x5002, at(REG, 1), AIR);
    let said = |fx: &Fx| -> Vec<String> {
        let found = findings_of(&fx.build(), "EW-FL-005");
        found.iter().map(|f| ew_checks::render(f, "nl-NL")).collect()
    };
    let two = said(&fx);
    assert!(
        two.len() == 1 && two[0].contains("air 6 bar → 2.5 bar"),
        "{two:?}"
    );
    // So has the pressure of a medium as it is defined, whose name does not say it.
    let mut fx = circuit();
    fx.rec_mut(&us(AIR_4))["name"] = json!("spare air");
    fx.rec_mut(&us(AIR_4))["p_nom"] = json!("5.5");
    medium_def(&mut fx, 0x5002, at(REG, 0), AIR_4);
    let two = said(&fx).concat();
    assert!(two.contains("spare air, 5.5 bar"), "{two}");
    let mut fx = circuit();
    medium_def(&mut fx, 0x5002, at(REG, 1), AIR_4);
    assert_eq!(messages(&fx, "EW-FL-005"), Vec::<String>::new());
    let m = fx.build();
    let q = ew_derive::Q::new(&m);
    let net = ew_derive::node_net(&q, ew_model::EndpointKey::Cp(id(CYL + 0x100), 0)).expect("a net");
    assert_eq!(
        q.get::<ew_derive::MediumZones>(()).effective(net),
        ew_derive::Effective::One(ew_derive::MediumKey::Defined(id(AIR_4)))
    );
}

/// EW-FL-006 (FR-FLU-020): a tube rated below the pressure its net carries, and a tube whose outer diameter is not the
/// port's push-in size, report; the same tube on a port of its size in a 4 bar net reports nothing.
#[test]
fn ew_fl_006_reports_a_tube_rated_too_low_or_of_another_size() {
    let circuit = |medium: u128, push_in: i64| {
        let mut fx = base();
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        fx.part(
            0x654,
            "CYL-1",
            &json!({"sections": {"fluid": {"ports": [{"designation": "A", "push_in_od": push_in}]}}}),
        );
        fx.with_parts(CYL, &[0x654]);
        fx.conn(
            0x4001,
            P1,
            at(SRC, 0),
            at(CYL, 0),
            &json!({"kind": {"fluid": {"tube": {"part": {"copy": us(TUBE_PART)}}}}}),
        );
        medium_def(&mut fx, 0x5001, at(SRC, 0), medium);
        fx
    };
    assert_eq!(
        messages(&circuit(AIR, 8_000_000), "EW-FL-006"),
        [
            "tube -1AS1:1 → -1M1:A has an outside diameter of 6 mm, but port -1M1:A is for 8 mm",
            "tube -1AS1:1 → -1M1:A is rated for 4 bar, below the 6 bar in its net",
        ]
    );
    assert_eq!(
        messages(&circuit(AIR_4, 6_000_000), "EW-FL-006"),
        Vec::<String>::new()
    );
    // A pressure and a size have the decimal mark of the language read.
    let mut fx = circuit(AIR, 6_350_000);
    fx.rec_mut(&us(AIR))["p_nom"] = json!("6.5");
    let said: Vec<String> = findings_of(&fx.build(), "EW-FL-006")
        .iter()
        .map(|f| ew_checks::render(f, "nl-NL"))
        .collect();
    assert!(said.iter().any(|m| m.contains("6.5 bar")), "{said:?}");
    assert!(said.iter().any(|m| m.contains("6.35 mm")), "{said:?}");
}

/// A valve whose part's fluid section is `valve` at `position` of the valve terminal whose part's is `module`, its
/// port 2 tubed to a cylinder.
fn valve_on_module(valve: &Value, module: &Value, position: u16) -> Fx {
    let mut fx = base();
    fx.part(0x655, "MODULE-1", &json!({"sections": {"fluid": module}}));
    fx.part(0x656, "VLV-6", &json!({"sections": {"fluid": valve}}));
    fx.push(json!({"$k": "plc_config_project", "id": us(CFG), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}));
    fx.device(VT, "U", Some(1)).with(
        "plc_station",
        json!({"config_project": us(CFG), "role": "valve_terminal"}),
    );
    fx.with_parts(VT, &[0x655]);
    part_of(&mut fx, V1, "Q", 1, (VALVE_DEF, VALVE_SYM));
    fx.with_parts(V1, &[0x656]);
    fx.rec_mut(&us(V1))["parent"] = json!(us(VT));
    fx.rec_mut(&us(V1))["position"] = json!(position);
    part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
    fx.conn(
        0x4001,
        P1,
        at(V1, 1),
        at(CYL, 0),
        &json!({"kind": {"fluid": {"tube": {"part": {"copy": us(TUBE_PART)}}}}}),
    );
    fx
}

/// EW-FL-006 on a valve of a valve terminal whose own part names no size: the port's push-in size is the module's
/// entry for the valve's position; an entry for another position does not apply.
#[test]
fn ew_fl_006_reads_a_valve_module_s_port_for_the_valve_s_position() {
    let module = json!({"ports": [{"designation": "2", "position": 1, "push_in_od": 8_000_000}]});
    let circuit = |position: u16| valve_on_module(&json!({}), &module, position);
    assert_eq!(
        messages(&circuit(1), "EW-FL-006"),
        ["tube -1Q1:2 → -1M1:A has an outside diameter of 6 mm, but port -1Q1:2 is for 8 mm"]
    );
    assert_eq!(messages(&circuit(2), "EW-FL-006"), Vec::<String>::new());
}

/// EW-FL-006 on a valve terminal of 4 to 24 positions (doc 07 §5.14.1 rule 2): its row of port 2 without a position
/// holds at position 7, which has no row of its own; the row of position 1 holds at position 1 alone.
#[test]
fn ew_fl_006_reads_a_terminal_s_row_without_position_at_any_other_position() {
    let module = json!({
        "position_range": {"min": 4, "max": 24},
        "ports": [
            {"designation": "2", "push_in_od": 8_000_000},
            {"designation": "2", "position": 1, "push_in_od": 6_000_000},
        ],
    });
    assert_eq!(
        messages(&valve_on_module(&json!({}), &module, 7), "EW-FL-006"),
        ["tube -1Q1:2 → -1M1:A has an outside diameter of 6 mm, but port -1Q1:2 is for 8 mm"]
    );
    assert_eq!(
        messages(&valve_on_module(&json!({}), &module, 1), "EW-FL-006"),
        Vec::<String>::new()
    );
}

/// Doc 11 §2.6 rule 7a: a port the valve's own part and the valve terminal's say to be another thing, in kind or in size,
/// is EW-FL-029's, and the terminal's part counts; a valve's thread the terminal says nothing of is without a fitting
/// EW-FL-030's, but an end that goes into a port itself is not; where the two agree or one of them is silent, EW-FL-029
/// is.
#[test]
fn ew_fl_029_names_a_port_two_parts_give_and_ew_fl_030_a_thread_without_a_fitting() {
    let port = |more: Value| {
        let mut port = json!({"designation": "2"});
        port.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"ports": [port]})
    };
    let module = port(json!({"push_in_od": 6_000_000}));
    let threaded = port(json!({"thread": "G1/8"}));
    let fx = valve_on_module(&threaded, &module, 1);
    assert_eq!(
        messages(&fx, "EW-FL-029"),
        [
            "-1Q1: its own part has port thread G1/8 for port 2, but the part of -?U1 has a push-in port of 6 mm. The lists use the data of the valve terminal."
        ]
    );
    let at_valve = |fx: &Fx| -> Vec<String> {
        let open = messages(fx, "EW-FL-030").into_iter();
        open.filter(|m| m.starts_with("-1Q1: ")).collect()
    };
    assert_eq!(
        at_valve(&fx),
        Vec::<String>::new(),
        "the terminal's push-in takes the tube"
    );
    let external = port(json!({"thread": "G1/8", "connection": "external_thread"}));
    let said = messages(&valve_on_module(&external, &threaded, 1), "EW-FL-029");
    assert_eq!(said.len(), 1, "one size, another kind: {said:?}");
    assert!(
        said[0].contains("has external thread G1/8 for port 2"),
        "{said:?}"
    );
    let alone = |own: &Value| at_valve(&valve_on_module(own, &json!({}), 1));
    assert_eq!(alone(&threaded).len(), 1);
    assert!(
        alone(&threaded)[0].starts_with("-1Q1: the tube at port 2 "),
        "{:?}",
        alone(&threaded)
    );
    assert_eq!(
        alone(&external),
        Vec::<String>::new(),
        "an end that goes in is EW-FL-031's"
    );
    for (valve, module) in [(&module, &module), (&json!({}), &module), (&threaded, &json!({}))] {
        let fx = valve_on_module(valve, module, 1);
        assert_eq!(
            messages(&fx, "EW-FL-029"),
            Vec::<String>::new(),
            "{valve} on {module}"
        );
    }
    assert_eq!(
        messages(&valve_on_module(&module, &module, 1), "EW-FL-030"),
        Vec::<String>::new()
    );
}

/// EW-FL-030 on a port of which neither the valve's own part nor the terminal's says a thread or a push-in size: it is
/// named with what to fill in, apart from a port with a thread, and with a push-in size there it is silent.
#[test]
fn ew_fl_030_names_a_port_whose_part_says_nothing_of_it() {
    let found = |own: &Value| -> Vec<String> {
        let open = messages(&valve_on_module(own, &json!({}), 1), "EW-FL-030").into_iter();
        open.filter(|m| m.starts_with("-1Q1: ")).collect()
    };
    let words = "-1Q1: the part has no thread and no push-in size for port 2, so the tube there gets no fitting and the fitting is not on a parts list. Enter one of the two for the port in Parts.";
    assert_eq!(found(&json!({})), [words], "the part has no row for the port");
    assert_eq!(
        found(&json!({"ports": [{"designation": "2"}]})),
        [words],
        "a row that says nothing"
    );
    let push_in = json!({"ports": [{"designation": "2", "push_in_od": 6_000_000}]});
    assert_eq!(found(&push_in), Vec::<String>::new());
}

/// EW-FL-006 on a fitting (doc 11 §2.4 rule 8, §6): a fitting at a port of another thread, or for a tube of another
/// size, reports; a fitting of the port's thread, without case, and of the tube's size reports nothing.
#[test]
fn ew_fl_006_compares_a_fitting_with_its_port_and_its_tube() {
    let circuit = |thread: &str, tube_od: i64| {
        let mut fx = base();
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        fx.part(
            0x654,
            "CYL-1",
            &json!({"sections": {"fluid": {"ports": [{"designation": "A", "thread": "G1/8"}]}}}),
        );
        fx.with_parts(CYL, &[0x654]);
        fx.part(
            0x657,
            "FIT-1",
            &json!({"sections": {"fluid": {"fitting": {"port_thread": thread, "tube_od": tube_od}}}}),
        );
        let tube = json!({"part": {"copy": us(TUBE_PART)}});
        let kind = json!({"fluid": {"tube": tube, "fitting_b": {"copy": us(0x657)}}});
        fx.conn(0x4001, P1, at(SRC, 0), at(CYL, 0), &json!({ "kind": kind }));
        medium_def(&mut fx, 0x5001, at(SRC, 0), AIR_4);
        fx
    };
    assert_eq!(
        messages(&circuit("M5", 6_000_000), "EW-FL-006"),
        ["tube -1AS1:1 → -1M1:A: fitting FIT-1 at -1M1:A is for M5, but the port is G1/8"]
    );
    assert_eq!(
        messages(&circuit("G1/8", 4_000_000), "EW-FL-006"),
        ["tube -1AS1:1 → -1M1:A: fitting FIT-1 at -1M1:A is for a tube of 4 mm, but the tube is 6 mm"]
    );
    assert_eq!(
        messages(&circuit("g1/8", 6_000_000), "EW-FL-006"),
        Vec::<String>::new()
    );
}

/// EW-FL-006 at a tee (doc 11 §2.8 rule 24): the part of a tee takes the tubes that meet there or is found at the tee, by
/// its tubes: a T of 6 mm at three tubes of 6 mm reports nothing, at three of 8 mm one finding, and so do a fitting for
/// one tube and one with a thread. A tee whose tube has no size, and a part without fitting data, report nothing.
#[test]
fn ew_fl_006_asks_whether_the_part_of_a_tee_takes_its_tubes() {
    let circuit = |tube: Value, fitting: Value| {
        let mut fx = base();
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        fx.part(0x657, "TEE-1", &json!({"sections": {"fluid": fitting}}));
        let lines = [at(SRC, 0), at(CYL, 0), at(CYL, 1)];
        for (n, end) in (0u128..).zip(lines) {
            let more =
                json!({"kind": {"fluid": {"tube": tube}}, "number": {"frozen": format!("201.{}", 3 + n)}});
            fx.conn(0x4001 + n, P1, Ep::J(TEE), end, &more);
        }
        fx.junction(TEE, P1, &[0x4001, 0x4002, 0x4003]);
        fx.rec_mut(&us(TEE))["fitting"] = json!({"copy": us(0x657)});
        fx
    };
    let of = |od: i64| json!({"od": od, "id": od - 2_000_000, "material": "pu"});
    let takes = |ods: [i64; 3]| json!({"fitting": {"tube_od": ods[0], "further_tubes": ods[1..].to_vec()}});
    let t6 = || takes([6_000_000; 3]);
    let none = Vec::<String>::new();
    assert_eq!(messages(&circuit(of(6_000_000), t6()), "EW-FL-006"), none);
    let wrong = circuit(of(8_000_000), t6());
    assert_eq!(
        messages(&wrong, "EW-FL-006"),
        ["the tee of tubes 201.3, 201.4 and 201.5: TEE-1 does not fit tubes of 8, 8 and 8 mm"]
    );
    assert_eq!(
        dutch(&wrong.build(), "EW-FL-006"),
        ["het T-stuk van slangen 201.3, 201.4 en 201.5: TEE-1 past niet op slangen van 8, 8 en 8 mm"]
    );
    let found = findings_of(&wrong.build(), "EW-FL-006");
    assert_eq!(found[0].targets.len(), 1);
    assert_eq!(found[0].targets[0].id.to_string(), us(TEE));
    let mut threaded = t6();
    threaded["fitting"]["port_thread"] = json!("G1/8");
    for other in [json!({"fitting": {"tube_od": 6_000_000}}), threaded] {
        assert_eq!(messages(&circuit(of(6_000_000), other), "EW-FL-006").len(), 1);
    }
    assert_eq!(messages(&circuit(json!({}), t6()), "EW-FL-006"), none);
    assert_eq!(messages(&circuit(of(8_000_000), json!({})), "EW-FL-006"), none);
}

/// EW-FL-006 on a fitting by what each of the two is (doc 11 §2.8 rules 21 and 28): a fitting with a stem in a push-in
/// port of another size, and a union on a stem of another size; of one size neither reports.
#[test]
fn ew_fl_006_compares_a_stem_with_the_push_in_that_holds_it() {
    let circuit = |port: Value, fitting: Value| {
        let mut fx = base();
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        fx.part(0x654, "CYL-1", &json!({"sections": {"fluid": {"ports": [port]}}}));
        fx.with_parts(CYL, &[0x654]);
        fx.part(
            0x657,
            "FIT-1",
            &json!({"sections": {"fluid": {"fitting": fitting}}}),
        );
        let tube = json!({"part": {"copy": us(TUBE_PART)}});
        let kind = json!({"fluid": {"tube": tube, "fitting_b": {"copy": us(0x657)}}});
        fx.conn(0x4001, P1, at(SRC, 0), at(CYL, 0), &json!({ "kind": kind }));
        medium_def(&mut fx, 0x5001, at(SRC, 0), AIR_4);
        messages(&fx, "EW-FL-006")
    };
    let stem = |od: i64| json!({"connection": "stem", "stem_od": od, "tube_od": 6_000_000});
    let holds = |od: i64| json!({"designation": "A", "connection": "push_in", "push_in_od": od});
    assert_eq!(
        circuit(holds(8_000_000), stem(6_000_000)),
        ["tube -1AS1:1 → -1M1:A: fitting FIT-1 at -1M1:A has a stem of 6 mm, but the port is for 8 mm"]
    );
    assert_eq!(circuit(holds(8_000_000), stem(8_000_000)), Vec::<String>::new());
    // A union, for tubes alone, holds a stem as a push-in port does.
    let union = |od: i64| json!({"tube_od": od, "further_tubes": [6_000_000]});
    let has_stem = || json!({"designation": "A", "connection": "stem", "push_in_od": 8_000_000});
    assert_eq!(
        circuit(has_stem(), union(6_000_000)),
        ["tube -1AS1:1 → -1M1:A: fitting FIT-1 at -1M1:A is for 6 mm, but the stem of the port is 8 mm"]
    );
    assert_eq!(
        circuit(
            has_stem(),
            json!({"tube_od": 6_000_000, "further_tubes": [8_000_000]})
        ),
        Vec::<String>::new()
    );
}

/// The valve V1 with a coil for 24 V DC, fed by a potential with the values `feed`.
pub(crate) fn circuit(feed: Value) -> Fx {
    let mut fx = base();
    fx.device(V1, "Q", Some(1));
    fx.with_parts(V1, &[VALVE_PART]);
    fx.push(json!({"$k": "function", "id": us(V1 + 0x100), "device": us(V1), "def": us(COIL_DEF)}));
    fx.push(json!({
        "$k": "representation", "id": us(V1 + 0x200), "functions": [us(V1 + 0x100)], "page": us(P1),
        "symbol": us(COIL_SYM), "pos": [0, 0],
    }));
    fx.func(0x7401, P1);
    fx.conn(0x4001, P1, Ep::Cp(V1 + 0x100, 0), Ep::Cp(0x7401, 0), &Value::Null);
    fx.def(0x5001, Ep::Cp(0x7401, 0), &feed);
    fx
}

/// EW-FL-009 (FR-FLU-019): a 24 V DC coil fed at 230 V, or at 24 V AC, reports; fed at 24 V DC it does not, nor where
/// the potential names no AC or DC.
#[test]
fn ew_fl_009_reports_a_coil_fed_at_another_voltage_or_current() {
    assert_eq!(
        messages(&circuit(json!({"voltage": "230"})), "EW-FL-009"),
        ["-1Q1: the coil is for 24 V DC, but -1Q1:A1 (230 V) feeds it."]
    );
    let ac = circuit(json!({"voltage": "24", "env": {"ac_dc": "ac"}}));
    assert_eq!(
        messages(&ac, "EW-FL-009"),
        ["-1Q1: the coil is for 24 V DC, but -1Q1:A1 (24 V AC) feeds it."]
    );
    assert_eq!(
        dutch(&ac.build(), "EW-FL-009"),
        ["-1Q1: de spoel is voor 24 V DC, maar -1Q1:A1 (24 V AC) voedt hem."]
    );
    for silent in [
        json!({"voltage": "24", "env": {"ac_dc": "dc"}}),
        json!({"voltage": "24"}),
    ] {
        assert_eq!(messages(&circuit(silent), "EW-FL-009"), Vec::<String>::new());
    }
}

/// EW-FL-009 reads a valve's coil voltage through the one reader EW-PLC-014 reads too: an older copy that holds it in
/// its technical data alone (`coil_voltage`, no `fluid.coil`) is checked as well.
#[test]
fn ew_fl_009_reads_an_older_copy_s_coil_voltage() {
    const OLD_VALVE_PART: u128 = 0x654;
    let mut fx = base();
    fx.part(
        OLD_VALVE_PART,
        "VLV-OLD",
        &json!({"tech_data": [{"key": "coil_voltage", "value": {"value": "24", "unit": "V"}}]}),
    );
    fx.device(V1, "Q", Some(1));
    fx.with_parts(V1, &[OLD_VALVE_PART]);
    fx.push(json!({"$k": "function", "id": us(V1 + 0x100), "device": us(V1), "def": us(COIL_DEF)}));
    fx.push(json!({
        "$k": "representation", "id": us(V1 + 0x200), "functions": [us(V1 + 0x100)], "page": us(P1),
        "symbol": us(COIL_SYM), "pos": [0, 0],
    }));
    fx.func(0x7401, P1);
    fx.conn(0x4001, P1, Ep::Cp(V1 + 0x100, 0), Ep::Cp(0x7401, 0), &Value::Null);
    fx.def(0x5001, Ep::Cp(0x7401, 0), &json!({"voltage": "230"}));
    assert_eq!(
        messages(&fx, "EW-FL-009"),
        ["-1Q1: the coil is for 24 V, but -1Q1:A1 (230 V) feeds it."]
    );
}

/// EW-FL-007 (FR-FLU-020): a fluid line with no tube has no tube specification, and a tube with its two diameters but
/// no material says the material is missing; the tube of a part with both diameters and a material, and a line whose
/// medium gives a default tube, report nothing.
#[test]
fn ew_fl_007_reports_a_tube_without_its_specification() {
    let circuit = |kind: Value| {
        let mut fx = base();
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        fx.conn(0x4001, P1, at(SRC, 0), at(CYL, 0), &json!({ "kind": kind }));
        fx
    };
    assert_eq!(
        messages(&circuit(json!({"fluid": {}})), "EW-FL-007"),
        [
            "tube -1AS1:1 → -1M1:A has no tube specification. Set a default tube for the medium or the project, or set the specification on the line."
        ]
    );
    assert_eq!(
        messages(
            &circuit(json!({"fluid": {"tube": {"od": 6_000_000, "id": 4_000_000}}})),
            "EW-FL-007"
        ),
        [
            "tube -1AS1:1 → -1M1:A is 6×4 mm but has no material. Set a material for the tube, or for the default tube of the medium or the project."
        ]
    );
    assert_eq!(
        messages(
            &circuit(json!({"fluid": {"tube": {"part": {"copy": us(TUBE_PART)}}}})),
            "EW-FL-007"
        ),
        Vec::<String>::new()
    );
    let mut fx = circuit(json!({"fluid": {}}));
    fx.rec_mut(&us(AIR))["default_tube"] = json!({"od": 6_000_000, "id": 4_000_000, "material": "pu"});
    medium_def(&mut fx, 0x5001, at(SRC, 0), AIR);
    assert_eq!(messages(&fx, "EW-FL-007"), Vec::<String>::new());
}

/// EW-FL-010 (FR-FLU-020): a valve terminal whose supply gallery nothing feeds, and a valve outside a terminal whose
/// port 1 reaches only the valve itself, report; a supply line to the terminal's supply plate, a medium defined at the
/// valve's port 1, and a valve that is not fitted report nothing.
#[test]
fn ew_fl_010_reports_a_gallery_or_a_port_1_that_nothing_feeds() {
    // The valve terminal -?U1 (drawn on no page, so its tag has no page part): its supply plate -1U2 taps gallery 1 at
    // position 1, the valve -1Q3 at position 2.
    let terminal = || {
        let mut fx = base();
        let profile = "siemens-tia-intl@2027.1";
        fx.push(json!({"$k": "plc_config_project", "id": us(CFG), "name": "PLC1", "profile": profile}));
        fx.device(VT, "U", Some(1)).with(
            "plc_station",
            json!({"config_project": us(CFG), "role": "valve_terminal"}),
        );
        part_of(&mut fx, PLATE, "U", 2, (PLATE_DEF, PLATE_SYM));
        fx.with_parts(PLATE, &[PLATE_PART]);
        fx.rec_mut(&us(PLATE))["parent"] = json!(us(VT));
        fx.rec_mut(&us(PLATE))["position"] = json!(1);
        part_of(&mut fx, 0x710c, "Q", 3, (VALVE_DEF, VALVE_SYM));
        fx.rec_mut(&us(0x710c))["parent"] = json!(us(VT));
        fx.rec_mut(&us(0x710c))["position"] = json!(2);
        fx
    };
    assert_eq!(
        messages(&terminal(), "EW-FL-010"),
        [
            "-?U1: the valves have no compressed air because the supply of the valve terminal is not connected. Draw the supply line to the supply port, or use Define medium at port there."
        ]
    );
    let mut fx = terminal();
    part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
    line(&mut fx, 0x4001, at(SRC, 0), at(PLATE, 0));
    assert_eq!(messages(&fx, "EW-FL-010"), Vec::<String>::new());

    // A valve alone whose port 1 is joined to its own exhaust 3 only.
    let mut fx = base();
    part_of(&mut fx, V1, "Q", 1, (VALVE_DEF, VALVE_SYM));
    line(&mut fx, 0x4001, at(V1, 0), at(V1, 2));
    assert_eq!(
        messages(&fx, "EW-FL-010"),
        [
            "-1Q1: port 1 has no compressed air. Draw the supply line to the port, or use Define medium at port there."
        ]
    );
    medium_def(&mut fx, 0x5001, at(V1, 0), AIR);
    assert_eq!(messages(&fx, "EW-FL-010"), Vec::<String>::new());
}

/// EW-FL-016 (doc 11 §2.4 rule 5, §6): a tube without a typed length that takes an estimate says so, an info while
/// drawing and an error in the release scheme's run, as a missing length is; without an estimate for its two locations
/// it has no length, and an end without a location is named; a typed length reports nothing.
#[test]
fn ew_fl_016_reports_a_tube_by_estimate_or_without_its_length() {
    const CAB: u128 = 0x670;
    const FLD: u128 = 0x671;
    let circuit = |located: bool, estimate: bool, typed: bool| {
        let mut fx = base();
        for (n, code) in [(CAB, "CAB"), (FLD, "FLD")] {
            fx.push(json!({"$k": "structure_node", "id": us(n), "aspect": "location", "code": code}));
        }
        part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
        part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
        fx.rec_mut(&us(SRC))["structure"] = json!({"location": us(CAB)});
        if located {
            fx.rec_mut(&us(CYL))["structure"] = json!({"location": us(FLD)});
        }
        if estimate {
            let row = json!({"a": us(FLD), "b": us(CAB), "length": 3_000_000_000_i64});
            fx.settings = json!({"fluid": {"estimates": [row]}});
        }
        let mut fluid = json!({"tube": {"part": {"copy": us(TUBE_PART)}}});
        if typed {
            fluid["length"] = json!({"manual": 1_500_000_000_i64});
        }
        fx.conn(
            0x4001,
            P1,
            at(SRC, 0),
            at(CYL, 0),
            &json!({"kind": {"fluid": fluid}}),
        );
        fx
    };
    let estimated = circuit(true, true, false).build();
    assert_eq!(
        findings_of(&estimated, "EW-FL-016")
            .iter()
            .map(|f| (f.message(), f.severity))
            .collect::<Vec<_>>(),
        [(
            "tube -1AS1:1 → -1M1:A has an estimated length of 3 m. Enter the length it is cut to.".to_owned(),
            ew_checks::Severity::Info
        )]
    );
    let at_release = |fx: &Fx| -> Vec<ew_checks::Severity> {
        let q = ew_derive::Q::new(&fx.build());
        ew_checks::run(&q, &ew_checks::PRE_DELIVERY, ew_checks::CheckMode::Release)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-FL-016")
            .map(|f| f.severity)
            .collect()
    };
    for (estimate, form) in [(true, "estimate"), (false, "missing")] {
        assert_eq!(
            at_release(&circuit(true, estimate, false)),
            [ew_checks::Severity::Error],
            "{form}"
        );
    }
    assert_eq!(
        messages(&circuit(true, false, false), "EW-FL-016"),
        [
            "tube -1AS1:1 → -1M1:A has no length. Enter it in the Tube table, or enter an estimate for its two locations in Fluid settings…"
        ]
    );
    assert_eq!(
        messages(&circuit(false, true, false), "EW-FL-016"),
        [
            "tube -1AS1:1 → -1M1:A has no length, and -1M1:A has no location for an estimate. Enter the length in the Tube table."
        ]
    );
    assert_eq!(
        messages(&circuit(true, true, true), "EW-FL-016"),
        Vec::<String>::new()
    );
}

/// EW-FL-014 names an end without a location in words instead of leaving a blank between "from" and "to".
#[test]
fn ew_fl_014_names_an_end_without_a_location() {
    const FLD: u128 = 0x672;
    let mut fx = base();
    fx.push(json!({"$k": "structure_node", "id": us(FLD), "aspect": "location", "code": "FLD"}));
    part_of(&mut fx, SRC, "AS", 1, (ONE_DEF, ONE_SYM));
    part_of(&mut fx, CYL, "M", 1, (CYL_DEF, CYL_SYM));
    fx.rec_mut(&us(CYL))["structure"] = json!({"location": us(FLD)});
    fx.conn(
        0x4001,
        P1,
        at(SRC, 0),
        at(CYL, 0),
        &json!({"kind": {"fluid": {"tube": {"part": {"copy": us(TUBE_PART)}}}}}),
    );
    let m = fx.build();
    let en = findings_of(&m, "EW-FL-014")
        .into_iter()
        .map(|f| f.message())
        .collect::<Vec<_>>();
    assert_eq!(
        en,
        ["tube -1AS1:1 → -1M1:A crosses from no location to +FLD without a bulkhead"]
    );
    let nl = dutch(&m, "EW-FL-014");
    assert_eq!(
        nl,
        ["slang -1AS1:1 → -1M1:A gaat van geen locatie naar +FLD zonder schotdoorvoer"]
    );
}
