// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! PDF (outline, links, named destinations, page labels, PDF/A-2b), SVG, DXF and PNG export.
//!
//! So far: the PDF writer [`pdf_bytes`] / [`pdf`] over sheet display lists (doc 09 §4.2, §4.3;
//! ADR-0015 decision 5), and PNG through the CPU renderer, re-exported as [`ew_render_cpu`]. The
//! SVG writer [`svg`] over the same display lists (doc 09 §4.4, FR-OUT-013) and the parallel page phase
//! [`par_map`] with results by page index (FR-OUT-019). The SVG pages embed
//! their font subsets, made by [`subset_glyf`], which keeps the glyph IDs and the `cmap`.

#![forbid(unsafe_code)]

mod dxf;
mod font_subset;
mod parallel;
mod pdf;
mod svg;

pub use dxf::{
    DXF_SET_EXTENSIONS, DrillEntity, DrillSheet, DxfAttribute, DxfFace, DxfFile, DxfLayers, DxfOptions,
    DxfPicture, DxfSet, DxfSheet, FLATNESS_NM, draws_whole, drilling_dxf, dxf, dxf_file_name, is_line,
};
pub use font_subset::{MAX_COMPOSITE_DEPTH, MAX_FONT_BYTES, SubsetError, cmap_glyphs, subset_glyf};
pub use parallel::{Parallelism, par_map};
pub use pdf::{
    Conformance, OutlineEntry, PdfDate, PdfError, PdfOptions, PdfOutput, PdfPage, PdfReport, outline_entries,
    pdf, pdf_bytes,
};
pub use svg::{SvgError, SvgFace, SvgFile, SvgOptions, SvgOutput, SvgReport, svg, svg_file_name, svg_id};
