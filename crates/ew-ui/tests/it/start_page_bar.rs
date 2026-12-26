// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! With no project open the command bar is its tab row (doc 16a §5.2): no row of greyed commands stands over the
//! start page. Project and View work and show their command row as the popover of a collapsed bar; the tabs that need
//! a project are greyed with the reason, and a click on one says it. With a project the bar is whole again.

use crate::support;

use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_viewmodel::command_bar::{Tab, command_bar};
use serde_json::json;
use support::{Scripted, Tmp, dispatch, harness, settle};

/// The bar label of the command `id` on the shell's active tab.
fn bar_label(h: &egui_kittest::Harness<'_, ew_ui::app::App>, id: &str) -> String {
    command_bar(h.state().shell())
        .groups
        .iter()
        .flat_map(|g| &g.buttons)
        .find(|b| b.id == id)
        .unwrap_or_else(|| panic!("{id} on the active tab"))
        .bar_label
        .clone()
}

/// Whether a node labelled `label` stands in the strip under the bar, where the popover's command row is.
fn under_the_bar(h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str) -> bool {
    let bar = h.state().command_surface_rects().0.expect("the bar");
    h.query_all_by_label(label).any(|n| {
        let r = n.rect();
        r.top() >= bar.bottom() - 1.0 && r.bottom() <= bar.bottom() + 64.0
    })
}

#[test]
fn the_start_pages_bar_is_its_tab_row_and_project_shows_its_commands_as_a_popover() {
    let tmp = Tmp::new();
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    assert_eq!(h.state().shell().command_tab(), Tab::Project);
    let bar = h.state().command_surface_rects().0.expect("the bar");
    assert!(
        (bar.height() - 33.0).abs() < 0.5,
        "the tab row and its line: {}",
        bar.height()
    );
    let tab = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str| {
        h.get_all_by_role(egui::accesskit::Role::Tab)
            .find(|n| n.accesskit_node().label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("the {label} tab"))
            .accesskit_node()
            .is_disabled()
    };
    assert!(tab(&h, "Draw"), "Draw is greyed");
    assert!(
        !tab(&h, "Project") && !tab(&h, "View"),
        "Project and View work without a project"
    );
    // With no project no tab is active (no underline, not selected); a tab whose command row shows as the popover is,
    // while it shows.
    let selected = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str| {
        h.get_all_by_role(egui::accesskit::Role::Tab)
            .find(|n| n.accesskit_node().label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("the {label} tab"))
            .accesskit_node()
            .is_selected()
            == Some(true)
    };
    assert!(!selected(&h, "Project"), "no tab is active with no project");
    // A click on Project shows its command row, Templates and Parts among it, under the bar.
    let (templates, parts) = (bar_label(&h, "templates.open"), bar_label(&h, "parts.open"));
    assert!(!under_the_bar(&h, &templates));
    h.get_all_by_role(egui::accesskit::Role::Tab)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Project"))
        .unwrap()
        .click();
    settle(&mut h);
    assert!(under_the_bar(&h, &templates), "Templates in the popover");
    assert!(under_the_bar(&h, &parts), "Parts in the popover");
    assert!(
        selected(&h, "Project"),
        "the popover's tab is marked while it shows"
    );
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(!under_the_bar(&h, &templates), "Escape closes the popover");
    assert!(!selected(&h, "Project"), "and its tab is no longer marked");
    h.get_all_by_role(egui::accesskit::Role::Tab)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Draw"))
        .unwrap()
        .click();
    settle(&mut h);
    let s = h.state().shell();
    assert_eq!(s.command_tab(), Tab::Project, "a greyed tab is not chosen");
    assert_eq!(
        s.toast().map(|t| t.text.as_str()),
        Some("Start a new project or open one first. Use New project or Open… on the start page.")
    );
    // With a project the bar is whole, and Draw is the tab that opens with it.
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    settle(&mut h);
    assert_eq!(h.state().shell().command_tab(), Tab::Draw);
    assert!(!tab(&h, "Draw"));
    assert!(
        h.state().command_surface_rects().0.unwrap().height() > 60.0,
        "the whole bar"
    );
    h.state_mut().shell_mut().shutdown();
}

/// What shows while the pointer rests on the tab `label`: the window's texts of that time.
fn resting_on(h: &mut egui_kittest::Harness<'_, ew_ui::app::App>, label: &str) -> Vec<String> {
    let tab = h
        .get_all_by_role(egui::accesskit::Role::Tab)
        .find(|n| n.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("the {label} tab"))
        .rect();
    h.hover_at(tab.center());
    let start = h.ctx.input(|i| i.time);
    let mut texts = Vec::new();
    for i in 0..40 {
        h.input_mut().time = Some(start + f64::from(i) * 0.05);
        h.step();
        let labels = h.get_all_by_role(egui::accesskit::Role::Label);
        texts.extend(labels.filter_map(|n| n.accesskit_node().value()));
    }
    texts
}

/// Doc 16a §5.2: a greyed tab says why as its tooltip, in both languages, though it takes a click; a tab that works
/// gives no reason. So do Parts' tabs, whose Drawing is greyed while no drawing is in hand.
#[test]
fn a_greyed_tab_says_why_under_the_pointer_and_a_working_one_does_not() {
    use ew_viewmodel::{key, strings};
    for locale in ["en-GB", "nl-NL"] {
        assert!(strings::set_locale(locale), "{locale}");
        let tmp = Tmp::new();
        let mut h = harness(&tmp, Scripted::default(), None);
        settle(&mut h);
        let why = strings::text(key!("reason-tab-needs-project"));
        for tab in Tab::ALL {
            let texts = resting_on(&mut h, strings::text(tab.label_key()));
            assert_eq!(
                texts.iter().any(|t| t == why),
                tab.needs_project(),
                "{locale} {tab:?}: {texts:?}"
            );
        }
        dispatch(&mut h, "parts.open", json!({}));
        settle(&mut h);
        let why = strings::text(key!("reason-no-drawing-in-hand"));
        for (tab, greyed) in [(key!("parts-tab-part"), false), (key!("parts-tab-drawing"), true)] {
            let texts = resting_on(&mut h, strings::text(tab));
            assert_eq!(texts.iter().any(|t| t == why), greyed, "{locale}: {texts:?}");
        }
        h.state_mut().shell_mut().shutdown();
    }
}
