// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table round trip: a navigator table as a [`Table`]
//! ([`Session::table_export`]), and a round-trip file read back against the project's table of the same key
//! ([`Session::table_import`]), its changed cells compiled by table mode's own rule ([`super::table_edit::compile`]) into
//! one `fields.set_many` ([`Session::apply_table_import`]).
//!
//! **Tables and keys**: `nav:<word>` for every navigator that has a table ([`NavKind::has_table`]),
//! `nav:strips/<strip uuid>` for one strip's rows; the report tables of `ew export` (`block:<uuid>`, `kind:<name>`,
//! `kind:parts_summary/<mode>`); `sql` is never imported. A navigator table is every table row in node order with every
//! column; its rows' IDs are the node keys.
//!
//! **What is editable**: a navigator cell exactly when table mode's [`cell_reason_key`] finds none, except that a
//! strip-editor cell and a potential's defining cell are "edit in the window"; `io_list`'s six columns of
//! [`IO_LIST_ROUTES`] on a channel's row; every other report cell is "derived".
//!
//! **The merge**: the file's rows match the table's by `id` (`kind:io_list` also by station, slot and channel);
//! with an intact `_ew_base` each cell is three-way (only the file changed it: applied; only EW: kept, EW-IMP-302; both,
//! differently: EW-IMP-304, EW's value unless `take_file`), else two-way against the current value. A read-only cell
//! edited is EW-IMP-301, an unknown ID EW-IMP-303, a number a spreadsheet wrote for a text (`1.10` read `1.1`)
//! EW-IMP-305. Each applied cell is parsed as the grid parses it, but that a file's numbers are nobody's
//! typing: either mark before three digits is refused with both readings. The import is pure
//! over the bytes and the session: it reads no file, clock or network, and creates or deletes no record.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fmt;

use crate::commands::{SetFields, SetManyFields};
use ew_commands::Command as _;
use ew_derive::DeviceTag;
use ew_ids::Id;
use ew_import_catalog::sheet::{Cell, read_rows, read_sheet, sheet_names};
use ew_import_catalog::{SourceFormat, TableKind};
use ew_interop_api::ImportError;
use ew_reports::csv::Preset;
use ew_reports::table::{Table, TableCell, TableColumn, TableRow};
use ew_reports::xlsx::{BASE_DIGEST_ROW, BASE_SHEET, EW_FORMAT, EW_SHEET, rows_text};
use ew_reports::{CellType, RowId, RowKey};
use ew_schema::Device;
use serde_json::{Value, json};

use super::fields::{InputError, asked_of_a_file};
use super::navigators::{NavKind, NavNode, NavRole, NavTable, Uuid};
use super::rows::{RowsError, sha256_hex};
use super::table_edit::{
    CellText, CellValue, Gesture, GestureCell, GestureKind, MemberBase, cell_reason_key, compile,
    compose_leaf, define_point, mark_conflicts, opened_language, row_targets, strip_route,
};
use crate::{AnyCommand, CmdError, Receipt, Session, Submit};

/// The editable columns of `io_list`: (column key, route kind, route path), the PLC navigator's routes, the target
/// being the row's channel.
pub const IO_LIST_ROUTES: [(&str, &str, &str); 6] = [
    ("designation", "channel", "designation"),
    ("address", "channel", "address"),
    ("symbol", "channel", "symbol"),
    ("state", "channel", "state"),
    ("target", "channel", "target"),
    ("comment", "channel", "comment"),
];

/// The most changed cells one import applies (`fields.set_many`'s bound).
pub const MAX_IMPORT_CELLS: usize = ew_commands::commands::SET_MANY_MAX_EDITS;

/// Why a table cannot be named or built.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableError {
    /// No table navigator has this word.
    UnknownNavigator(String),
    /// A strip given for another navigator than `strips`.
    StripElsewhere,
    /// No strip of the Terminal strips navigator has this tag (the tags there are).
    UnknownStrip(String, Vec<String>),
    /// More than one strip prints this tag (their full tags).
    AmbiguousStrip(String, Vec<String>),
    /// The key names no table (the key).
    UnknownTable(String),
    /// `sql`: an `ew sql` result is never imported.
    Sql,
    /// The rows of a report table do not derive (the report layer's sentence).
    Rows(String),
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableError::UnknownNavigator(word) => write!(
                f,
                "unknown navigator `{word}` (the table navigators are: {})",
                NavKind::table_words()
            ),
            TableError::StripElsewhere => f.write_str("`--strip` applies to `export table strips`"),
            TableError::UnknownStrip(tag, tags) => write!(
                f,
                "no terminal strip `{tag}` (the strips are: {})",
                tags.join(", ")
            ),
            TableError::AmbiguousStrip(tag, fulls) => write!(
                f,
                "more than one terminal strip has the tag `{tag}` ({}). Name it by its full tag.",
                fulls.join(", ")
            ),
            TableError::UnknownTable(key) => write!(
                f,
                "no table `{key}`. A table is `nav:<navigator>`, `nav:strips/<strip>`, `block:<block>` or \
                 `kind:<kind>`, as `ew export` names it."
            ),
            TableError::Sql => f.write_str(
                "an `ew sql` result is never imported. Import a table that `ew export table` or `ew export report` \
                 wrote.",
            ),
            TableError::Rows(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for TableError {}

impl From<RowsError> for TableError {
    fn from(e: RowsError) -> TableError {
        TableError::Rows(e.to_string())
    }
}

/// How a round-trip file is read.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ImportTableOptions {
    /// The table's key (`--table`): needed for a CSV and for a workbook whose `_ew` names none.
    pub table: Option<String>,
    /// The CSV preset the file was written in (`--preset`): `rfc4180` keeps a leading apostrophe; `excel-nl` reads a
    /// decimal comma in a number column. `None`: `excel-nl` for a `;`-separated file, else `excel-en`.
    pub preset: Option<Preset>,
    /// `--take-file`: a cell changed in both takes the file's value (EW-IMP-304).
    pub take_file: bool,
}

/// Why a round-trip file is refused as a whole.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TableImportError {
    /// The reader refused the bytes.
    Read(ImportError),
    /// A CSV without `--table`.
    CsvNoTable,
    /// A workbook whose `_ew` names no table, without `--table`.
    NoTable,
    /// The `_ew` sheet is of another format (its `format`).
    Format(String),
    /// The file comes from another project (its project's ID).
    OtherProject(String),
    /// The table cannot be built.
    Table(TableError),
    /// The file has no `id` column, and the table is not `kind:io_list`.
    NoIdColumn,
    /// More changed cells than one import applies (their number).
    TooManyCells(usize),
    /// The read panicked on the file named ([`guard_table_read`]).
    Panicked(String),
}

/// The error for a log: a refusal as its plain kind line; the rest in the command line's words.
impl fmt::Display for TableImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableImportError::Read(why) => write!(f, "the file cannot be read: {}", why.say()),
            other => f.write_str(&crate::import::Said::said_by_default(other)),
        }
    }
}

/// The words of the error in `lang`. The window words every variant by its own texts (`table_file.rs`'s
/// `import_error`); here a refusal of the reader is worded in `lang` and the rest, which only the command line shows
/// (`ew import table`), in English, its language.
impl crate::import::Said for TableImportError {
    fn said(&self, lang: &str) -> String {
        match self {
            TableImportError::Read(why) => {
                crate::import::text_in(&ew_checks::rules::imp::unreadable_text(why), lang)
            }
            TableImportError::CsvNoTable => "a CSV names no table. Give `--table <key>`.".to_owned(),
            TableImportError::NoTable => "the workbook names no table. Give `--table <key>`.".to_owned(),
            TableImportError::Format(format) => format!(
                "the workbook is of the format `{format}`, not `{EW_FORMAT}`. Export the table again."
            ),
            TableImportError::OtherProject(id) => format!("the file was exported from another project ({id})"),
            TableImportError::Table(e) => e.to_string(),
            TableImportError::NoIdColumn => "the file has no `id` column, by which its rows are matched. Export \
                 the table as XLSX, or as CSV with `--preset excel-nl`, `excel-en` or `rfc4180`, and keep the \
                 column."
                .to_owned(),
            TableImportError::TooManyCells(n) => {
                format!("{n} changed cells are more than the 10,000 one import applies. Split the file.")
            }
            TableImportError::Panicked(file) => crate::import::Refusal::Panicked { file: file.clone() }.said(lang),
        }
    }
}

impl std::error::Error for TableImportError {}

/// Runs `read`, a table round trip's read of the file `file` ([`Session::table_import`]), inside `catch_unwind`
/// (NFR-REL-12): a panic becomes [`TableImportError::Panicked`] with the file's name. The read is pure
/// over the bytes and the session (`&self`), so a panic leaves the model and the files as they were. The window and
/// `ew import table` call the read through it.
///
/// # Errors
///
/// `read`'s [`TableImportError`], or [`TableImportError::Panicked`].
pub fn guard_table_read<T>(
    file: &str,
    read: impl FnOnce() -> Result<T, TableImportError>,
) -> Result<T, TableImportError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err(TableImportError::Panicked(file.to_owned())))
}

/// What became of one cell of the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellOutcome {
    /// Changed only in the file: applied.
    Applied,
    /// Changed only in EW since the export: EW's value kept (EW-IMP-302).
    Kept,
    /// Changed in both to different values (EW-IMP-304): EW's value kept, or the file's taken with `take_file`.
    Conflict {
        /// Whether the file's value is taken.
        taken: bool,
    },
    /// A read-only cell edited (EW-IMP-301): not applied.
    ReadOnly,
    /// The file's value does not parse, or sets a record another row of the file sets differently: not applied.
    Refused,
}

impl CellOutcome {
    /// The outcome's word (`applied`, `kept`, `conflict`, `taken`, `read-only`, `refused`).
    pub fn word(self) -> &'static str {
        match self {
            CellOutcome::Applied => "applied",
            CellOutcome::Kept => "kept",
            CellOutcome::Conflict { taken: false } => "conflict",
            CellOutcome::Conflict { taken: true } => "taken",
            CellOutcome::ReadOnly => "read-only",
            CellOutcome::Refused => "refused",
        }
    }

    /// Whether the cell goes into the command.
    pub fn applies(self) -> bool {
        matches!(self, CellOutcome::Applied | CellOutcome::Conflict { taken: true })
    }
}

/// One cell of the preview: changed in the file, in EW, or both.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportCell {
    /// The row's ID.
    pub row: String,
    /// The row's label (`-X1031:3`).
    pub row_label: String,
    /// The column's key.
    pub column: String,
    /// The column's label.
    pub column_label: String,
    /// The value as exported (`_ew_base`), `None` without an intact base.
    pub base: Option<String>,
    /// The project's value now.
    pub ew: String,
    /// The file's value.
    pub file: String,
    /// What became of it.
    pub outcome: CellOutcome,
    /// Why a read-only or refused cell is not applied: the read-only reason, the parser's reason, or the row of the
    /// file that sets the same record differently.
    pub reason: Option<crate::Text>,
}

/// One finding of a round trip (doc 15, EW-IMP-301 to -305).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportFinding {
    /// The rule (`EW-IMP-301`).
    pub rule: &'static str,
    /// The row's ID.
    pub row: String,
    /// The column's key, for a cell's finding.
    pub column: Option<String>,
    /// The finding as a sentence.
    pub message: String,
}

/// The counts of a round trip's preview (the window's card, part 3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ImportCounts {
    /// Cells applied (a conflict taken from the file included).
    pub changed: usize,
    /// Cells kept because only EW changed them.
    pub kept: usize,
    /// Cells changed in both.
    pub conflicts: usize,
    /// Cells refused: read-only, unparsable or clashing.
    pub refused: usize,
    /// Rows of the file with an unknown ID.
    pub unknown: usize,
    /// Rows of the table missing from the file.
    pub missing: usize,
}

/// A round-trip file read against the project: the preview and the compiled command.
#[derive(Clone, PartialEq, Debug)]
pub struct TableImport {
    /// The table's key.
    pub table: String,
    /// The session revision it was read against.
    pub rev: u64,
    /// Whether the cells were compared three-way (an intact `_ew_base`).
    pub three_way: bool,
    /// Sentences about the file as a whole (an edited `_ew_base`).
    pub notices: Vec<String>,
    /// What the table's reader says of the file beside its rows. A cell that holds a spreadsheet's error is not
    /// compared.
    pub said: Vec<ew_interop_api::Say>,
    /// The cells, in file row order, then column order.
    pub cells: Vec<ImportCell>,
    /// The findings, in file row order.
    pub findings: Vec<ImportFinding>,
    /// The labels of the table's rows that the file does not have (listed, never deleted).
    pub missing: Vec<String>,
    /// The one `fields.set_many` of the applied cells; `None` when no cell applies.
    pub command: Option<AnyCommand>,
}

impl TableImport {
    /// The preview's counts.
    pub fn counts(&self) -> ImportCounts {
        let mut c = ImportCounts {
            unknown: self.findings.iter().filter(|f| f.rule == "EW-IMP-303").count(),
            missing: self.missing.len(),
            ..ImportCounts::default()
        };
        for cell in &self.cells {
            match cell.outcome {
                CellOutcome::Applied => c.changed += 1,
                CellOutcome::Kept => c.kept += 1,
                CellOutcome::Conflict { taken } => {
                    c.conflicts += 1;
                    if taken {
                        c.changed += 1;
                    }
                }
                CellOutcome::ReadOnly | CellOutcome::Refused => c.refused += 1,
            }
        }
        c
    }
}

/// Why a round trip's command was not committed.
#[derive(Clone, PartialEq, Debug)]
pub enum TableApplyError {
    /// The project changed since the file was read (the revision then and now).
    Stale(u64, u64),
    /// The command failed.
    Command(CmdError),
}

impl fmt::Display for TableApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TableApplyError::Stale(..) => {
                f.write_str("the project changed since the file was read: import the file again")
            }
            TableApplyError::Command(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for TableApplyError {}

/// A table's key, parsed.
enum TableKey {
    Nav(NavKind),
    NavStrip(Uuid),
    Report,
}

fn parse_key(key: &str) -> Result<TableKey, TableError> {
    if key == "sql" {
        return Err(TableError::Sql);
    }
    if let Some(rest) = key.strip_prefix("nav:") {
        if let Some(strip) = rest.strip_prefix("strips/") {
            return strip
                .parse::<Uuid>()
                .map(TableKey::NavStrip)
                .map_err(|_| TableError::UnknownTable(key.to_owned()));
        }
        return NavKind::from_word(rest)
            .filter(|k| k.has_table())
            .map(TableKey::Nav)
            .ok_or_else(|| TableError::UnknownNavigator(rest.to_owned()));
    }
    if key.starts_with("block:") || key.starts_with("kind:") {
        return Ok(TableKey::Report);
    }
    Err(TableError::UnknownTable(key.to_owned()))
}

/// The heading of the column `column` of the table `key`, as its navigator heads it ([`super::navigator_columns`]),
/// which a window renders in its language; `None` for a report table's column, which a window does not round-trip.
pub fn column_heading(key: &str, column: &str) -> Option<crate::Text> {
    let kind = match parse_key(key).ok()? {
        TableKey::Nav(kind) => kind,
        TableKey::NavStrip(_) => NavKind::Strips,
        TableKey::Report => return None,
    };
    super::navigator_columns(kind)
        .into_iter()
        .find(|c| c.key == column)
        .map(|c| c.label)
}

/// A table with what the merge reads beside it: for a navigator table its [`NavTable`] and, per row, the node.
struct Current {
    table: Table,
    nav: Option<NavTable>,
    nodes: Vec<u32>,
}

impl Session {
    /// The key of a navigator's table: `nav:<word>`, or with `strip` (a printed or full tag) `nav:strips/<uuid>`.
    ///
    /// # Errors
    ///
    /// [`TableError::UnknownNavigator`] for a word that is not a table navigator's; [`TableError::StripElsewhere`] for
    /// a strip of another navigator; [`TableError::UnknownStrip`] or
    /// [`TableError::AmbiguousStrip`] for a strip tag that names no strip or two.
    pub fn navigator_table_key(&self, word: &str, strip: Option<&str>) -> Result<String, TableError> {
        let kind = NavKind::from_word(word)
            .filter(|k| k.has_table())
            .ok_or_else(|| TableError::UnknownNavigator(word.to_owned()))?;
        let Some(tag) = strip else {
            return Ok(format!("nav:{}", kind.word()));
        };
        if kind != NavKind::Strips {
            return Err(TableError::StripElsewhere);
        }
        let table = self.navigator_table(NavKind::Strips);
        let q = self.query();
        let strips: Vec<(String, String, Uuid)> = table
            .nodes
            .iter()
            .filter(|n| n.role == NavRole::Strip)
            .filter_map(|n| {
                let id = *n.records.first()?;
                let full = q
                    .get::<DeviceTag>(Id::<Device>::from_uuid(id))
                    .as_ref()
                    .as_ref()
                    .map(|t| t.full.clone())
                    .unwrap_or_default();
                Some((n.label.clone(), full, id))
            })
            .collect();
        let tags: Vec<(String, String)> = strips.iter().map(|(s, f, _)| (s.clone(), f.clone())).collect();
        match super::rows::pick_strip(tag, &tags) {
            Ok(Some(i)) => Ok(format!("nav:strips/{}", strips[i].2)),
            Ok(None) => Err(TableError::UnknownStrip(
                tag.to_owned(),
                strips.into_iter().map(|(s, _, _)| s).collect(),
            )),
            Err(RowsError::AmbiguousStrip(tag, fulls)) => Err(TableError::AmbiguousStrip(tag, fulls)),
            Err(e) => Err(e.into()),
        }
    }

    /// The table of `key`: a navigator's table rows in node order with every column (a column is editable when
    /// it has a `fields.set` route), or a report table as `ew export` writes it (`io_list`'s round-trip columns
    /// editable).
    ///
    /// # Errors
    ///
    /// [`TableError`] for a key that names no table, `sql`, or report rows that do not derive.
    pub fn table_export(&self, key: &str) -> Result<Table, TableError> {
        self.current_table(key, None, None).map(|c| c.table)
    }

    /// [`Session::table_export`] as a CSV in `preset` holds it: derived in the preset's decimal mark
    /// ([`Preset::decimal_comma`]), whatever the project sets.
    ///
    /// # Errors
    ///
    /// As [`Session::table_export`].
    pub fn table_export_csv(&self, key: &str, preset: Preset) -> Result<Table, TableError> {
        self.current_table(key, None, Some(preset.decimal_comma()))
            .map(|c| c.table)
    }

    /// The table of `key` as [`Session::table_export`] gives it, a report table in the language `lang` (an Excel file's,
    /// whose headings are in the project's language too; a CSV's: `None`), with the decimal mark `comma` (a CSV's; a
    /// workbook's: `None`, the project's).
    fn current_table(
        &self,
        key: &str,
        lang: Option<&ew_mltext::LangTag>,
        comma: Option<bool>,
    ) -> Result<Current, TableError> {
        let (kind, strip) = match parse_key(key)? {
            TableKey::Report => {
                let q = self.query();
                let q = comma.and_then(|comma| q.in_mark(comma)).unwrap_or(q);
                let table = super::rows::report_table(&q, key, lang)?;
                return Ok(Current {
                    table,
                    nav: None,
                    nodes: Vec::new(),
                });
            }
            TableKey::Nav(kind) => (kind, None),
            TableKey::NavStrip(strip) => (NavKind::Strips, Some(strip)),
        };
        let nav = self.texts_of(kind, true, comma).render(crate::Text::english);
        let strip_node = match strip {
            None => None,
            Some(id) => Some(
                nav.nodes
                    .iter()
                    .position(|n| n.role == NavRole::Strip && n.records.first() == Some(&id))
                    .ok_or_else(|| TableError::UnknownTable(key.to_owned()))?,
            ),
        };
        let nodes: Vec<u32> = (0..nav.nodes.len())
            .filter(|&i| {
                let n = &nav.nodes[i];
                n.table_row && strip_node.is_none_or(|s| n.parent == u32::try_from(s).ok())
            })
            .map(|i| u32::try_from(i).unwrap_or(u32::MAX))
            .collect();
        let name = match strip_node {
            Some(s) => nav.nodes[s].label.clone(),
            None => kind.word().to_owned(),
        };
        let table = Table {
            name,
            key: key.to_owned(),
            columns: nav
                .columns
                .iter()
                .map(|c| TableColumn {
                    key: c.key.clone(),
                    label: c.label.clone(),
                    cell: CellType::Text,
                    editable: !c.derived && c.route.is_some(),
                })
                .collect(),
            rows: nodes
                .iter()
                .map(|&i| {
                    let n = &nav.nodes[i as usize];
                    TableRow {
                        id: Some(n.key.clone()),
                        heading: false,
                        cells: (0..nav.columns.len())
                            .map(|c| TableCell::Text(n.cells.get(c).cloned().unwrap_or_default()))
                            .collect(),
                    }
                })
                .collect(),
        };
        Ok(Current {
            table,
            nav: Some(nav),
            nodes,
        })
    }

    /// Reads a round-trip file against the project's table of the same key: the preview of every changed cell
    /// with its outcome, the findings EW-IMP-301 to -305, the table's rows missing from the file, and the one
    /// `fields.set_many` of the applied cells. Nothing is committed ([`Session::apply_table_import`] does).
    ///
    /// # Errors
    ///
    /// [`TableImportError`]: unreadable bytes, a CSV or a workbook without a table, a workbook of another format or
    /// project, a table that cannot be built, a file without its `id` column, or more changed cells than one import
    /// applies.
    pub fn table_import(
        &self,
        bytes: &[u8],
        options: &ImportTableOptions,
    ) -> Result<TableImport, TableImportError> {
        let limits = ew_import_catalog::table_limits();
        let read = TableImportError::Read;
        // The reader's size bound first, before any other refusal reads the bytes.
        if bytes.len() as u64 > limits.max_input_bytes {
            return Err(read(ImportError::limit(
                ew_interop_api::LimitWhat::InputSize,
                limits.max_input_bytes,
            )));
        }
        let format = SourceFormat::detect(bytes);
        let mut notices = Vec::new();
        let (key, sheet, base) = match format {
            SourceFormat::Csv => {
                let key = options.table.clone().ok_or(TableImportError::CsvNoTable)?;
                (
                    key,
                    read_sheet(bytes, format, None, TableKind::List, &["id"], &limits).map_err(read)?,
                    None,
                )
            }
            SourceFormat::Xlsx => {
                let names = sheet_names(bytes, &limits).map_err(read)?;
                let ew: Vec<Vec<String>> = if names.iter().any(|n| n == EW_SHEET) {
                    (read_rows(bytes, format, Some(EW_SHEET), &limits)
                        .map_err(read)?
                        .iter())
                    .map(|r| r.texts())
                    .collect()
                } else {
                    Vec::new()
                };
                let value = |k: &str| {
                    ew.iter()
                        .find(|r| r.first().is_some_and(|c| c == k))
                        .and_then(|r| r.get(1).cloned())
                };
                if let Some(f) = value("format").filter(|f| f != EW_FORMAT) {
                    return Err(TableImportError::Format(f));
                }
                let project = self.query().project().id.to_string();
                if let Some(p) = value("project").filter(|p| *p != project) {
                    return Err(TableImportError::OtherProject(p));
                }
                let key = value("table")
                    .filter(|t| !t.is_empty())
                    .or_else(|| options.table.clone())
                    .ok_or(TableImportError::NoTable)?;
                let sheet =
                    read_sheet(bytes, format, None, TableKind::List, &["id"], &limits).map_err(read)?;
                let base = if names.iter().any(|n| n == BASE_SHEET) {
                    let rows: Vec<Vec<String>> = (read_rows(bytes, format, Some(BASE_SHEET), &limits)
                        .map_err(read)?
                        .iter())
                    .map(|r| r.texts())
                    .collect();
                    let base = intact_base(&rows);
                    if base.is_none() {
                        notices.push(
                            "the `_ew_base` sheet of the workbook was changed, so each cell is compared with the \
                             project's value only (two-way)"
                                .to_owned(),
                        );
                    }
                    base
                } else {
                    None
                };
                (key, sheet, base)
            }
        };
        // A workbook's headings are in the project's language, a CSV's in English: the file is read against the same table.
        let lang = match format {
            SourceFormat::Xlsx => ew_derive::print_language(&self.query()),
            SourceFormat::Csv => None,
        };
        // A workbook has no separator and no preset; a CSV read without a preset takes its separator's.
        let preset = sheet.separator.map(|separator| {
            options.preset.unwrap_or(match separator {
                ';' => Preset::ExcelNl,
                _ => Preset::ExcelEn,
            })
        });
        let current = self
            .current_table(&key, lang.as_ref(), preset.map(Preset::decimal_comma))
            .map_err(TableImportError::Table)?;
        let merge = Merge {
            session: self,
            current: &current,
            key: &key,
            lang: lang.as_ref(),
            comma: preset.map_or_else(|| self.decimal_comma(), Preset::decimal_comma),
            other: OnceCell::new(),
            base: base.as_ref(),
            preset,
            take_file: options.take_file,
        };
        let mut import = merge.run(&sheet)?;
        import.notices = notices;
        import.said = sheet
            .above_said()
            .into_iter()
            .chain(sheet.errors_said())
            .collect();
        Ok(import)
    }

    /// Commits a round trip's command: one `fields.set_many`, one transaction and one undo step; `None` when no
    /// cell applies.
    ///
    /// # Errors
    ///
    /// [`TableApplyError::Stale`] when the project changed since the file was read; [`TableApplyError::Command`] when
    /// the command fails.
    pub fn apply_table_import(
        &mut self,
        import: &TableImport,
        submit: Submit,
    ) -> Result<Option<Receipt>, TableApplyError> {
        let now = self.world().rev.0;
        if now != import.rev {
            return Err(TableApplyError::Stale(import.rev, now));
        }
        let Some(cmd) = &import.command else {
            return Ok(None);
        };
        let preview = self.preview_with(cmd, submit).map_err(TableApplyError::Command)?;
        self.commit(preview).map(Some).map_err(TableApplyError::Command)
    }

    /// A target's stored member and the language a field of it opens on ([`opened_language`]), for a composed leaf or
    /// a language text: one record read per target (a fill over hundreds of rows asks it for each).
    pub fn member_base(&self, kind: &str, target: Uuid, member: &str) -> MemberBase {
        let value = self.stored_field_json(kind, target, member);
        let source = self.source_language();
        let language = match &value {
            Some(Value::Object(o)) => opened_language(o, source.as_deref()),
            _ => source.unwrap_or_else(|| "en".to_owned()),
        };
        MemberBase { value, language }
    }

    /// The value `typed`, a value typed in one field of the settable row `path` of `target` of `kind` (an F2 rename, a
    /// form's field), writes: composed onto what the target holds by the leaf rule ([`compose_leaf`]), so a
    /// multi-language text typed through its one-language field writes the language the field opened on and keeps the
    /// others (FT-2515); any other value as it is.
    pub fn typed_value(&self, kind: &str, path: &str, target: Uuid, typed: &Value) -> Value {
        let mltext = super::field_catalogue(kind)
            .and_then(|c| {
                super::fields::spec_of(&c, path).map(|s| matches!(s.ty.inner(), super::FieldType::MlText))
            })
            .unwrap_or(false);
        match mltext {
            true => compose_leaf(path, path, &self.member_base(kind, target, path), typed, true),
            false => None,
        }
        .unwrap_or_else(|| typed.clone())
    }

    /// The command that writes `typed`, a value typed in one field (an F2 rename in a list), into the settable row
    /// `path` of `targets` of `kind`, each target's value by [`Session::typed_value`]: one `fields.set` where every
    /// target gets the same value, else one `fields.set_many`.
    pub fn typed_edit(&self, kind: &str, path: &str, targets: &[Uuid], typed: &Value) -> AnyCommand {
        let mut edits: Vec<(Value, Vec<String>)> = Vec::new();
        for t in targets {
            let value = self.typed_value(kind, path, *t, typed);
            match edits.iter_mut().find(|(v, _)| *v == value) {
                Some((_, ts)) => ts.push(t.to_string()),
                None => edits.push((value, vec![t.to_string()])),
            }
        }
        match edits.as_slice() {
            [(value, ts)] => AnyCommand::named::<SetFields>(
                json!({"kind": kind, "targets": ts, "path": path, "value": value}),
            ),
            _ => AnyCommand::named::<SetManyFields>(json!({ "edits": edits
                .iter()
                .map(|(value, ts)| json!({"kind": kind, "targets": ts, "path": path, "value": value}))
                .collect::<Vec<_>>() })),
        }
    }
}

/// The base of an `_ew_base` sheet read whole: its header's column keys, and per row ID the cells under them; `None`
/// when the digest row is missing or the digest does not match the rows (an edited base).
#[derive(Clone, PartialEq, Eq, Debug)]
struct Base {
    columns: Vec<String>,
    rows: BTreeMap<String, Vec<String>>,
}

fn intact_base(rows: &[Vec<String>]) -> Option<Base> {
    let (last, body) = rows.split_last()?;
    if last.first().map(String::as_str) != Some(BASE_DIGEST_ROW) {
        return None;
    }
    let digest = last.get(1)?;
    let header = body.first()?;
    let width = header.len();
    // A row read back ends at its last cell: pad it to the header's width, as the writer's text has every cell.
    let padded: Vec<Vec<String>> = body
        .iter()
        .map(|r| {
            let mut r = r.clone();
            r.resize(width.max(r.len()), String::new());
            r
        })
        .collect();
    if sha256_hex(rows_text(&padded).as_bytes()) != *digest {
        return None;
    }
    Some(Base {
        columns: header.iter().skip(1).cloned().collect(),
        rows: padded
            .iter()
            .skip(1)
            .filter_map(|r| Some((r.first()?.clone(), r.iter().skip(1).cloned().collect())))
            .collect(),
    })
}

/// The merge of one file against one table.
struct Merge<'a> {
    session: &'a Session,
    current: &'a Current,
    key: &'a str,
    /// The language and the decimal mark `current` is derived in.
    lang: Option<&'a ew_mltext::LangTag>,
    comma: bool,
    /// `current` with the other decimal mark, derived once a column no reader reads differs.
    other: OnceCell<Option<Current>>,
    base: Option<&'a Base>,
    /// The CSV preset; `None` for a workbook.
    preset: Option<Preset>,
    take_file: bool,
}

/// One cell the merge compiles: its preview index and the gesture cell.
struct Pending {
    at: usize,
    cell: GestureCell,
}

impl Merge<'_> {
    fn run(&self, sheet: &ew_import_catalog::sheet::SheetTable) -> Result<TableImport, TableImportError> {
        let table = &self.current.table;
        let io_list = self.key == "kind:io_list";
        let id_col = sheet.headers.iter().position(|h| h == "id");
        if id_col.is_none() && !io_list {
            return Err(TableImportError::NoIdColumn);
        }
        // Each file column to the table's column of its label (the k-th one of a label the table has twice).
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        let columns: Vec<Option<usize>> = sheet
            .headers
            .iter()
            .enumerate()
            .map(|(i, h)| {
                if Some(i) == id_col {
                    return None;
                }
                let k = seen.entry(h.as_str()).or_insert(0);
                let found = table
                    .columns
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.label == *h)
                    .nth(*k)
                    .map(|(c, _)| c);
                *k += 1;
                found
            })
            .collect();
        let by_id: BTreeMap<&str, usize> = table
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((r.id.as_deref()?, i)))
            .collect();
        let point_of = |cells: &dyn Fn(&str) -> Option<String>| -> Option<(String, String, String)> {
            Some((cells("station")?, cells("slot")?, cells("channel")?))
        };
        // The station by its name in the list and by its short tag, which a file of a person's own may hold.
        let mut by_point: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
        if io_list {
            let q = self.session.query();
            let none = ew_derive::ResolvedStructure::default();
            let short: BTreeMap<String, String> = (q.devices().ids())
                .map(|d| {
                    (
                        ew_derive::list_tag(&q, d, None, &none),
                        ew_derive::short_tag(&q, d),
                    )
                })
                .collect();
            let col = |k: &str| table.columns.iter().position(|c| c.key == k);
            for (i, r) in table.rows.iter().enumerate() {
                let get = |k: &str| -> Option<String> { Some(r.cells.get(col(k)?)?.text().to_owned()) };
                let Some((station, slot, channel)) = point_of(&get) else {
                    continue;
                };
                let tag = short.get(&station).filter(|t| **t != station).cloned();
                for station in tag.into_iter().chain([station]) {
                    let point = (station, slot.clone(), channel.clone());
                    by_point.entry(point).or_default().push(i);
                }
            }
        }
        let mut import = TableImport {
            table: self.key.to_owned(),
            rev: self.session.world().rev.0,
            three_way: self.base.is_some(),
            notices: Vec::new(),
            said: Vec::new(),
            cells: Vec::new(),
            findings: Vec::new(),
            missing: Vec::new(),
            command: None,
        };
        let mut matched = vec![false; table.rows.len()];
        let mut pending: Vec<Pending> = Vec::new();
        for row in &sheet.rows {
            let line = usize::try_from(row.line).unwrap_or(usize::MAX);
            let file_row = row.texts();
            let file_cells = &row.cells;
            let id = id_col.map_or("", |c| file_row.get(c).map_or("", |s| s.trim()));
            let row = if id.is_empty() {
                // A heading row; for `kind:io_list` a row matched by (station, slot, channel).
                let get = |k: &str| -> Option<String> {
                    let c = table.columns.iter().position(|x| x.key == k)?;
                    let f = columns.iter().position(|x| *x == Some(c))?;
                    Some(self.text(file_row.get(f).map_or("", String::as_str), &table.columns[c]))
                };
                match point_of(&get).and_then(|p| by_point.get(&p)).map(Vec::as_slice) {
                    Some([r]) => *r,
                    _ => continue,
                }
            } else {
                match by_id.get(id) {
                    Some(r) => *r,
                    None => {
                        import.findings.push(ImportFinding {
                            rule: "EW-IMP-303",
                            row: id.to_owned(),
                            column: None,
                            message: format!(
                                "the row {id} of the file is not in the project's table (deleted since the export?). \
                                 Nothing of it is imported."
                            ),
                        });
                        continue;
                    }
                }
            };
            matched[row] = true;
            for (f, c) in columns.iter().enumerate() {
                let Some(c) = *c else { continue };
                // An error is no value of the file: the project's stays.
                if matches!(file_cells.get(f), Some(Cell::Error(_))) {
                    continue;
                }
                let raw = file_row.get(f).map_or("", String::as_str);
                self.cell(&mut import, &mut pending, line, row, c, raw);
            }
        }
        import.missing = (0..table.rows.len())
            .filter(|&r| !matched[r] && !table.rows[r].heading && table.rows[r].id.is_some())
            .map(|r| self.row_label(r))
            .collect();
        self.compile(&mut import, pending)?;
        Ok(import)
    }

    /// The file's text of a cell in `column` as the table writes it: a CSV's guard apostrophe dropped (not in
    /// `rfc4180`), an `excel-nl` decimal comma read as a point in a number column where the cell is a number alone.
    fn text(&self, raw: &str, column: &TableColumn) -> String {
        let Some(preset) = self.preset else {
            return raw.to_owned();
        };
        let mut t = raw.to_owned();
        if preset != Preset::Rfc4180
            && let Some(rest) = raw.strip_prefix('\'')
            && rest.starts_with(['=', '+', '-', '@', '\t', '\r'])
        {
            t = rest.to_owned();
        }
        if preset == Preset::ExcelNl && matches!(column.cell, CellType::Number | CellType::Qty) {
            let point = t.replace(',', ".");
            if point.trim().parse::<f64>().is_ok() {
                t = point;
            }
        }
        t
    }

    /// The label of table row `r`: a terminal's `<strip>:<terminal>`, another navigator row's label, an I/O row's
    /// module and channel, another report row's first cell.
    fn row_label(&self, r: usize) -> String {
        let table = &self.current.table;
        let row = &table.rows[r];
        if let (Some(nav), Some(&i)) = (&self.current.nav, self.current.nodes.get(r)) {
            let node = &nav.nodes[i as usize];
            if node.role == NavRole::Terminal {
                let strip = node.cells.first().map_or("", String::as_str);
                return format!("{strip}:{}", node.label);
            }
            return node.label.clone();
        }
        let cell = |k: &str| {
            table
                .columns
                .iter()
                .position(|c| c.key == k)
                .and_then(|c| row.cells.get(c))
                .map_or("", TableCell::text)
        };
        if self.key == "kind:io_list" {
            return format!("{} channel {}", cell("module"), cell("channel"));
        }
        row.cells.first().map_or("", TableCell::text).to_owned()
    }

    /// The route and targets of an editable cell (row `r`, column `c`), or the text key of why it is read-only in a
    /// round trip.
    fn route(&self, r: usize, c: usize) -> Result<((String, String), Vec<Uuid>), &'static str> {
        let table = &self.current.table;
        if let (Some(nav), Some(&i)) = (&self.current.nav, self.current.nodes.get(r)) {
            let node: &NavNode = &nav.nodes[i as usize];
            if strip_route(nav, node, c).is_some() {
                return Err(key!("table-reason-window"));
            }
            if let Some(reason) = cell_reason_key(nav, node, c) {
                return Err(reason);
            }
            let Some((kind, path)) = nav.columns[c].route.clone() else {
                return Err(key!("table-reason-no-command"));
            };
            let targets = row_targets(node, &kind, &path);
            if targets.is_empty() || define_point(node, &kind).is_some() {
                // A potential's defining cell is defined in the window.
                return Err(key!("table-reason-window"));
            }
            return Ok(((kind, path), targets));
        }
        let channel = table.rows[r]
            .id
            .as_deref()
            .and_then(|id| RowId::parse(id).ok())
            .and_then(|id| match id.0.first() {
                Some(RowKey::Entity(u)) => Some(*u),
                _ => None,
            });
        match (self.reader(c), channel) {
            (Some((kind, path)), Some(channel)) => Ok(((kind.to_owned(), path.to_owned()), vec![channel])),
            (Some(_), None) => Err(key!("table-no-record")),
            (None, _) => Err(key!("table-reason-derived")),
        }
    }

    /// The route whose reader reads a file's cell of column `c`; `None` for a column the program works out.
    fn reader(&self, c: usize) -> Option<(&str, &str)> {
        if let Some(nav) = &self.current.nav {
            return (nav.columns[c].route.as_ref()).map(|(kind, path)| (kind.as_str(), path.as_str()));
        }
        let column = &self.current.table.columns[c];
        (IO_LIST_ROUTES.iter())
            .find(|(k, _, _)| self.key == "kind:io_list" && *k == column.key)
            .map(|&(_, kind, path)| (kind, path))
    }

    /// What `text`, read by the reader of (`kind`, `path`) as a writer of the mark `comma`, sets: its value, and for a
    /// potential the other members it sets with it (an emptied voltage takes its AC or DC along).
    fn read(
        &self,
        kind: &str,
        path: &str,
        text: &str,
        comma: bool,
    ) -> Result<(Value, Vec<(String, Value)>), InputError> {
        if kind == "potential_def" {
            let mut values = self.session.potential_values_of(path, text, comma)?.into_iter();
            let own = values.next().map_or(Value::Null, |(_, v)| v);
            return Ok((own, values.collect()));
        }
        let parsed = self.session.parse_field(kind, path, text, Some(comma))?;
        Ok((parsed.value, Vec::new()))
    }

    /// What `text`, a cell of the file, holds for the reader of (`kind`, `path`): a value, two readings
    /// ([`InputError::Ambiguous`]) or neither. Nobody typed a file's cell, so it is read as a writer of either mark
    /// reads it, and where one of the two asks which number is meant, the cell has two (doc 16 §6.3).
    fn cell_value(
        &self,
        kind: &str,
        path: &str,
        text: &str,
    ) -> Result<(Value, Vec<(String, Value)>), InputError> {
        let project = self.session.decimal_comma();
        let [own, other] = [project, !project].map(|comma| self.read(kind, path, text, comma));
        match (own, other) {
            (Ok(value), Ok(_)) => Ok(value),
            (Err(why), Err(_)) => Err(why),
            (Ok(_), Err(why)) | (Err(why), Ok(_)) => Err(asked_of_a_file(text, project).err().unwrap_or(why)),
        }
    }

    /// Whether `a`, a cell of the file or of its base, holds the value of `b`, a text the program wrote for the cell at
    /// row `r`, column `c`: the same text, or one value as the column's reader reads them, so `2.5`, `2,5` and `2,50`
    /// are one cross-section. A cell that reads two ways is no stored value by its number. The project's value is also
    /// itself as the other decimal mark writes it.
    fn same(&self, r: usize, c: usize, a: &str, b: &str) -> bool {
        let (a, b) = (a.trim(), b.trim());
        if a == b {
            return true;
        }
        if let Some((kind, path)) = self.reader(c)
            && let (Ok(a), Ok(b)) = (
                self.cell_value(kind, path, a),
                self.read(kind, path, b, self.comma),
            )
        {
            return a == b;
        }
        let row = &self.current.table.rows[r];
        let ew = row.cells.get(c).map_or("", TableCell::text);
        b == ew.trim()
            && (self.other.get_or_init(|| {
                (self.session)
                    .current_table(self.key, self.lang, Some(!self.comma))
                    .ok()
            }))
            .as_ref()
            .and_then(|o| o.table.rows.get(r).filter(|o| o.id == row.id))
            .and_then(|o| o.cells.get(c))
            .is_some_and(|o| o.text().trim() == a)
    }

    /// One cell of a matched row: its preview line and finding, and the gesture cell when it applies.
    fn cell(
        &self,
        import: &mut TableImport,
        pending: &mut Vec<Pending>,
        file_line: usize,
        r: usize,
        c: usize,
        raw: &str,
    ) {
        let table = &self.current.table;
        let column = &table.columns[c];
        let row = &table.rows[r];
        let id = row.id.clone().unwrap_or_default();
        let ew = row.cells.get(c).map_or("", TableCell::text).to_owned();
        let file = self.text(raw, column);
        let base: Option<String> = self.base.and_then(|b| {
            let at = b.columns.iter().position(|k| *k == column.key)?;
            b.rows
                .get(&id)
                .map(|cells| cells.get(at).cloned().unwrap_or_default())
        });
        let reference = base.as_deref().unwrap_or(&ew);
        let file_changed = !self.same(r, c, &file, reference);
        let ew_changed = base.as_deref().is_some_and(|b| !self.same(r, c, b, &ew));
        if !file_changed && !ew_changed {
            return;
        }
        let row_label = self.row_label(r);
        let what = format!("{} of {row_label}", column.label);
        let mut line = ImportCell {
            row: id.clone(),
            row_label,
            column: column.key.clone(),
            column_label: column.label.clone(),
            base: base.clone(),
            ew: ew.clone(),
            file: file.clone(),
            outcome: CellOutcome::Applied,
            reason: None,
        };
        let finding = |rule: &'static str, message: String| ImportFinding {
            rule,
            row: id.clone(),
            column: Some(column.key.clone()),
            message,
        };
        if !file_changed {
            line.outcome = CellOutcome::Kept;
            import.findings.push(finding(
                "EW-IMP-302",
                format!("{what} was changed in the project since the export. The project's value is kept."),
            ));
            import.cells.push(line);
            return;
        }
        if ew_changed && self.same(r, c, &file, &ew) {
            // Changed in both to the same value: nothing to do.
            return;
        }
        let route = match self.route(r, c) {
            Ok(route) => route,
            Err(reason) => {
                line.outcome = CellOutcome::ReadOnly;
                line.reason = Some(crate::keyed(reason, Vec::new()));
                import.findings.push(finding(
                    "EW-IMP-301",
                    format!(
                        "{what} is read-only in a round trip ({}). The file's value is not imported.",
                        reason_words(reason)
                    ),
                ));
                import.cells.push(line);
                return;
            }
        };
        let ((kind, path), targets) = route;
        // A name typed with its sign is taken as the window takes it, then the column's reader reads the text.
        let text = match kind.as_str() {
            "potential_def" => Ok(Cow::Borrowed(file.as_str())),
            _ => self.session.typed_for(&kind, &path, &targets, &file),
        };
        let read = text.and_then(|text| self.cell_value(&kind, &path, &text));
        // A cell that reads two ways is not imported, so it is not said to be.
        if is_lossy(&file, reference) && !matches!(read, Err(InputError::Ambiguous { .. })) {
            import.findings.push(finding(
                "EW-IMP-305",
                format!(
                    "{what} reads \"{file}\" where the export wrote \"{reference}\". A spreadsheet stored the text as a \
                     number. \"{file}\" is imported."
                ),
            ));
        }
        if ew_changed {
            line.outcome = CellOutcome::Conflict {
                taken: self.take_file,
            };
            let kept = if self.take_file {
                "The file's value is taken."
            } else {
                "The project's value is kept (`--take-file` takes the file's)."
            };
            import.findings.push(finding(
                "EW-IMP-304",
                format!("{what} was changed in the project and in the file. {kept}"),
            ));
            if !self.take_file {
                import.cells.push(line);
                return;
            }
        }
        let (value, extra) = match read {
            Ok((value, extra)) => (CellValue::Valid(value), extra),
            Err(e) => {
                line.outcome = CellOutcome::Refused;
                line.reason = Some(e.why_in_column(&file));
                import.cells.push(line);
                return;
            }
        };
        let at = import.cells.len();
        import.cells.push(line.clone());
        pending.push(Pending {
            at,
            cell: GestureCell {
                row: id,
                row_label: line.row_label,
                row_number: file_line,
                column: column.key.clone(),
                column_label: crate::Text::bare(column.label.as_str()),
                text: file,
                route: Some((kind, path)),
                targets,
                value,
                conflict: None,
                dropped: false,
                define: None,
                extra,
                define_clash: false,
                define_unnamed: false,
            },
        });
    }

    /// Compiles the applicable cells into one `fields.set_many` (the rule); a cell that sets a record an earlier row
    /// of the file sets to another value is refused.
    fn compile(&self, import: &mut TableImport, pending: Vec<Pending>) -> Result<(), TableImportError> {
        if pending.len() > MAX_IMPORT_CELLS {
            return Err(TableImportError::TooManyCells(pending.len()));
        }
        let ats: Vec<usize> = pending.iter().map(|p| p.at).collect();
        let mut gesture = Gesture {
            kind: GestureKind::Paste,
            nav: self.current.nav.as_ref().map_or(NavKind::Plc, |n| n.kind),
            cells: pending.into_iter().map(|p| p.cell).collect(),
            ignored: Vec::new(),
        };
        mark_conflicts(&mut gesture);
        for (cell, at) in gesture.cells.iter().zip(&ats) {
            // In table mode's words of a cell that clashes with an earlier row.
            if cell.conflict.is_some()
                && let Some(CellText::Key(key, args)) = cell.reason_text()
            {
                let line = &mut import.cells[*at];
                line.outcome = CellOutcome::Refused;
                line.reason = Some(crate::keyed(key, args.iter().map(crate::TextArg::from).collect()));
            }
        }
        let compiled = compile(
            &gesture,
            &mut |k, t, m| self.session.member_base(k, t, m),
            &|_, _| None,
            &|def| self.session.potential_definitions(def),
        );
        import.command = compiled.map(|c| {
            if c.command.name == SetFields::NAME {
                AnyCommand::named::<SetManyFields>(json!({ "edits": [c.command.params] }))
            } else {
                c.command
            }
        });
        Ok(())
    }
}

/// Whether the file's text is a number a spreadsheet made of the exported text (EW-IMP-305): both read as the same
/// number, and the texts differ (`1.10` read `1.1`).
fn is_lossy(file: &str, exported: &str) -> bool {
    let number = |t: &str| t.trim().parse::<f64>().ok().filter(|f| f.is_finite());
    file.trim() != exported.trim() && number(file).is_some() && number(file) == number(exported)
}

/// The English words of a read-only reason key, as the CLI prints a round trip's findings: the key's text of the
/// window's en-GB locale file.
pub fn reason_words(key: &str) -> &'static str {
    crate::text_english(key).unwrap_or("not editable in this table")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A CSV's guard apostrophe is dropped before `=+-@`, tab and CR only, and never in `rfc4180`; the lossy rule.
    #[test]
    fn the_csv_guard_and_the_lossy_rule() {
        assert!(is_lossy("1.1", "1.10"));
        assert!(!is_lossy("1.2", "1.10"));
        assert!(!is_lossy("x", "1.10"));
        assert!(!is_lossy("1.1", "1.1"));
    }

    /// An `_ew_base` sheet whose digest matches its rows is intact, an edited one is not.
    #[test]
    fn an_edited_base_is_detected() {
        let rows = vec![
            vec!["id".to_owned(), "label".to_owned(), "state".to_owned()],
            vec!["e:1".to_owned(), "Pump".to_owned()],
        ];
        let digest = sha256_hex(b"id\tlabel\tstate\ne:1\tPump\t\n");
        let mut sheet = rows.clone();
        sheet.push(vec![BASE_DIGEST_ROW.to_owned(), digest.clone()]);
        let base = intact_base(&sheet).unwrap();
        assert_eq!(base.columns, ["label", "state"]);
        assert_eq!(base.rows["e:1"], ["Pump", ""]);
        sheet[1][1] = "Fan".to_owned();
        assert_eq!(intact_base(&sheet), None);
        assert_eq!(intact_base(&rows), None, "no digest row");
    }
}
