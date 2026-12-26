// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal…'s names: a first name that ends in a number counts on, several names with commas between them name every
//! terminal of the row, and a terminal without a next name asks for it where it can be given.

use crate::common;

use common::{Tmp, done, failed};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The sheet point of grid index `k`.
fn point(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
}

/// The designations of the project's terminals, in the order they were made.
fn designations(s: &ShellModel) -> Vec<String> {
    let world = s.world_for_tests().expect("a project");
    let lines = ew_commands::rows::model_lines(&world.model).expect("every record has a JSON form");
    let mut all: Vec<(String, String)> = (lines.iter())
        .filter_map(|(_, line)| {
            let v: serde_json::Value = serde_json::from_str(line).ok()?;
            let name = v["terminal"]["designation"].as_str()?;
            Some((v["id"].as_str()?.to_owned(), name.to_owned()))
        })
        .collect();
    all.sort();
    all.into_iter().map(|(_, d)| d).collect()
}

#[test]
fn a_row_takes_a_first_name_that_counts_on_or_every_name() {
    let tmp = Tmp::new("terminal-names");
    let mut s = tmp.empty_shell(Mode::Headless);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": "3", "from": "L1"}),
    );
    let p = point(&s, (20, 10));
    common::click(&mut s, p, json!({"alt": true}));
    assert_eq!(designations(&s), ["L1", "L2", "L3"]);
    done(&mut s, "edit.undo", json!({}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "from": "L1, L2, L3, N, PE"}),
    );
    let p = point(&s, (20, 30));
    common::click(&mut s, p, json!({"alt": true}));
    assert_eq!(designations(&s), ["L1", "L2", "L3", "N", "PE"]);
    // The row is one step.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(designations(&s), Vec::<String>::new());
    // Names that do not fill the row, and a name nothing follows, are refused in words.
    let why = failed(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": "3", "from": "L1, L2"}),
    );
    assert!(why.contains("2 names for 3 terminals"), "{why}");
    let why = failed(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": "3", "from": "PE"}),
    );
    assert!(why.contains("L1, L2, L3, N, PE"), "{why}");
}

/// A first number typed below the strip's highest counts on from there, past the highest: 3 on a strip of 1, 2 and 20
/// lays 3, 4 and 5. A row without a first name takes the strip's next number.
#[test]
fn a_typed_first_number_counts_on_below_the_strips_highest() {
    let tmp = Tmp::new("terminal-names-gap");
    let mut s = tmp.empty_shell(Mode::Headless);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    let rows = [
        json!({"strip": "new", "from": "1, 2, 20"}),
        json!({"count": "3", "from": "3"}),
        json!({}),
    ];
    for (row, form) in (0..).zip(rows) {
        done(&mut s, "tool.place_terminal", form);
        let p = point(&s, (20, 10 + 20 * row));
        common::click(&mut s, p, json!({"alt": true}));
    }
    assert_eq!(designations(&s), ["1", "2", "20", "3", "4", "5", "21"]);
}

/// Terminals clicked one by one from a typed 6 beside 1, 2 and 20: an Undo gives the tool the number it freed again.
#[test]
fn an_undo_gives_back_the_typed_number_it_freed() {
    let tmp = Tmp::new("terminal-names-undo");
    let mut s = tmp.empty_shell(Mode::Headless);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "from": "1, 2, 20"}),
    );
    let p = point(&s, (20, 10));
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.place_terminal", json!({"from": "6"}));
    for column in [20, 30] {
        let p = point(&s, (column, 30));
        common::click(&mut s, p, json!({"alt": true}));
    }
    done(&mut s, "edit.undo", json!({}));
    let p = point(&s, (40, 30));
    common::click(&mut s, p, json!({"alt": true}));
    assert_eq!(designations(&s), ["1", "2", "20", "6", "7"]);
}

/// A terminal hung on the pointer after PE has no name: the click asked for one and gave no place to type it.
#[test]
fn a_click_with_a_terminal_without_a_name_opens_the_form_that_takes_it() {
    let tmp = Tmp::new("terminal-names-ask");
    let mut s = tmp.empty_shell(Mode::Gui);
    common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "from": "PE"}),
    );
    let p = point(&s, (20, 10));
    common::click(&mut s, p, json!({"alt": true}));
    assert_eq!(designations(&s), ["PE"]);
    assert!(s.dialog().is_none());
    let p = point(&s, (26, 10));
    common::click(&mut s, p, json!({"alt": true}));
    let Some(ew_viewmodel::shell::Dialog::Form(form)) = s.dialog() else {
        panic!("the form that takes the name");
    };
    assert_eq!(form.action, "tool.place_terminal");
    assert_eq!(designations(&s), ["PE"], "nothing placed");
}
