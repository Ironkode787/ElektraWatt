// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The maintainer's morning after a release (doc 13 §3.5, doc 13-package §8.2), by the window's actions on a copy of
//! the sample released as V1.0: a lamp copied beside the door lamp -102E1 and wired in parallel with it; the wire
//! 104.5 from the field switch's terminal to the PLC input 2 deleted and drawn to input 3, where it takes the next free
//! number of its page; 102.1 made 4 mm²; the new lamp placed in the door; Route; then the rework list, Labels… "Changed since V1.0" and the package.
//!
//! What he saw: Pull 104.5 and Add 104.5 as two rows, the rows in no order of work, the new size's wire part going to
//! a dash with a reason that said the stock gives it, the markers of the lamp's wires (only their ends re-made, their
//! text the same) among the labels of the change, and a package without the rework list. What a fitter reads: one row
//! Move end for the wire drawn again, under its new number, that names the end that stays, the rows in the order he works, the size no wire part of the
//! stock matches in words, the labels whose text is new or whose wire is new or replaced, and the rework list in the
//! package.

use crate::common;
use ew_viewmodel::shell::outputs::dialogs::OutputsDialog;

use common::{Tmp, done, sheet, tables};
use ew_viewmodel::ew_api::output::TableCp;
use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
use serde_json::json;

/// The connection point of the page on show labelled `label`; with `free`, the first that no wire reaches.
fn cp(s: &ShellModel, label: &str, free: bool) -> TableCp {
    tables(s)
        .cps
        .iter()
        .find(|c| c.label == label && (!free || c.connections.is_empty()))
        .cloned()
        .unwrap_or_else(|| {
            let free: Vec<String> = tables(s)
                .cps
                .iter()
                .filter(|c| c.connections.is_empty())
                .map(|c| c.label.clone())
                .collect();
            panic!("no connection point {label}; free: {free:?}")
        })
}

/// A click at the page point `p` as the window sends it.
fn click(s: &mut ShellModel, p: (i64, i64)) {
    let q = sheet(s, p);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(s, a, common::at(q, json!({})));
    }
}

/// A wire drawn with the Wire tool from `a` to `b`.
fn wire(s: &mut ShellModel, a: &TableCp, b: &TableCp) {
    done(s, "tool.wire", json!({}));
    click(s, a.at);
    click(s, b.at);
    done(s, "tool.select", json!({}));
}

/// Applies the card a step left open (a delete's, Route's).
fn apply_card(s: &mut ShellModel) {
    if s.property_grid().card().is_some() {
        done(s, "preview.apply", json!({}));
    }
}

/// The copy of the sample in `tmp`, released as V1.0 at the window, on folio 102.
fn released(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(
        &mut s,
        "revision.set_author",
        json!({ "role": "author", "confirm": true }),
    );
    done(&mut s, "file.save", json!({}));
    done(
        &mut s,
        "revision.approve",
        json!({ "role": "customer", "typed": "V1.0" }),
    );
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": "2026-11-20" }),
    );
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": "2026-11-20" }),
    );
    s
}

/// His morning's edits (see the module documentation), on the released copy `s`.
fn his_morning(s: &mut ShellModel) {
    // A lamp copied beside -102E1, six grid steps to its right, and wired in parallel with it.
    let (lamp_x1, lamp_x2) = (cp(s, "-102E1:X1", false), cp(s, "-102E1:X2", false));
    done(s, "select.set", json!({ "ids": [lamp_x1.rep.to_string()] }));
    done(s, "edit.copy", json!({}));
    done(s, "edit.paste_clip", json!({}));
    let step = {
        let sn = &s.canvas().expect("a page").page().snapper;
        sn.page_of_index(1) - sn.page_of_index(0)
    };
    let pos = tables(s)
        .reps
        .iter()
        .find(|r| r.id == lamp_x1.rep)
        .map(|r| r.pos)
        .expect("-102E1");
    let target = sheet(s, (pos.0 + 6 * step, pos.1));
    done(s, "cursor.set", common::at(target, json!({})));
    done(s, "canvas.activate", json!({}));
    done(s, "tool.select", json!({}));
    let (copy_x1, copy_x2) = (cp(s, "-102E2:X1", true), cp(s, "-102E2:X2", true));
    wire(s, &lamp_x1, &copy_x1);
    wire(s, &lamp_x2, &copy_x2);
    // 102.1 made 4 mm².
    let breaker = cp(s, "-102F1:2", false);
    done(
        s,
        "select.set",
        json!({ "ids": [breaker.connections[0].to_string()] }),
    );
    done(
        s,
        "props.set",
        json!({"row": "connection/derived.csa", "value": "4"}),
    );
    // 104.5 deleted and drawn from the field switch's terminal to the next input.
    done(s, "page.goto", json!({"folio": "104"}));
    let input = cp(s, "-104A1-A1:2", false);
    let gone = input.connections[0].to_string();
    done(s, "select.set", json!({ "ids": [gone] }));
    done(s, "edit.delete_selection", json!({}));
    apply_card(s);
    let (terminal, next) = (cp(s, "-X1041:2/a", true), cp(s, "-104A1-A1:3", true));
    wire(s, &terminal, &next);
    // The new lamp placed in the door, then Route on the cabinet.
    done(s, "page.goto", json!({"folio": "904"}));
    let new_lamp = tables_device(s);
    let middle = {
        let c = s.canvas().expect("the door's page");
        let (w, h) = c.sheet();
        (w / 2, h / 2)
    };
    done(s, "tool.place_layout", json!({"device": new_lamp}));
    done(s, "canvas.pointer", common::at(middle, json!({})));
    done(s, "canvas.release", common::at(middle, json!({})));
    done(s, "ui.dismiss", json!({}));
    done(s, "page.goto", json!({"folio": "902"}));
    done(s, "layout.route", json!({}));
    apply_card(s);
}

/// The new lamp, the one device of the door's page that waits to be placed.
fn tables_device(s: &ShellModel) -> String {
    s.panel_tables()
        .expect("the door's page")
        .unplaced
        .iter()
        .find(|u| u.label.contains("102E2"))
        .map(|u| u.device.to_string())
        .expect("-102E2 waits for the door")
}

#[test]
fn the_morning_after_a_release_gives_the_fitter_his_sheet() {
    let tmp = Tmp::new("rework-morning");
    let mut s = released(&tmp);
    his_morning(&mut s);

    // The rework list: one row for the moved end, the rows in the order of work, the gone wire part in words.
    done(&mut s, "rework.show", json!({}));
    let Some(Dialog::Outputs(OutputsDialog::Rework(d))) = s.dialog() else {
        panic!("no Rework list… dialog: {:?}", s.dialog());
    };
    let list = d.list.as_ref().expect("a list since V1.0");
    let rows_of = |no: &str| -> Vec<(String, String, String)> {
        list.rows
            .iter()
            .filter(|r| r.cells.get(1).map(String::as_str) == Some(no))
            .map(|r| {
                (
                    r.cells[0].clone(),
                    r.cells.last().cloned().unwrap_or_default(),
                    r.because.clone(),
                )
            })
            .collect()
    };
    // The wire drawn again took the next free number of 104 (doc 08 §5.3): it is still the wire the fitter has, one row
    // under its new number, and no row pulls 104.5.
    assert!(rows_of("104.5").is_empty(), "{:?}", rows_of("104.5"));
    let moved: Vec<&Vec<String>> = list
        .rows
        .iter()
        .filter(|r| {
            r.cells
                .last()
                .is_some_and(|c| c.contains("-104A1-A1:2 → -104A1-A1:3"))
        })
        .map(|r| &r.cells)
        .collect();
    assert_eq!(moved.len(), 1, "one row for the wire drawn again: {moved:?}");
    let (action, change) = (&moved[0][0], moved[0].last().expect("its change"));
    assert_eq!(action, "Move end", "{moved:?}");
    assert!(
        change.contains("-104A1-A1:2 → -104A1-A1:3") && change.contains("-X1041:2"),
        "the end it leaves, where it goes and the end that stays: {change}"
    );
    // The work at a glance: every step by its number, one without work too.
    let steps: Vec<&str> = list.work.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(steps.first(), Some(&"1. Drill and mount"), "{steps:?}");
    assert_eq!(steps.last(), Some(&"5. Mark and set"), "{steps:?}");
    assert!(
        list.work.iter().any(|(_, w)| w.contains("1 end to move")),
        "{:?}",
        list.work
    );
    // Step 5 sees the marker changed by the Move end row above and names Labels for these changes… for the markers
    // and labels of the added/replaced items above (never "nothing").
    let step5 = &list.work.last().expect("step 5").1;
    assert_ne!(step5, "nothing", "step 5 must not say nothing: {step5:?}");
    assert!(
        step5.contains("1 marker to re-mark") && step5.contains("Labels for these changes…"),
        "expected step 5 to count Move end's changed marker and name Labels for these changes…: {step5:?}"
    );
    let thicker = rows_of("102.1");
    assert!(
        thicker.iter().any(|(a, _, because)| a == "Replace"
            && because.contains("no wire part in the workshop stock matches 4 mm²")),
        "{thicker:?}"
    );
    done(&mut s, "ui.dismiss", json!({}));

    // Labels… "Changed since V1.0": the markers of new and replaced wires and of a text that changed, not those of an
    // end only re-made.
    done(&mut s, "labels.show", json!({ "since": "V1.0" }));
    let Some(Dialog::Outputs(OutputsDialog::Labels(l))) = s.dialog() else {
        panic!("no Labels… dialog");
    };
    let wires: Vec<String> = l
        .printed()
        .into_iter()
        .filter(|(file, _)| file.contains("Wire markers"))
        .flat_map(|(_, groups)| {
            groups
                .iter()
                .flat_map(|(_, names)| names.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    // The two new wires took the next free numbers of page 102; the lamp's wires kept theirs (doc 08 §5.3).
    assert!(wires.iter().any(|n| n.starts_with("102.10 at ")), "{wires:?}");
    assert!(wires.iter().any(|n| n.starts_with("102.11 at ")), "{wires:?}");
    assert!(
        !wires
            .iter()
            .any(|n| n.starts_with("102.8 at ") || n.starts_with("102.9 at ")),
        "an end only re-made keeps its marker: {wires:?}"
    );
    done(&mut s, "ui.dismiss", json!({}));

    // The package holds the rework list, ticked.
    done(&mut s, "package.export", json!({}));
    let Some(Dialog::Outputs(OutputsDialog::Package(p))) = s.dialog() else {
        panic!("no Package… dialog");
    };
    let rework = p
        .rows
        .iter()
        .find(|r| r.member.key() == "rework")
        .unwrap_or_else(|| panic!("no rework list among {:?}", p.rows));
    assert!(rework.content && rework.on, "{rework:?}");
    // The dialog's first line names it among the files.
    let spec = ew_viewmodel::dialogs::spec(s.dialog().expect("Package…"), &s);
    assert!(
        spec.body
            .first()
            .is_some_and(|b| b.ends_with("the drawings for drilling and the rework list since the release.")),
        "{:?}",
        spec.body
    );
    s.shutdown();
}
