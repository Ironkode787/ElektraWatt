// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! At 2560 × 1440 the Bus, Devices and Medium tables kept their columns at their start width and left the
//! rest of their panel empty. A table without a filling column shares the room its columns leave among them, so its
//! columns reach the grid's right edge (doc 16a §6.21). The Connections table, where a wire's length is typed, opens at
//! 1920 × 1080 with its Length column in view (doc 13 §3.1).

use crate::support;

use egui_kittest::kittest::{NodeT as _, Queryable};
use serde_json::json;
use support::{Tmp, dispatch, on_sample, settle};

/// The right edge of the rightmost cell of the grid named `grid`, and the grid's own right edge.
fn edges(h: &egui_kittest::Harness<'_, ew_ui::app::App>, grid: &str) -> (f32, f32) {
    let rect = h.get_by_label(grid).rect();
    let right = h
        .get_all_by_role(egui::Role::Cell)
        .map(|n| n.rect())
        .filter(|r| rect.intersects(*r))
        .map(|r| r.right())
        .fold(f32::MIN, f32::max);
    (right, rect.right())
}

#[test]
fn the_devices_table_fills_its_panel_at_2560() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    h.set_size(egui::vec2(2560.0, 1440.0));
    settle(&mut h);
    dispatch(&mut h, "navigator.show", json!({"kind": "devices", "on": true}));
    dispatch(&mut h, "navigator.table", json!({"kind": "devices", "on": true}));
    settle(&mut h);
    settle(&mut h);
    let (cells, grid) = edges(&h, "Devices table");
    // The room left is at most a scroll bar's and a gap's.
    assert!(
        grid - cells < 40.0,
        "the columns end at {cells}, the grid at {grid}"
    );
    // A column taken out and put back stands in view again: the others make room for it.
    for set in ["hide", "show"] {
        dispatch(
            &mut h,
            "table.columns",
            json!({"kind": "devices", set: ["location"]}),
        );
        settle(&mut h);
        settle(&mut h);
        let (cells, grid) = edges(&h, "Devices table");
        assert!(
            (grid - 40.0..=grid).contains(&cells),
            "{set}: the columns end at {cells}, the grid at {grid}"
        );
    }
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_connections_table_opens_with_its_lengths_in_view_at_1920() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    h.set_size(egui::vec2(1920.0, 1080.0));
    settle(&mut h);
    dispatch(
        &mut h,
        "navigator.show",
        json!({"kind": "connections", "on": true}),
    );
    dispatch(
        &mut h,
        "navigator.table",
        json!({"kind": "connections", "on": true}),
    );
    settle(&mut h);
    settle(&mut h);
    let grid = h.get_by_label("Connections table").rect();
    // 101.1's routed length, the first Length cell with a value, in a cell the grid shows whole (the last column ends
    // on the grid's edge, within a pixel).
    let cell = h
        .get_all_by_role(egui::Role::Cell)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Length mm") && l.chars().any(|c| c.is_ascii_digit()))
        })
        .expect("101.1's Length cell")
        .rect();
    assert!(
        grid.expand(1.0).contains_rect(cell),
        "the Length cell {cell:?} lies outside the grid {grid:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// An Actuator table that stays open while the language changes sizes its columns as one opened in that language: its
/// Dutch headings stood cut in the English widths. What a column does cut stands whole in the cell's tooltip.
#[test]
fn the_actuator_table_fits_its_headings_after_a_change_of_language_and_tells_a_cut_text_whole() {
    let text = "Clamp the workpiece before the conveyor starts to run";
    let mut widths = Vec::new();
    for first in ["nl", "en"] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "201");
        h.set_size(egui::vec2(1920.0, 1080.0));
        dispatch(&mut h, "select.set", json!({"refs": ["tag:-201M1"]}));
        dispatch(
            &mut h,
            "props.set",
            json!({"row": "device/function_text", "value": text}),
        );
        dispatch(&mut h, "select.set", json!({"refs": []}));
        dispatch(&mut h, "view.language", json!({ "value": first }));
        dispatch(&mut h, "navigator.show", json!({"kind": "actuators", "on": true}));
        settle(&mut h);
        settle(&mut h);
        dispatch(&mut h, "view.language", json!({"value": "nl"}));
        settle(&mut h);
        settle(&mut h);
        widths.push(
            h.get_all_by_role(egui::Role::Cell)
                .map(|n| n.rect().width().round())
                .collect::<Vec<_>>(),
        );
        assert_eq!(h.query_all_by_label(text).count(), 0, "the column cuts it");
        h.get_all_by_role(egui::Role::Cell)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l.contains(text)))
            .expect("the Function text cell")
            .hover();
        settle(&mut h);
        settle(&mut h);
        assert_eq!(h.query_all_by_label(text).count(), 1, "its tooltip");
        dispatch(&mut h, "view.language", json!({"value": "en"}));
        h.state_mut().shell_mut().shutdown();
    }
    assert_eq!(
        widths[1], widths[0],
        "opened in English, then Dutch; opened in Dutch"
    );
}

/// With a location on the valve and both sensors, the Actuator table at 1920 × 1080 keeps its Function text column at
/// least a column's default width instead of cutting it to one letter; the table scrolls sideways for the rest.
#[test]
fn the_actuator_table_keeps_function_readable_with_locations() {
    let text = "Clamp the workpiece before the conveyor starts to run";
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "201");
    h.set_size(egui::vec2(1920.0, 1080.0));
    dispatch(
        &mut h,
        "structure.new",
        json!({"kind": "location", "designation": "STATION_NORTH_BAY"}),
    );
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-201M1"]}));
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/derived.structure.location", "value": "+STATION_NORTH_BAY"}),
    );
    dispatch(
        &mut h,
        "props.set",
        json!({"row": "device/function_text", "value": text}),
    );
    dispatch(&mut h, "select.set", json!({"refs": []}));
    dispatch(&mut h, "navigator.show", json!({"kind": "actuators", "on": true}));
    settle(&mut h);
    settle(&mut h);
    let cell = h
        .get_all_by_role(egui::Role::Cell)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.contains(text)))
        .expect("the Function text cell");
    let width = cell.rect().width();
    assert!(width >= 110.0, "Function text column shrunk to {width} px");
    h.state_mut().shell_mut().shutdown();
}
