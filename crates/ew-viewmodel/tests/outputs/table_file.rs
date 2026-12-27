// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! On copies of the sample: `navigator.export_table` writes the Terminal strips table on
//! show byte for byte as `ew export table strips --strip -X1021` writes it (the CLI's path, run here through the
//! same `ew-api` calls on a reader session of the saved project), `navigator.import_table` of a file with five changed
//! labels opens the card with "5 changed" and Accept commits one undo step, Escape nothing; a cell changed in
//! the project and in the file is one conflict and Accept keeps the project's value; the export is a
//! job on the snapshot, and a cancel leaves no file; the refusals in words.

use std::path::Path;

use crate::common;
use common::{Tmp, done, failed, refused};
use ew_api::ew_jobs::Gate;
use ew_api::output::{NavKind, NavRole};
use ew_api::zip::{Method, ZipLimits, read as unzip, write as zip};
use ew_viewmodel::layout::PaneKind;
use ew_viewmodel::script::card_summary;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// A writable copy of the sample, headless, with the Terminal strips table on show, filtered to the strip -X1021, in
/// node order.
fn strips(tmp: &Tmp) -> ShellModel {
    strips_in(tmp, Mode::Headless)
}

/// [`strips`] in `mode`.
fn strips_in(tmp: &Tmp, mode: Mode) -> ShellModel {
    let mut shell = tmp.sample_in(mode, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "strips"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "strips", "on": true}),
    );
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "strips", "text": "strip:-x1021"}),
    );
    done(
        &mut shell,
        "navigator.sort",
        json!({"kind": "strips", "by": "order"}),
    );
    shell
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The workbook `ew export table strips --strip -X1021` writes without `SOURCE_DATE_EPOCH`, by the CLI's own calls
/// (`bin/ew/src/cli.rs`, `run_export_nav_table`) on a reader session of the project at `dir`.
fn cli_workbook(dir: &Path) -> Vec<u8> {
    let (session, _) = ew_api::Session::open_reader(dir, "0.0.0-test", "export").unwrap();
    let key = session.navigator_table_key("strips", Some("-X1021")).unwrap();
    let table = session.table_export(&key).unwrap();
    let tables = std::slice::from_ref(&table);
    let meta = ew_api::output::with_base_digest(&session.workbook_meta(None), tables);
    ew_api::output::xlsx(tables, &meta).unwrap()
}

/// The parts of a workbook: (name, text).
fn parts(bytes: &[u8]) -> Vec<(String, String)> {
    unzip(bytes, &ZipLimits::default())
        .unwrap()
        .into_iter()
        .map(|e| (e.name, String::from_utf8(e.data).unwrap()))
        .collect()
}

/// The first part of `a` that differs from `b`'s, with the first differing byte's offset and the text around it.
fn first_difference(a: &[u8], b: &[u8]) -> Option<String> {
    let (a, b) = (parts(a), parts(b));
    for (i, (name, text)) in a.iter().enumerate() {
        let Some((other_name, other)) = b.get(i) else {
            return Some(format!("part {name} has no counterpart"));
        };
        if name != other_name || text != other {
            let at = text
                .bytes()
                .zip(other.bytes())
                .position(|(x, y)| x != y)
                .unwrap_or(text.len().min(other.len()));
            let near = |t: &str| {
                t.get(at.saturating_sub(40)..(at + 80).min(t.len()))
                    .unwrap_or("")
                    .to_owned()
            };
            return Some(format!(
                "part {name} / {other_name} at byte {at}: window {:?}, cli {:?}",
                near(text),
                near(other)
            ));
        }
    }
    (a.len() != b.len()).then(|| "the part counts differ".to_owned())
}

/// The cell reference letters of the first sheet's column headed `header`.
fn column_letter(bytes: &[u8], header: &str) -> char {
    let limits = ew_api::catalog::table_limits();
    let sheet = ew_api::output::sheet::read_sheet(
        bytes,
        ew_api::catalog::SourceFormat::Xlsx,
        None,
        ew_api::catalog::TableKind::List,
        &[],
        &limits,
    )
    .unwrap();
    let c = sheet
        .headers
        .iter()
        .position(|h| h == header)
        .unwrap_or_else(|| panic!("no column {header}"));
    char::from(b'A' + u8::try_from(c).unwrap())
}

/// The first data rows of the first sheet: the cells of `header`, in sheet order.
fn column_cells(bytes: &[u8], header: &str) -> Vec<String> {
    let limits = ew_api::catalog::table_limits();
    let sheet = ew_api::output::sheet::read_sheet(
        bytes,
        ew_api::catalog::SourceFormat::Xlsx,
        None,
        ew_api::catalog::TableKind::List,
        &[],
        &limits,
    )
    .unwrap();
    let c = sheet.headers.iter().position(|h| h == header).unwrap();
    (sheet.rows.iter())
        .map(|r| r.texts().get(c).cloned().unwrap_or_default())
        .collect()
}

/// The sheet XML `sheet` with cell `<col><row>` set to the inline string `value` (replaced, or inserted in column
/// order where the writer left the empty cell out), as a spreadsheet program saves an edit.
fn set_cell(sheet: &str, col: char, row: usize, value: &str) -> String {
    let start = sheet.find(&format!("<row r=\"{row}\"")).unwrap();
    let open_end = start + sheet[start..].find('>').unwrap() + 1;
    let end = start + sheet[start..].find("</row>").unwrap();
    let at = format!("{col}{row}");
    let mut cells: Vec<String> = sheet[open_end..end]
        .split("<c r=\"")
        .filter(|s| !s.is_empty())
        .map(|s| format!("<c r=\"{s}"))
        .filter(|c| !c.starts_with(&format!("<c r=\"{at}\"")))
        .collect();
    let new = format!("<c r=\"{at}\" t=\"inlineStr\"><is><t>{value}</t></is></c>");
    let place = cells
        .iter()
        .position(|c| c.as_bytes()[6] > col as u8)
        .unwrap_or(cells.len());
    cells.insert(place, new);
    format!("{}{}{}", &sheet[..open_end], cells.concat(), &sheet[end..])
}

/// The workbook `bytes` with the cells `edits` (sheet row, value) of the column headed `header` changed in its first
/// sheet, every other part as it was (the hidden `_ew` and `_ew_base` sheets kept).
fn edited(bytes: &[u8], header: &str, edits: &[(usize, &str)]) -> Vec<u8> {
    let col = column_letter(bytes, header);
    let files: Vec<(String, Vec<u8>)> = parts(bytes)
        .into_iter()
        .map(|(name, mut text)| {
            if name == "xl/worksheets/sheet1.xml" {
                for (row, value) in edits {
                    text = set_cell(&text, col, *row, value);
                }
            }
            (name, text.into_bytes())
        })
        .collect();
    let entries: Vec<(&str, Method, &[u8])> = files
        .iter()
        .map(|(n, d)| (n.as_str(), Method::Deflated, d.as_slice()))
        .collect();
    zip(&entries).unwrap()
}

/// The `_ew` sheet's value of `key` in workbook `bytes`.
fn ew_value(bytes: &[u8], key: &str) -> String {
    let limits = ew_api::catalog::table_limits();
    ew_api::output::sheet::read_rows(bytes, ew_api::catalog::SourceFormat::Xlsx, Some("_ew"), &limits)
        .unwrap()
        .into_iter()
        .map(|r| r.texts())
        .find(|r| r.first().is_some_and(|c| c == key))
        .and_then(|r| r.get(1).cloned())
        .unwrap()
}

fn steps(shell: &ShellModel) -> usize {
    shell.recorded_commands().len()
}

/// The table on show filtered to -X1021 in node order is the CLI's `--strip -X1021` workbook byte for byte (the
/// filter shows no row of another strip, so no narrowing is needed); a file with five changed labels opens
/// the card with "5 changed"; Escape commits nothing; Accept commits one `fields.set_many`, one undo step.
#[test]
fn the_export_is_the_clis_and_an_accepted_import_is_one_undo_step() {
    let tmp = Tmp::new("tw1");
    let mut shell = strips(&tmp);
    // Every row on show sits under the strip -X1021.
    let n = shell.nav(NavKind::Strips).unwrap();
    let table = n.table().unwrap();
    let parents: Vec<Option<u32>> = n
        .visible()
        .iter()
        .map(|r| table.nodes[r.node as usize].parent)
        .collect();
    let strip = parents[0].unwrap() as usize;
    assert_eq!(table.nodes[strip].role, NavRole::Strip);
    assert_eq!(table.nodes[strip].label, "-X1021");
    assert!(
        parents.iter().all(|p| *p == Some(strip as u32)),
        "the filter -X1021 shows rows of another strip"
    );
    let terminals = n
        .visible()
        .iter()
        .filter(|r| table.nodes[r.node as usize].role == NavRole::Terminal)
        .count();
    assert_eq!(terminals, 8, "the 8 terminals of -X1021");

    let out = tmp.0.join("x.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let bytes = std::fs::read(&out).unwrap();
    let cli = cli_workbook(&tmp.sample_copy());
    assert_eq!(first_difference(&bytes, &cli), None);
    assert_eq!(
        bytes, cli,
        "byte-equal to `ew export table strips --strip -X1021`"
    );
    done(&mut shell, "jobs.show", json!({}));
    let kib = bytes.len().div_ceil(1024);
    let rev = shell.revision().unwrap();
    let d = shell.describe();
    assert!(
        d.contains(&format!("  job 1 table \"x.xlsx\" done kib {kib} rev {rev}\n")),
        "the job's end names no pages: {d}"
    );
    assert_eq!(
        shell.toast().unwrap().text,
        format!("Exported x.xlsx: {kib} KiB, in {}.", tmp.0.display())
    );

    // Five labels changed in the file.
    let labels = ["Valve 1", "Valve 2", "Valve 3", "Valve 4", "Valve 5"];
    // Rows 3 to 7: terminals 1 to 5, after the end bracket their part brings.
    let edits: Vec<(usize, &str)> = labels.iter().enumerate().map(|(i, l)| (i + 3, *l)).collect();
    let file = tmp.0.join("y.xlsx");
    std::fs::write(&file, edited(&bytes, "Function text", &edits)).unwrap();
    let before = steps(&shell);
    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    assert_eq!(
        card_summary(&shell).unwrap(),
        "Import y.xlsx · 5 cells changed, 0 cells kept, 0 conflicts, 0 cells not accepted, 0 unknown rows, 0 rows not in \
         the file"
    );
    // A cell line says what Apply will do, never "applied" before it.
    let ew_viewmodel::shell::CardOrigin::TableImport(c) = &shell.property_grid().card().unwrap().origin
    else {
        panic!("a table import card");
    };
    let first = &c.import.cells[0];
    assert_eq!(
        c.cell_line(first),
        format!(
            "-X1021:1 · Function text · “{}” → “Valve 1” · Apply uses the value from the file",
            first.ew
        )
    );
    // In Dutch the column is named as the table heads it, not by the file's English label (review pass 4).
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let dutch = c.cell_line(first);
    assert!(ew_viewmodel::strings::set_locale("en"));
    assert!(dutch.starts_with("-X1021:1 · Functietekst · "), "{dutch}");
    let d = shell.describe();
    assert!(
        d.contains(
            "card ready \"fields.set_many\" table-import \"y.xlsx\" changed 5 kept 0 conflicts 0 refused 0 unknown 0 \
             missing 0"
        ),
        "{d}"
    );
    assert!(d.contains("  cell \"-X1021:1\" \"Function text\" "), "{d}");
    assert!(d.contains("\"Valve 1\" applied"), "{d}");
    // Escape commits nothing.
    done(&mut shell, "ui.dismiss", json!({}));
    assert!(shell.property_grid().card().is_none());
    assert_eq!(steps(&shell), before);

    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    done(&mut shell, "preview.apply", json!({}));
    assert!(shell.property_grid().card().is_none());
    assert_eq!(steps(&shell), before + 1, "one step");
    assert_eq!(shell.recorded_commands().last().unwrap().cmd, "fields.set_many");
    assert_eq!(
        shell.toast().unwrap().text,
        "Imported 5 changed cells from y.xlsx."
    );
    let again = tmp.0.join("x2.xlsx");
    done(
        &mut shell,
        "navigator.export_table",
        json!({"path": text(&again)}),
    );
    assert_eq!(
        column_cells(&std::fs::read(&again).unwrap(), "Function text")[1..6],
        labels
    );
    // One undo step restores the five.
    let old = column_cells(&bytes, "Function text");
    done(&mut shell, "edit.undo", json!({}));
    let undone = tmp.0.join("x3.xlsx");
    done(
        &mut shell,
        "navigator.export_table",
        json!({"path": text(&undone)}),
    );
    assert_eq!(
        column_cells(&std::fs::read(&undone).unwrap(), "Function text"),
        old
    );
    shell.shutdown();
}

/// Restored: a label changed in the project since the export and in the file is "1 conflict",
/// which keeps the project's value, so the file changes nothing and Apply is refused; with "Take the file's
/// values" on, the bytes the card keeps are read again and Accept applies the file's value in one step.
#[test]
fn a_conflict_keeps_the_projects_value_until_the_switch_takes_the_files() {
    let tmp = Tmp::new("tw2");
    let mut shell = strips(&tmp);
    let out = tmp.0.join("x.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let bytes = std::fs::read(&out).unwrap();
    // The project's change since the export: terminal 3's label, through an import of its own.
    let ew = tmp.0.join("ew.xlsx");
    std::fs::write(&ew, edited(&bytes, "Function text", &[(4, "EW 3")])).unwrap();
    done(&mut shell, "navigator.import_table", json!({"path": text(&ew)}));
    done(&mut shell, "preview.apply", json!({}));
    let before = steps(&shell);
    let file = tmp.0.join("y.xlsx");
    std::fs::write(&file, edited(&bytes, "Function text", &[(4, "File 3")])).unwrap();
    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    assert_eq!(
        card_summary(&shell).unwrap(),
        "Import y.xlsx · 0 cells changed, 0 cells kept, 1 conflict: the project's value is kept, 0 cells not accepted, 0 \
         unknown rows, 0 rows not in the file"
    );
    let d = shell.describe();
    assert!(d.contains("\"EW 3\" \"File 3\" conflict"), "{d}");
    assert_eq!(
        refused(&mut shell, "preview.apply", json!({})),
        "reason-table-import-nothing"
    );
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::key!("reason-table-import-nothing")),
        "There are no changes for the project in the file"
    );
    assert!(shell.property_grid().card().is_some(), "the card stays");
    assert_eq!(steps(&shell), before, "nothing is committed");
    // The switch: the file's value is taken.
    done(&mut shell, "preview.take_file", json!({"on": true}));
    assert_eq!(
        card_summary(&shell).unwrap(),
        "Import y.xlsx · 1 cell changed, 0 cells kept, 1 conflict: the value from the file is used, 0 cells not accepted, 0 \
         unknown rows, 0 rows not in the file"
    );
    done(&mut shell, "preview.apply", json!({}));
    assert!(shell.property_grid().card().is_none());
    assert_eq!(steps(&shell), before + 1, "one step");
    let now = tmp.0.join("now.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&now)}));
    assert_eq!(
        column_cells(&std::fs::read(&now).unwrap(), "Function text")[2],
        "File 3"
    );
    shell.shutdown();
}

/// An edit while the export job runs applies at once and the file holds the revision the job started from; a
/// cancel leaves no file and no sibling; a second export while one runs is refused.
#[test]
fn the_export_is_a_job_on_its_snapshot() {
    let tmp = Tmp::new("tw3");
    let mut shell = strips(&tmp);
    let gate = Gate::new();
    gate.hold("rename");
    shell.set_job_gate_for_tests(Some(gate.clone()));
    let out = tmp.0.join("x.xlsx");
    let rev = shell.revision().unwrap();
    done(
        &mut shell,
        "navigator.export_table",
        json!({"path": text(&out), "wait": false}),
    );
    gate.wait_reached("rename");
    assert_eq!(
        refused(
            &mut shell,
            "navigator.export_table",
            json!({"path": text(&tmp.0.join("z.xlsx"))})
        ),
        "reason-export-running"
    );
    done(
        &mut shell,
        "page.new",
        json!({"folio": "999", "type": "multi_line", "title": "Meanwhile"}),
    );
    assert_ne!(shell.revision().unwrap(), rev, "the edit applied at once");
    gate.release();
    done(&mut shell, "jobs.wait", json!({}));
    assert_eq!(ew_value(&std::fs::read(&out).unwrap(), "rev"), rev.to_string());

    let gate = Gate::new();
    gate.hold("rename");
    shell.set_job_gate_for_tests(Some(gate.clone()));
    let second = tmp.0.join("cancelled.csv");
    done(
        &mut shell,
        "navigator.export_table",
        json!({"path": text(&second), "wait": false}),
    );
    gate.wait_reached("rename");
    let sibling = tmp.0.join(".cancelled.csv.ew-part");
    assert!(sibling.exists(), "the bytes are in the hidden sibling");
    done(&mut shell, "jobs.cancel", json!({}));
    gate.release();
    done(&mut shell, "jobs.wait", json!({}));
    assert!(!second.exists(), "no file");
    assert!(!sibling.exists(), "no sibling");
    shell.shutdown();
}

/// The refusals: a tree, the Messages pane, a preset of a workbook and an unknown preset, an existing file without
/// `replace`, an unreadable file, a file of no table; a CSV by its name, in its preset.
#[test]
fn the_refusals_in_words_and_a_csv() {
    let tmp = Tmp::new("tfr");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "strips"}));
    let out = tmp.0.join("x.xlsx");
    assert_eq!(
        refused(&mut shell, "navigator.export_table", json!({"path": text(&out)})),
        "reason-table-off"
    );
    assert_eq!(
        refused(&mut shell, "navigator.import_table", json!({"path": text(&out)})),
        "reason-table-off"
    );
    done(&mut shell, "messages.show", json!({"on": true}));
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "messages"}),
    );
    assert_eq!(
        failed(&mut shell, "navigator.export_table", json!({"path": text(&out)})),
        "The messages pane has no table view, because its rows are findings."
    );
    let mut shell = strips(&tmp);
    assert_eq!(
        failed(
            &mut shell,
            "navigator.export_table",
            json!({"path": text(&out), "preset": "excel-nl"})
        ),
        "A preset is only for CSV. Remove the preset, or choose the format csv."
    );
    assert_eq!(
        failed(
            &mut shell,
            "navigator.export_table",
            json!({"path": text(&out), "format": "csv", "preset": "excel"})
        ),
        "There is no CSV preset excel. The presets are ew, excel-nl, excel-en and rfc4180."
    );
    let csv = tmp.0.join("x.csv");
    done(
        &mut shell,
        "navigator.export_table",
        json!({"path": text(&csv), "preset": "excel-nl"}),
    );
    let written = std::fs::read(&csv).unwrap();
    assert!(written.starts_with(b"\xEF\xBB\xBFid;"), "excel-nl: a BOM and `;`");
    assert_eq!(
        refused(&mut shell, "navigator.export_table", json!({"path": text(&csv)})),
        "reason-file-exists"
    );
    // A CSV re-imports against the view's table, with nothing changed.
    done(&mut shell, "navigator.import_table", json!({"path": text(&csv)}));
    assert_eq!(
        card_summary(&shell).unwrap(),
        "Import x.csv · Nothing to import: the file matches the project."
    );
    done(&mut shell, "preview.cancel", json!({}));
    let missing = tmp.0.join("none.xlsx");
    let message = failed(
        &mut shell,
        "navigator.import_table",
        json!({"path": text(&missing)}),
    );
    assert_eq!(message, "There is no file none.xlsx.");
    let junk = tmp.0.join("junk.xlsx");
    std::fs::write(&junk, b"PK\x03\x04 not a workbook").unwrap();
    let message = failed(&mut shell, "navigator.import_table", json!({"path": text(&junk)}));
    assert_eq!(
        message,
        "The file cannot be read: malformed input: not a readable XLSX workbook: no ZIP central directory."
    );
    shell.shutdown();
}

/// A CSV export with no preset takes `excel-en`, which keeps the `id` column, so the file re-imports with
/// nothing changed and no refusal; the preset `ew`, which writes no `id` column, is refused in words.
#[test]
fn a_csv_export_keeps_its_id_column_and_ew_is_refused() {
    let tmp = Tmp::new("tfe");
    let mut shell = strips(&tmp);
    let csv = tmp.0.join("x.csv");
    done(&mut shell, "navigator.export_table", json!({"path": text(&csv)}));
    let written = std::fs::read(&csv).unwrap();
    assert!(
        written.starts_with(b"\xEF\xBB\xBFid,"),
        "excel-en: a BOM, then `id` and `,`"
    );
    done(&mut shell, "navigator.import_table", json!({"path": text(&csv)}));
    assert_eq!(
        card_summary(&shell).unwrap(),
        "Import x.csv · Nothing to import: the file matches the project."
    );
    done(&mut shell, "preview.cancel", json!({}));
    let other = tmp.0.join("y.csv");
    assert_eq!(
        refused(
            &mut shell,
            "navigator.export_table",
            json!({"path": text(&other), "preset": "ew"})
        ),
        "reason-table-preset-ew"
    );
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::key!("reason-table-preset-ew")),
        "A file with the preset ew cannot be imported again, because it has no id column. Choose excel-nl or excel-en."
    );
    assert!(!other.exists(), "no file");
    shell.shutdown();
}

/// The node keys of the Terminal strips rows on show, in the order on show.
fn shown_rows(shell: &ShellModel) -> Vec<String> {
    let n = shell.nav(NavKind::Strips).unwrap();
    let table = n.table().unwrap();
    n.visible()
        .iter()
        .map(|r| table.nodes[r.node as usize].key.clone())
        .collect()
}

/// The first sheet's column headers of workbook `bytes`.
fn headers(bytes: &[u8]) -> Vec<String> {
    let limits = ew_api::catalog::table_limits();
    ew_api::output::sheet::read_sheet(
        bytes,
        ew_api::catalog::SourceFormat::Xlsx,
        None,
        ew_api::catalog::TableKind::List,
        &[],
        &limits,
    )
    .unwrap()
    .headers
}

/// The export is cut to the rows and columns on show: a hidden column is not in the
/// header, `id` is kept, only the rows on show are written, in the order on show; the cut file re-imports three-way
/// with no notice, and one changed cell is the toast's "1 changed cell".
#[test]
fn the_export_is_cut_to_the_rows_and_columns_on_show() {
    let tmp = Tmp::new("tfc");
    let mut shell = strips(&tmp);
    let all = shown_rows(&shell);
    // The 0 V terminals of -X1021 (5 to 8, the bridge BR2 of the sample's script), the last first.
    done(
        &mut shell,
        "navigator.filter",
        json!({"kind": "strips", "text": "strip:-x1021 0V"}),
    );
    done(
        &mut shell,
        "navigator.sort",
        json!({"kind": "strips", "by": "order", "descending": true}),
    );
    let bridge = {
        let t = shell.nav(NavKind::Strips).unwrap().table().unwrap();
        t.columns
            .iter()
            .find(|c| c.label == "Bridge")
            .unwrap()
            .key
            .clone()
    };
    done(
        &mut shell,
        "table.columns",
        json!({"kind": "strips", "hide": [bridge]}),
    );
    let rows = shown_rows(&shell);
    assert_eq!(rows.len(), 4, "the filter shows a subset: {rows:?}");
    let mut in_table_order: Vec<String> = all.iter().filter(|k| rows.contains(k)).cloned().collect();
    in_table_order.reverse();
    assert_eq!(rows, in_table_order, "the order on show is the table's, reversed");
    let out = tmp.0.join("cut.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let bytes = std::fs::read(&out).unwrap();
    let header = headers(&bytes);
    assert!(!header.iter().any(|h| h == "Bridge"), "{header:?}");
    assert!(header.iter().any(|h| h == "Function text"), "{header:?}");
    assert_eq!(header[0], "id");
    assert_eq!(
        column_cells(&bytes, "id"),
        rows,
        "the rows on show, in the order on show"
    );

    let file = tmp.0.join("one.xlsx");
    std::fs::write(&file, edited(&bytes, "Function text", &[(2, "Valve")])).unwrap();
    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    let card = shell.property_grid().card().unwrap();
    let ew_viewmodel::shell::CardOrigin::TableImport(c) = &card.origin else {
        panic!("a table import card");
    };
    assert!(c.import.three_way, "three-way against the cut's base");
    assert_eq!(c.import.notices, Vec::<String>::new());
    assert_eq!(c.import.counts().changed, 1);
    done(&mut shell, "preview.apply", json!({}));
    assert_eq!(
        shell.toast().unwrap().text,
        "Imported 1 changed cell from one.xlsx."
    );
    shell.shutdown();
}

/// Every file below `dir` with its bytes, by relative path.
fn files_of(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, base: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, base, out);
            } else {
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// At the call site: the window's table read panics inside its guard (the test fault
/// `table-read`); `navigator.import_table` fails with S2 whole, opens no card, records no command and leaves the
/// project's files as they were.
#[test]
fn a_panicking_table_read_fails_with_s2_and_changes_nothing() {
    let tmp = Tmp::new("tfp");
    let mut shell = strips(&tmp);
    let out = tmp.0.join("x.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let file = tmp.0.join("y.xlsx");
    std::fs::copy(&out, &file).unwrap();
    let before = (steps(&shell), files_of(&tmp.sample_copy()));
    shell.set_job_panic_for_tests(Some("table-read"));
    assert_eq!(
        failed(&mut shell, "navigator.import_table", json!({"path": text(&file)})),
        "The importer stopped on an internal error while reading y.xlsx. Nothing was imported."
    );
    assert!(shell.property_grid().card().is_none(), "no card");
    assert!(
        (steps(&shell), files_of(&tmp.sample_copy())) == before,
        "the import changed the project"
    );
    shell.shutdown();
}

/// Ruling 6: a project changed after the import's preview refuses its Apply in words, and the card stays.
#[test]
fn a_stale_import_is_refused_and_the_card_stays() {
    let tmp = Tmp::new("tfs");
    let mut shell = strips(&tmp);
    let out = tmp.0.join("x.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let file = tmp.0.join("y.xlsx");
    let bytes = std::fs::read(&out).unwrap();
    // Row 3: terminal 2, after the end bracket its terminals' part brings.
    std::fs::write(&file, edited(&bytes, "Function text", &[(3, "Valve")])).unwrap();
    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    let before = steps(&shell);
    done(
        &mut shell,
        "page.new",
        json!({"folio": "999", "type": "multi_line", "title": "Meanwhile"}),
    );
    assert_eq!(
        refused(&mut shell, "preview.apply", json!({})),
        "reason-table-import-stale"
    );
    assert!(shell.property_grid().card().is_some(), "the card stays");
    assert_eq!(steps(&shell), before + 1, "only the new page");
    shell.shutdown();
}

/// In the window Apply commits the preview the card showed, as every card does: one commit of the kept preview and no
/// second preview of the command.
#[test]
fn apply_commits_the_preview_the_card_showed() {
    let tmp = Tmp::new("tfk");
    let mut headless = strips(&tmp);
    let out = tmp.0.join("x.xlsx");
    done(
        &mut headless,
        "navigator.export_table",
        json!({"path": text(&out)}),
    );
    let file = tmp.0.join("y.xlsx");
    let bytes = std::fs::read(&out).unwrap();
    std::fs::write(&file, edited(&bytes, "Function text", &[(3, "Valve")])).unwrap();
    headless.shutdown();

    let window = Tmp::new("tfk-window");
    let mut shell = strips_in(&window, Mode::Gui);
    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    let before = (shell.session_calls(), steps(&shell));
    done(&mut shell, "preview.apply", json!({}));
    let after = shell.session_calls();
    assert_eq!(after.commit, before.0.commit + 1, "the kept preview is committed");
    assert_eq!(
        after.preview_with, before.0.preview_with,
        "the command is not previewed again"
    );
    assert_eq!(steps(&shell), before.1 + 1, "one step");
    assert_eq!(
        shell.toast().unwrap().text,
        "Imported 1 changed cell from y.xlsx."
    );
    shell.shutdown();
}

/// With the canvas focused, the one navigator shown in table mode
/// is the one exported; with two shown (Devices beside Pages, Terminal strips moved to the bottom dock) and none
/// focused, the refusal says to click one; the focused one decides.
#[test]
fn the_table_shown_decides_without_the_focus() {
    let tmp = Tmp::new("tfn");
    let mut shell = strips(&tmp);
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    assert_eq!(shell.focused_navigator(), None);
    let out = tmp.0.join("x.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    assert_eq!(
        column_cells(&std::fs::read(&out).unwrap(), "id"),
        shown_rows(&shell),
        "the Terminal strips table"
    );

    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "devices", "on": true}),
    );
    // Terminal strips behind the Devices tab moves to the bottom dock, so both tables are shown.
    let strips_pane = PaneKind::Navigator(NavKind::Strips);
    let moved = shell.layout().without(strips_pane).with_bottom(strips_pane);
    shell.set_layout(moved, 1.0);
    assert_eq!(shell.layout().shown_in_place_of(strips_pane), Some(strips_pane));
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    let other = tmp.0.join("y.xlsx");
    for action in ["navigator.export_table", "navigator.import_table"] {
        assert_eq!(
            refused(&mut shell, action, json!({"path": text(&other)})),
            "reason-table-which"
        );
    }
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::key!("reason-table-which")),
        "Several tables are shown. Click in the one to export or import."
    );
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "strips"}),
    );
    done(
        &mut shell,
        "navigator.export_table",
        json!({"path": text(&other)}),
    );
    // The focused Terminal strips table is the one written.
    assert_eq!(
        column_cells(&std::fs::read(&other).unwrap(), "id"),
        shown_rows(&shell),
        "the focused Terminal strips table"
    );
    shell.shutdown();
}

/// A table-mode navigator behind another tab is not shown and does not count; with the canvas
/// focused, the one table shown is exported.
#[test]
fn a_table_behind_another_tab_does_not_count() {
    let tmp = Tmp::new("tfb");
    let mut shell = strips(&tmp);
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "devices", "on": true}),
    );
    let strips_pane = PaneKind::Navigator(NavKind::Strips);
    assert_eq!(
        shell.layout().shown_in_place_of(strips_pane),
        Some(PaneKind::Navigator(NavKind::Devices)),
        "Terminal strips is behind the Devices tab"
    );
    done(&mut shell, "ui.focus", json!({"area": "canvas"}));
    let out = tmp.0.join("x.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let n = shell.nav(NavKind::Devices).unwrap();
    let table = n.table().unwrap();
    let devices: Vec<String> = n
        .visible()
        .iter()
        .map(|r| table.nodes[r.node as usize].key.clone())
        .collect();
    assert_eq!(
        column_cells(&std::fs::read(&out).unwrap(), "id"),
        devices,
        "the Devices table"
    );
    shell.shutdown();
}

/// F6 goes to the panes on show and changes no layout: a navigator behind another tab is no stop of it, and no tab
/// comes forward to be reached. `ui.focus`, a script's or a click's, names the navigator and brings its tab to the
/// front of its pane, so the focused table is the shown one, and Export table writes its rows.
#[test]
fn focus_brings_a_navigator_behind_another_tab_forward() {
    let tmp = Tmp::new("tff");
    let mut shell = strips(&tmp);
    done(&mut shell, "navigator.show", json!({"kind": "devices"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "devices", "on": true}),
    );
    let strips_pane = PaneKind::Navigator(NavKind::Strips);
    let devices_pane = PaneKind::Navigator(NavKind::Devices);
    assert_eq!(
        shell.layout().shown_in_place_of(strips_pane),
        Some(devices_pane),
        "Terminal strips is behind the Devices tab"
    );
    done(&mut shell, "ui.focus", json!({"area": "commandbar"}));
    // F6 round the window: Terminal strips, behind the Devices tab, is no stop, and the layout stays as it was.
    let before = shell.layout().clone();
    for _ in 0..shell.stops().len() + 2 {
        done(&mut shell, "ui.focus_next", json!({}));
        assert_ne!(
            shell.focused_navigator(),
            Some(NavKind::Strips),
            "F6 does not reach what is not shown"
        );
    }
    assert_eq!(*shell.layout(), before, "F6 changed no layout");
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "strips"}),
    );
    assert_eq!(
        shell.layout().shown_in_place_of(strips_pane),
        Some(strips_pane),
        "ui.focus brought Terminal strips forward"
    );
    let out = tmp.0.join("f6.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    assert_eq!(
        column_cells(&std::fs::read(&out).unwrap(), "id"),
        shown_rows(&shell),
        "the Terminal strips table"
    );

    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "devices"}),
    );
    assert_eq!(shell.layout().shown_in_place_of(strips_pane), Some(devices_pane));
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "strips"}),
    );
    assert_eq!(
        shell.layout().shown_in_place_of(strips_pane),
        Some(strips_pane),
        "ui.focus brought Terminal strips forward"
    );
    shell.shutdown();
}

/// A table without one editable column (Macros) is written to a file and refuses an import in words, before any dialog.
#[test]
fn a_table_without_an_editable_column_exports_and_refuses_an_import() {
    let tmp = Tmp::new("tfm");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "macros"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "macros", "on": true}),
    );
    done(
        &mut shell,
        "ui.focus",
        json!({"area": "navigator", "kind": "macros"}),
    );
    let out = tmp.0.join("m.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    assert!(out.exists());
    let reason = refused(&mut shell, "navigator.import_table", json!({}));
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::strings::Key::run_time(reason)),
        "The columns of this table cannot be changed by importing a file. Use Export table… to export it."
    );
    shell.shutdown();
}

/// An XLSX exported from the sample, imported into a new project's Terminal strips table, fails with
/// the other project's error, whole.
#[test]
fn a_file_of_another_project_is_refused() {
    let tmp = Tmp::new("tfo");
    let mut shell = strips(&tmp);
    let out = tmp.0.join("a.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    shell.shutdown();
    let mut other = ShellModel::new(
        Mode::Headless,
        ew_viewmodel::shell::ShellConfig::in_dir(&tmp.0.join("config-new"), "0.0.0-test"),
    );
    crate::common::make_project(&mut other, &tmp.0.join("new.ew"), &[]);
    done(&mut other, "navigator.show", json!({"kind": "strips"}));
    done(
        &mut other,
        "navigator.table",
        json!({"kind": "strips", "on": true}),
    );
    assert_eq!(
        failed(&mut other, "navigator.import_table", json!({"path": text(&out)})),
        "The file was exported from another project. Export the table again from this project."
    );
    other.shutdown();
}

/// Output ▸ Workshop ▸ Export list… writes the list on show by the one writer the package calls (`list_output`):
/// greyed with its reason on a schematic page; on the wire list's page an Excel file of the columns its page prints,
/// in Dutch for a Dutch project, and a CSV with English headings; a file that exists is replaced only when asked; a list page's
/// menu offers it.
#[test]
fn export_list_writes_the_list_on_show() {
    let tmp = Tmp::new("export-list");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let out = tmp.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let xlsx = out.join("wires.xlsx");
    assert_eq!(
        refused(&mut shell, "lists.export", json!({"path": text(&xlsx)})),
        "reason-no-list-page"
    );
    let ew_viewmodel::shell::Outcome::Refused { reason } =
        shell.dispatch("lists.export", &json!({"path": text(&xlsx)}))
    else {
        panic!("expected refusal on non-list page");
    };
    let rendered = ew_viewmodel::strings::render(&reason);
    assert!(
        !rendered.contains('{'),
        "rendered refusal must not contain placeholders: {rendered}"
    );
    done(&mut shell, "lists.wires", json!({}));
    let menu =
        ew_viewmodel::command_bar::canvas_menu(&shell, ew_viewmodel::command_bar::MenuSpot::Sheet, None);
    assert!(
        menu.iter().any(|i| i.id == "lists.export"),
        "a list page's menu offers it"
    );
    done(&mut shell, "lists.export", json!({"path": text(&xlsx)}));
    // The one rule of an export's toast: Open beside Show in folder.
    let toast = shell
        .notifications()
        .newest_visible()
        .cloned()
        .expect("the toast");
    assert_eq!(toast.actions(), ["open", "show_folder"]);
    let (reader, _) = ew_api::Session::open_reader(&tmp.sample_copy(), "0.0.0-test", "export").unwrap();
    let block = (reader.query().report_blocks().iter())
        .find(|(_, b)| ew_api::output::block_kind(b) == "wire_list")
        .map(|(id, _)| id.to_string())
        .expect("the wire list's block");
    let format = ew_api::output::ListFormat::Xlsx(reader.workbook_meta(None).date);
    let list = ew_api::output::list_output(
        &reader.query(),
        &ew_api::output::RowExport::Report,
        Some(&block),
        &format,
    )
    .unwrap();
    let ew_api::output::RowsOutput::Xlsx(list) = list.output else {
        panic!("a workbook");
    };
    assert!(
        std::fs::read(&xlsx).unwrap() == list,
        "the window's file is the package's list"
    );
    assert_eq!(
        refused(&mut shell, "lists.export", json!({"path": text(&xlsx)})),
        "reason-file-exists"
    );
    let sheet = |path: &Path| {
        ew_api::output::sheet::read_sheet(
            &std::fs::read(path).unwrap(),
            ew_api::catalog::SourceFormat::Xlsx,
            None,
            ew_api::catalog::TableKind::List,
            &[],
            &ew_api::catalog::table_limits(),
        )
        .unwrap()
    };
    assert!(sheet(&xlsx).headers.iter().any(|h| h == "Colour"));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "project.settings.set", "params": {"member": "languages", "value": {"source": "nl-NL"}}}),
    );
    done(
        &mut shell,
        "lists.export",
        json!({"path": text(&xlsx), "replace": true}),
    );
    assert!(
        sheet(&xlsx).headers.iter().any(|h| h == "Kleur"),
        "the Excel file in Dutch"
    );
    let csv = out.join("wires.csv");
    done(&mut shell, "lists.export", json!({"path": text(&csv)}));
    let first = std::fs::read_to_string(&csv).unwrap();
    assert!(
        first.contains("Colour") && !first.contains("Kleur"),
        "the CSV in English"
    );
    shell.shutdown();
}

/// The save dialog of Export list… proposes the list's own name and that of Export PDF the project's drawings, as the
/// package names its files: two lists never land on one name (it proposed "table.xlsx" for every list and
/// "project.pdf").
#[test]
fn an_export_proposes_its_own_name() {
    let tmp = Tmp::new("export-names");
    let mut shell = tmp.sample_in(Mode::Gui, true, "101");
    let mut names = Vec::new();
    for list in ["lists.parts", "lists.consumables", "lists.wires"] {
        done(&mut shell, list, json!({}));
        done(&mut shell, "lists.export", json!({}));
        let prompt = shell.take_prompt().expect("the save dialog");
        names.push(prompt.file_name.expect("a name proposed"));
    }
    assert_eq!(
        names[0], "SAMPLE-E V1.0 Parts summary.xlsx",
        "as the package names it"
    );
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "{names:?}");
    // The choice of pages first; its Export… asks for the file.
    done(&mut shell, "file.export_pdf", json!({}));
    done(&mut shell, "file.export_pdf", json!({}));
    let prompt = shell.take_prompt().expect("the save dialog");
    assert_eq!(prompt.file_name.as_deref(), Some("SAMPLE-E V1.0 drawings.pdf"));
    // A part of the set is named by its pages, so that it never lands on the whole set's name.
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    let mut named = |pages: serde_json::Value| {
        done(&mut shell, "file.export_pdf", json!({}));
        done(&mut shell, "export_pdf.set", pages);
        done(&mut shell, "file.export_pdf", json!({}));
        let prompt = shell.take_prompt().expect("the save dialog");
        prompt.file_name.expect("a name proposed")
    };
    let pages = |text: &str| json!({"range": "pages", "pages": text});
    assert_eq!(named(pages("101-103")), "SAMPLE-E V1.0 pages 101-103.pdf");
    assert_eq!(
        named(pages("201, 101, 102")),
        "SAMPLE-E V1.0 pages 101-102 201.pdf"
    );
    assert_eq!(named(json!({"range": "current"})), "SAMPLE-E V1.0 page 101.pdf");
    let many = "101, 103, 105, 201, 901, 903, 905, 907, 911, 913, 931";
    let name = named(pages(many));
    assert_eq!(name, "SAMPLE-E V1.0 11 pages from 101 to 931.pdf");
    shell.shutdown();
}

/// Every navigator that has a table writes the rows it shows, the fluid tables, the bus and the PLC grid among them
/// (Export table… was dead there).
#[test]
fn every_table_on_show_writes_its_rows() {
    let tmp = Tmp::new("table-every");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    let limits = ew_api::catalog::table_limits();
    for kind in NavKind::ALL.into_iter().filter(|k| k.has_table()) {
        let word = kind.word();
        done(&mut s, "navigator.show", json!({"kind": word}));
        done(&mut s, "navigator.table", json!({"kind": word, "on": true}));
        done(&mut s, "ui.focus", json!({"area": "navigator", "kind": word}));
        let path = tmp.dir().join(format!("{word}.csv"));
        done(
            &mut s,
            "navigator.export_table",
            json!({"path": text(&path), "preset": "excel-en"}),
        );
        let bytes = std::fs::read(&path).unwrap();
        let sheet = ew_api::output::sheet::read_sheet(
            &bytes,
            ew_api::catalog::SourceFormat::Csv,
            None,
            ew_api::catalog::TableKind::List,
            &[],
            &limits,
        )
        .unwrap();
        let shown = {
            let n = s.nav(kind).unwrap_or_else(|| panic!("{word}"));
            let t = n.table().unwrap_or_else(|| panic!("{word}"));
            n.visible()
                .iter()
                .filter(|r| t.nodes[r.node as usize].table_row)
                .count()
        };
        assert_eq!(sheet.rows.len(), shown, "{word}");
        // The sample holds rows for these.
        if matches!(
            kind,
            NavKind::PlcGrid
                | NavKind::Bus
                | NavKind::Fluid
                | NavKind::Tubes
                | NavKind::Media
                | NavKind::Air
                | NavKind::Actuators
        ) {
            assert!(shown > 0, "{word}");
        }
    }
    s.shutdown();
}

/// A voltage emptied in the file takes the potential's AC or DC with it, as emptying the cell in the window does.
#[test]
fn a_voltage_emptied_in_the_file_takes_ac_or_dc_with_it() {
    let tmp = Tmp::new("tw-volts");
    let mut shell = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut shell, "navigator.show", json!({"kind": "potentials"}));
    done(&mut shell, "navigator.table", json!({"kind": "potentials"}));
    let out = tmp.0.join("p.xlsx");
    done(&mut shell, "navigator.export_table", json!({"path": text(&out)}));
    let bytes = std::fs::read(&out).unwrap();
    // The header is the sheet's first row.
    let row = column_cells(&bytes, "Potential")
        .iter()
        .position(|c| c == "L1")
        .unwrap()
        + 2;
    let file = tmp.0.join("q.xlsx");
    std::fs::write(&file, edited(&bytes, "Voltage", &[(row, "")])).unwrap();
    done(&mut shell, "navigator.import_table", json!({"path": text(&file)}));
    done(&mut shell, "preview.apply", json!({}));
    done(&mut shell, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").unwrap();
    let q = session.query();
    let (_, l1) = q
        .potential_defs()
        .iter()
        .find(|(_, d)| d.name.to_string() == "L1")
        .expect("L1");
    assert_eq!((l1.voltage, l1.env.ac_dc.clone()), (None, None));
}

/// A list and a table exported to CSV from the window open in a spreadsheet of the project's mark: in a comma project
/// `;` stands between the fields and `,` in the numbers (`excel-nl`); a preset named takes its own.
#[test]
fn a_csv_from_the_window_takes_the_project_s_decimal_mark() {
    let tmp = Tmp::new("export-mark");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let out = tmp.0.join("out");
    std::fs::create_dir_all(&out).unwrap();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "project.settings.set",
            "params": {"member": "languages", "value": {"source": "en-GB", "decimal_separator": "comma"}}}),
    );
    done(&mut shell, "lists.wires", json!({}));
    done(&mut shell, "navigator.show", json!({"kind": "connections"}));
    done(
        &mut shell,
        "navigator.table",
        json!({"kind": "connections", "on": true}),
    );
    let read = |file: &Path| std::fs::read_to_string(file).unwrap();
    for (action, name) in [
        ("lists.export", "wires.csv"),
        ("navigator.export_table", "table.csv"),
    ] {
        let file = out.join(name);
        done(&mut shell, action, json!({"path": text(&file)}));
        let csv = read(&file);
        assert!(
            csv.lines().next().is_some_and(|l| l.contains(';')),
            "{name}: {csv}"
        );
        // A cross-section alone in its field (a part number holds a point in every file).
        assert!(csv.contains(";0,75;") && !csv.contains(";0.75;"), "{name}: {csv}");
    }
    let file = out.join("english.csv");
    let named = json!({"path": text(&file), "preset": "excel-en"});
    done(&mut shell, "navigator.export_table", named);
    let csv = read(&file);
    assert!(csv.contains(",0.75,") && !csv.contains(",\"0,75\","), "{csv}");
}
