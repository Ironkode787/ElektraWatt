// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cut and a paste on another page are a move (doc 06 §3.6): the sample's strip -X1021, its terminals cut on folio
//! 102 and pasted on folio 101, is the same strip, and the paste's toast says that its tag followed the page.

use crate::common;

use common::{Tmp, done};
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn terminals_cut_and_pasted_on_another_page_keep_their_strip_and_the_toast_names_its_new_tag() {
    let tmp = Tmp::new("cut-paste-retag");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let refs: Vec<String> = (1..=8).map(|n| format!("tag:-X1021:{n}")).collect();
    done(&mut shell, "select.set", json!({ "refs": refs }));
    done(&mut shell, "edit.cut", json!({}));
    // The cut takes the wires to the devices it did not take and says so; none is left drawn at nothing on 102.
    let cut = shell.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        cut.starts_with("Cut ")
            && cut.contains(" terminals. ")
            && cut.contains(" wires that ended at them are removed with them"),
        "{cut}"
    );
    done(&mut shell, "pages.open", json!({"folio": "101"}));
    done(&mut shell, "edit.paste_in_place", json!({}));
    let toast = shell.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        toast.starts_with("Moved 8 terminals of -X101")
            && toast.contains(" to page 101. -X1021 is now -X101"),
        "{toast}"
    );
    assert!(
        toast.contains("a tag follows the page its device is drawn on"),
        "{toast}"
    );
    assert!(shell.toast().is_some_and(|t| t.action().is_some()), "with Undo");
    // The same strip: its terminals are drawn here, none is left unplaced on 102.
    let labels: Vec<String> = common::tables(&shell)
        .cps
        .iter()
        .map(|c| c.label.clone())
        .filter(|l| l.contains("-X101"))
        .collect();
    assert!(!labels.is_empty(), "the strip's terminals on 101");
    shell.shutdown();
}

/// Major A through the window's Move to page… action: selecting -103F1, -102Q1 and an annotation across their three
/// wires on page 103 does NOT claim the annotation stays on 103 in the preview card; Apply moves the annotation to 102.
#[test]
fn move_to_page_keeps_a_wire_annotation_and_preview_does_not_say_it_stays() {
    let tmp = Tmp::new("move-annotation-window");
    let mut shell = tmp.sample_in(Mode::Headless, true, "103");
    let reps_of = |shell: &mut ew_viewmodel::shell::ShellModel, tag: &str| {
        done(shell, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        let dev = shell.selection().items[0].0;
        common::tables(shell)
            .reps
            .iter()
            .filter(|r| r.device == Some(dev))
            .cloned()
            .collect::<Vec<_>>()
    };
    let f1 = reps_of(&mut shell, "-103F1");
    let q1 = reps_of(&mut shell, "-102Q1");
    let fns: std::collections::BTreeSet<_> = f1
        .iter()
        .chain(&q1)
        .flat_map(|r| r.functions.iter().copied())
        .collect();
    let tables = common::tables(&shell);
    let wires: Vec<ew_api::output::Uuid> = tables
        .connections
        .iter()
        .filter(|c| {
            let of = |e: &ew_api::output::TableEnd| match e {
                ew_api::output::TableEnd::Cp { function, .. } => fns.contains(function),
                _ => false,
            };
            of(&c.a) && of(&c.b)
        })
        .map(|c| c.id)
        .collect();
    assert_eq!(wires.len(), 3, "three wires between -103F1 and -102Q1");
    let mid_wire = tables
        .connections
        .iter()
        .find(|c| c.id == wires[1])
        .expect("middle wire");
    let (p0, p1) = (mid_wire.polyline[0], mid_wire.polyline[1]);
    let at = [(p0.0 + p1.0) / 2, (p0.1 + p1.1) / 2];
    let page103 = tables.page;
    done(
        &mut shell,
        "command.run",
        json!({
            "cmd": "marker.place",
            "params": {
                "page": page103.to_string(),
                "connections": wires.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "at": at,
                "csa": "2.5",
                "colours": [["BK"], ["BU"], ["WH"]],
            }
        }),
    );
    let marker = common::tables(&shell)
        .items
        .iter()
        .find(|i| i.kind == "wire_marker" && i.text.as_deref() == Some("2.5 BK BU WH"))
        .expect("annotation placed")
        .id;
    let mut sel: Vec<String> = f1.iter().chain(&q1).map(|r| r.id.to_string()).collect();
    sel.push(marker.to_string());
    done(&mut shell, "select.set", json!({"ids": sel}));
    done(&mut shell, "edit.move_to_page", json!({"page": "102"}));
    let rows = shell.preview_pane().notice_words();
    assert!(
        !rows.iter().any(|r| r.contains("stays on page 103")),
        "the annotation moves with its wires, so the preview must not say it stays: {rows:?}"
    );
    done(&mut shell, "preview.apply", json!({}));
    assert!(
        common::tables(&shell)
            .items
            .iter()
            .any(|i| i.id == marker && i.text.as_deref() == Some("2.5 BK BU WH")),
        "annotation moved to page 102"
    );
    shell.shutdown();
}

/// Major B through the window's Cut and Paste actions: cutting -104B1, -X1041:1, -X1041:2 with their cable mark on 104
/// and pasting on 102 keeps the cores on cable -104W1 and places the cable mark on 102 without EW-CORE-034.
#[test]
fn cut_and_paste_in_window_keeps_cable_cores_and_mark() {
    let tmp = Tmp::new("cut-paste-cable-window");
    let mut shell = tmp.sample_in(Mode::Headless, true, "104");
    let mut ids: Vec<String> = Vec::new();
    let mut fns = std::collections::BTreeSet::new();
    for tag in ["-104B1", "-X1041:1", "-X1041:2"] {
        done(&mut shell, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        let dev = shell.selection().items[0].0;
        let rep = common::tables(&shell)
            .reps
            .iter()
            .find(|r| r.device == Some(dev))
            .expect("rep")
            .clone();
        fns.extend(rep.functions.iter().copied());
        ids.push(rep.id.to_string());
    }
    let t104 = common::tables(&shell);
    let my_cores: std::collections::BTreeSet<_> = t104
        .connections
        .iter()
        .filter(|c| {
            let of = |e: &ew_api::output::TableEnd| match e {
                ew_api::output::TableEnd::Cp { function, .. } => fns.contains(function),
                _ => false,
            };
            of(&c.a) && of(&c.b)
        })
        .map(|c| c.id)
        .collect();
    let mark = t104
        .items
        .iter()
        .find(|i| {
            i.kind == "wire_marker"
                && !i.connections.is_empty()
                && i.connections.iter().all(|c| my_cores.contains(c))
        })
        .expect("cable mark on 104 for -104B1")
        .id;
    ids.push(mark.to_string());
    done(&mut shell, "select.set", json!({"ids": ids}));
    done(&mut shell, "edit.cut", json!({}));
    done(&mut shell, "pages.open", json!({"folio": "102"}));
    done(&mut shell, "edit.paste_in_place", json!({}));
    let t102 = common::tables(&shell);
    let cores: Vec<ew_api::output::Uuid> = t102
        .connections
        .iter()
        .filter(|c| c.kind == "core")
        .map(|c| c.id)
        .collect();
    assert!(
        cores.len() >= 2,
        "pasted wires stay cores on their cable: {:?}",
        t102.connections
            .iter()
            .map(|c| c.kind.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        t102.items
            .iter()
            .any(|i| i.kind == "wire_marker" && cores.iter().all(|c| i.connections.contains(c))),
        "cable mark placed on page 102 across the pasted cores"
    );
    done(&mut shell, "messages.show", json!({"on": true}));
    done(&mut shell, "messages.check", json!({}));
    let findings: Vec<String> = shell
        .shown_rows(ew_viewmodel::navigators::NavKind::Messages)
        .into_iter()
        .map(|r| r.label.clone())
        .collect();
    assert!(
        !findings.iter().any(|l| l.contains("EW-CORE-034")),
        "no EW-CORE-034 after cut+paste: {findings:?}"
    );
    // Undo restores the cut state; pasting on the same page with paste_clip + click also keeps cores and mark.
    done(&mut shell, "edit.undo", json!({}));
    assert!(
        common::tables(&shell)
            .connections
            .iter()
            .all(|c| c.kind != "core"),
        "undo removes pasted cores from 102"
    );
    done(&mut shell, "pages.open", json!({"folio": "104"}));
    done(&mut shell, "edit.paste_clip", json!({}));
    done(
        &mut shell,
        "canvas.pointer",
        json!({"x_mm": 195.0, "y_mm": 120.0}),
    );
    done(&mut shell, "canvas.dwell", json!({"ms": 100}));
    done(&mut shell, "canvas.press", json!({"x_mm": 195.0, "y_mm": 120.0}));
    let t104_after = common::tables(&shell);
    let pasted_cores: Vec<_> = t104_after
        .connections
        .iter()
        .filter(|c| c.kind == "core")
        .collect();
    assert!(pasted_cores.len() >= 2, "same-page paste_clip keeps cable cores");
    shell.shutdown();
}

/// Row 6: cutting the symbols of two of three annotated wires (without selecting the annotation) keeps the annotation
/// on the third wire and says in the cut toast that two wires leave a wire annotation staying on the page (in English
/// and Dutch); with the annotation selected Cut is refused; Delete says what it says today.
#[test]
fn cut_of_some_annotated_wires_says_they_leave_the_annotation() {
    let tmp = Tmp::new("cut-partial-annotation");
    let mut shell = tmp.sample_in(Mode::Headless, true, "103");
    let reps_of = |shell: &mut ew_viewmodel::shell::ShellModel, tag: &str| {
        done(shell, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        let dev = shell.selection().items[0].0;
        common::tables(shell)
            .reps
            .iter()
            .filter(|r| r.device == Some(dev))
            .cloned()
            .collect::<Vec<_>>()
    };
    let q1 = reps_of(&mut shell, "-102Q1");
    assert_eq!(q1.len(), 3, "three contacts of -102Q1 on 103");
    let q1_fns: std::collections::BTreeSet<_> = q1.iter().flat_map(|r| r.functions.iter().copied()).collect();
    let f1 = reps_of(&mut shell, "-103F1");
    let f1_fns: std::collections::BTreeSet<_> = f1.iter().flat_map(|r| r.functions.iter().copied()).collect();
    let tables = common::tables(&shell);
    let wires: Vec<ew_api::output::Uuid> = tables
        .connections
        .iter()
        .filter(|c| {
            let of = |e: &ew_api::output::TableEnd, set: &std::collections::BTreeSet<_>| match e {
                ew_api::output::TableEnd::Cp { function, .. } => set.contains(function),
                _ => false,
            };
            (of(&c.a, &f1_fns) && of(&c.b, &q1_fns)) || (of(&c.a, &q1_fns) && of(&c.b, &f1_fns))
        })
        .map(|c| c.id)
        .collect();
    assert_eq!(wires.len(), 3);
    let mid_wire = tables
        .connections
        .iter()
        .find(|c| c.id == wires[1])
        .expect("mid wire");
    let (p0, p1) = (mid_wire.polyline[0], mid_wire.polyline[1]);
    let at = [(p0.0 + p1.0) / 2, (p0.1 + p1.1) / 2];
    done(
        &mut shell,
        "command.run",
        json!({
            "cmd": "marker.place",
            "params": {
                "page": tables.page.to_string(),
                "connections": wires.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "at": at,
                "csa": "2.5",
                "colours": [["BK"], ["BU"], ["WH"]],
            }
        }),
    );
    let marker = common::tables(&shell)
        .items
        .iter()
        .find(|i| i.kind == "wire_marker" && i.text.as_deref() == Some("2.5 BK BU WH"))
        .expect("annotation placed")
        .id;
    let two_contacts = vec![q1[0].id.to_string(), q1[1].id.to_string()];

    // Cut 2 of 3 contacts without selecting the annotation -> toast names 2 wires leaving annotation on 103.
    done(&mut shell, "select.set", json!({"ids": two_contacts}));
    done(&mut shell, "edit.cut", json!({}));
    let toast = shell.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        toast.contains("2 wires leave a wire annotation that stays on page 103."),
        "English cut toast must mention wires leaving annotation: {toast}"
    );
    assert!(
        common::tables(&shell).items.iter().any(|i| i.id == marker),
        "annotation stays on page 103 with the third wire"
    );
    done(&mut shell, "edit.undo", json!({}));

    // Same cut in Dutch verifies the Dutch sentence verbatim.
    done(&mut shell, "view.language", json!({"value": "nl"}));
    done(&mut shell, "select.set", json!({"ids": two_contacts}));
    done(&mut shell, "edit.cut", json!({}));
    let nl_toast = shell.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        nl_toast.contains("2 draden verlaten een draadaanduiding die op pagina 103 blijft."),
        "Dutch cut toast must mention wires leaving annotation: {nl_toast}"
    );
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "view.language", json!({"value": "en"}));

    // With annotation selected too: Cut is refused cleanly.
    let mut with_marker = two_contacts.clone();
    with_marker.push(marker.to_string());
    done(&mut shell, "select.set", json!({"ids": with_marker}));
    let refused = shell.dispatch("edit.cut", &json!({}));
    assert!(
        matches!(refused, ew_viewmodel::shell::Outcome::Refused { .. }),
        "partial cut with annotation selected is refused: {refused:?}"
    );

    // Delete (not Cut) does not emit the cut annotation sentence.
    done(&mut shell, "select.set", json!({"ids": two_contacts}));
    done(&mut shell, "edit.delete_selection", json!({}));
    let del_toast = shell.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        !del_toast.contains("leave a wire annotation"),
        "Delete keeps its own toast: {del_toast}"
    );
    shell.shutdown();
}

/// Rules 1 (doc 06 §3.6 rows 22 & 24) through the window: cutting and pasting ONE symbol of a multi-symbol device
/// leaves every wire and tube at the device's other symbols intact (coil of -102Q1 on 102 same-page & new-page,
/// cylinder -201M1 + its 2 sensors on 201 to a second fluid page, bus symbols on 105 to a second bus page), and
/// cutting the last symbol of a single-symbol device (-102F1) still works as before; each Undoes cleanly.
#[test]
fn cut_and_paste_of_one_symbol_keeps_wires_at_other_symbols() {
    let tmp = Tmp::new("cut-one-symbol-keeps-others");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");

    let count_conns = |shell: &mut ew_viewmodel::shell::ShellModel, folio: &str| {
        done(shell, "pages.open", json!({"folio": folio}));
        common::tables(shell).connections.len()
    };

    // Baseline connection counts on 103, 104, 201.
    let conns_103 = count_conns(&mut shell, "103");
    let conns_104 = count_conns(&mut shell, "104");
    let conns_201 = count_conns(&mut shell, "201");
    done(&mut shell, "pages.open", json!({"folio": "102"}));

    // Find -102Q1's coil rep on 102 (has pin A1).
    done(&mut shell, "select.set", json!({"refs": ["tag:-102Q1"]}));
    let q1_dev = shell.selection().items[0].0;
    let t102 = common::tables(&shell);
    let coil_rep = t102
        .reps
        .iter()
        .find(|r| {
            r.device == Some(q1_dev)
                && t102
                    .cps
                    .iter()
                    .any(|cp| r.functions.contains(&cp.function) && cp.label.ends_with("A1"))
        })
        .expect("-102Q1 coil on 102")
        .id;

    // 1. Cut coil of -102Q1 on 102 and paste elsewhere on 102 (paste_clip + click).
    done(&mut shell, "select.set", json!({"ids": [coil_rep.to_string()]}));
    done(&mut shell, "edit.cut", json!({}));
    done(&mut shell, "edit.paste_clip", json!({}));
    done(
        &mut shell,
        "canvas.pointer",
        json!({"x_mm": 210.0, "y_mm": 120.0}),
    );
    done(&mut shell, "canvas.dwell", json!({"ms": 100}));
    done(&mut shell, "canvas.press", json!({"x_mm": 210.0, "y_mm": 120.0}));
    assert_eq!(
        count_conns(&mut shell, "103"),
        conns_103,
        "6 power wires at -102Q1 on 103 stay intact after same-page cut+paste of coil"
    );
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "edit.undo", json!({}));

    // 2. Cut coil of -102Q1 on 102 and paste on a new multi-line page -> 103 power wires intact, toast has no wires.
    done(
        &mut shell,
        "page.new",
        json!({"folio": "109", "type": "multi_line", "title": "Spare"}),
    );
    done(&mut shell, "pages.open", json!({"folio": "102"}));
    done(&mut shell, "select.set", json!({"ids": [coil_rep.to_string()]}));
    done(&mut shell, "edit.cut", json!({}));
    done(&mut shell, "pages.open", json!({"folio": "109"}));
    done(&mut shell, "edit.paste_in_place", json!({}));
    let toast = shell.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        toast.starts_with("Moved 1 symbol to page 109")
            && !toast.contains("wire")
            && !toast.contains("loses"),
        "toast must say Moved 1 symbol without wires: {toast}"
    );
    assert_eq!(
        count_conns(&mut shell, "103"),
        conns_103,
        "6 power wires at -102Q1 on 103 stay intact after cross-page cut+paste of coil"
    );
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "edit.undo", json!({}));

    // 3. Cut cylinder -201M1 + its 2 sensor marks on 201 and paste on a second fluid page -> 104 cable cores stay.
    done(
        &mut shell,
        "page.new",
        json!({"folio": "202", "type": "fluid", "title": "Fluid 2"}),
    );
    done(&mut shell, "pages.open", json!({"folio": "201"}));
    let mut fluid_ids = Vec::new();
    for tag in ["-201M1", "-201B1", "-201B2"] {
        done(&mut shell, "select.set", json!({"refs": [format!("tag:{tag}")]}));
        if let Some(dev) = shell.selection().items.first().map(|e| e.0) {
            for r in common::tables(&shell)
                .reps
                .iter()
                .filter(|r| r.device == Some(dev))
            {
                fluid_ids.push(r.id.to_string());
            }
        }
    }
    assert!(fluid_ids.len() >= 3, "cylinder + 2 sensors on 201: {fluid_ids:?}");
    done(&mut shell, "select.set", json!({"ids": fluid_ids}));
    done(&mut shell, "edit.cut", json!({}));
    done(&mut shell, "pages.open", json!({"folio": "202"}));
    done(&mut shell, "edit.paste_in_place", json!({}));
    assert_eq!(
        count_conns(&mut shell, "104"),
        conns_104,
        "all sensor cable cores on 104 stay intact after cut+paste on fluid page"
    );
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "edit.undo", json!({}));

    // 4. Cut bus symbols (-104A1, -201K1) on 105 and paste on a second bus page -> 104 wires & 201 tubes stay.
    done(
        &mut shell,
        "page.new",
        json!({"folio": "106", "type": "bus_topology", "title": "Bus 2"}),
    );
    done(&mut shell, "pages.open", json!({"folio": "105"}));
    let bus_ids: Vec<String> = common::tables(&shell)
        .reps
        .iter()
        .filter(|r| r.device.is_some())
        .map(|r| r.id.to_string())
        .collect();
    assert!(bus_ids.len() >= 2, "bus symbols on 105");
    done(&mut shell, "select.set", json!({"ids": bus_ids}));
    done(&mut shell, "edit.cut", json!({}));
    done(&mut shell, "pages.open", json!({"folio": "106"}));
    done(&mut shell, "edit.paste_in_place", json!({}));
    assert_eq!(count_conns(&mut shell, "104"), conns_104, "104 wires stay intact");
    assert_eq!(count_conns(&mut shell, "201"), conns_201, "201 tubes stay intact");
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "edit.undo", json!({}));

    // 5. Row 24: last symbol of a single-symbol device (-102F1) cut and pasted elsewhere on 102 (as row 15: the
    // cut removes the unplaced device and the paste makes it anew with its part; Undo restores the original device).
    done(&mut shell, "pages.open", json!({"folio": "102"}));
    done(&mut shell, "select.set", json!({"refs": ["tag:-102F1"]}));
    let f1_dev = shell.selection().items[0].0;
    let f1_rep = common::tables(&shell)
        .reps
        .iter()
        .find(|r| r.device == Some(f1_dev))
        .expect("-102F1 on 102")
        .id;
    let reps_102_before = common::tables(&shell).reps.len();
    done(&mut shell, "select.set", json!({"ids": [f1_rep.to_string()]}));
    done(&mut shell, "edit.cut", json!({}));
    assert_eq!(common::tables(&shell).reps.len(), reps_102_before - 1);
    done(&mut shell, "edit.paste_clip", json!({}));
    done(
        &mut shell,
        "canvas.pointer",
        json!({"x_mm": 210.0, "y_mm": 120.0}),
    );
    done(&mut shell, "canvas.dwell", json!({"ms": 100}));
    done(&mut shell, "canvas.press", json!({"x_mm": 210.0, "y_mm": 120.0}));
    assert_eq!(
        common::tables(&shell).reps.len(),
        reps_102_before,
        "pasted single-symbol device restored on 102"
    );
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "edit.undo", json!({}));
    assert!(
        common::tables(&shell)
            .reps
            .iter()
            .any(|r| r.device == Some(f1_dev)),
        "Undo restores original -102F1 device"
    );
    shell.shutdown();
}

/// Rule 2 (doc 06 §3.6 rows 25–27) through the window:
/// - Row 25: dragging the first wire's symbols past the third updates the annotation to "2.5 BU WH BK" while each
///   wire's own colour is unchanged; Undo restores.
/// - Row 26: Mirror (`tool.mirror_x`) flips two 3-pole symbols and their wires, updating the annotation to
///   "2.5 WH BU BK" while keeping the mark's place; Undo restores.
/// - Row 27 (level line): Annotate dragged right-to-left assigns colours in drag order and prints left-to-right
///   ("2.5 WH BU BK"); Undo restores.
/// - Row 27 (upright line): Annotate dragged downwards and dragged upwards across 3 horizontal wires assigns colours
///   in drag order and prints bottom-to-top ("2.5 WH BU BK" then "2.5 BK BU WH"); Undo restores.
#[test]
fn wire_annotation_prints_colours_in_current_wire_order() {
    let tmp = Tmp::new("annotation-wire-order");
    let mut shell = tmp.sample_in(Mode::Headless, true, "103");
    done(
        &mut shell,
        "page.new",
        json!({"folio": "108", "type": "multi_line", "title": "Order"}),
    );
    done(&mut shell, "pages.open", json!({"folio": "108"}));
    let p108 = common::tables(&shell).page;

    // Helper: place a 1-pole push-button at grid (gx, gy) on page 108 via command.run.
    let step: i64 = 2_645_833;
    let place_pb = |shell: &mut ew_viewmodel::shell::ShellModel,
                    gx: i64,
                    gy: i64|
     -> (ew_api::output::Uuid, ew_api::output::Uuid) {
        let before: std::collections::BTreeSet<_> = common::tables(shell).reps.iter().map(|r| r.id).collect();
        done(shell, "tool.place", json!({}));
        done(shell, "place.pick", json!({"part": "EW-GEN-PB-1"}));
        let sn = &shell.canvas().unwrap().page().snapper;
        let pt = sn.page_to_sheet((gx * step, gy * step));
        done(shell, "canvas.pointer", common::at(pt, json!({})));
        done(shell, "canvas.press", common::at(pt, json!({})));
        done(shell, "canvas.release", common::at(pt, json!({})));
        done(shell, "ui.dismiss", json!({}));
        let t = common::tables(shell);
        let rep = t
            .reps
            .iter()
            .find(|r| !before.contains(&r.id))
            .expect("placed rep");
        (rep.id, rep.functions[0])
    };
    let wire_between = |shell: &mut ew_viewmodel::shell::ShellModel,
                        f_top: ew_api::output::Uuid,
                        f_bot: ew_api::output::Uuid|
     -> ew_api::output::Uuid {
        let t = common::tables(shell);
        if let Some(existing) = t.connections.iter().find(|c| {
            let has = |f: ew_api::output::Uuid| {
                matches!(&c.a, ew_api::output::TableEnd::Cp { function, .. } if *function == f)
                    || matches!(&c.b, ew_api::output::TableEnd::Cp { function, .. } if *function == f)
            };
            has(f_top) && has(f_bot)
        }) {
            return existing.id;
        }
        let p_top = t
            .cps
            .iter()
            .find(|c| c.function == f_top && c.idx == 1)
            .expect("top pin")
            .at;
        let p_bot = t
            .cps
            .iter()
            .find(|c| c.function == f_bot && c.idx == 0)
            .expect("bot pin")
            .at;
        let before: std::collections::BTreeSet<_> = t.connections.iter().map(|c| c.id).collect();
        done(
            shell,
            "command.run",
            json!({
                "cmd": "connection.draw",
                "params": {
                    "page": p108.to_string(),
                    "a": {"cp": {"function": f_top.to_string(), "idx": 1}},
                    "b": {"cp": {"function": f_bot.to_string(), "idx": 0}},
                    "route": [[p_top.0, p_top.1], [p_bot.0, p_bot.1]],
                }
            }),
        );
        common::tables(shell)
            .connections
            .iter()
            .find(|c| !before.contains(&c.id))
            .expect("drawn wire")
            .id
    };

    // Build 3 parallel vertical wires at columns 20, 28, 36.
    let (r_t1, f_t1) = place_pb(&mut shell, 20, 14);
    let (r_b1, f_b1) = place_pb(&mut shell, 20, 32);
    let (_r_t2, f_t2) = place_pb(&mut shell, 28, 14);
    let (_r_b2, f_b2) = place_pb(&mut shell, 28, 32);
    let (_r_t3, f_t3) = place_pb(&mut shell, 36, 14);
    let (_r_b3, f_b3) = place_pb(&mut shell, 36, 32);
    let w1 = wire_between(&mut shell, f_t1, f_b1);
    let w2 = wire_between(&mut shell, f_t2, f_b2);
    let w3 = wire_between(&mut shell, f_t3, f_b3);

    // Helper: drag the Annotate tool from `from_page` to `to_page`, type fields, and finish.
    let annotate = |shell: &mut ew_viewmodel::shell::ShellModel,
                    from_p: (i64, i64),
                    to_p: (i64, i64),
                    csa: &str,
                    colours: &str| {
        done(shell, "tool.marker", json!({}));
        let sn = &shell.canvas().unwrap().page().snapper;
        let (a, b) = (sn.page_to_sheet(from_p), sn.page_to_sheet(to_p));
        done(shell, "canvas.pointer", common::at(a, json!({})));
        done(shell, "canvas.press", common::at(a, json!({})));
        done(shell, "canvas.pointer", common::at(b, json!({})));
        done(shell, "canvas.release", common::at(b, json!({})));
        done(shell, "marker.fields", json!({"csa": csa, "colours": colours}));
        done(shell, "tool.finish", json!({}));
        done(shell, "ui.dismiss", json!({}));
    };
    let marker_texts = |shell: &ew_viewmodel::shell::ShellModel| -> Vec<String> {
        common::tables(shell)
            .items
            .iter()
            .filter(|i| i.kind == "wire_marker")
            .filter_map(|i| i.text.clone())
            .collect()
    };
    let wire_colour = |shell: &mut ew_viewmodel::shell::ShellModel, cid: ew_api::output::Uuid| -> String {
        done(shell, "select.set", json!({"ids": [cid.to_string()]}));
        let sheet = shell.property_grid().sheet().expect("wire properties");
        sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.key == "connection/overrides.colour")
            .map(|r| match &r.value {
                ew_api::output::RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            })
            .unwrap_or_default()
    };

    // Row 27 (level line, right to left): rightmost wire gets BK, middle BU, leftmost WH; prints "2.5 WH BU BK".
    let y_cross = 23 * step;
    annotate(
        &mut shell,
        (40 * step, y_cross),
        (16 * step, y_cross),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(
        wire_colour(&mut shell, w3),
        "BK",
        "rightmost wire got first typed colour"
    );
    assert_eq!(
        wire_colour(&mut shell, w2),
        "BU",
        "middle wire got second typed colour"
    );
    assert_eq!(
        wire_colour(&mut shell, w1),
        "WH",
        "leftmost wire got third typed colour"
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 WH BU BK"],
        "level annotation drawn right-to-left still prints left-to-right"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert!(marker_texts(&shell).is_empty(), "undo removed annotation");

    // Row 25: annotate left-to-right ("2.5 BK BU WH"), then move first pair past third -> "2.5 BU WH BK".
    annotate(
        &mut shell,
        (16 * step, y_cross),
        (40 * step, y_cross),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"]);
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "rep.move", "params": {"reps": [r_t1.to_string(), r_b1.to_string()], "steps": [24, 0]}}),
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 BU WH BK"],
        "moving first wire past third updates annotation order"
    );
    assert_eq!(
        (
            wire_colour(&mut shell, w1),
            wire_colour(&mut shell, w2),
            wire_colour(&mut shell, w3)
        ),
        ("BK".into(), "BU".into(), "WH".into()),
        "each wire keeps its own colour"
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"], "undo restores order");
    done(&mut shell, "edit.undo", json!({}));

    // Row 26: Mirror on two 3-pole symbols wired with 3 vertical wires on page 108.
    let place_mcb3 = |shell: &mut ew_viewmodel::shell::ShellModel,
                      gx: i64,
                      gy: i64|
     -> (ew_api::output::Uuid, Vec<ew_api::output::Uuid>) {
        let before: std::collections::BTreeSet<_> = common::tables(shell).reps.iter().map(|r| r.id).collect();
        done(shell, "tool.place", json!({}));
        done(shell, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
        let sn = &shell.canvas().unwrap().page().snapper;
        let pt = sn.page_to_sheet((gx * step, gy * step));
        done(shell, "canvas.pointer", common::at(pt, json!({})));
        done(shell, "canvas.press", common::at(pt, json!({})));
        done(shell, "canvas.release", common::at(pt, json!({})));
        done(shell, "ui.dismiss", json!({}));
        let t = common::tables(shell);
        let rep = t
            .reps
            .iter()
            .find(|r| !before.contains(&r.id))
            .expect("placed 3-pole MCB");
        (rep.id, rep.functions.clone())
    };
    let (mcb_top, fns_top) = place_mcb3(&mut shell, 65, 14);
    let (mcb_bot, fns_bot) = place_mcb3(&mut shell, 65, 32);
    // Find the 3 bottom pins of `mcb_top` and the 3 top pins of `mcb_bot`, ordered left to right.
    let (top_pins, bot_pins) = {
        let t = common::tables(&shell);
        let mut tp: Vec<_> = t
            .cps
            .iter()
            .filter(|c| fns_top.contains(&c.function))
            .cloned()
            .collect();
        let max_ty = tp.iter().map(|c| c.at.1).max().unwrap();
        tp.retain(|c| c.at.1 == max_ty);
        tp.sort_by_key(|c| c.at.0);
        let mut bp: Vec<_> = t
            .cps
            .iter()
            .filter(|c| fns_bot.contains(&c.function))
            .cloned()
            .collect();
        let min_by = bp.iter().map(|c| c.at.1).min().unwrap();
        bp.retain(|c| c.at.1 == min_by);
        bp.sort_by_key(|c| c.at.0);
        (tp, bp)
    };
    assert_eq!(top_pins.len(), 3, "3 bottom pins on top 3-pole MCB");
    assert_eq!(bot_pins.len(), 3, "3 top pins on bottom 3-pole MCB");
    let mut xs = Vec::new();
    let mut y_mcb = 0i64;
    for i in 0..3 {
        let (a, b) = (&top_pins[i], &bot_pins[i]);
        let exists = common::tables(&shell).connections.iter().find(|c| {
            let matches_cp = |e: &ew_api::output::TableEnd, cp: &ew_api::output::TableCp| {
                matches!(e, ew_api::output::TableEnd::Cp { function, idx } if *function == cp.function && *idx == cp.idx)
            };
            (matches_cp(&c.a, a) && matches_cp(&c.b, b)) || (matches_cp(&c.a, b) && matches_cp(&c.b, a))
        }).map(|c| c.id);
        let cid = match exists {
            Some(id) => id,
            None => {
                let before: std::collections::BTreeSet<_> =
                    common::tables(&shell).connections.iter().map(|c| c.id).collect();
                done(
                    &mut shell,
                    "command.run",
                    json!({
                        "cmd": "connection.draw",
                        "params": {
                            "page": p108.to_string(),
                            "a": {"cp": {"function": a.function.to_string(), "idx": a.idx}},
                            "b": {"cp": {"function": b.function.to_string(), "idx": b.idx}},
                            "route": [[a.at.0, a.at.1], [b.at.0, b.at.1]],
                        }
                    }),
                );
                common::tables(&shell)
                    .connections
                    .iter()
                    .find(|c| !before.contains(&c.id))
                    .unwrap()
                    .id
            }
        };
        let t = common::tables(&shell);
        let poly = &t.connections.iter().find(|c| c.id == cid).unwrap().polyline;
        xs.push(poly[0].0);
        y_mcb = (poly[0].1 + poly[1].1) / 2;
    }
    let x_min = *xs.iter().min().unwrap();
    let x_max = *xs.iter().max().unwrap();
    annotate(
        &mut shell,
        (x_min - 2 * step, y_mcb),
        (x_max + 2 * step, y_mcb),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"]);
    let marker_at = |shell: &mut ew_viewmodel::shell::ShellModel| -> String {
        let mid = common::tables(shell)
            .items
            .iter()
            .find(|i| i.kind == "wire_marker")
            .unwrap()
            .id;
        done(shell, "select.set", json!({"ids": [mid.to_string()]}));
        let sheet = shell.property_grid().sheet().expect("marker properties");
        sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.key == "page_item/kind.wire_marker.at")
            .map(|r| match &r.value {
                ew_api::output::RowValue::One { text, .. } => text.clone(),
                _ => String::new(),
            })
            .unwrap_or_default()
    };
    let before_at = marker_at(&mut shell);
    done(
        &mut shell,
        "select.set",
        json!({"ids": [mcb_top.to_string(), mcb_bot.to_string()]}),
    );
    done(&mut shell, "tool.mirror_x", json!({}));
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 WH BU BK"],
        "Mirror flips the 3-pole symbols and their wires, so annotation prints WH BU BK"
    );
    assert_eq!(marker_at(&mut shell), before_at, "mark place unchanged by Mirror");
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(marker_texts(&shell), vec!["2.5 BK BU WH"], "undo restores Mirror");
    done(&mut shell, "edit.undo", json!({}));

    // Row 27 (upright line across 3 horizontal wires): build 3 horizontal wires at y = 50, 56, 62 steps,
    // staggered horizontally so vertical auto-connect does not link rows together.
    let mut h_wires = Vec::new();
    for (idx, row) in [50i64, 56, 62].into_iter().enumerate() {
        let off = idx as i64 * 2;
        let (_rl, fl) = place_pb(&mut shell, 12 + off, row);
        let (_rr, fr) = place_pb(&mut shell, 46 + off, row);
        let t = common::tables(&shell);
        let pl = t.cps.iter().find(|c| c.function == fl && c.idx == 1).unwrap().at;
        let pr = t.cps.iter().find(|c| c.function == fr && c.idx == 1).unwrap().at;
        let before: std::collections::BTreeSet<_> = t.connections.iter().map(|c| c.id).collect();
        done(
            &mut shell,
            "command.run",
            json!({
                "cmd": "connection.draw",
                "params": {
                    "page": p108.to_string(),
                    "a": {"cp": {"function": fl.to_string(), "idx": 1}},
                    "b": {"cp": {"function": fr.to_string(), "idx": 1}},
                    "route": [[pl.0, pl.1], [pr.0, pr.1]],
                }
            }),
        );
        let cid = common::tables(&shell)
            .connections
            .iter()
            .find(|c| !before.contains(&c.id))
            .unwrap()
            .id;
        h_wires.push((cid, pl.1));
    }
    let y_top = h_wires[0].1;
    let y_bot = h_wires[2].1;
    let x_cross = 31 * step;

    // Dragged downwards: top gets BK, mid BU, bottom WH; prints bottom-to-top "2.5 WH BU BK".
    annotate(
        &mut shell,
        (x_cross, y_top - 2 * step),
        (x_cross, y_bot + 2 * step),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[0].0),
        "BK",
        "top wire got BK on downward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[1].0),
        "BU",
        "middle wire got BU on downward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[2].0),
        "WH",
        "bottom wire got WH on downward drag"
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 WH BU BK"],
        "upright annotation dragged downwards prints bottom-to-top"
    );
    done(&mut shell, "edit.undo", json!({}));

    // Dragged upwards: bottom gets BK, mid BU, top WH; prints bottom-to-top "2.5 BK BU WH".
    annotate(
        &mut shell,
        (x_cross, y_bot + 2 * step),
        (x_cross, y_top - 2 * step),
        "2.5",
        "BK, BU, WH",
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[2].0),
        "BK",
        "bottom wire got BK on upward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[1].0),
        "BU",
        "middle wire got BU on upward drag"
    );
    assert_eq!(
        wire_colour(&mut shell, h_wires[0].0),
        "WH",
        "top wire got WH on upward drag"
    );
    assert_eq!(
        marker_texts(&shell),
        vec!["2.5 BK BU WH"],
        "upright annotation dragged upwards prints bottom-to-top"
    );
    done(&mut shell, "edit.undo", json!({}));

    shell.shutdown();
}
