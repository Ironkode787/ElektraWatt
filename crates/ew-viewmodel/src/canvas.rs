// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The canvas model: what the page canvas shows, in plain Rust, so that the
//! window and the headless mode zoom, pan and point through the same `ShellModel::dispatch`.
//!
//! **Coordinates.** Sheet nanometres, origin top-left, y down. The zoom is a factor of paper size: at 100 % one
//! millimetre of paper is 96/25.4 physical pixels times the operating system's scale factor (the CSS convention),
//! so a page keeps its physical size across monitors (doc 16 section 17 item 7). The UI scale enlarges the chrome
//! and never the page: the pane and the pan deltas are in the window's logical points,
//! which include the UI scale, so the display resolution is `D = zoom × 96 × ppp / ui_scale` and one paper
//! millimetre at 100 % is `96 / 25.4 / ui_scale` logical points. The headless mode's UI scale is always 1.
//!
//! **Zoom ladder** (doc 06 section 6): `2^(k/2)` for `k = −8 … 11` (6.25 % to 4525.5 %), with 5 % and 5000 % as
//! the clamp ends. Zoom in goes to the smallest ladder value above `zoom × (1 + 1e-9)`, else 5000 %; zoom out to
//! the largest below `zoom × (1 − 1e-9)`, else 5 %. A continuous zoom may leave the ladder; every zoom is clamped
//! to `[0.05, 50]`.
//!
//! **Fit page** (on every page change and with Home): the zoom at which the sheet fits the pane with 16 points to
//! spare on each side, centred. Until the host first sizes the pane the view stays fitted, so that first layout fits
//! again (it comes after the page was opened); after it a resize ([`CanvasModel::relayout`]: a dock opened, closed or
//! dragged) fits a view that is still fitted and untouched again, and keeps the centre and the zoom of a view the user
//! zoomed or panned.
//!
//! **Zoom about an anchor** `a`: `centre' = a − (a − centre) × zoom / zoom'`, each axis rounded toward zero to whole
//! nanometres, then clamped to the sheet: the anchor keeps its screen position to within 1 nm while the clamp is
//! inactive. **Pan** by `(dx, dy)` points moves the content with the pointer: the centre moves by
//! `−d / points_per_nm`, rounded toward zero, then clamped.
//!
//! **Hover**: the first entity of the pick stack at the pointer ([`crate::tools::pick_stack`], what a click there
//! picks): a connection whose drawn line passes within 4 points, an entity whose rectangle
//! (`DisplayList::entity_bounds`, computed once per page content) inflated by 4 points contains the pointer, in the
//! stack's order. A wire answers only near its own line, never over the box around its ends.

use std::sync::Arc;

use ew_api::output::{LinkTarget, PageCells, PageCp, PageGrid, PageRow, PageTables, Uuid};
use ew_dl::{Destination, DisplayList, EntityRef};
use ew_units::arith::div_round_ties_away;
use ew_units::{Nm, Rect};

use crate::shell::natural::natural_cmp;
use crate::tools::{Snapper, clamp64};

pub mod chip;

pub use chip::{ChipPlacement, place_chip};

/// A page of the page order by its stable identity (`PageRow::id`), held as the page's own PDF destination
/// (`Destination::Page`, `ew:p:<uuid>`): a renumber that changes folios keeps it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PageId(pub Destination);

impl PageId {
    /// The identity of a page row.
    pub fn of(row: &PageRow) -> PageId {
        PageId(Destination::Page(row.id))
    }

    /// The identity of a link target's page.
    pub fn of_target(t: &LinkTarget) -> PageId {
        PageId(Destination::Page(t.page))
    }

    /// The page's UUID as text (hyphenated, lower case).
    pub fn uuid_text(&self) -> String {
        match self.0 {
            Destination::Page(u)
            | Destination::Representation(u)
            | Destination::Cp(u)
            | Destination::Placement(u)
            | Destination::LegendRow(u)
            | Destination::Part(u) => u.to_string(),
        }
    }
}

/// A cross-reference link of a page: its destination, the sheet rectangle it is followed over
/// (`DisplayList::link_sources`), its resolved target (`None`: another project) and its index in paint order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageLink {
    /// The destination.
    pub dest: Destination,
    /// The rectangle on the sheet, nm.
    pub rect: Rect,
    /// Where it leads; `None` for a destination outside the project's page order.
    pub target: Option<LinkTarget>,
    /// The link's index among the page's link sources in paint order.
    pub paint: usize,
}

impl PageLink {
    /// The status-bar and describe label of the target: its cell, else its folio.
    pub fn label(&self) -> Option<String> {
        self.target
            .as_ref()
            .map(|t| t.cell.clone().unwrap_or_else(|| t.folio.clone()))
    }
}

/// The reading order of a page's links and connection points: by the cell of a point (column, then
/// row, by their indices; no cell last), then by `(y, x)`.
pub fn reading_key(cells: Option<&PageCells>, p: (i64, i64)) -> (u32, u32, i64, i64) {
    let (c, r) = cells
        .and_then(|c| c.cell_at(p))
        .map_or((u32::MAX, u32::MAX), |c| (c.column_index, c.row_index));
    (c, r, p.1, p.0)
}

/// Sorts `links` into reading order. Links at the same reading key go by what is printed, the label of their target
/// (its cell, else its folio) in natural order, a link without a target last; only links that print the same keep
/// the destination and then the paint order, which both follow random IDs (as `Session::page_cps` does for
/// coincident connection points), so two copies of a project list them alike.
pub fn sort_links(links: &mut [PageLink], cells: Option<&PageCells>) {
    links.sort_by(|a, b| {
        let key = |l: &PageLink| reading_key(cells, rect_centre(l.rect));
        key(a)
            .cmp(&key(b))
            .then_with(|| match (a.label(), b.label()) {
                (Some(x), Some(y)) => natural_cmp(&x, &y).then_with(|| x.cmp(&y)),
                (x, y) => x.is_none().cmp(&y.is_none()),
            })
            .then_with(|| a.dest.cmp(&b.dest))
            .then_with(|| a.paint.cmp(&b.paint))
    });
}

/// The grid points of a page on the sheet (the grid overlay): point `k` of an axis lies at
/// `offset + scale × k × num / den`, rounded to the nearest nm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GridMap {
    num: i128,
    den: i128,
    scale: i128,
    offset: (i128, i128),
}

impl GridMap {
    /// The map of a page grid (a 1 mm grid at scale 1 without one).
    pub fn of(grid: Option<&PageGrid>) -> GridMap {
        match grid {
            Some(g) if g.num_nm > 0 && g.den > 0 && g.sheet_scale_ppb > 0 => GridMap {
                num: i128::from(g.num_nm),
                den: i128::from(g.den),
                scale: i128::from(g.sheet_scale_ppb),
                offset: (i128::from(g.sheet_offset_nm.0), i128::from(g.sheet_offset_nm.1)),
            },
            _ => GridMap {
                num: 1_000_000,
                den: 1,
                scale: 1_000_000_000,
                offset: (0, 0),
            },
        }
    }

    fn off(&self, axis: usize) -> i128 {
        if axis == 0 { self.offset.0 } else { self.offset.1 }
    }

    /// The sheet coordinate of grid index `k` on `axis` (0 x, 1 y).
    pub fn point(&self, k: i64, axis: usize) -> i64 {
        let v = self.off(axis)
            + div_round_ties_away(i128::from(k) * self.num * self.scale, self.den * 1_000_000_000);
        clamp64(v)
    }

    /// The grid index nearest to the sheet coordinate `s` on `axis`.
    pub fn index(&self, s: i64, axis: usize) -> i64 {
        let v = div_round_ties_away(
            (i128::from(s) - self.off(axis)) * self.den * 1_000_000_000,
            self.num * self.scale,
        );
        clamp64(v)
    }

    /// The grid index nearest to `s` whose point lies within `0 ..= extent` (the sheet), if any does.
    fn index_within(&self, s: i64, axis: usize, extent: i64) -> i64 {
        let mut k = self.index(s.clamp(0, extent.max(0)), axis);
        if self.point(k, axis) > extent {
            k -= 1;
        }
        if self.point(k, axis) < 0 {
            k += 1;
        }
        k
    }

    /// The grid point nearest to `p` on a sheet of `sheet` nm.
    pub fn nearest(&self, p: (i64, i64), sheet: (i64, i64)) -> (i64, i64) {
        (
            self.point(self.index_within(p.0, 0, sheet.0), 0),
            self.point(self.index_within(p.1, 1, sheet.1), 1),
        )
    }
}

/// How far the grid cursor stays inside the pane before the view pans, as a share of each side.
pub const AUTO_PAN_INSET: f64 = 0.1;

/// Grid steps of a Shift+Arrow cursor move on a page without cells.
pub const CELL_STEP_FALLBACK: i64 = 10;

/// The remembered view of a page in a tab: a fitted view refits to the pane when restored.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Viewport {
    /// The sheet point at the pane's centre.
    pub centre: (i64, i64),
    /// The zoom.
    pub zoom: f64,
    /// Whether the view is the fit of the page.
    pub fitted: bool,
    /// Whether a fitted view is the page's first view, which fits again as one, not as Fit page.
    pub first: bool,
}

/// Nanometres per inch.
const NM_PER_INCH: f64 = 25_400_000.0;

/// Logical points per inch of paper at 100 %.
const POINTS_PER_INCH: f64 = 96.0;

/// The smallest zoom (5 %).
pub const ZOOM_MIN: f64 = 0.05;

/// The largest zoom (5000 %).
pub const ZOOM_MAX: f64 = 50.0;

/// The pane of the headless mode until `view.canvas_resize` says otherwise: 1200 × 800 points at 1.0.
pub const HEADLESS_PANE: (f64, f64) = (1200.0, 800.0);

/// How much larger than Fit page a fit to the width must be for a page's first view to take it: below that the
/// whole sheet is shown.
const FIRST_VIEW_GAIN: f64 = 1.15;

/// The margin of fit page on each side, in points.
pub const FIT_MARGIN_PT: f64 = 16.0;

use crate::pointer::HOVER_SLOP_PT;

/// The hover outline of a canvas while the active tool shows the hover (doc 16a §7.1): the hovered link's
/// rectangle, else the rectangle of the hovered entity, the first of the pick stack under the pointer (the one a click
/// picks,; doc 16a §6.25); none on a selected entity (doc 16a §7.1: the selection only) and none on a line,
/// which shows its band ([`hover_path`]). While the Join chooser is open, its active row's object instead (doc 16a
/// §6.22).
pub fn hover_rect(shell: &crate::shell::Whole, group: usize, c: &CanvasModel) -> Option<Rect> {
    if shell.chooser().is_some() {
        let object = shell.chooser_object()?;
        return c
            .page()
            .entities
            .iter()
            .find(|(e, _)| *e == object)
            .map(|(_, r)| *r);
    }
    if !shell.tool().wants_hover() {
        return None;
    }
    if let Some(l) = c.hovered_link() {
        return Some(l.rect);
    }
    let (e, r) = c.hover()?;
    if hovered_line(c, e).is_some() {
        return None;
    }
    (!shell.selected_rects(group).contains(&r)).then_some(r)
}

/// The hovered line's band (sheet nm), where [`hover_rect`] draws none: a wire or a fluid line under the pointer that is
/// not selected, while the active tool shows the hover and no link or chooser row is hovered.
pub fn hover_path(shell: &crate::shell::Whole, c: &CanvasModel) -> Option<Vec<(i64, i64)>> {
    if shell.chooser().is_some() || !shell.tool().wants_hover() || c.hovered_link().is_some() {
        return None;
    }
    let (e, _) = c.hover()?;
    if shell.selection().contains(e) {
        return None;
    }
    hovered_line(c, e)
}

/// The drawn polyline (sheet nm) of `e` when it is a connection of the page.
fn hovered_line(c: &CanvasModel, e: EntityRef) -> Option<Vec<(i64, i64)>> {
    let page = c.page();
    page.tables.connections.iter().find(|t| t.id == e.0).map(|t| {
        t.polyline
            .iter()
            .map(|p| page.snapper.page_to_sheet(*p))
            .collect()
    })
}

/// The largest pane side in logical points `view.canvas_resize` accepts.
pub const MAX_PANE_POINTS: f64 = 16_384.0;

/// The largest pixels per point `view.canvas_resize` accepts.
pub const MAX_PPP: f64 = 8.0;

/// The largest pane side in physical pixels (points × ppp) `view.canvas_resize` accepts: it bounds the headless
/// snapshot at 8192 × 8192 pixels (256 MiB) and the tile ranges the planner plans.
pub const MAX_PANE_PIXELS: f64 = 8_192.0;

/// The slack of the pixel bound: physical pixels are whole, and `points × ppp` of a pane that [`bounded_pane`]
/// clamped to whole points can land a rounding error above [`MAX_PANE_PIXELS`] for a fractional `ppp` (1.6, 1.25),
/// which must not refuse the host's own request.
const PIXEL_TOLERANCE: f64 = 0.5;

/// Whether a pane of `width` × `height` points at `ppp` is within [`MAX_PANE_POINTS`], [`MAX_PPP`] and
/// [`MAX_PANE_PIXELS`] (plus half a pixel): the name of the first parameter that is not, else `None`.
pub fn pane_out_of_bounds(width: f64, height: f64, ppp: f64) -> Option<&'static str> {
    let pixel_bound = MAX_PANE_PIXELS + PIXEL_TOLERANCE;
    if ppp > MAX_PPP {
        Some("ppp")
    } else if width > MAX_PANE_POINTS || width * ppp > pixel_bound {
        Some("width")
    } else if height > MAX_PANE_POINTS || height * ppp > pixel_bound {
        Some("height")
    } else {
        None
    }
}

/// The largest pane within the bounds of [`pane_out_of_bounds`] that fits into `width` × `height` points at `ppp`
/// (the window's host asks for no more than that). The pixel bound is taken in whole points, so that the product
/// with `ppp` stays within the tolerance of the check for every `ppp`.
pub fn bounded_pane(width: f64, height: f64, ppp: f64) -> (f64, f64, f64) {
    let ppp = ppp.min(MAX_PPP);
    let side = |v: f64| v.min(MAX_PANE_POINTS).min((MAX_PANE_PIXELS / ppp).floor());
    (side(width), side(height), ppp)
}

/// The tolerance of the ladder steps: a zoom within it of a ladder value counts as on it.
const LADDER_EPS: f64 = 1e-9;

/// `2^n` by repeated exact multiplication or division (no `powf`).
fn two_pow(n: i32) -> f64 {
    let mut v = 1.0;
    for _ in 0..n.unsigned_abs() {
        if n > 0 {
            v *= 2.0;
        } else {
            v /= 2.0;
        }
    }
    v
}

/// The zoom ladder `2^(k/2)`, `k = −8 … 11`, ascending: even `k` exact powers of two, odd `k` as
/// `SQRT_2 × 2^((k−1)/2)`.
pub fn zoom_ladder() -> [f64; 20] {
    let mut out = [0.0; 20];
    for (i, k) in (-8..=11).enumerate() {
        out[i] = if k % 2 == 0 {
            two_pow(k / 2)
        } else {
            std::f64::consts::SQRT_2 * two_pow((k - 1).div_euclid(2))
        };
    }
    out
}

/// The zoom one ladder step above `zoom` (5000 % past the last step).
pub fn zoom_in_step(zoom: f64) -> f64 {
    zoom_ladder()
        .into_iter()
        .find(|&z| z > zoom * (1.0 + LADDER_EPS))
        .unwrap_or(ZOOM_MAX)
}

/// The zoom one ladder step below `zoom` (5 % past the first step).
pub fn zoom_out_step(zoom: f64) -> f64 {
    zoom_ladder()
        .into_iter()
        .rev()
        .find(|&z| z < zoom * (1.0 - LADDER_EPS))
        .unwrap_or(ZOOM_MIN)
}

/// `zoom` clamped to `[0.05, 50]` (NaN becomes 1).
pub fn clamp_zoom(zoom: f64) -> f64 {
    if zoom.is_nan() {
        1.0
    } else {
        zoom.clamp(ZOOM_MIN, ZOOM_MAX)
    }
}

/// `v` rounded to one decimal, halves away from zero (the transcript's and the describe text's zoom).
pub fn round_tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Where the canvas draws: the host's fact, not a user action (section 7.2).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum CanvasBackend {
    /// The CPU tile path (headless, kittest, the fallback).
    #[default]
    Cpu,
    /// The GPU path on Direct3D 12's software adapter.
    Warp,
    /// The GPU path on a hardware adapter, with the graphics API's name (`DX12`, `Metal`, `Vulkan`, `GL`).
    Gpu(String),
}

impl CanvasBackend {
    /// The status-bar label: `CPU`, `WARP` or `GPU <backend>`.
    pub fn label(&self) -> String {
        match self {
            CanvasBackend::Cpu => "CPU".to_owned(),
            CanvasBackend::Warp => "WARP".to_owned(),
            CanvasBackend::Gpu(name) => format!("GPU {name}"),
        }
    }
}

/// The page content the canvas shows, fetched once per (revision, folio).
#[derive(Debug)]
pub struct CanvasPage {
    /// The project session the content belongs to (revisions restart with every session, so a page is known by
    /// (session, revision, folio); 0 for a page made outside a shell).
    pub session: u64,
    /// The model revision of the content.
    pub rev: u64,
    /// The printed folio label.
    pub folio: String,
    /// The page title without the folio ("Power Supply 1 - Main Current").
    pub title: String,
    /// The sheet's width and height in nm.
    pub sheet: (i64, i64),
    /// The sheet display list (exported layers, instances inlined).
    pub list: Arc<DisplayList>,
    /// Every entity rectangle of the list in paint order (`DisplayList::entity_bounds`).
    pub entities: Vec<(EntityRef, Rect)>,
    /// The page's connection grid with its page-to-sheet map.
    pub grid: Option<PageGrid>,
    /// The page's cross-reference links in reading order, with their resolved targets.
    pub links: Vec<PageLink>,
    /// The page's frame cells (`Session::page_cells`); `None` for a page without a frame grid.
    pub cells: Option<PageCells>,
    /// The connection points drawn on the page in reading order (`Session::page_cps`).
    pub cps: Vec<PageCp>,
    /// The page's snapper, built from its grid and connection points.
    pub snapper: Snapper,
    /// The records drawn on the page as tables, in page nm (`Session::page_tables`): empty for a
    /// page that is not drawn.
    pub tables: Arc<PageTables>,
    /// The panel data of a panel-layout page with a surface view (`Session::panel_tables`), fetched once
    /// per (session, revision, folio) with the page content; `None` for every other page.
    pub panel: Option<Arc<ew_api::output::PanelTables>>,
    /// The page as the layout sees it (`Session::page_draft`, docs/design/06a-drafting.md §2.2), fetched with the
    /// tables: the Wire tool and a move route against it, and the guides of a symbol placed by hand are found on it
    /// (doc 06a §6). Empty for a page that is not drawn.
    pub draft: Arc<ew_api::drafting::DraftPage>,
    /// The symbols' texts where the page prints them (`Session::page_slot_texts`), fetched with the tables: what a
    /// drag of a selected symbol's text grabs. Empty for a page that is not drawn.
    pub texts: Arc<Vec<ew_api::output::SlotTextBox>>,
    /// The page's frame and title block where the scene puts them (`Session::frame_facts`): what the Edit frame tool
    /// points at; `None` for a page whose frame the project does not hold.
    pub frame: Option<Arc<ew_api::output::FrameFacts>>,
}

/// The tables of a page that holds no record.
pub fn empty_tables(folio: &str) -> PageTables {
    PageTables {
        folio: folio.to_owned(),
        page: Default::default(),
        grid: (1_000_000, 1),
        reps: Vec::new(),
        cps: Vec::new(),
        connections: Vec::new(),
        junctions: Vec::new(),
        items: Vec::new(),
        structure_boxes: Vec::new(),
    }
}

impl CanvasPage {
    /// A page of `list` on a sheet of `sheet` nm; the entity rectangles are taken from the list.
    pub fn new(
        rev: u64,
        folio: &str,
        title: &str,
        sheet: (i64, i64),
        list: Arc<DisplayList>,
        grid: Option<PageGrid>,
    ) -> CanvasPage {
        let entities = list.entity_bounds();
        let snapper = Snapper::new(grid.as_ref(), &[]);
        CanvasPage {
            session: 0,
            rev,
            folio: folio.to_owned(),
            title: title.to_owned(),
            sheet,
            list,
            entities,
            grid,
            links: Vec::new(),
            cells: None,
            cps: Vec::new(),
            snapper,
            tables: Arc::new(empty_tables(folio)),
            panel: None,
            draft: Arc::default(),
            texts: Arc::default(),
            frame: None,
        }
    }

    /// Sets the page's connection points and rebuilds its snapper from them.
    pub fn set_cps(&mut self, cps: Vec<PageCp>) {
        self.snapper = Snapper::new(self.grid.as_ref(), &cps);
        self.cps = cps;
    }

    /// The connection point nearest to the sheet point `p` within `slop` nm (ties to the earlier in reading
    /// order): an index into [`CanvasPage::cps`].
    pub fn cp_near(&self, p: (i64, i64), slop: f64) -> Option<usize> {
        let slop = crate::pointer::reach_nm(slop);
        let mut best: Option<(i128, usize)> = None;
        for (i, cp) in self.cps.iter().enumerate() {
            let d = crate::tools::dist2(cp.at_nm, p);
            if d <= slop * slop && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// The cell text of the sheet point `p` in the project's `ip` format (`102-H15`), if the page has a cell there.
    pub fn cell_text(&self, p: (i64, i64)) -> Option<String> {
        let cells = self.cells.as_ref()?;
        cells.cell_at(p).map(|c| cells.text(&c))
    }

    /// The conflict overlay's polylines on this page, in sheet coordinates: the wires
    /// among `members` (connection IDs, sorted), and for each connection point of `cps` (function, CP index; sorted)
    /// the wires that end at it, in the page's connection order; a named point with none is a ring around it, a closed
    /// polyline one grid step across, so the overlay draws it with its pen and colour.
    pub fn conflict_lines(&self, members: &[Uuid], cps: &[(Uuid, u16)]) -> Vec<Vec<(i64, i64)>> {
        let named: Vec<_> = self
            .tables
            .cps
            .iter()
            .filter(|cp| cps.binary_search(&(cp.function, cp.idx)).is_ok())
            .collect();
        let mut wires: Vec<Uuid> = members.to_vec();
        wires.extend(named.iter().flat_map(|cp| cp.connections.iter().copied()));
        wires.sort_unstable();
        wires.dedup();
        let mut lines: Vec<Vec<(i64, i64)>> = self
            .tables
            .connections
            .iter()
            .filter(|t| wires.binary_search(&t.id).is_ok())
            .map(|t| {
                t.polyline
                    .iter()
                    .map(|p| self.snapper.page_to_sheet(*p))
                    .collect()
            })
            .collect();
        let (num, den) = self.tables.grid;
        let radius = (num / den.max(1)).max(1) as f64 / 2.0;
        for cp in named.iter().filter(|cp| cp.connections.is_empty()) {
            let (x, y) = self.snapper.page_to_sheet(cp.at);
            lines.push(
                (0..=CONFLICT_RING_SEGMENTS)
                    .map(|i| {
                        let a = std::f64::consts::TAU * f64::from(i) / f64::from(CONFLICT_RING_SEGMENTS);
                        (
                            x + (radius * a.cos()).round() as i64,
                            y + (radius * a.sin()).round() as i64,
                        )
                    })
                    .collect(),
            );
        }
        lines
    }
}

/// The segments of the conflict overlay's ring around a connection point without connections.
const CONFLICT_RING_SEGMENTS: u32 = 24;

/// The view of the page on show.
#[derive(Clone, Debug)]
pub struct CanvasModel {
    page: Arc<CanvasPage>,
    centre: (i64, i64),
    zoom: f64,
    pane: (f64, f64),
    ppp: f64,
    pointer: Option<(i64, i64)>,
    hover: Option<(EntityRef, Rect)>,
    fitted: bool,
    ui_scale: f64,
    /// The keyboard grid cursor, a sheet point.
    cursor: Option<(i64, i64)>,
    /// The index into the page's links of the link under the pointer.
    hover_link: Option<usize>,
    /// The point a jump arrived at and the jump's serial: the window marks it for a moment.
    arrival: Option<((i64, i64), u64)>,
    /// Whether the view is a page's first view: while fitted it fits again as one, until Fit page.
    first: bool,
    /// The sheet rectangle `[x0, y0, x1, y1]` a card open over the page shows whole, with the view it replaced
    /// ([`CanvasModel::show_region`]).
    region: Option<([i64; 4], Viewport)>,
    /// Whether the page has been worked on in this view ([`CanvasModel::note_interaction`]).
    interacted: bool,
}

/// The serial of the next jump's arrival: a new jump to the same point is a new mark.
static ARRIVALS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl CanvasModel {
    /// The view of `page` in a pane of `pane` points at `ppp` pixels per point, fitted.
    pub fn new(page: Arc<CanvasPage>, pane: (f64, f64), ppp: f64) -> CanvasModel {
        let mut m = CanvasModel {
            page,
            centre: (0, 0),
            zoom: 1.0,
            pane,
            ppp,
            pointer: None,
            hover: None,
            fitted: true,
            ui_scale: 1.0,
            cursor: None,
            hover_link: None,
            arrival: None,
            first: true,
            region: None,
            interacted: false,
        };
        m.refit();
        m
    }

    /// The point a jump arrived at and the jump's serial, which the window marks for a moment; `None` for
    /// a view no jump made.
    pub fn arrival(&self) -> Option<((i64, i64), u64)> {
        self.arrival
    }

    /// The UI scale the pane's logical points include (1.0 headless).
    pub fn ui_scale(&self) -> f64 {
        self.ui_scale
    }

    /// A new UI scale (a positive finite factor; anything else is 1): the zoom (paper size) and the centre stay; a
    /// fitted view fits again.
    pub fn set_ui_scale(&mut self, ui_scale: f64) {
        self.ui_scale = if ui_scale.is_finite() && ui_scale > 0.0 {
            ui_scale
        } else {
            1.0
        };
        if self.fitted {
            self.refit();
        } else {
            self.update_hover();
        }
    }

    /// The pane in points without the UI scale (the renderer's view: `pane × ui_scale`).
    pub fn native_pane(&self) -> (f64, f64) {
        (self.pane.0 * self.ui_scale, self.pane.1 * self.ui_scale)
    }

    /// Physical pixels per point without the UI scale (the operating system's scale factor: `ppp / ui_scale`).
    pub fn native_ppp(&self) -> f64 {
        self.ppp / self.ui_scale
    }

    /// The display resolution `D = zoom × 96 × ppp / ui_scale` in dpi.
    pub fn display_dpi(&self) -> f64 {
        self.zoom * POINTS_PER_INCH * self.native_ppp()
    }

    /// The page on show.
    pub fn page(&self) -> &Arc<CanvasPage> {
        &self.page
    }

    /// The sheet's width and height in nm.
    pub fn sheet(&self) -> (i64, i64) {
        self.page.sheet
    }

    /// The sheet point at the pane's centre.
    pub fn centre(&self) -> (i64, i64) {
        self.centre
    }

    /// The zoom as a factor of paper size.
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// The pane in logical points.
    pub fn pane(&self) -> (f64, f64) {
        self.pane
    }

    /// Physical pixels per logical point.
    pub fn ppp(&self) -> f64 {
        self.ppp
    }

    /// The sheet point under the pointer; `None` while the pointer is outside the pane.
    pub fn pointer(&self) -> Option<(i64, i64)> {
        self.pointer
    }

    /// The hovered entity and its rectangle.
    pub fn hover(&self) -> Option<(EntityRef, Rect)> {
        self.hover
    }

    /// Drops the hover outline while keeping the pointer's sheet point (a press or a release ends the hover; the next
    /// pointer move or view change chooses it again).
    pub fn clear_hover(&mut self) {
        self.hover = None;
        self.hover_link = None;
    }

    /// Whether the view is the fit of the page and no zoom or pan has happened since.
    pub fn is_fitted(&self) -> bool {
        self.fitted
    }

    /// Whether the page has been worked on in this view (a press on it, a grid-cursor step or an edit of it): a
    /// later pane size then keeps the zoom and centre even of a fitted view ([`CanvasModel::relayout`]).
    pub fn is_interacted(&self) -> bool {
        self.interacted
    }

    /// Notes work on the page (a press, a key on the canvas).
    pub fn note_interaction(&mut self) {
        self.interacted = true;
    }

    /// Logical points per nanometre at the current zoom (the UI scale's points: `zoom × 96 / ui_scale` per inch).
    pub fn points_per_nm(&self) -> f64 {
        self.zoom * POINTS_PER_INCH / NM_PER_INCH / self.ui_scale
    }

    /// The sheet rectangle the pane shows, `[x0, y0, x1, y1]` in nm (may extend beyond the sheet).
    pub fn view_nm(&self) -> [i64; 4] {
        let k = self.points_per_nm();
        let (hw, hh) = (self.pane.0 / 2.0 / k, self.pane.1 / 2.0 / k);
        let (cx, cy) = (self.centre.0 as f64, self.centre.1 as f64);
        [
            (cx - hw).round() as i64,
            (cy - hh).round() as i64,
            (cx + hw).round() as i64,
            (cy + hh).round() as i64,
        ]
    }

    fn clamp_centre(&mut self) {
        let (w, h) = self.page.sheet;
        self.centre = (self.centre.0.clamp(0, w.max(0)), self.centre.1.clamp(0, h.max(0)));
    }

    /// Fits the sheet into the pane with [`FIT_MARGIN_PT`] on each side, centred (Fit page); the view is no longer a
    /// page's first view.
    pub fn fit(&mut self) {
        self.first = false;
        self.fit_page();
    }

    /// Fit page now and again on the next resize (a workspace that changes the pane's size, M3 review): the view is
    /// fitted, and no longer a page's first view.
    pub fn fit_again(&mut self) {
        self.fitted = true;
        self.interacted = false;
        self.fit();
    }

    /// Whether the view is a page's first view, untouched: fit-width where that is larger than Fit page,
    /// which fits again as one on a new pane.
    pub fn is_first_view(&self) -> bool {
        self.first && self.fitted
    }

    /// Shows the sheet rectangle `r` (`[x0, y0, x1, y1]`) whole in the pane, centred, and keeps it so while the pane
    /// changes (a card opened in the dock below the canvas takes its room); the view it replaces comes back with
    /// [`CanvasModel::release_region`]. A zoom or a pan leaves the region, as it leaves a fitted view.
    pub fn show_region(&mut self, r: [i64; 4]) {
        let before = match self.region.take() {
            Some((_, v)) => v,
            None => self.viewport(),
        };
        self.region = Some((r, before));
        self.fit_region();
    }

    /// The view [`CanvasModel::show_region`] replaced, back; nothing without a region.
    pub fn release_region(&mut self) {
        if let Some((_, v)) = self.region.take() {
            self.set_viewport(&v);
        }
    }

    /// The region shown while a card is open.
    pub fn region(&self) -> Option<[i64; 4]> {
        self.region.map(|(r, _)| r)
    }

    /// The region whole in the pane with [`FIT_MARGIN_PT`] on each side, centred; fitted, so a new pane fits it again.
    fn fit_region(&mut self) {
        let Some(([x0, y0, x1, y1], _)) = self.region else {
            return;
        };
        let pt = POINTS_PER_INCH / NM_PER_INCH / self.ui_scale;
        let (rw, rh) = ((x1 - x0).max(1) as f64 * pt, (y1 - y0).max(1) as f64 * pt);
        let z = ((self.pane.0 - 2.0 * FIT_MARGIN_PT) / rw).min((self.pane.1 - 2.0 * FIT_MARGIN_PT) / rh);
        self.zoom = clamp_zoom(if z.is_finite() && z > 0.0 { z } else { ZOOM_MIN });
        self.centre = (x0 + (x1 - x0) / 2, y0 + (y1 - y0) / 2);
        self.clamp_centre();
        self.fitted = true;
        self.update_hover();
    }

    /// Fits the view again as it was fitted: the region a card shows, a page's first view as
    /// [`CanvasModel::first_view`], else Fit page.
    fn refit(&mut self) {
        if self.region.is_some() {
            self.fit_region();
            return;
        }
        if self.first {
            self.first_view();
        } else {
            self.fit_page();
        }
    }

    /// A page's first view: fit-width when that is clearly larger than Fit page (by more than
    /// [`FIRST_VIEW_GAIN`]), the top of the sheet [`FIT_MARGIN_PT`] below the pane's top and its middle at the
    /// pane's middle; else Fit page, which shows the whole sheet with its title block (a few per cent of size is
    /// not worth a cut-off foot). Fit page stays one key away (`view.fit_page`).
    fn first_view(&mut self) {
        self.fit_page();
        let (w, _) = self.page.sheet;
        let pt = POINTS_PER_INCH / NM_PER_INCH / self.ui_scale;
        let zx = (self.pane.0 - 2.0 * FIT_MARGIN_PT) / (w as f64 * pt);
        if !zx.is_finite() || clamp_zoom(zx) <= self.zoom * FIRST_VIEW_GAIN {
            return;
        }
        self.zoom = clamp_zoom(zx);
        let down = ((self.pane.1 / 2.0 - FIT_MARGIN_PT) / self.points_per_nm()).trunc() as i64;
        self.centre = (w / 2, down.max(0));
        self.clamp_centre();
        self.update_hover();
    }

    /// Fit page: the sheet whole in the pane, centred.
    fn fit_page(&mut self) {
        let (w, h) = self.page.sheet;
        let pt = POINTS_PER_INCH / NM_PER_INCH / self.ui_scale;
        let (sw, sh) = (w as f64 * pt, h as f64 * pt);
        let zx = (self.pane.0 - 2.0 * FIT_MARGIN_PT) / sw;
        let zy = (self.pane.1 - 2.0 * FIT_MARGIN_PT) / sh;
        let z = zx.min(zy);
        self.zoom = clamp_zoom(if z.is_finite() && z > 0.0 { z } else { ZOOM_MIN });
        self.centre = (w / 2, h / 2);
        self.fitted = true;
        self.interacted = false;
        self.update_hover();
    }

    /// Sets the zoom to `zoom` (clamped) about the sheet point `anchor`.
    pub fn zoom_about(&mut self, zoom: f64, anchor: (i64, i64)) {
        let new = clamp_zoom(zoom);
        let ratio = self.zoom / new;
        let axis = |a: i64, c: i64| -> i64 {
            let v = a as f64 - (a - c) as f64 * ratio;
            // `as` truncates toward zero and saturates.
            v.trunc() as i64
        };
        self.centre = (axis(anchor.0, self.centre.0), axis(anchor.1, self.centre.1));
        self.zoom = new;
        self.clamp_centre();
        self.fitted = false;
        self.update_hover();
    }

    /// One ladder step in about the pane's centre.
    pub fn zoom_in(&mut self) {
        self.zoom_about(zoom_in_step(self.zoom), self.centre);
    }

    /// One ladder step out about the pane's centre.
    pub fn zoom_out(&mut self) {
        self.zoom_about(zoom_out_step(self.zoom), self.centre);
    }

    /// Moves the content by `(dx, dy)` logical points (the centre moves the other way).
    pub fn pan_points(&mut self, dx: f64, dy: f64) {
        let k = self.points_per_nm();
        let step = |d: f64| -> i64 { (-d / k).trunc() as i64 };
        self.centre = (
            self.centre.0.saturating_add(step(dx)),
            self.centre.1.saturating_add(step(dy)),
        );
        self.clamp_centre();
        self.fitted = false;
        self.update_hover();
    }

    /// A new pane size or pixel density: the centre and the zoom stay, unless the view is still fitted.
    pub fn resize(&mut self, pane: (f64, f64), ppp: f64) {
        self.pane = pane;
        self.ppp = ppp;
        if self.fitted {
            self.refit();
        } else {
            self.update_hover();
        }
    }

    /// A new size of a pane already laid out (a dock opened, closed or dragged, the rail collapsed, the window
    /// resized), its top-left corner `moved` by so many logical points in the window. A view that is fitted and
    /// untouched (no zoom or pan since the last fit) fits the new pane again, so the whole page stays in view with a
    /// dock open; a view the user zoomed or panned keeps its zoom and every page point at its place in the window, so
    /// the side that comes or goes shows more or less of the page and nothing on it moves (16a §5.7).
    ///
    /// Once the page has been worked on ([`CanvasModel::is_interacted`]: a press, a cursor step or an edit) a
    /// fitted view keeps its zoom and its place too: a dock toggled or dragged mid-work never zooms the page under the
    /// user. A card's region still fits its pane.
    pub fn relayout(&mut self, pane: (f64, f64), ppp: f64, moved: (f64, f64)) {
        if pane == self.pane && ppp == self.ppp && moved == (0.0, 0.0) {
            return;
        }
        // The pane's centre moves in the window by the corner's move and half the growth: the centre's sheet point
        // moves as far, so every other point stays where it was.
        let shift = (
            moved.0 + (pane.0 - self.pane.0) / 2.0,
            moved.1 + (pane.1 - self.pane.1) / 2.0,
        );
        self.pane = pane;
        self.ppp = ppp;
        if self.region.is_some() || (self.fitted && !self.interacted) {
            self.refit();
            return;
        }
        let k = self.points_per_nm();
        let step = |d: f64| -> i64 { (d / k).trunc() as i64 };
        self.centre = (
            self.centre.0.saturating_add(step(shift.0)),
            self.centre.1.saturating_add(step(shift.1)),
        );
        self.clamp_centre();
        self.update_hover();
    }

    /// Brings the sheet rectangle from `min` to `max` into view. Nothing changes while the pane shows it whole;
    /// else it is centred, at the current zoom where it fits the pane with [`FIT_MARGIN_PT`] around it, zoomed out to
    /// fit where it does not. The view is then the user's own: a later pane size keeps it.
    pub fn show_rect(&mut self, min: (i64, i64), max: (i64, i64)) {
        let [x0, y0, x1, y1] = self.view_nm();
        if min.0 >= x0 && min.1 >= y0 && max.0 <= x1 && max.1 <= y1 {
            return;
        }
        let pt = self.points_per_nm() / self.zoom;
        let fit = |pane: f64, side: i64| (pane - 2.0 * FIT_MARGIN_PT) / (side.max(1) as f64 * pt);
        let whole = fit(self.pane.0, max.0 - min.0).min(fit(self.pane.1, max.1 - min.1));
        if whole.is_finite() && whole > 0.0 && whole < self.zoom {
            self.zoom = clamp_zoom(whole);
        }
        self.centre = (min.0 / 2 + max.0 / 2, min.1 / 2 + max.1 / 2);
        self.clamp_centre();
        self.fitted = false;
        self.update_hover();
    }

    /// The pointer is at sheet point `p` (`None`: it left the pane).
    pub fn set_pointer(&mut self, p: Option<(i64, i64)>) {
        self.pointer = p;
        self.update_hover();
    }

    /// New content of the same page (an edit): the view stays, clamped to the new sheet.
    pub fn replace_page(&mut self, page: Arc<CanvasPage>) {
        self.page = page;
        self.interacted = true;
        self.clamp_centre();
        self.update_hover();
    }

    /// Recomputes the hover pick (see the module documentation) and the hovered link.
    fn update_hover(&mut self) {
        self.hover = self.pointer_entity();
        self.hover_link = self.pointer.and_then(|p| self.link_at(p));
    }

    /// The hover's pick at the pointer, found now ([`CanvasModel::hover`] is cleared by a press while the pointer
    /// stands still): the first of [`CanvasModel::pointer_stack`], what a click there picks, so a wire answers only
    /// near its own line, never over the box around its ends; with its rectangle that holds the pointer, else its
    /// first.
    pub fn pointer_entity(&self) -> Option<(EntityRef, Rect)> {
        let e = *self.pointer_stack().first()?;
        let rects: Vec<(EntityRef, Rect)> = self
            .page
            .entities
            .iter()
            .filter(|(x, _)| *x == e)
            .copied()
            .collect();
        pick(&rects, self.pointer, HOVER_SLOP_PT / self.points_per_nm()).or_else(|| rects.first().copied())
    }

    /// Every entity a press at the pointer can pick, in the Select tool's pick order ([`crate::tools::pick_stack`]),
    /// found now: a press or a release clears the hover while the pointer stands still, and a right click right after
    /// a click acts on what is under it (a selected symbol's right click must not give the
    /// page's menu). Empty while the pointer is outside the pane.
    pub fn pointer_stack(&self) -> Vec<EntityRef> {
        self.pointer
            .map(|p| {
                crate::tools::pick_stack(
                    &self.page,
                    &self.page.snapper,
                    p,
                    HOVER_SLOP_PT / self.points_per_nm(),
                )
            })
            .unwrap_or_default()
    }

    // -------------------------------------------------------------------------------------------------------------
    // Links, the grid cursor and the view of a jump

    /// The link whose rectangle, inflated by [`HOVER_SLOP_PT`] at the current zoom, contains `p`: the smallest area
    /// wins, ties to the later in paint order. An index into the page's links.
    pub fn link_at(&self, p: (i64, i64)) -> Option<usize> {
        crate::tools::link_at(&self.page.links, p, self.points_per_nm())
    }

    /// The connection point at the grid cursor: the nearest within [`HOVER_SLOP_PT`] at the current zoom.
    pub fn cursor_cp(&self) -> Option<&PageCp> {
        let at = self.cursor?;
        self.page
            .cp_near(at, HOVER_SLOP_PT / self.points_per_nm())
            .and_then(|i| self.page.cps.get(i))
    }

    /// The connection point under the pointer: the nearest within [`HOVER_SLOP_PT`] at the current zoom, as
    /// [`CanvasModel::cursor_cp`] finds it at the grid cursor (the window's CP tooltip names its label).
    pub fn hovered_cp(&self) -> Option<&PageCp> {
        let at = self.pointer?;
        self.page
            .cp_near(at, HOVER_SLOP_PT / self.points_per_nm())
            .and_then(|i| self.page.cps.get(i))
    }

    /// The tooltip of the connection point under the pointer (doc 16a §7.2):
    /// [`cp_tip`] of [`CanvasModel::hovered_cp`].
    pub fn hovered_cp_tip(&self) -> Option<String> {
        self.hovered_cp().map(|cp| cp_tip(&self.page, cp))
    }

    /// The hover text of the fluid line under the pointer (NFR-A11Y-03): its line kind in words,
    /// as the property grid's header names it ("Pilot line"; "Screwed in: -201X2 in port 3 of -201K1"); `None` over anything else, an electrical wire included.
    pub fn hovered_line_tip(&self) -> Option<String> {
        let (entity, _) = self.hover?;
        let c = self.page.tables.connections.iter().find(|c| c.id == entity.0)?;
        // A wire without a route says what its thin dashed line means and what to do.
        if !c.stored_route {
            return Some(crate::strings::text(crate::key!("tip-wire-unrouted")).to_owned());
        }
        if let Some((title, place)) = &c.screwed_in {
            let render = crate::strings::render;
            return Some(format!("{}: {}", render(title), render(place)));
        }
        let kind = c.line_kind.as_deref()?;
        let words = crate::strings::field_choice_text("connection", "line_kind", kind);
        Some(crate::strings::format(crate::key!("props-fluid-line"), &[&words]))
    }

    /// The link under the pointer.
    pub fn hovered_link(&self) -> Option<&PageLink> {
        self.hover_link.and_then(|i| self.page.links.get(i))
    }

    /// The link at the grid cursor.
    pub fn cursor_link(&self) -> Option<&PageLink> {
        self.cursor
            .and_then(|p| self.link_at(p))
            .and_then(|i| self.page.links.get(i))
    }

    /// The entity at the grid cursor (the hover pick at the cursor point).
    pub fn cursor_entity(&self) -> Option<(EntityRef, Rect)> {
        pick(
            &self.page.entities,
            self.cursor,
            HOVER_SLOP_PT / self.points_per_nm(),
        )
    }

    /// The keyboard grid cursor (a sheet point), when shown.
    pub fn cursor(&self) -> Option<(i64, i64)> {
        self.cursor
    }

    /// The page's grid points on the sheet.
    pub fn grid_map(&self) -> GridMap {
        GridMap::of(self.page.grid.as_ref())
    }

    /// Shows the cursor at `p` exactly (`None` hides it); the view then pans to keep it inside
    /// ([`CanvasModel::auto_pan`]).
    pub fn put_cursor(&mut self, p: Option<(i64, i64)>) {
        self.cursor = p;
        if p.is_some() {
            self.auto_pan();
        }
    }

    /// Shows the cursor at the grid point nearest to `p`.
    pub fn place_cursor(&mut self, p: (i64, i64)) {
        let at = self.grid_map().nearest(p, self.page.sheet);
        self.put_cursor(Some(at));
    }

    /// One grid step in the direction `(dx, dy)` (each −1, 0 or 1): without a cursor, the grid point nearest to the
    /// view centre; else the cursor snaps to its nearest grid point and moves one step, an axis whose step would
    /// leave the sheet staying.
    pub fn cursor_step(&mut self, dx: i64, dy: i64) {
        let Some(at) = self.cursor else {
            self.place_cursor(self.centre);
            return;
        };
        let g = self.grid_map();
        let sheet = self.page.sheet;
        let (x, y) = g.nearest(at, sheet);
        let step = |v: i64, d: i64, axis: usize, extent: i64| {
            if d == 0 {
                return v;
            }
            let p = g.point(g.index(v, axis) + d, axis);
            if (0..=extent.max(0)).contains(&p) { p } else { v }
        };
        let next = (step(x, dx, 0, sheet.0), step(y, dy, 1, sheet.1));
        self.put_cursor(Some(next));
    }

    /// One cell in the direction `(dx, dy)` (the page's column width or row height on the sheet), then the nearest
    /// grid point; ten grid steps on a page without cells. Without a cursor, as [`CanvasModel::cursor_step`].
    pub fn cursor_cell_step(&mut self, dx: i64, dy: i64) {
        let Some(at) = self.cursor else {
            self.place_cursor(self.centre);
            return;
        };
        match self.page.cells.as_ref().map(PageCells::pitch_nm) {
            Some((pw, ph)) => {
                let (w, h) = self.page.sheet;
                let p = (
                    at.0.saturating_add(dx * pw).clamp(0, w.max(0)),
                    at.1.saturating_add(dy * ph).clamp(0, h.max(0)),
                );
                self.place_cursor(p);
            }
            None => {
                for _ in 0..CELL_STEP_FALLBACK {
                    self.cursor_step(dx, dy);
                }
            }
        }
    }

    /// Pans the view by the least amount that brings the cursor's screen point inside the pane inset by
    /// [`AUTO_PAN_INSET`] of each side; the zoom never changes.
    pub fn auto_pan(&mut self) {
        let Some((cx, cy)) = self.cursor else { return };
        let k = self.points_per_nm();
        if !(k.is_finite() && k > 0.0) {
            return;
        }
        let axis = |c: i64, centre: i64, pane: f64| -> i64 {
            let s = (c - centre) as f64 * k + pane / 2.0;
            let (lo, hi) = (pane * AUTO_PAN_INSET, pane * (1.0 - AUTO_PAN_INSET));
            let target = if s < lo {
                lo
            } else if s > hi {
                hi
            } else {
                return centre;
            };
            // The centre that puts the cursor at `target`, truncated toward the cursor so that it lands inside.
            c - ((target - pane / 2.0) / k).trunc() as i64
        };
        let next = (
            axis(cx, self.centre.0, self.pane.0),
            axis(cy, self.centre.1, self.pane.1),
        );
        if next != self.centre {
            self.centre = next;
            self.clamp_centre();
            self.fitted = false;
            self.update_hover();
        }
    }

    /// The zoom at which the page fits this pane ([`CanvasModel::fit`]), without changing the view.
    pub fn fit_zoom(&self) -> f64 {
        let mut probe = self.clone();
        probe.fit_page();
        probe.zoom
    }

    /// The view of a jump to the sheet point `p`: the zoom `max(previous, 2 × fit)` clamped, `p`
    /// at the centre (clamped to the sheet). The view (doc 16a §5.5) stays on the sheet: where
    /// centring `p` would show off-sheet space it stops at the sheet's edge and `p` stands off centre; along a side the
    /// sheet is smaller than the pane, the sheet is centred.
    pub fn jump_view(&mut self, p: (i64, i64), previous_zoom: f64) {
        self.zoom = clamp_zoom(previous_zoom.max(2.0 * self.fit_zoom()));
        self.centre = p;
        self.clamp_centre();
        let k = self.points_per_nm();
        let on_sheet = |c: i64, side: i64, pane: f64| {
            let half = (pane / 2.0 / k).round() as i64;
            if 2 * half >= side {
                side / 2
            } else {
                c.clamp(half, side - half)
            }
        };
        let (w, h) = self.page.sheet;
        self.centre = (
            on_sheet(self.centre.0, w.max(0), self.pane.0),
            on_sheet(self.centre.1, h.max(0), self.pane.1),
        );
        self.fitted = false;
        self.update_hover();
    }

    /// Marks `p` as where a jump arrived, with a new serial.
    pub fn mark_arrival(&mut self, p: (i64, i64)) {
        let serial = ARRIVALS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.arrival = Some((p, serial));
    }

    /// The view as a tab remembers it.
    pub fn viewport(&self) -> Viewport {
        Viewport {
            centre: self.centre,
            zoom: self.zoom,
            fitted: self.fitted,
            first: self.first,
        }
    }

    /// Restores a remembered view exactly; a fitted one fits this pane again, a first view as one.
    pub fn set_viewport(&mut self, v: &Viewport) {
        self.first = v.first;
        if v.fitted {
            self.refit();
            return;
        }
        self.zoom = clamp_zoom(v.zoom);
        self.centre = v.centre;
        self.clamp_centre();
        self.fitted = false;
        self.update_hover();
    }
}

/// The hover pick: of `entities`, those whose rectangle inflated by `slop` nm contains `pointer`; the smallest
/// area wins, ties to the later in paint order.
pub fn pick(
    entities: &[(EntityRef, Rect)],
    pointer: Option<(i64, i64)>,
    slop: f64,
) -> Option<(EntityRef, Rect)> {
    let (px, py) = pointer?;
    let slop = if slop.is_finite() { slop.max(0.0) } else { 0.0 };
    let mut best: Option<(i128, EntityRef, Rect)> = None;
    for &(id, r) in entities {
        let (a, b) = (r.min(), r.max());
        let inside =
            |p: i64, lo: Nm, hi: Nm| p as f64 >= lo.0 as f64 - slop && p as f64 <= hi.0 as f64 + slop;
        if !(inside(px, a.x, b.x) && inside(py, a.y, b.y)) {
            continue;
        }
        let area = i128::from(b.x.0 - a.x.0) * i128::from(b.y.0 - a.y.0);
        if best.is_none_or(|(best_area, _, _)| area <= best_area) {
            best = Some((area, id, r));
        }
    }
    best.map(|(_, id, r)| (id, r))
}

/// Every entity of `entities` whose rectangle inflated by `slop` nm contains `pointer`, once each, in the order of
/// [`pick`]: the smallest area first, ties to the later in paint order (an entity with several rectangles takes the
/// place of its best one). The first is [`pick`]'s.
pub fn rect_hits(entities: &[(EntityRef, Rect)], pointer: (i64, i64), slop: f64) -> Vec<EntityRef> {
    let (px, py) = pointer;
    let slop = if slop.is_finite() { slop.max(0.0) } else { 0.0 };
    let mut hits: Vec<(i128, std::cmp::Reverse<usize>, EntityRef)> = Vec::new();
    for (i, &(id, r)) in entities.iter().enumerate() {
        let (a, b) = (r.min(), r.max());
        let inside =
            |p: i64, lo: Nm, hi: Nm| p as f64 >= lo.0 as f64 - slop && p as f64 <= hi.0 as f64 + slop;
        if inside(px, a.x, b.x) && inside(py, a.y, b.y) {
            let area = i128::from(b.x.0 - a.x.0) * i128::from(b.y.0 - a.y.0);
            hits.push((area, std::cmp::Reverse(i), id));
        }
    }
    hits.sort();
    let mut out: Vec<EntityRef> = Vec::with_capacity(hits.len());
    for (_, _, e) in hits {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// The centre of a rectangle (toward zero).
pub fn rect_centre(r: Rect) -> (i64, i64) {
    let (a, b) = (r.min(), r.max());
    (a.x.0 + (b.x.0 - a.x.0) / 2, a.y.0 + (b.y.0 - a.y.0) / 2)
}

/// A sheet point from millimetres (rounded to whole nm); `None` for a value that is not finite or out of range.
pub fn nm_of_mm(mm: f64) -> Option<i64> {
    let nm = (mm * 1e6).round();
    (nm.is_finite() && nm.abs() < 9.0e15).then_some(nm as i64)
}

/// `nm` as millimetres with three decimals (micrometres, halves away from zero): `255.000`, `-0.250`.
pub fn mm3(nm: i64) -> String {
    let um = (i128::from(nm).abs() + 500) / 1000;
    let sign = if nm < 0 && um > 0 { "-" } else { "" };
    format!("{sign}{}.{:03}", um / 1000, um % 1000)
}

/// `nm` as millimetres with one decimal (tenths, halves away from zero): `255.0`, `172.5`.
pub fn mm1(nm: i64) -> String {
    let tenths = (i128::from(nm).abs() + 50_000) / 100_000;
    let sign = if nm < 0 && tenths > 0 { "-" } else { "" };
    format!("{sign}{}.{}", tenths / 10, tenths % 10)
}

/// The zoom as the status bar shows it: an integer at 10 % and above, one decimal below (`156`, `6.3`).
pub fn zoom_percent_text(zoom: f64) -> String {
    let percent = zoom * 100.0;
    if percent >= 10.0 {
        format!("{}", percent.round())
    } else {
        format!("{:.1}", round_tenth(percent))
    }
}

/// The grid as the status bar shows it: [`GridLabel::Qet10`] for the grid `7_937_500/3` nm, otherwise the pitch in mm with
/// at most three decimals (`4`, `2.5`, `0.265`).
pub fn grid_label(grid: &PageGrid) -> GridLabel {
    let qet = ew_units::Grid::QET_10PX;
    if (u64::try_from(grid.num_nm), u64::try_from(grid.den)) == (Ok(qet.num()), Ok(qet.den())) {
        return GridLabel::Qet10;
    }
    let den = i128::from(grid.den.max(1));
    let um = (i128::from(grid.num_nm) + den * 500) / (den * 1000);
    let mut text = format!("{}.{:03}", um / 1000, um % 1000);
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    GridLabel::Mm(text)
}

/// The two forms of the grid label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum GridLabel {
    /// QElectroTech's 10 px grid.
    Qet10,
    /// A pitch in millimetres (the number only).
    Mm(String),
}

/// A connection point's tooltip (doc 16a §7.2): its printed label, the name of the symbol of the representation that
/// draws it as Parts shows it ("Miniature circuit breaker, 1 pole and neutral"), its potential's derived name and what a
/// port takes ("port thread G1/4"), joined by ` · `; a part the page tables do not know, or a symbol without a name, is left out
/// (`-X1:1/a · Feed-through terminal · L`).
pub fn cp_tip(page: &CanvasPage, cp: &PageCp) -> String {
    let row = page.tables.cps.iter().find(|t| t.id == cp.id);
    let kind = row
        .and_then(|t| page.tables.reps.iter().find(|r| r.id == t.rep))
        .and_then(|r| r.symbol_name.as_ref())
        .map(crate::strings::render)
        .filter(|k| !k.is_empty());
    let potential = row
        .and_then(|t| t.potential.as_ref())
        .map(|p| p.name.clone())
        .filter(|p| !p.is_empty());
    let mut parts = vec![cp.label.clone()];
    parts.extend(kind);
    parts.extend(potential);
    parts.extend(cp.size.as_ref().map(crate::strings::render));
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ew_units::Pt2;

    fn pt(x: i64, y: i64) -> Pt2 {
        Pt2::new(Nm(x), Nm(y))
    }

    const A4: (i64, i64) = (297_000_000, 210_000_000);

    fn page(entities: Vec<(EntityRef, Rect)>) -> Arc<CanvasPage> {
        Arc::new(CanvasPage {
            session: 0,
            rev: 1,
            folio: "103".into(),
            title: "Test".into(),
            sheet: A4,
            list: Arc::new(DisplayList::new()),
            entities,
            grid: None,
            links: Vec::new(),
            cells: None,
            cps: Vec::new(),
            snapper: Snapper::default(),
            tables: Arc::new(empty_tables("103")),
            panel: None,
            draft: Arc::default(),
            texts: Arc::default(),
            frame: None,
        })
    }

    /// An A4 page in the headless pane at Fit page (its first view is fit-width).
    fn model() -> CanvasModel {
        let mut m = CanvasModel::new(page(Vec::new()), HEADLESS_PANE, 1.0);
        m.fit();
        m
    }

    /// A page's first view is the whole sheet where a fit to the width would gain little (the title block stays in
    /// view), and fit-width where that is clearly larger, the top of the sheet 16 points below the pane's top; it
    /// fits again so on a new pane until Fit page, which stays one key away.
    #[test]
    fn a_pages_first_view_is_the_whole_sheet_unless_the_width_gains_much() {
        // A4 in 1200 × 800 points: fit-width 1.0405 is under 15 % more than Fit page 0.9676: the whole sheet.
        let mut m = CanvasModel::new(page(Vec::new()), HEADLESS_PANE, 1.0);
        assert!(
            (m.zoom() - 768.0 / (210.0 / 25.4 * 96.0)).abs() < 1e-12,
            "{}",
            m.zoom()
        );
        assert!(m.is_fitted() && m.is_first_view());
        assert_eq!(m.centre(), (148_500_000, 105_000_000));
        // A wide, low pane: fit-width (1600 − 32) / 1122.5 = 1.397 is far more: the width, the sheet's top in view.
        m.relayout((1600.0, 800.0), 1.0, (0.0, 0.0));
        assert!((m.zoom() - (1600.0 - 32.0) / (297.0 / 25.4 * 96.0)).abs() < 1e-12);
        let k = m.points_per_nm();
        let top = 400.0 - m.centre().1 as f64 * k;
        assert!(
            (top - 16.0).abs() < 0.01,
            "the sheet's top {top} points below the pane's"
        );
        assert_eq!(m.centre().0, 148_500_000);
        // Fit page, one key away, and from then on.
        m.fit();
        assert!((m.zoom() - 768.0 / (210.0 / 25.4 * 96.0)).abs() < 1e-12);
        assert!(m.is_fitted() && !m.is_first_view());
        m.relayout(HEADLESS_PANE, 1.0, (0.0, 0.0));
        assert!((m.zoom() - 768.0 / (210.0 / 25.4 * 96.0)).abs() < 1e-12);
        // A pane where Fit page is fit-width already: the first view is Fit page.
        let tall = CanvasModel::new(page(Vec::new()), (800.0, 1200.0), 1.0);
        assert_eq!(tall.centre(), (148_500_000, 105_000_000));
    }

    /// A fitted view refits to a dock opening only while the page is untouched: once pressed on or edited, a dock
    /// toggle keeps the zoom and the centre (no auto-zoom mid-work); a card's region still fits its pane.
    #[test]
    fn a_dock_toggle_keeps_the_view_of_a_page_worked_on() {
        let mut m = model();
        assert!(m.is_fitted() && !m.is_interacted());
        let fitted = m.zoom();
        // Untouched: the dock takes 300 points and the page fits the smaller pane.
        m.relayout((HEADLESS_PANE.0, HEADLESS_PANE.1 - 300.0), 1.0, (0.0, 0.0));
        assert!(m.zoom() < fitted);
        m.relayout(HEADLESS_PANE, 1.0, (0.0, 0.0));
        assert!((m.zoom() - fitted).abs() < 1e-12);
        // Pressed on: the dock opening keeps the zoom, and the top-left corner's sheet point stays.
        m.note_interaction();
        let corner = m.view_nm();
        m.relayout((HEADLESS_PANE.0, HEADLESS_PANE.1 - 300.0), 1.0, (0.0, 0.0));
        assert!((m.zoom() - fitted).abs() < 1e-12, "{} vs {fitted}", m.zoom());
        assert!((m.view_nm()[0] - corner[0]).abs() <= 1 && (m.view_nm()[1] - corner[1]).abs() <= 1);
        // An edit of the page counts as work too.
        let mut e = model();
        e.replace_page(page(Vec::new()));
        e.relayout((HEADLESS_PANE.0, HEADLESS_PANE.1 - 300.0), 1.0, (0.0, 0.0));
        assert!((e.zoom() - fitted).abs() < 1e-12);
        // A card's region keeps fitting its pane.
        m.show_region([0, 0, 100_000_000, 100_000_000]);
        let z = m.zoom();
        m.relayout(HEADLESS_PANE, 1.0, (0.0, 0.0));
        assert!(m.zoom() > z);
    }

    #[test]
    fn the_ladder_runs_from_6_25_to_4525_5_per_cent_with_the_clamp_ends() {
        let l = zoom_ladder();
        assert_eq!(l[0], 0.0625);
        assert_eq!(l[8], 1.0);
        assert_eq!(l[9], std::f64::consts::SQRT_2);
        assert_eq!(l[10], 2.0);
        assert!((l[19] - 45.254_833_995_939_04).abs() < 1e-12);
        assert!(l.windows(2).all(|w| w[0] < w[1]));
        // Consecutive steps are √2 apart.
        for w in l.windows(2) {
            assert!((w[1] / w[0] - std::f64::consts::SQRT_2).abs() < 1e-12);
        }
        assert_eq!(zoom_in_step(45.254_833_995_939_04), ZOOM_MAX);
        assert_eq!(zoom_in_step(ZOOM_MAX), ZOOM_MAX);
        assert_eq!(zoom_out_step(0.0625), ZOOM_MIN);
        assert_eq!(zoom_out_step(ZOOM_MIN), ZOOM_MIN);
        assert_eq!(zoom_in_step(1.0), std::f64::consts::SQRT_2);
        assert_eq!(
            zoom_in_step(1.0 + 1e-12),
            std::f64::consts::SQRT_2,
            "on the ladder within 1e-9"
        );
        assert_eq!(clamp_zoom(100.0), ZOOM_MAX);
        assert_eq!(clamp_zoom(0.0), ZOOM_MIN);
        assert_eq!(clamp_zoom(f64::NAN), 1.0);
    }

    #[test]
    fn zoom_steps_from_an_off_ladder_fit() {
        let mut m = model();
        // A4 in 1200 × 800 points: (800 − 32) / (210 mm in points = 793.7) = 0.9676.
        let fit = m.zoom();
        assert!((fit - 768.0 / (210.0 / 25.4 * 96.0)).abs() < 1e-12, "{fit}");
        assert_eq!(m.centre(), (148_500_000, 105_000_000));
        m.zoom_in();
        assert_eq!(m.zoom(), 1.0, "the smallest ladder value above the fit");
        m.fit();
        m.zoom_out();
        assert_eq!(m.zoom(), std::f64::consts::FRAC_1_SQRT_2);
    }

    #[test]
    fn fit_page_leaves_16_points_on_the_tighter_side() {
        let mut m = CanvasModel::new(page(Vec::new()), (2000.0, 600.0), 2.0);
        m.fit();
        let k = m.points_per_nm();
        let height_pt = 210_000_000.0 * k;
        assert!((height_pt - (600.0 - 32.0)).abs() < 1e-6, "{height_pt}");
        assert!(297_000_000.0 * k < 2000.0 - 32.0);
        // Odd sheet sizes centre toward zero.
        let odd = Arc::new(CanvasPage {
            sheet: (101, 51),
            ..CanvasPage::new(1, "1", "t", (101, 51), Arc::new(DisplayList::new()), None)
        });
        assert_eq!(CanvasModel::new(odd, HEADLESS_PANE, 1.0).centre(), (50, 25));
    }

    #[test]
    fn the_anchor_keeps_its_screen_position_within_one_nanometre() {
        let mut m = model();
        m.zoom_about(4.0, (148_500_000, 105_000_000));
        let anchor = (150_123_457, 101_987_653);
        let screen = |m: &CanvasModel| {
            let k = m.points_per_nm();
            (
                (anchor.0 - m.centre().0) as f64 * k,
                (anchor.1 - m.centre().1) as f64 * k,
            )
        };
        for z in [5.656_854_249_492_381, 8.0, 3.3, 2.0, 1.0, 4.4] {
            let before = screen(&m);
            m.zoom_about(z, anchor);
            let after = screen(&m);
            let nm_x = (after.0 - before.0).abs() / m.points_per_nm();
            let nm_y = (after.1 - before.1).abs() / m.points_per_nm();
            assert!(nm_x <= 1.0 + 1e-6 && nm_y <= 1.0 + 1e-6, "{z}: {nm_x} {nm_y}");
        }
    }

    #[test]
    fn pan_moves_the_content_and_is_clamped_to_the_sheet() {
        let mut m = model();
        m.zoom_about(1.0, m.centre());
        let k = m.points_per_nm();
        m.pan_points(100.0, -50.0);
        assert_eq!(m.centre().0, 148_500_000 - (100.0 / k).trunc() as i64);
        assert_eq!(m.centre().1, 105_000_000 + (50.0 / k).trunc() as i64);
        m.pan_points(-1e9, -1e9);
        assert_eq!(m.centre(), A4, "clamped to the sheet's far corner");
        m.pan_points(1e9, 1e9);
        assert_eq!(m.centre(), (0, 0));
        assert!(!m.is_fitted());
    }

    #[test]
    fn resize_and_ppp_keep_centre_and_zoom_once_the_user_moved() {
        let mut m = model();
        // Still fitted: a resize (the window's first layout) fits again.
        m.resize((600.0, 400.0), 1.0);
        assert!(m.is_fitted());
        assert!((m.zoom() - 368.0 / (210.0 / 25.4 * 96.0)).abs() < 1e-12);
        m.zoom_about(2.0, (100_000_000, 80_000_000));
        let (c, z) = (m.centre(), m.zoom());
        m.resize((1500.0, 900.0), 1.0);
        assert_eq!((m.centre(), m.zoom()), (c, z));
        m.resize((1500.0, 900.0), 2.0);
        assert_eq!((m.centre(), m.zoom()), (c, z), "the zoom is in paper units");
        assert_eq!(m.ppp(), 2.0);
    }

    /// An entity with a UUID made of `n` (parsed: the crate names no UUID type).
    fn entity(n: u8) -> EntityRef {
        EntityRef(std::str::FromStr::from_str(&format!("00000000-0000-0000-0000-0000000000{n:02x}")).unwrap())
    }

    fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
        Rect::from_points(pt(x0, y0), pt(x1, y1))
    }

    #[test]
    fn hover_picks_the_smallest_rectangle_and_the_later_on_a_tie() {
        let (a, b, c, d) = (entity(1), entity(2), entity(3), entity(4));
        let entities = vec![
            (a, rect(0, 0, 100_000_000, 100_000_000)),
            (b, rect(10_000_000, 10_000_000, 20_000_000, 20_000_000)),
            (c, rect(12_000_000, 12_000_000, 22_000_000, 22_000_000)),
            (d, rect(200_000_000, 0, 210_000_000, 10_000_000)),
        ];
        let mut m = CanvasModel::new(page(entities.clone()), HEADLESS_PANE, 1.0);
        m.zoom_about(1.0, m.centre());
        m.set_pointer(Some((5_000_000, 5_000_000)));
        assert_eq!(m.hover().map(|h| h.0), Some(a));
        // b and c have equal areas and both contain the point: the later wins.
        m.set_pointer(Some((15_000_000, 15_000_000)));
        assert_eq!(m.hover().map(|h| h.0), Some(c));
        // 4 points at 100 % is 1.058 mm: just left of d still hovers it, further off does not.
        m.set_pointer(Some((199_000_000, 5_000_000)));
        assert_eq!(m.hover().map(|h| h.0), Some(d));
        m.set_pointer(Some((198_900_000, 5_000_000)));
        assert_eq!(m.hover(), None);
        // Zooming in shrinks the slop: the same point no longer hovers d.
        m.set_pointer(Some((199_000_000, 5_000_000)));
        m.zoom_about(4.0, m.centre());
        assert_eq!(m.hover(), None);
        m.set_pointer(None);
        assert_eq!(m.hover(), None);
    }

    #[test]
    fn formatting_of_the_numbers() {
        assert_eq!(mm3(255_000_000), "255.000");
        assert_eq!(mm3(-250_000), "-0.250");
        assert_eq!(mm3(1_499), "0.001");
        assert_eq!(mm3(1_500), "0.002");
        assert_eq!(mm1(172_450_000), "172.5");
        assert_eq!(mm1(255_000_000), "255.0");
        assert_eq!(mm1(-49_999), "0.0");
        assert_eq!(zoom_percent_text(1.5625), "156");
        assert_eq!(zoom_percent_text(0.1), "10");
        assert_eq!(zoom_percent_text(0.0625), "6.3");
        assert_eq!(zoom_percent_text(0.05), "5.0");
        assert_eq!(round_tenth(156.25), 156.3);
        assert_eq!(round_tenth(96.76), 96.8);
        let g = |num_nm, den| PageGrid {
            num_nm,
            den,
            sheet_scale_ppb: 1_000_000_000,
            sheet_offset_nm: (0, 0),
        };
        assert_eq!(grid_label(&g(7_937_500, 3)), GridLabel::Qet10);
        assert_eq!(grid_label(&g(4_000_000, 1)), GridLabel::Mm("4".into()));
        assert_eq!(grid_label(&g(2_500_000, 1)), GridLabel::Mm("2.5".into()));
        assert_eq!(grid_label(&g(793_750, 3)), GridLabel::Mm("0.265".into()));
        assert_eq!(nm_of_mm(255.0), Some(255_000_000));
        assert_eq!(nm_of_mm(f64::INFINITY), None);
        assert_eq!(CanvasBackend::Gpu("Vulkan".into()).label(), "GPU Vulkan");
        assert_eq!(CanvasBackend::default().label(), "CPU");
    }

    #[test]
    fn the_ui_scale_enlarges_the_chrome_and_never_the_page() {
        // A window at UI scale 1.5 on a monitor of scale factor 1: egui's points include the 1.5.
        let mut m = CanvasModel::new(page(Vec::new()), (800.0, 533.0), 1.5);
        m.set_ui_scale(1.5);
        m.zoom_about(1.0, m.centre());
        // 100 % is 96 dpi of paper whatever the UI scale.
        assert!((m.display_dpi() - 96.0).abs() < 1e-9);
        assert_eq!(m.native_ppp(), 1.0);
        assert_eq!(m.native_pane(), (1200.0, 799.5));
        // The page at 100 %: 297 mm is 1122.5 physical pixels, which is 748.3 of the window's points.
        let width_pt = 297_000_000.0 * m.points_per_nm();
        assert!((width_pt * 1.5 - 297.0 / 25.4 * 96.0).abs() < 1e-6, "{width_pt}");
        // A pan of 15 points moves the content by 15 points (22.5 pixels).
        let c = m.centre();
        m.pan_points(15.0, 0.0);
        let moved_pt = (c.0 - m.centre().0) as f64 * m.points_per_nm();
        assert!((moved_pt - 15.0).abs() < 1e-3, "{moved_pt}");
        // The fit leaves 16 points on the tighter side, as at scale 1.
        m.fit();
        let height_pt = 210_000_000.0 * m.points_per_nm();
        assert!((height_pt - (533.0 - 32.0)).abs() < 1e-6, "{height_pt}");
        // At UI scale 1 the model is unchanged.
        let one = model();
        assert_eq!((one.native_pane(), one.native_ppp()), (HEADLESS_PANE, 1.0));
        assert_eq!(one.display_dpi(), one.zoom() * 96.0);
    }

    #[test]
    fn view_rectangle_of_the_pane() {
        let mut m = model();
        m.zoom_about(1.0, (148_500_000, 105_000_000));
        // 1200 points at 100 % is 317.5 mm.
        assert_eq!(
            m.view_nm(),
            [
                148_500_000 - 158_750_000,
                105_000_000 - 105_833_333,
                148_500_000 + 158_750_000,
                105_000_000 + 105_833_333
            ]
        );
    }
}
