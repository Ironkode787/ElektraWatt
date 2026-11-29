// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The project's typeface (doc 09 §4.8): the font set every page layer, the panel labels and the export shape the
//! project's texts with ([`ProjectFontsQ`], [`fonts`]), and the fonts the writers and renderers draw them with
//! ([`DrawingFonts`]).
//!
//! The set is the bundled one, or with `settings.typeface` the set of `ew_text::typeface_set` over the file the project
//! holds. A setting whose file the project does not hold, or whose bytes are no font, prints with the bundled set and
//! says so ([`TypefaceState`]). The query reads the asset store only when a typeface is set, and an image the project
//! gains gives the same value, so it redraws no page.

use std::collections::BTreeMap;

use ew_dl::FontKey;
use ew_render_cpu::{FontBytes, FontResolver};
pub use ew_reports::{ProjectFonts, ProjectFontsQ, TypefaceState, fonts};

impl crate::Session {
    /// What became of the project's typeface setting (the Text styles page's *Standard typeface* line).
    pub fn typeface(&self) -> TypefaceState {
        self.query().get::<ProjectFontsQ>(()).state.clone()
    }
}

/// The fonts the writers and renderers draw a display list's glyph runs with: the bundled faces
/// ([`super::font_bytes`]) and the face of every typeface this process built a set with (`ew_text::typeface_file`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct DrawingFonts;

impl FontResolver for DrawingFonts {
    fn font(&self, key: FontKey) -> Option<FontBytes> {
        super::font_bytes()
            .get(&key)
            .cloned()
            .or_else(|| ew_text::typeface_file(key).map(|data| FontBytes { data, index: 0 }))
    }
}

/// The files of `keys` as [`DrawingFonts`] finds them: what an adapter that renders a print set needs (the faces its
/// PDF embedded, `PdfReport::fonts`).
pub fn font_files(keys: impl IntoIterator<Item = FontKey>) -> BTreeMap<FontKey, FontBytes> {
    keys.into_iter()
        .filter_map(|k| Some((k, DrawingFonts.font(k)?)))
        .collect()
}
