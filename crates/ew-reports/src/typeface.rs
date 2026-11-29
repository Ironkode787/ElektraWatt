// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The project's typeface and effective text styles (doc 09 §4.8, ADR-0032): shared by report pagination
//! ([`crate::queries`]), `ew-api`'s scene builder and exports.

use std::fmt;
use std::sync::Arc;

use ew_derive::{Policy, Q, Query};
use ew_dl::FontKey;
use ew_text::{Family, FontSet, TextStyleTable, Weight};

/// What became of the project's typeface setting.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TypefaceState {
    /// No typeface is set: the bundled faces print.
    Bundled,
    /// The file prints the Standard typeface.
    Loaded {
        /// The file's name, as the setting keeps it.
        name: String,
        /// The family its name table names (`Liberation Sans`).
        family: String,
        /// Its face, as the glyph runs name it (`DrawingFonts` holds its file).
        face: FontKey,
    },
    /// The setting names a file the project does not hold: the bundled faces print.
    Missing {
        /// The file's name.
        name: String,
    },
    /// The file the setting names is no font the text stack reads: the bundled faces print.
    Unusable {
        /// The file's name.
        name: String,
    },
}

/// The fonts the project's texts are shaped with, and what became of its typeface.
pub struct ProjectFonts {
    /// The set: [`ew_text::bundled`] or the typeface's.
    pub set: &'static FontSet,
    /// The setting's outcome.
    pub state: TypefaceState,
}

impl PartialEq for ProjectFonts {
    fn eq(&self, other: &ProjectFonts) -> bool {
        std::ptr::eq(self.set, other.set) && self.state == other.state
    }
}

impl Eq for ProjectFonts {}

impl fmt::Debug for ProjectFonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProjectFonts")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// `project_fonts()`: the project's font set (see the module documentation).
#[derive(Debug)]
pub struct ProjectFontsQ;

impl Query for ProjectFontsQ {
    type Key = ();
    type Value = ProjectFonts;
    const FAMILY: &'static str = "project_fonts";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, (): &()) -> Arc<ProjectFonts> {
        let bundled = || ProjectFonts {
            set: ew_text::bundled(),
            state: TypefaceState::Bundled,
        };
        let Some(t) = q.project().settings.typeface.clone() else {
            return Arc::new(bundled());
        };
        let fonts = match q.typeface_bytes(&t.asset) {
            None => ProjectFonts {
                state: TypefaceState::Missing { name: t.name },
                ..bundled()
            },
            Some(bytes) => match ew_text::typeface_set(&bytes) {
                Ok(set) => {
                    let face = set.face_for(&ew_text::TextStyle::regular(ew_units::Nm(1)));
                    ProjectFonts {
                        set,
                        state: TypefaceState::Loaded {
                            name: t.name,
                            family: face.family_name.clone(),
                            face: face.key,
                        },
                    }
                }
                Err(_) => ProjectFonts {
                    state: TypefaceState::Unusable { name: t.name },
                    ..bundled()
                },
            },
        };
        Arc::new(fonts)
    }
}

/// The font set the project's texts are shaped with.
pub fn fonts(q: &Q) -> &'static FontSet {
    q.get::<ProjectFontsQ>(()).set
}

/// The project's effective text-style table (ADR-0032) as the scene's table: the rows of `ew_derive::text_styles`
/// in their order.
pub fn text_style_table(q: &Q) -> TextStyleTable {
    table_from_style_rows(&ew_derive::text_styles(q))
}

/// The effective styles of a new basic project, for a document preview before any project is open.
pub fn new_project_text_style_table() -> TextStyleTable {
    let settings = ew_schema::ProjectSettings {
        text_styles: ew_schema::new_project_text_styles(),
        ..Default::default()
    };
    table_from_style_rows(&ew_schema::effective_text_styles(&settings))
}

fn table_from_style_rows(rows: &[ew_schema::EffectiveStyle]) -> TextStyleTable {
    TextStyleTable::from_rows(rows.iter().map(|s| {
        let weight = if s.is_bold() {
            Weight::Bold
        } else {
            Weight::Regular
        };
        let family = match s.face {
            ew_schema::Typeface::Narrow => Family::Narrow,
            ew_schema::Typeface::Mono => Family::Mono,
            ew_schema::Typeface::TechnicalDrawing => Family::Technical,
            ew_schema::Typeface::Standard | ew_schema::Typeface::Unknown(_) => Family::Default,
        };
        (s.key.as_str(), s.em, weight, family)
    }))
}
