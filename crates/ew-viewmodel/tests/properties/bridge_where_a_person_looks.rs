// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bridge terminals where a person looks (doc 08 §6.3): a single terminal's menu shows it greyed with how a bridge is
//! made; in the Terminal strips table a row of a block of two levels is that level and selects that level's symbol,
//! and F2 on the Bridge cell over marked rows bridges them at their level (a level-1 bridge kept the level-2 bridge
//! from being drawn), while one row says how a bridge is made. Three blocks of two levels on a new project's page.

use crate::common;

use common::{Tmp, done, failed, tables};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_viewmodel::ew_api::output::{RowExport, row_export};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A new project with a row of three blocks of a part of his own of two levels; its terminal symbols left to right as (rep, level).
fn blocks(tmp: &Tmp) -> (ShellModel, Vec<(String, u8)>) {
    let mut s = tmp.empty_shell(Mode::Headless);
    crate::common::make_project(&mut s, &tmp.0.join("new.ew"), &[]);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "MY-TRM-2L"),
        ("levels", "2"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "part": "MY-TRM-2L", "count": "3"}),
    );
    let p = {
        let sn = &s.canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(10), sn.page_of_index(20)))
    };
    common::click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    let t = tables(&s);
    let mut reps: Vec<_> = t.reps.iter().filter(|r| r.terminal).collect();
    reps.sort_by_key(|r| r.pos);
    let symbols = reps
        .iter()
        .map(|r| {
            let level = t
                .cps
                .iter()
                .find(|c| c.rep == r.id && c.level.is_some())
                .and_then(|c| c.level)
                .unwrap_or(1);
            (r.id.to_string(), level)
        })
        .collect();
    (s, symbols)
}

/// The Terminal strips table's rows as (key, Bridge cell, the records its row selects).
fn rows(s: &ShellModel) -> Vec<(String, String, Vec<String>)> {
    let t = s.nav(NavKind::Strips).and_then(|n| n.table()).expect("the table");
    let bridge = t.columns.iter().position(|c| c.key == "bridge").expect("Bridge");
    t.nodes
        .iter()
        .filter(|n| n.key.contains("terminal:"))
        .map(|n| {
            (
                n.key.clone(),
                n.cells[bridge].clone(),
                n.drawables.iter().map(|d| d.record.to_string()).collect(),
            )
        })
        .collect()
}

#[test]
fn a_single_terminals_menu_greys_bridge_terminals_with_how() {
    let tmp = Tmp::new("bridge-one-terminal");
    let (mut s, symbols) = blocks(&tmp);
    done(&mut s, "select.set", json!({"ids": [symbols[0].0]}));
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let bridge = menu
        .iter()
        .find(|i| i.id == "strip.bridge")
        .expect("Bridge terminals in a single terminal's menu");
    assert!(!bridge.enabled);
    assert_eq!(
        bridge.reason.as_deref(),
        Some("Select two or more terminals of one strip")
    );
}

#[test]
fn a_level_row_selects_its_symbol_and_f2_on_bridge_bridges_at_that_level() {
    let tmp = Tmp::new("bridge-levels");
    let (mut s, symbols) = blocks(&tmp);
    let of_level = |l: u8| -> Vec<String> {
        symbols
            .iter()
            .filter(|(_, x)| *x == l)
            .map(|(r, _)| r.clone())
            .collect()
    };
    let (one, two) = (of_level(1), of_level(2));
    assert_eq!((one.len(), two.len()), (3, 3), "{symbols:?}");
    // Level 1 of the first two blocks bridged on the page.
    done(&mut s, "select.set", json!({"ids": one[..2]}));
    done(&mut s, "strip.bridge", json!({}));
    done(&mut s, "select.set", json!({"ids": []}));
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    // Each row selects one symbol, its level's; a level-2 row has a key of its own.
    let level_two: Vec<(String, String, Vec<String>)> = rows(&s)
        .into_iter()
        .filter(|(k, _, _)| k.ends_with(":2"))
        .collect();
    assert_eq!(level_two.len(), 3, "{:?}", rows(&s));
    for (_, _, records) in &level_two {
        assert!(records.len() == 1 && two.contains(&records[0]), "{records:?}");
    }
    assert!(
        level_two.iter().all(|(_, b, _)| b.is_empty()),
        "level 2 not bridged yet"
    );
    // One row: F2 on Bridge says how a bridge is made.
    let keys: Vec<String> = level_two[..2].iter().map(|(k, _, _)| k.clone()).collect();
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": keys[0], "column": "bridge"}),
    );
    let how = failed(&mut s, "table.edit", json!({"kind": "strips"}));
    assert!(how.contains("press F2 in this column"), "{how}");
    // Two level-2 rows marked: F2 bridges them on level 2.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": keys}),
    );
    done(&mut s, "table.edit", json!({"kind": "strips"}));
    let bridged: Vec<String> = rows(&s)
        .into_iter()
        .filter(|(k, _, _)| keys.contains(k))
        .map(|(_, b, _)| b)
        .collect();
    assert!(
        bridged.iter().all(|b| !b.is_empty()),
        "bridged on level 2: {bridged:?}"
    );
}

/// The papers and the window name a bridge by the deck it is on (doc 08 §6.3): the first and the third block bridged on
/// level 2, on +24V, their level 1 on L1. The toast, the wire list, the assembly list and the finding of a bridge
/// without a part say 2 and 6 over 4, on +24V, where they named level 1's numbers and L1, and so do the rework list and
/// `ew sql`; the terminal diagram, which had the deck right, passes the second block on that deck alone.
#[test]
fn a_bridge_on_the_second_deck_is_named_by_that_deck() {
    let tmp = Tmp::new("bridge-deck");
    let (mut s, symbols) = blocks(&tmp);
    for (level, name) in [(1, "L1"), (2, "+24V")] {
        let t = tables(&s);
        let cp = t.cps.iter().find(|c| c.level == Some(level)).expect("a clamp");
        let at = json!({"cp": {"function": cp.function.to_string(), "idx": cp.idx}});
        done(
            &mut s,
            "command.run",
            json!({"cmd": "potential.define", "params": {"at": at, "name": name}}),
        );
    }
    let two: Vec<&String> = (symbols.iter())
        .filter(|(_, l)| *l == 2)
        .map(|(r, _)| r)
        .collect();
    let file = tmp.0.join("new.ew");
    done(&mut s, "file.save", json!({}));
    let (before, _) = Session::open_read_only(&file, "test").expect("the project");
    let archive = tmp.0.join("before.ewz");
    std::fs::write(&archive, before.export_ewz().expect("exported").bytes).expect("written");
    drop(before);
    done(&mut s, "select.set", json!({"ids": [two[0], two[2]]}));
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(common::toast(&s), "Bridged 2 and 6 of -1X1; the bridge passes 4.");
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&file, "test").expect("the project");
    let list = |kind: &str| {
        row_export(&session.query(), &RowExport::Kind(kind.to_owned()), None)
            .expect(kind)
            .csv
    };
    let row = |csv: &str, what: &str| {
        let found = csv.lines().find(|l| l.starts_with("data,") && l.contains(what));
        found.unwrap_or_else(|| panic!("no {what}: {csv}")).to_owned()
    };
    let wires = row(&list("wire_list"), "BR1");
    assert!(
        wires.starts_with("data,BR1,-1X1:2,,-1X1:6,,+24V,") && wires.contains("terminals 2 and 6, over 4"),
        "{wires}"
    );
    let assembly = row(&list("assembly_list"), "BR1");
    assert!(
        assembly.contains("2 and 6, over 4") && assembly.contains("no contact at 4"),
        "{assembly}"
    );
    let report = session.check(&PRE_DELIVERY, CheckMode::Online);
    let finding = (report.findings.iter())
        .find(|f| f.rule == "EW-MFG-021")
        .expect("no part yet");
    assert!(
        finding.message().contains("2 and 6, over 4"),
        "{}",
        finding.message()
    );
    // The rework list's row of the strip, and the bridge's row of `ew sql`.
    let rework =
        (session.rework(&ew_viewmodel::ew_api::ReworkBase::File(archive))).expect("the archive opens");
    let rework = session.rework_csv(&rework);
    assert!(rework.contains("fit the bridge 2, 6"), "{rework}");
    let sql = session.sql_projection(None).expect("the projection builds");
    let set = (sql
        .reader(ew_viewmodel::ew_api::sql::Profile::EW_SQL)
        .expect("a reader"))
    .query("SELECT from_tag, to_tag FROM api_v1_wire WHERE kind = 'bridge'")
    .expect("the bridges");
    let ends: Vec<Vec<String>> = (set.rows.iter())
        .map(|r| r.iter().map(|c| c.text()).collect())
        .collect();
    assert_eq!(ends, [["-1X1:2", "-1X1:6"]]);
    // The Bridge cell of the Terminal strips table, a row per level.
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    let bridges: Vec<String> = rows(&s).into_iter().map(|(_, b, _)| b).collect();
    assert_eq!(bridges, ["", "BR1", "", "BR1 passes", "", "BR1"]);
}
