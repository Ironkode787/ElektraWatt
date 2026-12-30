// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! File ▸ Import… of EPLAN data in the window (doc 14 §5, §13), at 1920 × 1080: an EDZ shows the Data Portal
//! terms notice once per session, then its parts stand in Parts as a set (doc 07 §5.9); the update of the project's
//! part copy is offered there and previews the changed fields on the card; Save writes My parts; a report
//! spreadsheet offers the mappings that fit its headers and makes a new project. Not here: that the terms notice cannot
//! be skipped (`ew-viewmodel`'s `start/eplan_import.rs`).

use crate::support;
use ew_viewmodel::shell::start::dialogs::StartDialog;

use egui_kittest::kittest::Queryable;
use ew_ui::app::Pick;
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Dialog, EplanStep, Mode, Outcome, Screen, ShellModel};
use serde_json::json;
use std::path::Path;
use support::{Scripted, Tmp, harness_with, settle, wait_for_page};

const EDZ: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ew-import-eplan/tests/fixtures/synthetic-psu-7z.edz"
);

fn open_sample(tmp: &Tmp, files: &[&std::path::Path]) -> egui_kittest::Harness<'static, ew_ui::app::App> {
    let picks = files.iter().map(|f| Pick::Path((*f).to_path_buf()));
    open_sample_picking(tmp, picks.collect())
}

/// The sample open in the window, whose file dialogs answer with `picks` in turn.
fn open_sample_picking(tmp: &Tmp, picks: Vec<Pick>) -> egui_kittest::Harness<'static, ew_ui::app::App> {
    let platform = Scripted::default();
    platform.answers.borrow_mut().extend(picks);
    let tiers = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let config = tmp.config().with_libraries(Some(tiers));
    let mut shell = ShellModel::new(Mode::Gui, config);
    let project = tmp.sample("proj.ew");
    assert_eq!(
        shell.dispatch("file.open", &json!({"dir": project.to_string_lossy()})),
        Outcome::Done
    );
    let mut h = harness_with(shell, platform, None);
    settle(&mut h);
    wait_for_page(&mut h);
    h
}

fn import_menu(h: &mut egui_kittest::Harness<'static, ew_ui::app::App>) {
    support::open_menu(h, &["File"]);
    settle(h);
    h.get_by_label("Import…").click();
    support::finish_jobs(h);
    settle(h);
}

#[test]
fn an_edz_asks_the_terms_once_then_its_set_updates_the_part_copy_and_fills_my_parts() {
    let tmp = Tmp::new();
    let edz = tmp.0.join("psu.edz");
    std::fs::copy(EDZ, &edz).unwrap();
    let mut h = open_sample(&tmp, &[&edz, &edz, &edz]);
    // The sample holds no copy of the EDZ's part: the test tables' row gives it one whose fields the EDZ changes.
    support::import_parts(&mut h, &tmp, &[support::table_part("2904602")]);

    import_menu(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::ImportEplan {
            step: EplanStep::Terms,
            ..
        })
    ));
    h.get_by_label_contains("restrict the data");
    support::assert_accessible(&h);
    h.get_by_label("Continue").click();
    support::finish_jobs(&mut h);
    settle(&mut h);
    // The notice closes; the file's part stands in Parts as a set; the project's copy of it is offered its update.
    assert!(h.state().shell().dialog().is_none());
    assert_eq!(h.state().shell().screen(), Screen::Parts);
    assert_eq!(
        h.state().shell().import_set().and_then(|s| s.copies),
        Some((1, 1))
    );
    h.get_by_label_contains("This project has copies of 1 of these parts");
    support::assert_accessible(&h);
    h.get_by_label("Update them…").click();
    settle(&mut h);
    assert!(
        h.state().shell().property_grid().card().is_some(),
        "the card of the update lists the changed fields"
    );
    support::dispatch(&mut h, "preview.cancel", json!({}));
    // The part is only in this project: its row is refused with the way, which makes it his, so that it stays one part.
    h.get_by_label_contains("Row 2 cannot be imported: only in this project. Keep it in My parts first");
    support::dispatch(&mut h, "parts.open", json!({"part": "2904602"}));
    support::dispatch(&mut h, "parts.keep", json!({}));
    settle(&mut h);
    import_menu(&mut h);
    h.get_by_label("Save 1 to My parts").click();
    settle(&mut h);
    let toast = h.state().shell().toast().map(|t| t.text.clone());
    assert_eq!(
        toast.as_deref(),
        Some("psu.edz saved to My parts: 0 new, 1 changed.")
    );
    assert!(
        tmp.0
            .join("data")
            .join("libraries")
            .join("user-parts.ewlib")
            .is_dir()
    );

    // The notice is shown once per session: a further import shows the set at once.
    import_menu(&mut h);
    assert!(h.state().shell().dialog().is_none());
    assert!(h.state().shell().import_set().is_some());
}

/// Import… in Parts takes several files at once: one terms notice for them all, then one set whose What was read names
/// the file of a line about one and counts what the files hold.
#[test]
fn several_files_picked_in_parts_come_into_one_set() {
    let tmp = Tmp::new();
    let files = [tmp.0.join("one.edz"), tmp.0.join("two.edz")];
    for file in &files {
        std::fs::copy(EDZ, file).unwrap();
    }
    let mut h = open_sample_picking(&tmp, vec![Pick::Paths(files.to_vec())]);
    support::dispatch(&mut h, "parts.open", json!({}));
    support::dispatch(&mut h, "parts.import", json!({}));
    support::finish_jobs(&mut h);
    settle(&mut h);
    h.get_by_label_contains("restrict the data");
    h.get_by_label("Continue").click();
    support::finish_jobs(&mut h);
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    h.get_by_label("2 files");
    h.get_by_label_contains("two.edz, 2904602, repeats the one in one.edz.");
    h.get_by_label("Files read: 2. Parts in them: 2. Repeats of a part read before: 1.");
    support::assert_accessible(&h);
}

/// A report whose headers fit a shipped mapping offers it; Import as terminal diagram makes a new project without
/// pages, and the window's tool strip does not show Select enabled there.
#[test]
fn a_report_that_fits_a_mapping_becomes_a_new_project_and_a_pageless_project_judges_clean() {
    let tmp = Tmp::new();
    let report = tmp.0.join("klemmen.csv");
    std::fs::write(
        &report,
        "Terminal strip,Terminal,Level,Part number\n-X1,1,1,\n-X1,2,1,\n-X1,2,2,\n",
    )
    .unwrap();
    let dir = tmp.0.join("report.ew");
    let mut h = open_sample(&tmp, &[&report]);
    import_menu(&mut h);
    let Some(Dialog::ImportEplan {
        step: EplanStep::Report { fits, .. },
        ..
    }) = h.state().shell().dialog().cloned()
    else {
        panic!("the report step: {:?}", h.state().shell().dialog());
    };
    assert_eq!(
        fits.len(),
        1,
        "only the English terminal diagram fits these headers"
    );
    h.get_by_label_contains("is an EPLAN report");
    support::assert_accessible(&h);
    support::dispatch(&mut h, "ui.dismiss", json!({}));
    let outcome = h.state_mut().shell_mut().dispatch(
        "file.import_eplan",
        &json!({"file": report.to_string_lossy(), "how": "report", "preset": fits[0].0,
                "dir": dir.to_string_lossy(), "discard": true}),
    );
    assert_eq!(outcome, Outcome::Done);
    // The new project has no page: every enabled button is judged, Select among them.
    support::finish_jobs(&mut h);
    assert!(dir.join("manifest.json").is_file());
    let toast = h.state().shell().toast().map(|t| t.text.clone());
    assert!(
        toast
            .as_deref()
            .is_some_and(|t| t.starts_with("Imported klemmen.csv as a new project: 3 devices, ")),
        "{toast:?}"
    );
}

/// A second Import… in Parts over a table whose columns were mapped by hand: it replaced the set without a word. It asks
/// Back's question; Stay keeps the parts and the mapping, Discard goes on to the file that was chosen.
#[test]
fn a_second_import_in_parts_asks_about_the_set_it_replaces() {
    let tmp = Tmp::new();
    let files: Vec<_> = ["own.csv", "own2.csv", "own2.csv"]
        .iter()
        .map(|name| {
            let path = tmp.0.join(name);
            std::fs::write(&path, "Artikel;Bestelcode\nP-1;OC-1\nP-2;OC-2\n").unwrap();
            path
        })
        .collect();
    let files: Vec<&Path> = files.iter().map(std::path::PathBuf::as_path).collect();
    let mut h = open_sample(&tmp, &files);
    support::dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    let import = |h: &mut egui_kittest::Harness<'static, ew_ui::app::App>| {
        h.get_by_label("Import").click();
        support::finish_jobs(h);
        settle(h);
    };
    import(&mut h);
    let column = json!({"column": "Bestelcode", "member": "order_number"});
    support::dispatch(&mut h, "parts.map", column);
    settle(&mut h);
    let mapped = h.state().shell().import_set().cloned().expect("the set");
    let question = "Save the parts of own.csv to My parts?";
    import(&mut h);
    assert!(h.query_by_label(question).is_some(), "it asks");
    support::assert_accessible(&h);
    h.get_by_label("Stay").click();
    settle(&mut h);
    assert!(h.query_by_label(question).is_none());
    assert_eq!(h.state().shell().import_set(), Some(&mapped), "set and mapping");
    import(&mut h);
    // The question's, over the one of the bar.
    h.get_all_by_label("Discard").last().expect("Discard").click();
    settle(&mut h);
    let now = h.state().shell().import_set().map(|s| s.file.clone());
    assert_eq!(now.as_deref(), Some("own2.csv"), "it goes on");
}

/// One File ▸ Import… takes every file and goes on by what the file is: a drawing to its dialog, an EDZ to
/// the terms, a parts XML and a parts table to their sets in Parts, a report to its mappings; the menus hold no
/// separate entry for any of them.
#[test]
fn one_import_goes_on_by_what_the_file_is() {
    let tmp = Tmp::new();
    let dxf = tmp.0.join("plan.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nENTITIES\n0\nEOF\n").unwrap();
    let edz = tmp.0.join("psu.edz");
    std::fs::copy(EDZ, &edz).unwrap();
    let xml = tmp.0.join("parts.xml");
    std::fs::write(
        &xml,
        "<partsmanagement><part P_ARTICLE_PARTNR=\"X1\" P_ARTICLE_MANUFACTURER=\"Acme\"/></partsmanagement>",
    )
    .unwrap();
    let parts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tables/parts.csv");
    let report = tmp.0.join("report.csv");
    std::fs::write(&report, "Terminal strip,Terminal\n-X1,1\n").unwrap();
    let mut h = open_sample(&tmp, &[&dxf, &edz, &xml, &parts, &report]);
    import_menu(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::Start(StartDialog::ImportDrawing { .. }))
    ));
    support::dispatch(&mut h, "ui.dismiss", json!({}));
    import_menu(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::ImportEplan {
            step: EplanStep::Terms,
            ..
        })
    ));
    support::dispatch(&mut h, "ui.dismiss", json!({}));
    import_menu(&mut h);
    assert!(
        h.state().shell().import_set().is_some_and(|s| s.map.is_none()),
        "a parts XML: its set in Parts"
    );
    support::dispatch(&mut h, "parts.back", json!({}));
    settle(&mut h);
    let asks = h.query_by_label_contains("The imported parts are not saved yet.");
    assert!(asks.is_some(), "Back asks for the set");
    let mapped = h.query_by_label_contains("column mapping");
    assert!(mapped.is_none(), "which has no columns");
    support::dispatch(&mut h, "view.language", json!({"value": "nl"}));
    settle(&mut h);
    assert!(
        h.query_by_label_contains("De geïmporteerde artikelen zijn nog niet opgeslagen.")
            .is_some(),
        "Dutch leave wording without 'uit het bestand'"
    );
    support::dispatch(&mut h, "view.language", json!({"value": "en"}));
    settle(&mut h);
    support::dispatch(&mut h, "ui.dismiss", json!({}));
    support::dispatch(&mut h, "parts.discard", json!({}));
    import_menu(&mut h);
    assert!(
        h.state().shell().import_set().is_some_and(|s| s.map.is_some()),
        "a parts table: its set, which column is what first"
    );
    support::dispatch(&mut h, "parts.back", json!({}));
    settle(&mut h);
    assert!(
        h.query_by_label_contains(
            "The imported parts are not saved yet. If you leave without saving, the parts and the column mapping are lost."
        )
        .is_some(),
        "Back asks for the mapped set with the new wording"
    );
    support::dispatch(&mut h, "parts.back", json!({"discard": true}));
    settle(&mut h);
    import_menu(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::ImportEplan {
            step: EplanStep::Report { .. },
            ..
        })
    ));
    // The separate entries are in no menu.
    support::dispatch(&mut h, "ui.dismiss", json!({}));
    for menu in [["File"], ["Project"]] {
        support::open_menu(&mut h, &menu);
        settle(&mut h);
        for gone in [
            "Parts table…",
            "Import drawing…",
            "Import EPLAN data…",
            "Import QElectroTech project…",
        ] {
            assert!(h.query_by_label(gone).is_none(), "{gone} in {menu:?}");
        }
        support::dispatch(&mut h, "ui.dismiss", json!({}));
    }
}

/// A report that fits no mapping is mapped column by column; Import saves the mapping and makes the project;
/// the next file of the report scheme finds the saved mapping and offers it first.
#[test]
fn the_column_mapper_maps_a_report_and_saves_the_mapping_for_the_next_file() {
    let tmp = Tmp::new();
    let one = tmp.0.join("a").join("klemmen.csv");
    let two = tmp.0.join("b").join("klemmen.csv");
    for f in [&one, &two] {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, "Title row\nLeiste;Klemme;Stufe\n-X1;1;1\n-X1;2;1\n").unwrap();
    }
    let mut h = open_sample(&tmp, &[&one, &two]);
    import_menu(&mut h);
    let Some(Dialog::ImportEplan {
        step: EplanStep::Report { fits, .. },
        ..
    }) = h.state().shell().dialog().cloned()
    else {
        panic!("the report step");
    };
    assert!(fits.is_empty(), "nothing fits these headers");
    h.get_by_label("Map the columns…").click();
    settle(&mut h);
    let map = h.state().shell().parts_map().expect("the mapping step");
    assert_eq!(
        map.columns.iter().map(|c| c.header.as_str()).collect::<Vec<_>>(),
        ["Leiste", "Klemme", "Stufe"],
        "the header row is found below the title"
    );
    assert!(!map.can_import(), "no column is mapped yet");
    h.get_by_label_contains("Choose what each column of klemmen.csv is");
    support::assert_accessible(&h);
    for (column, member) in [("Leiste", "strip"), ("Klemme", "designation"), ("Stufe", "level")] {
        support::dispatch(&mut h, "parts.map", json!({"column": column, "member": member}));
    }
    settle(&mut h);
    assert!(h.state().shell().parts_map().unwrap().can_import());
    let dir = tmp.0.join("mapped.ew");
    support::dispatch(
        &mut h,
        "parts.map_import",
        json!({"dir": dir.to_string_lossy(), "discard": true}),
    );
    support::finish_jobs(&mut h);
    assert!(dir.join("manifest.json").is_file());
    assert!(h.state().shell().parts_map().is_none());
    assert!(
        tmp.0
            .join("config")
            .join("imports")
            .join("eplan-report-klemmen.toml")
            .is_file()
    );
    // The next file of the scheme: the saved mapping is offered first.
    import_menu(&mut h);
    let Some(Dialog::ImportEplan {
        step: EplanStep::Report { fits, saved },
        ..
    }) = h.state().shell().dialog().cloned()
    else {
        panic!("the report step again: {:?}", h.state().shell().dialog());
    };
    assert!(saved && fits.len() == 1, "{fits:?}");
    h.get_by_label("Import as terminal diagram, with your saved mapping");
    support::assert_accessible(&h);
}
