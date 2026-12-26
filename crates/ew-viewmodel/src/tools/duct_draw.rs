// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draw duct (doc 12 §3.2, §12.1): clicks add the vertices of an orthogonal centreline, each
//! segment on the dominant axis of its displacement; Backspace removes the last vertex; a double click
//! (`tool.finish`), or Enter on the last vertex, finishes with `layout.carrier.add`. Typed datum-relative measures
//! (`Start X`, `Start Y`, `Length`, `Direction`, `Place`, and `End X` / `End Y` while drawing) via
//! `layout.draw_measure` place a one-shot duct or segment-by-segment vertices and stand across pointer movement until
//! `Escape`, a click, or `Place`.
//!
//! **Snapping** is the rail tool's ([`super::rail_draw`]) with the usable edges also inset by half the duct's width
//! (so a duct lies flush with the plate edge) and the outlines of the other ducts (T joints).
//!
//! **Size.** The part's `mech` `W × H`, else the tool option's fields (40 × 60 mm by default, then the last used).
//!
//! **Enter.** A click at the grid cursor adds its point as the next vertex; Enter where the last vertex already is
//! finishes a centreline of two or more vertices, so the keyboard draws as the pointer does. Without a grid cursor
//! (the points clicked with the pointer) Enter is the finish, which the shell sends.

use ew_api::output::{Id, PanelTables};
use ew_units::Nm;

use super::layout::{sheet_of_surface, surface_of_sheet};
use super::rail_draw::{
    ArmedMeasureResult, DrawCard, DrawCardInput, DrawMeasure, DrawPart, DrawingMeasureCx, SnapSource,
    apply_armed_measure, apply_drawing_measure, build_draw_card, dominant, drawable, end_along_dir,
    extension_guides, hud_xy_text, midpoint, reach_at, snap_lines, snap_point_with_source, surface_point,
    track_with_measure,
};
use super::{
    Anchor, Button, CanvasEvent, Ghost, Mods, Overlay, OverlayItem, Style, Token, Tool, ToolCx, ToolKey,
    ToolOutput, clamp64,
};
use crate::key;
use crate::strings;
use ew_api::commands::{AddCarrier, CarrierKindParam, CarrierParamsParam};

/// The duct size the tool options start with: 40 × 60 mm.
pub const DEFAULT_DUCT_SIZE: (i128, i128) = (40_000_000, 60_000_000);

/// The most vertices a centreline takes (hostile input stays bounded).
const MAX_VERTICES: usize = 256;

/// Formats the HUD label for a duct segment (`L ... · W × H mm · End X ..., Y ... mm`, with total when >= 2 segments).
fn duct_drawing_hud(
    panel: &PanelTables,
    seg_len: i128,
    total_len: i128,
    segments: usize,
    (w, h): (i128, i128),
    end_m: (i128, i128),
) -> String {
    let mm = |v: i128| strings::mm(v, strings::LengthOf::Project(panel.decimal_comma));
    if segments >= 2 {
        strings::format(
            key!("draw-hud-duct-total"),
            &[
                &mm(seg_len),
                &mm(total_len),
                &mm(w),
                &mm(h),
                &mm(end_m.0),
                &mm(end_m.1),
            ],
        )
    } else {
        strings::format(
            key!("draw-hud-duct-len"),
            &[&mm(seg_len), &mm(w), &mm(h), &mm(end_m.0), &mm(end_m.1)],
        )
    }
}

/// The Draw duct tool.
#[derive(Clone, Debug)]
pub struct DuctDrawTool {
    part: Option<DrawPart>,
    /// The tool option's width and height, nm (used when the part gives none).
    option_size: (i128, i128),
    /// The fixed vertices, surface nm.
    points: Vec<(i128, i128)>,
    /// The snapped (or typed) pointer, surface nm.
    cursor: Option<(i128, i128)>,
    /// What `cursor` snapped to when armed.
    snap: Option<SnapSource>,
    /// The last sheet point and modifiers.
    last: Option<((i64, i64), Mods)>,
    /// Typed precision fields and direction.
    measure: DrawMeasure,
}

impl DuctDrawTool {
    /// The tool drawing with `part` (none: a duct without a part) at the option size `size`.
    pub fn new(part: Option<DrawPart>, size: (i128, i128)) -> DuctDrawTool {
        DuctDrawTool {
            part,
            option_size: size,
            points: Vec::new(),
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

    /// Changes the option size (the tool options card's fields).
    pub fn set_option_size(&mut self, size: (i128, i128)) {
        self.option_size = size;
    }

    /// The width and height it draws: the part's, else the option's.
    pub fn size(&self) -> (i128, i128) {
        self.part
            .as_ref()
            .and_then(|p| p.size)
            .unwrap_or(self.option_size)
    }

    /// The fixed vertices.
    pub fn vertices(&self) -> &[(i128, i128)] {
        &self.points
    }

    /// Precision card state for `Whole::draw_card`.
    pub(crate) fn draw_card_state(
        &self,
        parts: Vec<String>,
        part: Option<String>,
        size: Option<(String, String)>,
        panel: Option<&PanelTables>,
    ) -> DrawCard {
        build_draw_card(DrawCardInput {
            kind: "duct",
            parts,
            part,
            size,
            anchor: self.points.last().copied(),
            cursor: self.cursor,
            measure: &self.measure,
            can_finish: self.points.len() >= 2,
            panel,
        })
    }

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
            &snap_lines(panel, Some(self.size().0 / 2)),
            reach_at(cx, panel, at),
            cx.layout.grid(),
            mods.shift,
        );
        match self.points.last() {
            Some(s) => (dominant(*s, p), src),
            None => (p, src),
        }
    }

    fn overlay(&self, cx: &ToolCx<'_>, panel: &PanelTables) -> Overlay {
        if self.points.is_empty() {
            let Some(c) = self.cursor else {
                return Overlay::default();
            };
            let b = sheet_of_surface(cx, panel, c);
            let mut items = vec![OverlayItem::Marker {
                at: b,
                kind: super::MarkerKind::Grid,
            }];
            if let Some(len) = self.measure.valid_length(panel.decimal_comma) {
                let end = end_along_dir(panel, c, self.measure.direction, len);
                let b_end = sheet_of_surface(cx, panel, end);
                items.extend(extension_guides(cx, panel, c, end));
                items.push(OverlayItem::Line {
                    a: b,
                    b: b_end,
                    style: Style::solid(Token::Ghost),
                });
                items.push(OverlayItem::Label {
                    at: midpoint(b, b_end),
                    text: duct_drawing_hud(panel, len, len, 1, self.size(), panel.measured(end)),
                    anchor: Anchor::Beside,
                });
            } else {
                items.push(OverlayItem::Label {
                    at: b,
                    text: hud_xy_text(panel, c, self.snap),
                    anchor: Anchor::Beside,
                });
            }
            return Overlay::new(items);
        }

        let mut pts: Vec<(i128, i128)> = self.points.clone();
        if let Some(c) = self.cursor
            && pts.last() != Some(&c)
        {
            pts.push(c);
        }
        let end = *pts.last().expect("non-empty points");
        let sheet: Vec<(i64, i64)> = pts.iter().map(|p| sheet_of_surface(cx, panel, *p)).collect();
        let mut items = vec![OverlayItem::Marker {
            at: *sheet.last().expect("non-empty sheet"),
            kind: super::MarkerKind::Grid,
        }];
        if sheet.len() > 1 {
            let prev = pts[pts.len() - 2];
            items.extend(extension_guides(cx, panel, prev, end));
            items.push(OverlayItem::Polyline {
                points: sheet.clone(),
                style: Style::solid(Token::Ghost),
            });
            let seg_len = (end.0 - prev.0).abs() + (end.1 - prev.1).abs();
            let total_len: i128 = pts
                .windows(2)
                .map(|w| (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs())
                .sum();
            let a = sheet[sheet.len() - 2];
            let b = sheet[sheet.len() - 1];
            items.push(OverlayItem::Label {
                at: midpoint(a, b),
                text: duct_drawing_hud(
                    panel,
                    seg_len,
                    total_len,
                    pts.len() - 1,
                    self.size(),
                    panel.measured(end),
                ),
                anchor: Anchor::Beside,
            });
        } else {
            items.push(OverlayItem::Label {
                at: sheet[0],
                text: hud_xy_text(panel, end, None),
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
            self.points.last().copied(),
            &mut self.cursor,
            &mut self.snap,
            p,
            src,
        );
        ToolOutput::Transient(self.overlay(cx, panel))
    }

    /// A click (or Enter, `finish_on_repeat`): the next vertex; Enter on the last vertex finishes.
    fn click(&mut self, at: (i64, i64), mods: Mods, cx: &ToolCx<'_>, finish_on_repeat: bool) -> ToolOutput {
        let Some(panel) = cx.page.panel.as_deref() else {
            return ToolOutput::Refused(key!("reason-no-panel-page"));
        };
        self.last = Some((at, mods));
        self.measure.clear_typed();
        let (p, src) = self.point(at, mods, cx, panel);
        self.cursor = Some(p);
        self.snap = src;
        if self.points.last() == Some(&p) {
            return if finish_on_repeat {
                self.finish(panel)
            } else {
                ToolOutput::Transient(self.overlay(cx, panel))
            };
        }
        if self.points.len() >= MAX_VERTICES {
            return ToolOutput::Refused(key!("reason-duct-vertices"));
        }
        self.points.push(p);
        ToolOutput::Transient(self.overlay(cx, panel))
    }

    /// Finishes the centreline `pts`: `layout.carrier.add` of a duct; refused with fewer than two vertices.
    fn finish_points(&self, panel: &PanelTables, pts: &[(i128, i128)]) -> ToolOutput {
        if pts.len() < 2 {
            return ToolOutput::Refused(key!("reason-duct-two-points"));
        }
        if pts.windows(2).all(|w| w[0] == w[1]) {
            return ToolOutput::Refused(key!("draw-measure-positive"));
        }
        if !drawable(pts) {
            return ToolOutput::Refused(key!("reason-point-outside-drawing"));
        }
        let (w, h) = self.size();
        ToolOutput::Commit(Box::new(AddCarrier {
            surface: Id::from_uuid(panel.surface),
            kind: CarrierKindParam::Duct,
            part: self.part.as_ref().map(|part| Id::from_uuid(part.part)),
            path: pts.iter().map(|p| surface_point(*p)).collect(),
            params: CarrierParamsParam::Duct {
                width: Nm(clamp64(w)),
                height: Nm(clamp64(h)),
                slot_pitch: None,
                cover: None,
            },
            pe_bond: None,
            copies: self
                .part
                .as_ref()
                .map_or_else(Vec::new, |part| part.copies.clone()),
        }))
    }

    /// Finishes the active centreline: `layout.carrier.add` of a duct; refused with fewer than two vertices.
    fn finish(&self, panel: &PanelTables) -> ToolOutput {
        self.finish_points(panel, &self.points)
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
        if field == "finish" {
            return self.finish(panel);
        }
        if let Some(&anchor) = self.points.last() {
            if field == "length" && text.trim().is_empty() && commit && self.points.len() >= 2 {
                return self.finish(panel);
            }
            if field == "place"
                && commit
                && self.measure.length.is_none()
                && self.cursor == Some(anchor)
                && self.points.len() >= 2
            {
                return self.finish(panel);
            }
            if let Some(end) = apply_drawing_measure(
                DrawingMeasureCx {
                    measure: &mut self.measure,
                    anchor,
                    cursor: &mut self.cursor,
                    snap: &mut self.snap,
                    panel,
                },
                field,
                text,
                commit,
            ) {
                if self.points.len() >= MAX_VERTICES {
                    return ToolOutput::Refused(key!("reason-duct-vertices"));
                }
                if self.points.last() != Some(&end) {
                    self.points.push(end);
                }
                self.measure.clear_typed();
                self.cursor = Some(end);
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
                self.points.push((x, y));
                self.cursor = Some((x, y));
                ToolOutput::Transient(self.overlay(cx, panel))
            }
            ArmedMeasureResult::OneShot(start, end) => self.finish_points(panel, &[start, end]),
        }
    }
}

impl Tool for DuctDrawTool {
    fn name(&self) -> &'static str {
        "duct_draw"
    }

    fn state(&self) -> &'static str {
        if self.points.is_empty() {
            "armed"
        } else {
            "drawing"
        }
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { at, mods } => self.track(*at, *mods, cx),
            CanvasEvent::CursorMove { at } => self.track(*at, Mods::default(), cx),
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                mods,
            } => self.click(*at, *mods, cx, false),
            CanvasEvent::Activate => match self.last {
                Some((at, mods)) => self.click(at, mods, cx, true),
                None => match (self.points.last().copied(), self.cursor, cx.page.panel.as_deref()) {
                    (Some(last), Some(c), Some(panel)) if c != last => {
                        if self.points.len() >= MAX_VERTICES {
                            return ToolOutput::Refused(key!("reason-duct-vertices"));
                        }
                        self.points.push(c);
                        self.measure.clear_typed();
                        ToolOutput::Transient(self.overlay(cx, panel))
                    }
                    (Some(_), _, Some(panel)) if self.points.len() >= 2 => self.finish(panel),
                    (None, Some(c), Some(panel)) => {
                        self.points.push(c);
                        self.measure.clear_typed();
                        ToolOutput::Transient(self.overlay(cx, panel))
                    }
                    _ => ToolOutput::None,
                },
            },
            CanvasEvent::Key(ToolKey::Finish) => match cx.page.panel.as_deref() {
                Some(panel) => self.finish(panel),
                None => ToolOutput::None,
            },
            CanvasEvent::Back if !self.points.is_empty() => {
                self.points.pop();
                self.measure.clear_typed();
                match cx.page.panel.as_deref() {
                    Some(panel) => {
                        // The pointer's point follows the new last vertex's axis.
                        if let Some((at, mods)) = self.last {
                            let (p, src) = self.point(at, mods, cx, panel);
                            self.cursor = Some(p);
                            self.snap = src;
                        }
                        ToolOutput::Transient(self.overlay(cx, panel))
                    }
                    None => ToolOutput::None,
                }
            }
            CanvasEvent::Escape if !self.points.is_empty() => {
                self.points.clear();
                self.measure.clear_typed();
                ToolOutput::Cancel
            }
            _ => ToolOutput::None,
        }
    }

    fn status_hint(&self) -> super::Hint {
        if self.points.is_empty() {
            super::Hint::new(key!("hint-duct-draw"), &[super::ENTER, super::ESCAPE])
        } else {
            super::Hint::new(key!("hint-duct-draw-next"), &[super::ENTER, super::BACK])
        }
    }

    fn finishes_on_double_click(&self) -> bool {
        true
    }

    fn ghost(&self) -> Option<Ghost> {
        let c = self.cursor?;
        Some(Ghost::Line {
            kind: "duct",
            from: self.points.last().copied().unwrap_or(c),
            to: (!self.points.is_empty()).then_some(c),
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
            self.points.clear();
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
