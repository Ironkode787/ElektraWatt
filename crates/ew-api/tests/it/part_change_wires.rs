// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part change says which wires take another size or colour with it (doc 08 §4.2): a breaker's rating sizes the
//! wires it protects, so a purchaser who swapped the sample's C16 breaker -102F1 for a C10 found the consumables' 2.5 mm²
//! dark blue wire turned into 1 mm² and nothing had said so. The breaker here is a part of the person's own, its rating
//! typed in Parts (Rated current), taken in at -102F1's Part row in Properties (`fields.set` with its copy).

use crate::common;

use ew_api::AnyCommand;
use serde_json::{Value, json};

/// The English notices of `fields.set` giving -102F1 the part `copy` (embedded from `doc`), before it commits.
fn notices_of_swap(s: &mut ew_api::Session, copy: &str, doc: Value) -> Vec<String> {
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1").to_string();
    let cmd = AnyCommand {
        name: "fields.set".into(),
        params: json!({
            "kind": "device", "targets": [f1], "path": "parts",
            "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc],
        }),
    };
    let preview = s.preview(&cmd).expect("the swap previews");
    let notices = preview
        .outcome()
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    s.commit(preview).expect("the swap commits");
    notices
}

#[test]
fn a_breaker_of_another_rating_names_the_wires_it_resizes() {
    let mut s = common::sample();
    let (copy, doc) = common::own_breaker(&s, "10");
    let notices = notices_of_swap(&mut s, &copy, doc);
    let resized: Vec<&String> = notices
        .iter()
        .filter(|n| n.starts_with("With the new part, 2.5 mm²"))
        .collect();
    assert_eq!(resized.len(), 1, "{notices:#?}");
    assert!(resized[0].contains(" on wires 102."), "{notices:#?}");
    assert!(
        resized[0]
            .ends_with(": a part's rating sizes the wires it protects, and its pins type their potentials"),
        "{notices:#?}"
    );
}

/// A device's own rated current, typed in its Rated current row in Properties, sizes the wires as a part's does: the
/// change names them too.
#[test]
fn a_rating_typed_on_the_device_names_the_wires_it_resizes() {
    let mut s = common::sample();
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1");
    let cmd = s
        .layout_edit(&ew_api::output::LayoutEdit {
            kind: "device".into(),
            target: f1,
            others: Vec::new(),
            row: "derived.tech.rated_current".into(),
            text: "10 A".into(),
        })
        .expect("10 A reads");
    let preview = s.preview(&cmd).expect("the value previews");
    let notices: Vec<String> = preview
        .outcome()
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    let resized: Vec<&String> = notices
        .iter()
        .filter(|n| n.starts_with("With the new value, 2.5 mm²"))
        .collect();
    assert_eq!(resized.len(), 1, "{notices:#?}");
    assert!(resized[0].contains(" on wires 102."), "{notices:#?}");
}

/// A library update that gives the breaker's part another rating resizes the same wires, and names them.
#[test]
fn a_library_update_of_the_breakers_rating_names_the_wires_it_resizes() {
    let mut s = common::sample();
    let held = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
        .map(|(_, c)| ew_schema::LibDocument::Part((**c).clone()))
        .expect("the sample's breaker");
    let mut doc = serde_json::to_value(held).expect("JSON");
    doc["tech_data"] = json!([
        {"key": "characteristic", "value": "C"},
        {"key": "rated_current", "value": {"value": "10", "unit": "A"}},
    ]);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    let cmd = AnyCommand {
        name: "library.update".into(),
        params: json!({"copies": [doc]}),
    };
    let preview = s.preview(&cmd).expect("the update previews");
    let notices: Vec<String> = preview
        .outcome()
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    assert!(
        notices
            .iter()
            .any(|n| n.starts_with("With the new part, 2.5 mm²") && n.contains(" on wires 102.")),
        "{notices:#?}"
    );
}

#[test]
fn a_breaker_of_the_same_rating_says_nothing_of_wires() {
    let mut s = common::sample();
    let (copy, doc) = common::own_breaker(&s, "16");
    let notices = notices_of_swap(&mut s, &copy, doc);
    assert!(!notices.iter().any(|n| n.contains("on wires")), "{notices:#?}");
}
