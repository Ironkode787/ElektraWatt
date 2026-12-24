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
