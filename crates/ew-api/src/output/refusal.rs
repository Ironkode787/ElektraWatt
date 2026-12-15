// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Why an export, a list, an archive or a workbook was not written, in words a window renders in its language: one
//! sentence per kind of [`OutputError`], [`RowsError`], [`ZipError`] and [`XlsxError`], each by key. Their `Display` stays the command line's
//! English. [`super::pdf_refusal`] words the PDF writer's refusals.

use ew_export::SvgError;
use ew_interop_api::ArchiveNameWhy;
use ew_l10n::{Text, TextArg};
use ew_reports::xlsx::{MAX_SHEET_COLUMNS, MAX_SHEET_ROWS, XlsxError};
use ew_zip::{NameWhy, ZipError};

use super::{OutputError, RowsError, SelectionError};

/// Why an export did not complete, in words: the page selection's refusal with the folio or section as typed, the
/// PDF or SVG writer's refusal.
pub fn output_refusal(e: &OutputError) -> Text {
    match e {
        OutputError::Selection(s) => selection_refusal(s),
        OutputError::Pdf(e) => super::pdf_refusal(e),
        OutputError::Svg(e) => svg_refusal(e),
        // Only the command line draws a page as a picture (`ew export png`, `ew render --png`, `ew migrate`), and it
        // says the English of `Display`; the window draws no PNG and meets none of these.
        OutputError::Raster(_) => text!("output-raster"),
    }
}

/// Why the pages could not be chosen, in words.
fn selection_refusal(e: &SelectionError) -> Text {
    match e {
        SelectionError::EmptyItem(spec) => text!("output-empty-item", spec.as_str()),
        SelectionError::EmptySection(spec) => text!("output-empty-section", spec.as_str()),
        SelectionError::NoSection { number, known } if known.is_empty() => {
            text!("output-no-sections", number.as_str())
        }
        SelectionError::NoSection { number, known } => {
            text!("output-no-section", number.as_str(), known.join(", "))
        }
        SelectionError::Backwards(item) => text!("output-backwards", item.as_str()),
        SelectionError::NoRows(item) => text!("output-no-rows", item.as_str()),
        SelectionError::DividerPlace { folio, section } => {
            text!("output-divider-place", folio.as_str(), section.as_str())
        }
        SelectionError::NotAFolio(item) => text!("output-not-a-folio", item.as_str()),
        SelectionError::Ambiguous(item) => text!("output-ambiguous", item.as_str()),
        SelectionError::UnknownFolio(folio) => text!("output-unknown-folio", folio.as_str()),
        SelectionError::NoPages => text!("pdf-no-pages"),
        SelectionError::SameFile { first, second, file } => {
            text!("output-same-file", first.as_str(), second.as_str(), file.as_str())
        }
        SelectionError::Cancelled => text!("output-cancelled"),
    }
}

/// Why the SVG writer wrote no file, in words; a page by its place in the set.
fn svg_refusal(e: &SvgError) -> Text {
    let page = |index: usize| TextArg::Count(index as u64 + 1);
    match e {
        SvgError::NoPages => text!("pdf-no-pages"),
        SvgError::PageSize { index } => text!("svg-page-size", page(*index)),
        SvgError::DuplicateFile { index, name } => text!("svg-duplicate-file", page(*index), name.as_str()),
    }
}

/// Why a rework list could not be made, in words: a release by its label, an archive by its file name (the folder is
/// the project's, or the one the person chose), never a path.
pub fn rework_refusal(e: &crate::ReworkError) -> Text {
    use crate::{ArchiveOpenError, ReworkError};
    match e {
        ReworkError::NoRelease | ReworkError::NotReleased(_) => text!("rework-no-release"),
        ReworkError::NotAFileName { label } => text!(
            "rework-archive-name",
            label.as_str(),
            ew_store::archive::file_name(label)
        ),
        ReworkError::NoArchive { label, name, .. } => {
            text!("rework-no-archive", label.as_str(), name.as_str())
        }
        ReworkError::OtherArchive { label, path } => text!(
            "rework-other-archive",
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            label.as_str()
        ),
        ReworkError::Open(ArchiveOpenError::TooLarge { .. }) => text!("rework-archive-too-large"),
        ReworkError::Open(ArchiveOpenError::Io(e)) => text!("rework-not-opened", io_cause(e)),
        // The archive's own words name its entries and paths: what is, in words.
        ReworkError::Open(
            ArchiveOpenError::Archive(_) | ArchiveOpenError::Description | ArchiveOpenError::Open(_),
        ) => text!("rework-not-an-archive"),
    }
}

/// Why a file could not be written or read, in words by the error's kind (a file in use on Windows has its own), never
/// a path; a kind without words of its own is said as an error of the system, without the standard library's English
/// name for it ("other error", "uncategorized error"), which tells the reader nothing in any language.
pub fn io_cause(e: &std::io::Error) -> Text {
    // ERROR_SHARING_VIOLATION: another program holds the file open (a PDF viewer).
    if cfg!(windows) && e.raw_os_error() == Some(32) {
        return text!("job-cause-in-use");
    }
    match e.kind() {
        std::io::ErrorKind::NotFound => text!("job-cause-no-folder"),
        std::io::ErrorKind::PermissionDenied => text!("job-cause-denied"),
        std::io::ErrorKind::StorageFull => text!("job-cause-full"),
        std::io::ErrorKind::InvalidInput => text!("job-cause-file-name"),
        std::io::ErrorKind::NotADirectory => text!("job-cause-not-folder"),
        _ => text!("job-cause-other"),
    }
}

/// [`io_cause`] of a file the person named to be read: a missing file is said as one (where a write's missing file is
/// its folder's).
pub fn read_cause(e: &std::io::Error) -> Text {
    if e.kind() == std::io::ErrorKind::NotFound {
        return text!("job-cause-no-file");
    }
    io_cause(e)
}

/// Why an archive (a package, a workbook's container) was not written, in words: a name it may not hold, a name twice,
/// a size beyond a ZIP without ZIP64.
pub fn zip_refusal(e: &ZipError) -> Text {
    match e {
        ZipError::Name { name, why } => text!(
            "ewz-entry-name",
            ew_checks::rules::imp::word_text(archive_name_why(*why)),
            name.escape_debug().to_string()
        ),
        ZipError::Duplicate { name } => text!("zip-entry-twice", name.as_str()),
        ZipError::TooLarge => text!("zip-too-large"),
        // The reader's alone (`ew_zip::read`): a written archive never meets them, and an archive that is read is
        // worded by what reads it (`ewz_refusal`).
        ZipError::Limit { .. } | ZipError::Malformed { .. } | ZipError::Corrupt { .. } => {
            text!("zip-not-written")
        }
    }
}

/// The words of why a name is no path an archive may hold, as the importers word one (`import-word-name_why-*`).
pub(crate) fn archive_name_why(why: NameWhy) -> ArchiveNameWhy {
    match why {
        NameWhy::Empty => ArchiveNameWhy::Empty,
        NameWhy::TooLong => ArchiveNameWhy::TooLong,
        NameWhy::Backslash => ArchiveNameWhy::Backslash,
        NameWhy::Colon => ArchiveNameWhy::Colon,
        NameWhy::Control => ArchiveNameWhy::Control,
        NameWhy::Absolute => ArchiveNameWhy::Absolute,
        NameWhy::Directory => ArchiveNameWhy::Directory,
        NameWhy::ParentSegment => ArchiveNameWhy::ParentSegment,
        NameWhy::EmptySegment => ArchiveNameWhy::EmptySegment,
        NameWhy::FileAndDirectory => ArchiveNameWhy::FileAndDirectory,
    }
}

/// Why a list could not be written, in words: a list by its kind's name or as it was named (a folio), a strip by its
/// tag, a workbook's refusal by [`xlsx_refusal`]. The command line's own ways of naming a list (`--block`, `--kind`)
/// are said as what they ask for.
pub fn rows_refusal(e: &RowsError) -> Text {
    let kind = |kind: &str| {
        ew_reports::words::kind_word(kind).map_or_else(|| TextArg::Plain(kind.to_owned()), TextArg::Text)
    };
    let tags = |tags: &[String]| tags.join(", ");
    match e {
        RowsError::NoBlock(k) => text!("rows-no-block", kind(k)),
        RowsError::UnknownBlock(name) => text!("rows-unknown-block", name.as_str()),
        RowsError::AmbiguousBlock(name, _) => text!("rows-ambiguous-block", name.as_str()),
        RowsError::WrongKind {
            block,
            kind: is,
            want,
        } => {
            text!("rows-wrong-kind", block.as_str(), kind(is), kind(want))
        }
        RowsError::NotDerived {
            kind: k,
            why: ew_reports::NotDerived::Unsupported(_),
        } => text!("rows-not-derived-unsupported", kind(k)),
        RowsError::NotDerived {
            kind: k,
            why: ew_reports::NotDerived::Cycle(_),
        } => text!("rows-not-derived-cycle", kind(k)),
        RowsError::NoKindRows(k) => text!("rows-no-kind-rows", kind(k)),
        RowsError::UnknownStrip(tag, there) if there.is_empty() => text!("rows-unknown-strip", tag.as_str()),
        RowsError::UnknownStrip(tag, there) => text!("rows-unknown-strip-listed", tag.as_str(), tags(there)),
        RowsError::AmbiguousStrip(tag, fulls) => text!("rows-ambiguous-strip", tag.as_str(), tags(fulls)),
        RowsError::NoPages(block) => text!("rows-no-pages", block.as_str()),
        // The command line's alone (`--block` with `--kind`, `--kind` with `--format pdf`, `--kind <name>`): the window
        // names a list by its block.
        RowsError::KindAndBlock => text!("rows-kind-and-block"),
        RowsError::KindPages => text!("rows-kind-pages"),
        RowsError::UnknownKind(name, _) => text!("rows-unknown-kind", name.as_str()),
        RowsError::KindOneStrip => text!("rows-kind-one-strip"),
        RowsError::Xlsx(e) => xlsx_refusal(e),
    }
}

/// Why a workbook was not written, in words: a sheet beyond the rows or columns a sheet holds (the limit by the one
/// formatter of counts), the container's refusal.
pub fn xlsx_refusal(e: &XlsxError) -> Text {
    let count = |n: usize| TextArg::Count(n as u64);
    match e {
        XlsxError::TooManyRows(sheet, n) => {
            text!(
                "xlsx-too-many-rows",
                sheet.as_str(),
                count(*n),
                count(MAX_SHEET_ROWS)
            )
        }
        XlsxError::TooManyColumns(sheet, n) => {
            text!(
                "xlsx-too-many-columns",
                sheet.as_str(),
                count(*n),
                count(MAX_SHEET_COLUMNS)
            )
        }
        XlsxError::Zip(e) => text!("xlsx-zip", zip_refusal(e)),
        XlsxError::NoBaseDigest(table) => text!("xlsx-no-base-digest", table.as_str()),
    }
}
