// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The QElectroTech import of the shell model on temporary directories: the import card, a new project from a file,
//! the importer as a job in the window, and a re-import into the open project.

use ew_viewmodel::shell::start::dialogs::StartDialog;
use std::path::{Path, PathBuf};

use crate::common::Tmp;
use crate::common::shell_tmp::{STEM, ShellTmp, VERSION, done, path, resources, run};
use ew_api::Session;
use ew_viewmodel::key;
use ew_viewmodel::shell::{AccessMode, Dialog, Mode, Outcome, Resources, ShellConfig, ShellModel};
use serde_json::json;

const QET: &str = r#"<project version="0.100" title="Example">
<diagram title="First page" folio="1" cols="17" colsize="60" rows="8" rowsize="80" height="640"/>
</project>"#;

/// `example.qet` with the one-page project `QET` in the temporary directory.
pub(crate) fn example_qet(tmp: &Tmp) -> PathBuf {
    let qet = tmp.0.join("example.qet");
    std::fs::write(&qet, QET).unwrap();
    qet
}

/// The import card says, before the project is created, that the starter library was not found (it was said only by
/// the banner afterwards), and it groups the migration report's findings by what they ask of the reader: a heading
/// per severity, one row per kind with its count and the rule's title, the most frequent first.
#[test]
fn the_import_card_names_a_missing_library_and_groups_its_findings() {
    let tmp = Tmp::new("import-card-groups");
    let qet = tmp.0.join("lamp-circuit.qet");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/book/src/tutorials/files/lamp-circuit.qet"),
        &qet,
    )
    .unwrap();
    let dir = tmp.0.join("imported.ew");
    // A shell without the starter content.
    let config = ShellConfig::in_dir(&tmp.0.join("config"), VERSION).with_resources(Resources {
        content_dir: None,
        ..resources()
    });
    let mut shell = ShellModel::new(Mode::Headless, config);
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    let dialog = shell.dialog().expect("the import card").clone();
    let spec = ew_viewmodel::dialogs::spec(&dialog, &shell);
    let missing = "The starter library was not found. Symbols used in the project may be missing.";
    assert!(spec.body.iter().any(|l| l == missing), "{:?}", spec.body);
    assert!(
        spec.body[0].starts_with(
            "Choose Create project to create a new project in the folder imported.ew, with 1 page, "
        ),
        "{:?}",
        spec.body
    );
    assert_eq!(spec.primary.label, "Create project");
    let Dialog::Start(StartDialog::ImportQet { groups, verdict, .. }) = &dialog else {
        panic!("the import card");
    };
    // The headings in the order of what they ask, each kind as "<count> × <rule's title>".
    let known = ["To be corrected", "To be checked", "For your information"];
    let headings: Vec<&str> = groups.iter().map(|g| g.heading()).collect();
    assert!(!headings.is_empty(), "the tutorial's file has findings");
    let order: Vec<usize> = headings
        .iter()
        .map(|h| {
            known
                .iter()
                .position(|k| k == h)
                .unwrap_or_else(|| panic!("heading {h}"))
        })
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{headings:?}");
    for group in groups {
        let counts: Vec<usize> = group
            .rows()
            .iter()
            .map(|r| {
                let (count, title) = r.split_once(" × ").unwrap_or_else(|| panic!("row {r}"));
                assert!(
                    !title.is_empty() && !title.starts_with("EW-"),
                    "a title in words: {r}"
                );
                count.parse().unwrap_or_else(|_| panic!("row {r}"))
            })
            .collect();
        assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{:?}", group.rows());
    }
    // The verdict follows the most severe group.
    let expected = if headings[0] == known[0] {
        "The file was imported, but "
    } else {
        "The file was imported. "
    };
    let verdict = ew_viewmodel::strings::render(verdict);
    assert!(verdict.starts_with(expected), "{verdict}");
    // The card's summary, verdict and note follow a language switch while it is open (they were kept in English).
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let dutch = ew_viewmodel::dialogs::spec(shell.dialog().expect("the import card"), &shell).body;
    done(&mut shell, "view.language", json!({"value": "en"}));
    let missing =
        "De starterbibliotheek is niet gevonden. Symbolen die het project gebruikt, kunnen ontbreken.";
    assert!(dutch.iter().any(|l| l == missing), "{dutch:?}");
    assert!(dutch[0].starts_with("Kies Project maken "), "{dutch:?}");
    assert!(dutch[1].starts_with("Het bestand is geïmporteerd"), "{dutch:?}");
    shell.shutdown();
}

#[test]
fn a_qelectrotech_project_is_imported_into_a_new_directory() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    // The import card says what Create project makes, each count with its plural, and gives its verdict; its
    // button is named for what it does. Nothing is written before it.
    let spec = ew_viewmodel::dialogs::spec(shell.dialog().expect("the import card"), &shell);
    assert_eq!(spec.title, "Import example.qet");
    assert_eq!(
        spec.body,
        [
            "Choose Create project to create a new project in the folder imported.ew, with 1 page, 0 devices and 0 connections.",
            "Everything in the file was imported."
        ]
    );
    assert_eq!(spec.primary.label, "Create project");
    assert!(!dir.exists(), "the card writes nothing");
    // A file without findings lists no group.
    let Some(ew_viewmodel::shell::Dialog::Start(StartDialog::ImportQet { groups, notes, .. })) =
        shell.dialog()
    else {
        panic!("the import card");
    };
    assert!(groups.is_empty(), "{groups:?}");
    // This shell finds the starter library, so the card has no note about it.
    assert!(notes.is_empty(), "{notes:?}");
    match run(&mut shell, "file.import_qet_apply", json!({})) {
        Outcome::Failed { message } => assert_eq!(
            message,
            "Creating the project from example.qet cannot be undone and needs \"confirm\": true."
        ),
        other => panic!("{other:?}"),
    }
    assert!(!dir.exists());
    done(&mut shell, "file.import_qet_apply", json!({ "confirm": true }));
    assert_eq!(shell.project_name(), Some("imported.ew"));
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert!(!shell.is_dirty());
    assert_eq!(shell.page_count(), 1);
    // The banner counts the migration report's findings, as the card does, with plural forms.
    assert_eq!(
        shell.banner(),
        Some("Imported example.qet: 1 page, 0 devices, 0 findings in the migration report.")
    );
    assert!(dir.join("manifest.json").is_file());
    // The new project opens on its migration report in Messages, a choice beside the
    // project's scheme.
    assert!(shell.messages_shows_migration());
    assert_eq!(shell.messages_scheme(), Some("Migration report"));
    done(&mut shell, "messages.migration", json!({ "on": false }));
    assert_eq!(shell.messages_scheme(), shell.messages_project_scheme());
    done(&mut shell, "messages.migration", json!({}));
    assert_eq!(shell.messages_scheme(), Some("Migration report"));
    shell.shutdown();
    let mut plain = tmp.shell();
    done(
        &mut plain,
        "file.new",
        json!({ "dir": path(&tmp.0.join("new.ew")) }),
    );
    assert!(!plain.messages_offers_migration());
    match run(&mut plain, "messages.migration", json!({})) {
        Outcome::Refused { reason: reason_key } => assert_eq!(reason_key, key!("reason-no-lineage")),
        other => panic!("{other:?}"),
    }
    plain.shutdown();
}

/// The migration report's EW-IMP-103 row offers its quick fix, and `messages.fix` previews it from
/// the report the pane shows.
#[test]
fn a_migration_report_row_previews_its_quick_fix() {
    use ew_viewmodel::navigators::{NavKind, NavRole};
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
    // The banner counts the migration report's findings (how many depends on what the importer maps, which
    // grows: the count is not pinned).
    let banner = shell.banner().unwrap_or_default().to_owned();
    assert!(
        banner.starts_with("Imported lamp-circuit.qet: 1 page, 4 devices, ")
            && banner.ends_with(" findings in the migration report."),
        "{banner}"
    );
    assert!(shell.messages_shows_migration());
    done(&mut shell, "messages.show", json!({"on": true}));
    let row = shell
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .expect("the Messages table")
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Finding && n.cells[1] == "EW-IMP-103")
        .cloned()
        .expect("an EW-IMP-103 row");
    assert_eq!(row.cells[5], "Unfreeze the tag");
    let rev = shell.revision();
    done(&mut shell, "messages.fix", json!({"key": row.key}));
    assert_eq!(shell.revision(), rev, "the fix is previewed first");
    let card = shell.property_grid().card().expect("the quick-fix card");
    assert_eq!(card.preview.name, "fields.set");
    shell.shutdown();
}

/// In the window the importer runs as a job: the step returns at once with the banner, and the job's end
/// opens the import card.
#[test]
fn the_window_imports_as_a_job() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut gui = tmp.gui();
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    assert_eq!(gui.banner(), Some("Importing example.qet…"));
    assert!(gui.dialog().is_none(), "the card waits for the job's end");
    assert!(gui.wait_jobs().is_empty());
    let spec = ew_viewmodel::dialogs::spec(gui.dialog().expect("the import card"), &gui);
    assert_eq!(spec.title, "Import example.qet");
    // The job's end takes the "Importing…" banner away while the card is open.
    assert_eq!(gui.banner(), None);
    assert!(!dir.exists(), "the card writes nothing");
}

/// The open project stays editable while the importer runs, so Apply asks the unsaved-changes
/// question again; Cancel keeps the edit and the import card, Save writes the edit and then applies the import.
#[test]
fn apply_asks_again_about_changes_made_while_the_importer_ran() {
    use ew_viewmodel::shell::ConfirmAnswer;
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let open = tmp.0.join("open.ew");
    let dir = tmp.0.join("imported.ew");
    let mut gui = tmp.gui();
    done(&mut gui, "file.new", json!({ "dir": path(&open) }));
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    // The job runs; the open project takes an edit meanwhile.
    done(
        &mut gui,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 2}}),
    );
    assert!(gui.is_dirty());
    assert!(gui.wait_jobs().is_empty());
    assert!(matches!(
        gui.dialog(),
        Some(Dialog::Start(StartDialog::ImportQet { .. }))
    ));
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    assert!(
        matches!(gui.dialog(), Some(Dialog::ConfirmDiscard { .. })),
        "{:?}",
        gui.dialog()
    );
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Cancel), Outcome::Done);
    assert!(matches!(
        gui.dialog(),
        Some(Dialog::Start(StartDialog::ImportQet { .. }))
    ));
    assert_eq!(gui.project_name(), Some("open.ew"));
    assert!(gui.is_dirty(), "the edit is kept");
    assert_eq!(gui.page_labels(), ["1", "2"]);
    assert!(!dir.exists());
    // Escape in the question returns to the card too.
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    done(&mut gui, "ui.dismiss", json!({}));
    assert!(matches!(
        gui.dialog(),
        Some(Dialog::Start(StartDialog::ImportQet { .. }))
    ));
    // Save, then the import applies.
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Save), Outcome::Done);
    assert_eq!(gui.project_name(), Some("imported.ew"));
    assert!(dir.join("manifest.json").is_file());
    gui.shutdown();
    let (saved, _) = Session::open_read_only(&open, VERSION).unwrap();
    assert_eq!(saved.page_labels(), ["1", "2"], "the edit was saved");
}

/// A dialog open when the import job ends stays open, and the import card opens when it closes; Apply of a
/// re-import with another dialog open is refused and closes nothing.
#[test]
fn the_import_card_waits_for_an_open_dialog() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut gui = tmp.gui();
    done(
        &mut gui,
        "file.new",
        json!({ "dir": path(&tmp.0.join("open.ew")) }),
    );
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    done(&mut gui, "help.about", json!({}));
    assert!(gui.wait_jobs().is_empty());
    assert_eq!(
        gui.dialog(),
        Some(&Dialog::About),
        "the job's end replaces no dialog"
    );
    assert_eq!(
        run(&mut gui, "file.reimport_qet_apply", json!({})),
        Outcome::refused(key!("reason-no-reimport"))
    );
    assert_eq!(gui.dialog(), Some(&Dialog::About), "the refusal closes nothing");
    done(&mut gui, "ui.dismiss", json!({}));
    gui.poll_jobs();
    let spec = ew_viewmodel::dialogs::spec(gui.dialog().expect("the import card"), &gui);
    assert_eq!(spec.title, "Import example.qet");
}

/// NFR-REL-12: an import whose job panics shows T1 in the banner, writes nothing, and the session goes
/// on: the next import opens its card.
#[test]
fn a_panicking_import_shows_t1_and_the_window_goes_on() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut shell = tmp.shell();
    shell.set_job_panic_for_tests(Some("import"));
    let t1 = "The importer stopped on an internal error while reading example.qet. Nothing was imported.";
    match run(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    ) {
        Outcome::Failed { message } => assert_eq!(message, t1),
        other => panic!("{other:?}"),
    }
    assert_eq!(shell.banner(), Some(t1));
    assert!(shell.dialog().is_none() && !dir.exists());
    shell.set_job_panic_for_tests(None);
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    assert!(shell.dialog().is_some(), "the next import opens its card");
}

/// A changed file without a project UUID asks T6; the re-import card shows T8 and its
/// row; Cancel leaves the project as it was; Apply is one undo step; a file of another project is refused with T7.
#[test]
fn a_qelectrotech_file_is_re_imported_into_the_open_project() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    done(&mut shell, "file.import_qet_apply", json!({ "confirm": true }));
    std::fs::write(&qet, QET.replace("First page", "Main page")).unwrap();
    let rev = shell.revision();
    done(&mut shell, "file.reimport_qet", json!({ "file": path(&qet) }));
    let spec = ew_viewmodel::dialogs::spec(shell.dialog().expect("the proposal"), &shell);
    assert_eq!(spec.title, "Re-import into the earlier import?");
    assert_eq!(
        spec.body,
        ["example.qet matches the earlier import of example.qet (100 % of its items)."]
    );
    assert_eq!(spec.primary.label, "Re-import");
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(shell.revision(), rev, "Cancel changes nothing");
    done(
        &mut shell,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    let spec = ew_viewmodel::dialogs::spec(shell.dialog().expect("the re-import card"), &shell);
    assert_eq!(spec.title, "Re-import example.qet");
    assert_eq!(
        spec.body,
        [
            "Re-import of example.qet: 0 added, 1 changed in the source, 0 kept with your changes, 0 changed on both sides and kept, 0 removed in the source and kept, 0 unchanged."
        ]
    );
    let Some(ew_viewmodel::shell::Dialog::Start(StartDialog::Reimport { rows, .. })) = shell.dialog() else {
        panic!("the re-import card");
    };
    assert_eq!(
        rows.iter()
            .map(ew_viewmodel::shell::text_words)
            .collect::<Vec<_>>(),
        ["Changed in the source: page 1"]
    );
    done(&mut shell, "ui.dismiss", json!({}));
    // A Dutch window names the record in Dutch.
    assert!(ew_viewmodel::strings::set_locale("nl"));
    done(
        &mut shell,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    let Some(ew_viewmodel::shell::Dialog::Start(StartDialog::Reimport { rows, .. })) = shell.dialog() else {
        panic!("the re-import card");
    };
    assert_eq!(
        rows.iter()
            .map(ew_viewmodel::shell::text_words)
            .collect::<Vec<_>>(),
        ["Gewijzigd in de bron: pagina 1"]
    );
    assert!(ew_viewmodel::strings::set_locale("en"));
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(shell.revision(), rev, "Cancel changes nothing");
    done(
        &mut shell,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    done(&mut shell, "messages.migration", json!({"on": false}));
    done(&mut shell, "file.reimport_qet_apply", json!({}));
    assert_eq!(
        shell.toast().map(|t| t.text.as_str()),
        Some("Re-imported example.qet.")
    );
    assert!(
        shell.messages_shows_migration(),
        "what the re-import found is in view"
    );
    assert_ne!(shell.revision(), rev);
    assert!(shell.is_dirty());
    done(&mut shell, "edit.undo", json!({}));
    assert!(!shell.is_dirty(), "Apply is one undo step");
    let other = tmp.0.join("other.qet");
    std::fs::write(&other, QET.replace("Example", "Other")).unwrap();
    match run(&mut shell, "file.reimport_qet", json!({ "file": path(&other) })) {
        Outcome::Failed { message } => assert_eq!(
            message,
            "other.qet is not an earlier import of this project. Import it into a new project instead."
        ),
        other => panic!("{other:?}"),
    }
    shell.shutdown();
}

/// Re-importing a file that matches the project says there is nothing to re-import, in both
/// languages, its Apply disabled with the reason, and Apply refused with the card kept; nothing is written.
#[test]
fn an_identical_re_import_says_there_is_nothing_to_re_import() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    done(&mut shell, "file.import_qet_apply", json!({ "confirm": true }));
    let rev = shell.revision();
    for (locale, body, reason) in [
        (
            "en",
            "Nothing to re-import. The file has not changed since the last import.",
            "There are no changes for the project in the file",
        ),
        (
            "nl",
            "Niets opnieuw te importeren. Het bestand is niet gewijzigd sinds de laatste import.",
            "Het bestand bevat geen wijzigingen voor het project",
        ),
    ] {
        assert!(ew_viewmodel::strings::set_locale(locale));
        done(
            &mut shell,
            "file.reimport_qet",
            json!({ "file": path(&qet), "accept": true }),
        );
        let spec = ew_viewmodel::dialogs::spec(shell.dialog().expect("the re-import card"), &shell);
        assert_eq!(spec.body, [body]);
        assert_eq!(spec.primary.disabled.as_deref(), Some(reason));
        match run(&mut shell, "file.reimport_qet_apply", json!({})) {
            Outcome::Refused { reason: reason_key } => {
                assert_eq!(reason_key.key(), "reason-table-import-nothing")
            }
            other => panic!("{other:?}"),
        }
        assert!(
            matches!(shell.dialog(), Some(Dialog::Start(StartDialog::Reimport { .. }))),
            "the card stays"
        );
        done(&mut shell, "ui.dismiss", json!({}));
    }
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert_eq!(shell.revision(), rev, "nothing is written");
    shell.shutdown();
}

/// After the user edited an imported record, re-importing the unchanged file says the file has
/// not changed since its last import and counts the record kept with the user's changes, in both languages.
#[test]
fn an_unchanged_re_import_counts_the_records_kept_with_your_changes() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&dir) }),
    );
    done(&mut shell, "file.import_qet_apply", json!({ "confirm": true }));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [{"ref": "folio:1"}],
            "path": "title", "value": "Main page"}}),
    );
    for (locale, body) in [
        (
            "en",
            "Nothing to re-import. The file has not changed since the last import. 1 kept with your changes.",
        ),
        (
            "nl",
            "Niets opnieuw te importeren. Het bestand is niet gewijzigd sinds de laatste import. 1 behouden met uw wijzigingen.",
        ),
    ] {
        assert!(ew_viewmodel::strings::set_locale(locale));
        done(
            &mut shell,
            "file.reimport_qet",
            json!({ "file": path(&qet), "accept": true }),
        );
        let spec = ew_viewmodel::dialogs::spec(shell.dialog().expect("the re-import card"), &shell);
        assert_eq!(spec.body, [body]);
        assert!(spec.primary.disabled.is_some(), "Apply is disabled");
        done(&mut shell, "ui.dismiss", json!({}));
    }
    assert!(ew_viewmodel::strings::set_locale("en"));
    shell.shutdown();
}

/// In the window the re-import's importer runs as a job: the step returns at once with the banner, the job's
/// end shows the proposal (T6), and its Re-import ends in the card.
#[test]
fn the_window_re_imports_as_a_job() {
    let tmp = Tmp::new(STEM);
    let qet = example_qet(&tmp);
    let mut gui = tmp.gui();
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&tmp.0.join("imported.ew")) }),
    );
    assert!(gui.wait_jobs().is_empty());
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    std::fs::write(&qet, QET.replace("First page", "Main page")).unwrap();
    done(&mut gui, "file.reimport_qet", json!({ "file": path(&qet) }));
    assert_eq!(gui.banner(), Some("Importing example.qet…"));
    assert!(gui.dialog().is_none(), "the proposal waits for the job's end");
    assert!(gui.wait_jobs().is_empty());
    assert!(
        matches!(
            gui.dialog(),
            Some(Dialog::Start(StartDialog::ReimportMatch { .. }))
        ),
        "{:?}",
        gui.dialog()
    );
    done(
        &mut gui,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    assert!(gui.wait_jobs().is_empty());
    let Some(Dialog::Start(StartDialog::Reimport { rows, .. })) = gui.dialog() else {
        panic!("the re-import card: {:?}", gui.dialog());
    };
    assert_eq!(
        rows.iter()
            .map(ew_viewmodel::shell::text_words)
            .collect::<Vec<_>>(),
        ["Changed in the source: page 1"]
    );
    assert_eq!(gui.banner(), None, "the job's end takes its banner away");
    gui.shutdown();
}

/// An imported project open in the window with `example.qet` changed since, so that a re-import proposes T6.
fn imported_and_changed(tmp: &Tmp) -> (ShellModel, PathBuf) {
    let qet = example_qet(tmp);
    let mut gui = tmp.gui();
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&tmp.0.join("imported.ew")) }),
    );
    assert!(gui.wait_jobs().is_empty());
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    std::fs::write(&qet, QET.replace("First page", "Main page")).unwrap();
    (gui, qet)
}

/// A re-import job that ends while the import card's unsaved-changes question is open leaves the
/// question; the proposal (T6) opens when the dialogs close, and a later, unrelated Cancel brings nothing back.
#[test]
fn the_reimport_proposal_waits_for_an_open_dialog() {
    use ew_viewmodel::shell::ConfirmAnswer;
    let tmp = Tmp::new(STEM);
    let (mut gui, qet) = imported_and_changed(&tmp);
    let other = tmp.0.join("other.qet");
    std::fs::write(&other, QET.replace("Example", "Other")).unwrap();
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&other), "dir": path(&tmp.0.join("other.ew")) }),
    );
    // The open project takes an edit while the importer runs.
    done(
        &mut gui,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 2}}),
    );
    assert!(gui.wait_jobs().is_empty());
    assert!(matches!(
        gui.dialog(),
        Some(Dialog::Start(StartDialog::ImportQet { .. }))
    ));
    done(&mut gui, "file.reimport_qet", json!({ "file": path(&qet) }));
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    assert!(matches!(gui.dialog(), Some(Dialog::ConfirmDiscard { .. })));
    assert!(gui.wait_jobs().is_empty());
    assert!(
        matches!(gui.dialog(), Some(Dialog::ConfirmDiscard { .. })),
        "the question stays: {:?}",
        gui.dialog()
    );
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Cancel), Outcome::Done);
    assert!(matches!(
        gui.dialog(),
        Some(Dialog::Start(StartDialog::ImportQet { .. }))
    ));
    done(&mut gui, "ui.dismiss", json!({}));
    gui.poll_jobs();
    assert!(
        matches!(
            gui.dialog(),
            Some(Dialog::Start(StartDialog::ReimportMatch { .. }))
        ),
        "{:?}",
        gui.dialog()
    );
    done(&mut gui, "ui.dismiss", json!({}));
    // An unrelated question and its Cancel bring nothing back.
    let _ = run(&mut gui, "file.close", json!({}));
    assert!(matches!(gui.dialog(), Some(Dialog::ConfirmDiscard { .. })));
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Cancel), Outcome::Done);
    gui.poll_jobs();
    assert_eq!(gui.dialog(), None);
    gui.shutdown();
}

/// A re-import job whose project closed meanwhile is dropped whatever its end, a panic too, and
/// takes away only its own "Importing…" banner.
#[test]
fn a_reimport_of_a_closed_project_is_dropped_whatever_its_end() {
    let tmp = Tmp::new(STEM);
    let (mut gui, qet) = imported_and_changed(&tmp);
    gui.set_job_panic_for_tests(Some("reimport"));
    done(&mut gui, "file.reimport_qet", json!({ "file": path(&qet) }));
    assert_eq!(gui.banner(), Some("Importing example.qet…"));
    done(&mut gui, "file.close", json!({ "discard": true }));
    assert!(gui.wait_jobs().is_empty());
    assert_eq!(
        (gui.banner(), gui.dialog()),
        (None, None),
        "no T1 for a closed project"
    );
    gui.shutdown();
    // A job that ends well leaves another import's banner.
    let tmp = Tmp::new(STEM);
    let (mut gui, qet) = imported_and_changed(&tmp);
    done(&mut gui, "file.reimport_qet", json!({ "file": path(&qet) }));
    done(&mut gui, "file.close", json!({ "discard": true }));
    let other = qet.with_file_name("other.qet");
    std::fs::write(&other, QET.replace("Example", "Other")).unwrap();
    done(
        &mut gui,
        "file.import_qet",
        json!({ "file": path(&other), "dir": path(&other.with_file_name("other.ew")) }),
    );
    let importing = gui.banner().map(str::to_owned);
    assert_eq!(importing.as_deref(), Some("Importing other.qet…"));
    let _ = gui.wait_jobs();
    assert!(
        matches!(gui.dialog(), Some(Dialog::Start(StartDialog::ImportQet { .. }))),
        "{:?}",
        gui.dialog()
    );
    // The other import's end takes its own banner away once its card is open; the closed project's
    // job takes only a banner of its own file ("Importing example.qet…").
    assert_eq!(gui.banner(), None, "the other import's own end took its banner");
    gui.shutdown();
}

/// The re-import's proposal is its project's: after a close, an `accept: true` for the same file in
/// another project is refused in words (T7), in English and in Dutch, and imports nothing.
#[test]
fn a_reimport_proposal_of_a_closed_project_is_not_accepted_in_another() {
    for (language, refusal) in [
        (
            "en",
            "example.qet is not an earlier import of this project. Import it into a new project instead.",
        ),
        (
            "nl",
            "example.qet is geen eerdere import van dit project. Importeer het in een nieuw project.",
        ),
    ] {
        let tmp = Tmp::new(STEM);
        let (mut gui, qet) = imported_and_changed(&tmp);
        assert!(ew_viewmodel::strings::set_locale(language));
        done(&mut gui, "file.reimport_qet", json!({ "file": path(&qet) }));
        assert!(gui.wait_jobs().is_empty());
        assert!(matches!(
            gui.dialog(),
            Some(Dialog::Start(StartDialog::ReimportMatch { .. }))
        ));
        done(&mut gui, "ui.dismiss", json!({}));
        done(&mut gui, "file.close", json!({ "discard": true }));
        done(&mut gui, "file.new", json!({ "dir": path(&tmp.0.join("b.ew")) }));
        let rev = gui.revision();
        let _ = run(
            &mut gui,
            "file.reimport_qet",
            json!({ "file": path(&qet), "accept": true }),
        );
        assert!(gui.wait_jobs().is_empty());
        assert_eq!((gui.banner(), gui.dialog()), (Some(refusal), None), "{language}");
        assert_eq!(gui.revision(), rev);
        assert!(ew_viewmodel::strings::set_locale("en"));
        gui.shutdown();
    }
}

#[test]
fn an_import_that_cannot_be_read_fails_without_a_path() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    let missing = tmp.0.join("nope.qet");
    match run(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&missing), "dir": path(&tmp.0.join("x.ew")) }),
    ) {
        Outcome::Failed { message } => {
            assert_eq!(message, "Cannot read nope.qet.");
        }
        other => panic!("{other:?}"),
    }
    let bad = tmp.0.join("bad.qet");
    std::fs::write(&bad, "<notaproject/>").unwrap();
    match run(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&bad), "dir": path(&tmp.0.join("y.ew")) }),
    ) {
        Outcome::Failed { message } => {
            assert!(message.starts_with("Cannot import bad.qet"), "{message}");
            assert!(!message.contains(&path(&tmp.0)), "{message}");
        }
        other => panic!("{other:?}"),
    }
    assert!(!shell.has_project());
    // The GUI asks for the file first, then for the directory.
    let mut gui = tmp.gui();
    done(&mut gui, "file.import_qet", json!({}));
    let first = gui.take_prompt().unwrap();
    assert_eq!(first.param, "file");
    done(&mut gui, "file.import_qet", json!({ "file": path(&bad) }));
    assert_eq!(gui.take_prompt().unwrap().param, "dir");
}

/// An imported project holds its pages' texts from its first edit on (doc 06a §5.5 rule 8), not only once it is opened
/// again: a note written over a button's tag makes the tag step aside, to a place the program keeps.
#[test]
fn an_imported_project_holds_its_texts() {
    let tmp = Tmp::new("import-holds-texts");
    let qet = example_qet(&tmp);
    let dir = tmp.0.join("imported.ew");
    let mut shell = tmp.shell();
    let file = json!({ "file": path(&qet), "dir": path(&dir) });
    done(&mut shell, "file.import_qet", file);
    done(&mut shell, "file.import_qet_apply", json!({ "confirm": true }));
    done(&mut shell, "tool.place", json!({}));
    done(
        &mut shell,
        "place.pick",
        json!({"part": "EW-GEN-PB-1", "letter": "S"}),
    );
    done(&mut shell, "cursor.set", json!({"x_mm": 100.0, "y_mm": 100.0}));
    done(&mut shell, "canvas.activate", json!({}));
    let page = shell.canvas().expect("the page").page().clone();
    let tag = *page.texts.first().expect("the button's tag");
    let (at, page) = (tag.rect.min(), page.tables.page.to_string());
    let note = json!({"page": page, "kind": {"free_text": {"text": "NOTE", "at": [at.x.0, at.y.0]}}});
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "item.place", "params": note}),
    );
    let page = shell.canvas().expect("the page").page().clone();
    let now = page.texts.iter().find(|t| (t.rep, t.slot) == (tag.rep, tag.slot));
    assert!(now.is_some_and(|t| t.kept && t.rect != tag.rect), "{now:?}");
    shell.shutdown();
}
