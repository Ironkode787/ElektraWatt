// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wire numbers at the window (doc 08 §5.4, doc 03 §5.1): a new project's first wire says once that its number is not
//! shown, with Show wire numbers; the switch beside Grid sets the project's setting; Renumber wires… opens its card at
//! once, and the card's scope and tick plan it again.

use crate::common;

use common::{Tmp, at, done, tables, toast};
use ew_api::output::TableCp;
use ew_viewmodel::shell::CardOrigin;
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
        .filter(|n| n.shown().contains("is the first wire in this project. The"))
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
        .find(|n| n.shown().contains("is the first wire in this project. The"))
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
    let scope = |s: &ShellModel| match &s.property_grid().card().expect("the card").origin {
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

/// Renumber wires counts what it is: its lead says wire numbers change and that no wire marker in the cabinet does
/// (the sleeves print the far end under the default marking, so a renumber leaves them; "0 wire markers" read as if
/// the numbers on the wires stayed), and Apply says what it did, with Undo. Renumber devices says the same of the tags.
#[test]
fn a_renumber_says_what_it_counts_and_what_it_did() {
    let tmp = Tmp::new("renumber-says");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    // A wire before others deleted: the numbers after it close the gap.
    done(
        &mut s,
        "select.set",
        json!({"refs": ["wire:-102F1:2 -> -X1021:1/a"]}),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "wires.renumber", json!({"scope": "page"}));
    let lead = s.preview_summary().expect("the lead");
    let changed: usize = lead
        .split(' ')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{lead}"));
    assert!(changed > 0, "{lead}");
    assert!(lead.contains(" wire number"), "{lead}");
    assert!(lead.ends_with("no wire marker in the cabinet changes"), "{lead}");
    done(&mut s, "preview.apply", json!({}));
    let words = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("Renumbered 1 {one}.")
        } else {
            format!("Renumbered {n} {many}.")
        }
    };
    assert_eq!(toast(&s), words(changed, "wire", "wires"));
    // The tags the same: a device deleted, the ones after it close the gap.
    done(&mut s, "select.set", json!({"refs": ["tag:-102S1"]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(
        &mut s,
        "devices.renumber",
        json!({"scope": "page", "scheme": "page_based", "only_nonconforming": "false"}),
    );
    let n = s
        .property_grid()
        .card()
        .expect("the card")
        .preview
        .derived
        .tags
        .len();
    assert!(n > 0, "the tags after the deleted device close the gap");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(toast(&s), words(n, "device", "devices"));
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

/// Renumber wires… in a wire's Wire number row menu (doc 08 §5.4, §5.6) opens the card on the selected wire, which
/// names the wire by its two ends in words beside its old and new number (that Apply does what the card says is the
/// previews harness's, `previews_hold`).
#[test]
fn the_wire_number_rows_menu_opens_the_card_that_names_the_wires_ends() {
    use ew_viewmodel::ew_api::output::{RowValue, TableEnd};
    use ew_viewmodel::properties::{RowMenuItem, find_row};
    const ROW: &str = "connection/derived.number";
    let tmp = Tmp::new("renumber-row-menu");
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
    // Two wires, the first then deleted: the second's number leaves a gap before it.
    let (a, b) = (pin(&s, ":2"), pin(&s, ":L"));
    done(&mut s, "tool.wire", json!({}));
    click(&mut s, a.at);
    click(&mut s, b.at);
    let (c, d) = (pin(&s, ":1"), pin(&s, ":N"));
    click(&mut s, c.at);
    click(&mut s, d.at);
    done(&mut s, "tool.select", json!({}));
    let wires = tables(&s).connections.clone();
    assert_eq!(wires.len(), 2, "two wires");
    let wire_at = |p: &TableCp| {
        wires
            .iter()
            .find(|w| p.connections.contains(&w.id))
            .expect("a wire")
            .clone()
    };
    let now = |p: &TableCp| {
        let t = tables(&s);
        t.cps
            .iter()
            .find(|q| q.function == p.function && q.idx == p.idx)
            .cloned()
            .expect("the pin")
    };
    let (first, second) = (wire_at(&now(&a)), wire_at(&now(&c)));
    done(&mut s, "select.set", json!({"ids": [first.id.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "select.set", json!({"ids": [second.id.to_string()]}));
    let number = |s: &ShellModel| match &find_row(s.property_grid().sheet().expect("a sheet"), ROW)
        .expect("the row")
        .1
        .value
    {
        RowValue::One { text, .. } => text.clone(),
        other => format!("{other:?}"),
    };
    let before = number(&s);
    let at = s
        .row_menu(ROW)
        .iter()
        .position(|i| *i == RowMenuItem::RenumberWires)
        .expect("Renumber wires… in the row's menu");
    done(&mut s, "props.row", json!({"to": ROW}));
    done(&mut s, "props.row_menu", json!({}));
    done(&mut s, "props.choose", json!({"index": at}));
    // The card on the selected wire: its old number, its new one and its two ends.
    let label = |e: &TableEnd| match e {
        TableEnd::Cp { function, idx } => tables(&s)
            .cps
            .iter()
            .find(|p| p.function == *function && p.idx == *idx)
            .map(|p| p.label.clone())
            .unwrap_or_default(),
        TableEnd::Junction { .. } => String::new(),
    };
    let (x, y) = (label(&second.a), label(&second.b));
    let listed = s.preview_pane().wires().to_vec();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0].before, before);
    assert!(
        [format!("from {x} to {y}"), format!("from {y} to {x}")].contains(&listed[0].ends_words()),
        "{listed:?}"
    );
}
