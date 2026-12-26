// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw rail (doc 12 §3.2, §12.1): two clicks on a panel page's surface—or typed datum-relative measures via
//! `layout.draw_measure` (`Start X`, `Start Y`, `Length`, `Direction`, `Place`, and `End X` / `End Y` while drawing)—draw
//! a mounting rail with `layout.carrier.add`. Typed values stand across pointer movement until `Escape`, a click, or
//! `Place`. The draw tools' snapping lives here too; the duct tool ([`super::duct_draw`]) shares it.
//!
//! **Snapping** (15 points on screen). Each coordinate of the pointer snaps on its own, in
//! surface nm: to the nearest snap line within reach (the usable area's edges; for a duct also those edges inset by
//! half its width; the outlines of the ducts; the ends and axes of the rails), else to the plate grid (5 mm, or 1 mm by
//! the tool option). Of the targets in reach the nearest wins, the grid included; at equal distance a duct edge or a
//! usable edge before a rail's end or axis, before the grid (as the placing tool orders its targets). Shift
//! suspends the lines (the grid stays).
//!
//! **The second point** is constrained to the dominant axis of the pointer's displacement from the first (a rail is
//! axis-parallel). The part is the tool option's rail part ([`DrawPart`]), its profile from its rail section; a
//! part without one is refused ("The rail part has no profile. Choose a rail part with a rail section.").
//!
//! **Ghost**: [`super::Ghost::Line`] from the first point to the pointer, drawn as a solid line in the
//! `ghost` token with one chip giving its length (doc 16a §7.3, §7.4).

use ew_api::output::{Id, PanelTables, Uuid};
use ew_units::{MAX_SAFE_INTEGER, Nm, Pt2};
use serde_json::Value;

use super::layout::{round_to, sheet_of_surface, surface_of_sheet, surface_per_sheet};
use super::{
    Anchor, Button, CanvasEvent, Ghost, Mods, Overlay, OverlayItem, Style, Token, Tool, ToolCx, ToolOutput,
    clamp64,
};
use crate::key;
use crate::strings;
use crate::strings::Key;
use ew_api::commands::{AddCarrier, CarrierKindParam, CarrierParamsParam};
use ew_api::symbols::schema::MountKind;

/// Direction for one-shot or default-axis typed placement.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DrawDir {
    /// Along the horizontal axis.
    #[default]
    Horizontal,
    /// Along the vertical axis.
    Vertical,
}

/// What the tool options card shows while Draw rail or Draw duct runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DrawCard {
    /// `rail` or `duct`.
    pub kind: &'static str,
    /// The part numbers on offer: the project's copies, then the installed libraries' parts.
    pub parts: Vec<String>,
    /// The part number it draws with; `None` without one.
    pub part: Option<String>,
    /// A duct's width and height in millimetres when the part gives none (the fields); `None` otherwise.
    pub size: Option<(String, String)>,
    /// Whether the first point is already placed (`drawing` vs `armed`).
    pub drawing: bool,
    /// Datum-relative Start X in millimetres.
    pub start_x: String,
    /// Datum-relative Start Y in millimetres.
    pub start_y: String,
    /// Typed or live segment length in millimetres.
    pub length: String,
    /// Direction for one-shot placement from the armed state.
    pub direction: DrawDir,
    /// Datum-relative End X in millimetres (while drawing).
    pub end_x: String,
    /// Datum-relative End Y in millimetres (while drawing).
    pub end_y: String,
    /// Which precision field is currently being typed (`start_x`, `start_y`, `length`, `end_x`, `end_y`).
    pub typing: Option<&'static str>,
    /// Why a typed measure cannot be taken, if any.
    pub error: Option<String>,
    /// Whether the duct already has at least two vertices and can finish immediately.
    pub can_finish: bool,
}

/// What a draw tool snapped to on the plate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SnapSource {
    /// Snapped only to the grid.
    Grid,
    /// Snapped to a usable plate edge (or inset edge for a duct).
    PlateEdge,
    /// Snapped to an existing rail or duct.
    Carrier,
}

/// Typed precision state shared between Draw rail and Draw duct.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct DrawMeasure {
    pub direction: DrawDir,
    pub start_x: Option<String>,
    pub start_y: Option<String>,
    pub length: Option<String>,
    pub end_x: Option<String>,
    pub end_y: Option<String>,
    pub typing: Option<&'static str>,
    /// Why a typed measure cannot be taken, worded when the card is built.
    pub error: Option<ew_api::Text>,
}

impl DrawMeasure {
    /// Clears typed field overrides and any error, keeping the chosen direction.
    pub fn clear_typed(&mut self) {
        self.start_x = None;
        self.start_y = None;
        self.length = None;
        self.end_x = None;
        self.end_y = None;
        self.typing = None;
        self.error = None;
    }
}

/// Inputs for [`build_draw_card`].
pub(crate) struct DrawCardInput<'a> {
    pub kind: &'static str,
    pub parts: Vec<String>,
    pub part: Option<String>,
    pub size: Option<(String, String)>,
    pub anchor: Option<(i128, i128)>,
    pub cursor: Option<(i128, i128)>,
    pub measure: &'a DrawMeasure,
    pub can_finish: bool,
    pub panel: Option<&'a PanelTables>,
}

/// Builds the [`DrawCard`] for either draw tool.
pub(crate) fn build_draw_card(input: DrawCardInput<'_>) -> DrawCard {
    let DrawCardInput {
        kind,
        parts,
        part,
        size,
        anchor,
        cursor,
        measure,
        can_finish,
        panel,
    } = input;
    let of = strings::LengthOf::Project(panel.is_some_and(|p| p.decimal_comma));
    let mm = |n: i128| strings::mm(n, of);
    let measured = |p: (i128, i128)| panel.map_or(p, |pan| pan.measured(p));
    let (drawing, start_x, start_y, length, end_x, end_y) = match anchor {
        Some(a) => {
            let end = cursor.unwrap_or(a);
            let seg_len = (end.0 - a.0).abs() + (end.1 - a.1).abs();
            let am = measured(a);
            let em = measured(end);
            (
                true,
                mm(am.0),
                mm(am.1),
                measure
                    .length
                    .clone()
                    .unwrap_or_else(|| if seg_len > 0 { mm(seg_len) } else { String::new() }),
                measure.end_x.clone().unwrap_or_else(|| mm(em.0)),
                measure.end_y.clone().unwrap_or_else(|| mm(em.1)),
            )
        }
        None => {
            let cm = cursor.map(measured);
            (
                false,
                measure
                    .start_x
                    .clone()
                    .unwrap_or_else(|| cm.map(|m| mm(m.0)).unwrap_or_default()),
                measure
                    .start_y
                    .clone()
                    .unwrap_or_else(|| cm.map(|m| mm(m.1)).unwrap_or_default()),
                measure.length.clone().unwrap_or_default(),
                String::new(),
                String::new(),
            )
        }
    };
    DrawCard {
        kind,
        parts,
        part,
        size,
        drawing,
        start_x,
        start_y,
        length,
        direction: measure.direction,
        end_x,
        end_y,
        typing: measure.typing,
        error: measure.error.as_ref().map(crate::shell::text_words),
        can_finish,
    }
}

/// The part a draw tool draws with (the tool option): a project copy, or a library's part with the `copies`
/// that embed it (`layout.carrier.add`'s `copies`).
#[derive(Clone, PartialEq, Debug)]
pub struct DrawPart {
    /// The part copy's ID.
    pub part: Uuid,
    /// Its part number (the options card's choice).
    pub number: String,
    /// A rail part's profile (its rail section); `None` without one.
    pub profile: Option<MountKind>,
    /// A duct part's `W × H` (`mech`), nm.
    pub size: Option<(i128, i128)>,
    /// The library documents to embed first; empty for a project copy.
    pub copies: Vec<Value>,
}

/// One snap line: the coordinate's value, its class (0 an edge of a duct or the usable area, 1 a rail's end or
/// axis) and its source; the grid is class 2.
type Line = (i128, u8, SnapSource);

/// The snap lines of a panel page, per coordinate `(u lines, v lines)` (see the module documentation); `inset` is half
/// a duct's width, which insets the usable edges for a duct's centreline.
pub(crate) fn snap_lines(panel: &PanelTables, inset: Option<i128>) -> (Vec<Line>, Vec<Line>) {
    let mut us: Vec<Line> = Vec::new();
    let mut vs: Vec<Line> = Vec::new();
    if let (Some(u0), Some(u1), Some(v0), Some(v1)) = (
        panel.usable.iter().map(|p| i128::from(p.0)).min(),
        panel.usable.iter().map(|p| i128::from(p.0)).max(),
        panel.usable.iter().map(|p| i128::from(p.1)).min(),
        panel.usable.iter().map(|p| i128::from(p.1)).max(),
    ) {
        us.extend([(u0, 0, SnapSource::PlateEdge), (u1, 0, SnapSource::PlateEdge)]);
        vs.extend([(v0, 0, SnapSource::PlateEdge), (v1, 0, SnapSource::PlateEdge)]);
        if let Some(h) = inset {
            us.extend([
                (u0 + h, 0, SnapSource::PlateEdge),
                (u1 - h, 0, SnapSource::PlateEdge),
            ]);
            vs.extend([
                (v0 + h, 0, SnapSource::PlateEdge),
                (v1 - h, 0, SnapSource::PlateEdge),
            ]);
        }
    }
    for c in &panel.carriers {
        if c.kind == "duct" {
            for r in &c.outline {
                us.extend([
                    (i128::from(r.min().x.0), 0, SnapSource::Carrier),
                    (i128::from(r.max().x.0), 0, SnapSource::Carrier),
                ]);
                vs.extend([
                    (i128::from(r.min().y.0), 0, SnapSource::Carrier),
                    (i128::from(r.max().y.0), 0, SnapSource::Carrier),
                ]);
            }
        } else {
            for p in &c.path {
                us.push((i128::from(p.0), 1, SnapSource::Carrier));
                vs.push((i128::from(p.1), 1, SnapSource::Carrier));
            }
        }
    }
    (us, vs)
}

/// One coordinate `x` snapped: `(value, distance, class, source)`; at equal distance the lower class wins (lines before
/// the grid).
fn snap_one_detail(x: i128, lines: &[Line], reach: i128, grid: i128) -> (i128, i128, u8, SnapSource) {
    let g = round_to(x, grid);
    let mut best = ((g - x).abs(), 2u8, g, SnapSource::Grid);
    for (v, class, src) in lines {
        let d = (v - x).abs();
        if d <= reach && (d, *class) < (best.0, best.1) {
            best = (d, *class, *v, *src);
        }
    }
    (best.2, best.0, best.1, best.3)
}

/// A surface point snapped in each coordinate and which non-grid target it snapped to, if any; with `free` (Shift)
/// only to the grid.
pub(crate) fn snap_point_with_source(
    p: (i128, i128),
    lines: &(Vec<Line>, Vec<Line>),
    reach: i128,
    grid: i128,
    free: bool,
) -> ((i128, i128), Option<SnapSource>) {
    let none: Vec<Line> = Vec::new();
    let (us, vs) = if free {
        (&none, &none)
    } else {
        (&lines.0, &lines.1)
    };
    let (ux, ud, uc, usrc) = snap_one_detail(p.0, us, reach, grid);
    let (vy, vd, vc, vsrc) = snap_one_detail(p.1, vs, reach, grid);
    let src = match (usrc != SnapSource::Grid, vsrc != SnapSource::Grid) {
        (true, true) => Some(if (uc, ud) <= (vc, vd) { usrc } else { vsrc }),
        (true, false) => Some(usrc),
        (false, true) => Some(vsrc),
        (false, false) => None,
    };
    ((ux, vy), src)
}

/// Datum-relative `X ... · Y ... mm` label, with a snap hint when snapped to a plate edge or carrier.
pub(crate) fn hud_xy_text(panel: &PanelTables, p: (i128, i128), snap: Option<SnapSource>) -> String {
    let (mx, my) = panel.measured(p);
    let of = strings::LengthOf::Project(panel.decimal_comma);
    let (x, y) = (strings::mm(mx, of), strings::mm(my, of));
    match snap {
        Some(SnapSource::PlateEdge) => strings::format(
            key!("draw-hud-xy-snap"),
            &[&x, &y, strings::text(key!("draw-snap-edge"))],
        ),
        Some(SnapSource::Carrier) => strings::format(
            key!("draw-hud-xy-snap"),
            &[&x, &y, strings::text(key!("draw-snap-carrier"))],
        ),
        Some(SnapSource::Grid) | None => strings::format(key!("draw-hud-xy"), &[&x, &y]),
    }
}

/// Half-length of the perpendicular dimension extension ticks in surface nm (4 mm).
const GUIDE_HALF_NM: i128 = 4_000_000;

/// Subtle dotted dimension extension guides at both ends of an axis-aligned segment `a -> b`.
pub(crate) fn extension_guides(
    cx: &ToolCx<'_>,
    panel: &PanelTables,
    a: (i128, i128),
    b: (i128, i128),
) -> Vec<OverlayItem> {
    if a == b {
        return Vec::new();
    }
    let horizontal = (b.0 - a.0).abs() >= (b.1 - a.1).abs();
    let tick = |p: (i128, i128)| {
        let (p0, p1) = if horizontal {
            ((p.0, p.1 - GUIDE_HALF_NM), (p.0, p.1 + GUIDE_HALF_NM))
        } else {
            ((p.0 - GUIDE_HALF_NM, p.1), (p.0 + GUIDE_HALF_NM, p.1))
        };
        OverlayItem::Line {
            a: sheet_of_surface(cx, panel, p0),
            b: sheet_of_surface(cx, panel, p1),
            style: Style::dotted(Token::Measure),
        }
    };
    vec![tick(a), tick(b)]
}

/// End point in surface nm `len` nm from `start` along `dir` in datum coordinates.
pub(crate) fn end_along_dir(
    panel: &PanelTables,
    start: (i128, i128),
    dir: DrawDir,
    len: i128,
) -> (i128, i128) {
    let (sx, sy) = panel.measured(start);
    let end_m = match dir {
        DrawDir::Horizontal => (sx + len, sy),
        DrawDir::Vertical => (sx, sy + len),
    };
    panel.from_measured(end_m)
}

/// End point in surface nm `len` nm from `start` along the cursor's current axis & sign, or `dir` when cursor == start.
pub(crate) fn end_from_cursor_or_dir(
    panel: &PanelTables,
    start: (i128, i128),
    cursor: Option<(i128, i128)>,
    dir: DrawDir,
    len: i128,
) -> (i128, i128) {
    if let Some(c) = cursor {
        let dx = c.0 - start.0;
        let dy = c.1 - start.1;
        if dx.abs() >= dy.abs() && dx != 0 {
            return (start.0 + dx.signum() * len, start.1);
        }
        if dy != 0 {
            return (start.0, start.1 + dy.signum() * len);
        }
    }
    end_along_dir(panel, start, dir, len)
}

/// A text by key that names nothing.
fn said(key: Key<'static>) -> ew_api::Text {
    strings::keyed(key, Vec::new())
}

/// A length typed in millimetres for a panel, `comma` the project's decimal mark; else why it is none.
pub(crate) fn typed_length(text: &str, comma: bool) -> Result<i128, ew_api::Text> {
    match ew_api::output::two_readings(text, comma) {
        Some(why) => Err(why),
        None => ew_api::output::parse_mm(text).ok_or_else(|| said(key!("layout-measure-unread"))),
    }
}

/// Resolves the armed start point from typed `start_x` / `start_y` (defaulting to `cursor`, else `(0, 0)` datum).
pub(crate) fn resolve_armed_start(
    panel: &PanelTables,
    measure: &DrawMeasure,
    cursor: Option<(i128, i128)>,
) -> Result<(i128, i128), ew_api::Text> {
    let (bx, by) = cursor.map(|c| panel.measured(c)).unwrap_or((0, 0));
    let parse_or = |typed: &Option<String>, fallback: i128| -> Result<i128, ew_api::Text> {
        match typed {
            Some(t) => typed_length(t, panel.decimal_comma),
            None => Ok(fallback),
        }
    };
    let mx = parse_or(&measure.start_x, bx)?;
    let my = parse_or(&measure.start_y, by)?;
    Ok(panel.from_measured((mx, my)))
}

/// Parses a positive typed length in millimetres from `text`.
pub(crate) fn parse_positive_mm(text: &str, comma: bool) -> Result<i128, ew_api::Text> {
    let nm = typed_length(text, comma)?;
    if nm <= 0 {
        return Err(said(key!("draw-measure-positive")));
    }
    Ok(nm)
}

impl DrawMeasure {
    /// The positive typed length in nm, if `length` holds one.
    pub fn valid_length(&self, comma: bool) -> Option<i128> {
        parse_positive_mm(self.length.as_deref()?, comma).ok()
    }

    /// Updates `direction` from `"horizontal"` or `"vertical"`; returns `false` for another value.
    pub fn set_direction(&mut self, text: &str) -> bool {
        match text.to_ascii_lowercase().as_str() {
            "horizontal" | "h" => {
                self.direction = DrawDir::Horizontal;
                true
            }
            "vertical" | "v" => {
                self.direction = DrawDir::Vertical;
                true
            }
            _ => false,
        }
    }
}

/// Outcome of handling `layout.draw_measure` in armed state before tool-specific commit.
pub(crate) enum ArmedMeasureResult {
    /// Updated preview (`Transient`).
    Preview,
    /// Anchor `start` and transition to drawing state.
    Anchor(i128, i128),
    /// One-shot commit from `start` to `end`.
    OneShot((i128, i128), (i128, i128)),
}

/// Shared armed-state handler for `start_x`, `start_y`, `length`, `direction`, `place` across Rail and Duct tools.
pub(crate) fn apply_armed_measure(
    measure: &mut DrawMeasure,
    cursor: &mut Option<(i128, i128)>,
    snap: &mut Option<SnapSource>,
    panel: &PanelTables,
    field: &str,
    text: &str,
    commit: bool,
) -> ArmedMeasureResult {
    match field {
        "direction" => {
            let _ = measure.set_direction(text);
            measure.error = None;
            ArmedMeasureResult::Preview
        }
        "start_x" | "start_y" => {
            measure.typing = Some(if field == "start_x" { "start_x" } else { "start_y" });
            if field == "start_x" {
                measure.start_x = (!text.trim().is_empty()).then(|| text.to_owned());
            } else {
                measure.start_y = (!text.trim().is_empty()).then(|| text.to_owned());
            }
            match resolve_armed_start(panel, measure, *cursor) {
                Ok(start) => {
                    *cursor = Some(start);
                    *snap = None;
                    if let Some(len_str) = measure.length.clone() {
                        match parse_positive_mm(&len_str, panel.decimal_comma) {
                            Ok(len) => {
                                measure.error = None;
                                if commit {
                                    let end = end_along_dir(panel, start, measure.direction, len);
                                    return ArmedMeasureResult::OneShot(start, end);
                                }
                            }
                            Err(why) => {
                                measure.error = Some(why);
                            }
                        }
                    } else {
                        measure.error = None;
                        if commit && field == "start_y" {
                            measure.clear_typed();
                            return ArmedMeasureResult::Anchor(start.0, start.1);
                        }
                    }
                    ArmedMeasureResult::Preview
                }
                Err(why) => {
                    measure.error = Some(why);
                    ArmedMeasureResult::Preview
                }
            }
        }
        "length" => {
            measure.typing = Some("length");
            if text.trim().is_empty() {
                measure.length = None;
                measure.error = None;
                return ArmedMeasureResult::Preview;
            }
            measure.length = Some(text.to_owned());
            match parse_positive_mm(text, panel.decimal_comma) {
                Ok(len) => match resolve_armed_start(panel, measure, *cursor) {
                    Ok(start) => {
                        *cursor = Some(start);
                        *snap = None;
                        measure.error = None;
                        if commit {
                            let end = end_along_dir(panel, start, measure.direction, len);
                            return ArmedMeasureResult::OneShot(start, end);
                        }
                        ArmedMeasureResult::Preview
                    }
                    Err(why) => {
                        measure.error = Some(why);
                        ArmedMeasureResult::Preview
                    }
                },
                Err(why) => {
                    measure.error = Some(why);
                    ArmedMeasureResult::Preview
                }
            }
        }
        "place" => match resolve_armed_start(panel, measure, *cursor) {
            Ok(start) => {
                *cursor = Some(start);
                *snap = None;
                if let Some(len_str) = measure.length.clone() {
                    match parse_positive_mm(&len_str, panel.decimal_comma) {
                        Ok(len) => {
                            measure.error = None;
                            let end = end_along_dir(panel, start, measure.direction, len);
                            ArmedMeasureResult::OneShot(start, end)
                        }
                        Err(why) => {
                            measure.error = Some(why);
                            ArmedMeasureResult::Preview
                        }
                    }
                } else {
                    measure.error = None;
                    measure.clear_typed();
                    ArmedMeasureResult::Anchor(start.0, start.1)
                }
            }
            Err(why) => {
                measure.error = Some(why);
                ArmedMeasureResult::Preview
            }
        },
        _ => ArmedMeasureResult::Preview,
    }
}

/// Mutable context for [`apply_drawing_measure`] and [`track_with_measure`].
pub(crate) struct DrawingMeasureCx<'a> {
    pub measure: &'a mut DrawMeasure,
    pub anchor: (i128, i128),
    pub cursor: &'a mut Option<(i128, i128)>,
    pub snap: &'a mut Option<SnapSource>,
    pub panel: &'a PanelTables,
}

/// Updates `cursor` and `snap` on pointer move while preserving any typed `DrawMeasure` coordinates or length.
pub(crate) fn track_with_measure(
    panel: &PanelTables,
    measure: &DrawMeasure,
    anchor: Option<(i128, i128)>,
    cursor: &mut Option<(i128, i128)>,
    snap: &mut Option<SnapSource>,
    pointer: (i128, i128),
    pointer_snap: Option<SnapSource>,
) {
    match anchor {
        None if measure.start_x.is_some() || measure.start_y.is_some() => {
            if let Ok(start) = resolve_armed_start(panel, measure, Some(pointer)) {
                *cursor = Some(start);
                *snap = None;
            }
        }
        Some(_) if measure.end_x.is_some() || measure.end_y.is_some() || measure.length.is_some() => {}
        _ => {
            *cursor = Some(pointer);
            *snap = pointer_snap;
        }
    }
}

/// Shared drawing-state handler for `length`, `end_x`, `end_y`, `direction`, `place` across Rail and Duct tools.
/// Returns `Some(end)` when a segment should be committed (`commit == true` and valid non-zero segment).
pub(crate) fn apply_drawing_measure(
    cx: DrawingMeasureCx<'_>,
    field: &str,
    text: &str,
    commit: bool,
) -> Option<(i128, i128)> {
    let DrawingMeasureCx {
        measure,
        anchor,
        cursor,
        snap,
        panel,
    } = cx;
    match field {
        "direction" => {
            let _ = measure.set_direction(text);
            if let Some(len_str) = measure.length.as_deref()
                && let Ok(len) = parse_positive_mm(len_str, panel.decimal_comma)
            {
                *cursor = Some(end_along_dir(panel, anchor, measure.direction, len));
                *snap = None;
            }
            None
        }
        "length" => {
            measure.typing = Some("length");
            if text.trim().is_empty() {
                measure.length = None;
                measure.end_x = None;
                measure.end_y = None;
                measure.error = None;
                if commit {
                    measure.error = Some(said(key!("draw-measure-positive")));
                }
                return None;
            }
            measure.length = Some(text.to_owned());
            measure.end_x = None;
            measure.end_y = None;
            match parse_positive_mm(text, panel.decimal_comma) {
                Ok(len) => {
                    let end = end_from_cursor_or_dir(panel, anchor, *cursor, measure.direction, len);
                    *cursor = Some(end);
                    *snap = None;
                    measure.error = None;
                    commit.then_some(end)
                }
                Err(why) => {
                    measure.error = Some(why);
                    None
                }
            }
        }
        "end_x" | "end_y" => {
            let is_x = field == "end_x";
            measure.typing = Some(if is_x { "end_x" } else { "end_y" });
            if is_x {
                measure.end_x = Some(text.to_owned());
                measure.end_y = None;
            } else {
                measure.end_y = Some(text.to_owned());
                measure.end_x = None;
            }
            measure.length = None;
            let val = match typed_length(text, panel.decimal_comma) {
                Ok(val) => val,
                Err(why) => {
                    measure.error = Some(why);
                    return None;
                }
            };
            let (ax, ay) = panel.measured(anchor);
            let end = panel.from_measured(if is_x { (val, ay) } else { (ax, val) });
            *cursor = Some(end);
            *snap = None;
            if commit && end == anchor {
                measure.error = Some(said(key!("draw-measure-positive")));
                return None;
            }
            measure.error = None;
            commit.then_some(end)
        }
        "place" => {
            if let Some(len_str) = measure.length.clone() {
                match parse_positive_mm(&len_str, panel.decimal_comma) {
                    Ok(len) => {
                        let end = end_from_cursor_or_dir(panel, anchor, *cursor, measure.direction, len);
                        *cursor = Some(end);
                        *snap = None;
                        measure.error = None;
                        Some(end)
                    }
                    Err(why) => {
                        measure.error = Some(why);
                        None
                    }
                }
            } else if let Some(c) = *cursor
                && c != anchor
            {
                measure.error = None;
                Some(c)
            } else {
                measure.error = Some(said(key!("draw-measure-positive")));
                None
            }
        }
        _ => None,
    }
}

/// `p` constrained to the dominant axis of its displacement from `from` (ties: horizontal).
pub(crate) fn dominant(from: (i128, i128), p: (i128, i128)) -> (i128, i128) {
    if (p.0 - from.0).abs() >= (p.1 - from.1).abs() {
        (p.0, from.1)
    } else {
        (from.0, p.1)
    }
}

/// The snap reach in surface nm at the sheet point `at` (15 points at the zoom).
pub(crate) fn reach_at(cx: &ToolCx<'_>, panel: &PanelTables, at: (i64, i64)) -> i128 {
    let r = cx.nm_of_points(crate::pointer::LAYOUT_SNAP_PT) * surface_per_sheet(cx, panel, at);
    if r.is_finite() {
        r.clamp(0.0, 9.0e15) as i128
    } else {
        0
    }
}

/// A point of the surface as a command takes it, each coordinate saturated to the `i64` range; the tools refuse a
/// point beyond it first ([`drawable`]).
pub(crate) fn surface_point(p: (i128, i128)) -> Pt2 {
    Pt2::new(Nm(clamp64(p.0)), Nm(clamp64(p.1)))
}

/// Whether every point lies inside the drawable range, ±[`MAX_SAFE_INTEGER`] nm (`layout.carrier.add`'s range). The draw tools refuse a point outside it in words, with
/// `reason-point-outside-drawing`, before they send the command; the command's own range text stays for
/// scripts.
pub(crate) fn drawable(points: &[(i128, i128)]) -> bool {
    points
        .iter()
        .all(|p| p.0.abs() <= i128::from(MAX_SAFE_INTEGER) && p.1.abs() <= i128::from(MAX_SAFE_INTEGER))
}

/// The midpoint of two sheet points, computed in `i128` so that two far points cannot overflow.
pub(crate) fn midpoint(a: (i64, i64), b: (i64, i64)) -> (i64, i64) {
    let mid = |x: i64, y: i64| clamp64((i128::from(x) + i128::from(y)) / 2);
    (mid(a.0, b.0), mid(a.1, b.1))
}

/// The Draw rail tool.
#[derive(Clone, Debug)]
pub struct RailDrawTool {
    part: Option<DrawPart>,
    /// The first point, surface nm.
    start: Option<(i128, i128)>,
    /// The snapped (or typed) pointer, surface nm.
    cursor: Option<(i128, i128)>,
    /// What `cursor` snapped to when armed.
    snap: Option<SnapSource>,
    /// The last sheet point and modifiers.
    last: Option<((i64, i64), Mods)>,
    /// Typed precision fields and direction.
    measure: DrawMeasure,
}

impl RailDrawTool {
    /// The tool drawing with `part` (`None`: the project and the libraries have no rail part; a click is refused).
    pub fn new(part: Option<DrawPart>) -> RailDrawTool {
        RailDrawTool {
            part,
            start: None,
            cursor: None,
            snap: None,
            last: None,
            measure: DrawMeasure::default(),
        }
    }

    /// The part it draws with.
    pub fn part(&self) -> Option<&DrawPart> {
        self.part.as_ref()
    }

    /// Changes the part (the tool options card).
    pub fn set_part(&mut self, part: Option<DrawPart>) {
        self.part = part;
    }

    /// Precision card state for `Whole::draw_card`.
    pub(crate) fn draw_card_state(
        &self,
        parts: Vec<String>,
        part: Option<String>,
        panel: Option<&PanelTables>,
    ) -> DrawCard {
        build_draw_card(DrawCardInput {
            kind: "rail",
            parts,
            part,
            size: None,
            anchor: self.start,
            cursor: self.cursor,
            measure: &self.measure,
            can_finish: false,
            panel,
        })
    }

    /// The point the pointer at `at` stands for: snapped, and constrained after the first point.
    fn point(
        &self,
        at: (i64, i64),
        mods: Mods,
        cx: &ToolCx<'_>,
        panel: &PanelTables,
    ) -> ((i128, i128), Option<SnapSource>) {
        let raw = surface_of_sheet(cx, panel, at);
        let (p, src) = snap_point_with_source(
            raw,
            &snap_lines(panel, None),
            reach_at(cx, panel, at),
            cx.layout.grid(),
            mods.shift,
        );
        match self.start {
            Some(s) => (dominant(s, p), src),
            None => (p, src),
        }
    }

    fn overlay(&self, cx: &ToolCx<'_>, panel: &PanelTables) -> Overlay {
        let Some(c) = self.cursor else {
            return Overlay::default();
        };
        let b = sheet_of_surface(cx, panel, c);
        let mut items = vec![OverlayItem::Marker {
            at: b,
            kind: super::MarkerKind::Grid,
        }];
        let line_pair = if let Some(s) = self.start {
            Some((s, c))
        } else {
            self.measure
                .valid_length(panel.decimal_comma)
                .map(|len| (c, end_along_dir(panel, c, self.measure.direction, len)))
        };
        if let Some((s, end)) = line_pair {
            let a = sheet_of_surface(cx, panel, s);
            let b_end = sheet_of_surface(cx, panel, end);
            items.extend(extension_guides(cx, panel, s, end));
            items.push(OverlayItem::Line {
                a,
                b: b_end,
                style: Style::solid(Token::Ghost),
            });
            let length = (end.0 - s.0).abs() + (end.1 - s.1).abs();
            let end_m = panel.measured(end);
            let of = strings::LengthOf::Project(panel.decimal_comma);
            items.push(OverlayItem::Label {
                at: midpoint(a, b_end),
                text: strings::format(
                    key!("draw-hud-rail-drawing"),
                    &[
                        &strings::mm(length, of),
                        &strings::mm(end_m.0, of),
                        &strings::mm(end_m.1, of),
                    ],
                ),
                anchor: Anchor::Beside,
            });
        } else {
            items.push(OverlayItem::Label {
                at: b,
                text: hud_xy_text(panel, c, self.snap),
                anchor: Anchor::Beside,
            });
        }
        Overlay::new(items)
    }

    fn track(&mut self, at: (i64, i64), mods: Mods, cx: &ToolCx<'_>) -> ToolOutput {
        self.last = Some((at, mods));
        let Some(panel) = cx.page.panel.as_deref() else {
            return ToolOutput::None;
        };
        let (p, src) = self.point(at, mods, cx, panel);
        track_with_measure(
            panel,
            &self.measure,
            self.start,
            &mut self.cursor,
            &mut self.snap,
            p,
            src,
        );
        ToolOutput::Transient(self.overlay(cx, panel))
    }

    fn commit_segment(&self, panel: &PanelTables, start: (i128, i128), end: (i128, i128)) -> ToolOutput {
        let Some(part) = self.part.clone() else {
            return ToolOutput::Refused(key!("reason-no-rail-part"));
        };
        let Some(profile) = part.profile.clone() else {
            return ToolOutput::Refused(key!("reason-rail-no-profile"));
        };
        if end == start {
            return ToolOutput::Refused(key!("draw-measure-positive"));
        }
        if !drawable(&[start, end]) {
            return ToolOutput::Refused(key!("reason-point-outside-drawing"));
        }
        ToolOutput::Commit(Box::new(AddCarrier {
            surface: Id::from_uuid(panel.surface),
            kind: CarrierKindParam::Rail,
            part: Some(Id::from_uuid(part.part)),
            path: vec![surface_point(start), surface_point(end)],
            params: CarrierParamsParam::Rail { profile },
            pe_bond: None,
            copies: part.copies,
        }))
    }

    /// Applies typed coordinates or length from `layout.draw_measure`.
    pub(crate) fn apply_measure(
        &mut self,
        field: &str,
        text: &str,
        commit: bool,
        cx: &ToolCx<'_>,
        panel: &PanelTables,
    ) -> ToolOutput {
        if let Some(start) = self.start {
            if let Some(end) = apply_drawing_measure(
                DrawingMeasureCx {
                    measure: &mut self.measure,
                    anchor: start,
                    cursor: &mut self.cursor,
                    snap: &mut self.snap,
                    panel,
                },
                field,
                text,
                commit,
            ) {
                return self.commit_segment(panel, start, end);
            }
            return ToolOutput::Transient(self.overlay(cx, panel));
        }
        match apply_armed_measure(
            &mut self.measure,
            &mut self.cursor,
            &mut self.snap,
            panel,
            field,
            text,
            commit,
        ) {
            ArmedMeasureResult::Preview => ToolOutput::Transient(self.overlay(cx, panel)),
            ArmedMeasureResult::Anchor(x, y) => {
                self.start = Some((x, y));
                self.cursor = Some((x, y));
                ToolOutput::Transient(self.overlay(cx, panel))
            }
            ArmedMeasureResult::OneShot(start, end) => self.commit_segment(panel, start, end),
        }
    }

    fn click(&mut self, at: (i64, i64), mods: Mods, cx: &ToolCx<'_>) -> ToolOutput {
        let Some(panel) = cx.page.panel.as_deref() else {
            return ToolOutput::Refused(key!("reason-no-panel-page"));
        };
        if self.part.is_none() {
            return ToolOutput::Refused(key!("reason-no-rail-part"));
        }
        if self.part.as_ref().and_then(|p| p.profile.as_ref()).is_none() {
            return ToolOutput::Refused(key!("reason-rail-no-profile"));
        }
        self.last = Some((at, mods));
        self.measure.clear_typed();
        let (p, src) = self.point(at, mods, cx, panel);
        self.cursor = Some(p);
        self.snap = src;
        let Some(start) = self.start else {
            self.start = Some(p);
            return ToolOutput::Transient(self.overlay(cx, panel));
        };
        if p == start {
            return ToolOutput::Transient(self.overlay(cx, panel));
        }
        self.commit_segment(panel, start, p)
    }
}

impl Tool for RailDrawTool {
    fn name(&self) -> &'static str {
        "rail_draw"
    }

    fn state(&self) -> &'static str {
        if self.start.is_some() { "drawing" } else { "armed" }
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { at, mods } => self.track(*at, *mods, cx),
            CanvasEvent::CursorMove { at } => self.track(*at, Mods::default(), cx),
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => self.click(*at, *mods, cx),
            CanvasEvent::Activate => match self.last {
                Some((at, mods)) => self.click(at, mods, cx),
                None => match (self.start, self.cursor, cx.page.panel.as_deref()) {
                    (Some(s), Some(c), Some(panel)) if c != s => self.commit_segment(panel, s, c),
                    (None, Some(c), Some(panel)) => {
                        self.start = Some(c);
                        self.measure.clear_typed();
                        ToolOutput::Transient(self.overlay(cx, panel))
                    }
                    _ => ToolOutput::None,
                },
            },
            CanvasEvent::Back | CanvasEvent::Escape if self.start.is_some() => {
                self.start = None;
                self.measure.clear_typed();
                match cx.page.panel.as_deref() {
                    Some(panel) if matches!(ev, CanvasEvent::Back) => {
                        ToolOutput::Transient(self.overlay(cx, panel))
                    }
                    _ => ToolOutput::Cancel,
                }
            }
            _ => ToolOutput::None,
        }
    }

    fn status_hint(&self) -> super::Hint {
        if self.start.is_some() {
            super::Hint::new(key!("hint-rail-draw-end"), &[super::BACK, super::ESCAPE])
        } else {
            super::Hint::new(key!("hint-rail-draw"), &[super::ESCAPE])
        }
    }

    fn ghost(&self) -> Option<Ghost> {
        let c = self.cursor?;
        Some(Ghost::Line {
            kind: "rail",
            from: self.start.unwrap_or(c),
            to: self.start.map(|_| c),
        })
    }

    fn follows(&self, cmd: &dyn super::DynCommand) -> super::Follows {
        super::Follows {
            layout: super::layout::layout_follows(cmd),
            ..super::Follows::default()
        }
    }

    fn on_commit(&mut self, done: bool) {
        if done {
            self.start = None;
            self.measure.clear_typed();
        }
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::{SnapSource, dominant, snap_one_detail};

    const MM: i128 = 1_000_000;

    /// The snapping on one coordinate: a line in reach wins over a farther grid point, the grid over a line out of
    /// reach, and at equal distance the line.
    #[test]
    fn a_line_in_reach_beats_the_grid_and_ties_go_to_the_line() {
        let lines = [(879 * MM, 0u8, SnapSource::PlateEdge)];
        assert_eq!(
            snap_one_detail(879 * MM + 400_000, &lines, 2 * MM, 5 * MM).0,
            879 * MM
        );
        assert_eq!(
            snap_one_detail(877 * MM, &lines, MM, 5 * MM).0,
            875 * MM,
            "out of reach: the grid"
        );
        let tie = [(880 * MM, 0u8, SnapSource::PlateEdge)];
        assert_eq!(snap_one_detail(881 * MM, &tie, 2 * MM, 5 * MM).0, 880 * MM);
        assert_eq!(
            snap_one_detail(882 * MM, &[], 2 * MM, MM).0,
            882 * MM,
            "the 1 mm grid"
        );
    }

    #[test]
    fn the_second_point_keeps_the_dominant_axis() {
        assert_eq!(dominant((40, 740), (610, 760)), (610, 740));
        assert_eq!(dominant((40, 740), (50, 100)), (40, 100));
    }
}
