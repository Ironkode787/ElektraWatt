// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two table readers: CSV (UTF-8 with or without a byte-order mark, `,` or `;` found from the first lines,
//! RFC 4180 quoting) and XLSX ([`crate::xlsx`], the first or the named sheet, each cell as its displayed text; a
//! formula's cached value is read and never evaluated). [`read_rows`] gives every row that holds something with its
//! 1-based line (CSV) or row number (XLSX), as a person finds it in the file; [`read_sheet`] finds the header among
//! them and gives the rows below it.

use ew_interop_api::{Datum, ImportError, Limits, Say, SheetSay};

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

/// What a table file is, which says its header row where no row holds a name the reader knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableKind {
    /// A list (parts, instruments, tags, an exported list): its first row.
    List,
    /// An EPLAN report, which often starts with a title: the fullest row, the earliest on a tie.
    Report,
}

/// The rows of a file, from the first, among which the header is looked for; the lines among which the separator is.
const HEADER_SEARCH: usize = 20;

/// A cell: its text, or the error value a workbook stored (`#N/A`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cell {
    /// The cell's displayed text.
    Text(String),
    /// The error value.
    Error(String),
}

impl Cell {
    /// The cell's text; empty for an error value, which is no text of a person's.
    pub(crate) fn text(&self) -> &str {
        match self {
            Cell::Text(t) => t,
            Cell::Error(_) => "",
        }
    }

    /// What the cell shows: its text, or the error value.
    pub fn shown(&self) -> &str {
        match self {
            Cell::Text(t) | Cell::Error(t) => t,
        }
    }
}

/// A row of a table file that holds something.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableRow {
    /// Where a person finds the row in the file: a CSV's line as a text editor counts it (the first of a row whose
    /// quoted cell spans lines), a workbook's row number.
    pub line: u32,
    /// The cells.
    pub cells: Vec<Cell>,
}

impl TableRow {
    /// Each cell's text, as an import reads it: a spreadsheet's error is empty, so that no name, type or number is made
    /// of it ([`SheetTable::errors_said`] tells of it).
    pub fn texts(&self) -> Vec<String> {
        self.cells.iter().map(|c| c.text().to_owned()).collect()
    }
}

/// The records of a file as its format reads them: (line, cells).
type Records = Vec<(u32, Vec<Cell>)>;

/// A table of a file: its header row and the rows below it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SheetTable {
    /// The header row's line ([`TableRow::line`]).
    pub header_line: u32,
    /// The separator of a CSV; `None` for a workbook.
    pub separator: Option<char>,
    /// The header row, each cell trimmed (empty for a column without a name).
    pub headers: Vec<String>,
    /// The rows below it that hold something, one cell per header column: a missing cell is empty, one beyond the last
    /// header is not read. A row that repeats the header, as a report prints it on each page, is not one of them.
    pub rows: Vec<TableRow>,
    /// Rows with cells beyond the last header (their values are not read).
    pub overhang: usize,
    /// The rows above the header that hold something (a title, or data sorted above the column names): none is read.
    pub above: usize,
}

impl SheetTable {
    /// The rows as (line, texts), as a reader of another crate takes them.
    pub fn text_rows(&self) -> Vec<(u32, Vec<String>)> {
        self.rows.iter().map(|r| (r.line, r.texts())).collect()
    }

    /// That rows above the column names were not read, as a finding; `None` where the names head the file.
    pub fn above_said(&self) -> Option<Say> {
        let count = self.above.into();
        (self.above > 0).then(|| SheetSay::RowsAbove { count }.into())
    }

    /// A finding for each cell of a named column that holds a spreadsheet's error, with its row and its column.
    pub fn errors_said(&self) -> Vec<Say> {
        let mut said = Vec::new();
        for row in &self.rows {
            for (cell, header) in row.cells.iter().zip(&self.headers) {
                if let Cell::Error(error) = cell
                    && !header.is_empty()
                {
                    said.push(Say::from(SheetSay::ErrorCell {
                        row: row.line.into(),
                        column: Datum::from_file(header),
                        error: Datum::from_file(error),
                    }));
                }
            }
        }
        said
    }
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

// -------------------------------------------------------------------------------------------------------------------
// CSV

/// The separator of a CSV: of its first [`HEADER_SEARCH`] lines, the mark (`;` or `,`) that stands in more of them
/// outside quotes. On a tie the first line that holds both decides: `,` where it has at least as many commas as
/// semicolons, else `;`. A quote opens a quoted cell only at the cell's start, as the reader has it.
fn csv_separator(text: &str) -> char {
    // The commas and the semicolons of each line.
    let mut lines = vec![(0usize, 0usize)];
    let (mut quoted, mut starts) = (false, true);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' && chars.next_if_eq(&'"').is_none() {
                quoted = false;
            }
            continue;
        }
        let last = lines.len() - 1;
        match c {
            '"' => quoted = starts,
            ',' => lines[last].0 += 1,
            ';' => lines[last].1 += 1,
            '\n' if lines.len() == HEADER_SEARCH => break,
            '\n' => lines.push((0, 0)),
            _ => {}
        }
        starts = matches!(c, ',' | ';' | '\n');
    }
    let commas = lines.iter().filter(|l| l.0 > 0).count();
    let semicolons = lines.iter().filter(|l| l.1 > 0).count();
    let both = lines.iter().find(|l| l.0 > 0 && l.1 > 0);
    let comma = commas > semicolons || commas == semicolons && both.is_some_and(|l| l.0 >= l.1);
    if comma { ',' } else { ';' }
}

/// The separator and the records (line, cells) of CSV text: UTF-8, an optional byte-order mark, `,` or `;`, fields
/// quoted with `"` (a doubled `""` inside a quoted field is one quote; a quoted field may span lines), lines ended by
/// LF or CR LF.
fn csv_records(bytes: &[u8], limits: &Limits) -> Result<(char, Records), ImportError> {
    let text = std::str::from_utf8(bytes).map_err(|e| {
        let line = bytes[..e.valid_up_to()].iter().filter(|b| **b == b'\n').count() + 1;
        malformed(ew_interop_api::RefuseSay::TableNotUtf8, u32::try_from(line).ok())
    })?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let sep = csv_separator(text);
    let mut records: Records = Vec::new();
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
    Ok((sep, records))
}

/// One column of a parts table as the column-mapping step shows it: its header and a sample value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableColumn {
    /// The header, trimmed (empty for a column without one).
    pub header: String,
    /// The first non-empty value under the header, trimmed; empty when the column has none.
    pub sample: String,
}

/// The columns of the table `input` (the window's column-mapping step), read by the reader [`crate::parse_parts`]
/// uses ([`read_sheet`]), under the same limits: CSV, or the XLSX `sheet` (the first when `None`). `names` are the
/// headers of the column map saved for the file, none where no map is saved; then its `kind` says the header row.
///
/// # Errors
///
/// As [`read_sheet`].
pub fn table_columns(
    input: &ew_interop_api::ImportInput,
    sheet: Option<&str>,
    kind: TableKind,
    names: &[&str],
    limits: &Limits,
) -> Result<Vec<TableColumn>, ImportError> {
    let bytes = input.bytes();
    let table = read_sheet(bytes, SourceFormat::detect(bytes), sheet, kind, names, limits)?;
    Ok(table
        .headers
        .iter()
        .enumerate()
        .map(|(i, header)| TableColumn {
            header: header.clone(),
            sample: table
                .rows
                .iter()
                .map(|r| r.cells.get(i).map_or("", Cell::text).trim())
                .find(|t| !t.is_empty())
                .unwrap_or_default()
                .to_owned(),
        })
        .collect())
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

/// The separator of a CSV and the rows of a table that hold something. The limits are applied here: the input size
/// before anything is read, then the cells of a row and the bytes of a cell. A workbook's `_xHHHH_` escapes are decoded
/// (`_x000D_` a carriage return, `_x005F_` a `_`).
fn rows_of(
    bytes: &[u8],
    format: SourceFormat,
    sheet: Option<&str>,
    limits: &Limits,
) -> Result<(Option<char>, Vec<TableRow>), ImportError> {
    check_size(bytes, limits)?;
    let (separator, records) = match format {
        SourceFormat::Csv => {
            let (separator, records) = csv_records(bytes, limits)?;
            (Some(separator), records)
        }
        SourceFormat::Xlsx => (None, crate::xlsx::read(bytes, sheet, limits)?),
    };
    let mut rows = Vec::new();
    for (line, mut cells) in records {
        let holds = |c: &Cell| !c.text().trim().is_empty() || matches!(c, Cell::Error(_));
        if !cells.iter().any(holds) {
            continue;
        }
        if cells.len() > max_columns(limits) {
            return Err(too_many(
                ew_interop_api::LimitWhat::ColumnCount,
                max_columns(limits),
            ));
        }
        if cells
            .iter()
            .any(|c| c.shown().len() > limits.max_text_bytes as usize)
        {
            return Err(ImportError::LimitExceeded {
                say: ew_interop_api::RefuseSay::LimitCell {
                    line: line.into(),
                    limit: u64::from(limits.max_text_bytes).into(),
                }
                .into(),
            });
        }
        if format == SourceFormat::Xlsx {
            for cell in &mut cells {
                let (Cell::Text(t) | Cell::Error(t)) = cell;
                if t.contains("_x") {
                    *t = decode_escapes(t);
                }
            }
        }
        rows.push(TableRow { line, cells });
    }
    Ok((separator, rows))
}

/// Every row of a table in `format` that holds something, with its line: CSV, or the XLSX sheet named `sheet` (the
/// first when `None`; a CSV has one table and takes no name). No header and no cut to one, so the round trip's
/// key/value sheets (`_ew`, `_ew_base`) read with every cell; a workbook row ends at its last cell.
///
/// # Errors
///
/// [`ImportError::LimitExceeded`] for an input above `limits.max_input_bytes`, more than `limits.max_table_rows` rows,
/// more than `limits.max_table_columns` cells in one or too long a cell; [`ImportError::Malformed`] for a table that is
/// not UTF-8, not a workbook or without the named sheet; [`ImportError::Unsupported`] for a ZIP64 or encrypted
/// workbook.
pub fn read_rows(
    bytes: &[u8],
    format: SourceFormat,
    sheet: Option<&str>,
    limits: &Limits,
) -> Result<Vec<TableRow>, ImportError> {
    let (_, rows) = rows_of(bytes, format, sheet, limits)?;
    if rows.len() > max_rows(limits) {
        return Err(too_many(ew_interop_api::LimitWhat::RowCount, max_rows(limits)));
    }
    Ok(rows)
}

/// Which of `rows` is the header, the row of column names: of the first [`HEADER_SEARCH`], the one that holds most of
/// `names` (trimmed, case aside; the earliest on a tie). Where none holds any, the row the `kind` of table says.
fn header_row(rows: &[TableRow], kind: TableKind, names: &[&str]) -> Option<usize> {
    let head = &rows[..rows.len().min(HEADER_SEARCH)];
    let fold = |t: &str| t.trim().to_lowercase();
    let names: Vec<String> = names.iter().map(|n| fold(n)).filter(|n| !n.is_empty()).collect();
    // The first of the rows that have most of what `count` counts.
    let first_most = |count: &dyn Fn(&TableRow) -> usize| {
        let counts: Vec<usize> = head.iter().map(count).collect();
        let most = counts.iter().copied().max()?;
        let at = counts.iter().position(|c| *c == most)?;
        Some((at, most))
    };
    let (named, held) = first_most(&|r| {
        let cells: Vec<String> = r.cells.iter().map(|c| fold(c.text())).collect();
        names.iter().filter(|n| cells.contains(n)).count()
    })?;
    if held > 0 {
        return Some(named);
    }
    match kind {
        TableKind::List => Some(0),
        TableKind::Report => {
            first_most(&|r| r.cells.iter().filter(|c| !c.text().trim().is_empty()).count()).map(|(at, _)| at)
        }
    }
}

/// Whether `row` is the header again.
fn repeats(row: &TableRow, headers: &[String]) -> bool {
    (0..row.cells.len().max(headers.len())).all(|i| {
        row.cells.get(i).map_or("", |c| c.shown().trim()) == headers.get(i).map_or("", String::as_str)
    })
}

/// Reads the table of a file: the rows [`read_rows`] reads, the header found among the first twenty and the rows below
/// it. The header is the row that holds most of `names` (a column map's headers, or a reader's own column names), so
/// that a title above it is passed over; where no row holds one, or none is given, the row its `kind` says
/// ([`TableKind`]). Cells are their displayed text: a number in its shortest form (`1.10` reads `1.1`), a date as its
/// serial number.
///
/// # Errors
///
/// As [`read_rows`], the row limit for the rows below the header; [`ImportError::Malformed`] also for a table without a
/// header row.
pub fn read_sheet(
    bytes: &[u8],
    format: SourceFormat,
    sheet: Option<&str>,
    kind: TableKind,
    names: &[&str],
    limits: &Limits,
) -> Result<SheetTable, ImportError> {
    let (separator, mut rows) = rows_of(bytes, format, sheet, limits)?;
    let Some(at) = header_row(&rows, kind, names) else {
        return Err(malformed(ew_interop_api::RefuseSay::NoHeaderRow, None));
    };
    let below = rows.split_off(at + 1);
    let header = &rows[at];
    let headers: Vec<String> = header.cells.iter().map(|c| c.text().trim().to_owned()).collect();
    if headers.iter().all(String::is_empty) {
        return Err(malformed(
            ew_interop_api::RefuseSay::HeaderRowEmpty,
            Some(header.line),
        ));
    }
    let mut data = Vec::new();
    let mut overhang = 0;
    for mut row in below {
        if repeats(&row, &headers) {
            continue;
        }
        if data.len() == max_rows(limits) {
            return Err(too_many(ew_interop_api::LimitWhat::RowCount, max_rows(limits)));
        }
        if row.cells.len() > headers.len() {
            if row.cells[headers.len()..]
                .iter()
                .any(|c| !c.text().trim().is_empty())
            {
                overhang += 1;
            }
            row.cells.truncate(headers.len());
        }
        row.cells.resize(headers.len(), Cell::Text(String::new()));
        data.push(row);
    }
    Ok(SheetTable {
        header_line: header.line,
        separator,
        headers,
        rows: data,
        overhang,
        above: at,
    })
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

    fn sheet(text: &str, kind: TableKind, names: &[&str]) -> Result<SheetTable, ImportError> {
        read_sheet(
            text.as_bytes(),
            SourceFormat::Csv,
            None,
            kind,
            names,
            &Limits::default(),
        )
    }

    /// The header row and the lines of each shape of a file: the header's line and cells, and each row below it with its
    /// line.
    #[test]
    fn the_header_row_and_the_lines_of_a_file() {
        type Rows<'a> = &'a [(u32, &'a [&'a str])];
        type Case<'a> = (&'a str, &'a str, &'a [&'a str], u32, &'a [&'a str], Rows<'a>);
        let plain: Rows = &[(2, &["1", "2"])];
        let below: Rows = &[(3, &["1", "2"])];
        #[rustfmt::skip]
        let cases: &[Case] = &[
            ("the header on line 1", "a;b\n1;2\n", &[], 1, &["a", "b"], plain),
            ("a title", "Parts list\na;b\n1;2\n", &["a"], 2, &["a", "b"], below),
            ("a title with a comma", "Cabinet A, hall 2\na;b\n1;2\n", &["a"], 2, &["a", "b"], below),
            ("a title with an inch mark", "Rack 19\" left\na;b\n1;2\n", &["a"], 2, &["a", "b"], below),
            ("a title with a semicolon", "Hall 1; east\na,b\n1,2\n", &["a"], 2, &["a", "b"], below),
            ("Excel's separator line", "sep=;\na;b\n1;2\n", &["a"], 2, &["a", "b"], below),
            ("blank lines", "\na;b\n\n1;2\n\n3;4\n", &[], 2, &["a", "b"], &[(4, &["1", "2"]), (6, &["3", "4"])]),
            ("a quoted line break", "a;b\n\"two\nlines\";1\n3;4\n", &[], 1, &["a", "b"],
                &[(2, &["two\nlines", "1"]), (4, &["3", "4"])]),
            ("a byte-order mark and commas", "\u{feff}a,b\r\n\"x; y\",\"say \"\"hi\"\"\"\r\n", &[], 1, &["a", "b"],
                &[(2, &["x; y", "say \"hi\""])]),
            ("a decimal comma", "a;b,c;d\n1;2,5;3\n", &[], 1, &["a", "b,c", "d"], &[(2, &["1", "2,5", "3"])]),
            ("the header again", "a;b\n1;2\na;b\n3;4\n", &[], 1, &["a", "b"], &[(2, &["1", "2"]), (4, &["3", "4"])]),
            ("trailing empty columns", "a;b;;\n1;2;;\n", &[], 1, &["a", "b", "", ""], &[(2, &["1", "2", "", ""])]),
            ("a column without a name", "a;;c\n1;2;3\n", &[], 1, &["a", "", "c"], &[(2, &["1", "2", "3"])]),
            ("only a header", "a;b\n", &[], 1, &["a", "b"], &[]),
            ("a fuller title and the names", "List;-X1;;\nStrip;Terminal\n-X1;1\n", &["strip", "TERMINAL", ""], 2,
                &["Strip", "Terminal"], &[(3, &["-X1", "1"])]),
            ("a comma file with a semicolon in every line", "Part;no,Maker,Note\nA-1,Acme,x; y\n",
                &[], 1, &["Part;no", "Maker", "Note"], &[(2, &["A-1", "Acme", "x; y"])]),
        ];
        for (what, text, names, line, headers, rows) in cases {
            let t = sheet(text, TableKind::List, names).unwrap();
            assert_eq!(
                (t.header_line, &t.headers[..]),
                (*line, &headers.map_owned()[..]),
                "{what}"
            );
            let got: Vec<(u32, Vec<String>)> = t.text_rows();
            let want: Vec<(u32, Vec<String>)> = rows.iter().map(|(l, c)| (*l, c.map_owned())).collect();
            assert_eq!(got, want, "{what}");
        }
        assert_eq!(
            sheet("\n\n;;\n", TableKind::List, &[]),
            Err(malformed(ew_interop_api::RefuseSay::NoHeaderRow, None))
        );
    }

    /// Where no name is known, a file's header is the row version 0.5.0 took, whatever stands in it: a guess that reads
    /// one of these files better reads another one wrong, and a person cannot say which row it is.
    #[test]
    fn a_file_without_a_known_name_keeps_the_header_row_of_0_5_0() {
        use TableKind::{List, Report};
        #[rustfmt::skip]
        let cases: &[(&str, TableKind, &str, u32)] = &[
            ("figures, no title", Report, "Strip;Pin1;Level;Part;L1\n-X1;1;1;P-1;a\n", 1),
            ("figures after a space, a title", Report,
                "Project;Demo;Hall 1;;\nStrip;Pin 1;Level;Part;Field 2\n-X1;1;1;P-1;a\n", 2),
            ("a figure in a word, a title", Report,
                "Project;Demo;Hall 1;;\nStrip;Pin1;Level;Part;Note\n-X1;1;1;P-1;a\n", 2),
            ("mm2, a title one cell short", Report,
                "Project;Demo;Hall 1;Sheet 2;\nStrip;No;mm2;Part;Note\n-X1;1;1;P-1;a\n", 2),
            ("mm\u{b2}, a title one cell short", Report,
                "Project;Demo;Hall 1;Sheet 2;\nStrip;No;mm\u{b2};Part;Note\n-X1;1;1;P-1;a\n", 2),
            ("a title over half of the columns", Report,
                "Project;Demo;Hall 1;;\nStrip;No;Level;Part;Note\n-X1;1;1;P-1;a\n", 2),
            ("L1 and L2, a title over half", Report,
                "Project;Demo;Hall;East;;\nStrip;No;Level;Part;L1;L2\n-X1;1;1;P-1;a;b\n", 2),
            ("a column without a name, a title", Report,
                "Project;Demo;Hall 1;;\nStrip;No;Level;Part;\n-X1;1;1;P-1;a\n", 3),
            ("a column without a name, short rows first", Report,
                "Strip;No;Level;Part;\n-X1;PE;;P x;\n-X1;1;1;P-1;a\n", 3),
            ("a title as full as the names", Report,
                "Project;Demo;Hall 1;Sheet 2;Rev A\nStrip;No;Level;Part;Note\n-X1;1;1;P-1;a\n", 1),
            ("one column", Report, "Strip\n-X1\n-X2\n", 1),
            ("mm2 and a remark without a name", List,
                "Maker;Number;Description;mm2;\nAcme;ZZ-1;Relay;2.5;x\n", 1),
            ("two names over six columns", List, "Maker;Number;;;;\nAcme;ZZ-1;Relay;17.5;a;b\n", 1),
            ("numbers with a space, a remark without a name", List,
                "Maker;Number;Description;\nAcme;AB7 214;Relay;in stock\n", 1),
            ("a remark on a later row", List,
                "Maker;Number;Description;Width\nAcme;AB7 214;Relay;\nAcme;ZZ-2;Relay;17.5;in stock\n", 1),
            ("rows without a figure", List, "Maker;Number;Description\nAcme;RELAY;red\n", 1),
            ("rows without a figure, a remark without a name", List,
                "Maker;Number;Description;\nAcme;RELAY;red;fast\n", 1),
            ("a title over a parts list", List,
                "My parts;hall;rev A;\nMaker;Number;Description;Width\nAcme;ZZ-1;Relay;17.5\n", 1),
        ];
        for (what, kind, text, line) in cases {
            assert_eq!(sheet(text, *kind, &[]).unwrap().header_line, *line, "{what}");
        }
    }

    trait Owned {
        fn map_owned(&self) -> Vec<String>;
    }

    impl Owned for [&str] {
        fn map_owned(&self) -> Vec<String> {
            self.iter().map(|t| (*t).to_owned()).collect()
        }
    }

    /// `max_table_rows` records pass (there is no header row), the next one is refused; too long a cell names its line,
    /// and too large an input is refused unread.
    #[test]
    fn read_rows_takes_max_rows_records_and_refuses_one_more() {
        let limits = Limits {
            max_table_rows: 3,
            ..Limits::default()
        };
        let read = |csv: &[u8]| read_rows(csv, SourceFormat::Csv, None, &limits).map(|rows| rows.len());
        assert_eq!(read(b"x\nx\nx\n"), Ok(3));
        assert_eq!(
            read(b"x\nx\nx\nx\n"),
            Err(ImportError::limit(ew_interop_api::LimitWhat::RowCount, 3))
        );
        let small = Limits {
            max_text_bytes: 2,
            ..Limits::default()
        };
        assert_eq!(
            read_rows(b"a\n\n123\n", SourceFormat::Csv, None, &small),
            Err(ImportError::LimitExceeded {
                say: ew_interop_api::RefuseSay::LimitCell {
                    line: 3u32.into(),
                    limit: 2u64.into()
                }
                .into()
            })
        );
        let tiny = Limits {
            max_input_bytes: 3,
            ..Limits::default()
        };
        assert_eq!(
            read_sheet(b"a,b\n", SourceFormat::Csv, None, TableKind::List, &[], &tiny),
            Err(ImportError::limit(ew_interop_api::LimitWhat::InputSize, 3))
        );
        assert!(matches!(
            sheet_names(b"a,b\n", &Limits::default()),
            Err(ImportError::Malformed { .. })
        ));
    }

    /// The workbook escapes decode left to right; a CSV keeps them.
    #[test]
    fn workbook_escapes_decode() {
        assert_eq!(decode_escapes("a_x000D_\nb"), "a\r\nb");
        assert_eq!(decode_escapes("_x005F_x0041_ and _x"), "_x0041_ and _x");
        assert_eq!(decode_escapes("_x00zz_ _x0041"), "_x00zz_ _x0041");
        let rows = read_rows(b"_x000D_\n", SourceFormat::Csv, None, &Limits::default()).unwrap();
        assert_eq!(rows[0].texts(), ["_x000D_"]);
    }

    fn csv(text: &str) -> Result<SheetTable, ImportError> {
        sheet(text, TableKind::List, &[])
    }

    /// The columns are the header row with the first non-empty value below each header.
    #[test]
    fn table_columns_give_headers_and_samples() {
        let input = ew_interop_api::ImportInput::new(
            "list.csv",
            b"Hersteller; Artikel ;Notiz\nSchneider;;\n;A9F74210;x\n".to_vec(),
        )
        .unwrap();
        let cols = table_columns(&input, None, TableKind::List, &[], &Limits::default()).unwrap();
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
            table_columns(&empty, None, TableKind::List, &[], &Limits::default()),
            Err(ImportError::Malformed { .. })
        ));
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
            read_rows(b"a,b\n\xff,1\n", SourceFormat::Csv, None, &Limits::default()),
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
        assert_eq!(
            s.rows.iter().map(TableRow::texts).collect::<Vec<_>>(),
            [["1", "2"], ["4", ""]]
        );
        assert_eq!(s.overhang, 1);
    }

    #[test]
    fn a_zip_is_a_workbook() {
        assert_eq!(SourceFormat::detect(b"PK\x03\x04rest"), SourceFormat::Xlsx);
        assert_eq!(SourceFormat::detect(b"a,b\n"), SourceFormat::Csv);
        assert!(matches!(
            read_rows(
                b"PK\x03\x04 not a zip",
                SourceFormat::Xlsx,
                None,
                &Limits::default()
            ),
            Err(ImportError::Malformed { .. })
        ));
    }
}
