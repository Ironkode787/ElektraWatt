// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-CORE-086 "Not judged": where the check cannot judge for want of a datum of the project, it says so with what to
//! do, naming the rules that need the datum.

use crate::common;

use common::*;
use ew_checks::Severity;
use ew_schema::Kind;
use serde_json::{Value, json};

const RULE: &str = "EW-CORE-086";
const LOC: u128 = 0x10;

/// A project with the location +CAB. Page 1 has none: -K1 and -K2 drawn on it take theirs from it, -K3 has +CAB of
/// its own, and a terminal of the strip -X1 in +CAB stands there too (it takes the strip's). -K4 on page 2 has "no location" set on itself.
fn located_project() -> Fx {
    let mut fx = Fx::base();
    fx.push(json!({"$k": "structure_node", "id": us(LOC), "aspect": "location", "code": "CAB"}));
    for (n, counter) in [(0x201, 1), (0x202, 2), (0x203, 3)] {
        fx.drawn_device(n, "K", Some(counter), P1);
    }
    fx.rec_mut(&us(0x203))["structure"] = json!({"location": us(LOC)});
    fx.drawn_device(0x204, "K", Some(4), P2);
    fx.rec_mut(&us(0x204))["structure"] = json!({"location": "none"});
    fx.strip(0x300, 1).with("structure", json!({"location": us(LOC)}));
    fx.drawn_terminal(0x301, 0x300, "1", 0x401, P1, [0, 50_000_000]);
    fx
}

#[test]
fn a_page_without_a_location_names_the_devices_that_take_theirs_from_it() {
    let m = located_project().build();
    let f = findings_of(&m, RULE);
    let messages: Vec<String> = f.iter().map(|f| f.message()).collect();
    assert_eq!(f.len(), 2, "{messages:#?}");
    assert!(f.iter().all(|f| f.severity == Severity::Info));
    let page = f
        .iter()
        .find(|f| f.targets.iter().any(|t| t.kind == Kind::Page))
        .expect("the page's finding");
    // The rules named are those that declare the need, a walk of the registry: the list is not pinned whole.
    let text = page.message();
    assert!(
        text.starts_with(
            "Page 1 has no location, so the devices drawn on it have none either: -1K1, -1K2. They are in no cabinet's \
             layout, and the check does not judge them for "
        ) && text.ends_with(". Give the page a location in its Properties."),
        "{text}"
    );
    for rule in ["Unplaced device (EW-LAY-001)", "PE island (EW-POT-008)"] {
        assert!(text.contains(rule), "{rule} in {text}");
    }
    assert_eq!(
        page.page,
        Some(ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(P1)))
    );
    let device = f
        .iter()
        .find(|f| f.targets.len() == 1)
        .expect("the device's finding");
    assert_eq!(targets(device), vec![dev_key(0x204)]);
    let text = device.message();
    assert!(
        text.starts_with(
            "-2K4 has no location: it is in no cabinet's layout, and the check does not judge it for Unplaced device \
             (EW-LAY-001)"
        ) && text.ends_with(". Give it one in its Properties, or with Location… in the Devices list."),
        "{text}"
    );
    let text = &dutch(&m, RULE)[0];
    assert!(
        text.starts_with(
            "-2K4 heeft geen locatie: het staat in de layout van geen enkele kast, en de controle beoordeelt het niet \
             op Niet geplaatst apparaat (EW-LAY-001)"
        ) && text.contains("PE-eiland (EW-POT-008)")
            && text.ends_with(". Geef het er een in zijn Eigenschappen, of met Locatie… in de lijst Apparaten."),
        "{text}"
    );
}

#[test]
fn a_page_given_a_location_and_a_project_without_locations_say_nothing() {
    let mut fx = located_project();
    fx.rec_mut(&us(P1))["structure"] = json!({"location": us(LOC)});
    let f = findings_of(&fx.build(), RULE);
    assert_eq!(f.len(), 1, "only -K4, which has none on purpose: {f:#?}");
    assert_eq!(targets(&f[0]), vec![dev_key(0x204)]);

    // A project that uses no location at all is told nothing.
    let mut fx = Fx::base();
    fx.drawn_device(0x201, "K", Some(1), P1);
    assert!(findings_of(&fx.build(), RULE).is_empty());

    // Nor one whose only location is an external reference's, where its field cables go: it is one cabinet still.
    fx.push(json!({"$k": "structure_node", "id": us(LOC), "aspect": "location", "code": "FLD"}));
    fx.push(json!({"$k": "external_ref", "id": us(0x950), "location": us(LOC), "device": "N1"}));
    assert!(findings_of(&fx.build(), RULE).is_empty());
}

/// Two functions joined by a wire, and a potential definition there with the extra members `def` (none: no definition).
fn wired(def: Option<Value>) -> Fx {
    let mut fx = Fx::base();
    fx.func(0x1001, P1);
    fx.func(0x1002, P1);
    fx.conn(0x2001, P1, cp(0x1001), cp(0x1002), &Value::Null);
    if let Some(def) = def {
        fx.def(0x3001, cp(0x1001), &def);
    }
    fx
}

/// A project whose potentials have no voltage is told once which checks do not judge it, and where the voltage is set;
/// a definition that gives a voltage, or a project with nothing drawn, is told nothing.
#[test]
fn a_project_without_a_voltage_names_the_checks_that_need_one() {
    let f = findings_of(&wired(None).build(), RULE);
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].targets.is_empty(), "the project's finding");
    let text = f[0].message();
    assert!(
        text.starts_with("No potential of the project has a voltage, so the check does not judge it for ")
            && text.contains("Coil voltage (EW-FL-009)")
            && text.ends_with(
                ". Set the voltage of the supply's potentials with Draw ▸ Connect ▸ Define potential… at each."
            ),
        "{text}"
    );
    assert!(
        findings_of(&wired(Some(json!({"name": "P"}))).build(), RULE).len() == 1,
        "a name alone sets no voltage"
    );
    assert!(findings_of(&wired(Some(json!({"voltage": "24"}))).build(), RULE).is_empty());
    assert!(findings_of(&Fx::base().build(), RULE).is_empty());
}
