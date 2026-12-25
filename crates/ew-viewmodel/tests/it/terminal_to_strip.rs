// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A terminal changes its strip (doc 08 §6.11) the ways a person asks for it: Properties ▸ Terminal strip and Tag, Move
//! to strip…. What it is numbered there is `ew-commands`' table (`terminal_insert_move.rs`); this is the window's walk.

use crate::common;

use std::collections::BTreeSet;

use common::{Tmp, done, toast};
use ew_viewmodel::command_bar::navigator_row_menu;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

fn select(s: &mut ShellModel, refs: &[&str]) {
    done(s, "select.set", json!({ "refs": refs }));
}

/// The terminals the page on show draws, as it prints them, sorted.
fn on_page(s: &ShellModel) -> BTreeSet<String> {
    (common::tables(s).cps.iter())
        .filter(|c| c.label.starts_with("-X"))
        .filter_map(|c| Some(c.label.split_once('/')?.0.to_owned()))
        .collect()
}

#[test]
fn a_terminal_changes_its_strip_from_every_place() {
    // (terminals of page 104, the action, its parameters, what they are called then)
    let cases: [(&[&str], &str, Value, &[&str]); 5] = [
        (
            &["-X1041:3", "-X1041:4"],
            "props.set",
            json!({"row": "device/terminal.strip", "value": "-X1021"}),
            &["-X1021:9", "-X1021:10"],
        ),
        (
            &["-X1041:3", "-X1041:4"],
            "terminal.to_strip",
            json!({"strip": "-X1021"}),
            &["-X1021:9", "-X1021:10"],
        ),
        (
            &["-X1041:3"],
            "props.set",
            json!({"row": "device/derived.tag", "value": "-X1021:12"}),
            &["-X1021:12"],
        ),
        (
            &["-X1041:3"],
            "props.set",
            json!({"row": "device/derived.tag", "value": "-X1041:33"}),
            &["-X1041:33"],
        ),
        (
            &["-X1041:3"],
            "terminal.to_strip",
            json!({"strip": "new"}),
            &["-X1042:3"],
        ),
    ];
    for (refs, action, params, now) in cases {
        let tmp = Tmp::new("terminal-to-strip");
        let mut s = tmp.sample_in(Mode::Headless, true, "104");
        select(&mut s, refs);
        let was = on_page(&s);
        done(&mut s, action, params.clone());
        let mut after: BTreeSet<String> = was.clone();
        after.retain(|t| !refs.contains(&t.as_str()));
        after.extend(now.iter().map(|t| (*t).to_owned()));
        assert_eq!(on_page(&s), after, "{action} {params}");
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(on_page(&s), was, "one undo step: {action} {params}");
    }
}

#[test]
fn a_tag_that_is_no_free_number_of_a_strip_is_refused() {
    let tmp = Tmp::new("terminal-tag-refused");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let was = on_page(&s);
    // (typed, what the refusal names)
    for (typed, names) in [
        ("-X1021:1", "-X1021:1"),
        // Its own strip: the Designation row's refusal.
        ("-X1041:1", "-X1041"),
        ("K7", ""),
        ("-X77:1", ""),
    ] {
        select(&mut s, &["-X1041:3"]);
        let set = json!({"row": "device/derived.tag", "value": typed});
        let Outcome::Failed { message } = s.dispatch("props.set", &set) else {
            panic!("{typed} is taken")
        };
        assert!(message.contains(names), "{typed}: {message}");
        assert_eq!(on_page(&s), was);
    }
}

/// A strip that has nothing left goes with its last terminal, and the toast says so.
#[test]
fn the_toast_says_what_the_terminals_are_and_which_strip_went() {
    let tmp = Tmp::new("terminal-strip-gone");
    let mut s = common::with_a_second_strip_on_103(&tmp);
    select(&mut s, &["-X1032:1"]);
    done(&mut s, "terminal.to_strip", json!({"strip": "-X1031"}));
    let said = toast(&s);
    for name in ["-X1032:1", "-X1031:1", "-X1032 "] {
        assert!(said.contains(name), "{name}: {said}");
    }
    let rows = common::nav_rows(&s, "Terminal strips");
    assert!(!rows.iter().any(|r| r.contains("-X1032")), "{rows:?}");
}

/// The form offers every other strip and a new one.
#[test]
fn move_to_strip_asks_which() {
    let tmp = Tmp::new("terminal-to-strip-form");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    select(&mut s, &["-X1041:3"]);
    done(&mut s, "terminal.to_strip", json!({}));
    let form = common::form(&s);
    let tags: Vec<&str> = (form.fields[0].options.iter()).map(|(_, t)| t.as_str()).collect();
    assert_eq!(tags[..3], ["-X1011", "-X1021", "-X1031"], "without its own");
    assert_eq!(
        form.fields[0].options.last().map(|(v, _)| v.as_str()),
        Some("new")
    );
    assert!(matches!(s.dialog(), Some(Dialog::Form(_))));
}

/// A copy goes on with the strip its page draws, and takes a new one on another page; S changes either before the
/// click, and the line at the pointer says which.
#[test]
fn a_pasted_copy_goes_on_with_its_strip_or_takes_a_new_one() {
    // (the page pasted on, S pressed, the terminals the paste adds, what the pointer says of them)
    let cases: [(&str, bool, &[&str], &str); 4] = [
        (
            "102",
            false,
            &["-X1021:9", "-X1021:10"],
            "goes on as -X1021:9, 10 · S: new strip",
        ),
        (
            "102",
            true,
            &["-X1022:1", "-X1022:2"],
            "new strip · S: goes on as -X1021:9, 10",
        ),
        (
            "103",
            false,
            &["-X1032:1", "-X1032:2"],
            "new strip · S: goes on as -X1021:9, 10",
        ),
        (
            "103",
            true,
            &["-X1021:9", "-X1021:10"],
            "goes on as -X1021:9, 10 · S: new strip",
        ),
    ];
    for (folio, other, now, said) in cases {
        let tmp = Tmp::new("paste-on-strip");
        let mut s = tmp.sample_in(Mode::Headless, true, "102");
        select(&mut s, &["-X1021:1", "-X1021:2"]);
        done(&mut s, "edit.copy", json!({}));
        done(&mut s, "pages.open", json!({ "folio": folio }));
        let was = on_page(&s);
        done(&mut s, "edit.paste_clip", json!({}));
        if other {
            done(&mut s, "paste.other_strip", json!({}));
        }
        let ghost = ew_viewmodel::describe::describe(&s);
        assert!(ghost.contains(said), "{folio} {other}");
        done(&mut s, "canvas.activate", json!({}));
        let after: BTreeSet<String> = on_page(&s).difference(&was).cloned().collect();
        let now: BTreeSet<String> = now.iter().map(|t| (*t).to_owned()).collect();
        assert_eq!(after, now, "{folio} {other}");
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(on_page(&s), was, "one undo step");
    }
}

/// A terminal drawn on no page goes from Terminal strips by its row's menu and by Delete, and the toast says what went
/// with it.
#[test]
fn an_undrawn_terminal_is_removed_from_terminal_strips() {
    for by_menu in [true, false] {
        let tmp = Tmp::new("undrawn-terminal-row");
        let mut s = tmp.sample_in(Mode::Headless, true, "102");
        select(&mut s, &["-X1021:6"]);
        done(&mut s, "edit.delete_selection", json!({}));
        assert!(toast(&s).contains("no longer drawn"), "{}", toast(&s));
        done(&mut s, "strip.edit", json!({"strip": "-X1021"}));
        let row = common::strip_row(&s, "Terminal", "6");
        done(
            &mut s,
            "navigator.select",
            json!({"kind": "strips", "keys": [row]}),
        );
        if by_menu {
            let node = (s.nav(NavKind::Strips).and_then(|n| n.table()))
                .and_then(|t| t.nodes.iter().find(|n| n.key == row).cloned())
                .expect("its row");
            let menu = navigator_row_menu(&s, NavKind::Strips, &node);
            let delete = menu
                .iter()
                .find(|i| i.label == "Delete")
                .expect("Delete in the menu");
            done(&mut s, delete.id, delete.params.clone());
        } else {
            let (action, params) = s.shortcut_action("table.clear");
            done(&mut s, action, params);
        }
        let said = toast(&s);
        for words in [
            "-X1021:6 is removed",
            "EW-GEN-TRM-1",
            "The bridge over -X1021:5, 6, 7, 8 now joins",
        ] {
            assert!(said.contains(words), "{words}: {said}");
        }
        let left = common::strip_texts(&s, "Terminal");
        assert!(!left.contains(&"6".to_owned()), "{left:?}");
    }
}

/// After Move to strip… the terminal stands at the end of its new strip, and Alt+Arrow Up on its row in Terminal strips
/// puts it in its place there, each time one row up.
#[test]
fn a_terminal_that_came_to_a_strip_is_moved_to_its_place_there() {
    let tmp = Tmp::new("terminal-to-strip-place");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    select(&mut s, &["-X1041:3"]);
    done(&mut s, "terminal.to_strip", json!({"strip": "-X1031"}));
    done(&mut s, "strip.edit", json!({"strip": "-X1031"}));
    let mut order = common::strip_texts(&s, "Terminal");
    let came = order.last().cloned().expect("the terminal that came");
    let row = common::strip_row(&s, "Terminal", &came);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [row]}),
    );
    for _ in 0..2 {
        done(&mut s, "strip.move", json!({"step": -1}));
        let at = order.iter().position(|t| *t == came).expect("its row");
        order.swap(at - 1, at);
        assert_eq!(common::strip_texts(&s, "Terminal"), order);
    }
}
