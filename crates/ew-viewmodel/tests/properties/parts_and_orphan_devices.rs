// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The G-PP blind-drafter run's part findings, through the text interface: the minimal part
//! chooser of the Parts row (draft FT row 1), part-first terminal placement into a strip (row 2) and no orphan device
//! after deleting its last representation (row 5). Each test repeats the run's step on a writable copy of the sample and
//! reads the bill of materials of the saved project.

use crate::common;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use common::{Tmp, click, done, empty_point, failed, state};
use ew_api::checks;
use ew_api::output::Uuid;
use ew_api::output::{RowExport, row_export};
use ew_api::{BomMode, Session};
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// A headless shell with a writable copy of the sample on `folio`.
fn writable(tmp: &Tmp, folio: &str) -> ShellModel {
    tmp.sample_in(Mode::Headless, true, folio)
}

/// The component BOM of the saved project as CSV lines.
fn bom(tmp: &Tmp, s: &mut ShellModel) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").unwrap();
    let csv = row_export(&session.query(), &RowExport::Bom(BomMode::Component), None)
        .unwrap()
        .csv;
    csv.lines().map(str::to_owned).collect()
}

/// The BOM line of part number `pn` (a CSV field of its own).
fn line_of<'b>(bom: &'b [String], pn: &str) -> Option<&'b String> {
    bom.iter()
        .find(|l| l.split(',').any(|f| f.trim_matches('"') == pn))
}

fn parts_text(s: &ShellModel) -> String {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "device/parts").expect("the Parts row");
    match &row.value {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    }
}

/// Finding 1, as the part dialog answers it (doc 07 §5.11): -102S1, -101F1 and a strip terminal take their part in the
/// part dialog, by its number; the BOM lists them. Enter on the Parts row opens the dialog, and a part number typed
/// into the row is refused in words (a part is never typed), never serde text.
#[test]
fn parts_are_chosen_by_part_number_and_reach_the_bom() {
    let tmp = Tmp::new("gpp-parts-1");
    let mut s = writable(&tmp, "101");
    // Clear the three devices' parts first (an empty text is the empty list).
    for tag in ["-102S1", "-101F1", "-X1031:U"] {
        done(&mut s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
        done(&mut s, "props.set", json!({"row": "device/parts", "value": ""}));
    }
    let cleared = bom(&tmp, &mut s);
    assert!(
        line_of(&cleared, "EW-GEN-PB-1").is_none(),
        "-102S1's part is gone: {cleared:?}"
    );
    // The run's step was a bare number typed into the row: refused in words.
    done(&mut s, "select.set", json!({"refs": ["tag:-102S1"]}));
    assert_eq!(
        common::refused(
            &mut s,
            "props.set",
            json!({"row": "device/parts", "value": "533356"})
        ),
        "reason-part-row-typed"
    );
    common::give_part(&mut s, "EW-GEN-PB-1");
    // -101F1 by Enter on its Parts row: the part dialog opens.
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(&mut s, "props.edit", json!({"row": "device/parts"}));
    assert!(
        matches!(
            s.dialog(),
            Some(ew_viewmodel::shell::Dialog::Parts(PartsDialog::PartChoose(_)))
        ),
        "the part dialog"
    );
    done(&mut s, "part.pick", json!({"part": "EW-GEN-MCB-4"}));
    done(&mut s, "select.set", json!({"refs": ["tag:-X1031:U"]}));
    common::give_part(&mut s, "EW-GEN-TRM-1");
    assert_eq!(parts_text(&s), "EW-GEN-TRM-1 × 1");
    let bom = bom(&tmp, &mut s);
    let s51 = line_of(&bom, "EW-GEN-PB-1").expect("EW-GEN-PB-1 in the BOM");
    assert!(s51.contains("-102S1"), "{s51}");
    let f1 = line_of(&bom, "EW-GEN-MCB-4").expect("EW-GEN-MCB-4 in the BOM");
    assert!(f1.contains("-101F1"), "{f1}");
    let x = line_of(&bom, "EW-GEN-TRM-1").expect("EW-GEN-TRM-1 in the BOM");
    assert!(x.contains("-X1031:U"), "{x}");
}

/// Finding 2: `place.pick part="EW-GEN-TRM-1" strip=… designation=…` places a terminal of that strip with that
/// designation, and the terminal carries the part (the run made a free device -103X1 and said nothing). A ninth
/// terminal of the sample's -X1021 is placed from its part; a strip that does not exist fails and lists the strips.
#[test]
fn a_terminal_part_joins_its_strip_with_its_designation_and_carries_the_part() {
    let tmp = Tmp::new("gpp-parts-2");
    let mut s = writable(&tmp, "102");
    assert!(
        s.dispatch("select.set", &json!({"refs": ["tag:-X1021:9"]})) != Outcome::Done,
        "-X1021 has no terminal 9"
    );
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-TRM-1", "strip": "-X1021", "designation": "9"}),
    );
    let ghost = state(&s)["canvas"]["ghost"].clone();
    assert_eq!(ghost["target"], "terminal", "{ghost}");
    let p = empty_point(s.canvas().unwrap());
    click(&mut s, p, json!({}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-X1021:9"]}));
    assert_eq!(parts_text(&s), "EW-GEN-TRM-1 × 1");
    // A strip that does not exist fails and lists the project's strips, not turned into a free device.
    let message = failed(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-TRM-1", "strip": "-X9999", "designation": "9"}),
    );
    assert!(
        message.starts_with("There is no terminal strip -X9999 in the project. The strips are "),
        "{message}"
    );
    assert!(s.picker().is_none(), "nothing is armed");
    let bom = bom(&tmp, &mut s);
    let line = line_of(&bom, "EW-GEN-TRM-1").expect("EW-GEN-TRM-1 in the BOM");
    // The parts list names the strip's terminals as one range, -X1021:1 to 9, the new one included.
    assert!(line.contains("-X1021:1 ") && line.contains(" 9,"), "{line}");
    assert!(!line.contains("-102X"), "no free device: {line}");
}

/// The device of the only selected item (a `tag:` reference selects the device).
fn selected_device(s: &ShellModel) -> Uuid {
    let items = &s.selection().items;
    assert_eq!(items.len(), 1, "{items:?}");
    items[0].0
}

/// The page's representations of device `d`.
fn reps_of(s: &ShellModel, d: Uuid) -> Vec<Uuid> {
    s.canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .filter(|r| r.device == Some(d))
        .map(|r| r.id)
        .collect()
}

/// The EW-CORE-047 findings of the saved project.
fn core047(tmp: &Tmp, s: &mut ShellModel) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").unwrap();
    let q = session.query();
    checks::run(&q, &checks::FULL, checks::CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.rule == "EW-CORE-047")
        .map(|f| f.message())
        .collect()
}

/// Finding 5: deleting the only representation of a device deletes the device and its part use in the same command,
/// so the parts list has no phantom `-?G1`; one undo restores both. A device left without a representation by a
/// delete of its representation alone is EW-CORE-047. (The run's -101G1 is kept now, as it
/// carries the 24 V and 0 V definitions; this row runs on the lamp -102E1 of folio 102, part EW-GEN-LMP-1: one
/// representation, a part, and no potential definition, bond, page-less or off-page connection at its CPs.)
#[test]
fn deleting_the_last_representation_deletes_the_device_and_one_undo_restores_both() {
    let tmp = Tmp::new("gpp-parts-5");
    let mut s = writable(&tmp, "102");
    let g = core047(&tmp, &mut s);
    assert!(g.is_empty(), "the sample draws every device: {g:#?}");
    done(&mut s, "select.set", json!({"refs": ["tag:-102E1"]}));
    let device = selected_device(&s);
    let reps = reps_of(&s, device);
    assert_eq!(reps.len(), 1, "-102E1 is one symbol");
    done(&mut s, "select.set", json!({ "ids": [reps[0].to_string()] }));
    let before = bom(&tmp, &mut s);
    let light = line_of(&before, "EW-GEN-LMP-1")
        .expect("EW-GEN-LMP-1 in the BOM")
        .clone();
    assert!(light.contains("-102E1"), "{light}");
    let commands = s.recorded_commands().len();
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(s.recorded_commands().len(), commands + 1, "one command");
    // The device went too, so the toast names no device left without a symbol.
    assert_eq!(unplaced_toast(&s), None);
    assert!(
        format!("{:?}", s.recorded_commands()[commands]).contains(&device.to_string()),
        "the device went with its last representation"
    );
    let after = bom(&tmp, &mut s);
    assert!(
        line_of(&after, "EW-GEN-LMP-1").is_none_or(|l| !l.contains("-102E1")),
        "no phantom -102E1: {after:?}"
    );
    assert!(core047(&tmp, &mut s).is_empty());
    // One undo step restores the device, its part and its symbol.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(reps_of(&s, device).len(), 1);
    assert_eq!(bom(&tmp, &mut s), before);
    // The representation deleted alone (a script's own command) leaves the device and its part: EW-CORE-047 reports
    // it, saying that the parts list still counts it.
    done(
        &mut s,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "representation", "id": reps[0].to_string()}]}}),
    );
    let found = core047(&tmp, &mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].ends_with(
            "is not drawn on any page, so its tag shows ? where the page number belongs, and the parts list still \
             counts it. Draw it on a page, or delete it if it is not needed."
        ),
        "{found:?}"
    );
}

/// A device selected by its tag and deleted with its last symbol leaves the selection, so Properties shows the page as
/// with nothing selected (it read "0 items · Object no longer exists": the device was never an entity of the page).
#[test]
fn a_device_selected_by_its_tag_and_deleted_leaves_the_selection() {
    let tmp = Tmp::new("gpp-parts-5-tag");
    let mut s = writable(&tmp, "102");
    let page = s
        .property_grid()
        .sheet()
        .expect("the page's sheet")
        .header
        .clone();
    done(&mut s, "select.set", json!({"refs": ["tag:-102E1"]}));
    let device = selected_device(&s);
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(reps_of(&s, device).is_empty(), "the lamp is deleted");
    assert!(s.selection().items.is_empty(), "{:?}", s.selection().items);
    let sheet = s.property_grid().sheet().expect("the page's sheet");
    assert_eq!(sheet.missing, 0);
    assert_eq!(sheet.header, page);
}

/// The visible toast when it says that a device has no symbol on a page any more.
fn unplaced_toast(s: &ShellModel) -> Option<String> {
    s.toast()
        .map(|t| t.text.clone())
        .filter(|t| t.contains("no longer has a symbol on a page"))
}

/// The potential definition names (sorted), the bond count and the device IDs of the saved project.
fn connect_intent(tmp: &Tmp, s: &mut ShellModel) -> (Vec<String>, usize, Vec<Uuid>) {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").unwrap();
    let q = session.query();
    let mut names: Vec<String> = q
        .potential_defs()
        .iter()
        .map(|(_, p)| p.name.to_string())
        .collect();
    names.sort();
    let devices = q.devices().iter().map(|(id, _)| id.as_uuid()).collect();
    (names, q.bonds().iter().count(), devices)
}

/// Deleting the only box of the power supply -101G1 on folio 101 keeps the device, because its CPs carry the 24V and
/// 0V definitions, which a delete of the drawing must not drop unseen. The device is left to EW-CORE-047.
#[test]
fn a_device_whose_cps_carry_potentials_and_a_bond_is_kept() {
    let tmp = Tmp::new("gpp-parts-5c");
    let mut s = writable(&tmp, "101");
    let (names_before, bonds_before, _) = connect_intent(&tmp, &mut s);
    assert!(names_before.iter().any(|n| n == "24V"), "{names_before:?}");
    assert!(names_before.iter().any(|n| n == "0V"), "{names_before:?}");
    done(&mut s, "select.set", json!({"refs": ["tag:-101G1"]}));
    let device = selected_device(&s);
    assert_eq!(reps_of(&s, device).len(), 1, "-101G1 is one black box");
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(reps_of(&s, device).is_empty(), "the box is deleted");
    // The kept device is named in the delete's toast, with where it stays.
    assert_eq!(
        unplaced_toast(&s).as_deref(),
        Some(
            "7 wires connected to the deleted symbols were also deleted. -101G1 (now -?G1) no longer has a symbol on a \
             page. It is still in the Devices navigator and the parts list."
        )
    );
    let (names_after, bonds_after, devices) = connect_intent(&tmp, &mut s);
    assert!(devices.contains(&device), "the device remains");
    assert_eq!(names_after, names_before, "24V and 0V are still defined");
    assert_eq!(bonds_after, bonds_before, "the bond still exists");
    let found = core047(&tmp, &mut s);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("G1"), "{found:?}");
}

/// One delete of an interruption point with its wire and of -101G1's only box joins the two
/// sentences of its toast with one space, each ending with its own full stop, in both languages.
#[test]
fn a_delete_toast_of_two_sentences_joins_them_with_one_space() {
    for (lang, want) in [
        (
            "en",
            "Deleted the interruption point {name} and the wire connected to it. 7 wires connected to the deleted \
             symbols were also deleted. -101G1 (now -?G1) no longer has a symbol on a page. It is still in the Devices \
             navigator and the parts list.",
        ),
        (
            "nl",
            "Onderbrekingspunt {name} en de draad die erop aansloot verwijderd. 7 draden die op de verwijderde \
             symbolen aansloten, zijn ook verwijderd. -101G1 (nu -?G1) heeft geen symbool meer op een pagina. Het staat \
             nog wel in de navigator Apparaten en de stuklijst.",
        ),
    ] {
        let tmp = Tmp::new("gpp-parts-c53p2-1");
        let mut s = writable(&tmp, "101");
        done(&mut s, "view.language", json!({"value": lang}));
        done(&mut s, "select.set", json!({"refs": ["tag:-101G1"]}));
        let g1 = reps_of(&s, selected_device(&s));
        assert_eq!(g1.len(), 1, "-101G1 is one black box");
        let (ip, name) = {
            let t = &s.canvas().unwrap().page().tables;
            t.reps
                .iter()
                .filter(|r| r.ip.is_some())
                .find_map(|r| {
                    t.cps.iter().find(|c| c.rep == r.id && c.connections.len() == 1)?;
                    Some((r.id.to_string(), r.ip.as_ref()?.name.clone()))
                })
                .expect("an IP of 101 with one wire")
        };
        done(&mut s, "select.set", json!({"ids": [g1[0].to_string(), ip]}));
        done(&mut s, "edit.delete_selection", json!({}));
        assert_eq!(
            s.toast().map(|t| t.text.clone()).as_deref(),
            Some(want.replace("{name}", &name).as_str()),
            "{lang}"
        );
        done(&mut s, "view.language", json!({"value": "en"}));
    }
}

/// Finding 5's limit: a device with another representation keeps its device when one representation is deleted.
#[test]
fn a_device_with_another_representation_is_kept() {
    let tmp = Tmp::new("gpp-parts-5b");
    let mut s = writable(&tmp, "101");
    // A device that a page of the sample draws more than once.
    let mut found = None;
    for folio in ["101", "102", "103", "104", "105", "106"] {
        if s.dispatch("page.goto", &json!({ "folio": folio })) != Outcome::Done {
            continue;
        }
        let tables = std::sync::Arc::clone(&s.canvas().unwrap().page().tables);
        found = tables
            .reps
            .iter()
            .filter_map(|r| r.device)
            .find(|d| tables.reps.iter().filter(|r| r.device == Some(*d)).count() > 1);
        if found.is_some() {
            break;
        }
    }
    let device = found.expect("a device drawn twice on one page");
    let reps = reps_of(&s, device);
    done(&mut s, "select.set", json!({ "ids": [reps[0].to_string()] }));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(
        reps_of(&s, device),
        reps[1..],
        "the device keeps its other representations"
    );
    // Another representation remains, so no notice.
    assert_eq!(unplaced_toast(&s), None);
}

/// Finding 2, the run's own step: a new strip `-X??` and its first terminal placed from the part.
#[test]
fn the_first_terminal_of_a_new_strip_from_its_part() {
    let tmp = Tmp::new("gpp-parts-2b");
    let mut s = writable(&tmp, "103");
    let qty = |bom: &[String]| -> String {
        let line = line_of(bom, "EW-GEN-TRM-1").expect("EW-GEN-TRM-1 in the BOM");
        line.split(',').nth(2).unwrap_or_default().to_owned()
    };
    let before = qty(&bom(&tmp, &mut s));
    done(&mut s, "strip.new", json!({"letter": "X"}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-TRM-1", "strip": "-X??", "designation": "U"}),
    );
    assert_eq!(state(&s)["canvas"]["ghost"]["target"], "terminal");
    let p = empty_point(s.canvas().unwrap());
    click(&mut s, p, json!({}));
    done(&mut s, "tool.select", json!({}));
    assert!(
        s.dispatch("select.set", &json!({"refs": ["tag:-103X1"]})) != Outcome::Done,
        "no free device -103X1"
    );
    let after = qty(&bom(&tmp, &mut s));
    assert_eq!(
        after.parse::<u32>().unwrap(),
        before.parse::<u32>().unwrap() + 1,
        "the new terminal carries EW-GEN-TRM-1 ({before} -> {after})"
    );
}

/// A part chosen in the part dialog says what its command did beside the part, as a card says it before Apply:
/// -102S1 given the PLC output card's part becomes a module of the one CPU, and the toast says "Attached to … as
/// module …" after what was chosen. It said nothing.
#[test]
fn a_direct_commit_says_its_commands_notices() {
    let tmp = Tmp::new("props-notices");
    let mut s = writable(&tmp, "101");
    done(&mut s, "select.set", json!({"refs": ["tag:-102S1"]}));
    common::give_part(&mut s, "EW-GEN-DO-1");
    let toast = common::toast(&s);
    assert!(
        // The station by the tag its page prints, -104A1, not its letter and counter (-A1).
        toast.starts_with("-102S1 now has EW-GEN-DO-1.") && toast.contains(" Attached to -104A1 as module "),
        "{toast}"
    );
    s.shutdown();
}
