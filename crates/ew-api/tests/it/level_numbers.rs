// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A level is named by the number the strip gives it (doc 08 §6.3 "How a level and a clamp are named"): the terminal
//! diagram, a wire end and the Terminal strips table name each level of a terminal of two levels alike. The terminal
//! comes from a connection list as EPLAN writes it, whose levels keep the terminal's own number (-X1:5 twice).

use ew_api::catalog::ImportInput;
use ew_api::eplan;
use ew_api::output::{NavKind, NavRole, RowExport, row_export};
use ew_api::{Session, SessionOptions};
use ew_schema::ReportKind;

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
