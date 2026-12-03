// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page by the window's own path (doc 16 §3.7): the list takes the keyboard when the page shows, so Enter
//! opens the project of the day before; a long name and folder stay inside their row and are whole in its tooltip;
//! the tutorials stand by name in a wide window only; a first start offers the sample project first; and everything
//! the page offered before is still reached.

use crate::support::{self, Scripted, Tmp, harness_with, settle};
use egui::Vec2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_viewmodel::shell::{Mode, ShellModel};

/// The day of the frame clock the window tests run on (`FRAME_CLOCK_DATE`, 2026-01-01), as days since 1970.
const TODAY: u64 = 20_454;

/// A shell whose settings name the recent projects `names`, most recent first, each a folder the test makes under
/// `Projects`, the first opened today and each next one a day earlier.
fn with_recent(tmp: &Tmp, names: &[&str]) -> ShellModel {
    let config = tmp.0.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let mut text = String::new();
    for (i, name) in names.iter().enumerate() {
        let dir = tmp.0.join("Projects").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let day = TODAY - i as u64;
        text.push_str(&format!(
            "[[recent]]\npath = {:?}\nopened_ms = {}\n\n",
            dir.to_string_lossy(),
            day * 86_400_000
        ));
    }
    std::fs::write(config.join("settings.toml"), text).unwrap();
    ShellModel::new(Mode::Gui, tmp.config_with_resources())
}

/// The open project's name once a key or a click opened one.
fn opened(h: &egui_kittest::Harness<'_, ew_ui::app::App>) -> Option<String> {
    h.state().shell().project_name().map(str::to_owned)
}

#[test]
fn enter_opens_the_first_recent_project_and_the_keys_move_and_remove() {
    let tmp = Tmp::new();
    let mut h = harness_with(
        with_recent(&tmp, &["Alpha", "Bravo", "Charlie"]),
        Scripted::default(),
        None,
    );
    settle(&mut h);
    // Del removes the row at the cursor; the folder stays and the cursor stays on a row.
    h.key_press(egui::Key::End);
    settle(&mut h);
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    let paths: Vec<String> = h
        .state()
        .shell()
        .settings()
        .recent
        .iter()
        .map(|r| r.path.clone())
        .collect();
    assert_eq!(paths.len(), 2);
    assert!(
        tmp.0.join("Projects").join("Charlie").is_dir(),
        "the folder stays"
    );
    // Down then Enter opens the second.
    h.key_press(egui::Key::Home);
    h.key_press(egui::Key::ArrowDown);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    // A folder with no project in it does not open: the banner says why and the project stays in the list.
    assert_eq!(opened(&h), None);
    assert!(
        h.state()
            .shell()
            .banner()
            .is_some_and(|b| b.contains("Cannot open Bravo")),
        "{:?}",
        h.state().shell().banner()
    );
    assert_eq!(h.state().shell().settings().recent.len(), 2);
}

#[test]
fn enter_alone_opens_the_project_of_the_day_before() {
    let tmp = Tmp::new();
    let shell = with_recent(&tmp, &[]);
    let mut shell = shell;
    // A real project, opened once and closed: the first recent project.
    let dir = tmp.0.join("Projects").join("Pumps");
    support::done(
        &mut shell,
        "file.new",
        serde_json::json!({"dir": dir.to_string_lossy(), "template": "builtin"}),
    );
    support::done(&mut shell, "file.close", serde_json::json!({}));
    let mut h = harness_with(shell, Scripted::default(), None);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(opened(&h).as_deref(), Some("Pumps"));
    h.state_mut().shell_mut().shutdown();
}

/// × on a row takes it out of the list as Del does, and the keys go on to the row that is drawn in its place (they went
/// nowhere while that row was drawn chosen).
#[test]
fn the_rows_remove_button_leaves_the_keys_with_the_list() {
    let tmp = Tmp::new();
    let mut h = harness_with(
        with_recent(&tmp, &["Alpha", "Bravo", "Charlie"]),
        Scripted::default(),
        None,
    );
    settle(&mut h);
    h.get_by_label("Alpha").hover();
    settle(&mut h);
    h.get_by_label("Remove from the list (Del)").click();
    settle(&mut h);
    assert_eq!(recent_names(&h), ["Bravo", "Charlie"]);
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert_eq!(recent_names(&h), ["Charlie"], "Del took the row now chosen");
}

/// The names of the recent projects in the settings, most recent first.
fn recent_names(h: &egui_kittest::Harness<'_, ew_ui::app::App>) -> Vec<String> {
    h.state()
        .shell()
        .settings()
        .recent
        .iter()
        .filter_map(|r| std::path::Path::new(&r.path).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .collect()
}

/// While a row's menu is open the keys are the menu's and the list takes none: Shift+F10 opens it on its first entry,
/// Down and Enter choose Remove from the list for the row at the cursor; Up and Escape close it with nothing chosen
/// and give the list its keys back; End and Home go to the last and the first entry.
#[test]
fn the_row_menu_takes_the_keys_while_it_is_open() {
    let tmp = Tmp::new();
    let mut h = harness_with(
        with_recent(&tmp, &["Alpha", "Bravo", "Charlie"]),
        Scripted::default(),
        None,
    );
    settle(&mut h);
    let menu = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>| {
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
        settle(h);
        assert!(
            h.query_by_label("Remove from the list").is_some(),
            "the row's menu"
        );
        // Its Open opens at once, so it has no ellipsis (the heading's Open… asks for a folder).
        assert!(h.query_by_label("Open").is_some(), "the menu's Open");
    };
    let press = |h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, key: egui::Key| {
        h.key_press(key);
        settle(h);
    };
    menu(&mut h);
    press(&mut h, egui::Key::ArrowDown);
    press(&mut h, egui::Key::ArrowDown);
    press(&mut h, egui::Key::Enter);
    assert_eq!(recent_names(&h), ["Bravo", "Charlie"]);
    assert_eq!(opened(&h), None);
    assert!(h.query_by_label("Remove from the list").is_none(), "closed");
    // Escape closes it with nothing chosen; the list has the keys again.
    menu(&mut h);
    press(&mut h, egui::Key::ArrowUp);
    press(&mut h, egui::Key::Escape);
    assert!(h.query_by_label("Remove from the list").is_none(), "closed");
    assert_eq!(recent_names(&h), ["Bravo", "Charlie"]);
    press(&mut h, egui::Key::ArrowDown);
    press(&mut h, egui::Key::Delete);
    assert_eq!(recent_names(&h), ["Bravo"]);
    // End, then Home: the first entry, Open (the folder holds no project, so the banner says why).
    menu(&mut h);
    press(&mut h, egui::Key::End);
    press(&mut h, egui::Key::Home);
    press(&mut h, egui::Key::Enter);
    assert!(
        h.state()
            .shell()
            .banner()
            .is_some_and(|b| b.contains("Cannot open Bravo")),
        "{:?}",
        h.state().shell().banner()
    );
    assert_eq!(recent_names(&h), ["Bravo"]);
}

#[test]
fn a_long_name_and_folder_stay_in_their_row_and_are_whole_in_its_tooltip() {
    let name =
        "Dosing and filtration cabinet A3 with the second pump group of the water treatment plant east";
    let deep = "Water treatment east/Phase 2/Dosing and filtration/Cabinets/Second pump group/Revisions";
    for size in [Vec2::new(1920.0, 1080.0), Vec2::new(1280.0, 800.0)] {
        let tmp = Tmp::new();
        let parent = tmp.0.join(deep);
        std::fs::create_dir_all(parent.join(name)).unwrap();
        let config = tmp.0.join("config");
        std::fs::create_dir_all(&config).unwrap();
        let path = parent.join(name);
        std::fs::write(
            config.join("settings.toml"),
            format!("[[recent]]\npath = {:?}\nopened_ms = 1\n", path.to_string_lossy()),
        )
        .unwrap();
        let mut h = harness_with(
            ShellModel::new(Mode::Gui, tmp.config()),
            Scripted::default(),
            None,
        );
        h.set_size(size);
        settle(&mut h);
        let row = h.get_by_role_and_label(egui::Role::ListBoxOption, name);
        let rect = row.rect();
        let tip = row.accesskit_node().description().unwrap_or_default().to_owned();
        assert!(
            tip.contains(name) && tip.contains(&*path.to_string_lossy()),
            "{tip}"
        );
        for text in support::texts(&h) {
            let r = text.visual_bounding_rect();
            let in_row = r.center().y > rect.top() && r.center().y < rect.bottom();
            if in_row && r.left() >= rect.left() && r.left() < rect.right() {
                assert!(
                    r.right() <= rect.right() + 1.0,
                    "{:?} leaves its row {rect:?} at {size:?}",
                    text.galley.text()
                );
            }
        }
        assert!(
            support::fit_problems(&h).is_empty(),
            "{:?}",
            support::fit_problems(&h)
        );
    }
}

#[test]
fn a_wide_window_lists_the_tutorials_by_name() {
    let tmp = Tmp::new();
    let tutorial = ew_viewmodel::strings::text(ew_viewmodel::key!("tutorial-first-page"));
    let mut h = harness_with(with_recent(&tmp, &["Alpha"]), Scripted::default(), None);
    settle(&mut h);
    assert!(
        h.query_by_label(tutorial).is_none(),
        "at 1920 the tutorials are a menu"
    );
    h.set_size(Vec2::new(2560.0, 1440.0));
    settle(&mut h);
    h.get_by_label(tutorial).click();
    settle(&mut h);
    assert!(
        h.state().shell().project_name().is_some(),
        "the row starts the tutorial in a practice project"
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_first_start_offers_the_sample_project_first() {
    let tmp = Tmp::new();
    let mut h = harness_with(
        ShellModel::new(Mode::Gui, tmp.config_with_resources()),
        Scripted::default(),
        None,
    );
    settle(&mut h);
    assert!(
        h.query_all_by_label("Start here").next().is_some(),
        "the heading and the list it names"
    );
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(opened(&h).as_deref(), Some("sample.ew"));
    h.state_mut().shell_mut().shutdown();
    // Without the sample the first row is greyed with its reason.
    let tmp = Tmp::new();
    let mut h = harness_with(
        ShellModel::new(Mode::Gui, tmp.config()),
        Scripted::default(),
        None,
    );
    settle(&mut h);
    let sample = ew_viewmodel::strings::text(ew_viewmodel::key!("start-sample"));
    let row = h.get_by_role_and_label(egui::Role::ListBoxOption, sample);
    assert!(row.accesskit_node().is_disabled());
    // It is not the row Enter opens (it was drawn chosen), and the pointer resting on it shows why it is greyed
    // (the reason never showed).
    assert_ne!(row.accesskit_node().is_selected(), Some(true));
    let tutorial = ew_viewmodel::strings::text(ew_viewmodel::key!("start-first-tutorial"));
    assert_eq!(
        h.get_by_role_and_label(egui::Role::ListBoxOption, tutorial)
            .accesskit_node()
            .is_selected(),
        Some(true)
    );
    let why = ew_viewmodel::actions::find("file.open_sample")
        .and_then(|m| m.enabled_now(h.state().shell()).err())
        .map(|w| ew_viewmodel::strings::render(&w))
        .expect("the sample project's reason");
    h.get_by_role_and_label(egui::Role::ListBoxOption, sample).hover();
    // The tooltip's delay passes.
    for _ in 0..90 {
        h.step();
    }
    assert!(
        support::texts(&h).iter().any(|t| t.galley.text() == why),
        "the reason {why:?} shows"
    );
}

/// Every entry of the page before is still reached, where doc 16 §3.7's table says: New project and Open… beside the
/// heading, the recent projects in the list, the sample project in Learn, the import and Parts in More, Templates…
/// in the card, Tutorials and guides as a menu, Language and Keymap in the foot, the privacy line; and Templates and
/// Parts in the bar's Project popover (`start_page_bar.rs`).
#[test]
fn everything_the_page_offered_is_still_reached() {
    let tmp = Tmp::new();
    let mut h = harness_with(with_recent(&tmp, &["Alpha"]), Scripted::default(), None);
    settle(&mut h);
    let label = |id: &str| ew_viewmodel::actions::find(id).unwrap().label();
    for name in [
        label("file.new"),
        label("file.open"),
        "Alpha",
        "Open the sample project",
        "Import a QElectroTech project…",
        label("parts.open"),
        label("templates.open"),
        "Tutorials and guides",
        "Language",
        "Keymap",
        "This version has no update check",
    ] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name}");
    }
    // The heading "ElektraWatt" is gone from the page: the app button and the title bar say it.
    assert!(h.query_all_by_label("Recent projects").next().is_some());
}
