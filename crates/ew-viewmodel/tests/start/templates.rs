// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New project, the templates and the check level in the window: a new
//! project takes a template's pages only when asked, the templates are a list the person manages, and the check level
//! is set by a person in the window.

use ew_viewmodel::shell::start::dialogs::StartDialog;
use std::path::Path;

use ew_viewmodel::dialogs::{DialogAnswer, spec};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

use crate::common::{SAMPLE, Tmp, copy_dir, done, refused};

fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Presses the open dialog's Primary, as the window does.
fn press_primary(shell: &mut ShellModel) -> Outcome {
    let d = shell.dialog().expect("a dialog").clone();
    let s = spec(&d, shell);
    assert_eq!(s.primary.disabled, None, "{} can be pressed", s.primary.label);
    match s.primary.answer {
        DialogAnswer::Action(action, params) => shell.dispatch(action, &params),
        other => panic!("{other:?}"),
    }
}

/// New project in the window: the dialog, its name and folder, the start line `start` (1-based), the pages box, and
/// Create.
fn new_project(shell: &mut ShellModel, folder: &Path, name: &str, start: usize, pages: bool) {
    done(shell, "file.new", json!({}));
    assert!(matches!(
        shell.dialog(),
        Some(Dialog::Start(StartDialog::NewProject(_)))
    ));
    done(
        shell,
        "new_project.set",
        json!({"name": name, "folder": path(folder), "start": start, "pages": pages}),
    );
    assert_eq!(press_primary(shell), Outcome::Done);
    assert_eq!(shell.dialog(), None, "the dialog closes once the project is made");
}

/// The owner made a template of an old project and found its pages in every new project: now a new project takes a
/// template's pages, and the devices on them, only when Also copy its pages is ticked; Empty project is empty; the
/// template used for new projects is the start the dialog opens on, and every start says what it brings.
#[test]
fn a_template_with_pages_gives_a_project_without_them_unless_ticked() {
    let tmp = Tmp::new("templates-pages");
    let old = tmp.0.join("old.ew");
    copy_dir(Path::new(SAMPLE), &old);
    let mut shell = tmp.empty_shell(Mode::Gui);
    done(&mut shell, "templates.add", json!({"dir": path(&old)}));
    done(&mut shell, "templates.use", json!({"index": 1}));
    done(&mut shell, "ui.dismiss", json!({}));

    done(&mut shell, "file.new", json!({}));
    let text = shell.describe();
    assert!(
        text.contains("start 2 (chosen) (for new projects) \"old.ew\""),
        "the template for new projects is chosen: {text}"
    );
    assert!(
        text.contains("start 1 \"Empty project\": \"One empty page"),
        "{text}"
    );
    assert!(text.contains("pages"), "the template says it has pages: {text}");
    assert!(
        text.lines()
            .any(|l| l.contains("check \"Also copy its") && l.ends_with(": off")),
        "the pages box is offered and off: {text}"
    );
    done(&mut shell, "ui.dismiss", json!({}));

    let drawn = |shell: &ShellModel| shell.page_labels().iter().any(|l| l == "102");
    new_project(&mut shell, &tmp.0, "without", 2, false);
    assert!(
        !drawn(&shell),
        "no page of the template: {:?}",
        shell.page_labels()
    );
    assert_eq!(shell.page_labels().first().map(String::as_str), Some("1"));
    done(&mut shell, "file.close", json!({}));

    new_project(&mut shell, &tmp.0, "with", 2, true);
    assert!(drawn(&shell), "the pages, ticked: {:?}", shell.page_labels());
    done(&mut shell, "file.close", json!({}));

    new_project(&mut shell, &tmp.0, "empty", 1, true);
    assert_eq!(shell.page_labels(), ["1"], "Empty project is one empty page");
    shell.shutdown();
}

/// Create says why it cannot run: no name, a name no folder can have, a folder that is taken.
#[test]
fn create_says_why_it_cannot_run() {
    let tmp = Tmp::new("templates-create");
    std::fs::create_dir_all(tmp.0.join("taken")).unwrap();
    std::fs::write(tmp.0.join("taken").join("notes.txt"), "mine").unwrap();
    let mut shell = tmp.empty_shell(Mode::Gui);
    done(&mut shell, "file.new", json!({}));
    let reason = |shell: &mut ShellModel, name: &str| {
        done(
            shell,
            "new_project.set",
            json!({"name": name, "folder": path(&tmp.0)}),
        );
        let d = shell.dialog().unwrap().clone();
        spec(&d, shell).primary.disabled
    };
    for (name, words) in [
        ("", "Type a name"),
        ("a:b", "cannot contain"),
        ("taken", "already"),
    ] {
        let why = reason(&mut shell, name).unwrap_or_default();
        assert!(why.contains(words), "{name:?}: {why}");
    }
    assert_eq!(reason(&mut shell, "free"), None);
    shell.shutdown();
}

/// P2 to P6: the wizard's template joins the list and is used for new projects when its last step says so; Templates…
/// uses it or not, renames it and removes it from the list (its folder stays); Save as template… makes one of the open
/// project; an open template says so in the title bar, and it is no recent project.
#[test]
fn templates_are_a_list_the_person_manages() {
    let tmp = Tmp::new("templates-list");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let company = tmp.0.join("company.ew");
    done(&mut shell, "tools.company_standard", json!({}));
    done(&mut shell, "wizard.goto", json!({"step": 9}));
    assert!(
        shell
            .describe()
            .contains("check \"New projects start from this company standard\": on"),
        "the last step's box is on"
    );
    done(&mut shell, "wizard.finish", json!({"dir": path(&company)}));
    done(&mut shell, "wizard.cancel", json!({}));
    assert_eq!(
        shell.settings().basic_project.as_deref(),
        Some(path(&company).as_str())
    );

    done(&mut shell, "templates.open", json!({}));
    let text = shell.describe();
    assert!(
        text.contains("template 1 (for new projects) \"company.ew\": \"Its own frame and title block"),
        "{text}"
    );
    assert!(
        text.contains("one empty page"),
        "a project made from the wizard's template gets one empty page: {text}"
    );
    // The last row, No template: no template is used for new projects, and the line under the list says so.
    done(&mut shell, "templates.use", json!({"index": 1, "on": false}));
    assert_eq!(shell.settings().basic_project, None);
    let text = shell.describe();
    assert!(
        text.contains("template none (for new projects) \"No company standard\"")
            && text.contains("note \"New projects no longer start from “company.ew”"),
        "{text}"
    );
    done(
        &mut shell,
        "templates.rename",
        json!({"index": 1, "name": "Panels"}),
    );
    assert!(shell.describe().contains("template 1 \"Panels\""));
    done(&mut shell, "ui.dismiss", json!({}));

    // Not used for new projects: the dialog opens on Empty project.
    done(&mut shell, "file.new", json!({}));
    assert!(shell.describe().contains("start 1 (chosen) \"Empty project\""));
    done(&mut shell, "ui.dismiss", json!({}));

    // Save as template… of a project set up the way he likes.
    new_project(&mut shell, &tmp.0, "cabinet", 1, false);
    done(&mut shell, "project.save_as_template", json!({}));
    assert!(matches!(shell.dialog(), Some(Dialog::Form(_))), "its form");
    done(&mut shell, "ui.dismiss", json!({}));
    done(
        &mut shell,
        "project.save_as_template",
        json!({"name": "Cabinet standard", "folder": path(&tmp.0)}),
    );
    let cabinet = tmp.0.join("Cabinet standard");
    // "The template … is made" is a success: a toast with the success mark, not the banner's warning triangle.
    assert_eq!(shell.banner(), None);
    let toast = shell.toast().expect("the result's toast");
    assert!(toast.text.contains("was created"), "{}", toast.text);
    assert_eq!(toast.tone(), ew_viewmodel::notifications::NoteTone::Success);
    assert_eq!(
        shell.settings().basic_project.as_deref(),
        Some(path(&cabinet).as_str()),
        "used for new projects unless the box is off"
    );
    done(&mut shell, "file.close", json!({}));

    // Editing a template, known as one.
    done(&mut shell, "templates.open", json!({}));
    done(&mut shell, "templates.edit", json!({"index": 2}));
    assert_eq!(shell.editing_template().as_deref(), Some("Cabinet standard"));
    assert!(
        shell.title().contains("Company standard: Cabinet standard"),
        "{}",
        shell.title()
    );
    assert!(
        !shell.settings().recent.iter().any(|r| r.path == path(&cabinet)),
        "a template is no recent project"
    );
    done(&mut shell, "file.close", json!({}));

    // Removed from the list, the folder stays.
    done(&mut shell, "templates.open", json!({}));
    done(&mut shell, "templates.remove", json!({"index": 1}));
    assert!(
        company.join("manifest.json").is_file(),
        "the folder stays on the disk"
    );
    let text = shell.describe();
    assert!(text.contains("The folder stays on the disk"), "{text}");
    assert!(
        text.contains("template 1 (for new projects) \"Cabinet standard\"") && !text.contains("template 2"),
        "{text}"
    );
    shell.shutdown();
}

/// The wizard's last step names the template: the name typed is its name in the list and its folder's; a name no
/// folder can have, or one another template has, is refused in words.
#[test]
fn the_wizards_name_makes_the_folder_and_the_lists_name() {
    let tmp = Tmp::new("templates-name");
    let mut shell = tmp.empty_shell(Mode::Gui);
    done(&mut shell, "tools.company_standard", json!({}));
    done(&mut shell, "wizard.goto", json!({"step": 9}));
    done(&mut shell, "wizard.folder", json!({"folder": path(&tmp.0)}));
    let refused = crate::common::failed(&mut shell, "wizard.set", json!({"field": "name", "value": "a:b"}));
    assert!(refused.contains("cannot contain"), "{refused}");
    done(
        &mut shell,
        "wizard.set",
        json!({"field": "name", "value": "Food plant standard"}),
    );
    assert_eq!(shell.wizard_name().as_deref(), Some("Food plant standard"));
    let dir = tmp.0.join("Food plant standard");
    assert_eq!(shell.wizard_target(), Some(dir.clone()));
    done(&mut shell, "wizard.finish", json!({}));
    assert!(dir.join("manifest.json").is_file());
    assert_eq!(shell.settings().templates[0].name, "Food plant standard");
    done(&mut shell, "wizard.cancel", json!({}));
    // Another template of that name could not be told apart in the list.
    done(&mut shell, "tools.company_standard", json!({}));
    let taken = crate::common::failed(
        &mut shell,
        "wizard.set",
        json!({"field": "name", "value": "Food plant standard"}),
    );
    assert!(
        taken.contains("Another company standard is already called"),
        "{taken}"
    );
    shell.shutdown();
}

/// Check level… says what the level is for and what each one stops, and a person sets it in the window.
#[test]
fn the_check_level_is_set_in_the_window_in_words() {
    let tmp = Tmp::new("templates-level");
    let mut shell = tmp.empty_shell(Mode::Gui);
    new_project(&mut shell, &tmp.0, "job", 1, false);
    done(&mut shell, "project.check_level", json!({}));
    let text = shell.describe();
    assert!(
        text.contains("how strictly the drawings are checked before they are issued."),
        "the purpose: {text}"
    );
    assert!(text.contains("field \"Check level\": \"Pre-delivery\""), "{text}");
    let Some(Dialog::Form(form)) = shell.dialog() else {
        panic!("the form")
    };
    assert!(
        shell
            .form_note(form, "level")
            .is_some_and(|n| n.contains("interruption point")),
        "what the chosen level stops"
    );
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "project.check_level", json!({"level": "full"}));
    done(&mut shell, "file.save", json!({}));
    let text = std::fs::read_to_string(tmp.0.join("job").join("project.jsonl")).unwrap();
    assert!(text.contains("\"release_scheme\":\"full\""), "{text}");
    assert_eq!(
        shell.dispatch("project.check_level", &json!({"level": "strict"})),
        Outcome::Failed {
            message: shell_bad_param("level")
        }
    );
    shell.shutdown();
}

/// The words of a parameter that has no such value.
fn shell_bad_param(name: &str) -> String {
    ew_viewmodel::strings::format(ew_viewmodel::key!("error-bad-param"), &[name])
}

/// Project properties name the template a project was made from, by its name in the list, and say so in words for a
/// template the list no longer holds; the ID and generation under it are not rows.
#[test]
fn project_properties_name_the_template_the_project_came_from() {
    let tmp = Tmp::new("templates-made-from");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let company = tmp.0.join("company.ew");
    done(&mut shell, "tools.company_standard", json!({}));
    done(&mut shell, "wizard.finish", json!({"dir": path(&company)}));
    done(&mut shell, "wizard.cancel", json!({}));
    done(&mut shell, "templates.open", json!({}));
    done(
        &mut shell,
        "templates.rename",
        json!({"index": 1, "name": "Company style"}),
    );
    done(&mut shell, "ui.dismiss", json!({}));
    new_project(&mut shell, &tmp.0, "job", 2, false);
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.project", json!({}));
    let made_from = |shell: &ShellModel| {
        let sheet = shell.property_grid().sheet().expect("the project's sheet");
        let rows: Vec<_> = sheet.sections.iter().flat_map(|s| &s.rows).collect();
        assert!(
            !rows.iter().any(|r| r.path.starts_with("basic_project.")),
            "no ID or generation rows"
        );
        rows.iter()
            .find(|r| r.path == "basic_project")
            .map(|r| ew_viewmodel::properties::value_text(r))
            .expect("the Made from template row")
    };
    assert_eq!(made_from(&shell), "Company style");
    // Taken out of the list, the project opened again: the row says so in words.
    done(&mut shell, "file.close", json!({}));
    done(&mut shell, "templates.open", json!({}));
    done(&mut shell, "templates.remove", json!({"index": 1}));
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "file.open", json!({"dir": path(&tmp.0.join("job"))}));
    done(&mut shell, "props.project", json!({}));
    assert_eq!(made_from(&shell), "a company standard that is not in your list");
    shell.shutdown();
}

/// The New project dialog reads its folders once per change of its fields, not every frame, and again
/// when the window asks (`recheck_new_project`: on regaining the focus and once a second): a folder made outside the
/// program meanwhile is seen without a field being typed.
#[test]
fn the_new_project_dialog_sees_a_folder_made_outside_when_the_window_asks() {
    let tmp = Tmp::new("new-project-recheck");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let folder = tmp.0.join("jobs");
    done(&mut shell, "file.new", json!({}));
    done(
        &mut shell,
        "new_project.set",
        json!({"name": "Job", "folder": path(&folder)}),
    );
    let note = |shell: &ShellModel| match shell.dialog() {
        Some(Dialog::Start(StartDialog::NewProject(d))) => d.note(),
        _ => panic!("the dialog"),
    };
    assert_eq!(
        note(&shell).as_deref(),
        Some("This folder does not exist yet. It is created when you click Create.")
    );
    std::fs::create_dir_all(&folder).expect("the folder made outside");
    assert!(note(&shell).is_some(), "read once for the fields as they stand");
    shell.recheck_new_project();
    assert_eq!(note(&shell), None, "the folder is there now");
    shell.shutdown();
}

/// A company standard whose folder is gone reads as the start page's card says it, in the Company standards dialog and
/// in New project (its line, and why Create is greyed); one whose folder holds no project says that, so the person
/// knows to look in the folder.
#[test]
fn a_gone_folder_reads_as_the_card_says_and_one_without_a_project_says_so() {
    let tmp = Tmp::new("templates-gone");
    let (gone, empty) = (tmp.0.join("gone.ew"), tmp.0.join("empty.ew"));
    copy_dir(Path::new(SAMPLE), &gone);
    copy_dir(Path::new(SAMPLE), &empty);
    let mut shell = tmp.empty_shell(Mode::Gui);
    done(&mut shell, "templates.add", json!({"dir": path(&gone)}));
    done(&mut shell, "templates.add", json!({"dir": path(&empty)}));
    done(&mut shell, "ui.dismiss", json!({}));
    std::fs::remove_dir_all(&gone).unwrap();
    std::fs::remove_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    done(&mut shell, "templates.open", json!({}));
    let Some(Dialog::Start(StartDialog::Templates(d))) = shell.dialog() else {
        panic!("the Company standards dialog")
    };
    let what: Vec<&str> = d.rows.iter().map(|r| r.what.as_str()).collect();
    assert_eq!(
        what,
        ["The folder was not found", "The folder contains no project"]
    );
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "file.new", json!({}));
    done(
        &mut shell,
        "new_project.set",
        json!({"name": "job", "folder": path(&tmp.0), "start": 2}),
    );
    let d = shell.dialog().expect("New project").clone();
    assert_eq!(
        spec(&d, &shell).primary.disabled.as_deref(),
        Some("The folder was not found")
    );
}

/// Company standards… gives its footer's New company standard… and Add from a folder… and a row's More entries the
/// icons the design draws before their labels (doc 16 §3.7), with and without a company standard.
#[test]
fn the_company_standards_buttons_carry_their_icons() {
    let tmp = Tmp::new("templates-icons");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let icons = |b: &[ew_viewmodel::dialogs::DialogButton]| b.iter().map(|b| b.icon).collect::<Vec<_>>();
    done(&mut shell, "templates.open", json!({}));
    let empty = spec(shell.dialog().expect("the dialog"), &shell);
    assert_eq!(
        empty.primary.icon,
        Some("plus"),
        "New company standard… of the empty state"
    );
    assert_eq!(icons(&empty.start), [Some("folder-plus")]);
    done(&mut shell, "ui.dismiss", json!({}));
    let dir = tmp.0.join("standard.ew");
    copy_dir(Path::new(SAMPLE), &dir);
    done(&mut shell, "templates.add", json!({"dir": path(&dir)}));
    let listed = spec(shell.dialog().expect("the dialog"), &shell);
    assert_eq!(icons(&listed.start), [Some("plus"), Some("folder-plus")]);
    let Some(Dialog::Start(StartDialog::Templates(d))) = shell.dialog() else {
        panic!("the dialog")
    };
    let (_, menu) = ew_viewmodel::dialogs::template_row_actions(1, &d.rows[0]);
    assert_eq!(icons(&menu), [Some("abc"), Some("folder"), Some("x")]);
}

/// Edit on a company standard that cannot be opened, its folder gone or holding no project, is greyed with the words
/// its row already says; on one that opens it can be pressed.
#[test]
fn edit_is_greyed_on_a_company_standard_that_cannot_be_opened() {
    let tmp = Tmp::new("templates-edit-greyed");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let (gone, empty, kept) = (
        tmp.0.join("gone.ew"),
        tmp.0.join("empty.ew"),
        tmp.0.join("kept.ew"),
    );
    for dir in [&gone, &empty, &kept] {
        copy_dir(Path::new(SAMPLE), dir);
        done(&mut shell, "templates.add", json!({"dir": path(dir)}));
    }
    std::fs::remove_dir_all(&gone).unwrap();
    std::fs::remove_dir_all(&empty).unwrap();
    std::fs::create_dir(&empty).unwrap();
    done(&mut shell, "ui.dismiss", json!({}));
    done(&mut shell, "templates.open", json!({}));
    let Some(Dialog::Start(StartDialog::Templates(d))) = shell.dialog() else {
        panic!("the dialog")
    };
    let edit = |dir: &Path| {
        let i = d.rows.iter().position(|r| r.dir == path(dir)).expect("its row");
        let (edit, _) = ew_viewmodel::dialogs::template_row_actions(i + 1, &d.rows[i]);
        (edit.disabled, d.rows[i].what.clone())
    };
    let (why, what) = edit(&gone);
    assert_eq!(why.as_deref(), Some("The folder was not found"));
    assert_eq!(why, Some(what), "the row's words");
    let (why, what) = edit(&empty);
    assert_eq!(why.as_deref(), Some("The folder contains no project"));
    assert_eq!(why, Some(what), "the row's words");
    assert_eq!(edit(&kept).0, None);
}

/// The value the open Title block fields… form shows for `path`: what the page's frame and title block print in the
/// cell of that path.
fn printed(shell: &mut ShellModel, path: &str) -> String {
    done(shell, "page.title_block", json!({}));
    let form = crate::common::form(shell);
    done(shell, "ui.dismiss", json!({}));
    let field = form.fields.iter().find(|f| f.name == path);
    field
        .unwrap_or_else(|| panic!("no cell prints {path}"))
        .value
        .clone()
}

/// Design 8: New project asks for the job once, and every answer prints in its cell. The drawing number follows the
/// job number and the end user the customer while nothing is typed in them; the cover of a project from a company
/// standard and the title block of a schematic page print each value.
#[test]
fn new_project_asks_for_the_job_and_the_drawings_print_it() {
    let tmp = Tmp::new("templates-job");
    let mut shell = tmp.empty_shell(Mode::Gui);
    done(&mut shell, "tools.company_standard", json!({}));
    done(&mut shell, "wizard.goto", json!({"step": 9}));
    done(
        &mut shell,
        "wizard.finish",
        json!({"dir": path(&tmp.0.join("company.ew"))}),
    );
    done(&mut shell, "wizard.cancel", json!({}));

    done(&mut shell, "file.new", json!({}));
    done(
        &mut shell,
        "new_project.set",
        json!({
            "name": "Mixer line",
            "folder": path(&tmp.0),
            "reference": "2612",
            "customer": "Example Machines and Mixing Plants of the Northern Region",
        }),
    );
    let text = shell.describe();
    for line in [
        "field \"Job number\": \"2612\"",
        "field \"Drawing number\": \"2612\" (Leave empty to use the job number)",
        "field \"End user\": \"Example Machines and Mixing Plants of the Northern Region\" (Leave empty to use the customer)",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let nl = shell.describe();
    assert!(
        nl.contains("Laat leeg voor de klant"),
        "Dutch End user hint: {nl}"
    );
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(press_primary(&mut shell), Outcome::Done);

    // The cover, page 1: the name large, the job number, the drawing number, the customer and the end user.
    done(&mut shell, "page.goto", json!({"folio": "1"}));
    let customer = "Example Machines and Mixing Plants of the Northern Region";
    for (path, value) in [
        ("project.object", "Mixer line"),
        ("project.reference", "2612"),
        ("project.drawing_id", "2612"),
        ("party.customer.name", customer),
        ("party.end_user.name", customer),
    ] {
        assert_eq!(printed(&mut shell, path), value, "the cover's {path}");
    }
    // A schematic page's title block: Project, Drawing, End user and Object.
    done(
        &mut shell,
        "page.new",
        json!({"folio": "5", "type": "multi_line"}),
    );
    for (path, value) in [
        ("project.object", "Mixer line"),
        ("project.reference", "2612"),
        ("project.drawing_id", "2612"),
        ("party.end_user.name", customer),
    ] {
        assert_eq!(printed(&mut shell, path), value, "the title block's {path}");
    }
    shell.shutdown();
}

/// A follower follows until something is typed in it, and an emptied one follows again (its field shows the value it
/// follows in grey, which is what Create writes); a job number of two lines waits under its field, and Create with it.
#[test]
fn the_followers_follow_until_typed_and_a_number_is_one_line() {
    let tmp = Tmp::new("templates-job-follow");
    let mut shell = tmp.empty_shell(Mode::Gui);
    done(&mut shell, "file.new", json!({}));
    let set = |shell: &mut ShellModel, params: serde_json::Value| {
        done(shell, "new_project.set", params);
        let Some(Dialog::Start(StartDialog::NewProject(d))) = shell.dialog() else {
            panic!("the dialog")
        };
        (
            d.drawing_id().to_owned(),
            d.end_user().to_owned(),
            d.job_problem(),
        )
    };
    let (drawing, end_user, _) = set(
        &mut shell,
        json!({"reference": "2612", "customer": "Example Machines"}),
    );
    assert_eq!(
        (drawing.as_str(), end_user.as_str()),
        ("2612", "Example Machines")
    );
    let (drawing, end_user, _) = set(
        &mut shell,
        json!({"drawing_id": "EL-7", "end_user": "Example Dairy"}),
    );
    assert_eq!((drawing.as_str(), end_user.as_str()), ("EL-7", "Example Dairy"));
    let (drawing, end_user, _) = set(
        &mut shell,
        json!({"reference": "2613", "customer": "Another Builder"}),
    );
    assert_eq!(
        (drawing.as_str(), end_user.as_str()),
        ("EL-7", "Example Dairy"),
        "typed, they stop following"
    );
    let (drawing, _, _) = set(&mut shell, json!({"drawing_id": ""}));
    assert_eq!(drawing, "2613", "emptied, it follows again");

    let (_, _, problem) = set(
        &mut shell,
        json!({"reference": "26\n12", "folder": path(&tmp.0), "name": "two"}),
    );
    assert_eq!(
        problem,
        Some(("reference", "A job number must be a single line.".to_owned()))
    );
    let d = shell.dialog().unwrap().clone();
    assert_eq!(
        spec(&d, &shell).primary.disabled.as_deref(),
        Some("A job number must be a single line."),
        "Create waits"
    );
    let (_, _, problem) = set(&mut shell, json!({"reference": "2612", "drawing_id": "EL\t7"}));
    assert_eq!(
        problem,
        Some(("drawing_id", "A drawing number must be a single line.".to_owned()))
    );
    let (_, _, problem) = set(&mut shell, json!({"drawing_id": "EL-7"}));
    assert_eq!(problem, None);
    shell.shutdown();
}

/// Headless, `file.new` takes the job's members: what is given replaces the template's value, what is left out keeps
/// it, and a number of two lines is refused in words before anything is made.
#[test]
fn file_new_writes_the_job_and_keeps_the_standards_value_where_none_is_given() {
    let tmp = Tmp::new("templates-job-script");
    let mut shell = tmp.empty_shell(Mode::Gui);
    let standard = tmp.0.join("standard.ew");
    done(
        &mut shell,
        "file.new",
        json!({
            "dir": path(&tmp.0.join("first")),
            "template": "builtin",
            "reference": "STD-1",
            "customer": "Example Machines",
            "end_user": "Example Dairy",
        }),
    );
    done(
        &mut shell,
        "project.save_as_template",
        json!({"name": "standard.ew", "folder": path(&tmp.0)}),
    );
    done(&mut shell, "file.close", json!({}));

    let refused = refused(
        &mut shell,
        "file.new",
        json!({"dir": path(&tmp.0.join("bad")), "template": path(&standard), "reference": "26\n12"}),
    );
    assert_eq!(refused, "new-project-job-number-line");
    assert!(!tmp.0.join("bad").exists(), "nothing is made");

    let job = tmp.0.join("job");
    done(
        &mut shell,
        "file.new",
        json!({"dir": path(&job), "template": path(&standard), "object": "Mixer line", "reference": "2612", "customer": ""}),
    );
    shell.shutdown();
    let (session, _) = ew_api::Session::open_read_only(&job, "test").expect("the project");
    let q = session.query();
    let project = q.project();
    let master = &project.master;
    assert_eq!(master.object_id.as_ref().map(|i| i.as_str()), Some("Mixer line"));
    assert_eq!(
        master.project_ref.as_ref().map(|i| i.as_str()),
        Some("2612"),
        "typed, it replaces"
    );
    assert_eq!(master.drawing_id, None, "no follower by script");
    let name = |role: ew_api::PartyRole| {
        let parties = project.parties.iter().filter(|p| p.role == role);
        parties
            .map(|p| p.name.neutral_or_first().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        name(ew_api::PartyRole::Customer),
        ["Example Machines"],
        "left empty, it stays"
    );
    assert_eq!(name(ew_api::PartyRole::EndUser), ["Example Dairy"]);
}
