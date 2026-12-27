// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Through the shell on temporary copies of the sample: Draw ▸ Layout enabled on 902 and disabled on 101
//! with its reason; Draw rail giving rail 1's geometry with a diagonal second click; Draw duct giving duct 1 and
//! a second duct with Backspace, a double click and Enter; a carrier dragged by Select; the Create enclosure dialog
//! on a new location of the project, its refusal on +CAB, and a new panel page's Surface view centred (the
//! project path); Properties rows committed from the shell; Auto-fill rail's dialog and toast.

use crate::common;
use ew_viewmodel::key;

use common::{Tmp, at, done, refused, state};
use ew_api::library::{LibManifest, LibraryTiers, STARTER_PARTS_KEY, starter_parts_library};
use ew_api::output::{PanelCarrier, PanelTables, Uuid};
use ew_viewmodel::command_bar::{Tab, command_bar_of};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

const MM: i128 = 1_000_000;

fn panel(shell: &ShellModel) -> std::sync::Arc<PanelTables> {
    shell.panel_tables().expect("a panel page with a surface view")
}

/// The sheet point of a surface point (mm) of the page shown.
fn sheet_mm(shell: &ShellModel, u: f64, v: f64) -> (i64, i64) {
    let t = panel(shell);
    let p = ((u * 1e6).round() as i128, (v * 1e6).round() as i128);
    shell.canvas().unwrap().page().snapper.page_to_sheet(t.to_page(p))
}

/// A click at the surface point (mm).
fn click_mm(shell: &mut ShellModel, u: f64, v: f64) {
    let p = sheet_mm(shell, u, v);
    done(shell, "canvas.pointer", at(p, json!({})));
    common::click(shell, p, json!({}));
}

fn carrier<'a>(t: &'a PanelTables, label: &str) -> &'a PanelCarrier {
    t.carriers
        .iter()
        .find(|c| c.label.english() == label)
        .unwrap_or_else(|| panic!("no carrier {label}"))
}

/// The carriers new since `before`.
fn new_carriers(shell: &ShellModel, before: &[Uuid]) -> Vec<PanelCarrier> {
    panel(shell)
        .carriers
        .iter()
        .filter(|c| !before.contains(&c.id))
        .cloned()
        .collect()
}

fn ids(shell: &ShellModel) -> Vec<Uuid> {
    panel(shell).carriers.iter().map(|c| c.id).collect()
}

/// The part number of the carrier labelled `label`, as the draw tools offer it.
fn part_number_of(shell: &ShellModel, kind: &str, label: &str) -> String {
    let part = carrier(&panel(shell), label).part.expect("a part");
    shell
        .draw_part_offers(kind)
        .into_iter()
        .find(|o| o.part == part)
        .expect("the carrier's part is offered")
        .number
}

fn mm_path(c: &PanelCarrier) -> Vec<(i128, i128)> {
    c.path
        .iter()
        .map(|p| (i128::from(p.0) / MM, i128::from(p.1) / MM))
        .collect()
}

/// The Mounting plate… entry of the Draw tab's Enclosure split button: (enabled, reason).
fn plate_entry(shell: &ShellModel) -> (bool, Option<String>) {
    let bar = command_bar_of(shell, Tab::Draw);
    let enclosure = bar
        .groups
        .iter()
        .flat_map(|g| &g.buttons)
        .find(|b| b.id == "layout.enclosure_new")
        .expect("Enclosure in the Draw tab");
    let ew_viewmodel::command_bar::ButtonKind::Split(variants) = &enclosure.kind else {
        panic!("Enclosure is a split button: {:?}", enclosure.kind)
    };
    let plate = variants
        .iter()
        .find(|v| v.id == "layout.choose_plate")
        .expect("Mounting plate… in Enclosure's split");
    (plate.enabled, plate.reason.clone())
}

/// The Draw tab's Layout group: (bar label, enabled, reason) per button.
fn layout_group(shell: &ShellModel) -> Vec<(String, bool, Option<String>)> {
    let bar = command_bar_of(shell, Tab::Draw);
    let group = bar
        .groups
        .iter()
        .find(|g| g.label == "Layout")
        .expect("Draw's Layout group");
    group
        .buttons
        .iter()
        .map(|b| (b.bar_label.clone(), b.enabled, b.reason.clone()))
        .collect()
}

#[test]
fn the_layout_group_is_enabled_on_a_panel_page_and_says_why_not_elsewhere() {
    let tmp = Tmp::new("ps7");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let on = |b: &str| (b.to_owned(), true, None);
    // The enclosure and the plate stand where the layout tools are (not by the search only).
    assert_eq!(
        layout_group(&s),
        [on("Enclosure"), on("Auto-fill rail"), on("Rail"), on("Duct")]
    );
    assert_eq!(plate_entry(&s), (true, None));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    let off = |b: &str| {
        (
            b.to_owned(),
            false,
            Some(
                "Open a panel layout page, or create one with New page… and the type Panel layout".to_owned(),
            ),
        )
    };
    // Enclosure… makes an enclosure from any page; the page's tools wait for a layout page.
    assert_eq!(
        layout_group(&s),
        [on("Enclosure"), off("Auto-fill rail"), off("Rail"), off("Duct")]
    );
    assert_eq!(
        plate_entry(&s),
        (
            false,
            Some(
                "Open a panel layout page, or create one with New page… and the type Panel layout".to_owned()
            )
        )
    );
    assert_eq!(
        refused(&mut s, "tool.rail_draw", json!({})),
        "reason-no-panel-page"
    );
    // Project ▸ Setup holds Enclosure…, enabled in a project that can be changed.
    let bar = command_bar_of(&s, Tab::Project);
    let enclosure = bar
        .groups
        .iter()
        .flat_map(|g| &g.buttons)
        .find(|b| b.id == "layout.enclosure_new")
        .expect("Enclosure… in the Project tab");
    assert_eq!(
        (
            enclosure.bar_label.as_str(),
            enclosure.label.as_str(),
            enclosure.enabled
        ),
        ("Enclosure", "Enclosure…", true)
    );
    s.shutdown();
}

#[test]
fn draw_rail_gives_r1s_geometry_and_keeps_the_dominant_axis() {
    let tmp = Tmp::new("ps2");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let before = ids(&s);
    let r1 = carrier(&panel(&s), "Rail 1").clone();
    let number = part_number_of(&s, "rail", "Rail 1");
    done(&mut s, "tool.rail_draw", json!({}));
    done(&mut s, "layout.draw_options", json!({"part": number}));
    assert_eq!(s.tool().name(), "rail_draw");
    click_mm(&mut s, 25.8, 581.3);
    assert_eq!(s.tool().state(), "drawing");
    // The second point, off the axis by 22 mm, stays on the horizontal.
    let p = sheet_mm(&s, 494.2, 602.0);
    done(&mut s, "canvas.pointer", at(p, json!({})));
    assert_eq!(
        state(&s)["canvas"]["ghost"],
        json!({"kind": "line", "carrier": "rail", "from_nm": [25_000_000, 580_000_000],
            "to_nm": [495_000_000, 580_000_000]})
    );
    let rev = s.revision();
    common::click(&mut s, p, json!({}));
    assert_ne!(s.revision(), rev, "one commit");
    let added = new_carriers(&s, &before);
    assert_eq!(added.len(), 1);
    assert_eq!(mm_path(&added[0]), [(25, 580), (495, 580)]);
    assert_eq!(added[0].path, r1.path);
    assert_eq!(added[0].profile, r1.profile);
    assert_eq!(added[0].part, r1.part);
    // One undo step takes it away.
    done(&mut s, "edit.undo", json!({}));
    assert!(new_carriers(&s, &before).is_empty());
    s.shutdown();
}

#[test]
fn draw_duct_gives_d1_and_d2_with_backspace_a_double_click_and_enter() {
    let tmp = Tmp::new("ps3");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let before = ids(&s);
    let d1 = carrier(&panel(&s), "Duct 1").clone();
    let number = part_number_of(&s, "duct", "Duct 1");
    done(&mut s, "tool.duct_draw", json!({}));
    done(&mut s, "layout.draw_options", json!({"part": number}));
    // Duct 1 again: between the sample's two rails.
    click_mm(&mut s, 26.5, 441.5);
    click_mm(&mut s, 300.0, 700.0);
    done(&mut s, "tool.back", json!({}));
    click_mm(&mut s, 493.5, 438.0);
    // A double click: the second click adds nothing, the double click finishes.
    click_mm(&mut s, 493.5, 438.0);
    done(&mut s, "tool.finish", json!({}));
    let added = new_carriers(&s, &before);
    assert_eq!(added.len(), 1, "one duct");
    assert_eq!(mm_path(&added[0]), [(25, 440), (495, 440)]);
    assert_eq!(added[0].path, d1.path);
    assert_eq!((added[0].width, added[0].height), (Some(40 * MM), Some(60 * MM)));
    // A second duct: from under the first one's lower edge, down to the plate's bottom edge; Enter on the last vertex
    // finishes.
    let before = ids(&s);
    click_mm(&mut s, 46.5, 413.5);
    click_mm(&mut s, 44.0, 1.5);
    done(&mut s, "tool.finish", json!({}));
    let added = new_carriers(&s, &before);
    assert_eq!(added.len(), 1, "a second duct");
    assert_eq!(mm_path(&added[0]), [(45, 415), (45, 0)]);
    // One point is not a duct.
    click_mm(&mut s, 300.0, 300.0);
    assert_eq!(
        refused(&mut s, "tool.finish", json!({})),
        "reason-duct-two-points"
    );
    s.shutdown();
}

#[test]
fn select_drags_a_rail_on_the_grid_with_its_placements() {
    let tmp = Tmp::new("drag-rail");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let t = panel(&s);
    let r3 = carrier(&t, "Rail 2").clone();
    let on_r3 = t.placements.iter().filter(|p| p.carrier == Some(r3.id)).count();
    let a = r3.axis.expect("an axis");
    // A point of the rail no placement covers, nor comes within 20 mm of (a press that near picks the placement or an
    // end bracket beside it).
    let grab = (1..r3.length.expect("a length") / MM)
        .rev()
        .map(|s| a.point_at(s * MM))
        .find(|p| {
            !t.placements.iter().any(|x| {
                let (f, near) = (x.footprint, 20 * MM);
                (i128::from(f.min().x.0) - near..=i128::from(f.max().x.0) + near).contains(&p.0)
                    && (i128::from(f.min().y.0) - near..=i128::from(f.max().y.0) + near).contains(&p.1)
            })
        })
        .expect("a free point of rail 2");
    let from = s.canvas().unwrap().page().snapper.page_to_sheet(t.to_page(grab));
    let to = sheet_mm(&s, (grab.0 as f64) / 1e6 + 0.4, (grab.1 as f64) / 1e6 - 18.2);
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(to, json!({})));
    assert_eq!(s.tool().state(), "dragging");
    done(&mut s, "canvas.release", at(to, json!({})));
    let t = panel(&s);
    let moved = carrier(&t, "Rail 2");
    let shifted: Vec<(i64, i64)> = r3.path.iter().map(|p| (p.0, p.1 - 20_000_000)).collect();
    assert_eq!(moved.path, shifted, "18.2 mm down is 20 mm on the 5 mm grid");
    assert_eq!(
        t.placements
            .iter()
            .filter(|p| p.carrier == Some(moved.id))
            .count(),
        on_r3,
        "its placements go with it"
    );
    s.shutdown();
}

#[test]
fn create_enclosure_on_a_new_location_and_its_refusal_on_one_with_an_enclosure() {
    let tmp = Tmp::new("ps1");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    // +CAB has -UC1: the refusal stays under the fields.
    done(&mut s, "layout.enclosure_new", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("{:?}", s.dialog())
    };
    assert_eq!(form.action, "layout.enclosure_new");
    let location = form.fields.iter().find(|f| f.name == "location").unwrap();
    let words = location
        .options
        .iter()
        .find(|(v, _)| *v == location.value)
        .map(|(_, w)| w.as_str());
    assert_eq!(words, Some("+CAB"), "the focused page's location");
    // Said before Create is pressed, which is greyed with the same words: the page shows that enclosure.
    let notes = s.enclosure_form_notes().join(" ");
    assert!(
        notes.contains("+CAB already has the enclosure -UC1, which is shown on this page"),
        "{notes}"
    );
    let spec = ew_viewmodel::dialogs::spec(s.dialog().expect("the dialog"), &s);
    assert!(spec.primary.disabled.is_some_and(|why| notes.contains(&why)));
    let part = form.fields.iter().find(|f| f.name == "part").unwrap();
    assert!(!part.options.is_empty(), "the project's enclosure parts");
    let enclosure_part = part.value.clone();
    let rev = s.revision();
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("refused")
    };
    assert_eq!(
        message,
        "Location +CAB already has enclosure -UC1 and can have only one. Choose another location, or edit -UC1."
    );
    let Some(Dialog::Form(form)) = s.dialog() else {
        panic!("the dialog stays")
    };
    assert_eq!(
        form.error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
        Some(message.as_str())
    );
    assert_eq!(s.revision(), rev);
    done(&mut s, "ui.dismiss", json!({}));
    // A new location: one undo step creates the enclosure with its plate.
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "J-E-999"}),
    );
    let surfaces_before = surfaces(&s);
    let rev = s.revision();
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"location": "+J-E-999", "part": enclosure_part}),
    );
    assert!(s.dialog().is_none());
    let plates = surfaces(&s);
    let new: Vec<&String> = plates.iter().filter(|n| !surfaces_before.contains(n)).collect();
    assert_eq!(new.len(), 1, "one surface more, the new plate: {plates:?}");
    assert!(
        surfaces_before.iter().all(|n| plates.contains(n)),
        "the others stay: {plates:?}"
    );
    let plate = new[0].clone();
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(surfaces(&s), surfaces_before, "one undo step");
    assert_ne!(s.revision(), rev);
    done(&mut s, "edit.redo", json!({}));
    // A new panel layout page shows the new plate centred in its frame.
    done(
        &mut s,
        "page.new",
        json!({"folio": "950", "type": "panel_layout", "title": "Panel"}),
    );
    assert_eq!(s.current_folio(), Some("950"));
    assert!(s.panel_tables().is_none(), "no surface view yet");
    done(&mut s, "select.set", json!({"ids": []}));
    done(
        &mut s,
        "props.set",
        json!({"row": "page/derived.surface", "value": plate}),
    );
    let t = panel(&s);
    let sheet = s.canvas().unwrap().page().sheet;
    let corners: Vec<(i64, i64)> = t
        .usable
        .iter()
        .map(|p| {
            s.canvas()
                .unwrap()
                .page()
                .snapper
                .page_to_sheet(t.to_page((i128::from(p.0), i128::from(p.1))))
        })
        .collect();
    let (xs, ys): (Vec<i64>, Vec<i64>) = corners.iter().copied().unzip();
    let (x0, x1) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap());
    let (y0, y1) = (*ys.iter().min().unwrap(), *ys.iter().max().unwrap());
    // The new page, drawn not to scale, takes the fitting scale with its view, so the plate lies
    // inside the frame's drawing area; its centre is the sheet's, less the title block's share of the drawing area.
    assert_eq!(row_text(&s, "page/scale"), PS1_SCALE);
    let [a0, b0, a1, b1] =
        ew_viewmodel::tools::area::drawing_area(s.canvas().unwrap().page()).expect("the drawing area");
    assert!(
        a0 <= x0 && x1 <= a1 && b0 <= y0 && y1 <= b1,
        "the plate ({x0}, {y0})–({x1}, {y1}) inside the drawing area ({a0}, {b0})–({a1}, {b1})"
    );
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    assert!(
        (cx - sheet.0 / 2).abs() < sheet.0 / 10 && (cy - sheet.1 / 2).abs() < sheet.1 / 10,
        "centred: ({cx}, {cy}) on {sheet:?}"
    );
    // The datum exactly, the one the layout computes for this frame and plate at the fitting scale.
    assert_eq!(row_text(&s, "page/derived.datum"), PS1_DATUM);
    s.shutdown();
}

/// On a new project: the starter's enclosure on a new location, a new panel page and its Surface
/// row: the page takes the fitting scale in the same undo step as its view, and the plate lies inside the frame's
/// drawing area. A second Surface edit keeps the scale.
#[test]
fn a_new_projects_panel_page_takes_the_fitting_scale() {
    let tmp = Tmp::new("ft1016");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB1"}),
    );
    done(&mut s, "layout.enclosure_new", json!({}));
    assert!(
        matches!(s.submit_form(), Outcome::Done),
        "the starter's enclosure"
    );
    done(
        &mut s,
        "page.new",
        json!({"folio": "2", "type": "panel_layout", "title": "Panel"}),
    );
    assert_eq!(s.current_folio(), Some("2"));
    done(&mut s, "select.set", json!({"ids": []}));
    assert_eq!(row_text(&s, "page/scale"), "Absent", "drawn not to scale");
    let plate = surfaces(&s).into_iter().next().expect("the starter's plate");
    let rev = s.revision();
    done(
        &mut s,
        "props.set",
        json!({"row": "page/derived.surface", "value": plate}),
    );
    // The starter's plate (520 × 720 mm) on the default frame's drawing area (about 270 × 169 mm): 1:5.
    assert_eq!(row_text(&s, "page/scale"), "1:5");
    assert_eq!(row_text(&s, "page/derived.datum"), NEW_PROJECT_DATUM);
    let t = panel(&s);
    let page = s.canvas().unwrap().page();
    let corners: Vec<(i64, i64)> = t
        .usable
        .iter()
        .map(|p| {
            page.snapper
                .page_to_sheet(t.to_page((i128::from(p.0), i128::from(p.1))))
        })
        .collect();
    let (xs, ys): (Vec<i64>, Vec<i64>) = corners.iter().copied().unzip();
    let (x0, x1) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap());
    let (y0, y1) = (*ys.iter().min().unwrap(), *ys.iter().max().unwrap());
    let [a0, b0, a1, b1] = ew_viewmodel::tools::area::drawing_area(page).expect("the drawing area");
    assert!(
        a0 <= x0 && x1 <= a1 && b0 <= y0 && y1 <= b1,
        "the plate ({x0}, {y0})–({x1}, {y1}) inside the drawing area ({a0}, {b0})–({a1}, {b1})"
    );
    // One undo takes the view and the scale back, one redo brings them again. (Beside the layout centred on this
    // frame a legend finds 59 mm, under its 60 mm, so none comes with the view.)
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(row_text(&s, "page/scale"), "Absent", "drawn not to scale");
    assert!(s.panel_tables().is_none(), "no surface view");
    assert_ne!(s.revision(), rev);
    done(&mut s, "edit.redo", json!({}));
    assert!(s.panel_tables().is_some(), "the view again");
    // A scale chosen by hand is kept by the next Surface edit.
    done(&mut s, "props.set", json!({"row": "page/scale", "value": "1:20"}));
    done(
        &mut s,
        "props.set",
        json!({"row": "page/derived.surface", "value": plate}),
    );
    assert_eq!(row_text(&s, "page/scale"), "1:20");
    s.shutdown();
}

/// On an empty layout page the bar said only that the page takes no
/// symbols, and the enclosure and the plate were found by the command search. The empty page names its first step,
/// Plate waits for an enclosure with its reason, and once there is one it opens the page's choice of plates.
#[test]
fn an_empty_layout_page_names_its_first_step_and_plate_chooses_a_plate() {
    let tmp = Tmp::new("layout-first-step");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "page.new",
        json!({"folio": "2", "type": "panel_layout", "title": "Panel"}),
    );
    done(&mut s, "select.set", json!({"ids": []}));
    assert_eq!(
        ew_viewmodel::command_bar::hud(&s).prompt,
        "Start with an enclosure. Use Enclosure on the Draw tab to place one with its mounting plate on this page"
    );
    assert_eq!(
        plate_entry(&s),
        (
            false,
            Some("Create an enclosure first. Use Enclosure… to add one with its mounting plate.".to_owned())
        )
    );
    // Add hole here… and Place cable glands say what to do next, not to open the page that is open.
    for action in ["layout.feature_add", "layout.glands_place"] {
        assert_eq!(
            refused(&mut s, action, json!({})),
            "reason-no-panel-view",
            "{action}"
        );
    }
    done(
        &mut s,
        "page.new",
        json!({"folio": "3", "type": "multi_line", "title": "Power"}),
    );
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB1"}),
    );
    done(&mut s, "layout.enclosure_new", json!({}));
    assert!(matches!(s.submit_form(), Outcome::Done));
    done(&mut s, "page.goto", json!({"folio": "2"}));
    assert!(plate_entry(&s).0);
    done(&mut s, "layout.choose_plate", json!({}));
    let items = s
        .property_grid()
        .choices()
        .expect("the page's plates")
        .items
        .clone();
    assert_eq!(items.len(), 1, "{items:?}");
    s.shutdown();
}

/// The centred datum of the starter's plate on a new project's panel page at 1:5: the frame's drawing-area centre in
/// page coordinates (140.229167, 89.958333 mm: a header band of 15.875/3 mm, 17 columns of 15.875 mm, 8 rows of
/// 63.5/3 mm; not mapped through the frame's page-to-sheet map again) less the 600 × 800 mm enclosure's centre
/// in the plate's frame (offset 40 mm) at 1:5 (52 mm printed, 52.723227 mm on the page at the map's 0.986282578) in x,
/// plus it (72 mm printed, 73.001391 mm on the page) in y: 87.50594 and 162.959724 mm, which the row shows to the
/// hundredth.
const NEW_PROJECT_DATUM: &str = "87.51, 162.96 mm";

/// The fitting scale of the new plate on folio 950.
const PS1_SCALE: &str = "1:5";

/// The centred datum of the new plate on folio 950 at [`PS1_SCALE`]: the frame's drawing-area centre on the page,
/// less the enclosure rectangle's centre in the plate's frame (x), plus it (y, the page's y grows downwards), both
/// drawn at the scale. The sample's enclosure part is the starter's, so the datum is a new project's.
const PS1_DATUM: &str = NEW_PROJECT_DATUM;

/// The Surface view row's choices on the page shown (the project's plates by their words).
/// The Surface row's options: the surfaces by their IDs.
fn surfaces(s: &ShellModel) -> Vec<String> {
    let sheet = s.property_grid().sheet().expect("the page's Properties");
    let row = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.key == "page/derived.surface")
        .expect("the Surface row");
    match &row.ty {
        ew_api::output::FieldType::Enum { options } => options.clone(),
        other => panic!("{other:?}"),
    }
}

/// The key of the Unplaced devices row labelled `label`.
fn unplaced_key(s: &ShellModel, label: &str) -> String {
    s.shown_rows(NavKind::Unplaced)
        .into_iter()
        .find(|r| r.label == label)
        .unwrap_or_else(|| panic!("{label} is not unplaced"))
        .key
}

/// Rail 1 emptied, four of its devices marked in Unplaced devices, Auto-fill rail
/// in DT order gives -101F1, -101G1, -102F1 and -103F1 on it from its start, and the toast counts them.
#[test]
fn auto_fill_rail_fills_an_emptied_rail_1_with_the_marked_devices() {
    let tmp = Tmp::new("ps6");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    let t = panel(&s);
    let r1 = carrier(&t, "Rail 1").id;
    for p in t.placements.iter().filter(|p| p.carrier == Some(r1)) {
        done(
            &mut s,
            "command.run",
            json!({"cmd": "layout.remove", "params": {"placement": p.id.to_string()}}),
        );
    }
    done(&mut s, "navigator.show", json!({"kind": "unplaced"}));
    for d in ["-103F1", "-101G1", "-101F1", "-102F1"] {
        let key = unplaced_key(&s, d);
        done(&mut s, "navigator.mark", json!({"kind": "unplaced", "key": key}));
    }
    done(&mut s, "layout.auto_fill_rail", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("{:?}", s.dialog())
    };
    let fields: Vec<(&str, String, Vec<String>)> = form
        .fields
        .iter()
        .map(|f| {
            let words = f
                .options
                .iter()
                .find(|(v, _)| *v == f.value)
                .map(|(_, w)| w.clone())
                .unwrap_or_default();
            (
                f.name.as_ref(),
                words,
                f.options.iter().map(|(_, w)| w.clone()).collect(),
            )
        })
        .collect();
    assert_eq!(
        fields,
        [
            (
                "rail",
                "Rail 1".to_owned(),
                vec!["Rail 1".to_owned(), "Rail 2".to_owned()]
            ),
            (
                "order",
                "Schematic".to_owned(),
                vec!["Schematic".to_owned(), "DT".to_owned()]
            ),
        ]
    );
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(
        (
            spec.title.as_str(),
            spec.body.clone(),
            spec.primary.label.as_str()
        ),
        (
            "Auto-fill rail",
            vec!["Ticked: the 4 devices marked in Unplaced devices.".to_owned()],
            "Fill"
        )
    );
    s.set_form_field("order", "dt");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none());
    let t = panel(&s);
    let mut on: Vec<(String, i64)> = t
        .placements
        .iter()
        .filter(|p| p.carrier == Some(r1))
        .map(|p| (p.tag.clone(), p.pose.0 / 100_000))
        .collect();
    on.sort_by_key(|p| p.1);
    assert_eq!(
        on,
        [
            ("-101F1".to_owned(), 480),
            ("-101G1".to_owned(), 960),
            ("-102F1".to_owned(), 1350),
            ("-103F1".to_owned(), 1710)
        ],
        "clip points in tenths of a millimetre"
    );
    let toast = s
        .notifications()
        .visible()
        .last()
        .map(|n| n.text.clone())
        .expect("a toast");
    assert_eq!(toast, "Placed 4 devices on rail 1.");

    s.shutdown();
}

/// The sample's devices of rail 1 `tags`, taken off it: unplaced devices of the cabinet (the sample places every one).
fn unplace(s: &mut ShellModel, tags: &[&str]) {
    let t = panel(s);
    for tag in tags {
        let p = t.placements.iter().find(|p| p.tag == *tag).unwrap().id;
        done(
            s,
            "command.run",
            json!({"cmd": "layout.remove", "params": {"placement": p.to_string()}}),
        );
    }
}

/// Fifteen devices need not be given their cabinet one by one: a click on the group "(none)" must do something.
/// Location… on the group in the Devices list gives every device in it the location, in
/// one undo step, and the group's menu offers it.
#[test]
fn location_on_the_none_group_gives_its_devices_a_cabinet_in_one_step() {
    let tmp = Tmp::new("devices-location");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    unplace(&mut s, &["-102F1", "-103F1"]);
    let unplaced: Vec<String> = panel(&s).unplaced.iter().map(|u| u.device.to_string()).collect();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": unplaced,
            "path": "structure.location", "value": "none"}}),
    );
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "J-E-999"}),
    );
    done(&mut s, "navigator.show", json!({"kind": "devices"}));
    let none = common::row_key(
        &s,
        NavKind::Devices,
        ew_viewmodel::navigators::NavRole::Location,
        "(none)",
    );
    done(&mut s, "navigator.mark", json!({"kind": "devices", "key": none}));
    let table = s.nav(NavKind::Devices).and_then(|n| n.table()).unwrap().clone();
    let at = table.nodes.iter().position(|n| n.key == none).unwrap();
    let node = table.nodes[at].clone();
    // The devices of the group: its device rows.
    let in_group = table
        .nodes
        .iter()
        .filter(|n| n.parent == u32::try_from(at).ok() && n.role == ew_viewmodel::navigators::NavRole::Device)
        .count();
    assert!(in_group > 1, "{in_group}");
    let menu = ew_viewmodel::command_bar::navigator_row_menu(&s, NavKind::Devices, &node);
    assert!(
        menu.iter()
            .any(|i| i.id == "devices.set_location" && i.label == "Location…"),
        "{:?}",
        menu.iter().map(|i| &i.label).collect::<Vec<_>>()
    );
    done(&mut s, "devices.set_location", json!({"location": "+J-E-999"}));
    assert_eq!(
        common::toast(&s),
        format!("Set the location of {in_group} devices to +J-E-999.")
    );
    let last = s.recorded_commands().last().unwrap().clone();
    assert_eq!(
        (last.cmd.as_str(), last.params["targets"].as_array().map(Vec::len)),
        ("fields.set", Some(in_group)),
        "one command for the group"
    );
    done(&mut s, "edit.undo", json!({}));
    let after_undo = common::row_key(
        &s,
        NavKind::Devices,
        ew_viewmodel::navigators::NavRole::Location,
        "(none)",
    );
    assert!(!after_undo.is_empty(), "one undo step brings the group back");
    s.shutdown();
}

/// Through the grid: -102F1's Locked row, its Position row's refusals in words (a text that does not read, and one
/// the command refuses, the old value kept), and R1's Length row. What is typed for a hole and for cable glands is
/// read as every length is: a number that reads two ways, or none, places nothing.
#[test]
fn rows_commit_from_the_properties_grid() {
    let tmp = Tmp::new("ps5");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let t = panel(&s);
    let fp = t.placements.iter().find(|p| p.tag == "-102F1").unwrap().footprint;
    let f1 = t.placements.iter().find(|p| p.tag == "-102F1").unwrap().id;
    let centre = (
        (i128::from(fp.min().x.0) + i128::from(fp.max().x.0)) / 2,
        (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
    );
    let p = s
        .canvas()
        .unwrap()
        .page()
        .snapper
        .page_to_sheet(t.to_page(centre));
    common::click(&mut s, p, json!({}));
    assert_eq!(s.selected_placements(), 1);
    done(
        &mut s,
        "props.set",
        json!({"row": "placement/derived.locked", "value": "true"}),
    );
    assert!(panel(&s).placement(f1).unwrap().locked);
    // A Dutch window's Locked row shows "ja" and "nee" and takes them back.
    done(&mut s, "view.language", json!({"value": "nl"}));
    done(
        &mut s,
        "props.set",
        json!({"row": "placement/derived.locked", "value": "nee"}),
    );
    assert!(!panel(&s).placement(f1).unwrap().locked);
    done(
        &mut s,
        "props.set",
        json!({"row": "placement/derived.locked", "value": "ja"}),
    );
    assert!(panel(&s).placement(f1).unwrap().locked);
    done(&mut s, "view.language", json!({"value": "en"}));
    let Outcome::Failed { message } = s.dispatch(
        "props.set",
        &json!({"row": "placement/derived.position", "value": "far"}),
    ) else {
        panic!("refused")
    };
    assert_eq!(message, "Type a length in millimetres, such as 158.5.");
    // A text that reads but that the command refuses (off the rail's end): the refusal in words, the old value kept.
    let Outcome::Failed { message } = s.dispatch(
        "props.set",
        &json!({"row": "placement/derived.position", "value": "9999"}),
    ) else {
        panic!("refused")
    };
    assert_eq!(message, FAR_POSITION_REFUSAL);
    assert_eq!(row_text(&s, "placement/derived.position"), "237.2 mm");
    // R1's Length row lengthens the rail.
    let r1 = carrier(&panel(&s), "Rail 1").id;
    done(&mut s, "select.set", json!({"ids": [r1.to_string()]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "carrier/derived.length", "value": "600"}),
    );
    assert_eq!(row_text(&s, "carrier/derived.length"), "600 mm");
    let holes = panel(&s).features.len();
    let two_ways = "\u{201c}1,000\u{201d} can mean 1000 or 1. Type the one you mean.";
    for (action, params, said) in [
        (
            "layout.feature_add",
            json!({"kind": "fixing", "size": "M5", "x": "1,000", "y": "50"}),
            two_ways,
        ),
        ("layout.glands_place", json!({"x": "1,000", "y": "20"}), two_ways),
        (
            "layout.glands_place",
            json!({"x": "20", "y": "far"}),
            "Type a length in millimetres, such as 370",
        ),
    ] {
        let Outcome::Failed { message } = s.dispatch(action, &params) else {
            panic!("{action} {params}: refused")
        };
        assert_eq!(message, said, "{action} {params}");
    }
    assert_eq!(panel(&s).features.len(), holes);
    s.shutdown();
}

/// What `layout.move` says of -102F1 moved to 9999 mm on rail 1 (470 mm long).
const FAR_POSITION_REFUSAL: &str = "the pose is off the rail: s = 9999 mm is outside [0, 470 mm]";

/// The text of the shown Properties row `key`.
fn row_text(s: &ShellModel, key: &str) -> String {
    let sheet = s.property_grid().sheet().expect("a Properties sheet");
    let row = sheet
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.key == key)
        .unwrap_or_else(|| panic!("no row {key}"));
    match &row.value {
        ew_api::output::RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    }
}

/// A new project from the built-in template (no location, no enclosure part).
fn new_project(tmp: &Tmp) -> ShellModel {
    new_project_with(tmp, None)
}

/// A new project's shell with the library tiers `libraries` (the compiled-in starter when `None`).
fn new_project_with(tmp: &Tmp, libraries: Option<LibraryTiers>) -> ShellModel {
    let config = tmp.config().with_libraries(libraries);
    let mut s = ShellModel::new(Mode::Gui, config);
    common::make_project(&mut s, &tmp.0.join("n.ew"), &[]);
    s
}

/// Project ▸ Enclosure…: (enabled, reason) on the command bar.
fn enclosure_entry(s: &ShellModel) -> (bool, Option<String>) {
    let bar = command_bar_of(s, Tab::Project);
    let b = bar
        .groups
        .iter()
        .flat_map(|g| &g.buttons)
        .find(|b| b.id == "layout.enclosure_new")
        .expect("Enclosure… in the Project tab");
    (b.enabled, b.reason.clone())
}

/// Library tiers in which the compiled-in starter parts are replaced by an empty library of their ID, so that no
/// enclosure part is installed: a directory of the starter's ID replaces the compiled-in library.
fn tiers_without_starter_parts(root: &Path) -> LibraryTiers {
    let dir = root.join("company").join("ew-starter-parts.ewlib");
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = LibManifest::new(
        starter_parts_library(),
        STARTER_PARTS_KEY,
        "ElektraWatt starter parts",
        "CC0-1.0",
    );
    std::fs::write(dir.join("library.json"), manifest.to_text()).unwrap();
    LibraryTiers {
        system: Vec::new(),
        community: root.join("data").join("packs"),
        company: vec![root.join("company")],
        user: root.join("data").join("libraries"),
        cache: root.join("cache"),
    }
}

/// On a new project without a location, Project ▸ Enclosure… is enabled and its dialog offers a new location with a
/// code proposed; Create is disabled while the part, the new location's code or the location is empty, each with
/// its reason; Create then sends nothing. No enclosure part is installed here.
#[test]
fn enclosure_offers_a_new_location_and_create_waits_for_a_part() {
    let tmp = Tmp::new("ps1-new");
    let mut s = new_project_with(&tmp, Some(tiers_without_starter_parts(&tmp.0)));
    assert_eq!(enclosure_entry(&s), (true, None));
    done(&mut s, "layout.enclosure_new", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("{:?}", s.dialog())
    };
    let value = |name: &str| {
        form.fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.clone())
    };
    let location = form.fields.iter().find(|f| f.name == "location").unwrap();
    let words = location
        .options
        .iter()
        .find(|(v, _)| *v == location.value)
        .map(|(_, w)| w.as_str());
    assert_eq!(words, Some("New location"));
    assert_eq!(value("new_location").as_deref(), Some("CAB1"), "a code proposed");
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(
        (
            spec.title.as_str(),
            spec.body.clone(),
            spec.primary.label.as_str(),
            spec.primary.disabled.as_deref()
        ),
        (
            "Create enclosure",
            vec![
                "There is no enclosure part in the project or an installed library. Use New enclosure… in the list to create one."
                    .to_owned(),
                NOT_LAYOUT.to_owned()
            ],
            "Create and draw on a new panel layout page",
            Some("Choose an enclosure part")
        )
    );
    // The description names the reason whole.
    assert_eq!(
        create_line(&s),
        "  button \"Create and draw on a new panel layout page\" disabled: Choose an enclosure part"
    );
    let rev = s.revision();
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("refused")
    };
    assert_eq!(message, "Choose an enclosure part");
    assert_eq!(s.revision(), rev, "no command");
    // New enclosure…, the list's one entry, opens Parts on a new enclosure; Back returns to the dialog as it was.
    let make = |s: &mut ShellModel| {
        let Some(Dialog::Form(form)) = s.dialog().cloned() else {
            panic!("{:?}", s.dialog())
        };
        let part = form.fields.iter().find(|f| f.name == "part").unwrap();
        let (new, words) = part.options.last().unwrap();
        assert_eq!(words, "New enclosure\u{2026}");
        s.set_form_field("part", new);
        assert!(
            s.parts_place().is_some_and(|p| p.sheet.is_some()),
            "Parts on a new part"
        );
    };
    make(&mut s);
    done(&mut s, "parts.discard", json!({}));
    if s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    assert_eq!(
        ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s)
            .primary
            .disabled
            .as_deref(),
        Some("Choose an enclosure part")
    );
    // Save returns to it with the new part chosen and the code typed before kept.
    s.set_form_field("new_location", "CAB7");
    make(&mut s);
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-ENC"),
        ("sections.enclosure.width", "600"),
        ("sections.enclosure.height", "800"),
        ("sections.enclosure.depth", "250"),
    ] {
        done(&mut s, "parts.field", json!({"field": f, "value": v}));
    }
    done(&mut s, "parts.save", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("{:?}", s.dialog())
    };
    let field = |name: &str| form.fields.iter().find(|f| f.name == name).unwrap();
    assert_eq!(field("new_location").value, "CAB7");
    let part = field("part");
    let chosen = part.options.iter().find(|(v, _)| *v == part.value);
    assert!(chosen.is_some_and(|(_, w)| w.contains("OWN-ENC")), "{part:?}");
    let rev = s.revision();
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(spec.primary.disabled, None);
    s.set_form_field("new_location", "");
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(
        spec.primary.disabled.as_deref(),
        Some("Enter the code of the new location")
    );
    s.set_form_field("location", "");
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(spec.primary.disabled.as_deref(), Some("Choose a location"));
    assert_eq!(
        create_line(&s),
        "  button \"Create and draw on a new panel layout page\" disabled: Choose a location"
    );
    let Outcome::Failed { message } = s.submit_form() else {
        panic!("refused")
    };
    assert_eq!(message, "Choose a location");
    assert_eq!(s.revision(), rev, "no command");
    s.shutdown();
}

/// With the compiled-in starter parts, the Create enclosure dialog offers the starter's
/// enclosure: its body names no refusal, and Create is enabled.
#[test]
fn the_starter_enclosure_is_offered_by_the_create_dialog() {
    let tmp = Tmp::new("ps1-starter");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB1"}),
    );
    done(&mut s, "layout.enclosure_new", json!({}));
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(
        (
            spec.title.as_str(),
            spec.body.clone(),
            spec.primary.label.as_str(),
            spec.primary.disabled.as_deref()
        ),
        (
            "Create enclosure",
            vec![NOT_LAYOUT.to_owned()],
            "Create and draw on a new panel layout page",
            None
        )
    );
    // The part line names the starter's enclosure, whole.
    let describe = s.describe();
    let part_line: Vec<&str> = describe
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("field \"Enclosure part\""))
        .collect();
    assert_eq!(
        part_line,
        ["field \"Enclosure part\": \"EW-GEN-ENC-1 · Wall enclosure 600 × 800 × 250 mm\""]
    );
    s.shutdown();
}

/// Off a panel layout page of a new project, the Create enclosure dialog's line on what it draws, naming the page it
/// makes.
const NOT_LAYOUT: &str = "This page is not a panel layout page. The enclosure is drawn on a new panel layout page, page 2. Use Create only to create the enclosure without drawing it.";

/// The description's line of the dialog's Primary, off a panel layout page.
fn create_line(s: &ShellModel) -> String {
    s.describe()
        .lines()
        .find(|l| l.trim_start().starts_with("button \"Create and draw"))
        .expect("the Create button's line")
        .to_owned()
}

/// On 902 at a scale of 1:4 000 000 000 with its datum 10⁹ mm away, every click lies far beyond the `i64`
/// range on the surface; Draw rail's two clicks and Draw duct's finish are refused by the tool in words, before the
/// command, and nothing panics ("The draw tools refuse a point outside the drawable range before they send
/// the command"; the text reads "This point is too far away to draw. Check the page's scale and datum.").
#[test]
fn far_points_of_the_draw_tools_are_refused_in_words() {
    let tmp = Tmp::new("far");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [{"ref": "folio:902"}],
            "path": "scale", "value": {"one_to": 4_000_000_000_u32}}}),
    );
    done(&mut s, "select.set", json!({"ids": []}));
    done(
        &mut s,
        "props.set",
        json!({"row": "page/derived.datum", "value": "1000000000, 1000000000"}),
    );
    let rev = s.revision();
    let far_refused = Outcome::refused(key!("reason-point-outside-drawing"));
    let a = (100_000_000, 100_000_000);
    let b = (300_000_000, 100_000_000);
    done(&mut s, "tool.rail_draw", json!({}));
    common::click(&mut s, a, json!({}));
    done(&mut s, "canvas.pointer", at(b, json!({})));
    let out = s.dispatch("canvas.press", &at(b, json!({})));
    assert_eq!(out, far_refused);
    assert_eq!(s.tool_notice().as_deref(), Some(FAR_REFUSAL));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.duct_draw", json!({}));
    common::click(&mut s, a, json!({}));
    common::click(&mut s, b, json!({}));
    let out = s.dispatch("tool.finish", &json!({}));
    assert_eq!(out, far_refused);
    assert_eq!(s.tool_notice().as_deref(), Some(FAR_REFUSAL));
    assert_eq!(s.revision(), rev, "nothing drawn");
    s.shutdown();
}

/// The draw tools' refusal of a point beyond the drawable range, whole.
const FAR_REFUSAL: &str = "This point is too far away to draw. Check the page's scale and datum.";

/// The texts of the draw tools' overlay labels.
fn overlay_labels(s: &ShellModel) -> Vec<String> {
    s.tool_overlay()
        .items
        .iter()
        .filter_map(|i| match i {
            ew_viewmodel::tools::OverlayItem::Label { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A click at the surface point (mm) with Shift (the snap lines suspended, the grid kept).
fn free_click_mm(shell: &mut ShellModel, u: f64, v: f64) -> Outcome {
    let p = sheet_mm(shell, u, v);
    let mods = json!({"shift": true});
    done(shell, "canvas.pointer", at(p, mods.clone()));
    let out = shell.dispatch("canvas.press", &at(p, mods.clone()));
    done(shell, "canvas.release", at(p, mods));
    out
}

/// The draw tools' hints, chips and refusals, each whole: the rail's two hints and its length chip, the
/// duct's two hints and its size chip, the options without a draw tool, the 256-point cap, the one-point duct.
#[test]
fn the_draw_tools_texts_read_whole() {
    let tmp = Tmp::new("draw-texts");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    assert_eq!(
        refused(&mut s, "layout.draw_options", json!({"part": "x"})),
        "reason-no-draw-tool"
    );
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-no-draw-tool")),
        "Choose Rail or Duct first"
    );
    done(&mut s, "tool.rail_draw", json!({}));
    assert_eq!(
        s.tool_hint(),
        "Click the start of the rail, then the end. Esc cancels."
    );
    click_mm(&mut s, 40.0, 740.0);
    assert_eq!(
        s.tool_hint(),
        "Click the end of the rail. Backspace removes the start point. Esc cancels."
    );
    let p = sheet_mm(&s, 610.0, 740.0);
    done(&mut s, "canvas.pointer", at(p, json!({})));
    assert_eq!(overlay_labels(&s), ["L 570 mm \u{b7} End X 610, Y 740 mm"]);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.duct_draw", json!({}));
    // How the duct ends, from the first click on (Esc pressed after two points).
    assert_eq!(
        s.tool_hint(),
        "Click the first point of the duct, then each next point. A double click or Enter finishes. Esc cancels."
    );
    assert_eq!(free_click_mm(&mut s, 100.0, 100.0), Outcome::Done);
    assert_eq!(
        s.tool_hint(),
        "Click the next point. A double click or Enter finishes. Backspace removes the last point."
    );
    let p = sheet_mm(&s, 300.0, 100.0);
    done(&mut s, "canvas.pointer", at(p, json!({"shift": true})));
    // The sample's duct part gives its size, 40 × 60 mm: the card asks for none.
    assert_eq!(s.draw_card().and_then(|c| c.size), None);
    // The card's texts (`tool_view.rs`), whole.
    assert_eq!(
        [
            ew_viewmodel::strings::text(key!("draw-options-no-part")),
            ew_viewmodel::strings::text(key!("draw-options-width")),
            ew_viewmodel::strings::text(key!("draw-options-height")),
        ],
        ["No part", "Width (mm)", "Height (mm)"]
    );
    assert_eq!(overlay_labels(&s), [DUCT_CHIP]);
    // 256 points in a staircase; the 257th is refused.
    for i in 1..256 {
        let (u, v) = (
            100.0 + 5.0 * f64::from(i / 2 + i % 2),
            100.0 + 5.0 * f64::from(i / 2),
        );
        assert_eq!(free_click_mm(&mut s, u, v), Outcome::Done, "point {i}");
    }
    let out = free_click_mm(&mut s, 900.0, 740.0);
    assert_eq!(out, Outcome::refused(key!("reason-duct-vertices")));
    assert_eq!(
        s.tool_notice().as_deref(),
        Some("A duct can have at most 256 points")
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.duct_draw", json!({}));
    assert_eq!(free_click_mm(&mut s, 100.0, 100.0), Outcome::Done);
    assert_eq!(
        refused(&mut s, "tool.finish", json!({})),
        "reason-duct-two-points"
    );
    assert_eq!(s.tool_notice().as_deref(), Some("A duct needs two points"));
    // The refusals of a rail tool without a usable part (no fixture holds such a project).
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-no-rail-part")),
        "Add a rail part to the project first"
    );
    assert_eq!(
        ew_viewmodel::strings::text(key!("reason-rail-no-profile")),
        "The rail part has no profile. Choose a rail part with a rail section."
    );
    s.shutdown();
}

/// The size chip of Draw duct with the sample's duct part, 40 × 60 mm.
const DUCT_CHIP: &str = "L 200 mm \u{b7} 40 \u{d7} 60 mm \u{b7} End X 300, Y 100 mm";

#[test]
fn precision_draw_hud_and_typed_coordinates_place_exact_carriers() {
    let tmp = Tmp::new("draw-precision");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let before = ids(&s);

    // Armed HUD shows live datum-relative X · Y mm.
    done(&mut s, "tool.rail_draw", json!({}));
    let p = sheet_mm(&s, 120.0, 450.0);
    done(&mut s, "canvas.pointer", at(p, json!({"shift": true})));
    assert_eq!(overlay_labels(&s), ["X 120 \u{b7} Y 450 mm"]);

    // Typed Start X / Start Y / Length places an exact rail in one shot (in nm).
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_x", "text": "115.5"}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_y", "text": "455"}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "direction", "text": "horizontal"}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "length", "text": "320", "commit": true}),
    );
    let added = new_carriers(&s, &before);
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].kind, "rail");
    assert_eq!(
        added[0].path,
        [(115_500_000, 455_000_000), (435_500_000, 455_000_000)]
    );

    // Two-step duct: anchor start, commit 400 mm horizontal segment (stays drawing), then 250 mm vertical, then finish.
    let before = ids(&s);
    done(&mut s, "tool.duct_draw", json!({}));
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_x", "text": "100"}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_y", "text": "100", "commit": true}),
    );
    assert_eq!(s.tool().state(), "drawing");
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "length", "text": "400", "commit": true}),
    );
    assert_eq!(s.tool().state(), "drawing", "stays drawing for next corner");
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "end_y", "text": "350"}),
    );
    let hud = overlay_labels(&s);
    assert_eq!(
        hud,
        ["L 250 mm (Total 650 mm) \u{b7} 40 \u{d7} 60 mm \u{b7} End X 500, Y 350 mm"]
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "end_y", "text": "350", "commit": true}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "finish", "commit": true}),
    );
    let added = new_carriers(&s, &before);
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].kind, "duct");
    assert_eq!(
        added[0].path,
        [
            (100_000_000, 100_000_000),
            (500_000_000, 100_000_000),
            (500_000_000, 350_000_000),
        ]
    );
    s.shutdown();
}

/// Auto-fill rail with one marked device: the dialog's line for one device and the toast without notices;
/// a rail that is not on the page is refused in words.
#[test]
fn auto_fill_one_marked_device_says_so_and_toasts_without_notices() {
    let tmp = Tmp::new("fill-one");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    let t = panel(&s);
    let p = t.placements.iter().find(|p| p.tag == "-101F1").unwrap().id;
    done(
        &mut s,
        "command.run",
        json!({"cmd": "layout.remove", "params": {"placement": p.to_string()}}),
    );
    done(&mut s, "navigator.show", json!({"kind": "unplaced"}));
    let key = unplaced_key(&s, "-101F1");
    done(&mut s, "navigator.mark", json!({"kind": "unplaced", "key": key}));
    let Outcome::Failed { message } =
        s.dispatch("layout.auto_fill_rail", &json!({"rail": "Rail 9", "order": "dt"}))
    else {
        panic!("refused")
    };
    assert_eq!(message, "The page has no rail. Draw one first.");
    done(&mut s, "layout.auto_fill_rail", json!({}));
    let spec = ew_viewmodel::dialogs::spec(s.dialog().unwrap(), &s);
    assert_eq!(spec.body, ["Ticked: the device marked in Unplaced devices."]);
    assert_eq!(s.submit_form(), Outcome::Done);
    let toast = s
        .notifications()
        .visible()
        .last()
        .map(|n| n.text.clone())
        .expect("a toast");
    assert_eq!(toast, "Placed 1 device on rail 1.");
    s.shutdown();
}

/// The draw tools' part offers are computed when the tool is armed, and a second frame with the tool armed
/// (the options card read again) reuses them; a new revision computes them once more.
#[test]
fn the_draw_tools_part_offers_are_kept_between_frames() {
    let tmp = Tmp::new("offers");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let calls = |s: &ShellModel| s.session_calls().layout_part_offers;
    let before = calls(&s);
    done(&mut s, "tool.rail_draw", json!({}));
    assert_eq!(calls(&s), before + 1, "armed");
    let card = s.draw_card().expect("the options card");
    assert_eq!(s.draw_card(), Some(card), "a second frame");
    assert_eq!(calls(&s), before + 1, "the frames reuse the offers");
    let number = s.draw_card().unwrap().parts[0].clone();
    done(&mut s, "layout.draw_options", json!({"part": number}));
    assert_eq!(calls(&s), before + 2, "the options changed");
    s.draw_card();
    assert_eq!(calls(&s), before + 2);
    // A new revision (an edit, here a page's title) computes them once more, once.
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [{"ref": "folio:101"}],
            "path": "title", "value": "Offers"}}),
    );
    s.draw_card();
    assert_eq!(calls(&s), before + 3, "a new revision");
    s.draw_card();
    assert_eq!(calls(&s), before + 3);
    s.shutdown();
}

/// The Surface row's choices are the surfaces by their IDs (the shell's choose-by-ID arm): each item is a
/// surface's words with its ID as the value, and choosing one commits `page.surface_view.set` with that ID.
#[test]
fn the_surface_row_chooses_a_surface_by_its_id() {
    let tmp = Tmp::new("surface-choice");
    let mut s = tmp.sample_in(Mode::Gui, true, "902");
    done(&mut s, "layout.enclosure_new", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("{:?}", s.dialog())
    };
    let part = form
        .fields
        .iter()
        .find(|f| f.name == "part")
        .unwrap()
        .value
        .clone();
    done(&mut s, "ui.dismiss", json!({}));
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "J-E-999"}),
    );
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"location": "+J-E-999", "part": part}),
    );
    done(&mut s, "page.goto", json!({"folio": "902"}));
    done(&mut s, "select.set", json!({"ids": []}));
    done(&mut s, "props.edit", json!({"row": "page/derived.surface"}));
    let items = s.property_grid().choices().expect("the surfaces").items.clone();
    let words: Vec<&str> = items.iter().map(|(w, _)| w.as_str()).collect();
    assert_eq!(words, SURFACE_WORDS);
    for (_, v) in &items {
        let id = v.as_str().expect("an ID");
        assert!(Uuid::parse_str(id).is_ok(), "{id}");
    }
    let i = items
        .iter()
        .position(|(w, _)| w != "-UC1 mounting plate")
        .unwrap();
    let chosen = items[i].1.clone();
    done(&mut s, "props.choose", json!({"index": i}));
    let step = s.recorded_commands().last().unwrap();
    assert_eq!(step.cmd, "page.surface_view.set");
    assert_eq!(step.params["surface"], chosen);
    assert_eq!(row_text(&s, "page/derived.surface"), items[i].0);
    s.shutdown();
}

/// The Surface row's choices on the sample with the enclosure of +J-E-999 added.
const SURFACE_WORDS: [&str; 4] = [
    "-UC1 mounting plate",
    "-UC1 door",
    "-UC1 bottom",
    "-UC2 mounting plate",
];

/// Move layout to another location: the preview's lead counts the devices whose location the move changes, read from
/// the model, and its lines name the moved pages and every such device, one taken off the layout among them; Apply
/// commits in one step and adds no finding; one Undo puts everything back and its toast names the move and a short
/// list of its pages.
#[test]
fn move_layout_to_another_location_previews_carries_devices_and_undoes() {
    let tmp = Tmp::new("move-layout");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    done(&mut s, "structure.show", json!({}));
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "+CAB2"}),
    );
    // A device that takes its location from its page, taken off the layout: the move carries it all the same.
    let inherits = |session: &ew_api::Session, device: Uuid| {
        let q = session.query();
        let d = q
            .devices()
            .iter()
            .find(|(id, _)| id.as_uuid() == device)
            .map(|(_, d)| d.clone());
        d.is_some_and(|d| serde_json::to_value(&d.structure).unwrap()["location"].is_null())
    };
    done(&mut s, "file.save", json!({}));
    let unplaced = {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
        let mut placed = panel(&s).placements.clone();
        placed.sort_by(|a, b| a.tag.cmp(&b.tag));
        placed
            .into_iter()
            .find(|p| inherits(&session, p.device))
            .expect("a placed device that takes its location from its page")
    };
    unplace(&mut s, &[unplaced.tag.as_str()]);
    done(&mut s, "file.save", json!({}));

    let open_findings = |session: &ew_api::Session| -> Vec<(String, String, String)> {
        let report = session.check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online);
        let mut list: Vec<(String, String, String)> = report
            .findings
            .iter()
            .filter(|f| f.is_open())
            .map(|f| {
                (
                    f.rule.to_owned(),
                    format!("{:?}", f.severity),
                    f.fingerprint.to_string(),
                )
            })
            .collect();
        list.sort();
        list
    };
    // Every device's full designation and every page's location, as the saved project has them.
    let designations = |session: &ew_api::Session| -> BTreeMap<Uuid, (String, String)> {
        let ids: Vec<Uuid> = session
            .query()
            .devices()
            .iter()
            .map(|(id, _)| id.as_uuid())
            .collect();
        ids.into_iter()
            .map(|id| {
                let tag = session
                    .run_query("device_tag", &format!("id:{id}"), false)
                    .expect("a device's tag");
                let text = |k: &str| tag.output[k].as_str().unwrap_or_default().to_owned();
                (id, (text("full"), text("displayed")))
            })
            .collect()
    };
    let page_locations =
        |session: &ew_api::Session, rows: &[ew_api::output::PageRow]| -> BTreeMap<String, Option<Uuid>> {
            rows.iter()
                .map(|r| (r.folio.clone(), session.page_structure(r.id).0))
                .collect()
        };

    let (space_id, old_loc, before_findings, before, pages_before) = {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved copy");
        let (id, _, loc) = session
            .layout_spaces()
            .into_iter()
            .next()
            .expect("a layout space in the sample");
        (
            id,
            loc.expect("space has location"),
            open_findings(&session),
            designations(&session),
            page_locations(&session, s.page_rows()),
        )
    };
    let unplaced_before: Vec<Uuid> = panel(&s).unplaced.iter().map(|u| u.device).collect();
    assert_eq!(unplaced_before, [unplaced.device]);

    let rev_before = s.revision();
    done(
        &mut s,
        "structure.move_layout",
        json!({"space": space_id.to_string(), "location": "+CAB2"}),
    );
    assert_eq!(s.revision(), rev_before, "preview does not commit before Apply");
    assert_eq!(
        s.property_grid().card().expect("preview card").command(),
        "Move layout"
    );
    let card_line = ew_viewmodel::script::card_summary(&s).expect("card summary");
    assert!(
        card_line.starts_with("Preview: Move layout"),
        "expected move title in card summary: {card_line}"
    );
    let summary = s.preview_summary().expect("preview summary");
    let notices = s.preview_pane().notice_words();
    let planned_pages = s.preview_pane().pages().len();
    let entities = s.preview_pane().entities();
    assert!(
        entities.iter().any(|e| e.kind == "layout_space")
            && entities.iter().any(|e| e.kind == "page")
            && entities.iter().any(|e| e.kind == "device"),
        "preview lists layout space, moved pages, and explicit devices: {entities:?}"
    );

    done(&mut s, "preview.apply", json!({}));
    assert_ne!(s.revision(), rev_before, "Apply committed in one step");

    // Zero new check findings (full check after == before), and the Unplaced list is what it was.
    done(&mut s, "file.save", json!({}));
    let (session, _) =
        ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved after apply");
    let after_findings = open_findings(&session);
    assert_eq!(
        after_findings, before_findings,
        "full check findings after move should equal before"
    );
    let unplaced_after: Vec<Uuid> = panel(&s).unplaced.iter().map(|u| u.device).collect();
    assert_eq!(unplaced_after, unplaced_before);
    let (_, _, loc) = session
        .layout_spaces()
        .into_iter()
        .find(|(id, _, _)| *id == space_id)
        .expect("moved layout space");
    let new_loc = loc.expect("moved location");
    assert_ne!(new_loc, old_loc);

    // The lead counts the devices whose designation the move changed, the device off the layout among them, and the
    // Devices line names each of them by its tag.
    let after = designations(&session);
    let moved: Vec<&Uuid> = after
        .keys()
        .filter(|id| before.get(id) != after.get(id))
        .collect();
    assert!(
        moved.contains(&&unplaced.device),
        "the device off the layout moves: {moved:?}"
    );
    let count = format!(" {} devices ", moved.len());
    assert!(summary.contains(&count), "the lead counts{count}: {summary}");
    assert_eq!(
        summary.matches("device").count(),
        1,
        "one count of devices: {summary}"
    );
    let devices_line = notices
        .iter()
        .find(|n| n.starts_with("Devices moved: "))
        .expect("a Devices line");
    let named: Vec<&str> = devices_line["Devices moved: ".len()..].split(", ").collect();
    assert_eq!(
        named.len(),
        moved.len(),
        "the line names as many as the lead counts: {devices_line}"
    );
    for id in &moved {
        let displayed = after[*id].1.as_str();
        assert!(named.contains(&displayed), "{displayed} in {devices_line}");
        assert!(
            !displayed.contains('+'),
            "a moved tag prints without its location: {displayed}"
        );
    }

    // The pages the move gives the new location are listed.
    let pages_after = page_locations(&session, s.page_rows());
    let moved_pages: Vec<&String> = pages_after
        .iter()
        .filter(|(folio, loc)| **loc == Some(new_loc) && pages_before.get(*folio) == Some(&Some(old_loc)))
        .map(|(folio, _)| folio)
        .collect();
    assert!(!moved_pages.is_empty(), "the move takes pages along");
    let joined_notices = notices.join("\n");
    for folio in &moved_pages {
        assert!(
            joined_notices.contains(folio.as_str()),
            "page {folio} in {joined_notices}"
        );
    }

    // One undo step restores the layout space, pages, and devices to the old location, and its toast names the move
    // and at most a few of its pages, counting the rest: as many pages as the preview planned.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.revision(), rev_before.map(|r| r + 2));
    let undo_toast = s.toast().expect("undo toast").text.clone();
    assert!(
        undo_toast.starts_with("Undone: Move layout"),
        "expected Undone: Move layout toast, got: {undo_toast}"
    );
    let folios = undo_toast.split(" on ").nth(1).expect("the pages of the step");
    let (listed, more) = folios.split_once(" and ").unwrap_or((folios, ""));
    let listed = listed.split(", ").count();
    assert!(listed <= 5, "a short list: {undo_toast}");
    let more: usize = match more.strip_suffix(" more.").or(more.strip_suffix(" more")) {
        Some(n) => n.parse().expect("the rest counted"),
        None => {
            assert!(more.is_empty(), "the rest counted: {undo_toast}");
            0
        }
    };
    assert_eq!(
        listed + more,
        planned_pages,
        "the pages the preview planned: {undo_toast}"
    );
    done(&mut s, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("saved after undo");
    let undo_findings = open_findings(&session);
    assert_eq!(undo_findings, before_findings);
    let (_, _, loc) = session
        .layout_spaces()
        .into_iter()
        .find(|(id, _, _)| *id == space_id)
        .expect("restored layout space");
    assert_eq!(loc, Some(old_loc));
    assert_eq!(
        page_locations(&session, s.page_rows()),
        pages_before,
        "every page stands where it stood"
    );
    assert_eq!(
        designations(&session),
        before,
        "every device is designated as it was"
    );
    s.shutdown();
}

/// Typed coordinates and lengths in Draw rail and Draw duct stand across pointer movement until Escape, click, or
/// Place.
#[test]
fn typed_draw_measures_survive_pointer_movement() {
    let tmp = Tmp::new("draw-measure-move");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");

    // 1. Rail: type Start X, move pointer across the page, then type Start Y + Length, move pointer again, then Place.
    let before = ids(&s);
    let number = part_number_of(&s, "rail", "Rail 1");
    done(&mut s, "tool.rail_draw", json!({}));
    done(&mut s, "layout.draw_options", json!({"part": number}));
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_x", "text": "60"}),
    );
    let p_move = sheet_mm(&s, 300.0, 250.0);
    done(&mut s, "canvas.pointer", at(p_move, json!({})));
    let card = s.draw_card().expect("rail draw card");
    assert_eq!(card.start_x, "60");

    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_y", "text": "200"}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "length", "text": "150"}),
    );
    let p_move2 = sheet_mm(&s, 450.0, 450.0);
    done(&mut s, "canvas.pointer", at(p_move2, json!({})));
    let card = s.draw_card().expect("rail draw card after second move");
    assert_eq!(
        (card.start_x.as_str(), card.start_y.as_str(), card.length.as_str()),
        ("60", "200", "150")
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "place", "commit": true}),
    );
    let added = new_carriers(&s, &before);
    assert_eq!(added.len(), 1);
    assert_eq!(mm_path(&added[0]), [(60, 200), (210, 200)]);

    // 2. Duct: type Start X/Y, Place to anchor, type End X, move pointer across page, then Place and Finish.
    let before_duct = ids(&s);
    done(&mut s, "tool.duct_draw", json!({}));
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_x", "text": "80"}),
    );
    done(&mut s, "canvas.pointer", at(p_move, json!({})));
    assert_eq!(s.draw_card().unwrap().start_x, "80");
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "start_y", "text": "320"}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "place", "commit": true}),
    );
    assert_eq!(s.tool().state(), "drawing");
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "end_x", "text": "280"}),
    );
    done(&mut s, "canvas.pointer", at(p_move2, json!({})));
    let card = s.draw_card().expect("duct draw card after pointer move");
    assert_eq!(card.end_x, "280");
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "place", "commit": true}),
    );
    done(
        &mut s,
        "layout.draw_measure",
        json!({"field": "finish", "commit": true}),
    );
    let added_duct = new_carriers(&s, &before_duct);
    assert_eq!(added_duct.len(), 1);
    assert_eq!(mm_path(&added_duct[0]), [(80, 320), (280, 320)]);

    s.shutdown();
}

/// A location below another is typed as the lists print it (`+MA+JB1`) or with a point (`+MA.JB1`), and every place
/// that takes a typed location reads both: a form, a row of Properties and the enclosure's form.
#[test]
fn a_nested_location_is_typed_alike_in_a_form_and_in_a_row() {
    let tmp = Tmp::new("nested-location");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    for params in [
        json!({"kind": "location", "designation": "MA"}),
        json!({"kind": "location", "designation": "JB1", "parent": "+MA"}),
        json!({"kind": "location", "designation": "BOX", "parent": "+MA.JB1"}),
        json!({"kind": "location", "designation": "LID", "parent": "+MA+JB1"}),
    ] {
        done(&mut s, "structure.new", params);
    }
    done(&mut s, "select.set", json!({"refs": ["tag:-104B1"]}));
    for (folio, text) in [("801", "+MA+JB1"), ("802", "+MA.JB1")] {
        for value in ["+CAB", text] {
            done(
                &mut s,
                "props.set",
                json!({"row": "device/derived.structure.location", "value": value}),
            );
        }
        done(
            &mut s,
            "page.new",
            json!({"folio": folio, "title": "Box", "location": text}),
        );
        done(&mut s, "select.set", json!({"refs": ["tag:-104B1"]}));
    }
    // The enclosure's form reads the location before the part.
    let Outcome::Failed { message } = s.dispatch(
        "layout.enclosure_new",
        &json!({"location": "+MA.JB1", "part": "no such part"}),
    ) else {
        panic!("no such part")
    };
    assert!(
        message.contains("no such part"),
        "the location is read: {message}"
    );
    let missing = s.dispatch(
        "props.set",
        &json!({"row": "device/derived.structure.location", "value": "+MA/JB1"}),
    );
    let Outcome::Failed { message } = missing else {
        panic!("{missing:?}");
    };
    assert!(message.contains("+A1+B2"), "it says how to write one: {message}");
}

/// A door as tall as the sheet nearly is (the starter's enclosure at 1:5 on a new project's frame) stands inside the
/// frame with its caption: its top edge under the column band, the caption's line over the title block.
#[test]
fn a_door_that_fills_its_page_stands_inside_the_frame_with_its_caption() {
    let tmp = Tmp::new("door-in-frame");
    let mut s = new_project(&tmp);
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "CAB1"}),
    );
    done(
        &mut s,
        "page.new",
        json!({"folio": "2", "type": "panel_layout", "title": "Panel"}),
    );
    done(&mut s, "layout.enclosure_new", json!({}));
    assert_eq!(s.submit_form(), Outcome::Done, "the starter's enclosure");
    done(&mut s, "layout.surface_page", json!({"surface": "door"}));
    let t = panel(&s);
    let ys: Vec<i64> = (t.usable.iter())
        .map(|p| t.to_page((i128::from(p.0), i128::from(p.1))).1)
        .collect();
    let (top, foot) = (*ys.iter().min().unwrap(), *ys.iter().max().unwrap());
    let [_, band, _, title] =
        ew_viewmodel::tools::area::drawing_area(s.canvas().unwrap().page()).expect("the frame");
    let caption = 5_000_000;
    assert!(
        band < top && foot + caption < title,
        "the door {top}..{foot} with its caption inside {band}..{title}"
    );
    s.shutdown();
}

/// New location makes one whatever a location elsewhere in the tree is called: with +H1+CAB1 and its enclosure in the
/// project, the code CAB1 the form proposes makes +CAB1 and an enclosure of its own.
#[test]
fn a_new_locations_code_is_free_where_only_a_nested_one_has_it() {
    let tmp = Tmp::new("new-location-nested-code");
    let mut s = new_project(&tmp);
    let node = |s: &mut ShellModel, code: &str, parent: &str| {
        done(
            s,
            "structure.new",
            json!({"kind": "location", "designation": code, "parent": parent}),
        );
    };
    node(&mut s, "H1", "");
    node(&mut s, "CAB1", "H1");
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"location": "+H1+CAB1", "part": "EW-GEN-ENC-1", "new_page": true}),
    );
    assert_eq!(panel(&s).location, "+H1+CAB1");
    done(
        &mut s,
        "page.new",
        json!({"folio": "950", "type": "panel_layout", "title": "Second cabinet"}),
    );
    done(&mut s, "layout.enclosure_new", json!({}));
    let new = match s.dialog() {
        Some(Dialog::Form(f)) => (f.fields.iter().filter(|x| x.name == "location"))
            .flat_map(|x| x.options.iter())
            .find(|(_, words)| words == "New location")
            .map(|(value, _)| value.clone()),
        other => panic!("{other:?}"),
    }
    .expect("New location");
    s.set_form_field("location", &new);
    let Some(Dialog::Form(f)) = s.dialog() else {
        panic!()
    };
    let code = f
        .fields
        .iter()
        .find(|x| x.name == "new_location")
        .map(|x| x.value.clone());
    assert_eq!(code.as_deref(), Some("CAB1"), "as proposed");
    assert!(matches!(s.submit_form(), Outcome::Done), "{:?}", s.dialog());
    assert_eq!(panel(&s).location, "+CAB1");
    s.shutdown();
}

/// From a page that draws no cabinet, Enclosure… on a location that has its enclosure says before the button is pressed
/// that a new page is made and which one, and that is the page it makes.
#[test]
fn drawing_an_enclosure_from_another_page_names_the_page_it_makes() {
    let tmp = Tmp::new("enclosure-new-page");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    done(&mut s, "layout.enclosure_new", json!({}));
    let location = common::form(&s)
        .fields
        .iter()
        .find(|f| f.name == "location")
        .cloned();
    let cab = (location.expect("the location").options.into_iter())
        .find(|(_, w)| w == "+CAB")
        .expect("+CAB");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "layout.enclosure_new", json!({"location": cab.0}));
    let notes = s.enclosure_form_notes().join(" ");
    let said = notes.split("The new panel layout page is page ").nth(1);
    let folio: String = (said.unwrap_or_else(|| panic!("the page: {notes}")).chars())
        .take_while(char::is_ascii_digit)
        .collect();
    let spec = ew_viewmodel::dialogs::spec(s.dialog().expect("the dialog"), &s);
    assert!(
        spec.primary.label.contains("on a new panel layout page"),
        "{:?}",
        spec.primary
    );
    assert_eq!(spec.primary.disabled, None);
    let part = common::form(&s)
        .fields
        .iter()
        .find(|f| f.name == "part")
        .unwrap()
        .value
        .clone();
    done(
        &mut s,
        "layout.enclosure_new",
        json!({"location": cab.0, "part": part, "new_page": true}),
    );
    assert_eq!(s.current_folio(), Some(folio.as_str()));
    s.shutdown();
}
