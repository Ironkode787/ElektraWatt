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

/// Deletes `-103W1` on page 103 and returns the five motor wires `(u1, v1, w1, pe, sh)` in that order.
fn motor_five_wires(s: &mut ShellModel, tmp: &Tmp) -> [String; 5] {
    done(
        s,
        "command.run",
        json!({"cmd": "cable.delete", "params": {"cable": {"ref": "tag:-103W1"}}}),
    );
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let find = |needle: &str| -> String {
        tables(s)
            .connections
            .iter()
            .map(|c| c.id)
            .find(|w| {
                session
                    .connection_words("103", *w)
                    .is_some_and(|t| t.english().contains(needle) && t.english().contains("-103M1:"))
            })
            .unwrap_or_else(|| panic!("no motor wire matching {needle}"))
            .to_string()
    };
    [
        find("-103M1:U1"),
        find("-103M1:V1"),
        find("-103M1:W1"),
        find("-X1031:PE"),
        find("-X1031:SH"),
    ]
}

/// Deletes `-103W1` on page 103 and returns the four motor wires `(u1, v1, w1, pe)` in that order.
fn motor_wires(s: &mut ShellModel, tmp: &Tmp) -> [String; 4] {
    let [u1, v1, w1, pe, _] = motor_five_wires(s, tmp);
    [u1, v1, w1, pe]
}

fn form_cores(f: &FormDialog) -> Vec<String> {
    f.table
        .as_ref()
        .expect("cores table")
        .rows
        .iter()
        .map(|r| r.cells.first().cloned().unwrap_or_default())
        .collect()
}

fn form_error(f: &FormDialog) -> String {
    f.error
        .as_ref()
        .and_then(ew_viewmodel::strings::Kept::words)
        .unwrap_or_default()
}

fn rename_terminal(s: &mut ShellModel, tag: &str, to: &str) {
    done(
        s,
        "command.run",
        json!({
            "cmd": "fields.set",
            "params": {
                "kind": "device",
                "targets": [{"ref": format!("tag:{tag}")}],
                "path": "terminal.designation",
                "value": to
            }
        }),
    );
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

/// A cable number two makers have is chosen with its maker: New cable type… saved under it comes back chosen, and
/// New cable… asks for the maker where the number alone is typed.
#[test]
fn a_cable_number_two_makers_have_is_chosen_with_its_maker() {
    let tmp = Tmp::new("proposal-two-makers");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, _] = motor_wires(&mut s, &tmp);
    for (maker, cores) in [("Acme", "3"), ("Borealis", "5")] {
        select_ids(&mut s, &[u1.clone(), v1.clone(), w1.clone()]);
        done(&mut s, "cable.from_wires", json!({}));
        s.set_form_field("part", "<new cable type>");
        for (field, text) in [
            ("manufacturer", maker),
            ("part_number", "FT 4"),
            ("cable.cores", cores),
            ("cable.pe", "false"),
            ("cable.csa", "2.5"),
        ] {
            done(&mut s, "parts.field", json!({"field": field, "value": text}));
        }
        done(&mut s, "parts.save", json!({}));
        if maker == "Borealis" {
            let f = form(&s);
            assert_eq!(value(&f, "part"), "Borealis FT 4");
            assert_eq!(value(&f, "type"), "Borealis FT 4");
            assert!(
                option_words(&f, "Acme FT 4").is_some(),
                "the other maker's part too"
            );
        }
        done(&mut s, "ui.dismiss", json!({}));
    }
    let Outcome::Failed { message } = s.dispatch("cable.new", &json!({"part": "FT 4"})) else {
        panic!("two makers have FT 4");
    };
    assert!(message.contains("Acme, Borealis"), "{message}");
    done(&mut s, "cable.new", json!({"part": "Borealis FT 4"}));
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

/// Row 4: the sample's motor with the wire from `-X1031:SH` to its PE proposes EW-GEN-CBL-25 (4G2.5 shielded) with
/// BN, BK, GY, GNYE, and SHIELD on the SH wire regardless of selection order, greys unshielded parts with
/// "no shield left for a shield's wire", and makes the cable on Enter or via EW-CORE-034's fix.
#[test]
fn motor_with_shield_wire_proposes_4g25_shielded_and_works_via_fix() {
    let tmp = Tmp::new("proposal-motor-shield");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, pe, sh] = motor_five_wires(&mut s, &tmp);

    // Select in reversed order: SH and PE before the three phases.
    select_ids(
        &mut s,
        &[sh.clone(), pe.clone(), w1.clone(), v1.clone(), u1.clone()],
    );
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-25");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-25");
    let row_core = |needle: &str| -> String {
        f.table
            .as_ref()
            .expect("cores table")
            .rows
            .iter()
            .find(|r| r.key.contains(needle))
            .unwrap_or_else(|| panic!("no row matching {needle}"))
            .cells[0]
            .clone()
    };
    assert_eq!(row_core("-X1031:SH"), "SHIELD");
    assert_eq!(row_core("-X1031:PE"), "GNYE");
    assert_eq!(row_core("-103M1:U1"), "BN");
    assert_eq!(row_core("-103M1:V1"), "BK");
    assert_eq!(row_core("-103M1:W1"), "GY");
    // Three list headings: Fitting, Can be chosen but do not fit, Cannot be chosen here.
    let part = f.fields.iter().find(|x| x.name == "part").expect("part");
    let headings: Vec<String> = part
        .options
        .iter()
        .filter_map(|(v, _)| s.form_option_heading(&f, "part", v))
        .collect();
    assert!(
        headings.iter().any(|h| h.starts_with("Fitting (")),
        "missing Fitting heading: {headings:?}"
    );
    assert!(
        headings
            .iter()
            .any(|h| h.starts_with("Can be chosen, but do not fit (")),
        "missing Can be chosen heading: {headings:?}"
    );
    assert!(
        headings.iter().any(|h| h.starts_with("Cannot be chosen here (")),
        "missing Cannot be chosen heading: {headings:?}"
    );
    let (c16_val, c16_words) = option_words(&f, "EW-GEN-CBL-16").expect("EW-GEN-CBL-16");
    assert!(
        s.form_option_disabled(&f, "part", &c16_val),
        "unshielded part must be greyed: {c16_words}"
    );
    assert!(
        c16_words.contains("no shield left for a shield's wire"),
        "unshielded reason: {c16_words}"
    );
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "Enter makes the shielded motor cable");

    // Undo and drive the same five wires through EW-CORE-034's quick fix.
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "messages.show", json!({"on": true}));
    done(
        &mut s,
        "navigator.filter",
        json!({"kind": "messages", "text": "EW-CORE-034"}),
    );
    done(&mut s, "messages.next", json!({}));
    done(&mut s, "messages.fix", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-25");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-25");
    assert!(
        form_cores(&f).iter().any(|c| c == "SHIELD"),
        "fix must assign SHIELD: {:?}",
        form_cores(&f)
    );
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 5: the sample's motor five wires with EW-GEN-CBL-25 typed and BN BK GY GNYE SHIELD given by hand is made.
#[test]
fn motor_with_shield_wire_and_hand_cores_is_made() {
    let tmp = Tmp::new("proposal-motor-shield-hand");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, pe, sh] = motor_five_wires(&mut s, &tmp);
    select_ids(&mut s, &[u1, v1, w1, pe, sh]);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("type", "EW-GEN-CBL-25");
    for (row, core) in ["BN", "BK", "GY", "GNYE", "SHIELD"].iter().enumerate() {
        s.set_form_table_cell(row, Some(0), core);
    }
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "hand-given cores must apply");
}

/// Row 6: the sample's motor where the shield terminal is renamed to S1 (not SH) proposes EW-GEN-CBL-25 as
/// ShieldFree, leaves both PE wires empty with rule 7's free-shield sentence, refuses Enter until GNYE and SHIELD are
/// given, and then makes the cable.
#[test]
fn motor_with_clamp_s1_proposes_shielded_leaves_pe_wires_empty_until_named() {
    let tmp = Tmp::new("proposal-motor-s1");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, pe, sh] = motor_five_wires(&mut s, &tmp);
    rename_terminal(&mut s, "-X1031:SH", "S1");
    select_ids(&mut s, &[u1, v1, w1, pe, sh]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-25");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-25");
    assert_eq!(form_cores(&f), ["BN", "BK", "GY", "", ""]);
    let err = form_error(&f);
    assert!(
        err.contains("gets no core") && err.contains("SHIELD"),
        "rule 7 free-shield sentence expected: {err}"
    );
    let out = s.submit_form();
    assert!(
        matches!(out, Outcome::Failed { .. }),
        "Enter must make nothing before PE and shield are named: {out:?}"
    );
    // The shield given, the wire left is the PE's own: it is told its core, not that the core is kept for a PE.
    s.set_form_table_cell(4, Some(0), "SHIELD");
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("the PE wire has no core yet")
    };
    assert!(
        message.contains("it is a protective conductor (PE or PEN). Type GNYE in its row."),
        "{message}"
    );
    s.set_form_table_cell(3, Some(0), "GNYE");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "cable made once GNYE and SHIELD given");
}

/// Row 7: two wires of 0.75 mm² and one from a terminal SH to PE propose EW-GEN-CBL-22 (2X0.75 shielded) with BN, BU,
/// SHIELD, made by Enter and also with the cores given by hand.
#[test]
fn two_075_wires_and_sh_propose_2x075_shielded() {
    let tmp = Tmp::new("proposal-2x075-sh");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, _, _, sh] = motor_five_wires(&mut s, &tmp);
    set_wire_csa(&mut s, &u1, "0.75");
    set_wire_csa(&mut s, &v1, "0.75");
    let sel = [u1, v1, sh];
    select_ids(&mut s, &sel);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-22");
    assert_eq!(value(&f, "type"), "EW-GEN-CBL-22");
    assert_eq!(form_cores(&f), ["BN", "BU", "SHIELD"]);
    assert_eq!(s.submit_form(), Outcome::Done);

    // Undo and apply again with the cores given by hand.
    done(&mut s, "edit.undo", json!({}));
    select_ids(&mut s, &sel);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("type", "EW-GEN-CBL-22");
    for (row, core) in ["BN", "BU", "SHIELD"].iter().enumerate() {
        s.set_form_table_cell(row, Some(0), core);
    }
    assert_eq!(s.submit_form(), Outcome::Done);
}

/// Row 9: choosing the shielded EW-GEN-CBL-25 for a motor without a shield's wire makes the cable with its shield
/// unconnected, and EW-CORE-037 reports it.
#[test]
fn shielded_cable_without_shield_wire_applies_and_triggers_ew_core_037() {
    let tmp = Tmp::new("proposal-unused-shield");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, pe] = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &[u1, v1, w1, pe]);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("part", "EW-GEN-CBL-25");
    let f = form(&s);
    assert_eq!(form_cores(&f), ["BN", "BK", "GY", "GNYE"]);
    assert_eq!(s.submit_form(), Outcome::Done);
    done(&mut s, "messages.show", json!({"on": true}));
    let has_037 = s.nav(NavKind::Messages).and_then(|n| n.table()).is_some_and(|t| {
        t.nodes
            .iter()
            .any(|n| n.cells.get(1).is_some_and(|c| c == "EW-CORE-037"))
    });
    assert!(has_037, "EW-CORE-037 must report the unconnected shield");
}

/// Row 10: typing EW-GEN-CBL-17 (5G2.5, no shield) for the motor with its shield names the shield's wire ("no shield
/// left for it"); giving it BU by hand makes the cable.
#[test]
fn unshielded_5g25_typed_for_motor_with_shield_names_shield_wire_and_accepts_hand_bu() {
    let tmp = Tmp::new("proposal-5g25-hand-bu");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let wires = motor_five_wires(&mut s, &tmp);
    select_ids(&mut s, &wires);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("type", "EW-GEN-CBL-17");
    let f = form(&s);
    assert_eq!(form_cores(&f), ["BN", "BK", "GY", "GNYE", ""]);
    let err = form_error(&f);
    assert!(
        err.contains("gets no core") && err.contains("no shield left"),
        "rule 7 shield-wire sentence expected: {err}"
    );
    s.set_form_table_cell(4, Some(0), "BU");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "hand-given BU must apply");
    // The shielded part for that cable: which wire is the shield's is not known. The refusal names the way, and it goes.
    done(&mut s, "select.set", json!({"refs": ["tag:-103W1"]}));
    done(&mut s, "part.choose", json!({"use": 0}));
    let Outcome::Failed { message } = s.dispatch("part.pick", &json!({"part": "EW-GEN-CBL-25"})) else {
        panic!("which wire is the shield's is not known")
    };
    assert!(
        message.contains("the shield is free. Open Cable… on a wire of -103W1"),
        "{message}"
    );
    // Cable… on one wire of the cable opens the whole cable.
    select_ids(&mut s, &wires[..1]);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("type", "EW-GEN-CBL-25");
    let cores = form_cores(&form(&s));
    let without = cores.iter().position(String::is_empty);
    s.set_form_table_cell(without.expect("the wire that was on BU"), Some(0), "SHIELD");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "made with its shield on the wire");
}

/// Row 11: two wires from SH1 and SH2 (to PE) on a part with one shield grey it with "no shield left for a shield's
/// wire"; typing it names the second wire, and giving SHIELD twice is refused.
#[test]
fn two_shield_wires_grey_single_shield_part_and_refuse_duplicate_shield() {
    let tmp = Tmp::new("proposal-two-shields");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [_, _, _, pe, sh] = motor_five_wires(&mut s, &tmp);
    rename_terminal(&mut s, "-X1031:PE", "SH1");
    rename_terminal(&mut s, "-X1031:SH", "SH2");
    select_ids(&mut s, &[pe, sh]);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "");
    assert_eq!(value(&f, "type"), "");
    let note = s.form_note(&f, "type").unwrap_or_default();
    assert!(
        note.contains("No cable part here can take these wires. New cable type…"),
        "every part is greyed, so none is to be chosen: {note}"
    );
    let (c22_val, c22_words) = option_words(&f, "EW-GEN-CBL-22").expect("EW-GEN-CBL-22");
    assert!(
        s.form_option_disabled(&f, "part", &c22_val),
        "greyed: {c22_words}"
    );
    assert!(
        c22_words.contains("no shield left for a shield's wire"),
        "reason: {c22_words}"
    );
    s.set_form_field("type", "EW-GEN-CBL-22");
    let f = form(&s);
    assert_eq!(form_cores(&f), ["SHIELD", ""]);
    let err = form_error(&f);
    assert!(
        err.contains("gets no core") && err.contains("no shield left"),
        "second shield wire named: {err}"
    );
    s.set_form_table_cell(1, Some(0), "SHIELD");
    let out = s.submit_form();
    assert!(
        matches!(out, Outcome::Failed { .. }),
        "duplicate SHIELD must be refused: {out:?}"
    );
}

/// Row 12: an own part 4G2.5 with Shielded ticked fits the sample's five wires as the starter's does; after making
/// one with it, the own part comes first on the next opening.
#[test]
fn own_shielded_4g25_fits_motor_and_comes_first_after_use() {
    let tmp = Tmp::new("proposal-own-4g25-sh");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let [u1, v1, w1, pe, sh] = motor_five_wires(&mut s, &tmp);
    let sel = [u1, v1, w1, pe, sh];
    select_ids(&mut s, &sel);
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("part", "<new cable type>");
    for (field, text) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-4G2.5-SH"),
        ("cable.cores", "4"),
        ("cable.pe", "true"),
        ("cable.csa", "2.5"),
        ("cable.shield", "true"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": text}));
    }
    done(&mut s, "parts.save", json!({}));
    let f = form(&s);
    assert_eq!(value(&f, "part"), "OWN-4G2.5-SH");
    assert_eq!(form_cores(&f), ["BN", "BK", "GY", "GNYE", "SHIELD"]);
    assert_eq!(s.submit_form(), Outcome::Done);

    // Detach the wires while keeping the cable holding OWN-4G2.5-SH so the own part ranks first on next open.
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "connection", "targets": sel, "path": "kind", "value": "wire"}}),
    );
    select_ids(&mut s, &sel);
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(
        value(&f, "part"),
        "OWN-4G2.5-SH",
        "own shielded part used last must come first"
    );
}

/// Row 13: another part without a shield for a cable whose shield carries a wire (`-103W1`) is greyed in the part
/// dialog and refused by `part.assign`, with the same reason ("no shield left for a shield's wire").
#[test]
fn unshielded_part_for_shielded_cable_is_greyed_and_refused_with_same_reason() {
    let tmp = Tmp::new("proposal-part-assign-shield");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    // Open the part dialog on -103W1 (whose shield carries -X1031:SH -> -103M1:PE).
    done(&mut s, "select.set", json!({"refs": ["tag:-103W1"]}));
    done(&mut s, "part.choose", json!({}));
    let dialog_reason = match s.dialog() {
        Some(Dialog::Parts(ew_viewmodel::shell::parts::dialogs::PartsDialog::PartChoose(c))) => {
            let idx = c
                .offers
                .iter()
                .position(|o| o.part_number == "EW-GEN-CBL-16")
                .expect("EW-GEN-CBL-16 in part dialog");
            assert!(!c.offers[idx].stands, "EW-GEN-CBL-16 must be greyed");
            c.misfit(idx).expect("misfit reason for EW-GEN-CBL-16")
        }
        other => panic!("expected part chooser: {other:?}"),
    };
    assert_eq!(dialog_reason, "no shield left for a shield's wire");
    done(&mut s, "ui.dismiss", json!({}));

    // Assign EW-GEN-CBL-16 to -103W1 via script (`part.assign`): refused with the same reason.
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let cbl16 = session
        .layout_part_offers("cable")
        .into_iter()
        .find(|o| o.number == "EW-GEN-CBL-16")
        .expect("EW-GEN-CBL-16 offer");
    let out = s.dispatch(
        "command.run",
        &json!({
            "cmd": "part.assign",
            "params": {
                "devices": [{"ref": "tag:-103W1"}],
                "part": cbl16.part.to_string(),
                "copies": cbl16.copies,
                "mode": "replace"
            }
        }),
    );
    match out {
        Outcome::Failed { message } => assert!(
            message.contains(&dialog_reason),
            "script refusal must contain the same reason `{dialog_reason}`: {message}"
        ),
        other => panic!("expected refusal from part.assign: {other:?}"),
    }
}

/// Adds a terminal `desig` on strip `-X1041` (`same_strip == true`) or another strip (`same_strip == false`),
/// reusing `-X1041`'s terminal FnDef, and returns its function UUID string.
fn add_terminal_on_strip(s: &mut ShellModel, tmp: &Tmp, same_strip: bool, desig: &str) -> String {
    let x1041_fn = tables(s)
        .cps
        .iter()
        .find(|c| c.label.starts_with("-X1041:") && c.label.ends_with("/a"))
        .expect("a terminal of -X1041 on page 104")
        .function
        .to_string();
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let q = session.query();
    let (_, f1041) = q
        .functions()
        .iter()
        .find(|(id, _)| id.as_uuid().to_string() == x1041_fn)
        .expect("-X1041 terminal function");
    let fndef_id = f1041.def;
    let strip_1041 = q
        .devices()
        .get(f1041.device.expect("terminal device"))
        .and_then(|d| d.aspects.terminal.as_ref())
        .expect("terminal aspect")
        .strip;
    let strip_id = if same_strip {
        strip_1041
    } else {
        q.devices()
            .iter()
            .find(|(id, d)| d.aspects.strip.is_some() && *id != strip_1041)
            .map(|(id, _)| id)
            .expect("another terminal strip in sample")
    };
    let strip_str = strip_id.to_string();
    let fndef_str = fndef_id.to_string();
    drop(q);
    drop(session);
    done(
        s,
        "command.run",
        json!({
            "cmd": "terminal.add",
            "params": {
                "strip": strip_str,
                "fndef": fndef_str,
                "terminals": [{"designation": desig}]
            }
        }),
    );
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let q = session.query();
    q.devices()
        .iter()
        .find(|(_, d)| {
            d.aspects
                .terminal
                .as_ref()
                .is_some_and(|t| t.strip == strip_id && t.designation.as_str() == desig)
        })
        .and_then(|(dev_id, _)| {
            q.functions()
                .iter()
                .find(|(_, f)| f.device == Some(dev_id))
                .map(|(fid, _)| fid.to_string())
        })
        .unwrap_or_else(|| panic!("added terminal {desig} not found"))
}

/// Draws a 0.75 mm² wire on page 104 from `(fn_a, 1)` to `(fn_b, 0)` (optionally defining a potential of `ptype`
/// with no voltage at `(fn_a, 1)`) and returns the new wire's UUID string.
fn draw_terminal_wire_104(
    s: &mut ShellModel,
    tmp: &Tmp,
    fn_a: &str,
    fn_b: &str,
    ptype: Option<(&str, &str)>,
) -> String {
    let t = tables(s);
    let before: std::collections::BTreeSet<Uuid> = t.connections.iter().map(|c| c.id).collect();
    let page_104 = t.page.to_string();
    done(
        s,
        "command.run",
        json!({
            "cmd": "connection.draw",
            "params": {
                "page": page_104,
                "a": {"cp": {"function": fn_a, "idx": 1}},
                "b": {"cp": {"function": fn_b, "idx": 0}}
            }
        }),
    );
    if let Some((pot_name, pt)) = ptype {
        done(
            s,
            "command.run",
            json!({
                "cmd": "potential.define",
                "params": {
                    "at": {"cp": {"function": fn_a, "idx": 1}},
                    "name": pot_name,
                    "ptype": pt
                }
            }),
        );
    }
    let wire_id = tables(s)
        .connections
        .iter()
        .map(|c| c.id)
        .find(|id| !before.contains(id))
        .expect("new terminal wire")
        .to_string();
    set_wire_csa(s, &wire_id, "0.75");
    let _ = tmp;
    wire_id
}

/// Doc 08 §7.2.1 rule 8: an end named `SH`, `SH<n>` or `SHIELD` (any case) counts as the shield's ONLY where the
/// wire's potential says PE or FE; every other wire (PLC signal, M without voltage, Signal, PEN, untyped, live phase)
/// is not taken as the shield, and a PEN takes a green-yellow core.
#[test]
fn live_or_other_pin_wires_named_sh_are_not_taken_for_shield() {
    #[derive(Clone, Copy)]
    enum Case {
        PhaseFromShTerminal,
        PhaseAtMotorPinSh,
        PhaseAddedToExistingShielded,
        PlcSignalSh4ToTerminal,
        MWithoutVoltageToTerminal,
        SignalToTerminal,
        PenToTerminal,
        UntypedToTerminal,
        PeAtShTaken,
        PeAtLowercaseShTaken,
        FeAtShTaken,
    }
    let rows: &[(&str, Case, Option<&str>, &str, &str)] = &[
        (
            "1L1 from terminal SH to -103M1:U1",
            Case::PhaseFromShTerminal,
            Some("EW-GEN-CBL-16"),
            "-103M1:U1",
            "BN",
        ),
        (
            "1L1 at motor pin SH",
            Case::PhaseAtMotorPinSh,
            Some("EW-GEN-CBL-16"),
            "-103M1:SH",
            "BN",
        ),
        (
            "1L1 added to existing EW-GEN-CBL-25 (GY free)",
            Case::PhaseAddedToExistingShielded,
            None,
            "-103M1:U1",
            "GY",
        ),
        (
            "PLC signal from -X1041:SH4 to another strip's terminal 7",
            Case::PlcSignalSh4ToTerminal,
            Some("EW-GEN-CBL-4"),
            "-X1041:SH4",
            "BN",
        ),
        (
            "M without voltage from -X1041:SH to another strip's terminal 7",
            Case::MWithoutVoltageToTerminal,
            Some("EW-GEN-CBL-4"),
            "a connection point of another page",
            "BN",
        ),
        (
            "Signal from -X1041:SH to another strip's terminal 7",
            Case::SignalToTerminal,
            Some("EW-GEN-CBL-4"),
            "a connection point of another page",
            "BN",
        ),
        (
            "PEN from -X1041:SH to another strip's terminal 7",
            Case::PenToTerminal,
            Some("EW-GEN-CBL-5"),
            "a connection point of another page",
            "GNYE",
        ),
        (
            "untyped wire from -X1041:SH to another strip's terminal 7",
            Case::UntypedToTerminal,
            Some("EW-GEN-CBL-4"),
            "a connection point of another page",
            "BN",
        ),
        (
            "PE wire at -X1031:SH taken",
            Case::PeAtShTaken,
            Some("EW-GEN-CBL-25"),
            "-X1031:SH",
            "SHIELD",
        ),
        (
            "PE wire at lowercase -X1031:sh taken",
            Case::PeAtLowercaseShTaken,
            Some("EW-GEN-CBL-25"),
            "-X1031:sh",
            "SHIELD",
        ),
        (
            "FE wire from -X1041:SH to another strip's terminal 7 taken",
            Case::FeAtShTaken,
            Some("EW-GEN-CBL-22"),
            "a connection point of another page",
            "SHIELD",
        ),
    ];
    let mut failures: Vec<String> = Vec::new();
    for (label, case, want_part, wire_needle, want_core) in rows {
        let tmp = Tmp::new(&format!("proposal-r8-{}", *case as u8));
        let folio = match case {
            Case::PhaseFromShTerminal
            | Case::PhaseAtMotorPinSh
            | Case::PhaseAddedToExistingShielded
            | Case::PeAtShTaken
            | Case::PeAtLowercaseShTaken => "103",
            Case::PlcSignalSh4ToTerminal
            | Case::MWithoutVoltageToTerminal
            | Case::SignalToTerminal
            | Case::PenToTerminal
            | Case::UntypedToTerminal
            | Case::FeAtShTaken => "104",
        };
        let mut s = tmp.sample_in(Mode::Gui, true, folio);
        match case {
            Case::PhaseFromShTerminal => {
                let [u1, v1, w1, pe, _] = motor_five_wires(&mut s, &tmp);
                rename_terminal(&mut s, "-X1031:SH", "S0");
                rename_terminal(&mut s, "-X1031:U", "SH");
                select_ids(&mut s, &[u1, v1, w1, pe]);
            }
            Case::PhaseAtMotorPinSh => {
                let [u1, v1, w1, pe, _] = motor_five_wires(&mut s, &tmp);
                // Rename motor pin U1 (cp idx 0) to SH.
                let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
                let q = session.query();
                let u1_id = ew_viewmodel::ew_api::output::Id::from_uuid(u1.parse().unwrap());
                let conn = q.connections().get(u1_id).expect("u1 connection");
                let motor_fn = [&conn.a, &conn.b]
                    .into_iter()
                    .filter_map(|e| e.function())
                    .find(|f| {
                        q.functions()
                            .get(*f)
                            .and_then(|func| func.device)
                            .and_then(|d| q.devices().get(d))
                            .is_some_and(|d| d.aspects.terminal.is_none())
                    })
                    .expect("-103M1 function")
                    .to_string();
                drop(q);
                drop(session);
                done(
                    &mut s,
                    "command.run",
                    json!({
                        "cmd": "fields.set",
                        "params": {
                            "kind": "function",
                            "targets": [motor_fn],
                            "path": "cp_overrides",
                            "value": [{"idx": 0, "designation": "SH"}]
                        }
                    }),
                );
                select_ids(&mut s, &[u1, v1, w1, pe]);
            }
            Case::PhaseAddedToExistingShielded => {
                let [u1, v1, w1, pe, _] = motor_five_wires(&mut s, &tmp);
                // Make EW-GEN-CBL-25 on v1, w1, pe so GY and SHIELD are both free; then add u1 from terminal SH.
                select_ids(&mut s, &[v1.clone(), w1.clone(), pe.clone()]);
                done(&mut s, "cable.from_wires", json!({}));
                s.set_form_field("part", "EW-GEN-CBL-25");
                assert_eq!(s.submit_form(), Outcome::Done);
                rename_terminal(&mut s, "-X1031:SH", "S0");
                rename_terminal(&mut s, "-X1031:U", "SH");
                select_ids(&mut s, &[u1, v1, w1, pe]);
            }
            Case::PlcSignalSh4ToTerminal => {
                done(
                    &mut s,
                    "command.run",
                    json!({"cmd": "cable.delete", "params": {"cable": {"ref": "tag:-104W1"}}}),
                );
                done(
                    &mut s,
                    "select.set",
                    json!({"refs": ["wire:-104B1:14 -> -X1041:2/b"]}),
                );
                done(&mut s, "edit.delete_selection", json!({}));
                rename_terminal(&mut s, "-X1041:2", "SH4");
                let term_7 = add_terminal_on_strip(&mut s, &tmp, false, "7");
                done(&mut s, "file.save", json!({}));
                let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
                let q = session.query();
                let sh4_fn = q
                    .devices()
                    .iter()
                    .find(|(_, d)| {
                        d.aspects
                            .terminal
                            .as_ref()
                            .is_some_and(|t| t.designation.as_str() == "SH4")
                    })
                    .and_then(|(dev_id, _)| {
                        q.functions()
                            .iter()
                            .find(|(_, f)| f.device == Some(dev_id))
                            .map(|(fid, _)| fid.to_string())
                    })
                    .expect("-X1041:SH4 function");
                drop(q);
                drop(session);
                let plc_wire = draw_terminal_wire_104(&mut s, &tmp, &sh4_fn, &term_7, None);
                let companion = tables(&s)
                    .connections
                    .iter()
                    .find(|c| {
                        let (session, _) =
                            Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
                        session
                            .connection_words("104", c.id)
                            .is_some_and(|w| w.english().contains("-104B1:13"))
                    })
                    .expect("companion 24V wire")
                    .id
                    .to_string();
                select_ids(&mut s, &[companion, plc_wire]);
            }
            Case::MWithoutVoltageToTerminal
            | Case::SignalToTerminal
            | Case::PenToTerminal
            | Case::UntypedToTerminal
            | Case::FeAtShTaken => {
                done(
                    &mut s,
                    "command.run",
                    json!({"cmd": "cable.delete", "params": {"cable": {"ref": "tag:-104W1"}}}),
                );
                let sh_fn = add_terminal_on_strip(&mut s, &tmp, true, "SH");
                let term_7 = add_terminal_on_strip(&mut s, &tmp, false, "7");
                let ptype = match case {
                    Case::MWithoutVoltageToTerminal => Some(("M0", "m")),
                    Case::SignalToTerminal => Some(("SIG1", "signal")),
                    Case::PenToTerminal => Some(("PEN1", "pen")),
                    Case::UntypedToTerminal => None,
                    Case::FeAtShTaken => Some(("FE1", "fe")),
                    _ => unreachable!(),
                };
                let test_wire = draw_terminal_wire_104(&mut s, &tmp, &sh_fn, &term_7, ptype);
                done(&mut s, "file.save", json!({}));
                let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
                let companion = tables(&s)
                    .connections
                    .iter()
                    .find(|c| {
                        session
                            .connection_words("104", c.id)
                            .is_some_and(|w| w.english().contains("-104B1:13"))
                    })
                    .expect("companion 24V wire")
                    .id
                    .to_string();
                drop(session);
                select_ids(&mut s, &[companion, test_wire]);
            }
            Case::PeAtShTaken => {
                let [u1, v1, w1, pe, sh] = motor_five_wires(&mut s, &tmp);
                select_ids(&mut s, &[u1, v1, w1, pe, sh]);
            }
            Case::PeAtLowercaseShTaken => {
                let [u1, v1, w1, pe, sh] = motor_five_wires(&mut s, &tmp);
                rename_terminal(&mut s, "-X1031:SH", "sh");
                select_ids(&mut s, &[u1, v1, w1, pe, sh]);
            }
        }
        done(&mut s, "cable.from_wires", json!({}));
        let f = form(&s);
        if let Some(part) = want_part {
            let got_part = value(&f, "part");
            if got_part != *part {
                failures.push(format!("{label}: part got {got_part:?}, want {part:?}"));
                continue;
            }
        }
        let rows_table = &f.table.as_ref().expect("cores table").rows;
        let got_core = rows_table
            .iter()
            .find(|r| r.key.contains(wire_needle))
            .map(|r| r.cells.first().cloned().unwrap_or_default());
        let Some(got_core) = got_core else {
            let keys: Vec<&str> = rows_table.iter().map(|r| r.key.as_str()).collect();
            failures.push(format!("{label}: no row matching {wire_needle} in {keys:?}"));
            continue;
        };
        if got_core != *want_core {
            failures.push(format!(
                "{label}: core for {wire_needle} got {got_core:?}, want {want_core:?}"
            ));
            continue;
        }
        if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(s.submit_form(), Outcome::Done);
        })) {
            failures.push(format!("{label}: submit failed: {err:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "rule 8 table failures:\n{}",
        failures.join("\n")
    );
}

/// Renames the three pins of `-201B1` on page 104 from `BN, BK, BU` to `1, 4, 3` so it is an ordinary sensor rather
/// than a colour-named lead, and returns `[wire_24v, wire_signal, wire_0v]`.
fn numbered_sensor_wires(s: &mut ShellModel, tmp: &Tmp) -> [String; 3] {
    let _b2 = sensor_wires(s, tmp, "-201B2");
    let b1 = sensor_wires(s, tmp, "-201B1");
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
    let q = session.query();
    let find_wire = |pin: &str| -> String {
        b1.iter()
            .find(|w| {
                w.parse()
                    .ok()
                    .and_then(|id| session.connection_words("104", id))
                    .is_some_and(|t| t.english().contains(&format!("-201B1:{pin}")))
            })
            .unwrap_or_else(|| panic!("no -201B1:{pin} wire"))
            .clone()
    };
    let w_bn = find_wire("BN");
    let w_bk = find_wire("BK");
    let w_bu = find_wire("BU");
    let conn_id = ew_viewmodel::ew_api::output::Id::from_uuid(w_bn.parse().unwrap());
    let conn = q.connections().get(conn_id).expect("BN wire");
    let sensor_fn = [&conn.a, &conn.b]
        .into_iter()
        .filter_map(|e| e.function())
        .find(|f| {
            q.functions()
                .get(*f)
                .and_then(|func| func.device)
                .and_then(|d| q.devices().get(d))
                .is_some_and(|d| d.aspects.terminal.is_none())
        })
        .expect("-201B1 function")
        .to_string();
    drop(q);
    drop(session);
    done(
        s,
        "command.run",
        json!({
            "cmd": "fields.set",
            "params": {
                "kind": "function",
                "targets": [sensor_fn],
                "path": "cp_overrides",
                "value": [
                    {"idx": 0, "designation": "1"},
                    {"idx": 1, "designation": "4"},
                    {"idx": 2, "designation": "3"}
                ]
            }
        }),
    );
    [w_bn, w_bk, w_bu]
}

/// Returns the wire UUIDs on the current page connected to `pin` (e.g. `"-H2:X1"`).
fn wire_at_pin(s: &mut ShellModel, pin: &str) -> String {
    let cp = tables(s)
        .cps
        .iter()
        .find(|c| c.label == pin)
        .unwrap_or_else(|| panic!("no CP {pin}"))
        .at;
    tables(s)
        .connections
        .iter()
        .find(|c| c.polyline.first() == Some(&cp) || c.polyline.last() == Some(&cp))
        .unwrap_or_else(|| panic!("no wire at {pin}"))
        .id
        .to_string()
}

/// Doc 08 §7.2.1 rule 1: a shared return's cabinet size (2.5 mm² behind C16) does not size a cable of
/// thinner circuits; `ew_derive::own_csa` decides each wire's own size, falling back to drawn size only when no wire
/// has one of its own, and the note under Type says so in English and Dutch when the form goes under a drawn size.
#[test]
fn a_shared_returns_cabinet_size_sizes_no_cable_of_thinner_circuits() {
    use crate::infeeds::clamps;
    use crate::own_sources::{SOURCES, field, make, place, save};
    use crate::supply_form::{strip, terminals, wire};

    let mut failures: Vec<String> = Vec::new();
    let ew_pot_024_count = |s: &mut ShellModel| -> usize {
        done(s, "messages.show", json!({"on": true}));
        s.nav(NavKind::Messages)
            .and_then(|n| n.table())
            .map(|t| {
                t.nodes
                    .iter()
                    .filter(|n| n.cells.get(1).is_some_and(|c| c == "EW-POT-024"))
                    .count()
            })
            .unwrap_or(0)
    };

    // 1. Sensor with numbered pins 1/4/3 (24 V, signal, shared 0 V): EW-GEN-CBL-6, note in EN & NL, EW-POT-024 silent.
    {
        let tmp = Tmp::new("m8-sensor-143");
        let mut s = tmp.sample_in(Mode::Gui, true, "104");
        let [w24, wsig, w0v] = numbered_sensor_wires(&mut s, &tmp);
        select_ids(&mut s, &[w24.clone(), wsig.clone(), w0v.clone()]);
        done(&mut s, "cable.from_wires", json!({}));
        let f = form(&s);
        let got = value(&f, "part");
        if got != "EW-GEN-CBL-6" {
            failures.push(format!("sensor 1/4/3: part got {got:?}, want \"EW-GEN-CBL-6\""));
        }
        let note_en = s.form_note(&f, "type").unwrap_or_default();
        let want_en =
            "0V is 2.5 mm² in the cabinet, where it returns several circuits. Their sum is not checked.";
        if !note_en.contains(want_en) {
            failures.push(format!(
                "sensor 1/4/3 EN note missing under-drawn sentence: {note_en:?}"
            ));
        }
        done(&mut s, "ui.dismiss", json!({}));
        done(&mut s, "view.language", json!({"value": "nl"}));
        select_ids(&mut s, &[w24, wsig, w0v]);
        done(&mut s, "cable.from_wires", json!({}));
        let f_nl = form(&s);
        let note_nl = s.form_note(&f_nl, "type").unwrap_or_default();
        let want_nl =
            "0V is 2.5 mm² in de kast, als retour van meerdere stroomkringen. De som is niet gecontroleerd.";
        if !note_nl.contains(want_nl) {
            failures.push(format!(
                "sensor 1/4/3 NL note missing under-drawn sentence: {note_nl:?}"
            ));
        }
        done(&mut s, "view.language", json!({"value": "en"}));
        if s.submit_form() != Outcome::Done {
            failures.push("sensor 1/4/3: submit failed".into());
        } else if ew_pot_024_count(&mut s) != 0 {
            failures.push("sensor 1/4/3: EW-POT-024 fired on EW-GEN-CBL-6".into());
        }
    }

    // 2. Person's own cable part (made-up code OWN-SIG-3X0.75) beats EW-GEN-CBL-6 for the numbered sensor.
    {
        let tmp = Tmp::new("m8-own-cable");
        let mut s = tmp.sample_in(Mode::Gui, true, "104");
        let wires = numbered_sensor_wires(&mut s, &tmp);
        select_ids(&mut s, &wires);
        done(&mut s, "cable.from_wires", json!({}));
        s.set_form_field("part", "<new cable type>");
        for (fld, text) in [
            ("manufacturer", "Example"),
            ("part_number", "OWN-SIG-3X0.75"),
            ("cable.cores", "3"),
            ("cable.pe", "false"),
            ("cable.csa", "0.75"),
        ] {
            done(&mut s, "parts.field", json!({"field": fld, "value": text}));
        }
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "ui.dismiss", json!({}));
        select_ids(&mut s, &wires);
        done(&mut s, "cable.from_wires", json!({}));
        let got = value(&form(&s), "part");
        if got != "OWN-SIG-3X0.75" {
            failures.push(format!(
                "own cable OWN-SIG-3X0.75: part got {got:?}, want \"OWN-SIG-3X0.75\""
            ));
        }
    }

    // 3. Shielded sensor (24 V, shared 0 V, SH on PE): EW-GEN-CBL-22 (2X0.75 shielded).
    {
        let tmp = Tmp::new("m8-shielded-sensor");
        let mut s = tmp.sample_in(Mode::Gui, true, "104");
        let [w24, _, w0v] = numbered_sensor_wires(&mut s, &tmp);
        let sh_fn = add_terminal_on_strip(&mut s, &tmp, true, "SH");
        let term_7 = add_terminal_on_strip(&mut s, &tmp, false, "7");
        let sh_wire = draw_terminal_wire_104(&mut s, &tmp, &sh_fn, &term_7, Some(("PE1", "pe")));
        select_ids(&mut s, &[w24, w0v, sh_wire]);
        done(&mut s, "cable.from_wires", json!({}));
        let got = value(&form(&s), "part");
        if got != "EW-GEN-CBL-22" {
            failures.push(format!(
                "shielded sensor: part got {got:?}, want \"EW-GEN-CBL-22\""
            ));
        }
    }

    // 4. 2.5 mm² typed by hand on the shared 0 V wire: a person's word counts -> EW-GEN-CBL-25 (2.5 mm²).
    {
        let tmp = Tmp::new("m8-hand-25-on-0v");
        let mut s = tmp.sample_in(Mode::Gui, true, "104");
        let [w24, wsig, w0v] = numbered_sensor_wires(&mut s, &tmp);
        set_wire_csa(&mut s, &w0v, "2.5");
        select_ids(&mut s, &[w24, wsig, w0v]);
        done(&mut s, "cable.from_wires", json!({}));
        let got = value(&form(&s), "part");
        if got != "EW-GEN-CBL-25" {
            failures.push(format!(
                "hand 2.5 on 0V: part got {got:?}, want \"EW-GEN-CBL-25\""
            ));
        }
    }

    // Helper on a fresh project with a supply, C16 + C6 breakers, lamps, and a shared 2.5 mm² return.
    let make_shared_circuit = |tmp: &Tmp| {
        let mine = ew_viewmodel::ew_api::library::LibraryTiers::under(
            &tmp.0.join("data"),
            &tmp.0.join("cache"),
            Vec::new(),
            Vec::new(),
        );
        let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(mine)));
        common::make_project(&mut s, &tmp.0.join("new.ew"), &[("101", "multi_line", "Source")]);
        crate::infeeds::goto(&mut s, "101");
        make(&mut s, &SOURCES[0]);
        common::own_open(&mut s, "EW-GEN-MCB-1", "LESS6");
        field(&mut s, "tech:rated_current", "6 A");
        save(&mut s);
        common::own_open(&mut s, "EW-GEN-DO-1", "OWN-DO-1");
        field(&mut s, "description", "Own output card");
        save(&mut s);
        while s.parts_place().is_some() {
            done(&mut s, "parts.back", json!({}));
        }
        let source = place(&mut s, "ONE", (30, 12));
        let c16 = place(&mut s, "EW-GEN-MCB-1", (12, 28));
        let c6 = place(&mut s, "LESS6", (22, 28));
        let lamps = [12, 22, 40, 50].map(|x| place(&mut s, "EW-GEN-LMP-1", (x, 40)));
        strip(&mut s, &["1"], (20, 54), (4, 0), 0);
        let at = clamps(&s, &terminals(&s)[0]);
        wire(&mut s, &[&at[1].label, &format!("{source}:-")]);
        let at = clamps(&s, &terminals(&s)[0]);
        wire(&mut s, &[&format!("{source}:+"), &format!("{c16}:1")]);
        wire(&mut s, &[&format!("{c16}:1"), &format!("{c6}:1")]);
        wire(&mut s, &[&format!("{c16}:2"), &format!("{}:X1", lamps[0])]);
        wire(&mut s, &[&format!("{}:X2", lamps[0]), &at[0].label]);
        wire(&mut s, &[&format!("{c6}:2"), &format!("{}:X1", lamps[1])]);
        wire(
            &mut s,
            &[&format!("{}:X2", lamps[0]), &format!("{}:X2", lamps[1])],
        );
        (s, c16, lamps)
    };

    // 5. Lamp behind C6 on a 0 V shared with C16: EW-GEN-CBL-4 (2X0.75), EW-POT-024 silent.
    {
        let tmp = Tmp::new("m8-c6-beside-c16");
        let (mut s, _, lamps) = make_shared_circuit(&tmp);
        let w_feed = wire_at_pin(&mut s, &format!("{}:X1", lamps[1]));
        let w_ret = wire_at_pin(&mut s, &format!("{}:X2", lamps[1]));
        select_ids(&mut s, &[w_feed, w_ret]);
        done(&mut s, "cable.from_wires", json!({}));
        let got = value(&form(&s), "part");
        if got != "EW-GEN-CBL-4" {
            failures.push(format!("C6 beside C16: part got {got:?}, want \"EW-GEN-CBL-4\""));
        }
        if s.submit_form() != Outcome::Done {
            failures.push("C6 beside C16: submit failed".into());
        } else if ew_pot_024_count(&mut s) != 0 {
            failures.push("C6 beside C16: EW-POT-024 fired".into());
        }
        s.shutdown();
    }

    // 6. Two shared 0 V wires alone: fallback to drawn 2.5 mm² -> EW-GEN-CBL-15 (3G2.5), no under-drawn note.
    {
        let tmp = Tmp::new("m8-two-0v-alone");
        let (mut s, _, lamps) = make_shared_circuit(&tmp);
        let r0 = wire_at_pin(&mut s, &format!("{}:X2", lamps[0]));
        let r1 = wire_at_pin(&mut s, &format!("{}:X2", lamps[1]));
        select_ids(&mut s, &[r0, r1]);
        done(&mut s, "cable.from_wires", json!({}));
        let f = form(&s);
        let got = value(&f, "part");
        if got != "EW-GEN-CBL-15" {
            failures.push(format!("two 0V alone: part got {got:?}, want \"EW-GEN-CBL-15\""));
        }
        let note = s.form_note(&f, "type").unwrap_or_default();
        if note.contains("in the cabinet") {
            failures.push(format!("two 0V alone must not show under-drawn note: {note:?}"));
        }
        s.shutdown();
    }

    // 7. Lamp on a PLC output (EW-GEN-DO-1) + shared 0 V: EW-GEN-CBL-4, EW-POT-024 silent.
    // 8. Lamp on an output of an own card (OWN-DO-1) fed behind C16 + shared 0 V: EW-GEN-CBL-4, EW-POT-024 silent.
    for (label, card_part, fed_by_c16) in [
        ("PLC output lamp + 0V", "EW-GEN-DO-1", false),
        ("own card behind C16 + 0V", "OWN-DO-1", true),
    ] {
        let tmp = Tmp::new(if fed_by_c16 {
            "m8-own-card-c16"
        } else {
            "m8-plc-lamp"
        });
        let (mut s, c16, lamps) = make_shared_circuit(&tmp);
        let card = place(&mut s, card_part, (54, 28));
        if fed_by_c16 {
            wire(&mut s, &[&format!("{c16}:2"), &format!("{card}:L+")]);
        }
        wire(&mut s, &[&format!("{card}:1"), &format!("{}:X1", lamps[3])]);
        wire(
            &mut s,
            &[&format!("{}:X2", lamps[1]), &format!("{}:X2", lamps[3])],
        );
        let w_out = wire_at_pin(&mut s, &format!("{}:X1", lamps[3]));
        let w_ret = wire_at_pin(&mut s, &format!("{}:X2", lamps[3]));
        select_ids(&mut s, &[w_out, w_ret]);
        done(&mut s, "cable.from_wires", json!({}));
        let got = value(&form(&s), "part");
        if got != "EW-GEN-CBL-4" {
            failures.push(format!("{label}: part got {got:?}, want \"EW-GEN-CBL-4\""));
        }
        if s.submit_form() != Outcome::Done {
            failures.push(format!("{label}: submit failed"));
        } else if ew_pot_024_count(&mut s) != 0 {
            failures.push(format!("{label}: EW-POT-024 fired"));
        }
        s.shutdown();
    }

    assert!(failures.is_empty(), "wrong rows:\n{}", failures.join("\n"));
}

/// Every toast on show, a line each.
fn toasts(s: &ShellModel) -> String {
    let shown = s.notifications().visible();
    shown.iter().map(|n| n.shown()).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_form_that_gives_a_cable_another_part_says_which_cores_changed() {
    let tmp = Tmp::new("form-other-part");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let wires = motor_wires(&mut s, &tmp);
    select_ids(&mut s, &wires);
    done(&mut s, "cable.from_wires", json!({}));
    assert_eq!(s.submit_form(), Outcome::Done);
    select_ids(&mut s, &wires);
    done(&mut s, "cable.from_wires", json!({"type": "EW-GEN-CBL-18"}));
    let said = toasts(&s);
    assert!(said.contains("takes the cores of its part"), "{said}");

    // The bus line's Cable form: a PROFIBUS cable, then a bus cable of one's own with thicker cores.
    let tmp = Tmp::new("bus-form-other-part");
    let mut s = tmp.sample_in(Mode::Gui, true, "105");
    crate::common::own_of(&mut s, "EW-GEN-CBL-2", "OWN-BUS");
    done(&mut s, "parts.open", json!({"part": "OWN-BUS"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "cable.csa", "value": "0.75"}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "105"}));
    let select = json!({"refs": ["wire:-104A1:A -> -201K1:A"]});
    for part in ["EW-GEN-CBL-2", "OWN-BUS"] {
        done(&mut s, "select.set", select.clone());
        done(&mut s, "bus.cable", json!({"part": part}));
    }
    let said = toasts(&s);
    assert!(said.contains("takes the cores of its part"), "{said}");
}

/// FT-2830: a wire at a terminal SH9 that is on no PE counts as a core. The form says so under Cores, of that wire
/// alone and not of the one on PE, until its row takes the shield.
#[test]
fn a_shield_end_on_no_pe_is_named_under_cores() {
    let tmp = Tmp::new("proposal-shield-off-earth");
    let mut s = tmp.sample_in(Mode::Gui, true, "103");
    let wires = motor_five_wires(&mut s, &tmp);
    rename_terminal(&mut s, "-X1031:U", "SH9");
    select_ids(&mut s, &wires);
    done(&mut s, "cable.from_wires", json!({}));
    assert_eq!(
        s.form_table_note(&form(&s), None),
        [
            "-X1031:SH9 is on no PE, so its wire counts as a core. If it is the shield's, choose a shielded type and \
          give it SHIELD, or put it on PE first."
        ]
    );
    s.set_form_field("type", "EW-GEN-CBL-25");
    let f = form(&s);
    let rows = &f.table.as_ref().expect("cores table").rows;
    let row = rows
        .iter()
        .position(|r| r.key.contains("SH9"))
        .expect("the row of SH9");
    s.set_form_table_cell(row, Some(0), "SHIELD");
    assert!(
        s.form_table_note(&form(&s), None).is_empty(),
        "its wire has the shield"
    );
}
