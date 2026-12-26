// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A device's technical data in Properties (doc 07 §9.1 step 4): each value its own row with its word and unit, as Parts
//! shows a part's, the part's value until the device has its own; a value typed with its unit is read as Parts reads it,
//! an empty text takes the part's back, and the stored list is no row of raw data. The device here carries a breaker of
//! the person's own (its Rated current typed in Parts).

use crate::common;

use ew_api::output::{LayoutEdit, RowValue};
use serde_json::json;

/// The text of -102F1's technical row `key`, and whether it is the device's own.
fn row(s: &ew_api::Session, key: &str) -> Option<(String, bool)> {
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1");
    let sheet = s.property_sheet(&[f1]);
    let row = sheet
        .sections
        .iter()
        .flat_map(|x| &x.rows)
        .find(|r| r.key == format!("device/derived.tech.{key}"))?;
    let text = match &row.value {
        RowValue::One { text, .. } => text.clone(),
        _ => String::new(),
    };
    Some((text, row.provenance == ew_api::output::Provenance::Authored))
}

/// The command of typing `text` into -102F1's technical row `key`.
fn typed(
    s: &ew_api::Session,
    key: &str,
    text: &str,
) -> Result<ew_api::AnyCommand, ew_api::output::LayoutEditError> {
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1");
    s.layout_edit(&LayoutEdit {
        kind: "device".into(),
        target: f1,
        others: Vec::new(),
        row: format!("derived.tech.{key}"),
        text: text.into(),
    })
}

#[test]
fn a_devices_technical_values_are_rows_of_their_own() {
    let mut s = common::sample();
    let (copy, doc) = common::own_breaker(&s, "10");
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1").to_string();
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1], "path": "parts",
               "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
    // The part's values, in their words and units; the declared values of a device part are rows, set or not.
    assert_eq!(row(&s, "rated_current"), Some(("10 A".to_owned(), false)));
    assert_eq!(row(&s, "characteristic"), Some(("C".to_owned(), false)));
    assert_eq!(row(&s, "power"), Some((String::new(), true)));
    let sheet = s.property_sheet(&[s.resolve_reference("tag:-102F1").expect("-102F1")]);
    assert!(
        !sheet
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .any(|r| r.path.starts_with("tech_data")),
        "the stored list is no row of raw data"
    );
    // Typed with its unit: the device's own value.
    let cmd = typed(&s, "rated_current", "16 A").expect("16 A reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "rated_current"), Some(("16 A".to_owned(), true)));
    // A second value of the device's own, added by its declared row, stands beside the first.
    let cmd = typed(&s, "power", "40 W").expect("40 W reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "power"), Some(("40 W".to_owned(), true)));
    assert_eq!(row(&s, "rated_current"), Some(("16 A".to_owned(), true)));
    // A text that does not read is refused in words.
    assert!(typed(&s, "rated_current", "16 A B").is_err());
    // Emptied: the part's value again.
    let cmd = typed(&s, "rated_current", "").expect("an empty text");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "rated_current"), Some(("10 A".to_owned(), false)));
}

/// Several devices selected: the technical rows every one of them has, one value where they agree and "varies" where
/// they differ, a row one of them lacks left out; a value typed is given to each in one command. Two breakers, one with
/// a part of his own and one with the sample's, then a breaker with the power supply, a device of another kind.
#[test]
fn several_devices_show_the_technical_rows_they_share() {
    let mut s = common::sample();
    let (copy, doc) = common::own_breaker(&s, "6");
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "parts",
               "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
    let other = s.resolve_reference("tag:-101F1").expect("-101F1");
    let supply = s.resolve_reference("tag:-101G1").expect("-101G1");
    let rows = |s: &ew_api::Session, targets: &[ew_ids::Uuid]| -> Vec<(String, RowValue)> {
        (s.property_sheet(targets).sections.iter())
            .flat_map(|x| &x.rows)
            .filter_map(|r| {
                let key = r.key.strip_prefix("device/derived.tech.")?;
                Some((key.to_owned(), r.value.clone()))
            })
            .collect()
    };
    let value = |rows: &[(String, RowValue)], key: &str| {
        rows.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("{key}: {rows:?}"))
    };
    let breakers = rows(&s, &[f1, other]);
    assert!(
        matches!(
            value(&breakers, "rated_current"),
            RowValue::Varies { count: 2, .. }
        ),
        "{breakers:?}"
    );
    let mixed = rows(&s, &[f1, supply]);
    assert!(
        !mixed.is_empty() && !mixed.iter().any(|(k, _)| k == "characteristic"),
        "a row the supply has not is left out: {mixed:?}"
    );
    // Typed once, given to both in one command.
    let cmd = s
        .layout_edit(&LayoutEdit {
            kind: "device".into(),
            target: f1,
            others: vec![other],
            row: "derived.tech.rated_current".into(),
            text: "10 A".into(),
        })
        .expect("10 A reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    let breakers = rows(&s, &[f1, other]);
    assert!(
        matches!(value(&breakers, "rated_current"), RowValue::One { text, .. } if text == "10 A"),
        "{breakers:?}"
    );
}

/// A value typed that equals the part's is not the device's own: it takes the part's back, as an empty row does, so a
/// later part change is followed.
#[test]
fn a_value_typed_equal_to_the_parts_follows_a_later_part_change() {
    let mut s = common::sample();
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1").to_string();
    // The sample's own C16 breaker, for the swap back.
    let c16 = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
        .map(|(id, _)| id.to_string())
        .expect("the sample's breaker");
    let (copy, doc) = common::own_breaker(&s, "10");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.clone()], "path": "parts",
               "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
    let cmd = typed(&s, "rated_current", "16 A").expect("16 A reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "rated_current"), Some(("16 A".to_owned(), true)));
    // The part's own value typed: the part's again.
    let cmd = typed(&s, "rated_current", "10 A").expect("10 A reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "rated_current"), Some(("10 A".to_owned(), false)));
    // Another part: its value is read.
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1], "path": "parts", "value": [{"part": {"copy": c16}, "qty": "1"}]}),
    );
    assert_eq!(row(&s, "rated_current"), Some(("16 A".to_owned(), false)));
}

/// A part that holds its value in another unit than its field's (500 mA where Rated current is in A, as Parts keeps a
/// value saved unchanged): the part's value typed on the device, in either unit, is the part's and not the device's
/// own.
#[test]
fn the_parts_value_in_another_unit_is_the_parts() {
    let mut s = common::sample();
    let (copy, mut doc) = common::own_breaker(&s, "10");
    doc["tech_data"][1]["value"] = json!({"value": "500", "unit": "mA"});
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] =
        json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).expect("a hash")).to_string());
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1").to_string();
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1], "path": "parts",
               "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
    assert_eq!(row(&s, "rated_current"), Some(("500 mA".to_owned(), false)));
    for text in ["500 mA", "0.5 A"] {
        let cmd = typed(&s, "rated_current", text).expect(text);
        common::run_cmd(&mut s, &cmd.name, cmd.params);
        assert_eq!(
            row(&s, "rated_current"),
            Some(("500 mA".to_owned(), false)),
            "{text}"
        );
    }
}

/// The same text typed in a part's field in Parts and in a device's row reads by the one rule: a value with its
/// declared unit is read in it with k before the unit (7.5 kW is 7500 W in both), and a value of another unit is
/// refused in the same words.
#[test]
fn a_devices_row_reads_a_value_as_the_parts_field_does() {
    let mut s = common::sample();
    let (copy, doc) = common::own_breaker(&s, "10");
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1").to_string();
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1], "path": "parts",
               "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
    let mut d = s.new_part_draft().expect("a new part");
    for (f, v) in [("manufacturer", "Acme"), ("part_number", "OWN-P-1")] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    // Read: the device's row and the part Parts saves hold the same value.
    s.set_draft_field(&mut d, "tech:power", "7.5 kW")
        .expect("7.5 kW in Parts");
    let cmd = typed(&s, "power", "7.5 kW").expect("7.5 kW in the device's row");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "power"), Some(("7500 W".to_owned(), true)));
    let made = s.new_part_command(&d).expect("the part saves");
    let part = made.command.params.to_string();
    assert!(
        part.contains(r#""unit":"W","value":"7500""#) || part.contains(r#""value":"7500","unit":"W""#),
        "Parts reads 7500 W: {part}"
    );
    // Refused: in the same words at both places.
    let ew_api::PartDraftError::Field(m) = s
        .set_draft_field(&mut d, "tech:power", "7.5 kg")
        .expect_err("refused in Parts")
    else {
        panic!("a field's message")
    };
    let Err(ew_api::output::LayoutEditError::Refused(t)) = typed(&s, "power", "7.5 kg") else {
        panic!("refused in the device's row")
    };
    assert_eq!(t, m.text);
    // Read by that rule, then compared with the part's: 10000 mA where the part says 10 A is the part's value.
    let cmd = typed(&s, "rated_current", "10000 mA").expect("10000 mA reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "rated_current"), Some(("10 A".to_owned(), false)));
}

/// A protective device whose part is not of kind `device` (e.g. a configured part or a fuse terminal) without a stated
/// Rated current still offers the Rated current row in Properties, so EW-POT-025's quick fix can open and fill it.
#[test]
fn a_protective_device_with_a_non_device_part_still_has_a_rated_current_row() {
    let mut s = common::sample();
    let (copy, mut doc) = common::own_breaker(&s, "10");
    doc["kind"] = json!("configured");
    doc["tech_data"] = json!([]);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] =
        json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).expect("a hash")).to_string());
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1").to_string();
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1], "path": "parts",
               "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
    );
    assert_eq!(row(&s, "rated_current"), Some((String::new(), true)));
    let cmd = typed(&s, "rated_current", "16 A").expect("16 A reads");
    common::run_cmd(&mut s, &cmd.name, cmd.params);
    assert_eq!(row(&s, "rated_current"), Some(("16 A".to_owned(), true)));
}
