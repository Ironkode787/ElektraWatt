// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A form table that adds rows names them by its own row word for a screen reader: Copy pages…'s rename
//! table, a row added, names its cells and its remove button "text to change 1", never "value set 1". What a form's
//! table paints stands clear of its neighbours: the drilling rows of their ticks, a wide table's headers of each other.

use crate::support::{Tmp, dispatch, on_sample, settle, texts};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_viewmodel::shell::Dialog;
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

/// Rows of your own… on the sample's tube list, a column per column it prints, at 1920 × 1080: each header stands in
/// its own column, none painted into the next. With the columns sharing the dialog, the thirteen headers were one smear.
#[test]
fn a_wide_tables_headers_stand_in_their_own_columns() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "930");
    dispatch(&mut h, "report_block.rows", json!({}));
    settle(&mut h);
    let Some(Dialog::Form(form)) = h.state().shell().dialog() else {
        panic!("the Rows of your own form");
    };
    let table = form.table.as_ref().expect("its table");
    let columns: Vec<String> = table.columns.iter().map(|(name, _)| name.clone()).collect();
    assert!(columns.len() > 8, "a wide table: {columns:?}");
    let painted: Vec<(String, egui::Rect)> = texts(&h)
        .iter()
        .map(|t| {
            (
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )
        })
        .collect();
    for name in &columns {
        // The column's first field, and its header: the text of the column's name that begins where the field does.
        let field = h.get_by_label(&format!("{name}, 1")).rect();
        let header = painted
            .iter()
            .find(|(text, r)| {
                text == name && (r.left() - field.left()).abs() < 1.0 && r.bottom() <= field.top()
            })
            .unwrap_or_else(|| panic!("the header {name:?} over {field:?} in {painted:?}"))
            .1;
        assert!(
            header.right() <= field.right() + 0.5,
            "{name:?} at {header:?} runs past its column, whose field is {field:?}"
        );
    }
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
