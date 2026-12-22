// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table mode on copies of the sample: the Terminal strips table filtered `x1021` (the eight terminals of folio 102's
//! strip) and sorted by Terminal, a cell edit, fill down (one `fields.set` with 5 targets, the toast, one undo step),
//! pattern fill (`Spare_{n:02}` over the strip's terminals, one `fields.set_many`), paste from Excel (header and position mapping, quoting, an ambiguous number
//! resolved on the card, read-only and past-the-end cells, same-record conflicts), the policy, copy and a paste back that
//! changes nothing, and the describe lines, words and counts.

use crate::common;
use ew_viewmodel::key;

use common::{Tmp, done, failed, lines_with, refused};
use ew_viewmodel::navigators::table::commit_all_hint;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// The column key of the column labelled `label` in navigator `kind`'s table.
fn col(shell: &ShellModel, kind: NavKind, label: &str) -> String {
    let t = shell.nav(kind).and_then(|n| n.table()).expect("a table");
    t.columns
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no column {label}"))
        .key
        .clone()
}

/// The rows on show of navigator `kind` in display order: (key, the cell of the column labelled `label`).
fn column(shell: &ShellModel, kind: NavKind, label: &str) -> Vec<(String, String)> {
    let n = shell.nav(kind).unwrap();
    let t = n.table().unwrap();
    let c = t.columns.iter().position(|c| c.label == label).unwrap();
    n.visible()
        .iter()
        .map(|r| {
            let node = &t.nodes[r.node as usize];
            (node.key.clone(), node.cells[c].clone())
        })
        .collect()
}

/// The texts of the column labelled `label` on show.
fn texts(shell: &ShellModel, kind: NavKind, label: &str) -> Vec<String> {
    column(shell, kind, label).into_iter().map(|(_, t)| t).collect()
}

/// The key of the Terminal strips row whose Terminal is `n`.
fn terminal(shell: &ShellModel, n: &str) -> String {
    column(shell, NavKind::Strips, "Terminal")
        .into_iter()
        .find(|(_, t)| t == n)
        .unwrap_or_else(|| panic!("no terminal {n}"))
        .0
}

/// The Function text of terminal `n`.
fn label_of(shell: &ShellModel, n: &str) -> String {
    let k = terminal(shell, n);
    shell.table_cell_text(NavKind::Strips, &k, &col(shell, NavKind::Strips, "Function text"))
}

/// A writable copy of the sample, headless, with the Terminal strips table filtered by `filter` and sorted by
/// Terminal: its terminal rows (`kind:terminal`; the rows of what their parts bring are the strip editor's own).
fn strips(tmp: &Tmp, filter: &str) -> ShellModel {
    let filter = format!("{filter} kind:terminal");
    let filter = filter.trim();
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "strips"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "strips", "on": true}),
    );
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "strips", "text": filter}),
    );
    let by = col(&shell, NavKind::Strips, "Terminal");
    done(&mut shell, "navigator.sort", json!({"kind": "strips", "by": by}));
    shell
}

/// Marks the rows `keys` of navigator `kind`.
fn mark(shell: &mut ShellModel, kind: NavKind, keys: &[String]) {
    done(
        shell,
        "navigator.select",
        json!({"kind": kind.word(), "keys": keys}),
    );
}

/// The committed steps so far.
fn steps(shell: &ShellModel) -> usize {
    shell.recorded_commands().len()
}

/// The last committed step: (command, parameters).
fn last(shell: &ShellModel) -> (String, Value) {
    let s = shell.recorded_commands().last().expect("a committed step");
    (s.cmd.clone(), s.params.clone())
}

/// TB2 (FR-UI-008, §8.4): Terminal strips in table mode filtered `x1021` and sorted by Terminal list 1 to 8;
/// terminal 2's function text set to "Spare" by one cell edit (its own undo step); filling it down over terminals
/// 2 to 6 is one `fields.set` with the 5 terminals, a direct commit with the toast, one preview and one commit
/// (headless: one `run_script`), and one undo step that restores terminals 3 to 6.
#[test]
fn fill_down_over_five_terminals_is_one_fields_set_and_one_undo_step() {
    let tmp = Tmp::new("tb2");
    let mut shell = strips(&tmp, "x1021");
    // -X1021's eight terminals.
    let order: Vec<String> = (1..=8).map(|n| n.to_string()).collect();
    assert_eq!(texts(&shell, NavKind::Strips, "Terminal"), order);
    let before: Vec<String> = ["2", "3", "4", "5", "6"]
        .iter()
        .map(|n| label_of(&shell, n))
        .collect();
    let fn_col = col(&shell, NavKind::Strips, "Function text");
    // One cell edit: F2, type, Enter.
    let k13 = terminal(&shell, "2");
    done(&mut shell, "table.cell", json!({"row": k13, "column": fn_col}));
    let calls = shell.session_calls().navigator_table;
    done(&mut shell, "table.edit", json!({}));
    assert_eq!(
        lines_with(&shell, "  editing "),
        [format!("  editing \"Function text\" buffer \"{}\"", before[0])]
    );
    done(&mut shell, "table.input", json!({"text": "Spare"}));
    assert_eq!(
        shell.session_calls().navigator_table,
        calls,
        "typing makes no table call"
    );
    let n = steps(&shell);
    done(&mut shell, "table.commit", json!({}));
    assert_eq!(steps(&shell), n + 1);
    assert_eq!(label_of(&shell, "2"), "Spare");
    assert!(lines_with(&shell, "  editing ").is_empty());
    // Fill down over 13 to 17.
    let keys: Vec<String> = ["2", "3", "4", "5", "6"]
        .iter()
        .map(|n| terminal(&shell, n))
        .collect();
    mark(&mut shell, NavKind::Strips, &keys);
    let calls = shell.session_calls();
    done(&mut shell, "table.fill_down", json!({}));
    let after = shell.session_calls();
    assert_eq!(after.preview_with, calls.preview_with + 1, "one preview");
    assert_eq!(after.run_script, calls.run_script + 1, "one commit (headless)");
    assert_eq!(steps(&shell), n + 2, "one step");
    let (cmd, params) = last(&shell);
    assert_eq!(cmd, "fields.set");
    assert_eq!(params["targets"].as_array().unwrap().len(), 5);
    assert_eq!(params["path"], "function_text");
    for t in ["2", "3", "4", "5", "6"] {
        assert_eq!(label_of(&shell, t), "Spare", "terminal {t}");
    }
    assert!(shell.property_grid().card().is_none(), "a direct commit");
    assert_eq!(
        lines_with(&shell, "toast "),
        ["toast \"Set function text on 5 terminals.\" undo"]
    );
    // One undo step restores 14 to 17.
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(label_of(&shell, "2"), "Spare");
    for (i, t) in ["3", "4", "5", "6"].iter().enumerate() {
        assert_eq!(label_of(&shell, t), before[i + 1], "terminal {t}");
    }
    shell.shutdown();
}

/// TB3: `Spare_{n:02}` over -X1021's 8 terminals gives `Spare_01` … `Spare_08` in one
/// `fields.set_many`; the dialog shows the first five values; every pattern error refuses the whole fill, a counter
/// that overflows or goes negative makes those cells invalid (the card).
#[test]
fn pattern_fill_over_the_eight_terminals_of_a_strip_is_one_fields_set_many() {
    let tmp = Tmp::new("tb3");
    let mut shell = strips(&tmp, "x1021");
    let spare: Vec<String> = column(&shell, NavKind::Strips, "Strip")
        .into_iter()
        .filter(|(_, s)| s == "-X1021")
        .map(|(k, _)| k)
        .collect();
    assert_eq!(spare.len(), 8);
    mark(&mut shell, NavKind::Strips, &spare);
    let fn_col = col(&shell, NavKind::Strips, "Function text");
    done(&mut shell, "table.cell", json!({"column": fn_col}));
    // The dialog: Ctrl+Shift+D, the pattern, the preview of the first five.
    done(&mut shell, "table.pattern_fill", json!({}));
    done(&mut shell, "table.input", json!({"text": "Spare_{n:02}"}));
    assert_eq!(
        lines_with(&shell, "  pattern "),
        [
            "  pattern \"Spare_{n:02}\" values \"Spare_01\" \"Spare_02\" \"Spare_03\" \"Spare_04\" \"Spare_05\""
        ]
    );
    // Errors of the whole pattern.
    for (p, needle) in [
        ("Spare_{n", "unclosed brace"),
        ("{x}", "unknown expression {x}"),
        ("{col:nope}", "unknown column nope"),
        ("a}b", "closes nothing"),
    ] {
        let m = failed(&mut shell, "table.pattern_fill", json!({"pattern": p}));
        assert!(m.contains(needle), "{p}: {m}");
    }
    assert!(shell.property_grid().card().is_none());
    let n = steps(&shell);
    done(&mut shell, "table.commit", json!({}));
    assert_eq!(steps(&shell), n + 1);
    let (cmd, params) = last(&shell);
    assert_eq!(cmd, "fields.set_many");
    assert_eq!(params["edits"].as_array().unwrap().len(), 8);
    let filled: Vec<String> = spare
        .iter()
        .map(|k| shell.table_cell_text(NavKind::Strips, k, &fn_col))
        .collect();
    let expected: Vec<String> = (1..=8).map(|i| format!("Spare_{i:02}")).collect();
    assert_eq!(filled, expected);
    assert!(lines_with(&shell, "  pattern ").is_empty(), "the dialog closed");
    // `{{` and `}}` are literal braces; `{prev}` continues the row above.
    done(&mut shell, "table.pattern_fill", json!({"pattern": "{{{n}}}"}));
    assert_eq!(shell.table_cell_text(NavKind::Strips, &spare[1], &fn_col), "{2}");
    // A counter that overflows on row 2 and one that is negative on rows 1 and 2: invalid cells on the card.
    let m = n + 2;
    done(
        &mut shell,
        "table.pattern_fill",
        json!({"pattern": "{n*4611686018427387904}"}),
    );
    assert_eq!(steps(&shell), m, "nothing committed");
    let cells = lines_with(&shell, "  cell ");
    assert_eq!(cells.len(), 7, "{cells:?}");
    assert!(
        cells[0].ends_with(" invalid \"the counter overflows\""),
        "{cells:?}"
    );
    done(&mut shell, "preview.cancel", json!({}));
    done(&mut shell, "table.pattern_fill", json!({"pattern": "{n-3}"}));
    let cells = lines_with(&shell, "  cell ");
    assert_eq!(cells.len(), 2, "{cells:?}");
    assert!(cells[0].starts_with("  cell 1 "), "{cells:?}");
    assert!(
        cells[1].ends_with(" invalid \"the counter is negative\""),
        "{cells:?}"
    );
    shell.shutdown();
}

/// `{prev}{prev}x` doubles the text per row. The dialog's preview computes only its five rows over every marked
/// device, and applying it over the 18 terminals makes the rows that would grow past 10000 characters invalid
/// ("too long") instead of exhausting memory; nothing is committed.
#[test]
fn a_doubling_prev_pattern_previews_five_rows_and_refuses_rows_that_grow_too_long() {
    let tmp = Tmp::new("tb3-long");
    let mut shell = strips(&tmp, "");
    // The preview over every row of the Devices table, more than five.
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "devices", "on": true}),
    );
    let devices: Vec<String> = {
        let n = shell.nav(NavKind::Devices).unwrap();
        let t = n.table().unwrap();
        n.visible()
            .iter()
            .map(|r| t.nodes[r.node as usize].key.clone())
            .collect()
    };
    assert!(devices.len() > 5, "more rows than the preview shows");
    mark(&mut shell, NavKind::Devices, &devices);
    let first = shell.nav(NavKind::Devices).unwrap().table().unwrap().columns[0]
        .key
        .clone();
    done(
        &mut shell,
        "table.cell",
        json!({"kind": "devices", "column": first}),
    );
    done(&mut shell, "table.pattern_fill", json!({"kind": "devices"}));
    done(
        &mut shell,
        "table.input",
        json!({"kind": "devices", "text": "{prev}{prev}x"}),
    );
    let (pattern, values) = shell.pattern_preview(NavKind::Devices).expect("the dialog");
    assert_eq!(pattern, "{prev}{prev}x");
    let values = values.expect("the pattern parses");
    assert_eq!(values.len(), 5, "{values:?}");
    // The fill over the 18 terminals.
    done(&mut shell, "navigator.show", json!({"kind": "strips"}));
    let keys: Vec<String> = column(&shell, NavKind::Strips, "Terminal")
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(
        keys.len(),
        ew_testdir::sample_facts().terminals,
        "the sample's terminals"
    );
    mark(&mut shell, NavKind::Strips, &keys);
    let fn_col = col(&shell, NavKind::Strips, "Function text");
    done(
        &mut shell,
        "table.cell",
        json!({"kind": "strips", "column": fn_col}),
    );
    let n = steps(&shell);
    done(
        &mut shell,
        "table.pattern_fill",
        json!({"kind": "strips", "pattern": "{prev}{prev}x"}),
    );
    assert_eq!(steps(&shell), n, "nothing committed");
    let too_long: Vec<String> = lines_with(&shell, "  cell ")
        .into_iter()
        .filter(|l| l.ends_with(" invalid \"the text is longer than 10000 characters\""))
        .collect();
    // A row in error passes the empty text on, so the doubling restarts: row 14 is too long, and 18 rows end before a second one.
    assert_eq!(too_long.len(), 1, "{too_long:?}");
    shell.shutdown();
}

/// TB4: paste with a header row in another column order maps by label (an unmatched pasted column is
/// ignored); without one by position from the cursor; quoted cells with TAB and line breaks; `0,75` and `1,500` (the
/// latter ambiguous: the card, `table.resolve`, Apply); a cell that cannot take its text and a row past the end are
/// invalid; two rows on one record with different values are invalid ("same record as row <n>"); Apply is refused until
/// resolved or dropped; a paste is one command and one undo step.
#[test]
fn paste_maps_parses_and_refuses_as_specified() {
    let tmp = Tmp::new("tb4");
    let mut shell = strips(&tmp, "x1021");
    let hide: Vec<String> = [
        "Pos",
        "Group",
        "Part",
        "Potential",
        "Side 1 (clamp a)",
        "Side 2 (clamp b)",
        "Bridge",
        "Bridge part",
    ]
    .iter()
    .map(|l| col(&shell, NavKind::Strips, l))
    .collect();
    done(
        &mut shell,
        "table.columns",
        json!({"kind": "strips", "hide": hide}),
    );
    assert_eq!(
        lines_with(&shell, "  columns "),
        ["  columns \"Strip\" \"Terminal\" \"Function text\" \"State\""]
    );
    // A header in another order: State, an unknown column, Function text.
    let k2 = terminal(&shell, "2");
    done(&mut shell, "table.cell", json!({"row": k2}));
    let n = steps(&shell);
    let calls = shell.session_calls();
    done(
        &mut shell,
        "table.paste",
        json!({"text": "State\tComment\tFunction text\r\nspare\tx\tA\r\nspare\ty\tB\r\n"}),
    );
    assert_eq!(shell.session_calls().preview_with, calls.preview_with + 1);
    assert_eq!(steps(&shell), n + 1, "one command");
    assert_eq!(last(&shell).0, "fields.set_many");
    assert_eq!(
        (label_of(&shell, "2"), label_of(&shell, "3")),
        ("A".into(), "B".into())
    );
    done(&mut shell, "edit.undo", json!({}));
    assert_eq!(label_of(&shell, "2"), "", "one undo step");
    assert_eq!(label_of(&shell, "3"), "");
    // No header: by position from the cursor column rightwards (Function text, then State).
    let fn_col = col(&shell, NavKind::Strips, "Function text");
    let k4 = terminal(&shell, "4");
    done(&mut shell, "table.cell", json!({"row": k4, "column": fn_col}));
    done(
        &mut shell,
        "table.paste",
        json!({"text": "P1\tspare\nP2\tspare\n"}),
    );
    assert_eq!(
        (label_of(&shell, "4"), label_of(&shell, "5")),
        ("P1".into(), "P2".into())
    );
    // Quoted cells with a TAB and a line break stay one cell each (the model refuses control characters in a text, so
    // they are invalid on the card); doubled quotes are one quote.
    let k6 = terminal(&shell, "6");
    done(&mut shell, "table.cell", json!({"row": k6, "column": fn_col}));
    done(
        &mut shell,
        "table.paste",
        json!({"text": "\"a\tb\"\r\n\"line\nbreak\"\r\n"}),
    );
    let reason = "a text has no line breaks or control characters";
    assert_eq!(
        lines_with(&shell, "  cell "),
        [
            format!("  cell 1 \"6\" \"Function text\" invalid \"{reason}\""),
            format!("  cell 2 \"7\" \"Function text\" invalid \"{reason}\""),
        ]
    );
    done(&mut shell, "preview.cancel", json!({}));
    done(
        &mut shell,
        "table.paste",
        json!({"text": "\"say \"\"hi\"\"\"\tspare\r\n"}),
    );
    assert_eq!(label_of(&shell, "6"), "say \"hi\"");
    // A cell that cannot take the text (a part without variants) and a row past the end: invalid; Apply refused;
    // dropping both ends the gesture.
    done(
        &mut shell,
        "table.columns",
        json!({"kind": "strips", "show": [hide[2]]}),
    );
    let k8 = terminal(&shell, "8");
    done(&mut shell, "table.cell", json!({"row": k8, "column": hide[2]}));
    let n = steps(&shell);
    done(&mut shell, "table.paste", json!({"text": "X\r\nY\r\n"}));
    assert_eq!(
        lines_with(&shell, "  cell "),
        [
            "  cell 1 \"8\" \"Part\" invalid \"The device has no part with variants.\"".to_owned(),
            "  cell 2 \"\" \"Part\" invalid \"no row\"".to_owned(),
        ]
    );
    let m = failed(&mut shell, "navigator.apply", json!({}));
    assert_eq!(
        m,
        "2 cells are invalid or ambiguous; resolve them or leave them out first."
    );
    done(&mut shell, "table.drop", json!({"cell": 2}));
    assert_eq!(lines_with(&shell, "  cell ").len(), 1);
    done(&mut shell, "table.drop", json!({"cell": 1}));
    assert!(shell.property_grid().card().is_none(), "nothing left to apply");
    assert_eq!(steps(&shell), n);
    shell.shutdown();
}

/// TB4's numbers: `0,75` reads as 0.75 and `1,500` is ambiguous (the card with its two readings); `table.resolve`
/// picks the decimal reading and Apply commits one command.
#[test]
fn an_ambiguous_number_is_resolved_on_the_card() {
    let tmp = Tmp::new("tb4-num");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "cables"}));
    done(&mut shell, "navigator.table", json!({"kind": "cables"}));
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "cables", "text": "-103W1"}),
    );
    let cable = col(&shell, NavKind::Cables, "Cable");
    done(
        &mut shell,
        "navigator.sort",
        json!({"kind": "cables", "by": cable}),
    );
    let t = shell.nav(NavKind::Cables).unwrap().table().unwrap().clone();
    let rows: Vec<(String, NavRole)> = shell
        .nav(NavKind::Cables)
        .unwrap()
        .visible()
        .iter()
        .map(|r| {
            (
                t.nodes[r.node as usize].key.clone(),
                t.nodes[r.node as usize].role,
            )
        })
        .collect();
    let first = rows
        .iter()
        .position(|(_, r)| *r == NavRole::Conductor)
        .expect("a core row");
    let csa = col(&shell, NavKind::Cables, "mm²");
    done(
        &mut shell,
        "table.cell",
        json!({"row": rows[first].0, "column": csa}),
    );
    let n = steps(&shell);
    done(&mut shell, "table.paste", json!({"text": "0,75\r\n1,500\r\n"}));
    assert_eq!(steps(&shell), n, "the card, nothing committed");
    let cells = lines_with(&shell, "  cell ");
    assert_eq!(cells.len(), 1, "{cells:?}");
    assert!(
        cells[0].starts_with("  cell 2 ")
            && cells[0].ends_with(" \"mm²\" ambiguous \"1.5 (decimal)\" \"1500 (thousands)\""),
        "{cells:?}"
    );
    assert!(lines_with(&shell, "card ").iter().any(|l| l.ends_with(" table")));
    // The table card opens in the Preview tab like every origin; it stays the navigator's.
    assert!(shell.preview_shown());
    // The text prints the gesture's title and the Preview tab's summary line, as the window shows them.
    let line = ew_viewmodel::script::card_summary(&shell).unwrap();
    let title = shell.table_gesture().unwrap().title();
    assert_eq!(line, format!("{title} · {}", shell.preview_summary().unwrap()));
    assert!(
        line.starts_with("Preview: ") && line.contains(" item · "),
        "{line}"
    );
    let m = failed(&mut shell, "navigator.apply", json!({}));
    assert_eq!(
        m,
        "1 cell is invalid or ambiguous; resolve it or leave it out first."
    );
    done(&mut shell, "table.resolve", json!({"cell": 2, "choice": 1}));
    assert!(lines_with(&shell, "  cell ").is_empty());
    done(&mut shell, "navigator.apply", json!({}));
    assert_eq!(steps(&shell), n + 1, "one command");
    let vals = texts(&shell, NavKind::Cables, "mm²");
    assert_eq!(&vals[first..first + 2], ["0.75", "1.5"]);
    shell.shutdown();
}

/// TB4 on two wire-list rows that share a connection (a star's feed arm, a chain's arm): each row's colour is set on a
/// connection of its own wire (doc 13 §2.3), so two colours pasted over them are no conflict and land one each.
#[test]
fn two_rows_that_share_a_connection_take_a_colour_each() {
    let tmp = Tmp::new("tb4-same");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    done(&mut shell, "navigator.table", json!({"kind": "connections"}));
    let n = shell.nav(NavKind::Connections).unwrap();
    let t = n.table().unwrap().clone();
    let vis: Vec<u32> = n.visible().iter().map(|r| r.node).collect();
    // Two neighbouring rows that share a connection.
    let at = (0..vis.len() - 1)
        .find(|&i| {
            let a = &t.nodes[vis[i] as usize].records;
            t.nodes[vis[i + 1] as usize].records.iter().any(|r| a.contains(r))
        })
        .expect("two rows of one connection");
    let a = t.nodes[vis[at] as usize].clone();
    let colour = col(&shell, NavKind::Connections, "Colour");
    done(&mut shell, "table.cell", json!({"row": a.key, "column": colour}));
    let s = steps(&shell);
    done(&mut shell, "table.paste", json!({"text": "RD\nBU\n"}));
    assert_eq!(lines_with(&shell, "  cell "), Vec::<String>::new());
    assert_eq!(steps(&shell), s + 1);
    let vals = texts(&shell, NavKind::Connections, "Colour");
    assert_eq!(&vals[at..at + 2], ["RD", "BU"]);
    shell.shutdown();
}

/// TB5: designations of 2 terminals at once open the card (rule 2); a fill over 569 devices opens it (rule 1);
/// a single-cell edit of a potential's name opens none (one target); a clear of an enum is invalid.
#[test]
fn tb5_the_policy() {
    let tmp = Tmp::new("tb5");
    let mut shell = strips(&tmp, "x1021");
    let term = col(&shell, NavKind::Strips, "Terminal");
    let k2 = terminal(&shell, "2");
    done(&mut shell, "table.cell", json!({"row": k2, "column": term}));
    let n = steps(&shell);
    done(&mut shell, "table.paste", json!({"text": "98\n99\n"}));
    let card = shell.property_grid().card().expect("rule 2: the card");
    assert_eq!(card.reason, key!("reason-identifiers"));
    assert_eq!(card.targets, 2);
    assert_eq!(steps(&shell), n);
    done(&mut shell, "preview.cancel", json!({}));
    // A clear of an enum (State) is invalid.
    let state = col(&shell, NavKind::Strips, "State");
    done(&mut shell, "table.cell", json!({"row": k2, "column": state}));
    done(&mut shell, "table.clear", json!({}));
    assert_eq!(
        lines_with(&shell, "  cell "),
        ["  cell 1 \"2\" \"State\" invalid \"cannot be cleared\""]
    );
    done(&mut shell, "preview.cancel", json!({}));
    // A clear of a text (Function text) sets the empty text.
    let fn_col = col(&shell, NavKind::Strips, "Function text");
    done(&mut shell, "table.cell", json!({"column": fn_col}));
    done(&mut shell, "table.clear", json!({}));
    assert_eq!(label_of(&shell, "2"), "");
    // A single-cell edit of a potential's name: one target, no card.
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    done(&mut shell, "navigator.table", json!({"kind": "potentials"}));
    let pot = col(&shell, NavKind::Potentials, "Potential");
    let (key, _) = column(&shell, NavKind::Potentials, "Potential")
        .into_iter()
        .find(|(_, t)| t == "24V")
        .expect("24V");
    done(
        &mut shell,
        "table.edit",
        json!({"kind": "potentials", "row": key, "column": pot}),
    );
    done(
        &mut shell,
        "table.input",
        json!({"kind": "potentials", "text": "24V-9"}),
    );
    let n = steps(&shell);
    done(&mut shell, "table.commit", json!({"kind": "potentials"}));
    assert!(shell.property_grid().card().is_none(), "one target: no card");
    assert_eq!(steps(&shell), n + 1);
    assert!(texts(&shell, NavKind::Potentials, "Potential").contains(&"24V-9".to_owned()));
    shell.shutdown();
}

/// The rule for the other identifiers: a pattern fill of the names of two
/// potentials, and of the codes of two structure nodes, each opens the card with `reason-identifiers` and commits
/// nothing.
#[test]
fn names_of_two_potentials_and_codes_of_two_structure_nodes_open_the_card() {
    let tmp = Tmp::new("tb5-ident");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    for (kind, word, label, pattern) in [
        (NavKind::Potentials, "potentials", "Potential", "POT-{n}"),
        (NavKind::Structure, "structure", "Designation", "Z{n}"),
    ] {
        done(&mut shell, "navigator.show", json!({"kind": word}));
        done(&mut shell, "navigator.table", json!({"kind": word, "on": true}));
        let c = col(&shell, kind, label);
        // Two rows of two different records with a value in the column (a potential with its definition, not one
        // known only by a name at a connection point).
        let t = shell.nav(kind).and_then(|n| n.table()).cloned().unwrap();
        let defined = |k: &str| {
            t.nodes
                .iter()
                .find(|n| n.key == k)
                .is_none_or(|n| n.kinds != ["cp"])
        };
        let mut seen = Vec::new();
        let keys: Vec<String> = column(&shell, kind, label)
            .into_iter()
            .filter(|(k, t)| {
                let fresh = !t.is_empty() && !seen.contains(t) && defined(k);

                if fresh {
                    seen.push(t.clone());
                }
                fresh
            })
            .take(2)
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys.len(), 2, "{word}: two rows");
        mark(&mut shell, kind, &keys);
        done(
            &mut shell,
            "table.cell",
            json!({"kind": word, "row": keys[0], "column": c}),
        );
        let n = steps(&shell);
        done(
            &mut shell,
            "table.pattern_fill",
            json!({"kind": word, "pattern": pattern}),
        );
        let card = shell
            .property_grid()
            .card()
            .unwrap_or_else(|| panic!("{word}: rule 2's card"));
        assert_eq!(card.reason, key!("reason-identifiers"), "{word}");
        assert_eq!(card.targets, 2, "{word}");
        assert_eq!(steps(&shell), n, "{word}: nothing committed");
        done(&mut shell, "preview.cancel", json!({}));
    }
    shell.shutdown();
}

/// TB5's rule 1: a fill down over more than 500 device rows (a copy of the sample with 501 devices more, made through
/// the session) opens the card (`reason-bulk`).
#[test]
fn a_fill_over_more_than_500_rows_opens_the_card() {
    use ew_api::{AnyCommand, Session, StoreOptions};
    let tmp = Tmp::new("tb5-bulk");
    let (mut session, _) = Session::open_read_only(std::path::Path::new(common::SAMPLE), "test").unwrap();
    for _ in 0..501 {
        session
            .execute(&AnyCommand {
                name: "device.create".into(),
                params: json!({"letter": "K"}),
            })
            .unwrap();
    }
    let dir = tmp.0.join("bulk.ew");
    let mut fresh = Session::new(session.world().model.clone(), Default::default());
    fresh.create(&dir, StoreOptions::new("test")).unwrap();
    fresh.close();
    let mut shell = tmp.empty_shell(Mode::Headless);
    done(&mut shell, "file.open", json!({ "dir": dir.to_string_lossy() }));
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(&mut shell, "navigator.table", json!({"kind": "devices"}));
    let keys: Vec<String> = column(&shell, NavKind::Devices, "Function text")
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert!(keys.len() > 500, "{}", keys.len());
    mark(&mut shell, NavKind::Devices, &keys);
    let fn_col = col(&shell, NavKind::Devices, "Function text");
    done(&mut shell, "table.cell", json!({"column": fn_col}));
    let rev = shell.revision();
    done(
        &mut shell,
        "table.set",
        json!({"kind": "devices", "column": fn_col, "value": "bulk", "all": true}),
    );
    let card = shell.property_grid().card().expect("rule 1: the card");
    assert_eq!(card.reason, key!("reason-bulk"));
    assert_eq!(card.targets, keys.len());
    assert_eq!(shell.revision(), rev, "nothing committed before Apply");
    shell.shutdown();
}

/// The TSV of the motor strip -X1031's five terminals, sorted by Terminal, with the header row (CRLF after every row).
// The Pos and Bridge part columns.
const EXPECTED_X1031: &str = "\
Strip\tPos\tTerminal\tFunction text\tGroup\tPart\tPotential\tSide 1 (clamp a)\tSide 2 (clamp b)\tBridge\tBridge part\tState\r\n\
-X1031\t4\tPE\t\t\tEW-GEN-TRM-2\tPE\t-101W2:PE, -X1031:SH/a\t-103M1:PE via -103W1 GNYE\t\t\tused\r\n\
-X1031\t5\tSH\t\t\tEW-GEN-TRM-2\tPE\t-X1031:PE/a, -103W2:PE\t-103M1:PE via -103W1 SHIELD\t\t\tused\r\n\
-X1031\t1\tU\t\t\tEW-GEN-TRM-1\t1L1/102Q1:2\t-102Q1:2\t-103M1:U1 via -103W1 BN\t\t\tused\r\n\
-X1031\t2\tV\t\t\tEW-GEN-TRM-1\t1L2/102Q1:4\t-102Q1:4\t-103M1:V1 via -103W1 BK\t\t\tused\r\n\
-X1031\t3\tW\t\t\tEW-GEN-TRM-1\t1L3/102Q1:6\t-102Q1:6\t-103M1:W1 via -103W1 GY\t\t\tused\r\n";

/// TB8's model half: the table's describe lines (header, `columns`, rows with the cursor column, the edit, the
/// pattern dialog), Pages in table mode, the refusal outside table mode, the six words and the 239 actions; switching
/// to the table, moving the cell cursor and typing make no `navigator_table` call.
#[test]
fn describe_lines_words_and_counts() {
    for (id, keys) in [
        ("table.edit", &["F2"][..]),
        ("table.fill_down", &["Ctrl+D"]),
        ("table.pattern_fill", &["Ctrl+Shift+D"]),
        ("table.paste", &["Ctrl+V"]),
        ("table.copy", &["Ctrl+C"]),
        ("table.clear", &["Delete"]),
    ] {
        let a = ew_viewmodel::actions::find(id).unwrap();
        assert_eq!(a.shortcut, keys, "{id}");
    }
    let tmp = Tmp::new("tb8");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "strips"}));
    assert_eq!(
        refused(&mut shell, "table.fill_down", json!({"kind": "strips"})),
        "reason-table-off"
    );
    let calls = shell.session_calls().navigator_table;
    done(&mut shell, "navigator.table", json!({"kind": "strips"}));
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "strips", "text": "x1021 kind:terminal"}),
    );
    let by = col(&shell, NavKind::Strips, "Terminal");
    done(&mut shell, "navigator.sort", json!({"kind": "strips", "by": by}));
    done(
        &mut shell,
        "table.cell",
        json!({"kind": "strips", "step": 5, "across": 3}),
    );
    done(
        &mut shell,
        "table.input",
        json!({"kind": "strips", "text": "Spare"}),
    );
    assert_eq!(shell.session_calls().navigator_table, calls, "no table call");
    let d = shell.describe();
    assert!(
        d.contains(
            "navigator \"Terminal strips\" kind strips view tree table sort \"Terminal\" ascending filter \"x1021 kind:terminal\" rows 8 showing 1 to 8\n  columns \"Strip\" \"Pos\" \"Terminal\" \"Function text\" \"Group\" \"Part\" \"Potential\" \"Side 1 (clamp a)\" \"Side 2 (clamp b)\" \"Bridge\" \"Bridge part\" \"State\"\n  row \"-X1021\" \"1\" \"1\" \"\" \"\" \"EW-GEN-TRM-1\" \"24V/102F1:2\" \"-102F1:2\" \"-102S2:11\" \"BR1\" \"EW-GEN-BRG-4\" \"used\"\n"
        ),
        "{d}"
    );
    assert!(
        d.contains("\n  row \"-X1021\" \"6\" \"6\" \"\" \"\" \"EW-GEN-TRM-1\" \"0V\" \"-102Q1:A2\" \"\" \"BR2\" \"EW-GEN-BRG-4\" \"used\" cursor \"Function text\"\n"),
        "{d}"
    );
    assert!(
        d.contains("\n  editing \"Function text\" buffer \"Spare\"\n"),
        "{d}"
    );
    // Escape ends the edit; the card and the toast are absent.
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "strips"}),
    );
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(lines_with(&shell, "  editing ").is_empty());
    // The Pages navigator in table mode prints as the others.
    done(&mut shell, "navigator.table", json!({"kind": "pages"}));
    let d = shell.describe();
    assert!(
        d.contains(
            "navigator \"Pages\" kind pages view tree table sort \"Label\" ascending filter \"\" rows "
        ) && d.contains("\n  columns \"Folio\" \"Title\" \"Changed in\"\n"),
        "{d}"
    );
    assert!(!d.contains("navigator \"Pages\" mode "), "{d}");
    // A generated page's title is read-only.
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "pages"}),
    );
    let generated = column(&shell, NavKind::Pages, "Folio")
        .into_iter()
        .find(|(_, f)| f == "2")
        .unwrap()
        .0;
    let m = failed(
        &mut shell,
        "table.edit",
        json!({"kind": "pages", "row": generated, "column": "title"}),
    );
    assert_eq!(m, "Title is read-only here: generated.");
    // Each key typed on that cell is refused again: the window says it once, in the table's own line, and raises no banner
    // over the window as well; a script still gets the refusal.
    done(
        &mut shell,
        "table.cell",
        json!({"kind": "pages", "row": generated, "column": "title"}),
    );
    for key in ["h", "i"] {
        let out = shell.run_said(
            Some("table.input"),
            |s| s.dispatch("table.input", &json!({"kind": "pages", "text": key})),
            |_| false,
        );
        assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    }
    assert_eq!(shell.banner(), None, "no banner for a refused key");
    let said = shell
        .nav(NavKind::Pages)
        .and_then(|n| n.table_mode())
        .and_then(|m| m.error());
    assert_eq!(said.as_deref(), Some("Title is read-only here: generated."));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "pages", "on": false}),
    );
    assert!(shell.describe().contains("navigator \"Pages\" mode "));
    shell.shutdown();
}

/// The Messages pane has no table mode (its rows are read-only findings with
/// their own header, detail block and quick-fix card); `navigator.table` fails and changes nothing.
#[test]
fn the_messages_pane_has_no_table_mode() {
    let tmp = Tmp::new("tb-messages");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "messages.show", json!({"on": true}));
    let m = failed(
        &mut shell,
        "navigator.table",
        json!({"kind": "messages", "on": true}),
    );
    assert_eq!(m, "The messages pane has no table mode; its rows are findings.");
    assert!(shell.nav(NavKind::Messages).unwrap().table_mode().is_none());
    assert!(shell.navigator_open(NavKind::Messages));
    shell.shutdown();
}

/// A potential known only by a name at a connection point (its definition deleted) has its CP as the
/// Potentials row's record; the row's potential-definition cells other than the defining Name, Type and Voltage
///  are read-only ("no record of this kind") and compile no `fields.set` on the CP; a potential with a
/// definition still edits.
#[test]
fn a_potential_without_a_definition_has_read_only_definition_cells() {
    let tmp = Tmp::new("ft515");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    done(&mut shell, "navigator.table", json!({"kind": "potentials"}));
    let def = {
        let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
        let n = t
            .nodes
            .iter()
            .find(|n| n.role == NavRole::Potential && n.label == "0V")
            .expect("0V");
        assert_eq!(n.kinds, ["potential_def"]);
        n.records[0]
    };
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "potential_def", "id": def.to_string()}]}}),
    );
    let key = {
        let t = shell.nav(NavKind::Potentials).and_then(|n| n.table()).unwrap();
        t.nodes
            .iter()
            .find(|n| n.table_row && n.kinds == ["cp"])
            .expect("a potential known only at a CP")
            .key
            .clone()
    };
    let pot = col(&shell, NavKind::Potentials, "Potential");
    let class = col(&shell, NavKind::Potentials, "Class");
    let n = steps(&shell);
    let m = failed(
        &mut shell,
        "table.edit",
        json!({"kind": "potentials", "row": key, "column": class}),
    );
    assert_eq!(m, "Class is read-only here: no record of this kind.");
    // A paste over the cell is invalid with the same reason and commits nothing.
    done(&mut shell, "table.cell", json!({"row": key, "column": class}));
    done(&mut shell, "table.paste", json!({"text": "control\n"}));
    assert_eq!(
        lines_with(&shell, "  cell ")
            .iter()
            .filter(|l| l.ends_with("invalid \"no record of this kind\""))
            .count(),
        1,
        "{:?}",
        lines_with(&shell, "  cell ")
    );
    failed(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "preview.cancel", json!({}));
    assert_eq!(steps(&shell), n, "no fields.set on the CP");
    // A potential with a definition still edits.
    let (k1, _) = column(&shell, NavKind::Potentials, "Potential")
        .into_iter()
        .find(|(_, t)| t == "24V")
        .expect("24V");
    done(
        &mut shell,
        "table.edit",
        json!({"kind": "potentials", "row": k1, "column": pot}),
    );
    done(
        &mut shell,
        "table.input",
        json!({"kind": "potentials", "text": "24V-9"}),
    );
    done(&mut shell, "table.commit", json!({"kind": "potentials"}));
    assert_eq!(steps(&shell), n + 1);
    assert_eq!(last(&shell).0, "fields.set");
    shell.shutdown();
}

/// A Type cell of the Potentials table that is no potential type is refused naming the types as
/// they are typed (`L+`, not `l_plus`), in en-GB and nl-NL.
#[test]
fn a_refused_potential_type_names_the_types_in_words() {
    let tmp = Tmp::new("ft1240");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "potentials", "on": true}),
    );
    let type_col = col(&shell, NavKind::Potentials, "Type");
    let row = shell
        .nav(NavKind::Potentials)
        .and_then(|n| n.table())
        .and_then(|t| {
            t.nodes
                .iter()
                .find(|n| n.table_row && n.kinds.first().is_some_and(|k| k == "potential_def"))
                .map(|n| n.key.clone())
        })
        .expect("a defined potential's row");
    let mut said = Vec::new();
    for lang in ["en", "nl"] {
        done(&mut shell, "view.language", json!({ "value": lang }));
        done(
            &mut shell,
            "table.cell",
            json!({"kind": "potentials", "row": row, "column": type_col}),
        );
        done(&mut shell, "table.edit", json!({}));
        done(&mut shell, "table.input", json!({"text": "XX"}));
        said.push(failed(&mut shell, "table.commit", json!({})));
        done(&mut shell, "ui.dismiss", json!({}));
    }
    assert_eq!(
        said,
        [
            "“XX” is not a potential type; type L1, L2, L3, L, N, PE, PEN, FE, L+, L-, M or signal.",
            "“XX” is geen potentiaaltype; typ L1, L2, L3, L, N, PE, PEN, FE, L+, L-, M of signal.",
        ]
    );
    shell.shutdown();
}

/// TB6: copying -X1031's 5 terminals writes the TSV with the header row, byte-equal to the expected text, and
/// pasting it back into the same rows changes nothing (no command, no preview); a header row is read as a header in
/// either language: rows copied in en-GB and pasted back in nl-NL change nothing, and copied in nl-NL and pasted back
/// in en-GB neither.
#[test]
fn copy_then_paste_back_changes_nothing_in_either_language() {
    let tmp = Tmp::new("paste-header");
    let mut shell = strips(&tmp, "x1031");
    let keys: Vec<String> = column(&shell, NavKind::Strips, "Strip")
        .into_iter()
        .filter(|(_, s)| s == "-X1031")
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys.len(), 5);
    for (copy_in, paste_in) in [("en", "en"), ("en", "nl"), ("nl", "en")] {
        done(&mut shell, "view.language", json!({ "value": copy_in }));
        mark(&mut shell, NavKind::Strips, &keys);
        done(&mut shell, "table.copy", json!({}));
        if copy_in == "en" {
            assert_eq!(shell.clipboard().text().unwrap(), EXPECTED_X1031);
        }
        done(&mut shell, "view.language", json!({ "value": paste_in }));
        done(
            &mut shell,
            "table.cell",
            json!({"kind": "strips", "row": keys[0]}),
        );
        let (n, calls, rev) = (steps(&shell), shell.session_calls(), shell.revision());
        done(&mut shell, "table.paste", json!({}));
        assert_eq!(steps(&shell), n, "{copy_in} to {paste_in}: nothing committed");
        assert_eq!(
            shell.session_calls().preview_with,
            calls.preview_with,
            "{copy_in} to {paste_in}: no command to preview"
        );
        assert_eq!(shell.revision(), rev);
        assert!(shell.property_grid().card().is_none());
    }
    assert!(
        shell
            .clipboard()
            .text()
            .unwrap()
            .starts_with("Klemmenstrook	Pos	Klem	")
    );
    shell.shutdown();
}

/// A header copied from the Fluid table in the other language is a header: with only Tube part on show beside the
/// key column, its Dutch header "Slangartikel" pasted alone in an en-GB window pastes no cell.
#[test]
fn a_fluid_table_header_in_the_other_language_is_a_header() {
    let tmp = Tmp::new("paste-fluid-header");
    let mut shell = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut shell, "navigator.show", json!({"kind": "fluid"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "fluid", "on": true}),
    );
    let table = shell
        .nav(NavKind::Fluid)
        .and_then(|n| n.table())
        .cloned()
        .expect("the tube table");
    let hide: Vec<String> = table
        .columns
        .iter()
        .filter(|c| c.key != "part" && !c.key_column)
        .map(|c| c.key.clone())
        .collect();
    done(
        &mut shell,
        "table.columns",
        json!({"kind": "fluid", "hide": hide}),
    );
    let row = table
        .nodes
        .iter()
        .find(|n| n.table_row)
        .expect("a tube row")
        .key
        .clone();
    done(
        &mut shell,
        "table.cell",
        json!({"kind": "fluid", "row": row, "column": "part"}),
    );
    let n = steps(&shell);
    done(
        &mut shell,
        "table.paste",
        json!({"kind": "fluid", "text": "Slangartikel\r\n"}),
    );
    assert!(
        shell.property_grid().card().is_none(),
        "the header row is no cell"
    );
    assert_eq!(steps(&shell), n);
    shell.shutdown();
}

/// A table cell of an enumerated field takes the words its refusal lists, in en-GB and nl-NL: Strips ▸
/// State "Not fitted" and "Reserve", stored as `not_fitted` and `spare`.
#[test]
fn a_table_cell_takes_the_words_of_an_enumerated_field() {
    let tmp = Tmp::new("enum-cell");
    let mut shell = strips(&tmp, "x1021");
    let state = col(&shell, NavKind::Strips, "State");
    let k5 = terminal(&shell, "5");
    let mut stored = Vec::new();
    for (lang, word) in [("en", "Not fitted"), ("nl", "Reserve")] {
        done(&mut shell, "view.language", json!({ "value": lang }));
        done(
            &mut shell,
            "table.cell",
            json!({"kind": "strips", "row": k5, "column": state}),
        );
        done(&mut shell, "table.edit", json!({}));
        done(&mut shell, "table.input", json!({"text": word}));
        done(&mut shell, "table.commit", json!({}));
        let (cmd, params) = last(&shell);
        stored.push((cmd, params["value"].clone()));
    }
    assert_eq!(
        stored,
        [
            ("fields.set".to_owned(), json!("not_fitted")),
            ("fields.set".to_owned(), json!("spare")),
        ]
    );
    shell.shutdown();
}

/// PLC ▸ State and Potentials ▸ Class take their words too ("Spare", "Analogue"), on the first row that edits
/// the column.
#[test]
fn plc_state_and_potential_class_cells_take_their_words() {
    let tmp = Tmp::new("enum-cell-2");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    let mut stored = Vec::new();
    for (kind, record, label, word) in [
        (NavKind::Plc, "channel", "State", "Spare"),
        (NavKind::Potentials, "potential_def", "Class", "Analogue"),
    ] {
        done(&mut shell, "navigator.show", json!({"kind": kind.word()}));
        done(
            &mut shell,
            "navigator.table",
            json!({"kind": kind.word(), "on": true}),
        );
        let column = col(&shell, kind, label);
        let row = shell
            .nav(kind)
            .and_then(|n| n.table())
            .and_then(|t| {
                t.nodes
                    .iter()
                    .find(|n| n.table_row && n.kinds.first().is_some_and(|k| k == record))
                    .map(|n| n.key.clone())
            })
            .unwrap_or_else(|| panic!("a {record} row"));
        done(
            &mut shell,
            "table.cell",
            json!({"kind": kind.word(), "row": row, "column": column}),
        );
        done(&mut shell, "table.edit", json!({}));
        done(&mut shell, "table.input", json!({"text": word}));
        done(&mut shell, "table.commit", json!({}));
        let (_, params) = last(&shell);
        stored.push(params["value"].clone());
    }
    assert_eq!(stored, [json!("spare"), json!("analogue")]);
    shell.shutdown();
}

/// `table.set` without `rows` sets the marked rows when any are marked, and takes a column's header label
/// as well as its key; while a cell is edited with more than one row marked the editor says that Ctrl+Enter sets them
/// all.
#[test]
fn table_set_sets_the_marked_rows_and_takes_the_header_label() {
    let tmp = Tmp::new("id1497-1");
    let mut shell = strips(&tmp, "x1021");
    let keys: Vec<String> = column(&shell, NavKind::Strips, "Terminal")
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let fn_col = col(&shell, NavKind::Strips, "Function text");
    let before: Vec<String> = keys
        .iter()
        .map(|k| shell.table_cell_text(NavKind::Strips, k, &fn_col))
        .collect();
    mark(&mut shell, NavKind::Strips, &keys[1..3]);
    let hint = |shell: &ShellModel| commit_all_hint(shell.nav(NavKind::Strips).unwrap());
    assert_eq!(hint(&shell), None, "no cell is edited");
    done(&mut shell, "table.cell", json!({"column": fn_col}));
    done(&mut shell, "table.input", json!({"text": "R"}));
    assert_eq!(
        hint(&shell).as_deref(),
        Some("Ctrl+Enter sets all 2 marked rows.")
    );
    done(&mut shell, "ui.dismiss", json!({}));
    done(
        &mut shell,
        "table.set",
        json!({"kind": "strips", "column": "Function text", "value": "Reserve"}),
    );
    let after: Vec<String> = keys
        .iter()
        .map(|k| shell.table_cell_text(NavKind::Strips, k, &fn_col))
        .collect();
    for (i, (b, a)) in before.iter().zip(&after).enumerate() {
        if i == 1 || i == 2 {
            assert_eq!(a, "Reserve", "row {i}, marked");
        } else {
            assert_eq!(a, b, "row {i}, not marked");
        }
    }
    shell.shutdown();
}

/// A header label heads one column of its table, in either language: `table.set`, the columns menu and a table read back
/// name a column by it (the Connections table headed both ends' connection points "CP").
#[test]
fn a_header_label_names_one_column_of_a_table() {
    let tmp = Tmp::new("c53-fx4");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    for language in ["en", "nl"] {
        done(&mut shell, "view.language", json!({"value": language}));
        for kind in NavKind::ALL {
            done(&mut shell, "navigator.show", json!({"kind": kind.word()}));
            shell.dispatch("navigator.table", &json!({"kind": kind.word(), "on": true}));
            // A navigator without a table (the pictures' previews) has no heads.
            let Some(table) = shell.nav(kind).and_then(|n| n.table()).cloned() else {
                continue;
            };
            let mut heads = std::collections::BTreeSet::new();
            for c in &table.columns {
                assert!(
                    heads.insert(c.label.to_lowercase()),
                    "{}, {language}: two columns {}",
                    kind.word(),
                    c.label
                );
            }
        }
    }
    shell.shutdown();
}

/// A person filters and sorts what they see: in a Dutch window a filter by a Dutch cell word finds its rows, and a
/// sort by a column orders the rows by the Dutch words shown (the Pages table's Generated, "ja" before "nee", where
/// the English "no" comes before "yes").
#[test]
fn a_dutch_window_filters_and_sorts_by_the_words_shown() {
    let tmp = Tmp::new("nav-dutch-words");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "view.language", json!({"value": "nl"}));
    done(&mut shell, "navigator.table", json!({"kind": "pages"}));
    let generated = col(&shell, NavKind::Pages, "Gegenereerd");
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "pages", "text": "ja"}),
    );
    let found = texts(&shell, NavKind::Pages, "Gegenereerd");
    assert!(!found.is_empty(), "the generated pages");
    assert!(found.iter().all(|t| t == "ja"), "{found:?}");
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "pages", "text": ""}),
    );
    done(
        &mut shell,
        "navigator.sort",
        json!({"kind": "pages", "by": generated}),
    );
    let shown = texts(&shell, NavKind::Pages, "Gegenereerd");
    let mut sorted = shown.clone();
    sorted.sort();
    assert_eq!(shown, sorted, "by the Dutch words");
    assert_eq!(shown.first().map(String::as_str), Some("ja"), "{shown:?}");
    shell.shutdown();
}
