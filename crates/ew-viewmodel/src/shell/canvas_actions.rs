// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canvas actions of the shell: zoom, pan, fit, the pointer, the
//! pane size, the grid and the frame statistics, and the page content the canvas shows.
//!
//! The page content is fetched once per (revision, folio) at the end of a dispatch that changed either
//! (`Whole::sync_views`): the sheet display list through the session's memo store, its entity rectangles and
//! the page grid. Zoom, pan, pointer and resize steps never reach the session again (NFR-PERF-20: they re-execute
//! no query). View actions never touch the model (doc 16 section 1 rule 1).

use serde_json::{Map, Value};

use super::{Outcome, failed};
use crate::canvas::{CanvasBackend, CanvasModel, nm_of_mm, pane_out_of_bounds};
use crate::key;
use crate::settings::{CANVAS_BACKENDS, MIN_FONT_RANGE};
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;

/// The canvas view of the shell: the pane's size, the grid, the statistics overlay, the backend and the build error.
pub(super) struct CanvasViewState {
    /// The canvas pane of a new project's first group in logical points.
    pub(super) pane: (f64, f64),
    /// The pixels per point of the canvas pane.
    pub(super) ppp: f64,
    /// Whether the host has sized the first group's pane: a new area's first group is then sized.
    pub(super) sized: bool,
    /// Whether the page grid is drawn.
    pub(super) grid_on: bool,
    /// Whether the frame-statistics overlay is shown.
    pub(super) frame_stats: bool,
    /// Where the canvas draws (set by the host).
    pub(super) backend: CanvasBackend,
    /// The (session epoch, revision, folio) whose content could not be built, and why.
    pub(super) error: Option<(u64, u64, String, crate::strings::Kept)>,
}

/// A positive finite number parameter.
fn positive(p: &Map<String, Value>, name: &str) -> Result<f64, Outcome> {
    match p.get(name) {
        None => Err(failed(key!("error-missing-param"), &[name])),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite() && *x > 0.0)
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
    }
}

/// A finite number parameter.
fn number(p: &Map<String, Value>, name: &str) -> Result<f64, Outcome> {
    match p.get(name) {
        None => Err(failed(key!("error-missing-param"), &[name])),
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
    }
}

/// The optional sheet point `x_mm`, `y_mm`: both or neither.
pub(super) fn point_mm(p: &Map<String, Value>) -> Result<Option<(i64, i64)>, Outcome> {
    match (p.get("x_mm"), p.get("y_mm")) {
        (None, None) => Ok(None),
        (Some(_), None) => Err(failed(key!("error-missing-param"), &["y_mm"])),
        (None, Some(_)) => Err(failed(key!("error-missing-param"), &["x_mm"])),
        (Some(x), Some(y)) => {
            let coord = |v: &Value, name: &str| {
                v.as_f64()
                    .and_then(nm_of_mm)
                    .ok_or_else(|| failed(key!("error-bad-param"), &[name]))
            };
            Ok(Some((coord(x, "x_mm")?, coord(y, "y_mm")?)))
        }
    }
}

impl Whole {
    /// The canvas of the page on show (the focused group's active tab); `None` without a page (or when its content
    /// could not be built), and while the tab shows a station's view: no page is on show there, so nothing draws on
    /// the page the view was opened from.
    pub fn canvas(&self) -> Option<&CanvasModel> {
        if self.station_tab().is_some() {
            return None;
        }
        self.canvas_of(self.area.as_ref().map_or(0, |a| a.focused))
    }

    /// The message of a page whose content could not be built, for the page on show.
    pub fn canvas_error(&self) -> Option<String> {
        let (epoch, rev, folio, message) = self.view.error.as_ref()?;
        (Some(*epoch) == self.project_epoch()
            && Some(*rev) == self.revision()
            && Some(folio.as_str()) == self.current_folio())
        .then(|| message.words())
        .flatten()
    }
}

impl Frame {
    /// The number of the open project's session in the shell's lifetime (`None` without a project): with the
    /// revision and the folio it identifies a page's content, since revisions restart with every session.
    pub fn project_epoch(&self) -> Option<u64> {
        self.project.as_ref().map(|p| p.epoch)
    }

    /// The focused group's canvas pane in logical points and its pixels per point (without a project, the pane a new
    /// project's first group gets).
    pub fn canvas_pane(&self) -> ((f64, f64), f64) {
        self.group_pane(self.area.as_ref().map_or(0, |a| a.focused))
    }

    /// Whether the page grid is drawn (View, Grid).
    pub fn grid_on(&self) -> bool {
        self.view.grid_on
    }

    /// Whether the frame-statistics overlay is shown (View, Frame statistics).
    pub fn frame_stats_shown(&self) -> bool {
        self.view.frame_stats
    }

    /// Whether the setting asks for the CPU canvas (`canvas_backend = "cpu"`; View, Use the CPU renderer for the
    /// canvas).
    pub fn cpu_canvas_setting(&self) -> bool {
        self.settings.canvas_backend == CANVAS_BACKENDS[1]
    }

    /// Whether motion is reduced (NFR-A11Y-04; View, Reduce motion): the `reduce_motion` setting, and
    /// while it is unset whether the canvas draws on the CPU, because the setting asks for it
    /// ([`Frame::cpu_canvas_setting`]) or because the window's canvas is on the CPU path (FR-UI-028's fallback
    /// after a GPU failure, headless, the tests' harness).
    pub fn reduce_motion(&self) -> bool {
        self.settings
            .reduce_motion
            .unwrap_or_else(|| self.cpu_canvas_setting() || self.view.backend == CanvasBackend::Cpu)
    }

    /// Where the canvas draws.
    pub fn canvas_backend(&self) -> &CanvasBackend {
        &self.view.backend
    }

    /// Sets where the canvas draws: the one host-state setter of the shell (the backend is a fact about the host,
    /// not a user action). Always [`CanvasBackend::Cpu`] in the headless mode.
    pub fn set_canvas_backend(&mut self, backend: CanvasBackend) {
        self.view.backend = backend;
    }

    /// How many times the shell has built a page's sheet display list ([`Frame::page_content`] and the
    /// canvas's own fetch): the engine-statistics tests count it.
    pub fn page_content_calls(&self) -> u64 {
        self.page_content_calls.get()
    }

    /// The memo store's lifetime counters of the open project: `(hits, re-executions)`; `None` without a project or
    /// without a memo store (frame statistics, section 9).
    pub fn memo_totals(&self) -> Option<(u64, u64)> {
        let total = self.project.as_ref()?.session.memo()?.total_stats().total();
        Some((total.hits, total.re_executions))
    }

    /// The UI scale of the canvas's points: the setting's in the window, always 1 in the headless mode, so
    /// no transcript, snapshot or expected file depends on the UI scale.
    pub fn canvas_ui_scale(&self) -> f64 {
        match self.mode {
            super::Mode::Gui => f64::from(self.settings.ui_scale),
            super::Mode::Headless => 1.0,
        }
    }

    /// Hands a changed UI scale to every tab's canvas (the zoom stays: it is in paper units).
    pub(super) fn sync_canvas_ui_scale(&mut self) {
        let ui_scale = self.canvas_ui_scale();
        let Some(area) = &mut self.area else { return };
        for g in &mut area.groups {
            for tab in &mut g.tabs {
                if let Some(c) = &mut tab.canvas
                    && (c.ui_scale() - ui_scale).abs() > 1e-9
                {
                    c.set_ui_scale(ui_scale);
                }
            }
        }
    }

    /// Runs `f` on the canvas of the group the optional `group` parameter names (default: the focused group).
    fn with_canvas(&mut self, p: &Map<String, Value>, f: impl FnOnce(&mut CanvasModel)) -> Outcome {
        let g = or_return!(self.group_param(p));
        match self.canvas_mut(g) {
            Some(c) => {
                f(c);
                Outcome::Done
            }
            None => Outcome::refused(key!("reason-no-page")),
        }
    }
}

impl Frame {
    pub(crate) fn act_zoom_in(&mut self, p: &Map<String, Value>) -> Outcome {
        let out = self.with_canvas(p, CanvasModel::zoom_in);
        self.say_way_back(p);
        out
    }

    /// The first time a person zooms far in, a
    /// toast says how the whole page shows again; remembered in the settings' `tips_seen`, so it is said once.
    fn say_way_back(&mut self, p: &Map<String, Value>) {
        /// How far in counts as far: four times the paper's size.
        const FAR: f64 = 4.0;
        const WORD: &str = "zoom_way_back";
        let Ok(g) = self.group_param(p) else { return };
        if self.canvas_of(g).is_none_or(|c| c.zoom() < FAR)
            || self.settings.tips_seen.iter().any(|w| w == WORD)
        {
            return;
        }
        self.settings.tips_seen.push(WORD.to_owned());
        self.save_settings();
        let key = crate::command_bar::key_name(self, "view.fit_page");
        self.notify(strings::format(key!("toast-zoom-way-back"), &[&key]), false);
    }
}

impl Frame {
    pub(crate) fn act_zoom_out(&mut self, p: &Map<String, Value>) -> Outcome {
        self.with_canvas(p, CanvasModel::zoom_out)
    }

    pub(crate) fn act_zoom_actual(&mut self, p: &Map<String, Value>) -> Outcome {
        self.with_canvas(p, |c| c.zoom_about(1.0, c.centre()))
    }

    pub(crate) fn act_fit_page(&mut self, p: &Map<String, Value>) -> Outcome {
        self.with_canvas(p, CanvasModel::fit)
    }

    /// One eighth of the pane in the direction `(sx, sy)` of the view (the content moves the other way).
    pub(crate) fn act_pan_step(&mut self, p: &Map<String, Value>, sx: f64, sy: f64) -> Outcome {
        self.with_canvas(p, |c| {
            let (w, h) = c.pane();
            c.pan_points(-sx * w / 8.0, -sy * h / 8.0);
        })
    }
}

impl Frame {
    pub(crate) fn act_zoom_to(&mut self, p: &Map<String, Value>) -> Outcome {
        let percent = or_return!(positive(p, "percent"));
        let anchor = or_return!(point_mm(p));
        let out = self.with_canvas(p, |c| {
            let a = anchor.unwrap_or(c.centre());
            c.zoom_about(percent / 100.0, a);
        });
        self.say_way_back(p);
        // The plain wheel's first zoom offers its other use: where the zoom is first met.
        if out == Outcome::Done && super::flag(p, "wheel") && !self.settings.wheel_scrolls {
            self.offer_tip(super::tips::Tip::WheelZooms, Vec::new());
        }
        out
    }
}

impl Frame {
    pub(crate) fn act_pan(&mut self, p: &Map<String, Value>) -> Outcome {
        let (dx, dy) = match (number(p, "dx"), number(p, "dy")) {
            (Ok(dx), Ok(dy)) => (dx, dy),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        self.with_canvas(p, |c| c.pan_points(dx, dy))
    }
}

impl Whole {
    /// `view.canvas_resize`: the pane of a group (the optional `group`, default the focused one) and the optional
    /// `origin_x`, `origin_y` of its top-left corner in the window; every canvas of the group follows: on the group's
    /// first size a fitted page fits again, after it the zoom stays and every page point keeps its place in the
    /// window (without an origin, the corner is taken to stay). The first group's size is also the pane a new
    /// project's first group gets.
    pub(crate) fn act_canvas_resize(&mut self, p: &Map<String, Value>) -> Outcome {
        let (width, height) = match (positive(p, "width"), positive(p, "height")) {
            (Ok(w), Ok(h)) => (w, h),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let origin = match (p.get("origin_x"), p.get("origin_y")) {
            (None, None) => None,
            (Some(_), None) => return failed(key!("error-missing-param"), &["origin_y"]),
            (None, Some(_)) => return failed(key!("error-missing-param"), &["origin_x"]),
            _ => match (number(p, "origin_x"), number(p, "origin_y")) {
                (Ok(x), Ok(y)) => Some((x, y)),
                (Err(e), _) | (_, Err(e)) => return e,
            },
        };
        if let Some((x, y)) = origin {
            for (name, v) in [("origin_x", x), ("origin_y", y)] {
                if v.abs() > crate::canvas::MAX_PANE_POINTS {
                    return failed(key!("error-bad-param"), &[name]);
                }
            }
        }
        let g = or_return!(self.group_param(p));
        let ppp = match p.get("ppp") {
            None => self.group_pane(g).1,
            Some(_) => or_return!(positive(p, "ppp")),
        };
        // The blind drafter drives this action: a pane beyond the bounds is refused, never allocated.
        if let Some(name) = pane_out_of_bounds(width, height, ppp) {
            return failed(key!("error-bad-param"), &[name]);
        }
        if g == 0 {
            self.view.pane = (width, height);
            self.view.ppp = ppp;
            self.view.sized = true;
        }
        if let Some(group) = self.area.as_mut().and_then(|a| a.groups.get_mut(g)) {
            group.pane = (width, height);
            group.ppp = ppp;
            // The host's first size of the pane fits a fitted page to it; a later one (a dock opened, closed
            // or dragged, the rail collapsed) keeps every tab's zoom and the page where it was in the window.
            let first = !std::mem::replace(&mut group.sized, true);
            let moved = match (group.origin, origin) {
                (Some(was), Some(now)) => (now.0 - was.0, now.1 - was.1),
                _ => (0.0, 0.0),
            };
            if origin.is_some() {
                group.origin = origin;
            }
            for tab in &mut group.tabs {
                if let Some(c) = &mut tab.canvas {
                    if first {
                        c.resize((width, height), ppp);
                    } else {
                        c.relayout((width, height), ppp, moved);
                    }
                }
            }
        }
        // The canvas that was fitted when Arrange and route opened its card fits again once the card is gone.
        if self.tools.refit == Some(g) && !self.arrange_shown() {
            self.tools.refit = None;
            if let Some(c) = self.canvas_mut(g) {
                c.fit_again();
            }
        }
        // A Route card draws its plan on the canvas, and its panel takes room from the
        // canvas: the planned routes stay in view, or the card would list a plan nobody can judge. So does the Drive
        // card's column with its valve.
        match bounds(&self.route_preview(g)) {
            Some((min, max)) => {
                if let Some(c) = self.canvas_mut(g) {
                    c.show_rect(min, max);
                }
            }
            None => self.drive_in_view(g),
        }
        Outcome::Done
    }
}

impl Whole {
    /// `canvas.pointer` on a group (default the focused one); the other group's pointer is cleared. With a point on
    /// the focused group the active tool gets `PointerMove` with the optional `shift`, `ctrl` and `alt`.
    pub(crate) fn act_pointer(&mut self, p: &Map<String, Value>) -> Outcome {
        let out = self.set_pointer_of(p);
        if out != Outcome::Done {
            return out;
        }
        // A press or release clears the hover outline but keeps the pointer point (the tool ghost and the dwell follow
        // the stationary pointer). The next move or view change chooses the outline again.
        if super::flag(p, "clear_hover") {
            let _ = self.with_canvas(p, CanvasModel::clear_hover);
        }
        match (point_mm(p), self.group_param(p)) {
            (Ok(Some(at)), Ok(g)) => {
                let mods = crate::tools::Mods {
                    shift: super::flag(p, "shift"),
                    ctrl: super::flag(p, "ctrl"),
                    alt: super::flag(p, "alt"),
                };
                self.pointer_moved(g, at, mods)
            }
            _ => out,
        }
    }
}

impl Frame {
    /// The pointer part of `canvas.pointer`.
    fn set_pointer_of(&mut self, p: &Map<String, Value>) -> Outcome {
        let point = or_return!(point_mm(p));
        let g = or_return!(self.group_param(p));
        let out = self.with_canvas(p, |c| c.set_pointer(point));
        if let Some(area) = &mut self.area {
            for (k, group) in area.groups.iter_mut().enumerate() {
                if k != g
                    && let Some(c) = &mut group.active_tab_mut().canvas
                    && c.pointer().is_some()
                {
                    c.set_pointer(None);
                }
            }
        }
        out
    }

    pub(crate) fn act_grid(&mut self) -> Outcome {
        self.view.grid_on = !self.view.grid_on;
        Outcome::Done
    }

    pub(crate) fn act_frame_stats(&mut self) -> Outcome {
        self.view.frame_stats = !self.view.frame_stats;
        Outcome::Done
    }

    /// View, Use the CPU renderer for the canvas: flips the `canvas_backend` setting between `auto` and `cpu` and
    /// saves it. The host applies it in the next frame (the switch rule's row 2, section 7.2); in the
    /// headless mode the canvas is the CPU canvas either way.
    pub(crate) fn act_cpu_canvas(&mut self) -> Outcome {
        let next = if self.cpu_canvas_setting() {
            CANVAS_BACKENDS[0]
        } else {
            CANVAS_BACKENDS[1]
        };
        self.settings.canvas_backend = next.to_owned();
        self.save_settings();
        Outcome::Done
    }

    /// View, Minimum text size: `pt` 0 turns it off, 8 to 16 sets it; another value is refused.
    pub(crate) fn act_min_font(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(pt) = p.get("pt") else {
            return failed(key!("error-missing-param"), &["pt"]);
        };
        let Some(pt) = pt
            .as_u64()
            .and_then(|pt| u8::try_from(pt).ok())
            .filter(|pt| *pt == 0 || MIN_FONT_RANGE.contains(pt))
        else {
            return failed(key!("error-bad-param"), &["pt"]);
        };
        if pt != self.settings.min_font_pt {
            self.settings.min_font_pt = pt;
            self.save_settings();
        }
        Outcome::Done
    }

    /// View, Reduce motion: `on`, else the opposite of [`Frame::reduce_motion`]; the setting is set
    /// from then on.
    pub(crate) fn act_reduce_motion(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = match p.get("on") {
            None => !self.reduce_motion(),
            Some(v) => match v.as_bool() {
                Some(b) => b,
                None => return failed(key!("error-bad-param"), &["on"]),
            },
        };
        if self.settings.reduce_motion != Some(on) {
            self.settings.reduce_motion = Some(on);
            self.save_settings();
        }
        Outcome::Done
    }

    /// View, Mouse wheel scrolls: `on`, else the opposite of the setting; on, the plain wheel
    /// scrolls the canvas and Ctrl with the wheel zooms, as in QElectroTech; off, the wheel zooms.
    pub(crate) fn act_wheel_scrolls(&mut self, p: &Map<String, Value>) -> Outcome {
        let on = match p.get("on") {
            None => !self.settings.wheel_scrolls,
            Some(v) => match v.as_bool() {
                Some(b) => b,
                None => return failed(key!("error-bad-param"), &["on"]),
            },
        };
        if self.settings.wheel_scrolls != on {
            self.settings.wheel_scrolls = on;
            self.save_settings();
        }
        Outcome::Done
    }
}

/// The rectangle around every point of `lines` (sheet nm); `None` without a point.
fn bounds(lines: &[Vec<(i64, i64)>]) -> Option<((i64, i64), (i64, i64))> {
    let mut points = lines.iter().flatten();
    let first = *points.next()?;
    Some(points.fold((first, first), |(min, max), p| {
        ((min.0.min(p.0), min.1.min(p.1)), (max.0.max(p.0), max.1.max(p.1)))
    }))
}
