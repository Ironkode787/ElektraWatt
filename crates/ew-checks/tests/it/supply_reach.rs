// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the check says of a supply (doc 08 §14.5, §14.6): EW-POT-023 for a breaker or a power supply no supply reaches,
//! EW-CORE-086 for a supply without a voltage, EW-FL-009 at the feeding side of a coil alone; and the voltage a
//! potential takes from the output of a power supply of one's own.

use crate::common;

use common::{Ep, FNDEF_IP, Fx, P1, dev_key, dutch, findings_of, targets, us};
use ew_checks::Severity;
use ew_derive::{CpRef, FedFrom, Feed, PotentialAttrsOf, Q, UnfedDevices, fed_from, potential_id_at};
use ew_ids::{Id, Uuid};
use ew_model::{EndpointKey, Model};
use ew_schema::{AcDc, PotentialType};
use serde_json::{Value, json};

const MCB: (u128, u128) = (0x560, 0x561);
const PSU: (u128, u128) = (0x562, 0x563);
const CARD: (u128, u128) = (0x564, 0x565);
const COIL: (u128, u128) = (0x566, 0x567);
const TWO_VOLTS: (u128, u128) = (0x568, 0x569);
const OWN_PSU: u128 = 0x670;
const RELAY: u128 = 0x671;
const OWN_BOX: u128 = 0x672;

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

/// EW-POT-025 names a fed breaker without a rated current with the wire behind it, in both languages: one without a part
/// asks for a part, one whose part does not state it for the value.
#[test]
fn a_fed_breaker_without_a_rated_current_is_named_with_the_wires_behind_it() {
    let named = |m: &Model| {
        let own = |f: &ew_checks::Finding| f.discriminator.starts_with("protection:");
        let found: Vec<_> = findings_of(m, "EW-POT-025").into_iter().filter(own).collect();
        assert_eq!(found.len(), 1, "{found:#?}");
        (
            found[0].message(),
            ew_checks::messages::render(&found[0], "nl-NL"),
        )
    };
    let (en, nl) = named(&breaker(true).build());
    assert!(en.starts_with("-1K4097 has no rated current: wire "), "{en}");
    assert!(
        en.ends_with(
            "behind it is not sized by it. Choose a part for -1K4097 that states its Rated current."
        ),
        "{en}"
    );
    assert!(
        nl.starts_with("-1K4097 heeft geen nominale stroom: de doorsnede van draad "),
        "{nl}"
    );
    assert!(
        nl.ends_with("Kies voor -1K4097 een artikel dat zijn Nominale stroom vermeldt."),
        "{nl}"
    );

    let mut fx = breaker(true);
    fx.part(0x673, "MY-MCB", &json!({}));
    fx.rec_mut(&us(0x2_1001))["parts"] = json!([{"part": {"copy": us(0x673)}, "qty": "1"}]);
    let (en, nl) = named(&fx.build());
    assert!(
        en.ends_with("Type the Rated current of -1K4097 at its part in Parts, or in its Properties."),
        "{en}"
    );
    assert!(
        nl.ends_with("Vul de Nominale stroom van -1K4097 in, bij Artikelen of in de eigenschappen."),
        "{nl}"
    );
}

/// A fed breaker whose part states its Rated current in mA (e.g. 500 mA) sizes the wires behind it as 0.5 A and is not
/// flagged as unrated by EW-POT-025.
#[test]
fn a_breaker_stated_in_milliamperes_sizes_its_wires_and_passes_ew_pot_025() {
    let mut fx = breaker(true);
    fx.part(
        0x674,
        "MY-FUSE-MA",
        &json!({"tech_data": [{"key": "rated_current", "value": {"value": "500", "unit": "mA"}}]}),
    );
    fx.rec_mut(&us(0x2_1001))["parts"] = json!([{"part": {"copy": us(0x674)}, "qty": "1"}]);
    let m = fx.build();
    let q = Q::new(&m);
    let behind = ew_derive::protected(&q, potential(&q, 0x1001, 1));
    assert!(behind.unrated.is_empty(), "{behind:?}");
    assert_eq!(
        behind.rating.map(|r| r.current),
        Some(ew_units::Dec3(500)),
        "{behind:?}"
    );
    let own = |f: &ew_checks::Finding| f.discriminator.starts_with("protection:");
    let found: Vec<_> = findings_of(&m, "EW-POT-025").into_iter().filter(own).collect();
    assert!(found.is_empty(), "{found:#?}");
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
    assert_eq!(
        from(0x1102, 0),
        Some(FedFrom::Feeds(vec![Feed::Mark(id(0x1102))]))
    );
    assert_eq!(
        from(0x1003, 1),
        Some(FedFrom::Through {
            from: potential(&q, 0x1102, 0),
            via: id(0x1003),
        })
    );
    assert_eq!(
        from(0x1001, 3),
        Some(FedFrom::Feeds(vec![Feed::Output(CpRef::new(id(0x1001), 3))]))
    );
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

/// A device `0x2_1001` drawn as a box (function 0x1001, of a definition without outputs), its pins those of a part of a
/// person's own: each pin with what it carries and what it gives, empty for a pin that says neither. A load is wired to
/// each pin.
fn own_box(pins: &[(&str, &str, Value)], output_voltage: Option<&str>) -> Fx {
    let mut fx = base("24");
    let pattern: Vec<Value> = (pins.iter().enumerate())
        .map(|(i, (name, carries, gives))| {
            let mut pin = json!({"idx": i, "designation": name});
            if !carries.is_empty() {
                pin["potential_role"] = json!(carries);
            }
            if !gives.is_null() {
                pin["output"] = gives.clone();
            }
            pin
        })
        .collect();
    let mut part = json!({ "cp_pattern": pattern });
    if let Some(v) = output_voltage {
        part["tech_data"] = json!([{"key": "output_voltage", "value": {"value": v, "unit": "V"}}]);
    }
    fx.part(OWN_BOX, "MY-SUPPLY", &part);
    fx.func_of(0x1001, CARD.0, CARD.1, P1);
    fx.rec_mut(&us(0x1001))["kind"] = json!("black_box");
    fx.with_parts(0x2_1001, &[OWN_BOX]);
    for i in 0..pins.len() {
        let n = i as u128;
        fx.func(0x1201 + n, P1);
        let idx = u16::try_from(i).expect("few pins");
        wire(&mut fx, 0x2201 + n, Ep::Cp(0x1001, idx), Ep::Cp(0x1201 + n, 0));
    }
    fx
}

fn gives(volts: &str, current: &str) -> Value {
    json!({"voltage": volts, "ac_dc": current})
}

fn stated(volts: &str, current: AcDc) -> (Option<String>, Option<AcDc>) {
    (Some(volts.to_owned()), Some(current))
}

/// R17: a UPS of one's own drawn as a box is a source where its pins say what they give: the breaker behind it is fed. The
/// same box whose pins say nothing feeds nothing.
#[test]
fn r17_a_box_whose_pin_gives_a_voltage_feeds_its_wires() {
    let ups = |out: Value, back: Value| {
        let pins = [
            ("L", "l", Value::Null),
            ("N", "n", Value::Null),
            ("L'", "l", out),
            ("N'", "n", back),
        ];
        let mut fx = own_box(&pins, None);
        fx.func_of(0x1003, MCB.0, MCB.1, P1);
        fx.func(0x1004, P1);
        wire(&mut fx, 0x2003, Ep::Cp(0x1001, 2), Ep::Cp(0x1003, 0));
        wire(&mut fx, 0x2004, Ep::Cp(0x1003, 1), Ep::Cp(0x1004, 0));
        mark(&mut fx, 0x1101, "L1");
        wire(&mut fx, 0x2101, Ep::Cp(0x1101, 0), Ep::Cp(0x1001, 0));
        fx.build()
    };
    let m = ups(gives("230", "ac"), json!({"voltage": "0"}));
    assert_eq!(findings_of(&m, "EW-POT-023"), []);
    assert_eq!(voltage(&m, 0x1001, 2), stated("230", AcDc::Ac));
    let q = Q::new(&m);
    let output = |idx| Feed::Output(CpRef::new(Id::from_uuid(Uuid::from_u128(0x1001)), idx));
    let fed = |idx| fed_from(&q, potential(&q, 0x1001, idx));
    assert_eq!(fed(2), Some(FedFrom::Feeds(vec![output(2)])));
    assert_eq!(fed(3), Some(FedFrom::Feeds(vec![output(3)])));
    let silent = ups(Value::Null, Value::Null);
    assert_eq!(findings_of(&silent, "EW-POT-023").len(), 1);
}

/// A copy of the definition `n` as a part's template names it: its copy's ID, and the reference.
fn library_copy(fx: &mut Fx, n: u128) -> (u128, Value) {
    let mut doc = (fx.lib.iter())
        .find(|d| d["id"] == json!(us(n)))
        .cloned()
        .expect("the definition");
    let library: Uuid = doc["library_id"]
        .as_str()
        .expect("a library")
        .parse()
        .expect("a UUID");
    let item = Uuid::from_u128(0x9000 + n);
    let copy = ew_ids::v5::lib_copy_id::<()>(library, item).as_uuid();
    doc["item_id"] = json!(item.to_string());
    doc["id"] = json!(copy.to_string());
    fx.lib.push(doc);
    let reference = json!({"library": library.to_string(), "item": item.to_string(), "version_req": "^1"});
    (copy.as_u128(), reference)
}

/// R18: an output carries what its part's pin says, else what the definition's pin at its place carries: a third output at
/// the place of a minus, set to carry L+, is a plus of its own voltage and a coil on it is judged.
#[test]
fn r18_an_output_carries_what_its_part_says() {
    let on = |carries: Option<&str>, coil: &str| {
        let mut fx = base(coil);
        let pin = |idx: u16, name: &str| json!({"idx": idx, "designation": name});
        let mut third = pin(4, "+5V");
        if let Some(c) = carries {
            third["potential_role"] = json!(c);
        }
        let (def, template) = library_copy(&mut fx, PSU.0);
        fx.part(
            OWN_BOX,
            "MY-THREE",
            &json!({
                "cp_pattern": [pin(0, "L"), pin(1, "N"), pin(2, "PE"), pin(3, "+24V"), third],
                "function_template": [{"fndef": template, "cps": [0, 1, 2, 3, 4]}],
            }),
        );
        fx.func_of(0x1001, def, PSU.1, P1);
        fx.with_parts(0x2_1001, &[OWN_BOX]);
        fx.func_of(0x1002, COIL.0, COIL.1, P1);
        fx.with_parts(0x2_1002, &[RELAY]);
        fx.func(0x1003, P1);
        wire(&mut fx, 0x2001, Ep::Cp(0x1001, 4), Ep::Cp(0x1002, 0));
        wire(&mut fx, 0x2002, Ep::Cp(0x1003, 0), Ep::Cp(0x1002, 1));
        let m = fx.build();
        let q = Q::new(&m);
        let a = q.get::<PotentialAttrsOf>(potential(&q, 0x1001, 4));
        let ptype = a.ptype.as_ref().map(|t| t.value.clone());
        (ptype, voltage(&m, 0x1001, 4), findings_of(&m, "EW-FL-009").len())
    };
    let plus = Some(PotentialType::LPlus);
    assert_eq!(on(Some("l_plus"), "24"), (plus.clone(), stated("5", AcDc::Dc), 1));
    assert_eq!(on(Some("l_plus"), "5"), (plus, stated("5", AcDc::Dc), 0));
    // Silent, it is the return its place says.
    assert_eq!(on(None, "24").0, Some(PotentialType::M));
}

/// R19: the voltage of an output is what its pin gives, else what its name states, else its device's Output voltage; a
/// return has the highest its outputs of its current give, else its device's, else the highest its plus pins' names state.
#[test]
fn r19_the_voltage_of_an_output_is_the_first_that_is_said() {
    let zero = || json!({"voltage": "0"});
    let none = || Value::Null;
    let all = |pins: &[(&str, &str, Value)], device: Option<&str>| {
        let m = own_box(pins, device).build();
        (0..pins.len())
            .map(|i| voltage(&m, 0x1001, u16::try_from(i).expect("few")))
            .collect::<Vec<_>>()
    };
    let dc = |v: &str| stated(v, AcDc::Dc);
    // Its pin, whatever its name; the 0 V of two voltages is the return of the higher, and DC.
    let two = [
        ("+V1", "l_plus", gives("24", "dc")),
        ("+V2", "l_plus", gives("12", "dc")),
        ("COM", "m", zero()),
    ];
    assert_eq!(all(&two, None), [dc("24"), dc("12"), dc("24")]);
    assert_eq!(all(&two, Some("24")), [dc("24"), dc("12"), dc("24")]);
    let against = [("+12V", "", gives("5", "dc")), ("0V", "m", zero())];
    assert_eq!(
        all(&against, Some("24")),
        [dc("5"), dc("5")],
        "a return follows its outputs"
    );
    // One other output that gives a voltage: the return's circuit.
    let one = [("OUT", "l_plus", gives("24", "dc")), ("0V", "m", zero())];
    assert_eq!(all(&one, None), [dc("24"), dc("24")]);
    // An AC output beside it is another circuit's.
    let both = [
        ("L", "l", gives("230", "ac")),
        ("+24V", "l_plus", gives("24", "dc")),
        ("0V", "m", zero()),
    ];
    assert_eq!(all(&both, None)[2], dc("24"));
    // Pins that carry L+ and say their voltage by their names alone; the 230 V beside them is AC.
    let named = [
        ("230V", "l", none()),
        ("+24V", "l_plus", none()),
        ("+12V", "l_plus", none()),
        ("0V", "m", zero()),
    ];
    assert_eq!(all(&named, None)[3], dc("24"));
    // AC or DC: what it carries, else what it gives; neither says it, neither has it.
    let ac = [
        ("2U1", "l", json!({"voltage": "24"})),
        ("2V1", "", gives("24", "ac")),
        ("X", "", json!({"voltage": "24"})),
    ];
    let read = all(&ac, None);
    assert_eq!(read[..2], [stated("24", AcDc::Ac), stated("24", AcDc::Ac)]);
    assert_eq!(read[2], (Some("24".to_owned()), None));
    // A pin that says nothing is no output of a box.
    let silent = [("+24V", "l_plus", none())];
    assert_eq!(all(&silent, Some("24")), [(None, None)]);
}

/// R19 of a part that says nothing, whose outputs are its definition's: the voltage its name states, else its device's,
/// which reaches every output that states none.
#[test]
fn r19_a_silent_part_reads_by_its_names_and_its_device() {
    let read = |device: Option<&str>| {
        let mut fx = base("24");
        fx.func_of(0x1001, TWO_VOLTS.0, TWO_VOLTS.1, P1);
        for i in 0..4_u16 {
            let n = u128::from(i);
            fx.func(0x1201 + n, P1);
            wire(&mut fx, 0x2201 + n, Ep::Cp(0x1001, i), Ep::Cp(0x1201 + n, 0));
        }
        if let Some(v) = device {
            fx.rec_mut(&us(0x2_1001))["tech_data"] =
                json!([{"key": "output_voltage", "value": {"value": v, "unit": "V"}}]);
        }
        let m = fx.build();
        (0..4).map(|i| voltage(&m, 0x1001, i).0).collect::<Vec<_>>()
    };
    let v = |v: &str| Some(v.to_owned());
    assert_eq!(read(Some("48")), [v("24"), v("12"), v("48"), v("48")]);
    assert_eq!(read(None), [v("24"), v("12"), v("24"), None]);
}

/// R21: two outputs of different voltages, or one AC and one DC, joined by a wire are one finding that names both pins with
/// what they give, a definition or none; the potential has the first's. Returns are never held against each other, nor
/// are two sources of one voltage.
#[test]
fn r21_two_voltages_on_one_potential_are_a_conflict() {
    let joined = |pins: &[(&str, &str, Value)], defined: bool| {
        let mut fx = own_box(pins, None);
        for i in 1..pins.len() as u128 {
            wire(&mut fx, 0x2002 + i, Ep::Cp(0x1201, 0), Ep::Cp(0x1201 + i, 0));
        }
        if defined {
            fx.def(
                0x3001,
                Ep::Cp(0x1201, 0),
                &json!({"voltage": "24", "env": {"ac_dc": "dc"}}),
            );
        }
        let m = fx.build();
        let said: Vec<String> = findings_of(&m, "EW-POT-001")
            .iter()
            .map(|f| f.message())
            .collect();
        (voltage(&m, 0x1001, 0), said)
    };
    let two = [
        ("+24V", "l_plus", gives("24", "dc")),
        ("+12V", "l_plus", gives("12", "dc")),
    ];
    for defined in [false, true] {
        let (has, said) = joined(&two, defined);
        assert_eq!(said.len(), 1, "{said:?}");
        // Against what applies: the definition, else the other output.
        let other = if defined { "P at " } else { "+24V" };
        for part in ["+12V", "12 V DC", other, "24 V DC"] {
            assert!(said[0].contains(part), "{part}: {}", said[0]);
        }
        assert_eq!(has, stated(if defined { "24" } else { "12" }, AcDc::Dc));
    }
    // Every output that does not fit is named, and what to do is said once.
    let [plus, twelve] = two;
    let (_, said) = joined(&[plus, twelve, ("+5V", "l_plus", gives("5", "dc"))], true);
    for part in ["+12V", "12 V DC", "+5V", "5 V DC", "as well."] {
        assert!(said[0].contains(part), "{part}: {}", said[0]);
    }
    assert_eq!(said[0].matches("two voltages").count(), 1, "{}", said[0]);
    let mixed = [("A", "", gives("24", "dc")), ("B", "", gives("24", "ac"))];
    assert_eq!(joined(&mixed, false).1.len(), 1);
    let returns = [
        ("0V1", "m", json!({"voltage": "0"})),
        ("0V2", "m", json!({"voltage": "0"})),
    ];
    assert_eq!(joined(&returns, false).1, Vec::<String>::new());
    let parallel = [("A", "", gives("24", "dc")), ("B", "", gives("24", "dc"))];
    assert_eq!(joined(&parallel, false).1, Vec::<String>::new());
}

/// An output is held against the voltage and the current of what comes in, by its definition: a source wired to a potential
/// of another voltage is a finding that names both, a return never is (R21).
#[test]
fn r21_an_output_is_held_against_what_comes_in() {
    let on = |pin: (&str, &str, Value), volts: Value| {
        let mut fx = own_box(&[pin], None);
        mark(&mut fx, 0x1101, "Feed");
        wire(&mut fx, 0x2003, Ep::Cp(0x1201, 0), Ep::Cp(0x1101, 0));
        fx.def(0x3001, Ep::Cp(0x1101, 0), &volts);
        let found = findings_of(&fx.build(), "EW-POT-001");
        found.iter().map(|f| f.message()).collect::<Vec<_>>()
    };
    let volts = |v: &str, current: &str| json!({"voltage": v, "env": {"ac_dc": current}});
    let plus = || ("+24V", "l_plus", gives("24", "dc"));
    let said = on(plus(), volts("12", "dc"));
    assert_eq!(said.len(), 1, "{said:?}");
    for part in ["+24V", "24 V DC", "12 V DC"] {
        assert!(said[0].contains(part), "{part}: {}", said[0]);
    }
    assert_eq!(on(("2U1", "", gives("24", "ac")), volts("24", "dc")).len(), 1);
    assert_eq!(on(plus(), volts("24", "dc")), Vec::<String>::new());
    let back = ("0V", "m", json!({"voltage": "0"}));
    assert_eq!(on(back, volts("12", "dc")), Vec::<String>::new());
}

/// R13: Fed from names every infeed and every output on a potential, in the order of the drawing.
#[test]
fn r13_fed_from_names_every_infeed_and_every_output() {
    let mut fx = own_box(&[("0V", "m", json!({"voltage": "0"}))], None);
    mark(&mut fx, 0x1101, "0V");
    mark(&mut fx, 0x1102, "0V");
    wire(&mut fx, 0x2101, Ep::Cp(0x1101, 0), Ep::Cp(0x1201, 0));
    wire(&mut fx, 0x2102, Ep::Cp(0x1102, 0), Ep::Cp(0x1201, 0));
    let m = fx.build();
    let q = Q::new(&m);
    let id = |n: u128| Id::from_uuid(Uuid::from_u128(n));
    let Some(FedFrom::Feeds(feeds)) = fed_from(&q, potential(&q, 0x1001, 0)) else {
        panic!("it is fed at its own points");
    };
    let all = [
        Feed::Mark(id(0x1101)),
        Feed::Mark(id(0x1102)),
        Feed::Output(CpRef::new(id(0x1001), 0)),
    ];
    assert_eq!(feeds.len(), all.len());
    assert!(all.iter().all(|f| feeds.contains(f)), "{feeds:?}");
    let drawn = |f: &Feed| match f {
        Feed::Mark(f) => ew_derive::first_drawn_at(&q, *f),
        Feed::Output(cp) => ew_derive::first_drawn_at(&q, cp.function),
    };
    assert!(feeds.is_sorted_by_key(drawn), "{feeds:?}");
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
