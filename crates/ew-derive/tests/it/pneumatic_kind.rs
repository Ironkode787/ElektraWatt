// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pneumatic part's kind, what its sheet shows and what its clamps lack (doc 07 §5.14 rules 3 and 7, §5.14.2), on
//! made-up parts and function definitions: the kind is read from the pieces, never from the card a part began from.

use ew_derive::part_fields::{Feature, Group, Pieces, PneuKind, fields_of, lacking, pneumatic_kind};
use ew_ids::Uuid;
use ew_schema::{FnDef, Part};
use serde_json::{Value, json};

const LIBRARY: u128 = 0x5150;

/// A function definition of category `category` and contact kind `contact`, its points `(designation, discipline,
/// physical)`.
fn def(category: [&str; 3], contact: &str, cps: &[(&str, &str, bool)]) -> FnDef {
    let cps: Vec<Value> = (cps.iter().enumerate())
        .map(|(i, (d, discipline, physical))| {
            json!({"idx": i, "designation": d, "discipline": discipline, "physical": physical})
        })
        .collect();
    serde_json::from_value(json!({"category": category, "contact_kind": contact, "cps": cps})).unwrap()
}

/// A 5/2 valve function, its ports 1 to 5.
fn valve() -> FnDef {
    let ports: Vec<(&str, &str, bool)> = ["1", "2", "3", "4", "5"].map(|p| (p, "pneumatic", true)).to_vec();
    def(["ValveDirectional", "Valve52", "SolenoidSpring"], "valve", &ports)
}

/// A double-acting cylinder function (`second`: `DoubleActing`), or a gripper's (`Gripper`), its ports A and B.
fn cylinder(second: &str) -> FnDef {
    let ports = [("A", "pneumatic", true), ("B", "pneumatic", true)];
    def(["CylinderFluid", second, "Cylinder"], "pole", &ports)
}

/// A coil with the pins A1 and A2, or (`inside`) a solenoid inside a valve, its point 14 not physical.
fn coil(inside: bool) -> FnDef {
    let cat = ["SolenoidActuator", "Coil", "A1A2"];
    if inside {
        def(cat, "coil", &[("14", "electrical", false)])
    } else {
        def(
            cat,
            "coil",
            &[("A1", "electrical", true), ("A2", "electrical", true)],
        )
    }
}

/// A part of maker "Example" drawn as `pieces`, each a function and the pins it names, the first the main one, with
/// the members `extra` over it; and its pieces.
fn part(pieces: &[(FnDef, &[&str])], extra: Value) -> (Part, Pieces) {
    let item = |k: usize| Uuid::from_u128(0x7000 + k as u128);
    let mut cps: Vec<Value> = Vec::new();
    let mut template: Vec<Value> = Vec::new();
    for (k, (_, pins)) in pieces.iter().enumerate() {
        let first = cps.len();
        for pin in *pins {
            cps.push(json!({"idx": cps.len(), "designation": pin}));
        }
        template.push(json!({
            "fndef": {"library": Uuid::from_u128(LIBRARY).to_string(), "item": item(k).to_string(), "version_req": "^1"},
            "main": k == 0,
            "cps": (first..cps.len()).collect::<Vec<_>>(),
        }));
    }
    let mut doc = json!({
        "part_number": "EX-1",
        "manufacturer": {"library": Uuid::from_u128(LIBRARY).to_string(), "item": Uuid::from_u128(0x9000).to_string(), "version_req": "^1"},
        "cp_pattern": cps,
        "function_template": template,
    });
    for (k, v) in extra.as_object().expect("members") {
        doc[k] = v.clone();
    }
    let p: Part = serde_json::from_value(doc).unwrap();
    let defs: Vec<FnDef> = pieces.iter().map(|(d, _)| d.clone()).collect();
    let read = Pieces::read(&p, |t| {
        (0..defs.len())
            .find(|k| t.fndef.item.as_uuid() == item(*k))
            .map(|k| defs[k].clone())
    });
    (p, read)
}

const PORTS: &[&str] = &["1", "2", "3", "4", "5"];

/// Rule 3: a valve whose coil is a solenoid inside it is a valve for a terminal, one with a coil of its own a valve; a
/// part drawn with a cylinder's piece is a cylinder whatever card it began from, a gripper's piece a gripper.
#[test]
fn the_kind_follows_the_pieces() {
    let kind = |pieces: &[(FnDef, &[&str])]| {
        let (p, read) = part(pieces, json!({}));
        pneumatic_kind(&p, &read)
    };
    assert_eq!(
        kind(&[(valve(), PORTS), (coil(true), &["14"])]),
        Some(PneuKind::TerminalValve)
    );
    assert_eq!(
        kind(&[(valve(), PORTS), (coil(false), &["A1", "A2"])]),
        Some(PneuKind::Valve)
    );
    assert_eq!(
        kind(&[(cylinder("DoubleActing"), &["A", "B"])]),
        Some(PneuKind::Cylinder)
    );
    assert_eq!(
        kind(&[(cylinder("Gripper"), &["A", "B"])]),
        Some(PneuKind::Gripper)
    );
}

/// Rules 7 and the table of what a kind shows: a tube shows no Pneumatics group and a fitting no Ports; a cylinder shows
/// no coil, unless it holds a coil voltage, which is then shown.
#[test]
fn a_kind_shows_its_fields_and_every_field_that_holds_a_value() {
    let paths =
        |p: &Part, read: &Pieces| -> Vec<&str> { fields_of(p, read).iter().map(|f| f.path).collect() };
    let (tube, read) = part(
        &[],
        json!({"kind": "tube", "sections": {"fluid": {"tube": {"od": 6_000_000, "id": 4_000_000}}}}),
    );
    assert!(
        !fields_of(&tube, &read).iter().any(|f| f.group == Group::Valve),
        "{:?}",
        paths(&tube, &read)
    );
    let (fitting, read) = part(
        &[],
        json!({"sections": {"fluid": {"fitting": {"port_thread": "G1/8", "tube_od": 6_000_000}}}}),
    );
    assert!(
        !paths(&fitting, &read).contains(&"sections.fluid.ports"),
        "{:?}",
        paths(&fitting, &read)
    );
    let (plain, read) = part(&[(cylinder("DoubleActing"), &["A", "B"])], json!({}));
    assert!(!paths(&plain, &read).contains(&"sections.fluid.coil.voltage"));
    let (held, read) = part(
        &[(cylinder("DoubleActing"), &["A", "B"])],
        json!({"sections": {"fluid": {"coil": {"voltage": "24"}}}}),
    );
    assert!(paths(&held, &read).contains(&"sections.fluid.coil.voltage"));
}

/// A solenoid valve's voltage is asked once, as Coil voltage: its Technical data show no Voltage beside it (but its
/// Power), unless the part holds one (rule 7); a device of no pneumatic kind keeps Voltage.
#[test]
fn a_valve_asks_its_voltage_once() {
    let paths =
        |p: &Part, read: &Pieces| -> Vec<&str> { fields_of(p, read).iter().map(|f| f.path).collect() };
    let pieces: &[(FnDef, &[&str])] = &[(valve(), PORTS), (coil(false), &["A1", "A2"])];
    let (valve, read) = part(pieces, json!({}));
    let shown = paths(&valve, &read);
    assert!(shown.contains(&"sections.fluid.coil.voltage"), "{shown:?}");
    assert!(shown.contains(&"tech_data.power"), "{shown:?}");
    assert!(!shown.contains(&"tech_data.voltage"), "{shown:?}");
    let (held, read) = part(
        pieces,
        json!({"tech_data": [{"key": "voltage", "value": {"value": "24", "unit": "V"}}]}),
    );
    assert!(paths(&held, &read).contains(&"tech_data.voltage"));
    let (plain, read) = part(&[], json!({}));
    assert!(paths(&plain, &read).contains(&"tech_data.voltage"));
}

/// §5.14.2 and proof 3: a cylinder's ports A and B are no clamps, so the clamp check lacks nothing of it; a stand-alone
/// valve's ports 1 to 5 are none either, so it lacks clamp data while its coil pins A1 and A2 have none and nothing
/// once they have it.
#[test]
fn the_clamp_check_reads_the_pins_that_are_no_ports() {
    let (cyl, read) = part(&[(cylinder("DoubleActing"), &["A", "B"])], json!({}));
    assert!(lacking(&cyl, &read, Feature::ClampFit).is_empty());
    let pieces = [(valve(), PORTS), (coil(false), &["A1", "A2"][..])];
    let (bare, read) = part(&pieces, json!({}));
    assert!(!lacking(&bare, &read, Feature::ClampFit).is_empty());
    // The coil pins A1 and A2 given the clamp of their plug; the ports none.
    let mut doc = serde_json::to_value(&bare).unwrap();
    for cp in doc["cp_pattern"].as_array_mut().expect("its pins") {
        if cp["designation"].as_str().is_some_and(|d| d.starts_with('A')) {
            for (k, v) in [
                ("clamp_type", json!("screw")),
                ("csa_min", json!("0.5")),
                ("csa_max", json!("1.5")),
                ("max_conductors", json!(1)),
            ] {
                cp[k] = v;
            }
        }
    }
    let clamped: Part = serde_json::from_value(doc).unwrap();
    assert!(lacking(&clamped, &read, Feature::ClampFit).is_empty());
}

/// A sensor whose pins are not named yet has no pin that takes a wire named: Way of the wires says it applies once one
/// is, not that it does not apply.
#[test]
fn way_of_the_wires_waits_for_a_sensor_s_pins_to_be_named() {
    use ew_derive::part_fields::{Readiness, ready_for};
    let says = |p: &Part, read: &Pieces| -> Option<String> {
        (ready_for(p, read).into_iter())
            .find(|r| r.feature == Feature::WireWay)
            .filter(|r| matches!(r.state, Readiness::NotHere(_)))
            .map(|r| r.lines().iter().map(ew_l10n::Text::english).collect())
    };
    let sensor = def(
        ["SensingPosition", "Proximity", "PNP"],
        "no",
        &[("BN", "electrical", true), ("BK", "electrical", true)],
    );
    let (unnamed, read) = part(&[(sensor, &[])], json!({}));
    assert_eq!(
        says(&unnamed, &read).as_deref(),
        Some("None of the pins for wires has a name yet. This applies as soon as one has a name.")
    );
}

/// §5.14.2 rule 4: a sensor with its cable moulded on, pneumatic or not, is asked for no clamp, lacks none and says why;
/// a clamp given before the tick stays in sight; another pin of the part, landed by a person, is asked as before; and
/// without the tick the wires are clamps.
#[test]
fn a_moulded_cable_asks_for_no_clamp() {
    use ew_derive::part_fields::{Readiness, field, lacks, lacks_field, ready_for};
    let cable = json!({"lead": {"moulded": true}});
    let wires = ["BN", "BK", "BU"].map(|p| (p, "electrical", true));
    let proximity = def(["SensingPosition", "ProximitySensor", "Pnp"], "pole", &wires);
    let mark = def(["SensingPosition", "CylinderSensor", "Mark"], "pole", &[]);
    let clamp = field("cp_pattern[].clamp_type").expect("declared");
    let asks = |p: &Part, read: &Pieces| {
        (
            fields_of(p, read).iter().any(|f| f.group == Group::Connections),
            lacks_field(p, read, clamp),
            [Feature::ClampFit, Feature::WireEnds, Feature::WireWay]
                .iter()
                .any(|f| !lacking(p, read, *f).is_empty()),
        )
    };
    let with_mark = |extra| {
        part(
            &[(mark.clone(), &[]), (proximity.clone(), &["BN", "BK", "BU"])],
            extra,
        )
    };
    let alone = |extra| part(&[(proximity.clone(), &["BN", "BK", "BU"])], extra);
    // Its pins named, beside a mark or alone, or not named yet.
    let unnamed_with = |extra| part(&[(mark.clone(), &[]), (proximity.clone(), &[])], extra);
    let unnamed = || unnamed_with(json!({"sections": cable}));
    // The tick stands on the form of each, on or off: what is taken off can be set again.
    for sections in [json!({}), cable.clone()] {
        let extra = || json!({"sections": sections});
        for (p, read) in [with_mark(extra()), alone(extra()), unnamed_with(extra())] {
            assert!(
                fields_of(&p, &read)
                    .iter()
                    .any(|f| f.path == "sections.lead.moulded"),
                "{p:?}"
            );
        }
    }
    for (p, read) in [
        with_mark(json!({"sections": cable})),
        alone(json!({"sections": cable})),
        unnamed(),
    ] {
        assert_eq!(asks(&p, &read), (false, false, false));
        assert!(
            !lacks(&p, &read)
                .iter()
                .any(|l| l.fields.iter().any(|f| f.group == Group::Connections))
        );
        let ready = ready_for(&p, &read);
        let fit = ready
            .iter()
            .find(|r| r.feature == Feature::ClampFit)
            .expect("named");
        assert!(matches!(fit.state, Readiness::NotHere(_)), "{fit:?}");
        assert_eq!(
            fit.lines()[0].english(),
            "The cable is moulded on. No wires are connected to the pins."
        );
    }
    for (p, read) in [with_mark(json!({})), alone(json!({}))] {
        assert_eq!(asks(&p, &read), (true, true, true));
    }
    let given = json!({"sections": cable, "cp_pattern": [
        {"idx": 0, "designation": "BN", "clamp_type": "screw"}, {"idx": 1, "designation": "BK"},
        {"idx": 2, "designation": "BU"}
    ]});
    let (p, read) = alone(given);
    let shown: Vec<&str> = (fields_of(&p, &read).iter())
        .filter(|f| f.group == Group::Connections)
        .map(|f| f.path)
        .collect();
    assert_eq!(shown, ["cp_pattern[].clamp_type"]);
    assert!(lacking(&p, &read, Feature::ClampFit).is_empty());
    // A foot with a screw beside the moulded cable is landed by a person.
    let mut points = wires.to_vec();
    points.push(("PE", "electrical", true));
    let (p, read) = part(
        &[(
            def(["SensingPosition", "ProximitySensor", "Pnp"], "pole", &points),
            &["BN", "BK", "BU", "PE"],
        )],
        json!({"sections": cable}),
    );
    assert_eq!(asks(&p, &read), (true, true, true));
}

/// §5.14.5 rule 3: a sensor of its mark alone, its wires waiting for its electrical piece (as an EDZ brings it), is
/// plugged only, which Schematic says as a lack, and its clamps' readers say that no pin that takes a wire is named
/// yet, not that they do not apply (§5.14.2 rule 1); its electrical piece named, both go.
#[test]
fn a_sensor_whose_wires_wait_is_plugged_only_and_its_clamps_wait() {
    use ew_derive::part_fields::{Has, Readiness, ready_for};
    let mark = def(["SensingPosition", "CylinderSensor", "Mark"], "pole", &[]);
    let wires = json!({"cp_pattern": [
        {"idx": 0, "designation": "BK"}, {"idx": 1, "designation": "BN"}, {"idx": 2, "designation": "BU"}
    ]});
    let (p, read) = part(&[(mark.clone(), &[])], wires);
    assert_eq!(pneumatic_kind(&p, &read), Some(PneuKind::Sensor));
    let ready = ready_for(&p, &read);
    let state = |f: Feature| ready.iter().find(|r| r.feature == f).map(|r| r.state.clone());
    assert_eq!(state(Feature::ClampFit), Some(Readiness::NotHere(Has::Clamps)));
    assert!(
        matches!(state(Feature::Placing), Some(Readiness::Lacks(l)) if l.iter().any(|l| l.says == "part-says-sensor-plugged-only")),
        "{ready:?}"
    );
    let pnp = def(
        ["SensingPosition", "ProximitySensor", "Pnp"],
        "pole",
        &[
            ("BN", "electrical", true),
            ("BK", "electrical", true),
            ("BU", "electrical", true),
        ],
    );
    // A pin more that waits beside its electrical piece does not make it plugged only.
    let more = json!({"cp_pattern": [
        {"idx": 0, "designation": "BN"}, {"idx": 1, "designation": "BK"}, {"idx": 2, "designation": "BU"},
        {"idx": 3, "designation": "WH"}
    ]});
    let (p, read) = part(&[(mark.clone(), &[]), (pnp.clone(), &["BN", "BK", "BU"])], more);
    assert!(read.waits(&p, 3));
    assert!(!ready_for(&p, &read).iter().any(|r| matches!(&r.state, Readiness::Lacks(l) if l.iter().any(|l| l.says == "part-says-sensor-plugged-only"))));
    let (p, read) = part(&[(mark, &[]), (pnp, &["BN", "BK", "BU"])], json!({}));
    let ready = ready_for(&p, &read);
    assert!(!ready.iter().any(|r| matches!(&r.state, Readiness::Lacks(l) if l.iter().any(|l| l.says == "part-says-sensor-plugged-only"))));
    assert_ne!(
        ready
            .iter()
            .find(|r| r.feature == Feature::ClampFit)
            .map(|r| r.state.clone()),
        Some(Readiness::NotHere(Has::Clamps))
    );
}
