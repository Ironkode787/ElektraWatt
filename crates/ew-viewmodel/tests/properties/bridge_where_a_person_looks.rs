// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bridge terminals where a person looks (doc 08 §6.3): a single terminal's menu shows it greyed with how a bridge is
//! made; in the Terminal strips table a row of a block of two levels is that level and selects that level's symbol,
//! and F2 on the Bridge cell over marked rows bridges them at their level (a level-1 bridge kept the level-2 bridge
//! from being drawn), while one row says how a bridge is made. Three blocks of two levels on a new project's page.

use crate::common;

use common::{Tmp, done, failed, tables};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu, navigator_row_menu};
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
    assert_eq!(
        common::toast(&s),
        "Bridged 2 and 6 of -1X1. The bridge passes over 4."
    );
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

/// A person's own bridge parts, one for each deck.
const LOWER: &str = "MY-BRG-LOWER";
const UPPER: &str = "MY-BRG-UPPER";

/// Presses Choose bridge part… on the last toast and picks `part`.
fn choose_offered(s: &mut ShellModel, part: &str) {
    let toast = s.toast().cloned().expect("the bridge toast");
    done(
        s,
        "notifications.run",
        json!({"entry": toast.serial, "action": "choose_bridge_part"}),
    );
    pick(s, part);
}

/// Picks `part` in the open part dialog.
fn pick(s: &mut ShellModel, part: &str) {
    done(s, "part.pick", json!({"part": part}));
    if s.property_grid().card().is_some() {
        done(s, "preview.apply", json!({}));
    }
}

/// The symbols of deck `level` of the first and the third block.
fn deck(symbols: &[(String, u8)], level: u8) -> [String; 2] {
    let at: Vec<&String> = (symbols.iter())
        .filter(|(_, l)| *l == level)
        .map(|(r, _)| r)
        .collect();
    [at[0].clone(), at[2].clone()]
}

/// Makes the two bridge parts.
fn own_bridge_parts(s: &mut ShellModel) {
    for number in [LOWER, UPPER] {
        done(s, "parts.new", json!({"start": "accessory"}));
        for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
            done(s, "parts.field", json!({"field": field, "value": value}));
        }
        done(s, "parts.save", json!({}));
        done(s, "parts.back", json!({}));
    }
}

/// The three blocks with a bridge on each deck over the second block, each with a part of his own, chosen from the toast
/// of its bridge; and the Terminal strips table open.
fn a_bridge_on_each_deck(tmp: &Tmp) -> (ShellModel, Vec<(String, u8)>) {
    let (mut s, symbols) = blocks(tmp);
    own_bridge_parts(&mut s);
    for (level, part) in [(1, LOWER), (2, UPPER)] {
        done(&mut s, "select.set", json!({"ids": deck(&symbols, level)}));
        done(&mut s, "strip.bridge", json!({}));
        choose_offered(&mut s, part);
    }
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    (s, symbols)
}

/// The Bridge and the Bridge part cell of every row of the Terminal strips table, a row per deck.
fn bridged(s: &ShellModel) -> Vec<(String, String)> {
    let t = s.nav(NavKind::Strips).and_then(|n| n.table()).expect("the table");
    let col = |key: &str| t.columns.iter().position(|c| c.key == key).expect("the column");
    (t.nodes.iter().filter(|n| n.key.contains("terminal:")))
        .map(|n| {
            (
                n.cells[col("bridge")].clone(),
                n.cells[col("bridge_part")].clone(),
            )
        })
        .collect()
}

/// What [`bridged`] reads with the bridges `lower` and `upper` on the two decks, each its name and its part.
fn both(lower: [&str; 2], upper: [&str; 2]) -> Vec<(String, String)> {
    let row = |[name, part]: [&str; 2]| (name.to_owned(), part.to_owned());
    let over = |[name, _]: [&str; 2]| {
        let passes = (!name.is_empty()).then(|| format!("{name} passes"));
        (passes.unwrap_or_default(), String::new())
    };
    vec![
        row(lower),
        row(upper),
        over(lower),
        over(upper),
        row(lower),
        row(upper),
    ]
}

/// The part chosen for the bridge of the upper deck is that bridge's, from the toast, in the Bridge part cell and in the
/// part dialog of that cell; the lower deck's bridge keeps its own, which it lost to the upper's (doc 08 §6.3). One undo
/// takes each choice back.
#[test]
fn the_part_chosen_for_the_upper_decks_bridge_leaves_the_lower_decks() {
    let tmp = Tmp::new("bridge-deck-part");
    let (mut s, _) = a_bridge_on_each_deck(&tmp);
    let as_made = both(["BR1", LOWER], ["BR2", UPPER]);
    assert_eq!(bridged(&s), as_made, "from the toasts");
    let upper = rows(&s)[1].0.clone();
    done(
        &mut s,
        "table.set",
        json!({"kind": "strips", "column": "bridge_part", "value": LOWER, "rows": [upper]}),
    );
    assert_eq!(bridged(&s), both(["BR1", LOWER], ["BR2", LOWER]), "in the cell");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(bridged(&s), as_made, "one undo");
    done(
        &mut s,
        "table.set",
        json!({"kind": "strips", "column": "bridge_part", "value": "", "rows": [upper]}),
    );
    assert_eq!(bridged(&s), both(["BR1", LOWER], ["BR2", ""]), "cleared");
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": upper, "column": "bridge_part"}),
    );
    done(&mut s, "part.choose", json!({}));
    let dialog = s.describe();
    assert!(
        dialog.contains("dialog \"A part for the bridge -1X1 BR2\""),
        "{dialog}"
    );
    pick(&mut s, UPPER);
    assert_eq!(bridged(&s), as_made, "from the dialog");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(bridged(&s), both(["BR1", LOWER], ["BR2", ""]), "one undo");
}

/// Take out of the bridge on one deck leaves the other deck's bridge and its part, whichever deck it is; both decks
/// selected, by a band over their symbols or as marked rows, and a block selected whole leave both. The message names the
/// bridges they left. One undo puts both bridges and their parts back.
#[test]
fn taking_one_deck_out_of_its_bridge_leaves_the_other_decks_bridge() {
    let tmp = Tmp::new("bridge-deck-out");
    let (mut s, symbols) = a_bridge_on_each_deck(&tmp);
    let as_made = both(["BR1", LOWER], ["BR2", UPPER]);
    // The one that is left is the strip's first bridge now.
    let left = [both(["", ""], ["BR1", UPPER]), both(["BR1", LOWER], ["", ""])];
    let none = || both(["", ""], ["", ""]);
    let [one, two] = left;
    let band: Vec<&String> = symbols.iter().map(|(r, _)| r).collect();
    let marked: Vec<String> = rows(&s).into_iter().map(|(key, ..)| key).collect();
    let marked = json!({"kind": "strips", "keys": marked});
    for (what, action, params, left, said) in [
        (
            "deck 1",
            "select.set",
            json!({"ids": deck(&symbols, 1)}),
            one,
            "2 terminals from BR1",
        ),
        (
            "deck 2",
            "select.set",
            json!({"ids": deck(&symbols, 2)}),
            two,
            "2 terminals from BR2",
        ),
        (
            "a band",
            "select.set",
            json!({"ids": band}),
            none(),
            "2 terminals from BR1 and BR2",
        ),
        (
            "the rows",
            "navigator.select",
            marked,
            none(),
            "2 terminals from BR1 and BR2",
        ),
        (
            "a block",
            "select.set",
            json!({"refs": ["tag:-1X1:1"]}),
            none(),
            "1 terminal from BR1 and BR2",
        ),
    ] {
        done(&mut s, action, params);
        done(&mut s, "strip.unbridge", json!({}));
        assert_eq!(bridged(&s), left, "{what}");
        assert_eq!(common::toast(&s), format!("Removed {said}."), "{what}");
        done(&mut s, "edit.undo", json!({}));
        assert_eq!(bridged(&s), as_made, "{what}, one undo");
    }
}

/// Bridge terminals with both decks of the blocks selected bridges each deck, by a band over their symbols and by F2 on
/// the marked rows, in one undo step; the message counts what was made, or names each bridge that passes a block, and
/// offers their part, which goes to both. A deck that is bridged already is kept.
#[test]
fn both_decks_selected_are_bridged_deck_by_deck() {
    let tmp = Tmp::new("bridge-both-decks");
    let (mut s, symbols) = blocks(&tmp);
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    let cells = |s: &ShellModel| -> Vec<String> { rows(s).into_iter().map(|(_, b, _)| b).collect() };
    let label = |s: &ShellModel| {
        let menu = canvas_menu(s, MenuSpot::Object, None);
        (menu.iter().find(|i| i.id == "strip.bridge")).map(|i| i.label.clone())
    };
    let band: Vec<&String> = symbols.iter().map(|(r, _)| r).collect();
    done(&mut s, "select.set", json!({"ids": band}));
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(cells(&s), ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"], "a band");
    assert_eq!(common::toast(&s), "Added 4 bridges between 3 terminals.");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(cells(&s), [""; 6], "one undo");
    assert_eq!(label(&s).as_deref(), Some("Bridge terminals"), "neighbours");
    let keys: Vec<String> = rows(&s).into_iter().map(|(key, ..)| key).collect();
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": keys[0], "column": "bridge"}),
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": keys}),
    );
    done(&mut s, "table.edit", json!({"kind": "strips"}));
    assert_eq!(cells(&s), ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"], "the rows");
    done(&mut s, "edit.undo", json!({}));
    // The lower deck bridged before: the upper one alone is added.
    done(&mut s, "select.set", json!({"ids": deck(&symbols, 1)}));
    done(&mut s, "strip.bridge", json!({}));
    let ends: Vec<String> = [deck(&symbols, 1), deck(&symbols, 2)].concat();
    done(&mut s, "select.set", json!({"ids": ends}));
    assert_eq!(label(&s).as_deref(), Some("Bridge terminals 2 and 6 (passes 4)"));
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(
        common::toast(&s),
        "Bridged 2 and 6 of -1X1. The bridge passes over 4."
    );
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    own_bridge_parts(&mut s);
    done(&mut s, "select.set", json!({"ids": ends}));
    assert_eq!(
        label(&s).as_deref(),
        Some("Bridge terminals on each level (passes 3, 4)")
    );
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(
        common::toast(&s),
        "Bridged 1 and 5 of -1X1. The bridge passes over 3. Bridged 2 and 6 of -1X1. The bridge passes over 4."
    );
    choose_offered(&mut s, LOWER);
    assert_eq!(bridged(&s), both(["BR1", LOWER], ["BR2", LOWER]), "the part");
}

/// A block deleted from its strip says of the bridge of each deck, by that deck's numbers, whether it is gone or what it
/// still joins: the lower one joined the first and the third block, the upper one all three.
#[test]
fn a_deleted_block_says_what_is_left_of_each_decks_bridge() {
    let tmp = Tmp::new("bridge-deck-delete");
    let (mut s, symbols) = a_bridge_on_each_deck(&tmp);
    let upper: Vec<&String> = (symbols.iter())
        .filter(|(_, l)| *l == 2)
        .map(|(r, _)| r)
        .collect();
    done(&mut s, "select.set", json!({"ids": upper}));
    done(&mut s, "strip.bridge", json!({}));
    let first = rows(&s)[0].0.clone();
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [first]}),
    );
    let (action, params) = s.shortcut_action("table.clear");
    done(&mut s, action, params);
    let said = common::toast(&s);
    for words in [
        "The bridge over -1X1:1, 5 is gone.",
        "The bridge over -1X1:2, 4, 6 now joins -1X1:4, 6.",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
}

/// With a bridge on each deck, every place that names the bridge of a selected symbol names its deck's: the menu's label
/// and the toast (2 and 6 over 4), the refusal to bridge it again and the Bridge row of Properties. A block taken whole
/// is on both, as `ew sql` lists it.
#[test]
fn every_place_names_the_bridge_of_the_deck_selected() {
    let tmp = Tmp::new("bridge-deck-names");
    let (mut s, symbols) = blocks(&tmp);
    let words = ["1 and 5", "2 and 6"].into_iter().zip(["3", "4"]);
    for (level, (joined, over)) in [1, 2].into_iter().zip(words) {
        done(&mut s, "select.set", json!({"ids": deck(&symbols, level)}));
        let menu = canvas_menu(&s, MenuSpot::Object, None);
        let label = menu
            .iter()
            .find(|i| i.id == "strip.bridge")
            .map(|i| i.label.clone());
        assert_eq!(label, Some(format!("Bridge terminals {joined} (passes {over})")));
        done(&mut s, "strip.bridge", json!({}));
        assert_eq!(
            common::toast(&s),
            format!("Bridged {joined} of -1X1. The bridge passes over {over}.")
        );
    }
    let ew_viewmodel::shell::Outcome::Refused { reason } = s.dispatch("strip.bridge", &json!({})) else {
        panic!("bridged twice")
    };
    let again = reason.english();
    assert!(
        again.starts_with("Bridge BR2 already joins -1X1:2 and -1X1:6"),
        "{again}"
    );
    done(&mut s, "props.show", json!({"on": true}));
    let row = |s: &ShellModel| {
        let sheet = s.property_grid().sheet().expect("the sheet");
        let mut rows = sheet.sections.iter().flat_map(|x| &x.rows);
        let r = rows
            .find(|r| r.key == "device/derived.bridge")
            .expect("the Bridge row");
        let text = match &r.value {
            ew_viewmodel::ew_api::output::RowValue::One { text, .. } => text.clone(),
            ew_viewmodel::ew_api::output::RowValue::Absent => String::new(),
            other => panic!("{other:?}"),
        };
        (text, r.note.as_ref().map(ew_viewmodel::strings::render))
    };
    let named = |name: &str, note: &str| (name.to_owned(), Some(note.to_owned()));
    assert_eq!(row(&s), named("BR2", "Joins 2 and 6, passes 4."));
    done(&mut s, "select.set", json!({"ids": deck(&symbols, 1)}));
    assert_eq!(row(&s), named("BR1", "Joins 1 and 5, passes 3."));
    done(&mut s, "select.set", json!({"refs": ["tag:-1X1:1"]}));
    assert_eq!(row(&s), ("BR1, BR2".to_owned(), None));
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the project");
    let sql = session.sql_projection(None).expect("the projection builds");
    let set = (sql
        .reader(ew_viewmodel::ew_api::sql::Profile::EW_SQL)
        .expect("a reader"))
    .query("SELECT bridge FROM api_v1_terminal ORDER BY seq")
    .expect("the terminals");
    let bridge: Vec<String> = set.rows.iter().map(|r| r[0].text()).collect();
    assert_eq!(bridge, ["BR1, BR2", "", "BR1, BR2"]);
}

/// A move that a bridge of the upper deck refuses names the terminals by that deck's numbers: one that would put a block
/// inside the bridge, and one that would take a block of it to another strip.
#[test]
fn a_move_refused_for_the_upper_decks_bridge_says_its_numbers() {
    let tmp = Tmp::new("bridge-deck-move");
    let (mut s, symbols) = blocks(&tmp);
    let two: Vec<&String> = (symbols.iter())
        .filter(|(_, l)| *l == 2)
        .map(|(r, _)| r)
        .collect();
    done(&mut s, "select.set", json!({"ids": two[..2]}));
    done(&mut s, "strip.bridge", json!({}));
    let block = |s: &ShellModel, n: usize| {
        let t = tables(s);
        let rep = t
            .reps
            .iter()
            .find(|r| r.id.to_string() == *two[n])
            .expect("the symbol");
        rep.device.expect("its terminal").to_string()
    };
    let (first, second, third) = (block(&s, 0), block(&s, 1), block(&s, 2));
    let mut refused = |params: serde_json::Value| {
        failed(
            &mut s,
            "command.run",
            json!({"cmd": "terminal.move", "params": params}),
        )
    };
    let inside = refused(json!({"terminals": [third], "before": second}));
    assert!(
        inside.contains("(terminals 2, 4)") && inside.contains("before terminal 2 or after terminal 4"),
        "{inside}"
    );
    let away = refused(json!({"terminals": [first]}));
    assert!(
        away.contains("(terminals 2, 4)")
            && away.contains("delete the bridges of terminal 2 first to remove it from the group"),
        "{away}"
    );
    let other = refused(json!({"terminals": [first], "new_strip": true}));
    assert!(
        other.contains("BR1, which joins terminals 2 and 4 of -1X1"),
        "{other}"
    );
}

/// A row of the Terminal strips table whose level no symbol draws (+ Terminal at the end, or a block whose level-2
/// symbols were deleted) still means that level for Bridge terminals, F2 on Bridge, Take out of the bridge, the
/// context menu and Properties (doc 08 §6.3, §6.5). Marking both levels acts on both, a drawn level's row keeps
/// acting as before, and one undo restores every step.
#[test]
fn an_undrawn_level_row_acts_on_its_level() {
    let tmp = Tmp::new("bridge-undrawn-level");
    let (mut s, symbols) = blocks(&tmp);
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    // + Terminal at the end three times: three two-level blocks without symbols (7/8, 9/10, 11/12).
    for _ in 0..3 {
        done(&mut s, "strip.insert", json!({"end": true}));
    }
    let all = rows(&s);
    assert_eq!(all.len(), 12, "{all:?}");
    let undrawn = &all[6..];
    assert!(
        undrawn.iter().all(|(_, _, d)| d.is_empty()),
        "blocks added in the table have no symbols: {undrawn:?}"
    );
    let undrawn_l1: Vec<String> = (undrawn.iter())
        .filter(|(k, ..)| !k.ends_with(":2"))
        .map(|(k, ..)| k.clone())
        .collect();
    let undrawn_l2: Vec<String> = (undrawn.iter())
        .filter(|(k, ..)| k.ends_with(":2"))
        .map(|(k, ..)| k.clone())
        .collect();
    let undrawn_both: Vec<String> = undrawn.iter().map(|(k, ..)| k.clone()).collect();
    assert_eq!((undrawn_l1.len(), undrawn_l2.len()), (3, 3));
    let tail_cells =
        |s: &ShellModel| -> Vec<String> { rows(s).into_iter().skip(6).map(|(_, b, _)| b).collect() };
    let head_cells =
        |s: &ShellModel| -> Vec<String> { rows(s).into_iter().take(6).map(|(_, b, _)| b).collect() };
    let prop_bridge = |s: &ShellModel| -> (String, Option<String>) {
        let sheet = s.property_grid().sheet().expect("the sheet");
        let r = (sheet.sections.iter().flat_map(|x| &x.rows))
            .find(|r| r.key == "device/derived.bridge")
            .expect("the Bridge row");
        let text = match &r.value {
            ew_viewmodel::ew_api::output::RowValue::One { text, .. } => text.clone(),
            ew_viewmodel::ew_api::output::RowValue::Absent => String::new(),
            other => panic!("{other:?}"),
        };
        (text, r.note.as_ref().map(ew_viewmodel::strings::render))
    };

    let strip_menu = |s: &ShellModel, key: &str| {
        let (_, node) = s
            .nav(NavKind::Strips)
            .and_then(|n| n.node_of(key))
            .expect("the strip row");
        navigator_row_menu(s, NavKind::Strips, node)
    };

    // Mark the three undrawn level-2 rows and press F2 on Bridge: bridges level 2.
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": undrawn_l2[0], "column": "bridge"}),
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l2}),
    );
    done(&mut s, "table.edit", json!({"kind": "strips"}));
    assert_eq!(common::toast(&s), "Added 2 bridges between 3 terminals.");
    assert_eq!(
        tail_cells(&s),
        ["", "BR1", "", "BR1", "", "BR1"],
        "F2 on undrawn level-2 rows bridges level 2"
    );

    // Wire list and assembly list name level 2 (8 to 12).
    let file = tmp.0.join("new.ew");
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&file, "test").expect("the project");
    let list = |kind: &str| {
        row_export(&session.query(), &RowExport::Kind(kind.to_owned()), None)
            .expect(kind)
            .csv
    };
    let row = |csv: &str, what: &str| {
        csv.lines()
            .find(|l| l.starts_with("data,") && l.contains(what))
            .unwrap_or_else(|| panic!("no {what}: {csv}"))
            .to_owned()
    };
    let wires = row(&list("wire_list"), "BR1");
    assert!(
        wires.starts_with("data,BR1,-1X1:8,,-1X1:12,,") && wires.contains("terminals 8–12"),
        "{wires}"
    );
    let assembly = row(&list("assembly_list"), "BR1");
    assert!(assembly.contains("8 to 12"), "{assembly}");
    drop(session);

    // Properties on level 2 names BR1; on level 1 of the same block it is not bridged.
    done(&mut s, "props.show", json!({"on": true}));
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [&undrawn_l2[0]]}),
    );
    assert_eq!(
        prop_bridge(&s),
        ("BR1".to_owned(), Some("Joins 8, 10 and 12.".to_owned()))
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [&undrawn_l1[0]]}),
    );
    assert_eq!(
        prop_bridge(&s),
        (
            String::new(),
            Some(
                "Not bridged. Use Bridge terminals in the menu of this row to join the selected terminals."
                    .to_owned()
            )
        )
    );

    // Context menu on the bridged level-2 rows refuses bridging again and enables Take out.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l2}),
    );
    let menu = strip_menu(&s, &undrawn_l2[0]);
    let bridge_item = (menu.iter().find(|i| i.id == "strip.bridge")).expect("Bridge terminals");
    assert!(!bridge_item.enabled);
    assert!(
        bridge_item
            .reason
            .as_deref()
            .is_some_and(|r| r.contains("BR1") && r.contains("-1X1:8")),
        "{:?}",
        bridge_item.reason
    );
    assert!(
        menu.iter()
            .find(|i| i.id == "strip.unbridge")
            .expect("Take out")
            .enabled
    );

    // Move selection away to level 1, then undo and redo: HistoryContext and sync_navigators restore only the three
    // level-2 marks and Bridge terminals acts on level 2 without re-selecting.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [&undrawn_l1[0]]}),
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(tail_cells(&s), [""; 6], "one undo restores");
    let l2_marked: std::collections::BTreeSet<String> = undrawn_l2.iter().cloned().collect();
    assert_eq!(
        s.nav(NavKind::Strips).expect("strips").marked(),
        &l2_marked,
        "undo restores only the three level-2 row marks"
    );
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(
        s.nav(NavKind::Strips).expect("strips").marked(),
        &l2_marked,
        "redo keeps only the three level-2 row marks"
    );
    assert_eq!(
        prop_bridge(&s),
        ("BR1".to_owned(), Some("Joins 8, 10 and 12.".to_owned())),
        "redo restores Properties on level 2"
    );
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(
        tail_cells(&s),
        ["", "BR1", "", "BR1", "", "BR1"],
        "Bridge terminals after undo still bridges level 2 without re-selecting"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(tail_cells(&s), [""; 6]);

    // Context menu on the first and third undrawn level-2 rows names level 2's numbers (8 and 12, passes 10).
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [&undrawn_l2[0], &undrawn_l2[2]]}),
    );
    let menu = strip_menu(&s, &undrawn_l2[0]);
    let bridge_item = (menu.iter().find(|i| i.id == "strip.bridge")).expect("Bridge terminals");
    assert!(bridge_item.enabled);
    assert_eq!(bridge_item.label, "Bridge terminals 8 and 12 (passes 10)");
    let unbridge_item = (menu.iter().find(|i| i.id == "strip.unbridge")).expect("Take out");
    assert!(!unbridge_item.enabled);

    // With level 1 bridged first, level 2 can still be bridged, and Take out on level 2 leaves level 1.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l1}),
    );
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(tail_cells(&s), ["BR1", "", "BR1", "", "BR1", ""]);
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": undrawn_l2[0], "column": "bridge"}),
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l2}),
    );
    done(&mut s, "table.edit", json!({"kind": "strips"}));
    assert_eq!(tail_cells(&s), ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"]);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l2}),
    );
    done(&mut s, "strip.unbridge", json!({}));
    assert_eq!(common::toast(&s), "Removed 3 terminals from BR2.");
    assert_eq!(
        tail_cells(&s),
        ["BR1", "", "BR1", "", "BR1", ""],
        "Take out on level 2 leaves level 1"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        tail_cells(&s),
        ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"],
        "one undo restores level 2"
    );

    // Rows of both levels marked: Take out removes both, Bridge terminals bridges both, each in one undo step.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_both}),
    );
    done(&mut s, "strip.unbridge", json!({}));
    assert_eq!(common::toast(&s), "Removed 3 terminals from BR1 and BR2.");
    assert_eq!(tail_cells(&s), [""; 6], "both levels taken out");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        tail_cells(&s),
        ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"],
        "one undo restores both"
    );
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(tail_cells(&s), [""; 6]);
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": undrawn_both[0], "column": "bridge"}),
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_both}),
    );
    done(&mut s, "table.edit", json!({"kind": "strips"}));
    assert_eq!(common::toast(&s), "Added 4 bridges between 3 terminals.");
    assert_eq!(tail_cells(&s), ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"]);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(tail_cells(&s), [""; 6], "one undo restores both bridged");

    // Drawn level-2 rows still act as before; deleting the level-2 symbols keeps level 2 acting on level 2
    // (and marking both drawn level 1 and undrawn level 2 acts on both).
    let drawn_l1: Vec<String> = (all[..6].iter())
        .filter(|(k, ..)| !k.ends_with(":2"))
        .map(|(k, ..)| k.clone())
        .collect();
    let drawn_l2: Vec<String> = (all[..6].iter())
        .filter(|(k, ..)| k.ends_with(":2"))
        .map(|(k, ..)| k.clone())
        .collect();
    let drawn_both: Vec<String> = all[..6].iter().map(|(k, ..)| k.clone()).collect();
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": drawn_l2}),
    );
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(head_cells(&s), ["", "BR1", "", "BR1", "", "BR1"], "drawn level 2");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(head_cells(&s), [""; 6]);

    // Delete the second level's symbols from the page.
    let l2_reps: Vec<&String> = (symbols.iter())
        .filter(|(_, l)| *l == 2)
        .map(|(r, _)| r)
        .collect();
    done(&mut s, "select.set", json!({"ids": l2_reps}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert!(
        rows(&s)[..6]
            .iter()
            .filter(|(k, ..)| k.ends_with(":2"))
            .all(|(_, _, d)| d.is_empty()),
        "level-2 symbols deleted"
    );
    done(
        &mut s,
        "table.cell",
        json!({"kind": "strips", "row": drawn_l2[0], "column": "bridge"}),
    );
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": drawn_l2}),
    );
    done(&mut s, "table.edit", json!({"kind": "strips"}));
    assert_eq!(
        head_cells(&s),
        ["", "BR1", "", "BR1", "", "BR1"],
        "deleted level-2 symbols still bridge level 2"
    );
    done(&mut s, "edit.undo", json!({}));
    // Marking both drawn level 1 and undrawn level 2 bridges both and takes both out in one undo step.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": drawn_both}),
    );
    done(&mut s, "strip.bridge", json!({}));
    assert_eq!(head_cells(&s), ["BR1", "BR2", "BR1", "BR2", "BR1", "BR2"]);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": drawn_l2}),
    );
    done(&mut s, "strip.unbridge", json!({}));
    assert_eq!(head_cells(&s), ["BR1", "", "BR1", "", "BR1", ""]);
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": drawn_l1}),
    );
    done(&mut s, "strip.unbridge", json!({}));
    assert_eq!(head_cells(&s), [""; 6]);
}

/// Changing a block's part from two levels to one while its level-2 row is selected drops the stale level 2:
/// Properties names the level-1 bridge and Bridge terminals bridges the one-level blocks instead of refusing.
#[test]
fn a_stale_level_does_not_survive_fewer_levels() {
    let tmp = Tmp::new("bridge-fewer-levels");
    let (mut s, _) = blocks(&tmp);
    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    done(&mut s, "props.show", json!({"on": true}));
    for _ in 0..3 {
        done(&mut s, "strip.insert", json!({"end": true}));
    }
    let undrawn = rows(&s);
    let undrawn_l1: Vec<String> = (undrawn[6..].iter())
        .filter(|(k, ..)| !k.ends_with(":2"))
        .map(|(k, ..)| k.clone())
        .collect();
    let undrawn_l2: Vec<String> = (undrawn[6..].iter())
        .filter(|(k, ..)| k.ends_with(":2"))
        .map(|(k, ..)| k.clone())
        .collect();
    let prop_bridge = |s: &ShellModel| -> String {
        let sheet = s.property_grid().sheet().expect("the sheet");
        let r = (sheet.sections.iter().flat_map(|x| &x.rows))
            .find(|r| r.key == "device/derived.bridge")
            .expect("the Bridge row");
        match &r.value {
            ew_viewmodel::ew_api::output::RowValue::One { text, .. } => text.clone(),
            ew_viewmodel::ew_api::output::RowValue::Absent => String::new(),
            other => panic!("{other:?}"),
        }
    };

    // Bridge level 1, select level 2 of the first undrawn block, then replace its part with a one-level terminal.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l1}),
    );
    done(&mut s, "strip.bridge", json!({}));
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": [&undrawn_l2[0]]}),
    );
    assert_eq!(prop_bridge(&s), "");
    done(&mut s, "part.choose", json!({}));
    pick(&mut s, "EW-GEN-TRM-1");
    assert_eq!(
        prop_bridge(&s),
        "BR1",
        "Properties shows the remaining level-1 bridge once level 2 is gone"
    );
    done(&mut s, "strip.unbridge", json!({}));

    // Undo back to unbridged two-level blocks, mark all three level-2 rows, change their part to one level, and bridge.
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": undrawn_l2}),
    );
    done(&mut s, "part.choose", json!({}));
    pick(&mut s, "EW-GEN-TRM-1");
    done(&mut s, "strip.bridge", json!({}));
    let tail: Vec<String> = rows(&s).into_iter().skip(6).map(|(_, b, _)| b).collect();
    assert_eq!(tail, ["BR1", "BR1", "BR1"]);
}

/// Deleting one symbol from a mixed selection of Terminal strips level-2 rows keeps the explicit level of the rows
/// that stay in the selection: only their level-2 rows stay marked and Bridge terminals bridges level 2.
#[test]
fn a_table_row_keeps_its_level_when_a_sibling_leaves_the_selection() {
    let tmp = Tmp::new("bridge-sibling-leaves");
    let (mut s, symbols) = blocks(&tmp);
    let l2_reps: Vec<String> = (symbols.iter())
        .filter(|(_, l)| *l == 2)
        .map(|(r, _)| r.clone())
        .collect();
    // Move blocks 2 and 3's level-2 symbols onto a new page, then return to page 1.
    done(&mut s, "select.set", json!({"ids": [&l2_reps[1], &l2_reps[2]]}));
    done(&mut s, "edit.move_to_page", json!({"page": "new"}));
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "pages.open", json!({"folio": "1"}));

    done(&mut s, "navigator.show", json!({"kind": "strips"}));
    done(&mut s, "navigator.table", json!({"kind": "strips", "on": true}));
    let l2_rows: Vec<String> = rows(&s)
        .into_iter()
        .filter(|(k, ..)| k.ends_with(":2"))
        .map(|(k, ..)| k)
        .collect();
    assert_eq!(l2_rows.len(), 3);
    // Mark all three level-2 rows: block 1 is drawn on page 1, blocks 2 and 3 on page 2.
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "strips", "keys": l2_rows}),
    );
    // Delete on page 1 takes block 1's level-2 symbol and leaves blocks 2 and 3 in the selection.
    done(&mut s, "edit.delete_selection", json!({}));
    let expected: std::collections::BTreeSet<String> = l2_rows[1..].iter().cloned().collect();
    assert_eq!(
        s.nav(NavKind::Strips).expect("strips").marked(),
        &expected,
        "only the remaining level-2 rows stay marked"
    );
    done(&mut s, "strip.bridge", json!({}));
    let bridges: Vec<String> = rows(&s).into_iter().map(|(_, b, _)| b).collect();
    assert_eq!(
        bridges,
        ["", "", "", "BR1", "", "BR1"],
        "Bridge terminals bridges level 2 of the remaining rows"
    );
}
