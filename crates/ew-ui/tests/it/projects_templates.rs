// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New project, the templates and the template wizard by the window's own path: the templates' list as the choice
//! of what new projects start from, a template renamed in it and opened from it, Browse… that comes back with nothing,
//! Create's reason beside it, the wizard's folder and its Close.

use crate::support::{Scripted, Tmp, harness_with, settle};
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_viewmodel::shell::start::dialogs::StartDialog;
use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
use ew_viewmodel::strings;
use ew_viewmodel::wizard::{Step, fields_of};
use serde_json::json;

fn gui_shell(tmp: &Tmp) -> ShellModel {
    ShellModel::new(Mode::Gui, tmp.config_with_resources())
}

/// A project folder `name` in the test's folder, made and closed, for the templates' list.
fn template_folder(shell: &mut ShellModel, tmp: &Tmp, name: &str) -> String {
    let dir = tmp.0.join(name).to_string_lossy().into_owned();
    crate::support::done(shell, "file.new", json!({"dir": dir, "template": "builtin"}));
    crate::support::done(shell, "file.close", json!({}));
    dir
}

/// The Templates dialog's list is the choice of what new projects start from: the radio of a row makes that template
/// the one in use, and No template takes it off. A name typed into a row's name field (its More menu's Rename) and
/// saved with Save name shows in the list, in New project's Start from and after the program starts again; a name
/// another template has is refused in words. Edit closes the dialog and opens the template with its band.
#[test]
fn the_templates_list_chooses_renames_and_edits() {
    let tmp = Tmp::new();
    let mut shell = gui_shell(&tmp);
    let first = template_folder(&mut shell, &tmp, "First job");
    let second = template_folder(&mut shell, &tmp, "Second job");
    crate::support::done(&mut shell, "templates.add", json!({"dir": first}));
    crate::support::done(&mut shell, "templates.add", json!({"dir": &second}));
    let mut h = harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    crate::support::dispatch(&mut h, "templates.open", json!({}));
    settle(&mut h);
    // The second row's radio: new projects start from it; the last row takes it off again.
    h.get_by_role_and_label(egui::Role::RadioButton, "Second job")
        .click();
    settle(&mut h);
    assert_eq!(
        h.state().shell().settings().basic_project.as_deref(),
        Some(second.as_str())
    );
    assert!(
        h.query_by_label_contains("New projects now start from “Second job”")
            .is_some()
    );
    h.get_by_role_and_label(egui::Role::RadioButton, "No company standard")
        .click();
    settle(&mut h);
    assert_eq!(h.state().shell().settings().basic_project, None);
    // The second row's More, its Rename, a new name typed, Save name.
    let more = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, row: usize| {
        h.query_all_by_label("More")
            .nth(row)
            .expect("the row's More")
            .click();
        settle(h);
    };
    more(&mut h, 1);
    // Remove from the list says on hover that the folder stays on the disk.
    let remove = h.get_by_label("Remove from the list");
    assert_eq!(
        remove.accesskit_node().description().as_deref(),
        Some("The folder stays on the disk."),
        "the entry's tooltip"
    );
    h.get_by_label("Rename").click();
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.get_by_role(egui::Role::TextInput).type_text("Spare starter");
    h.run_ok();
    h.get_by_label("Save name").click();
    settle(&mut h);
    assert!(
        h.query_by_role_and_label(egui::Role::RadioButton, "Spare starter")
            .is_some(),
        "the list shows the new name"
    );
    assert!(h.query_all_by_label("Second job").next().is_none());
    // A name the other template has is refused in words, and the list keeps both names.
    more(&mut h, 1);
    h.get_by_label("Rename").click();
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.get_by_role(egui::Role::TextInput).type_text("First job");
    h.run_ok();
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(
        h.query_by_label_contains("Another company standard is already called “First job”")
            .is_some()
    );
    let names: Vec<String> = h
        .state()
        .shell()
        .settings()
        .templates
        .iter()
        .map(|t| t.name.clone())
        .collect();
    assert_eq!(names, ["First job", "Spare starter"]);
    // Edit of the first row, the refused name given up: the dialog closes and the template opens with its band.
    h.key_press(Key::Escape);
    settle(&mut h);
    h.query_all_by_label("Edit")
        .next()
        .expect("the first row's Edit")
        .click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    assert_eq!(h.state().shell().editing_template().as_deref(), Some("First job"));
    assert!(
        h.query_by_label_contains("You are editing the company standard")
            .is_some()
    );
    h.state_mut().shell_mut().shutdown();
    // The program started again: the settings keep the name, and New project lists it.
    let mut again = gui_shell(&tmp);
    crate::support::done(&mut again, "file.new", json!({}));
    let Some(Dialog::Start(StartDialog::NewProject(d))) = again.dialog() else {
        panic!("{:?}", again.dialog())
    };
    assert!(
        d.starts.iter().any(|l| l.name == "Spare starter"),
        "{:?}",
        d.starts
    );
}

/// The wizard's step of wire sizes is named by what it sets, and an installation without example pages shows no
/// Example column that only says it has none.
#[test]
fn the_wizard_names_its_wire_step_and_shows_no_empty_example() {
    let tmp = Tmp::new();
    for (shell, example) in [
        (ShellModel::new(Mode::Gui, tmp.config()), false),
        (gui_shell(&tmp), true),
    ] {
        let mut h = harness_with(shell, Scripted::default(), None);
        settle(&mut h);
        crate::support::dispatch(&mut h, "tools.company_standard", json!({}));
        settle(&mut h);
        assert!(h.query_by_label("4. Wire cross-sections").is_some());
        assert_eq!(h.query_by_label("Cover page").is_some(), example);
        assert!(
            h.query_by_label_contains("do not come with this installation")
                .is_none()
        );
        crate::support::dispatch(&mut h, "wizard.cancel", json!({}));
    }
}

/// The notice, its text height and the first revision label are taken on Enter or on leaving their field, like the
/// wizard's other fields: while one is typed the standard keeps the old value, with a point and with a comma as decimal
/// mark.
#[test]
fn a_previewed_field_of_the_standard_is_taken_when_left() {
    for (language, old, typed) in [("en", "0.9", "1.5"), ("nl", "0,9", "1,5")] {
        let tmp = Tmp::new();
        let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
        settle(&mut h);
        crate::support::dispatch(&mut h, "view.language", json!({ "value": language }));
        crate::support::dispatch(&mut h, "tools.company_standard", json!({}));
        let set = json!({"field": "company_notice_height", "value": old});
        crate::support::dispatch(&mut h, "wizard.set", set);
        settle(&mut h);
        for (step, field, old, typed) in [
            (Step::Company, "company_notice_height", old, typed),
            (Step::Company, "company_notice", "", "Property of Example Panels"),
            (Step::Revisions, "first_revision", "V1.0", "Draft"),
        ] {
            crate::support::dispatch(&mut h, "wizard.goto", json!({"step": step.index()}));
            settle(&mut h);
            let label = fields_of(step)
                .find(|f| f.key == field)
                .map(|f| strings::text(f.label_key))
                .expect("its field");
            let kept = |h: &egui_kittest::Harness<'_, ew_ui::app::App>| {
                h.state().shell().wizard().unwrap().draft().shown(field)
            };
            let retype = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>| {
                h.get_by_label(label).click();
                settle(h);
                h.key_press_modifiers(Modifiers::COMMAND, Key::A);
                h.run_ok();
                h.event(egui::Event::Text(typed.to_owned()));
                settle(h);
            };
            retype(&mut h);
            assert_eq!(kept(&h), old, "{language} {field}: not taken while typed");
            // Tab leaves the field with its text.
            h.key_press(Key::Tab);
            settle(&mut h);
            assert_eq!(kept(&h), typed, "{language} {field}: taken when left");
        }
        crate::support::dispatch(&mut h, "wizard.cancel", json!({"answer": "discard"}));
    }
}

/// A profile the sections leave no room for is refused when its radio is picked: the radio keeps showing what the
/// draft holds, the words name the step the sections are on, and the steps stay free (Back works).
#[test]
fn a_refused_choice_is_not_kept_and_the_steps_stay_free() {
    let tmp = Tmp::new();
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
    settle(&mut h);
    crate::support::dispatch(&mut h, "tools.company_standard", json!({}));
    for (field, value) in [
        ("colour", "default"),
        ("size", "default"),
        ("sections", "1 3-99 Power"),
    ] {
        crate::support::dispatch(&mut h, "wizard.set", json!({"field": field, "value": value}));
    }
    crate::support::dispatch(&mut h, "wizard.goto", json!({"step": 2}));
    settle(&mut h);
    let picked = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str| {
        h.get_by_role_and_label(egui::Role::RadioButton, label)
            .accesskit_node()
            .toggled()
            == Some(egui::accesskit::Toggled::True)
    };
    h.get_by_role_and_label(egui::Role::RadioButton, "EN 60204-1 machine")
        .click();
    settle(&mut h);
    assert_eq!(
        h.state().shell().wizard().unwrap().draft().get("colour"),
        "default"
    );
    assert!(picked(&h, "None") && !picked(&h, "EN 60204-1 machine"));
    assert!(
        h.query_by_label_contains("change the sections first, in step 6, Structure and sections")
            .is_some()
    );
    h.get_by_label("Back").click();
    settle(&mut h);
    assert_eq!(h.state().shell().wizard().unwrap().step().index(), 1);
    crate::support::dispatch(&mut h, "wizard.cancel", json!({"answer": "discard"}));
}

/// New project: Browse… that comes back with nothing leaves what was typed; Create's reason
/// stands over it for each thing missing or wrong; a folder typed without its whole path is read from the projects
/// folder; and the dialog's rows stay where they were drawn while it is filled in.
#[test]
fn new_project_says_why_create_waits_and_keeps_what_was_typed() {
    use ew_ui::app::Pick;
    let tmp = Tmp::new();
    let platform = Scripted::default();
    let mut h = harness_with(gui_shell(&tmp), platform.clone(), None);
    settle(&mut h);
    h.get_by_label("New project…").click();
    settle(&mut h);
    let browse = h.get_by_label("Browse…").rect();
    let set = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, params| {
        crate::support::dispatch(h, "new_project.set", params);
        settle(h);
    };
    let reason = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, text: &str| {
        h.query_by_label_contains(text).is_some()
    };
    // No folder: Create waits and says why; the rows did not move for the line.
    set(&mut h, json!({"folder": ""}));
    assert!(reason(&h, "Choose a folder for the project with Browse…"));
    assert!(h.get_by_label("Create").accesskit_node().is_disabled());
    assert_eq!(h.get_by_label("Browse…").rect(), browse, "the rows stay put");
    // No name.
    set(&mut h, json!({"folder": "pumpstation", "name": ""}));
    assert!(reason(&h, "Type a name for the project."));
    // Browse… that comes back with nothing keeps the folder typed.
    platform
        .answers
        .borrow_mut()
        .push_back(Pick::Path(std::path::PathBuf::new()));
    set(&mut h, json!({"name": "Pump station"}));
    h.get_by_label("Browse…").click();
    settle(&mut h);
    let Some(Dialog::Start(StartDialog::NewProject(d))) = h.state().shell().dialog() else {
        panic!("the dialog stays open")
    };
    assert_eq!(d.folder, "pumpstation");
    // A folder typed without its whole path is read from the projects folder. One that is not there yet is made by
    // Create, and the line over Create says so; a file of that name in
    // its way is refused in words.
    assert!(reason(
        &h,
        "This folder does not exist yet. It is created when you click Create."
    ));
    assert!(!h.get_by_label("Create").accesskit_node().is_disabled());
    let projects = tmp.0.join("config").join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::write(projects.join("pumpstation"), b"").unwrap();
    set(&mut h, json!({"name": "Pump station"}));
    assert!(reason(&h, "There is already a file with the name of this folder"));
    assert!(h.get_by_label("Create").accesskit_node().is_disabled());
    std::fs::remove_file(projects.join("pumpstation")).unwrap();
    let folder = format!("pumpstation{}stage 1", std::path::MAIN_SEPARATOR);
    set(&mut h, json!({"folder": folder}));
    assert!(reason(
        &h,
        "This folder does not exist yet. It is created when you click Create."
    ));
    let target = projects.join("pumpstation").join("stage 1").join("Pump station");
    assert!(reason(&h, &target.to_string_lossy()), "the line says where");
    assert!(!h.get_by_label("Create").accesskit_node().is_disabled());
    // No "the rows stay put" here: this line names the folder, and whether it takes one line or two follows from the
    // length of the temporary folder's path, which holds the process's number. The line without a path, above, is
    // the one that shows the room is kept.
    h.get_by_label("Create").click();
    settle(&mut h);
    assert!(
        target.join("manifest.json").is_file(),
        "Create made the folders on the way"
    );
    // A project of that name there already.
    crate::support::dispatch(&mut h, "file.new", json!({"discard": true}));
    settle(&mut h);
    set(&mut h, json!({"folder": folder, "name": "Pump station"}));
    assert!(reason(&h, "A folder with that name already exists"));
    h.state_mut().shell_mut().shutdown();
}

/// New project's End user follows the customer in grey while untyped, "Leave empty to use the customer" at its right:
/// a customer longer than the field is cut short before that label, never drawn under it.
#[test]
fn a_long_followed_customer_is_cut_before_its_label() {
    let tmp = Tmp::new();
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
    settle(&mut h);
    h.get_by_label("New project…").click();
    settle(&mut h);
    let customer = "Example Food Processing and Packaging Cooperative of the Northern Provinces and Islands";
    crate::support::dispatch(&mut h, "new_project.set", json!({ "customer": customer }));
    settle(&mut h);
    let painted: Vec<(String, egui::Rect)> = (crate::support::texts(&h).iter())
        .map(|t| {
            (
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )
        })
        .collect();
    let label = (painted.iter())
        .find(|(t, _)| t == "Leave empty to use the customer")
        .map(|(_, r)| *r)
        .expect("the label");
    // The grey copy in End user's row, beside the label; Customer's own field above holds the same words.
    let hint = (painted.iter())
        .find(|(t, r)| t.starts_with("Example Food") && r.y_range().contains(label.center().y))
        .map(|(_, r)| *r)
        .expect("the customer in grey");
    assert!(
        hint.right() <= label.left(),
        "the grey copy ends at {}, the label starts at {}",
        hint.right(),
        label.left()
    );
    h.state_mut().shell_mut().shutdown();
}

/// Close with answers in the wizard asks before it goes:
/// Back to the wizard stays, Close keeps the answers for the next time, and Close and discard my answers drops them.
#[test]
fn closing_the_wizard_with_answers_asks_and_keeps_them() {
    let tmp = Tmp::new();
    let draft = tmp.0.join("config").join("wizard-draft.json");
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
    settle(&mut h);
    let open_with_answer = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>| {
        crate::support::dispatch(h, "tools.company_standard", json!({}));
        crate::support::dispatch(
            h,
            "wizard.set",
            json!({"field": "company_name", "value": "Example Panels"}),
        );
        settle(h);
    };
    open_with_answer(&mut h);
    h.get_by_label("Close").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_some(), "Close asks first");
    assert!(h.query_by_label_contains("Your answers are kept").is_some());
    h.get_by_label("Back to the wizard").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_some_and(|w| !w.closing()));
    h.get_by_label("Close").click();
    settle(&mut h);
    h.get_by_label("Close").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_none());
    assert!(draft.is_file(), "the answers are kept");
    crate::support::dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    assert_eq!(
        h.state().shell().wizard().unwrap().draft().get("company_name"),
        "Example Panels"
    );
    h.get_by_label("Close").click();
    settle(&mut h);
    h.get_by_label("Close and discard my answers").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_none());
    assert!(!draft.exists(), "the answers are dropped");
}

/// Sections of a running project: a page put in a section that is not there is refused
/// with a sentence that says how to make it; New section… makes it; its row in the Pages list and its link in Project
/// properties open Edit section…, which renames it and changes its folio range in one step.
#[test]
fn a_running_projects_sections_are_made_renamed_and_ranged() {
    let tmp = Tmp::new();
    let mut shell = gui_shell(&tmp);
    let dir = tmp.0.join("job").to_string_lossy().into_owned();
    crate::support::done(&mut shell, "file.new", json!({"dir": dir, "template": "builtin"}));
    let refused = shell.dispatch(
        "page.new",
        &json!({"folio": "301", "type": "multi_line", "section": "3"}),
    );
    let ew_viewmodel::shell::Outcome::Failed { message } = refused else {
        panic!("{refused:?}")
    };
    assert!(
        message.starts_with("The project has no section 3 yet. Make it with New section…"),
        "{message}"
    );
    assert!(!message.contains("section:"), "{message}");
    crate::support::done(
        &mut shell,
        "section.new",
        json!({"number": "3", "title": "Cabinet", "first": "300", "last": "399"}),
    );
    let mut h = harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    // The Pages list's section row: its menu edits it.
    h.get_by_label("Section 3 - Cabinet, section").click_secondary();
    settle(&mut h);
    h.get_by_label("Edit section…").click();
    settle(&mut h);
    let fields = |h: &egui_kittest::Harness<'_, ew_ui::app::App>| match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => {
            assert_eq!(f.action, "section.edit");
            f.fields
                .iter()
                .map(|x| (x.name.to_string(), x.value.clone()))
                .collect::<Vec<_>>()
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(
        fields(&h),
        [
            ("number".to_owned(), "3".to_owned()),
            ("title".to_owned(), "Cabinet".to_owned()),
            ("first".to_owned(), "300".to_owned()),
            ("last".to_owned(), "399".to_owned()),
            ("function".to_owned(), String::new()),
            ("location".to_owned(), String::new()),
        ]
    );
    // A range that runs backwards is refused in words; a good one is applied with the new title.
    let apply = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, title: &str, first: &str, last: &str| {
        h.state_mut().shell_mut().dispatch(
            "section.edit",
            &json!({"number": "3", "title": title, "first": first, "last": last}),
        )
    };
    let _ = apply(&mut h, "Cabinet layout", "350", "320");
    settle(&mut h);
    assert!(h.query_by_label_contains("comes after the last").is_some());
    assert_eq!(
        apply(&mut h, "Cabinet layout", "300", "349"),
        ew_viewmodel::shell::Outcome::Done
    );
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    let sections: Vec<String> = (h.state().shell().navigator_rows().into_iter())
        .filter_map(|r| match r.kind {
            ew_viewmodel::navigator::RowKind::Node { label, .. } if r.key != "s:front" => Some(label),
            _ => None,
        })
        .collect();
    assert!(
        matches!(sections.as_slice(), [one] if one.ends_with("Cabinet layout")),
        "{sections:?}"
    );
    // Its Edit section… shows the new range.
    crate::support::dispatch(&mut h, "section.edit", json!({"number": 3}));
    settle(&mut h);
    assert!(fields(&h).contains(&("last".to_owned(), "349".to_owned())));
    h.state_mut().shell_mut().shutdown();
}
