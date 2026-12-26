// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Through the shell on temporary copies of the sample, folio 902 (the panel page of -UC1), with devices taken off
//! its rails ([`TAKEN_OFF`]): the Unplaced devices navigator (rows, badges, empty states, the fetch counter); -102F1
//! pushed onto Rail 1 by a drag and from the keyboard (the ghost's predicted poses equal to the committed ones, one
//! undo step); the refusals of a TS 32 rail, of a rail device off every rail, and a screw-mounted device on the plate;
//! target snapping, Shift and the 1 mm grid; -201K1-Q2's slot on Rail 2 against `layout.place_assembly`; Tab and
//! Shift+Tab, the live region, the nudges, R, X, Delete, Lock and Unlock.

use crate::common;
use ew_viewmodel::key;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use common::{Tmp, at, done, refused, state};
use ew_api::output::{PanelTables, Uuid};
use ew_viewmodel::actions::ActionItem;
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu, hud};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

/// The placements the set-up takes off: rail 1's but -101Q1, -101F1 and -101G1, which keep its start after -X1011's
/// place (its silencers stand on the valve terminal, not on a rail), and the assembly member -201K1-Q2 of rail 2. The sample places every device (its lamps and pushbuttons in the
/// door); these tests need unplaced devices and a rail with room at both ends.
const TAKEN_OFF: [&str; 8] = [
    "-X1011",
    "-102F1",
    "-X1021",
    "-102Q1",
    "-103F1",
    "-X1031",
    "-201X1",
    "-201K1-Q2",
];

/// A headless shell with a writable copy of the sample on folio 902, [`TAKEN_OFF`] unplaced, saved and opened again
/// (so the set-up is no undo step).
fn writable(tmp: &Tmp) -> ShellModel {
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let t = panel(&shell);
    for tag in TAKEN_OFF {
        let p = t.placements.iter().find(|p| p.tag == tag).unwrap().id;
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "layout.remove", "params": {"placement": p.to_string()}}),
        );
    }
    done(&mut shell, "file.save", json!({}));
    shell.shutdown();
    tmp.sample_in(Mode::Headless, true, "902")
}

/// [`writable`] with a screw-mounted device, a black box of a part imported for it (the sample's parts all mount on a
/// rail), drawn on 102 and so unplaced in +CAB: the shell and the device's label.
fn with_a_screwed_device(tmp: &Tmp) -> (ShellModel, String) {
    let mut shell = writable(tmp);
    common::import_parts(
        &mut shell,
        tmp,
        "BOX-50,Generic,BOX-50,,,Screw-mounted box,piece,,,50,50,40,screw,,,,,\n",
    );

    let before: Vec<Uuid> = panel(&shell).unplaced.iter().map(|u| u.device).collect();
    done(&mut shell, "page.goto", json!({"folio": "102"}));
    done(&mut shell, "cursor.set", json!({"x_mm": 200.0, "y_mm": 80.0}));
    done(&mut shell, "tool.place", json!({}));
    done(
        &mut shell,
        "place.pick",
        json!({"symbol": "ew.iec.contact-no@qet10", "part": "BOX-50", "letter": "E"}),
    );
    done(&mut shell, "canvas.activate", json!({"alt": true}));
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "file.save", json!({}));
    shell.shutdown();
    let shell = tmp.sample_in(Mode::Headless, true, "902");
    let label = panel(&shell)
        .unplaced
        .iter()
        .find(|u| !before.contains(&u.device))
        .expect("the screwed device is unplaced")
        .label
        .clone();
    (shell, label)
}

fn panel(shell: &ShellModel) -> std::sync::Arc<PanelTables> {
    shell.panel_tables().expect("902's panel tables")
}

/// The sheet point of a surface point of the page shown.
fn sheet_of(shell: &ShellModel, p: (i128, i128)) -> (i64, i64) {
    let t = panel(shell);
    shell.canvas().unwrap().page().snapper.page_to_sheet(t.to_page(p))
}

/// The ID of the carrier labelled `label`.
fn carrier(shell: &ShellModel, label: &str) -> Uuid {
    panel(shell)
        .carriers
        .iter()
        .find(|c| c.label.english() == label)
        .unwrap_or_else(|| panic!("no carrier {label}"))
        .id
}

/// The sheet point of the clip point `s` (nm along the axis) of the rail labelled `rail`.
fn on_rail(shell: &ShellModel, rail: &str, s: i64) -> (i64, i64) {
    let t = panel(shell);
    let axis = t.carrier(carrier(shell, rail)).unwrap().axis.unwrap();
    sheet_of(shell, axis.point_at(i128::from(s)))
}

/// The unplaced device labelled `label`.
fn unplaced(shell: &ShellModel, label: &str) -> Uuid {
    panel(shell)
        .unplaced
        .iter()
        .find(|u| u.label == label)
        .unwrap_or_else(|| panic!("{label} is not unplaced"))
        .device
}

/// The placement of the device tagged `tag`.
fn placement(shell: &ShellModel, tag: &str) -> Uuid {
    panel(shell)
        .placements
        .iter()
        .find(|p| p.tag == tag)
        .unwrap_or_else(|| panic!("{tag} is not placed"))
        .id
}

/// The placements on the rail labelled `rail` in carrier order: (tag, clip point in mm, quarter turns).
fn rail_poses(shell: &ShellModel, rail: &str) -> Vec<(String, f64, u8)> {
    let t = panel(shell);
    let id = carrier(shell, rail);
    let mut on: Vec<_> = t.placements.iter().filter(|p| p.carrier == Some(id)).collect();
    on.sort_by_key(|p| i128::from(p.pose.0) - p.clip);
    on.iter()
        .map(|p| (p.tag.clone(), p.pose.0 as f64 / 1e6, p.pose.2))
        .collect()
}

fn rows_of(expected: &[(&str, f64)]) -> Vec<(String, f64, u8)> {
    expected.iter().map(|(t, s)| ((*t).to_owned(), *s, 0)).collect()
}

/// The committed pose of each predicted item (a device's new placement, or the placement itself), in the order of
/// the prediction.
fn committed(shell: &ShellModel, predicted: &[(Uuid, (i64, i64, u8))]) -> Vec<(Uuid, (i64, i64, u8))> {
    let t = panel(shell);
    predicted
        .iter()
        .map(|(id, _)| {
            let row = t
                .placements
                .iter()
                .find(|p| p.id == *id || p.device == *id)
                .unwrap_or_else(|| panic!("{id} is not placed"));
            (*id, row.pose)
        })
        .collect()
}

/// The sheet point of the centre of the footprint of the placement of `tag`.
fn footprint_centre(shell: &ShellModel, tag: &str) -> (i64, i64) {
    let t = panel(shell);
    let fp = t.placements.iter().find(|p| p.tag == tag).unwrap().footprint;
    sheet_of(
        shell,
        (
            (i128::from(fp.min().x.0) + i128::from(fp.max().x.0)) / 2,
            (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
        ),
    )
}

/// The sheet point of the footprint of the placement of `tag` that its label does not cover, a tenth of the way in
/// from a corner: a drag from there moves the device even while it is selected (a drag on its label moves the label).
fn off_label(shell: &ShellModel, tag: &str) -> (i64, i64) {
    let t = panel(shell);
    let p = t.placements.iter().find(|p| p.tag == tag).unwrap();
    let fp = p.footprint;
    let (w, h) = (i128::from(fp.width().0), i128::from(fp.height().0));
    let corners = [(0, 0), (9, 0), (0, 9), (9, 9)].map(|(i, j)| {
        (
            i128::from(fp.min().x.0) + w * (2 * i + 1) / 20,
            i128::from(fp.min().y.0) + h * (2 * j + 1) / 20,
        )
    });
    let free = corners
        .into_iter()
        .find(|c| {
            let q = t.to_page(*c);
            p.label_box.is_none_or(|b| {
                !((b.min().x.0..=b.max().x.0).contains(&q.0) && (b.min().y.0..=b.max().y.0).contains(&q.1))
            })
        })
        .expect("a corner of the footprint off its label");
    sheet_of(shell, free)
}

/// A click on the footprint of the placement of `tag` (Select on a panel page).
fn select_placement(shell: &mut ShellModel, tag: &str) {
    let p = footprint_centre(shell, tag);
    common::click(shell, p, json!({}));
    assert_eq!(shell.selected_placements(), 1, "a click on {tag} selects it");
    let id = placement(shell, tag);
    assert_eq!(state(shell)["canvas"]["selection"], json!([id.to_string()]));
}

fn ghost(shell: &ShellModel) -> Value {
    state(shell)["canvas"]["ghost"].clone()
}

/// Dispatches what the canvas's keyboard binding of `action` runs on the page shown (`shortcut_action`).
fn key(shell: &mut ShellModel, action: &'static str) -> Outcome {
    let (name, params) = shell.shortcut_action(action);
    let params = if params.is_null() { json!({}) } else { params };
    shell.dispatch(name, &params)
}

fn undo_all_once(shell: &mut ShellModel) {
    done(shell, "edit.undo", json!({}));
    assert!(!shell.can_undo(), "the gesture was one undo step");
}

/// Rail 1 after the set-up: three devices from 48.2 mm, room before them and after them.
const R1_BEFORE: [(&str, f64); 3] = [("-101Q1", 105.2), ("-101F1", 150.2), ("-101G1", 198.2)];

/// -102F1 pushed in between -101F1 and -101G1: -101G1 moves by -102F1's 18 mm.
const R1_PUSHED: [(&str, f64); 4] = [
    ("-101Q1", 105.2),
    ("-102F1", 147.2),
    ("-101F1", 174.2),
    ("-101G1", 222.2),
];

// ---------------------------------------------------------------------------------------------------------------

/// The rows in `Unplaced` order with their badges and drag sources; placing -102F1 removes its
/// row in the same revision; the panel tables are fetched once per revision and folio, never for a schematic page.
#[test]
fn the_unplaced_devices_navigator_lists_the_devices_taken_off() {
    let tmp = Tmp::new("layout-pw1");
    let mut shell = writable(&tmp);
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    let shown: Vec<(String, usize, String, Vec<String>)> = shell
        .shown_rows(NavKind::Unplaced)
        .into_iter()
        .map(|r| (r.role.to_owned(), r.level, r.label, r.badges))
        .collect();
    let row = |role: &str, level, label: &str, badges: &[&str]| {
        (
            role.to_owned(),
            level,
            label.to_owned(),
            badges.iter().map(|b| (*b).to_owned()).collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        shown,
        vec![
            row("location", 1, "+CAB", &[]),
            row("device", 2, "-102F1", &[]),
            row("device", 2, "-102Q1", &[]),
            row("device", 2, "-103F1", &[]),
            row("device", 2, "-201K1-Q2", &["assembly"]),
            row("device", 2, "-201X1", &[]),
            row("device", 2, "-X1011", &["strip"]),
            row("device", 2, "-X1021", &["strip"]),
            row("device", 2, "-X1031", &["strip"]),
        ]
    );
    let f55 = unplaced(&shell, "-102F1");
    let rows = shell.shown_rows(NavKind::Unplaced);
    let at = rows.iter().position(|r| r.label == "-102F1").unwrap();
    assert_eq!(
        rows[at].drag,
        Some(ew_viewmodel::shell::DragSource::Device(f55.to_string()))
    );
    assert!(rows[at].openable, "Enter places the device");
    assert!(!rows[0].openable, "Enter toggles the location");

    // The fetch counter: none for a schematic page, one per revision and folio.
    let calls = shell.session_calls().panel_tables;
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    assert_eq!(shell.session_calls().panel_tables, calls);
    assert!(shell.panel_tables().is_none());
    done(&mut shell, "page.goto", json!({"folio": "902"}));
    let back = shell.session_calls().panel_tables;
    assert_eq!(back, calls, "the same revision and folio: no new fetch");
    done(&mut shell, "view.zoom_in", json!({}));
    assert_eq!(
        shell.session_calls().panel_tables,
        back,
        "no fetch without a new revision"
    );

    // Placing -102F1 removes its row in the same revision.
    let r1 = carrier(&shell, "Rail 1").to_string();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.place", "params": {
            "device": f55.to_string(),
            "carrier": {"carrier": r1},
            "pose": {"t": [147_200_000, 0, 0], "q": [1_000_000_000, 0, 0, 0]},
            "mode": "push",
        }}),
    );
    assert_eq!(
        shell.session_calls().panel_tables,
        back + 1,
        "one fetch for the new revision"
    );
    let labels: Vec<String> = shell
        .shown_rows(NavKind::Unplaced)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert!(!labels.contains(&"-102F1".to_owned()), "{labels:?}");
    assert_eq!(labels.len(), rows.len() - 1, "{labels:?}");
    assert_eq!(rail_poses(&shell, "Rail 1"), rows_of(&R1_PUSHED));
    shell.shutdown();
}

/// `ui.describe` names a surface view \"surface view\": folio 902's view is described as one,
/// never as an unknown item.
#[test]
fn describe_names_the_surface_view() {
    let tmp = Tmp::new("layout-ft882");
    let mut shell = writable(&tmp);
    done(&mut shell, "page.describe", json!({"folio": "902"}));
    let text = shell.take_page_text().expect("the page text");
    let items: Vec<&str> = text
        .lines()
        .filter(|l| l.trim_start().starts_with("item "))
        .map(|l| l.split(" cell ").next().unwrap_or(l))
        .collect();
    assert_eq!(items, ["  item surface view"]);
    shell.shutdown();
}

/// The empty states (doc 16a §6.17), whole: every device placed (the sample as it is) names the location; a
/// project without a layout space says so.
#[test]
fn the_empty_states_name_the_location_or_the_missing_layout() {
    let tmp = Tmp::new("layout-pw1-empty");
    let mut shell = tmp.sample_shell("902");
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    assert!(shell.shown_rows(NavKind::Unplaced).is_empty());
    assert_eq!(
        shell.unplaced_empty(),
        (
            "All devices placed".to_owned(),
            "Every device of +CAB is placed.".to_owned()
        )
    );
    shell.shutdown();

    let fresh = Tmp::new("layout-pw1-none");
    let mut shell = ShellModel::new(
        Mode::Headless,
        ew_viewmodel::shell::ShellConfig::in_dir(&fresh.0.join("config"), "0.0.0-test"),
    );
    crate::common::make_project(&mut shell, &fresh.0.join("new.ew"), &[]);
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    assert!(shell.shown_rows(NavKind::Unplaced).is_empty());
    assert_eq!(
        shell.unplaced_empty(),
        (
            "No panel layout yet".to_owned(),
            "Devices are listed here once the location has an enclosure.".to_owned()
        )
    );
    assert_eq!(
        refused(
            &mut shell,
            "tool.place_layout",
            json!({"device": "00000000-0000-0000-0000-000000000001"})
        ),
        "reason-no-panel-page"
    );
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-no-panel-page")),
        "Open a panel layout page, or create one with New page… and the type Panel layout"
    );
    shell.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------

/// -102F1 dragged from the navigator onto Rail 1 between -101F1 and -101G1 with Ctrl held: the ghost moves
/// -101G1, the predicted poses are the committed ones, and one undo restores both.
#[test]
fn a_device_pushed_onto_rail_1_by_a_drag() {
    let tmp = Tmp::new("layout-pw2");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    assert_eq!(shell.tool().name(), "layout_place");
    assert_eq!(
        hud(&shell).prompt,
        "Place -102F1 · enter a dimension or use the arrows · Enter places · Tab next device · Esc done"
    );
    // With a measure field of the card holding the keys, the prompt says what they do there.
    assert_eq!(
        hud(&shell).field_prompt.as_deref(),
        Some("Place -102F1 · Tab next dimension · Enter places · Esc back to the page")
    );
    let drop = on_rail(&shell, "Rail 1", 147_200_000);
    done(&mut shell, "canvas.pointer", at(drop, json!({"ctrl": true})));
    assert_eq!(
        ghost(&shell),
        json!({"kind": "layout", "device": "-102F1", "carrier": "Rail 1", "mode": "push", "at_nm": [140_000_000],
            "moved": 2, "refused": null})
    );
    assert!(
        shell.layout_options_shown(),
        "the options card shows while placing"
    );
    assert_eq!(
        shell.layout_card_options().mode,
        ew_api::output::SnapMode::Push,
        "the card shows the mode Ctrl holds"
    );
    assert_eq!(
        shell.layout_options().mode,
        ew_api::output::SnapMode::Free,
        "the sticky mode stays"
    );
    let predicted = shell.layout_predicted_poses();
    let f1 = placement(&shell, "-101F1");
    let g1 = placement(&shell, "-101G1");
    assert_eq!(
        predicted,
        [
            (f55, (149_000_000, 0, 0)),
            (f1, (176_000_000, 0, 0)),
            (g1, (224_000_000, 0, 0)),
        ]
    );
    done(&mut shell, "canvas.release", at(drop, json!({"ctrl": true})));
    assert_eq!(
        rail_poses(&shell, "Rail 1"),
        rows_of(&[
            ("-101Q1", 105.2),
            ("-102F1", 149.0),
            ("-101F1", 176.0),
            ("-101G1", 224.0),
        ])
    );
    assert_eq!(
        committed(&shell, &predicted),
        predicted,
        "the ghost and the commit agree (R1)"
    );
    assert_eq!(shell.tool().name(), "select", "the tool returns to Select");
    assert!(ghost(&shell).is_null());
    // The placement the drop made is the selection.
    let f55_placed = placement(&shell, "-102F1");
    assert_eq!(
        state(&shell)["canvas"]["selection"],
        json!([f55_placed.to_string()])
    );
    undo_all_once(&mut shell);
    assert_eq!(rail_poses(&shell, "Rail 1"), rows_of(&R1_BEFORE));
    assert_eq!(unplaced(&shell, "-102F1"), f55);
    shell.shutdown();
}

/// "The device cannot be placed there. Nothing was changed." tells nothing. A refused drop
/// names its reason and the way in the bar: -101F1 dragged by Select off its rail onto the plate moves along a rail
/// only (the refusals of a device's drop: `refused_drops_and_a_plate_placement`).
#[test]
fn a_refused_drop_says_why_and_the_way() {
    let tmp = Tmp::new("layout-refusal-words");
    let mut shell = writable(&tmp);
    let revision = shell.revision();
    select_placement(&mut shell, "-101F1");
    let from = off_label(&shell, "-101F1");
    let away = sheet_of(&shell, (300 * MM as i128, 640 * MM as i128));
    done(&mut shell, "canvas.press", at(from, json!({})));
    done(&mut shell, "canvas.pointer", at(away, json!({})));
    assert_eq!(
        refused(&mut shell, "canvas.release", at(away, json!({}))),
        "reason-layout-refused"
    );
    assert_eq!(
        shell.tool_notice().as_deref(),
        Some(
            "-101F1 is mounted on rail 1 and can only move along a TS 35×7.5 rail. Drag it along rail 1 or onto another rail."
        )
    );
    assert_eq!(shell.revision(), revision, "nothing committed");
    shell.shutdown();
}

/// From the keyboard: Enter on the -102F1 row floats it at the start of Rail 1, the arrows step it by snap step,
/// Enter drops it; with Push as the sticky mode the poses are the drag's, in one undo step.
#[test]
fn a_device_pushed_onto_rail_1_from_the_keyboard() {
    let tmp = Tmp::new("layout-pw2-keys");
    let mut shell = writable(&tmp);
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    done(&mut shell, "layout.options", json!({"mode": "push"}));
    let key_of_f55 = shell
        .shown_rows(NavKind::Unplaced)
        .into_iter()
        .find(|r| r.label == "-102F1")
        .unwrap()
        .key;
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "unplaced", "key": key_of_f55}),
    );
    assert_eq!(shell.tool().name(), "layout_place");
    assert_eq!(
        ghost(&shell)["carrier"],
        "Rail 1",
        "it floats on the first rail it fits"
    );
    assert_eq!(ghost(&shell)["at_nm"], json!([0]));
    let f55 = unplaced(&shell, "-102F1");
    let target = (f55, (149_000_000, 0, 0));
    let mut steps = 0;
    while shell.layout_predicted_poses().first() != Some(&target) {
        assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
        steps += 1;
        assert!(
            steps < 100,
            "the arrows never reached 138.2 mm: {}",
            ghost(&shell)
        );
    }
    // One step back and forth lands on the same snap target.
    assert_eq!(key(&mut shell, "cursor.left"), Outcome::Done);
    assert_ne!(shell.layout_predicted_poses().first(), Some(&target));
    assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    let predicted = shell.layout_predicted_poses();
    assert_eq!(predicted.len(), 3, "two neighbours move");
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(
        rail_poses(&shell, "Rail 1"),
        rows_of(&[
            ("-101Q1", 105.2),
            ("-102F1", 149.0),
            ("-101F1", 176.0),
            ("-101G1", 224.0),
        ])
    );

    assert_eq!(committed(&shell, &predicted), predicted);
    undo_all_once(&mut shell);
    assert_eq!(rail_poses(&shell, "Rail 1"), rows_of(&R1_BEFORE));
    shell.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------

/// -102F1 over a TS 32 rail shows the command's refusal in the chip and commits nothing; -102F1 away from every
/// rail gets the tool's text; a screw-mounted device lands on the plate at the snapped point.
#[test]
fn refused_drops_and_a_plate_placement() {
    let tmp = Tmp::new("layout-pw3");
    let (mut shell, e55) = with_a_screwed_device(&tmp);
    // The TS 32 rail fixture, below Rail 2.
    let surface = panel(&shell).surface.to_string();
    let rails: Vec<Uuid> = panel(&shell).carriers.iter().map(|c| c.id).collect();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.carrier.add", "params": {
            "surface": surface,
            "kind": "rail",
            "path": [[25 * MM, 60 * MM], [495 * MM, 60 * MM]],
            "params": {"rail": {"profile": "ts32"}},
        }}),
    );
    let ts32 = panel(&shell)
        .carriers
        .iter()
        .find(|c| !rails.contains(&c.id))
        .expect("the TS 32 rail")
        .label
        .english();
    let rail = ts32.to_lowercase();
    let revision = shell.revision();
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    let over = on_rail(&shell, &ts32, 100 * MM);
    done(&mut shell, "canvas.pointer", at(over, json!({})));
    let g = ghost(&shell);
    assert_eq!(g["carrier"], ts32.as_str());
    assert_eq!(
        g["refused"],
        format!("-102F1 mounts on a TS 35×7.5 rail and does not fit {rail}. Drop it on a TS 35×7.5 rail.")
    );
    assert_eq!(
        shell.tool_overlay().items.len(),
        1,
        "only the chip; the outline and cross are the conflict's"
    );
    assert_eq!(
        refused(&mut shell, "canvas.release", at(over, json!({}))),
        "reason-layout-refused"
    );
    // The refused drop says why in the bar, as its ghost did.
    assert_eq!(
        shell.tool_notice().as_deref(),
        Some(
            format!(
                "-102F1 mounts on a TS 35×7.5 rail and does not fit {rail}. Drop it on a TS 35×7.5 rail."
            )
            .as_str()
        )
    );
    assert_eq!(shell.revision(), revision, "nothing committed");

    // Away from every rail.
    let away = sheet_of(&shell, (300 * MM as i128, 640 * MM as i128));
    done(&mut shell, "canvas.pointer", at(away, json!({})));
    let g = ghost(&shell);
    assert_eq!(g["carrier"], "plate");
    assert_eq!(
        g["refused"],
        "-102F1 mounts on a TS 35×7.5 rail. Drop it on a rail."
    );
    assert_eq!(
        refused(&mut shell, "canvas.release", at(away, json!({}))),
        "reason-layout-refused"
    );
    assert_eq!(
        shell.tool_notice().as_deref(),
        Some("-102F1 mounts on a TS 35×7.5 rail. Drop it on a rail.")
    );
    assert_eq!(shell.revision(), revision);
    done(&mut shell, "ui.dismiss", json!({}));

    // The screwed device on the plate.
    let e55 = unplaced(&shell, &e55);
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": e55.to_string()}),
    );
    let spot = sheet_of(&shell, (441_300_000, 77_700_000));
    done(&mut shell, "canvas.pointer", at(spot, json!({})));
    let g = ghost(&shell);
    assert_eq!(g["carrier"], "plate");
    assert_eq!(g["refused"], Value::Null);
    let predicted = shell.layout_predicted_poses();
    assert_eq!(predicted.len(), 1);
    let (u, v, _) = predicted[0].1;
    assert_eq!((u % (5 * MM), v % (5 * MM)), (0, 0), "on the 5 mm grid: {u}, {v}");
    done(&mut shell, "canvas.release", at(spot, json!({})));
    assert_eq!(committed(&shell, &predicted), predicted);
    let row = panel(&shell)
        .placements
        .iter()
        .find(|p| p.device == e55)
        .unwrap()
        .clone();
    assert_eq!(row.carrier, None, "a surface placement");
    shell.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------

/// Near -101G1's end the left edge snaps to it (within 15 px, nearer than the grid point); Shift suspends the
/// snap (0.1 mm); the 1 mm option changes the grid step.
#[test]
fn target_snapping_shift_and_the_grid_option() {
    let tmp = Tmp::new("layout-pw4");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    // The left edge at 198.6 mm: -101G1 ends at 198.2 mm, the grid point is 200 mm.
    let near = on_rail(&shell, "Rail 1", 207_600_000);
    done(&mut shell, "canvas.pointer", at(near, json!({"ctrl": true})));
    assert_eq!(ghost(&shell)["at_nm"], json!([228_200_000]));
    done(
        &mut shell,
        "canvas.pointer",
        at(near, json!({"ctrl": true, "shift": true})),
    );
    assert_eq!(ghost(&shell)["at_nm"], json!([228_200_000]));
    // On the free end of the rail, 402.4 mm: the 5 mm grid gives 400, the 1 mm grid 402.
    let free = on_rail(&shell, "Rail 1", 411_400_000);
    done(&mut shell, "canvas.pointer", at(free, json!({})));
    assert_eq!(ghost(&shell)["at_nm"], json!([400 * MM]));
    assert_eq!(ghost(&shell)["mode"], "free");
    done(&mut shell, "layout.options", json!({"grid": 1}));
    done(&mut shell, "canvas.pointer", at(free, json!({})));
    assert_eq!(ghost(&shell)["at_nm"], json!([402 * MM]));
    assert_eq!(shell.layout_options().grid_mm, 1);
    let predicted = shell.layout_predicted_poses();
    done(&mut shell, "canvas.release", at(free, json!({})));
    assert_eq!(committed(&shell, &predicted), predicted);
    assert_eq!(predicted, vec![(f55, (411 * MM, 0, 0))]);
    assert_eq!(
        shell.dispatch("layout.options", &json!({"grid": 2})),
        Outcome::Failed {
            message: shell_failed_text("grid")
        }
    );
    shell.shutdown();
}

fn shell_failed_text(param: &str) -> String {
    ew_viewmodel::strings::format(key!("error-bad-param"), &[param])
}

// ---------------------------------------------------------------------------------------------------------------

/// -201K1-Q2 dropped at the free end of Rail 2 without a modifier defaults to push at its member-order slot,
/// back between -201K1-Q1 and -201K1-Q3 where the sample has it, in one undo step; the whole rail equals what
/// `layout.place_assembly` gives on another copy.
#[test]
fn an_assembly_member_defaults_to_push_at_its_slot() {
    let sample = Tmp::new("layout-pw5-sample");
    let mut as_drawn = rail_poses(&sample.sample_shell("902"), "Rail 2");
    // The set-up's other placements taken off rail 2 stay off.
    as_drawn.retain(|(t, _, _)| t == "-201K1-Q2" || !TAKEN_OFF.contains(&t.as_str()));
    let tmp = Tmp::new("layout-pw5");
    let mut shell = writable(&tmp);
    let u9 = unplaced(&shell, "-201K1-Q2");
    done(&mut shell, "tool.place_layout", json!({"device": u9.to_string()}));
    let drop = on_rail(&shell, "Rail 2", 450 * MM);
    done(&mut shell, "canvas.pointer", at(drop, json!({})));
    let g = ghost(&shell);
    assert_eq!(g["mode"], "push");
    let predicted = shell.layout_predicted_poses();
    done(&mut shell, "canvas.release", at(drop, json!({})));
    assert_eq!(committed(&shell, &predicted), predicted);
    let r3 = rail_poses(&shell, "Rail 2");
    assert_eq!(r3, as_drawn, "the member's slot");
    undo_all_once(&mut shell);
    assert_eq!(unplaced(&shell, "-201K1-Q2"), u9);
    shell.shutdown();

    // Ruling 4: the same rail from `layout.place_assembly`.
    let other = Tmp::new("layout-pw5-assembly");
    let mut twin = writable(&other);
    let rail3 = carrier(&twin, "Rail 2").to_string();
    done(
        &mut twin,
        "command.run",
        json!({"cmd": "layout.place_assembly", "params": {
            "device": u9.to_string(),
            "carrier": {"carrier": rail3},
            "mode": "push",
        }}),
    );
    assert_eq!(rail_poses(&twin, "Rail 2"), r3);
    twin.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------

/// Tab and Shift+Tab walk the face's things in reading order, rail 1's devices as its first row, with the live
/// region's text; the HUD of a selected placement.
#[test]
fn tab_cycles_the_rail_with_the_live_region() {
    let tmp = Tmp::new("layout-pw6-tab");
    let mut shell = writable(&tmp);
    // The face has things to step to: Tab is the canvas's.
    assert!(shell.canvas_steps(1));
    let mut seen = Vec::new();
    for _ in 0..3 {
        assert_eq!(key(&mut shell, "tool.next_proposal"), Outcome::Done);
        seen.push(shell.layout_live_text().unwrap());
    }
    assert_eq!(
        seen,
        [
            "-101Q1, rail 1 at 105.2 mm, no findings",
            "-101F1, rail 1 at 150.2 mm, no findings",
            "-101G1, rail 1 at 198.2 mm, no findings",
        ]
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("-101G1, rail 1 at 198.2 mm, no findings")
    );
    done(&mut shell, "layout.previous", json!({}));
    assert_eq!(
        shell.layout_live_text().as_deref(),
        Some("-101F1, rail 1 at 150.2 mm, no findings")
    );
    // On a rail only X turns it, so R goes unnamed.
    assert_eq!(
        hud(&shell).prompt,
        "1 selected · arrows move it along the rail · X flips · Del: take off the plate"
    );
    // Enter with a placement selected focuses Properties.
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(shell.focus(), Some(ew_viewmodel::shell::Focus::Properties));
    shell.shutdown();
}

/// A device on the plate at the edge of what a project holds is not nudged past it: the arrow is refused in words, as
/// a drag past the drawing is, and nothing moves (the engine stopped it as an internal error).
#[test]
fn a_nudge_past_what_a_project_holds_is_refused() {
    let tmp = Tmp::new("layout-nudge-edge");
    let mut shell = writable(&tmp);
    let surface = panel(&shell).surface.to_string();
    let q1 = placement(&shell, "-101Q1");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.move", "params": {
            "placement": q1.to_string(),
            "carrier": {"surface": surface},
            "pose": {"t": [ew_units::MAX_SAFE_INTEGER, 300 * MM, 0], "q": [1_000_000_000, 0, 0, 0]},
        }}),
    );
    done(&mut shell, "select.set", json!({"ids": [q1.to_string()]}));
    let revision = shell.revision();
    assert_eq!(
        key(&mut shell, "cursor.right"),
        Outcome::refused(key!("reason-point-outside-drawing"))
    );
    assert_eq!(shell.revision(), revision, "nothing moved");
}

/// The arrows nudge (free stops with "Blocked by …", push pushes); R is refused on a rail in words, X flips;
/// Lock and Unlock in the context menu; Delete removes the placement.
#[test]
fn nudge_turn_lock_and_delete_a_selected_placement() {
    let tmp = Tmp::new("layout-pw6-edit");
    let mut shell = writable(&tmp);
    let f1 = placement(&shell, "-101F1");
    select_placement(&mut shell, "-101F1");
    // Free: -101F1 touches -101G1 and -101Q1.
    assert_eq!(
        key(&mut shell, "cursor.right"),
        Outcome::refused(key!("reason-layout-blocked"))
    );
    assert_eq!(shell.tool_announcement(), Some("Blocked by -101G1"));
    assert_eq!(
        key(&mut shell, "cursor.left"),
        Outcome::refused(key!("reason-layout-blocked"))
    );
    assert_eq!(shell.tool_announcement(), Some("Blocked by -101Q1"));
    // Push: -101F1 pushes -101G1 by one grid step.
    done(&mut shell, "layout.options", json!({"mode": "push"}));
    assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    assert_eq!(
        rail_poses(&shell, "Rail 1"),
        rows_of(&[("-101Q1", 105.2), ("-101F1", 155.2), ("-101G1", 203.2)])
    );
    // Free again: -101G1 is free to its right. Its wires' ways no longer valid: one EW-LAY-011 (doc 12-3d §8.5).
    done(&mut shell, "layout.options", json!({"mode": "free"}));
    select_placement(&mut shell, "-101G1");
    assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    assert_eq!(
        shell.tool_announcement(),
        Some("-101G1, rail 1 at 208.2 mm, 1 finding")
    );
    select_placement(&mut shell, "-101F1");
    // R on a rail is refused in words with the keymap's keys; X flips.
    assert_eq!(
        key(&mut shell, "tool.rotate_cw"),
        Outcome::refused(key!("reason-layout-turn"))
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("Use R to turn a placement on the plate, and X to flip one on a rail.")
    );
    assert_eq!(key(&mut shell, "tool.mirror_x"), Outcome::Done);
    assert_eq!(panel(&shell).placement(f1).unwrap().pose.2, 2);
    // Lock, then the menu offers Unlock.
    let labels = |shell: &ShellModel| -> Vec<(String, &'static str)> {
        canvas_menu(shell, MenuSpot::Object, None)
            .into_iter()
            .map(|i: ActionItem| (i.label, i.id))
            .filter(|(_, id)| id.starts_with("layout.") || *id == "edit.delete_selection")
            .collect()
    };
    assert!(labels(&shell).contains(&("Lock".to_owned(), "layout.lock_selection")));
    done(&mut shell, "layout.lock_selection", json!({}));
    assert!(panel(&shell).placement(f1).unwrap().locked);
    assert!(labels(&shell).contains(&("Unlock".to_owned(), "layout.unlock_selection")));
    done(&mut shell, "layout.unlock_selection", json!({}));
    assert!(!panel(&shell).placement(f1).unwrap().locked);
    // Delete: the placement goes, its device is unplaced again.
    let device = panel(&shell).placement(f1).unwrap().device;
    done(&mut shell, "edit.delete_selection", json!({}));
    assert!(panel(&shell).placement(f1).is_none());
    assert_eq!(unplaced(&shell, "-101F1"), device);
    shell.shutdown();
}

/// A refused turn names the keymap's keys on every path: with `tool.rotate_cw` rebound to Q and `tool.mirror_x` to K,
/// the rotate key on a rail reads the same whole text from `layout.rotate` on the selected placement (the shell), from
/// the layout place tool's floating ghost and from Select's drag of a placement (the tools); the reason itself names
/// no keys.
#[test]
fn a_refused_turn_names_the_rebound_keys_on_every_path() {
    // The second key comes from `tool.mirror_x`, rebound here to K.
    const TEXT: &str = "Use Q to turn a placement on the plate, and K to flip one on a rail.";
    let tmp = Tmp::new("layout-turn-keys");
    let mut shell = writable(&tmp);
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-layout-turn")),
        "Rotate a device on the plate, or flip one on a rail"
    );
    done(&mut shell, "help.shortcuts", json!({}));
    done(
        &mut shell,
        "keymap.record_start",
        json!({"action": "tool.rotate_cw"}),
    );
    done(
        &mut shell,
        "keymap.record",
        json!({"action": "tool.rotate_cw", "keys": "Q"}),
    );
    done(
        &mut shell,
        "keymap.record_start",
        json!({"action": "tool.mirror_x"}),
    );
    done(
        &mut shell,
        "keymap.record",
        json!({"action": "tool.mirror_x", "keys": "K"}),
    );
    done(&mut shell, "ui.dismiss", json!({}));
    let turn_refused = Outcome::refused(key!("reason-layout-turn"));

    // The shell: the selected placement -101F1 on Rail 1.
    select_placement(&mut shell, "-101F1");
    assert_eq!(key(&mut shell, "tool.rotate_cw"), turn_refused);
    assert_eq!(shell.tool_notice().as_deref(), Some(TEXT));
    assert_eq!(shell.tool_announcement(), Some(TEXT));
    done(&mut shell, "ui.dismiss", json!({}));

    // The layout place tool: -102F1's ghost over Rail 1.
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    let over = on_rail(&shell, "Rail 1", 120 * MM);
    done(&mut shell, "canvas.pointer", at(over, json!({})));
    assert_eq!(ghost(&shell)["carrier"], "Rail 1");
    assert_eq!(key(&mut shell, "tool.rotate_cw"), turn_refused);
    assert_eq!(shell.tool_notice().as_deref(), Some(TEXT));
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "tool.select", json!({}));
    assert_eq!(shell.tool().name(), "select");

    // The Select tool: -101F1 dragged along Rail 1.
    let revision = shell.revision();
    select_placement(&mut shell, "-101F1");
    let from = off_label(&shell, "-101F1");
    done(&mut shell, "canvas.press", at(from, json!({})));
    let to = on_rail(&shell, "Rail 1", 300 * MM);
    done(&mut shell, "canvas.pointer", at(to, json!({})));
    assert_eq!(ghost(&shell)["kind"], "layout", "{}", ghost(&shell));
    assert_eq!(key(&mut shell, "tool.rotate_cw"), turn_refused);
    assert_eq!(shell.tool_notice().as_deref(), Some(TEXT));
    assert_eq!(shell.revision(), revision, "nothing committed");
    shell.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------
// The placing tools' polish rows

/// The whole text of a refused turn with the default keymap.
const TURN_TEXT: &str = "Use R to turn a placement on the plate, and X to flip one on a rail.";

/// Moves the pointer off every placement and rail, so the HUD names no pick stack.
fn rest_away(shell: &mut ShellModel) {
    let away = sheet_of(shell, (300 * MM as i128, 640 * MM as i128));
    done(shell, "canvas.pointer", at(away, json!({})));
    assert_eq!(hud(shell).stack, 0);
}

/// Presses `action` until it is refused (at most 200 times) and returns how many presses moved.
fn press_until_refused(shell: &mut ShellModel, action: &'static str) -> usize {
    for n in 0..200 {
        match key(shell, action) {
            Outcome::Done => {}
            Outcome::Refused { reason: reason_key } => {
                assert_eq!(reason_key, key!("reason-layout-blocked"), "after {n} presses");
                return n;
            }
            other => panic!("{action}: {other:?}"),
        }
    }
    panic!("{action} never stopped: {}", ghost(shell));
}

/// A refused R keeps the layout ghost, its overlay and its gesture with the refusal's words, for the
/// layout place tool's ghost and for Select's drag of a placement alike; X then flips the same gesture. Other refusals
/// still end their ghost.
#[test]
fn a_refused_turn_keeps_the_ghost_and_its_gesture() {
    let tmp = Tmp::new("layout-ft991");
    let mut shell = writable(&tmp);
    let turn_refused = Outcome::refused(key!("reason-layout-turn"));
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    let over = on_rail(&shell, "Rail 1", 400 * MM);
    done(&mut shell, "canvas.pointer", at(over, json!({})));
    let floating = ghost(&shell);
    let overlay = shell.tool_overlay().clone();
    assert!(!overlay.items.is_empty());
    assert_eq!(key(&mut shell, "tool.rotate_cw"), turn_refused);
    assert_eq!(shell.tool_notice().as_deref(), Some(TURN_TEXT));
    assert_eq!(ghost(&shell), floating, "the ghost stays");
    assert_eq!(shell.tool_overlay(), &overlay, "and so does its overlay");
    assert_eq!(shell.tool().state(), "placing");
    assert_eq!(key(&mut shell, "tool.mirror_x"), Outcome::Done);
    assert!(!shell.tool_overlay().items.is_empty());
    assert_eq!(shell.tool_notice(), None);

    // Select's drag of -101F1 along Rail 1: R is refused, the drag goes on and its release commits.
    done(&mut shell, "tool.select", json!({}));
    let revision = shell.revision();
    select_placement(&mut shell, "-101F1");
    let from = off_label(&shell, "-101F1");
    done(&mut shell, "canvas.press", at(from, json!({})));
    let to = on_rail(&shell, "Rail 1", 400 * MM);
    done(&mut shell, "canvas.pointer", at(to, json!({})));
    let dragged = ghost(&shell);
    assert_eq!(dragged["kind"], "layout");
    let overlay = shell.tool_overlay().clone();
    assert_eq!(key(&mut shell, "tool.rotate_cw"), turn_refused);
    assert_eq!(shell.tool_notice().as_deref(), Some(TURN_TEXT));
    assert_eq!(ghost(&shell), dragged);
    assert_eq!(shell.tool_overlay(), &overlay);
    done(&mut shell, "canvas.release", at(to, json!({})));
    assert_eq!(shell.revision(), revision.map(|r| r + 1), "the drag committed");

    // Another refusal ends its ghost: -102F1 released away from every rail.
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    let away = sheet_of(&shell, (300 * MM as i128, 640 * MM as i128));
    done(&mut shell, "canvas.pointer", at(away, json!({})));
    assert!(!shell.tool_overlay().items.is_empty());
    assert_eq!(
        refused(&mut shell, "canvas.release", at(away, json!({}))),
        "reason-layout-refused"
    );
    assert!(
        shell.tool_overlay().items.is_empty(),
        "the refused drop's ghost goes"
    );
    shell.shutdown();
}

/// The arrows stop a floating ghost as they stop a selected placement: at the rail's start and end
/// with "At the rail end" and at a neighbour with "Blocked by -101Q1", the ghost staying on Rail 1; a selected
/// placement stops at the rail end in the same words.
#[test]
fn the_arrows_stop_a_floating_ghost_at_the_rail_end_and_at_a_neighbour() {
    let tmp = Tmp::new("layout-ft992");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    // Armed from the keyboard, it floats at the start of Rail 1.
    assert_eq!(ghost(&shell)["carrier"], "Rail 1");
    assert_eq!(ghost(&shell)["at_nm"], json!([0]));
    assert_eq!(press_until_refused(&mut shell, "cursor.left"), 0);
    assert_eq!(shell.tool_notice().as_deref(), Some("At the rail end"));
    assert_eq!(shell.tool_announcement(), Some("At the rail end"));
    assert_eq!(ghost(&shell)["at_nm"], json!([0]), "the ghost stays");
    // Right: up to -101Q1, then blocked by it.
    assert!(press_until_refused(&mut shell, "cursor.right") > 0);
    assert_eq!(shell.tool_notice().as_deref(), Some("Blocked by -101Q1"));
    assert_eq!(ghost(&shell)["carrier"], "Rail 1");
    assert_eq!(ghost(&shell)["refused"], Value::Null, "it stops touching -101Q1");
    // From the free end of the rail: right to the end, never onto the plate.
    let free = on_rail(&shell, "Rail 1", 400 * MM);
    done(&mut shell, "canvas.pointer", at(free, json!({})));
    assert!(press_until_refused(&mut shell, "cursor.right") > 0);
    assert_eq!(shell.tool_notice().as_deref(), Some("At the rail end"));
    assert_eq!(ghost(&shell)["carrier"], "Rail 1");
    assert_eq!(ghost(&shell)["refused"], Value::Null);
    let predicted = shell.layout_predicted_poses();
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(
        committed(&shell, &predicted),
        predicted,
        "it drops where it stopped"
    );

    // The selected placement -101G1 stops at the rail end in the same words (-102F1's drop undone).
    done(&mut shell, "edit.undo", json!({}));
    select_placement(&mut shell, "-101G1");
    assert!(press_until_refused(&mut shell, "cursor.right") > 0);
    assert_eq!(shell.tool_notice().as_deref(), Some("At the rail end"));
    assert_eq!(shell.tool_announcement(), Some("At the rail end"));
    shell.shutdown();
}

/// Escape on a layout ghost drops it and returns to Select, as the schematic Place tool does; the
/// hint says so.
#[test]
fn escape_drops_the_layout_ghost_and_returns_to_select() {
    let tmp = Tmp::new("layout-ft993");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    let over = on_rail(&shell, "Rail 1", 400 * MM);
    done(&mut shell, "canvas.pointer", at(over, json!({})));
    assert_eq!(ghost(&shell)["carrier"], "Rail 1");
    let revision = shell.revision();
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(shell.tool().name(), "select");
    assert!(ghost(&shell).is_null());
    assert!(shell.tool_overlay().items.is_empty());
    assert_eq!(shell.revision(), revision, "nothing placed");
    assert_eq!(unplaced(&shell, "-102F1"), f55);
    // The text after the behaviour, so a changed hint does not hide it.
    assert_eq!(
        ew_viewmodel::strings::format(key!("hint-layout-place"), &["Esc"]),
        "Click or release to place. Esc ends."
    );
    shell.shutdown();
}

/// At grid 1 mm an arrow moves a plate ghost exactly one grid step from where it is drawn, at every
/// turn: the screwed device floating 30 mm right of -101G1's and -201K1-Q4's footprints, level with their tops, where an
/// edge of a neighbour snaps it off the grid (a step from the pointer re-snapped it 0.5 mm further, or short).
#[test]
fn an_arrow_steps_a_turned_plate_ghost_one_grid_step() {
    let tmp = Tmp::new("layout-ft994");
    let (mut shell, e55) = with_a_screwed_device(&tmp);
    done(&mut shell, "layout.options", json!({"grid": 1}));
    let e55 = unplaced(&shell, &e55);
    let t = panel(&shell);
    for tag in ["-101G1", "-201K1-Q4"] {
        let fp = t.placements.iter().find(|p| p.tag == tag).unwrap().footprint;
        let start = (
            i128::from(fp.max().x.0) + i128::from(30 * MM),
            i128::from(fp.min().y.0),
        );
        for turn in 0..4u8 {
            done(
                &mut shell,
                "tool.place_layout",
                json!({"device": e55.to_string()}),
            );
            let spot = sheet_of(&shell, start);
            done(&mut shell, "canvas.pointer", at(spot, json!({})));
            for _ in 0..turn {
                assert_eq!(key(&mut shell, "tool.rotate_cw"), Outcome::Done);
            }
            for (action, (du, dv)) in [
                ("cursor.right", (MM, 0)),
                ("cursor.up", (0, MM)),
                ("cursor.left", (-MM, 0)),
                ("cursor.down", (0, -MM)),
                ("cursor.right", (MM, 0)),
            ] {
                let (_, (u, v, k)) = shell.layout_predicted_poses()[0];
                assert_eq!(k, turn);
                assert_eq!(key(&mut shell, action), Outcome::Done);
                let (_, (u2, v2, _)) = shell.layout_predicted_poses()[0];
                assert_eq!(
                    (u2 - u, v2 - v),
                    (du, dv),
                    "{action} beside {tag} at {turn} quarter turns"
                );
            }
            // The drop commits what the ghost shows.
            let predicted = shell.layout_predicted_poses();
            done(&mut shell, "canvas.activate", json!({}));
            assert_eq!(committed(&shell, &predicted), predicted);
            done(&mut shell, "edit.undo", json!({}));
        }
    }
    shell.shutdown();
}

/// After a layout drop and after Select's drag of a placement, the HUD names no pick stack where the
/// drop left the pointer; once the pointer moves it does again.
#[test]
fn after_a_drop_the_hud_names_no_stack_until_the_pointer_moves() {
    let tmp = Tmp::new("layout-ft995");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    done(
        &mut shell,
        "tool.place_layout",
        json!({"device": f55.to_string()}),
    );
    let drop = on_rail(&shell, "Rail 1", 400 * MM);
    done(&mut shell, "canvas.pointer", at(drop, json!({})));
    done(&mut shell, "canvas.release", at(drop, json!({})));
    assert_eq!(shell.tool().name(), "select");
    let h = hud(&shell);
    assert_eq!(h.stack, 0);
    assert_eq!(
        h.prompt,
        "1 selected · arrows move it along the rail · X flips · Del: take off the plate"
    );
    let near = on_rail(&shell, "Rail 1", 401 * MM);
    done(&mut shell, "canvas.pointer", at(near, json!({})));
    let h = hud(&shell);
    assert_eq!(h.stack, 2, "-102F1 and Rail 1");
    assert_eq!(
        h.prompt,
        "2 objects overlap here · click again to select the next"
    );

    // Select's drag of -102F1 (selected: from a spot off its label) further along the rail.
    let from = off_label(&shell, "-102F1");
    done(&mut shell, "canvas.press", at(from, json!({})));
    let to = on_rail(&shell, "Rail 1", 450 * MM);
    done(&mut shell, "canvas.pointer", at(to, json!({})));
    done(&mut shell, "canvas.release", at(to, json!({})));
    let h = hud(&shell);
    assert_eq!(h.stack, 0);
    assert_eq!(
        h.prompt,
        "1 selected · arrows move it along the rail · X flips · Del: take off the plate"
    );
    let near = on_rail(&shell, "Rail 1", 451 * MM);
    done(&mut shell, "canvas.pointer", at(near, json!({})));
    assert_eq!(hud(&shell).stack, 2);
    shell.shutdown();
}

/// The HUD of a selected placement names only the keys it takes: X on a rail, R on the plate, Delete
/// always.
#[test]
fn the_selected_placements_hud_names_only_its_keys() {
    let tmp = Tmp::new("layout-ft996");
    let (mut shell, label) = with_a_screwed_device(&tmp);
    select_placement(&mut shell, "-101G1");
    rest_away(&mut shell);
    assert_eq!(
        hud(&shell).prompt,
        "1 selected · arrows move it along the rail · X flips · Del: take off the plate"
    );
    let surface = panel(&shell).surface.to_string();
    let e55 = unplaced(&shell, &label);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.place", "params": {
            "device": e55.to_string(),
            "carrier": {"surface": surface},
            "pose": {"t": [420 * MM, 100 * MM, 0], "q": [1_000_000_000, 0, 0, 0]},
        }}),
    );
    select_placement(&mut shell, &label);
    rest_away(&mut shell);
    assert_eq!(
        hud(&shell).prompt,
        "1 selected · arrows move it · R turns · Del: take off the plate"
    );
    assert_eq!(
        ew_viewmodel::strings::format(key!("hud-layout-selected"), &["2", "Del", "take off the plate"]),
        "2 selected · arrows move them together · Del: take off the plate"
    );
    shell.shutdown();
}

/// A nudge's "Blocked by -101G1" ends with the next action: Lock, Unlock and Enter each clear it.
#[test]
fn blocked_by_clears_on_lock_unlock_and_enter() {
    let tmp = Tmp::new("layout-ft997");
    let mut shell = writable(&tmp);
    select_placement(&mut shell, "-101F1");
    rest_away(&mut shell);
    let selected = "1 selected · arrows move it along the rail · X flips · Del: take off the plate";
    let blocked = |shell: &mut ShellModel| {
        assert_eq!(
            key(shell, "cursor.right"),
            Outcome::refused(key!("reason-layout-blocked"))
        );
        assert_eq!(shell.tool_notice().as_deref(), Some("Blocked by -101G1"));
        assert_eq!(hud(shell).prompt, "Blocked by -101G1");
    };
    // The behaviour first: each action clears the notice and the HUD's "Blocked by"; the HUD's text after it,
    // so a changed HUD text does not hide it.
    let mut prompts = Vec::new();
    for cmd in [
        "layout.lock_selection",
        "layout.unlock_selection",
        "canvas.activate",
    ] {
        blocked(&mut shell);
        done(&mut shell, cmd, json!({}));
        assert_eq!(shell.tool_notice(), None, "{cmd}");
        let prompt = hud(&shell).prompt;
        assert_ne!(prompt, "Blocked by -101G1", "{cmd}");

        prompts.push(prompt);
    }
    assert_eq!(prompts, [selected; 3]);
    shell.shutdown();
}

/// The objects selected move together (doc 12-3d §12.6): two devices of rail 1 move along it by the arrows, three
/// presses one undo step and one recorded line; across the rail nothing moves and the HUD says why; the turn keys turn
/// one device.
#[test]
fn the_selected_things_move_together_and_a_held_key_is_one_undo_step() {
    let tmp = Tmp::new("layout-nudge-together");
    let mut shell = writable(&tmp);
    let (f1, g1) = (placement(&shell, "-101F1"), placement(&shell, "-101G1"));
    done(
        &mut shell,
        "select.set",
        json!({"ids": [f1.to_string(), g1.to_string()]}),
    );
    rest_away(&mut shell);
    assert_eq!(
        hud(&shell).prompt,
        "2 selected · arrows move them together · Del: take off the plate"
    );
    assert_eq!(
        key(&mut shell, "cursor.down"),
        Outcome::refused(key!("reason-layout-shift"))
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("Nothing moved: -101F1 is on rail 1 and can only move along it, and 1 more.")
    );
    assert_eq!(
        key(&mut shell, "tool.mirror_x"),
        Outcome::refused(key!("reason-layout-one-at-a-time"))
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("Only one device can be turned at a time, and 2 items are selected. Select one.")
    );
    assert_eq!(rail_poses(&shell, "Rail 1"), rows_of(&R1_BEFORE));
    assert!(!shell.can_undo(), "nothing moved");

    let lines = shell.recorded_commands().len();
    for _ in 0..3 {
        assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    }
    assert_eq!(
        rail_poses(&shell, "Rail 1"),
        rows_of(&[("-101Q1", 105.2), ("-101F1", 165.2), ("-101G1", 213.2)])
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("Moved 5 mm to the right: 2 devices.")
    );
    assert_eq!(
        shell.status_note().as_deref(),
        Some("Moved 5 mm to the right: 2 devices.")
    );
    assert_eq!(
        shell.recorded_commands().len(),
        lines + 1,
        "one line for the held key"
    );
    // The amount of a shift is relative: the one line moves by the three steps, as a script replays it.
    let line = shell.recorded_commands().last().expect("the line").clone();
    assert_eq!(line.cmd, "layout.shift");
    assert_eq!(line.params["by"], json!([15 * MM, 0]), "{line:?}");
    undo_all_once(&mut shell);
    assert_eq!(shell.recorded_commands().len(), lines);
    assert_eq!(rail_poses(&shell, "Rail 1"), rows_of(&R1_BEFORE));

    // One device alone keeps its own way along the rail, and a held key is one undo step there too.
    select_placement(&mut shell, "-101G1");
    for _ in 0..3 {
        assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    }
    assert_eq!(
        rail_poses(&shell, "Rail 1"),
        rows_of(&[("-101Q1", 105.2), ("-101F1", 150.2), ("-101G1", 213.2)])
    );
    undo_all_once(&mut shell);

    // The status line's note speaks of the page it was said on: on another page it is gone.
    done(
        &mut shell,
        "select.set",
        json!({"ids": [f1.to_string(), g1.to_string()]}),
    );
    assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    assert_eq!(
        shell.status_note().as_deref(),
        Some("Moved 5 mm to the right: 2 devices.")
    );
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    assert_eq!(shell.status_note(), None);
    shell.shutdown();
}

/// The bottom's glands and fittings selected together show their Place alone, one Centre Y typed gives it to all; a
/// rail device among a plate's things gives way to the sentence with Select the ones that stand free; Tab walks the
/// bottom's glands, fittings and a hole of one's own, which has no rail.
#[test]
fn several_things_of_a_face_are_measured_together() {
    let tmp = Tmp::new("layout-things-measure");
    let mut shell = tmp.sample_in(Mode::Headless, true, "905");
    let things: Vec<String> = panel(&shell)
        .things
        .iter()
        .map(|t| ew_api::output::thing_uuid(t.record).to_string())
        .collect();
    assert!(things.len() > 1);
    done(&mut shell, "select.set", json!({ "ids": things }));
    let sheet = shell.property_grid().sheet().expect("a sheet").clone();
    assert!(
        sheet.header.title.contains("devices") && sheet.header.title.contains("cable glands"),
        "{}",
        sheet.header.title
    );
    let keys: Vec<String> = sheet
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .map(|r| r.key.clone())
        .collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    let centre_y = keys[1].clone();
    assert!(centre_y.ends_with("/derived.centre_y"), "{centre_y}");
    done(&mut shell, "props.set", json!({"row": centre_y, "value": "60"}));
    // The toast counts them by their words, as the title does, not by the record kind of the first.
    let toast = shell.toast().expect("the toast of a measure set on several");
    assert_eq!(toast.text, format!("Set centre Y on {}.", sheet.header.title));
    let t = panel(&shell);
    for thing in &t.things {
        assert_eq!(thing.centre.map(|c| c.1), Some(60 * i128::from(MM)), "{thing:?}");
    }
    // A hole of one's own, then Tab from the first thing to the last reaches every gland, fitting and the hole.
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.feature.add", "params": {
            "surface": t.surface.to_string(), "at": [300 * MM, 200 * MM], "kind": "round", "size": "8"}}),
    );
    done(&mut shell, "select.set", json!({"ids": []}));
    let walkable = panel(&shell).things.len();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..walkable {
        assert_eq!(key(&mut shell, "tool.next_proposal"), Outcome::Done);
        seen.extend(shell.selection().items.iter().map(|e| e.0));
    }
    assert_eq!(seen.len(), walkable, "Tab reaches every thing of the bottom");

    // On the plate a rail device among the things: the sentence and the way to the ones that stand free.
    let tmp = Tmp::new("layout-things-rail");
    let mut shell = writable(&tmp);
    let (f1, stud) = (placement(&shell, "-101F1"), placement(&shell, "-101W2"));
    done(
        &mut shell,
        "select.set",
        json!({"ids": [f1.to_string(), stud.to_string()]}),
    );
    let sheet = shell.property_grid().sheet().expect("a sheet").clone();
    let rows: Vec<_> = sheet.sections.iter().flat_map(|s| &s.rows).collect();
    assert_eq!(rows.len(), 1);
    let words = rows[0]
        .note
        .as_ref()
        .map(ew_viewmodel::strings::render)
        .unwrap_or_default();
    assert!(words.contains("-101F1 is mounted on Rail 1"), "{words}");
    let link = rows[0].link.clone().expect("Select the one that stands free");
    assert_eq!(
        ew_viewmodel::strings::render(&link.label),
        "Select the one that stands free"
    );
    assert_eq!(link.actions, [("select.set", json!({"ids": [stud.to_string()]}))]);
    shell.shutdown();
}

/// The held copy of the sample's part numbered `number`.
fn held_copy(number: &str) -> Uuid {
    let (session, _) = ew_api::Session::open_read_only(std::path::Path::new(common::SAMPLE), "test")
        .expect("the sample opens read-only");
    session
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("the sample holds {number}"))
}

/// The part the last `layout.place` placed.
fn placed_part(shell: &ShellModel) -> Value {
    let c = shell
        .recorded_commands()
        .iter()
        .rev()
        .find(|c| c.cmd == "layout.place")
        .expect("a placement");
    c.params["part"].clone()
}

/// A device with two parts places each from its own row: -102F1 given a door coupling handle as its second part has
/// two rows in Unplaced devices; a drag and Enter on the second row place the handle in the door, Enter on the first
/// the breaker on its rail. The second row named only its device, so Enter and a drag placed the breaker again.
#[test]
fn each_part_of_a_device_is_placed_from_its_own_row() {
    let tmp = Tmp::new("layout-second-part");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    let handle = held_copy("EW-GEN-HDL-1");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "part.assign", "params": {
            "devices": [f55.to_string()], "part": handle.to_string(), "mode": "append",
        }}),
    );
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    done(&mut shell, "layout.options", json!({"mode": "push"}));
    let row = |shell: &ShellModel, label: &str| {
        shell
            .shown_rows(NavKind::Unplaced)
            .into_iter()
            .find(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    };
    // In the door.
    done(&mut shell, "page.goto", json!({"folio": "904"}));
    let second = row(&shell, "-102F1 \u{b7} EW-GEN-HDL-1");
    let Some(ew_viewmodel::shell::DragSource::Device(dragged)) = second.drag.clone() else {
        panic!("the row drags: {:?}", second.drag)
    };
    done(&mut shell, "tool.place_layout", json!({"device": dragged}));
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(placed_part(&shell), json!(handle.to_string()), "the drag");
    done(&mut shell, "edit.undo", json!({}));
    // Enter on it places the handle too.
    let second = row(&shell, "-102F1 \u{b7} EW-GEN-HDL-1");
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "unplaced", "key": second.key}),
    );
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(placed_part(&shell), json!(handle.to_string()), "Enter");
    // Enter on the device's own row places the breaker on its rail.
    done(&mut shell, "page.goto", json!({"folio": "902"}));
    let first = row(&shell, "-102F1");
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "unplaced", "key": first.key}),
    );
    done(&mut shell, "canvas.activate", json!({}));
    assert_ne!(placed_part(&shell), json!(handle.to_string()), "the breaker");
    let labels: Vec<String> = shell
        .shown_rows(NavKind::Unplaced)
        .into_iter()
        .map(|r| r.label)
        .collect();
    assert!(
        !labels.iter().any(|l| l.starts_with("-102F1")),
        "both parts of -102F1 are placed: {labels:?}"
    );
    shell.shutdown();
}

/// Two identical blocks read apart in Unplaced devices by their numbers, and the second row places the second block
/// before the first: -102F1 placed, then given EW-GEN-MCB-4 twice; a drag of the second block's row, in the tree and in
/// the table alike, places that block (`layout.place {added}`), and the placement made is the selection, not the device's own; Enter on the first row then
/// places the first.
#[test]
fn the_second_of_two_identical_blocks_is_placed_from_its_row_and_selected() {
    let tmp = Tmp::new("layout-second-block");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    done(&mut shell, "layout.options", json!({"mode": "push"}));
    let row = |shell: &ShellModel, label: &str| {
        shell
            .shown_rows(NavKind::Unplaced)
            .into_iter()
            .find(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    };
    let own_row = row(&shell, "-102F1");
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "unplaced", "key": own_row.key}),
    );
    done(&mut shell, "canvas.activate", json!({}));
    let own = placement(&shell, "-102F1");
    let mcb4 = held_copy("EW-GEN-MCB-4");
    for _ in 0..2 {
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "part.assign", "params": {
                "devices": [f55.to_string()], "part": mcb4.to_string(), "mode": "append",
            }}),
        );
    }
    let numbers: Vec<u16> = (panel(&shell).unplaced.iter())
        .filter(|u| u.device == f55 && u.part == Some(mcb4))
        .filter_map(|u| u.added)
        .collect();
    let [n1, n2] = numbers[..] else {
        panic!("two blocks wait: {numbers:?}")
    };
    let label = |n: u16| format!("-102F1 \u{b7} EW-GEN-MCB-4 (added part {n})");
    let second = row(&shell, &label(n2));
    let Some(ew_viewmodel::shell::DragSource::Device(dragged)) = second.drag.clone() else {
        panic!("the row drags: {:?}", second.drag)
    };
    assert!(dragged.ends_with(&format!("/{n2}")), "{dragged}");
    // The table view drags the same row with the same payload: the view model's one source.
    let table = shell
        .nav(NavKind::Unplaced)
        .and_then(|n| n.table())
        .expect("the table");
    let node = (table.nodes.iter().find(|n| n.key == second.key)).expect("the row's node");
    assert_eq!(
        ew_viewmodel::navigators::unplaced_device_drag(node),
        Some(dragged.clone())
    );
    done(&mut shell, "tool.place_layout", json!({"device": dragged}));
    done(&mut shell, "canvas.activate", json!({}));
    let placed = |shell: &ShellModel| {
        let c = (shell.recorded_commands().iter().rev())
            .find(|c| c.cmd == "layout.place")
            .expect("a placement");
        (c.params["part"].clone(), c.params["added"].clone())
    };
    assert_eq!(
        placed(&shell),
        (json!(mcb4.to_string()), json!(n2)),
        "the drag places block 2"
    );
    let selected = state(&shell)["canvas"]["selection"].clone();
    assert_ne!(
        selected,
        json!([own.to_string()]),
        "the device's own placement is not the one made"
    );
    let made: Vec<Uuid> = panel(&shell)
        .placements
        .iter()
        .filter(|p| p.device == f55 && p.id != own)
        .map(|p| p.id)
        .collect();
    assert_eq!(
        selected,
        json!(made.iter().map(Uuid::to_string).collect::<Vec<_>>()),
        "the block placed is selected"
    );
    // Enter on the first block's row places it.
    let first = row(&shell, &label(n1));
    done(
        &mut shell,
        "navigator.open",
        json!({"kind": "unplaced", "key": first.key}),
    );
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(
        placed(&shell),
        (json!(mcb4.to_string()), json!(n1)),
        "Enter places block 1"
    );
    shell.shutdown();
}

/// Give it a size… on an Unplaced row of a device's second part opens that part, the one the row's "unknown size"
/// speaks of: -102F1 given a door coupling handle, the handle's row's menu opens the handle (it opened the breaker's
/// part, the device's first).
#[test]
fn give_it_a_size_on_a_second_parts_row_opens_that_part() {
    let tmp = Tmp::new("layout-second-part-size");
    let mut shell = writable(&tmp);
    let f55 = unplaced(&shell, "-102F1");
    let handle = held_copy("EW-GEN-HDL-1");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "part.assign", "params": {
            "devices": [f55.to_string()], "part": handle.to_string(), "mode": "append",
        }}),
    );
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    done(&mut shell, "page.goto", json!({"folio": "904"}));
    let key = shell
        .shown_rows(NavKind::Unplaced)
        .into_iter()
        .find(|r| r.label == "-102F1 \u{b7} EW-GEN-HDL-1")
        .expect("the handle's row")
        .key;
    let mut node = shell
        .nav(NavKind::Unplaced)
        .and_then(|n| n.node_of(&key))
        .map(|(_, n)| n.clone())
        .expect("the row's node");
    // The handle as a part of one's own without a size would carry it; the sample's has one.
    node.badges.push("unknown size".to_owned());
    let menu = ew_viewmodel::command_bar::navigator_row_menu(&shell, NavKind::Unplaced, &node);
    let open: Vec<&ActionItem> = menu.iter().filter(|i| i.id == "parts.open").collect();
    assert_eq!(open.len(), 1, "{menu:?}");
    assert_eq!(open[0].params["part"], json!(format!("id:{handle}")));
    shell.shutdown();
}

/// A Position typed in Properties that the rail cannot give is answered in the words of the arrows: -101G1 typed at
/// 150 mm, where -101F1 stands, says what blocked it and where it stands; a free place typed is taken as typed, without
/// a word. A hole's X and Y go where they are typed or are refused in words (`layout.feature.edit`).
#[test]
fn a_typed_position_that_cannot_be_says_where_it_went() {
    let tmp = Tmp::new("layout-typed-position");
    let mut shell = writable(&tmp);
    select_placement(&mut shell, "-101G1");
    done(
        &mut shell,
        "props.set",
        json!({"row": "placement/derived.position", "value": "150"}),
    );
    let at = rail_poses(&shell, "Rail 1")
        .into_iter()
        .find(|(t, ..)| t == "-101G1")
        .map(|(_, s, _)| s)
        .expect("-101G1 on rail 1");
    assert_eq!(
        common::toast(&shell),
        format!("Blocked by -101F1: -101G1 is at {at} mm.")
    );
    done(
        &mut shell,
        "props.set",
        json!({"row": "placement/derived.position", "value": "260"}),
    );
    assert_eq!(
        rail_poses(&shell, "Rail 1").last(),
        Some(&("-101G1".to_owned(), 260.0, 0))
    );
    assert!(
        !common::toast(&shell).contains("stands at 260"),
        "{}",
        common::toast(&shell)
    );
    shell.shutdown();
}

/// Delete of placements is named for what it does, by the face's word ("Take off the plate", "Take off the door"), and
/// its toast says where the device waits, with Undo; the device stays in the project.
#[test]
fn delete_takes_a_placement_off_its_face_and_says_where_it_waits() {
    let tmp = Tmp::new("layout-take-off");
    let mut shell = writable(&tmp);
    let delete_label = |shell: &ShellModel| {
        canvas_menu(shell, MenuSpot::Object, None)
            .into_iter()
            .find(|i| i.id == "edit.delete_selection")
            .map(|i| i.label)
    };
    select_placement(&mut shell, "-101G1");
    assert_eq!(delete_label(&shell).as_deref(), Some("Take off the plate"));
    done(&mut shell, "edit.delete_selection", json!({}));
    let note = shell.notifications().visible().last().cloned().expect("a toast");
    assert_eq!(note.text, "-101G1 is taken off and is now in Unplaced devices.");
    assert!(!note.label("undo").is_empty(), "with Undo");
    unplaced(&shell, "-101G1");

    done(&mut shell, "page.goto", json!({"folio": "904"}));
    let lamp = panel(&shell)
        .placements
        .iter()
        .find(|p| p.tag == "-104E2")
        .expect("-104E2 in the door")
        .id;
    done(&mut shell, "select.set", json!({"ids": [lamp.to_string()]}));
    assert_eq!(delete_label(&shell).as_deref(), Some("Take off the door"));
    shell.shutdown();
}

/// Placing an unplaced device (a double click on its row of Unplaced devices, Enter there) with no panel layout page
/// open goes to the page of the face it waits for, its cabinet's plate or door, and the ghost floats there.
#[test]
fn placing_from_another_page_opens_the_face_the_device_waits_for() {
    let tmp = Tmp::new("layout-place-elsewhere");
    let mut shell = writable(&tmp);
    let lamp = panel(&shell)
        .placements
        .iter()
        .find(|p| p.tag == "-104E2")
        .map(|p| p.id);
    let lamp = match lamp {
        Some(p) => p,
        None => {
            done(&mut shell, "page.goto", json!({"folio": "904"}));
            placement(&shell, "-104E2")
        }
    };
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "layout.remove", "params": {"placement": lamp.to_string()}}),
    );
    done(&mut shell, "navigator.show", json!({"kind": "unplaced"}));
    for (tag, folio) in [("-102F1", "902"), ("-104E2", "904")] {
        done(&mut shell, "page.goto", json!({"folio": "101"}));
        assert!(shell.panel_tables().is_none());
        let key = common::row_key(
            &shell,
            NavKind::Unplaced,
            ew_viewmodel::navigators::NavRole::Device,
            tag,
        );
        done(
            &mut shell,
            "navigator.open",
            json!({"kind": "unplaced", "key": key}),
        );
        assert_eq!(shell.current_folio(), Some(folio), "{tag}");
        assert_eq!(shell.tool().name(), "layout_place", "{tag}");
        done(&mut shell, "ui.dismiss", json!({}));
    }
    shell.shutdown();
}

/// Changing the workshop's Rail fixing says how many fixing holes followed.
#[test]
fn a_changed_rail_fixing_says_how_many_holes_followed() {
    let tmp = Tmp::new("layout-fixings-followed");
    let mut shell = writable(&tmp);
    done(&mut shell, "props.project", json!({}));
    done(
        &mut shell,
        "props.set",
        json!({"row": "project/settings.workshop.rail_fixing.pitch", "value": "200"}),
    );
    if shell.property_grid().card().is_some() {
        done(&mut shell, "preview.apply", json!({}));
    }
    let said = shell
        .notifications()
        .visible()
        .iter()
        .map(|n| n.text.clone())
        .find(|t| t.contains("The fixing holes of the rails and ducts were updated: "))
        .expect("the toast says the holes followed");
    let (_, numbers) = said.split_once("updated: ").unwrap();
    let count = |s: &str| s.split(' ').next().and_then(|n| n.parse::<usize>().ok());
    let (now, before) = numbers.split_once(" now, ").unwrap();
    assert!(count(now) > count(before), "{said}");
    shell.shutdown();
}

/// Placing by keys alone (doc 12-3d §12.7, FR-LAY-013's acceptance): on the door with three devices taken off, the HUD
/// counts what waits with Place next; I floats the first, a Centre X and a Centre Y typed move it there, Enter places
/// it at that centre and says so; I floats the next and Tab the one after; with nothing waiting I says so in words.
#[test]
fn a_device_is_placed_in_the_door_by_keys_alone() {
    let tmp = Tmp::new("layout-keys");
    let mut shell = tmp.sample_in(Mode::Headless, true, "904");
    for tag in ["-102S1", "-102S2", "-104E2"] {
        let p = placement(&shell, tag);
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "layout.remove", "params": {"placement": p.to_string()}}),
        );
    }
    done(&mut shell, "select.set", json!({"ids": []}));
    rest_away(&mut shell);
    let h = hud(&shell);
    assert_eq!(h.prompt, "3 still to place on this door");
    assert!(
        h.buttons.iter().any(|b| b.action == "layout.place_next"),
        "{:?}",
        h.buttons
    );

    assert_eq!(key(&mut shell, "tool.place"), Outcome::Done);
    let first = shell.layout_place_card().expect("the card's place").label;
    let nav = shell
        .nav(ew_viewmodel::navigators::NavKind::Unplaced)
        .expect("Unplaced devices shown");
    let row = nav
        .cursor_key()
        .and_then(|k| nav.node_of(&k).map(|(_, n)| n.label.clone()));
    assert_eq!(row.as_deref(), Some(first.as_str()), "its row is on the cursor");
    done(&mut shell, "layout.measure", json!({"field": "x", "text": "370"}));
    done(&mut shell, "layout.measure", json!({"field": "y", "text": "300"}));
    let card = shell.layout_place_card().expect("the card's place");
    assert_eq!(card.fields[0].2, "370");
    assert_eq!(card.error, None);
    assert_eq!(card.from, "mm from the bottom-left corner");
    done(&mut shell, "canvas.activate", json!({}));
    let placed = placement(&shell, &first);
    let centre = panel(&shell).thing(placed).and_then(|t| t.centre);
    assert_eq!(centre, Some((370 * i128::from(MM), 300 * i128::from(MM))));
    assert_eq!(
        shell.tool_announcement(),
        Some(format!("{first} placed on the door at X 370, Y 300 · 2 left to place").as_str())
    );
    assert_eq!(
        shell.status_note().as_deref(),
        shell.tool_announcement(),
        "the status line says it too"
    );

    // The next floats; Tab floats the one after it in its stead; a measure that does not read is said.
    assert_eq!(key(&mut shell, "tool.place"), Outcome::Done);
    let second = shell.layout_place_card().unwrap().label;
    assert_ne!(second, first);
    assert_eq!(key(&mut shell, "tool.next_proposal"), Outcome::Done);
    let third = shell.layout_place_card().unwrap().label;
    assert!(third != second && third != first, "{third}");
    done(&mut shell, "layout.measure", json!({"field": "x", "text": "far"}));
    assert_eq!(
        shell.layout_place_card().unwrap().error.as_deref(),
        Some("Type a length in millimetres, such as 370")
    );
    // The refusal under the field follows a language switch while it is on show (it was kept in English).
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let dutch = shell.layout_place_card().unwrap().error;
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(dutch.as_deref(), Some("Typ een lengte in millimeter, zoals 370"));
    done(&mut shell, "layout.measure", json!({"field": "x", "text": "440"}));
    done(&mut shell, "canvas.activate", json!({}));
    assert_eq!(key(&mut shell, "tool.place"), Outcome::Done);
    done(&mut shell, "layout.measure", json!({"field": "x", "text": "500"}));
    done(&mut shell, "canvas.activate", json!({}));
    assert!(
        shell
            .tool_announcement()
            .is_some_and(|s| s.ends_with("· nothing left to place here")),
        "{:?}",
        shell.tool_announcement()
    );
    assert!(
        panel(&shell)
            .unplaced
            .iter()
            .all(|u| !panel(&shell).waits_here(u))
    );
    assert_eq!(
        key(&mut shell, "tool.place"),
        Outcome::refused(key!("reason-nothing-waits"))
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("There is nothing to place on this door. Every device of +CAB that goes here is placed.")
    );
    shell.shutdown();
}

/// Enter places where the typed measure put the ghost (doc 12-3d §12.7 items 5 and 6): with the grid cursor shown on
/// the page (an arrow pressed before Place next) the device still goes to the typed centre, and a measure that does
/// not read places nothing: its words stand, the ghost floats on.
#[test]
fn enter_places_at_the_typed_measure_or_not_at_all() {
    let tmp = Tmp::new("layout-keys-enter");
    let mut shell = tmp.sample_in(Mode::Headless, true, "904");
    for tag in ["-102S1", "-102S2"] {
        let p = placement(&shell, tag);
        done(
            &mut shell,
            "command.run",
            json!({"cmd": "layout.remove", "params": {"placement": p.to_string()}}),
        );
    }
    done(&mut shell, "select.set", json!({"ids": []}));
    rest_away(&mut shell);
    assert_eq!(key(&mut shell, "cursor.right"), Outcome::Done);
    assert!(
        shell.canvas().and_then(|c| c.cursor()).is_some(),
        "the grid cursor is shown"
    );

    assert_eq!(key(&mut shell, "tool.place"), Outcome::Done);
    let first = shell.layout_place_card().expect("the card's place").label;
    done(&mut shell, "layout.measure", json!({"field": "x", "text": "370"}));
    done(&mut shell, "layout.measure", json!({"field": "y", "text": "300"}));
    done(&mut shell, "canvas.activate", json!({}));
    let placed = placement(&shell, &first);
    let centre = panel(&shell).thing(placed).and_then(|t| t.centre);
    assert_eq!(
        centre,
        Some((370 * i128::from(MM), 300 * i128::from(MM))),
        "placed at the typed centre, not at the grid cursor"
    );

    assert_eq!(key(&mut shell, "tool.place"), Outcome::Done);
    let second = shell.layout_place_card().expect("the card's place").label;
    done(&mut shell, "layout.measure", json!({"field": "x", "text": "far"}));
    assert_ne!(
        shell.dispatch("canvas.activate", &json!({})),
        Outcome::Done,
        "a measure that does not read places nothing"
    );
    assert!(
        panel(&shell).unplaced.iter().any(|u| u.label == second),
        "{second} still waits"
    );
    assert_eq!(
        shell.tool_announcement(),
        Some("Type a length in millimetres, such as 370")
    );
    assert_eq!(
        shell.layout_place_card().map(|c| c.label),
        Some(second),
        "the ghost floats on"
    );
    shell.shutdown();
}

/// Replace part… on a placement selected on the door's page (doc 07 §5.11): its right-click menu offers it, and it opens
/// the part dialog for the device it places, the part it realises replaced; what follows speaks of the face he looks
/// at. It was refused, and the placement's Realised part row turned a typed part number away without naming the way.
#[test]
fn replace_part_on_a_placement_acts_on_its_device() {
    let tmp = Tmp::new("layout-replace-placement");
    let mut shell = tmp.sample_in(Mode::Headless, true, "904");
    select_placement(&mut shell, "-102S1");
    let menu = canvas_menu(&shell, MenuSpot::Object, None);
    let replace = menu
        .iter()
        .find(|i| i.id == "part.replace")
        .expect("Replace part… in the placement's menu");
    assert!(replace.enabled, "{:?}", replace.reason);
    done(&mut shell, "part.replace", json!({}));
    let Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(c))) = shell.dialog() else {
        panic!("the part dialog: {:?}", shell.dialog());
    };
    assert_eq!(c.tag.as_deref(), Some("-102S1"));
    // Another device part than the one in use, which changes nothing.
    let other = (c.offers.iter())
        .position(|o| o.kind == "device" && !c.is_in_use(o))
        .expect("another device part");
    done(&mut shell, "part.search", json!({"row": other + 1}));
    let words = shell.part_replace_words(other).expect("what follows");
    assert!(
        (words.sections.iter().flat_map(|s| &s.lines)).any(|l| l.text.contains("keeps its place on")),
        "{:?}",
        words.sections
    );
}

/// The placement's Properties offer Replace part… on its Realised part row, the row that only chooses among the
/// device's parts: it opens the part dialog for the device it places.
#[test]
fn the_realised_part_row_offers_replace_part() {
    let tmp = Tmp::new("layout-replace-row");
    let mut shell = tmp.sample_in(Mode::Headless, true, "904");
    select_placement(&mut shell, "-102S1");
    let key = shell
        .property_grid()
        .sheet()
        .and_then(|s| {
            s.sections
                .iter()
                .flat_map(|x| &x.rows)
                .find(|r| r.key.ends_with("realised_part"))
                .map(|r| r.key.clone())
        })
        .expect("the Realised part row");
    let menu = shell.row_menu(&key);
    assert!(
        menu.contains(&ew_viewmodel::properties::RowMenuItem::ChoosePart { own: true }),
        "{menu:?}"
    );
    // What the entry runs: the part dialog of the device the placement places.
    done(&mut shell, "part.choose", json!({ "use": 0 }));
    let Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(c))) = shell.dialog() else {
        panic!("the part dialog: {:?}", shell.dialog());
    };
    assert_eq!(c.tag.as_deref(), Some("-102S1"));
}

/// The bottom's seven things moved down by the arrows towards the door's edge: the move
/// stays allowed, and the status line of the step that brings them into the edge margin or over the edge says so at
/// once, from the check's own findings; a step that brings nothing new there says only the move.
#[test]
fn a_move_into_the_edge_margin_says_so_at_once() {
    let tmp = Tmp::new("layout-edge-margin");
    let mut shell = tmp.sample_in(Mode::Headless, true, "905");
    let things: Vec<String> = panel(&shell)
        .things
        .iter()
        .map(|t| ew_api::output::thing_uuid(t.record).to_string())
        .collect();
    done(&mut shell, "select.set", json!({ "ids": things }));
    let mut notes = Vec::new();
    // From a centre 125 mm off the edge, a step of 5 mm each, until the face refuses.
    for _ in 0..30 {
        if key(&mut shell, "cursor.down") != Outcome::Done {
            break;
        }
        notes.push(shell.status_note().unwrap_or_default().to_owned());
    }
    assert!(
        notes.iter().all(|n| n.starts_with("Moved 5 mm down")),
        "{notes:#?}"
    );
    assert!(
        notes.iter().any(|n| !n.contains("edge margin")),
        "a step that brings nothing new there says only the move: {notes:#?}"
    );
    let said: Vec<&String> = notes
        .iter()
        .filter(|n| n.contains("Now over the edge or in the edge margin"))
        .collect();
    assert!(!said.is_empty(), "{notes:#?}");
    assert!(said[0].contains("cable gland"), "{said:?}");
}
