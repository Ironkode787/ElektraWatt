// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project properties and the title block speak one vocabulary: a row of the project that a cell of the
//! sample's title block prints is named as that cell, in en-GB and in nl-NL. The job's rows are named as New project
//! asks them (the cell keeps its printed word), and Title block fields… says which cell prints each.

use crate::common::{Tmp, done};
use ew_viewmodel::properties::row_label;
use ew_viewmodel::shell::{Dialog, ShellModel};
use ew_viewmodel::{key, strings};
use serde_json::json;

/// The label of the project's row `key` in the sheet on show.
fn label_of(s: &ShellModel, key: &str) -> String {
    let sheet = s.property_grid().sheet().expect("the project's sheet");
    sheet
        .sections
        .iter()
        .find_map(|section| {
            let row = section.rows.iter().find(|r| r.key == key)?;
            Some(row_label(section, row))
        })
        .unwrap_or_else(|| panic!("{key} is a row of the project"))
}

#[test]
fn the_project_rows_a_cell_prints_are_named_as_the_cell() {
    let tmp = Tmp::new("titleblock-words");
    let mut s = tmp.open_sample(true);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    // The title-block path each cell prints, the project's row that feeds it, and the cell's Dutch label in the
    // shipped title block (the sample prints in English, so Title block fields… names its cells in English).
    let fed = [
        ("project.edited", "project/master.edited", "Opgeslagen"),
        (
            "revision.current.author.name",
            "project/people.author",
            "Getekend",
        ),
    ];
    // The job's rows: the path, the row, the English cell that prints it, the row's words in en-GB and nl-NL (New
    // project's fields).
    let job = [
        (
            "project.reference",
            "project/master.project_ref",
            "Project",
            "Job number",
            "Opdrachtnummer",
        ),
        (
            "project.drawing_id",
            "project/master.drawing_id",
            "Drawing",
            "Drawing number",
            "Tekeningnummer",
        ),
        (
            "project.object",
            "project/master.object_id",
            "Object",
            "Name on the drawings",
            "Naam op de tekeningen",
        ),
    ];
    done(&mut s, "props.project", json!({}));
    let rows: Vec<String> = fed.iter().map(|(_, key, _)| label_of(&s, key)).collect();
    for (_, key, _, english, _) in job {
        assert_eq!(label_of(&s, key), english, "{key}");
    }
    done(&mut s, "page.title_block", json!({}));
    let Some(Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("the form: {:?}", s.dialog())
    };
    let cells = fed
        .iter()
        .zip(rows)
        .map(|((path, key, _), label)| (*path, *key, label))
        .chain(
            job.iter()
                .map(|(path, key, cell, ..)| (*path, *key, (*cell).to_owned())),
        );
    for (path, key, label) in cells {
        let cell = strings::format(key!("titleblock-prints-in"), &[&label]);
        let note = s.form_note(&form, path).unwrap_or_default();
        assert!(
            note.contains(&cell),
            "{key}: {label:?} is not the cell of {note:?}"
        );
    }
    let _ = s.dispatch("ui.dismiss", &json!({}));
    assert!(strings::set_locale("nl"));
    done(&mut s, "props.project", json!({}));
    for (key, dutch) in (fed.iter().map(|(_, key, dutch)| (*key, *dutch)))
        .chain(job.iter().map(|(_, key, .., dutch)| (*key, *dutch)))
    {
        assert_eq!(label_of(&s, key), dutch, "{key}");
    }
    assert!(strings::set_locale("en"));
}

/// Free revision labels ("Draft") are accepted by the title block popover, by the revision's label field in
/// Properties, and by the company-standard wizard; a formatted label that goes backwards is still refused.
#[test]
fn free_revision_label_works_in_popover_properties_and_wizard() {
    let tmp = Tmp::new("free-rev-routes");
    // 1. Wizard accepts "Draft" and sets it on the company standard.
    let mut w = tmp.open_sample(false);
    done(&mut w, "file.close", json!({}));
    done(&mut w, "tools.company_standard", json!({}));
    done(
        &mut w,
        "wizard.set",
        json!({"field": "first_revision", "value": "Draft"}),
    );
    assert_eq!(w.wizard().expect("wizard").draft().get("first_revision"), "Draft");
    done(&mut w, "wizard.cancel", json!({"answer": "discard"}));

    // 2. Title block popover and Properties field on a writable copy of the sample.
    let mut s = tmp.open_sample(true);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    // First, rename the sample's open V1.0 to "Draft" via the title block popover.
    done(
        &mut s,
        "page.title_block",
        json!({"revision.current.label": "Draft"}),
    );
    assert_eq!(s.open_revision_label().as_deref(), Some("Draft"));

    // Rename back to V2.0 and add historic released V1.0, then test Properties field and popover refusals.
    done(
        &mut s,
        "page.title_block",
        json!({"revision.current.label": "V2.0"}),
    );
    done(
        &mut s,
        "command.run",
        json!({"cmd": "revision.create", "params": {"label": "V1.0", "state": "released"}}),
    );
    // Title block popover accepts "Draft" and refuses backwards formatted "V0.5".
    done(
        &mut s,
        "page.title_block",
        json!({"revision.current.label": "Draft"}),
    );
    assert_eq!(s.open_revision_label().as_deref(), Some("Draft"));
    let out = s.dispatch("page.title_block", &json!({"revision.current.label": "V0.5"}));
    assert!(
        matches!(out, ew_viewmodel::shell::Outcome::Failed { ref message } if message.contains("does not come after revision V1.0")),
        "popover should refuse backwards formatted label: {out:?}"
    );

    // Properties field (`props.set` on revision/label) accepts "Review" and refuses backwards "V0.5".
    let rev_file = s.project_folder().expect("folder").join("revisions.jsonl");
    let open_id: String = std::fs::read_to_string(&rev_file)
        .expect("revisions.jsonl")
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|v| v["state"] == "open")
        .and_then(|v| v["id"].as_str().map(str::to_owned))
        .expect("open revision id");
    done(&mut s, "select.set", json!({"ids": [open_id]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "revision/label", "value": "Review"}),
    );
    assert_eq!(s.open_revision_label().as_deref(), Some("Review"));
    let out = s.dispatch("props.set", &json!({"row": "revision/label", "value": "V0.5"}));
    assert!(
        matches!(out, ew_viewmodel::shell::Outcome::Failed { ref message } if message.contains("does not come after revision V1.0")),
        "properties field should refuse backwards formatted label: {out:?}"
    );
}

/// FT-3094: setting a notice that overflows the title block later via `project.company.set` surfaces the exact
/// same warning sentence as the company-standard wizard, while a 190-character notice fits cleanly.
#[test]
fn company_notice_overflow_surfaces_warning_when_set_later() {
    let tmp = Tmp::new("notice-cut-later");
    let mut s = tmp.open_sample(true);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    let notice_190 = "All rights reserved by Northwind Controls Ltd. This technical drawing remains our sole property and must not be copied, modified, or disclosed to third parties without prior written consent.";
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.company.set", "params": {"notice": notice_190}}),
    );
    assert!(
        !s.notifications().visible().iter().any(|n| n
            .text
            .contains("The notice does not fit its place in the title block.")),
        "190-character notice should not trigger overflow warning: {:?}",
        s.notifications().visible()
    );
    let too_long = format!(
        "{notice_190} Any unauthorized reproduction, distribution, or commercial exploitation in whole or in part is strictly prohibited and subject to legal action."
    );
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.company.set", "params": {"notice": too_long}}),
    );
    assert!(
        s.notifications().visible().iter().any(|n| n.text.contains(
            "The notice does not fit its place in the title block. Shorten it or set a smaller text height."
        )),
        "too-long notice should surface overflow warning: {:?}",
        s.notifications().visible()
    );
}
