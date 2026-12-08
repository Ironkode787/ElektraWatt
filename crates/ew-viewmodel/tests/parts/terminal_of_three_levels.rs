// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A terminal of his own of three levels (doc 08 §6.3), made in Parts with the end plate it comes with: each click of
//! the Place tool lays one terminal drawn with its three levels side by side, and the Terminal strips list keeps a
//! terminal's levels together, the end plate after the last terminal.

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
    let keys: Vec<String> = s
        .nav(NavKind::Strips)
        .and_then(|n| n.table())
        .expect("the table")
        .nodes
        .iter()
        .map(|n| n.key.clone())
        .collect();
    let last_terminal = keys.iter().rposition(|k| k.contains("/terminal:"));
    let plate = keys.iter().position(|k| k.contains("/derived:"));
    assert!(
        plate.is_some() && plate > last_terminal,
        "the end plate after the last terminal's levels: {keys:?}"
    );
}
