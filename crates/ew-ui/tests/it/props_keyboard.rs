// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties by the keyboard alone (kittest, no rendering), on a writable copy of the sample: Tab walks the header,
//! the Key rows and the topic lines in reading order with the row cursor on the row it is in; after a commit or a cancel
//! the focus is back on the grid at the row; a reset chip is reached by Tab and pressed by Enter.

use crate::support;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_viewmodel::properties::{Block, Provenance, row_label};
use ew_viewmodel::shell::Focus;
use serde_json::json;
use support::{Tmp, dispatch, settle};

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    settle(h);
}

/// F6 until Properties has the focus.
fn to_properties(h: &mut Harness<'_, App>) {
    for _ in 0..8 {
        if h.state().shell().focus() == Some(Focus::Properties) {
            return;
        }
        press(h, Key::F6);
    }
    panic!("F6 reaches Properties");
}

/// The focused node's role, name and rectangle.
fn focused(h: &Harness<'_, App>) -> (egui::Role, String, egui::Rect) {
    let n = h.get(By::new().predicate(|n| n.is_focused()));
    (
        n.accesskit_node().role(),
        n.accesskit_node().label().unwrap_or_default(),
        n.rect(),
    )
}

/// The key of the row of the sheet on show labelled `label`.
fn row_key(h: &Harness<'_, App>, label: &str) -> Option<String> {
    let sheet = h.state().shell().property_grid().sheet()?;
    sheet.sections.iter().find_map(|s| {
        s.rows
            .iter()
            .find(|r| row_label(s, r) == label)
            .map(|r| r.key.clone())
    })
}

/// From the grid, Tab stops at the header's controls, each Key row's label, value and "…", and each topic's line, in
/// reading order, then goes on into the next pane (doc 16 §4: no pane wraps Tab); a stop in a row puts the row cursor
/// there.
#[test]
fn tab_walks_the_pane_in_reading_order_and_the_cursor_follows() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    settle(&mut h);
    to_properties(&mut h);
    let (role, name, _) = focused(&h);
    assert_eq!((role, name.as_str()), (egui::Role::Group, "Properties"));
    let topics: Vec<String> = h
        .state()
        .shell()
        .properties_layout()
        .into_iter()
        .filter_map(|b| match b {
            Block::Topic(t) => Some(t.title),
            _ => None,
        })
        .collect();
    assert!(!topics.is_empty());
    let mut stops: Vec<(egui::Role, String, egui::Rect)> = Vec::new();
    loop {
        press(&mut h, Key::Tab);
        let stop = focused(&h);
        assert_ne!(stop.1, "Properties", "Tab comes back to the grid: {stops:?}");
        if h.state().shell().focus() != Some(Focus::Properties) {
            break;
        }
        assert!(stops.len() < 60, "Tab stays in the pane: {stops:?}");
        // A row's "…" names its row; its value and its label stand in it. A topic's line is no row, though its
        // sheet may hold a heading row of its name (Structure's, which the topic does not draw twice).
        let row = stop.1.strip_prefix("Actions of ").unwrap_or(&stop.1).to_owned();
        if let Some(key) =
            row_key(&h, &row).filter(|_| stop.0 != egui::Role::Link && !topics.contains(&stop.1))
        {
            assert_eq!(
                h.state().shell().properties_row().as_deref(),
                Some(key.as_str()),
                "the cursor on the row of {stop:?}"
            );
        }
        stops.push(stop);
    }
    for pair in stops.windows(2) {
        let (a, b) = (pair[0].2, pair[1].2);
        let same_line = (a.center().y - b.center().y).abs() < 4.0;
        assert!(
            if same_line {
                b.left() > a.left()
            } else {
                b.center().y > a.center().y
            },
            "reading order: {:?} then {:?}",
            pair[0],
            pair[1]
        );
    }
    for title in &topics {
        assert!(
            stops.iter().any(|(_, name, _)| name == title),
            "Tab reaches the topic {title}: {stops:?}"
        );
    }
}

/// F2 edits the cursor row; Enter commits and Escape cancels, each leaving the focus on the grid at the row. Enter on a
/// value Tab reached edits that row, and Escape leaves the focus on the grid at it.
#[test]
fn the_focus_is_back_on_the_grid_at_the_row_after_a_commit_or_a_cancel() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    settle(&mut h);
    to_properties(&mut h);
    dispatch(&mut h, "props.row", json!({"to": "device/function_text"}));
    settle(&mut h);
    let on_the_grid = |h: &Harness<'_, App>, what: &str| {
        assert_eq!(focused(h).1, "Properties", "{what}: the focus on the grid");
        assert!(
            h.state().shell().property_grid().edit().is_none(),
            "{what}: no edit"
        );
        assert_eq!(
            h.state().shell().properties_row().as_deref(),
            Some("device/function_text"),
            "{what}: at the row"
        );
    };
    press(&mut h, Key::F2);
    assert_eq!(focused(&h).0, egui::Role::TextInput, "F2 edits");
    h.event(egui::Event::Text("Feeder".to_owned()));
    settle(&mut h);
    press(&mut h, Key::Enter);
    on_the_grid(&h, "Enter");
    press(&mut h, Key::F2);
    press(&mut h, Key::Escape);
    on_the_grid(&h, "Escape");
    press(&mut h, Key::ArrowDown);
    for _ in 0..20 {
        if focused(&h).1 == "Feeder" {
            break;
        }
        press(&mut h, Key::Tab);
    }
    assert_eq!(focused(&h).1, "Feeder", "Tab reaches the value");
    press(&mut h, Key::Enter);
    assert_eq!(
        focused(&h).0,
        egui::Role::TextInput,
        "Enter on the value edits it"
    );
    press(&mut h, Key::Escape);
    on_the_grid(&h, "Escape on a value Tab reached");
}

/// An overridden value's chip ("Reset to computed") is a Tab stop, and Enter on it resets the value: a wire's
/// Cross-section typed over its derived value comes back derived.
#[test]
fn the_reset_chip_is_reached_and_pressed_by_the_keyboard() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["wire:-X1011:L1/a -> -101Q1:1"]}),
    );
    dispatch(&mut h, "props.row", json!({"to": "connection/derived.csa"}));
    dispatch(&mut h, "props.edit", json!({}));
    dispatch(&mut h, "props.input", json!({"text": "2.5"}));
    dispatch(&mut h, "props.commit", json!({}));
    settle(&mut h);
    let provenance = |h: &Harness<'_, App>| {
        let sheet = h.state().shell().property_grid().sheet().expect("a sheet");
        ew_viewmodel::properties::find_row(sheet, "connection/derived.csa")
            .map(|(_, r)| r.provenance.clone())
            .expect("the Cross-section row")
    };
    assert!(
        matches!(provenance(&h), Provenance::Overridden { .. }),
        "overridden"
    );
    to_properties(&mut h);
    for _ in 0..60 {
        if focused(&h).1 == "Reset to computed" {
            break;
        }
        press(&mut h, Key::Tab);
    }
    assert_eq!(focused(&h).1, "Reset to computed", "Tab reaches the reset chip");
    press(&mut h, Key::Enter);
    assert!(
        !matches!(provenance(&h), Provenance::Overridden { .. }),
        "Enter reset it: {:?}",
        provenance(&h)
    );
}

/// Enter in the field of a potential's type that the flow gives confirms it, which defines the potential; the field
/// left by Tab as it was defines nothing (doc 08 §14.4 rule 3).
#[test]
fn enter_confirms_a_potentials_derived_type_and_tab_does_not() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    let ptype = "potential_def/ptype";
    dispatch(&mut h, "potential.show", json!({"at": "-101F1:2"}));
    settle(&mut h);
    to_properties(&mut h);
    let made = |h: &Harness<'_, App>| h.state().shell().recorded_commands().len();
    let steps = made(&h);
    for (key, defined) in [(Key::Tab, 0), (Key::Enter, 1)] {
        dispatch(&mut h, "props.row", json!({ "to": ptype }));
        settle(&mut h);
        press(&mut h, Key::F2);
        assert_eq!(focused(&h).0, egui::Role::TextInput, "F2 edits");
        press(&mut h, key);
        assert_eq!(made(&h), steps + defined, "{key:?}");
        if key == Key::Tab {
            press(&mut h, Key::Escape);
        }
    }
    let last = h.state().shell().recorded_commands().last().expect("a step");
    assert_eq!(last.cmd, "potential.define", "{}", last.params);
}
