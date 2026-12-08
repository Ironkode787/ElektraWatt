// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two table readers: CSV (UTF-8 with or without a byte-order mark, `,` or `;` found from the header line,
//! RFC 4180 quoting) and XLSX ([`crate::xlsx`], the first or the named sheet, each cell as its displayed text; a formula's
//! cached value is read and never evaluated). Both give a [`Sheet`]: the header row and the data rows with their
//! 1-based line (CSV) or row number (XLSX).

use ew_interop_api::{ImportError, Limits};

/// The longest cell of one table, in bytes: 32 KiB (doc 14 §11, "CSV, XLSX: cell ≤ 32 KiB").
pub const MAX_CELL_BYTES: u32 = 32 * 1024;

/// The input limits of a parts table: the defaults with `max_text_bytes` lowered to [`MAX_CELL_BYTES`], the cell
/// limit of doc 14 §11 (a cell, and an XLSX shared string, is at most 32 KiB).
pub fn table_limits() -> Limits {
    Limits {
        max_text_bytes: MAX_CELL_BYTES,
        ..Limits::default()
    }
}

/// The format of a parts table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SourceFormat {
    /// Comma- or semicolon-separated text.
    Csv,
    /// An Office Open XML workbook.
    Xlsx,
}

impl SourceFormat {
    /// The format's name in the report (`csv`, `xlsx`).
    pub fn name(self) -> &'static str {
        match self {
            SourceFormat::Csv => "csv",
            SourceFormat::Xlsx => "xlsx",
        }
    }

    /// The format of a file starting with `head`: a ZIP archive is a workbook, anything else is read as CSV.
    pub fn detect(head: &[u8]) -> SourceFormat {
        if head.starts_with(b"PK\x03\x04") {
            SourceFormat::Xlsx
        } else {
            SourceFormat::Csv
        }
    }
}

/// A cell: its text, or the error value a workbook stored (`#N/A`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Cell {
    Text(String),
    Error(String),
}

impl Cell {
    pub(crate) fn text(&self) -> &str {
        match self {
            Cell::Text(t) => t,
            Cell::Error(_) => "",
        }
    }
}

/// A data row: its line or row number and its cells, one per header column (missing cells are empty).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Row {
    pub line: u32,
    pub cells: Vec<Cell>,
}

/// A table: the header row and the data rows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Sheet {
    pub headers: Vec<String>,
    pub rows: Vec<Row>,
    /// Data rows with cells beyond the last header (their values are not read).
    pub overhang: usize,
}

pub(crate) fn malformed(say: ew_interop_api::RefuseSay, line: Option<u32>) -> ImportError {
    ImportError::malformed(say, line)
}

/// The most data rows of one table: `limits.max_table_rows`.
pub(crate) fn max_rows(limits: &Limits) -> usize {
    usize::try_from(limits.max_table_rows).unwrap_or(usize::MAX)
}

/// The most columns of one table: `limits.max_table_columns`.
pub(crate) fn max_columns(limits: &Limits) -> usize {
    usize::try_from(limits.max_table_columns).unwrap_or(usize::MAX)
}

pub(crate) fn too_many(what: ew_interop_api::LimitWhat, limit: usize) -> ImportError {
    ImportError::limit(what, limit as u64)
}

/// Turns raw records (line, cells) into a sheet: the first record with any text is the header row.
fn sheet_of(records: Vec<(u32, Vec<Cell>)>, limits: &Limits) -> Result<Sheet, ImportError> {
    let mut it = records.into_iter().filter(|(_, cells)| {
        cells
            .iter()
            .any(|c| !c.text().trim().is_empty() || matches!(c, Cell::Error(_)))
    });
    let Some((line, header)) = it.next() else {
        return Err(malformed(ew_interop_api::RefuseSay::NoHeaderRow, None));
    };
    let headers: Vec<String> = header.iter().map(|c| c.text().trim().to_owned()).collect();
    if headers.len() > max_columns(limits) {
        return Err(too_many(
            ew_interop_api::LimitWhat::ColumnCount,
            max_columns(limits),
        ));
    }
    if headers.iter().all(String::is_empty) {
        return Err(malformed(ew_interop_api::RefuseSay::HeaderRowEmpty, Some(line)));
    }
    let mut rows = Vec::new();
    let mut overhang = 0;
    for (line, mut cells) in it {
        if rows.len() == max_rows(limits) {
            return Err(too_many(ew_interop_api::LimitWhat::RowCount, max_rows(limits)));
        }
        for c in &cells {
            if c.text().len() > limits.max_text_bytes as usize {
                return Err(ImportError::LimitExceeded {
                    say: ew_interop_api::RefuseSay::LimitCell {
                        line: line.into(),
                        limit: u64::from(limits.max_text_bytes).into(),
                    }
                    .into(),
                });
            }
        }
        if cells.len() > headers.len() {
            if cells[headers.len()..].iter().any(|c| !c.text().trim().is_empty()) {
                overhang += 1;
            }
            cells.truncate(headers.len());
        }
        cells.resize(headers.len(), Cell::Text(String::new()));
        rows.push(Row { line, cells });
    }
    Ok(Sheet {
        headers,
        rows,
        overhang,
    })
}

// -------------------------------------------------------------------------------------------------------------------
// CSV

/// The separator of the header line: `;` when it has more semicolons than commas outside quotes, else `,`. A line
/// without either (the title an EPLAN export starts with) is passed over, up to the first twenty lines.
pub fn csv_separator(text: &str) -> char {
    let (mut commas, mut semicolons, mut quoted, mut lines) = (0usize, 0usize, false, 0usize);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => commas += 1,
            ';' if !quoted => semicolons += 1,
            '\n' | '\r' if !quoted => {
                lines += 1;
                if commas + semicolons > 0 || lines >= 20 {
                    break;
                }
            }
            _ => {}
        }
    }
    if semicolons > commas { ';' } else { ',' }
}

/// Reads CSV text: UTF-8, an optional byte-order mark, `,` or `;`, fields quoted with `"` (a doubled `""` inside a
/// quoted field is one quote; a quoted field may span lines), lines ended by LF or CR LF.
pub(crate) fn read_csv(bytes: &[u8], limits: &Limits) -> Result<Sheet, ImportError> {
    sheet_of(csv_records(bytes, limits)?, limits)
}

/// The records of CSV text as [`read_csv`] reads them (line, cells), before the header is found.
fn csv_records(bytes: &[u8], limits: &Limits) -> Result<Vec<(u32, Vec<Cell>)>, ImportError> {
    let text = std::str::from_utf8(bytes).map_err(|e| {
        let line = bytes[..e.valid_up_to()].iter().filter(|b| **b == b'\n').count() + 1;
        malformed(ew_interop_api::RefuseSay::TableNotUtf8, u32::try_from(line).ok())
    })?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let sep = csv_separator(text);
    let mut records: Vec<(u32, Vec<Cell>)> = Vec::new();
    let mut line: u32 = 1;
    let mut record_line = 1;
    let mut field = String::new();
    let mut cells: Vec<Cell> = Vec::new();
    let mut chars = text.chars().peekable();
    // At the start of a field; inside quotes; just after a closing quote.
    let (mut quoted, mut closed, mut started) = (false, false, false);
    let mut quote_line = 0;
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => {
                    quoted = false;
                    closed = true;
                }
                '\n' => {
                    line += 1;
                    field.push('\n');
                }
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if !started => {
                quoted = true;
                started = true;
                quote_line = line;
            }
            c if c == sep => {
                cells.push(Cell::Text(std::mem::take(&mut field)));
                if cells.len() > max_columns(limits) {
                    return Err(too_many(
                        ew_interop_api::LimitWhat::ColumnCount,
                        max_columns(limits),
                    ));
                }
                (closed, started) = (false, false);
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                cells.push(Cell::Text(std::mem::take(&mut field)));
                records.push((record_line, std::mem::take(&mut cells)));
                if records.len() > max_rows(limits) + 1 {
                    return Err(too_many(ew_interop_api::LimitWhat::RowCount, max_rows(limits)));
                }
                line += 1;
                record_line = line;
                (closed, started) = (false, false);
            }
            _ if closed => {
                return Err(malformed(
                    ew_interop_api::RefuseSay::TextAfterQuote {
                        text: ew_interop_api::Datum::from_file(c.to_string()),
                    },
                    Some(line),
                ));
            }
            _ => {
                started = true;
                field.push(c);
            }
        }
    }
    if quoted {
        return Err(malformed(
            ew_interop_api::RefuseSay::QuoteNotClosed,
            Some(quote_line),
        ));
    }
    if started || !cells.is_empty() {
        cells.push(Cell::Text(field));
        records.push((record_line, cells));
    }
    Ok(records)
}

// -------------------------------------------------------------------------------------------------------------------
// XLSX

/// Reads the sheet `sheet` (the first when `None`) of an XLSX workbook ([`crate::xlsx`]: the archive's declared and
/// actual unpacked sizes bounded by `limits.max_input_bytes`, the shared strings by the loader limits), at most
/// `limits.max_table_columns` columns and `limits.max_table_rows` rows.
pub(crate) fn read_xlsx(bytes: &[u8], sheet: Option<&str>, limits: &Limits) -> Result<Sheet, ImportError> {
    sheet_of(crate::xlsx::read(bytes, sheet, limits)?, limits)
}

/// One column of a parts table as the column-mapping step shows it: its header and a sample value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableColumn {
    /// The header, trimmed (empty for a column without one).
    pub header: String,
    /// The first non-empty value under the header, trimmed; empty when the column has none.
    pub sample: String,
}

/// The columns of the table `input` (the window's column-mapping step), read by the readers
/// [`crate::parse_parts`] uses, under the same limits: CSV, or the XLSX `sheet` (the first when `None`).
///
/// # Errors
///
/// As [`crate::parse_parts`] for a table that cannot be read: [`ImportError::LimitExceeded`] for an input above
/// `limits.max_input_bytes` or too many rows, columns or too long a cell; [`ImportError::Malformed`] for a table
/// without a header row, not UTF-8 or not a workbook; [`ImportError::Unsupported`] for a ZIP64 workbook.
pub fn table_columns(
    input: &ew_interop_api::ImportInput,
    sheet: Option<&str>,
    limits: &Limits,
) -> Result<Vec<TableColumn>, ImportError> {
    let bytes = input.bytes();
    if bytes.len() as u64 > limits.max_input_bytes {
        return Err(ImportError::limit(
            ew_interop_api::LimitWhat::InputSize,
            limits.max_input_bytes,
        ));
    }
    let sheet = match SourceFormat::detect(bytes) {
        SourceFormat::Csv => read_csv(bytes, limits)?,
        SourceFormat::Xlsx => read_xlsx(bytes, sheet, limits)?,
    };
    Ok(sheet
        .headers
        .iter()
        .enumerate()
        .map(|(i, header)| TableColumn {
            header: header.clone(),
            sample: sheet
                .rows
                .iter()
                .map(|r| r.cells.get(i).map_or("", Cell::text).trim())
                .find(|t| !t.is_empty())
                .unwrap_or_default()
                .to_owned(),
        })
        .collect())
}

/// A table as the round trip reads it ([`crate::sheet`]): the header row and the data rows' cell texts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SheetTable {
    /// The header row: the first record with any text, each cell trimmed.
    pub headers: Vec<String>,
    /// The data rows after it (records without any text left out), one cell per header column: a missing cell and an
    /// error value (`#N/A`) read as empty, a cell beyond the last header is not read.
    pub rows: Vec<Vec<String>>,
}

/// The input size check of every reader: an input above `limits.max_input_bytes` is refused unread.
fn check_size(bytes: &[u8], limits: &Limits) -> Result<(), ImportError> {
    if bytes.len() as u64 > limits.max_input_bytes {
        return Err(ImportError::limit(
            ew_interop_api::LimitWhat::InputSize,
            limits.max_input_bytes,
        ));
    }
    Ok(())
}

/// The records of a table in `format` (line or row number, cells) as both readers read them: CSV, or the XLSX sheet
/// named `sheet` (the first when `None`), the input size checked first.
fn records_of(
    bytes: &[u8],
    format: SourceFormat,
    sheet: Option<&str>,
    limits: &Limits,
) -> Result<Vec<(u32, Vec<Cell>)>, ImportError> {
    check_size(bytes, limits)?;
    match format {
        SourceFormat::Csv => csv_records(bytes, limits),
        SourceFormat::Xlsx => crate::xlsx::read(bytes, sheet, limits),
    }
}

/// A cell text of the sheet module: a workbook's `_xHHHH_` escapes decoded (`_x000D_` is a
/// carriage return, `_x005F_` a literal `_`), a CSV's text as it is. The parts import reads its cells raw.
fn sheet_text(text: &str, format: SourceFormat) -> String {
    match format {
        SourceFormat::Csv => text.to_owned(),
        SourceFormat::Xlsx => decode_escapes(text),
    }
}

/// `text` with every `_xHHHH_` (four hex digits naming a character) replaced by that character, left to right, so
/// `_x005F_x0041_` is the literal `_x0041_` (ECMA-376 Part 1, §22.9.2.19).
fn decode_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("_x") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let b = tail.as_bytes();
        let decoded = (b.len() >= 7 && b[2..6].iter().all(u8::is_ascii_hexdigit) && b[6] == b'_')
            .then(|| u32::from_str_radix(&tail[2..6], 16).ok().and_then(char::from_u32))
            .flatten();
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &tail[7..];
            }
            None => {
                out.push('_');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Reads a table in `format` with the parts import's readers: CSV, or the XLSX sheet named `sheet`
/// (the first when `None`; CSV has one table and takes no name). Cells are their displayed text as
/// [`crate::parse_parts`] reads them: a number in its shortest form (`1.10` reads `1.1`), a date as its serial number;
/// a workbook's `_xHHHH_` escapes are decoded (`_x000D_` a carriage return, `_x005F_` a `_`).
///
/// # Errors
///
/// As [`table_columns`]: [`ImportError::LimitExceeded`] for an input above `limits.max_input_bytes` or too many rows,
/// columns or too long a cell; [`ImportError::Malformed`] for a table without a header row, not UTF-8, not a workbook or
/// without the named sheet; [`ImportError::Unsupported`] for a ZIP64 or encrypted workbook.
pub fn read_sheet(
    bytes: &[u8],
    format: SourceFormat,
    sheet: Option<&str>,
    limits: &Limits,
) -> Result<SheetTable, ImportError> {
    let read = sheet_of(records_of(bytes, format, sheet, limits)?, limits)?;
    Ok(SheetTable {
        headers: read.headers.iter().map(|h| sheet_text(h, format)).collect(),
        rows: read
            .rows
            .into_iter()
            .map(|r| r.cells.iter().map(|c| sheet_text(c.text(), format)).collect())
            .collect(),
    })
}

/// Reads every record of a table in `format` whole: no header row and no cut to a header's
/// width, so the round trip's key/value sheets (`_ew`, `_ew_base`) read with every cell. CSV, or the XLSX sheet named
/// `sheet` (CSV has one table and ignores the name). Records without any text are left out as [`read_sheet`] leaves
/// them out; a record has its cells as read (a workbook row ends at its last cell), each as [`read_sheet`] gives it.
///
/// # Errors
///
/// As [`read_sheet`], under the same limits: [`ImportError::LimitExceeded`] for an input above
/// `limits.max_input_bytes`, more than `limits.max_table_rows` records, more than `limits.max_table_columns` cells in one or too long a cell;
/// [`ImportError::Malformed`] for a table that is not UTF-8, not a workbook or without the named sheet;
/// [`ImportError::Unsupported`] for a ZIP64 or encrypted workbook.
pub fn read_rows(
    bytes: &[u8],
    format: SourceFormat,
    sheet: &str,
    limits: &Limits,
) -> Result<Vec<Vec<String>>, ImportError> {
    let records = records_of(bytes, format, Some(sheet), limits)?;
    let mut out = Vec::new();
    for (line, cells) in records {
        let any = cells
            .iter()
            .any(|c| !c.text().trim().is_empty() || matches!(c, Cell::Error(_)));
        if !any {
            continue;
        }
        if out.len() >= max_rows(limits) {
            return Err(too_many(ew_interop_api::LimitWhat::RowCount, max_rows(limits)));
        }
        if cells.len() > max_columns(limits) {
            return Err(too_many(
                ew_interop_api::LimitWhat::ColumnCount,
                max_columns(limits),
            ));
        }
        if cells
            .iter()
            .any(|c| c.text().len() > limits.max_text_bytes as usize)
        {
            return Err(ImportError::LimitExceeded {
                say: ew_interop_api::RefuseSay::LimitCell {
                    line: line.into(),
                    limit: u64::from(limits.max_text_bytes).into(),
                }
                .into(),
            });
        }
        out.push(cells.iter().map(|c| sheet_text(c.text(), format)).collect());
    }
    Ok(out)
}

/// The names of the sheets of an XLSX workbook in workbook order, hidden sheets included.
///
/// # Errors
///
/// [`ImportError::LimitExceeded`] for an input above `limits.max_input_bytes`; [`ImportError::Malformed`] for bytes
/// that are not a workbook; [`ImportError::Unsupported`] for a ZIP64 workbook.
pub fn sheet_names(bytes: &[u8], limits: &Limits) -> Result<Vec<String>, ImportError> {
    check_size(bytes, limits)?;
    crate::xlsx::sheet_names(bytes, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A title line without a separator is passed over: the delimiter is the header line's.
    #[test]
    fn the_separator_skips_a_title_line() {
        assert_eq!(csv_separator("Title\nA;B;C\n1;2;3\n"), ';');
        assert_eq!(csv_separator("Title\nA,B,C\n"), ',');
        assert_eq!(
            csv_separator("A;B\n1,2,3,4\n"),
            ';',
            "the first line with a separator decides"
        );
    }

    /// `read_rows` gives every record whole (no header, no cut to its width), text-free records
    /// left out, under the same limits.
    #[test]
    fn read_rows_gives_every_record_whole() {
        let rows = read_rows(
            b"a,b\n\n1,2,3,4\n,\n5\n",
            SourceFormat::Csv,
            "",
            &Limits::default(),
        )
        .unwrap();
        assert_eq!(
            rows,
            vec![
                vec!["a".to_owned(), "b".to_owned()],
                vec!["1".to_owned(), "2".to_owned(), "3".to_owned(), "4".to_owned()],
                vec!["5".to_owned()],
            ]
        );
        let small = Limits {
            max_text_bytes: 2,
            ..Limits::default()
        };
        assert_eq!(
            read_rows(b"a\n123\n", SourceFormat::Csv, "", &small),
            Err(ImportError::LimitExceeded {
                say: ew_interop_api::RefuseSay::LimitCell {
                    line: 2u32.into(),
                    limit: 2u64.into()
                }
                .into()
            })
        );
    }

    /// `max_table_rows` records pass (there is no header row), the next one is refused.
    #[test]
    fn read_rows_takes_max_rows_records_and_refuses_one_more() {
        let rows = read_rows(
            "x\n".repeat(1_000_000).as_bytes(),
            SourceFormat::Csv,
            "",
            &Limits::default(),
        )
        .unwrap();
        assert_eq!(rows.len(), 1_000_000);
        assert_eq!(
            read_rows(
                "x\n".repeat(1_000_000 + 1).as_bytes(),
                SourceFormat::Csv,
                "",
                &Limits::default()
            ),
            Err(ImportError::limit(ew_interop_api::LimitWhat::RowCount, 1_000_000))
        );
    }

    /// The workbook escapes decode left to right; a CSV keeps them.
    #[test]
    fn workbook_escapes_decode() {
        assert_eq!(decode_escapes("a_x000D_\nb"), "a\r\nb");
        assert_eq!(decode_escapes("_x005F_x0041_ and _x"), "_x0041_ and _x");
        assert_eq!(decode_escapes("_x00zz_ _x0041"), "_x00zz_ _x0041");
        assert_eq!(sheet_text("_x000D_", SourceFormat::Csv), "_x000D_");
    }

    /// A CSV reads as its header and its rows; an error value of a workbook reads empty (the `Cell` rule).
    #[test]
    fn read_sheet_gives_headers_and_cell_texts() {
        let t = read_sheet(b"a;b\n1;\n\n3;x\n", SourceFormat::Csv, None, &Limits::default()).unwrap();
        assert_eq!(
            t,
            SheetTable {
                headers: vec!["a".into(), "b".into()],
                rows: vec![vec!["1".into(), String::new()], vec!["3".into(), "x".into()]],
            }
        );
        assert_eq!(Cell::Error("#N/A".into()).text(), "");
        let small = Limits {
            max_input_bytes: 3,
            ..Limits::default()
        };
        assert_eq!(
            read_sheet(b"a,b\n", SourceFormat::Csv, None, &small),
            Err(ImportError::limit(ew_interop_api::LimitWhat::InputSize, 3))
        );
        assert!(matches!(
            sheet_names(b"a,b\n", &Limits::default()),
            Err(ImportError::Malformed { .. })
        ));
    }

    fn csv(text: &str) -> Result<Sheet, ImportError> {
        read_csv(text.as_bytes(), &Limits::default())
    }

    /// The columns are the header row with the first non-empty value below each header.
    #[test]
    fn table_columns_give_headers_and_samples() {
        let input = ew_interop_api::ImportInput::new(
            "list.csv",
            b"Hersteller; Artikel ;Notiz\nSchneider;;\n;A9F74210;x\n".to_vec(),
        )
        .unwrap();
        let cols = table_columns(&input, None, &Limits::default()).unwrap();
        let got: Vec<(&str, &str)> = cols
            .iter()
            .map(|c| (c.header.as_str(), c.sample.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("Hersteller", "Schneider"),
                ("Artikel", "A9F74210"),
                ("Notiz", "x")
            ]
        );
        let empty = ew_interop_api::ImportInput::new("e.csv", b"\n\n".to_vec()).unwrap();
        assert!(matches!(
            table_columns(&empty, None, &Limits::default()),
            Err(ImportError::Malformed { .. })
        ));
    }

    fn texts(s: &Sheet) -> Vec<Vec<&str>> {
        s.rows
            .iter()
            .map(|r| r.cells.iter().map(Cell::text).collect())
            .collect()
    }

    #[test]
    fn the_separator_comes_from_the_header_line() {
        let s = csv("a;b,c;d\n1;2,5;3\n").unwrap();
        assert_eq!(s.headers, ["a", "b,c", "d"]);
        assert_eq!(texts(&s), [["1", "2,5", "3"]]);
        let s = csv("\u{feff}a,b\r\n\"x, y\",\"say \"\"hi\"\"\"\r\n").unwrap();
        assert_eq!(s.headers, ["a", "b"]);
        assert_eq!(texts(&s), [["x, y", "say \"hi\""]]);
    }

    #[test]
    fn quoted_fields_span_lines_and_rows_keep_their_line() {
        let s = csv("a,b\n\n1,\"two\nlines\"\n3\n").unwrap();
        assert_eq!(texts(&s), [vec!["1", "two\nlines"], vec!["3", ""]]);
        assert_eq!(s.rows.iter().map(|r| r.line).collect::<Vec<_>>(), [3, 5]);
    }

    #[test]
    fn broken_csv_is_refused_with_its_line() {
        assert_eq!(
            csv("a,b\n1,\"open\n"),
            Err(malformed(ew_interop_api::RefuseSay::QuoteNotClosed, Some(2)))
        );
        assert_eq!(
            csv("a,b\n\"x\"y,1\n"),
            Err(malformed(
                ew_interop_api::RefuseSay::TextAfterQuote {
                    text: ew_interop_api::Datum::from_file("y")
                },
                Some(2)
            ))
        );
        assert_eq!(
            read_csv(b"a,b\n\xff,1\n", &Limits::default()),
            Err(malformed(ew_interop_api::RefuseSay::TableNotUtf8, Some(2)))
        );
        assert_eq!(
            csv("\n\n"),
            Err(malformed(ew_interop_api::RefuseSay::NoHeaderRow, None))
        );
    }

    #[test]
    fn cells_beyond_the_header_are_counted_not_read() {
        let s = csv("a,b\n1,2,3\n4\n").unwrap();
        assert_eq!(texts(&s), [["1", "2"], ["4", ""]]);
        assert_eq!(s.overhang, 1);
    }

    #[test]
    fn a_cell_above_the_text_limit_refuses_the_table() {
        let limits = Limits {
            max_text_bytes: 4,
            ..Limits::default()
        };
        assert!(matches!(
            read_csv(b"a\n12345\n", &limits),
            Err(ImportError::LimitExceeded { .. })
        ));
    }

    #[test]
    fn a_zip_is_a_workbook() {
        assert_eq!(SourceFormat::detect(b"PK\x03\x04rest"), SourceFormat::Xlsx);
        assert_eq!(SourceFormat::detect(b"a,b\n"), SourceFormat::Csv);
        assert!(matches!(
            read_xlsx(b"PK\x03\x04 not a zip", None, &Limits::default()),
            Err(ImportError::Malformed { .. })
        ));
    }
}
