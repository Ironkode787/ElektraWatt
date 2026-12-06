// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool overlay: what a tool draws while it works, in sheet nanometres, toolkit-neutral and
//! never persisted.
//!
//! The items are drawn in order above the hover and selection outlines and below the snap markers and the grid
//! cursor: `ew-render2d`'s overlay module maps lines, polylines, rectangles, ghosts and markers to whole physical
//! pixels for both canvas backends and the headless snapshot; the window draws the labels as chips in the chrome
//! font, `ui.describe` lists them, and `canvas.snapshot` leaves them out. The tokens are provisional (the
//! theme replaces them); the shapes carry the meaning (NFR-A11Y-03).

use std::sync::Arc;

use ew_api::geometry::orient_point;
use ew_units::Rect;

use super::Snapper;

/// The sheet points of an [`OverlayItem::Paths`] item on the page whose snapper is `snapper`: each vertex oriented,
/// translated to the origin's page point and mapped by the page-to-sheet map.
pub fn paths_on_sheet(
    paths: &[Vec<(i64, i64)>],
    transform: (u8, (i64, i64)),
    snapper: &Snapper,
) -> Vec<Vec<(i64, i64)>> {
    let (o, origin) = transform;
    paths
        .iter()
        .map(|line| {
            line.iter()
                .map(|p| {
                    let q = orient_point(o, *p);
                    snapper.page_to_sheet((origin.0.saturating_add(q.0), origin.1.saturating_add(q.1)))
                })
                .collect()
        })
        .collect()
}

/// The colour token of a line (provisional: `ghost` #0072B2, `snap` #009E73, `measure` #A86F00, `rubber-band`
/// #0072B2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    /// The geometric ghost of a drag.
    Ghost,
    /// A snap indication.
    Snap,
    /// The Measure tool.
    Measure,
    /// A rubber band.
    RubberBand,
    /// Selected cell / frame part highlight (NIT-6).
    Selection,
}

/// Solid, dashed 4 pixels on and 4 off, or dotted 1 pixel on and 2 off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dash {
    /// Solid.
    Solid,
    /// Dashed.
    Dashed,
    /// Dotted: a guide while a symbol is placed by hand (docs/design/06a-drafting.md §6).
    Dotted,
}

/// How a line is drawn: 1 pixel wide (2 at `ppp ≥ 2`), solid, dashed or dotted, in a token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    /// Solid or dashed.
    pub dash: Dash,
    /// The colour token.
    pub token: Token,
}

impl Style {
    /// A solid line in `token`.
    pub const fn solid(token: Token) -> Style {
        Style {
            dash: Dash::Solid,
            token,
        }
    }

    /// A dashed line in `token`.
    pub const fn dashed(token: Token) -> Style {
        Style {
            dash: Dash::Dashed,
            token,
        }
    }

    /// A dotted line in `token`.
    pub const fn dotted(token: Token) -> Style {
        Style {
            dash: Dash::Dotted,
            token,
        }
    }
}

/// The shape of a snap marker, drawn in the `snap` token: a 7-pixel cross on a grid point, a 9-pixel ring on a
/// connection point, a 7-pixel filled square on a junction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkerKind {
    /// A grid point.
    Grid,
    /// A connection point.
    Cp,
    /// A junction.
    Junction,
}

impl MarkerKind {
    /// The transcript's and the describe text's word: `grid`, `cp`, `junction`.
    pub fn word(self) -> &'static str {
        match self {
            MarkerKind::Grid => "grid",
            MarkerKind::Cp => "cp",
            MarkerKind::Junction => "junction",
        }
    }
}

/// Where a label stands relative to its point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    /// Beside the point: the window puts it where the chip rule finds room.
    Beside,
    /// Beyond the point the way to `towards` (sheet nm), its near edge a gap from the point, which the window keeps: a
    /// terminal's clamp letter beyond its end, clear of the terminal and of the number beside it.
    Beyond {
        /// A point the way the label stands.
        towards: (i64, i64),
    },
}

/// One item of a tool's overlay, in sheet nm.
#[derive(Clone, PartialEq, Debug)]
pub enum OverlayItem {
    /// A line from `a` to `b`.
    Line {
        /// The start.
        a: (i64, i64),
        /// The end.
        b: (i64, i64),
        /// How it is drawn.
        style: Style,
    },
    /// A polyline through `points`.
    Polyline {
        /// The vertices.
        points: Vec<(i64, i64)>,
        /// How it is drawn.
        style: Style,
    },
    /// The outline of a rectangle (a rubber band).
    Rect {
        /// The rectangle.
        r: Rect,
        /// How it is drawn.
        style: Style,
    },
    /// A hatched rectangle with a solid outline (used for prominent cell selection in Edit frame, NIT-6).
    Hatch {
        /// The rectangle.
        r: Rect,
        /// Colour token.
        token: Token,
    },
    /// The geometric ghost of a drag: entity rectangles moved by `offset`, dashed in the `ghost` token.
    Ghost {
        /// The rectangles.
        rects: Vec<Rect>,
        /// The displacement.
        offset: (i64, i64),
    },
    /// A snap marker.
    Marker {
        /// Where.
        at: (i64, i64),
        /// Its shape.
        kind: MarkerKind,
    },
    /// A round handle of the one selected line (a wire, a fluid line) on the middle of a segment or on a bend, where a
    /// drag moves it; `hot` while a press at the pointer takes it (drawn larger).
    Grip {
        /// Its centre.
        at: (i64, i64),
        /// Whether a press at the pointer takes it.
        hot: bool,
    },
    /// Polylines in page nm relative to an origin, under an orientation (`0..=7`, A to H) and translated to an
    /// absolute page point: a symbol's outline while it floats. Drawn as dashed lines in the
    /// `ghost` token, composited by the headless snapshot like `Ghost`; [`paths_on_sheet`] gives the sheet points.
    Paths {
        /// The polylines, relative to the origin, at orientation A.
        paths: Arc<[Vec<(i64, i64)>]>,
        /// The orientation and the absolute page point of the origin.
        transform: (u8, (i64, i64)),
    },
    /// A potential or net highlight: the drawn polylines of its members on the shown page, in sheet nm,
    /// drawn as hatched bands in the colour and hatch angle of `slot` (`crate::highlight`); composited into
    /// `canvas.snapshot` like `Ghost`. Built by the shell from the window's highlights, never by a tool.
    Highlight {
        /// The polylines, in sheet nm.
        polylines: Vec<Vec<(i64, i64)>>,
        /// The slot, 0 to 3.
        slot: u8,
    },
    /// The page's drawing faded to a third inside `r` while the frame is changed on the page (doc 09 §3.9): the window
    /// lays the sheet's paper colour over it at two thirds, so the frame and its title block outside stay as they
    /// print.
    Fade {
        /// The drawing area.
        r: Rect,
    },
    /// A text chip (the Measure readout; later a ghost's predicted tag): drawn by the window, listed by
    /// `ui.describe`, never composited into `canvas.snapshot`.
    Label {
        /// The point it stands at.
        at: (i64, i64),
        /// The text (user text in the describe output).
        text: String,
        /// Where it stands relative to `at`.
        anchor: Anchor,
    },
}

/// A tool's overlay: its items in drawing order.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Overlay {
    /// The items, drawn in order.
    pub items: Vec<OverlayItem>,
}

impl Overlay {
    /// An overlay of `items`.
    pub fn new(items: Vec<OverlayItem>) -> Overlay {
        Overlay { items }
    }

    /// The number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the overlay is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The texts of the labels, in order.
    pub fn labels(&self) -> impl Iterator<Item = &str> + '_ {
        self.items.iter().filter_map(|i| match i {
            OverlayItem::Label { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }

    /// The snap indicator the overlay shows: its last marker.
    pub fn snap_marker(&self) -> Option<((i64, i64), MarkerKind)> {
        self.items.iter().rev().find_map(|i| match i {
            OverlayItem::Marker { at, kind } => Some((*at, *kind)),
            _ => None,
        })
    }
}
