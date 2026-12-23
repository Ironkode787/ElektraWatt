// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the check says of a supply (doc 08 §14.5, §14.6): EW-POT-023 for a breaker or a power supply no supply reaches,
//! EW-CORE-086 for a supply without a voltage, EW-FL-009 at the feeding side of a coil alone; and the voltage a
//! potential takes from the output of a power supply of one's own.

use crate::common;

use common::{Ep, FNDEF_IP, Fx, P1, dev_key, dutch, findings_of, targets, us};
use ew_checks::Severity;
use ew_derive::{FedFrom, PotentialAttrsOf, Q, UnfedDevices, fed_from, potential_id_at};
use ew_ids::{Id, Uuid};
use ew_model::{EndpointKey, Model};
use ew_schema::AcDc;
use serde_json::{Value, json};

const MCB: (u128, u128) = (0x560, 0x561);
const PSU: (u128, u128) = (0x562, 0x563);
const CARD: (u128, u128) = (0x564, 0x565);
const COIL: (u128, u128) = (0x566, 0x567);
const TWO_VOLTS: (u128, u128) = (0x568, 0x569);
const OWN_PSU: u128 = 0x670;
const RELAY: u128 = 0x671;

/// A breaker of one pole, a power supply (L, N, PE in; +, − out), a PLC output card (Q, M) and a coil (A1, A2); a power
/// supply part of a person's own with the output voltage 24 V, and a relay part with a coil for `coil` V.
fn base(coil: &str) -> Fx {
    let mut fx = Fx::base();
    let none = Value::Null;
    fx.fndef_with(
        MCB.0,
        MCB.1,
        &[(0, "1", none.clone()), (1, "2", none.clone())],
        &json!([{"a": 0, "b": 1, "kind": {"pass_through": {"opens": true}}}]),
        &json!({"category": ["ProtectionOvercurrent", "MCB", "1P"]}),
    );
    let role = |r: &str, out: bool| json!({"potential_role": r, "source_output": out});
    fx.fndef_with(
        PSU.0,
        PSU.1,
        &[
            (0, "L", role("l", false)),
            (1, "N", role("n", false)),
            (2, "PE", role("pe", false)),
            (3, "+", role("l_plus", true)),
            (4, "-", role("m", true)),
        ],
        &json!([]),
        &json!({"contact_kind": "black_box"}),
    );
    fx.fndef_with(
        TWO_VOLTS.0,
        TWO_VOLTS.1,
        &[
            (0, "+24V", role("l_plus", true)),
            (1, "+12V", role("l_plus", true)),
            (2, "0V", role("m", true)),
            (3, "AUX", role("l_plus", true)),
        ],
        &json!([]),
        &json!({"contact_kind": "black_box"}),
    );
    fx.fndef_with(
        CARD.0,
        CARD.1,
        &[(0, "Q0", none.clone()), (1, "M", role("m", false))],
        &json!([]),
        &json!({"contact_kind": "black_box"}),
    );
    fx.fndef_with(
        COIL.0,
        COIL.1,
        &[(0, "A1", none.clone()), (1, "A2", none)],
        &json!([]),
        &json!({"contact_kind": "coil"}),
    );
    let volts = |key: &str, v: &str| json!({"tech_data": [{"key": key, "value": {"value": v, "unit": "V"}}]});
    fx.part(OWN_PSU, "MY-PSU", &volts("output_voltage", "24"));
    fx.part(RELAY, "MY-RELAY", &volts("coil_voltage", coil));
    fx
}

/// A supply mark `n` named `name`: an interruption point with an origin.
fn mark(fx: &mut Fx, n: u128, name: &str) {
    fx.ip(n, P1, name, "target");
    if !fx.has(&us(0x950)) {
        fx.push(json!({"$k": "external_ref", "id": us(0x950), "device": "X0"}));
    }
    fx.rec_mut(&us(n))["kind"]["ip"]["external"] = json!(us(0x950));
    assert_eq!(fx.rec_mut(&us(n))["def"], json!(us(FNDEF_IP)));
}

fn wire(fx: &mut Fx, n: u128, a: Ep, b: Ep) {
    fx.conn(n, P1, a, b, &Value::Null);
}

/// The potential at CP `idx` of the function `f`.
fn potential(q: &Q, f: u128, idx: u16) -> ew_derive::PotentialId {
    potential_id_at(q, EndpointKey::Cp(Id::from_uuid(Uuid::from_u128(f)), idx)).expect("a potential")
}

/// The voltage (in V) and the AC or DC of the potential at CP `idx` of `f`.
fn voltage(m: &Model, f: u128, idx: u16) -> (Option<String>, Option<AcDc>) {
    let q = Q::new(m);
    let a = q.get::<PotentialAttrsOf>(potential(&q, f, idx));
    (
        a.voltage.as_ref().map(|v| v.value.to_string()),
        a.env.as_ref().and_then(|e| e.value.ac_dc.clone()),
    )
}

/// The breaker 0x1001 wired to a load, a supply mark on its input with `fed`.
fn breaker(fed: bool) -> Fx {
    let mut fx = base("24");
    fx.func_of(0x1001, MCB.0, MCB.1, P1);
    fx.func(0x1002, P1);
    wire(&mut fx, 0x2001, Ep::Cp(0x1001, 1), Ep::Cp(0x1002, 0));
    if fed {
        mark(&mut fx, 0x1101, "L1");
        wire(&mut fx, 0x2002, Ep::Cp(0x1101, 0), Ep::Cp(0x1001, 0));
    }
    fx
}

/// EW-POT-023 names the breaker from its first wire on and goes when a supply mark reaches it; a breaker without a
/// wire, and the wire of a PLC output, say nothing.
#[test]
fn a_breaker_no_supply_reaches_is_reported_until_a_mark_does() {
    let m = breaker(false).build();
    let f = findings_of(&m, "EW-POT-023");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(targets(&f[0]), vec![dev_key(0x2_1001)]);
    assert_eq!(
        f[0].message(),
        "No supply reaches -1K4097. Its rating sizes no wire and the voltage there is not judged. Say what comes in \
         with Supply comes in here… at the terminals that feed it."
    );
    assert_eq!(
        dutch(&m, "EW-POT-023"),
        [
            "Geen voeding bereikt -1K4097. De nominale stroom ervan bepaalt geen draaddoorsnede en de spanning daar wordt niet \
          beoordeeld. Geef op wat er binnenkomt met Voeding komt hier binnen… op de klemmen die het voeden."
        ]
    );
    assert!(findings_of(&breaker(true).build(), "EW-POT-023").is_empty());

    let mut alone = base("24");
    alone.func_of(0x1001, MCB.0, MCB.1, P1);
    assert!(
        findings_of(&alone.build(), "EW-POT-023").is_empty(),
        "no wire yet"
    );

    let mut card = base("24");
    card.func_of(0x1001, CARD.0, CARD.1, P1);
    card.func(0x1002, P1);
    wire(&mut card, 0x2001, Ep::Cp(0x1001, 0), Ep::Cp(0x1002, 0));
    assert!(
        findings_of(&card.build(), "EW-POT-023").is_empty(),
        "a PLC output"
    );
}

/// A power supply is unfed while only its output or its earth is wired to something, and names what feeds each side
/// once its input is.
#[test]
fn a_power_supply_is_fed_by_its_input_not_by_its_earth_or_its_output() {
    let mut fx = base("24");
    fx.func_of(0x1001, PSU.0, PSU.1, P1);
    fx.func(0x1002, P1);
    wire(&mut fx, 0x2001, Ep::Cp(0x1001, 3), Ep::Cp(0x1002, 0));
    mark(&mut fx, 0x1101, "PE");
    wire(&mut fx, 0x2002, Ep::Cp(0x1101, 0), Ep::Cp(0x1001, 2));
    let unfed = |fx: &Fx| Q::new(&fx.build()).get::<UnfedDevices>(()).len();
    assert_eq!(unfed(&fx), 1, "the protective conductor feeds nothing");

    mark(&mut fx, 0x1102, "L1");
    fx.func_of(0x1003, MCB.0, MCB.1, P1);
    wire(&mut fx, 0x2003, Ep::Cp(0x1102, 0), Ep::Cp(0x1003, 0));
    wire(&mut fx, 0x2004, Ep::Cp(0x1003, 1), Ep::Cp(0x1001, 0));
    assert_eq!(unfed(&fx), 0);

    let m = fx.build();
    let q = Q::new(&m);
    let from = |f: u128, idx: u16| fed_from(&q, potential(&q, f, idx));
    let id = |n: u128| Id::from_uuid(Uuid::from_u128(n));
    assert_eq!(from(0x1102, 0), Some(FedFrom::Marks(vec![id(0x1102)])));
    assert_eq!(
        from(0x1003, 1),
        Some(FedFrom::Through {
            from: potential(&q, 0x1102, 0),
            via: id(0x1003),
        })
    );
    assert!(matches!(from(0x1001, 3), Some(FedFrom::Output(cp)) if cp.function == id(0x1001)));
    fx.func(0x1004, P1);
    fx.func(0x1005, P1);
    wire(&mut fx, 0x2005, Ep::Cp(0x1004, 0), Ep::Cp(0x1005, 0));
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(fed_from(&q, potential(&q, 0x1004, 0)), None);
}

/// A power supply of one's own whose Output voltage is filled gives its + and its 0 V 24 V DC without a definition; a
/// definition of 48 V wins, and the device's own value wins over its part's.
#[test]
fn a_power_supply_s_output_voltage_reaches_its_potentials_below_a_definition() {
    let mut fx = base("24");
    fx.func_of(0x1001, PSU.0, PSU.1, P1);
    fx.with_parts(0x2_1001, &[OWN_PSU]);
    fx.func(0x1002, P1);
    wire(&mut fx, 0x2001, Ep::Cp(0x1001, 3), Ep::Cp(0x1002, 0));
    wire(&mut fx, 0x2002, Ep::Cp(0x1001, 4), Ep::Cp(0x1002, 1));
    fx.func(0x1003, P1);
    wire(&mut fx, 0x2003, Ep::Cp(0x1001, 0), Ep::Cp(0x1003, 0));
    let dc = |v: &str| (Some(v.to_owned()), Some(AcDc::Dc));
    let m = fx.build();
    assert_eq!(voltage(&m, 0x1001, 3), dc("24"));
    assert_eq!(voltage(&m, 0x1001, 4), dc("24"));
    assert_eq!(voltage(&m, 0x1001, 0), (None, None), "its input is no output");

    fx.rec_mut(&us(0x2_1001))["tech_data"] =
        json!([{"key": "output_voltage", "value": {"value": "12", "unit": "V"}}]);
    assert_eq!(voltage(&fx.build(), 0x1001, 3), dc("12"));

    fx.def(0x3001, Ep::Cp(0x1002, 0), &json!({"voltage": "48"}));
    let m = fx.build();
    assert_eq!(voltage(&m, 0x1001, 3), dc("48"));
    assert_eq!(voltage(&m, 0x1001, 4), dc("12"));
}

/// An output whose name states a voltage has that one, whatever the supply's one Output voltage says: a 12 V coil on
/// "+12V" is right and a 24 V coil there is not. An output whose name states none takes the supply's, and so does its
/// 0 V.
#[test]
fn an_output_named_by_its_voltage_has_that_voltage() {
    let on = |coil: &str, output: u16| {
        let mut fx = base(coil);
        fx.func_of(0x1001, TWO_VOLTS.0, TWO_VOLTS.1, P1);
        fx.with_parts(0x2_1001, &[OWN_PSU]);
        fx.func_of(0x1002, COIL.0, COIL.1, P1);
        fx.with_parts(0x2_1002, &[RELAY]);
        wire(&mut fx, 0x2001, Ep::Cp(0x1001, output), Ep::Cp(0x1002, 0));
        wire(&mut fx, 0x2002, Ep::Cp(0x1001, 2), Ep::Cp(0x1002, 1));
        let m = fx.build();
        let said: Vec<String> = findings_of(&m, "EW-FL-009").iter().map(|f| f.message()).collect();
        (voltage(&m, 0x1001, output), voltage(&m, 0x1001, 2), said)
    };
    let dc = |v: &str| (Some(v.to_owned()), Some(AcDc::Dc));
    let none = Vec::<String>::new();
    assert_eq!(on("24", 0), (dc("24"), dc("24"), none.clone()));
    assert_eq!(on("12", 1), (dc("12"), dc("24"), none.clone()));
    assert_eq!(on("24", 3), (dc("24"), dc("24"), none));
    assert_eq!(
        on("24", 1).2,
        ["-1K4098: the coil is for 24 V, but -1K4098:A1 (12 V DC) feeds it."]
    );
}

/// EW-FL-009 of a relay for `coil` V, its A1 on a potential of `feed` through a contact and its A2 on one of `back`.
fn coil(coil: &str, feed: Value, back: Value) -> Vec<String> {
    let mut fx = base(coil);
    fx.func_of(0x1001, COIL.0, COIL.1, P1);
    fx.with_parts(0x2_1001, &[RELAY]);
    fx.pass(0x1002, P1);
    fx.func(0x1003, P1);
    mark(&mut fx, 0x1101, "feed");
    wire(&mut fx, 0x2001, Ep::Cp(0x1101, 0), Ep::Cp(0x1002, 0));
    wire(&mut fx, 0x2002, Ep::Cp(0x1002, 1), Ep::Cp(0x1001, 0));
    wire(&mut fx, 0x2003, Ep::Cp(0x1003, 0), Ep::Cp(0x1001, 1));
    fx.def(0x3001, Ep::Cp(0x1101, 0), &feed);
    fx.def(0x3002, Ep::Cp(0x1003, 0), &back);
    findings_of(&fx.build(), "EW-FL-009")
        .iter()
        .map(|f| f.message())
        .collect()
}

/// EW-FL-009 judges the feeding side alone, behind a contact too: a return's voltage is never compared, whatever it
/// states; a phase's is the one between the phases, so a coil to N fits it or it over √3 and a coil between two phases
/// it or it times √3.
#[test]
fn a_coil_is_judged_by_what_feeds_it_and_never_by_its_return() {
    let dc = |t: &str, v: &str| json!({"ptype": t, "voltage": v, "env": {"ac_dc": "dc"}});
    let ac = |t: &str, v: &str| json!({"ptype": t, "voltage": v, "env": {"ac_dc": "ac"}});
    let none = Vec::<String>::new();
    assert_eq!(coil("24", dc("l_plus", "24"), dc("m", "0")), none);
    assert_eq!(
        coil("24", ac("l", "230"), ac("n", "230")),
        ["-1K4097: the coil is for 24 V, but -1K4097:A1 (230 V AC) feeds it."]
    );
    // A coil to N, the phase's voltage typed between the phases or to N.
    assert_eq!(coil("230", ac("l1", "400"), json!({"ptype": "n"})), none);
    assert_eq!(coil("230", ac("l1", "230"), json!({"ptype": "n"})), none);
    assert_eq!(coil("400", ac("l1", "400"), json!({"ptype": "n"})), none);
    // A coil between two phases.
    assert_eq!(coil("400", ac("l1", "400"), ac("l2", "400")), none);
    assert_eq!(coil("400", ac("l1", "230"), ac("l2", "230")), none);
    assert_eq!(coil("230", ac("l1", "400"), ac("l2", "400")).len(), 1);
}

/// EW-CORE-086 names the first three potentials that come in without a voltage, a return never, and targets the first;
/// a potential behind them and one with a voltage are not named.
#[test]
fn a_supply_without_a_voltage_is_named_and_a_return_is_not() {
    let mut fx = base("24");
    for (i, (name, ptype)) in [
        ("L1", "l1"),
        ("L2", "l2"),
        ("L3", "l3"),
        ("L4", "l"),
        ("N", "n"),
        ("24V", "l_plus"),
    ]
    .into_iter()
    .enumerate()
    {
        let i = i as u128;
        mark(&mut fx, 0x1101 + i, name);
        fx.func(0x1201 + i, P1);
        wire(&mut fx, 0x2001 + i, Ep::Cp(0x1101 + i, 0), Ep::Cp(0x1201 + i, 0));
        let mut def = json!({"name": name, "ptype": ptype});
        if name == "24V" {
            def["voltage"] = json!("24");
        }
        fx.def(0x3001 + i, Ep::Cp(0x1101 + i, 0), &def);
    }
    let m = fx.build();
    let f = findings_of(&m, "EW-CORE-086");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(targets(&f[0]).len(), 1);
    assert_eq!(targets(&f[0])[0].1, common::uid(0x3001));
    let text = f[0].message();
    assert!(
        text.starts_with(
            "L1, L2, L3 and 1 more have no voltage, so the check does not judge the project for Coil voltage (EW-FL-009)"
        ) && text.ends_with("Type it at Voltage in the potential's Properties."),
        "{text}"
    );
    assert!(dutch(&m, "EW-CORE-086")[0].starts_with("L1, L2, L3 en nog 1 hebben geen spanning, dus"));
}
