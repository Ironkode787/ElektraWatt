// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `settings.formatting.decimal_separator` reaches the rendering of decimals in the printed tables of the
//! generated pages (`ew_reports::render`, neutral language), on the sample project: `point` and a project that sets
//! nothing print the point, `comma` prints the comma.

use crate::common;

use ew_api::Session;
use ew_api::output::{
    CellOutcome, CsvOptions, ImportTableOptions, ListFormat, PageTableOf, Preset, RowExport, RowsFormat,
    RowsOutput, list_output, row_output, table_csv,
};
use ew_api::output::{NavKind, RowValue};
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
