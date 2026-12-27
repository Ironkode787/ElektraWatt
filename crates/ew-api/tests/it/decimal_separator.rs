// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `settings.formatting.decimal_separator` reaches the rendering of decimals in the printed tables of the
//! generated pages (`ew_reports::render`, neutral language), on the sample project: `point` and a project that sets
//! nothing print the point, `comma` prints the comma.

use crate::common;

use ew_api::output::{
    CellOutcome, CsvOptions, ImportTableOptions, ListFormat, PageTableOf, Preset, RowExport, RowsFormat,
    RowsOutput, Table, TableCell, list_output, row_output, table_csv,
};
use ew_api::output::{NavKind, RowValue};
use ew_api::zip::{Method, ZipLimits, read as unzip, write as zip};
use ew_api::{Origin, Session, Submit};
use ew_derive::PageOrder;
use ew_schema::DecimalSeparator;

/// Every printed cell of every generated page's table, in page order.
fn table_cells(s: &Session) -> Vec<String> {
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let mut cells = Vec::new();
    for e in &order.entries {
        if let Some(table) = q.get::<PageTableOf>(e.page).as_ref() {
            cells.extend(table.rows.iter().flat_map(|r| r.cells.iter().cloned()));
        }
    }
    cells
}

fn with_separator(separator: Option<DecimalSeparator>) -> Vec<String> {
    let (mut project, records, lib) = common::sample_records();
    project.settings.formatting.decimal_separator = separator;
    table_cells(&common::session_of(project, records, lib))
}

#[test]
fn the_project_decimal_separator_prints_in_the_tables_of_the_generated_pages() {
    let point = with_separator(Some(DecimalSeparator::Point));
    let none = with_separator(None);
    let comma = with_separator(Some(DecimalSeparator::Comma));
    // The wire list prints the cross-sections "0.75" and "2.5" under mm², the parts list the lengths "0.94" and "0.47"
    // (metres of the plate's rails and duct).
    for printed in ["0.75", "2.5", "0.94", "0.47"] {
        assert!(
            point.iter().any(|c| c == printed),
            "{printed} in the point output"
        );
        assert!(
            !comma.iter().any(|c| c == printed),
            "{printed} in the comma output"
        );
    }
    assert_eq!(point, none, "no setting prints as `point` does");
    // Only the decimals differ: the same cells, each equal or equal after the separator (a strip's heading in the
    // assembly list holds two measured lengths); a twin ferrule's partner after " · " is a wire number and keeps its
    // point ("twin 2,5, blue collar · 101.5"), as does a wire that joins a clamp on site ("ferrule 2,5, blue collar · 102.8 joins it on
    // site", in a project with a field wire).
    assert_eq!(comma.len(), point.len());
    let differing: Vec<(&String, &String)> = point.iter().zip(&comma).filter(|(a, b)| a != b).collect();
    assert!(!differing.is_empty());
    for (a, b) in differing {
        let named = a.starts_with("twin ") || a.ends_with(" joins it on site");
        let (size, partner) = match a.split_once(" · ").filter(|_| named) {
            Some((s, p)) => (s, Some(p)),
            None => (a.as_str(), None),
        };
        let want = match partner {
            Some(p) => format!("{} · {p}", size.replace('.', ",")),
            None => size.replace('.', ","),
        };
        assert_eq!(&want, b);
    }
}

/// The hole table's heading names its surface's size with the project's decimal sign, as its rows' numbers: a door
/// half a millimetre wider prints "600,5 × 800 mm" with the comma.
#[test]
fn the_hole_table_heading_takes_the_decimal_sign() {
    let (mut project, mut records, lib) = common::sample_records();
    project.settings.formatting.decimal_separator = Some(DecimalSeparator::Comma);
    for r in &mut records {
        if let ew_schema::Record::MountingSurface(m) = r
            && m.kind == ew_schema::SurfaceKind::Door
        {
            let right = m.usable.iter().map(|p| p.x.0).max().unwrap_or_default();
            for p in &mut m.usable {
                if p.x.0 == right {
                    p.x.0 += 500_000;
                }
            }
        }
    }
    let cells = table_cells(&common::session_of(project, records, lib));
    assert!(cells.iter().any(|c| c.contains("600,5 × 800 mm")), "{cells:#?}");
}

/// Every list of the sample as a CSV in `preset`: the parts list, the cables, the wires, the terminal diagrams and each
/// report block's rows, by both writers of a list.
fn csv_files(s: &Session, preset: Preset) -> Vec<String> {
    let q = s.query();
    let mut what: Vec<(RowExport, Option<String>)> = vec![
        (RowExport::Bom(ew_api::BomMode::Component), None),
        (RowExport::Cables, None),
        (RowExport::Wires, None),
        (RowExport::Terminals { strip: None }, None),
    ];
    what.extend(
        q.report_blocks()
            .ids()
            .map(|b| (RowExport::Report, Some(b.to_string()))),
    );
    let options = CsvOptions::preset(preset);
    what.iter()
        .flat_map(|(what, block)| {
            let block = block.as_deref();
            [
                row_output(&q, what, block, &RowsFormat::Csv(options)).map(|f| f.output),
                list_output(&q, what, block, &ListFormat::Csv(options)).map(|f| f.output),
            ]
        })
        .filter_map(|output| match output {
            Ok(RowsOutput::Csv(text)) => Some(text),
            _ => None,
        })
        .collect()
}

/// A CSV's decimal mark is its preset's in any project: a program's file (`ew`, `rfc4180`) and `excel-en` have a
/// point, `excel-nl` a comma between its semicolons.
#[test]
fn a_csv_takes_its_decimal_mark_from_its_preset() {
    let session = |separator| {
        let (mut project, records, lib) = common::sample_records();
        project.settings.formatting.decimal_separator = Some(separator);
        common::session_of(project, records, lib)
    };
    let (point, comma) = (session(DecimalSeparator::Point), session(DecimalSeparator::Comma));
    for preset in Preset::ALL {
        let files = csv_files(&comma, preset);
        assert_eq!(files, csv_files(&point, preset), "{preset:?}");
        // A cross-section alone in its field (a part number holds a point in every file).
        let marked = |size: &str| files.iter().any(|f| f.contains(size));
        let (mark, other) = if preset == Preset::ExcelNl {
            (";0,75;", ";0.75;")
        } else {
            (",0.75,", ",\"0,75\",")
        };
        assert!(marked(mark), "{preset:?}: no {mark}");
        assert!(!marked(other), "{preset:?}: {other}");
    }
}

/// Every cell of navigator `kind`'s table as the window renders it, in English.
fn window_cells(s: &Session, kind: NavKind) -> Vec<String> {
    let table = s.navigator_texts(kind).render(ew_api::Text::english);
    table.nodes.iter().flat_map(|n| n.cells.iter().cloned()).collect()
}

/// The tables of the window, which Ctrl+C copies, write a project's numbers as its pages do: a Dutch project that sets
/// no separator writes a comma, though the window is English; the table a file is made of keeps the point.
#[test]
fn a_table_of_the_window_takes_the_project_s_decimal_mark() {
    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    let english = window_cells(&s, NavKind::Connections);
    assert!(english.iter().any(|c| c == "0.75"), "{english:?}");
    common::run_cmd(
        &mut s,
        "project.settings.set",
        serde_json::json!({"member": "languages", "value": {"source": "nl-NL"}}),
    );
    let dutch = window_cells(&s, NavKind::Connections);
    assert!(dutch.iter().any(|c| c == "0,75"), "{dutch:?}");
    assert!(!dutch.iter().any(|c| c == "0.75"), "{dutch:?}");
    let file = s.table_export_csv("nav:connections", Preset::ExcelEn).unwrap();
    let mut cells = file.rows.iter().flat_map(|r| &r.cells);
    assert!(
        cells.any(|c| c.text() == "0.75"),
        "an English spreadsheet's file has a point"
    );
}

/// Every text of the Properties of `record`.
fn property_texts(s: &Session, record: ew_ids::Uuid) -> Vec<String> {
    let sheet = s.property_sheet(&[record]);
    (sheet.sections.iter().flat_map(|section| &section.rows))
        .filter_map(|r| match &r.value {
            RowValue::One { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A comma project's Properties show its numbers with a comma, a wire's cross-section as a device's technical value,
/// and take them back as they stand.
#[test]
fn properties_show_the_project_s_decimal_mark() {
    let (mut project, records, lib) = common::sample_records();
    project.settings.formatting.decimal_separator = Some(DecimalSeparator::Comma);
    let mut s = common::session_of(project, records, lib);
    let breaker = s.resolve_reference("tag:-101F1").expect("-101F1");
    let wire = (s.navigator_table(NavKind::Connections).nodes.iter())
        .find(|n| n.table_row && n.label == "101.15")
        .map(|n| n.records[0])
        .expect("101.15");
    let params = |value: &str| {
        serde_json::json!({"kind": "device", "targets": [breaker], "path": "tech_data",
            "value": [{"key": "rated_current", "value": {"value": value, "unit": "A"}}]})
    };
    common::run_cmd(&mut s, "fields.set", params("0.5"));
    let device = property_texts(&s, breaker);
    assert!(device.iter().any(|t| t == "0,5 A"), "{device:?}");
    let size = property_texts(&s, wire);
    assert!(size.iter().any(|t| t == "0,75 mm²"), "{size:?}");
}

/// Every text the pages of the sample print, in a project with `separator`, a marker on every wire, a breaker's
/// rated current of 0.5 A and ducts 37.5 mm wide.
fn printed_texts(separator: DecimalSeparator) -> Vec<String> {
    let (mut project, mut records, lib) = common::sample_records();
    project.settings.formatting.decimal_separator = Some(separator);
    for r in &mut records {
        match r {
            ew_schema::Record::Connection(c) => c.overrides.show_marker = true,
            ew_schema::Record::Carrier(c) => {
                if let ew_schema::CarrierParams::Duct(d) = &mut c.params {
                    d.width = ew_units::Nm(37_500_000);
                }
            }
            _ => {}
        }
    }
    let mut s = common::session_of(project, records, lib);
    let breaker = s.resolve_reference("tag:-101F1").expect("-101F1");
    let params = serde_json::json!({"kind": "device", "targets": [breaker], "path": "tech_data",
        "value": [{"key": "rated_current", "value": {"value": "0.5", "unit": "A"}}]});
    common::run_cmd(&mut s, "fields.set", params);
    let q = s.query();
    let mut runs = Vec::new();
    for entry in &q.get::<PageOrder>(()).entries {
        for (_, list) in &ew_api::output::page_scene(&q, entry).layers {
            crate::cylinder_sensors::glyph_runs(&list.items, &[], None, &mut runs);
        }
    }
    runs.into_iter().map(|(_, words, _)| words).collect()
}

/// The pages of a comma project write its numbers with a comma, as its lists do: a wire's marker, a device's technical
/// data and a duct's size on the panel page.
#[test]
fn the_pages_write_the_project_s_decimal_mark() {
    let point = printed_texts(DecimalSeparator::Point);
    let comma = printed_texts(DecimalSeparator::Comma);
    // A word of a text, so that a cable's type (`4G0.75`) is not read as the cross-section.
    let says = |t: &str, number: &str| {
        t.split_whitespace()
            .any(|w| w == number || (number.ends_with('\u{d7}') && w.starts_with(number)))
    };
    // The breaker's characteristic and rated current print as one word, `C0.5`.
    for number in ["0.75", "C0.5", "37.5\u{d7}"] {
        assert!(point.iter().any(|t| says(t, number)), "{number} on a page");
        let written: Vec<&String> = comma.iter().filter(|t| says(t, number)).collect();
        assert!(written.is_empty(), "{number}: {written:?}");
        let with_comma = number.replace('.', ",");
        assert!(comma.iter().any(|t| says(t, &with_comma)), "{with_comma}");
    }
}

/// The Connections of a comma project go out through `excel-nl` with commas and read back unchanged, and a
/// cross-section changed there with a comma is applied.
#[test]
fn the_connections_round_trip_through_excel_nl_in_a_comma_project() {
    let (mut project, records, lib) = common::sample_records();
    project.settings.formatting.decimal_separator = Some(DecimalSeparator::Comma);
    let s = common::session_of(project, records, lib);
    let key = s.navigator_table_key("connections", None).expect("the key");
    let table = s.table_export_csv(&key, Preset::ExcelNl).expect("the table");
    let csv = table_csv(&table, &CsvOptions::preset(Preset::ExcelNl));
    assert!(csv.contains(";0,75;"), "{csv}");
    let options = ImportTableOptions {
        table: Some(key),
        ..ImportTableOptions::default()
    };
    let same = s
        .table_import(csv.as_bytes(), &options)
        .expect("the file reads back");
    assert!(same.command.is_none(), "{:?}", same.cells);
    let changed = csv.replacen(";0,75;", ";1,5;", 1);
    let import = s
        .table_import(changed.as_bytes(), &options)
        .expect("the file reads back");
    let outcomes: Vec<_> = import.cells.iter().map(|c| c.outcome).collect();
    assert_eq!(outcomes, [CellOutcome::Applied], "{:?}", import.cells);
    assert!(import.command.is_some());
}

/// The sample with `language` as its language and `separator` as its decimal separator.
fn sample_in(language: &str, separator: Option<DecimalSeparator>) -> Session {
    let (mut project, records, lib) = common::sample_records();
    project.settings.formatting.decimal_separator = separator;
    project.languages.as_mut().expect("the sample's languages").source = language.parse().expect("a tag");
    common::session_of(project, records, lib)
}

/// The workbook of `table`, as Export table… writes it.
fn workbook(s: &Session, table: &Table) -> Vec<u8> {
    let tables = std::slice::from_ref(table);
    let meta = ew_api::output::with_base_digest(&s.workbook_meta(None), tables);
    ew_api::output::xlsx(tables, &meta).expect("the workbook")
}

/// The workbook `bytes` with the first cell of its sheet that reads `from` typed over with `to`.
fn retyped(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let mut parts = unzip(bytes, &ZipLimits::default()).expect("the workbook's parts");
    let sheet = (parts.iter_mut())
        .find(|e| e.name == "xl/worksheets/sheet1.xml")
        .expect("the sheet");
    let cell = |t: &str| format!("<t>{t}</t>");
    let text = String::from_utf8(sheet.data.clone()).expect("UTF-8");
    assert!(text.contains(&cell(from)), "{from} in the sheet");
    sheet.data = text.replacen(&cell(from), &cell(to), 1).into_bytes();
    let entries: Vec<(&str, Method, &[u8])> = (parts.iter())
        .map(|e| (e.name.as_str(), Method::Deflated, e.data.as_slice()))
        .collect();
    zip(&entries).expect("the workbook")
}

/// The build before a window table took the project's mark wrote a point in a Dutch project that sets no separator. Its
/// workbook reads back: a cross-section typed over is applied, and the cells left as they were are no change.
#[test]
fn a_dutch_project_s_earlier_workbook_keeps_its_edit_and_changes_nothing_else() {
    let earlier = sample_in("nl-NL", Some(DecimalSeparator::Point));
    let key = earlier.navigator_table_key("connections", None).expect("the key");
    let table = earlier.table_export(&key).expect("the table");
    let edited = retyped(&workbook(&earlier, &table), "0.75", "1.5");
    let import = (sample_in("nl-NL", None).table_import(&edited, &ImportTableOptions::default()))
        .expect("the file reads back");
    let outcomes: Vec<_> = import.cells.iter().map(|c| c.outcome).collect();
    assert_eq!(outcomes, [CellOutcome::Applied], "{:?}", import.cells);
}

/// A table file holds a number with a point or with a comma, by the build and the preset that wrote it. Either reads
/// back into a project that writes either without a change: no cell of its preview, and nothing to apply. A comma
/// project's `excel-en` CSV of the earlier window holds commas.
#[test]
fn a_table_file_of_either_mark_reads_back_without_a_change() {
    let projects = [DecimalSeparator::Point, DecimalSeparator::Comma].map(|m| sample_in("en-GB", Some(m)));
    let mut keys: Vec<String> = (NavKind::ALL.iter())
        .filter(|k| k.has_table())
        .map(|k| projects[0].navigator_table_key(k.word(), None).expect("the key"))
        .collect();
    keys.push("kind:io_list".to_owned());
    let mut changed = Vec::new();
    for key in &keys {
        for writer in &projects {
            let table = writer.table_export(key).expect("the table");
            let csv = |p| table_csv(&table, &CsvOptions::preset(p)).into_bytes();
            let files = [
                workbook(writer, &table),
                csv(Preset::ExcelNl),
                csv(Preset::ExcelEn),
            ];
            let options = ImportTableOptions {
                table: Some(key.clone()),
                ..ImportTableOptions::default()
            };
            for (file, reader) in files.iter().flat_map(|f| projects.iter().map(move |r| (f, r))) {
                let import = reader.table_import(file, &options).expect("the file reads back");
                if import.command.is_some() || !import.cells.is_empty() {
                    let cell = import
                        .cells
                        .first()
                        .map(|c| (c.column.clone(), c.file.clone(), c.ew.clone(), c.outcome));
                    changed.push((key.clone(), import.cells.len(), cell));
                }
            }
        }
    }
    changed.sort_by(|a, b| a.0.cmp(&b.0));
    changed.dedup_by(|a, b| a.0 == b.0);
    assert!(changed.is_empty(), "{changed:#?}");
}

/// A tube's size in the tube table and the medium table takes the project's mark in a window of another language too:
/// a Dutch window over the English sample, which writes a point, shows 8×5.5 as its pages do.
#[test]
fn a_tube_size_of_a_fluid_table_takes_the_project_s_decimal_mark_in_a_dutch_window() {
    let (project, mut records, lib) = common::sample_records();
    let spec = |t: &mut ew_schema::TubeSpec| {
        (t.od, t.id) = (Some(ew_units::Nm(8_000_000)), Some(ew_units::Nm(5_500_000)));
    };
    for r in &mut records {
        match r {
            ew_schema::Record::Medium(m) => spec(&mut m.default_tube),
            ew_schema::Record::Connection(c) => {
                if let ew_schema::ConnectionKind::Fluid(line) = &mut c.kind {
                    spec(&mut line.tube);
                }
            }
            _ => {}
        }
    }
    let s = common::session_of(project, records, lib);
    let dutch: ew_mltext::LangTag = "nl-NL".parse().expect("a tag");
    for kind in [NavKind::Tubes, NavKind::Media] {
        let table = s.navigator_texts(kind).render(|t| match t.args() {
            [ew_api::TextArg::Ml(words)] => ew_derive::text_in(words, Some(&dutch)).to_owned(),
            _ => t.english(),
        });
        let sizes: Vec<&String> = (table.nodes.iter().flat_map(|n| &n.cells))
            .filter(|c| c.contains('\u{d7}'))
            .collect();
        assert!(
            sizes.iter().any(|c| c.contains("8\u{d7}5.5")),
            "{kind:?}: {sizes:?}"
        );
        assert!(!sizes.iter().any(|c| c.contains("5,5")), "{kind:?}: {sizes:?}");
    }
}

/// What a table file's cell `text` in `column` of the row `row` of table `key` becomes: `same` without a change, the
/// two readings or `refused` where the Preview does not take it, else what Apply writes, undone again.
fn file_cell(s: &mut Session, key: &str, preset: Preset, row: usize, column: &str, text: &str) -> String {
    let mut table = s.table_export_csv(key, preset).expect("the table");
    let at = |t: &Table| {
        t.columns
            .iter()
            .position(|c| c.key == column)
            .expect("the column")
    };
    let c = at(&table);
    table.rows[row].cells[c] = TableCell::Text(text.to_owned());
    let options = ImportTableOptions {
        table: Some(key.to_owned()),
        ..ImportTableOptions::default()
    };
    let csv = table_csv(&table, &CsvOptions::preset(preset));
    let import = s
        .table_import(csv.as_bytes(), &options)
        .expect("the file reads back");
    let reason = match &import.cells[..] {
        [] => return "same".to_owned(),
        [cell] => cell.reason.as_ref().map(|r| r.english()),
        cells => panic!("{text}: {cells:?}"),
    };
    if let Some(why) = reason {
        assert!(import.command.is_none(), "{text}: {why}");
        let readings = why
            .split_once("can mean ")
            .and_then(|(_, r)| r.split_once(". Type"));
        return readings.map_or_else(|| "refused".to_owned(), |(two, _)| two.to_owned());
    }
    let applied = s.apply_table_import(&import, Submit::from(Origin::Gui));
    applied.expect("applies").expect("a receipt");
    let now = s.table_export(key).expect("the table");
    s.undo(&Origin::Gui).expect("undone");
    format!("writes {}", now.rows[row].cells[at(&now)].text())
}

/// FT-3073, doc 16 §6.3: nobody typed a table file's cell, so `1.500` and `1,500` read two ways in a project of either
/// decimal mark, for a cable's length and for a potential's voltage alike, both stored as 1.5. The two readings are
/// written with the project's mark.
#[test]
fn a_table_file_s_number_that_reads_two_ways_is_refused_in_a_project_of_either_mark() {
    let cells = ["1.5", "1,5", "1.500", "1,500", "1500", "1 500", "abc", ""];
    for (separator, preset, two) in [
        (DecimalSeparator::Point, Preset::ExcelEn, "1500 or 1.5"),
        (DecimalSeparator::Comma, Preset::ExcelNl, "1500 or 1,5"),
    ] {
        // What each of the cells becomes, in the order of `cells`.
        let length = [
            "same",
            "same",
            two,
            two,
            "writes 1500",
            "refused",
            "refused",
            "refused",
        ];
        // A voltage typed without AC or DC clears the potential's own, which the supply then says again.
        let voltage = [
            "writes 1.5 V DC",
            "writes 1.5 V DC",
            two,
            two,
            "writes 1500 V DC",
            "refused",
            "refused",
            "writes 24 V DC",
        ];
        let mut s = sample_in("en-GB", Some(separator));
        for (nav, column, was, typed, want) in [
            ("cables", "length", "10", "1.5", length),
            ("potentials", "voltage", "24 V DC", "1.5 V", voltage),
        ] {
            let key = s.navigator_table_key(nav, None).expect("the key");
            let table = s.table_export_csv(&key, preset).expect("the table");
            let c = table
                .columns
                .iter()
                .position(|c| c.key == column)
                .expect("the column");
            let row = table
                .rows
                .iter()
                .position(|r| r.cells[c].text() == was)
                .expect("the row");
            // The stored 1.5, typed where the file held another number.
            let mut file = table.clone();
            file.rows[row].cells[c] = TableCell::Text(typed.to_owned());
            let csv = table_csv(&file, &CsvOptions::preset(preset));
            let options = ImportTableOptions {
                table: Some(key.clone()),
                ..ImportTableOptions::default()
            };
            let import = s
                .table_import(csv.as_bytes(), &options)
                .expect("the file reads back");
            let applied = s.apply_table_import(&import, Submit::from(Origin::Gui));
            applied.expect("applies").expect("a receipt");
            let got: Vec<String> = (cells.iter())
                .map(|text| file_cell(&mut s, &key, preset, row, column, text))
                .collect();
            assert_eq!(got, want, "{preset:?} {nav}");
        }
    }
}
