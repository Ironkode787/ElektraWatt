// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A terminal of his own of three levels (doc 08 §6.3), made in Parts with the end plate it comes with: each click of
//! the Place tool lays one terminal drawn with its three levels side by side, and the Terminal strips list keeps a
//! terminal's levels together, numbered in its Level column, the end plate after the last terminal; the strip row's
//! Add terminal at the end adds one block of three.

use crate::common::{Tmp, cursor, done, grid_point, tables};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn fill(s: &mut ShellModel, fields: &[(&str, &str)]) {
    for (field, value) in fields {
        match field.strip_prefix('+') {
            Some(table) => done(s, "parts.row", json!({"table": table})),
            None => done(s, "parts.field", json!({"field": field, "value": value})),
        }
    }
}

#[test]
fn a_terminal_of_three_levels_is_placed_with_its_levels_and_listed_with_them() {
    let tmp = Tmp::new("terminal-three-levels");
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[("101", "multi_line", "Control")]);
    done(&mut s, "parts.new", json!({"start": "accessory"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "EX-EP-3L"),
            ("description", "End plate"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    fill(
        &mut s,
        &[
            ("manufacturer", "Example"),
            ("part_number", "EX-TB-3L"),
            ("levels", "3"),
            ("+accessories", ""),
            ("accessories[0].part", "EX-EP-3L"),
            ("accessories[0].qty", "1"),
            ("accessories[0].per", "strip"),
            ("accessories[0].kind", "end_plate"),
        ],
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "strip.new", json!({"letter": "X"}));
    // As from the Device browser: the part chosen and its strip, then a click for each terminal.
    done(&mut s, "tool.place_part", json!({}));
    done(&mut s, "picker.filter", json!({"text": "EX-TB-3L"}));
    done(&mut s, "picker.choose", json!({}));
    done(&mut s, "picker.choose", json!({}));
    for k in [(10, 20), (30, 20)] {
        let p = grid_point(&s, k);
        cursor(&mut s, p);
        done(&mut s, "canvas.activate", json!({"alt": true}));
    }
    done(&mut s, "tool.select", json!({}));
    let t = tables(&s);
    let mut devices: Vec<String> = t
        .reps
        .iter()
        .filter(|r| r.terminal)
        .filter_map(|r| r.device.map(|d| d.to_string()))
        .collect();
    devices.sort();
    let mut blocks = devices.clone();
    blocks.dedup();
    assert_eq!(
        blocks.len(),
        2,
        "two terminals: {:?}",
        t.reps
            .iter()
            .map(|r| (r.symbol_key.clone(), r.terminal, r.device))
            .collect::<Vec<_>>()
    );
    for b in &blocks {
        let symbols = devices.iter().filter(|d| *d == b).count();
        assert_eq!(symbols, 3, "each drawn with its three levels: {devices:?}");
    }
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    // (key, label, Pos, Level, Part) of every row.
    type Row = (String, String, String, String, String);
    let rows = |s: &ShellModel| -> Vec<Row> {
        let t = s.nav(NavKind::Strips).and_then(|n| n.table()).expect("the table");
        let col = |key: &str| t.columns.iter().position(|c| c.key == key);
        let level = col("level").expect("a Level column: the strip has a terminal of three levels");
        let (pos, part) = (col("pos").expect("Pos"), col("part").expect("Part"));
        (t.nodes.iter())
            .map(|n| {
                let cell = |i: usize| n.cells.get(i).cloned().unwrap_or_default();
                (n.key.clone(), n.label.clone(), cell(pos), cell(level), cell(part))
            })
            .collect()
    };
    let table = rows(&s);
    let last_terminal = table.iter().rposition(|r| r.0.contains("/terminal:"));
    let plate = (table.iter()).position(|r| r.0.contains("/derived:") && r.1 == "End plate");
    assert!(
        plate.is_some() && plate > last_terminal,
        "the end plate after the last terminal's levels: {table:?}"
    );
    // The Level column numbers each terminal's levels 1 to 3; Pos and Part stand on its first level only.
    let terminals = |s: &ShellModel| -> Vec<(String, String, String)> {
        (rows(s).into_iter())
            .filter(|r| r.0.contains("/terminal:"))
            .map(|r| (r.2, r.3, r.4))
            .collect()
    };
    let block = |pos: &str| {
        [(pos, "1", "EX-TB-3L"), ("", "2", ""), ("", "3", "")]
            .map(|(p, l, part)| (p.to_owned(), l.to_owned(), part.to_owned()))
    };
    assert_eq!(terminals(&s), [block("1"), block("2")].concat());
    let labels = |s: &ShellModel| -> Vec<String> {
        (rows(s).into_iter())
            .filter(|r| r.0.contains("/terminal:"))
            .map(|r| r.1)
            .collect()
    };
    assert_eq!(labels(&s), ["1", "2", "3", "4", "5", "6"]);

    // + Terminal on the second block's first row: a block of three before it, numbered on, in one undo step.
    let second = (rows(&s).into_iter()).find(|r| r.1 == "4").expect("terminal 4").0;
    crate::common::strip_at(&mut s, &second);
    let n = s.recorded_commands().len();
    done(&mut s, "strip.insert", json!({}));
    assert_eq!(s.recorded_commands().len(), n + 1, "one step");
    assert_eq!(labels(&s), ["1", "2", "3", "7", "8", "9", "4", "5", "6"]);
    assert_eq!(terminals(&s), [block("1"), block("2"), block("3")].concat());
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(labels(&s), ["1", "2", "3", "4", "5", "6"], "one undo step");

    // The strip row's menu: the Place tool, and Add terminal at the end, which is one block of three more at the end.
    let t = s.nav(NavKind::Strips).and_then(|n| n.table()).expect("the table");
    let strip = (t.nodes.iter())
        .find(|n| n.role == ew_viewmodel::navigators::NavRole::Strip)
        .cloned()
        .expect("the strip row");
    let menu = ew_viewmodel::command_bar::navigator_row_menu(&s, NavKind::Strips, &strip);
    let ids: Vec<(&str, &serde_json::Value)> = menu.iter().map(|i| (i.id, &i.params)).collect();
    assert!(ids.iter().any(|(id, _)| *id == "tool.place_terminal"), "{ids:?}");
    let end = json!({"end": true});
    let add = menu
        .iter()
        .find(|i| i.id == "strip.insert" && i.params == end)
        .expect("Add terminal at the end");
    assert!(add.enabled, "{add:?}");
    assert!(
        add.shortcut.is_empty(),
        "Insert inserts before, not at the end: {add:?}"
    );
    // The strip row is the tree's.
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": false}));
    done(
        &mut s,
        "navigator.row",
        json!({"kind": "strips", "key": strip.key}),
    );
    done(&mut s, add.id, add.params.clone());
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    assert_eq!(terminals(&s), [block("1"), block("2"), block("3")].concat());
    assert_eq!(labels(&s), ["1", "2", "3", "4", "5", "6", "7", "8", "9"]);
}
