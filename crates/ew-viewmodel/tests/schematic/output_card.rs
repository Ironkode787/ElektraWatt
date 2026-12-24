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

    assert_eq!(asked(&mut s, silent), Some(format!("not given at {silent}")));
    assert_ne!(wire_row(&mut s, silent, COLOUR).0, signal);
    let said = found(&tmp, &mut s, "EW-CORE-086");
    let voltage: Vec<&String> = said.iter().filter(|m| m.contains("no voltage")).collect();
    assert_eq!(voltage.len(), 1, "{said:?}");
    assert!(
        voltage[0].ends_with("Set what the output gives in Parts, at the card's pins."),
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
