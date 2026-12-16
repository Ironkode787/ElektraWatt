// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Cabinet row of a cabinet whose part gives other sizes now (doc 16 §6.1, doc 16a §6.8): at 1920 × 1080 its size
//! stands whole and its link is named as the command it runs, Change its cabinet…, under the size where beside it the
//! size would be cut.

use crate::support::{self, Tmp, dispatch, settle};
use egui_kittest::kittest::{NodeT as _, Queryable};
use serde_json::json;

/// His own cabinet part given to -UC1, then saved 800 mm wide: -UC1 keeps its size, and its Cabinet row paints the size
/// whole, without "…", and the link Change its cabinet….
#[test]
fn the_cabinet_rows_link_names_its_command_and_the_size_stands_whole() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    for (action, params) in [
        ("parts.open", json!({"part": "EW-GEN-ENC-1"})),
        ("parts.own", json!({})),
        (
            "parts.field",
            json!({"field": "manufacturer", "value": "Example"}),
        ),
        ("parts.field", json!({"field": "part_number", "value": "OWN-ENC"})),
        ("parts.save", json!({})),
        ("parts.back", json!({})),
        ("select.set", json!({"refs": ["tag:-UC1"]})),
        ("part.choose", json!({})),
        ("part.pick", json!({"part": "OWN-ENC"})),
        ("preview.apply", json!({})),
        ("parts.open", json!({"part": "OWN-ENC"})),
        (
            "parts.field",
            json!({"field": "sections.enclosure.width", "value": "800"}),
        ),
        ("parts.save", json!({"confirm": true})),
        ("parts.back", json!({})),
        ("select.set", json!({"refs": ["tag:-UC1"]})),
    ] {
        dispatch(&mut h, action, params);
    }
    settle(&mut h);
    let row = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Cabinet"))
        .expect("the Cabinet row")
        .rect();
    // Each text painted in the row, and whether it was cut ("…" in place of its end).
    let painted: Vec<(String, bool)> = (support::texts(&h).iter())
        .filter(|t| row.contains(t.pos))
        .map(|t| (t.galley.text().to_owned(), t.galley.elided))
        .collect();
    assert!(
        painted
            .iter()
            .any(|(t, cut)| t.ends_with(" mm") && t.contains(" × ") && !cut),
        "the size whole: {painted:?}"
    );
    assert!(
        painted.iter().any(|(t, _)| t == "Change its cabinet…"),
        "the link: {painted:?}"
    );
}
