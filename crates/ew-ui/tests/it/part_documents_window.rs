// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A document of a part read in the window beside its sheet (doc 07 §5.15): the keys turn its pages, what is wider
//! than the narrower sheet scrolls into view sideways, and Escape closes the document and leaves the sheet.

use crate::support::{MAIN, Scripted, Tmp, dispatch, harness, settle, wait_jobs_and_settle};
use egui::{Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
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

/// A part of one's own with the document `file` of `bytes` read beside its sheet, in a window of `ppp` pixels a point
/// whose renderer takes textures of at most 2048 pixels a side (the harness's, as a software renderer's).
fn reading(tmp: &Tmp, file: &str, bytes: &[u8], ppp: f32) -> Harness<'static, App> {
    let path = tmp.path(file);
    std::fs::write(&path, bytes).expect("written");
    let mut h = harness(tmp, Scripted::default(), None);
    // A screen scaled to `ppp`, the window kept at its size in points once the scale has taken hold.
    h.set_pixels_per_point(ppp);
    settle(&mut h);
    h.set_size(MAIN);
    settle(&mut h);
    assert_eq!(h.ctx.content_rect().size(), MAIN);
    assert_eq!(h.ctx.pixels_per_point(), ppp);
    let project = json!({"dir": tmp.path("p.ew"), "template": "builtin"});
    dispatch(&mut h, "file.new", project);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "EX-TB-6")] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    dispatch(&mut h, "parts.save", json!({}));
    dispatch(&mut h, "parts.document_add", json!({"path": path}));
    dispatch(&mut h, "part.document_open", json!({"document": 1}));
    wait_jobs_and_settle(&mut h);
    wait_jobs_and_settle(&mut h);
    h
}

/// The per cent the reader shows, and the pixels of its first page's picture.
fn shown(h: &Harness<'_, App>) -> (u16, (u32, u32)) {
    let reader = h.state().shell().reader().expect("the reader is open");
    let pixels = (reader.drawn(0, 0))
        .and_then(|d| d.pixels.as_ref())
        .expect("its first page is drawn");
    (reader.percent, (pixels.width, pixels.height))
}

/// Asks for 200 per cent and waits for the page drawn again.
fn at_200(h: &mut Harness<'_, App>) {
    dispatch(h, "document.zoom", json!({"percent": 200}));
    wait_jobs_and_settle(h);
    wait_jobs_and_settle(h);
}

/// Whether the reader's + is greyed.
fn no_larger(h: &Harness<'_, App>) -> bool {
    h.get_by_role_and_label(egui::Role::Button, "Larger")
        .accesskit_node()
        .is_disabled()
}

#[test]
fn an_a4_page_asked_at_200_per_cent_stops_where_the_renderer_does() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "a4.pdf", &ew_testdir::blank_pdf(1), 1.0);
    at_200(&mut h);
    // A4 is 2048 pixels high at 182 per cent: it stops there, and the number is the zoom drawn.
    let (percent, (w, height)) = shown(&h);
    assert_eq!(percent, 182);
    assert!(height <= 2048, "{w} × {height}");
    let drawn = 595.0 * 96.0 / 72.0 * f32::from(percent) / 100.0;
    assert!((drawn - w as f32).abs() < 5.0, "{w} against {drawn}");
    assert!(no_larger(&h));
    dispatch(&mut h, "document.zoom", json!({"to": "in"}));
    wait_jobs_and_settle(&mut h);
    assert_eq!(shown(&h).0, 182);
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_page_opened_at_150_per_cent_scaling_fits_the_renderer() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "a4.pdf", &ew_testdir::blank_pdf(1), 1.5);
    let (_, (w, height)) = shown(&h);
    assert_eq!((w, height), (1447, 2048));
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_very_tall_page_shows_as_small_as_its_picture_can_be() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "tall.pdf", &ew_testdir::sized_pdf(1, (100, 8000)), 1.0);
    let (percent, (w, height)) = shown(&h);
    assert_eq!((w, height), (25, 2048));
    assert!(percent < 25, "{percent}");
    assert!(no_larger(&h));
    // Whole page fits it smaller still; zooming out from below 25 % must not jump back up.
    dispatch(&mut h, "document.zoom", json!({"to": "page"}));
    wait_jobs_and_settle(&mut h);
    wait_jobs_and_settle(&mut h);
    let whole = shown(&h).0;
    assert!(whole < percent, "{whole} against {percent}");
    dispatch(&mut h, "document.zoom", json!({"to": "out"}));
    wait_jobs_and_settle(&mut h);
    wait_jobs_and_settle(&mut h);
    assert_eq!(shown(&h).0, whole);
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn zoom_in_disables_at_400_per_cent_on_a_small_page() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "small.pdf", &ew_testdir::sized_pdf(1, (200, 200)), 1.0);
    dispatch(&mut h, "document.zoom", json!({"percent": 400}));
    wait_jobs_and_settle(&mut h);
    wait_jobs_and_settle(&mut h);
    assert_eq!(shown(&h).0, 400);
    assert!(no_larger(&h));
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_picture_larger_than_the_renderer_takes_is_drawn_within_it() {
    let tmp = Tmp::new();
    let mut picture = Vec::new();
    let mut encoder = png::Encoder::new(&mut picture, 3000, 2000);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header().expect("a header");
    writer
        .write_image_data(&vec![128; 3000 * 2000])
        .expect("its pixels");
    writer.finish().expect("a PNG");
    let mut h = reading(&tmp, "plate.png", &picture, 1.0);
    at_200(&mut h);
    // 3000 pixels wide is its own size; the renderer takes 2048 of them.
    let (percent, (w, height)) = shown(&h);
    assert_eq!(percent, 68);
    assert!(w <= 2048 && w > 2000 && height * 3 <= w * 2 + 2, "{w} × {height}");
    assert!(no_larger(&h));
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
