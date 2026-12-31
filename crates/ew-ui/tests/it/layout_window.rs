// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window, on a writable copy of the sample, folio 902: the Unplaced devices navigator's rows on show; the tool
//! options card while -101F1 (its placement deleted) floats, its two segmented controls (tab lists "Placing mode" and
//! "Grid step") sending `layout.options`; the card gone again when the tool ends. The placing flows themselves (the
//! ghost against the commit) are the viewmodel's `tests/it/layout_place.rs`.

use crate::support;

use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_viewmodel::ew_api::output::SnapMode;
use serde_json::json;
use support::{Tmp, dispatch, on_sample, settle};

#[test]
fn the_unplaced_navigator_and_the_layout_options_card() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    support::unplace(&mut h, "-101F1");
    dispatch(&mut h, "navigator.show", json!({ "kind": "unplaced" }));
    settle(&mut h);
    // The row (the toast of the delete names -101F1 too).
    assert!(
        h.query_all_by_label_contains("-101F1")
            .any(|n| n.accesskit_node().role() == egui::accesskit::Role::TreeItem),
        "the row -101F1"
    );
    assert!(
        h.query_by_label("Placing mode").is_none(),
        "no card before the tool runs"
    );

    let device = h
        .state()
        .shell()
        .panel_tables()
        .unwrap()
        .unplaced
        .iter()
        .find(|u| u.label == "-101F1")
        .unwrap()
        .device;
    dispatch(
        &mut h,
        "tool.place_layout",
        json!({ "device": device.to_string() }),
    );
    settle(&mut h);
    assert!(h.query_by_label("Placing mode").is_some(), "the mode's tab list");
    assert!(h.query_by_label("Grid step").is_some(), "the grid's tab list");
    h.get_by_role_and_label(egui::Role::Tab, "Push").click();
    settle(&mut h);
    assert_eq!(h.state().shell().layout_options().mode, SnapMode::Push);
    h.get_by_role_and_label(egui::Role::Tab, "1 mm").click();
    settle(&mut h);
    assert_eq!(h.state().shell().layout_options().grid_mm, 1);
    // Escape drops the ghost and the tool gives way to Select, the card with it.
    dispatch(&mut h, "ui.dismiss", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "select");
    assert!(
        h.query_by_label("Placing mode").is_none(),
        "the card goes with the tool"
    );
    // The sticky choice stays for the next placing.
    assert_eq!(h.state().shell().layout_options().mode, SnapMode::Push);
}

/// Q2-1 / Q1-10: Unplaced devices says in one line where contacts and other undrawn functions live (both when empty
/// and when it lists devices), and clicking that line switches to Project ▸ Devices.
#[test]
fn unplaced_navigator_links_to_project_devices_empty_and_filled() {
    use ew_viewmodel::layout::PaneKind;
    use ew_viewmodel::navigators::NavKind;
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    // Empty state: every device of +CAB is placed.
    dispatch(&mut h, "navigator.show", json!({ "kind": "unplaced" }));
    settle(&mut h);
    let label = "Contacts and other undrawn functions: Project ▸ Devices";
    assert!(h.state().shell().shown_rows(NavKind::Unplaced).is_empty());
    h.get_by_role_and_label(egui::Role::Link, label).click();
    settle(&mut h);
    assert_eq!(
        ew_viewmodel::rail::shown_pane(h.state().shell()),
        Some(PaneKind::Navigator(NavKind::Devices))
    );
    // Non-empty state: unplace -101F1 and confirm the line is still present and clickable.
    support::unplace(&mut h, "-101F1");
    dispatch(&mut h, "navigator.show", json!({ "kind": "unplaced" }));
    settle(&mut h);
    assert!(!h.state().shell().shown_rows(NavKind::Unplaced).is_empty());
    h.get_by_role_and_label(egui::Role::Link, label).click();
    settle(&mut h);
    assert_eq!(
        ew_viewmodel::rail::shown_pane(h.state().shell()),
        Some(PaneKind::Navigator(NavKind::Devices))
    );
}

/// Doc 12 §12.1: Lock shows `lock` at the locked placement's top-right corner, standing on the
/// footprint's top edge, `icon.sm` square and fixed on screen at another zoom; Unlock takes it away.
#[test]
fn a_locked_placement_shows_the_lock_icon() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    assert!(h.state_mut().canvas_host().lock_marks(0).is_empty());
    let panel = h.state().shell().panel_tables().unwrap();
    let row = panel
        .placements
        .iter()
        .find(|p| p.tag == "-102F1")
        .unwrap()
        .clone();
    dispatch(&mut h, "select.set", json!({ "ids": [row.id.to_string()] }));
    dispatch(&mut h, "layout.lock_selection", json!({}));
    settle(&mut h);
    let size = ew_ui::theme::current(&h.ctx).icon_sm;
    for zoom in [false, true] {
        if zoom {
            dispatch(&mut h, "view.zoom_in", json!({}));
            settle(&mut h);
            settle(&mut h);
        }
        // The footprint's top-right corner on screen, as the last frame drew the page.
        let corner = {
            let shell = h.state().shell();
            let canvas = shell.canvas().unwrap();
            let page = canvas.page();
            let panel = page.panel.clone().unwrap();
            let (lo, hi) = (row.footprint.min(), row.footprint.max());
            let sheet: Vec<(i64, i64)> = [(lo.x.0, lo.y.0), (hi.x.0, hi.y.0)]
                .iter()
                .map(|&(u, v)| {
                    page.snapper
                        .page_to_sheet(panel.to_page((i128::from(u), i128::from(v))))
                })
                .collect();
            let host = h.state_mut().canvas_host();
            let pts: Vec<egui::Pos2> = sheet
                .iter()
                .map(|p| host.drawn_screen_of(0, *p).expect("a drawn canvas"))
                .collect();
            egui::pos2(pts[0].x.max(pts[1].x), pts[0].y.min(pts[1].y))
        };
        let marks = h.state_mut().canvas_host().lock_marks(0).to_vec();
        assert_eq!(marks.len(), 1, "one locked placement, one lock");
        let m = marks[0];
        assert_eq!(
            (m.width(), m.height()),
            (size, size),
            "icon.sm at zoom in: {zoom}"
        );
        assert!(
            (m.right() - corner.x).abs() < 0.5 && (m.bottom() - corner.y).abs() < 0.5,
            "{m:?} at {corner:?}"
        );
    }
    dispatch(&mut h, "layout.unlock_selection", json!({}));
    settle(&mut h);
    assert!(h.state_mut().canvas_host().lock_marks(0).is_empty());
}

/// The tags placed on the panel page on show.
fn placed(h: &egui_kittest::Harness<'_, ew_ui::app::App>) -> Vec<String> {
    h.state()
        .shell()
        .panel_tables()
        .expect("a panel page")
        .placements
        .iter()
        .map(|p| p.tag.clone())
        .collect()
}

/// A device's row of Unplaced devices dragged onto a panel page from anywhere on the row, its indent left of the name
/// included (a run's drag from there placed nothing and said nothing), is placed where it is dropped: on the mounting
/// plate (902) and on the door (904).
#[test]
fn a_device_row_dragged_from_its_indent_is_placed_on_the_plate_and_on_the_door() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    for folio in ["902", "904"] {
        dispatch(&mut h, "page.goto", json!({ "folio": folio }));
        support::wait_for_page(&mut h);
        let tag = placed(&h).first().cloned().expect("a placed device");
        let id = h
            .state()
            .shell()
            .panel_tables()
            .unwrap()
            .placements
            .iter()
            .find(|p| p.tag == tag)
            .unwrap()
            .id
            .to_string();
        dispatch(&mut h, "select.set", json!({ "ids": [id] }));
        dispatch(&mut h, "edit.delete_selection", json!({}));
        dispatch(&mut h, "navigator.show", json!({ "kind": "unplaced" }));
        settle(&mut h);
        assert!(!placed(&h).contains(&tag), "{tag} unplaced on {folio}");
        let row = h
            .get_all_by_role(egui::Role::TreeItem)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(&tag)))
            .unwrap_or_else(|| {
                let rows: Vec<String> = h
                    .get_all_by_role(egui::Role::TreeItem)
                    .filter_map(|n| n.accesskit_node().label())
                    .collect();
                panic!("the row of {tag}: {rows:?}")
            })
            .rect();
        let indent = egui::pos2(row.left() - 12.0, row.center().y);
        let canvas = h
            .get_all_by_role(egui::Role::Canvas)
            .next()
            .expect("the canvas")
            .rect();
        crate::navigators::drag(&mut h, indent, canvas.center());
        settle(&mut h);
        assert!(
            placed(&h).contains(&tag),
            "{tag} dragged from its indent onto {folio}"
        );
    }
    h.state_mut().shell_mut().shutdown();
}

/// After a click on a command the keyboard is the sheet's again: the seven things of the
/// bottom selected, a measure typed in Properties, Undo clicked in the quick-access row, the arrow key moves them (the
/// keys went to the button, and nothing moved or was said).
#[test]
fn after_undo_clicked_the_arrows_move_the_selection() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "905");
    let things: Vec<String> = (h
        .state()
        .shell()
        .panel_tables()
        .expect("a panel page")
        .things
        .iter())
    .map(|t| ew_viewmodel::ew_api::output::thing_uuid(t.record).to_string())
    .collect();
    dispatch(&mut h, "select.set", json!({ "ids": things }));
    dispatch(&mut h, "ui.focus", json!({"area": "canvas", "group": 0}));
    settle(&mut h);
    h.key_press(egui::Key::ArrowUp);
    settle(&mut h);
    assert!(
        h.state()
            .shell()
            .status_note()
            .is_some_and(|n| n.starts_with("Moved")),
        "{:?}",
        h.state().shell().status_note()
    );
    // A measure typed in Properties, as he did: Centre Y's field, its text, Enter.
    let centre_y = (h
        .state()
        .shell()
        .property_grid()
        .sheet()
        .expect("a sheet")
        .sections
        .iter())
    .flat_map(|s| &s.rows)
    .map(|r| r.key.clone())
    .find(|k| k.ends_with("/derived.centre_y"))
    .expect("Centre Y");
    dispatch(&mut h, "props.edit", json!({ "row": centre_y }));
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("100".to_owned()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let undo: Vec<_> = h.query_all_by_label("Undo").collect();
    assert!(!undo.is_empty(), "the quick-access row's Undo");
    undo[0].click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(h.state().shell().status_note(), None, "undone");
    h.key_press(egui::Key::ArrowDown);
    settle(&mut h);
    assert!(
        h.state()
            .shell()
            .status_note()
            .is_some_and(|n| n.starts_with("Moved")),
        "the arrow moved the selection after the click: {:?}",
        h.state().shell().status_note()
    );
}
