// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the view model, a renamed interruption point says so, and
//! a stale refusal leaves the canvas hint.

use crate::common;

use common::{Tmp, done, state, toast};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// A headless shell with a new project (the builtin template) and the pages 101 and 102; 101 shown.
fn new_project(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.new_project_in(
        Mode::Headless,
        &[("102", "multi_line", "Page"), ("101", "multi_line", "Page")],
    );
    done(&mut s, "page.goto", json!({"folio": "101"}));
    s
}

fn ghost(s: &ShellModel) -> Value {
    state(s)["canvas"]["ghost"].clone()
}

fn hud(s: &ShellModel) -> String {
    ew_viewmodel::command_bar::hud(s).prompt
}

/// The first shortcut of action `id` as the window's chips show it.
fn key_of(s: &ShellModel, id: &str) -> String {
    ew_viewmodel::keymap::display(&s.shortcut_text(ew_viewmodel::actions::find(id).unwrap()))
}

/// "when the tool proposes a name other than the potential's, the HUD and the placement toast read
/// '{base} is already in use. This point is named {name}.'" A second source point after 0V is proposed as 0V-1: the HUD says so
/// in the name's place, and so does the toast of its placement.
#[test]
fn a_renamed_point_says_its_base_is_taken_in_the_hud_and_the_toast() {
    let tmp = Tmp::new("p45b-taken");
    let mut s = new_project(&tmp);
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "ip.name", json!({"text": "0V"}));
    done(&mut s, "cursor.set", json!({"x_mm": 250.0, "y_mm": 120.0}));
    // A typed name is the user's: no sentence.
    let d = key_of(&s, "tool.ip_direction");
    assert_eq!(
        hud(&s),
        format!(
            "0V \u{b7} source: the potential goes from here to the targets. One source per name \u{b7} {d}: target"
        )
    );
    done(&mut s, "canvas.activate", json!({}));
    // Without the typed name (it stays for the source's target) the next proposal on the same page goes on from 0V,
    // which has its source here.
    done(&mut s, "ip.name", json!({"text": ""}));
    // A source chosen: 0V waits for a target, and a target would be offered as its partner.
    done(&mut s, "tool.ip_direction", json!({"direction": "source"}));
    done(&mut s, "cursor.set", json!({"x_mm": 250.0, "y_mm": 140.0}));
    let g = ghost(&s);
    assert_eq!(
        (g["name"].as_str(), g["direction"].as_str()),
        (Some("0V-1"), Some("source"))
    );
    assert_eq!(
        hud(&s),
        format!(
            "0V is already in use. This point is named 0V-1. \u{b7} source: the potential goes from here to the targets. One source per name \u{b7} {d}: target"
        )
    );
    done(&mut s, "canvas.activate", json!({}));
    // Then what the click placed (a free point has no result line of its own).
    let said = toast(&s);
    assert!(
        said.starts_with("0V is already in use. This point is named 0V-1. 0V-1 ")
            && said.contains(" has no target yet"),
        "{said}"
    );
}

/// The IP tool's refusal of a point dropped on the interruption point Q9, as the canvas hint shows it.
const ON_IP: &str =
    "Not placed: the interruption point Q9 is already here. Place the new one on a pin or a free grid point.";

/// Places the interruption point Q9 at the grid cursor, then drops another on it: the refusal stands in the hint.
fn refuse_ip_on_ip(s: &mut ShellModel) {
    done(s, "tool.ip", json!({}));
    done(s, "ip.name", json!({"text": "Q9"}));
    done(s, "cursor.set", json!({"x_mm": 200.0, "y_mm": 40.0}));
    done(s, "canvas.activate", json!({}));
    // The same form again (Q9 waits for its partner, which has the other form), so the second point's connection point
    // lies on the first's.
    let partner = ghost(s)["direction"].as_str().unwrap_or_default().to_owned();
    let same = if partner == "source" { "target" } else { "source" };
    done(s, "tool.ip_direction", json!({"direction": same}));
    assert_eq!(
        common::refused(s, "canvas.activate", json!({})),
        "reason-ip-not-placed"
    );
    assert_eq!(s.tool_notice().as_deref(), Some(ON_IP));
}

/// A headless shell on a writable copy of the sample, folio 101, with the IP tool's refusal in the canvas hint (the
/// tool armed drops any selection).
fn refused(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    refuse_ip_on_ip(&mut s);
    // An action that changes neither the project nor the selection leaves it.
    done(&mut s, "view.zoom_actual", json!({}));
    assert_eq!(s.tool_notice().as_deref(), Some(ON_IP));
    s
}

/// "a tool's refusal notice clears when the state it refused changes": a committed command, a Properties edit, a
/// selection change.
#[test]
fn a_commit_a_properties_edit_or_a_selection_change_clears_the_refusal() {
    type Change = fn(&mut ShellModel);
    let changes: [(&str, Change); 3] = [
        ("a committed command", |s| {
            done(s, "strip.new", json!({"letter": "X"}))
        }),
        ("a Properties edit", |s| {
            done(
                s,
                "props.set",
                json!({"row": "page/derived.description", "value": "Supply"}),
            );
        }),
        ("a selection change", |s| {
            done(s, "select.set", json!({"refs": ["tag:-102F1"]}));
        }),
    ];
    for (what, change) in changes {
        let tmp = Tmp::new("p45b-notice");
        let mut s = refused(&tmp);
        change(&mut s);
        assert_eq!(s.tool_notice(), None, "{what}");
    }
}

/// "... undo or redo".
#[test]
fn undo_and_redo_clear_the_refusal() {
    let tmp = Tmp::new("p45b-notice-undo");
    let mut s = refused(&tmp);
    // A step to undo that keeps Q9: a new terminal strip.
    done(&mut s, "strip.new", json!({"letter": "X"}));
    let refuse_again = |s: &mut ShellModel| {
        assert_eq!(
            common::refused(s, "canvas.activate", json!({})),
            "reason-ip-not-placed"
        );
        assert_eq!(s.tool_notice().as_deref(), Some(ON_IP));
    };
    refuse_again(&mut s);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.tool_notice(), None, "undo");
    refuse_again(&mut s);
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(s.tool_notice(), None, "redo");
}

/// The IP tool armed with no pointer over the canvas leads its HUD with its proposed name, never
/// with an empty part (" · source: …").
#[test]
fn the_armed_ip_tools_hud_leads_with_its_name() {
    let tmp = Tmp::new("p45b-armed");
    let mut s = new_project(&tmp);
    done(&mut s, "tool.ip", json!({}));
    let d = key_of(&s, "tool.ip_direction");
    assert_eq!(
        hud(&s),
        format!(
            "IP \u{b7} source: the potential goes from here to the targets. One source per name \u{b7} {d}: target"
        )
    );
}

/// A greyed command's reason, clicked, is a toast whose line under the title starts with a
/// capital ("Draw on a schematic page"); the toast's own text stays the reason.
#[test]
fn a_greyed_commands_reason_reads_with_a_capital_under_its_title() {
    let tmp = Tmp::new("p45b-reason-capital");
    let mut s = new_project(&tmp);
    let reason = ew_viewmodel::strings::render(&ew_viewmodel::strings::keyed(
        ew_viewmodel::key!("reason-page-type-no-symbols"),
        vec![ew_viewmodel::ew_api::page_kind_words(
            &ew_viewmodel::ew_api::PageType::TitlePage,
        )],
    ));
    s.say_refusal(reason.clone());
    let n = *s.notifications().visible().last().expect("the toast");
    assert_eq!(n.text, reason);
    let (title, line) = n.lines();
    assert_eq!(title, "Symbols and wires cannot be drawn on a title page");
    assert_eq!(line.as_deref(), Some("Draw on a schematic page."));
}
