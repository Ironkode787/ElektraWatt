// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What File ▸ Import… takes and the state of its cards and jobs, which the frame holds (`Frame::import`): the import
//! and re-import cards and the jobs behind them, a drawing import's job, and the kinds of file each import takes by
//! its extension. The importers themselves (`shell/start/`) read and change them.

use std::path::PathBuf;

use ew_api::Session;
use ew_api::dxf::Unit;
use ew_api::eplan::ReportTarget;
use ew_api::ew_jobs::Job;
use ew_api::import::{ImportBatch, LineageInfo, Refusal, ReimportError};

use super::Dialog;
use super::said::Banner;

/// The import and re-import cards of the shell and their jobs.
#[derive(Default)]
pub(in crate::shell) struct ImportState {
    /// The imported project the import card shows.
    pub(in crate::shell) pending: Option<PendingImport>,
    /// The import job running for the import card.
    pub(in crate::shell) job: Option<ImportJob>,
    /// The previewed re-import the re-import card shows.
    pub(in crate::shell) reimport_pending: Option<ew_api::import::Reimport>,
    /// The re-import job running for the re-import card.
    pub(in crate::shell) reimport_job: Option<ReimportJob>,
    /// The project (its epoch), file and lineage of the re-import's proposal (T6) shown last: its Re-import imports
    /// into that lineage, in that project only.
    pub(in crate::shell) reimport_proposal: Option<(u64, PathBuf, ew_api::import::LineageInfo)>,
    /// The re-import's proposal (T6) or card that waits behind a dialog open when its job ended.
    pub(in crate::shell) reimport_waiting: Option<Dialog>,
    /// The EPLAN Data Portal terms notice was shown in this session (FR-IMP-026).
    pub(in crate::shell) edz_terms: bool,
    /// The drawing import running as a job.
    pub(in crate::shell) drawing: Option<DrawingJob>,
    /// The imports whose reading runs as a job.
    pub(in crate::shell) reads: Vec<crate::shell::read_jobs::ReadJob>,
}

/// An imported project the import card shows, not written yet.
#[derive(Debug)]
pub(crate) struct PendingImport {
    /// The session of the committed import.
    pub(in crate::shell) session: Session,
    /// The folder the user chose.
    pub(in crate::shell) dir: PathBuf,
    /// The banner of the opened project.
    pub(in crate::shell) banner: Banner,
    /// The import card while another dialog is open: it opens when that dialog closes.
    pub(in crate::shell) waiting: Option<Dialog>,
}

/// A running import job of the window: the importer on its own thread, with what its end needs.
#[derive(Debug)]
pub(crate) struct ImportJob {
    /// The job: the batch, or why the front door refused the file.
    pub(in crate::shell) job: Job<Result<ew_api::import::ImportBatch, Refusal>>,
    /// The source's file name.
    pub(in crate::shell) name: String,
    /// The folder the user chose.
    pub(in crate::shell) dir: PathBuf,
    /// The banner's and the card's notes, each a sentence of its own worded where it is shown: no starter content, a
    /// symbol map read (doc 14 §4.17).
    pub(in crate::shell) library_notes: Vec<ew_api::Text>,
}

/// A running re-import job of the window: the importer on its own thread, with what its end needs.
#[derive(Debug)]
pub(crate) struct ReimportJob {
    /// The job: what it found, or why the re-import was refused.
    pub(in crate::shell) job: Job<Result<ReimportFound, ReimportError>>,
    /// The source's file name.
    pub(in crate::shell) name: String,
    /// The file's path, as the proposal's Re-import names it.
    pub(in crate::shell) path: PathBuf,
    /// The epoch of the project the job reads.
    pub(in crate::shell) epoch: u64,
}

/// What a re-import job found: a proposed lineage still to be accepted (T6), or the batch imported into the
/// lineage it re-imports into.
#[derive(Debug)]
pub(crate) enum ReimportFound {
    /// A lineage matched by its items, not accepted yet.
    Proposed {
        /// The lineage.
        lineage: LineageInfo,
        /// The source name of its earlier import.
        source: String,
        /// The share of the file's source keys it holds, in per cent.
        percent: u32,
    },
    /// The file imported into the lineage.
    Batch {
        /// The lineage.
        lineage: LineageInfo,
        /// The batch.
        batch: Box<ImportBatch>,
    },
}

/// What a drawing import does after its job: the target (`page`, `underlay`), the unit of a drawing without one, an
/// underlay's `embed`, and a DWG's converter with whether it was chosen now (kept in the settings once it converted).
pub(crate) struct Apply {
    pub(in crate::shell) target: String,
    pub(in crate::shell) units: Option<Unit>,
    pub(in crate::shell) embed: bool,
    pub(in crate::shell) converter: Option<(String, bool)>,
}

/// A drawing import running as a job: the job, and what its end needs.
pub(crate) struct DrawingJob {
    pub(in crate::shell) job: ew_api::ew_jobs::Job<Result<Drawn, DrawingError>>,
    pub(in crate::shell) after: AfterDrawing,
}

/// What a drawing import's end needs: its entry in the Jobs pane, the project session it is for, the file, and what it
/// does (`apply`: none opens the dialog).
pub(crate) struct AfterDrawing {
    pub(in crate::shell) number: u64,
    pub(in crate::shell) epoch: u64,
    pub(in crate::shell) file: PathBuf,
    pub(in crate::shell) name: String,
    pub(in crate::shell) kind: DrawingKind,
    pub(in crate::shell) apply: Option<Apply>,
}

impl std::fmt::Debug for DrawingJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DrawingJob({})", self.after.number)
    }
}

/// What a drawing import's job read: the name and bytes the import takes (a DWG's converted DXF), its report notes,
/// whether a DXF's header names no unit, and the drawing converted for a page.
pub(crate) struct Drawn {
    pub(in crate::shell) name: String,
    pub(in crate::shell) bytes: Vec<u8>,
    pub(in crate::shell) notes: Vec<ew_api::import::ReportEntry>,
    pub(in crate::shell) unitless: bool,
    pub(in crate::shell) converted: Option<ew_api::dxf::Converted>,
}

/// Why a drawing import's job read nothing.
pub(crate) enum DrawingError {
    /// The file cannot be read.
    Read,
    /// The reader or the converter refused it, in words.
    Refused(String),
    /// Its Cancel was pressed.
    Cancelled,
}

/// The kind of drawing File ▸ Import… takes, by the file's extension.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DrawingKind {
    /// A DXF drawing.
    Dxf,
    /// A DWG drawing, read through the ODA File Converter.
    Dwg,
    /// A page of a PDF, as an underlay only.
    Pdf,
}

impl DrawingKind {
    /// The extensions File ▸ Import… takes for a drawing, with their kinds.
    pub const EXTENSIONS: [(&'static str, DrawingKind); 3] = [
        ("dxf", DrawingKind::Dxf),
        ("dwg", DrawingKind::Dwg),
        ("pdf", DrawingKind::Pdf),
    ];

    /// The kind of an extension (`dxf`, `dwg`, `pdf`, any case).
    pub fn of(ext: &str) -> Option<DrawingKind> {
        let ext = ext.to_ascii_lowercase();
        Self::EXTENSIONS.iter().find(|(e, _)| *e == ext).map(|(_, k)| *k)
    }
}

/// What File ▸ Import… takes for EPLAN data, by the file's extension.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EplanKind {
    /// An EDZ part package.
    Edz,
    /// An EPLAN parts XML or a part XML.
    PartsXml,
    /// A report spreadsheet.
    Report,
}

impl EplanKind {
    /// The extensions File ▸ Import… takes for EPLAN data, with their kinds.
    pub const EXTENSIONS: [(&'static str, EplanKind); 6] = [
        ("edz", EplanKind::Edz),
        ("7z", EplanKind::Edz),
        ("zip", EplanKind::Edz),
        ("xml", EplanKind::PartsXml),
        ("xlsx", EplanKind::Report),
        ("csv", EplanKind::Report),
    ];

    /// The kind of an extension (any case).
    pub fn of(ext: &str) -> Option<EplanKind> {
        let ext = ext.to_ascii_lowercase();
        Self::EXTENSIONS.iter().find(|(e, _)| *e == ext).map(|(_, k)| *k)
    }
}

/// The step of the EPLAN import dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EplanStep {
    /// The Data Portal terms notice before an EDZ's first import of the session.
    Terms,
    /// A report's mappings that fit the file: `(name, target)`, the user's saved mapping first (`saved`).
    Report {
        /// The mappings that fit, by name.
        fits: Vec<(String, ReportTarget)>,
        /// Whether the first of them is the user's saved mapping.
        saved: bool,
    },
}

/// The extensions File ▸ Import… takes, its file dialog's filter: a QElectroTech project, a project archive, the
/// drawings and EPLAN's data.
pub(super) fn import_extensions() -> Vec<&'static str> {
    ["qet", "ewz"]
        .into_iter()
        .chain(DrawingKind::EXTENSIONS.iter().map(|(e, _)| *e))
        .chain(EplanKind::EXTENSIONS.iter().map(|(e, _)| *e))
        .collect()
}

/// What `parts.import` does with a file, decided by its extension and whether Parts stands on the drawing or the
/// Symbols shelf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell) enum PartsImportKind {
    Table,
    Outline,
    EplanParts,
    Symbol,
}

/// The spreadsheet extensions `parts.import` reads as a parts table.
pub(in crate::shell) const PARTS_TABLE_EXTENSIONS: [&str; 2] = ["xlsx", "csv"];

/// The drawing extension `parts.import` reads as a part's front outline.
pub(in crate::shell) const PARTS_OUTLINE_EXTENSIONS: [&str; 1] = ["dxf"];

/// The EPLAN extensions `parts.import` reads as parts (not reports, which go to the table reader).
pub(in crate::shell) fn eplan_parts_extensions() -> Vec<&'static str> {
    EplanKind::EXTENSIONS
        .iter()
        .filter(|(_, k)| *k != EplanKind::Report)
        .map(|(e, _)| *e)
        .collect()
}

/// The extensions only a symbol is read from, which `parts.import` sends on to the symbol editor wherever Parts stands.
pub(in crate::shell) fn symbol_only_extensions() -> Vec<&'static str> {
    super::symbol_document::FILE_EXTENSIONS
        .into_iter()
        .filter(|e| parts_import_kind(e, false) == Some(PartsImportKind::Symbol))
        .collect()
}

/// Every extension `parts.import` takes, in filter order: the first filter of its file dialog.
pub(in crate::shell) fn parts_import_extensions() -> Vec<&'static str> {
    PARTS_TABLE_EXTENSIONS
        .into_iter()
        .chain(PARTS_OUTLINE_EXTENSIONS)
        .chain(eplan_parts_extensions())
        .chain(symbol_only_extensions())
        .collect()
}

/// What `parts.import` does with a file of `ext` (any case). `drawing` is true on the symbol editor or the Symbols
/// shelf, where a format read by both parts and symbols goes to the symbol editor.
pub(in crate::shell) fn parts_import_kind(ext: &str, drawing: bool) -> Option<PartsImportKind> {
    let ext = ext.to_ascii_lowercase();
    if PARTS_TABLE_EXTENSIONS.contains(&ext.as_str()) {
        Some(PartsImportKind::Table)
    } else if PARTS_OUTLINE_EXTENSIONS.contains(&ext.as_str()) {
        Some(if drawing {
            PartsImportKind::Symbol
        } else {
            PartsImportKind::Outline
        })
    } else if EplanKind::of(&ext).is_some_and(|k| k != EplanKind::Report) {
        Some(if drawing {
            PartsImportKind::Symbol
        } else {
            PartsImportKind::EplanParts
        })
    } else if super::symbol_document::FILE_EXTENSIONS.contains(&ext.as_str()) {
        Some(PartsImportKind::Symbol)
    } else {
        None
    }
}
