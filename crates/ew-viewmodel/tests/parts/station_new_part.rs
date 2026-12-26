// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New part… in the catalogue of a station not made yet: the form starts as the station's head, so a card
//! made there starts without the head's bus interface once its role is Module; and the part saved there stands in the
//! catalogue, offered, not put into the station's empty head unasked, unless the head was the place chosen.

use crate::common::{Tmp, done, new_project};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// The open sheet's bus rows.
fn bus_rows(s: &ShellModel) -> Vec<ew_viewmodel::ew_api::BusRow> {
    match s.parts_place().and_then(|p| p.sheet.as_ref()) {
        Some(e) => e.sheet.bus.clone(),
        None => panic!("a part is open in Parts"),
    }
}

/// A part made in the open editor: its maker and number, then Save.
fn save_part(s: &mut ShellModel, number: &str) {
    save_made_by(s, "Example", number);
}

/// A part made in the open editor by `maker`: its maker and number, then Save.
fn save_made_by(s: &mut ShellModel, maker: &str, number: &str) {
    for (field, value) in [("manufacturer", maker), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    done(s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "{number} is saved");
}

#[test]
fn a_card_made_from_a_new_station_s_catalogue_starts_without_a_bus_interface() {
    let tmp = Tmp::new("station-new-part-card");
    let mut s = new_project(&tmp);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    assert_eq!(bus_rows(&s).len(), 1, "the head's form starts with its bus row");
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.role", "value": "module"}),
    );
    assert_eq!(bus_rows(&s), Vec::new(), "a module starts without one");
    // A row the person filled in is the person's: it stays whatever the role.
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.role", "value": "station"}),
    );
    done(&mut s, "parts.row", json!({"table": "bus"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "bus.0.ports", "value": "2"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.role", "value": "module"}),
    );
    assert_eq!(bus_rows(&s).len(), 1, "the filled-in row stays");
}

#[test]
fn a_part_saved_from_a_new_station_s_catalogue_is_offered_not_made_its_head() {
    let tmp = Tmp::new("station-new-part-head");
    let mut s = new_project(&tmp);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    save_part(&mut s, "CPU-OWN-1");
    assert_eq!(
        s.station_draft().and_then(|d| d.head),
        None,
        "the head stays empty"
    );
    assert!(
        s.station_catalogue().iter().any(|p| p.number == "CPU-OWN-1"),
        "the catalogue offers the new part"
    );
    // With the empty head chosen first, the part made is its head.
    done(&mut s, "plc.rack_select", json!({"head": true}));
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    save_part(&mut s, "CPU-OWN-2");
    let head = s.station_draft().and_then(|d| d.head).expect("a head");
    let number = s
        .station_catalogue()
        .into_iter()
        .find(|p| p.copy == head)
        .map(|p| p.number);
    assert_eq!(number.as_deref(), Some("CPU-OWN-2"));
}

/// The part made for the empty head is its head by its ID, never another maker's part of the same number. Before, the
/// head went by the number and took the catalogue's first of it, the maker listed first.
#[test]
fn the_head_made_is_the_part_saved_not_another_of_its_number() {
    let tmp = Tmp::new("station-new-part-maker");
    let mut s = new_project(&tmp);
    done(&mut s, "plc.new_station", json!({}));
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    save_made_by(&mut s, "Alpha", "CPU-SAME");
    let other: Vec<_> = (s.station_catalogue().into_iter())
        .filter(|p| p.number == "CPU-SAME")
        .map(|p| p.copy)
        .collect();
    assert_eq!(other.len(), 1, "the first maker's part is offered");
    done(&mut s, "plc.rack_select", json!({"head": true}));
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    save_made_by(&mut s, "Zeta", "CPU-SAME");
    let head = s.station_draft().and_then(|d| d.head).expect("a head");
    let same = (s.station_catalogue().into_iter())
        .filter(|p| p.number == "CPU-SAME")
        .count();
    assert_eq!(same, 2, "both makers' parts are offered");
    assert!(!other.contains(&head), "the head is the part saved last");
}

/// A tab character pasted into a PLC card's pin pattern (or any other field of the PLC form) never stops the
/// program: an invalid pin pattern is refused in words at `plc.pin_of`, and correcting it lets the part save.
#[test]
fn a_tab_in_a_plc_card_pin_pattern_is_refused_and_never_panics() {
    let tmp = Tmp::new("plc-pin-pattern-tab");
    let mut s = new_project(&tmp);
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    for (field, value) in [("plc.role", "module"), ("plc.kind", "di"), ("plc.count", "8")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    // Pasting a tab into the pin pattern is refused in words on the field and at Save rather than panicking.
    done(
        &mut s,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "part_number", "value": "DI8-OWN-1"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.pin_of", "value": "X2\t{n+1}"}),
    );
    let says = |s: &ShellModel| {
        s.parts_place()
            .and_then(|p| p.sheet.as_ref())
            .and_then(|e| ew_viewmodel::shell::parts_place_state::Says::refused(&e.sheet, "plc.pin_of"))
            .map(|s| s.whole)
    };
    assert_eq!(
        says(&s).as_deref(),
        Some("Identifier contains a control character"),
        "tab in pin pattern has a capitalised field refusal"
    );
    done(&mut s, "view.language", json!({"value": "nl"}));
    assert_eq!(
        says(&s).as_deref(),
        Some("De identificatie bevat een stuurteken"),
        "tab in pin pattern has a capitalised Dutch field refusal"
    );
    done(&mut s, "view.language", json!({"value": "en"}));
    assert!(
        matches!(
            s.dispatch("parts.save", &json!({})),
            ew_viewmodel::shell::Outcome::Failed { .. }
        ),
        "saving with a tab in the pin pattern is refused"
    );
    // Correcting the pin pattern clears the message and lets the part save.
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.pin_of", "value": "X2:{n+1}"}),
    );
    assert!(
        s.parts_place()
            .and_then(|p| p.sheet.as_ref())
            .and_then(|e| e.sheet.message("plc.pin_of"))
            .is_none(),
        "valid pin pattern clears the message"
    );
    done(&mut s, "parts.save", json!({}));
    assert!(s.dialog().is_none(), "DI8-OWN-1 is saved");

    // Every field of the PLC form survives a pasted tab without panicking.
    done(&mut s, "parts.new", json!({"start": "cpu"}));
    for (field, value) in [("plc.role", "module"), ("plc.kind", "di"), ("plc.count", "4")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for member in ew_viewmodel::ew_api::PLC_MEMBERS {
        let field = format!("plc.{member}");
        let _ = s.dispatch("parts.field", &json!({"field": field, "value": "X2\t{n+1}"}));
    }
    s.shutdown();
}
