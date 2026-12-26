// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A level is named by the number the strip gives it (doc 08 §6.3 "How a level and a clamp are named"): the terminal
//! diagram, a wire end and the Terminal strips table name each level of a terminal of two levels alike.
//!
//! - `the_diagram_a_wire_end_and_the_table_agree_on_a_levels_number`: a terminal from a connection list as EPLAN writes
//!   it, whose levels keep the terminal's own number (-X1:5 twice).
//! - `a_terminal_whose_part_gains_levels_has_them_numbered_on_and_its_neighbours_keep_theirs`: the program numbers
//!   them itself when a terminal's part is replaced by one of three levels, as Replace's What follows says first.
//! - `a_terminal_whose_levels_move_its_pins_says_so_not_that_nothing_moves`: the same part on the same width moves
//!   the terminal's pins, not the terminal.
//! - `fewer_levels_free_their_numbers_and_a_wired_level_refuses_naming_its_wire`: back to a part of one level.

use crate::common::{self, run_cmd};

use ew_api::catalog::ImportInput;
use ew_api::eplan;
use ew_api::output::{NavKind, NavRole, RowExport, row_export};
use ew_api::{AssignMode, PartPick, PartTarget, Session, SessionOptions};
use ew_ids::{Id, Uuid};
use ew_schema::ReportKind;
use serde_json::json;

/// -X1:5 of two levels, a wire from each level to a terminal of -X2 (a connection list as EPLAN writes it).
fn two_levels() -> Session {
    let mut map = eplan::report_presets()
        .remove("connections-en")
        .expect("a shipped preset");
    map.columns.insert("from_level".into(), "Source level".into());
    let text = "Source;Source level;Target\n-X1:5;1;-X2:1\n-X1:5;2;-X2:2\n";
    let input = ImportInput::new("wires.csv", text.as_bytes().to_vec()).unwrap();
    let batch = eplan::report_batch(&input, &map, "connections-en").unwrap();
    ew_api::import::session_from_batch(&batch, SessionOptions::default()).unwrap()
}

#[test]
fn the_diagram_a_wire_end_and_the_table_agree_on_a_levels_number() {
    let s = two_levels();
    // The table: each terminal row of -X1 as (Terminal, Level).
    let t = s.navigator_table(NavKind::Strips);
    let col = |key: &str| {
        t.columns
            .iter()
            .position(|c| c.key == key)
            .unwrap_or_else(|| panic!("a {key} column"))
    };
    let (terminal, level) = (col("terminal"), col("level"));
    let table: Vec<(String, String)> = (t.nodes.iter())
        .filter(|n| n.role == NavRole::Terminal && n.cells[0] == "-X1")
        .map(|n| (n.cells[terminal].clone(), n.cells[level].clone()))
        .collect();
    // The terminal diagram of -X1, as it prints.
    let q = s.query();
    let x1 = s.resolve_reference("tag:-X1").expect("-X1");
    let set = ew_reports::project_rows(&q, &ReportKind::TerminalDiagram, Some(x1)).expect("its diagram");
    let (d_terminal, d_level) = (
        set.column("terminal").expect("Terminal"),
        set.column("level").expect("Level"),
    );
    let diagram: Vec<(String, String)> = (0..set.rows.len())
        .filter(|&i| set.rows[i].kind == ew_reports::RowKind::Data)
        .map(|i| ew_reports::csv::row_texts(&q, &set, i))
        .map(|r| (r[d_terminal].clone(), r[d_level].clone()))
        .collect();
    assert_eq!(table, diagram, "the table and the diagram");
    assert_eq!(
        table.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>(),
        ["1", "2"],
        "{table:?}"
    );
    // The wire ends at -X1: each level's wire names that level's terminal.
    let wires = row_export(&q, &RowExport::Kind("wire_list".to_owned()), None)
        .expect("the wire list")
        .csv;
    for (number, to) in table.iter().map(|(n, _)| n).zip(["-X2:1", "-X2:2"]) {
        let end = format!("-X1:{number},");
        assert!(
            wires
                .lines()
                .any(|l| l.starts_with("data,") && l.contains(&end) && l.contains(&format!("{to},"))),
            "the wire to {to} at {end}: {wires}"
        );
    }
}

/// A terminal part of one's own numbered `number`, with the fields `fields` (its levels, its sizes), held by the
/// project; its copy.
fn own_terminal(s: &mut Session, number: &str, fields: &[(&str, &str)]) -> Uuid {
    let mut d = s
        .start_sheet(ew_api::parts::start_named("terminal").expect("a start"))
        .expect("a sheet");
    d.to_library = false;
    for &(f, v) in [("manufacturer", "Example"), ("part_number", number)]
        .iter()
        .chain(fields)
    {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let made = s.new_part_command(&d).expect("saved");
    let preview = s.preview(&made.command).expect("a preview");
    s.commit(preview).expect("the part is held");
    copy_numbered(s, number)
}

/// The held copy numbered `number`.
fn copy_numbered(s: &Session, number: &str) -> Uuid {
    (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("no copy {number}"))
}

/// The rows of strip `strip` as (Terminal, Level): the strips table's, which the terminal diagram's must equal.
fn rows_agreeing(s: &Session, strip: &str) -> Vec<(String, String)> {
    let t = s.navigator_table(NavKind::Strips);
    let col = |key: &str| t.columns.iter().position(|c| c.key == key);
    let terminal = col("terminal").expect("a Terminal column");
    let table: Vec<(String, String)> = (t.nodes.iter())
        .filter(|n| n.role == NavRole::Terminal && n.cells[0] == strip)
        .map(|n| {
            let level = col("level").map(|c| n.cells[c].clone()).unwrap_or_default();
            (n.cells[terminal].clone(), level)
        })
        .collect();
    let q = s.query();
    let id = s.resolve_reference(&format!("tag:{strip}")).expect("the strip");
    let set = ew_reports::project_rows(&q, &ReportKind::TerminalDiagram, Some(id)).expect("its diagram");
    let (d_terminal, d_level) = (set.column("terminal").expect("Terminal"), set.column("level"));
    let diagram: Vec<(String, String)> = (0..set.rows.len())
        .filter(|&i| set.rows[i].kind == ew_reports::RowKind::Data)
        .map(|i| ew_reports::csv::row_texts(&q, &set, i))
        .map(|r| {
            (
                r[d_terminal].clone(),
                d_level.map(|c| r[c].clone()).unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(table, diagram, "the table and the diagram of {strip}");
    table
}

/// The Replace of terminal `tag`'s own part by `to`, as Replace part… plans it: its What follows, then committed.
fn replace(s: &mut Session, tag: &str, to: Uuid) -> Result<Vec<String>, ew_api::CmdError> {
    replace_all(s, &[tag], to)
}

/// [`replace`] of the terminals `tags` at once, one command, as Replace part… on several chosen terminals that share
/// one part.
fn replace_all(s: &mut Session, tags: &[&str], to: Uuid) -> Result<Vec<String>, ew_api::CmdError> {
    let devices: Vec<Uuid> = (tags.iter())
        .map(|tag| s.resolve_reference(&format!("tag:{tag}")).expect("the terminal"))
        .collect();
    let from = {
        let q = s.query();
        let d = q.devices().get(Id::from_uuid(devices[0])).expect("the terminal");
        d.own_part().expect("its part").part.copy.as_uuid()
    };
    let target = PartTarget::Devices {
        devices,
        mode: AssignMode::Replace { from, added: None },
    };
    let follows: Vec<String> = s
        .replace_plan(&target, &PartPick::Held(to), false, &Default::default())
        .map(|p| p.layout.iter().map(ew_api::Text::english).collect())
        .unwrap_or_default();
    let command = s
        .part_pick_command(&target, &PartPick::Held(to))
        .expect("a command");
    let preview = s.preview(&command)?;
    s.commit(preview)?;
    Ok(follows)
}

/// The wire list's row of the wire at terminal end `end` (`-X1021:5`): its number, its From and CP, its To and CP.
fn wire(s: &Session, end: &str) -> Vec<String> {
    let csv = row_export(&s.query(), &RowExport::Kind("wire_list".to_owned()), None)
        .expect("the wire list")
        .csv
        .replace("+CAB-", "-");
    (csv.lines())
        .filter_map(|l| l.strip_prefix("data,"))
        .map(|l| l.split(',').take(5).map(str::to_owned).collect::<Vec<_>>())
        .find(|f| f.len() == 5 && !f[0].starts_with("BR") && (f[1] == end || f[3] == end))
        .unwrap_or_else(|| panic!("no wire at {end}: {csv}"))
}

/// -X1021:4 of the sample takes a part of three levels: its levels are numbered on above every number of its strip
/// (4, then 9 and 10), as Replace's What follows says before it happens; -X1021:5 after it keeps its number and its
/// wire; the table, the terminal diagram and the wire list name the levels alike.
#[test]
fn a_terminal_whose_part_gains_levels_has_them_numbered_on_and_its_neighbours_keep_theirs() {
    let mut s = common::sample();
    let three = own_terminal(&mut s, "EX-TB-3L", &[("levels", "3")]);
    let neighbour = wire(&s, "-X1021:5");
    let follows = replace(&mut s, "-X1021:4", three).expect("replaced");
    assert!(
        follows.contains(
            &"-X1021:4 now has 3 levels, numbered 4, 9 and 10, and the terminals after it keep their numbers"
                .to_owned()
        ),
        "{follows:?}"
    );
    let rows = rows_agreeing(&s, "-X1021");
    let block: Vec<(&str, &str)> = (rows.iter())
        .filter(|(_, l)| !l.is_empty())
        .map(|(t, l)| (t.as_str(), l.as_str()))
        .collect();
    assert_eq!(block, [("4", "1"), ("9", "2"), ("10", "3")], "{rows:?}");
    let numbers: Vec<&str> = rows.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(numbers, ["1", "2", "3", "4", "9", "10", "5", "6", "7", "8"]);
    assert_eq!(
        wire(&s, "-X1021:5"),
        neighbour,
        "the neighbour keeps its number and its wire"
    );
}

/// A block's level that its terminal's bridge does not reach shows no bridge part: -X1021:4 of the sample, in BR1, takes
/// a part of three levels, and BR1 reaches its first level, not levels 9 and 10, which showed BR1's part beside an empty
/// Bridge. A row's Bridge part is its Bridge's.
#[test]
fn a_level_the_bridge_does_not_reach_shows_no_bridge_part() {
    let mut s = common::sample();
    let three = own_terminal(&mut s, "EX-TB-3L", &[("levels", "3")]);
    replace(&mut s, "-X1021:4", three).expect("replaced");
    let t = s.navigator_table(NavKind::Strips);
    let col = |key: &str| {
        t.columns
            .iter()
            .position(|c| c.key == key)
            .unwrap_or_else(|| panic!("a {key} column"))
    };
    let (terminal, bridge, part) = (col("terminal"), col("bridge"), col("bridge_part"));
    let rows: Vec<(&str, &str, &str)> = (t.nodes.iter())
        .filter(|n| n.role == NavRole::Terminal && n.cells[0] == "-X1021")
        .map(|n| {
            (
                n.cells[terminal].as_str(),
                n.cells[bridge].as_str(),
                n.cells[part].as_str(),
            )
        })
        .collect();
    let row = |number: &str| *rows.iter().find(|r| r.0 == number).expect("the row");
    assert!(
        row("4").1 == "BR1" && !row("4").2.is_empty(),
        "the first level is bridged: {rows:?}"
    );
    for level in ["9", "10"] {
        assert_eq!(row(level).1, "", "{rows:?}");
        assert_eq!(row(level).2, "", "level {level} shows no bridge part: {rows:?}");
    }
}

/// -X1021:8 of the sample takes a part of three levels of its own part's sizes: it keeps its place and nothing moves
/// along the rail, but its levels share its width, so its pins stand elsewhere and the ways laid to them no longer
/// hold. Replace's What follows says where the pins went beside those ways; it said "Nothing on the layout moves".
#[test]
fn a_terminal_whose_levels_move_its_pins_says_so_not_that_nothing_moves() {
    let mut s = common::sample();
    let sizes = [("mech.width", "5.2"), ("mech.height", "45"), ("mech.depth", "40")];
    let three = own_terminal(&mut s, "EX-TB-3L", &[&[("levels", "3")], &sizes[..]].concat());
    let device = s.resolve_reference("tag:-X1021:8").expect("the terminal");
    let from = {
        let q = s.query();
        let d = q.devices().get(Id::from_uuid(device)).expect("the terminal");
        d.own_part().expect("its part").part.copy.as_uuid()
    };
    let target = PartTarget::Devices {
        devices: vec![device],
        mode: AssignMode::Replace { from, added: None },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(three), false, &Default::default())
        .expect("a plan");
    let layout: Vec<String> = plan.layout.iter().map(ew_api::Text::english).collect();
    assert!(
        plan.moves.is_empty(),
        "nothing moves along the rail: {:?}",
        plan.moves
    );
    assert!(
        !plan.stale.is_empty(),
        "the ways to its pins no longer hold: {layout:?}"
    );
    assert!(
        plan.layout.iter().all(|t| t.key() != "replace-layout-same"),
        "{layout:?}"
    );
    assert!(
        layout
            .iter()
            .any(|l| l.contains("pins of -X1021:8 stand elsewhere")),
        "{layout:?}"
    );
}

/// The connection point of level `level` of terminal `tag`'s function: (function, index).
fn level_cp(s: &Session, tag: &str, level: u8) -> (Uuid, u16) {
    let terminal = s.resolve_reference(&format!("tag:{tag}")).expect("the terminal");
    let q = s.query();
    (q.idx().functions_of_device(Id::from_uuid(terminal)))
        .find_map(|f| {
            let cp = q
                .get::<ew_derive::FunctionCps>(f)
                .iter()
                .find(|c| c.level == Some(level))?
                .idx;
            Some((f.as_uuid(), cp))
        })
        .unwrap_or_else(|| panic!("{tag} has no level {level}"))
}

/// Back to the part of one level: with a wire on level -X1021:9 it is refused, naming the level and its wire, in
/// either language; without, levels 9 and 10 go, as What follows says, and a terminal inserted at the end takes 9.
#[test]
fn fewer_levels_free_their_numbers_and_a_wired_level_refuses_naming_its_wire() {
    let mut s = common::sample();
    let one = copy_numbered(&s, "EW-GEN-TRM-1");
    let three = own_terminal(&mut s, "EX-TB-3L", &[("levels", "3")]);
    replace(&mut s, "-X1021:4", three).expect("three levels");
    let (f, idx) = level_cp(&s, "-X1021:4", 2);
    let (g, jdx) = level_cp(&s, "-X1021:4", 1);
    // On the page that draws the terminal, where the wire takes a number.
    let page = {
        let q = s.query();
        let rep = q.idx().reps_of_function(Id::from_uuid(g)).next().expect("drawn");
        q.reps().get(rep).expect("its symbol").page.as_uuid()
    };
    let made = run_cmd(
        &mut s,
        "connection.draw",
        json!({"a": {"cp": {"function": f, "idx": idx}}, "b": {"cp": {"function": g, "idx": jdx}}, "page": page}),
    );
    let row = wire(&s, "-X1021:9");
    assert!(
        row.contains(&"-X1021:4".to_owned()),
        "the wire list names the level by its number: {row:?}"
    );
    let number = &row[0];
    let refused = replace(&mut s, "-X1021:4", one).expect_err("a wired level refuses");
    let ew_api::CmdError::Rejected { text: message, .. } = &refused else {
        panic!("refused in words: {refused:?}")
    };
    assert_eq!(
        message.english(),
        format!(
            "level -X1021:9 would be removed with the part, but it is in use by wire {number}. Remove that first, then choose a part \
             with fewer levels."
        )
    );
    assert_eq!(
        ew_api::catalogue().text_or_english(message, "nl-NL"),
        format!(
            "etage -X1021:9 vervalt met het artikel en er zit draad {number} op. Haal dat er eerst af en kies dan een \
             artikel met minder etages"
        )
    );
    let wire_id = common::made(&made);
    run_cmd(&mut s, "connection.delete", json!({"connections": [wire_id]}));
    let follows = replace(&mut s, "-X1021:4", one).expect("one level");
    assert!(
        follows.contains(
            &"the levels numbered 9 and 10 are removed from -X1021:4, so those numbers are now free"
                .to_owned()
        ),
        "{follows:?}"
    );
    let numbers =
        |s: &Session| -> Vec<String> { rows_agreeing(s, "-X1021").into_iter().map(|(t, _)| t).collect() };
    assert_eq!(numbers(&s), ["1", "2", "3", "4", "5", "6", "7", "8"]);
    let strip = s.resolve_reference("tag:-X1021").expect("the strip");
    let insert = s
        .strip_edit(&ew_api::output::StripEdit::Insert {
            strip,
            before: None,
            count: 1,
            designation: None,
        })
        .expect("an insert");
    let preview = s.preview(&insert).expect("a preview");
    s.commit(preview).expect("inserted");
    assert_eq!(
        numbers(&s).last().map(String::as_str),
        Some("9"),
        "the freed number is taken again"
    );
}

/// A strip's rows as (Terminal, Level).
type Rows = Vec<(String, String)>;

/// What a person reads of strips -X1021 and -X1041: each strip's rows as (Terminal, Level), the table's and the
/// terminal diagram's alike, and the wire list's rows that end at either strip.
fn read_strips(s: &Session) -> (Rows, Rows, Vec<String>) {
    let wires = row_export(&s.query(), &RowExport::Kind("wire_list".to_owned()), None)
        .expect("the wire list")
        .csv;
    let ends: Vec<String> = (wires.lines())
        .filter(|l| l.starts_with("data,") && (l.contains("-X1021:") || l.contains("-X1041:")))
        .map(str::to_owned)
        .collect();
    (rows_agreeing(s, "-X1021"), rows_agreeing(s, "-X1041"), ends)
}

/// A block of an earlier version, whose levels share the terminal's number (-X1021:4 and -X1041:1, each of two levels
/// that list no numbers, made by hand here), keeps every number it printed: on opening, and after edits elsewhere,
/// another terminal's part among them; the table, the terminal diagram and the wire list read it as one number on each
/// level (doc 08 §6.3 "A block whose levels share one number").
#[test]
fn a_block_whose_levels_share_its_number_keeps_it_on_open_and_after_an_edit_elsewhere() {
    let tmp = ew_testdir::Tmp::new("ew-api-older-block");
    let dir = tmp.sample("sample.ew");
    let open = || {
        let mut store = ew_api::StoreOptions::new("0.0.0-test");
        store.state_dir = Some(tmp.0.join("state"));
        Session::open(&dir, store, SessionOptions::default(), ew_api::Recovery::Keep)
            .expect("the copy opens")
            .0
    };
    let mut s = open();
    let two = own_terminal(&mut s, "EX-TB-2L", &[("levels", "2")]);
    for tag in ["-X1021:4", "-X1041:1"] {
        replace(&mut s, tag, two).expect("two levels");
        let id = s.resolve_reference(&format!("tag:{tag}")).expect("the terminal");
        run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [id.to_string()], "path": "terminal.levels", "value": []}),
        );
    }
    let before = read_strips(&s);
    let block: Vec<&(String, String)> = (before.0.iter()).filter(|(t, _)| t == "4").collect();
    assert_eq!(
        block,
        [
            &("4".to_owned(), "1".to_owned()),
            &("4".to_owned(), "2".to_owned())
        ]
    );
    s.save().expect("saved");
    drop(s);
    let mut s = open();
    assert_eq!(read_strips(&s), before, "opening changes no number");
    // Edits elsewhere: another terminal of each strip given the part of two levels.
    replace(&mut s, "-X1021:6", two).expect("another block");
    replace(&mut s, "-X1041:2", two).expect("another block");
    let after = read_strips(&s);
    for (strip, (b, a)) in [
        ("-X1021", (&before.0, &after.0)),
        ("-X1041", (&before.1, &after.1)),
    ] {
        let shared = |rows: &Vec<(String, String)>| -> Vec<(String, String)> {
            let first = if strip == "-X1021" { "4" } else { "1" };
            rows.iter().filter(|(t, _)| t == first).cloned().collect()
        };
        assert_eq!(shared(a), shared(b), "{strip}'s older block keeps its numbers");
    }
    for end in ["-X1021:4,", "-X1041:1,"] {
        let rows =
            |ends: &[String]| -> Vec<String> { ends.iter().filter(|l| l.contains(end)).cloned().collect() };
        assert_eq!(rows(&after.2), rows(&before.2), "the wire list at {end}");
    }
}

/// One Replace part… of two terminals of -X1021 whose IDs run against the strip's order numbers their further levels
/// in the strip's order: the earlier terminal's first.
#[test]
fn several_terminals_of_one_command_are_numbered_in_the_strip_s_order() {
    let mut s = common::sample();
    let two = own_terminal(&mut s, "EX-TB-2L", &[("levels", "2")]);
    let id = |s: &Session, n: &str| {
        s.resolve_reference(&format!("tag:-X1021:{n}"))
            .expect("a terminal")
    };
    // A terminal inserted before 1 (it takes 9): a new ID before the sample's on the strip.
    let strip = s.resolve_reference("tag:-X1021").expect("the strip");
    let insert = (s.strip_edit(&ew_api::output::StripEdit::Insert {
        strip,
        before: Some(id(&s, "1")),
        count: 1,
        designation: None,
    }))
    .expect("an insert");
    let preview = s.preview(&insert).expect("a preview");
    s.commit(preview).expect("inserted");
    let order: Vec<String> = rows_agreeing(&s, "-X1021").into_iter().map(|(t, _)| t).collect();
    // Two terminals, the earlier on the strip with the greater ID.
    let (a, b) = (0..order.len())
        .flat_map(|i| ((i + 1)..order.len()).map(move |j| (i, j)))
        .map(|(i, j)| (order[i].clone(), order[j].clone()))
        .find(|(a, b)| id(&s, a) > id(&s, b))
        .expect("two terminals whose IDs run against the strip");
    let (ta, tb) = (format!("-X1021:{a}"), format!("-X1021:{b}"));
    replace_all(&mut s, &[&ta, &tb], two).expect("replaced");
    let rows = rows_agreeing(&s, "-X1021");
    let second = |t: &str| -> String {
        let at = rows.iter().position(|(n, _)| n == t).expect("its first level");
        rows[at + 1].0.clone()
    };
    assert_eq!(
        (second(&a), second(&b)),
        ("10".to_owned(), "11".to_owned()),
        "{rows:?}"
    );
}
