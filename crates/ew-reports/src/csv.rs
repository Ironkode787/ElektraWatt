// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The CSV text of a report block's rows (doc 09 §1.3; `ew export cables|bom`).
//!
//! One writer for every consumer: the CLI exports and the tests' expected files are all this
//! function over [`RowSet`]. The `ew` dialect is: UTF-8, LF line ends,
//! a header line, a field quoted exactly when it contains `,`, `"`, LF or CR or begins or ends with a space,
//! quotes doubled. The first column is `row`: `data` for a data row and `heading` for every other kind; the
//! other columns are the block's columns, headed by their English labels and holding the printed cells (a gauge as
//! given, `14 AWG`, where a page prints its area too) in the project's language ([`crate::render::render`]).
//!
//! **The presets** ([`table_csv`] over a [`Table`]): `excel-nl` (`;`, a decimal comma in number cells,
//! a UTF-8 byte-order mark, CR LF), `excel-en` (`,`, a decimal point, a byte-order mark, CR LF) and `rfc4180` (`,`,
//! CR LF, no byte-order mark, values verbatim). They write the `id` column first (a CSV has no hidden column; a
//! heading row's is empty) and no `row` column, and quote a field exactly when it holds the delimiter, `"`, CR or LF
//! (RFC 4180), quotes doubled. **The guard** (NFR-SEC-17, doc 09 §4.6): in `excel-nl` and `excel-en` a text cell (and a
//! header) whose first character is `=`, `+`, `-`, `@`, tab or CR gets a leading apostrophe; a number cell never does;
//! `ew` and `rfc4180` never alter a value. [`CsvOptions`] overrides the preset's byte-order mark and line end
//! (FR-EXP-003); the encoding is UTF-8 only. The `ew` dialect stays the default ([`Preset::Ew`]): [`rows_csv`],
//! byte for byte, which [`restyle`] gives another byte-order mark or line end.

use ew_derive::Q;

use crate::render::{RenderOptions, render};
use crate::rowset::{Cell, QtyUnit, RowKind, RowSet};
use crate::table::{Table, TableCell};

/// One field of the `ew` CSV dialect.
pub fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) || s.starts_with(' ') || s.ends_with(' ') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

/// The printed cells of row `i` of `set` (in the project's language, no page); a gauge as given, as every export writes it
/// ([`QtyUnit::Gauge`]).
pub fn row_texts(q: &Q, set: &RowSet, i: usize) -> Vec<String> {
    texts(q, set, i, &RenderOptions::default())
}

/// [`row_texts`] for a table of the window ([`RenderOptions::window`]).
pub fn window_texts(q: &Q, set: &RowSet, i: usize) -> Vec<String> {
    let options = RenderOptions {
        window: true,
        ..RenderOptions::default()
    };
    texts(q, set, i, &options)
}

fn texts(q: &Q, set: &RowSet, i: usize, options: &RenderOptions) -> Vec<String> {
    set.rows[i]
        .cells
        .iter()
        .map(|c| match c {
            Cell::Qty(_, QtyUnit::Gauge(gauge)) => gauge.clone(),
            c => render(q, c, options),
        })
        .collect()
}

/// The printed rows of a block as CSV: the header (`row` and the column labels), then `data` or `heading` and
/// the printed cells of every row.
pub fn rows_csv(q: &Q, set: &RowSet) -> String {
    let mut out = String::new();
    let header: Vec<String> = std::iter::once("row".to_owned())
        .chain(set.columns.iter().map(|c| csv_field(c.english())))
        .collect();
    out.push_str(&header.join(","));
    out.push('\n');
    for i in 0..set.rows.len() {
        let kind = if set.rows[i].kind == RowKind::Data {
            "data"
        } else {
            "heading"
        };
        let cells: Vec<String> = std::iter::once(kind.to_owned())
            .chain(row_texts(q, set, i).iter().map(|t| csv_field(t)))
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

/// A CSV dialect of the row exports.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preset {
    /// The `ew` dialect (the default): [`rows_csv`].
    Ew,
    /// `;`, a decimal comma, a byte-order mark, CR LF, the guard.
    ExcelNl,
    /// `,`, a decimal point, a byte-order mark, CR LF, the guard.
    ExcelEn,
    /// `,`, CR LF, no byte-order mark, values verbatim.
    Rfc4180,
}

impl Preset {
    /// Every preset, in the order the refusal names them.
    pub const ALL: [Preset; 4] = [Preset::Ew, Preset::ExcelNl, Preset::ExcelEn, Preset::Rfc4180];

    /// The preset's name (`--preset <name>`).
    pub fn name(self) -> &'static str {
        match self {
            Preset::Ew => "ew",
            Preset::ExcelNl => "excel-nl",
            Preset::ExcelEn => "excel-en",
            Preset::Rfc4180 => "rfc4180",
        }
    }

    /// The preset named `name`.
    pub fn parse(name: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The field delimiter.
    fn delimiter(self) -> char {
        if self == Preset::ExcelNl { ';' } else { ',' }
    }

    /// Whether the preset writes a byte-order mark.
    fn bom(self) -> bool {
        matches!(self, Preset::ExcelNl | Preset::ExcelEn)
    }

    /// The preset's line end.
    fn line_end(self) -> LineEnd {
        if self == Preset::Ew {
            LineEnd::Lf
        } else {
            LineEnd::Crlf
        }
    }

    /// The preset of a file for a spreadsheet in a place that writes a decimal comma (`comma`), else a point.
    pub fn spreadsheet(comma: bool) -> Preset {
        if comma { Preset::ExcelNl } else { Preset::ExcelEn }
    }

    /// Whether the numbers of the preset's file have a decimal comma: its mark goes with its delimiter, so a
    /// spreadsheet reads both (`excel-nl`); every other file has a point, for a program or an English spreadsheet.
    pub fn decimal_comma(self) -> bool {
        self == Preset::ExcelNl
    }

    /// Whether the preset guards text cells against formula injection.
    fn guards(self) -> bool {
        matches!(self, Preset::ExcelNl | Preset::ExcelEn)
    }
}

/// The line end of a CSV.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineEnd {
    /// LF.
    Lf,
    /// CR LF.
    Crlf,
}

impl LineEnd {
    /// The name (`--line-end <name>`).
    pub fn name(self) -> &'static str {
        match self {
            LineEnd::Lf => "lf",
            LineEnd::Crlf => "crlf",
        }
    }

    /// The line end named `name`.
    pub fn parse(name: &str) -> Option<LineEnd> {
        [LineEnd::Crlf, LineEnd::Lf]
            .into_iter()
            .find(|l| l.name() == name)
    }

    fn text(self) -> &'static str {
        match self {
            LineEnd::Lf => "\n",
            LineEnd::Crlf => "\r\n",
        }
    }
}

/// How a CSV is written: a preset, and the byte-order mark and line end that override it (`--bom`, `--line-end`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CsvOptions {
    /// The preset.
    pub preset: Preset,
    /// The byte-order mark (`--bom on|off`); `None`: the preset's.
    pub bom: Option<bool>,
    /// The line end (`--line-end crlf|lf`); `None`: the preset's.
    pub line_end: Option<LineEnd>,
}

impl CsvOptions {
    /// The options of `preset` alone.
    pub fn preset(preset: Preset) -> CsvOptions {
        CsvOptions {
            preset,
            bom: None,
            line_end: None,
        }
    }

    /// Whether the CSV starts with a byte-order mark.
    pub fn writes_bom(&self) -> bool {
        self.bom.unwrap_or_else(|| self.preset.bom())
    }

    /// The CSV's line end.
    pub fn writes_line_end(&self) -> LineEnd {
        self.line_end.unwrap_or_else(|| self.preset.line_end())
    }
}

impl Default for CsvOptions {
    fn default() -> CsvOptions {
        CsvOptions::preset(Preset::Ew)
    }
}

/// `csv`, a text in the `ew` dialect (LF record ends, no byte-order mark), with a byte-order mark when `bom` and its
/// record ends written as `line_end`; a line break inside a quoted field is kept as it is.
pub fn restyle(csv: &str, bom: bool, line_end: LineEnd) -> String {
    let mut out = String::with_capacity(csv.len() + csv.len() / 16 + 3);
    if bom {
        out.push('\u{feff}');
    }
    let mut quoted = false;
    for c in csv.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                out.push(c);
            }
            '\n' if !quoted => out.push_str(line_end.text()),
            c => out.push(c),
        }
    }
    out
}

/// The CSV of `table` in `options`' preset (the module documentation): for [`Preset::Ew`] the `ew` layout (`row`
/// first, `data` or `heading`, the cells' texts), for the others the `id` column first.
pub fn table_csv(table: &Table, options: &CsvOptions) -> String {
    let preset = options.preset;
    let end = options.writes_line_end().text();
    let mut out = String::new();
    if options.writes_bom() {
        out.push('\u{feff}');
    }
    let field = |text: &str, guard: bool| -> String {
        if preset == Preset::Ew {
            return csv_field(text);
        }
        if guard && preset.guards() && text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            quoted(&format!("'{text}"), preset.delimiter())
        } else {
            quoted(text, preset.delimiter())
        }
    };
    let delimiter = preset.delimiter().to_string();
    let first = if preset == Preset::Ew { "row" } else { "id" };
    let header: Vec<String> = std::iter::once(first.to_owned())
        .chain(table.columns.iter().map(|c| field(&c.label, true)))
        .collect();
    out.push_str(&header.join(&delimiter));
    out.push_str(end);
    for row in &table.rows {
        let lead = match (preset, row.heading) {
            (Preset::Ew, true) => "heading".to_owned(),
            (Preset::Ew, false) => "data".to_owned(),
            _ => field(row.id.as_deref().unwrap_or_default(), false),
        };
        let cells: Vec<String> = std::iter::once(lead)
            .chain(row.cells.iter().map(|c| match c {
                TableCell::Number(n) if preset == Preset::ExcelNl => field(&n.replace('.', ","), false),
                TableCell::Number(n) | TableCell::Date(n) => field(n, false),
                TableCell::Text(t) => field(t, true),
            }))
            .collect();
        out.push_str(&cells.join(&delimiter));
        out.push_str(end);
    }
    out
}

/// A label file's CSV (doc 13 §5.4): UTF-8 with a byte-order mark, CR LF, `rows` (the header first) with `delimiter`,
/// a field quoted exactly when it holds the delimiter, `"`, CR or LF, and every value as it is: never the formula
/// guard, which a label program would print.
pub fn label_csv(rows: &[Vec<String>], delimiter: char) -> String {
    let mut out = String::from('\u{feff}');
    for row in rows {
        let cells: Vec<String> = row.iter().map(|t| quoted(t, delimiter)).collect();
        out.push_str(&cells.join(&delimiter.to_string()));
        out.push_str(LineEnd::Crlf.text());
    }
    out
}

/// A field of a preset: quoted when it holds the delimiter, `"`, CR or LF (RFC 4180), quotes doubled.
fn quoted(text: &str, delimiter: char) -> String {
    if text.contains([delimiter, '"', '\r', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rowset::CellType;
    use crate::table::{TableColumn, TableRow};

    fn table(cells: Vec<TableCell>) -> Table {
        Table {
            name: "t".into(),
            key: "sql".into(),
            columns: cells
                .iter()
                .enumerate()
                .map(|(i, _)| TableColumn {
                    key: format!("c{i}"),
                    label: format!("C{i}"),
                    cell: CellType::Text,
                    editable: false,
                })
                .collect(),
            rows: vec![
                TableRow {
                    id: Some("e:1".into()),
                    heading: false,
                    cells,
                },
                TableRow {
                    id: None,
                    heading: true,
                    cells: vec![TableCell::Text("-X1".into())],
                },
            ],
        }
    }

    /// The Excel presets guard a text cell that starts like a formula, quoted as RFC 4180 asks;
    /// `rfc4180` writes it verbatim; a number cell is never guarded.
    #[test]
    fn the_excel_presets_guard_text_and_never_numbers() {
        let t = table(vec![
            TableCell::Text("=HYPERLINK(\"x\")".into()),
            TableCell::Text("-3X1".into()),
            TableCell::Number("-1.5".into()),
        ]);
        assert_eq!(
            table_csv(&t, &CsvOptions::preset(Preset::ExcelNl)),
            "\u{feff}id;C0;C1;C2\r\ne:1;\"'=HYPERLINK(\"\"x\"\")\";'-3X1;-1,5\r\n;'-X1\r\n"
        );
        assert_eq!(
            table_csv(&t, &CsvOptions::preset(Preset::ExcelEn)),
            "\u{feff}id,C0,C1,C2\r\ne:1,\"'=HYPERLINK(\"\"x\"\")\",'-3X1,-1.5\r\n,'-X1\r\n"
        );
        assert_eq!(
            table_csv(&t, &CsvOptions::preset(Preset::Rfc4180)),
            "id,C0,C1,C2\r\ne:1,\"=HYPERLINK(\"\"x\"\")\",-3X1,-1.5\r\n,-X1\r\n"
        );
    }

    /// `--bom` and `--line-end` override the preset.
    #[test]
    fn options_override_the_preset() {
        let t = table(vec![TableCell::Text("a;b".into())]);
        let options = CsvOptions {
            preset: Preset::ExcelNl,
            bom: Some(false),
            line_end: Some(LineEnd::Lf),
        };
        assert_eq!(table_csv(&t, &options), "id;C0\ne:1;\"a;b\"\n;'-X1\n");
        assert_eq!(
            table_csv(&t, &CsvOptions::default()),
            "row,C0\ndata,a;b\nheading,-X1\n"
        );
    }

    /// A label file keeps a value that starts like a formula as it is, quotes a field with the delimiter, and writes
    /// a byte-order mark and CR LF.
    #[test]
    fn a_label_file_writes_values_as_they_are() {
        let rows = vec![
            vec!["Text 1".to_owned(), "For".to_owned()],
            vec!["-X1011:L1".to_owned(), "101.1 at -101Q1:1; a".to_owned()],
        ];
        assert_eq!(
            label_csv(&rows, ';'),
            "\u{feff}Text 1;For\r\n-X1011:L1;\"101.1 at -101Q1:1; a\"\r\n"
        );
        assert_eq!(
            label_csv(&rows, ','),
            "\u{feff}Text 1,For\r\n-X1011:L1,101.1 at -101Q1:1; a\r\n"
        );
    }

    #[test]
    fn restyle_changes_record_ends_only() {
        let csv = "a,\"two\nlines\"\nb,c\n";
        assert_eq!(restyle(csv, false, LineEnd::Lf), csv);
        assert_eq!(
            restyle(csv, true, LineEnd::Crlf),
            "\u{feff}a,\"two\nlines\"\r\nb,c\r\n"
        );
    }

    #[test]
    fn presets_and_line_ends_parse_their_names() {
        for p in Preset::ALL {
            assert_eq!(Preset::parse(p.name()), Some(p));
        }
        assert_eq!(Preset::parse("excel"), None);
        assert_eq!(LineEnd::parse("crlf"), Some(LineEnd::Crlf));
        assert_eq!(LineEnd::parse("lf"), Some(LineEnd::Lf));
        assert_eq!(LineEnd::parse("cr"), None);
    }

    #[test]
    fn fields_are_quoted_exactly_when_needed() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field(" lead"), "\" lead\"");
        assert_eq!(csv_field("trail "), "\"trail \"");
        assert_eq!(csv_field("two\nlines"), "\"two\nlines\"");
        assert_eq!(csv_field(""), "");
    }
}
