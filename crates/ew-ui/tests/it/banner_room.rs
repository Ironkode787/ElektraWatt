// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The banner takes its own room (doc 16a §6.11): on every screen no control stands under it, it shows the shell's
//! words as they are (a name that opens a keyed banner keeps its case), and a refusal of Parts' sheet stands at the
//! sheet's foot alone. At 1920 × 1080, the main resolution.

use crate::support::{self, Scripted, Tmp, dispatch, settle};
use egui::accesskit::{Action, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_viewmodel::key;
use serde_json::json;

/// The controls whose rectangle meets the band of the banner `text` and that are not the banner's own (its Dismiss):
/// the band spans the window, so a control at its height is one it lies over.
fn under_the_banner(h: &Harness<'_, App>, text: &str) -> Vec<String> {
    let band = h.get_by_label_contains(text).rect();
    let dismiss = ew_viewmodel::strings::text(key!("banner-dismiss"));
    h.root()
        .children_recursive()
        .filter(|n| {
            let node = n.accesskit_node();
            let data = node.data();
            matches!(
                node.role(),
                Role::Button | Role::Tab | Role::ComboBox | Role::TextInput | Role::CheckBox | Role::Link
            ) && (data.supports_action(Action::Click) || data.supports_action(Action::Focus))
        })
        .filter_map(|n| {
            let label = n.accesskit_node().label()?;
            let rect = n.rect();
            let meets = rect.max.y > band.min.y + 1.0 && rect.min.y < band.max.y - 1.0;
            (meets && label != dismiss && !label.is_empty() && rect.height() > 0.0)
                .then(|| format!("{:?} {label:?} at {rect:?}", n.accesskit_node().role()))
        })
        .collect()
}

/// A banner on the screen the harness shows: no control stands under it.
#[track_caller]
fn banner_covers_nothing(h: &mut Harness<'_, App>, what: &str) {
    h.state_mut()
        .shell_mut()
        .show_banner(key!("banner-sample"), &[]);
    settle(h);
    let text = h.state().shell().banner().expect("the banner shows").to_owned();
    let under = under_the_banner(h, &text);
    assert!(under.is_empty(), "{what}: the banner lies over {under:#?}");
    h.state_mut().shell_mut().dismiss_banner();
    settle(h);
}

#[test]
fn a_banner_lies_over_no_control_on_any_screen() {
    let tmp = Tmp::new();
    // The start page, with no project.
    let mut start = support::harness(&tmp, Scripted::default(), None);
    settle(&mut start);
    banner_covers_nothing(&mut start, "the start page");
    start.state_mut().shell_mut().shutdown();

    let mut h = support::on_sample(&tmp, "101");
    banner_covers_nothing(&mut h, "the project screen");
    // Parts: the list with its Parts | Symbols chooser, a part's sheet, the symbol editor.
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    banner_covers_nothing(&mut h, "Parts' list");
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    settle(&mut h);
    banner_covers_nothing(&mut h, "Parts' sheet");
    dispatch(&mut h, "parts.new_symbol", json!({}));
    settle(&mut h);
    banner_covers_nothing(&mut h, "the symbol editor");
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_keyed_banner_shows_as_the_shell_made_it() {
    let tmp = Tmp::new();
    let mut h = support::harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    // A command's name opens it, lower-case: the window does not capitalise it.
    h.state_mut()
        .shell_mut()
        .show_banner(key!("banner-host-commit"), &["wire", "no room"]);
    settle(&mut h);
    assert!(h.query_by_label_contains("wire failed: no room").is_some());
    assert!(h.query_by_label_contains("Wire failed").is_none());
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn a_refused_save_of_a_sheet_shows_at_its_foot_alone() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example"}),
    );
    settle(&mut h);
    // Save without a part number, as the window runs it.
    h.state_mut().dispatch_from_window("parts.save", &json!({}));
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.banner(), None, "no banner as well");
    let foot = shell
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .and_then(|s| s.foot_message())
        .expect("the foot says why");
    assert!(
        h.query_by_label_contains(&foot).is_some(),
        "the sheet shows {foot:?} at its foot"
    );
    h.state_mut().shell_mut().shutdown();
}
