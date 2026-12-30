// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EPLAN parts files through the doors of Parts (doc 07 §3.6, doc 14 §5) on a writable copy of the sample: the Data
//! Portal terms notice cannot be skipped, whichever door; past it the file's parts stand in Parts as a set against My
//! parts, and Save writes them there. A macro file opens in the drawing. Not here: the window's steps (`ew-ui`'s
//! `eplan_import.rs`).

use crate::common::{SAMPLE, Tmp, copy_dir, done, library_tiers};

use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, EplanStep, Mode, ShellModel};
use ew_viewmodel::{key, strings};
use serde_json::json;
use std::path::Path;

const EDZ: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ew-import-eplan/tests/fixtures/synthetic-psu-7z.edz"
);

/// The sample's copy open in the window, its person's user folder under `tmp`.
fn on_sample(tmp: &Tmp) -> ShellModel {
    let config = tmp.config().with_libraries(Some(library_tiers(&tmp.0)));
    let mut s = ShellModel::new(Mode::Gui, config);
    let project = tmp.sample_copy();
    copy_dir(Path::new(SAMPLE), &project);
    done(&mut s, "file.open", json!({"dir": project.to_string_lossy()}));
    s
}

/// What was read of the set that stands, a line each.
fn read_lines(s: &ShellModel) -> Vec<String> {
    let shown = s.import_set().expect("the set");
    shown.read_lines().iter().map(|l| l.text.clone()).collect()
}

/// The terms notice cannot be skipped: an EDZ under another name stops at the notice through File ▸ Import… and through
/// Import… of Parts, and nothing is written.
#[test]
fn an_edz_under_another_name_stops_at_the_terms_through_either_door() {
    let tmp = Tmp::new("eplan-terms");
    let disguised = tmp.0.join("psu.xml");
    std::fs::copy(EDZ, &disguised).unwrap();
    let mut s = on_sample(&tmp);
    let file = disguised.to_string_lossy().into_owned();
    for (action, params) in [
        ("file.import_eplan", json!({ "file": file })),
        ("parts.import", json!({ "path": file })),
    ] {
        done(&mut s, action, params);
        // The file is read as a job: its end opens the notice.
        s.wait_jobs();
        assert!(
            matches!(
                s.dialog(),
                Some(Dialog::ImportEplan {
                    step: EplanStep::Terms,
                    ..
                })
            ),
            "{action}: {:?}",
            s.dialog()
        );
        done(&mut s, "ui.dismiss", json!({}));
    }
    assert!(s.import_set().is_none(), "no set before the notice");
    assert!(
        !tmp.0
            .join("data")
            .join("libraries")
            .join("user-parts.ewlib")
            .exists()
    );
    // The notice's Continue closes it, and the file's set stands in Parts.
    done(&mut s, "file.import_eplan", json!({ "file": file }));
    s.wait_jobs();
    done(
        &mut s,
        "file.import_eplan",
        json!({ "file": file, "terms": true }),
    );
    s.wait_jobs();
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
    assert!(s.import_set().is_some());
    s.shutdown();
}

/// A report import that found something leaves the person with it: the toast counts the findings, and the new project
/// opens on its migration report, as a QElectroTech project does. The wire of a PEN terminal comes in black, so the
/// finding is what tells of it.
#[test]
fn a_report_with_findings_opens_on_them() {
    let tmp = Tmp::new("eplan-report-findings");
    let list = tmp.0.join("wires.csv");
    std::fs::write(&list, "Source;Target\n-X1:PEN;-X2:2\n").unwrap();
    let mut s = ShellModel::new(Mode::Gui, tmp.config());
    for (locale, toast, finding) in [
        (
            "en",
            "Imported wires.csv as a new project: 4 devices, ",
            "“-X1:PEN” comes in as an ordinary terminal. Give its potential the type PEN.",
        ),
        (
            "nl",
            "wires.csv geïmporteerd als nieuw project: 4 apparaten, ",
            "“-X1:PEN” komt binnen als gewone klem. Geef de potentiaal ervan het type PEN.",
        ),
    ] {
        assert!(strings::set_locale(locale));
        done(
            &mut s,
            "file.import_eplan",
            json!({"file": list.to_string_lossy(), "how": "report", "preset": "connections-en",
                   "dir": tmp.0.join(locale).to_string_lossy(), "discard": true}),
        );
        s.wait_jobs();
        let said = s.toast().map(|t| t.text.clone()).unwrap_or_default();
        assert!(said.starts_with(toast), "{said}");
        assert!(s.messages_shows_migration(), "{locale}: the report is open");
        let table = s
            .nav(NavKind::Messages)
            .and_then(|n| n.table())
            .expect("the Messages table");
        let row = table
            .nodes
            .iter()
            .find(|n| n.cells.iter().any(|c| c.contains(finding)));
        let key = row
            .unwrap_or_else(|| panic!("{locale}: {:?}", table.nodes))
            .key
            .clone();
        // What the import found goes before the lines the project's terminals have, one each.
        let first = table.nodes.iter().find(|n| n.key.contains("rule:"));
        assert!(first.is_some_and(|n| n.key.contains("rule:EW-IMP-")), "{first:?}");
        // The project has no pages, and the finding is chosen all the same, for its details beside the list.
        done(
            &mut s,
            "navigator.select",
            json!({"kind": "messages", "keys": [key]}),
        );
    }
    assert!(strings::set_locale("en"));
    s.shutdown();
}

/// The project's copy of the file's part is offered its update from the set (FR-PRT-014): the update's card lists what
/// changes before anything does.
#[test]
fn the_project_s_copy_of_an_edz_s_part_is_updated_from_its_set() {
    let tmp = Tmp::new("eplan-update");
    let mut s = on_sample(&tmp);
    // The sample holds no copy of the EDZ's part: the test tables' row gives it one whose fields the EDZ changes.
    let table = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tables/parts.csv"),
    )
    .unwrap();
    let row = table
        .lines()
        .find(|l| l.contains("2904602"))
        .expect("the test tables' row");
    crate::common::import_parts(&mut s, &tmp, &format!("{row}\n"));
    done(&mut s, "parts.import", json!({"path": EDZ, "terms": true}));
    s.wait_jobs();
    assert_eq!(s.import_set().and_then(|i| i.copies), Some((1, 1)));
    done(&mut s, "parts.import", json!({"update": true}));
    assert!(s.property_grid().card().is_some(), "the update's card");
    // The card counts the one copy it updates wherever it counts (its summary, its Changes list, the status bar), as
    // the sentence after Apply does, never the records of its difference.
    assert_eq!(s.preview_summary().as_deref(), Some("1 library item"));
    assert_eq!(s.preview_pane().entities().len(), 1);
    assert_eq!(
        ew_viewmodel::status::waiting_text(&s).as_deref(),
        Some("1 change not applied yet")
    );
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        s.toast().map(|t| t.text.as_str()),
        Some("1 library item updated."),
        "the set's update"
    );
    // The set's line follows the project: nothing left to update, and Undo gives it back.
    let counts = |s: &ShellModel| s.import_set().and_then(|i| i.copies);
    assert_eq!(counts(&s), Some((1, 0)), "updated");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(counts(&s), Some((1, 1)), "taken back");
    // Parts stays with its set when the project closes, and counts the copies of the project that is open, if one is.
    let (project, other) = (tmp.sample_copy(), tmp.0.join("other"));
    copy_dir(Path::new(SAMPLE), &other);
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    assert_eq!(s.project_name(), None);
    assert!(s.import_set().is_some(), "the set stays");
    assert_eq!(counts(&s), None, "no project");
    done(&mut s, "file.open", json!({"dir": project.to_string_lossy()}));
    assert_eq!(counts(&s), Some((1, 1)), "opened again");
    done(&mut s, "file.open", json!({"dir": other.to_string_lossy()}));
    assert_eq!(
        counts(&s),
        None,
        "another, at the same revision, which holds no such part"
    );
    s.shutdown();
}

/// Past the notice the file's parts stand in Parts as a set against My parts; Save writes them there, and the file read
/// again brings them as the same.
#[test]
fn an_edz_s_parts_come_into_parts_as_a_set_and_save_writes_my_parts() {
    let tmp = Tmp::new("eplan-set");
    let mut s = on_sample(&tmp);
    done(&mut s, "parts.import", json!({"path": EDZ, "terms": true}));
    s.wait_jobs();
    let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
    // The terms notice it was read past is logged first in its report (EW-IMP-201, doc 14 §5).
    assert_eq!(
        set.import.report.entries.first().map(|e| e.code.number()),
        Some(201)
    );
    let (new, changed, _, _) = set.counts();
    assert!(new > 0 && changed == 0, "{:#?}", set.rows);
    assert!(
        s.import_set().unwrap().map.is_none(),
        "an EPLAN file has no columns to map"
    );
    done(&mut s, "parts.save", json!({}));
    assert!(
        tmp.0
            .join("data")
            .join("libraries")
            .join("user-parts.ewlib")
            .exists()
    );
    done(&mut s, "parts.import", json!({"path": EDZ}));
    s.wait_jobs();
    let again = s
        .import_set()
        .and_then(|i| i.set.clone())
        .expect("the set read again");
    let (new, changed, same, _) = again.counts();
    assert_eq!((new, changed), (0, 0), "{:#?}", again.rows);
    assert!(same > 0);
    s.shutdown();
}

/// Of several files chosen at once the EPLAN parts files come into one set and a table is said as not read, to be
/// imported on its own; one path alone goes on as any file.
#[test]
fn of_several_files_the_eplan_parts_files_come_into_one_set() {
    let tmp = Tmp::new("eplan-several");
    let mut s = on_sample(&tmp);
    let table = tmp.0.join("list.csv");
    std::fs::write(&table, "a;b\n").unwrap();
    let edz = Path::new(EDZ);
    done(
        &mut s,
        "parts.import",
        json!({"paths": [edz, table], "terms": true}),
    );
    s.wait_jobs();
    let lines = read_lines(&s);
    assert_eq!(lines[0], "list.csv was not read. Import it on its own.");
    assert!(
        lines
            .iter()
            .any(|l| l == "Files read: 1 of 2. Not read: 1. Parts in them: 1."),
        "{lines:?}"
    );
    done(&mut s, "parts.discard", json!({}));
    done(&mut s, "parts.import", json!({"paths": [edz]}));
    s.wait_jobs();
    let lines = read_lines(&s);
    assert!(
        lines.iter().all(|l| !l.contains("synthetic-psu-7z.edz")),
        "one file is not named line by line: {lines:?}"
    );
    // An empty paths list fails naming `paths`, not "Missing parameter path".
    let empty = s.dispatch("parts.import", &json!({"paths": []}));
    assert!(
        matches!(&empty, ew_viewmodel::shell::Outcome::Failed { message } if message.contains("paths")),
        "empty paths must fail naming paths: {empty:?}"
    );
}

/// The bytes of a made-up manual.
const MANUAL: &[u8] = b"%PDF-1.7\n% made up, first\n";

/// An EDZ (a ZIP) of the made-up part `number` of ACME with `description`, `manual` and a drawing beside its part file.
fn edz_of(number: &str, description: &str, manual: &[u8]) -> Vec<u8> {
    use ew_viewmodel::ew_api::zip::{Method, write};
    let part = format!(
        r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_DESCR1="{description}"/>"#
    );
    write(&[
        (&format!("{number}.part.xml"), Method::Stored, part.as_bytes()),
        ("manual.pdf", Method::Stored, manual),
        ("drawing.dwg", Method::Stored, b"made up"),
    ])
    .expect("an archive")
}

/// What is told of a set, what was read of it and which of its rows lack something, is made once for the set: an action
/// that leaves the set as it is does not tell it again, so that no frame makes it either. Another language does.
#[test]
fn what_is_told_of_a_set_is_made_once_and_again_in_another_language() {
    let tmp = Tmp::new("eplan-told");
    let mut s = on_sample(&tmp);
    let path = tmp.0.join("K-1.edz");
    std::fs::write(&path, edz_of("K-1", "Contactor", MANUAL)).unwrap();
    done(&mut s, "parts.import", json!({"paths": [path], "terms": true}));
    s.wait_jobs();
    let told = |s: &ShellModel| match s.import_set().expect("the set").read_lines() {
        std::borrow::Cow::Borrowed(lines) => lines.as_ptr(),
        std::borrow::Cow::Owned(_) => panic!("made as it was asked for"),
    };
    let first = told(&s);
    assert!(s.import_set().expect("the set").row_lacks(0));
    done(&mut s, "parts.open", json!({"row": 0}));
    done(&mut s, "parts.find", json!({"text": "K"}));
    assert_eq!(told(&s), first, "told again for the same set");
    let english = read_lines(&s);
    done(&mut s, "view.language", json!({"value": "nl"}));
    let dutch = read_lines(&s);
    done(&mut s, "view.language", json!({"value": "en"}));
    assert_ne!(dutch, english);
    assert_eq!(read_lines(&s), english);
    s.shutdown();
}

/// What is told of a set stays current when the open project's copies, its decimal mark, or My parts change, and when
/// the set is discarded and another file is read.
#[test]
fn what_is_told_of_a_set_follows_project_changes_and_decimal_mark() {
    let tmp = Tmp::new("eplan-told-fresh");
    // Prepare a project whose decimal mark is a comma before the main shell starts, so opening it later changes only
    // the open project's decimal mark without touching the UI language generation.
    let dutch_dir = tmp.0.join("dutch.ew");
    {
        let mut maker = ShellModel::new(
            Mode::Gui,
            tmp.config().with_libraries(Some(library_tiers(&tmp.0))),
        );
        done(&mut maker, "view.language", json!({"value": "nl"}));
        done(
            &mut maker,
            "file.new",
            json!({"dir": dutch_dir.to_string_lossy(), "template": "builtin"}),
        );
        done(&mut maker, "file.save", json!({}));
        done(&mut maker, "view.language", json!({"value": "en"}));
        maker.shutdown();
    }

    let mut s = on_sample(&tmp);
    let told = |s: &ShellModel, at: &str| match s
        .import_set()
        .unwrap_or_else(|| panic!("no set at {at}"))
        .read_lines()
    {
        std::borrow::Cow::Borrowed(lines) => lines.as_ptr(),
        std::borrow::Cow::Owned(_) => panic!("made as it was asked for at {at}"),
    };

    // A part held in My parts and in the project whose EDZ brings a document file: once the project copy is updated to
    // match the EDZ, the copy stays without the document file, which adds a project-stays line to What was read.
    // Undo, close and reopen each keep the cached summary in step with the project.
    done(&mut s, "parts.new", json!({"start": "device"}));
    for (f, v) in [("manufacturer", "ACME"), ("part_number", "K-1")] {
        done(&mut s, "parts.field", json!({"field": f, "value": v}));
    }
    done(&mut s, "parts.save", json!({}));
    let edz = tmp.0.join("K-1.edz");
    std::fs::write(&edz, edz_of("K-1", "Contactor", MANUAL)).unwrap();
    done(
        &mut s,
        "parts.import",
        json!({"path": edz.to_string_lossy(), "terms": true}),
    );
    s.wait_jobs();
    let before_update = read_lines(&s);
    done(&mut s, "parts.import", json!({"update": true}));
    done(&mut s, "preview.apply", json!({}));
    let _ = told(&s, "after apply");
    let with_stays = read_lines(&s);
    assert_ne!(with_stays, before_update, "stays line added: {with_stays:?}");
    let stays_line = with_stays
        .iter()
        .find(|l| !before_update.contains(l))
        .expect("a project-stays line")
        .clone();
    done(&mut s, "edit.undo", json!({}));
    let _ = told(&s, "after undo");
    assert_eq!(read_lines(&s), before_update, "undo clears stays line");
    done(&mut s, "edit.redo", json!({}));
    let _ = told(&s, "after redo");
    assert!(read_lines(&s).contains(&stays_line), "redo restores stays line");
    done(&mut s, "file.save_project", json!({}));
    let project = tmp.sample_copy();
    done(&mut s, "file.close", json!({"discard": true}));
    assert_eq!(s.project_name(), None);
    let _ = told(&s, "after close");
    assert!(
        !read_lines(&s).contains(&stays_line),
        "project closed: {:?}",
        read_lines(&s)
    );
    done(
        &mut s,
        "file.open",
        json!({"dir": project.to_string_lossy(), "discard": true}),
    );
    let _ = told(&s, "after reopen");
    assert!(
        read_lines(&s).contains(&stays_line),
        "project reopened: {:?}",
        read_lines(&s)
    );

    // Discard + second import (a CSV table, where `held` is None): opening a project with a decimal comma while the
    // UI stays in English (same language generation) still refreshes What was read.
    done(&mut s, "parts.discard", json!({}));
    let csv = tmp.0.join("list.csv");
    std::fs::write(&csv, "Maker;Part number;Kind\nAcme;K-90;device\n").unwrap();
    done(&mut s, "parts.import", json!({"path": csv.to_string_lossy()}));
    let before_gen = strings::generation();
    let before_mark = told(&s, "after csv import");
    assert!(s.import_set().expect("csv set").row_lacks(0));
    done(
        &mut s,
        "file.open",
        json!({"dir": dutch_dir.to_string_lossy(), "discard": true}),
    );
    assert_eq!(strings::generation(), before_gen, "same UI language generation");
    let after_mark = told(&s, "after dutch open");
    assert_ne!(after_mark, before_mark, "decimal mark change refreshed told");

    // SetSaveError::Changed refreshes the cached summary instead of leaving it stale: opening an existing part hides
    // the set without discarding it, then saving a new K-90 into My parts makes Save judge the set anew.
    done(&mut s, "parts.find", json!({"scope": "mine", "text": "K-1"}));
    let existing = s.parts_place().expect("parts place").found[0].param();
    done(&mut s, "parts.open", json!({"part": existing}));
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "manufacturer", "value": "Acme"}),
    );
    done(
        &mut s,
        "parts.field",
        json!({"field": "part_number", "value": "K-90"}),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.find", json!({"scope": "import", "text": ""}));
    assert_eq!(
        crate::common::refused(&mut s, "parts.save", json!({})),
        "reason-set-read-again"
    );
    let _ = told(&s, "after set-read-again");
    assert!(
        read_lines(&s).iter().any(|l| l.contains("same as")),
        "refreshed after My parts changed: {:?}",
        read_lines(&s)
    );
    s.shutdown();
}

/// Of many files chosen at once what was read fits the pane: the files not read and the refused row first, each with
/// its file, and what many parts or files say alike once, with how many and which; made-up parts.
#[test]
fn what_was_read_of_many_files_says_once_what_many_parts_say_alike() {
    let tmp = Tmp::new("eplan-many");
    let mut s = on_sample(&tmp);
    let file = |name: &str, bytes: &[u8]| {
        let path = tmp.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let mut paths: Vec<_> = (101..=130)
        .map(|n| {
            let number = format!("K-{n}");
            file(&format!("{number}.edz"), &edz_of(&number, "Contactor", MANUAL))
        })
        .collect();
    paths.insert(3, file("list.csv", b"a;b\n"));
    paths.push(file("broken.edz", b"PK\x03\x04 made up, cut short"));
    paths.push(file("K-101 copy.edz", &edz_of("K-101", "Contactor", MANUAL)));
    paths.push(file("K-102 other.edz", &edz_of("K-102", "Relay", MANUAL)));
    done(&mut s, "parts.import", json!({"paths": paths, "terms": true}));
    s.wait_jobs();

    assert_eq!(s.import_set().unwrap().heading(), "32 files");
    let lines = read_lines(&s);
    assert!(lines.len() <= 10, "{lines:#?}");
    assert_eq!(lines[0], "list.csv was not read. Import it on its own.");
    assert_eq!(
        lines[1],
        "broken.edz was not read because the archive is damaged. Download it again."
    );
    assert_eq!(
        lines[2],
        "K-102 other.edz, K-102 cannot be imported: it has the same manufacturer and number as the one in K-102.edz, \
         but other values."
    );
    let says = |line: &str| assert!(lines.iter().any(|l| l == line), "{line}: {lines:#?}");
    says("30 parts bring 30 documents.");
    says("K-101 copy.edz, K-101, repeats the one in K-101.edz.");
    says("Files read: 32 of 34. Not read: 2. Parts in them: 32. Repeats of a part read before: 1.");
    says(
        "Not read from the EDZ: 1 .dwg. This holds for 32 files: K-101.edz, K-102.edz, K-103.edz, K-104.edz, \
         K-105.edz and 27 more.",
    );
    let lacking: Vec<_> = lines.iter().filter(|l| l.contains("without data")).collect();
    assert!(
        matches!(lacking.as_slice(), [l] if l.starts_with("30 parts come in without data")
            && l.contains("K-101, K-102, K-103, K-104, K-105 and 25 more.")),
        "{lines:#?}"
    );

    assert!(strings::set_locale("nl"));
    assert_eq!(s.import_set().unwrap().heading(), "32 bestanden");
    let lines = read_lines(&s);
    let says = |line: &str| assert!(lines.iter().any(|l| l == line), "{line}: {lines:#?}");
    says("broken.edz is niet gelezen, want het archief is beschadigd. Download het opnieuw.");
    says("30 artikelen brengen 30 documenten mee.");
    says("K-101 copy.edz, K-101, herhaalt die uit K-101.edz.");
    says(
        "Gelezen bestanden: 32 van 34. Niet gelezen: 2. Artikelen daarin: 32. \
         Herhalingen van een eerder gelezen artikel: 1.",
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("30 artikelen komen binnen zonder gegevens")
                && l.contains("K-105 en nog 25.")),
        "{lines:#?}"
    );
    assert!(strings::set_locale("en"));
    s.shutdown();
}

/// Two files of one name in two folders are two files, told apart by their folders; the counts say each once, and Save
/// says that the parts are saved, not the files.
#[test]
fn two_files_of_one_name_are_told_apart_by_their_folders() {
    let tmp = Tmp::new("eplan-one-name");
    let mut s = on_sample(&tmp);
    let file = |folder: &str| {
        let dir = tmp.0.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("K-1.edz");
        std::fs::write(&path, edz_of("K-1", "Contactor", MANUAL)).unwrap();
        path
    };
    let mut paths = vec![file("north"), file("south")];
    for folder in ["north", "south"] {
        let damaged = tmp.0.join(folder).join("broken.edz");
        std::fs::write(&damaged, b"PK\x03\x04 made up, cut short").unwrap();
        paths.push(damaged);
    }
    done(&mut s, "parts.import", json!({"paths": paths, "terms": true}));
    s.wait_jobs();
    assert_eq!(s.import_set().unwrap().heading(), "2 files");
    let lines = read_lines(&s);
    let says = |line: &str| assert!(lines.iter().any(|l| l == line), "{line}: {lines:#?}");
    says("south/K-1.edz, K-1, repeats the one in north/K-1.edz.");
    for folder in ["north", "south"] {
        says(&format!(
            "{folder}/broken.edz was not read because the archive is damaged. Download it again."
        ));
    }
    says("Files read: 2 of 4. Not read: 2. Parts in them: 2. Repeats of a part read before: 1.");
    done(&mut s, "parts.save", json!({}));
    let toast = crate::common::toast(&s);
    assert_eq!(toast, "Saved to My parts from 2 files: 1 new, 0 changed.");
    s.shutdown();
}

/// Gives the first document of the library part `param` (`lib:<library>/<item>`) the title and the kind a person would.
fn rename_document(tmp: &Tmp, param: &str) {
    let (library, item) = (param.strip_prefix("lib:"))
        .and_then(|p| p.split_once('/'))
        .expect("a library part");
    let mut reg = ew_viewmodel::ew_api::library::Registry::open(&library_tiers(&tmp.0)).unwrap();
    let held = json!({"library": library, "item": item, "version_req": "*"});
    let held = reg.resolve(&serde_json::from_value(held).unwrap()).unwrap();
    let mut held = serde_json::to_value(&held).unwrap();
    held["documents"][0]["title"] = json!("Datasheet (DE)");
    held["documents"][0]["kind"] = json!("manual");
    held["version"] = json!("1.0.1");
    let held = serde_json::from_value(held).unwrap();
    reg.write(library.parse().unwrap(), &[held]).unwrap();
}

/// A part read again with a changed document says in What changes which document, by its title and kind as a person
/// made them, and what happened to it, in both languages: never a file's hash or a key. A table's other web address is
/// said the same way; made-up parts.
#[test]
fn a_changed_document_is_said_by_its_title_and_what_happened() {
    let tmp = Tmp::new("eplan-document-changed");
    let mut s = on_sample(&tmp);
    let read = |s: &mut ShellModel, name: &str, bytes: &[u8]| {
        let path = tmp.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        done(
            s,
            "parts.import",
            json!({"path": path.to_string_lossy(), "terms": true}),
        );
        s.wait_jobs();
        s.import_set().and_then(|i| i.set.clone()).expect("the set").rows[0].clone()
    };
    let changes = ew_viewmodel::shell::parts::row_changes;
    let row = |label: &str, document: &str, happened: &str| {
        [(label.to_owned(), document.to_owned(), happened.to_owned())]
    };

    read(&mut s, "K-22.edz", &edz_of("K-22", "Contactor", MANUAL));
    done(&mut s, "parts.save", json!({}));
    // A person names the manual his way (the sheet has no place for it yet, so in the library).
    done(&mut s, "parts.find", json!({"text": "K-22", "scope": "mine"}));
    s.wait_jobs();
    let mine = s.parts_place().unwrap().found[0].param();
    s.shutdown();
    rename_document(&tmp, &mine);
    let config = tmp.config().with_libraries(Some(library_tiers(&tmp.0)));
    let mut s = ShellModel::new(Mode::Gui, config);
    let newer = edz_of("K-22", "Contactor", b"%PDF-1.7\n% made up, second\n");
    let edz_row = read(&mut s, "K-22.edz", &newer);
    assert_eq!(
        changes(&edz_row),
        row("Documents", "Datasheet (DE) (Manual)", "another file")
    );
    assert!(strings::set_locale("nl"));
    assert_eq!(
        changes(&edz_row),
        row("Documenten", "Datasheet (DE) (Handleiding)", "ander bestand")
    );
    assert!(strings::set_locale("en"));
    let lines = read_lines(&s);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("Row 1, K-22, changes: Documents.")),
        "{lines:?}"
    );

    let table = |address: &str| format!("Maker;Part number;Kind;datasheet\nExample;K-23;device;{address}\n");
    done(&mut s, "parts.discard", json!({}));
    read(
        &mut s,
        "list.csv",
        table("https://example.invalid/k23").as_bytes(),
    );
    done(&mut s, "parts.save", json!({}));
    let table_row = read(
        &mut s,
        "list.csv",
        table("https://example.invalid/k23-b").as_bytes(),
    );
    assert_eq!(
        changes(&table_row),
        row("Documents", "Datasheet", "another address")
    );
    s.shutdown();
}

/// Of one file no line names the file, and a note two of its parts give alike is said once.
#[test]
fn what_was_read_of_one_file_says_a_note_of_two_parts_once() {
    let tmp = Tmp::new("eplan-twice");
    let mut s = on_sample(&tmp);
    let sensor = |number: &str| {
        let wires = ["BK", "BN", "BU"]
            .map(|w| {
                format!(r#"<functiontemplate connectionDesignation="{w}" functiondefinition="1302.1.1"/>"#)
            })
            .concat();
        format!(
            r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{wires}</part>"#
        )
    };
    let file = tmp.0.join("sensors.xml");
    let xml = format!(
        "<partsmanagement>{}{}</partsmanagement>",
        sensor("SNS-1"),
        sensor("SNS-2")
    );
    std::fs::write(&file, xml).unwrap();
    done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
    s.wait_jobs();
    let lines = read_lines(&s);
    let marks: Vec<_> = lines
        .iter()
        .filter(|l| l.contains("cylinder sensor mark"))
        .collect();
    assert!(
        matches!(marks.as_slice(), [l] if l.ends_with("This holds for 2 parts: SNS-1, SNS-2.")),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|l| !l.contains("sensors.xml")), "{lines:#?}");
    s.shutdown();
}

/// When two files conflict on or repeat the same part number, collapsing keeps each file's name instead of dropping
/// the second file, and a collapsed refusal does not name only the first row as its subject.
#[test]
fn collapsed_refusals_and_repeats_keep_each_file_name() {
    let tmp = Tmp::new("eplan-collapsed-files");
    let mut s = on_sample(&tmp);
    let file = |name: &str, bytes: &[u8]| {
        let path = tmp.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let a = file("a.edz", &edz_of("K-1", "Contactor", MANUAL));
    let c1 = file("c1.edz", &edz_of("K-1", "Other 1", MANUAL));
    let c2 = file("c2.edz", &edz_of("K-1", "Other 2", MANUAL));
    let r1 = file("r1.edz", &edz_of("K-1", "Contactor", MANUAL));
    let r2 = file("r2.edz", &edz_of("K-1", "Contactor", MANUAL));
    done(
        &mut s,
        "parts.import",
        json!({"paths": [a, c1, c2, r1, r2], "terms": true}),
    );
    s.wait_jobs();
    let lines = read_lines(&s);
    assert_eq!(
        lines[0],
        "Cannot be imported: it has the same manufacturer and number as the one in a.edz, but other values. \
         This holds for 2 parts: c1.edz, K-1; c2.edz, K-1."
    );
    assert!(
        lines
            .iter()
            .any(|l| l == "2 parts repeat a part read before: r1.edz, K-1; r2.edz, K-1. Each is saved once."),
        "{lines:#?}"
    );
    assert!(strings::set_locale("nl"));
    let lines = read_lines(&s);
    assert_eq!(
        lines[0],
        "Kan niet worden geïmporteerd: dezelfde fabrikant en hetzelfde nummer staan in a.edz, met andere waarden. \
         Dit geldt voor 2 artikelen: c1.edz, K-1; c2.edz, K-1."
    );
    assert!(strings::set_locale("en"));

    done(&mut s, "parts.discard", json!({}));
    let csv = file(
        "missing.csv",
        b"Maker;Part number;Description\nACME;;First\nACME;;Second\n",
    );
    done(&mut s, "parts.import", json!({"path": csv.to_string_lossy()}));
    s.wait_jobs();
    let lines = read_lines(&s);
    assert_eq!(
        lines,
        [
            "Cannot be imported: it has no part number. Enter one in the file and read it again, or leave the row out. \
             This holds for 2 parts: Row 2, Row 3."
        ]
    );
    s.shutdown();
}

/// A parts file that cannot be read ends its read in the banner with the words that name it, and no set stands in Parts:
/// the read's end comes after the step that started it, so the window shows its failure there.
#[test]
fn an_edz_that_cannot_be_read_says_so_at_its_read_s_end() {
    let tmp = Tmp::new("eplan-unreadable");
    let mut s = on_sample(&tmp);
    s.dismiss_banner();
    let missing = tmp.0.join("absent.edz");
    done(&mut s, "parts.import", json!({"path": missing.to_string_lossy()}));
    s.wait_jobs();
    assert_eq!(
        s.banner().map(str::to_owned),
        Some(strings::format(key!("error-import-read"), &["absent.edz"]))
    );
    assert!(s.import_set().is_none());
    s.shutdown();
}

/// An older script's step of an EPLAN parts file (`how` `update` or `library`, which Parts took over) is refused in words
/// that name the way there, not done otherwise without a word (review finding 10 of lane 3).
#[test]
fn an_older_script_s_parts_step_is_refused_with_the_way_into_parts() {
    let tmp = Tmp::new("eplan-how-old");
    let mut s = on_sample(&tmp);
    for how in ["update", "library"] {
        assert_eq!(
            crate::common::refused(&mut s, "file.import_eplan", json!({"file": EDZ, "how": how})),
            "reason-eplan-how-parts"
        );
    }
    assert!(s.import_set().is_none());
    s.shutdown();
}

/// What was read says, row by row, an EPLAN file's notes on its part after the row's status (doc 14 §5.2.1): an
/// imported proximity switch's row says it comes in as its mark with its wires waiting (EW-IMP-210); made-up part.
#[test]
fn what_was_read_says_the_files_notes_on_its_part() {
    let tmp = Tmp::new("eplan-notes");
    let mut s = on_sample(&tmp);
    let file = tmp.0.join("sensor.xml");
    let wire = |name: &str| {
        format!(r#"<functiontemplate connectionDesignation="{name}" functiondefinition="1302.1.1"/>"#)
    };
    std::fs::write(
        &file,
        format!(
            r#"<part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{}{}{}</part>"#,
            wire("BK"),
            wire("BN"),
            wire("BU")
        ),
    )
    .unwrap();
    done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
    s.wait_jobs();
    let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
    assert_eq!(set.rows.len(), 1);
    let sentence = read_lines(&s).join(" ");
    assert!(
        sentence.contains("SNS-1: sensor part “SNS-1” is imported as a cylinder sensor mark")
            && sentence.contains("for the wires BK, BN, BU")
            && !sentence.contains("Plugged only"),
        "{sentence}"
    );
    s.shutdown();
}

/// What was read ends with how many of an EPLAN file's notes it does not list.
#[test]
fn what_was_read_says_how_many_notes_it_leaves_out() {
    let tmp = Tmp::new("eplan-notes-capped");
    let mut s = on_sample(&tmp);
    let file = tmp.0.join("many.xml");
    // Each piece without a language is a note of the part.
    let descr = format!("en_US@Box;{}", "x;".repeat(1005));
    std::fs::write(
        &file,
        format!(r#"<part P_ARTICLE_PARTNR="P-1" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="{descr}"/>"#),
    )
    .unwrap();
    done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
    s.wait_jobs();
    let text = ew_viewmodel::describe::describe(&s);
    assert!(
        text.contains("5 further findings not listed (at most 1000 per file)"),
        "{text}"
    );
    // Of two files each with more notes than are listed, each is named.
    let more = tmp.0.join("more.xml");
    std::fs::write(
        &more,
        format!(r#"<part P_ARTICLE_PARTNR="P-2" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="{descr}"/>"#),
    )
    .unwrap();
    done(&mut s, "parts.discard", json!({}));
    done(&mut s, "parts.import", json!({"paths": [file, more]}));
    s.wait_jobs();
    let lines = read_lines(&s);
    for name in ["many.xml", "more.xml"] {
        let line = format!("{name}: 5 further findings not listed (at most 1000 per file).");
        assert!(lines.contains(&line), "{line}: {lines:?}");
    }
    s.shutdown();
}

/// Doc 07 §5.14.5 rule 1: the list for an imported sensor's waiting wires begins with the function that has points of
/// the wires' names, then the other sensors', then the contacts; a coil comes after them.
#[test]
fn the_list_for_a_sensor_s_wires_begins_with_what_fits_a_sensor() {
    let tmp = Tmp::new("eplan-sensor-wires");
    let mut s = on_sample(&tmp);
    let wire = |name: &str| {
        format!(r#"<functiontemplate connectionDesignation="{name}" functiondefinition="1302.1.1"/>"#)
    };
    let file = tmp.0.join("sensor.xml");
    let xml = format!(
        r#"<part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme"><functiontemplate functiondefinition="603.99.1"/>{}{}{}</part>"#,
        wire("BK"),
        wire("BN"),
        wire("BU")
    );
    std::fs::write(&file, xml).unwrap();
    done(
        &mut s,
        "parts.import",
        json!({"path": file.to_string_lossy(), "terms": true}),
    );
    s.wait_jobs();
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.find", json!({"text": "SNS-1", "scope": "mine"}));
    s.wait_jobs();
    let mine = s.parts_place().unwrap().found[0].param();
    done(&mut s, "parts.open", json!({"part": mine}));
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    let open = (s.parts_place().and_then(|p| p.sheet.as_ref())).expect("the sensor's sheet");
    let keys: Vec<String> = open.piece_choices(1).into_iter().map(|c| c.key).collect();
    let at = |key: &str| {
        keys.iter()
            .position(|k| k == key)
            .unwrap_or_else(|| panic!("{key}: {keys:?}"))
    };
    assert_eq!(at("ew.fn.proximity-sensor-pnp"), 0, "{keys:?}");
    assert!(
        at("ew.fn.position-switch-no") < at("ew.fn.contact-no"),
        "{keys:?}"
    );
    assert!(at("ew.fn.contact-no") < at("ew.fn.coil"), "{keys:?}");
    s.shutdown();
}

/// A part is one part in Parts however it came (doc 07 §5.9): a file's part that only the project holds, there under the
/// maker's short code as an earlier import made it, is no second one: its row says to keep it in My parts first, and
/// kept there the file changes it. What changes names the piece that comes in, and of a piece he made what the file
/// reads it as (doc 14 §5.2.3 rule 5); made-up part.
#[test]
fn a_part_only_the_project_holds_stays_one_part_and_what_changes_names_its_piece() {
    use ew_viewmodel::ew_api::parts_set::SetStatus;
    use ew_viewmodel::shell::CardOrigin;
    let tmp = Tmp::new("eplan-one-row");
    let mut s = on_sample(&tmp);
    crate::common::import_parts(&mut s, &tmp, "ACM.1001,ACM,ACM.1001,,,Valve,piece,,,,,,,,,,,\n");
    let file = tmp.0.join("valve.xml");
    let xml = r#"<partsmanagement>
        <address P_PART_ADDRESS_SHORTNAME="ACM" P_PART_ADDRESS_LONGNAME="Acme Fluid"/>
        <part P_ARTICLE_PARTNR="ACM.1001" P_ARTICLE_MANUFACTURER="ACM" P_ARTICLE_ORDERNR="1001">
        <functiontemplate connectionDesignation="1&#10;2&#10;3&#10;4&#10;5" functiondefinition="5100.7.3"/></part>
        </partsmanagement>"#;
    std::fs::write(&file, xml).unwrap();
    let read = |s: &mut ShellModel| {
        done(s, "parts.import", json!({"path": file.to_string_lossy()}));
        s.wait_jobs();
        let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
        assert_eq!(set.rows.len(), 1);
        set.rows[0].clone()
    };
    let rows = |s: &mut ShellModel| {
        done(s, "parts.find", json!({"text": "1001", "scope": "all"}));
        s.wait_jobs();
        s.parts_place().unwrap().found.clone()
    };
    let row = read(&mut s);
    let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
    assert_eq!(
        ew_viewmodel::shell::parts::row_reason(&set, &row).as_deref(),
        Some("only in this project. Keep it in My parts first, then read the file again.")
    );
    let found = rows(&mut s);
    assert_eq!(found.len(), 1, "one row: {found:#?}");
    let part = found[0].param();
    done(&mut s, "parts.open", json!({"part": part}));
    done(&mut s, "parts.keep", json!({}));
    // Kept, it is his, and what the file makes of it is said.
    let row = read(&mut s);
    assert_eq!(row.status, SetStatus::Changed);
    let changes = ew_viewmodel::shell::parts::row_changes(&row);
    let piece = (changes.iter())
        .find(|(what, _, _)| what == "Function")
        .expect("the piece");
    assert_eq!(piece.1, "", "it had none");
    assert!(piece.2.contains("5/2"), "{piece:?}");
    done(&mut s, "parts.save", json!({}));
    assert_eq!(rows(&mut s).len(), 1);
    // Made by hand with another piece, of other ports: his stays, and the file's is named.
    std::fs::write(&file, xml.replace("1001", "1002")).unwrap();
    done(&mut s, "parts.new", json!({"start": "device"}));
    let field = |s: &mut ShellModel, f: &str, v: &str| {
        done(s, "parts.field", json!({"field": f, "value": v}));
    };
    field(&mut s, "manufacturer", "Acme Fluid");
    field(&mut s, "part_number", "1002");
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    field(&mut s, "pieces[0].what", "ew.fn.valve-3-2-sol-spring");
    field(&mut s, "pieces[0].pins", "2, 1, 3");
    done(&mut s, "parts.save", json!({}));
    let row = read(&mut s);
    let changes = ew_viewmodel::shell::parts::row_changes(&row);
    let drawn = |(what, old, new): &(String, String, String)| what == "Function" && old != new;
    assert!(
        !changes.iter().any(|c| drawn(c) && !c.2.starts_with(&c.1)),
        "{changes:?}"
    );
    let says = |lines: &[String]| {
        lines
            .iter()
            .any(|l| l.contains("3/2 valve") && l.contains("stays") && l.contains("5/2 valve"))
    };
    let laid = row.laid_said("en-GB");
    assert!(says(&laid), "{laid:?}");
    // The project took it when it was saved: the set says that its copy would change, with the maker held in both.
    assert_eq!(s.import_set().and_then(|i| i.copies), Some((1, 1)));
    done(&mut s, "parts.import", json!({"update": true}));
    let CardOrigin::Bulk { rows: lines, .. } = &s.property_grid().card().expect("the card").origin else {
        panic!("the update's card");
    };
    let lines: Vec<String> = lines.iter().map(|l| l.words()).collect();
    assert!(says(&lines), "{lines:?}");
    done(&mut s, "preview.cancel", json!({}));
    let sentence = read_lines(&s).join(" ");
    assert!(sentence.contains("Order number"), "{sentence}");
    s.shutdown();
}

/// The functions of a part copy's pieces, and its pins.
type Held = (Vec<String>, Vec<String>);

/// What project `dir` holds once it is saved: of each part copy `numbers` its pieces' functions and its pins, and the
/// ends of every connection.
fn held(s: &mut ShellModel, dir: &Path, numbers: &[&str]) -> (Vec<Held>, serde_json::Value) {
    // From a page: in Parts, Save is the set's, which goes unsaved.
    if s.parts_place().is_some() {
        done(s, "parts.back", json!({"discard": true}));
    }
    done(s, "file.save", json!({}));
    assert_eq!(crate::common::state(s)["dirty"], false, "saved: {:?}", s.dialog());
    let (session, _) = ew_viewmodel::ew_api::Session::open_read_only(dir, "test").expect("the project");
    let q = session.query();
    let copies = (numbers.iter())
        .map(|n| {
            let (_, c) = (q.parts().iter().find(|(_, c)| c.item.part_number.as_str() == *n)).expect(n);
            let keys = c.item.function_template.iter();
            let keys = keys.map(|t| t.fndef.extra["key"].as_str().unwrap().to_owned());
            let pins = c.item.cp_pattern.iter().map(|c| c.designation.to_string());
            (keys.collect(), pins.collect())
        })
        .collect();
    let ends: Vec<_> = q.connections().iter().map(|(_, c)| json!([c.a, c.b])).collect();
    (copies, json!(ends))
}

/// Doc 14 §5.2.3 rules 4, 5 and 8 on the project's own copy: two sensors a person made (as the card begins them, and
/// with the numbers of their plug) that stand wired to each other keep their electrical piece and their wires when their
/// maker's file updates the project, the first under the file's pin names; a cylinder he made one of one port stays one
/// with its tube, under the file's name of its port, and a line says what the file reads. One Undo takes the update
/// back; made-up parts.
#[test]
fn an_update_keeps_wired_sensors_and_the_port_a_tube_is_on() {
    use ew_viewmodel::shell::CardOrigin;
    let tmp = Tmp::new("eplan-update-wired");
    let config = tmp.config().with_libraries(Some(library_tiers(&tmp.0)));
    let mut s = ShellModel::new(Mode::Gui, config);
    crate::common::make_project(
        &mut s,
        &tmp.0.join("p.ew"),
        &[("101", "multi_line", "Control"), ("201", "fluid", "Air")],
    );
    let wires = ["BK", "BN", "BU"]
        .map(|w| format!(r#"<functiontemplate connectionDesignation="{w}" functiondefinition="1302.1.1"/>"#))
        .concat();
    let sensor = format!(r#"<functiontemplate functiondefinition="603.99.1"/>{wires}"#);
    let cylinder = r#"<functiontemplate connectionDesignation="1&#10;2" functiondefinition="5500.2.1"/>"#;
    // Each part: its number, its card, its pins where a person names them, the page it is on, the file's functions.
    let parts = [
        ("SNS-1", "sensor", None, "101", sensor.as_str()),
        (
            "SNS-2",
            "sensor",
            Some(("pieces[1].pins", "1, 4, 3")),
            "101",
            sensor.as_str(),
        ),
        (
            "CYL-1",
            "cylinder",
            Some(("pieces[0].what", "ew.fn.cylinder-single-acting")),
            "201",
            cylinder,
        ),
    ];
    let mut xml = String::new();
    for (row, (number, start, typed, page, functions)) in (0i64..).zip(parts) {
        done(&mut s, "parts.new", json!({"start": start}));
        for (f, v) in [("manufacturer", "Acme"), ("part_number", number)]
            .into_iter()
            .chain(typed)
        {
            done(&mut s, "parts.field", json!({"field": f, "value": v}));
        }
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
        xml += &format!(
            r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_ORDERNR="7">{functions}</part>"#
        );
        // Two of it, joined at their first pins.
        done(&mut s, "page.goto", json!({"folio": page}));
        let mut ends = Vec::new();
        for x in [20, 50] {
            let reps =
                |s: &ShellModel| -> Vec<_> { crate::common::tables(s).cps.iter().map(|c| c.rep).collect() };
            let before = reps(&s);
            done(&mut s, "tool.place_part", json!({}));
            done(&mut s, "picker.filter", json!({"text": number}));
            done(&mut s, "picker.choose", json!({}));
            if s.picker().is_some() {
                done(&mut s, "picker.choose", json!({}));
            }
            let at = crate::common::grid_point(&s, (x, 12 + 20 * row));
            crate::common::cursor(&mut s, at);
            done(&mut s, "canvas.activate", json!({}));
            done(&mut s, "ui.dismiss", json!({}));
            done(&mut s, "tool.select", json!({}));
            let t = crate::common::tables(&s);
            let new = (t.cps.iter().find(|c| !before.contains(&c.rep))).expect("it is placed");
            ends.push((new.function.to_string(), new.idx));
        }
        let end = |(f, idx): &(String, u16)| json!({"cp": {"function": f, "idx": idx}});
        let (kind, page) = match page {
            "101" => (json!("wire"), crate::common::page_id(&s, page)),
            _ => (json!({"fluid": {}}), crate::common::page_id(&s, page)),
        };
        let draw = json!({"cmd": "connection.draw", "params": {
            "a": end(&ends[0]), "b": end(&ends[1]), "page": page, "kind": kind}});
        done(&mut s, "command.run", draw);
    }
    let pins = |s: &mut ShellModel| -> Vec<Vec<String>> {
        ["101", "201"]
            .map(|page| {
                done(s, "page.goto", json!({"folio": page}));
                crate::common::tables(s)
                    .cps
                    .iter()
                    .map(|c| c.label.clone())
                    .collect()
            })
            .to_vec()
    };
    let (dir, numbers) = (tmp.0.join("p.ew"), ["SNS-1", "SNS-2", "CYL-1"]);
    let (drawn, before) = (pins(&mut s), held(&mut s, &dir, &numbers));
    assert_eq!(
        before.0[2],
        (vec!["ew.fn.cylinder-single-acting".to_owned()], vec![])
    );
    let file = tmp.0.join("acme.xml");
    std::fs::write(&file, format!("<partsmanagement>{xml}</partsmanagement>")).unwrap();
    done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
    s.wait_jobs();
    assert_eq!(s.import_set().and_then(|i| i.copies), Some((3, 3)));
    done(&mut s, "parts.import", json!({"update": true}));
    let CardOrigin::Bulk { rows, .. } = &s.property_grid().card().expect("the update's card").origin else {
        panic!("the update's card");
    };
    let lines: Vec<String> = rows.iter().map(|l| l.words()).collect();
    let says = |text: &str| lines.iter().filter(|l| l.contains(text)).count();
    assert_eq!(says("Function: "), 0, "{lines:#?}");
    assert_eq!(says("other value"), 0, "none is a count of others: {lines:#?}");
    assert_eq!(says("take their names from the file"), 2, "{lines:#?}");
    assert_eq!(says("double-acting"), 1, "{lines:#?}");
    done(&mut s, "preview.apply", json!({}));
    let updated = held(&mut s, &dir, &numbers);
    let words = |t: &str| -> Vec<String> { t.split(' ').map(str::to_owned).collect() };
    let pieces = |h: &[Held]| -> Vec<Vec<String>> { h.iter().map(|(p, _)| p.clone()).collect() };
    assert_eq!(pieces(&updated.0), pieces(&before.0), "every piece as he made it");
    assert_eq!(updated.0[0].1, words("BN BK BU"));
    assert_eq!(updated.0[1], before.0[1], "the numbers of its plug");
    assert_eq!(updated.0[2].1, words("1"));
    let after = pins(&mut s);
    assert_eq!(after[0], drawn[0], "the sensors as they were drawn");
    let ports: Vec<&str> = after[1].iter().filter_map(|p| p.rsplit(':').next()).collect();
    assert_eq!(ports, ["1", "1"], "each cylinder with its one port");
    assert_eq!(updated.1, before.1, "every wire and the tube on their pins");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(held(&mut s, &dir, &numbers), before);
    assert_eq!(pins(&mut s), drawn, "one Undo");
    s.shutdown();
}

/// What changes is told in a person's words: a part read from a second file names what that file changes and not where
/// its data came from, a file that brings nothing leaves the part the same, and the program's own cylinder sensor mark
/// is a piece of its name, no piece of another library; made-up part.
#[test]
fn what_changes_names_no_source_and_the_programs_own_mark_by_its_name() {
    let tmp = Tmp::new("eplan-what-changes");
    let mut s = on_sample(&tmp);
    done(&mut s, "parts.new", json!({"start": "device"}));
    for (f, v) in [("manufacturer", "Acme"), ("part_number", "SNS-1")] {
        done(&mut s, "parts.field", json!({"field": f, "value": v}));
    }
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    let pnp = json!({"field": "pieces[0].what", "value": "ew.fn.proximity-sensor-pnp"});
    done(&mut s, "parts.field", pnp);
    done(&mut s, "parts.save", json!({}));
    let mut read = |name: &str, order: &str| {
        let file = tmp.0.join(name);
        let xml = format!(
            r#"<part P_ARTICLE_PARTNR="SNS-1" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_ORDERNR="{order}"><functiontemplate functiondefinition="603.99.1"/></part>"#
        );
        std::fs::write(&file, xml + &" ".repeat(name.len())).unwrap();
        done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
        s.wait_jobs();
        let set = s.import_set().and_then(|i| i.set.clone()).expect("the set");
        if set.counts().1 > 0 {
            done(&mut s, "parts.save", json!({}));
        }
        ew_viewmodel::shell::parts::row_changes(&set.rows[0])
    };
    let first = read("first.xml", "7");
    let (_, was, is) = (first.iter().find(|(what, _, _)| what == "Function")).expect("the mark comes in");
    assert_eq!(*is, format!("{was}; Cylinder sensor mark"));
    let second = read("second.xml", "8");
    assert_eq!(
        second,
        [("Order number".to_owned(), "7".to_owned(), "8".to_owned())]
    );
    assert_eq!(read("the-third.xml", "8"), [], "the same part from another file");
    s.shutdown();
}

/// A text of an imported macro is changed in the drawing, and the page prints what was typed, whatever languages the
/// file gave the text; made-up macro.
#[test]
fn a_macro_text_changed_in_the_drawing_prints_as_typed() {
    let tmp = Tmp::new("eplan-macro-text");
    let mut s = on_sample(&tmp);
    let file = tmp.0.join("macro.ema");
    std::fs::write(
        &file,
        r#"<EplanPxfRoot PxfVersion="1.23" Name="M"><MacroVariant><O30 A501="0/0" A511="de_DE@Spule;en_US@Coil;"/></MacroVariant></EplanPxfRoot>"#,
    )
    .unwrap();
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new_symbol", json!({}));
    done(&mut s, "parts.import", json!({"path": file.to_string_lossy()}));
    for (field, value) in [
        ("symbol.licence", "CC0-1.0"),
        ("symbol.source", "Own drawing"),
        ("symbol.reviewed", "true"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "symbol.select", json!({"items": ["graphic:0"]}));
    done(
        &mut s,
        "symbol.prop",
        json!({"key": "text", "value": "Motor 24 V"}),
    );
    done(&mut s, "symbol.scratch", json!({}));
    let mut printed = Vec::new();
    texts(&s.canvas().unwrap().page().list.items, &mut printed);
    assert!(printed.iter().any(|t| t == "Motor 24 V"), "{printed:?}");
    assert!(
        !printed.iter().any(|t| t == "Coil" || t == "Spule"),
        "{printed:?}"
    );
    s.shutdown();
}

/// The texts `items` print, groups opened.
fn texts(items: &[ew_dl::Item], out: &mut Vec<String>) {
    for item in items {
        match &item.kind {
            ew_dl::ItemKind::Glyphs(run) => out.push(run.text.clone()),
            ew_dl::ItemKind::Group(group) => texts(&group.items, out),
            _ => {}
        }
    }
}
