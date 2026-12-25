// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Doc 08 §7.2.1 "Which cable is proposed": the eleven rows of the specification's table plus the added rule-7 case
//! where a wire of a device's lead has a cross-section set by hand.

use crate::common;

use common::{Tmp, done, form, select_ids, tables};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, FormDialog, Mode, Outcome, ShellModel};
use serde_json::json;

fn value(f: &FormDialog, name: &str) -> String {
    f.fields
        .iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("no field {name}"))
        .value
        .clone()
}

fn option_words(f: &FormDialog, number: &str) -> Option<(String, String)> {
    let part = f.fields.iter().find(|x| x.name == "part")?;
    part.options
        .iter()
        .find(|(v, _)| v == number || v.ends_with(&format!(":{number}")))
        .cloned()
}

fn option_pos(f: &FormDialog, number: &str) -> Option<usize> {
    let part = f.fields.iter().find(|x| x.name == "part")?;
    part.options
        .iter()
        .position(|(v, _)| v == number || v.ends_with(&format!(":{number}")))
}

fn set_wire_csa(s: &mut ShellModel, wire: &str, csa: &str) {
    done(
        s,
        "command.run",
        json!({
            "cmd": "fields.set",
            "params": {
                "kind": "connection",
                "targets": [wire],
                "path": "overrides.csa",
                "value": csa
            }
        }),
    );
}

/// Deletes `-103W1` on page 103 and returns the four motor wires `(u1, v1, w1, pe)` in that order.
fn motor_wires(s: &mut ShellModel, tmp: &Tmp) -> [String; 4] {
    done(
        s,
        "command.run",
        json!({"cmd": "cable.delete", "params": {"cable": {"ref": "tag:-103W1"}}}),
    );
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let find = |pin: &str| -> String {
        tables(s)
            .connections
            .iter()
            .map(|c| c.id)
            .find(|w| {
                session
                    .connection_words("103", *w)
                    .is_some_and(|t| t.english().contains(&format!("-103M1:{pin}")))
            })
            .unwrap_or_else(|| panic!("no motor wire for -103M1:{pin}"))
            .to_string()
    };
    [find("U1"), find("V1"), find("W1"), find("PE")]
}

/// Returns `count` plain 0.75 mm² non-PE wires on page 104.
fn control_wires_104(s: &mut ShellModel, tmp: &Tmp, count: usize) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let wires: Vec<String> = tables(s)
        .connections
        .iter()
        .filter(|c| c.kind == "wire")
        .filter(|c| {
            let sheet = session.property_sheet(&[c.id]);
            let csa = ew_viewmodel::properties::find_row(&sheet, "connection/derived.csa")
                .map(|(_, r)| ew_viewmodel::properties::value_text(r))
                .unwrap_or_default();
            let pot = ew_viewmodel::properties::find_row(&sheet, "connection/derived.potential")
                .map(|(_, r)| ew_viewmodel::properties::value_text(r))
                .unwrap_or_default();
            csa.starts_with("0.75") && !pot.contains("PE")
        })
        .take(count)
        .map(|c| c.id.to_string())
        .collect();
    assert_eq!(wires.len(), count, "expected {count} 0.75 mm² wires on page 104");
    wires
}

/// Deletes `-104W2` and `-104W3` if present and returns the three wires ending at sensor `tag` on page 104.
fn sensor_wires(s: &mut ShellModel, tmp: &Tmp, tag: &str) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let wires: Vec<Uuid> = tables(s)
        .connections
        .iter()
        .map(|c| c.id)
        .filter(|w| {
            session
                .connection_words("104", *w)
                .is_some_and(|t| t.english().contains(&format!("{tag}:")))
        })
        .collect();
    assert_eq!(wires.len(), 3, "{tag}");
    if let Some(cable) = session.cable_of_wire(wires[0]) {
        done(s, "cable.delete", json!({"cable": cable.to_string()}));
    }
    wires.into_iter().map(|w| w.to_string()).collect()
}

/// Row 1: motor's U1, V1, W1 of 2.5 mm² -> proposes EW-GEN-CBL-16 (4G2.5); sensor cable stands lower, "thinner than
/// the wires".
#[test]
fn motor_three_phases_propose_4g25_and_mark_sensor_cable_thinner() {
    let tmp = Tmp::new("proposal-motor-3ph");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-16");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-16");
    let (_, c29_words) = option_words(&f, "EW-GEN-CBL-29").expect("EW-GEN-CBL-29 in list");
    assert!(
        c29_words.contains("thinner than the wires"),
        "sensor cable must say thinner than the wires: {c29_words}"
    );
    assert!(
        option_pos(&f, "EW-GEN-CBL-16").unwrap() < option_pos(&f, "EW-GEN-CBL-29").unwrap(),
        "4G2.5 must rank above thinner sensor cable"
    );
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "Enter makes the proposed cable");
}

/// Row 2: motor's two phases (2.5 mm²) -> proposes EW-GEN-CBL-15 (3G2.5), not thinner 2X1.5.
#[test]
fn motor_two_phases_propose_3g25_not_2x15() {
    let tmp = Tmp::new("proposal-motor-2ph");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, _, _] = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &[u1, v1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-15");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-15");
    let (_, c10_words) = option_words(&f, "EW-GEN-CBL-10").expect("EW-GEN-CBL-10 in list");
    assert!(
        c10_words.contains("thinner than the wires"),
        "2X1.5 must say thinner than the wires: {c10_words}"
    );
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 3: motor with its PE (2.5 mm²) -> proposes EW-GEN-CBL-16 (4G2.5).
#[test]
fn motor_with_pe_proposes_4g25() {
    let tmp = Tmp::new("proposal-motor-pe");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let wires = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &wires);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-16");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-16");
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 4: three control wires of 0.75 mm² propose EW-GEN-CBL-6 (4G0.75); two of them propose EW-GEN-CBL-4 (2X0.75).
#[test]
fn control_wires_propose_4g075_for_three_and_2x075_for_two() {
    let tmp = Tmp::new("proposal-control");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let ws = control_wires_104(&mut s, &tmp, 3);
    select_ids(&mut s, &ws);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-6");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-6");
    done(&mut s, "ui.dismiss", json!({}));

    select_ids(&mut s, &ws[..2]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-4");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-4");
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 5: three wires of 1 mm² -> proposes EW-GEN-CBL-11 (4G1.5, nearest above).
#[test]
fn three_wires_of_1mm2_propose_4g15_nearest_above() {
    let tmp = Tmp::new("proposal-1mm2");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    for w in [&u1, &v1, &w1] {
        set_wire_csa(&mut s, w, "1");
    }
    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-11");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-11");
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 6: one wire of 0.75 and two of 2.5 mm² -> proposes EW-GEN-CBL-16 (thickest wire counts) and the note under Type
/// explains the thickest wire's size.
#[test]
fn mixed_075_and_25_wires_propose_4g25_by_thickest_wire() {
    let tmp = Tmp::new("proposal-mixed-size");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    set_wire_csa(&mut s, &u1, "0.75");
    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-16");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-16");
    let note = s.form_note(&f, "type").unwrap_or_default();
    assert!(
        note.contains("2.5 mm² is the size of "),
        "note must explain the thickest wire (2.5 mm²): {note}"
    );
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 7: three phases of 16 mm² -> no part, no type, rule 5's line, and Enter makes nothing.
#[test]
fn three_phases_of_16mm2_propose_nothing_and_enter_makes_nothing() {
    let tmp = Tmp::new("proposal-16mm2");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    for w in [&u1, &v1, &w1] {
        set_wire_csa(&mut s, w, "16");
    }
    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "");
    assert_eq!(value(&f, "type"), "");
    let note = s.form_note(&f, "type").unwrap_or_default();
    assert!(
        note.contains(
            "No cable part here fits 3X16. Type 3X16 for a cable without a part, or choose one from the list."
        ),
        "rule 5 note missing: {note}"
    );
    // Enter makes nothing: the form stays open asking for Size or part number.
    let out = s.submit_form();
    assert!(
        matches!(out, Outcome::Failed { .. }),
        "Enter must not make a cable: {out:?}"
    );
    assert!(
        matches!(s.dialog(), Some(Dialog::Form(f)) if f.error.is_some()),
        "form must stay open with an error"
    );
}

/// Row 8: an own cable part 3X2.5 beats 4G2.5 for the motor's three phases (no spare core).
#[test]
fn own_3x25_cable_beats_4g25_for_motor_three_phases() {
    let tmp = Tmp::new("proposal-own-3x25");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &[u1.clone(), v1.clone(), w1.clone()]);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("part", "<new cable type>");
    for (field, text) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-3X2.5"),
        ("cable.cores", "3"),
        ("cable.pe", "false"),
        ("cable.csa", "2.5"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": text}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "ui.dismiss", json!({}));

    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "OWN-3X2.5");
    assert_eq!(value(&f, "type"), "OWN-3X2.5");
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 9: an own cable part with three cores and no cross-section is listed with "no cross-section", never proposed,
/// and can be chosen by hand.
#[test]
fn own_3core_cable_without_csa_is_listed_not_proposed_and_choosable() {
    let tmp = Tmp::new("proposal-own-nocsa");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    // An own copy of a bus cable part without cross-sections on its cores.
    done(&mut s, "parts.open", json!({"part": "EW-GEN-CBL-27"}));
    done(&mut s, "parts.own", json!({}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "part_number", "value": "OWN-NOCSA-3"}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-16");
    let (val, words) = option_words(&f, "OWN-NOCSA-3").expect("OWN-NOCSA-3 in list");
    assert_eq!(val, "OWN-NOCSA-3", "must be choosable (not skipped)");
    assert!(
        words.contains("no cross-section"),
        "must say no cross-section: {words}"
    );
    s.set_form_field("part", "OWN-NOCSA-3");
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 10: choosing the sensor cable EW-GEN-CBL-29 for the motor by hand succeeds, and EW-POT-024 names it.
#[test]
fn choosing_sensor_cable_for_motor_by_hand_applies_and_triggers_ew_pot_024() {
    let tmp = Tmp::new("proposal-hand-thinner");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &[u1, v1, w1]);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("part", "EW-GEN-CBL-29");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "thinner cable chosen by hand applies");

    done(&mut s, "messages.show", json!({"on": true}));
    let hits: Vec<String> = s
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .map(|t| {
            t.nodes
                .iter()
                .filter(|n| n.cells.get(1).is_some_and(|c| c == "EW-POT-024"))
                .map(|n| n.cells.join(" | "))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !hits.is_empty(),
        "EW-POT-024 must report the thin 0.25 cable behind the motor's protection"
    );
}

/// Row 11: a sensor's BN, BK, BU wires propose EW-GEN-CBL-29 (3X0.25), or what the last such sensor has.
#[test]
fn sensor_lead_proposes_starter_sensor_cable_or_last_sensor_cable() {
    let tmp = Tmp::new("proposal-sensor-lead");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let b2 = sensor_wires(&mut s, &tmp, "-201B2");
    let b1 = sensor_wires(&mut s, &tmp, "-201B1");
    select_ids(&mut s, &b1);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-29");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-29");
    s.set_form_field("type", "3x0.34");
    assert_eq!(s.submit_form(), Outcome::Done);

    select_ids(&mut s, &b2);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "type"), "3X0.34");
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Added rule 7: a device with pins BN, BK, BU where a person gave one wire 1.5 mm² by hand follows rules 1 to 5,
/// so the thinner sensor cable EW-GEN-CBL-29 is not proposed.
#[test]
fn sensor_lead_with_hand_size_follows_rules_1_to_5_and_does_not_propose_sensor_cable() {
    let tmp = Tmp::new("proposal-lead-hand-size");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let _b2 = sensor_wires(&mut s, &tmp, "-201B2");
    let b1 = sensor_wires(&mut s, &tmp, "-201B1");
    set_wire_csa(&mut s, &b1[0], "1.5");
    select_ids(&mut s, &b1);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_ne!(
        value(&f, "part"),
        "EW-GEN-CBL-29",
        "thinner sensor cable must not be proposed when a wire was set to 1.5 mm² by hand"
    );
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-11");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-11");
}
