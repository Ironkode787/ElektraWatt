// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A group of fields is a heading, never an editor of its own: its members are the rows a person edits, and no row
//! that is offered an editor takes JSON text.

use ew_api::output::{
    EditRoute, PropRow, PropertySheet, RowAction, RowValue, STANDARD_EDITORS, catalogue_kinds, edit_offered,
    field_catalogue,
};
use serde_json::{Value, json};

fn find<'s>(sheet: &'s PropertySheet, key: &str) -> &'s PropRow {
    sheet
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

/// A heading offers no Edit (and no Clear for an absent one), every member row under it offers its own.
fn heading_over_members(sheet: &PropertySheet, group: &str, members: &[&str], absent: bool) {
    let heading = find(sheet, group);
    assert!(
        !heading.actions.contains(&RowAction::Edit),
        "{group} is a heading"
    );
    assert_eq!(matches!(heading.value, RowValue::Absent), absent, "{group}");
    if absent {
        assert!(
            !heading.actions.contains(&RowAction::Clear),
            "{group}: nothing to clear"
        );
    }
    for member in members {
        let key = format!("{group}.{member}");
        assert!(
            find(sheet, &key).actions.contains(&RowAction::Edit),
            "{key} is edited by itself"
        );
    }
}

/// The five places a person met a JSON editor: a potential's Supply and Wire properties, a device's Structure, a wire's
/// Flags and a party's Address. Each is a heading over member rows; none opens an editor on the group.
#[test]
fn the_five_places_that_took_json_are_headings_over_member_rows() {
    let s = crate::common::sample();
    let q = s.query();
    let potential = q
        .potential_defs()
        .iter()
        .next()
        .map(|(id, _)| id.as_uuid())
        .expect("a potential");
    let sheet = s.property_sheet(&[potential]);
    heading_over_members(
        &sheet,
        "potential_def/env",
        &["ac_dc", "earthing", "frequency"],
        false,
    );
    heading_over_members(
        &sheet,
        "potential_def/props",
        &["colour", "csa", "function", "insulation", "wire_part"],
        false,
    );
    heading_over_members(
        &sheet,
        "potential_def/props.flags",
        &["shielded", "twisted"],
        true,
    );

    let device = s.resolve_reference("tag:-101Q1").expect("-101Q1");
    let sheet = s.property_sheet(&[device]);
    heading_over_members(
        &sheet,
        "device/structure",
        &[
            "document_kind",
            "functional_assignment",
            "installation_site",
            "type",
            "user_defined",
        ],
        true,
    );

    let wire = q
        .connections()
        .iter()
        .next()
        .map(|(id, _)| id.as_uuid())
        .expect("a wire");
    let sheet = s.property_sheet(&[wire]);
    heading_over_members(
        &sheet,
        "connection/overrides.flags",
        &["shielded", "twisted"],
        true,
    );

    let sheet = s.property_sheet(&[q.project().id.as_uuid()]);
    heading_over_members(
        &sheet,
        "project/parties[0].address",
        &["city", "country", "postcode", "street"],
        true,
    );
    // A member typed in words is the whole answer: the first one makes the group.
    assert_eq!(
        s.parse_field_input("project", "parties[0].address.city", "Delft")
            .map(|p| p.value),
        Ok(json!("Delft"))
    );
}

/// Where Edit is offered, the editor reads words, never JSON: for every field of every kind, the rows that are offered
/// Edit (the one decision, `edit_offered`) refuse a JSON object and a JSON list typed in, or read them as the plain text
/// they are, but never as the JSON they spell.
#[test]
fn a_row_that_is_offered_edit_never_takes_json() {
    let s = crate::common::sample();
    let mut offered = 0;
    for kind in catalogue_kinds().map(|k| k.name()) {
        for field in field_catalogue(kind).iter().flat_map(|c| c.iter()) {
            if !edit_offered(kind, &field.path, &field.ty, &field.route) {
                continue;
            }
            // A standard setting's Edit opens its own dialog, which reads no text; a script's `props.set` hands in
            // the setting whole as JSON, as Set project settings takes it, and a wrong one is refused in words.
            if matches!(&field.route, EditRoute::SettingsMember { member } if STANDARD_EDITORS.contains(&member.as_str()))
            {
                continue;
            }
            offered += 1;
            for probe in [r#"{"a": 1}"#, "[1, 2]", r#"[{"x": 1}]"#] {
                let json: Value = serde_json::from_str(probe).expect("JSON");
                if let Ok(parsed) = s.parse_field_input(kind, &field.path, probe) {
                    assert_ne!(
                        parsed.value, json,
                        "{kind} {}: the editor takes {probe} as JSON ({:?})",
                        field.path, field.ty
                    );
                }
            }
        }
    }
    assert!(offered > 100, "{offered}");
}
