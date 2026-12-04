// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A form table that adds rows names them by its own row word for a screen reader: Copy pages…'s rename
//! table, a row added, names its cells and its remove button "text to change 1", never "value set 1".

use crate::support::{Tmp, dispatch, on_sample, settle};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

#[test]
fn the_rename_table_names_its_rows_by_its_own_word() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "pages.copy", json!({}));
    settle(&mut h);
    h.get_by_label("Add a text to change").click();
    settle(&mut h);
    let labels: Vec<String> = h
        .root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    for want in [
        "Old text, text to change 1",
        "New text, text to change 1",
        "Remove text to change 1",
    ] {
        assert!(labels.iter().any(|l| l == want), "{want} in {labels:?}");
    }
    assert!(!labels.iter().any(|l| l.contains("value set")), "{labels:?}");
}

/// Export the drawings for drilling at 1920 × 1080: each surface's row (its page, holes, sheets and file names) stands
/// left of its Export tick, never painted under it; the tick column is as wide as its name.
#[test]
fn the_drilling_rows_stand_clear_of_their_ticks() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "drilling.export", json!({}));
    settle(&mut h);
    settle(&mut h);
    let ticks: Vec<egui::Rect> = h
        .get_all_by_role(egui::accesskit::Role::CheckBox)
        .filter(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Export, "))
        })
        .map(|n| n.rect())
        .collect();
    assert!(!ticks.is_empty(), "the surfaces' ticks");
    let rows: Vec<(String, egui::Rect)> = crate::support::texts(&h)
        .iter()
        .filter(|t| t.galley.text().contains(" · page "))
        .map(|t| {
            (
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )
        })
        .collect();
    assert!(!rows.is_empty(), "the surfaces' rows");
    for (text, r) in &rows {
        for tick in &ticks {
            assert!(
                r.right() <= tick.left(),
                "{text:?} at {r:?} runs under the tick at {tick:?}"
            );
        }
    }
}
