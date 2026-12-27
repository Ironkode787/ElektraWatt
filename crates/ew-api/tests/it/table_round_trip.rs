// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Over the sample in `ew-api`: the round trip's session calls (`table_export`, `table_import`,
//! `apply_table_import`), where the undo step and the reader's bounds can be seen.

use ew_api::import::Said;
use ew_api::output::{
    CellOutcome, CsvOptions, ImportTableOptions, Preset, TableCell, TableError, TableImportError, table_csv,
};
use ew_api::{Origin, Submit};

/// The key of -X1021's table and the table, in a fresh session over the sample.
fn x1021() -> (ew_api::Session, String, ew_api::output::Table) {
    let session = crate::common::sample();
    let key = session.navigator_table_key("strips", Some("-X1021")).unwrap();
    let table = session.table_export(&key).unwrap();
    (session, key, table)
}

/// The texts of column `key` of `table`, row by row.
fn column(table: &ew_api::output::Table, key: &str) -> Vec<String> {
    let c = table.columns.iter().position(|c| c.key == key).unwrap();
    table.rows.iter().map(|r| r.cells[c].text().to_owned()).collect()
}

/// FR-EXP-004: five Function text cells changed in an `excel-en` CSV preview as five applied cells,
/// compile to one `fields.set_many`, change exactly those five labels when applied, and one undo restores the table.
#[test]
fn a_round_trip_applies_in_one_undo_step() {
    let (mut session, key, table) = x1021();
    // The strip's eight terminals, among the rows of what their parts bring (end brackets, the end plate).
    let terminals: Vec<usize> = column(&table, "terminal")
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.is_empty())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(terminals.len(), 8);
    let first_five = &terminals[..5];
    let editable: Vec<&str> = table
        .columns
        .iter()
        .filter(|c| c.editable)
        .map(|c| c.key.as_str())
        .collect();
    assert_eq!(editable, ["terminal", "label", "state"]);
    let mut file = table.clone();
    let label = file.columns.iter().position(|c| c.key == "label").unwrap();
    for (n, i) in first_five.iter().enumerate() {
        file.rows[*i].cells[label] = TableCell::Text(format!("Valve {}", n + 1));
    }
    let csv = table_csv(&file, &CsvOptions::preset(Preset::ExcelEn));
    let options = ImportTableOptions {
        table: Some(key.clone()),
        ..ImportTableOptions::default()
    };
    let import = session.table_import(csv.as_bytes(), &options).unwrap();
    assert!(!import.three_way);
    let counts = import.counts();
    assert_eq!(
        (counts.changed, counts.kept, counts.conflicts, counts.refused),
        (5, 0, 0, 0)
    );
    assert!(
        import
            .cells
            .iter()
            .all(|c| c.outcome == CellOutcome::Applied && c.column == "label")
    );
    assert_eq!(
        import.command.as_ref().map(|c| c.name.as_str()),
        Some("fields.set_many")
    );
    let before = session.world().rev.0;
    session
        .apply_table_import(&import, Submit::from(Origin::Gui))
        .unwrap()
        .expect("a receipt");
    assert_eq!(session.world().rev.0, before + 1, "one transaction");
    let applied = session.table_export(&key).unwrap();
    let mut want = column(&table, "label");
    for (n, i) in first_five.iter().enumerate() {
        want[*i] = format!("Valve {}", n + 1);
    }
    assert_eq!(column(&applied, "label"), want);
    assert_eq!(column(&applied, "terminal"), column(&table, "terminal"));
    // The import read against an older revision is refused once the project moved.
    assert_eq!(
        session
            .apply_table_import(&import, Submit::from(Origin::Gui))
            .unwrap_err()
            .to_string(),
        "the project changed since the file was read: import the file again"
    );
    session.undo(&Origin::Gui).unwrap();
    assert_eq!(
        session.table_export(&key).unwrap(),
        table,
        "one undo step restores the table"
    );
}

/// A file with a title above its header reads, and what it says of a row names the line the row stands on in the file.
#[test]
fn a_round_trip_reads_below_a_title_and_names_the_files_line() {
    let (session, key, table) = x1021();
    let i = column(&table, "terminal")
        .iter()
        .position(|t| !t.is_empty())
        .unwrap();
    let label = table.columns.iter().position(|c| c.key == "label").unwrap();
    let mut file = table.clone();
    file.rows[i].cells[label] = TableCell::Text("Valve 1".to_owned());
    let mut again = file.rows[i].clone();
    again.cells[label] = TableCell::Text("Valve 2".to_owned());
    file.rows.push(again);
    let csv = table_csv(&file, &CsvOptions::preset(Preset::ExcelEn));
    let titled = format!("Terminal list\n\n{}", csv.trim_start_matches('\u{feff}'));
    let options = ImportTableOptions {
        table: Some(key),
        ..ImportTableOptions::default()
    };
    let import = session.table_import(titled.as_bytes(), &options).unwrap();
    let refused: Vec<String> = (import.cells.iter())
        .filter(|c| c.outcome == CellOutcome::Refused)
        .map(|c| c.reason.as_ref().unwrap().english())
        .collect();
    // The title is line 1, the header line 3 and the first row line 4.
    assert_eq!(refused, [format!("same record as row {}", i + 4)]);
    assert_eq!(import.counts().changed, 1);
}

/// The fluid navigator's table (its rows the tube rows of its tree) comes back: a length changed in the file is the
/// tube's length, as the tube table reads it.
#[test]
fn the_fluid_navigators_table_round_trips() {
    let mut session = crate::common::sample();
    let key = session.navigator_table_key("fluid", None).unwrap();
    let table = session.table_export(&key).unwrap();
    let tag = column(&table, "tag")[0].clone();
    let mut file = table.clone();
    let length = file.columns.iter().position(|c| c.key == "length").unwrap();
    file.rows[0].cells[length] = TableCell::Text("1234".to_owned());
    let csv = table_csv(&file, &CsvOptions::preset(Preset::ExcelEn));
    let options = ImportTableOptions {
        table: Some(key),
        ..ImportTableOptions::default()
    };
    let import = session.table_import(csv.as_bytes(), &options).unwrap();
    session
        .apply_table_import(&import, Submit::from(Origin::Gui))
        .unwrap()
        .expect("a receipt");
    let tubes = session.table_export("nav:tubes").unwrap();
    let at = column(&tubes, "tag").iter().position(|t| *t == tag).unwrap();
    assert_eq!(column(&tubes, "length")[at], "1.234 m");
}

/// The refusals of a round trip as whole texts; a file over the reader's limit is refused unread.
#[test]
fn the_round_trip_refuses_in_words() {
    let (session, key, table) = x1021();
    let csv = table_csv(&table, &CsvOptions::preset(Preset::ExcelEn));
    let refusal = |bytes: &[u8], table: Option<&str>| {
        let options = ImportTableOptions {
            table: table.map(str::to_owned),
            ..ImportTableOptions::default()
        };
        session
            .table_import(bytes, &options)
            .unwrap_err()
            .said_by_default()
    };
    assert_eq!(
        refusal(csv.as_bytes(), None),
        "a CSV names no table. Give `--table <key>`."
    );
    assert_eq!(
        refusal(csv.as_bytes(), Some("sql")),
        "an `ew sql` result is never imported. Import a table that `ew export table` or `ew export report` wrote."
    );
    let unknown = refusal(csv.as_bytes(), Some("nav:messages"));
    assert!(
        unknown.starts_with("unknown navigator `messages` (the table navigators are: pages, "),
        "{unknown}"
    );
    let golden = table_csv(&table, &CsvOptions::preset(Preset::Ew));
    assert_eq!(
        refusal(golden.as_bytes(), Some(&key)),
        "the file has no `id` column, by which its rows are matched. Export the table as XLSX, or as CSV with \
         `--preset excel-nl`, `excel-en` or `rfc4180`, and keep the column."
    );
    let limit = ew_api::catalog::table_limits().max_input_bytes;
    let huge = vec![b'a'; usize::try_from(limit).unwrap() + 1];
    assert_eq!(
        session
            .table_import(&huge, &ImportTableOptions::default())
            .unwrap_err(),
        TableImportError::Read(ew_interop_api::ImportError::limit(
            ew_interop_api::LimitWhat::InputSize,
            limit
        ))
    );
    assert_eq!(
        refusal(&huge, Some(&key)),
        format!(
            "the file cannot be read: input exceeds the input size limit of {}",
            ew_l10n::render::size_words("en-GB", limit)
        )
    );
    assert_eq!(
        session
            .navigator_table_key("devices", Some("-X1021"))
            .unwrap_err()
            .to_string(),
        "`--strip` applies to `export table strips`"
    );
    assert_eq!(
        session.navigator_table_key("strips", Some("-X9")).unwrap_err(),
        TableError::UnknownStrip(
            "-X9".to_owned(),
            vec![
                "-X1011".to_owned(),
                "-X1021".to_owned(),
                "-X1031".to_owned(),
                "-X1041".to_owned()
            ]
        )
    );
    assert_eq!(
        session
            .navigator_table_key("strips", Some("-X9"))
            .unwrap_err()
            .to_string(),
        "no terminal strip `-X9` (the strips are: -X1011, -X1021, -X1031, -X1041)"
    );
}

/// A read that panics under `guard_table_read`, after it read the file against
/// the project, is S2 whole with the file's name, and the session's model is unchanged; a refusal keeps its own text.
#[test]
fn a_panicking_read_gives_s2_and_changes_nothing() {
    let (session, key, table) = x1021();
    let model = session.world().model.clone();
    let csv = table_csv(&table, &CsvOptions::preset(Preset::ExcelEn));
    let options = ImportTableOptions {
        table: Some(key),
        ..ImportTableOptions::default()
    };
    let e = ew_api::output::guard_table_read::<()>("x1021.csv", || {
        session.table_import(csv.as_bytes(), &options)?;
        panic!("a read that panics")
    })
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "The importer stopped on an internal error while reading x1021.csv. Nothing was imported."
    );
    let e = ew_api::output::guard_table_read("x1021.csv", || {
        session.table_import(csv.as_bytes(), &ImportTableOptions::default())
    })
    .unwrap_err();
    assert_eq!(e, TableImportError::CsvNoTable);
    assert!(session.world().model.content_eq(&model), "the model changed");
}

/// A location renamed in the file as its cell shows it, sign and all, is that name in the project.
#[test]
fn a_designation_in_a_file_is_read_without_its_sign() {
    let mut session = crate::common::sample();
    let key = session.navigator_table_key("structure", None).unwrap();
    let mut file = session.table_export(&key).unwrap();
    let c = (file.columns.iter())
        .position(|c| c.key == "designation")
        .unwrap();
    let row = (file.rows.iter())
        .position(|r| r.cells[c].text() == "+FLD")
        .unwrap();
    file.rows[row].cells[c] = TableCell::Text("+FLE".to_owned());
    let csv = table_csv(&file, &CsvOptions::preset(Preset::ExcelEn));
    let options = ImportTableOptions {
        table: Some(key.clone()),
        ..ImportTableOptions::default()
    };
    let import = session.table_import(csv.as_bytes(), &options).unwrap();
    session
        .apply_table_import(&import, Submit::from(Origin::Gui))
        .unwrap();
    let now = column(&session.table_export(&key).unwrap(), "designation");
    assert!(now.iter().any(|d| d == "+FLE"), "{now:?}");
}
