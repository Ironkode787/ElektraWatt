// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one cell editor of every grid (doc 16a §6.21, `components::paint_cell_editor`) keeps the cell's text where it
//! stood: a cell at rest and the same cell in edit paint its text at the same x and on the same baseline, in
//! Properties, the PLC grid and the station view's channel table.

use crate::support::{self, Tmp, dispatch, on_sample, settle};
use ew_ui::app::App;
use ew_viewmodel::navigators::{NavKind, NavRole};
use serde_json::json;

type Window = egui_kittest::Harness<'static, App>;

/// Where the last frame painted `text` (each galley's top-left), in painting order.
fn origins(h: &Window, text: &str) -> Vec<egui::Pos2> {
    support::texts(h)
        .iter()
        .filter(|t| t.galley.text() == text)
        .map(|t| t.pos)
        .collect()
}

/// Whether the cell's text in edit stands where it stood at rest (a choice list under the editor may print it again).
fn holds(rest: &[egui::Pos2], edit: &[egui::Pos2]) -> bool {
    edit.iter().any(|e| {
        rest.iter()
            .any(|r| (r.x - e.x).abs() < 0.5 && (r.y - e.y).abs() < 0.5)
    })
}

/// A PLC channel of the sample with a function text: its row key, its channel, its module, its station and its text.
pub(crate) fn channel(h: &Window) -> (String, String, String, String, String) {
    let shell = h.state().shell();
    let t = shell
        .nav(NavKind::Plc)
        .and_then(|n| n.table())
        .expect("the PLC rows");
    let col = t
        .columns
        .iter()
        .position(|c| c.key == "function_text")
        .expect("Function text");
    let node = (t.nodes.iter())
        .find(|n| n.role == NavRole::Channel && n.cells.get(col).is_some_and(|s| !s.is_empty()))
        .expect("a channel with a function text");
    let mut up = node.parent;
    let station = loop {
        let p = &t.nodes[up.expect("a station above") as usize];
        if p.role == NavRole::Station {
            break p.records[0].to_string();
        }
        up = p.parent;
    };
    (
        node.key.clone(),
        node.records[0].to_string(),
        node.records[1].to_string(),
        station,
        node.cells[col].clone(),
    )
}

#[test]
fn a_cell_in_edit_keeps_its_text_where_it_stood() {
    let mut wrong = Vec::new();
    // Properties: a page's Surface.
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "select.set", json!({"ids": []}));
    settle(&mut h);
    let text = "-UC1 mounting plate";
    // The row in view, the cursor on it, as it stands when it goes into edit.
    dispatch(&mut h, "props.row", json!({"to": "page/derived.surface"}));
    settle(&mut h);
    let rest = origins(&h, text);
    dispatch(&mut h, "props.edit", json!({"row": "page/derived.surface"}));
    settle(&mut h);
    let edit = origins(&h, text);
    if !holds(&rest, &edit) {
        wrong.push(format!("Properties: {rest:?} at rest, {edit:?} in edit"));
    }
    // The PLC grid's Function text cell.
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "navigator.show", json!({"kind": "plc"}));
    dispatch(&mut h, "navigator.table", json!({"kind": "plc", "on": true}));
    settle(&mut h);
    let (key, _, _, _, symbol) = channel(&h);
    let rest = origins(&h, &symbol);
    dispatch(
        &mut h,
        "table.edit",
        json!({"kind": "plc", "row": key, "column": "function_text"}),
    );
    settle(&mut h);
    let edit = origins(&h, &symbol);
    if !holds(&rest, &edit) {
        wrong.push(format!("the PLC grid: {rest:?} at rest, {edit:?} in edit"));
    }
    // The station view's channel table.
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "navigator.show", json!({"kind": "plc"}));
    settle(&mut h);
    let (_, channel, module, station, symbol) = channel(&h);
    dispatch(&mut h, "plc.rack_editor", json!({"station": station}));
    dispatch(&mut h, "plc.rack_select", json!({"card": module}));
    settle(&mut h);
    let rest = origins(&h, &symbol);
    dispatch(
        &mut h,
        "plc.rack_channel",
        json!({"channel": channel, "column": "function_text"}),
    );
    settle(&mut h);
    let edit = origins(&h, &symbol);
    if !holds(&rest, &edit) {
        wrong.push(format!("the station view: {rest:?} at rest, {edit:?} in edit"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
