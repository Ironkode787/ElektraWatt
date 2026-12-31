// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's documents in the window (doc 07 §5.15): Add files… takes several at once, and a document is read beside
//! the sheet, where the keys turn its pages, what is wider than the narrower sheet scrolls into view sideways, and
//! Escape closes the document and leaves the sheet.

use crate::support::{MAIN, Scripted, Tmp, dispatch, harness, settle, wait_jobs_and_settle};
use egui::{Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::{App, Pick};
use ew_viewmodel::shell::{PickKind, Prompt};
use serde_json::json;

/// Add files… asks once for several files, which go as dropped files do: each document among them is a row of the
/// sheet, and each file that is none is said at its foot.
#[test]
fn add_files_takes_several_files_in_one_dialog() {
    assert_eq!(Prompt::OpenDocument.spec().kind, PickKind::Files);
    let tmp = Tmp::new();
    let files = ["datasheet.pdf", "notes.txt", "manual.pdf", "old.txt"].map(|n| tmp.path(n));
    for file in &files {
        let pdf = file.extension().is_some_and(|e| e == "pdf");
        let bytes = if pdf {
            ew_testdir::blank_pdf(1)
        } else {
            b"no document".to_vec()
        };
        std::fs::write(file, bytes).expect("written");
    }
    let platform = Scripted::default();
    platform
        .answers
        .borrow_mut()
        .push_back(Pick::Paths(files.to_vec()));
    let mut h = harness(&tmp, platform.clone(), None);
    settle(&mut h);
    let project = json!({"dir": tmp.path("p.ew"), "template": "builtin"});
    dispatch(&mut h, "file.new", project);
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "EX-TB-5")] {
        dispatch(&mut h, "parts.field", json!({"field": field, "value": value}));
    }
    dispatch(&mut h, "parts.save", json!({}));
    wait_jobs_and_settle(&mut h);
    h.get_by_label("Add files…").click();
    settle(&mut h);
    assert_eq!(*platform.asked.borrow(), [Prompt::OpenDocument]);
    let titles: Vec<_> = (h.query_all_by_role_and_label(egui::Role::TextInput, "Title"))
        .filter_map(|n| n.accesskit_node().value())
        .collect();
    assert_eq!(titles, ["datasheet", "manual"]);
    h.get_by_label_contains("notes.txt is not a PDF, PNG or JPEG file");
    h.get_by_label_contains("old.txt is not a PDF, PNG or JPEG file");
    h.state_mut().shell_mut().shutdown();
}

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

/// The frames a zoom or a page turned to takes: the page drawn again, and what the window then shows.
fn after(h: &mut Harness<'_, App>) {
    wait_jobs_and_settle(h);
    wait_jobs_and_settle(h);
}

/// The page the reader says it is on (0-based).
fn on_page(h: &Harness<'_, App>) -> Option<usize> {
    h.state().shell().reader().map(|r| r.page)
}

/// The white sheets painted in the reader, beside the part's sheet, from the top one down.
fn sheets(h: &Harness<'_, App>) -> Vec<egui::Rect> {
    let left = h
        .get_by_role_and_label(egui::Role::Group, "Part sheet")
        .rect()
        .right();
    let mut out: Vec<egui::Rect> = (crate::support::shapes(h).into_iter())
        .filter_map(|(shape, clip)| match shape {
            egui::Shape::Rect(r)
                if r.fill == egui::Color32::WHITE && r.rect.height() > 100.0 && clip.left() >= left - 1.0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.top().total_cmp(&b.top()));
    out
}

#[test]
fn a_zoom_from_the_strip_keeps_the_page_in_view() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "four.pdf", &ew_testdir::blank_pdf(4), 1.0);
    dispatch(&mut h, "document.page", json!({"page": 4}));
    after(&mut h);
    assert_eq!(on_page(&h), Some(3));
    let top = sheets(&h)[0].top();
    // The last page stays at the top, whichever way it is zoomed.
    for button in ["Larger", "Smaller", "Fit width", "Whole page", "Fit width"] {
        h.get_by_role_and_label(egui::Role::Button, button).click();
        after(&mut h);
        assert_eq!(on_page(&h), Some(3), "after {button}");
        let sheet = sheets(&h)[0];
        assert!(
            (sheet.top() - top).abs() < 2.0,
            "{button}: {sheet:?} against {top}"
        );
    }
    // A page smaller than the reader leaves room over the last one, which stays the page on: and comes back to the top.
    dispatch(&mut h, "document.zoom", json!({"percent": 67}));
    after(&mut h);
    assert_eq!(on_page(&h), Some(3), "at 67 per cent");
    h.get_by_role_and_label(egui::Role::Button, "Fit width").click();
    after(&mut h);
    assert_eq!(on_page(&h), Some(3));
    assert!((sheets(&h)[0].top() - top).abs() < 2.0);
    // Halfway down a page, the same place of the page stays at the top.
    dispatch(&mut h, "document.page", json!({"page": 2}));
    after(&mut h);
    let reader = sheets(&h)[0];
    h.hover_at(egui::pos2(reader.center().x, 600.0));
    h.event(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -600.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    for _ in 0..40 {
        h.step();
    }
    after(&mut h);
    let down = |sheet: egui::Rect| (top - sheet.top()) / sheet.height();
    let before = down(sheets(&h)[0]);
    assert!(before > 0.2 && on_page(&h) == Some(1), "{before}");
    h.get_by_role_and_label(egui::Role::Button, "Larger").click();
    after(&mut h);
    let larger = down(sheets(&h)[0]);
    assert!((larger - before).abs() < 0.01, "{larger} against {before}");
    assert_eq!(on_page(&h), Some(1));
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_zoomed_page_is_dragged_sideways_and_up_and_down() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "a4.pdf", &ew_testdir::blank_pdf(2), 1.0);
    at_200(&mut h);
    let before = sheets(&h)[0];
    let from = egui::pos2(1400.0, 700.0);
    let to = from - Vec2::new(100.0, 300.0);
    h.event(egui::Event::PointerMoved(from));
    h.step();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(button(from, true));
    h.step();
    for k in 1..=10u8 {
        h.event(egui::Event::PointerMoved(
            from + (to - from) * (f32::from(k) / 10.0),
        ));
        h.step();
    }
    h.event(button(to, false));
    h.step();
    after(&mut h);
    let dragged = sheets(&h)[0];
    assert!(before.left() - dragged.left() > 60.0, "{before:?} to {dragged:?}");
    assert!(before.top() - dragged.top() > 200.0, "{before:?} to {dragged:?}");
    h.state_mut().shell_mut().shutdown();
}

/// Ctrl+wheel over the reader: `notches` of the wheel up (negative: down).
fn ctrl_wheel(h: &mut Harness<'_, App>, notches: f32) {
    h.hover_at(egui::pos2(1400.0, 500.0));
    h.event(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, notches),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::COMMAND,
    });
    // egui spreads a turn of the wheel over several frames.
    for _ in 0..60 {
        h.step();
    }
    after(h);
}

/// Whether the reader's − is greyed.
fn no_smaller(h: &Harness<'_, App>) -> bool {
    h.get_by_role_and_label(egui::Role::Button, "Smaller")
        .accesskit_node()
        .is_disabled()
}

#[test]
fn ctrl_wheel_moves_between_the_smallest_and_the_largest_zoom_without_a_jump() {
    let tmp = Tmp::new();
    // A page so tall that Whole page is far under 25 per cent, and the largest it is drawn is under 25 too.
    let mut h = reading(&tmp, "tall.pdf", &ew_testdir::sized_pdf(1, (100, 8000)), 1.0);
    let largest = shown(&h).0;
    assert!(largest < 25 && !no_smaller(&h), "{largest}");
    h.get_by_role_and_label(egui::Role::Button, "Smaller").click();
    after(&mut h);
    let smallest = shown(&h).0;
    assert!(
        smallest < largest && no_smaller(&h),
        "{smallest} against {largest}"
    );
    ctrl_wheel(&mut h, 1.0);
    let one = shown(&h).0;
    assert!(one > smallest && one < largest, "{one}: {smallest} to {largest}");
    ctrl_wheel(&mut h, -10.0);
    assert_eq!(shown(&h).0, smallest);
    ctrl_wheel(&mut h, 10.0);
    assert_eq!(shown(&h).0, largest);
    ctrl_wheel(&mut h, -1.0);
    let down = shown(&h).0;
    assert!(
        down > smallest && down < largest,
        "{down}: {smallest} to {largest}"
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_smallest_zoom_of_a_usual_page_is_25_per_cent() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "a4.pdf", &ew_testdir::blank_pdf(1), 1.0);
    ctrl_wheel(&mut h, -30.0);
    assert_eq!(shown(&h).0, 25);
    assert!(no_smaller(&h));
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_field_in_use_has_escape_and_the_page_keys_before_the_document() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "three.pdf", &ew_testdir::blank_pdf(3), 1.0);
    let value = |h: &Harness<'_, App>| {
        h.get_by_role_and_label(egui::Role::TextInput, "Page")
            .accesskit_node()
            .value()
    };
    // The Page field, typed in: the keys are its own, and Escape gives the number back and leaves it.
    h.get_by_role_and_label(egui::Role::TextInput, "Page").click();
    settle(&mut h);
    h.key_press(egui::Key::Backspace);
    h.step();
    h.event(egui::Event::Text("3".to_owned()));
    h.step();
    h.key_press(egui::Key::PageDown);
    after(&mut h);
    assert_eq!(on_page(&h), Some(0), "Page Down in the field turns no page");
    h.key_press(egui::Key::Escape);
    after(&mut h);
    assert_eq!(on_page(&h), Some(0), "the document stays open, on its page");
    assert_eq!(value(&h).as_deref(), Some("1"));
    assert!(!h.ctx.text_edit_focused(), "the field is left");
    assert!(
        h.query_all_by_label_contains("No document is open")
            .next()
            .is_none()
    );
    // Left without typing, the Page field turns nothing: a page scrolled down in stays where it is.
    h.hover_at(egui::pos2(1400.0, 600.0));
    h.event(egui::Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -200.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    for _ in 0..40 {
        h.step();
    }
    after(&mut h);
    let down = sheets(&h)[0].top();
    h.get_by_role_and_label(egui::Role::TextInput, "Page").click();
    settle(&mut h);
    // A click on the reader's surround, left of the page.
    let surround = egui::pos2(sheets(&h)[0].left() - 8.0, 600.0);
    h.hover_at(surround);
    h.drag_at(surround);
    h.step();
    h.drop_at(surround);
    after(&mut h);
    assert!(!h.ctx.text_edit_focused());
    assert!((sheets(&h)[0].top() - down).abs() < 1.0);
    // A field of the part's sheet beside it, typed in and not.
    for typed in [true, false] {
        h.get_by_role_and_label(egui::Role::TextInput, "Title").click();
        settle(&mut h);
        if typed {
            h.event(egui::Event::Text("x".to_owned()));
            settle(&mut h);
        }
        h.key_press(egui::Key::PageDown);
        after(&mut h);
        assert_eq!(on_page(&h), Some(0), "typed: {typed}");
        h.key_press(egui::Key::Escape);
        after(&mut h);
        assert_eq!(on_page(&h), Some(0), "typed: {typed}");
        assert!(!h.ctx.text_edit_focused(), "typed: {typed}");
        assert!(h.state().shell().parts_place().is_some_and(|p| p.sheet.is_some()));
    }
    // No field in use: Escape closes the document and leaves the sheet.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(on_page(&h), None);
    assert!(h.state().shell().parts_place().is_some_and(|p| p.sheet.is_some()));
    assert!(
        h.query_all_by_label_contains("No document is open")
            .next()
            .is_none()
    );
    h.state_mut().shell_mut().shutdown();
}

/// Closed partway down page 1, then opened again, itself or another of its page size: every opening starts at the top of
/// page 1 and is drawn, at the zoom it first opened with.
#[test]
fn a_document_opened_again_starts_at_the_top_of_page_1_and_is_drawn() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "four.pdf", &ew_testdir::blank_pdf(4), 1.0);
    let other = tmp.path("three.pdf");
    std::fs::write(&other, ew_testdir::blank_pdf(3)).expect("written");
    dispatch(&mut h, "parts.document_add", json!({"path": other}));
    after(&mut h);
    let (top, first) = (sheets(&h)[0].top(), shown(&h));
    for document in [1, 2] {
        h.hover_at(egui::pos2(1400.0, 600.0));
        h.event(egui::Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -200.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        for _ in 0..40 {
            h.step();
        }
        after(&mut h);
        assert!(sheets(&h)[0].top() < top - 100.0);
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert_eq!(on_page(&h), None);
        dispatch(&mut h, "part.document_open", json!({"document": document}));
        after(&mut h);
        assert_eq!(on_page(&h), Some(0), "document {document}");
        assert_eq!(shown(&h), first, "document {document}");
        assert!((sheets(&h)[0].top() - top).abs() < 1.0, "document {document}");
    }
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

/// Previous and Next beside the page number step between pages (disabled at the ends, with the neighbour page keys in
/// their tooltips), and the mouse wheel moves across the foot of a page onto the next page and back at the head — at
/// Fit width and when zoomed out alike.
#[test]
fn reader_previous_next_buttons_and_wheel_turn_pages() {
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "two.pdf", &ew_testdir::blank_pdf(2), 1.0);
    fn prev<'h>(h: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
        h.get_by_role_and_label(egui::Role::Button, "Previous")
    }
    fn next<'h>(h: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
        h.get_by_role_and_label(egui::Role::Button, "Next")
    }
    assert_eq!(on_page(&h), Some(0));
    assert!(
        prev(&h).accesskit_node().is_disabled(),
        "Previous disabled on page 1"
    );
    assert!(!next(&h).accesskit_node().is_disabled(), "Next enabled on page 1");

    // Click Next to reach page 2, then Previous to return to page 1.
    next(&h).click();
    after(&mut h);
    assert_eq!(on_page(&h), Some(1));
    assert!(
        !prev(&h).accesskit_node().is_disabled(),
        "Previous enabled on page 2"
    );
    assert!(
        next(&h).accesskit_node().is_disabled(),
        "Next disabled on last page"
    );

    prev(&h).click();
    after(&mut h);
    assert_eq!(on_page(&h), Some(0));

    // Wheel down past the foot of page 1 reaches page 2, and wheel up past its head returns to page 1.
    let wheel = |h: &mut Harness<'_, App>, lines: f32| {
        h.hover_at(egui::pos2(1400.0, 500.0));
        h.event(egui::Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: Vec2::new(0.0, lines),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        for _ in 0..40 {
            h.step();
        }
        after(h);
    };
    wheel(&mut h, -35.0);
    wheel(&mut h, -35.0);
    assert_eq!(
        on_page(&h),
        Some(1),
        "wheel down past foot of page 1 moves to page 2; sheets={:?}",
        sheets(&h)
    );
    wheel(&mut h, 35.0);
    wheel(&mut h, 35.0);
    assert_eq!(
        on_page(&h),
        Some(0),
        "wheel up past head of page 2 returns to page 1; sheets={:?}",
        sheets(&h)
    );

    // At 50 % zoom (two pages taller than viewport, but page 1 stays partly visible at max scroll), scrolling down to
    // the foot still turns to page 2 and scrolling back up returns to page 1.
    dispatch(&mut h, "document.zoom", json!({"percent": 50}));
    after(&mut h);
    assert_eq!(on_page(&h), Some(0));
    wheel(&mut h, -20.0);
    assert_eq!(
        on_page(&h),
        Some(1),
        "wheel down at 50% zoom updates to page 2; sheets={:?}",
        sheets(&h)
    );
    wheel(&mut h, 20.0);
    assert_eq!(
        on_page(&h),
        Some(0),
        "wheel up at 50% zoom returns to page 1; sheets={:?}",
        sheets(&h)
    );

    // Neighbour keys PageDown and PageUp step pages too.
    h.key_press(egui::Key::PageDown);
    after(&mut h);
    assert_eq!(on_page(&h), Some(1));
    h.key_press(egui::Key::PageUp);
    after(&mut h);
    assert_eq!(on_page(&h), Some(0));
    h.state_mut().shell_mut().shutdown();

    // Several pages in view at once: the column's foot is the last page, its head the first.
    let tmp = Tmp::new();
    let mut h = reading(&tmp, "six.pdf", &ew_testdir::blank_pdf(6), 1.0);
    dispatch(&mut h, "document.zoom", json!({"percent": 33}));
    after(&mut h);
    wheel(&mut h, -90.0);
    assert_eq!(on_page(&h), Some(5), "at the foot; sheets={:?}", sheets(&h));
    wheel(&mut h, 90.0);
    assert_eq!(on_page(&h), Some(0), "at the head; sheets={:?}", sheets(&h));
    h.state_mut().shell_mut().shutdown();
}

/// With the document viewer open beside a part's sheet at 1920 × 1080 and at 2560 × 1440 (Q1-6), the pin cells of
/// On the schematic stay side by side on their row instead of collapsing into one tall column, and each piece's
/// Symbol selector stays inside the sheet without clipping.
#[test]
fn part_sheet_beside_reader_keeps_pins_horizontal_and_symbol_unclipped() {
    let tmp = Tmp::new();
    let datasheet = tmp.path("relay-datasheet.pdf");
    std::fs::write(&datasheet, ew_testdir::blank_pdf(2)).expect("written");
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    let project = json!({"dir": tmp.path("p.ew"), "template": "builtin"});
    dispatch(&mut h, "file.new", project);
    dispatch(&mut h, "parts.open", json!({"part": "EW-GEN-RLY-1"}));
    dispatch(&mut h, "parts.own", json!({}));
    dispatch(&mut h, "parts.document_add", json!({"path": datasheet}));
    dispatch(&mut h, "part.document_open", json!({"document": 1}));
    after(&mut h);

    for (label, size) in [("1920x1080", MAIN), ("2560x1440", egui::vec2(2560.0, 1440.0))] {
        h.set_size(size);
        after(&mut h);
        let sheet = h.get_by_role_and_label(egui::Role::Group, "Part sheet").rect();
        // Coil pins A1 and A2 stand side by side on one line.
        let p1 = h
            .get_by_role_and_label(egui::Role::TextInput, "Pin 1 of piece 1")
            .rect();
        let p2 = h
            .get_by_role_and_label(egui::Role::TextInput, "Pin 2 of piece 1")
            .rect();
        assert!(
            (p1.center().y - p2.center().y).abs() < 2.0 && p2.left() > p1.right(),
            "{label}: coil pins collapsed vertically: p1={p1:?}, p2={p2:?}"
        );
        // Three-pin changeover contact pins 11, 12, 14 stand side by side on one line.
        let c1 = h
            .get_by_role_and_label(egui::Role::TextInput, "Pin 1 of piece 2")
            .rect();
        let c2 = h
            .get_by_role_and_label(egui::Role::TextInput, "Pin 2 of piece 2")
            .rect();
        let c3 = h
            .get_by_role_and_label(egui::Role::TextInput, "Pin 3 of piece 2")
            .rect();
        assert!(
            (c1.center().y - c2.center().y).abs() < 2.0
                && (c2.center().y - c3.center().y).abs() < 2.0
                && c2.left() > c1.right()
                && c3.left() > c2.right(),
            "{label}: changeover pins collapsed: c1={c1:?}, c2={c2:?}, c3={c3:?}"
        );
        // Each piece's Symbol selector fits inside the sheet without clipping.
        for piece in [1, 2] {
            let sym = h
                .get_by_role_and_label(egui::Role::ComboBox, &format!("Symbol of piece {piece}"))
                .rect();
            assert!(
                sym.right() <= sheet.right() - 4.0,
                "{label}: Symbol of piece {piece} ({sym:?}) clipped past sheet ({sheet:?})"
            );
        }
    }
    // In a small window the sheet gives way: the document's strip stands beside it, not over it.
    h.set_size(egui::vec2(1280.0, 800.0));
    after(&mut h);
    let sheet = h.get_by_role_and_label(egui::Role::Group, "Part sheet").rect();
    let previous = h.get_by_role_and_label(egui::Role::Button, "Previous").rect();
    assert!(previous.left() >= sheet.right(), "{previous:?} over {sheet:?}");
    h.state_mut().shell_mut().shutdown();
}
