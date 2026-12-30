// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The JSON results of the `ew` subcommands (doc 17 §3.1, FR-EXT-024).
//!
//! Every subcommand that prints a result takes `--json`: stdout is then one JSON object whose first member is
//! `"$schema": "ew.<command>-result/1"` (the command's words joined by `-`). Each result is a type here (or, for
//! `ew check` and `ew sql`, in the crate that builds it: [`CheckResult`], [`SqlResult`]); the type is the schema, so
//! the printed object and its published schema (the user guide's reference, `cargo xtask gen`) cannot drift.
//! [`RESULTS`] lists every result; [`schema_files`] renders the schema files, [`schema_text`] one of them.
//!
//! [`to_text`] prints a result: two-space indentation, members in byte-wise key order (`$schema` sorts first), LF and
//! a final newline, so one result always prints to the same bytes.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use ew_checks::report::CheckResult;
pub use ew_sqlview::SqlResult;

/// One published result schema: its name and its type's schema. The subcommand that prints it names it in its
/// `Leaf` (`bin/ew`); a flag's own result (`--repair` of `ew fmt`) is named by the flag's word after the command's
/// (`ew.fmt-repair-result/1`).
#[derive(Clone, Copy, Debug)]
pub struct ResultSchema {
    /// The schema name, `ew.<command>-result/<n>`.
    pub name: &'static str,
    schema: fn() -> Value,
}

impl ResultSchema {
    /// The JSON Schema document (draft 2020-12) of the result: the type's schema with the name as its `title` and
    /// as the `const` of `$schema`.
    pub fn schema(&self) -> Value {
        let mut schema = (self.schema)();
        if let Value::Object(map) = &mut schema {
            map.insert("title".into(), Value::String(self.name.into()));
            if let Some(Value::Object(props)) = map.get_mut("properties") {
                props.insert(
                    "$schema".into(),
                    serde_json::json!({ "const": self.name, "description": "The name of this schema." }),
                );
            }
        }
        schema
    }

    /// The published file name: `ew.check-result/1` → `ew.check-result-1.schema.json`.
    pub fn file_name(&self) -> String {
        file_name(self.name)
    }
}

/// The published file name of the result schema `name` (`ew.check-result/1` → `ew.check-result-1.schema.json`).
pub fn file_name(name: &str) -> String {
    format!("{}.schema.json", name.replace('/', "-"))
}

pub(crate) fn schema_of<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

// The schema name of every result type of this module is a constant of the type (`ApplyResult::SCHEMA`; the rows
// of `export cables`, `bom` and `wires` share one type, as do the two PLC imports). The two results built in another
// crate keep its constant, named here:

/// `ew check --json` ([`CheckResult`]).
pub const CHECK: &str = ew_checks::report::JSON_SCHEMA;
/// `ew sql --json` ([`SqlResult`]).
pub const SQL: &str = ew_sqlview::SQL_RESULT_SCHEMA;

/// Every published result schema, in name order.
pub const RESULTS: &[ResultSchema] = &[
    ResultSchema {
        name: ApplyResult::SCHEMA,
        schema: schema_of::<ApplyResult>,
    },
    ResultSchema {
        name: CHECK,
        schema: schema_of::<CheckResult>,
    },
    ResultSchema {
        name: CommandsResult::SCHEMA,
        schema: schema_of::<CommandsResult>,
    },
    ResultSchema {
        name: DiffResult::SCHEMA,
        schema: schema_of::<DiffResult>,
    },
    ResultSchema {
        name: ExportRowsResult::BOM,
        schema: schema_of::<ExportRowsResult>,
    },
    ResultSchema {
        name: ExportRowsResult::CABLES,
        schema: schema_of::<ExportRowsResult>,
    },
    ResultSchema {
        name: ExportDxfResult::SCHEMA,
        schema: schema_of::<ExportDxfResult>,
    },
    ResultSchema {
        name: ExportEwzResult::SCHEMA,
        schema: schema_of::<ExportEwzResult>,
    },
    ResultSchema {
        name: ExportPdfResult::SCHEMA,
        schema: schema_of::<ExportPdfResult>,
    },
    ResultSchema {
        name: ExportPngResult::SCHEMA,
        schema: schema_of::<ExportPngResult>,
    },
    ResultSchema {
        name: ExportReportResult::SCHEMA,
        schema: schema_of::<ExportReportResult>,
    },
    ResultSchema {
        name: ExportSvgResult::SCHEMA,
        schema: schema_of::<ExportSvgResult>,
    },
    ResultSchema {
        name: ExportTableResult::SCHEMA,
        schema: schema_of::<ExportTableResult>,
    },
    ResultSchema {
        name: ExportTerminalsResult::SCHEMA,
        schema: schema_of::<ExportTerminalsResult>,
    },
    ResultSchema {
        name: ExportRowsResult::WIRES,
        schema: schema_of::<ExportRowsResult>,
    },
    ResultSchema {
        name: ExtractResult::SCHEMA,
        schema: schema_of::<ExtractResult>,
    },
    ResultSchema {
        name: FmtRepairResult::SCHEMA,
        schema: schema_of::<FmtRepairResult>,
    },
    ResultSchema {
        name: FmtResult::SCHEMA,
        schema: schema_of::<FmtResult>,
    },
    ResultSchema {
        name: ImportCsvResult::SCHEMA,
        schema: schema_of::<ImportCsvResult>,
    },
    ResultSchema {
        name: ImportPartsResult::SCHEMA,
        schema: schema_of::<ImportPartsResult>,
    },
    ResultSchema {
        name: ImportPlcResult::AML,
        schema: schema_of::<ImportPlcResult>,
    },
    ResultSchema {
        name: ImportPlcResult::XLSX,
        schema: schema_of::<ImportPlcResult>,
    },
    ResultSchema {
        name: ImportQetResult::SCHEMA,
        schema: schema_of::<ImportQetResult>,
    },
    ResultSchema {
        name: ImportTableResult::SCHEMA,
        schema: schema_of::<ImportTableResult>,
    },
    ResultSchema {
        name: LayoutResult::SCHEMA,
        schema: schema_of::<LayoutResult>,
    },
    ResultSchema {
        name: LibCreateResult::SCHEMA,
        schema: schema_of::<LibCreateResult>,
    },
    ResultSchema {
        name: LibImportPartsResult::SCHEMA,
        schema: schema_of::<LibImportPartsResult>,
    },
    ResultSchema {
        name: LibImportQetElementsResult::SCHEMA,
        schema: schema_of::<LibImportQetElementsResult>,
    },
    ResultSchema {
        name: LibIndexResult::SCHEMA,
        schema: schema_of::<LibIndexResult>,
    },
    ResultSchema {
        name: LibListResult::SCHEMA,
        schema: schema_of::<LibListResult>,
    },
    ResultSchema {
        name: LibSearchResult::SCHEMA,
        schema: schema_of::<LibSearchResult>,
    },
    ResultSchema {
        name: MergeResolveResult::SCHEMA,
        schema: schema_of::<MergeResolveResult>,
    },
    ResultSchema {
        name: PlcStatusResult::SCHEMA,
        schema: schema_of::<PlcStatusResult>,
    },
    ResultSchema {
        name: PrintResult::SCHEMA,
        schema: schema_of::<PrintResult>,
    },
    ResultSchema {
        name: QueriesResult::SCHEMA,
        schema: schema_of::<QueriesResult>,
    },
    ResultSchema {
        name: QueryResult::SCHEMA,
        schema: schema_of::<QueryResult>,
    },
    ResultSchema {
        name: RecoverResult::SCHEMA,
        schema: schema_of::<RecoverResult>,
    },
    ResultSchema {
        name: RenderResult::SCHEMA,
        schema: schema_of::<RenderResult>,
    },
    ResultSchema {
        name: RouteResult::SCHEMA,
        schema: schema_of::<RouteResult>,
    },
    ResultSchema {
        name: SqlDumpResult::SCHEMA,
        schema: schema_of::<SqlDumpResult>,
    },
    ResultSchema {
        name: SQL,
        schema: schema_of::<SqlResult>,
    },
    ResultSchema {
        name: VerifyDerivedResult::SCHEMA,
        schema: schema_of::<VerifyDerivedResult>,
    },
    ResultSchema {
        name: VerifyMigrationResult::SCHEMA,
        schema: schema_of::<VerifyMigrationResult>,
    },
];

/// The published result schema named `name`.
pub fn result(name: &str) -> Option<&'static ResultSchema> {
    RESULTS.iter().find(|r| r.name == name)
}

/// The canonical text of a JSON value: two-space indentation, members in byte-wise key order, LF, a final newline.
fn render(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// The text of the published schema file of `name` ([`schema_files`]), or `None` for a name that is not a result.
pub fn schema_text(name: &str) -> Option<String> {
    result(name).map(|r| render(&r.schema()))
}

/// The published result schemas: one `<name>.schema.json` per result, as `(file name, contents)` sorted by file
/// name. Their `index.json`, which names each result's subcommand, is written by the catalogue of `bin/ew`.
pub fn schema_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = RESULTS
        .iter()
        .map(|r| (r.file_name(), render(&r.schema())))
        .collect();
    files.sort();
    files
}

/// A result as `ew … --json` prints it, through a JSON value: two-space indentation, members in byte-wise key order,
/// LF and a final newline.
pub fn to_text<T: Serialize>(result: &T) -> String {
    render(&serde_json::to_value(result).unwrap_or(Value::Null))
}

// ---------------------------------------------------------------------------------------------------------
// The result types

/// `ew import qet --json` ([`IMPORT_QET`]): what the import found; the migration report itself goes to
/// `--report-out`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportQetResult {
    /// [`IMPORT_QET`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The imported file's name (never its path).
    pub source: String,
    /// The records imported.
    pub counts: QetCounts,
    /// The findings of the migration report.
    pub findings: u32,
    /// The connections the import could not keep.
    pub lost_connections: u32,
    /// The findings of the lenient checks run on the import.
    pub lenient_findings: u32,
    /// The pages in page order of the derived model; `null` when the model check failed.
    pub derived_pages: Option<usize>,
    /// Why the model check failed; `null` when it passed (exit 1 otherwise).
    pub model_check_error: Option<String>,
    /// The file the migration report was written to (`--report-out`); `null` without one.
    pub report_out: Option<String>,
}

impl ImportQetResult {
    /// The schema name of `ew import qet --json`.
    pub const SCHEMA: &str = "ew.import-qet-result/1";
}

/// The record counts of an [`ImportQetResult`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QetCounts {
    /// Pages.
    pub pages: usize,
    /// Devices (strips and terminals included).
    pub devices: usize,
    /// Terminal strips.
    pub strips: usize,
    /// Terminals.
    pub terminals: usize,
    /// Functions.
    pub functions: usize,
    /// Representations.
    pub representations: usize,
    /// Connections.
    pub connections: usize,
    /// Junctions.
    pub junctions: usize,
}

/// `ew import parts --json` ([`IMPORT_PARTS`]): the part copies created and skipped; with `--map`, the row counts and
/// the report of the mapped import.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportPartsResult {
    /// [`IMPORT_PARTS`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The table's name.
    pub source: String,
    /// The project-local part copies created.
    pub created: usize,
    /// The parts skipped (the project already has their key).
    pub skipped: usize,
    /// The row counts of a mapped import (`--map`); `null` for the `ew` dialect.
    pub rows: Option<RowCounts>,
    /// The report of a mapped import, one entry per finding; empty for the `ew` dialect.
    pub report: Vec<ReportRow>,
}

impl ImportPartsResult {
    /// The schema name of `ew import parts --json`.
    pub const SCHEMA: &str = "ew.import-parts-result/1";
}

/// The row counts of a mapped parts import.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RowCounts {
    /// New parts.
    pub new: usize,
    /// Updated parts.
    pub updated: usize,
    /// Parts the project holds with other content, which an import into a project leaves as they are; absent for an
    /// import into a library, which updates them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<usize>,
    /// Unchanged parts.
    pub unchanged: usize,
    /// Duplicate rows.
    pub duplicate: usize,
    /// Rejected rows.
    pub rejected: usize,
}

/// The severity of a [`ReportRow`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReportSeverity {
    /// Info.
    Info,
    /// Warning.
    Warning,
    /// Error.
    Error,
}

impl From<crate::import::Severity> for ReportSeverity {
    fn from(severity: crate::import::Severity) -> ReportSeverity {
        match severity {
            crate::import::Severity::Info => ReportSeverity::Info,
            crate::import::Severity::Warning => ReportSeverity::Warning,
            crate::import::Severity::Error => ReportSeverity::Error,
        }
    }
}

impl ReportSeverity {
    /// The word a line of the command line gives it: `info`, `warning`, `error`.
    pub fn word(self) -> &'static str {
        match self {
            ReportSeverity::Info => "info",
            ReportSeverity::Warning => "warning",
            ReportSeverity::Error => "error",
        }
    }
}

/// One finding of a mapped parts import.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportRow {
    /// The finding code (`EW-IMP-002`).
    pub code: String,
    /// The severity.
    pub severity: ReportSeverity,
    /// The table line, where the finding has one.
    pub line: Option<u64>,
    /// What the finding says: the name of its message kind (`catalog-reject-no-part-number`).
    pub kind: String,
    /// The arguments of the message kind by name: a value of the source file or a number.
    pub args: BTreeMap<String, ew_schema::RunArg>,
    /// The message in English, the kind worded with its arguments.
    pub message: String,
}

impl From<&crate::import::ReportEntry> for ReportRow {
    fn from(e: &crate::import::ReportEntry) -> ReportRow {
        let (kind, args) = e.say.stored();
        ReportRow {
            code: e.code.to_string(),
            severity: e.severity.into(),
            line: e.location.as_ref().and_then(|l| l.line).map(u64::from),
            kind,
            args,
            message: crate::import::said_by_default(&e.say),
        }
    }
}

/// `ew sql dump --json` ([`SQL_DUMP`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SqlDumpResult {
    /// [`SQL_DUMP`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The SQLite file written.
    pub out: String,
}

impl SqlDumpResult {
    /// The schema name of `ew sql dump --json`.
    pub const SCHEMA: &str = "ew.sql-dump-result/1";
}

/// `ew export cables|bom --json` ([`EXPORT_CABLES`], [`EXPORT_BOM`]): the CSV in the result, or the file it went to.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportRowsResult {
    /// [`EXPORT_CABLES`], [`EXPORT_BOM`] or [`EXPORT_WIRES`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The rows (data and heading rows, the header line excluded).
    pub rows: usize,
    /// The file the CSV or XLSX was written to (`--out`); `null` without one.
    pub out: Option<String>,
    /// The CSV text when there is no `--out`; `null` with one.
    pub csv: Option<String>,
    /// The format written: `csv` or `xlsx`.
    pub format: Option<String>,
    /// The CSV preset (`ew`, `excel-nl`, `excel-en`, `rfc4180`); `null` for XLSX.
    pub preset: Option<String>,
    /// The session revision the rows were read at.
    pub rev: Option<u64>,
}

impl ExportRowsResult {
    /// The schema name of `ew export cables --json`.
    pub const CABLES: &str = "ew.export-cables-result/1";

    /// The schema name of `ew export bom --json`.
    pub const BOM: &str = "ew.export-bom-result/1";

    /// The schema name of `ew export wires --json`.
    pub const WIRES: &str = "ew.export-wires-result/1";
}

/// `ew export ewz --json` ([`EXPORT_EWZ`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportEwzResult {
    /// [`EXPORT_EWZ`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The `.ewz` file written.
    pub out: String,
    /// The generation packed.
    pub generation: u64,
    /// The files packed: `manifest.json`, the files it lists and the git files present.
    pub files: usize,
    /// The size of the file in bytes.
    pub bytes: u64,
}

impl ExportEwzResult {
    /// The schema name of `ew export ewz --json`.
    pub const SCHEMA: &str = "ew.export-ewz-result/1";
}

/// `ew diff --json` ([`DIFF`]): the records that differ between the two sides.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffResult {
    /// [`DIFF`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// Whether the sides hold the same records.
    pub equal: bool,
    /// The records that differ, in kind and ID order.
    pub changes: Vec<DiffChange>,
}

impl DiffResult {
    /// The schema name of `ew diff --json`.
    pub const SCHEMA: &str = "ew.diff-result/1";
}

/// One record of [`DiffResult`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffChange {
    /// `added`, `removed` or `changed`.
    pub change: String,
    /// The record kind.
    pub kind: String,
    /// The record's ID.
    pub id: String,
    /// The record's label on its own side (a device's tag, a page's folio); empty without one.
    pub label: String,
    /// The changed members of a changed record, in path order.
    pub fields: Vec<DiffField>,
}

/// One changed member of [`DiffChange`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffField {
    /// The member's dotted path.
    pub path: String,
    /// Its value on the first side, the IDs of named records as their labels; absent when the side lacks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Value>,
    /// Its value on the second side, likewise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Value>,
}

/// `ew extract --json` ([`EXTRACT`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtractResult {
    /// [`EXTRACT`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The new project directory.
    pub into: String,
    /// The generation extracted.
    pub generation: u64,
    /// The files written: `manifest.json`, the files it lists and the git files the archive holds.
    pub files: usize,
}

impl ExtractResult {
    /// The schema name of `ew extract --json`.
    pub const SCHEMA: &str = "ew.extract-result/1";
}

/// `ew merge resolve --json` ([`MERGE_RESOLVE`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MergeResolveResult {
    /// [`MERGE_RESOLVE`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The conflict records resolved.
    pub resolved: usize,
    /// The side taken: `ours` or `theirs`.
    pub take: String,
}

impl MergeResolveResult {
    /// The schema name of `ew merge resolve --json`.
    pub const SCHEMA: &str = "ew.merge-resolve-result/1";
}

/// `ew export pdf --json` ([`EXPORT_PDF`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportPdfResult {
    /// [`EXPORT_PDF`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The PDF file written.
    pub out: String,
    /// The pages.
    pub pages: usize,
    /// The links (cross-references and outline targets).
    pub links: usize,
    /// The number of page findings.
    pub findings: usize,
}

impl ExportPdfResult {
    /// The schema name of `ew export pdf --json`.
    pub const SCHEMA: &str = "ew.export-pdf-result/1";
}

/// `ew print --json` ([`PRINT`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrintResult {
    /// [`PRINT`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The adapter that took the print set (`lp`, `viewer`), or `file` when `--out` wrote it.
    pub adapter: String,
    /// The printer named with `--printer`; empty for the default printer or the viewer's choice.
    pub printer: String,
    /// The folio labels printed, in page order.
    pub pages: Vec<String>,
    /// The paper (`sheet`, `A5`, `A4`, ..., `Tabloid`).
    pub paper: String,
    /// The smallest scale of a page in whole percent, rounded half up (100 when no page is scaled).
    pub scale: u32,
    /// The notices, in page order: each page printed at 100 % and clipped to a smaller paper.
    pub notices: Vec<String>,
    /// The file written (`--out`) or opened in the viewer; `null` when spooled.
    pub out: Option<String>,
}

impl PrintResult {
    /// The schema name of `ew print --json`.
    pub const SCHEMA: &str = "ew.print-result/1";
}

/// `ew export svg --json` ([`EXPORT_SVG`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportSvgResult {
    /// [`EXPORT_SVG`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The directory written.
    pub out: String,
    /// The files written, one `<folio>.svg` per page, in page order.
    pub files: Vec<String>,
    /// The page findings.
    pub findings: usize,
}

impl ExportSvgResult {
    /// The schema name of `ew export svg --json`.
    pub const SCHEMA: &str = "ew.export-svg-result/1";
}

/// `ew export dxf --json` ([`EXPORT_DXF`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportDxfResult {
    /// [`EXPORT_DXF`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The directory written.
    pub out: String,
    /// The files written, one `<folio>.dxf` per page, in page order.
    pub files: Vec<String>,
    /// The picture files the pages name, written beside them (doc 09 §4.9), in the order of their names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// The page findings.
    pub findings: usize,
}

impl ExportDxfResult {
    /// The schema name of `ew export dxf --json`.
    pub const SCHEMA: &str = "ew.export-dxf-result/1";
}

/// `ew export terminals --json` ([`EXPORT_TERMINALS`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportTerminalsResult {
    /// [`EXPORT_TERMINALS`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The rows (data and heading rows, a strip's heading row included; the header line excluded).
    pub rows: usize,
    /// The printed tags of the strips written, in output order.
    pub strips: Vec<String>,
    /// The file the CSV or XLSX was written to (`--out`); `null` without one.
    pub out: Option<String>,
    /// The CSV text when there is no `--out`; `null` with one.
    pub csv: Option<String>,
    /// The format written: `csv` or `xlsx`.
    pub format: Option<String>,
    /// The CSV preset (`ew`, `excel-nl`, `excel-en`, `rfc4180`); `null` for XLSX.
    pub preset: Option<String>,
    /// The session revision the rows were read at.
    pub rev: Option<u64>,
}

impl ExportTerminalsResult {
    /// The schema name of `ew export terminals --json`.
    pub const SCHEMA: &str = "ew.export-terminals-result/1";
}

/// `ew export report --json` ([`EXPORT_REPORT`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportReportResult {
    /// [`EXPORT_REPORT`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The report block's ID; empty for `--kind`.
    pub block: String,
    /// The block's report kind (`plc_overview`, ...).
    pub kind: String,
    /// `csv`, `xlsx` or `pdf`.
    pub format: String,
    /// For CSV and XLSX: the rows (data and heading rows, the header line excluded); `null` for PDF.
    pub rows: Option<usize>,
    /// For PDF: the folio labels of the block's pages written, in page order; `null` for CSV and XLSX.
    pub folios: Option<Vec<String>>,
    /// The file written (`--out`); `null` for CSV on stdout.
    pub out: Option<String>,
    /// The CSV text when it goes to stdout; else `null`.
    pub csv: Option<String>,
    /// The CSV preset (`ew`, `excel-nl`, `excel-en`, `rfc4180`); `null` for XLSX and PDF.
    pub preset: Option<String>,
    /// The session revision the rows or pages were read at.
    pub rev: Option<u64>,
}

impl ExportReportResult {
    /// The schema name of `ew export report --json`.
    pub const SCHEMA: &str = "ew.export-report-result/1";
}

/// `ew export table --json` ([`EXPORT_TABLE`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportTableResult {
    /// [`EXPORT_TABLE`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The table's key (`nav:strips/<uuid>`), as `_ew` names it.
    pub table: String,
    /// `csv` or `xlsx`.
    pub format: String,
    /// The CSV preset; `null` for XLSX.
    pub preset: Option<String>,
    /// The rows written (the header excluded).
    pub rows: usize,
    /// The keys of the editable columns, in column order.
    pub editable: Vec<String>,
    /// The file written (`--out`); `null` for CSV on stdout.
    pub out: Option<String>,
    /// The CSV text when it goes to stdout; else `null`.
    pub csv: Option<String>,
    /// The session revision the table was read at.
    pub rev: u64,
}

impl ExportTableResult {
    /// The schema name of `ew export table --json`.
    pub const SCHEMA: &str = "ew.export-table-result/1";
}

/// One cell of `ew import table --json` ([`ImportTableResult::cells`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportTableCell {
    /// The row's ID.
    pub row: String,
    /// The row's label (`-X1031:3`).
    pub label: String,
    /// The column's key.
    pub column: String,
    /// The column's label.
    pub column_label: String,
    /// The value as exported; `null` without an intact `_ew_base`.
    pub base: Option<String>,
    /// The project's value.
    pub ew: String,
    /// The file's value.
    pub file: String,
    /// `applied`, `kept`, `conflict`, `taken`, `read-only` or `refused`.
    pub outcome: String,
    /// Why a read-only or refused cell is not applied; else `null`.
    pub reason: Option<String>,
}

/// One finding of `ew import table --json` ([`ImportTableResult::findings`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportTableFinding {
    /// The rule (`EW-IMP-301` to `EW-IMP-305`).
    pub rule: String,
    /// The row's ID.
    pub row: String,
    /// The column's key, for a cell's finding.
    pub column: Option<String>,
    /// The finding as a sentence.
    pub message: String,
}

/// One differing field of `ew import plc-aml --json` ([`ImportPlcResult::changes`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportPlcChange {
    /// The change's key in the choices of `--accept`: `<object>/<record>/<field>`.
    pub id: String,
    /// The kind of the object: `station`, `module`, `channel`, `tag` or `node`.
    pub object: String,
    /// The object in words.
    pub subject: String,
    /// The field's name in the exchange snapshot.
    pub field: String,
    /// The field in words.
    pub label: String,
    /// The value of the last exchange.
    pub base: Option<String>,
    /// The project's value.
    pub ours: Option<String>,
    /// The file's value.
    pub theirs: Option<String>,
    /// The field's group (`module_starts`, `symbols`, `plc_data`); `null`: the schematic's own field.
    pub group: Option<String>,
    /// The group's owner (`ecad`, `plc`, `shared`).
    pub owner: Option<String>,
    /// What the merge makes of it: `apply`, `rejected`, `kept`, `pending` or `conflict`.
    pub state: String,
    /// The side taken without a choice: `ours` or `theirs`.
    pub default: String,
    /// Whether `theirs` can be chosen.
    pub acceptable: bool,
}

/// One parked object of `ew import plc-aml --json` ([`ImportPlcResult::parking`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportPlcParked {
    /// Its ID in the file: its key in the choices of `--accept`.
    pub id: String,
    /// The kind of the object.
    pub object: String,
    /// Its name.
    pub name: String,
    /// `unmatched` (nothing in the project matches it) or `ambiguous` (several objects do).
    pub reason: String,
    /// Whether the choice `create` creates it unplaced.
    pub creatable: bool,
}

/// One object the file no longer has ([`ImportPlcResult::removed`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportPlcRemoved {
    /// The kind of the object.
    pub object: String,
    /// Its name.
    pub name: String,
}

/// `ew import plc-aml --json` ([`IMPORT_PLC_AML`]) and `ew import plc-xlsx --json` ([`IMPORT_PLC_XLSX`]): the
/// preview of an exchange file, and whether it was applied.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportPlcResult {
    /// [`IMPORT_PLC_AML`] or [`IMPORT_PLC_XLSX`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The differing fields.
    pub changes: Vec<ImportPlcChange>,
    /// The objects of the file without a counterpart in the project.
    pub parking: Vec<ImportPlcParked>,
    /// The objects of the last exchange that the file no longer has.
    pub removed: Vec<ImportPlcRemoved>,
    /// Whether the import was committed (`--accept`) and the project saved.
    pub applied: bool,
    /// What a tag table's reader says of the file beside its rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<String>,
}

impl ImportPlcResult {
    /// The schema name of `ew import plc-aml --json`.
    pub const AML: &str = "ew.import-plc-aml-result/1";

    /// The schema name of `ew import plc-xlsx --json`.
    pub const XLSX: &str = "ew.import-plc-xlsx-result/1";
}

/// The last exchange of `ew plc status --json` ([`PlcStatusResult::exchange`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcStatusExchange {
    /// The format: `aml`, `tia_xlsx` or `plcopen`.
    pub format: String,
    /// The format's version.
    pub version: Option<String>,
    /// `export` or `import`.
    pub direction: String,
    /// The exchange's document date, `YYYY-MM-DD`.
    pub date: String,
    /// The SHA-256 of the exchanged file, `sha256:<hex>`.
    pub file_sha256: String,
}

/// One object that differs from the last exchange ([`PlcStatusResult::drift`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcStatusDrift {
    /// The kind of the object.
    pub object: String,
    /// Its name.
    pub name: String,
    /// The differing fields; empty for an object added or gone since.
    pub fields: Vec<String>,
}

/// `ew plc status --json` ([`PLC_STATUS`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcStatusResult {
    /// [`PLC_STATUS`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The configuration project's name.
    pub config: String,
    /// The last exchange; `null` before the first.
    pub exchange: Option<PlcStatusExchange>,
    /// The objects that differ from the last exchange.
    pub drift: Vec<PlcStatusDrift>,
    /// Whether the given file is the one last exchanged; `null` without a file or an exchange.
    pub same_file: Option<bool>,
}

impl PlcStatusResult {
    /// The schema name of `ew plc status --json`.
    pub const SCHEMA: &str = "ew.plc-status-result/1";
}

/// `ew import table --json` ([`IMPORT_TABLE`]): the preview, and whether it was applied.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportTableResult {
    /// [`IMPORT_TABLE`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The table's key.
    pub table: String,
    /// Whether the cells were compared three-way (an intact `_ew_base`).
    pub three_way: bool,
    /// Sentences about the file as a whole.
    pub notices: Vec<String>,
    /// Cells applied (a conflict taken from the file included).
    pub changed: usize,
    /// Cells kept because only the project changed them.
    pub kept: usize,
    /// Cells changed in both.
    pub conflicts: usize,
    /// Cells refused (read-only, unparsable or clashing).
    pub refused: usize,
    /// Rows of the file with an unknown ID.
    pub unknown: usize,
    /// The changed cells.
    pub cells: Vec<ImportTableCell>,
    /// The findings.
    pub findings: Vec<ImportTableFinding>,
    /// The labels of the table's rows that the file does not have.
    pub missing: Vec<String>,
    /// The command (`fields.set_many`) the applied cells compile to: `{"cmd": …, "params": …}`; `null` when none.
    pub command: Option<Value>,
    /// Whether the command was committed (`--apply`) and the project saved.
    pub applied: bool,
    /// The session revision the file was read against.
    pub rev: u64,
}

impl ImportTableResult {
    /// The schema name of `ew import table --json`.
    pub const SCHEMA: &str = "ew.import-table-result/1";
}

/// `ew export png --json` ([`EXPORT_PNG`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportPngResult {
    /// [`EXPORT_PNG`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The directory written.
    pub out: String,
    /// The resolution in dots per inch.
    pub dpi: u32,
    /// The files written, one `<folio>.png` per page, in page order.
    pub files: Vec<String>,
    /// The page findings.
    pub findings: usize,
}

impl ExportPngResult {
    /// The schema name of `ew export png --json`.
    pub const SCHEMA: &str = "ew.export-png-result/1";
}

/// `ew render --json` ([`RENDER`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderResult {
    /// [`RENDER`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The folio label of the page.
    pub page: String,
    /// The PNG file written.
    pub out: String,
    /// The resolution in dots per inch.
    pub dpi: u32,
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The page findings.
    pub findings: usize,
}

impl RenderResult {
    /// The schema name of `ew render --json`.
    pub const SCHEMA: &str = "ew.render-result/1";
}

/// `ew apply --json` ([`APPLY`]): the replay's counts, and with `--preview` the changes.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyResult {
    /// [`APPLY`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The lines (transactions) of the log.
    pub lines: usize,
    /// The lines that committed.
    pub committed: usize,
    /// Whether the project was saved.
    pub saved: bool,
    /// The changes of `--preview`; `null` without it.
    pub preview: Option<ApplyChanges>,
}

impl ApplyResult {
    /// The schema name of `ew apply --json`.
    pub const SCHEMA: &str = "ew.apply-result/1";
}

/// The changes `ew apply --preview` reports.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyChanges {
    /// The changed records.
    pub records: Vec<RecordChange>,
    /// The changed tags.
    pub tags: Vec<DerivedRowChange>,
    /// The changed cross-references.
    pub xrefs: Vec<DerivedRowChange>,
    /// The changed wire numbers.
    #[serde(default)]
    pub wires: Vec<DerivedRowChange>,
    /// The changed tube numbers.
    #[serde(default)]
    pub tubes: Vec<DerivedRowChange>,
}

/// One changed record.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecordChange {
    /// `Created`, `Updated` or `Deleted`.
    pub change: String,
    /// The record kind.
    pub kind: String,
    /// The record ID.
    pub id: String,
    /// The changed fields of an update.
    pub fields: Vec<String>,
}

/// One changed derived value (a tag, a cross-reference, or a wire's or tube's number).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DerivedRowChange {
    /// What changed.
    pub key: String,
    /// The value before.
    pub before: String,
    /// The value after.
    pub after: String,
}

/// `ew verify-derived --json` ([`VERIFY_DERIVED`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyDerivedResult {
    /// [`VERIFY_DERIVED`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The keys read per query family (one pass).
    pub families: BTreeMap<String, usize>,
    /// The keys read in one pass.
    pub keys: usize,
    /// The keys whose memoised value differs from the cold one.
    pub differences: Vec<String>,
    /// What the memo oracle found.
    pub oracle: Vec<OracleMismatch>,
}

impl VerifyDerivedResult {
    /// The schema name of `ew verify-derived --json`.
    pub const SCHEMA: &str = "ew.verify-derived-result/1";
}

/// `ew verify-migration --json` ([`VERIFY_MIGRATION`]).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyMigrationResult {
    /// [`VERIFY_MIGRATION`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// Page pairs compared.
    pub pages: usize,
    /// Text runs of the reference that found their match in the project.
    pub texts_matched: usize,
    /// Frame cells whose raster was compared.
    pub cells: usize,
    /// The deviations no declared delta matches.
    pub deviations: Vec<crate::migration::Deviation>,
    /// The deviations a declared delta matches.
    pub expected: Vec<crate::migration::Deviation>,
    /// The declared deltas that matched no deviation.
    pub unmet: Vec<crate::migration::Expected>,
}

impl VerifyMigrationResult {
    /// The schema name of `ew verify-migration --json`.
    pub const SCHEMA: &str = "ew.verify-migration-result/1";
}

/// One mismatch of the memo oracle.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OracleMismatch {
    /// The query family.
    pub family: String,
    /// The key, as `Debug` text.
    pub key: String,
    /// The memoised value, as `Debug` text.
    pub memoised: String,
    /// The cold value, as `Debug` text.
    pub cold: String,
}

/// `ew layout --json` ([`LAYOUT`]): the layout measures of one page or of every schematic page.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayoutResult {
    /// [`LAYOUT`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The pages measured, in page order.
    pub pages: Vec<crate::output::PageLayout>,
}

impl LayoutResult {
    /// The schema name of `ew layout --json`.
    pub const SCHEMA: &str = "ew.layout-result/1";
}

/// `ew route --json` ([`ROUTE`]): the plan of each page routed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RouteResult {
    /// [`ROUTE`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// Each page routed, in page order.
    pub pages: Vec<RoutePageResult>,
    /// Whether the routes were saved (`false` with `--dry-run` or when nothing was routed).
    pub saved: bool,
}

impl RouteResult {
    /// The schema name of `ew route --json`.
    pub const SCHEMA: &str = "ew.route-result/1";
}

/// One page of [`RouteResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoutePageResult {
    /// The printed folio label.
    pub folio: String,
    /// The wires whose routes the plan changed, by their ends (`E55:PE → PE-1.1`), in the order of their IDs.
    pub routed: Vec<String>,
    /// The wires left unrouted, with why.
    pub unrouted: Vec<RouteUnrouted>,
    /// On a panel page: the wires without a way that keep their typed length, with why; they do not make the exit
    /// code 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub typed: Vec<RouteUnrouted>,
    /// The routed wires whose new route crosses a text that could not step aside (docs/design/06a-drafting.md §3.7), and
    /// the wires the plan leaves as they were that such a text now lies across, by their ends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub across_texts: Vec<String>,
    /// With `--arrange`: the symbols the plan moved, by their tags, in the order of their IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<String>,
    /// With `--arrange`: the symbols left where they stand against a rule of their page's kind, for want of room, by
    /// their tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
}

/// A wire [`RoutePageResult`] leaves unrouted.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RouteUnrouted {
    /// The wire by its ends.
    pub wire: String,
    /// Why: `wires`, `symbols`, `points` or `four_arms` (the first thing in its way: other wires, the symbols, the
    /// connection points of other wires, or a fourth arm at a junction; docs/design/06a-drafting.md §3.8), `reach` (it,
    /// or what it ends at, stands beyond the layout's reach, too far off the sheet: left as it is, §2.1); on a panel
    /// page `unplaced`, `not_mounted`, `no_duct`, `blocked`, `ducts_apart`, `off_plate`, `other_plate`, `two_doors`,
    /// `door_size`, `open_end` or `no_location` (an end's device not placed, one that mounts on no surface of its own, a pin that meets no duct, a pin with another device between it and its duct, two pins whose ducts do not meet, an end on
    /// a side, the top or the bottom, an end on a second plate, two ends in two doors, a door without a size, an open
    /// end, an end on a device without a location; doc 12 §8.2).
    pub reason: String,
}

/// `ew lib list --json` ([`LIB_LIST`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibListResult {
    /// [`LIB_LIST`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The libraries of the four tiers.
    pub libraries: Vec<LibraryRow>,
}

impl LibListResult {
    /// The schema name of `ew lib list --json`.
    pub const SCHEMA: &str = "ew.lib-list-result/1";
}

/// One library of [`LibListResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryRow {
    /// The library ID.
    pub id: String,
    /// The human key.
    pub key: String,
    /// The display name.
    pub name: String,
    /// The tier (`system`, `community`, `company`, `user`).
    pub tier: String,
    /// The library's version.
    pub version: String,
    /// The default licence of its items.
    pub licence: String,
    /// Whether it accepts writes.
    pub writable: bool,
    /// The manifest generation.
    pub generation: u64,
    /// The index state (`fresh`, `rebuilt`, `failed: …`).
    pub index: String,
    /// The directory; `null` for a compiled-in library.
    pub path: Option<String>,
    /// Files and lines skipped, and other notes.
    pub findings: Vec<String>,
}

/// `ew lib search --json` ([`LIB_SEARCH`]).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibSearchResult {
    /// [`LIB_SEARCH`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The hits, parts first.
    pub hits: Vec<LibHit>,
}

impl LibSearchResult {
    /// The schema name of `ew lib search --json`.
    pub const SCHEMA: &str = "ew.lib-search-result/1";
}

/// One hit of [`LibSearchResult`]: a part or another library item.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum LibHit {
    /// A part (`kind` is `part`).
    Part(PartHitRow),
    /// A symbol, FnDef, form, macro or manufacturer.
    Item(ItemHitRow),
}

/// A part hit.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartHitRow {
    /// `part`.
    pub kind: String,
    /// The library ID.
    pub library: String,
    /// The library's key.
    pub library_key: String,
    /// The item ID.
    pub item: String,
    /// The item's version.
    pub version: String,
    /// The library's tier.
    pub tier: String,
    /// The part number, verbatim.
    pub part_number: String,
    /// The manufacturer's name.
    pub manufacturer: String,
    /// The description in every language, joined by " / ".
    pub description: String,
    /// The part kind.
    pub part_kind: String,
    /// The item status (`released`, or `{"deprecated": {"successor": …}}`).
    pub status: Value,
    /// 0 (no text), 1 exact part number, 2 prefix, 3 trigram, 4 full text.
    pub rank_tier: u8,
}

/// A hit of another library item.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemHitRow {
    /// `symbol`, `fndef`, `form`, `macro` or `manufacturer`.
    pub kind: String,
    /// The library ID.
    pub library: String,
    /// The library's key.
    pub library_key: String,
    /// The item ID.
    pub item: String,
    /// The item's version.
    pub version: String,
    /// The library's tier.
    pub tier: String,
    /// The human key, empty when none.
    pub key: String,
    /// The name in every language, joined by " / ".
    pub name: String,
    /// The item status.
    pub status: Value,
    /// 0 (no text), 1 exact key, 2 key prefix, 4 full text.
    pub rank_tier: u8,
}

/// `ew lib index --rebuild --json` ([`LIB_INDEX`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibIndexResult {
    /// [`LIB_INDEX`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The parts indexed.
    pub parts: u64,
    /// The other items indexed.
    pub items: u64,
}

impl LibIndexResult {
    /// The schema name of `ew lib index --rebuild --json`.
    pub const SCHEMA: &str = "ew.lib-index-result/1";
}

/// `ew lib create --json` ([`LIB_CREATE`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibCreateResult {
    /// [`LIB_CREATE`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The new library's key.
    pub key: String,
    /// The new library's ID.
    pub id: String,
    /// Its directory.
    pub dir: String,
    /// Whether it lies in a library tier (else pass it as `--company`).
    pub listed: bool,
}

impl LibCreateResult {
    /// The schema name of `ew lib create --json`.
    pub const SCHEMA: &str = "ew.lib-create-result/1";
}

/// `ew lib import parts --json` ([`LIB_IMPORT_PARTS`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibImportPartsResult {
    /// [`LIB_IMPORT_PARTS`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The target library's key.
    pub library: String,
    /// The table's name.
    pub source: String,
    /// The row counts.
    pub rows: RowCounts,
    /// The report, one entry per finding.
    pub report: Vec<ReportRow>,
    /// What the library write did; `null` when there was nothing to write.
    pub written: Option<LibWrite>,
}

impl LibImportPartsResult {
    /// The schema name of `ew lib import parts --json`.
    pub const SCHEMA: &str = "ew.lib-import-parts-result/1";
}

/// `ew lib import qet-elements --json` ([`LIB_IMPORT_QET_ELEMENTS`]).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibImportQetElementsResult {
    /// [`LIB_IMPORT_QET_ELEMENTS`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The target library's key.
    pub library: String,
    /// The elements converted into symbols.
    pub symbols: usize,
    /// The files that could not be converted.
    pub not_converted: usize,
    /// The report, one entry per finding.
    pub report: Vec<ReportRow>,
    /// What the library write did; `null` when there was nothing to write.
    pub written: Option<LibWrite>,
}

impl LibImportQetElementsResult {
    /// The schema name of `ew lib import qet-elements --json`.
    pub const SCHEMA: &str = "ew.lib-import-qet-elements-result/1";
}

/// The library write of [`LibImportPartsResult`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibWrite {
    /// Items new to the library.
    pub added: usize,
    /// Items written at a new version.
    pub updated: usize,
    /// Items unchanged.
    pub unchanged: usize,
    /// The library's generation after the write.
    pub generation: u64,
}

/// `ew commands --json` ([`COMMANDS`]): the command registry, the entries of `crates/ew-commands/schemas/index.json`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandsResult {
    /// [`COMMANDS`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The commands in name order.
    pub commands: Vec<CommandEntry>,
}

impl CommandsResult {
    /// The schema name of `ew commands --json`.
    pub const SCHEMA: &str = "ew.commands-result/1";
}

/// One command of [`CommandsResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandEntry {
    /// The canonical name (`fields.set`).
    pub name: String,
    /// The other names it answers to.
    pub aliases: Vec<String>,
    /// `interactive` or `batch`.
    pub cost: String,
    /// The exposure class (`edit`, `human_only`, …).
    pub exposure: String,
    /// The confirmation it asks for (`none`, …).
    pub confirmation: String,
    /// Whether it is undoable.
    pub undoable: bool,
    /// The parameter schema's file (`ew schema <name>` prints it).
    pub schema: String,
}

/// `ew import csv --json` ([`IMPORT_CSV`]): the tables read, the import report and whether the new project was written.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportCsvResult {
    /// [`IMPORT_CSV`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The table files read, by name, in name order.
    pub tables: Vec<String>,
    /// The import mode: `strict` (the default) or `lenient`.
    pub mode: ImportCsvMode,
    /// The new project's directory, as given (`--out`).
    pub out: String,
    /// Whether the project was written (`false`: `--strict` refused the error findings).
    pub written: bool,
    /// The records the import made.
    pub records: usize,
    /// The library documents the import embedded.
    pub documents: usize,
    /// The import report, one entry per finding, in the report's order.
    pub report: Vec<TableReportRow>,
}

impl ImportCsvResult {
    /// The schema name of `ew import csv --json`.
    pub const SCHEMA: &str = "ew.import-csv-result/1";
}

/// The mode of `ew import csv`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImportCsvMode {
    /// A row the dialect refuses is dropped with an error finding, and the project is not written.
    Strict,
    /// Foreign colour codes are kept with a warning; the project is written with its findings.
    Lenient,
}

/// One finding of a table import.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableReportRow {
    /// The finding code (`EW-IMP-002`).
    pub code: String,
    /// The severity.
    pub severity: ReportSeverity,
    /// The table file, where the finding has one.
    pub file: Option<String>,
    /// The table line, where the finding has one.
    pub line: Option<u64>,
    /// What the finding says: the name of its message kind (`tables-unknown`).
    pub kind: String,
    /// The arguments of the message kind by name: a value of the source file or a number.
    pub args: BTreeMap<String, ew_schema::RunArg>,
    /// The message in English, the kind worded with its arguments.
    pub message: String,
}

impl From<&crate::import::ReportEntry> for TableReportRow {
    fn from(e: &crate::import::ReportEntry) -> TableReportRow {
        let (kind, args) = e.say.stored();
        TableReportRow {
            code: e.code.to_string(),
            severity: e.severity.into(),
            file: e.location.as_ref().map(|l| l.file.clone()),
            line: e.location.as_ref().and_then(|l| l.line).map(u64::from),
            kind,
            args,
            message: crate::import::said_by_default(&e.say),
        }
    }
}

/// `ew fmt --json` ([`FMT`]): the files not in canonical form (with `--check`: those a format would rewrite; without:
/// those it rewrote), and the lines kept verbatim.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FmtResult {
    /// [`FMT`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// Whether this was `--check` (nothing is written).
    pub check: bool,
    /// The files not in canonical form, in path order.
    pub files: Vec<FmtFile>,
    /// The lines (or files) kept verbatim as the open reported them: quarantined lines, malformed values, unknown
    /// kinds, members or files.
    pub kept: Vec<KeptRow>,
    /// The generation on disk afterwards.
    pub generation: u64,
    /// The older format of a project that opened migrated: only `ew upgrade` converts it, so `--check`
    /// exits 1 with no file listed and `ew fmt` refuses. Absent for a project of this version's format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub older_format: Option<String>,
}

impl FmtResult {
    /// The schema name of `ew fmt --json`.
    pub const SCHEMA: &str = "ew.fmt-result/1";
}

/// One file of [`FmtResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FmtFile {
    /// The file, relative to the project directory.
    pub file: String,
    /// Whether nothing is left in it and it is removed (its records belong in other files).
    pub removed: bool,
}

/// One kept line of [`FmtResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeptRow {
    /// The file, relative to the project directory.
    pub file: String,
    /// The 1-based line; `null` for a whole file.
    pub line: Option<u32>,
    /// The finding's rule (`EW-CORE-007`).
    pub code: String,
    /// Why it is kept.
    pub reason: String,
}

/// `ew fmt --repair --json` ([`FMT_REPAIR`]): the broken lines discarded (EW-CORE-005 at
/// line level), the backup of the generation before, the files the save rewrote, and the lines kept verbatim.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FmtRepairResult {
    /// [`FMT_REPAIR`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The lines discarded, in file and line order; empty when there was nothing to repair.
    pub discarded: Vec<DiscardedRow>,
    /// The backup `.ewz` of the generation before the repair; `null` when there was nothing to repair.
    pub backup: Option<BackupRow>,
    /// The files the save rewrote or removed, in path order.
    pub files: Vec<FmtFile>,
    /// The lines (or files) the open kept verbatim that stay: the other quarantined lines, malformed values, unknown
    /// kinds, members or files.
    pub kept: Vec<KeptRow>,
    /// The generation on disk afterwards (after a save that failed before its commit point, the one before; after a
    /// save incomplete after it, the decided one, which completes at the next open).
    pub generation: u64,
    /// What was still wrong when the project was opened again after the repair, in words: a finding (`still has
    /// EW-CORE-005 at <file>:<line>`), a read-only open or an open error (exit 2; the new generation and the backup
    /// stay). Absent when the project opened editable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopen_finding: Option<String>,
    /// Why the save after the backup failed, in words (exit 2). Before the save's commit point the broken lines stay,
    /// and `discarded` and `files` are empty. When the save is incomplete after it, the decided generation completes at
    /// the next open without those lines, and `discarded` and `files` say what the repair did. The backup is in place
    /// either way. Absent when there was no such failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
}

impl FmtRepairResult {
    /// The schema name of `ew fmt --repair --json`.
    pub const SCHEMA: &str = "ew.fmt-repair-result/1";
}

/// One discarded line of [`FmtRepairResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscardedRow {
    /// The file, relative to the project directory.
    pub file: String,
    /// The 1-based line in the generation before the repair.
    pub line: u32,
    /// Its text as shown: invalid UTF-8 as U+FFFD, cut after 80 characters with "…" (the backup holds the line whole).
    pub text: String,
}

/// The backup of [`FmtRepairResult`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BackupRow {
    /// The `.ewz` file, `<project folder>.before-repair-g<generation>.ewz` beside the project folder.
    pub path: String,
    /// The generation it holds: the one before the repair.
    pub generation: u64,
    /// Whether it was there already, holding this generation's pack byte for byte, and was reused.
    pub reused: bool,
    /// How many of its files were edited outside EW since the generation was saved: the backup holds the files as
    /// found, its manifest hashed to them. 0 when every file is as saved.
    pub edited: usize,
}

/// `ew recover --json` ([`RECOVER`]): the crashed session's journal that was summarised, and whether it was replayed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecoverResult {
    /// [`RECOVER`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// What ran: `summary` (no flag) or `replay` (`--replay`).
    pub action: RecoverAction,
    /// The journal of the newest crashed session; `null` when there is none.
    pub journal: Option<JournalSummary>,
    /// Whether its transactions were replayed and saved.
    pub replayed: bool,
    /// The generation on disk afterwards.
    pub generation: u64,
}

impl RecoverResult {
    /// The schema name of `ew recover --json`.
    pub const SCHEMA: &str = "ew.recover-result/1";
}

/// What `ew recover` did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RecoverAction {
    /// The summary only.
    Summary,
    /// The replay and save.
    Replay,
}

/// The summary of a crashed session's journal.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JournalSummary {
    /// Its unsaved transactions.
    pub transactions: usize,
    /// The command of each transaction, in journal order.
    pub labels: Vec<String>,
    /// Whether the project on disk is still the journal's base (the replay cannot collide).
    pub base_matches: bool,
    /// How many further crashed sessions' journals remain after this one (each is offered by its own `ew recover`).
    pub further: usize,
}

/// `ew query --json` ([`QUERY`]): the answer of one public query.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryResult {
    /// [`QUERY`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The query's name (`device_tag`).
    pub query: String,
    /// The key as given (`tag:-101F1`, `-`).
    pub key: String,
    /// The session's revision the answer was computed at.
    pub rev: u64,
    /// The query's output object; its schema is the query's `output` in `ew queries --json`.
    pub output: Value,
    /// The explanation (`--explain`); `null` without it.
    pub explain: Option<QueryExplain>,
}

impl QueryResult {
    /// The schema name of `ew query --json`.
    pub const SCHEMA: &str = "ew.query-result/1";
}

/// The explanation of a query's value (`ew query --explain`): the memo's policy and state, its dependencies and
/// the property row's provenance. No wall-clock time: revisions are the session's.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryExplain {
    /// The memo family explained: the query's own, or the outermost memoised family of a composed query.
    pub family: String,
    /// The policy line (`Memo · device_tag · verified at rev 1 (miss) · changed at rev 1`).
    pub policy: String,
    /// Whether the memo held the value, verified, before the query ran; `null` for a family without a memo.
    pub hit: Option<bool>,
    /// The revision at which the memo was last confirmed valid; `null` without a memo.
    pub verified_at: Option<u64>,
    /// The revision at which its value last changed; `null` without a memo.
    pub changed_at: Option<u64>,
    /// The memo's dependencies in read order, in words (at most 64, then `…`): memos by family and described key,
    /// inputs by record kind and tag, folio or ID, each with the revision observed.
    pub depends_on: Vec<String>,
    /// The `via` of the property-grid row the query backs (`device_tag`, `cell_of`); `null` otherwise.
    pub provenance: Option<String>,
}

/// `ew queries --json` ([`QUERIES`]): the query registry. Its text is the committed snapshot
/// `crates/ew-api/api/queries.json`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueriesResult {
    /// [`QUERIES`].
    #[serde(rename = "$schema")]
    pub schema: String,
    /// The queries in name order.
    pub queries: Vec<QueryEntry>,
}

impl QueriesResult {
    /// The schema name of `ew queries --json`.
    pub const SCHEMA: &str = "ew.queries-result/1";
}

/// One query of [`QueriesResult`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryEntry {
    /// The name (`device_tag`).
    pub name: String,
    /// The grammar of its key (`-` for none).
    pub key: String,
    /// What it answers.
    pub description: String,
    /// Its example: a key on the sample project.
    pub example: String,
    /// The version of its output type.
    pub output_version: u32,
    /// The JSON Schema (draft 2020-12) of its output object.
    pub output: Value,
}

/// The query registry as [`QueriesResult`] ([`crate::queries::REGISTRY`], in name order).
pub fn queries() -> QueriesResult {
    QueriesResult {
        schema: QueriesResult::SCHEMA.to_owned(),
        queries: crate::queries::REGISTRY.iter().map(|q| q.entry()).collect(),
    }
}

/// The command registry as [`CommandsResult`]: the entries of the built-in registry's `index.json`, in its order.
pub fn commands() -> CommandsResult {
    let files = ew_commands::CommandRegistry::builtin().schema_files();
    let index = files
        .iter()
        .find(|(name, _)| name == "index.json")
        .map(|(_, text)| text.as_str())
        .unwrap_or("{}");
    #[derive(Deserialize)]
    struct Index {
        commands: Vec<CommandEntry>,
    }
    let commands = serde_json::from_str::<Index>(index).map_or_else(|_| Vec::new(), |i| i.commands);
    CommandsResult {
        schema: CommandsResult::SCHEMA.to_owned(),
        commands,
    }
}

/// The parameter schema file of the command `name` (or an alias), as `crates/ew-commands/schemas/` holds it.
pub fn command_schema_text(name: &str) -> Option<String> {
    let registry = ew_commands::CommandRegistry::builtin();
    let canonical = registry.get(name)?.meta().name;
    let file = format!("{canonical}.schema.json");
    registry
        .schema_files()
        .into_iter()
        .find(|(n, _)| *n == file)
        .map(|(_, text)| text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sorted_and_distinct() {
        let names: Vec<&str> = RESULTS.iter().map(|r| r.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(names, sorted);
    }

    #[test]
    fn every_schema_names_itself_and_requires_its_name() {
        for r in RESULTS {
            let s = r.schema();
            assert_eq!(s["title"], r.name);
            assert_eq!(s["$schema"], "https://json-schema.org/draft/2020-12/schema");
            assert_eq!(s["properties"]["$schema"]["const"], r.name);
            let required = s["required"].as_array().expect("required members");
            assert!(required.iter().any(|m| m == "$schema"), "{}", r.name);
        }
        assert_eq!(file_name(CHECK), "ew.check-result-1.schema.json");
    }

    #[test]
    fn to_text_sorts_members_with_the_schema_first() {
        let r = SqlDumpResult {
            schema: SqlDumpResult::SCHEMA.into(),
            out: "p.sqlite".into(),
        };
        assert_eq!(
            to_text(&r),
            "{\n  \"$schema\": \"ew.sql-dump-result/1\",\n  \"out\": \"p.sqlite\"\n}\n"
        );
    }

    #[test]
    fn commands_lists_the_registry_and_schemas_resolve_aliases() {
        let c = commands();
        let names: Vec<&str> = ew_commands::CommandRegistry::builtin().names().collect();
        let listed: Vec<&str> = c.commands.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(listed, names);
        assert!(command_schema_text("fields.set").is_some());
        assert!(command_schema_text("no.such").is_none());
    }
}
