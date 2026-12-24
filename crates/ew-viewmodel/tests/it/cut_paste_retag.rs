// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cut and a paste on another page are a move (doc 06 Â§3.6): the sample's strip -X1021, its terminals cut on folio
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

/// Major A through the window's Move to pageâ€¦ action: selecting -103F1, -102Q1 and an annotation across their three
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
