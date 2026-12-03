// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell model on temporary directories: New project, the sample project, the
//! QElectroTech import and the tutorials copy, the journal discard, first run, the
//! company-standard wizard with its preview, workspaces, F1 and the quick switches.

use crate::common::Tmp;
use ew_testdir::{CONTENT, SAMPLE};
use ew_viewmodel::key;

use std::path::{Path, PathBuf};

use ew_api::Session;
use ew_viewmodel::shell::{AccessMode, Dialog, Mode, Outcome, Resources, ShellConfig, ShellModel};
use serde_json::{Value, json};

const VERSION: &str = "0.0.0-test";

/// The directory stem of this module's temporary directories.
const STEM: &str = "ew-vm2-test";

fn resources() -> Resources {
    Resources {
        sample_dir: Some(PathBuf::from(SAMPLE)),
        content_dir: Some(PathBuf::from(CONTENT)),
        docs_dir: None,
        notices_file: None,
        privacy_file: None,
    }
}

/// The shell models of a temporary directory.
trait ShellTmp {
    fn config_with_resources(&self) -> ShellConfig;
    fn shell(&self) -> ShellModel;
    fn gui(&self) -> ShellModel;
}

impl ShellTmp for Tmp {
    fn config_with_resources(&self) -> ShellConfig {
        ShellConfig::in_dir(&self.0.join("config"), VERSION).with_resources(resources())
    }

    fn shell(&self) -> ShellModel {
        ShellModel::new(Mode::Headless, self.config_with_resources())
    }

    fn gui(&self) -> ShellModel {
        ShellModel::new(Mode::Gui, self.config_with_resources())
    }
}

fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn run(shell: &mut ShellModel, action: &str, params: Value) -> Outcome {
    shell.dispatch(action, &params)
}

fn done(shell: &mut ShellModel, action: &str, params: Value) {
    let out = run(shell, action, params);
    assert_eq!(out, Outcome::Done, "{action}: {out:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// New, sample, import, tutorials

#[test]
fn a_new_project_starts_from_the_builtin_basic_project_and_is_saved_at_once() {
    let tmp = Tmp::new(STEM);
    let dir = tmp.0.join("first.ew");
    let mut shell = tmp.shell();
    done(&mut shell, "file.new", json!({ "dir": path(&dir) }));
    assert_eq!(shell.project_name(), Some("first.ew"));
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert!(!shell.is_dirty());
    assert_eq!(shell.page_labels(), ["1"]);
    assert!(!shell.can_undo());
    assert!(dir.join("manifest.json").is_file(), "written at once");
    assert_eq!(shell.start_page().recent[0].name, "first.ew");
    assert_eq!(shell.start_page().recent.len(), 1);
    // The new project edits and saves like any other.
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 2}}),
    );
    assert!(shell.is_dirty());
    done(&mut shell, "file.save", json!({}));
    assert_eq!(shell.page_labels(), ["1", "2"]);
    done(&mut shell, "file.close", json!({}));
    let (reopened, _) = Session::open_read_only(&dir, VERSION).unwrap();
    assert_eq!(reopened.page_labels(), ["1", "2"]);
}

/// New project proposes the person's projects folder, whatever was open last: after a tutorial's practice project under
/// `Tutorials` it proposed `Tutorials` (and a new project was made there).
#[test]
fn new_project_proposes_the_projects_folder_after_a_tutorial() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.gui();
    let projects = tmp.0.join("config").join("projects");
    let practice = projects.join("Tutorials").join("first-page-1");
    done(&mut shell, "file.new", json!({ "dir": path(&practice) }));
    done(&mut shell, "file.close", json!({}));
    done(&mut shell, "file.new", json!({}));
    let Some(Dialog::NewProject(d)) = shell.dialog() else {
        panic!("the New project dialog: {:?}", shell.dialog());
    };
    assert_eq!(Path::new(&d.folder), projects.as_path());
    done(&mut shell, "ui.dismiss", json!({}));
    shell.shutdown();
}

#[test]
fn new_project_opens_its_dialog_in_the_gui_and_guards_unsaved_changes() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.gui();
    done(&mut shell, "file.new", json!({}));
    assert!(matches!(shell.dialog(), Some(Dialog::NewProject(_))));
    assert!(shell.take_prompt().is_none(), "the dialog asks, no folder prompt");
    done(&mut shell, "ui.dismiss", json!({}));
    // A dirty project asks first.
    let first = tmp.0.join("a.ew");
    done(&mut shell, "file.new", json!({ "dir": path(&first) }));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 2}}),
    );
    assert!(shell.is_dirty());
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("b.ew")) }),
    );
    assert!(matches!(shell.dialog(), Some(Dialog::ConfirmDiscard { .. })));
    assert_eq!(shell.project_name(), Some("a.ew"), "nothing happened yet");
    shell.shutdown();
}

#[test]
fn a_directory_with_anything_in_it_is_refused_before_the_open_project_closes() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("open.ew")) }),
    );
    let taken = tmp.0.join("taken");
    std::fs::create_dir_all(&taken).unwrap();
    std::fs::write(taken.join("notes.txt"), "mine").unwrap();
    let qet = example_qet(&tmp);
    let not_empty = |out: Outcome| match out {
        Outcome::Failed { message } => {
            assert!(message.contains("not empty"), "{message}");
            assert!(!message.contains(&path(&taken)), "{message}");
        }
        other => panic!("{other:?}"),
    };
    not_empty(run(&mut shell, "file.new", json!({ "dir": path(&taken) })));
    not_empty(run(&mut shell, "help.tutorials", json!({ "dir": path(&taken) })));
    not_empty(run(
        &mut shell,
        "file.import_qet",
        json!({ "file": path(&qet), "dir": path(&taken) }),
    ));
    assert_eq!(
        shell.project_name(),
        Some("open.ew"),
        "the open project was not closed"
    );
    done(&mut shell, "tools.company_standard", json!({}));
    not_empty(run(&mut shell, "wizard.finish", json!({ "dir": path(&taken) })));
    assert!(shell.wizard().is_some(), "the wizard stays open");
    assert!(
        shell
            .wizard()
            .unwrap()
            .error()
            .is_some_and(|e| e.contains("not empty"))
    );
    assert_eq!(shell.project_name(), Some("open.ew"));
    // Nothing was written: the directory holds what it held.
    let names: Vec<_> = std::fs::read_dir(&taken)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["notes.txt"]);
    // An empty directory and an absent one are fine.
    let empty = tmp.0.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    done(&mut shell, "wizard.cancel", json!({}));
    done(&mut shell, "file.new", json!({ "dir": path(&empty) }));
    assert_eq!(shell.project_name(), Some("empty"));
    shell.shutdown();
}

#[test]
fn the_sample_project_opens_read_only_and_save_as_makes_a_copy() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "file.open_sample", json!({}));
    assert_eq!(shell.project_name(), Some("sample.ew"));
    assert!(matches!(
        shell.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-sample")
    ));
    assert!(shell.banner().unwrap_or_default().contains("sample project"));
    assert!(
        shell.settings().recent.is_empty(),
        "the sample is no recent project"
    );
    assert_eq!(
        run(&mut shell, "file.save", json!({})),
        Outcome::refused(key!("reason-read-only"))
    );
    assert!(
        !Path::new(SAMPLE).join(".~ew.lock").exists(),
        "no lock in the installation"
    );
    let copy = tmp.0.join("mine.ew");
    done(&mut shell, "file.save_as", json!({ "dir": path(&copy) }));
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert_eq!(shell.project_name(), Some("mine.ew"));
    shell.shutdown();
}

#[test]
fn without_a_sample_the_action_is_refused_and_the_tutorials_page_still_opens() {
    let tmp = Tmp::new(STEM);
    let mut config = tmp.config_with_resources();
    config.resources.sample_dir = None;
    let mut shell = ShellModel::new(Mode::Headless, config);
    assert!(!shell.has_sample());
    match run(&mut shell, "file.open_sample", json!({})) {
        Outcome::Refused { reason } => assert_eq!(
            ew_viewmodel::strings::render(&reason),
            "The sample project is not installed."
        ),
        other => panic!("{other:?}"),
    }
    done(&mut shell, "help.tutorials", json!({}));
    assert_eq!(shell.last_help(), Some("tutorials/index.html"));
}

#[test]
fn the_tutorials_open_a_fresh_copy_of_the_sample_project() {
    let tmp = Tmp::new(STEM);
    let dir = tmp.0.join("tutorial.ew");
    let mut shell = tmp.shell();
    done(&mut shell, "help.tutorials", json!({ "dir": path(&dir) }));
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert_eq!(shell.project_name(), Some("tutorial.ew"));
    let (sample, _) = Session::open_read_only(Path::new(SAMPLE), VERSION).unwrap();
    assert_eq!(shell.page_labels(), sample.page_labels().as_slice());
    assert_eq!(shell.last_help(), Some("tutorials/index.html"));
    // Without an installed guide no page is asked for, so no banner covers the copy; the status
    // bar says once that the guide is not installed, until the project changes.
    assert!(shell.doc_request().is_none());
    assert_eq!(
        shell.banner(),
        Some("A fresh copy of the sample project was made for the tutorials.")
    );
    let state = |s: &ShellModel| ew_viewmodel::status::bar(s, false)[0].text.clone();
    assert_eq!(
        state(&shell),
        "The guide is not installed with this copy of the program"
    );
    done(
        &mut shell,
        "page.new",
        json!({"folio": "999", "type": "multi_line", "title": "Extra"}),
    );
    assert_eq!(state(&shell), "Ready");
    shell.shutdown();
}

/// Help ▸ Tutorials offers each tutorial its own start: the first a new project from the basic
/// project, the reports tutorial the sample's copy, the others their page alone; each opens its own page. With a
/// project open the practice project opens in a second window and the open project stays.
#[test]
fn each_tutorial_has_its_own_start() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    use ew_viewmodel::actions::{Menu, MenuEntry, Submenu, menu_model};
    let help = menu_model(&shell)
        .into_iter()
        .find(|m| m.menu == Menu::Help)
        .expect("the Help menu");
    let items: Vec<(String, Value)> = help
        .entries
        .into_iter()
        .find_map(|e| match e {
            MenuEntry::Submenu {
                submenu: Submenu::Tutorials,
                label,
                items,
            } => {
                assert_eq!(label, "Tutorials");
                Some(items)
            }
            _ => None,
        })
        .expect("Help ▸ Tutorials")
        .into_iter()
        .map(|i| (i.label, i.params))
        .collect();
    // The guide's tutorials, each with its start; the list grows with the guide.
    for item in [
        (
            "A first schematic page with potentials".to_owned(),
            json!({"tutorial": "first-page"}),
        ),
        (
            "A terminal strip and a cable".to_owned(),
            json!({"tutorial": "terminal-strip-and-cable"}),
        ),
        (
            "Reports and PDF".to_owned(),
            json!({"tutorial": "reports-and-pdf"}),
        ),
        (
            "Importing a QElectroTech project".to_owned(),
            json!({"tutorial": "import-qet"}),
        ),
        (
            "Draw a six-pin power block".to_owned(),
            json!({"tutorial": "symbol-editor"}),
        ),
    ] {
        assert!(items.contains(&item), "{item:?} in {items:?}");
    }
    let first = tmp.0.join("first.ew");
    done(
        &mut shell,
        "help.tutorials",
        json!({ "tutorial": "first-page", "dir": path(&first) }),
    );
    assert_eq!(shell.project_name(), Some("first.ew"));
    assert_eq!(shell.page_labels().len(), 1, "an empty basic project");
    assert_eq!(shell.last_help(), Some("tutorials/first-page.html"));
    let reports = tmp.0.join("reports.ew");
    done(
        &mut shell,
        "help.tutorials",
        json!({ "tutorial": "reports-and-pdf", "dir": path(&reports) }),
    );
    assert_eq!(shell.project_name(), Some("first.ew"), "the open project stays");
    assert_eq!(shell.window_request(), Some(reports.as_path()));
    let (sample, _) = Session::open_read_only(Path::new(SAMPLE), VERSION).unwrap();
    let (copy, _) = Session::open_read_only(&reports, VERSION).unwrap();
    assert_eq!(copy.page_labels(), sample.page_labels());
    assert_eq!(shell.last_help(), Some("tutorials/reports-and-pdf.html"));
    done(&mut shell, "help.tutorials", json!({ "tutorial": "import-qet" }));
    assert_eq!(shell.project_name(), Some("first.ew"), "no project of its own");
    assert_eq!(shell.last_help(), Some("tutorials/import-qet.html"));
    shell.shutdown();
}

const QET: &str = r#"<project version="0.100" title="Example">
<diagram title="First page" folio="1" cols="17" colsize="60" rows="8" rowsize="80" height="640"/>
</project>"#;

/// `example.qet` with the one-page project `QET` in the temporary directory.
fn example_qet(tmp: &Tmp) -> PathBuf {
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
    let missing = "The starter library was not found; symbols the project refers to may be missing.";
    assert!(spec.body.iter().any(|l| l == missing), "{:?}", spec.body);
    assert!(
        spec.body[0]
            .starts_with("Create project makes a new project in the folder imported.ew, with 1 page, "),
        "{:?}",
        spec.body
    );
    assert_eq!(spec.primary.label, "Create project");
    let Dialog::ImportQet { groups, verdict, .. } = &dialog else {
        panic!("the import card");
    };
    // The headings in the order of what they ask, each kind as "<count> × <rule's title>".
    let known = ["Needs a fix", "Worth a look", "For your information"];
    let headings: Vec<&str> = groups.iter().map(|g| g.heading.as_str()).collect();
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
            .rows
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
        assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{:?}", group.rows);
    }
    // The verdict follows the most severe group.
    let expected = if headings[0] == known[0] {
        "The file was imported, but "
    } else {
        "The file was imported. "
    };
    assert!(verdict.starts_with(expected), "{verdict}");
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
            "Create project makes a new project in the folder imported.ew, with 1 page, 0 devices and 0 connections.",
            "Everything in the file was imported."
        ]
    );
    assert_eq!(spec.primary.label, "Create project");
    assert!(!dir.exists(), "the card writes nothing");
    // A file without findings lists no group.
    let Some(ew_viewmodel::shell::Dialog::ImportQet { groups, note, .. }) = shell.dialog() else {
        panic!("the import card");
    };
    assert!(groups.is_empty(), "{groups:?}");
    // This shell finds the starter library, so the card has no note about it.
    assert_eq!(note, &None);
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
    let card = shell.properties().card().expect("the quick-fix card");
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
    assert!(matches!(gui.dialog(), Some(Dialog::ImportQet { .. })));
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    assert!(
        matches!(gui.dialog(), Some(Dialog::ConfirmDiscard { .. })),
        "{:?}",
        gui.dialog()
    );
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Cancel), Outcome::Done);
    assert!(matches!(gui.dialog(), Some(Dialog::ImportQet { .. })));
    assert_eq!(gui.project_name(), Some("open.ew"));
    assert!(gui.is_dirty(), "the edit is kept");
    assert_eq!(gui.page_labels(), ["1", "2"]);
    assert!(!dir.exists());
    // Escape in the question returns to the card too.
    done(&mut gui, "file.import_qet_apply", json!({ "confirm": true }));
    done(&mut gui, "ui.dismiss", json!({}));
    assert!(matches!(gui.dialog(), Some(Dialog::ImportQet { .. })));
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
    let t1 = "The importer stopped on an internal error while reading example.qet; nothing was imported.";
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
    assert_eq!(spec.title, "Re-import it into that import?");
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
    let Some(ew_viewmodel::shell::Dialog::Reimport { rows, .. }) = shell.dialog() else {
        panic!("the re-import card");
    };
    assert_eq!(rows, &["Changed in the source: page 1".to_owned()]);
    done(&mut shell, "ui.dismiss", json!({}));
    // A Dutch window names the record in Dutch.
    assert!(ew_viewmodel::strings::set_locale("nl"));
    done(
        &mut shell,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    let Some(ew_viewmodel::shell::Dialog::Reimport { rows, .. }) = shell.dialog() else {
        panic!("the re-import card");
    };
    assert_eq!(rows, &["Gewijzigd in de bron: pagina 1".to_owned()]);
    assert!(ew_viewmodel::strings::set_locale("en"));
    done(&mut shell, "ui.dismiss", json!({}));
    assert_eq!(shell.revision(), rev, "Cancel changes nothing");
    done(
        &mut shell,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    done(&mut shell, "file.reimport_qet_apply", json!({}));
    assert_eq!(
        shell.toast().map(|t| t.text.as_str()),
        Some("Re-imported example.qet.")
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
            "other.qet is not an earlier import of this project; import it into a new project instead."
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
            "Nothing to re-import: the file has not changed since its last import.",
            "The file changes nothing in the project",
        ),
        (
            "nl",
            "Niets opnieuw te importeren: het bestand is niet gewijzigd sinds de laatste import.",
            "Het bestand wijzigt niets in het project",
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
            matches!(shell.dialog(), Some(Dialog::Reimport { .. })),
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
            "Nothing to re-import: the file has not changed since its last import; 1 kept with your changes.",
        ),
        (
            "nl",
            "Niets opnieuw te importeren: het bestand is niet gewijzigd sinds de laatste import; 1 behouden met uw \
             wijzigingen.",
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
        matches!(gui.dialog(), Some(Dialog::ReimportMatch { .. })),
        "{:?}",
        gui.dialog()
    );
    done(
        &mut gui,
        "file.reimport_qet",
        json!({ "file": path(&qet), "accept": true }),
    );
    assert!(gui.wait_jobs().is_empty());
    let Some(Dialog::Reimport { rows, .. }) = gui.dialog() else {
        panic!("the re-import card: {:?}", gui.dialog());
    };
    assert_eq!(rows, &["Changed in the source: page 1".to_owned()]);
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
    assert!(matches!(gui.dialog(), Some(Dialog::ImportQet { .. })));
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
    assert!(matches!(gui.dialog(), Some(Dialog::ImportQet { .. })));
    done(&mut gui, "ui.dismiss", json!({}));
    gui.poll_jobs();
    assert!(
        matches!(gui.dialog(), Some(Dialog::ReimportMatch { .. })),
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
        matches!(gui.dialog(), Some(Dialog::ImportQet { .. })),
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
            "example.qet is not an earlier import of this project; import it into a new project instead.",
        ),
        (
            "nl",
            "example.qet is geen eerdere import van dit project; importeer het in een nieuw project.",
        ),
    ] {
        let tmp = Tmp::new(STEM);
        let (mut gui, qet) = imported_and_changed(&tmp);
        assert!(ew_viewmodel::strings::set_locale(language));
        done(&mut gui, "file.reimport_qet", json!({ "file": path(&qet) }));
        assert!(gui.wait_jobs().is_empty());
        assert!(matches!(gui.dialog(), Some(Dialog::ReimportMatch { .. })));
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

// ---------------------------------------------------------------------------------------------------------------
// Discarding the journal of an earlier session

fn crash_with_an_edit(tmp: &Tmp, dir: &Path) {
    let mut crashed = tmp.shell();
    done(&mut crashed, "file.open", json!({ "dir": path(dir) }));
    done(
        &mut crashed,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 996}}),
    );
    // Dropped without `shutdown`: the journal stays, like after a crash.
}

fn copy_sample(to: &Path) {
    ew_testdir::copy_dir(Path::new(SAMPLE), to);
}

#[test]
fn the_journal_of_an_earlier_session_is_discarded_after_a_confirmation() {
    let tmp = Tmp::new(STEM);
    let dir = tmp.0.join("g.ew");
    copy_sample(&dir);
    crash_with_an_edit(&tmp, &dir);

    // The GUI asks.
    let mut gui = tmp.gui();
    done(&mut gui, "file.open", json!({ "dir": path(&dir) }));
    assert!(gui.can_discard_journal());
    done(&mut gui, "file.discard_journal", json!({}));
    assert!(matches!(gui.dialog(), Some(Dialog::ConfirmJournalDiscard)));
    assert!(gui.can_discard_journal(), "asking changes nothing");
    gui.shutdown();

    // A script must say that it confirms.
    let mut shell = tmp.shell();
    done(&mut shell, "file.open", json!({ "dir": path(&dir) }));
    match run(&mut shell, "file.discard_journal", json!({})) {
        Outcome::Failed { message } => assert!(message.contains("\"confirm\": true"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(shell.can_discard_journal());
    done(&mut shell, "file.discard_journal", json!({ "confirm": true }));
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert!(!shell.can_discard_journal());
    assert!(shell.toast().is_some_and(|t| t.text.contains("discarded")));
    assert!(
        !shell.page_labels().iter().any(|l| l == "996"),
        "the edit is gone"
    );
    // The project edits now, and the next open finds no journal.
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 997}}),
    );
    done(&mut shell, "file.save", json!({}));
    done(&mut shell, "file.close", json!({}));
    done(&mut shell, "file.open", json!({ "dir": path(&dir) }));
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert!(shell.page_labels().iter().any(|l| l == "997"));
    shell.shutdown();
}

#[test]
fn the_discard_is_refused_without_a_leftover_journal() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    assert_eq!(
        run(&mut shell, "file.discard_journal", json!({"confirm": true})),
        Outcome::refused(key!("reason-no-journal"))
    );
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("p.ew")) }),
    );
    assert_eq!(
        run(&mut shell, "file.discard_journal", json!({"confirm": true})),
        Outcome::refused(key!("reason-no-journal"))
    );
    shell.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------
// First run

#[test]
fn the_first_run_flow_records_its_answers_in_the_settings() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    assert!(
        shell.first_run().is_none(),
        "the headless mode never starts it by itself"
    );
    shell.start_first_run_if_needed();
    assert!(shell.first_run().is_some());
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "language", "value": "en"}),
    );
    done(&mut shell, "first_run.next", json!({}));
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "comes_from", "value": "kicad"}),
    );
    assert_eq!(shell.settings().comes_from, "kicad");
    assert_eq!(shell.settings().keymap, "kicad", "step 2 sets the keymap preset");
    done(&mut shell, "first_run.next", json!({}));
    assert!(
        !shell.settings().update_check,
        "the update check is off by default"
    );
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "update_check", "value": true}),
    );
    done(&mut shell, "first_run.next", json!({}));
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "theme", "value": "dark"}),
    );
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "ui_scale", "value": 1.5}),
    );
    done(&mut shell, "first_run.next", json!({}));
    done(&mut shell, "first_run.next", json!({}));
    assert_eq!(
        shell.first_run().unwrap().step,
        ew_viewmodel::first_run::FirstRunStep::Appearance,
        "clamped at the last step"
    );
    done(&mut shell, "first_run.back", json!({}));
    done(&mut shell, "first_run.next", json!({}));
    done(&mut shell, "first_run.finish", json!({}));
    assert!(shell.first_run().is_none());
    assert_eq!(
        shell.screen(),
        ew_viewmodel::shell::Screen::Start,
        "the flow ends on the start page"
    );
    assert!(shell.settings().first_run_done);
    assert_eq!(shell.settings().theme, "dark");
    assert_eq!(shell.settings().ui_scale, 1.5);
    // A second shell reads the answers, and the flow does not start again.
    let mut again = tmp.shell();
    assert_eq!(again.settings().comes_from, "kicad");
    assert!(again.settings().update_check);
    again.start_first_run_if_needed();
    assert!(again.first_run().is_none());
    // Help, First-run setup runs it again, at a step of the caller's choice.
    done(&mut again, "help.first_run", json!({"step": "privacy"}));
    assert_eq!(
        again.first_run().unwrap().step,
        ew_viewmodel::first_run::FirstRunStep::Privacy
    );
}

#[test]
fn bad_first_run_answers_are_refused_and_the_flow_ends_where_it_is_told() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    assert_eq!(
        run(&mut shell, "first_run.next", json!({})),
        Outcome::refused(key!("reason-no-first-run"))
    );
    done(&mut shell, "help.first_run", json!({}));
    for (field, value) in [
        ("language", json!("xx")),
        ("comes_from", json!("vi")),
        ("theme", json!("blue")),
        ("update_check", json!(3)),
        ("nope", json!(1)),
    ] {
        assert!(
            matches!(
                run(
                    &mut shell,
                    "first_run.set",
                    json!({"field": field, "value": value})
                ),
                Outcome::Failed { .. }
            ),
            "{field}"
        );
    }
    // Done ends the flow on the start page, which asks what to do first; nothing opens by itself.
    done(&mut shell, "first_run.finish", json!({}));
    assert_eq!(shell.project_name(), None);
    assert!(shell.settings().first_run_done);
    shell.shutdown();
}

// ---------------------------------------------------------------------------------------------------------------
// The wizard

#[test]
fn the_wizard_keeps_a_draft_until_it_finishes() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    assert!(shell.wizard().is_some());
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "company_name", "value": "Example Panels"}),
    );
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "csa_mains", "value": "2.5"}),
    );
    done(&mut shell, "wizard.goto", json!({"step": 4}));
    match run(
        &mut shell,
        "wizard.set",
        json!({"field": "csa_mains", "value": "many"}),
    ) {
        Outcome::Failed { message } => assert!(message.contains("number above zero"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(shell.wizard().unwrap().error().is_some());
    done(&mut shell, "wizard.cancel", json!({}));
    assert!(shell.wizard().is_none());
    assert!(
        tmp.0.join("config/wizard-draft.json").is_file(),
        "the draft stays"
    );
    // The next time it resumes where it was, with the answers.
    done(&mut shell, "tools.company_standard", json!({}));
    let w = shell.wizard().unwrap();
    assert_eq!(w.draft().get("company_name"), "Example Panels");
    assert_eq!(w.draft().get("csa_mains"), "2.5");
    assert_eq!(w.step(), ew_viewmodel::wizard::Step::Numbering);
    // Start over deletes it.
    done(&mut shell, "wizard.reset", json!({}));
    assert!(!tmp.0.join("config/wizard-draft.json").exists());
    assert_eq!(shell.wizard().unwrap().draft().get("company_name"), "");
    done(&mut shell, "wizard.cancel", json!({}));
}

/// A numbering format the wizard refuses stays in its field with why, and the wizard stays on its step until the field
/// holds a format it takes (Next put the earlier format back without a word).
#[test]
fn a_refused_format_keeps_the_wizard_on_its_step() {
    use ew_viewmodel::wizard::Step;
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    done(
        &mut shell,
        "wizard.goto",
        json!({"step": Step::Numbering.index()}),
    );
    let out = run(
        &mut shell,
        "wizard.set",
        json!({"field": "strip_format", "value": "{letter}{counter}"}),
    );
    let Outcome::Failed { message } = out else {
        panic!("{out:?}")
    };
    for (action, params) in [
        ("wizard.next", json!({})),
        ("wizard.back", json!({})),
        ("wizard.goto", json!({"step": Step::Review.index()})),
    ] {
        assert_eq!(
            run(&mut shell, action, params),
            Outcome::Failed {
                message: message.clone()
            },
            "{action}"
        );
    }
    let w = shell.wizard().unwrap();
    assert_eq!(w.step(), Step::Numbering);
    assert_eq!(w.refused(), Some(("strip_format", "{letter}{counter}")));
    assert_eq!(w.error(), Some(message.as_str()));
    assert_eq!(w.draft().get("strip_format"), "{letter}{page}{counter}");
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "strip_format", "value": "{letter}-{page}{counter}"}),
    );
    assert_eq!(shell.wizard().unwrap().refused(), None);
    done(&mut shell, "wizard.next", json!({}));
    assert_eq!(shell.wizard().unwrap().step(), Step::Structure);
    done(&mut shell, "wizard.cancel", json!({}));
}

#[test]
fn the_wizard_writes_a_basic_project_that_new_projects_start_from() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "company_name", "value": "Example Panels"}),
    );
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "device_format", "value": "{page}-{letter}{counter}"}),
    );
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "csa_mains", "value": "2.5"}),
    );
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "location_node", "value": "J-1"}),
    );
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "first_revision", "value": "V0.1"}),
    );
    let basic = tmp.0.join("company.ew");
    done(&mut shell, "wizard.finish", json!({ "dir": path(&basic) }));
    // The finished wizard stays on the review step until it is closed; its fields are no longer edited.
    assert!(shell.toast().is_some_and(|t| t.text.contains("company.ew")));
    let w = shell.wizard().expect("the finished wizard stays open");
    assert_eq!(w.finished_dir(), Some(basic.as_path()));
    assert!(matches!(
        run(
            &mut shell,
            "wizard.set",
            json!({"field": "company_name", "value": "Other"})
        ),
        Outcome::Refused { reason: reason_key } if reason_key == key!("reason-wizard-finished")
    ));
    assert!(matches!(
        run(&mut shell, "wizard.finish", json!({ "dir": path(&basic) })),
        Outcome::Refused { .. }
    ));
    done(&mut shell, "wizard.cancel", json!({}));
    assert!(shell.wizard().is_none());
    assert!(
        !tmp.0.join("config/wizard-draft.json").exists(),
        "a finished wizard leaves no draft"
    );
    assert_eq!(
        shell.settings().basic_project.as_deref(),
        Some(path(&basic).as_str())
    );
    // The basic project is a project of kind basic with the settings, the nodes, the sections and the revision.
    let text = std::fs::read_to_string(basic.join("project.jsonl")).unwrap();
    assert!(text.contains("\"kind\":\"basic\""), "{text}");
    assert!(text.contains("company.dbu-wh-24v"), "the sample colour profile");
    assert!(
        text.contains("company.0.75-2.5"),
        "the size profile with the chosen cross section"
    );
    assert!(text.contains("{page}-{letter}{counter}"), "the numbering format");
    let structure = std::fs::read_to_string(basic.join("structure.jsonl")).unwrap();
    assert!(structure.contains("\"code\":\"P01\"") && structure.contains("\"code\":\"J-1\""));
    assert_eq!(structure.matches("\"$k\":\"section\"").count(), 3);
    let revisions = std::fs::read_to_string(basic.join("revisions.jsonl")).unwrap();
    assert!(revisions.contains("V0.1"), "{revisions}");

    // New project: the default basic project is the template, so the copy has its settings and its sections.
    assert_eq!(shell.settings().templates[0].name, "company.ew");
    let new = tmp.0.join("job.ew");
    done(&mut shell, "file.new", json!({ "dir": path(&new) }));
    let text = std::fs::read_to_string(new.join("project.jsonl")).unwrap();
    assert!(!text.contains("\"kind\""), "a schematic project: {text}");
    assert!(text.contains("company.0.75-2.5"));
    let structure = std::fs::read_to_string(new.join("structure.jsonl")).unwrap();
    assert_eq!(structure.matches("\"$k\":\"section\"").count(), 3);
    // `template: builtin` overrides the default.
    done(&mut shell, "file.close", json!({}));
    let plain = tmp.0.join("plain.ew");
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&plain), "template": "builtin" }),
    );
    assert!(
        !std::fs::read_to_string(plain.join("project.jsonl"))
            .unwrap()
            .contains("company.0.75")
    );
    shell.shutdown();
}

/// Create without a folder makes the template in a folder of its own, named after it, in the user's templates folder;
/// a second template of that name gets a number rather than a refusal;
/// Choose another folder… moves it; without a projects folder a script needs the folder and the window asks for it.
#[test]
fn the_wizard_makes_a_template_in_a_folder_of_its_own() {
    let tmp = Tmp::new(STEM);
    let templates = tmp.0.join("config").join("projects").join("Templates");
    let mut shell = tmp.shell();
    for expected in ["Example Panels", "Example Panels 2"] {
        done(&mut shell, "tools.company_standard", json!({}));
        done(
            &mut shell,
            "wizard.set",
            json!({"field": "company_name", "value": "Example Panels"}),
        );
        done(&mut shell, "wizard.finish", json!({}));
        assert_eq!(
            shell.wizard().unwrap().finished_dir(),
            Some(templates.join(expected).as_path())
        );
        done(&mut shell, "wizard.cancel", json!({}));
    }
    let names: Vec<_> = shell
        .settings()
        .templates
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(names, ["Example Panels", "Example Panels 2"]);
    // Choose another folder…: the template's own folder is made there.
    done(&mut shell, "tools.company_standard", json!({}));
    done(&mut shell, "wizard.folder", json!({"folder": path(&tmp.0)}));
    assert_eq!(shell.wizard_target(), Some(tmp.0.join("Company standard")));
    done(&mut shell, "wizard.cancel", json!({}));
    // No projects folder: a script names the folder, the window asks.
    let bare = ShellConfig {
        projects_dir: None,
        ..tmp.config_with_resources()
    };
    let mut script = ShellModel::new(Mode::Headless, bare.clone());
    done(&mut script, "tools.company_standard", json!({}));
    assert!(matches!(
        run(&mut script, "wizard.finish", json!({})),
        Outcome::Failed { .. }
    ));
    let mut gui = ShellModel::new(Mode::Gui, bare);
    done(&mut gui, "tools.company_standard", json!({}));
    done(&mut gui, "wizard.finish", json!({}));
    assert_eq!(gui.take_prompt().unwrap().action, "wizard.finish");
    // A refused command leaves the wizard open with the reason.
    let mut open = tmp.shell();
    done(&mut open, "tools.company_standard", json!({}));
    done(
        &mut open,
        "wizard.set",
        json!({"field": "sections", "value": "1 100-199 A\n2 200-299 B"}),
    );
    let blocked = tmp.0.join("blocked.ew");
    std::fs::create_dir_all(&blocked).unwrap();
    std::fs::write(blocked.join("project.jsonl"), "").unwrap();
    // A directory that already holds a project file is refused.
    let out = run(&mut open, "wizard.finish", json!({ "dir": path(&blocked) }));
    let Outcome::Failed { message } = &out else {
        panic!("{out:?}");
    };
    assert!(!message.contains(&path(&tmp.0)), "{message}");
    assert!(open.wizard().is_some(), "the wizard stays open");
}

#[test]
fn the_preview_follows_the_draft_and_the_default_draft_reproduces_the_sample() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    let first = shell.wizard().unwrap().preview_rev();
    assert!(first > 0, "the preview was built when the wizard opened");
    assert!(shell.wizard_preview_content().is_ok());
    // A field that is only kept in the draft (the check scheme) does not rebuild the preview.
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "check_scheme", "value": "full"}),
    );
    assert_eq!(shell.wizard().unwrap().preview_rev(), first);
    // A numbering change does.
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "device_format", "value": "{page}-{letter}{counter}"}),
    );
    assert!(shell.wizard().unwrap().preview_rev() > first);
    // The cover and the sample page are two folios of the same preview.
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "preview", "value": "cover"}),
    );
    assert_eq!(shell.wizard().unwrap().preview_folio(), "1");
    let cover = shell.wizard_preview_content();
    assert!(cover.is_ok(), "{:?}", cover.err());
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "preview", "value": "page"}),
    );
    assert_eq!(shell.wizard().unwrap().preview_folio(), "102");
    assert!(
        matches!(
            run(
                &mut shell,
                "wizard.set",
                json!({"field": "preview", "value": "x"})
            ),
            Outcome::Failed { .. }
        ),
        "bad preview value"
    );
    done(&mut shell, "wizard.cancel", json!({}));
}

#[test]
fn every_choice_of_the_wizard_is_accepted_by_the_commands() {
    // The preview applies the settings commands to the sample project, so a refused value shows at once. Every
    // pair of the choices that reach the commands builds, and the review step can create the project: every
    // colour with every size, the xref format alternating so that each colour and each size also meets both
    // xref formats (8 of the 16 combinations, a pairwise cover).
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    let mut n = 0;
    for (ci, colour) in ["sample", "en60204-machine", "iec60445-installation", "default"]
        .into_iter()
        .enumerate()
    {
        for (si, size) in ["sample", "default"].into_iter().enumerate() {
            let xref = ["qet", "eplan"][(ci + si) % 2];
            for (field, value) in [("colour", colour), ("size", size), ("xref", xref)] {
                done(&mut shell, "wizard.set", json!({"field": field, "value": value}));
            }
            let content = shell.wizard_preview_content();
            assert!(content.is_ok(), "{colour} {size} {xref}: {:?}", content.err());
            let dir = tmp.0.join(format!("basic-{n}.ew"));
            n += 1;
            let out = run(&mut shell, "wizard.finish", json!({ "dir": path(&dir) }));
            assert_eq!(out, Outcome::Done, "{colour} {size} {xref}: {out:?}");
            done(&mut shell, "tools.company_standard", json!({}));
        }
    }
    assert_eq!(n, 8);
    shell.shutdown();
}

#[test]
fn the_draft_preview_shows_readable_texts_and_the_current_choices() {
    // NFR-UX-08 in miniature: the preview is the sample project's folio 102 under the draft's settings. A template
    // always starts with the readable text styles of a new project, and so does the sample (its script starts from a
    // new project with the pilot's choices): the preview under the draft's defaults is the sample's page.
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "file.open_sample", json!({}));
    let folio = "102".to_owned();
    let sample = shell.page_content(&folio).expect("the sample's folio 102");
    done(&mut shell, "tools.company_standard", json!({}));
    let readable = shell.wizard_preview_content().expect("the preview");
    assert_eq!(
        format!(
            "{:?}",
            readable.pages.iter().map(|p| &p.content).collect::<Vec<_>>()
        ),
        format!(
            "{:?}",
            sample.pages.iter().map(|p| &p.content).collect::<Vec<_>>()
        ),
        "the draft's defaults draw the sample's page"
    );
    // A different numbering format changes the page: the preview shows the current choices.
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "device_format", "value": "{page}-{letter}{counter}"}),
    );
    let changed = shell.wizard_preview_content().expect("the preview");
    assert_ne!(
        format!(
            "{:?}",
            changed.pages.iter().map(|p| &p.content).collect::<Vec<_>>()
        ),
        format!(
            "{:?}",
            readable.pages.iter().map(|p| &p.content).collect::<Vec<_>>()
        ),
        "the numbering format reaches the device tags on the page"
    );
    shell.shutdown();
}

/// The source texts of the shaped runs of a page output, in display-list order (the `text` member of each run).
fn page_texts(pages: &ew_api::output::ExportPages) -> Vec<String> {
    use ew_dl::{Item, ItemKind};
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            match &item.kind {
                ItemKind::Glyphs(run) => out.push(run.text.clone()),
                ItemKind::Group(group) => walk(&group.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for page in &pages.pages {
        walk(&page.content.items, &mut out);
    }
    out
}

/// Folio `folio` of the project in `dir`, rendered through the page output.
fn render_folio(dir: &Path, folio: &str) -> ew_api::output::ExportPages {
    let (session, _) = Session::open_read_only(dir, VERSION).expect("the project opens");
    session
        .export_pages(&ew_api::output::ExportOptions {
            pages: ew_api::output::PageSelection::Folios(vec![folio.to_owned()]),
            ..ew_api::output::ExportOptions::default()
        })
        .expect("the folio renders")
}

/// The wizard writes the company, the frame and the formats through their commands. The preview (the
/// sample project's cover and folio 102 with the choices) prints the notice and the dates in the chosen format; the
/// finished basic project holds the panel-builder party, the notice, the frame defaults with the embedded forms and
/// the languages and formats, and its page prints the notice in the frame the wizard chose. The check scheme stays
/// in the draft (its command is `HumanOnly`).
#[test]
fn the_wizard_writes_the_company_the_frame_and_the_formats() {
    const NOTICE: &str = "Property of Example Panels";
    let tmp = Tmp::new(STEM);
    // The sample prints no date: the preview's project is a copy of it created on 14 April 2025.
    let dated = tmp.0.join("dated.ew");
    copy_sample(&dated);
    let mut shell = tmp.shell();
    done(&mut shell, "file.open", json!({ "dir": path(&dated) }));
    done(
        &mut shell,
        "page.title_block",
        json!({"project.created": "14-04-2025"}),
    );
    done(&mut shell, "file.save", json!({}));
    shell.shutdown();
    let config = ShellConfig::in_dir(&tmp.0.join("config"), VERSION).with_resources(Resources {
        sample_dir: Some(dated.clone()),
        ..resources()
    });
    let mut shell = ShellModel::new(Mode::Headless, config);
    done(&mut shell, "tools.company_standard", json!({}));

    // The sample's own dates print in the sample's format, dd-mm-yyyy.
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "preview", "value": "cover"}),
    );
    let cover = page_texts(&shell.wizard_preview_content().expect("the cover"));
    assert!(cover.iter().any(|t| t.contains("14-04-2025")), "{cover:?}");
    for (field, value) in [
        ("company_name", "Example Panels"),
        ("company_notice", NOTICE),
        ("date_format", "iso8601"),
        ("check_scheme", "full"),
    ] {
        done(&mut shell, "wizard.set", json!({"field": field, "value": value}));
    }
    let cover = page_texts(&shell.wizard_preview_content().expect("the cover"));
    assert!(
        cover.iter().any(|t| t.contains("2025-04-14")),
        "the ISO date on the cover: {cover:?}"
    );
    assert!(!cover.iter().any(|t| t.contains("14-04-2025")), "{cover:?}");
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "preview", "value": "page"}),
    );
    let page = page_texts(&shell.wizard_preview_content().expect("folio 102"));
    assert!(
        page.iter().any(|t| t.contains(NOTICE)),
        "the notice on folio 102: {page:?}"
    );
    assert!(
        page.iter().any(|t| t.contains("2025-04-14")),
        "the ISO date on folio 102: {page:?}"
    );
    // The review says what is written.
    let review = shell.wizard().unwrap().draft().review();
    let kept: Vec<&str> = review
        .iter()
        .filter(|l| !l.written)
        .map(|l| l.label.as_str())
        .collect();
    assert_eq!(kept, ["Check level"], "{review:?}");
    done(&mut shell, "wizard.goto", json!({"step": 9}));
    let describe = shell.describe();
    assert!(
        describe.contains("review \"Check level\": \"Full\" kept"),
        "{describe}"
    );

    let grid = tmp.0.join("grid.ew");
    done(&mut shell, "wizard.finish", json!({ "dir": path(&grid) }));
    let text = std::fs::read_to_string(grid.join("project.jsonl")).unwrap();
    for needle in [
        "{\"role\":\"panel_builder\",\"name\":\"Example Panels\",\"personal_data\":true}",
        "\"ew.company\":{\"notice\":\"Property of Example Panels\"}",
        "\"languages\":{\"source\":\"en\"}",
        "\"formatting\":{\"date\":\"iso8601\",\"decimal_separator\":\"point\"}",
        "\"frames\":{\"default\":",
    ] {
        assert!(text.contains(needle), "{needle} in {text}");
    }
    assert!(
        !text.contains("\"checks\""),
        "the check scheme is not written: {text}"
    );
    assert!(
        std::fs::read_dir(grid.join("lib/forms")).unwrap().count() == ew_api::output::SHIPPED_FORMS.len(),
        "the shipped forms are embedded"
    );
    let folio_1 = render_folio(&grid, "1");
    assert!(
        page_texts(&folio_1).iter().any(|t| t.contains(NOTICE)),
        "the notice in the title block"
    );

    // The frame choice reaches the page output: the same draft with the no-grid frame draws another frame.
    done(&mut shell, "tools.company_standard", json!({}));
    for (field, value) in [
        ("company_name", "Example Panels"),
        ("company_notice", NOTICE),
        ("date_format", "iso8601"),
        ("frame", "qet-nogrid"),
    ] {
        done(&mut shell, "wizard.set", json!({"field": field, "value": value}));
    }
    let nogrid = tmp.0.join("nogrid.ew");
    done(&mut shell, "wizard.finish", json!({ "dir": path(&nogrid) }));
    let other = render_folio(&nogrid, "1");
    assert!(page_texts(&other).iter().any(|t| t.contains(NOTICE)));
    assert_ne!(
        format!("{:?}", folio_1.pages[0].content),
        format!("{:?}", other.pages[0].content),
        "the grid frame and the no-grid frame differ"
    );
    // The grid frame labels its 17 columns (0 to 16) and 8 rows (A to H); the no-grid frame does not.
    let labels: std::collections::BTreeSet<String> = (0..=16)
        .map(|c| c.to_string())
        .chain(('A'..='H').map(String::from))
        .collect();
    let printed = |p: &ew_api::output::ExportPages| -> std::collections::BTreeSet<String> {
        page_texts(p).into_iter().filter(|t| labels.contains(t)).collect()
    };
    assert_eq!(
        printed(&folio_1),
        labels,
        "the grid frame's column and row labels"
    );
    assert_ne!(printed(&other), labels, "the no-grid frame has no full label set");
    shell.shutdown();
}

/// The vector logos of a page output: the groups that an SVG image became, clipped to the image's rectangle,
/// whose paths are filled; the placeholder logo is one filled rectangle over its whole view box, so its path bounds
/// equal the clip.
fn vector_logos(pages: &ew_api::output::ExportPages) -> usize {
    use ew_dl::{Item, ItemKind};
    fn walk(items: &[Item], out: &mut usize) {
        for item in items {
            if let ItemKind::Group(group) = &item.kind {
                let filled_to_clip = group.clip.is_some()
                    && !group.items.is_empty()
                    && group.items.iter().all(|i| match &i.kind {
                        ItemKind::Path(p) => p.fill.is_some() && p.path.bounds() == group.clip,
                        _ => false,
                    });
                if filled_to_clip {
                    *out += 1;
                } else {
                    walk(&group.items, out);
                }
            }
        }
    }
    let mut out = 0;
    for page in &pages.pages {
        walk(&page.content.items, &mut out);
    }
    out
}

/// The images of a page output, by content hash and format, in display-list order.
fn page_images(pages: &ew_api::output::ExportPages) -> Vec<([u8; 32], ew_dl::ImageFormat)> {
    use ew_dl::{Item, ItemKind};
    fn walk(items: &[Item], out: &mut Vec<([u8; 32], ew_dl::ImageFormat)>) {
        for item in items {
            match &item.kind {
                ItemKind::Image(image) => out.push((image.image.sha256, image.image.format)),
                ItemKind::Group(group) => walk(&group.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for page in &pages.pages {
        walk(&page.content.items, &mut out);
    }
    out
}

/// The company logo's reference in a project directory's `project.jsonl`: its hash (raw) and the member as written.
fn logo_of(dir: &Path) -> Option<([u8; 32], Value)> {
    let text = std::fs::read_to_string(dir.join("project.jsonl")).ok()?;
    let project: Value = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["$k"] == "project")?;
    let logo = project.get("ew.company")?.get("logo")?.clone();
    let hex = logo["sha256"].as_str()?.strip_prefix("sha256:")?;
    let mut sha = [0u8; 32];
    for (i, b) in sha.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some((sha, logo))
}

/// The wizard writes the logo as a project asset that the title block draws, the shipped EN 60204-1
/// colour profile, and the report blocks of the standard layout, whose folios render through the page output; the
/// preview shows the logo on the sample's cover; a project made from the basic project carries the asset; the review
/// says `written` for every field but the check scheme.
#[test]
fn the_wizard_writes_the_logo_the_shipped_profile_and_the_report_blocks() {
    use ew_dl::ImageFormat;
    // A placeholder logo, no company's artwork.
    const LOGO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 10"><rect width="40" height="10"/></svg>"#;
    let tmp = Tmp::new(STEM);
    let logo_file = tmp.0.join("logo.svg");
    std::fs::write(&logo_file, LOGO).unwrap();
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    for (field, value) in [
        ("company_name", "Example Panels".to_owned()),
        ("company_logo", path(&logo_file)),
        ("colour", "en60204-machine".to_owned()),
        ("preview", "cover".to_owned()),
    ] {
        done(&mut shell, "wizard.set", json!({"field": field, "value": value}));
    }
    // The preview: the sample's cover with the logo in its title block, drawn as vector paths.
    let cover = shell.wizard_preview_content().expect("the cover");
    assert_eq!(vector_logos(&cover), 1, "the logo on the preview's cover");
    assert!(
        !page_images(&cover).iter().any(|(_, f)| *f == ImageFormat::Svg),
        "no SVG image item is left for a renderer to skip"
    );
    // The review: every field is written but the check scheme.
    let review = shell.wizard().unwrap().review(false);
    let kept: Vec<&str> = review.iter().filter(|l| !l.written).map(|l| l.key).collect();
    assert_eq!(kept, ["check_scheme"], "{review:?}");
    let logo_line = review.iter().find(|l| l.key == "company_logo").unwrap();
    assert_eq!(logo_line.value, "logo.svg");

    let basic = tmp.0.join("basic.ew");
    done(&mut shell, "wizard.finish", json!({ "dir": path(&basic) }));
    // The logo: an asset file named by its hash, the company member naming it with its format and size.
    let (sha, member) = logo_of(&basic).expect("the company logo is written");
    assert_eq!(member["format"], "svg");
    assert_eq!(member["size"], json!([40, 10]));
    let hex: String = sha.iter().map(|b| format!("{b:02x}")).collect();
    let asset = basic.join("assets").join(format!("{hex}.svg"));
    assert_eq!(std::fs::read(&asset).unwrap(), LOGO, "the asset holds the file");
    let manifest = std::fs::read_to_string(basic.join("manifest.json")).unwrap();
    assert!(manifest.contains(&format!("assets/{hex}.svg")), "{manifest}");
    // The title block of folio 1 draws it, as vector paths.
    let folio_1 = render_folio(&basic, "1");
    assert_eq!(
        vector_logos(&folio_1),
        1,
        "the logo in the title block of folio 1"
    );
    let (session, _) = Session::open_read_only(&basic, VERSION).unwrap();
    let held = session
        .asset(&ew_api::Sha256(sha))
        .expect("the project holds the asset");
    assert_eq!(held.0.format, ew_api::AssetFormat::Svg);
    assert_eq!(&*held.1, LOGO);
    drop(session);
    // The shipped profile reaches the records.
    let project = std::fs::read_to_string(basic.join("project.jsonl")).unwrap();
    assert!(project.contains("\"key\":\"ew.en60204-1-machine\""), "{project}");
    assert!(project.contains("\"verified\":false"), "{project}");
    // The report blocks of the standard layout, on the embedded no-grid frame.
    let blocks = std::fs::read_to_string(basic.join("report-blocks.jsonl")).unwrap();
    assert_eq!(blocks.lines().count(), 9, "{blocks}");
    for kind in ["toc", "parts_summary", "terminal_diagram", "revision_overview"] {
        assert!(
            blocks.contains(&format!("{{\"kind\":\"{kind}\"}}")),
            "{kind} in {blocks}"
        );
    }
    assert_eq!(
        std::fs::read_dir(basic.join("lib/forms")).unwrap().count(),
        ew_api::output::SHIPPED_FORMS.len()
    );
    // A report folio renders through the page output: the revision overview lists the first revision.
    let revisions = render_folio(&basic, "911");
    assert_eq!(revisions.pages.len(), 1);
    let texts = page_texts(&revisions);
    assert!(texts.iter().any(|t| t.contains("V1.0")), "{texts:?}");
    let toc = render_folio(&basic, "2");
    assert!(!toc.pages.is_empty(), "the table of contents renders");
    assert!(
        page_texts(&toc).iter().any(|t| t.contains("911")),
        "the TOC lists folio 911"
    );

    // A project made from the basic project carries the asset.
    done(&mut shell, "wizard.cancel", json!({}));
    let job = tmp.0.join("job.ew");
    done(&mut shell, "file.new", json!({ "dir": path(&job) }));
    assert_eq!(logo_of(&job).map(|(s, _)| s), Some(sha));
    assert_eq!(
        std::fs::read(job.join("assets").join(format!("{hex}.svg"))).unwrap(),
        LOGO
    );
    assert_eq!(vector_logos(&render_folio(&job, "1")), 1);
    shell.shutdown();
}

/// G2 of a test: the check level is part of what Create makes in the window (a person pressing Create submits
/// the `HumanOnly` `project.checks.set`), and the review lists it as written; a script's template keeps it out, and a
/// script cannot set it later either.
#[test]
fn the_check_level_is_written_by_create_in_the_window_and_never_by_a_script() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "tools.company_standard", json!({}));
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "check_scheme", "value": "full"}),
    );
    let basic = tmp.0.join("company.ew");
    done(&mut shell, "wizard.finish", json!({ "dir": path(&basic) }));
    let review = shell.describe();
    assert!(
        review.contains("review \"Check level\": \"Full\" kept"),
        "{review}"
    );
    let text = std::fs::read_to_string(basic.join("project.jsonl")).unwrap();
    assert!(!text.contains("\"checks\""), "{text}");
    done(&mut shell, "wizard.cancel", json!({}));
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("job.ew")) }),
    );
    assert!(
        matches!(
            run(&mut shell, "project.check_level", json!({"level": "full"})),
            Outcome::Refused { .. } | Outcome::Failed { .. }
        ),
        "a script never sets the check level"
    );
    done(&mut shell, "file.close", json!({}));

    // In the window: no question after Create, the level is in the template.
    let mut gui = tmp.gui();
    done(&mut gui, "tools.company_standard", json!({}));
    done(
        &mut gui,
        "wizard.set",
        json!({"field": "check_scheme", "value": "full"}),
    );
    done(&mut gui, "wizard.goto", json!({"step": 9}));
    let before = gui.describe();
    assert!(
        before.contains("review \"Check level\": \"Full\" written"),
        "{before}"
    );
    let window = tmp.0.join("window.ew");
    done(&mut gui, "wizard.finish", json!({ "dir": path(&window) }));
    assert_eq!(gui.dialog(), None, "nothing to confirm after Create");
    let text = std::fs::read_to_string(window.join("project.jsonl")).unwrap();
    assert!(
        text.contains("\"checks\":{\"release_scheme\":\"full\"}"),
        "{text}"
    );
    done(&mut gui, "wizard.cancel", json!({}));
    gui.shutdown();
    shell.shutdown();
}

#[test]
fn without_the_sample_the_wizard_works_and_the_preview_says_why_it_is_empty() {
    let tmp = Tmp::new(STEM);
    let mut config = tmp.config_with_resources();
    config.resources.sample_dir = None;
    let mut shell = ShellModel::new(Mode::Headless, config);
    done(&mut shell, "tools.company_standard", json!({}));
    let err = shell.wizard_preview_content().unwrap_err();
    assert!(
        err.contains("example pages do not come with this installation"),
        "{err}"
    );
    let describe = shell.describe();
    assert!(
        describe.contains("preview \"Schematic page\": unavailable \"The example pages do not come"),
        "{describe}"
    );
    // The step's own result does not need the example pages.
    assert!(describe.contains("example \"Company: -\""), "{describe}");
}

// ---------------------------------------------------------------------------------------------------------------
// Workspaces

#[test]
fn workspaces_are_files_in_the_configuration_directory() {
    let tmp = Tmp::new(STEM);
    let ws_dir = tmp.0.join("config/workspaces");
    let mut shell = tmp.shell();
    assert_eq!(shell.workspace(), "Schematic");
    let built_in = ew_viewmodel::settings::BUILT_IN_WORKSPACES;
    assert_eq!(shell.workspace_names(), built_in);
    let before = shell.layout().clone();
    // Save the layout as a named workspace; the file is the layout's text.
    done(&mut shell, "view.workspace_save", json!({"name": "Review"}));
    assert_eq!(shell.workspace(), "Review");
    let text = std::fs::read_to_string(ws_dir.join("Review.json")).unwrap();
    assert_eq!(text, before.to_json("Review"));
    let mut names: Vec<&str> = built_in.to_vec();
    names.push("Review");
    assert_eq!(shell.workspace_names(), names);
    assert_eq!(shell.settings().workspace, "Review");
    // Another layout, as a user drag would make it, is written one second after its last change.
    let tabbed = ew_viewmodel::layout::Layout {
        root: ew_viewmodel::layout::LayoutNode::Tabs {
            children: vec![
                ew_viewmodel::layout::LayoutNode::Pane(ew_viewmodel::layout::PaneKind::PageView),
                ew_viewmodel::layout::LayoutNode::Pane(ew_viewmodel::layout::PaneKind::Pages),
            ],
            active: 0,
        },
    };
    shell.set_layout(tabbed.clone(), 10.0);
    assert!(shell.layout_pending());
    assert!(!shell.persist_layout_if_due(10.5), "not yet");
    assert_eq!(std::fs::read_to_string(ws_dir.join("Review.json")).unwrap(), text);
    assert!(shell.persist_layout_if_due(11.0));
    assert!(!shell.layout_pending());
    assert_eq!(
        std::fs::read_to_string(ws_dir.join("Review.json")).unwrap(),
        tabbed.to_json("Review")
    );
    // Loading Schematic restores the built-in layout and bumps the version, so that the frame rebuilds its tree.
    let v = shell.layout_version();
    done(&mut shell, "view.workspace_load", json!({"name": "Schematic"}));
    assert_eq!(shell.layout(), &before);
    assert!(shell.layout_version() > v);
    // A new shell starts in the active workspace and finds its layout.
    done(&mut shell, "view.workspace_load", json!({"name": "Review"}));
    assert_eq!(shell.layout(), &tabbed);
    shell.shutdown();
    let again = tmp.shell();
    assert_eq!(again.workspace(), "Review");
    assert_eq!(again.layout(), &tabbed);
    // Reset goes back to the built-in layout and writes it for the active workspace.
    let mut again = again;
    done(&mut again, "view.workspace_reset", json!({}));
    assert_eq!(again.layout(), &before);
    again.shutdown();
    assert_eq!(
        std::fs::read_to_string(ws_dir.join("Review.json")).unwrap(),
        before.to_json("Review")
    );
}

#[test]
fn workspace_names_and_files_are_validated() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    for bad in [
        "", " x", "x ", "a/b", "..", "a\\b", "x.json", "CON", "nul", "Aux", "COM1", "lpt9",
    ] {
        assert!(
            matches!(
                run(&mut shell, "view.workspace_save", json!({ "name": bad })),
                Outcome::Failed { .. }
            ),
            "save {bad:?}"
        );
        assert!(
            matches!(
                run(&mut shell, "view.workspace_load", json!({ "name": bad })),
                Outcome::Failed { .. }
            ),
            "load {bad:?}"
        );
    }
    match run(&mut shell, "view.workspace_load", json!({"name": "Nope"})) {
        Outcome::Failed { message } => assert_eq!(message, "There is no workspace named Nope."),
        other => panic!("{other:?}"),
    }
    // A damaged file is refused with the reason and left as it is; at start it gives the built-in layout.
    let ws_dir = tmp.0.join("config/workspaces");
    std::fs::create_dir_all(&ws_dir).unwrap();
    std::fs::write(ws_dir.join("Broken.json"), "{\"$schema\":\"ew.workspace/1\"}").unwrap();
    match run(&mut shell, "view.workspace_load", json!({"name": "Broken"})) {
        Outcome::Failed { message } => assert!(message.contains("cannot be used"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(shell.workspace(), "Schematic");
    shell.settings(); // the active workspace did not change
    assert!(ws_dir.join("Broken.json").is_file());
    // The GUI asks for the name; a script must give it.
    assert!(matches!(
        run(&mut shell, "view.workspace_save", json!({})),
        Outcome::Failed { .. }
    ));
    let mut gui = tmp.gui();
    done(&mut gui, "view.workspace_save", json!({}));
    assert!(matches!(gui.dialog(), Some(Dialog::SaveWorkspace { .. })));
    gui.set_workspace_text("Mine");
    match gui.dialog() {
        Some(Dialog::SaveWorkspace { text }) => assert_eq!(text, "Mine"),
        other => panic!("{other:?}"),
    }
    done(&mut gui, "view.workspace_save", json!({"name": "Mine"}));
    assert!(gui.dialog().is_none());
    assert_eq!(gui.workspace(), "Mine");
}

#[test]
fn a_headless_run_without_a_configuration_directory_writes_no_workspace() {
    let config = ShellConfig {
        config_dir: None,
        state_dir: None,
        app_version: VERSION.to_owned(),
        projects_dir: None,
        resources: Resources::default(),
        libraries: None,
    };
    let mut shell = ShellModel::new(Mode::Headless, config);
    done(&mut shell, "view.workspace_save", json!({"name": "Nowhere"}));
    done(&mut shell, "view.workspace_reset", json!({}));
    shell.shutdown();
    assert_eq!(shell.workspace(), "Nowhere");
}

// ---------------------------------------------------------------------------------------------------------------
// F1, the settings quick switches, the describe text

#[test]
fn f1_resolves_the_context_in_order() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    let topic_of = |shell: &mut ShellModel| -> String {
        done(shell, "help.documentation", json!({}));
        shell.last_help().unwrap().to_owned()
    };
    assert_eq!(topic_of(&mut shell), "how-to/application-window.html#start-page");
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("p.ew")) }),
    );
    assert_eq!(
        topic_of(&mut shell),
        "how-to/application-window.html#project-view"
    );
    done(&mut shell, "help.shortcuts", json!({}));
    assert_eq!(
        topic_of(&mut shell),
        "how-to/application-window.html#keyboard-shortcuts"
    );
    done(&mut shell, "help.about", json!({}));
    assert_eq!(topic_of(&mut shell), "how-to/application-window.html#about");
    done(&mut shell, "tools.palette", json!({}));
    assert_eq!(
        topic_of(&mut shell),
        "how-to/application-window.html#command-palette"
    );
    done(&mut shell, "tools.company_standard", json!({}));
    assert_eq!(
        topic_of(&mut shell),
        "how-to/start-a-project.html#set-up-your-company-standard"
    );
    done(&mut shell, "wizard.cancel", json!({}));
    done(&mut shell, "help.first_run", json!({}));
    assert_eq!(
        topic_of(&mut shell),
        "how-to/application-window.html#first-run-setup"
    );
    // A hovered item names its own topic; an unknown topic is refused; the request carries no URL without a book.
    done(&mut shell, "help.documentation", json!({"topic": "workspaces"}));
    assert_eq!(
        shell.last_help(),
        Some("how-to/application-window.html#workspaces")
    );
    let request = shell.take_doc_request().unwrap();
    assert_eq!(request.url, None);
    assert!(shell.take_doc_request().is_none(), "taken once");
    assert!(matches!(
        run(&mut shell, "help.documentation", json!({"topic": "nope"})),
        Outcome::Failed { .. }
    ));
    shell.shutdown();
}

#[test]
fn the_documentation_url_points_into_the_installed_book() {
    let tmp = Tmp::new(STEM);
    let docs = tmp.0.join("book");
    std::fs::create_dir_all(&docs).unwrap();
    let mut config = tmp.config_with_resources();
    config.resources.docs_dir = Some(docs.clone());
    let mut shell = ShellModel::new(Mode::Headless, config);
    done(&mut shell, "help.documentation", json!({"topic": "tutorials"}));
    let request = shell.take_doc_request().unwrap();
    assert_eq!(request.target, "tutorials/index.html");
    let url = request.url.unwrap();
    assert!(
        url.starts_with("file://") && url.ends_with("/book/tutorials/index.html"),
        "{url}"
    );
}

/// In a Dutch window F1 opens the page of the Dutch book (`nl/` in the book) when the book has
/// it, else the English page; an English window opens the English page either way.
#[test]
fn f1_in_a_dutch_window_opens_the_dutch_page_when_the_book_has_it() {
    let tmp = Tmp::new(STEM);
    let docs = tmp.0.join("book");
    std::fs::create_dir_all(docs.join("tutorials")).unwrap();
    std::fs::write(docs.join("tutorials/index.html"), "").unwrap();
    let mut config = tmp.config_with_resources();
    config.resources.docs_dir = Some(docs.clone());
    let mut shell = ShellModel::new(Mode::Headless, config);
    let url = |shell: &mut ShellModel| {
        done(shell, "help.documentation", json!({"topic": "tutorials"}));
        shell.take_doc_request().unwrap().url.unwrap()
    };
    let english = url(&mut shell);
    assert!(english.ends_with("/book/tutorials/index.html"), "{english}");
    done(
        &mut shell,
        "settings.set",
        json!({"key": "language", "value": "nl"}),
    );
    assert_eq!(url(&mut shell), english, "a book without nl/: the English page");
    std::fs::create_dir_all(docs.join("nl/tutorials")).unwrap();
    std::fs::write(docs.join("nl/tutorials/index.html"), "").unwrap();
    assert_eq!(
        url(&mut shell),
        english.replace("/book/tutorials/", "/book/nl/tutorials/")
    );
    done(
        &mut shell,
        "settings.set",
        json!({"key": "language", "value": "en"}),
    );
    assert_eq!(url(&mut shell), english, "an English window: the English page");
    shell.shutdown();
}

/// A headless `help.documentation` step names the file it opens below the installed guide
/// (`doc`), the Dutch guide's in a Dutch window that has it, and null without a guide.
#[test]
fn a_documentation_step_names_the_installed_guide_page_it_opens() {
    use ew_viewmodel::script::{NoExtension, Step, run_step};
    let tmp = Tmp::new(STEM);
    let docs = tmp.0.join("book");
    std::fs::create_dir_all(docs.join("nl")).unwrap();
    std::fs::write(docs.join("nl/introduction.html"), "").unwrap();
    let doc = |shell: &mut ShellModel| -> Value {
        let step = Step {
            line: 1,
            action: "help.documentation".to_owned(),
            params: json!({"topic": "home"}),
        };
        let line = run_step(shell, &mut NoExtension, 1, &step).line;
        serde_json::from_str::<Value>(&line).unwrap()["doc"].clone()
    };
    let mut config = tmp.config_with_resources();
    config.resources.docs_dir = Some(docs);
    let mut shell = ShellModel::new(Mode::Headless, config);
    assert_eq!(doc(&mut shell), json!("introduction.html"));
    done(
        &mut shell,
        "settings.set",
        json!({"key": "language", "value": "nl"}),
    );
    assert_eq!(doc(&mut shell), json!("nl/introduction.html"));
    done(
        &mut shell,
        "settings.set",
        json!({"key": "language", "value": "en"}),
    );
    shell.shutdown();
    let mut shell = tmp.empty_shell(Mode::Headless);
    assert_eq!(doc(&mut shell), Value::Null);
    shell.shutdown();
}

#[test]
fn quick_switches_validate_and_persist() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(
        &mut shell,
        "settings.set",
        json!({"key": "keymap", "value": "kicad"}),
    );
    done(
        &mut shell,
        "settings.set",
        json!({"key": "theme", "value": "light"}),
    );
    done(
        &mut shell,
        "settings.set",
        json!({"key": "language", "value": "en"}),
    );
    done(
        &mut shell,
        "settings.set",
        json!({"key": "update_check", "value": "on"}),
    );
    for (key, value) in [
        ("keymap", json!("emacs")),
        ("theme", json!(1)),
        ("language", json!("xx")),
        ("update_check", json!("maybe")),
        ("bogus", json!(1)),
    ] {
        assert!(
            matches!(
                run(&mut shell, "settings.set", json!({"key": key, "value": value})),
                Outcome::Failed { .. }
            ),
            "{key}"
        );
    }
    assert!(matches!(
        run(&mut shell, "settings.set", json!({"key": "theme"})),
        Outcome::Failed { .. }
    ));
    let again = tmp.shell();
    assert_eq!(again.settings().keymap, "kicad");
    assert_eq!(again.settings().theme, "light");
    assert!(again.settings().update_check);
    // The describe text shows the quick switches and the privacy line of the start page.
    // The stored setting stays, unused: this version has no update check.
    let text = again.describe();
    assert!(text.contains("quick \"Keymap\": \"KiCad-like\""), "{text}");
    assert!(
        text.lines()
            .any(|l| l == "  label \"This version has no update check\""),
        "{text}"
    );
    assert_eq!(
        ew_viewmodel::about::about_lines(&again)[2],
        "This version has no update check and sends no crash reports."
    );
}

#[test]
fn workspace_names_that_differ_only_in_case_are_refused() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    done(&mut shell, "view.workspace_save", json!({"name": "Review"}));
    match run(&mut shell, "view.workspace_save", json!({"name": "review"})) {
        Outcome::Failed { message } => assert!(message.contains("letter case"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        run(&mut shell, "view.workspace_load", json!({"name": "REVIEW"})),
        Outcome::Failed { .. }
    ));
    // The name as it is saved still works, and so does Schematic against "schematic".
    done(&mut shell, "view.workspace_save", json!({"name": "Review"}));
    assert!(matches!(
        run(&mut shell, "view.workspace_save", json!({"name": "schematic"})),
        Outcome::Failed { .. }
    ));
}

#[test]
fn no_uuid_reaches_the_describe_text_and_a_selection_prints_an_alias() {
    let tmp = Tmp::new(STEM);
    let mut texts: Vec<String> = Vec::new();
    // The start page, a first run through all its steps, the wizard through all its steps, and a project with its
    // dialogs, popups and banners.
    let mut shell = tmp.gui();
    texts.push(shell.describe());
    done(&mut shell, "help.first_run", json!({}));
    for _ in 0..5 {
        texts.push(shell.describe());
        let _ = run(&mut shell, "first_run.next", json!({}));
    }
    // The privacy step with the opt-in on.
    done(&mut shell, "help.first_run", json!({"step": "privacy"}));
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "update_check", "value": true}),
    );
    texts.push(shell.describe());
    done(
        &mut shell,
        "first_run.set",
        json!({"field": "comes_from", "value": "qet"}),
    );
    texts.push(shell.describe());
    done(&mut shell, "first_run.finish", json!({}));
    done(&mut shell, "tools.company_standard", json!({}));
    for step in 0..10 {
        done(&mut shell, "wizard.goto", json!({ "step": step }));
        texts.push(shell.describe());
    }
    // A refused value shows its reason on the screen (an `error:` line).
    let refused = run(
        &mut shell,
        "wizard.set",
        json!({"field": "csa_mains", "value": "x"}),
    );
    assert!(matches!(refused, Outcome::Failed { .. }));
    texts.push(shell.describe());
    done(&mut shell, "wizard.cancel", json!({}));
    let dir = tmp.0.join("p.ew");
    done(&mut shell, "file.new", json!({ "dir": path(&dir) }));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 2}}),
    );
    done(&mut shell, "file.save", json!({}));
    done(&mut shell, "tools.palette", json!({"query": "page"}));
    texts.push(shell.describe());
    done(&mut shell, "tools.palette", json!({"query": "zzzz"}));
    texts.push(shell.describe());
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "view.workspace_save", json!({}));
    texts.push(shell.describe());
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "page.goto", json!({}));
    texts.push(shell.describe());
    done(&mut shell, "ui.dismiss", json!({}));
    // The creation dialogs, the first with a refusal under its fields.
    done(&mut shell, "page.new", json!({}));
    texts.push(shell.describe());
    // The proposed folio is cleared, so Enter is refused.
    shell.set_form_field("folio", "");
    assert!(matches!(shell.submit_form(), Outcome::Failed { .. }));
    texts.push(shell.describe());
    for action in ["structure.new", "external_ref.new"] {
        done(&mut shell, action, json!({}));
        texts.push(shell.describe());
    }
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "file.close", json!({}));
    texts.push(shell.describe());
    // A refused open leaves a banner on the start page.
    let _ = run(
        &mut shell,
        "file.open",
        json!({ "dir": path(&tmp.0.join("missing.ew")) }),
    );
    texts.push(shell.describe());
    done(&mut shell, "file.open", json!({ "dir": path(&dir) }));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 3}}),
    );
    done(&mut shell, "file.close", json!({}));
    texts.push(shell.describe());
    done(&mut shell, "ui.dismiss", json!({}));
    for dialog in ["help.about", "help.notices", "help.shortcuts"] {
        done(&mut shell, dialog, json!({}));
        texts.push(shell.describe());
    }
    done(&mut shell, "help.documentation", json!({}));
    texts.push(shell.describe());
    // A tab layout.
    let tabbed = r#"{"$schema":"ew.workspace/1","name":"T","root":{"tabs":[{"pane":"page-view"},{"pane":"pages"}],"active":1}}"#;
    std::fs::create_dir_all(tmp.0.join("config/workspaces")).unwrap();
    std::fs::write(tmp.0.join("config/workspaces/T.json"), tabbed).unwrap();
    done(&mut shell, "view.workspace_load", json!({"name": "T"}));
    texts.push(shell.describe());
    let vertical = r#"{"$schema":"ew.workspace/1","name":"V","root":{"split":"vertical","children":[{"share":1,"node":{"pane":"page-view"}},{"share":1,"node":{"pane":"pages"}}]}}"#;
    std::fs::write(tmp.0.join("config/workspaces/V.json"), vertical).unwrap();
    done(&mut shell, "view.workspace_load", json!({"name": "V"}));
    texts.push(shell.describe());
    shell.shutdown();
    // The canvas on the sample project: the statistics shown, the pointer on an entity (its hover line
    // with the box), the grid off, the pointer gone.
    let mut sample = tmp.gui();
    done(&mut sample, "file.open_sample", json!({}));
    done(&mut sample, "page.goto", json!({"folio": "103"}));
    done(&mut sample, "view.frame_stats", json!({}));
    let (x, y) = sample
        .canvas()
        .and_then(|c| {
            c.page()
                .entities
                .last()
                .map(|(_, r)| ew_viewmodel::canvas::rect_centre(*r))
        })
        .expect("folio 103 has entities");
    done(
        &mut sample,
        "canvas.pointer",
        json!({"x_mm": x as f64 / 1e6, "y_mm": y as f64 / 1e6}),
    );
    texts.push(sample.describe());
    done(&mut sample, "view.grid", json!({}));
    done(&mut sample, "canvas.pointer", json!({}));
    texts.push(sample.describe());
    // The CPU renderer setting.
    done(&mut sample, "view.cpu_canvas", json!({}));
    texts.push(sample.describe());
    // The tool framework: Select pressed and its rubber band, Measure armed on a connection point
    // and measuring. (The preview words `stale`, `failed`, `tags` and `xrefs` need a tool that previews, which only
    // the test-only probe is: `tests/it/probe.rs` checks them; `junction`, a snap marker kind, comes with the
    // Wire tool and is checked above.)
    // An entity whose centre is no link (a press on a link follows it rather than selecting) and that is no
    // representation (a press on a representation drags it; on another entity it starts a band).
    let (x, y) = {
        let c = sample.canvas().unwrap();
        let page = c.page();
        page.tables
            .connections
            .iter()
            .filter_map(|w| {
                let (a, b) = (w.polyline.first()?, w.polyline.get(1)?);
                Some(page.snapper.page_to_sheet(((a.0 + b.0) / 2, (a.1 + b.1) / 2)))
            })
            .find(|p| {
                c.link_at(*p).is_none()
                    && ew_viewmodel::canvas::pick(&page.entities, Some(*p), 1.0)
                        .is_none_or(|(e, _)| !page.tables.reps.iter().any(|r| r.id == e.0))
            })
            .expect("a wire off the links and the symbols")
    };
    let at = json!({"x_mm": x as f64 / 1e6, "y_mm": y as f64 / 1e6});
    done(&mut sample, "canvas.press", at.clone());
    texts.push(sample.describe());
    done(
        &mut sample,
        "canvas.pointer",
        json!({"x_mm": x as f64 / 1e6 + 30.0, "y_mm": y as f64 / 1e6 + 20.0}),
    );
    texts.push(sample.describe());
    done(
        &mut sample,
        "canvas.release",
        json!({"x_mm": x as f64 / 1e6 + 30.0, "y_mm": y as f64 / 1e6 + 20.0}),
    );
    texts.push(sample.describe());
    done(&mut sample, "tool.measure", json!({}));
    done(&mut sample, "cp.next", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "canvas.activate", json!({}));
    done(&mut sample, "cp.next", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "ui.dismiss", json!({}));
    done(&mut sample, "ui.dismiss", json!({}));
    // The page navigator's views, sorts and a collapsed node; side by side and the focus.
    done(&mut sample, "pages.mode", json!({"mode": "flat"}));
    texts.push(sample.describe());
    done(&mut sample, "pages.mode", json!({"mode": "structure"}));
    done(&mut sample, "pages.sort", json!({"by": "type"}));
    let first = sample.navigator_rows()[0].key.clone();
    done(&mut sample, "pages.toggle", json!({"key": first}));
    done(&mut sample, "view.side_by_side", json!({}));
    done(&mut sample, "ui.focus", json!({"area": "navigator"}));
    done(&mut sample, "cursor.right", json!({}));
    texts.push(sample.describe());
    // The property grid: a read-only sheet, then on a writable copy a device with derived, inherited
    // and library rows, a frozen tag, a wire with its chips, an edit with its buffer, an error, choices, the popups, a
    // collapsed category, the card, the toast, a page with an overridden description and its finding, a gone record.
    done(&mut sample, "select.set", json!({"refs": ["tag:-101F1"]}));
    texts.push(sample.describe());
    done(
        &mut sample,
        "file.save_as",
        json!({ "dir": path(&tmp.0.join("copy.ew")) }),
    );
    done(&mut sample, "props.focus", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "select.set", json!({"refs": ["tag:-101Q1"]}));
    texts.push(sample.describe());
    done(&mut sample, "page.goto", json!({"folio": "103"}));
    done(
        &mut sample,
        "select.set",
        json!({"refs": ["wire:-103F1:2 -> -102Q1:1"]}),
    );
    texts.push(sample.describe());
    done(
        &mut sample,
        "props.action",
        json!({"row": "connection/derived.csa", "action": "override"}),
    );
    done(&mut sample, "props.input", json!({"text": "1,500"}));
    texts.push(sample.describe());
    done(&mut sample, "props.commit", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "props.choose", json!({"index": 1}));
    done(
        &mut sample,
        "props.action",
        json!({"row": "connection/derived.colour", "action": "override"}),
    );
    done(&mut sample, "props.input", json!({"text": "BR"}));
    let _ = run(&mut sample, "props.commit", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "props.cancel", json!({}));
    done(&mut sample, "props.row", json!({"to": "connection/derived.csa"}));
    done(&mut sample, "props.row_menu", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "ui.dismiss", json!({}));
    done(
        &mut sample,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    done(
        &mut sample,
        "props.mltext",
        json!({"row": "device/function_text"}),
    );
    texts.push(sample.describe());
    done(&mut sample, "ui.dismiss", json!({}));
    done(
        &mut sample,
        "props.category",
        json!({"category": "part", "expanded": false}),
    );
    done(
        &mut sample,
        "props.set",
        json!({"row": "device/function_text", "value": "Spare"}),
    );
    texts.push(sample.describe());
    done(&mut sample, "select.set", json!({"refs": ["tag:-102F1"]}));
    texts.push(sample.describe());
    done(
        &mut sample,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    done(
        &mut sample,
        "props.set",
        json!({"row": "device/tag.counter", "value": "9"}),
    );
    texts.push(sample.describe());
    done(
        &mut sample,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-102S1"}],
            "path": "function_text", "value": "x"}}),
    );
    texts.push(sample.describe());
    done(&mut sample, "preview.cancel", json!({}));
    done(&mut sample, "select.set", json!({"ids": []}));
    done(&mut sample, "page.goto", json!({"folio": "101"}));
    done(
        &mut sample,
        "props.action",
        json!({"row": "page/derived.description", "action": "override"}),
    );
    done(
        &mut sample,
        "props.input",
        json!({"text": "Control Cabinet Expansion"}),
    );
    done(&mut sample, "props.commit", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "props.project", json!({}));
    texts.push(sample.describe());
    done(&mut sample, "select.set", json!({"refs": ["tag:-101F1"]}));
    done(
        &mut sample,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "device", "id": {"ref": "tag:-101F1"}}]}}),
    );
    texts.push(sample.describe());
    sample.shutdown();
    // A wizard whose preview is not available says why.
    let mut config = tmp.config_with_resources();
    config.resources.sample_dir = None;
    let mut no_sample = ShellModel::new(Mode::Headless, config);
    done(&mut no_sample, "tools.company_standard", json!({}));
    texts.push(no_sample.describe());

    // No UUID reaches the describe text: the hovered entity and the selection print as aliases `@n`.
    for text in &texts {
        assert_eq!(ew_viewmodel::alias::find_uuid(text), None, "{text}");
    }
    assert!(
        texts
            .iter()
            .flat_map(|t| t.lines())
            .any(|l| l.starts_with("canvas selection ")
                && l.split_whitespace().any(ew_viewmodel::alias::is_alias)),
        "a selection line with an alias"
    );
}

#[test]
fn describe_lists_the_start_page_the_wizard_and_the_project_view() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.shell();
    let start = shell.describe();
    for needle in [
        "start page\n  button \"Open…\"\n  button \"New project…\"\n  button \"Open the sample project\"",
        "starts from none\n  button \"Set up your company standard…\"\n  button \"Company standards…\"",
        "button \"Import a QElectroTech project…\"\n  button \"Parts\"",
        "button \"Tutorials and guides\"",
        "quick \"Language\": \"English\"",
        "item file.new \"New project…\" [Ctrl+N] enabled",
        "item file.discard_journal \"Discard unsaved changes of the earlier session…\" disabled: The project has no journal of an earlier session",
        "item help.documentation \"What is this?\" [F1] enabled",
        "item tools.company_standard \"New company standard…\" enabled",
    ] {
        assert!(start.contains(needle), "{needle}\n{start}");
    }
    done(&mut shell, "tools.company_standard", json!({}));
    let wizard = shell.describe();
    assert!(
        wizard.contains("wizard \"New company standard\": step 1 of 10 \"Company\" (#1)"),
        "{wizard}"
    );
    assert!(wizard.contains("field \"Company name\": \"-\""), "{wizard}");
    assert!(wizard.contains("preview \"Schematic page\": ready"), "{wizard}");
    done(&mut shell, "wizard.goto", json!({"step": 9}));
    let review = shell.describe();
    assert!(
        review.contains("wizard \"New company standard\": step 10 of 10 \"Review and create\" (#10)"),
        "{review}"
    );
    assert!(
        review.contains("review \"Cross-reference style\": \"QET style\" written"),
        "{review}"
    );
    assert!(
        review.contains("review \"Company name\": \"none\" written"),
        "{review}"
    );
    assert!(
        review.contains("review \"Check level\": \"Pre-delivery\" kept"),
        "{review}"
    );
    assert!(
        review.contains("button \"Create the company standard\""),
        "{review}"
    );
    assert!(review.contains("button \"Browse…\""), "{review}");
    done(&mut shell, "wizard.cancel", json!({}));
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("p.ew")) }),
    );
    let view = shell.describe();
    assert!(view.contains("workspace \"Schematic\""), "{view}");
    assert!(
        view.contains("layout: split horizontal [split vertical [\"Pages\" 50%, \"Properties\" 50%] 23%, \"Page view\" 77%]"),
        "{view}"
    );
    done(&mut shell, "help.about", json!({}));
    let about = shell.describe();
    for needle in [
        "Support: only the latest 0.x release is supported, until the next minor release.",
        "ElektraWatt's checks do not replace engineering verification by a competent person.",
        "PRIVACY.md lists every data flow",
        "button \"Privacy (PRIVACY.md)\"",
        "button \"Third-party notices\"",
    ] {
        assert!(about.contains(needle), "{needle}\n{about}");
    }
    done(&mut shell, "help.notices", json!({}));
    let notices = shell.describe();
    assert!(notices.contains("dialog \"Third-party notices\""), "{notices}");
    shell.shutdown();
}

/// A tutorial does not ask for a folder or close the open project before its page opens: its page opens at once; the
/// practice project is made without a question in a new numbered folder
/// under Tutorials of the projects folder; the open project stays open and the practice project waits for a second
/// window; a toast says where it is and offers Show in folder.
#[test]
fn a_tutorial_keeps_the_open_project_and_asks_no_folder() {
    let tmp = Tmp::new(STEM);
    let mut shell = tmp.gui();
    done(
        &mut shell,
        "file.new",
        json!({ "dir": path(&tmp.0.join("mine.ew")) }),
    );
    done(&mut shell, "help.tutorials", json!({ "tutorial": "first-page" }));
    assert!(shell.take_prompt().is_none(), "no folder question");
    assert_eq!(shell.project_name(), Some("mine.ew"), "the open project stays");
    assert_eq!(shell.last_help(), Some("tutorials/first-page.html"));
    let first = shell.take_window_request().expect("a second window");
    assert!(first.starts_with(tmp.0.join("config").join("projects").join("Tutorials")));
    assert!(
        Session::open_read_only(&first, VERSION).is_ok(),
        "the practice project is written"
    );
    let toast = shell
        .notifications()
        .newest_visible()
        .cloned()
        .expect("the toast");
    assert_eq!(toast.actions(), ["show_folder"]);
    // A second start makes a new folder beside the first.
    done(&mut shell, "help.tutorials", json!({ "tutorial": "first-page" }));
    let second = shell.take_window_request().expect("a second window again");
    assert_ne!(first, second);
    assert_eq!(first.parent(), second.parent());
    shell.shutdown();
}
