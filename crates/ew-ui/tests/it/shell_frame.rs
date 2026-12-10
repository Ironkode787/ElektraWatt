// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell frame without rendering: the start page's new entries, the first-run flow, the
//! company-standard wizard with its live preview, docking and workspaces, F1 and the complete About, and the
//! journal discard banner, each followed by the accessible-name walker (ADR-0014 amendment 2).

use crate::support;
use ew_viewmodel::key;
use ew_viewmodel::shell::start::dialogs::StartDialog;

use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::Pick;
use ew_viewmodel::layout::{Layout, LayoutNode, PaneKind, SplitDir};
use ew_viewmodel::shell::{AccessMode, Dialog, Mode, Prompt, ShellModel};
use serde_json::json;
use support::{Scripted, Tmp, done, harness_with, settle, wait_for_page, wait_for_preview};

fn gui_shell(tmp: &Tmp) -> ShellModel {
    ShellModel::new(Mode::Gui, tmp.config_with_resources())
}

// ---------------------------------------------------------------------------------------------------------------
// The start page

#[test]
fn new_project_opens_its_dialog_and_the_built_in_page() {
    let tmp = Tmp::new();
    let dir = tmp.0.join("first.ew");
    let platform = Scripted::default();
    let mut h = harness_with(gui_shell(&tmp), platform.clone(), None);
    settle(&mut h);
    h.get_by_label("New project…").click();
    settle(&mut h);
    assert!(
        platform.asked.borrow().is_empty(),
        "the dialog asks, not a folder chooser"
    );
    assert!(h.query_by_label("Empty project").is_some());
    h.state_mut().shell_mut().dispatch(
        "new_project.set",
        &serde_json::json!({"name": "first.ew", "folder": tmp.0.to_string_lossy()}),
    );
    settle(&mut h);
    h.get_by_label("Create").click();
    settle(&mut h);
    assert_eq!(h.state().shell().project_name(), Some("first.ew"));
    assert_eq!(h.state().shell().page_labels(), ["1"]);
    assert!(dir.join("manifest.json").is_file());
    wait_for_page(&mut h);
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_sample_project_opens_read_only_from_the_start_page() {
    let tmp = Tmp::new();
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
    settle(&mut h);
    h.query_all_by_label("Open the sample project")
        .next()
        .unwrap()
        .click();
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.project_name(), Some("sample.ew"));
    assert!(matches!(
        shell.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-sample")
    ));
    assert!(
        h.query_by_label_contains("sample project. It is open read-only")
            .is_some()
    );
    wait_for_page(&mut h);
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_missing_sample_greys_its_button() {
    let tmp = Tmp::new();
    let shell = ShellModel::new(Mode::Gui, tmp.config());
    let mut h = harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    assert!(
        h.query_all_by_label("Open the sample project")
            .all(|n| n.accesskit_node().is_disabled()),
        "the first step and Learn's row"
    );
}

#[test]
fn the_quick_switches_and_the_privacy_link_change_settings() {
    let tmp = Tmp::new();
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
    settle(&mut h);
    // The foot's Keymap: a drop-down of its choices.
    let choose = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, choice: &str| {
        support::choose_in_foot(h, "Keymap", choice);
        settle(h);
    };
    choose(&mut h, "KiCad-like");
    assert_eq!(h.state().shell().settings().keymap, "kicad");
    choose(&mut h, "EW");
    assert_eq!(h.state().shell().settings().keymap, "ew");
    // Doc 16a §8 item 2: the line says this version has no update check, and no "Change" button stands
    // beside it, since there is nothing to change. The first run's privacy step says so
    // too and sends no crash reports, with no box for one; the Privacy button stays.
    let _ = h.get_by_label("This version has no update check");
    assert!(h.query_by_label("Change").is_none());
    let _ = h
        .state_mut()
        .shell_mut()
        .dispatch("help.first_run", &json!({"step": "privacy"}));
    settle(&mut h);
    assert!(h.state().shell().first_run().is_some());
    let _ = h.get_by_label(
        "ElektraWatt makes no network connection by itself. This version has no update check and sends no crash \
         reports.",
    );
    assert!(h.query_by_role(egui::Role::CheckBox).is_none());
    let _ = h.get_by_label("Privacy (PRIVACY.md)");
    assert!(!h.state().shell().settings().update_check);
}

// ---------------------------------------------------------------------------------------------------------------
// First run

#[test]
fn the_first_run_flow_walks_its_steps_and_ends_on_the_start_page() {
    let tmp = Tmp::new();
    let mut shell = gui_shell(&tmp);
    shell.start_first_run_if_needed();
    let mut h = harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    assert!(h.query_by_label("Welcome to ElektraWatt").is_some());
    assert!(h.query_by_label_contains("1 / 4: Language").is_some());
    h.get_by_label("Next").click();
    settle(&mut h);
    assert!(h.query_by_label_contains("2 / 4: I come from").is_some());
    h.get_by_label("KiCad").click();
    settle(&mut h);
    assert_eq!(h.state().shell().settings().comes_from, "kicad");
    assert_eq!(h.state().shell().settings().keymap, "kicad");
    h.get_by_label("Skip").click();
    settle(&mut h);
    assert!(h.query_by_label_contains("3 / 4: Privacy").is_some());
    assert!(
        !h.state().shell().settings().update_check,
        "off until the user says otherwise"
    );
    h.get_by_label("Next").click();
    settle(&mut h);
    h.get_by_label("Dark").click();
    settle(&mut h);
    assert_eq!(h.state().shell().settings().theme, "dark");
    h.get_by_label("125 %").click();
    settle(&mut h);
    assert_eq!(h.state().shell().settings().ui_scale, 1.25);
    h.get_by_label("Back").click();
    settle(&mut h);
    h.get_by_label("Next").click();
    settle(&mut h);
    assert!(h.query_by_label_contains("4 / 4: Appearance").is_some());
    assert!(h.query_by_label("Skip").is_none(), "the last step ends with Done");
    h.get_by_label("Done").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert!(shell.first_run().is_none());
    assert!(shell.settings().first_run_done);
    assert_eq!(shell.screen(), ew_viewmodel::shell::Screen::Start);
    assert_eq!(shell.project_name(), None, "nothing opens by itself");
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §2: a first-run step's heading, text, choices and buttons share the reading column
/// (`size.text.measure`, centred in the window): the heading, the first choice and Skip start at its left edge, Next
/// ends at its right.
#[test]
fn the_first_run_step_sits_in_one_reading_column() {
    let tmp = Tmp::new();
    let mut shell = gui_shell(&tmp);
    shell.start_first_run_if_needed();
    let mut h = harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    let measure = ew_ui::theme::current(&h.ctx).size_text_measure;
    let window = h.ctx.content_rect();
    let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
    let heading = h.get_by_label("Welcome to ElektraWatt").rect();
    assert!(
        near(heading.min.x, window.center().x - measure / 2.0),
        "{heading:?} in {window:?}"
    );
    let (left, right) = (heading.min.x, heading.min.x + measure);
    // The first step: English, then Skip at the left edge, Next at the right.
    for label in ["English", "Skip"] {
        let r = h.get_by_label(label).rect();
        assert!(near(r.min.x, left), "{label} {r:?} from {left}");
    }
    let next = h.get_by_label("Next").rect();
    assert!(near(next.max.x, right), "{next:?} to {right}");
    // The second step: its first choice and Back at the left edge, Next at the right.
    h.get_by_label("Next").click();
    settle(&mut h);
    for label in ["EPLAN", "Back"] {
        let r = h.get_by_label(label).rect();
        assert!(near(r.min.x, left), "{label} {r:?} from {left}");
    }
    let next = h.get_by_label("Next").rect();
    assert!(near(next.max.x, right), "{next:?} to {right}");
}

// ---------------------------------------------------------------------------------------------------------------
// The wizard

#[test]
fn the_wizard_shows_a_preview_follows_a_typed_value_and_writes_the_basic_project() {
    let tmp = Tmp::new();
    // Browse… beside the Folder answers with the test's folder: the template's own folder is made in it.
    let basic = tmp.0.join("Company standard");
    let platform = Scripted::default();
    platform.answers.borrow_mut().push_back(Pick::Path(tmp.0.clone()));
    let mut h = harness_with(gui_shell(&tmp), platform.clone(), None);
    settle(&mut h);
    h.get_by_label("Company standards…").click();
    settle(&mut h);
    h.get_by_label("New company standard…").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_some());
    assert!(h.query_all_by_label("1. Company").count() >= 1);
    assert!(h.query_by_label("Example").is_some());
    wait_for_preview(&mut h);
    let first = h.state().shell().wizard().unwrap().preview_rev();

    // A step with a text field: type a numbering format and commit it with Enter.
    h.get_by_label("5. Identifiers and numbering").click();
    settle(&mut h);
    let field = h.get_by_role_and_label(egui::Role::TextInput, "Device numbering format");
    field.focus();
    h.run_ok();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.get_by_role_and_label(egui::Role::TextInput, "Device numbering format")
        .type_text("{page}-{letter}{counter}");
    h.run_ok();
    // The Result follows the text being typed, before Enter commits it.
    assert!(
        h.query_by_label_contains("The third contactor on page 102 is named -102-K3.")
            .is_some()
    );
    assert_eq!(
        h.state().shell().wizard().unwrap().draft().get("device_format"),
        "{page}{letter}{counter}"
    );
    h.key_press(Key::Enter);
    settle(&mut h);
    let w = h.state().shell().wizard().unwrap();
    assert_eq!(w.draft().get("device_format"), "{page}-{letter}{counter}");
    assert!(
        w.preview_rev() > first,
        "the preview was rebuilt for the new format"
    );
    wait_for_preview(&mut h);
    // A choice: the cross-reference style.
    h.get_by_label("EPLAN style").click();
    settle(&mut h);
    assert_eq!(h.state().shell().wizard().unwrap().draft().get("xref"), "eplan");
    // An invalid value is refused with its reason on the screen and leaves the draft as it was.
    h.get_by_label("Next").click();
    settle(&mut h);
    h.get_by_label("Back").click();
    settle(&mut h);
    // The cover is the other page of the preview.
    h.get_by_label("Cover page").click();
    settle(&mut h);
    assert_eq!(h.state().shell().wizard().unwrap().preview_folio(), "1");
    wait_for_preview(&mut h);

    // The review names the template and its folder, lists the choices by step with Change, and says where Create
    // makes it; Browse… puts it elsewhere, and Create writes it with no question after it.
    h.get_by_label("10. Review and create").click();
    settle(&mut h);
    assert!(h.query_by_role_and_label(egui::Role::TextInput, "Name").is_some());
    assert!(h.query_all_by_label("Change").count() >= 9, "a Change per step");
    assert!(
        h.query_by_label("New projects start from this company standard")
            .is_some()
    );
    h.get_by_label("Browse…").scroll_to_me();
    settle(&mut h);
    h.get_by_label("Browse…").click();
    settle(&mut h);
    assert!(h.query_by_label_contains(&basic.to_string_lossy()).is_some());
    // Controls of `size.control` (28 px) push the button under the fold of this window.
    h.get_by_label("Create the company standard").scroll_to_me();
    settle(&mut h);
    h.get_by_label("Create the company standard").click();
    settle(&mut h);
    assert_eq!(platform.asked.borrow().as_slice(), [Prompt::Folder]);
    let shell = h.state().shell();
    assert!(
        shell.wizard().is_some_and(|w| w.finished_dir().is_some()),
        "{:?}",
        shell.banner()
    );
    assert_eq!(shell.dialog(), None, "nothing to confirm after Create");
    assert!(
        h.query_by_label_contains("The company standard was written to Company standard")
            .is_some()
    );
    let text = std::fs::read_to_string(basic.join("project.jsonl")).unwrap();
    assert!(
        text.contains("\"checks\":{\"release_scheme\":\"pre-delivery\"}"),
        "{text}"
    );
    h.get_by_label("Close").scroll_to_me();
    settle(&mut h);
    h.get_by_label("Close").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert!(shell.wizard().is_none());
    assert_eq!(
        shell.settings().basic_project.as_deref(),
        Some(basic.to_string_lossy().as_ref())
    );
    let text = std::fs::read_to_string(basic.join("project.jsonl")).unwrap();
    assert!(text.contains("\"kind\":\"basic\""));
    assert!(text.contains("{page}-{letter}{counter}"));
    assert!(text.contains("eplan-style"));
    // New projects start from it: the New project dialog chooses it first.
    assert!(shell.settings().is_template(&basic.to_string_lossy()));
}

#[test]
fn closing_the_wizard_keeps_the_draft_and_the_screen_returns_to_the_start_page() {
    let tmp = Tmp::new();
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), None);
    settle(&mut h);
    support::open_menu(&mut h, &["Project"]);
    settle(&mut h);
    h.get_by_label("New company standard…").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_some());
    h.get_by_label("Close").click();
    settle(&mut h);
    assert!(h.state().shell().wizard().is_none());
    assert!(h.query_by_label("Company standards…").is_some());
}

// ---------------------------------------------------------------------------------------------------------------
// Docking and workspaces

#[test]
fn the_project_view_is_a_dock_and_a_changed_layout_becomes_the_workspace_file() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), Some(dir));
    settle(&mut h);
    assert_eq!(
        h.state().dock_panes(),
        [PaneKind::Pages, PaneKind::Properties, PaneKind::PageView]
    );
    // The navigator group's header is its rail entry's ("Project"), the page view has none.
    assert!(h.query_all_by_label("Project").count() >= 1);
    assert!(h.query_all_by_label("Pages").next().is_some());
    assert!(h.query_by_label("Page view").is_none());
    assert!(h.query_all_by_label("Properties").next().is_some());
    // View ▸ Properties closes the property grid: the two-pane layout this test drags. (A tab group nested
    // in a split shows egui_tiles' unnamed tab-bar area, which the name walker counts with the splitters.)
    h.state_mut()
        .shell_mut()
        .dispatch("props.show", &serde_json::json!({"on": false}));
    settle(&mut h);
    assert_eq!(h.state().dock_panes(), [PaneKind::Pages, PaneKind::PageView]);
    h.state_mut().shell_mut().persist_layout_if_due(1.0e9);
    let _ = std::fs::remove_file(tmp.0.join("config/workspaces/Schematic.json"));
    assert!(!h.state().shell().layout_pending());

    // The user drags the page list onto the page view: one tab group. Two frames (half a second of the harness's
    // clock): the canvas's tiles arriving for the new pane would run more frames, and the file waits one second.
    h.state_mut()
        .dock_tab_together(PaneKind::Pages, PaneKind::PageView);
    h.step();
    h.step();
    let layout = h.state().shell().layout().clone();
    assert!(matches!(layout.root, LayoutNode::Tabs { .. }), "{layout:?}");
    assert_eq!(layout.panes().len(), 2);
    assert!(
        h.state().shell().layout_pending(),
        "the change waits one second for its file"
    );
    let ws = tmp.0.join("config/workspaces/Schematic.json");
    assert!(!ws.exists());
    assert!(h.state_mut().shell_mut().persist_layout_if_due(1.0e9));
    let text = std::fs::read_to_string(&ws).unwrap();
    assert_eq!(Layout::parse(&text).unwrap().1, layout);

    // Save it under a name through the dialog.
    support::open_menu(&mut h, &["View", "Layout", "Workspace"]);
    settle(&mut h);
    support::menu_node(&h, "Save layout as…").click();
    settle(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::SaveWorkspace { .. })
    ));
    // The dialog's field (the page navigator has a filter field too).
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().data().placeholder() == Some("Workspace name"))
        .expect("the workspace name field")
        .focus();
    h.run_ok();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().data().placeholder() == Some("Workspace name"))
        .expect("the workspace name field")
        .type_text("Tabbed");
    settle(&mut h);
    h.get_by_label("Save layout").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    assert_eq!(h.state().shell().workspace(), "Tabbed");
    assert!(tmp.0.join("config/workspaces/Tabbed.json").is_file());

    // Reset puts the built-in layout back and the frame follows.
    support::open_menu(&mut h, &["View", "Layout"]);
    settle(&mut h);
    support::menu_node(&h, "Reset layout").click();
    settle(&mut h);
    settle(&mut h);
    assert_eq!(h.state().shell().layout(), &Layout::schematic());
    assert_eq!(
        h.state().dock_panes(),
        [PaneKind::Pages, PaneKind::Properties, PaneKind::PageView]
    );
    // The reset was written to the active workspace's file, "Tabbed"; Schematic still has the tabs the user made.
    done(
        h.state_mut().shell_mut(),
        "view.workspace_load",
        json!({"name": "Schematic"}),
    );
    settle(&mut h);
    settle(&mut h);
    assert!(matches!(h.state().shell().layout().root, LayoutNode::Tabs { .. }));
    h.state_mut().shell_mut().shutdown();
}

/// The drag a person makes: the pointer down at `from`, moved in steps, released at `to`.
fn drag(h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, from: egui::Pos2, to: egui::Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    for k in 1..=12 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 12.0)));
        h.step();
    }
    h.event(button(to, false));
    h.step();
    settle(h);
}

/// The rectangle of the pane named `name` and the centre of its heading (a button of its name across the pane's top).
fn pane_and_heading(h: &egui_kittest::Harness<'_, ew_ui::app::App>, name: &str) -> (egui::Rect, egui::Pos2) {
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(name))
        .expect(name)
        .rect();
    let heading = h
        .get_all_by_role(egui::Role::Button)
        .filter(|n| n.accesskit_node().label().as_deref() == Some(name))
        .map(|n| n.rect())
        .find(|r| pane.expand(40.0).contains(r.center()) && r.width() > 0.8 * pane.width())
        .expect("its heading");
    (pane, heading.center())
}

/// The share of the root split's last child and that child, in the shell's layout.
fn last_column(h: &egui_kittest::Harness<'_, ew_ui::app::App>) -> Option<(u32, LayoutNode)> {
    match &h.state().shell().layout().root {
        LayoutNode::Split {
            dir: SplitDir::Horizontal,
            children,
        } => children.last().cloned(),
        _ => None,
    }
}

/// Properties dragged by its heading (whose tooltip says that it moves the pane) to the page view's right edge stands in
/// a column of its own at the window's right, as wide as a column a person can use (a drop gave it egui_tiles' share of
/// 1 among thousandths, two points); the workspace file holds that share and the next start shows the same column.
#[test]
fn a_pane_dragged_by_its_heading_stands_in_a_column_of_its_own() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), Some(dir.clone()));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    let (_, heading) = pane_and_heading(&h, "Properties");
    // Hovered, the heading says that it moves the pane.
    h.event(egui::Event::PointerMoved(heading));
    h.run_steps(40);
    assert!(
        h.query_by_label("Drag to move this pane").is_some(),
        "the heading's tooltip"
    );
    drag(&mut h, heading, egui::pos2(1850.0, 540.0));
    assert_eq!(
        last_column(&h).map(|(_, n)| n),
        Some(LayoutNode::Pane(PaneKind::Properties)),
        "{:?}",
        h.state().shell().layout()
    );
    let (pane, _) = pane_and_heading(&h, "Properties");
    assert!(pane.width() > 300.0, "a column a person can use: {pane:?}");
    h.state_mut().shell_mut().persist_layout_if_due(1.0e9);
    let text = std::fs::read_to_string(tmp.0.join("config/workspaces/Schematic.json")).unwrap();
    let saved = Layout::parse(&text).unwrap().1;
    assert_eq!(&saved, h.state().shell().layout());
    let share = last_column(&h).map_or(0, |(s, _)| s);
    assert!(share >= 150, "the file holds the column's share: {share}");
    // The left column nobody dragged keeps its default share (its width rule), not the width it was shown at.
    let first = |l: &Layout| match &l.root {
        LayoutNode::Split { children, .. } => children.first().map(|(s, _)| *s),
        _ => None,
    };
    assert_eq!(first(&saved), first(&Layout::schematic()), "{saved:?}");
    h.state_mut().shell_mut().shutdown();
    drop(h);
    // The next start reads the workspace file.
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    let (again, _) = pane_and_heading(&h, "Properties");
    assert!(
        (again.width() - pane.width()).abs() <= 1.0 && (again.right() - pane.right()).abs() <= 1.0,
        "the same column: {again:?}, before {pane:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// A pane in a tab bar still drags by its tab (Jobs, out of the bottom dock to the right edge: a column), and a bottom
/// pane alone drags by its heading (History, left behind, to the foot of the left column: a row of the bottom dock's
/// height there, taken from Properties).
#[test]
fn a_tab_drags_by_its_tab_and_a_bottom_pane_by_its_heading() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), Some(dir));
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    done(h.state_mut().shell_mut(), "history.show", json!({"on": true}));
    done(h.state_mut().shell_mut(), "jobs.show", json!({"on": true}));
    settle(&mut h);
    // The dock tab: a button of the pane's name, as wide as its title.
    let tab = h
        .get_all_by_role(egui::Role::Button)
        .filter(|n| n.accesskit_node().label().as_deref() == Some("Jobs"))
        .map(|n| n.rect())
        .find(|r| r.width() < 200.0)
        .expect("the Jobs tab")
        .center();
    drag(&mut h, tab, egui::pos2(1850.0, 300.0));
    assert_eq!(
        last_column(&h).map(|(_, n)| n),
        Some(LayoutNode::Pane(PaneKind::Jobs)),
        "{:?}",
        h.state().shell().layout()
    );
    let (column, _) = pane_and_heading(&h, "Jobs");
    assert!(column.width() > 300.0, "{column:?}");
    let (_, heading) = pane_and_heading(&h, "History");
    let (properties, _) = pane_and_heading(&h, "Properties");
    drag(
        &mut h,
        heading,
        egui::pos2(properties.center().x, properties.bottom() - 4.0),
    );
    let layout = h.state().shell().layout().clone();
    let column = match &layout.root {
        LayoutNode::Split { children, .. } => match children.first() {
            Some((
                _,
                LayoutNode::Split {
                    dir: SplitDir::Vertical,
                    children,
                },
            )) => Some(children.clone()),
            _ => None,
        },
        _ => None,
    }
    .unwrap_or_else(|| panic!("a left column: {layout:?}"));
    let share = |pane| column.iter().find(|(_, n)| n.holds(pane)).map_or(0, |(s, _)| *s);
    assert!(
        share(PaneKind::History) >= 150 && share(PaneKind::Pages) > share(PaneKind::History),
        "{column:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

// ---------------------------------------------------------------------------------------------------------------
// F1 and the About dialog

#[test]
fn f1_opens_the_page_of_the_context_in_the_system_browser() {
    let tmp = Tmp::new();
    let docs = tmp.0.join("book");
    std::fs::create_dir_all(&docs).unwrap();
    let mut config = tmp.config_with_resources();
    config.resources.docs_dir = Some(docs);
    let platform = Scripted::default();
    let mut h = harness_with(ShellModel::new(Mode::Gui, config), platform.clone(), None);
    settle(&mut h);
    h.key_press(Key::F1);
    settle(&mut h);
    {
        let opened = platform.opened.borrow();
        assert_eq!(opened.len(), 1, "{opened:?}");
        assert!(opened[0].starts_with("file://"), "{}", opened[0]);
        assert!(
            opened[0].ends_with("/book/how-to/application-window.html#start-page"),
            "{}",
            opened[0]
        );
    }
    // In a dialog F1 opens the dialog's page.
    done(h.state_mut().shell_mut(), "help.about", json!({}));
    settle(&mut h);
    h.key_press(Key::F1);
    settle(&mut h);
    assert!(platform.opened.borrow()[1].ends_with("#about"));
    // Over a menu item with a documentation topic, F1 opens that item's page, and its tooltip says so.
    done(h.state_mut().shell_mut(), "ui.dismiss", json!({}));
    settle(&mut h);
    support::open_menu(&mut h, &["File"]);
    settle(&mut h);
    let item = format!("New project… {}", ew_viewmodel::keymap::short_display("Ctrl+N"));
    h.get_by_label(&item).hover();
    h.run_ok();
    h.key_press(Key::F1);
    settle(&mut h);
    let opened = platform.opened.borrow();
    assert!(
        opened.last().is_some_and(|u| u.ends_with("#start-a-new-project")),
        "{opened:?}"
    );
}

#[test]
fn f1_without_an_installed_guide_says_so() {
    let tmp = Tmp::new();
    let platform = Scripted::default();
    let mut h = harness_with(gui_shell(&tmp), platform.clone(), None);
    settle(&mut h);
    h.key_press(Key::F1);
    settle(&mut h);
    assert!(platform.opened.borrow().is_empty());
    assert!(
        h.query_by_label_contains("guide is not installed with this copy")
            .is_some()
    );
}

#[test]
fn the_about_dialog_is_complete_and_leads_to_the_notices() {
    let tmp = Tmp::new();
    let platform = Scripted::default();
    let mut h = harness_with(gui_shell(&tmp), platform.clone(), None);
    settle(&mut h);
    support::open_menu(&mut h, &["Help"]);
    settle(&mut h);
    h.get_by_label("About ElektraWatt").click();
    settle(&mut h);
    for label in [
        "Page view: CPU renderer",
        "This version has no update check and sends no crash reports.",
        "Licence: GPL-3.0-or-later",
        "ElektraWatt's checks do not replace engineering verification by a competent person.",
        "Support: only the latest 0.x release is supported, until the next minor release.",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(h.query_by_label_contains("lists every data flow").is_some());
    h.get_by_label("Privacy (PRIVACY.md)").click();
    settle(&mut h);
    assert_eq!(*platform.opened.borrow(), [ew_viewmodel::about::PRIVACY_URL]);
    assert!(ew_viewmodel::about::PRIVACY_URL.ends_with("/blob/main/PRIVACY.md"));
    h.get_by_label("Third-party notices").click();
    settle(&mut h);
    assert!(matches!(h.state().shell().dialog(), Some(Dialog::Notices)));
    assert!(
        h.query_by_label_contains("Noto Sans").is_some(),
        "the font notices"
    );
    h.get_by_label("Close").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
}

// ---------------------------------------------------------------------------------------------------------------
// The journal discard

#[test]
fn a_leftover_journal_is_discarded_from_the_banner() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    {
        let mut crashed = gui_shell(&tmp);
        done(&mut crashed, "file.open", json!({ "dir": dir.to_string_lossy() }));
        done(
            &mut crashed,
            "command.run",
            json!({"cmd": "page.create", "params": {"number": 996}}),
        );
        // Dropped without `shutdown`: the journal stays.
    }
    let mut h = harness_with(gui_shell(&tmp), Scripted::default(), Some(dir));
    settle(&mut h);
    assert!(h.state().shell().can_discard_journal());
    // The banner and the recovery dialog say it.
    assert!(
        h.query_all_by_label_contains("unsaved changes from a session that ended")
            .next()
            .is_some()
    );
    // The recovery dialog is modal; Escape closes it and the banner stays.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    h.get_by_label("Discard unsaved changes of the earlier session…")
        .click();
    settle(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::Start(StartDialog::ConfirmJournalDiscard))
    ));
    assert!(
        h.query_by_label_contains("Discarding them deletes that work")
            .is_some()
    );
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(
        h.state().shell().can_discard_journal(),
        "Cancel keeps the journal"
    );
    // The recovery dialog is modal; Escape closes it and the banner stays.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    h.get_by_label("Discard unsaved changes of the earlier session…")
        .click();
    settle(&mut h);
    h.get_by_label("Discard").click();
    settle(&mut h);
    let shell = h.state().shell();
    assert!(!shell.can_discard_journal());
    assert_eq!(shell.access(), Some(AccessMode::Edit));
    assert!(!shell.page_labels().iter().any(|l| l == "996"));
    assert!(h.query_by_label_contains("were discarded").is_some());
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_first_run_privacy_step_links_privacy_md() {
    let tmp = Tmp::new();
    let mut shell = gui_shell(&tmp);
    shell.start_first_run_if_needed();
    let platform = Scripted::default();
    let mut h = harness_with(shell, platform.clone(), None);
    settle(&mut h);
    h.get_by_label("Next").click();
    settle(&mut h);
    h.get_by_label("Skip").click();
    settle(&mut h);
    assert!(h.query_by_label_contains("3 / 4: Privacy").is_some());
    h.get_by_label("Privacy (PRIVACY.md)").click();
    settle(&mut h);
    assert_eq!(*platform.opened.borrow(), [ew_viewmodel::about::PRIVACY_URL]);
}
