// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Import front door for the CLI (`ew import qet`, doc 14 §2.1, §2.5): reads the starter content, runs the
//! QElectroTech project importer and opens the batch as a [`Session`], so that front-ends see the import,
//! its migration report and the derived pages without naming the record types.
//!
//! Every importer call goes through [`front_door`]. A QET project becomes a project through `import.apply`
//! ([`session_from_import`]): the batch on a fork of an empty project, the normalisers, the structural invariants
//! (prevent rules relaxed to findings) and the import run, committed as the project's first state. The CSV
//! bootstrap (`ew import csv`) keeps [`session_from_batch`] and writes no run.

use std::path::Path;

use ew_import_qet::QetProjectImporter;
use ew_interop_api::ImportInput;
use ew_schema::{LibDocument, Record};

use crate::{Session, SessionOptions};

pub use ew_import_qet::migration;
pub use ew_interop_api::{
    Code, ImportBatch, ImportError, ImportReport, LimitWhat, ReportEntry, Say, Severity, SourceLocation,
};

/// A text of the session or of an import in the words of `lang` (`en-GB` or `nl-NL`): a key of this crate's text files, of
/// the check messages' and of the domain's, and an argument that is a text of another of them, each by its own catalogue
/// ([`ew_l10n::render::Catalogue::text_or_english`]).
pub(crate) fn text_in(text: &crate::Text, lang: &str) -> String {
    crate::catalogue().text_or_english(text, lang)
}

/// What a finding of an import says, in the words of `lang` (`en-GB` or `nl-NL`): the program's text for its kind with
/// its arguments, a value of the source file as it is. The window words a finding in its language, the command line in
/// the default one.
pub fn said(say: &Say, lang: &str) -> String {
    crate::import::text_in(&ew_checks::rules::imp::import_text(say), lang)
}

/// What a finding of an import says, as a text that a window words in its language as it draws it.
pub fn said_text(say: &Say) -> crate::Text {
    ew_checks::rules::imp::import_text(say)
}

/// Why a parts table's row was refused, in the words of `lang`, without the report's frame ("row rejected: "): the
/// window names the row in its own sentence.
pub fn rejected_row_said(why: &ew_import_catalog::RowRefusal, lang: &str) -> String {
    crate::import::text_in(
        &ew_checks::rules::imp::rejected_row_reason(&Say::from(why.say())),
        lang,
    )
}

/// A finding of an import in the command line's words (the default language): what a report line prints.
pub fn said_by_default(say: &Say) -> String {
    said(say, ew_checks::messages::DEFAULT_LANGUAGE)
}

/// A refusal of a whole file in the words of `lang`: what is wrong in the words of its category, with the pointer of a
/// strict import's first finding (the file, the row's key, the line). The window words it in its language.
pub fn refusal_said(e: &ImportError, lang: &str) -> String {
    crate::import::text_in(&ew_checks::rules::imp::refusal_text(e), lang)
}

/// An error of a front door that a person reads: it words itself in `lang` (`en-GB` or `nl-NL`), a refusal by its message
/// kind and arguments. The `Display` of such an error is for a log and for `std::error::Error`: the refusal it holds shows
/// there as its plain kind line, never as a sentence: a window words it in its language, the command line in the default
/// one ([`Said::said_by_default`]).
pub trait Said {
    /// The error in the words of `lang`.
    fn said(&self, lang: &str) -> String;

    /// The error in the command line's words (the default language).
    fn said_by_default(&self) -> String {
        self.said(ew_checks::messages::DEFAULT_LANGUAGE)
    }
}

/// Why a table of the person's own that an import reads is refused: the symbol map beside a QElectroTech file
/// (`symbol-map.csv`, doc 14 §4.17) or the rows of the EPLAN function-definition table (`fndef-map.toml`, doc 14 §5.2).
/// Every variant is worded by a key at its place in the file; no reader's English reaches a person.
#[derive(Clone, PartialEq, Debug)]
pub enum MapFileError {
    /// The file cannot be read.
    Unreadable {
        /// The file's name.
        file: String,
    },
    /// The file is larger than such a table may be.
    TooLarge {
        /// The file's name.
        file: String,
        /// The most it may be, in bytes.
        limit: u64,
    },
    /// The symbol map is not a table of the `ew` CSV dialect: the reader's refusal at its line.
    Table(ImportError),
    /// The symbol map has a column no map has.
    UnknownColumn {
        /// The column's heading.
        column: String,
    },
    /// The symbol map lacks a column a map needs.
    MissingColumn {
        /// The column's heading.
        column: &'static str,
    },
    /// A row of the symbol map is wrong.
    SymbolRow(ew_import_qet::MapError),
    /// The rows of the function-definition table are wrong.
    FndefRows {
        /// The file's name.
        file: String,
        /// What is wrong, at its place.
        error: ew_import_eplan::FndefMapError,
    },
}

impl Said for MapFileError {
    fn said(&self, lang: &str) -> String {
        text_in(&self.text(), lang)
    }
}

impl MapFileError {
    /// Its words as a text a window renders in its language.
    pub fn text(&self) -> crate::Text {
        use ew_import_eplan::FndefMapWhy as F;
        use ew_import_qet::{BindKind, MAP_FILE, MapWhy as M};
        let quoted = |s: &str| format!("“{s}”");
        match self {
            MapFileError::Unreadable { file } => text!("map-file-unreadable", file.as_str()),
            MapFileError::TooLarge { file, limit } => {
                text!("map-file-too-large", file.as_str(), crate::TextArg::Size(*limit))
            }
            MapFileError::Table(e) => ew_checks::rules::imp::refusal_text(e),
            MapFileError::UnknownColumn { column } => text!(
                "map-file-at",
                MAP_FILE,
                "1",
                text!(
                    "symbol-map-unknown-column",
                    column.as_str(),
                    ew_import_qet::symbol_map::COLUMNS.map(quoted).join(", ")
                )
            ),
            MapFileError::MissingColumn { column } => text!(
                "map-file-at",
                MAP_FILE,
                "1",
                text!("symbol-map-missing-column", *column)
            ),
            MapFileError::SymbolRow(e) => {
                let why = match &e.why {
                    M::NoElement => text!("symbol-map-no-element"),
                    M::MappedAlready { element, earlier } => {
                        text!("symbol-map-mapped-already", element.as_str(), earlier.to_string())
                    }
                    M::NoFunction => text!("symbol-map-no-function"),
                    M::UnknownFunction { key } => text!("symbol-map-unknown-function", key.as_str()),
                    M::NotBound { key } => text!("symbol-map-not-bound", key.as_str()),
                    M::NoCp { key, cp, has } => text!(
                        "symbol-map-no-cp",
                        key.as_str(),
                        cp.as_str(),
                        has.iter().map(|d| quoted(d)).collect::<Vec<_>>().join(", ")
                    ),
                    M::CpTwice { cp } => text!("symbol-map-cp-twice", cp.as_str()),
                    M::NoText { cell } => text!("symbol-map-no-text", cell.as_str()),
                    M::NotTaken { kind: BindKind::Coil } => text!("symbol-map-not-taken-coil"),
                    M::NotTaken {
                        kind: BindKind::Contact,
                    } => text!("symbol-map-not-taken-contact"),
                    M::NotTaken {
                        kind: BindKind::Terminal,
                    } => text!("symbol-map-not-taken-terminal"),
                    M::NotTaken { kind: BindKind::Ip } => text!("symbol-map-not-taken-ip"),
                };
                text!("map-file-at-column", MAP_FILE, e.line.to_string(), e.column, why)
            }
            MapFileError::FndefRows { file, error } => {
                let why = match &error.why {
                    F::NotToml => text!("fndef-map-not-toml"),
                    F::NotRows => text!("fndef-map-not-rows"),
                    F::RowIncomplete => text!("fndef-map-row-incomplete"),
                    F::UnknownFndef(key) => text!("fndef-map-unknown-fndef", key.as_str()),
                };
                text!(
                    "map-file-at-place",
                    file.as_str(),
                    error.line.to_string(),
                    error.column.to_string(),
                    why
                )
            }
        }
    }
}

// -------------------------------------------------------------------------------------------------------------------
// The front door

pub use ew_interop_api::{Limits, LineageInfo};
/// Why a batch breaks the importer contract (T2's reasons).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContractBreach {
    /// Two records share `(kind, id)`.
    SharedIdentity,
    /// A record's ID is not `v5(namespace, source_ref.key)`.
    IdentityNotFromKey,
    /// A record's `source_ref` names another lineage than the batch's.
    OtherLineage,
    /// The records are not sorted by kind rank, then ID.
    OutOfOrder,
}

impl ContractBreach {
    /// The reason as the word of the program that names it in a refusal.
    pub fn word(self) -> ew_interop_api::Breach {
        use ew_interop_api::Breach as B;
        match self {
            ContractBreach::SharedIdentity => B::SharedIdentity,
            ContractBreach::IdentityNotFromKey => B::IdentityNotFromKey,
            ContractBreach::OtherLineage => B::OtherLineage,
            ContractBreach::OutOfOrder => B::OutOfOrder,
        }
    }
}

/// Why the front door imported nothing: the model is untouched in every case.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// The importer, or a limit checked before it ran, refused the input (the importer's English text).
    Import(ImportError),
    /// The importer panicked while reading `file` (T1).
    Panicked {
        /// The source's file name.
        file: String,
    },
    /// The batch breaks the importer contract (T2).
    Contract {
        /// The source's file name.
        file: String,
        /// Which rule it breaks.
        breach: ContractBreach,
    },
}

impl From<ImportError> for Refusal {
    fn from(e: ImportError) -> Refusal {
        Refusal::Import(e)
    }
}

/// The words of the refusal in `lang`: an importer's refusal by its kind and arguments, the stop of an importer and a
/// breach of the contract by theirs.
impl Said for Refusal {
    fn said(&self, lang: &str) -> String {
        crate::import::text_in(&self.text(), lang)
    }
}

impl Refusal {
    /// The words of the refusal, a keyed text the window renders in its language.
    pub fn text(&self) -> crate::Text {
        match self {
            Refusal::Import(e) => ew_checks::rules::imp::refusal_text(e),
            Refusal::Panicked { file } => ew_checks::rules::imp::import_text(
                &ew_interop_api::RefuseSay::ImporterPanicked {
                    file: ew_interop_api::Datum::from_file(file.as_str()),
                }
                .into(),
            ),
            Refusal::Contract { file, breach } => ew_checks::rules::imp::import_text(
                &ew_interop_api::RefuseSay::ImportContract {
                    file: ew_interop_api::Datum::from_file(file.as_str()),
                    breach: breach.word(),
                }
                .into(),
            ),
        }
    }
}

// `Refusal` has no `Display` and is no `std::error::Error`: what it says is a message kind with arguments, which only
// the program's words ([`Refusal::text`], [`Said::said`]) make a sentence of; a debug line is `{:?}`, never shown.

/// What an importer returns through the front door: a batch is checked against the contract, other results
/// (library documents of the parts imports) are not batches of project records.
pub trait FrontDoorOutput {
    /// The contract check of the result, against the lineage the import ran in.
    ///
    /// # Errors
    ///
    /// The first [`ContractBreach`].
    fn contract(&self, _lineage: Option<&LineageInfo>) -> Result<(), ContractBreach> {
        Ok(())
    }
}

impl FrontDoorOutput for ImportBatch {
    fn contract(&self, lineage: Option<&LineageInfo>) -> Result<(), ContractBreach> {
        check_contract(self, lineage)
    }
}

impl FrontDoorOutput for ew_import_catalog::PartsImport {}

impl FrontDoorOutput for ew_import_tables::PartsTables {}

/// The one front door of every importer call: refuses inputs above `limits.max_input_bytes`, a total
/// above `limits.max_expanded_bytes` and more than `limits.max_input_files` inputs before `run` is called (`sizes` are
/// the inputs' byte counts); runs `run` inside `catch_unwind`, a panic becoming [`Refusal::Panicked`]; and checks a
/// batch against the contract ([`check_contract`], against `lineage` when the batch emits none). `file` names the
/// source in the refusal.
///
/// # Errors
///
/// [`Refusal`]: nothing was imported.
pub fn front_door<T: FrontDoorOutput>(
    file: &str,
    sizes: &[u64],
    limits: &Limits,
    lineage: Option<&LineageInfo>,
    run: impl FnOnce() -> Result<T, ImportError>,
) -> Result<T, Refusal> {
    let limit =
        |what: ew_interop_api::LimitWhat, limit: u64| Refusal::Import(ImportError::limit(what, limit));
    if sizes.len() as u64 > u64::from(limits.max_input_files) {
        return Err(limit(
            ew_interop_api::LimitWhat::InputFileCount,
            u64::from(limits.max_input_files),
        ));
    }
    if sizes.iter().any(|&s| s > limits.max_input_bytes) {
        return Err(limit(
            ew_interop_api::LimitWhat::InputSize,
            limits.max_input_bytes,
        ));
    }
    if sizes.iter().fold(0u64, |a, &s| a.saturating_add(s)) > limits.max_expanded_bytes {
        return Err(limit(
            ew_interop_api::LimitWhat::ExpandedInputSize,
            limits.max_expanded_bytes,
        ));
    }
    let out =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).map_err(|_| Refusal::Panicked {
            file: file.to_owned(),
        })??;
    out.contract(lineage).map_err(|breach| Refusal::Contract {
        file: file.to_owned(),
        breach,
    })?;
    Ok(out)
}

/// The importer contract of a batch: no two records share `(kind, id)`; every record with a `source_ref`
/// names the batch's lineage (its `import_lineage` record, else `lineage`); a record's ID is
/// `v5(namespace, source_ref.key)`, except the project record, channels and template functions (`v5(device, index)`,
/// ADR-0004 amendment 2); and the records are sorted by kind rank, then ID. It never repairs a batch.
///
/// # Errors
///
/// The first [`ContractBreach`], checked in the order above per record.
pub fn check_contract(batch: &ImportBatch, lineage: Option<&LineageInfo>) -> Result<(), ContractBreach> {
    use ew_ids::v5;
    let own = batch.records.iter().find_map(|r| match r {
        Record::ImportLineage(l) => Some((l.id.as_uuid(), l.namespace.as_uuid())),
        _ => None,
    });
    let lineage = own.or_else(|| lineage.map(|l| (l.id.as_uuid(), l.namespace)));
    let mut seen = std::collections::BTreeSet::new();
    let mut last: Option<(u8, ew_ids::Uuid)> = None;
    for record in &batch.records {
        let (Some(kind), Some(id)) = (record.kind(), record.id()) else {
            continue;
        };
        if !seen.insert((kind, id)) {
            return Err(ContractBreach::SharedIdentity);
        }
        let key = (kind.rank().unwrap_or(u8::MAX), id);
        if last.is_some_and(|l| l > key) {
            return Err(ContractBreach::OutOfOrder);
        }
        last = Some(key);
        let Some((lineage_id, namespace)) = lineage else {
            continue;
        };
        let value = serde_json::to_value(record).unwrap_or_default();
        let Some(source) = value.get("source_ref") else {
            continue;
        };
        let named = source.get("lineage").and_then(serde_json::Value::as_str);
        if named != Some(lineage_id.to_string().as_str()) {
            return Err(ContractBreach::OtherLineage);
        }
        let source_key = source
            .get("key")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let derived: ew_ids::Id<()> = v5::imported_id(namespace, source_key);
        let exempt = || match record {
            Record::Project(_) | Record::Channel(_) => true,
            Record::Function(f) => f.device.is_some_and(|d| {
                (0..1024u32).any(|i| {
                    let t: ew_ids::Id<()> = v5::template_function_id(d, i);
                    t.as_uuid() == id
                })
            }),
            _ => false,
        };
        if derived.as_uuid() != id && !exempt() {
            return Err(ContractBreach::IdentityNotFromKey);
        }
    }
    Ok(())
}

/// The built-in starter documents (symbols, FnDefs, forms) an import may reference, and the person's symbol map that a
/// QElectroTech import binds element definitions by (doc 14 §4.17; empty without one).
#[derive(Clone, Debug, Default)]
pub struct StarterLibrary {
    docs: Vec<LibDocument>,
    map: ew_import_qet::SymbolMap,
}

impl StarterLibrary {
    /// The documents compiled into the program: the starter symbols and FnDefs (`ew_library::starter`, the
    /// interruption point `ew.fn.ip` among them) and the shipped title block (QET's default, its End user column
    /// 55 mm wide). An import without a starter content directory takes them, so that it keeps its folio reports,
    /// and with them their connections, and frames a diagram without a template of its own.
    pub fn compiled() -> StarterLibrary {
        let docs = crate::library::starter::items()
            .iter()
            .map(|i| i.json)
            .chain(crate::library::starter::form(ew_schema::starter::TITLE_BLOCK))
            .filter_map(|json| LibDocument::from_json(json).ok())
            .collect();
        StarterLibrary {
            docs,
            map: ew_import_qet::SymbolMap::default(),
        }
    }

    /// The documents of a starter content directory: every `*.json` of `fndefs`, `forms` and
    /// `symbols/qet10` below `dir`, in file-name order. Missing sub-directories are skipped.
    ///
    /// # Errors
    ///
    /// An I/O error, or `InvalidData` for a file that is not a library document.
    pub fn from_dir(dir: &Path) -> std::io::Result<StarterLibrary> {
        let mut docs = Vec::new();
        for sub in ["fndefs", "forms", "symbols/qet10"] {
            let d = dir.join(sub);
            if !d.is_dir() {
                continue;
            }
            let mut paths: Vec<_> = std::fs::read_dir(&d)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            paths.sort();
            for p in paths {
                let text = std::fs::read_to_string(&p)?;
                let doc = LibDocument::from_json(&text).map_err(|e| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{}: {e}", p.display()))
                })?;
                docs.push(doc);
            }
        }
        Ok(StarterLibrary {
            docs,
            map: ew_import_qet::SymbolMap::default(),
        })
    }

    /// The library with the symbol map `symbol-map.csv` that lies beside the QElectroTech file `file`, when there is one
    /// (doc 14 §4.17): read in the `ew` CSV dialect (a leading byte-order mark is dropped, as the parts import drops it)
    /// and checked against the starter FnDefs.
    ///
    /// # Errors
    ///
    /// [`MapFileError`], naming the file, the line and the column: a file that cannot be read or is larger than a
    /// table may be, a table outside the dialect, a missing `element` or `function` column or an unknown one, and every
    /// wrong row ([`ew_import_qet::SymbolMap::new`]).
    pub fn with_symbol_map_beside(self, file: &Path) -> Result<StarterLibrary, MapFileError> {
        use ew_import_qet::{MAP_FILE, MapRow, symbol_map::COLUMNS};
        let path = file.parent().unwrap_or_else(|| Path::new(".")).join(MAP_FILE);
        if !path.is_file() {
            return Ok(self);
        }
        let unreadable = |_| MapFileError::Unreadable {
            file: MAP_FILE.to_owned(),
        };
        let limits = ew_import_tables::TableLimits::default();
        let len = std::fs::metadata(&path).map_err(unreadable)?.len();
        if len > limits.max_file_bytes {
            return Err(MapFileError::TooLarge {
                file: MAP_FILE.to_owned(),
                limit: limits.max_file_bytes,
            });
        }
        let text = std::fs::read_to_string(&path).map_err(unreadable)?;
        let bytes = text.strip_prefix('\u{feff}').unwrap_or(&text).as_bytes();
        let table = ew_import_tables::csv::parse(bytes, &limits)
            .map_err(|e| MapFileError::Table(ew_import_tables::csv_refusal(MAP_FILE, &e)))?;
        if let Some(unknown) = table.header.iter().find(|h| !COLUMNS.contains(&h.as_str())) {
            return Err(MapFileError::UnknownColumn {
                column: unknown.clone(),
            });
        }
        let col = |name: &str| table.header.iter().position(|h| h == name);
        for required in ["element", "function"] {
            if col(required).is_none() {
                return Err(MapFileError::MissingColumn { column: required });
            }
        }
        let cell = |row: usize, name: &str| {
            col(name).map_or_else(String::new, |c| table.cell(bytes, row, c).to_owned())
        };
        let rows = (0..table.row_count())
            .map(|r| MapRow {
                line: table.line(r),
                element: cell(r, "element"),
                function: cell(r, "function"),
                cps: cell(r, "cps"),
                tag: cell(r, "tag"),
                number: cell(r, "number"),
                xref: cell(r, "xref"),
            })
            .collect();
        let map = ew_import_qet::SymbolMap::new(rows, self.docs.iter().cloned())
            .map_err(MapFileError::SymbolRow)?;
        Ok(StarterLibrary { map, ..self })
    }

    /// The rows of the symbol map an import binds by; 0 without one.
    pub fn symbol_map_rows(&self) -> usize {
        self.map.len()
    }

    /// The number of documents.
    pub fn len(&self) -> usize {
        self.docs.len()
    }

    /// Whether there is no document.
    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }
}

/// Record counts of an import batch.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ImportCounts {
    /// Pages.
    pub pages: usize,
    /// Devices (strips and terminals included).
    pub devices: usize,
    /// Terminal strips (devices with the strip aspect).
    pub strips: usize,
    /// Terminals (devices with the terminal aspect).
    pub terminals: usize,
    /// Functions (interruption points included).
    pub functions: usize,
    /// Representations.
    pub representations: usize,
    /// Connections.
    pub connections: usize,
    /// Junctions.
    pub junctions: usize,
    /// Library documents.
    pub library: usize,
}

/// The result of one import: the batch and the session over it.
#[derive(Debug)]
pub struct Imported {
    /// The batch, with its report.
    pub batch: ImportBatch,
    /// The session over the batch, or why the model's structural check refused it.
    pub session: Result<Session, String>,
    /// Lenient check findings on the imported model (doc 14 §2.5 "lenient check findings"): the open
    /// findings of the `migration` scheme, grouped by rule ([`lenient_findings`]).
    pub live: Vec<migration::LiveGroup>,
}

impl Imported {
    /// The record counts of the batch.
    pub fn counts(&self) -> ImportCounts {
        let mut c = ImportCounts {
            library: self.batch.lib.len(),
            ..ImportCounts::default()
        };
        for r in &self.batch.records {
            match r {
                Record::Page(_) => c.pages += 1,
                Record::Device(d) => {
                    c.devices += 1;
                    c.strips += usize::from(d.aspects.strip.is_some());
                    c.terminals += usize::from(d.aspects.terminal.is_some());
                }
                Record::Function(_) => c.functions += 1,
                Record::Representation(_) => c.representations += 1,
                Record::Connection(_) => c.connections += 1,
                Record::Junction(_) => c.junctions += 1,
                _ => {}
            }
        }
        c
    }

    /// The migration report of the import (findings grouped by code, doc 14 §2.5): the import run's entries and the
    /// live findings of the `migration` scheme, one row per condition (an entry its live counterpart
    /// reports on the same records is left out, [`crate::checks::rules::imp::fold`]).
    pub fn migration_report(&self) -> migration::MigrationReport {
        let mut report = self.batch.report.clone();
        if let Ok(session) = &self.session {
            let check = session.check(&crate::checks::MIGRATION, crate::checks::CheckMode::Release);
            report.entries.retain(|e| {
                let code = e.code.to_string();
                let Some((_, live)) = crate::checks::rules::imp::FOLDED
                    .iter()
                    .find(|(imp, _)| *imp == code)
                else {
                    return true;
                };
                let mut targets: Vec<crate::checks::Target> = e
                    .targets
                    .iter()
                    .map(|t| crate::checks::Target {
                        kind: t.kind,
                        id: ew_ids::Id::from_uuid(t.id),
                    })
                    .collect();
                targets.sort();
                targets.dedup();
                !check
                    .findings
                    .iter()
                    .any(|f| f.rule == *live && f.targets == targets)
            });
        }
        migration::MigrationReport::from_report(&report).with_live(self.live.clone())
    }
}

/// Opens `batch` as a session: its project record becomes the project, every other record and document the
/// model.
///
/// # Errors
///
/// The text of the model error when the batch has no project record or fails the structural check.
pub fn session_from_batch(batch: &ImportBatch, options: SessionOptions) -> Result<Session, String> {
    let mut project = None;
    let mut records = Vec::with_capacity(batch.records.len());
    for r in &batch.records {
        match r {
            Record::Project(p) if project.is_none() => project = Some(p.clone()),
            other => records.push(other.clone()),
        }
    }
    let project = project.ok_or_else(|| "the batch holds no project record".to_owned())?;
    Session::from_records(project, records, batch.lib.clone(), options).map_err(|e| e.to_string())
}

/// Imports the QElectroTech project `bytes` named `name` (a file name, never a path) into a new project,
/// with the built-in documents of `library`, and opens it as a session.
///
/// # Errors
///
/// [`Refusal`] when the file as a whole cannot be read (a limit, malformed XML, not a project, a name that is a path),
/// the importer panicked or its batch breaks the contract ([`front_door`]). Item-level problems are report entries.
pub fn import_qet(name: &str, bytes: Vec<u8>, library: &StarterLibrary) -> Result<Imported, Refusal> {
    import_qet_with(name, bytes, library, SessionOptions::default())
}

/// [`import_qet`] with the session's `options` (a seeded ID source makes the run's ID reproducible).
///
/// # Errors
///
/// As [`import_qet`].
pub fn import_qet_with(
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
    options: SessionOptions,
) -> Result<Imported, Refusal> {
    import_qet_batch(name, bytes, library).map(|batch| imported_of(batch, options))
}

/// The first half of [`import_qet`]: the file through the front door into a new project's context, the batch only. It
/// makes no session, so a host may run it as a job (a `Session` is not `Send`).
///
/// # Errors
///
/// As [`import_qet`].
pub fn import_qet_batch(
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
) -> Result<ImportBatch, Refusal> {
    let mut ctx = ew_import_qet::project::new_project_context();
    qet_batch(name, bytes, library, &mut ctx)
}

/// The second half of [`import_qet`]: `batch` committed into an empty project by `import.apply` with `options`,
/// and the live findings of the made project.
pub fn imported_of(batch: ImportBatch, options: SessionOptions) -> Imported {
    let mode = ew_import_qet::project::new_project_context().mode;
    let session = session_from_import(&batch, mode, options);
    let live = session.as_ref().map(lenient_findings).unwrap_or_default();
    Imported { batch, session, live }
}

// -------------------------------------------------------------------------------------------------------------------
// ApplyImport

/// The import run of a batch's report: its findings in the importer's order, its counts and its source; the ID
/// and the record hashes are the transaction's. `lineage` is the lineage imported into.
pub fn run_of(
    report: &ImportReport,
    lineage: ew_ids::Id<ew_schema::ImportLineage>,
    mode: ImportMode,
    as_of: Option<ew_schema::Date>,
) -> ew_schema::ImportRun {
    use ew_schema::{RunEntry, RunFix, RunLocation, RunMode, RunSeverity, RunSource, RunStats, RunTarget};
    let entries = report
        .entries
        .iter()
        .map(|e| {
            // The run stores what the finding says (its kind and arguments), never a sentence: the window words it
            // in its language when it shows the run.
            let (kind, args) = e.say.stored();
            RunEntry {
                code: e.code.to_string(),
                severity: match e.severity {
                    Severity::Info => RunSeverity::Info,
                    Severity::Warning => RunSeverity::Warning,
                    Severity::Error => RunSeverity::Error,
                },
                defect: e.defect.map(|d| d.to_string()),
                message: String::new(),
                kind: Some(kind),
                args,
                location: e.location.as_ref().map(|l| RunLocation {
                    file: l.file.clone(),
                    member: l.member.clone(),
                    folio: l.folio.clone(),
                    cell: l.cell.clone(),
                    item: l.item.clone(),
                    line: l.line,
                    extra: Default::default(),
                }),
                targets: e
                    .targets
                    .iter()
                    .map(|t| RunTarget {
                        kind: t.kind.name().to_owned(),
                        id: ew_ids::Id::from_uuid(t.id),
                        extra: Default::default(),
                    })
                    .collect(),
                fix: e.fix.as_ref().map(|f| {
                    let (kind, args) = f.label.stored();
                    let args = args
                        .iter()
                        .map(|(n, a)| (n.clone(), ew_schema::RunLeaf::of(a)))
                        .collect();
                    RunFix {
                        label: String::new(),
                        kind: Some(kind),
                        args,
                        command: f.command.clone(),
                        params: f.params.clone(),
                        extra: Default::default(),
                    }
                }),
                extra: Default::default(),
            }
        })
        .collect();
    let s = &report.stats;
    ew_schema::ImportRun {
        id: ew_ids::Id::from_uuid(ew_ids::Uuid::nil()),
        v: 1,
        lineage,
        importer: ew_mltext::Ident::from_input(&report.importer)
            .unwrap_or_else(|_| ew_mltext::Ident::from_input("import").expect("a valid identifier")),
        importer_version: report.importer_version.clone(),
        source: RunSource {
            name: report.source.name.clone(),
            sha256: ew_schema::Sha256(report.source.sha256),
            size: report.source.size,
            format: report.source.format.clone(),
            format_version: report.source.format_version.clone(),
            extra: Default::default(),
        },
        as_of,
        mode: match mode {
            ImportMode::Strict => RunMode::Strict,
            ImportMode::Lenient => RunMode::Lenient,
        },
        entries,
        stats: RunStats {
            per_kind: s.per_kind.clone(),
            dropped: s.dropped,
            inferred: s.inferred,
            lost_connections: s.lost_connections,
            suppressed: s.suppressed.iter().map(|(c, n)| (c.to_string(), *n)).collect(),
            extra: Default::default(),
        },
        record_hashes: Default::default(),
        extra: Default::default(),
    }
}

/// Why an import was not applied.
#[derive(Debug)]
pub enum ApplyError {
    /// The transaction was refused (a structural invariant, a normaliser that removed an imported record).
    Refused(ew_commands::CmdError),
    /// The run would not fit one line of the loader (T3).
    TooLarge {
        /// The source's file name.
        file: String,
        /// The batch's records.
        records: usize,
    },
    /// The batch names no lineage to import into.
    NoLineage,
}

impl ApplyError {
    /// Its words as a text a window renders in its language. A refusal of the transaction is the command layer's
    /// own error: the window words it by its own function for command errors (`command_error_words`), so here it
    /// reads as the command line prints it.
    pub fn text(&self) -> crate::Text {
        match self {
            ApplyError::Refused(e) => crate::Text::bare(e.to_string()),
            ApplyError::TooLarge { file, records } => {
                text!("import-apply-too-large", file.as_str(), records.to_string())
            }
            ApplyError::NoLineage => text!("import-apply-no-lineage"),
        }
    }
}

impl Said for ApplyError {
    fn said(&self, lang: &str) -> String {
        crate::import::text_in(&self.text(), lang)
    }
}

impl std::fmt::Display for ApplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.said_by_default())
    }
}

impl std::error::Error for ApplyError {}

/// The `import.apply` command of `batch`: the batch's records but its project record, its library documents, and
/// the run of its report in `mode` (`as_of` its date); `checkpoint` into an empty project. The lineage is the batch's
/// own record, else `lineage`.
///
/// # Errors
///
/// [`ApplyError::NoLineage`] when neither names one; [`ApplyError::TooLarge`] (T3) for a run above the loader's line
/// limit.
pub(crate) fn apply_command(
    batch: &ImportBatch,
    lineage: Option<&LineageInfo>,
    mode: ImportMode,
    as_of: Option<ew_schema::Date>,
    checkpoint: bool,
) -> Result<ew_commands::commands::ApplyImport, ApplyError> {
    let lineage_id = batch
        .records
        .iter()
        .find_map(|r| match r {
            Record::ImportLineage(l) => Some(l.id),
            _ => None,
        })
        .or(lineage.map(|l| l.id))
        .ok_or(ApplyError::NoLineage)?;
    let mut run = run_of(&batch.report, lineage_id, mode, as_of);
    // The run's line with a hash for every record (two 32-digit hashes and an ID each, about 140 bytes) must stay
    // within the loader's line limit (R2).
    let line = serde_json::to_string(&Record::ImportRun(run.clone())).map_or(0, |l| l.len());
    if line.saturating_add(batch.records.len().saturating_mul(140))
        > ew_format::Limits::default().max_line_bytes
    {
        return Err(ApplyError::TooLarge {
            file: batch.report.source.name.clone(),
            records: batch.records.len(),
        });
    }
    run.entries.shrink_to_fit();
    Ok(ew_commands::commands::ApplyImport {
        records: batch.records.clone(),
        lib: batch
            .lib
            .iter()
            .map(serde_json::to_value)
            .collect::<Result<_, _>>()
            .map_err(|e| ApplyError::Refused(ew_commands::CmdError::internal(e.to_string())))?,
        assets: batch.assets.clone(),
        run,
        checkpoint,
        carried: std::collections::BTreeMap::new(),
    })
}

// -------------------------------------------------------------------------------------------------------------------
// Re-import into a lineage

pub use ew_commands::commands::{MemberChange, ReimportClass, ReimportPlan, ReimportRow, member_text};

/// The lineage of the open project a QET file re-imports into.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Detected {
    /// The file's own lineage is the project's (the same namespace: the same QET project UUID).
    Lineage(LineageInfo),
    /// A lineage of the same importer and source name holds `percent` % of the file's source keys: re-importing into
    /// it is proposed (T6).
    Proposed {
        /// The lineage.
        lineage: LineageInfo,
        /// The source name of its earlier import.
        source_name: String,
        /// The share of the file's source keys it holds, in whole per cent (rounded down; at least 50).
        percent: u32,
    },
}

/// Why a re-import was refused; the project is unchanged in every case.
#[derive(Debug)]
pub enum ReimportError {
    /// The front door refused the file.
    Refused(Refusal),
    /// The file is not an earlier import of this project (T7).
    NotAnImport {
        /// The file's name.
        file: String,
    },
    /// The import's transaction was refused.
    Apply(ApplyError),
}

/// The words of the error in `lang`, every variant by its own.
impl Said for ReimportError {
    fn said(&self, lang: &str) -> String {
        match self {
            ReimportError::Refused(r) => r.said(lang),
            ReimportError::NotAnImport { file } => {
                crate::import::text_in(&text!("import-not-a-reimport", file.as_str()), lang)
            }
            ReimportError::Apply(e) => e.said(lang),
        }
    }
}

/// The error for a log: a refusal as its plain kind line; the rest in the command line's words.
impl std::fmt::Display for ReimportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReimportError::Refused(r) => write!(f, "{r:?}"),
            other => f.write_str(&other.said_by_default()),
        }
    }
}

impl std::error::Error for ReimportError {}

impl Detected {
    /// The lineage re-imported into.
    pub fn lineage(&self) -> &LineageInfo {
        match self {
            Detected::Lineage(l) | Detected::Proposed { lineage: l, .. } => l,
        }
    }

    /// T6, the proposal's question, for a proposed lineage; `file` is the file re-imported.
    pub fn question(&self, file: &str) -> Option<String> {
        match self {
            Detected::Lineage(_) => None,
            Detected::Proposed {
                source_name, percent, ..
            } => Some(format!(
                "{file} matches the earlier import of {source_name} ({percent} % of its items). Re-import it into that import?"
            )),
        }
    }
}

/// A re-import of a QET file into a lineage of the open project, previewed, not applied yet.
#[derive(Debug)]
pub struct Reimport {
    /// The file's name.
    pub file: String,
    /// The batch as imported into the lineage.
    pub batch: ImportBatch,
    /// Every record classed (the added and changed ones named as the preview commits them), the records to apply and
    /// the run entries.
    pub plan: ReimportPlan,
    /// The preview of the plan's `import.apply` (one undoable transaction), `None` when it writes nothing.
    pub preview: Option<ew_commands::Preview>,
}

impl Reimport {
    /// T8, the re-import's summary.
    pub fn summary(&self) -> String {
        let n = |c: ReimportClass| self.plan.count(c);
        format!(
            "Re-import of {}: {} added, {} changed in the source, {} kept with your changes, {} changed on both sides and kept, {} removed in the source and kept, {} unchanged.",
            self.file,
            n(ReimportClass::Added),
            n(ReimportClass::SourceChanged),
            n(ReimportClass::EwChanged),
            n(ReimportClass::Conflict),
            n(ReimportClass::Removed),
            n(ReimportClass::Unchanged),
        )
    }
}

/// The QET import of `bytes` named `name` through the front door, with `ctx` (its lineage the batch's when `None`).
fn qet_batch(
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
    ctx: &mut ew_interop_api::ImportContext,
) -> Result<ImportBatch, Refusal> {
    let input = ImportInput::new(name, bytes).map_err(|e| ImportError::unsupported(Say::from(e)))?;
    let importer =
        QetProjectImporter::with_library(library.docs.iter().cloned()).with_map(library.map.clone());
    let limits = ctx.limits;
    let lineage = ctx.lineage;
    let sizes = [input.bytes().len() as u64];
    front_door(name, &sizes, &limits, lineage.as_ref(), || {
        importer.import(&input, ctx)
    })
}

/// The lineages of an open project that a QET file may re-import into, apart from the session: plain data, so
/// that a job can detect a file's lineage and import it on a thread of its own (a `Session` is not `Send`).
#[derive(Clone, Debug)]
pub struct QetLineages {
    /// The project's ID: a re-imported batch carries it, so that the project keeps its own record.
    project: ew_ids::Id<ew_schema::Project>,
    /// Every lineage of the project, with the source keys of the records that name it.
    lineages: Vec<(ew_schema::ImportLineage, std::collections::BTreeSet<String>)>,
}

impl Session {
    /// The lineages of this project a QET file may re-import into, for [`detect_qet_reimport`] and
    /// [`reimport_qet_batch`].
    ///
    /// # Errors
    ///
    /// [`ReimportError::Apply`] for a record without a JSON form.
    pub fn qet_lineages(&self) -> Result<QetLineages, ReimportError> {
        let model = self.engine.model();
        let q = self.query();
        let mut lineages = Vec::new();
        for (_, l) in q.table::<ew_schema::ImportLineage>().iter() {
            let held = ew_commands::commands::lineage_keys(model, l.id)
                .map_err(|e| ReimportError::Apply(ApplyError::Refused(e)))?;
            lineages.push(((**l).clone(), held));
        }
        Ok(QetLineages {
            project: q.project().id,
            lineages,
        })
    }
}

/// The QET file `bytes` named `name` through the front door once, into the project's context with the file's own
/// lineage, and the lineage of `lineages` it re-imports into: the file's own lineage when the project holds it
/// (the same namespace), else a lineage of the same importer and source name that holds at least half of the file's
/// source keys, proposed (T6). For the file's own lineage the batch is the re-import's, as [`reimport_qet_batch`] makes
/// it; for a proposed lineage, whose namespace differs, it is `None`.
///
/// # Errors
///
/// [`ReimportError::Refused`] when the front door refuses the file, [`ReimportError::NotAnImport`] (T7) when no
/// lineage of the project matches it.
pub fn detect_qet_reimport(
    lineages: &QetLineages,
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
) -> Result<(Detected, Option<ImportBatch>), ReimportError> {
    let mut ctx = ew_import_qet::project::new_project_context();
    ctx.project = lineages.project;
    let mut batch = qet_batch(name, bytes, library, &mut ctx).map_err(ReimportError::Refused)?;
    let not_an_import = || ReimportError::NotAnImport {
        file: name.to_owned(),
    };
    let Some(own) = batch.records.iter().find_map(|r| match r {
        Record::ImportLineage(l) => Some(l.clone()),
        _ => None,
    }) else {
        return Err(not_an_import());
    };
    let info = |l: &ew_schema::ImportLineage| LineageInfo {
        id: l.id,
        namespace: l.namespace.as_uuid(),
    };
    if let Some((l, _)) = lineages
        .lineages
        .iter()
        .find(|(l, _)| l.namespace == own.namespace)
    {
        // The same namespace: the records are those of an import into the lineage, which emits no lineage record.
        batch.records.retain(|r| !matches!(r, Record::ImportLineage(_)));
        let kind = ew_schema::Kind::ImportLineage.name();
        if let Some(n) = batch.report.stats.per_kind.get_mut(kind) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                batch.report.stats.per_kind.remove(kind);
            }
        }
        return Ok((Detected::Lineage(info(l)), Some(batch)));
    }
    // The project record is not re-imported (the project keeps its own), so it is no item of the share.
    let keys: std::collections::BTreeSet<String> = batch
        .records
        .iter()
        .filter(|r| !matches!(r, Record::Project(_)))
        .filter_map(|r| {
            let v = serde_json::to_value(r).ok()?;
            v.get("source_ref")?.get("key")?.as_str().map(str::to_owned)
        })
        .collect();
    if keys.is_empty() {
        return Err(not_an_import());
    }
    let mut best: Option<(u32, &ew_schema::ImportLineage)> = None;
    for (l, held) in lineages
        .lineages
        .iter()
        .filter(|(l, _)| l.importer == own.importer && l.source_name == own.source_name)
    {
        let shared = keys.iter().filter(|k| held.contains(*k)).count();
        let percent = u32::try_from(shared * 100 / keys.len()).unwrap_or(100);
        if percent >= 50 && best.is_none_or(|(p, _)| percent > p) {
            best = Some((percent, l));
        }
    }
    match best {
        Some((percent, l)) => Ok((
            Detected::Proposed {
                lineage: info(l),
                source_name: l.source_name.clone(),
                percent,
            },
            None,
        )),
        None => Err(not_an_import()),
    }
}

/// The QET file `bytes` named `name` through the front door into the lineage `lineage` of the project of `lineages`,
/// with the lineage's namespace: the batch of a re-import.
///
/// # Errors
///
/// [`ReimportError::Refused`] when the front door refuses the file.
pub fn reimport_qet_batch(
    lineages: &QetLineages,
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
    lineage: &LineageInfo,
) -> Result<ImportBatch, ReimportError> {
    let mut ctx = ew_import_qet::project::new_project_context();
    ctx.project = lineages.project;
    ctx.lineage = Some(*lineage);
    qet_batch(name, bytes, library, &mut ctx).map_err(ReimportError::Refused)
}

impl Session {
    /// The lineage of this project that the QET file `bytes` named `name` re-imports into ([`detect_qet_reimport`]).
    ///
    /// # Errors
    ///
    /// As [`detect_qet_reimport`], and [`ReimportError::Apply`] for a record without a JSON form.
    pub fn detect_qet_lineage(
        &self,
        name: &str,
        bytes: Vec<u8>,
        library: &StarterLibrary,
    ) -> Result<Detected, ReimportError> {
        detect_qet_reimport(&self.qet_lineages()?, name, bytes, library).map(|(detected, _)| detected)
    }

    /// The re-import of the QET file `bytes` named `name` into the lineage `lineage` of this project: the
    /// file imported with the lineage's namespace ([`reimport_qet_batch`]), then [`Session::plan_qet_reimport`].
    /// Nothing is changed until [`Session::apply_reimport`].
    ///
    /// # Errors
    ///
    /// [`ReimportError::Refused`] when the front door refuses the file; else as [`Session::plan_qet_reimport`].
    pub fn reimport_qet(
        &mut self,
        name: &str,
        bytes: Vec<u8>,
        library: &StarterLibrary,
        lineage: &LineageInfo,
    ) -> Result<Reimport, ReimportError> {
        let batch = reimport_qet_batch(&self.qet_lineages()?, name, bytes, library, lineage)?;
        self.plan_qet_reimport(name, batch, lineage)
    }

    /// The re-import of `batch`, the QET file named `name` imported into the lineage `lineage` of this project:
    /// every record classed against the lineage's last run and the project as it is, and the preview of the
    /// `import.apply` of the records to apply. Nothing is changed until [`Session::apply_reimport`].
    ///
    /// # Errors
    ///
    /// [`ReimportError::Apply`] for a record without a JSON form, a run too large (T3) or a transaction that breaks a
    /// structural invariant.
    pub fn plan_qet_reimport(
        &mut self,
        name: &str,
        batch: ImportBatch,
        lineage: &LineageInfo,
    ) -> Result<Reimport, ReimportError> {
        let ctx = ew_import_qet::project::new_project_context();
        let model = self.engine.model();
        let q = self.query();
        let base = q
            .table::<ew_schema::ImportLineage>()
            .get(lineage.id)
            .and_then(|l| l.last_run)
            .and_then(|r| q.table::<ew_schema::ImportRun>().get(r).cloned());
        let mut plan = ew_commands::commands::plan_reimport(model, &batch.records, base.as_deref(), name)
            .map_err(|e| ReimportError::Apply(ApplyError::Refused(e)))?;
        let mut command =
            apply_command(&batch, Some(lineage), ctx.mode, ctx.as_of, false).map_err(ReimportError::Apply)?;
        command.records = plan.apply.clone();
        command.carried = plan.carried.clone();
        command.run.entries.extend(plan.entries.iter().cloned());
        let preview = if plan.writes() {
            let preview = self.import_preview(&command).map_err(ReimportError::Apply)?;
            ew_commands::commands::name_rows(preview.candidate(), &mut plan.rows);
            Some(preview)
        } else {
            None
        };
        Ok(Reimport {
            file: name.to_owned(),
            batch,
            plan,
            preview,
        })
    }

    /// Applies a re-import: one undoable transaction, or nothing when it writes nothing.
    ///
    /// # Errors
    ///
    /// [`ApplyError::Refused`] when the commit is refused (the project changed under the preview).
    pub fn apply_reimport(&mut self, reimport: Reimport) -> Result<Option<ew_commands::Receipt>, ApplyError> {
        match reimport.preview {
            Some(preview) => self.commit_import(preview).map(Some),
            None => Ok(None),
        }
    }
}

impl Session {
    /// The preview of an import (`Session::import_preview`): `import.apply` of `cmd` on a fork, from the origin
    /// `import`. Commit it with [`Session::commit_import`]; dropping it leaves the session unchanged.
    ///
    /// # Errors
    ///
    /// [`ApplyError::Refused`] when the transaction breaks a structural invariant.
    pub(crate) fn import_preview(
        &mut self,
        cmd: &ew_commands::commands::ApplyImport,
    ) -> Result<ew_commands::Preview, ApplyError> {
        let submit = ew_commands::Submit::from(ew_commands::Origin::Import {
            lineage: cmd.run.lineage.to_string(),
        });
        self.preview_with(cmd, submit).map_err(ApplyError::Refused)
    }

    /// Commits an import preview: one transaction, a non-undoable checkpoint into an empty project, else one undo
    /// step.
    ///
    /// # Errors
    ///
    /// [`ApplyError::Refused`] when the commit is refused (the model changed under the preview).
    pub fn commit_import(
        &mut self,
        preview: ew_commands::Preview,
    ) -> Result<ew_commands::Receipt, ApplyError> {
        self.commit(preview).map_err(ApplyError::Refused)
    }
}

/// The batch of a new-project import applied to an empty project: a session over the batch's project
/// record without its provenance, into which `import.apply` commits the batch as the project's first state (a
/// checkpoint).
///
/// # Errors
///
/// The text of the refusal: no project record, a structural violation, T3.
pub fn session_from_import(
    batch: &ImportBatch,
    mode: ImportMode,
    options: SessionOptions,
) -> Result<Session, String> {
    let project = batch
        .records
        .iter()
        .find_map(|r| match r {
            Record::Project(p) => Some(ew_schema::Project {
                source_ref: None,
                ..p.clone()
            }),
            _ => None,
        })
        .ok_or_else(|| "the batch holds no project record".to_owned())?;
    let mut session = Session::from_records(project, [], [], options).map_err(|e| e.to_string())?;
    let cmd = apply_command(batch, None, mode, None, true).map_err(|e| e.to_string())?;
    let preview = session.import_preview(&cmd).map_err(|e| e.to_string())?;
    session.commit_import(preview).map_err(|e| e.to_string())?;
    Ok(session)
}

/// The open findings of a project's migration report by severity (T5): `(errors, warnings, infos)` of a
/// run of the `migration` scheme.
pub fn migration_counts(session: &Session) -> (usize, usize, usize) {
    use crate::checks::Severity as S;
    let report = session.check(&crate::checks::MIGRATION, crate::checks::CheckMode::Release);
    let open = || report.findings.iter().filter(|f| f.is_open());
    let count = |s: S| open().filter(|f| f.severity == s).count();
    (count(S::Error), count(S::Warning), count(S::Info))
}

/// One kind of finding of a migration report: the rule, its severity and how many open findings it has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MigrationKind {
    /// The rule's identifier (`EW-IMP-005`, `EW-POT-009`).
    pub rule: String,
    /// The severity of its findings.
    pub severity: crate::checks::Severity,
    /// How many open findings it has.
    pub count: usize,
}

/// Whether wires of one potential share its number in `session`, as QElectroTech numbers them, so that numbering the
/// wires by potential is worth proposing after an import (doc 08 §5.2).
pub fn numbers_by_potential(session: &Session) -> bool {
    !ew_checks::rules::pot::numbers_by_potential(&session.query()).is_empty()
}

/// The open findings of a project's migration report by rule: errors first, then warnings, then infos, and within a
/// severity the rule with the most findings first, ties by the rule's identifier. The import card groups them.
pub fn migration_kinds(session: &Session) -> Vec<MigrationKind> {
    use crate::checks::Severity as S;
    use std::collections::BTreeMap;
    let report = session.check(&crate::checks::MIGRATION, crate::checks::CheckMode::Release);
    let mut kinds: BTreeMap<(u8, &'static str), usize> = BTreeMap::new();
    let rank = |s: S| match s {
        S::Error => 0,
        S::Warning => 1,
        S::Info => 2,
    };
    for f in report.findings.iter().filter(|f| f.is_open()) {
        *kinds.entry((rank(f.severity), f.rule)).or_default() += 1;
    }
    let mut out: Vec<MigrationKind> = kinds
        .into_iter()
        .map(|((rank, rule), count)| MigrationKind {
            rule: rule.to_owned(),
            severity: [S::Error, S::Warning, S::Info][usize::from(rank)],
            count,
        })
        .collect();
    out.sort_by(|a, b| {
        (rank(a.severity), std::cmp::Reverse(a.count), &a.rule).cmp(&(
            rank(b.severity),
            std::cmp::Reverse(b.count),
            &b.rule,
        ))
    });
    out
}

/// The lenient check findings of an imported model (doc 15 §10.2, doc 14 §2.5): the `migration` scheme of
/// `ew-checks` (every rule of `pre-delivery` at its release severity, reporting prevent violations as
/// findings) run over the session, its open findings grouped by rule in rule order, one message per finding.
/// The import run's own findings stay in the importer's report.
pub fn lenient_findings(session: &Session) -> Vec<migration::LiveGroup> {
    use std::collections::BTreeMap;
    let report = session.check(&crate::checks::MIGRATION, crate::checks::CheckMode::Release);
    let mut groups: BTreeMap<&'static str, migration::LiveGroup> = BTreeMap::new();
    // The import run's own findings are the report's groups; the live groups are the rules'.
    for f in report
        .findings
        .iter()
        .filter(|f| f.is_open() && !f.rule.starts_with("EW-IMP-"))
    {
        let title = crate::checks::rule(f.rule).map_or_else(|| f.rule.to_owned(), |r| r.meta().title());
        let g = groups.entry(f.rule).or_insert_with(|| migration::LiveGroup {
            rule: f.rule.to_owned(),
            title,
            count: 0,
            messages: Vec::new(),
        });
        g.count = g.count.saturating_add(1);
        g.messages
            .push(format!("{}: {}", f.subject.english(), f.message()));
    }
    groups.into_values().collect()
}

// -------------------------------------------------------------------------------------------------------------------
// Parts tables

pub use ew_import_tables::SiblingTables;

/// Part copies read from a parts table, ready for `parts.import`.
#[derive(Clone, PartialEq, Debug)]
pub struct PartsImport {
    /// The base name of the chosen file (the copies' provenance).
    pub source: String,
    /// The sibling tables that were read with it, by file name, in [`SiblingTables::FILE_NAMES`] order.
    pub siblings: Vec<String>,
    /// The project-local part copies in the `lib/` JSON form, in `parts.csv` row order.
    pub copies: Vec<serde_json::Value>,
    /// The project-local manufacturer copies the parts name, in the `lib/` JSON form, in name order.
    pub manufacturers: Vec<serde_json::Value>,
}

impl PartsImport {
    /// The `parts.import` of the part copies, then the manufacturer copies.
    pub fn params(&self) -> crate::commands::ImportParts {
        crate::commands::ImportParts {
            copies: self.copies.iter().chain(&self.manufacturers).cloned().collect(),
        }
    }
}

/// Why a parts table could not be read.
#[derive(Debug)]
pub enum PartsReadError {
    /// A file could not be read (its base name, the error).
    Io(String, std::io::Error),
    /// The tables were refused (the first problem, with its pointer).
    Import(ImportError),
    /// The front door refused the import: the importer panicked.
    Refused(Refusal),
}

impl From<Refusal> for PartsReadError {
    fn from(r: Refusal) -> PartsReadError {
        match r {
            Refusal::Import(e) => PartsReadError::Import(e),
            other => PartsReadError::Refused(other),
        }
    }
}

impl Said for PartsReadError {
    fn said(&self, lang: &str) -> String {
        match self {
            PartsReadError::Import(e) => refusal_said(e, lang),
            PartsReadError::Refused(r) => r.said(lang),
            // The operating system's own text says what is wrong with the file.
            PartsReadError::Io(name, e) => format!("{name}: {e}"),
        }
    }
}

/// The error for a log: a refusal as its plain kind line; the rest as it is said in the default language.
impl std::fmt::Display for PartsReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PartsReadError::Import(e) => write!(f, "{}", e.say()),
            PartsReadError::Refused(r) => write!(f, "{r:?}"),
            other @ PartsReadError::Io(..) => f.write_str(&other.said_by_default()),
        }
    }
}

impl std::error::Error for PartsReadError {}

/// The FnDefs that the part templates of a parts table resolve their keys in: the starter's (compiled in,
/// `ew_library::starter`), then the project's own, a held FnDef with a key the starter has not (a function
/// definition of the project's library, such as one a person made for a symbol of their own).
fn template_fndefs(session: &Session) -> ew_import_tables::BuiltinLibrary {
    let starter: Vec<LibDocument> = ew_library::starter::items()
        .iter()
        .filter(|i| i.kind == ew_library::starter::StarterKind::Fndef)
        .filter_map(|i| LibDocument::from_json(i.json).ok())
        .collect();
    let mut keys: std::collections::BTreeSet<String> = starter
        .iter()
        .filter_map(|d| match d {
            LibDocument::Fndef(c) => c.item.meta.key.as_ref().map(ToString::to_string),
            _ => None,
        })
        .collect();
    let q = session.query();
    // Of two held FnDefs with one key, the one of the lowest copy ID (the table's order).
    let own: Vec<LibDocument> = q
        .fndefs()
        .iter()
        .filter(|(_, c)| {
            c.item
                .meta
                .key
                .as_ref()
                .is_some_and(|k| keys.insert(k.to_string()))
        })
        .map(|(_, c)| LibDocument::Fndef((**c).clone()))
        .collect();
    ew_import_tables::BuiltinLibrary::new(starter.into_iter().chain(own)).unwrap_or_default()
}

/// Parses a `parts.csv` of the `ew` dialect (text) and its sibling tables into project-local part copies of the
/// project of `session` (`ew_import_tables::parse_parts_tables`, the templates' FnDef keys resolved in the starter
/// FnDefs and the project's own, [`template_fndefs`]). `source` is the chosen file's name; only its base name is kept.
///
/// A table that a spreadsheet saved with a byte-order mark (one leading U+FEFF) is read without it: the
/// user's path of `parts.import` and `ew import parts` accepts it, while the CSV bootstrap, which calls
/// `ew_import_tables` directly, stays strict.
///
/// # Errors
///
/// The first problem of any table, with its pointer (strict), or the front door's refusal ([`front_door`]).
pub fn parse_parts_tables(
    parts_csv: &str,
    siblings: &SiblingTables<'_>,
    session: &Session,
    source: &str,
) -> Result<PartsImport, Refusal> {
    let project = session.query().project().id;
    let fndefs = template_fndefs(session);
    fn unmarked(t: &str) -> &str {
        t.strip_prefix('\u{feff}').unwrap_or(t)
    }
    let siblings = &SiblingTables {
        part_cps: siblings.part_cps.map(unmarked),
        part_templates: siblings.part_templates.map(unmarked),
        cable_cores: siblings.cable_cores.map(unmarked),
        part_plc: siblings.part_plc.map(unmarked),
    };
    let sizes: Vec<u64> = [
        Some(parts_csv),
        siblings.part_cps,
        siblings.part_templates,
        siblings.cable_cores,
        siblings.part_plc,
    ]
    .into_iter()
    .flatten()
    .map(|t| t.len() as u64)
    .collect();
    let file = source.rsplit(['/', '\\']).next().unwrap_or(source);
    let copies = front_door(file, &sizes, &Limits::default(), None, || {
        ew_import_tables::parse_parts_tables(
            unmarked(parts_csv),
            siblings,
            ew_ids::Id::from_uuid(project.as_uuid()),
            source,
            &fndefs,
        )
    })?;
    let source = source.rsplit(['/', '\\']).next().unwrap_or(source).to_owned();
    let siblings = SiblingTables::FILE_NAMES
        .iter()
        .zip([
            siblings.part_cps,
            siblings.part_templates,
            siblings.cable_cores,
            siblings.part_plc,
        ])
        .filter(|(_, t)| t.is_some())
        .map(|(n, _)| (*n).to_owned())
        .collect();
    let manufacturers = copies
        .manufacturers
        .into_iter()
        .map(|c| serde_json::to_value(LibDocument::Manufacturer(c)).unwrap_or_default())
        .collect();
    let copies = copies
        .parts
        .into_iter()
        .map(|c| serde_json::to_value(LibDocument::Part(c)).unwrap_or_default())
        .collect();
    Ok(PartsImport {
        source,
        siblings,
        copies,
        manufacturers,
    })
}

/// Reads the parts table `path` and the sibling tables that lie in its folder (`part_cps.csv`, `part_templates.csv`,
/// `cable_cores.csv`, `part_plc.csv`; an absent table is skipped, so the import is parts-only without them) and
/// parses them for the project of `session` ([`parse_parts_tables`]). The host's file read: the CLI and the shell call
/// it, then dispatch `parts.import` with [`PartsImport::params`].
///
/// # Errors
///
/// [`PartsReadError::Io`] for a file that cannot be read (named by its base name), [`PartsReadError::Import`] for
/// refused tables.
pub fn read_parts_tables(path: &Path, session: &Session) -> Result<PartsImport, PartsReadError> {
    let name = |p: &Path| {
        p.file_name()
            .map_or_else(|| "parts.csv".to_owned(), |n| n.to_string_lossy().into_owned())
    };
    let read = |p: &Path| {
        let limit = ew_import_tables::TableLimits::default().max_file_bytes;
        let len = std::fs::metadata(p)
            .map_err(|e| PartsReadError::Io(name(p), e))?
            .len();
        if len > limit {
            return Err(PartsReadError::Import(ImportError::LimitExceeded {
                say: ew_interop_api::RefuseSay::LimitOf {
                    limit_what: ew_interop_api::LimitWhat::FileSize,
                    file: ew_interop_api::Datum::from_file(name(p)),
                    limit: limit.into(),
                }
                .into(),
            }));
        }
        std::fs::read_to_string(p).map_err(|e| PartsReadError::Io(name(p), e))
    };
    let parts = read(path)?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut texts: Vec<(&'static str, String)> = Vec::new();
    for file in SiblingTables::FILE_NAMES {
        let p = dir.join(file);
        if p.is_file() {
            texts.push((file, read(&p)?));
        }
    }
    let mut siblings = SiblingTables::default();
    for (file, text) in &texts {
        siblings.set(file, text);
    }
    parse_parts_tables(&parts, &siblings, session, &name(path)).map_err(PartsReadError::from)
}

// -------------------------------------------------------------------------------------------------------------------
// Tables of the `ew` dialect (`ew import csv`, FR-IMP-022)

pub use ew_import_qet::MAP_FILE;
pub use ew_import_tables::LibraryError;
pub use ew_import_tables::csv::CsvError;
pub use ew_interop_api::ImportMode;

/// Why `ew import csv` imports nothing.
#[derive(Debug)]
pub enum TablesError {
    /// The tables directory or one of its files cannot be read.
    Read {
        /// The directory or file.
        path: std::path::PathBuf,
        /// The error.
        error: std::io::Error,
    },
    /// The directory holds more CSV files than the importer reads (`Limits::max_input_files`).
    TooManyFiles {
        /// The limit.
        limit: usize,
    },
    /// The CSV files are larger together than the bootstrap's input limit (64 MiB, doc 14 §11).
    TooLarge {
        /// The limit in bytes.
        limit: u64,
    },
    /// A table of the dialect that is not readable CSV, with the reader's error (its line, and its column where the
    /// reader names one).
    Unreadable {
        /// The table's file name.
        file: String,
        /// The reader's error.
        error: CsvError,
    },
    /// The starter content does not make a library the tables can reference.
    Library(LibraryError),
    /// The import as a whole is refused (a limit, no project table, a file name that is a path).
    Import(ImportError),
    /// The front door refused the import: the importer panicked or its batch breaks the contract.
    Refused(Refusal),
}

/// The error for a log: a refusal as its plain kind line; the rest in the command line's words.
impl std::fmt::Display for TablesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TablesError::Import(e) => write!(f, "{}", e.say()),
            TablesError::Refused(r) => write!(f, "{r:?}"),
            other => f.write_str(&other.said_by_default()),
        }
    }
}

/// The words of the error in `lang`, every variant by its own. Only the command line (`ew import csv`) reads a directory
/// of tables, so a variant of the directory and of the starter content is worded in English, the command line's
/// language; the operating system's and the CSV reader's own text name what is wrong with a file.
impl Said for TablesError {
    fn said(&self, lang: &str) -> String {
        match self {
            TablesError::Import(e) => refusal_said(e, lang),
            TablesError::Refused(r) => r.said(lang),
            TablesError::Read { path, error } => format!("{}: {error}", path.display()),
            TablesError::TooManyFiles { limit } => {
                format!("the directory holds more than {limit} CSV files; nothing was imported")
            }
            TablesError::TooLarge { limit } => {
                format!(
                    "the CSV files are larger than {} together; nothing was imported",
                    ew_l10n::render::size_words(lang, *limit)
                )
            }
            TablesError::Unreadable { file, error } => {
                let head = format!("{file}: {error}");
                let tail = if head.ends_with('.') {
                    "Nothing was imported."
                } else {
                    "nothing was imported"
                };
                ew_l10n::listed(&[head.as_str(), tail])
            }
            TablesError::Library(e) => format!("starter content: {e}"),
        }
    }
}

impl std::error::Error for TablesError {}

/// Reads every `*.csv` regular file of `dir` (no links, no sub-directories), in file-name order: at most
/// `Limits::bootstrap_tables().max_input_files` files, their sum within the bootstrap's input limit, both checked before a byte is read.
///
/// # Errors
///
/// [`TablesError`]: an unreadable directory or file, too many files, too many bytes, a file name the importer
/// refuses.
pub fn read_tables(dir: &Path) -> Result<Vec<ImportInput>, TablesError> {
    use std::io::Read as _;
    let read_err = |path: &Path| {
        let path = path.to_path_buf();
        move |error| TablesError::Read { path, error }
    };
    let limit = ew_import_tables::bootstrap_context().limits.max_input_bytes;
    let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(read_err(dir))? {
        let entry = entry.map_err(read_err(dir))?;
        let is_file = entry.file_type().map_err(read_err(&entry.path()))?.is_file();
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !is_file || !name.ends_with(".csv") {
            continue;
        }
        let max_files = ew_interop_api::Limits::bootstrap_tables().max_input_files as usize;
        if files.len() == max_files {
            return Err(TablesError::TooManyFiles { limit: max_files });
        }
        files.push((name, entry.path()));
    }
    files.sort();
    let mut total: u64 = 0;
    let mut inputs = Vec::with_capacity(files.len());
    for (name, path) in files {
        let len = std::fs::metadata(&path).map_err(read_err(&path))?.len();
        if total.saturating_add(len) > limit {
            return Err(TablesError::TooLarge { limit });
        }
        // The file may grow after the size check: read at most what is left of the limit, plus one byte to see it.
        let left = limit - total;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|f| f.take(left.saturating_add(1)).read_to_end(&mut bytes))
            .map_err(read_err(&path))?;
        let read = bytes.len() as u64;
        if read > left {
            return Err(TablesError::TooLarge { limit });
        }
        total += read;
        let input = ImportInput::new(&name, bytes)
            .map_err(|e| TablesError::Import(ImportError::unsupported(Say::from(e))))?;
        inputs.push(input);
    }
    Ok(inputs)
}

/// Imports tables of the `ew` dialect with the symbols, FnDefs and forms of `library`
/// in `mode` (strict, the bootstrap's default, drops a row with a foreign colour code with EW-IMP-002; lenient keeps
/// it with EW-IMP-008). A table of the dialect that is not readable CSV refuses the import, with
/// the reader's line (the importer itself would only drop the table with a finding).
///
/// # Errors
///
/// [`TablesError::Unreadable`] for an unreadable table, [`TablesError::Library`] for starter content the tables
/// cannot reference, [`TablesError::Import`] when the import as a whole is refused. Row problems are report entries.
pub fn import_tables(
    inputs: &[ImportInput],
    library: &StarterLibrary,
    mode: ImportMode,
) -> Result<ImportBatch, TablesError> {
    let limits = ew_import_tables::TableLimits::default();
    let known: std::collections::BTreeSet<String> = ew_import_tables::table_names().collect();
    for input in inputs.iter().filter(|i| known.contains(i.name())) {
        if let Err(error) = ew_import_tables::csv::parse(input.bytes(), &limits) {
            return Err(TablesError::Unreadable {
                file: input.name().to_owned(),
                error,
            });
        }
    }
    let builtin =
        ew_import_tables::BuiltinLibrary::new(library.docs.iter().cloned()).map_err(TablesError::Library)?;
    let mut ctx = ew_import_tables::bootstrap_context();
    ctx.mode = mode;
    let sizes: Vec<u64> = inputs.iter().map(|i| i.bytes().len() as u64).collect();
    let importer = ew_import_tables::TablesImporter::new(builtin);
    front_door("the tables", &sizes, &ctx.limits, ctx.lineage.as_ref(), || {
        importer.import(inputs, &ctx)
    })
    .map_err(|r| match r {
        Refusal::Import(e) => TablesError::Import(e),
        other => TablesError::Refused(other),
    })
}

/// Why a new project was not written.
#[derive(Debug)]
pub enum CreateError {
    /// The target exists and is not an empty directory.
    NotEmpty(std::path::PathBuf),
    /// The batch does not pass the model's structural check.
    Model(String),
    /// Writing the project failed; nothing is left at the target.
    Write {
        /// The target directory.
        path: std::path::PathBuf,
        /// What failed.
        error: String,
    },
}

impl std::fmt::Display for CreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CreateError::NotEmpty(p) => write!(
                f,
                "{}: not an empty directory; the new project needs a new or empty directory",
                p.display()
            ),
            CreateError::Model(e) => write!(f, "the imported records do not make a project: {e}"),
            CreateError::Write { path, error } => {
                let head = format!("{}: {error}", path.display());
                let tail = if head.ends_with('.') {
                    "Nothing was written."
                } else {
                    "nothing was written"
                };
                f.write_str(&ew_l10n::listed(&[head.as_str(), tail]))
            }
        }
    }
}

impl std::error::Error for CreateError {}

/// Writes `batch` as a new project (generation 1) into `out`, which must not exist or be an empty directory: the
/// project is written into a new sibling directory and renamed to `out` once complete, so `out` never holds a part of
/// a project. A folder of `out` that does not exist is made, and removed again when the write fails. The project is not journalled and its lock is released afterwards. Returns whether the manifest written is
/// marked `unstable` (an unreleased format: the CLI warns).
///
/// # Errors
///
/// [`CreateError`]: `out` holds something, the batch does not make a model, or the write fails (the sibling directory
/// is removed again).
pub fn create_project(
    batch: &ImportBatch,
    out: &Path,
    store: crate::StoreOptions,
) -> Result<bool, CreateError> {
    let empty_dir = target_state(out)?;
    let session = session_from_batch(batch, SessionOptions::default()).map_err(CreateError::Model)?;
    write_new(session, out, empty_dir, store)
}

/// Writes `session` as a new project into `out` under [`create_project`]'s rule (`ew import qet --out`):
/// `out` absent or empty, the project written into a sibling directory and renamed when complete. Returns whether the
/// manifest written is marked `unstable`, as [`create_project`].
///
/// # Errors
///
/// [`CreateError`]: `out` holds something, or the write fails (the sibling directory is removed again).
pub fn create_project_from(
    session: Session,
    out: &Path,
    store: crate::StoreOptions,
) -> Result<bool, CreateError> {
    let empty_dir = target_state(out)?;
    write_new(session, out, empty_dir, store)
}

/// Whether `out` is an empty directory (`false`: it does not exist).
fn target_state(out: &Path) -> Result<bool, CreateError> {
    let empty_dir = match std::fs::symlink_metadata(out) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Ok(meta) if meta.is_dir() => {
            let mut entries = std::fs::read_dir(out).map_err(|e| CreateError::Write {
                path: out.to_path_buf(),
                error: e.to_string(),
            })?;
            if entries.next().is_some() {
                return Err(CreateError::NotEmpty(out.to_path_buf()));
            }
            true
        }
        Ok(_) => return Err(CreateError::NotEmpty(out.to_path_buf())),
        Err(e) => {
            return Err(CreateError::Write {
                path: out.to_path_buf(),
                error: e.to_string(),
            });
        }
    };
    if out.file_name().is_none() {
        return Err(CreateError::NotEmpty(out.to_path_buf()));
    }
    Ok(empty_dir)
}

/// The write of [`create_project`] and [`create_project_from`].
fn write_new(
    mut session: Session,
    out: &Path,
    empty_dir: bool,
    mut store: crate::StoreOptions,
) -> Result<bool, CreateError> {
    let Some(name) = out.file_name() else {
        return Err(CreateError::NotEmpty(out.to_path_buf()));
    };
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".import-{}", std::process::id()));
    let temp = parent.join(temp_name);
    let write_err = |error: String| CreateError::Write {
        path: out.to_path_buf(),
        error,
    };
    // A folder of `out` that does not exist yet is made (`--out a/b.ew` without `a`), and taken back with the rest when
    // the write fails: the topmost of them holds only what this call writes.
    let made = parent
        .ancestors()
        .take_while(|a| !a.as_os_str().is_empty() && !a.exists())
        .last();
    let made = made.map(Path::to_path_buf);
    std::fs::create_dir_all(parent).map_err(|e| write_err(format!("{}: {e}", parent.display())))?;
    // A new directory of ours: `create_dir` fails when anything is at that name.
    if let Err(e) = std::fs::create_dir(&temp) {
        if let Some(made) = &made {
            let _ = std::fs::remove_dir_all(made);
        }
        return Err(write_err(format!("{}: {e}", temp.display())));
    }
    store.state_dir = None;
    let written = match session.create(&temp, store) {
        Ok(()) => {
            let unstable = session.store().is_some_and(ew_store::Store::writes_unstable);
            session.close();
            let moved = if empty_dir {
                std::fs::remove_dir(out).and_then(|()| std::fs::rename(&temp, out))
            } else {
                std::fs::rename(&temp, out)
            };
            moved.map(|()| unstable).map_err(|e| write_err(e.to_string()))
        }
        Err(e) => {
            session.close();
            Err(write_err(e.to_string()))
        }
    };
    if written.is_err() {
        // Only the directories created above, which hold only what this call wrote.
        let _ = std::fs::remove_dir_all(&temp);
        if let Some(made) = &made {
            let _ = std::fs::remove_dir_all(made);
        }
    } else {
        use ew_store::Vfs as _;
        let _ = ew_store::OsVfs.sync_dir(parent);
    }
    written
}
