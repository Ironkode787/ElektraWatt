// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Follow-ups of the first blind-drafter dry run (BD16): the two
//! clamps of a starter terminal print distinct labels, the strip chooser's `picker.choose` takes its own
//! `designation`, and the keyboard move of a terminal placed through the text interface moves it by the grid
//! cursor's displacement.

use crate::common;

use common::{Tmp, click, done, entity_points};
use ew_dl::EntityRef;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::{Value, json};

/// A headless shell with a new project (the builtin template), a new folio 101 shown and one new strip.
fn new_project_with_strip(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.new_project_in(Mode::Headless, &[("101", "multi_line", "Power")]);
    done(&mut s, "view.zoom_actual", json!({}));
    done(&mut s, "strip.new", json!({"letter": "X"}));
    s
}

/// Places a strip terminal at cell `cell` through the terminal symbol's pick and the strip chooser: `first` are the
/// parameters of the pick, `second` those of the strip row's choice.
fn place_terminal(s: &mut ShellModel, cell: &str, first: Value, second: Value) {
    let mut pick = json!({"symbol": "ew.iec.terminal@qet10"});
    if let (Some(pick), Some(first)) = (pick.as_object_mut(), first.as_object()) {
        pick.extend(first.clone());
    }
    done(s, "place.pick", pick);
    done(s, "picker.choose", second);
    done(s, "nav.goto", json!({ "text": cell }));
    done(s, "canvas.activate", json!({"alt": true}));
    done(s, "ui.dismiss", json!({}));
}

/// The labels of the page's connection points, sorted.
fn cp_labels(s: &ShellModel) -> Vec<String> {
    let mut v: Vec<String> = s
        .canvas()
        .unwrap()
        .page()
        .tables
        .cps
        .iter()
        .map(|c| c.label.clone())
        .collect();
    v.sort();
    v
}

// ---------------------------------------------------------------------------------------------------------------
// Item 1: the two clamps of a terminal print distinct labels.

#[test]
fn the_two_clamps_of_a_starter_terminal_print_distinct_labels() {
    let tmp = Tmp::new("bd16-1");
    let mut s = new_project_with_strip(&tmp);
    place_terminal(&mut s, "101-D2", json!({}), json!({}));
    let labels = cp_labels(&s);
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert_ne!(labels[0], labels[1], "{labels:?}");
    // `ew.fn.terminal` names clamp `a` on side 1 and `b` on side 2; a FnDef that repeats a letter takes
    // `#n` (ew-derive `a_repeated_clamp_letter_takes_a_suffix_and_distinct_letters_do_not`).
    assert!(labels[0].ends_with(":1/a"), "{labels:?}");
    assert!(labels[1].ends_with(":1/b"), "{labels:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// Item 2: the strip chooser's choice takes its own `designation`.

#[test]
fn the_strip_choosers_designation_names_the_terminal() {
    let tmp = Tmp::new("bd16-2");
    let mut s = new_project_with_strip(&tmp);
    // The drafter's call: the designation on the strip row's choice (the strip proposes `1`).
    place_terminal(&mut s, "101-D2", json!({}), json!({"designation": "PE"}));
    let labels = cp_labels(&s);
    assert!(labels.iter().all(|l| l.contains(":PE/")), "{labels:?}");
}

#[test]
fn the_strip_rows_designation_wins_over_the_symbol_rows() {
    let tmp = Tmp::new("bd16-2b");
    let mut s = new_project_with_strip(&tmp);
    place_terminal(
        &mut s,
        "101-D2",
        json!({"designation": "5"}),
        json!({"designation": "9"}),
    );
    // The symbol row's designation still applies when the strip row's choice names none.
    place_terminal(&mut s, "101-D4", json!({"designation": "7"}), json!({}));
    let labels = cp_labels(&s);
    assert_eq!(
        labels.iter().filter(|l| l.contains(":9/")).count(),
        2,
        "{labels:?}"
    );
    assert_eq!(
        labels.iter().filter(|l| l.contains(":7/")).count(),
        2,
        "{labels:?}"
    );
    assert!(!labels.iter().any(|l| l.contains(":5/")), "{labels:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// Item 3: the keyboard move of a terminal placed through the text interface.

/// The insertion point of the page's only representation.
fn only_rep(s: &ShellModel) -> (EntityRef, (i64, i64)) {
    let reps = &s.canvas().unwrap().page().tables.reps;
    assert_eq!(reps.len(), 1);
    (EntityRef(reps[0].id), reps[0].pos)
}

/// Selects the page's only representation with a click on it.
fn select_only_rep(s: &mut ShellModel) {
    let (rep, _) = only_rep(s);
    let p = entity_points(s.canvas().unwrap())
        .into_iter()
        .find(|(e, _)| *e == rep)
        .map(|(_, p)| p)
        .expect("a point picks the terminal");
    click(s, p, json!({}));
    assert_eq!(s.selection().primary, Some(rep));
}

#[test]
fn the_move_shifts_the_terminal_by_the_cursors_displacement_from_where_it_was_armed() {
    let tmp = Tmp::new("bd16-3");
    let mut s = new_project_with_strip(&tmp);
    place_terminal(&mut s, "101-D2", json!({}), json!({}));
    let (_, before) = only_rep(&s);
    select_only_rep(&mut s);
    // The drafter's first try: the cursor stood in D4 when Move was armed, so going to D3 is one cell to the left;
    // Escape cancels and nothing moves.
    done(&mut s, "nav.goto", json!({"text": "101-D4"}));
    done(&mut s, "tool.move", json!({}));
    done(&mut s, "nav.goto", json!({"text": "101-D3"}));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(only_rep(&s).1, before);
    // The cursor on the start cell, Move, the target cell, Enter: one cell to the right.
    done(&mut s, "nav.goto", json!({"text": "101-D2"}));
    done(&mut s, "tool.move", json!({}));
    done(&mut s, "nav.goto", json!({"text": "101-D3"}));
    done(&mut s, "canvas.activate", json!({}));
    let (_, after) = only_rep(&s);
    assert_eq!(after.1, before.1);
    assert!(after.0 > before.0, "{before:?} -> {after:?}");
    // The same move back with `cursor.set`: the cursor at the printed position of a CP, Move, the cursor one
    // cell width to the left, Enter.
    let cp = s.canvas().unwrap().page().cps[0].at_nm;
    let dx = after.0 - before.0;
    done(&mut s, "cursor.set", common::at(cp, json!({})));
    done(&mut s, "tool.move", json!({}));
    done(&mut s, "cursor.set", common::at((cp.0 - dx, cp.1), json!({})));
    done(&mut s, "canvas.activate", json!({}));
    assert_eq!(only_rep(&s).1, before);
}

/// The representations' insertion points by ID.
fn rep_positions(s: &ShellModel) -> Vec<(EntityRef, (i64, i64))> {
    s.canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .map(|r| (EntityRef(r.id), r.pos))
        .collect()
}

#[test]
fn a_terminal_stacked_on_another_moves_off_it_by_keyboard_and_by_drag() {
    let tmp = Tmp::new("bd16-3b");
    let mut s = new_project_with_strip(&tmp);
    // The drafter's stack: two terminals on one point. The Place tool puts the second three grid steps to the
    // right of the first, so it is moved back onto it (a stack of an older project, or of a move).
    place_terminal(&mut s, "101-D2", json!({}), json!({}));
    place_terminal(&mut s, "101-D2", json!({}), json!({}));
    let placed = rep_positions(&s);
    assert_eq!(placed.len(), 2);
    let (right, left) = if placed[0].1.0 > placed[1].1.0 {
        (placed[0].0, placed[1].0)
    } else {
        (placed[1].0, placed[0].0)
    };
    assert_ne!(placed[0].1, placed[1].1, "the second terminal does not stack");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "rep.move", "params": {"reps": [right.0.to_string()], "steps": [-3, 0]}}),
    );
    let before = rep_positions(&s);
    let at = |e: EntityRef| before.iter().find(|(r, _)| *r == e).unwrap().1;
    assert_eq!(at(right), at(left));
    assert_eq!(before.len(), 2);
    assert_eq!(before[0].1, before[1].1);
    // A click picks the top one.
    let (top, p) = entity_points(s.canvas().unwrap())
        .into_iter()
        .find(|(e, _)| before.iter().any(|(r, _)| r == e))
        .expect("a point picks a terminal");
    click(&mut s, p, json!({}));
    assert_eq!(s.selection().primary, Some(top));
    // Armed from D4 and cancelled, then armed on D2 and committed on D3: the selected terminal moves, the other
    // stays.
    done(&mut s, "nav.goto", json!({"text": "101-D4"}));
    done(&mut s, "tool.move", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "nav.goto", json!({"text": "101-D2"}));
    done(&mut s, "tool.move", json!({}));
    done(&mut s, "nav.goto", json!({"text": "101-D3"}));
    done(&mut s, "canvas.activate", json!({}));
    let after = rep_positions(&s);
    let pos = |v: &[(EntityRef, (i64, i64))], e: EntityRef| v.iter().find(|(r, _)| *r == e).unwrap().1;
    let other = before.iter().find(|(r, _)| *r != top).unwrap().0;
    assert_eq!(pos(&after, other), pos(&before, other));
    let dx = pos(&after, top).0 - pos(&before, top).0;
    assert!(dx > 0, "{before:?} -> {after:?}");
    // The pointer drags it back by the same distance (press on it, move, release).
    let p = entity_points(s.canvas().unwrap())
        .into_iter()
        .find(|(e, _)| *e == top)
        .map(|(_, p)| p)
        .unwrap();
    done(&mut s, "canvas.press", common::at(p, json!({})));
    done(&mut s, "canvas.pointer", common::at((p.0 - dx, p.1), json!({})));
    done(&mut s, "canvas.release", common::at((p.0 - dx, p.1), json!({})));
    assert_eq!(rep_positions(&s), before);
}

/// Place terminals with How many 4 must not give sixteen terminals for four clicks, nor Undo take them away one by
/// one. One click places the four, Select takes over, and Undo and Redo take
/// the row whole.
#[test]
fn how_many_places_that_many_once_and_undo_takes_the_row_whole() {
    let tmp = Tmp::new("terminal-row");
    let mut s = common::new_project(&tmp);
    let terminals = |s: &ShellModel| {
        s.canvas()
            .unwrap()
            .page()
            .tables
            .reps
            .iter()
            .filter(|r| r.symbol_key.contains("terminal"))
            .count()
    };
    done(&mut s, "tool.place_terminal", json!({"strip": "new", "count": 4}));
    done(&mut s, "nav.goto", json!({ "text": "101-D2" }));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    assert_eq!(terminals(&s), 4, "one click places the row");
    assert_eq!(s.tool().name(), "select", "the tool ends with the row");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(terminals(&s), 0, "one Undo takes the row back");
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(terminals(&s), 4, "one Redo lays it again");
    s.shutdown();
}

/// A Terminal… row is one Undo step only until the next commit, a property edit as much as a tool's: after the row is
/// undone and several properties set, each Undo takes back one of them, never several together.
#[test]
fn after_a_terminal_row_each_undo_takes_back_one_property_edit() {
    let tmp = Tmp::new("terminal-row-then-props");
    let mut s = common::new_project(&tmp);
    let function_text = |s: &ShellModel| {
        let sheet = s.property_grid().sheet().expect("a sheet");
        match &ew_viewmodel::properties::find_row(sheet, "device/function_text")
            .expect("a function text row")
            .1
            .value
        {
            ew_viewmodel::properties::RowValue::One { text, .. } => text.clone(),
            _ => String::new(),
        }
    };
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "tag": "-X7", "count": 3}),
    );
    done(&mut s, "nav.goto", json!({ "text": "101-D2" }));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "edit.undo", json!({}));
    // The strip stays (it was made before the row); its function text is set eight times.
    done(&mut s, "select.set", json!({"refs": ["tag:-X7"]}));
    let texts: Vec<String> = (1..=8).map(|n| format!("text {n}")).collect();
    let first = function_text(&s);
    for t in &texts {
        done(
            &mut s,
            "props.set",
            json!({"row": "device/function_text", "value": t}),
        );
    }
    for k in (0..texts.len()).rev() {
        done(&mut s, "edit.undo", json!({}));
        let before = if k == 0 { &first } else { &texts[k - 1] };
        assert_eq!(
            &function_text(&s),
            before,
            "Undo {} takes back one edit",
            texts.len() - k
        );
    }
    s.shutdown();
}

/// Terminal…'s Spacing lays the row that many grid steps apart; Spacing… on placed terminals of a row spaces
/// them from the leftmost in one undo step, refuses a spacing out of range in words, and the project's next row takes
/// the spacing.
#[test]
fn spacing_lays_a_terminal_row_apart_and_respaces_one_that_stands() {
    let tmp = Tmp::new("terminal-spacing");
    let mut s = common::new_project(&tmp);
    let row = |s: &ShellModel| {
        let page = s.canvas().unwrap().page();
        let mut v: Vec<(EntityRef, i64)> = page
            .tables
            .reps
            .iter()
            .filter(|r| r.terminal)
            .map(|r| (EntityRef(r.id), page.snapper.grid_index_of(r.pos.0)))
            .collect();
        v.sort_by_key(|(_, x)| *x);
        v
    };
    let gaps = |v: &[(EntityRef, i64)]| v.windows(2).map(|w| w[1].1 - w[0].1).collect::<Vec<_>>();
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": 3, "spacing": 3}),
    );
    done(&mut s, "nav.goto", json!({ "text": "101-D2" }));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    let placed = row(&s);
    assert_eq!(gaps(&placed), [3, 3], "three grid steps apart");
    // Selected and spaced one step apart: the leftmost stays, one Undo takes it back.
    let ids: Vec<String> = placed.iter().map(|(e, _)| e.0.to_string()).collect();
    done(&mut s, "select.set", json!({ "ids": ids }));
    done(&mut s, "terminals.spacing", json!({"steps": 1}));
    let spaced = row(&s);
    assert_eq!(gaps(&spaced), [1, 1]);
    assert_eq!(spaced[0].1, placed[0].1, "the leftmost stays");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(row(&s), placed, "one Undo");
    done(&mut s, "edit.redo", json!({}));
    // A spacing out of range is refused in words.
    done(&mut s, "select.set", json!({ "ids": ids }));
    assert!(matches!(
        s.dispatch("terminals.spacing", &json!({"steps": 40})),
        ew_viewmodel::shell::Outcome::Failed { .. }
    ));
    // The next row takes the project's spacing.
    done(&mut s, "select.set", json!({ "ids": [] }));
    done(&mut s, "tool.place_terminal", json!({"strip": "new", "count": 2}));
    done(&mut s, "nav.goto", json!({ "text": "101-F2" }));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    let all = row(&s);
    let new: Vec<(EntityRef, i64)> = all
        .iter()
        .filter(|(e, _)| !placed.iter().any(|(p, _)| p == e))
        .copied()
        .collect();
    assert_eq!(gaps(&new), [1], "remembered: {all:?}");
    s.shutdown();
}

/// Spacing… takes terminals selected by their tag (`select.set` selects the devices) as it takes their symbols.
#[test]
fn spacing_follows_a_selection_made_by_tag() {
    let tmp = Tmp::new("terminal-spacing-by-tag");
    let mut s = common::new_project(&tmp);
    let gaps = |s: &ShellModel| {
        let page = s.canvas().unwrap().page();
        let mut x: Vec<i64> = page
            .tables
            .reps
            .iter()
            .filter(|r| r.terminal)
            .map(|r| page.snapper.grid_index_of(r.pos.0))
            .collect();
        x.sort_unstable();
        x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>()
    };
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "tag": "-X7", "count": 3, "spacing": 3}),
    );
    done(&mut s, "nav.goto", json!({ "text": "101-D2" }));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    assert_eq!(gaps(&s), [3, 3]);
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-X7:1", "tag:-X7:2", "tag:-X7:3"]}),
    );
    assert!(s.terminal_row_selected(), "the gate sees the row");
    done(&mut s, "terminals.spacing", json!({"steps": 1}));
    assert_eq!(gaps(&s), [1, 1]);
    s.shutdown();
}
