// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The outputs of a PLC card say what they carry and give, as a supply's do (doc 08 §14.6 rule 1): the wires from an
//! output card to its lamps had neither a type nor a voltage, stood in the default black, and the check said nothing.

use crate::common;
use crate::infeeds::shown;
use crate::own_sources::{found, place, project, save};
use crate::supply_form::{wire, wire_row};

use common::{Tmp, done, own_open, toast};
use ew_viewmodel::properties::find_row;
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

const COLOUR: &str = "connection/derived.colour";
const GIVES: &str = "potential_def/derived.gives";

/// What the potential at `pin` shows at Gives; `None` without the row.
fn asked(s: &mut ShellModel, pin: &str) -> Option<String> {
    done(s, "potential.show", json!({ "at": pin }));
    find_row(s.property_grid().sheet().expect("a sheet"), GIVES)?;
    Some(shown(s, GIVES))
}

/// The starter card's outputs give 24 V DC. A card of one's own whose output says nothing is asked for it at its wire
/// and by the check; once the part says it, the wire takes the colour of a signal, and the card, itself without a
/// supply, is not reported as a source that lacks one.
#[test]
fn an_output_card_says_what_its_outputs_give() {
    let tmp = Tmp::new("output-card");
    let mut s = project(&tmp);
    done(&mut s, "project.colour_profile", json!({"profile": "sample"}));
    own_open(&mut s, "EW-GEN-DO-1", "OUT");
    done(&mut s, "part.pin", json!({"pin": 0, "gives": ""}));
    save(&mut s);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let mut outputs = Vec::new();
    for (number, y) in [("EW-GEN-DO-1", 10), ("OUT", 34)] {
        let card = place(&mut s, number, (14, y));
        let lamp = place(&mut s, "EW-GEN-LMP-1", (14, y + 14));
        let pin = format!("{card}:1");
        wire(&mut s, &[&pin, &format!("{lamp}:X1")]);
        outputs.push((card, pin));
    }
    let [(card, given), (own, silent)] = outputs.as_slice() else {
        panic!("two cards");
    };
    assert_eq!(asked(&mut s, given), None);
    assert_eq!(shown(&s, "potential_def/voltage"), "24 V DC");
    assert_eq!(
        shown(&s, "potential_def/derived.fed_from"),
        format!("{card}, output 24 V DC")
    );
    let signal = wire_row(&mut s, given, COLOUR).0;
    assert!(signal.starts_with("DBU"), "{signal}");

    assert_eq!(asked(&mut s, silent), Some(format!("not entered at {silent}")));
    assert_ne!(wire_row(&mut s, silent, COLOUR).0, signal);
    let said = found(&tmp, &mut s, "EW-CORE-086");
    let voltage: Vec<&String> = said.iter().filter(|m| m.contains("no voltage")).collect();
    assert_eq!(voltage.len(), 1, "{said:?}");
    assert!(
        voltage[0].ends_with(
            "cannot be checked for the project. Enter the output voltage in Parts, at the pins of the card."
        ),
        "{}",
        voltage[0]
    );
    done(&mut s, "potential.show", json!({ "at": silent }));
    done(&mut s, "props.follow", json!({ "row": GIVES }));
    done(&mut s, "part.pin", json!({"pin": 0, "gives": "24 V DC"}));
    done(&mut s, "parts.save", json!({}));
    let told = toast(&s);
    assert!(told.contains(" changed from "), "{told}");
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    assert_eq!(asked(&mut s, silent), None);
    assert_eq!(wire_row(&mut s, silent, COLOUR).0, signal);
    let said = found(&tmp, &mut s, "EW-CORE-086");
    assert!(said.iter().all(|m| !m.contains("no voltage")), "{said:?}");
    let unfed = found(&tmp, &mut s, "EW-POT-023");
    assert!(
        unfed.iter().all(|m| !m.contains(card) && !m.contains(own)),
        "{unfed:?}"
    );
    s.shutdown();
}

/// Unbinding an output channel of a PLC output card whose L+/M are not fed must not report the card under EW-POT-023.
#[test]
fn an_output_card_with_an_unbound_channel_is_not_an_unfed_source() {
    let tmp = Tmp::new("output-card-unbound");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Headless, true, "104");
    let supply_wires: Vec<String> = (common::tables(&s).cps.iter())
        .filter(|c| matches!(c.label.as_str(), "-104A1-A2:L+" | "-104A1-A2:M"))
        .flat_map(|c| c.connections.iter().map(ToString::to_string))
        .collect();
    assert!(!supply_wires.is_empty());
    done(&mut s, "select.set", json!({"ids": supply_wires}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "navigator.show", json!({"kind": "plc"}));
    let ch = s
        .nav(ew_viewmodel::navigators::NavKind::Plc)
        .and_then(|n| n.table())
        .expect("PLC table")
        .nodes
        .iter()
        .find(|n| n.role == ew_viewmodel::navigators::NavRole::Channel && n.label == "Q1.1")
        .map(|n| n.records[0].to_string())
        .expect("channel Q1.1 of -104A1-A2");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "plc.bind_channel", "params": {"channel": ch, "endpoint": null}}),
    );
    done(&mut s, "messages.show", json!({"on": true}));
    done(&mut s, "messages.check", json!({}));
    let unfed: Vec<String> = s
        .nav(ew_viewmodel::navigators::NavKind::Messages)
        .and_then(|n| n.table())
        .expect("Messages table")
        .nodes
        .iter()
        .filter(|n| n.role == ew_viewmodel::navigators::NavRole::Finding && n.cells[1] == "EW-POT-023")
        .map(|n| n.label.clone())
        .collect();
    assert!(unfed.iter().all(|m| !m.contains("-104A1-A2")), "{unfed:?}");
    s.shutdown();
}

/// Clearing Carries on a digital output pin survives Save, and switching a digital output card to inputs clears both
/// Carries and Gives even when Carries was changed away from Signal.
#[test]
fn output_pin_keeps_cleared_carries_on_save_and_clears_when_made_an_input() {
    let tmp = Tmp::new("output-card-pin-edits");
    let mut s = project(&tmp);
    own_open(&mut s, "EW-GEN-DO-1", "OUT-EDIT");
    done(&mut s, "part.pin", json!({"pin": 0, "role": "none"}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "parts.open", json!({"part": "OUT-EDIT"}));
    let pin0 = |s: &ShellModel| {
        let p = s
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .expect("the open part")
            .sheet
            .pins
            .iter()
            .find(|p| p.idx == 0)
            .expect("pin 0");
        (p.role.clone(), p.gives.clone())
    };
    assert_eq!(pin0(&s).0, "", "cleared Carries survives Save");

    done(
        &mut s,
        "part.pin",
        json!({"pin": 0, "role": "l_plus", "gives": "24 V DC"}),
    );
    assert_eq!(pin0(&s), ("l_plus".to_owned(), "24 V DC".to_owned()));
    done(&mut s, "parts.field", json!({"field": "plc.kind", "value": "di"}));
    assert_eq!(
        pin0(&s),
        (String::new(), String::new()),
        "switching do to di clears both Carries and Gives"
    );
    s.shutdown();
}
