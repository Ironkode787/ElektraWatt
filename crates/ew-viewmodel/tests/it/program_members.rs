// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The members of a record that the program itself writes or reads by name, and that its schema does not list (what an
//! importer keeps of its source, the company's members, the project's own settings), read in words in both languages
//! and never by the name they are stored by: the sample holds none of the importers' members, so each walk here makes
//! the records that hold them, by the command or the importer that writes them.

use std::path::Path;

use crate::common::Tmp;
use crate::props_explain::{Rows, rows_of_sheet, unexplained};
use crate::shell_on_temp_dirs::{STEM, ShellTmp, done, path};
use ew_viewmodel::ew_api::catalog::ImportInput;
use ew_viewmodel::ew_api::{eplan, import};
use ew_viewmodel::properties::row_label;
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

/// The sheet of every record of the open project, one record at a time, and the project's, into `rows`.
fn walk_every_record(s: &mut ShellModel, rows: &mut Rows) {
    done(s, "props.show", json!({"on": true}));
    done(s, "props.show_advanced", json!({"on": true}));
    let world = s.world_for_tests().expect("a project");
    let ids: Vec<String> = ew_commands::rows::model_lines(&world.model)
        .expect("every record has a JSON form")
        .into_iter()
        .filter_map(|(_, line)| serde_json::from_str::<serde_json::Value>(&line).ok())
        .filter_map(|v| v["id"].as_str().map(str::to_owned))
        .collect();
    for id in ids {
        done(s, "select.set", json!({ "ids": [id] }));
        if let Some(sheet) = s.properties().sheet() {
            rows_of_sheet(sheet, rows);
        }
    }
    done(s, "select.set", json!({"ids": []}));
    done(s, "props.project", json!({}));
    if let Some(sheet) = s.properties().sheet() {
        rows_of_sheet(sheet, rows);
    }
}

/// What the QElectroTech importer keeps of the repository's example (its title block, in the project's own row), read in
/// words, and the project's sheet and every other record's, each row with its explanation.
#[test]
fn what_the_qet_importer_keeps_reads_in_words() {
    let tmp = Tmp::new(STEM);
    let qet = tmp.0.join("lamp-circuit.qet");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/book/src/tutorials/files/lamp-circuit.qet"),
        &qet,
    )
    .unwrap();
    let dir = tmp.0.join("lamp.ew");
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    done(&mut shell, "file.import_qet_apply", json!({ "confirm": true }));
    let mut rows = Rows::default();
    walk_every_record(&mut shell, &mut rows);
    assert!(
        rows.seen
            .contains(&("project".to_owned(), "[qet.titleblock]".to_owned())),
        "the example's title block is kept: {:?}",
        rows.seen
            .iter()
            .filter(|(k, _)| k == "project")
            .collect::<Vec<_>>()
    );
    assert_eq!(
        rows.unworded,
        std::collections::BTreeSet::new(),
        "every label is a text"
    );
    assert_eq!(
        unexplained(&rows),
        Vec::<String>::new(),
        "every row has an explanation"
    );
    shell.shutdown();
}

/// What the EPLAN report import keeps on a device (its part and its structure), read in words, in both languages, each row
/// with its explanation.
#[test]
fn what_the_eplan_importer_keeps_reads_in_words() {
    let map = eplan::report_presets()
        .remove("devices-en")
        .expect("a shipped preset");
    let text = "Device tag;Part number;Description\n=P01+UC1-K1;LC1D09;Contactor\n";
    let input = ImportInput::new("devices.csv", text.as_bytes().to_vec()).unwrap();
    let batch = eplan::report_batch(&input, &map, "devices-en").unwrap();
    let session =
        import::session_from_batch(&batch, ew_viewmodel::ew_api::SessionOptions::default()).unwrap();
    let ids: Vec<ew_viewmodel::ew_api::output::Uuid> = batch
        .records
        .iter()
        .filter_map(|r| serde_json::to_value(r).ok())
        .filter(|v| v["$k"] == "device")
        .filter_map(|v| v["id"].as_str()?.parse().ok())
        .collect();
    assert!(!ids.is_empty(), "the batch has a device");
    let mut rows = Rows::default();
    for id in ids {
        rows_of_sheet(&session.property_sheet(&[id]), &mut rows);
    }
    for member in ["[eplan.part]", "[eplan.structure]"] {
        assert!(
            rows.seen.contains(&("device".to_owned(), member.to_owned())),
            "{member} in {:?}",
            rows.seen
        );
    }
    assert_eq!(
        rows.unworded,
        std::collections::BTreeSet::new(),
        "every label is a text"
    );
    assert_eq!(
        unexplained(&rows),
        Vec::<String>::new(),
        "every row has an explanation"
    );
}

/// The company's notice and logo are rows of the project's sheet, each by its words; the member that holds them is no
/// row of its own.
#[test]
fn the_company_member_is_rows_of_its_parts_and_no_row_of_its_own() {
    let tmp = Tmp::new("program-members-company");
    let mut s = tmp.sample_in(Mode::Headless, true, "902");
    let logo = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxMCIgaGVpZ2h0PSIxMCI+PHJlY3Qgd2lkdGg9IjEwIiBoZWlnaHQ9IjEwIi8+PC9zdmc+";
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.company.set", "params": {"notice": "Made by us", "logo": logo}}),
    );
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "props.project", json!({}));
    let sheet = s.properties().sheet().expect("the project's sheet").clone();
    let section = sheet
        .sections
        .iter()
        .find(|sec| sec.kind == "project")
        .expect("a project section");
    assert!(
        section.rows.iter().all(|r| r.path != "[ew.company]"),
        "the member is no row: {:?}",
        section.rows.iter().map(|r| &r.path).collect::<Vec<_>>()
    );
    let row = |path: &str| {
        section
            .rows
            .iter()
            .find(|r| r.path == path)
            .unwrap_or_else(|| panic!("the row {path}"))
    };
    let (notice, logo) = (row("[ew.company].notice"), row("[ew.company].logo"));
    assert_eq!(ew_viewmodel::properties::value_text(logo), "SVG");
    // The logo is read-only and says where a person chooses it; it stands with the company's name and notice.
    for (language, words, reason) in [
        (
            "en",
            ["Notice", "Company logo"],
            "changed with New company standard… (Project)",
        ),
        (
            "nl",
            ["Mededeling", "Bedrijfslogo"],
            "gewijzigd met Nieuwe bedrijfsstandaard… (Project)",
        ),
    ] {
        assert!(strings::set_locale(language));
        assert_eq!(
            [row_label(section, notice), row_label(section, logo)],
            words,
            "{language}"
        );
        assert_eq!(
            ew_viewmodel::properties::read_only_reason(&sheet, section, logo).as_deref(),
            Some(reason),
            "{language}"
        );
    }
    assert!(strings::set_locale("en"));
    assert_eq!(
        ew_viewmodel::properties::plan::place_of(&sheet, "project/[ew.company].logo"),
        Some(ew_viewmodel::properties::plan::Place::Key),
        "beside the company's name and notice, not under More"
    );
    let mut rows = Rows::default();
    rows_of_sheet(&sheet, &mut rows);
    assert_eq!(rows.unworded, std::collections::BTreeSet::new());
    assert_eq!(unexplained(&rows), Vec::<String>::new());
}

/// The project's default for wires, which the derivation reads and no setting of the window changes: a project file that
/// holds it shows it by its words, read-only, with the reason that says so and its explanation, in both languages.
#[test]
fn the_wire_default_a_file_holds_reads_in_words_and_says_why_it_is_read_only() {
    let tmp = Tmp::new("program-members-wire-default");
    tmp.open_sample(true).shutdown();
    let file = tmp.sample_copy().join("project.jsonl");
    let lines: Vec<String> = std::fs::read_to_string(&file)
        .unwrap()
        .lines()
        .map(|line| {
            let mut record: serde_json::Value = serde_json::from_str(line).unwrap();
            if record["$k"] == "project" {
                record["settings"]["wire_default"] = json!({"csa": "1.5"});
            }
            serde_json::to_string(&record).unwrap()
        })
        .collect();
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let mut s = tmp.open_sample(true);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "props.project", json!({}));
    let sheet = s.properties().sheet().expect("the project's sheet").clone();
    let section = sheet
        .sections
        .iter()
        .find(|sec| sec.kind == "project")
        .expect("a project section");
    let row = section
        .rows
        .iter()
        .find(|r| r.path == "settings.wire_default")
        .expect("the row of the member the file holds");
    assert!(!row.route.is_editable(), "no setting changes it");
    for (language, label, reason) in [
        (
            "en",
            "Wire default",
            "the project file holds it; no setting of the window changes it yet",
        ),
        (
            "nl",
            "Standaard draadeigenschappen",
            "het projectbestand bevat het; het venster heeft er nog geen instelling voor",
        ),
    ] {
        assert!(strings::set_locale(language));
        assert_eq!(row_label(section, row), label, "{language}");
        assert_eq!(
            ew_viewmodel::properties::read_only_reason(&sheet, section, row).as_deref(),
            Some(reason),
            "{language}"
        );
    }
    assert!(strings::set_locale("en"));
    assert_eq!(
        strings::field_helps("project", "settings.wire_default").len(),
        2,
        "its explanation in both languages"
    );
    s.shutdown();
}
