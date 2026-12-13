// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Why an export, an archive or a workbook was not written, in words a window renders in its language: one sentence
//! per kind of [`OutputError`], [`ZipError`] and [`XlsxError`], each by key. Their `Display` stays the command line's
//! English. [`super::pdf_refusal`] words the PDF writer's refusals.

use ew_export::SvgError;
use ew_interop_api::ArchiveNameWhy;
use ew_l10n::{Text, TextArg};
use ew_reports::xlsx::{MAX_SHEET_COLUMNS, MAX_SHEET_ROWS, XlsxError};
use ew_zip::{NameWhy, ZipError};

use super::{OutputError, SelectionError};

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
