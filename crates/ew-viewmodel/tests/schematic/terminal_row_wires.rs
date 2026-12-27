// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal…'s row of several terminals: the ghost shows every terminal the click makes, and each gets the wire a single
//! terminal placed there would get. The pointer carried one, and only the first was wired.

use crate::common;

use common::{Tmp, at, done, tables};
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::tools::{OverlayItem, Style, Token};
use serde_json::{Value, json};

fn sheet(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
}

/// A new project with three push-buttons side by side, four grid steps apart.
fn three_buttons(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.empty_shell(Mode::Headless);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "view.zoom_actual", json!({}));
    for x in [20, 24, 28] {
        done(
            &mut s,
            "place.pick",
            json!({"symbol": "ew.iec.contact-no@qet10", "letter": "S"}),
        );
        let p = sheet(&s, (x, 12));
        common::click(&mut s, p, json!({"alt": true}));
    }
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "select.set", json!({"ids": []}));
    s
}

/// The number of symbols the floating ghost draws.
fn ghosts(s: &ShellModel) -> usize {
    (s.tool_overlay().items.iter())
        .filter(|i| matches!(i, OverlayItem::Paths { .. }))
        .count()
}

/// Terminal… with `params`, the pointer resting under the first button.
fn armed(tmp: &Tmp, params: Value) -> (ShellModel, (i64, i64)) {
    let mut s = three_buttons(tmp);
    done(&mut s, "tool.place_terminal", params);
    let p = sheet(&s, (20, 20));
    done(&mut s, "canvas.pointer", at(p, json!({})));
    (s, p)
}

fn terminals(s: &ShellModel) -> usize {
    tables(s).reps.iter().filter(|r| r.terminal).count()
}

#[test]
fn every_terminal_of_a_row_is_shown_and_wired() {
    let tmp = Tmp::new("terminal-row-wires");
    let (mut s, p) = armed(&tmp, json!({"strip": "new", "count": "3", "spacing": "4"}));
    assert_eq!(ghosts(&s), 3, "the pointer carries the whole row");
    let shown = (s.tool_overlay().items.iter())
        .filter(|i| matches!(i, OverlayItem::Line { style, .. } if *style == Style::dashed(Token::Ghost)))
        .count();
    assert_eq!(shown, 3, "with a stub for each wire");
    common::click(&mut s, p, json!({}));
    assert_eq!(terminals(&s), 3);
    let t = tables(&s);
    assert_eq!(t.connections.len(), 3, "each terminal has its wire");
    for c in &t.connections {
        let (a, b) = (c.polyline.first().unwrap(), c.polyline.last().unwrap());
        assert_eq!(a.0, b.0, "straight up to its own button");
    }
    let said = s.toast().expect("the toast").text.clone();
    assert!(said.contains("connected 3 wires: "), "{said}");
    // One undo takes the row and its wires.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!((terminals(&s), tables(&s).connections.len()), (0, 0));
    s.shutdown();
}

#[test]
fn a_row_placed_with_alt_and_one_moved_along_its_strip_connect_nothing() {
    let tmp = Tmp::new("terminal-row-alt");
    let (mut s, p) = armed(&tmp, json!({"strip": "new", "count": "2", "spacing": "4"}));
    common::click(&mut s, p, json!({"alt": true}));
    assert_eq!((terminals(&s), tables(&s).connections.len()), (2, 0));
    // A second row at the same point steps along the strip: it connects nothing, as a single terminal there does.
    let strip = json!({"count": "2", "spacing": "4"});
    done(&mut s, "tool.place_terminal", strip);
    done(&mut s, "canvas.pointer", at(p, json!({})));
    common::click(&mut s, p, json!({}));
    assert_eq!((terminals(&s), tables(&s).connections.len()), (4, 0));
    s.shutdown();
}

/// The two levels of a block stand side by side as a row does, and each keeps its wire once they join in one terminal.
#[test]
fn both_levels_of_a_block_get_their_wires() {
    let tmp = Tmp::new("terminal-row-levels");
    let (mut s, p) = armed(
        &tmp,
        json!({"strip": "new", "count": "1", "levels": "2", "spacing": "4"}),
    );
    assert_eq!(ghosts(&s), 2, "a block's two levels");
    common::click(&mut s, p, json!({}));
    assert_eq!((terminals(&s), tables(&s).connections.len()), (2, 2));
    s.shutdown();
}

/// A row whose terminals turn to their wires is one step too: Undo took back one terminal at a time, and the toast's
/// Undo was grey, since the turn is a command of its own after the row.
#[test]
fn a_row_that_turns_to_its_wires_is_one_step() {
    let tmp = Tmp::new("terminal-row-turns");
    let mut s = three_buttons(&tmp);
    let row = json!({"strip": "new", "count": "3", "spacing": "4"});
    done(&mut s, "tool.place_terminal", row);
    // Above the buttons: each wire leaves the terminal's lower clamp, which is not the side it wants.
    let p = sheet(&s, (20, 5));
    done(&mut s, "canvas.pointer", at(p, json!({})));
    done(&mut s, "history.show", json!({"on": true}));
    let steps = |s: &mut ShellModel| {
        let cursor = s.history_pane().view().expect("the history").cursor;
        (cursor, s.recorded_commands().len())
    };
    let before = steps(&mut s);
    common::click(&mut s, p, json!({}));
    let made = tables(&s);
    assert_eq!((terminals(&s), made.connections.len()), (3, 3));
    let toast = s.toast().expect("the toast").clone();
    assert!(
        toast.text.contains("Turned to face the first wire"),
        "the row turned: {}",
        toast.text
    );
    assert_eq!(steps(&mut s).0, before.0 + 1, "one step of the history");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!((terminals(&s), tables(&s).connections.len()), (0, 0));
    assert_eq!(steps(&mut s), before, "the record goes back with it");
    done(&mut s, "edit.redo", json!({}));
    let again = tables(&s);
    assert_eq!((&again.reps, &again.connections), (&made.reps, &made.connections));
    done(&mut s, "edit.undo", json!({}));
    // The toast's own Undo, right after the row.
    done(&mut s, "canvas.pointer", at(p, json!({})));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"count": "3", "spacing": "4"}),
    );
    done(&mut s, "canvas.pointer", at(p, json!({})));
    common::click(&mut s, p, json!({}));
    assert_eq!(terminals(&s), 3);
    done(&mut s, "notifications.run", json!({"action": "undo"}));
    assert_eq!((terminals(&s), tables(&s).connections.len()), (0, 0));
    s.shutdown();
}

/// The preview of a row's ghost gave its own words to every label of the ghost: the letter and the side of each clamp a
/// stub lands on read "terminal 1 on ...".
#[test]
fn the_ghosts_preview_leaves_the_clamps_their_names() {
    let tmp = Tmp::new("terminal-row-clamps");
    let row = json!({"strip": "new", "count": "3", "spacing": "4"});
    let (mut s, p) = armed(&tmp, row.clone());
    common::click(&mut s, p, json!({}));
    done(&mut s, "tool.place_terminal", row);
    let p = sheet(&s, (20, 26));
    done(&mut s, "canvas.pointer", at(p, json!({})));
    let labels = |s: &ShellModel| -> Vec<String> { s.tool_overlay().labels().map(str::to_owned).collect() };
    let before = labels(&s);
    assert_eq!(before.len(), 4, "the ghost's and three clamps': {before:?}");
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    let after = labels(&s);
    assert_ne!(after[0], before[0], "the ghost names its strip");
    assert_eq!(after[1..], before[1..]);
    s.shutdown();
}

/// A row of terminals turned a quarter steps down: its toast said nothing of the step.
#[test]
fn a_turned_terminal_that_steps_down_says_so() {
    let tmp = Tmp::new("terminal-row-down");
    let (mut s, p) = armed(&tmp, json!({"strip": "new", "spacing": "4"}));
    done(&mut s, "tool.rotate_cw", json!({}));
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.place_terminal", json!({"spacing": "4"}));
    done(&mut s, "tool.rotate_cw", json!({}));
    done(&mut s, "canvas.pointer", at(p, json!({})));
    common::click(&mut s, p, json!({"alt": true}));
    let said = s.toast().expect("the toast").text.clone();
    assert!(said.contains("4 grid steps down because "), "{said}");
    s.shutdown();
}
