// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wire numbers at the window (doc 08 §5.4, doc 03 §5.1): a new project's first wire says once that its number is not
//! shown, with Show wire numbers; the switch beside Grid sets the project's setting; Renumber wires… opens its card at
//! once, and the card's scope and tick plan it again.

use crate::common;

use common::{Tmp, at, done, tables};
use ew_api::output::TableCp;
use ew_viewmodel::properties::CardOrigin;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A click at the page point `p` as the window sends it.
fn click(s: &mut ShellModel, p: (i64, i64)) {
    let q = s.canvas().unwrap().page().snapper.page_to_sheet(p);
    for a in ["canvas.pointer", "canvas.press", "canvas.release"] {
        done(s, a, at(q, json!({})));
    }
}

/// The page point of grid index `k`.
fn page_point(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    (sn.page_of_index(k.0), sn.page_of_index(k.1))
}

/// How many notifications say that a wire is the project's first.
fn firsts(s: &ShellModel) -> usize {
    s.notifications()
        .entries()
        .filter(|n| n.shown().contains("is this project's first"))
        .count()
}

/// The first free pin of the page on show whose label ends with `label`.
fn pin(s: &ShellModel, label: &str) -> TableCp {
    tables(s)
        .cps
        .iter()
        .find(|c| c.label.ends_with(label) && c.connections.is_empty())
        .cloned()
        .unwrap_or_else(|| panic!("no free {label}"))
}

#[test]
fn the_first_wire_says_once_that_its_number_is_not_shown() {
    let tmp = Tmp::new("first-wire");
    let mut s = tmp.new_project_in(Mode::Headless, &[("101", "multi_line", "Power supply")]);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "view.zoom_actual", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-MCB-2", "template": 0}),
    );
    let p = page_point(&s, (40, 20));
    click(&mut s, p);
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-PSU-1"}));
    let p = page_point(&s, (60, 10));
    click(&mut s, p);
    done(&mut s, "tool.select", json!({}));
    let (a, b) = (pin(&s, ":2"), pin(&s, ":L"));
    done(&mut s, "tool.wire", json!({}));
    click(&mut s, a.at);
    click(&mut s, b.at);
    assert_eq!(firsts(&s), 1, "the first wire says it");
    let note = s
        .notifications()
        .entries()
        .find(|n| n.shown().contains("is this project's first"))
        .expect("the note");
    assert!(
        note.actions().contains(&"show_wire_numbers"),
        "{:?}",
        note.actions()
    );
    let (c, d) = (pin(&s, ":1"), pin(&s, ":N"));
    click(&mut s, c.at);
    click(&mut s, d.at);
    assert_eq!(firsts(&s), 1, "the second wire says nothing");
    done(&mut s, "tool.select", json!({}));
    // The switch beside Grid sets the project's setting.
    assert!(!s.wire_numbers_on());
    done(&mut s, "project.wire_numbers", json!({}));
    assert!(s.wire_numbers_on());
}

#[test]
fn renumber_wires_opens_its_card_at_once_and_the_scope_plans_it_again() {
    let tmp = Tmp::new("renumber-wires");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut s, "wires.renumber", json!({}));
    let scope = |s: &ShellModel| match &s.properties().card().expect("the card").origin {
        CardOrigin::Wires(w) => (w.scope, w.include_frozen),
        other => panic!("not the Renumber wires card: {other:?}"),
    };
    assert!(s.dialog().is_none(), "no form opens");
    assert_eq!(scope(&s), ("page", false), "the page on show");
    done(&mut s, "wires.renumber", json!({"scope": "project"}));
    assert_eq!(scope(&s), ("project", false));
    done(&mut s, "wires.renumber", json!({"include_frozen": true}));
    assert_eq!(scope(&s), ("project", true), "the tick keeps the scope");
    // The sample's numbers stand in drawing order: nothing changes.
    let lead = s.preview_summary().expect("the lead");
    assert!(lead.starts_with("0 of "), "{lead}");
}

/// New project's tick Wire numbers: ticked, the project's pages print wire numbers; left off, they do not.
#[test]
fn new_projects_tick_sets_the_projects_wire_numbers() {
    let tmp = Tmp::new("new-wire-numbers");
    for (name, ticked) in [("ticked.ew", true), ("left.ew", false)] {
        let mut s = tmp.empty_shell(Mode::Headless);
        let dir = tmp.path(name).to_string_lossy().into_owned();
        done(&mut s, "file.new", json!({ "dir": dir, "wire_numbers": ticked }));
        assert_eq!(s.wire_numbers_on(), ticked, "{name}");
    }
}
