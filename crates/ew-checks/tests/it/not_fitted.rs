// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A device set Not fitted lacks nothing (doc 03): the rules that ask for its part, its length, its place or its data are
//! silent about it, whatever it is and whatever holds it.

use crate::common;
use crate::{
    bus, core, core_cables_parts_devices as devices, core_pages_texts_terminals as terminals, fluid,
    fluid_media, layout, plc,
};

use common::*;
use serde_json::json;

/// The plate with a further device of the part `part` placed at `s` on the first rail.
fn beside(part: u128, s: f64) -> Fx {
    let mut fx = layout::plate();
    layout::device(&mut fx, 0x9e0, "K", 9, layout::LOC, &[part]);
    layout::place(
        &mut fx,
        0x9f0,
        0x9e0,
        Some(part),
        layout::on(layout::R1),
        layout::rail_pose(s),
    );
    fx
}

/// Every rule that asks something of a device, over a project where it does, and the device whose state silences it: the
/// device itself, or the one that holds it.
fn cases() -> Vec<(&'static str, &'static str, Fx, u128)> {
    let mut no_part = Fx::base();
    no_part.func_tagged(0x1001, 1, P1);
    let mut bare_part = Fx::base();
    bare_part.part(0x7100, "P-1", &json!({}));
    bare_part.func_tagged(0x1001, 1, P1);
    bare_part.with_parts(0x21001, &[0x7100]);
    let mut placeholder = Fx::base();
    placeholder.part(0x7100, "TBD", &json!({"description": "Relay"}));
    placeholder.func_tagged(0x1001, 1, P1);
    placeholder.with_parts(0x21001, &[0x7100]);

    let mut screwed = layout::plate();
    layout::device(&mut screwed, 0x9db, "E", 1, layout::LOC, &[layout::P_SCREW]);
    layout::place(
        &mut screwed,
        0x9fb,
        0x9db,
        Some(layout::P_SCREW),
        json!({"surface": us(layout::PLATE)}),
        layout::pose([layout::mm(300.0), layout::mm(20.0), 0], 0),
    );
    // A part of a person's own that keeps 10 mm free on its right, 2 mm from its neighbour.
    const AIRY: u128 = 0x7f0;
    let airy = || {
        let mut fx = beside(AIRY, 120.0);
        let mech = json!({"width": layout::mm(18.0), "height": layout::mm(85.0), "mount_kind": "ts35x7_5",
            "clearance": {"right": layout::mm(10.0)}});
        layout::mech_part(&mut fx, AIRY, "OWN-1", mech);
        fx
    };
    let mut gland = layout::plate();
    gland.cable(0x6000, 1);
    gland.push(
        json!({"$k": "surface_feature", "id": us(0x6100), "surface": us(layout::PLATE),
        "at": [layout::mm(300.0), layout::mm(50.0)], "hole": {"gland": "m20"}, "cable": us(0x6000), "for_cable": true}),
    );
    let mut bridged = layout::plate();
    for i in 0..2 {
        let def =
            json!({"$k": "function", "id": us(0x6200 + i), "device": us(layout::T1 + i), "def": us(FNDEF)});
        bridged.push(def);
    }
    bridged.push(
        json!({"$k": "connection", "id": us(0x6300), "kind": {"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}},
        "a": {"cp": [us(0x6200), 0]}, "b": {"cp": [us(0x6201), 0]}}),
    );

    let valve = || {
        let mut fx = fluid::base();
        fluid::valve(&mut fx, fluid::V1, 1, 1, None);
        fx
    };
    let mut sensor = fluid::base();
    fluid::cylinder(&mut sensor, 0x8001, 1);
    sensor.drawn_device(0x8301, "B", Some(1), P1);
    sensor.push(
        json!({"$k": "device_link", "id": us(0x8201), "from": us(0x8301), "to": us(0x8001), "kind": "senses",
        "at": "retracted"}),
    );
    let mut blank = fluid::base();
    blank
        .device(fluid::V3, "Q", Some(3))
        .with("parent", json!(us(fluid::MODULE)))
        .with("position", json!(3))
        .with("kind", json!("blanking_plate"));
    let mut spare = fluid::base();
    fluid::valve(&mut spare, fluid::V1, 1, 1, Some("spare"));
    let mut exhaust = fluid_media::base();
    let def = (fluid_media::VALVE_DEF, fluid_media::VALVE_SYM);
    fluid_media::part_of(&mut exhaust, fluid_media::V1, "Q", 1, def);
    let mut loose = Fx::base();
    loose.cable(0x6000, 1);
    let mut wrong_core = Fx::base();
    wrong_core.part(
        0x7200,
        "CAB-2X1.5",
        &json!({"kind": "cable", "description": "Cable", "sections": {"cable_cores": [
            {"core": "1", "colour": ["BK"], "csa": "1.5"}
        ]}}),
    );
    wrong_core.cable(0x6000, 1);
    wrong_core.with_parts(0x6000, &[0x7200]);
    wrong_core.push(json!({
        "$k": "conductor", "id": us(0x6001), "cable": us(0x6000), "core": "1",
        "colour": ["BN"], "csa": "1.5"
    }));
    let mut pre_metre = Fx::base();
    pre_metre.part(
        0x7200,
        "CAB-REEL",
        &json!({"kind": "cable", "unit": "m", "description": "Cable"}),
    );
    pre_metre.cable(0x6000, 1);
    pre_metre.rec_mut(&us(0x6000))["cable"]["pre_assembled"] = json!(true);
    pre_metre.with_parts(0x6000, &[0x7200]);
    let protected_cable = |csa: Option<&str>| {
        let mut fx = Fx::base();
        fx.fndef_with(
            0x560,
            0x561,
            &[
                (0, "1", serde_json::Value::Null),
                (1, "2", serde_json::Value::Null),
            ],
            &json!([{"a": 0, "b": 1, "kind": {"pass_through": {"opens": true}}}]),
            &json!({"category": ["ProtectionOvercurrent", "MCB", "1P"]}),
        );
        fx.part(
            0x7210,
            "MCB-16",
            &json!({"tech_data": [{"key": "rated_current", "value": {"value": "16", "unit": "A"}}]}),
        );
        fx.func_of(0x1001, 0x560, 0x561, P1);
        fx.with_parts(0x21001, &[0x7210]);
        fx.ip(0x1101, P1, "L1", "target");
        fx.push(json!({"$k": "external_ref", "id": us(0x950), "device": "X0"}));
        fx.rec_mut(&us(0x1101))["kind"]["ip"]["external"] = json!(us(0x950));
        fx.conn(
            0x2002,
            P1,
            Ep::Cp(0x1101, 0),
            Ep::Cp(0x1001, 0),
            &serde_json::Value::Null,
        );
        fx.func(0x1002, P1);
        fx.cable(0x6000, 1);
        let mut core = json!({"$k": "conductor", "id": us(0x6001), "cable": us(0x6000), "core": "1"});
        if let Some(size) = csa {
            core["csa"] = json!(size);
        }
        fx.push(core);
        fx.conn(
            0x2001,
            P1,
            Ep::Cp(0x1001, 1),
            Ep::Cp(0x1002, 0),
            &json!({"kind": {"core": us(0x6001)}}),
        );
        fx
    };
    // The same breaker with a single wire in place of the cable's core, its size set by hand.
    let protected_wire = || {
        let mut fx = protected_cable(None);
        let wire = fx.rec_mut(&us(0x2001));
        wire.as_object_mut().expect("a connection").remove("kind");
        wire["overrides"] = json!({"csa": "0.75"});
        fx
    };
    // A line wire of 2.5 mm² from one device to a second, and a PE wire too small for it to a third.
    let earthed = || {
        let mut fx = Fx::base();
        for n in [0x1001, 0x1002, 0x1003] {
            fx.func(n, P1);
        }
        let sized = |csa: &str| json!({"overrides": {"csa": csa}});
        fx.conn(0x2001, P1, Ep::Cp(0x1001, 0), Ep::Cp(0x1002, 0), &sized("2.5"));
        fx.conn(0x2002, P1, Ep::Cp(0x1001, 1), Ep::Cp(0x1003, 0), &sized("1.5"));
        fx.def(0x5001, Ep::Cp(0x1001, 0), &json!({"name": "L1", "ptype": "l"}));
        fx.def(0x5002, Ep::Cp(0x1001, 1), &json!({"name": "PE", "ptype": "pe"}));
        fx
    };
    let mismatched = || {
        let mut fx = Fx::base();
        fx.func(0x1001, P1);
        fx.func(0x1002, P1);
        fx.part(
            0x7230,
            "WIRE-2.5",
            &json!({"kind": "wire", "sections": {"wire": {"csa": "2.5"}}}),
        );
        let own = json!({"overrides": {"csa": "1.5", "wire_part": {"copy": us(0x7230)}}});
        fx.conn(0x2001, P1, Ep::Cp(0x1001, 0), Ep::Cp(0x1002, 0), &own);
        fx
    };
    // A device in a cabinet wired to a point outside the project.
    let outward = || {
        let mut fx = Fx::base();
        fx.push(json!({"$k": "structure_node", "id": us(0x900), "aspect": "location", "code": "J-E-206"}));
        fx.func_tagged(0x1001, 1, P1);
        devices::external(&mut fx, 0x3001, "L", 0x1001, 0x2001, None);
        fx
    };
    let field = || devices::field_fx(&[(P1, json!({})), (P1, json!({}))]);
    let clamp = |pin: serde_json::Value, wires: u128, wire: serde_json::Value| {
        let mut fx = Fx::base();
        fx.part(
            0x7220,
            "BOX-1",
            &json!({"cp_pattern": [pin, {"idx": 1, "designation": "2"}]}),
        );
        fx.device(0x3001, "A", Some(1)).with_parts(0x3001, &[0x7220]);
        fx.drawn_function(0x1001, 0x3001, P1, [0, 0]);
        fx.rec_mut(&us(0x1001))["kind"] = json!("black_box");
        for n in 0..wires {
            fx.func(0x1100 + n, P1);
            fx.conn(0x2001 + n, P1, Ep::Cp(0x1001, 0), Ep::Cp(0x1100 + n, 0), &wire);
        }
        fx
    };
    let mut between = layout::plate();
    between.rec_mut(&us(layout::PL_U4))["pose"] = layout::rail_pose(200.0);
    layout::place(
        &mut between,
        0xf9,
        layout::F55,
        Some(layout::P_MCB),
        layout::on(layout::R3),
        layout::rail_pose(159.0),
    );
    let mut open_start = plc::fixture();
    open_start.rec_mut(&us(plc::M2))["plc_module"] = json!({"start": {"output": "tbd"}});
    let mut ports = bus::consistent();
    ports[1].1 = json!("tbd");
    let mut dup_ports = bus::consistent();
    dup_ports[1].1 = json!({"value": {"profibus": 1}});
    // Two bus stations `-A1:X1` and `-A2:X1` on logical net `LNET` and physical net `PNET`, joined by a bus
    // connection with optional cable `-W1`.
    let bus_net = |net: serde_json::Value,
                   a: serde_json::Value,
                   b: serde_json::Value,
                   part: serde_json::Value,
                   cable: Option<serde_json::Value>| {
        let mut fx = Fx::base();
        fx.fndef_with(
            0x550,
            0x551,
            &[
                (0, "A", serde_json::Value::Null),
                (1, "B", serde_json::Value::Null),
            ],
            &json!([]),
            &json!({"contact_kind": "bus_port"}),
        );
        let mut p_spec = json!({"interface": "X1", "bus": "profibus_dp", "role": "slave"});
        for (k, v) in part.as_object().expect("part") {
            p_spec[k] = v.clone();
        }
        fx.part(
            0x7300,
            "NODE-1",
            &json!({"kind": "device", "sections": {"bus": {"ports": [p_spec]}}}),
        );
        let mut lnet = json!({"$k": "logical_net", "id": us(0x60), "bus": "profibus_dp", "name": "DP"});
        for (k, v) in net.as_object().expect("net") {
            lnet[k] = v.clone();
        }
        fx.push(lnet);
        fx.push(json!({"$k": "logical_net", "id": us(0x61), "bus": "profibus_dp", "name": "DP2"}));
        fx.push(json!({"$k": "physical_net", "id": us(0x62), "name": "DP", "medium": "copper"}));
        for (n, counter, extra) in [(0x1600u128, 1u32, a), (0x1610u128, 2u32, b)] {
            fx.device(n, "A", Some(counter));
            fx.with_parts(n, &[0x7300]);
            let mut p = json!({
                "interface": "X1", "bus": "profibus_dp", "role": "slave",
                "address": {"value": {"profibus": counter}},
                "logical_net": us(0x60), "physical_net": us(0x62),
            });
            for (k, v) in extra.as_object().expect("port") {
                p[k] = v.clone();
            }
            fx.push(json!({
                "$k": "function", "id": us(n + 1), "device": us(n), "def": us(0x550), "bus_port": p,
            }));
            fx.push(json!({
                "$k": "representation", "id": us(n + 0x10_001), "functions": [us(n + 1)],
                "page": us(P1), "symbol": us(0x551), "pos": [i64::from(counter) * 40_000_000, 0],
            }));
        }
        let mut kind = json!({"bus": {}});
        if let Some(section) = cable {
            fx.part(
                0x7301,
                "CABLE-1",
                &json!({"kind": "device", "sections": {"bus": section}}),
            );
            fx.device(0x1700, "W", Some(1));
            fx.rec_mut(&us(0x1700))["cable"] = json!({"length": {"manual": 300_000_000_000_i64}});
            fx.with_parts(0x1700, &[0x7301]);
            kind = json!({"bus": {"cable": us(0x1700)}});
        }
        fx.conn(
            0x1800,
            P1,
            Ep::Cp(0x1601, 0),
            Ep::Cp(0x1611, 0),
            &json!({"kind": kind}),
        );
        fx
    };
    let mut wrong_connector = bus_net(json!({}), json!({}), json!({}), json!({"connector": "db9"}), None);
    wrong_connector.part(
        0x7302,
        "NODE-2",
        &json!({"kind": "device", "sections": {"bus": {"ports": [
            {"interface": "X1", "bus": "profibus_dp", "role": "slave", "connector": "m12"}
        ]}}}),
    );
    wrong_connector.with_parts(0x1610, &[0x7302]);

    let mut slow_slave = bus_net(
        json!({"rate": 12_000_000}),
        json!({}),
        json!({}),
        json!({"rates": [1_500_000, 12_000_000]}),
        None,
    );
    slow_slave.part(
        0x7303,
        "NODE-SLOW",
        &json!({"kind": "device", "sections": {"bus": {"ports": [
            {"interface": "X1", "bus": "profibus_dp", "role": "slave", "rates": [1_500_000]}
        ]}}}),
    );
    slow_slave.with_parts(0x1610, &[0x7303]);

    vec![
        (
            "EW-CORE-032",
            "a cable whose core differs from its part",
            wrong_core,
            0x6000,
        ),
        (
            "EW-CORE-033",
            "a cable without a length",
            core::cable(None),
            0x6000,
        ),
        (
            "EW-CORE-038",
            "a pre-assembled cable sold by the metre",
            pre_metre,
            0x6000,
        ),
        ("EW-CORE-041", "a device without a part", no_part, 0x21001),
        ("EW-CORE-042", "a part that lacks data", bare_part, 0x21001),
        ("EW-CORE-043", "a part to be determined", placeholder, 0x21001),
        (
            "EW-CORE-044",
            "a module without its address",
            devices::module_fx("tbd", "auto"),
            0x500,
        ),
        ("EW-CORE-047", "a cable that connects nothing", loose, 0x6000),
        (
            "EW-CORE-048",
            "a valve outside its terminal's order code",
            devices::assembly_fx(&[&[0x101]], "assembly"),
            0x102,
        ),
        (
            "EW-CORE-048",
            "the terminal of that valve",
            devices::assembly_fx(&[&[0x101]], "assembly"),
            0x100,
        ),
        (
            "EW-PLC-015",
            "a module of a station without its address",
            open_start,
            plc::M2,
        ),
        (
            "EW-BUS-001",
            "a port without its address",
            bus::line(ports),
            bus::B + 0x20_000,
        ),
        (
            "EW-BUS-001",
            "a port sharing a PROFIBUS address with a fitted port",
            bus::line(dup_ports),
            bus::B + 0x20_000,
        ),
        (
            "EW-BUS-002",
            "a port whose PROFIBUS address is out of range",
            bus_net(
                json!({}),
                json!({}),
                json!({"address": {"value": {"profibus": 126}}}),
                json!({}),
                None,
            ),
            0x1610,
        ),
        (
            "EW-BUS-003",
            "a PROFINET port with an invalid station name",
            bus_net(
                json!({"bus": "profinet"}),
                json!({"bus": "profinet", "role": "controller", "address": {"value": {"profinet": {"name": "plc-1"}}}}),
                json!({"bus": "profinet", "role": "device", "address": {"value": {"profinet": {"name": "BAD_NAME"}}}}),
                json!({"bus": "profinet"}),
                None,
            ),
            0x1610,
        ),
        (
            "EW-BUS-005",
            "a port whose part does not support the net's rate",
            slow_slave,
            0x1610,
        ),
        (
            "EW-BUS-009",
            "a bus cable made for another bus system",
            bus_net(
                json!({}),
                json!({}),
                json!({}),
                json!({}),
                Some(json!({"cable_for": ["profinet"]})),
            ),
            0x1700,
        ),
        (
            "EW-BUS-009",
            "a port mated without a cable to another connector type",
            wrong_connector,
            0x1610,
        ),
        (
            "EW-BUS-010",
            "a port naming another logical net on the same segment",
            bus_net(
                json!({}),
                json!({}),
                json!({"logical_net": us(0x61)}),
                json!({}),
                None,
            ),
            0x1610,
        ),
        ("EW-FL-001", "a valve with open ports", valve(), fluid::V1),
        (
            "EW-FL-001",
            "the terminal of that valve",
            valve(),
            fluid::TERMINAL,
        ),
        (
            "EW-FL-004",
            "the terminal of a spare valve",
            spare,
            fluid::TERMINAL,
        ),
        ("EW-FL-004", "a blanking plate", blank, fluid::V3),
        (
            "EW-FL-008",
            "a valve with open exhausts",
            exhaust,
            fluid_media::V1,
        ),
        (
            "EW-FL-009",
            "a coil fed at another voltage",
            fluid_media::circuit(json!({"voltage": "230"})),
            fluid_media::V1,
        ),
        ("EW-FL-010", "a terminal without air", valve(), fluid::TERMINAL),
        (
            "EW-FL-013",
            "the terminal of a module with empty positions",
            valve(),
            fluid::TERMINAL,
        ),
        ("EW-FL-017", "a sensor that reaches no input", sensor, 0x8301),
        (
            "EW-LAY-001",
            "a device that waits for its place",
            layout::plate(),
            layout::F55,
        ),
        (
            "EW-LAY-006",
            "a device over its neighbour",
            beside(layout::P_MCB, 145.0),
            0x9e0,
        ),
        ("EW-LAY-007", "a device that keeps its side free", airy(), 0x9e0),
        (
            "EW-LAY-007",
            "a device in a neighbour's free side",
            airy(),
            layout::F101,
        ),
        (
            "EW-LAY-010",
            "a device past its rail",
            beside(layout::P_MCB, 600.0),
            0x9e0,
        ),
        (
            "EW-LAY-016",
            "a device between the members of a station",
            between,
            layout::F55,
        ),
        ("EW-LAY-017", "a part without its holes", screwed, 0x9db),
        ("EW-LAY-018", "a cable that no longer leaves", gland, 0x6000),
        (
            "EW-MFG-020",
            "a strip without an end plate",
            layout::plate(),
            layout::STRIP,
        ),
        ("EW-MFG-021", "a bridge without a part", bridged, layout::STRIP),
        (
            "EW-POT-010",
            "a clamp whose second wire goes to a device not fitted",
            clamp(
                json!({"idx": 0, "designation": "1", "clamp_type": "screw", "max_conductors": 1}),
                2,
                json!({}),
            ),
            0x21100,
        ),
        (
            "EW-POT-010",
            "a clamp whose oversized wire goes to a device not fitted",
            clamp(
                json!({"idx": 0, "designation": "1", "clamp_type": "screw", "csa_min": "0.5", "csa_max": "1.5"}),
                1,
                json!({"overrides": {"csa": "2.5"}}),
            ),
            0x21100,
        ),
        (
            "EW-POT-024",
            "a cable behind a breaker with a core below its rating",
            protected_cable(Some("0.75")),
            0x6000,
        ),
        (
            "EW-POT-024",
            "a cable behind a breaker with a core without a cross-section",
            protected_cable(None),
            0x6000,
        ),
        // A wire or a core that is not laid, its cable fitted: nobody makes it, so nothing is said of its size or
        // of the cable it lacks.
        (
            "EW-POT-024",
            "a fitted cable to a device not fitted, with a core below its rating",
            protected_cable(Some("0.75")),
            0x21002,
        ),
        (
            "EW-POT-024",
            "a fitted cable to a device not fitted, with a core without a cross-section",
            protected_cable(None),
            0x21002,
        ),
        (
            "EW-POT-022",
            "a wire below its rating to a device not fitted",
            protected_wire(),
            0x21002,
        ),
        (
            "EW-POT-006",
            "a small PE wire to a device not fitted",
            earthed(),
            0x21003,
        ),
        (
            "EW-POT-006",
            "a PE wire beside a line wire to a device not fitted",
            earthed(),
            0x21002,
        ),
        (
            "EW-MFG-022",
            "a wire of another size than its part, to a device not fitted",
            mismatched(),
            0x21002,
        ),
        (
            "EW-CORE-034",
            "a single wire to a point outside, from a device not fitted",
            outward(),
            0x21001,
        ),
        (
            "EW-CORE-034",
            "the field wires to a device not fitted",
            field(),
            devices::SENSOR,
        ),
        (
            "EW-TERM-003",
            "the strip of a spare terminal wired in the field",
            terminals::spare_fx(1),
            terminals::STRIP,
        ),
    ]
}

/// Each rule speaks while the device is fitted, a reserved one as well, and is silent once it is not.
#[test]
fn a_device_not_fitted_is_asked_for_nothing() {
    let mut wrong = Vec::new();
    for (rule, case, mut fx, device) in cases() {
        for state in ["used", "reserved"] {
            fx.rec_mut(&us(device))["state"] = json!(state);
            if findings_of(&fx.build(), rule).is_empty() {
                wrong.push(format!("{rule}, {case}: silent while it is {state}"));
            }
        }
        fx.rec_mut(&us(device))["state"] = json!("not_fitted");
        for f in findings_of(&fx.build(), rule) {
            wrong.push(format!("{rule}, {case}: {}", f.message()));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Bus rules that run in Release mode or compute a quick fix also ignore devices and cables set Not fitted:
/// EW-BUS-001's next free address does not let an unfitted port consume an address, and EW-BUS-006 counts neither
/// an unfitted cable's length nor an unfitted station.
#[test]
fn bus_rules_skip_not_fitted_devices_and_cables() {
    use ew_checks::{CheckMode, FULL, run};
    use ew_derive::Q;

    let release = |m: &ew_model::Model, rule: &str| -> Vec<ew_checks::Finding> {
        let q = Q::new(m);
        let found: Vec<_> = run(&q, &FULL, CheckMode::Release)
            .findings
            .into_iter()
            .filter(|f| f.rule == rule)
            .collect();
        assert_worded(&found);
        found
    };

    // EW-BUS-001 quick fix & next_free_address: lower-ID port A is Not fitted and TBD, middle port B is fitted and TBD,
    // port C is fitted at address 3. B's quick fix proposes 4 (not 5, because A is not fitted and takes no address);
    // when A holds address 10 while Not fitted, B still gets 4 (not 11).
    let mut ports = bus::consistent();
    ports[0].1 = json!("tbd");
    ports[1].1 = json!("tbd");
    let mut fx = bus::line(ports);
    fx.rec_mut(&us(0x2001 + 0x20_000))["state"] = json!("not_fitted");
    let m = fx.build();
    let f = findings_of(&m, "EW-BUS-001");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(
        f[0].fix.as_ref().map(|x| &x.params["value"]),
        Some(&json!({"value": {"profibus": 4}})),
        "unfitted TBD port must not steal address 4: {:#?}",
        f[0].fix
    );

    let mut ports = bus::consistent();
    ports[0].1 = json!({"value": {"profibus": 10}});
    ports[1].1 = json!("tbd");
    let mut fx = bus::line(ports);
    fx.rec_mut(&us(0x2001 + 0x20_000))["state"] = json!("not_fitted");
    let m = fx.build();
    assert_eq!(
        ew_checks::rules::bus::next_free_address(
            &Q::new(&m),
            ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(bus::B)),
        ),
        Some(4),
        "next_free_address skips an address held by a Not fitted device"
    );

    // EW-BUS-006 (Release mode): a 300 m cable at 1.5 Mbit/s (limit 200 m) warns while fitted and is silent once
    // Not fitted; 33 PROFIBUS stations warn while fitted and are silent once the 33rd is Not fitted.
    let mut fx = Fx::base();
    fx.fndef_with(
        0x550,
        0x551,
        &[
            (0, "A", serde_json::Value::Null),
            (1, "B", serde_json::Value::Null),
        ],
        &json!([]),
        &json!({"contact_kind": "bus_port"}),
    );
    fx.push(
        json!({"$k": "logical_net", "id": us(0x60), "bus": "profibus_dp", "name": "DP", "rate": 1_500_000}),
    );
    fx.push(json!({"$k": "physical_net", "id": us(0x62), "name": "DP", "medium": "copper"}));
    for i in 0..33u32 {
        let n = 0x3000 + u128::from(i) * 0x10;
        fx.device(n, "A", Some(i + 1));
        fx.push(json!({
            "$k": "function", "id": us(n + 1), "device": us(n), "def": us(0x550),
            "bus_port": {
                "interface": "X1", "bus": "profibus_dp", "role": "slave",
                "address": {"value": {"profibus": i + 1}},
                "logical_net": us(0x60), "physical_net": us(0x62),
            },
        }));
        fx.push(json!({
            "$k": "representation", "id": us(n + 0x10_001), "functions": [us(n + 1)],
            "page": us(P1), "symbol": us(0x551), "pos": [i64::from(i) * 8_000_000, 0],
        }));
        if i > 0 {
            let mut kind = json!({"bus": {}});
            if i == 1 {
                fx.device(0x1700, "W", Some(1));
                fx.rec_mut(&us(0x1700))["cable"] = json!({"length": {"manual": 300_000_000_000_i64}});
                kind = json!({"bus": {"cable": us(0x1700)}});
            }
            fx.conn(
                n + 2,
                P1,
                Ep::Cp(n - 0x10 + 1, 1),
                Ep::Cp(n + 1, 0),
                &json!({"kind": kind}),
            );
        }
    }
    let before = release(&fx.build(), "EW-BUS-006");
    let forms = |fs: &[ew_checks::Finding]| -> Vec<String> {
        let mut v: Vec<_> = fs.iter().map(|f| f.discriminator.clone()).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(forms(&before), ["length", "stations"], "{before:#?}");
    // Not fitted, the cable takes its length with it, and the first station, which it alone joins, is on no bus.
    fx.rec_mut(&us(0x1700))["state"] = json!("not_fitted");
    assert!(release(&fx.build(), "EW-BUS-006").is_empty());
    fx.rec_mut(&us(0x1700))["state"] = json!("used");
    fx.rec_mut(&us(0x3000 + 32 * 0x10))["state"] = json!("not_fitted");
    assert_eq!(forms(&release(&fx.build(), "EW-BUS-006")), ["length"]);
}

/// The terminal -X1011:1 (function 0x1000) and the lamps -E101 to -E103 (function `0x1000 + n`, device `0x500 + n`).
fn lamps() -> Fx {
    let mut fx = Fx::base();
    fx.strip(0x400, 1011);
    fx.drawn_terminal(0x500, 0x400, "1", 0x1000, P1, [0, 0]);
    for n in 1..=3 {
        fx.device(0x500 + u128::from(n), "E", Some(100 + n));
        let at = [i64::from(n) * 8_000_000, 0];
        fx.drawn_function(0x1000 + u128::from(n), 0x500 + u128::from(n), P1, at);
    }
    fx
}

/// [`lamps`] with one line: the wires to a junction, chained in the order of `arms` (0 the terminal, `n` lamp `n`).
fn line(arms: &[u128]) -> Fx {
    let mut fx = lamps();
    let conns: Vec<u128> = (0x2001..).take(arms.len()).collect();
    for (conn, arm) in conns.iter().zip(arms) {
        fx.conn(*conn, P1, cp(0x1000 + arm), Ep::J(0x3001), &json!({}));
    }
    fx.junction(0x3001, P1, &conns);
    fx.rec_mut(&us(0x3001))["wiring"] = json!("chain");
    fx
}

/// EW-POT-027: the wires at a point of a device that is not fitted are not laid, so what they joined is cut apart, and
/// Check project says it at that point, naming the ends. A device last on its line cuts nothing, and nor does one that
/// a wire passes.
#[test]
fn ew_pot_027_names_what_a_device_not_fitted_cuts_apart() {
    let found = |fx: &mut Fx, out: &[u128]| {
        for device in out {
            fx.rec_mut(&us(*device))["state"] = json!("not_fitted");
        }
        let f = findings_of(&fx.build(), "EW-POT-027");
        assert_worded(&f);
        f
    };
    let says = |f: &[ew_checks::Finding]| -> Vec<String> {
        let mut said: Vec<String> = f.iter().map(ew_checks::Finding::message).collect();
        said.sort();
        said
    };
    let cut = |at: &str, from: &str, to: &str, then: &str| {
        format!(
            "-1{at} is not fitted, so the wires at -1{at}:1 are not laid and {from} is no longer connected to {to}. \
             Move one wire's end from -1{at} to the fitted point before it{then}"
        )
    };
    let reorder = |at: &str| format!(", or in Junction sequence… put -1{at} last or switch to a star.");
    // A lamp in the middle of a line.
    let mut lamp = line(&[0, 2, 1]);
    assert!(found(&mut lamp, &[]).is_empty());
    let f = found(&mut lamp, &[0x502]);
    assert_eq!(says(&f), [cut("E102", "-1X1011:1", "-1E101:1", &reorder("E102"))]);
    assert_eq!(f[0].severity, ew_checks::Severity::Warning);
    let fix = f[0].fix.as_ref().expect("its junction's order");
    assert_eq!(
        (fix.command.as_str(), &fix.params),
        ("junction.open", &json!({"junction": us(0x3001)}))
    );
    // Last on its line, it cuts nothing.
    assert!(found(&mut line(&[0, 1, 2]), &[0x502]).is_empty());
    // Three wires drawn to its clamp, with no junction to open.
    let mut three = lamps();
    for (conn, other) in [(0x2001, 0x1000), (0x2002, 0x1001), (0x2003, 0x1003)] {
        three.conn(conn, P1, cp(other), cp(0x1002), &json!({}));
    }
    let to = "-1E101:1 and -1E103:1";
    assert_eq!(
        says(&found(&mut three, &[0x502])),
        [cut("E102", "-1X1011:1", to, ".")]
    );
    // Two in a row: the line is cut at each.
    let f = found(&mut line(&[0, 2, 3, 1]), &[0x502, 0x503]);
    assert_eq!(
        says(&f),
        ["E102", "E103"].map(|at| cut(at, "-1X1011:1", "-1E101:1", &reorder(at)))
    );
    // A wire from the terminal's other side to the far lamp joins the two ends again.
    let mut past = line(&[0, 2, 1]);
    past.conn(0x2009, P1, Ep::Cp(0x1000, 1), cp(0x1001), &json!({}));
    let f = found(&mut past, &[0x502]);
    assert!(f.is_empty(), "{:?}", says(&f));
    // A core of a cable beside a wire; the core of a cable that is not fitted brings nothing to the clamp.
    let mut core = lamps();
    core.cable(0x6000, 1);
    core.push(json!({"$k": "conductor", "id": us(0x6001), "cable": us(0x6000), "core": "1"}));
    core.conn(0x2001, P1, cp(0x1000), cp(0x1002), &json!({}));
    let kind = json!({"kind": {"core": us(0x6001)}});
    core.conn(0x2002, P1, cp(0x1002), cp(0x1001), &kind);
    let f = found(&mut core, &[0x502]);
    assert_eq!(says(&f), [cut("E102", "-1X1011:1", "-1E101:1", ".")]);
    assert!(found(&mut core, &[0x6000]).is_empty());
    // A star junction whose hub is not fitted warns with its junction fix; moving the fitted terminal to the hub clears it.
    let mut star = line(&[2, 0, 1]);
    star.rec_mut(&us(0x3001))["wiring"] = json!("star");
    let f = found(&mut star, &[0x502]);
    assert_eq!(f.len(), 1, "{:?}", says(&f));
    assert!(f[0].fix.is_some());
    let mut star_ok = line(&[0, 1, 2]);
    star_ok.rec_mut(&us(0x3001))["wiring"] = json!("star");
    assert!(found(&mut star_ok, &[0x502]).is_empty());
}
