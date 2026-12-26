// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-FL-031 and EW-FL-032 (doc 11 §2.8 rules 22 and 23) on parts a person made: every form of an end that does not go
//! together with what it meets, and the one question about a flow control whose part does not say how it connects.

use crate::common;

use common::{Ep, Fx, P1};
use common::{dutch, findings_of, us};
use serde_json::{Value, json};

const VALVE: (u128, u128) = (0x540, 0x541);
const CYL: (u128, u128) = (0x542, 0x543);
const FLOW: (u128, u128) = (0x544, 0x545);
const GAUGE: (u128, u128) = (0x546, 0x547);
const VALVE_PART: u128 = 0x650;
const CYL_PART: u128 = 0x651;
const FLOW_PART: u128 = 0x652;
const GAUGE_PART: u128 = 0x653;
const FITTING_PART: u128 = 0x654;
const INNER_PART: u128 = 0x655;

const Q1: u128 = 0x7101;
const M1: u128 = 0x7102;
const R1: u128 = 0x7103;
const P: u128 = 0x7104;

fn mm(n: i64) -> i64 {
    n * 1_000_000
}

fn port(name: &str, connection: Option<&str>, size: Value) -> Value {
    let mut p = json!({"designation": name});
    for (k, v) in size.as_object().expect("a size") {
        p[k] = v.clone();
    }
    if let Some(c) = connection {
        p["connection"] = json!(c);
    }
    p
}

/// The valve's port 4, the cylinder's A and the flow control's two ports.
struct Ports {
    valve: Value,
    cylinder: Value,
    flow: [Value; 2],
}

fn ports() -> Ports {
    let g = |t: &str| json!({"thread": t});
    Ports {
        valve: port("4", None, g("G1/8")),
        cylinder: port("A", None, g("G1/8")),
        flow: [
            port("1", None, json!({"push_in_od": mm(6)})),
            port("2", Some("external_thread"), g("G1/8")),
        ],
    }
}

/// An own valve -1Q1, an own cylinder -1M1, an own flow control -1R1 between them, its port `at_cylinder` (CP index) at
/// the cylinder's A, and an own gauge -1P1 with an external thread, drawn on its own.
fn circuit(p: &Ports, at_cylinder: u16) -> Fx {
    let mut fx = Fx::base();
    let fluid = |role: &str| json!({"discipline": "pneumatic", "port_role": role});
    let path = |from: u16, to: u16| json!({"flow": {"from": from, "to": to}});
    fx.fndef_with(
        VALVE.0,
        VALVE.1,
        &[(0, "1", fluid("supply1")), (1, "4", fluid("working4"))],
        &json!([]),
        &json!({"contact_kind": "valve", "valve_model": {"sections": [{"positions": [
            {"label": "0", "paths": [path(0, 1)]}]}]}}),
    );
    fx.fndef_with(
        CYL.0,
        CYL.1,
        &[(0, "A", fluid("consumer")), (1, "B", fluid("consumer"))],
        &json!([]),
        &json!({"category": ["CylinderFluid", "Fluid", "Test"]}),
    );
    fx.fndef_with(
        FLOW.0,
        FLOW.1,
        &[(0, "1", fluid("generic")), (1, "2", fluid("generic"))],
        &json!([]),
        &json!({"category": ["FlowControl", "OneWay", "Test"]}),
    );
    fx.fndef_with(
        GAUGE.0,
        GAUGE.1,
        &[(0, "1", fluid("generic"))],
        &json!([]),
        &json!({"category": ["Own", "Gauge", "Test"]}),
    );
    let part = |data: Value| json!({"sections": {"fluid": data}});
    fx.part(VALVE_PART, "OWN-VLV", &part(json!({"ports": [p.valve]})));
    fx.part(
        CYL_PART,
        "OWN-CYL",
        &part(json!({"ports": [p.cylinder], "cylinder": {"piston": mm(32), "stroke": mm(100)}})),
    );
    fx.part(FLOW_PART, "OWN-FCV-7", &part(json!({"ports": p.flow})));
    fx.part(
        GAUGE_PART,
        "OWN-GAU",
        &part(json!({"ports": [port("1", Some("external_thread"), json!({"thread": "G1/8"}))]})),
    );
    fx.part(
        FITTING_PART,
        "OWN-FIT",
        &part(json!({"fitting": {"port_thread": "G1/8", "tube_od": mm(6)}})),
    );
    fx.part(
        INNER_PART,
        "OWN-FIT-I",
        &part(json!({"fitting": {"connection": "internal_thread", "port_thread": "G1/8", "tube_od": mm(6)}})),
    );
    for (n, letter, def, part) in [
        (Q1, "Q", VALVE, VALVE_PART),
        (M1, "M", CYL, CYL_PART),
        (R1, "R", FLOW, FLOW_PART),
        (P, "P", GAUGE, GAUGE_PART),
    ] {
        fx.device(n, letter, Some(1));
        fx.push(json!({"$k": "function", "id": us(n + 0x100), "device": us(n), "def": us(def.0)}));
        fx.push(json!({
            "$k": "representation", "id": us(n + 0x200), "functions": [us(n + 0x100)], "page": us(P1),
            "symbol": us(def.1), "pos": [mm(40), mm(40)],
        }));
        fx.with_parts(n, &[part]);
    }
    line(&mut fx, 0x4001, (Q1, 1), (R1, 1 - at_cylinder), json!({}));
    line(&mut fx, 0x4002, (R1, at_cylinder), (M1, 0), json!({}));
    // The gauge stands in the valve's supply port, so that it asks nothing.
    line(&mut fx, 0x4003, (P, 0), (Q1, 0), json!({}));
    fx
}

fn line(fx: &mut Fx, n: u128, a: (u128, u16), b: (u128, u16), fluid: Value) {
    fx.conn(
        n,
        P1,
        Ep::Cp(a.0 + 0x100, a.1),
        Ep::Cp(b.0 + 0x100, b.1),
        &json!({"kind": {"fluid": fluid}}),
    );
}

fn messages(fx: &Fx, rule: &str) -> Vec<String> {
    let mut out: Vec<String> = (findings_of(&fx.build(), rule).into_iter())
        .map(|f| f.message())
        .collect();
    out.sort();
    out
}

const NONE: [&str; 0] = [];

/// The flow control in the cylinder's port is what its part says: nothing to say. The same circuit of parts that say
/// nothing has no finding either, whatever does not fit, and asks once about the flow control.
#[test]
fn a_joint_that_fits_and_parts_that_say_nothing_have_no_finding() {
    let fits = circuit(&ports(), 1);
    assert_eq!(messages(&fits, "EW-FL-031"), NONE);
    assert_eq!(messages(&fits, "EW-FL-032"), NONE);
    let mut silent = ports();
    silent.flow[1] = port("2", None, json!({"thread": "G1/4"}));
    let fx = circuit(&silent, 1);
    assert_eq!(messages(&fx, "EW-FL-031"), NONE);
    assert_eq!(
        messages(&fx, "EW-FL-032"),
        [
            "OWN-FCV-7 (-1R1) is counted as a part in the line, with a tube and a fitting at both ports. If it screws into the cylinder, choose External thread for that port in Parts. Otherwise, choose Internal thread."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-032"),
        [
            "OWN-FCV-7 (-1R1) telt als een onderdeel in de leiding, met een slang en een koppeling aan beide poorten. Wordt het in de cilinder geschroefd, kies dan in Artikelen Buitendraad voor die poort. Kies anders Binnendraad."
        ]
    );
    let f = &findings_of(&fx.build(), "EW-FL-032")[0];
    let lack = f.part_lack.expect("it leads to the part");
    assert_eq!(lack.field, "sections.fluid.ports[].connection");
    // Either answer ends it.
    silent.flow[1] = port("2", Some("internal_thread"), json!({"thread": "G1/4"}));
    assert_eq!(messages(&circuit(&silent, 1), "EW-FL-032"), NONE);
    // A port at the cylinder without a thread is no question of threads.
    silent.flow[1] = port("2", None, json!({"push_in_od": mm(6)}));
    assert_eq!(messages(&circuit(&silent, 1), "EW-FL-032"), NONE);
}

/// Rule 22, the forms at a joint: two threads, a push-in port, and the wrong way round, which is said before the
/// others.
#[test]
fn a_joint_that_does_not_fit_is_said_once() {
    let mut p = ports();
    p.cylinder = port("A", None, json!({"thread": "G1/4"}));
    let fx = circuit(&p, 1);
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        ["Port 2 of -1R1 (G1/8) does not fit port A of -1M1 (G1/4). The threads are different."]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-031"),
        ["Poort 2 van -1R1 (G1/8) past niet in poort A van -1M1 (G1/4). De schroefdraad verschilt."]
    );
    // The case of a thread is no difference.
    p.cylinder = port("A", None, json!({"thread": "g1/8"}));
    assert_eq!(messages(&circuit(&p, 1), "EW-FL-031"), NONE);
    p.cylinder = port("A", None, json!({"push_in_od": mm(6)}));
    assert_eq!(
        messages(&circuit(&p, 1), "EW-FL-031"),
        [
            "Port 2 of -1R1 has an external thread, but port A of -1M1 is a push-in for a tube. They do not fit together."
        ]
    );
    // A size that is not given says nothing.
    p.cylinder = port("A", None, json!({}));
    assert_eq!(messages(&circuit(&p, 1), "EW-FL-031"), NONE);

    let mut p = ports();
    p.valve = port("4", None, json!({"push_in_od": mm(6)}));
    let fx = circuit(&p, 0);
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        [
            "-1R1 is screwed into port 4 of -1Q1, away from the cylinder. Use Turn it round to screw it into port A of -1M1."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-031"),
        [
            "-1R1 is in poort 4 van -1Q1 geschroefd, weg van de cilinder. Kies Omdraaien om het in poort A van -1M1 te schroeven."
        ]
    );
}

/// Rule 22, the forms of a line that is no joint: two studs, an end at a tube (its fix, and silent once the end has a
/// fitting), and an end connected to nothing.
#[test]
fn an_end_that_goes_in_and_meets_no_port_is_said() {
    let mut p = ports();
    p.cylinder = port("A", Some("external_thread"), json!({"thread": "G1/8"}));
    let fx = circuit(&p, 1);
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        [
            "Port 2 of -1R1 and port A of -1M1 both have an external thread: neither screws into the other. Turn one round, \
          or choose another part."
        ]
    );
    let typed = |fluid: Value, number: Value| {
        let mut fx = circuit(&ports(), 1);
        let line = fx.rec_mut(&us(0x4002));
        line["kind"]["fluid"] = fluid;
        line["number"] = number;
        fx
    };
    // The same with a tube of its own at the valve.
    let mut fx = circuit(&ports(), 0);
    fx.rec_mut(&us(0x4001))["kind"]["fluid"] = json!({"length": {"manual": mm(300)}});
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        [
            "Port 2 of -1R1 must be screwed into a port, but is at port 4 of -1Q1, away from the cylinder. Use Turn it round to screw it into port A of -1M1."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-031"),
        [
            "Poort 2 van -1R1 moet in een poort worden geschroefd, maar zit aan poort 4 van -1Q1, weg van de cilinder. Kies Omdraaien om het in poort A van -1M1 te schroeven."
        ]
    );
    let own = || json!({"frozen": "201.12"});
    let fx = typed(json!({"length": {"manual": mm(300)}}), own());
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        [
            "Port 2 of -1R1 screws into a port, but tube 201.12 is drawn at it. Use Screw it in, or choose a fitting for that end."
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-031"),
        [
            "Poort 2 van -1R1 gaat in een poort, maar slang 201.12 is erop getekend. Kies Inschroeven, of kies voor dat einde een koppeling die erop past."
        ]
    );
    let fix = findings_of(&fx.build(), "EW-FL-031")[0]
        .fix
        .clone()
        .expect("Screw it in");
    assert_eq!(fix.command, "fluid.tube.screw_in");
    assert_eq!(fix.params, json!({"lines": [us(0x4002)]}));
    let tube = messages(&fx, "EW-FL-031");
    // A fitting with an internal thread goes on that end. One that does not, set before the part said what it is, hides
    // nothing and is named itself, with the fix that takes it off.
    let fitted = |part: u128| json!({"length": {"manual": mm(300)}, "fitting_a": {"copy": us(part)}});
    assert_eq!(messages(&typed(fitted(INNER_PART), own()), "EW-FL-031"), NONE);
    let fx = typed(fitted(FITTING_PART), own());
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        [
            "Fitting OWN-FIT does not go on port 2 of -1R1: the fitting has an external thread and the port has an external thread. Remove the fitting and use Propose fittings… to choose one with an internal thread.",
            &tube[0],
        ]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-031")[0],
        "Koppeling OWN-FIT past niet op poort 2 van -1R1: de koppeling heeft een buitendraad en de poort heeft een buitendraad. Verwijder de koppeling en kies met Koppelingen voorstellen… een koppeling met een binnendraad."
    );
    let off = findings_of(&fx.build(), "EW-FL-031");
    let off = (off.iter().filter_map(|f| f.fix.clone())).find(|f| f.command == "fields.set");
    assert_eq!(
        off.expect("Take the fitting off").params,
        json!({"kind": "connection", "path": "fitting_a", "targets": [us(0x4002)], "value": null})
    );

    let mut fx = circuit(&ports(), 1);
    line(&mut fx, 0x4004, (Q1, 1), (M1, 1), json!({}));
    let drawn = |c: &Value| c["id"] == json!(us(0x4003));
    fx.records.retain(|r| !drawn(r));
    assert_eq!(
        messages(&fx, "EW-FL-031"),
        ["Port 1 of -1P1 must be screwed into a port, but is not connected."]
    );
    assert_eq!(
        dutch(&fx.build(), "EW-FL-031"),
        ["Poort 1 van -1P1 gaat in een poort, maar is nergens op aangesloten."]
    );
}
