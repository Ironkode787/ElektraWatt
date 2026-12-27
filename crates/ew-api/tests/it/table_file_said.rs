// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the one reader of table files says of a file beside its rows, as each import of a table passes it on: the rows
//! above the column names, which are not read, and each cell that holds a spreadsheet's error, which makes no name, type
//! or number.

use crate::common;

use ew_api::Session;
use ew_api::catalog::ImportInput;
use ew_api::eplan;
use ew_api::import::Say;
use ew_api::output::{ImportTableOptions, Preset, table_csv};
use ew_api::plc_exchange::PlcOptions;
use ew_api::zip::{Method, ZipLimits, read as unzip, write as zip};

/// The findings in the words of `lang`.
fn words(said: &[Say], lang: &str) -> Vec<String> {
    said.iter().map(|s| ew_api::import::said(s, lang)).collect()
}

/// A workbook of one sheet with `rows`; a cell that reads `#N/A` is the spreadsheet's error.
fn workbook(sheet: &str, rows: &[&[&str]]) -> Vec<u8> {
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| r.iter().map(|c| (*c).to_owned()).collect())
        .collect();
    let date = ew_reports::xlsx::DateTime {
        year: 2026,
        month: 1,
        day: 2,
        hour: 0,
        minute: 0,
        second: 0,
    };
    let book = ew_reports::xlsx::plain_xlsx(sheet, &rows, 16, date).expect("a workbook");
    erred(&book, "#N/A")
}

/// The workbook `bytes` with each cell of its first sheet that reads `text` made the error `#N/A`.
fn erred(bytes: &[u8], text: &str) -> Vec<u8> {
    let mut parts = unzip(bytes, &ZipLimits::default()).expect("the workbook's parts");
    let sheet = (parts.iter_mut())
        .find(|e| e.name == "xl/worksheets/sheet1.xml")
        .expect("the sheet");
    let mut xml = String::from_utf8(sheet.data.clone()).expect("UTF-8");
    let mark = format!(">{text}</t>");
    while let Some(at) = xml.find(&mark) {
        let start = xml[..at].rfind("<c ").expect("the cell's start");
        let end = at + xml[at..].find("</c>").expect("the cell's end") + "</c>".len();
        let reference = xml[start..].split('"').nth(1).expect("its reference").to_owned();
        xml.replace_range(
            start..end,
            &format!("<c r=\"{reference}\" t=\"e\"><v>#N/A</v></c>"),
        );
    }
    sheet.data = xml.into_bytes();
    let entries: Vec<(&str, Method, &[u8])> = (parts.iter())
        .map(|e| (e.name.as_str(), Method::Deflated, e.data.as_slice()))
        .collect();
    zip(&entries).expect("the workbook")
}

/// The sample's connections as `excel-en` CSV, with the options that read them back.
fn connections(s: &Session) -> (String, ImportTableOptions) {
    let key = s.navigator_table_key("connections", None).expect("the key");
    let table = s.table_export_csv(&key, Preset::ExcelEn).expect("the table");
    let csv = table_csv(&table, &ew_api::output::CsvOptions::preset(Preset::ExcelEn));
    let options = ImportTableOptions {
        table: Some(key),
        ..ImportTableOptions::default()
    };
    (csv, options)
}

fn report(bytes: &[u8]) -> ew_api::import::ImportBatch {
    let map = eplan::report_presets()
        .remove("terminals-en")
        .expect("a shipped preset");
    let input = ImportInput::new("terminals.xlsx", bytes.to_vec()).expect("an input");
    eplan::report_batch(&input, &map, "terminals-en").expect("the report")
}

fn report_said(batch: &ew_api::import::ImportBatch, lang: &str) -> Vec<String> {
    (batch.report.entries.iter())
        .filter(|e| e.say.kind.starts_with("table-"))
        .map(|e| ew_api::import::said(&e.say, lang))
        .collect()
}

#[test]
fn an_import_of_a_table_says_how_many_rows_above_the_column_names_it_did_not_read() {
    let s = common::sample();
    // The row of column names, sorted down among the data.
    let list = b"CV-V-40;DO\nCV-V-41;DO\nCV-V-42;DO\nTag;Signal type\nCV-V-43;DO\n";
    let read = s.instrument_list(None, "list.csv", list).expect("the list");
    assert_eq!(read.apply.rows.len(), 1);
    assert_eq!(
        words(&read.said, "en-GB"),
        ["3 rows above the column names were not read."]
    );
    assert_eq!(
        words(&read.said, "nl-NL"),
        ["3 rijen boven de kolomnamen zijn niet gelezen."]
    );

    let one = ["1 row above the column names was not read."];
    let batch = report(&workbook(
        "Terminals",
        &[&["Project"], &["Terminal strip", "Terminal"], &["-X1", "1"]],
    ));
    assert_eq!(report_said(&batch, "en-GB"), one);

    let (csv, options) = connections(&s);
    let titled = format!("Connections\n{}", csv.trim_start_matches('\u{feff}'));
    let import = s.table_import(titled.as_bytes(), &options).expect("the file");
    assert_eq!(words(&import.said, "en-GB"), one);
    assert!(import.command.is_none(), "{:?}", import.cells);

    let tags = workbook(
        ew_plc::tia::SHEET,
        &[
            &["Tags of hall 1"],
            &["Name", "Path", "Data Type", "Logical Address"],
            &["Start", "Default tag table", "Bool", "%I0.0"],
        ],
    );
    let import = s
        .plc_import("plc.xlsx", &tags, &PlcOptions::default())
        .expect("the tags");
    assert_eq!(words(&import.said, "en-GB"), one);
}

#[test]
fn a_spreadsheet_error_makes_no_name_type_or_value_and_is_said_with_its_row_and_column() {
    let s = common::sample();
    let said_of = |column: &str, row: u32| {
        format!("Row {row}, column “{column}”: the cell contains the error #N/A and is not read.")
    };

    let list = workbook(
        "List",
        &[&["Tag", "Signal type", "Description"], &["CV-V-40", "DO", "#N/A"]],
    );
    let read = s.instrument_list(None, "list.xlsx", &list).expect("the list");
    assert_eq!(read.apply.rows[0].description, "");
    assert_eq!(words(&read.said, "en-GB"), [said_of("Description", 2)]);
    assert_eq!(
        words(&read.said, "nl-NL"),
        ["Rij 2, kolom “Description”: de cel bevat de fout #N/A en is niet gelezen."]
    );

    let batch = report(&workbook(
        "Terminals",
        &[&["Terminal strip", "Terminal"], &["#N/A", "1"], &["-X1", "2"]],
    ));
    assert_eq!(report_said(&batch, "en-GB"), [said_of("Terminal strip", 2)]);
    let records = format!("{:?}", batch.records);
    assert!(!records.contains("#N/A"), "{records}");

    let tags = workbook(
        ew_plc::tia::SHEET,
        &[
            &["Name", "Path", "Data Type", "Logical Address"],
            &["Start", "Default tag table", "#N/A", "%I0.0"],
        ],
    );
    let import = s
        .plc_import("plc.xlsx", &tags, &PlcOptions::default())
        .expect("the tags");
    assert_eq!(words(&import.said, "en-GB"), [said_of("Data Type", 2)]);
    let plan = format!("{:?}", import.plan);
    assert!(!plan.contains("#N/A"), "{plan}");

    // A round trip keeps the project's value where the file's cell is an error.
    let key = s.navigator_table_key("connections", None).expect("the key");
    let table = s.table_export(&key).expect("the table");
    let meta = ew_api::output::with_base_digest(&s.workbook_meta(None), std::slice::from_ref(&table));
    let book = ew_api::output::xlsx(std::slice::from_ref(&table), &meta).expect("the workbook");
    let options = ImportTableOptions::default();
    let same = s.table_import(&book, &options).expect("the file");
    assert!(same.cells.is_empty() && same.said.is_empty(), "{:?}", same.cells);
    let import = s.table_import(&erred(&book, "0.75"), &options).expect("the file");
    assert!(
        import.command.is_none() && import.cells.is_empty(),
        "{:?}",
        import.cells
    );
    assert!(!import.said.is_empty());
    assert!(
        words(&import.said, "en-GB")
            .iter()
            .all(|w| w.contains("the cell contains the error #N/A")),
        "{:?}",
        import.said
    );
}

/// A report lists a limited number of findings: a column full of errors that no member reads leaves a dropped row
/// among them.
#[test]
fn a_column_full_of_errors_leaves_a_dropped_row_among_the_findings() {
    let numbers: Vec<String> = (1..=1_100).map(|n| n.to_string()).collect();
    let mut rows: Vec<Vec<&str>> = vec![vec!["Terminal strip", "Terminal", "Stock"]];
    rows.extend(numbers.iter().map(|n| vec!["-X1", n.as_str(), "#N/A"]));
    rows.push(vec!["", "7", "#N/A"]);
    let rows: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    let batch = report(&workbook("Terminals", &rows));
    let dropped = (batch.report.entries.iter())
        .find(|e| e.severity == ew_api::catalog::Severity::Error)
        .expect("the dropped row's finding");
    assert_eq!(dropped.location.as_ref().and_then(|l| l.line), Some(1_102));
    assert!(!report_said(&batch, "en-GB").is_empty());
}
