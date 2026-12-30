// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A document of a part read in the window beside its sheet (doc 07 §5.15): the keys turn its pages, what is wider
//! than the narrower sheet scrolls into view sideways, and Escape closes the document and leaves the sheet.

use crate::support::{Scripted, Tmp, dispatch, harness, settle, wait_jobs_and_settle};
use egui::{Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

#[test]
fn a_document_beside_the_sheet_takes_the_keys_and_the_sheet_scrolls_sideways() {
    let tmp = Tmp::new();
    let datasheet = tmp.path("EX-TB-2 datasheet.pdf");
    std::fs::write(&datasheet, ew_testdir::blank_pdf(2)).expect("written");
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    let project = json!({"dir": tmp.path("p.ew"), "template": "builtin"});
    dispatch(&mut h, "file.new", project);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "EX-TB-2")] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    dispatch(&mut h, "parts.save", json!({}));
    dispatch(&mut h, "parts.document_add", json!({"path": datasheet}));
    dispatch(&mut h, "part.document_open", json!({"document": 1}));
    wait_jobs_and_settle(&mut h);
    let page = |h: &egui_kittest::Harness<'_, ew_ui::app::App>| h.state().shell().reader().map(|r| r.page);
    assert_eq!(page(&h), Some(0));
    h.key_press(egui::Key::PageDown);
    wait_jobs_and_settle(&mut h);
    assert_eq!(page(&h), Some(1));

    // Connection points is wider than the sheet beside a document: its last column, Wired at, is scrolled to.
    let sheet = h.get_by_role_and_label(egui::Role::Group, "Part sheet").rect();
    h.hover_at(sheet.center());
    h.event(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(-40.0, 0.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(&mut h);
    settle(&mut h);
    let wired: Vec<egui::Rect> = (h.query_all_by_label_contains("Wired at"))
        .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::ComboBox)
        .map(|n| n.rect())
        .collect();
    assert!(!wired.is_empty());
    for cell in wired {
        assert!(cell.right() <= sheet.right(), "{cell:?} past the sheet {sheet:?}");
    }

    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(page(&h), None, "Escape closes the document");
    let shell = h.state().shell();
    assert!(
        shell.parts_place().is_some_and(|p| p.sheet.is_some()),
        "and not the sheet"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Typing a page number and pressing Enter in the same frame jumps to that page instead of reading the previous
/// frame's buffered text.
#[test]
fn typing_a_page_number_and_enter_in_one_frame_turns_to_that_page() {
    let tmp = Tmp::new();
    let datasheet = tmp.path("EX-TB-3 datasheet.pdf");
    std::fs::write(&datasheet, ew_testdir::blank_pdf(3)).expect("written");
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    let project = json!({"dir": tmp.path("p.ew"), "template": "builtin"});
    dispatch(&mut h, "file.new", project);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "EX-TB-3")] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    dispatch(&mut h, "parts.save", json!({}));
    dispatch(&mut h, "parts.document_add", json!({"path": datasheet}));
    dispatch(&mut h, "part.document_open", json!({"document": 1}));
    wait_jobs_and_settle(&mut h);
    h.get_by_role_and_label(egui::Role::TextInput, "Page").click();
    settle(&mut h);
    // Replace "1" with "3" and press Enter before the next frame runs.
    h.event(egui::Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.event(egui::Event::Text("3".to_owned()));
    h.event(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    wait_jobs_and_settle(&mut h);
    assert_eq!(h.state().shell().reader().map(|r| r.page), Some(2));
    h.state_mut().shell_mut().shutdown();
}
