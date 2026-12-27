// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal drawn as its valve positions (doc 11 §3.2): what each cell of a slotted box holds
//! ([`terminal_cells`]), which device may take a cell ([`fits_terminal`]), and the geometry of the cells
//! ([`SlotFrame`]).
//!
//! The box (`BoxSpec.slots`) stands on the page grid: a supply end of [`END_STEPS`] grid steps on the left (where the
//! terminal's supply ports 1, 3 and 5 are drawn), then one cell of `pitch` per valve position, left to right, all
//! [`HEIGHT_STEPS`] high. A valve stands in its cell with its working ports 2 and 4 on the top edge, where a tube leaves
//! upwards; its ports 1, 3 and 5 end on the sub-base, a band along the bottom four steps high, which the scene draws
//! with the galleries through it ([`GALLERY_PORTS`], one row each, which join those ports in the model, doc 11 §5.2)
//! and the cell numbers under them.

use std::ops::Range;

use ew_ids::Id;
use ew_schema::{
    ContactKind, Device, FluidPortRole, FnDef, Page, Part, Primitive, Representation, SlotKind, SymbolDef,
};
use ew_units::{Grid, Nm, Pt2};

use crate::{Q, ValveSlot, ValveSlots};

/// The width of one cell, in grid steps: a 5/2 valve of the 12 mm module (39 mm with its solenoid and spring) with a
/// step to spare.
pub const CELL_STEPS: i64 = 11;
/// The width of the supply end, in grid steps: the supply plate's symbol (six steps).
pub const END_STEPS: i64 = 6;
/// The height of the box, in grid steps.
pub const HEIGHT_STEPS: i64 = 8;
/// The row of a valve's insertion point (its working ports), in grid steps below the top edge: on it.
const VALVE_TOP: i64 = 0;
/// The row of the sub-base's top edge, where a valve's ports 1, 3 and 5 end (a valve symbol is four steps high).
pub const BAND_TOP: i64 = 4;
/// The galleries the sub-base draws, one row each below its top edge (the first one step down): the supply 1 and the
/// exhausts 3 and 5.
pub const GALLERY_PORTS: [FluidPortRole; 3] = [
    FluidPortRole::Supply1,
    FluidPortRole::Exhaust3,
    FluidPortRole::Exhaust5,
];
/// The row of the supply plate's insertion point: its ports end on the bottom edge.
const SUPPLY_TOP: i64 = 3;
/// The amplitude of a break line's zigzag: an assembly overview's break mark's (doc 11 §5.5 step 5) and a valve
/// terminal's cut edge's (doc 11 §3.2, *A terminal over several pages*, rule 3), 1.5 mm.
pub const BREAK_ZIGZAG: Nm = Nm(1_500_000);

/// One cell of a slotted box: the module whose position it is (the terminal itself, or a sub-base), the position,
/// and what it holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ValveCell {
    /// The module the position belongs to.
    pub module: Id<Device>,
    /// The position, 1-based, on its module.
    pub position: u32,
    /// What it holds.
    pub slot: ValveSlot,
}

/// The cells of a valve terminal, left to right: the positions of the terminal itself, then those of each child
/// module in position order (`valve_slots` of each); empty for a device without valve positions.
pub fn terminal_cells(q: &Q, terminal: Id<Device>) -> Vec<ValveCell> {
    let mut modules = vec![terminal];
    modules.extend(crate::fluid::ordered_children(q, terminal));
    let mut out = Vec::new();
    for m in modules {
        let slots = q.get::<ValveSlots>(m);
        for (p, slot) in (1u32..).zip(slots.slots.iter()) {
            out.push(ValveCell {
                module: m,
                position: p,
                slot: slot.clone(),
            });
        }
    }
    out
}

/// Whether a device with functions on the FnDefs `defs` may sit on a valve terminal's position: it has a valve function
/// and no coil of its own to wire (a coil FnDef with a physical CP: a stand-alone valve's A1, A2). A valve for a
/// terminal has an internal coil the terminal drives, or none drawn yet.
pub fn fits_terminal<'a>(defs: impl IntoIterator<Item = &'a FnDef>) -> bool {
    let mut valve = false;
    for d in defs {
        match d.contact_kind {
            ContactKind::Valve => valve = true,
            ContactKind::Coil if d.cps.iter().any(|c| c.physical) => return false,
            _ => {}
        }
    }
    valve
}

/// Whether `part`, whose template makes functions on the FnDefs `defs`, is a valve for a valve terminal: it names the
/// solenoids the terminal drives (a hand-operated valve fits no position), has no PLC section and
/// [`fits_terminal`]. The one rule for what a position offers, what a terminal proposes and what the command takes.
pub fn part_fits_terminal<'a>(part: &Part, defs: impl IntoIterator<Item = &'a FnDef>) -> bool {
    let solenoids = part
        .sections
        .fluid
        .as_ref()
        .is_some_and(|f| !f.solenoids.is_empty());
    solenoids && part.sections.plc.is_none() && fits_terminal(defs)
}

/// Whether a FnDef is a valve terminal's supply (the supply plate's, filed under `ValveTerminal`): its ports 1, 3 and 5
/// feed the galleries, on a supply plate or on the terminal itself.
pub fn is_supply_def(def: &FnDef) -> bool {
    def.category.0.as_str() == "ValveTerminal"
}

/// [`fits_terminal`] of a device of the model; `false` for a device that feeds a valve terminal ([`feeding_function`]),
/// such as a supply plate with a valve of its own.
pub fn device_fits_terminal(q: &Q, device: Id<Device>) -> bool {
    if feeding_function(q, device).is_some() {
        return false;
    }
    let functions = q.functions();
    let fndefs = q.fndefs();
    let defs: Vec<_> = q
        .idx()
        .functions_of_device(device)
        .filter_map(|f| fndefs.get(functions.get(f)?.def))
        .collect();
    fits_terminal(defs.iter().map(|d| &d.item))
}

/// The left and right ends of a symbol's graphics, relative to its insertion point (texts left out); `None` for a
/// symbol without graphics of these kinds.
pub fn graphics_x_extent(symbol: &SymbolDef) -> Option<(Nm, Nm)> {
    let mut xs: Vec<i64> = Vec::new();
    for p in &symbol.graphics {
        match p {
            Primitive::Line(l) => xs.extend([l.from.x.0, l.to.x.0]),
            Primitive::Polyline(l) => xs.extend(l.points.iter().map(|p| p.x.0)),
            Primitive::Polygon(l) => xs.extend(l.points.iter().map(|p| p.x.0)),
            Primitive::Rect(r) => xs.extend([r.rect.0.min().x.0, r.rect.0.max().x.0]),
            Primitive::Ellipse(r) => xs.extend([r.rect.0.min().x.0, r.rect.0.max().x.0]),
            Primitive::Arc(r) => xs.extend([r.rect.0.min().x.0, r.rect.0.max().x.0]),
            Primitive::Circle(c) => xs.extend([
                c.centre.x.0.saturating_sub(c.r.0),
                c.centre.x.0.saturating_add(c.r.0),
            ]),
            _ => {}
        }
    }
    Some((Nm(*xs.iter().min()?), Nm(*xs.iter().max()?)))
}

/// The geometry of a slotted box on its page: the grid, the grid indices of its top-left corner, the cell width in
/// grid steps, the width of each cell that needs more (a 5/3 valve), and, for a part of a terminal drawn in parts,
/// its cut edges. Its cells are counted from the box's first, 0-based.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SlotFrame {
    grid: Grid,
    x0: i64,
    y0: i64,
    cell: i64,
    /// The width of cell `i` in grid steps, at least `cell`; a cell after the last is `cell` wide.
    widths: Vec<i64>,
    /// The width of the supply end in grid steps: [`END_STEPS`], none on a part that does not begin at 1.
    end: i64,
    /// Whether the left and the right edge are cut edges, where another part of the terminal continues.
    cuts: (bool, bool),
}

impl SlotFrame {
    /// The frame of a box at `pos` (its top-left corner) whose cells are `pitch` wide, on a page of grid `grid`; the
    /// pitch is taken in whole grid steps (at least one).
    pub fn new(grid: Grid, pos: Pt2, pitch: Nm) -> SlotFrame {
        let cell = grid.snap(pitch).max(1);
        SlotFrame {
            grid,
            x0: grid.snap(pos.x),
            y0: grid.snap(pos.y),
            cell,
            widths: Vec::new(),
            end: END_STEPS,
            cuts: (false, false),
        }
    }

    /// The frame of a box that holds the cells `cells` of a terminal of `n` cells ([`part_cells`]; doc 11 §3.2, *A
    /// terminal over several pages*, rule 3): a cut edge on the left where it begins after the terminal's first cell
    /// (no supply end: another part holds it), and on the right where it ends before the last.
    pub fn part(mut self, cells: &Range<usize>, n: usize) -> SlotFrame {
        let (left, right) = (cells.start > 0, cells.end < n);
        self.end = if left { 0 } else { END_STEPS };
        self.cuts = (left, right);
        self
    }

    /// Whether the left and the right edge are cut edges ([`Self::part`]).
    pub fn cuts(&self) -> (bool, bool) {
        self.cuts
    }

    /// The frame with each cell as wide as the valve drawn in it needs: `extents[i]` is the graphics extent of
    /// the widest symbol in cell `i` ([`graphics_x_extent`]; `None`: nothing drawn there). A cell is the pitch wide,
    /// and a valve wider than that (a 5/3 valve, fifteen steps) takes its own width and a step to spare; the cells to
    /// its right move with it, and the box grows to the right.
    pub fn with_cells(mut self, extents: &[Option<(Nm, Nm)>]) -> SlotFrame {
        let pitch = self.grid.at(self.cell).unwrap_or(Nm(0));
        self.widths = extents
            .iter()
            .map(|e| match e {
                Some((min, max)) if *max - *min > pitch => {
                    let w = *max - *min;
                    let steps = self.grid.snap(w);
                    let steps = if self.grid.at(steps).is_some_and(|at| at < w) {
                        steps.saturating_add(1)
                    } else {
                        steps
                    };
                    steps.saturating_add(1).max(self.cell)
                }
                _ => self.cell,
            })
            .collect();
        self
    }

    /// The cell width of a new box on grid `grid`: [`CELL_STEPS`] grid steps.
    pub fn pitch(grid: Grid) -> Nm {
        grid.at(CELL_STEPS).unwrap_or(Nm(0))
    }

    fn x(&self, k: i64) -> Nm {
        self.grid.at(self.x0.saturating_add(k)).unwrap_or(Nm(0))
    }

    fn y(&self, k: i64) -> Nm {
        self.grid.at(self.y0.saturating_add(k)).unwrap_or(Nm(0))
    }

    /// The top-left corner.
    pub fn origin(&self) -> Pt2 {
        Pt2::new(self.x(0), self.y(0))
    }

    /// The grid column of the left edge of cell `i` (0-based), relative to the box: the supply end, then the cells
    /// before it.
    fn col(&self, i: usize) -> i64 {
        let known = i.min(self.widths.len());
        let wide: i64 = self.widths[..known].iter().fold(0, |a, w| a.saturating_add(*w));
        let rest = i64::try_from(i - known).unwrap_or(i64::MAX / 2);
        self.end
            .saturating_add(wide)
            .saturating_add(self.cell.saturating_mul(rest))
    }

    /// The rectangle of a box of `n` cells, relative to its top-left corner (clockwise from it): what it takes on its
    /// page, the zigzags of its cut edges left out.
    pub fn corners(&self, n: usize) -> [Pt2; 4] {
        let o = self.origin();
        let w = self.x(self.col(n)) - o.x;
        let h = self.y(HEIGHT_STEPS) - o.y;
        [
            Pt2::ORIGIN,
            Pt2::new(w, Nm(0)),
            Pt2::new(w, h),
            Pt2::new(Nm(0), h),
        ]
    }

    /// The outline of a box of `n` cells, relative to its top-left corner (clockwise from it): its rectangle, each cut
    /// edge with one zigzag of [`BREAK_ZIGZAG`] across the middle of the sub-base, as an assembly overview's break mark
    /// is drawn, at the edge itself.
    pub fn outline(&self, n: usize) -> Vec<Pt2> {
        let [tl, tr, br, bl] = self.corners(n);
        let o = self.origin();
        let (band, bottom) = (self.y(BAND_TOP) - o.y, self.y(HEIGHT_STEPS) - o.y);
        let ym = Nm(band.0 + (bottom.0 - band.0) / 2);
        let (a, half) = (BREAK_ZIGZAG, Nm(BREAK_ZIGZAG.0 / 2));
        // Down an edge at x: the overview's zigzag, as its break mark runs.
        let zigzag = |x: Nm| {
            [
                Pt2::new(x, ym - a),
                Pt2::new(x + a, ym - half),
                Pt2::new(x - a, ym + half),
                Pt2::new(x, ym + a),
            ]
        };
        let mut out = vec![tl, tr];
        if self.cuts.1 {
            out.extend(zigzag(tr.x));
        }
        out.extend([br, bl]);
        if self.cuts.0 {
            out.extend(zigzag(bl.x).into_iter().rev());
        }
        out
    }

    /// The left and right x of cell `i` (0-based), on the page.
    pub fn cell_x(&self, i: usize) -> (Nm, Nm) {
        (self.x(self.col(i)), self.x(self.col(i + 1)))
    }

    /// The y of the top edge, of the sub-base's top edge and of the bottom edge, on the page.
    pub fn rows(&self) -> (Nm, Nm, Nm) {
        (self.y(0), self.y(BAND_TOP), self.y(HEIGHT_STEPS))
    }

    /// A grid step of the box: its sub-base is four steps high.
    pub fn step(&self) -> Nm {
        let (top, band, _) = self.rows();
        Nm((band.0 - top.0) / 4)
    }

    /// Where the tag of the valve standing in cell `i` (0-based) prints (doc 11 §3.2): centred under the cell, its foot
    /// two grid steps below the box's bottom edge, aligned bottom centre as a tag stands on its anchor. Beside the tubes
    /// that leave the valve upwards its symbol's tag slot found no place clear of the output above it.
    pub fn tag_at(&self, i: usize) -> Pt2 {
        let (l, r) = self.cell_x(i);
        let (_, _, bottom) = self.rows();
        Pt2::new(Nm(l.0 + (r.0 - l.0) / 2), bottom + Nm(self.step().0 * 2))
    }

    /// The right x of the supply end, on the page: the left edge on a part without one.
    pub fn end_x(&self) -> Nm {
        self.x(self.end)
    }

    /// The y of the row of gallery `k` of [`GALLERY_PORTS`], on the page.
    pub fn gallery_y(&self, k: usize) -> Nm {
        self.y(BAND_TOP
            .saturating_add(1)
            .saturating_add(i64::try_from(k).unwrap_or(0)))
    }

    /// The cell of a box of `n` cells that the page point `p` lies in (0-based); `None` outside every cell.
    pub fn cell_at(&self, n: usize, p: Pt2) -> Option<usize> {
        let (top, _, bottom) = self.rows();
        if p.y < top || p.y > bottom {
            return None;
        }
        (0..n).find(|i| {
            let (l, r) = self.cell_x(*i);
            p.x >= l && p.x < r
        })
    }

    /// The insertion point of a valve in cell `i` whose graphics span `extent` (relative x): centred in the cell on the
    /// nearest grid column, its working ports [`VALVE_TOP`] steps below the top edge.
    pub fn valve_at(&self, i: usize, extent: Option<(Nm, Nm)>) -> Pt2 {
        let (l, r) = self.cell_x(i);
        let (min, max) = extent.unwrap_or((Nm(0), Nm(0)));
        let centre = (i128::from(l.0) + i128::from(r.0)) / 2;
        let half = (i128::from(min.0) + i128::from(max.0)) / 2;
        let x = i64::try_from(centre - half).unwrap_or(l.0);
        Pt2::new(self.grid.snap_point(Nm(x)).unwrap_or(l), self.y(VALVE_TOP))
    }

    /// The insertion point of the supply plate's symbol: at the left edge, its ports on the bottom edge.
    pub fn supply_at(&self) -> Pt2 {
        Pt2::new(self.x(0), self.y(SUPPLY_TOP))
    }
}

/// Which cells each box of a valve terminal drawn as its positions holds (doc 11 §3.2, *A terminal over several
/// pages*, rule 1), the terminal having `n` cells: `boxes` are its boxes with the first position each carries
/// (`BoxSlots.first_position`), the result their cells in the same order, as 0-based indices of [`terminal_cells`]. A
/// terminal none of whose boxes carries a first position is drawn whole in each. Else a box that carries one holds
/// the cells from it up to the cell before the next one's beginning (by beginning, then by ID), the last up to the
/// terminal's last cell: where a part ends is never stored, so a raised count grows the last part; a box beside them
/// without a first position holds every cell, as before. A range may be empty (a part that begins past the last cell,
/// or where another begins too).
pub fn part_cells(boxes: &[(Id<Representation>, Option<u32>)], n: usize) -> Vec<Range<usize>> {
    let start = |f: u32| usize::try_from(f.saturating_sub(1)).map_or(n, |s| s.min(n));
    let mut begun: Vec<(usize, Id<Representation>)> = boxes
        .iter()
        .filter_map(|(r, f)| Some((start((*f)?), *r)))
        .collect();
    begun.sort();
    boxes
        .iter()
        .map(|(r, f)| {
            let Some(s) = f.map(start) else {
                return 0..n;
            };
            let next = begun
                .iter()
                .position(|b| *b == (s, *r))
                .and_then(|k| begun.get(k + 1));
            s..next.map_or(n, |b| b.0.max(s))
        })
        .collect()
}

/// The positions the cells `cells` (0-based, of [`terminal_cells`]) of a part are, in words: "positions 9–16", one
/// cell "position 17" (doc 11 §3.2, *A terminal over several pages*, rules 3 and 7): what a part prints under its
/// terminal's tag and part number, and what a step's lines name it by.
pub fn part_positions(cells: &Range<usize>) -> ew_l10n::Text {
    if cells.len() == 1 {
        text!("words-parts-position", (cells.start + 1).to_string())
    } else {
        text!(
            "words-parts-positions",
            (cells.start + 1).to_string(),
            cells.end.to_string()
        )
    }
}

/// One box of a valve terminal drawn as its positions and the cells it holds: a part where the terminal is drawn in
/// parts (doc 11 §3.2, *A terminal over several pages*).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TerminalPart {
    /// The box.
    pub rep: Id<Representation>,
    /// Its page.
    pub page: Id<Page>,
    /// The position it begins at (`BoxSlots.first_position`); `None` for a box that holds every cell.
    pub first_position: Option<u32>,
    /// The cells it holds ([`part_cells`]), 0-based indices of [`terminal_cells`].
    pub cells: Range<usize>,
}

/// The boxes of valve terminal `terminal` drawn as its positions, each with the cells it holds ([`part_cells`]), in the
/// order of their beginnings, then of their IDs; empty for a terminal drawn so on no page. The terminal is drawn in
/// parts when one of them carries a first position ([`is_split`]).
pub fn terminal_parts(q: &Q, terminal: Id<Device>) -> Vec<TerminalPart> {
    let reps = q.reps();
    let mut boxes: Vec<(Id<Representation>, Id<Page>, Option<u32>)> = q
        .idx()
        .functions_of_device(terminal)
        .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
        .filter_map(|r| {
            let rep = reps.get(r)?;
            let slots = rep.box_.as_ref()?.slots.as_ref()?;
            Some((r, rep.page, slots.first_position))
        })
        .collect();
    boxes.sort_by_key(|b| b.0);
    boxes.dedup_by_key(|b| b.0);
    if boxes.is_empty() {
        return Vec::new();
    }
    let n = terminal_cells(q, terminal).len();
    let firsts: Vec<(Id<Representation>, Option<u32>)> = boxes.iter().map(|b| (b.0, b.2)).collect();
    let mut out: Vec<TerminalPart> = boxes
        .into_iter()
        .zip(part_cells(&firsts, n))
        .map(|((rep, page, first_position), cells)| TerminalPart {
            rep,
            page,
            first_position,
            cells,
        })
        .collect();
    out.sort_by_key(|p| (p.cells.start, p.rep));
    out
}

/// Whether a terminal of the boxes `parts` ([`terminal_parts`]) is drawn in parts: one of them carries a first
/// position.
pub fn is_split(parts: &[TerminalPart]) -> bool {
    parts.iter().any(|p| p.first_position.is_some())
}

/// The parts valve terminal `terminal` is drawn in as `valve_terminal.draw_parts` takes them on (doc 11 §3.2, *A
/// terminal over several pages*, rules 11 and 13): of a terminal drawn in parts those that carry a first position and
/// hold a cell, in the order of their beginnings; else its first box (the lowest ID) alone, holding every cell. A box
/// without a first position beside parts, and a part holding no cell, are left out. Empty for a terminal drawn as its
/// positions on no page.
pub fn drawn_parts(q: &Q, terminal: Id<Device>) -> Vec<TerminalPart> {
    let parts = terminal_parts(q, terminal);
    if is_split(&parts) {
        return parts
            .into_iter()
            .filter(|p| p.first_position.is_some() && !p.cells.is_empty())
            .collect();
    }
    parts.into_iter().min_by_key(|p| p.rep).into_iter().collect()
}

/// The box of valve terminal `terminal` drawn as its positions that holds its cell `cell` (0-based, of
/// [`terminal_cells`]): of a terminal drawn in parts the part whose run holds it, else its first box (the lowest ID,
/// [`first_slotted_box`]); `None` where no box holds it. One lookup for every reader of a cell's page and place.
pub fn cell_part(q: &Q, terminal: Id<Device>, cell: usize) -> Option<TerminalPart> {
    let parts = terminal_parts(q, terminal);
    if is_split(&parts) {
        return parts
            .into_iter()
            .find(|p| p.first_position.is_some() && p.cells.contains(&cell));
    }
    parts
        .into_iter()
        .filter(|p| p.cells.contains(&cell))
        .min_by_key(|p| p.rep)
}

/// The place of cell `cell` of valve terminal `terminal` (0-based, of [`terminal_cells`]) as a cross-reference names a
/// place (`202-D2`): the folio of the page of the box that holds it ([`cell_part`]) and the frame cell a valve's
/// insertion point in it stands in there, the folio alone off the frame's grid; with that box. `None` where no box
/// drawn as its positions holds the cell. The mark at a cut edge, the station view's Drawn on and the configuration
/// list's Drawn at name a cell by it.
pub fn cell_place(q: &Q, terminal: Id<Device>, cell: usize) -> Option<(String, TerminalPart)> {
    let part = cell_part(q, terminal, cell)?;
    let rep = q.reps().get(part.rep)?;
    let (frame, held) = box_part_frame(q, rep)?;
    let at = frame.valve_at(cell.checked_sub(held.start)?, None);
    let place = place_name(
        q,
        part.page,
        q.get::<crate::CellOf>((part.page, at)).as_ref().as_ref(),
    )?;
    Some((place, part))
}

/// A place as a cross-reference names it: the folio of page `page` and the frame cell `cell` (`202-D2`), the folio
/// alone without a cell; `None` for a page that is gone. The folio is the page's own label, not read from the page
/// order, which the lists that name a place are pages of.
fn place_name(q: &Q, page: Id<Page>, cell: Option<&impl std::fmt::Display>) -> Option<String> {
    let folio = crate::folio_label(q.pages().get(page)?);
    Some(match cell {
        Some(cell) => format!("{folio}-{cell}"),
        None => folio,
    })
}

/// Where the main representation of `device` is drawn (`202-D2`); `None` for a device drawn nowhere.
pub(crate) fn main_place(q: &Q, device: Id<Device>) -> Option<String> {
    let rep = (*q.get::<crate::MainRep>(device))?;
    let page = q.reps().get(rep)?.page;
    place_name(q, page, q.get::<crate::RepAnchorCell>(rep).as_ref().as_ref())
}

/// Where a row of the valve-terminal configuration is drawn, its Drawn at (doc 11 §8.2): a position the place of the
/// cell that holds it on a terminal drawn as its positions ([`cell_place`]: on the part that holds it), else of its
/// valve's main symbol, else none; the terminal's own row and a module's the place of the main representation (a
/// module's of inputs on the terminal: its card), none for a module drawn nowhere.
pub fn drawn_at(q: &Q, row: &crate::fluid_rows::VtRow) -> Option<String> {
    let Some(position) = row.position else {
        return main_place(q, row.module);
    };
    let cell = terminal_cells(q, row.terminal)
        .iter()
        .position(|c| c.module == row.module && c.position == position);
    cell.and_then(|i| cell_place(q, row.terminal, i))
        .map(|(place, _)| place)
        .or_else(|| main_place(q, row.device?))
}

/// The room a part of valve terminal `terminal` has on a page (doc 11 §3.2, *A terminal over several pages*, rule 6,
/// and rule 4 of the count): the page's drawing area and the boxes of other devices on it. One fit for seating,
/// the checks and the layout of the parts.
#[derive(Clone, Debug)]
pub struct PartRoom {
    grid: Grid,
    area: Option<ew_schema::FrameGrid>,
    others: Vec<[i64; 4]>,
}

impl PartRoom {
    /// The room on page `page`: its drawing area, and every box on it that draws no function of `terminal` (every box
    /// for a terminal not placed yet).
    pub fn on_page(q: &Q, page: Id<Page>, terminal: Option<Id<Device>>) -> Option<PartRoom> {
        let grid = q.pages().get(page)?.grid;
        let (reps, functions) = (q.reps(), q.functions());
        let others = q
            .idx()
            .reps_by_page(page)
            .filter_map(|r| reps.get(r))
            .filter(|r| r.box_.as_ref().is_some_and(|b| !b.outline.is_empty()))
            .filter(|r| {
                r.functions
                    .first()
                    .and_then(|f| functions.get(*f)?.device)
                    .is_none_or(|d| Some(d) != terminal)
            })
            .filter_map(|r| {
                let pts: Vec<Pt2> = r
                    .box_
                    .as_ref()?
                    .outline
                    .iter()
                    .map(|p| crate::rep_point(r, grid, *p))
                    .collect::<Option<_>>()?;
                let xs = pts.iter().map(|p| p.x.0);
                let ys = pts.iter().map(|p| p.y.0);
                Some([xs.clone().min()?, ys.clone().min()?, xs.max()?, ys.max()?])
            })
            .collect();
        Some(PartRoom {
            grid,
            area: crate::frame_grid(q, page),
            others,
        })
    }

    /// The room on a new page made after page `like` with its frame and grid: its drawing area, no other box.
    pub fn on_new_page(q: &Q, like: Id<Page>) -> Option<PartRoom> {
        Some(PartRoom {
            grid: q.pages().get(like)?.grid,
            area: crate::frame_grid(q, like),
            others: Vec::new(),
        })
    }

    /// The room of the drawing area alone, the other boxes left out (EW-FL-021's first form).
    pub fn area_only(mut self) -> PartRoom {
        self.others.clear();
        self
    }

    /// The page's grid.
    pub fn grid(&self) -> Grid {
        self.grid
    }

    /// Whether a box of `frame` holding its first `n` cells fits where the frame stands: its rectangle lies inside the
    /// drawing area (a page without a frame grid has no edge) and on no other box.
    pub fn fits(&self, frame: &SlotFrame, n: usize) -> bool {
        let o = frame.origin();
        let corners: Vec<Pt2> = frame
            .corners(n)
            .iter()
            .map(|p| Pt2::new(Nm(o.x.0.saturating_add(p.x.0)), Nm(o.y.0.saturating_add(p.y.0))))
            .collect();
        let inside = self
            .area
            .as_ref()
            .is_none_or(|a| corners.iter().all(|c| crate::in_drawing_area(a, self.grid, *c)));
        let (x0, y0, x1, y1) = corners
            .iter()
            .fold((i64::MAX, i64::MAX, i64::MIN, i64::MIN), |(a, b, c, d), p| {
                (a.min(p.x.0), b.min(p.y.0), c.max(p.x.0), d.max(p.y.0))
            });
        inside
            && !self
                .others
                .iter()
                .any(|o| x0 < o[2] && o[0] < x1 && y0 < o[3] && o[1] < y1)
    }

    /// How many of its first `most` cells a box of `frame` holds where it stands and fits ([`Self::fits`]).
    pub fn fitting(&self, frame: &SlotFrame, most: usize) -> usize {
        (0..=most)
            .take_while(|n| self.fits(frame, *n))
            .last()
            .unwrap_or(0)
    }

    /// The top-left corner a box of `frame` holding its first `n` cells takes on this page where it would leave the
    /// drawing area at its corner: moved left and up by whole grid steps until it lies inside, else where it stands.
    pub fn inside(&self, frame: &SlotFrame, n: usize) -> Pt2 {
        let o = frame.origin();
        let Some(area) = self.area.as_ref() else {
            return o;
        };
        let [_, _, br, _] = frame.corners(n);
        let (mut dx, mut dy) = (0i64, 0i64);
        let fits = |dx: i64, dy: i64| {
            let at = |k: i64, base: Nm| self.grid.at(self.grid.snap(base).saturating_sub(k));
            match (at(dx, o.x), at(dy, o.y)) {
                (Some(x), Some(y)) => crate::in_drawing_area(area, self.grid, Pt2::new(x + br.x, y + br.y)),
                _ => false,
            }
        };
        while !fits(dx, 0) && dx < 10_000 {
            dx += 1;
        }
        while !fits(dx, dy) && dy < 10_000 {
            dy += 1;
        }
        if !fits(dx, dy) {
            return o;
        }
        let x = self
            .grid
            .at(self.grid.snap(o.x).saturating_sub(dx))
            .unwrap_or(o.x);
        let y = self
            .grid
            .at(self.grid.snap(o.y).saturating_sub(dy))
            .unwrap_or(o.y);
        Pt2::new(x, y)
    }
}

/// The widths the cells of valve terminal `terminal` take when its parts are laid out (doc 11 §3.2, *A terminal over
/// several pages*, rule 6): per cell of [`terminal_cells`], the graphics extent of the widest symbol of the valve that
/// holds it, wherever it is drawn (a valve that moves to another part takes its symbol along); `None` for a cell no
/// drawn valve holds. [`SlotFrame::with_cells`] takes them.
pub fn cell_extents(q: &Q, terminal: Id<Device>) -> Vec<Option<(Nm, Nm)>> {
    let (reps, symbols) = (q.reps(), q.symbols());
    terminal_cells(q, terminal)
        .iter()
        .map(|c| match c.slot {
            ValveSlot::Valve { device, .. } => crate::fluid::valve_functions(q, device)
                .into_iter()
                .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                .filter_map(|r| reps.get(r))
                .filter(|r| r.box_.is_none())
                .filter_map(|r| graphics_x_extent(&symbols.get(r.symbol)?.item))
                .max_by_key(|(min, max)| *max - *min),
            _ => None,
        })
        .collect()
}

/// The parts of a terminal of `n` cells laid out from cell `from` on (doc 11 §3.2, *A terminal over several pages*,
/// rule 6): each part holds as many cells from its beginning as `fit` says fit where it stands, at least one, and the
/// next begins at the cell after, at the next of `places` there is, else on a new page; the flow ends at the last
/// cell. `fit(place, first)` counts the cells from cell `first` (0-based) that fit at `place` (`None`: a new page after
/// the page before). Each part's first cell with its place, the part that begins at `from` first; the parts before it
/// are the caller's. The one rule of the placing proposal, Start a part here, a raised count and EW-FL-021's fix.
pub fn flow_parts<P: Clone>(
    n: usize,
    from: usize,
    places: &[P],
    mut fit: impl FnMut(Option<&P>, usize) -> usize,
) -> Vec<(usize, Option<P>)> {
    let mut out = Vec::new();
    let mut first = from;
    while first < n {
        let place = places.get(out.len());
        let held = fit(place, first).clamp(1, n - first);
        out.push((first, place.cloned()));
        first += held;
    }
    out
}

/// Where a part of a valve terminal stands: its page and its box's top-left corner.
pub type PartPlace = (Id<Page>, Pt2);

/// How the parts of a valve terminal are laid out (doc 11 §3.2, *A terminal over several pages*, rule 6): its cells'
/// widths, its boxes' pitch and the first part's place, which a part on a new page takes. With [`flow_parts`] the one
/// layout of the placing proposal, Start a part here, a raised count and EW-FL-021's fix.
#[derive(Clone, Debug)]
pub struct PartFlow {
    /// The terminal, whose own boxes are no other box in its way; `None` for one not placed yet.
    pub terminal: Option<Id<Device>>,
    /// The widths of its cells, one per cell ([`cell_extents`]).
    pub extents: Vec<Option<(Nm, Nm)>>,
    /// Its boxes' cell pitch.
    pub pitch: Nm,
    /// The first part's top-left corner.
    pub anchor: Pt2,
}

impl PartFlow {
    /// The layout of terminal `terminal` as it is drawn; `None` where it is drawn as its positions on no page.
    pub fn of(q: &Q, terminal: Id<Device>) -> Option<PartFlow> {
        let first = terminal_parts(q, terminal).into_iter().next()?;
        let rep = q.reps().get(first.rep)?;
        Some(PartFlow {
            terminal: Some(terminal),
            extents: cell_extents(q, terminal),
            pitch: rep.box_.as_ref()?.slots.as_ref()?.pitch,
            anchor: rep.pos,
        })
    }

    /// How many cells from cell `first` (0-based) a part holds where it stands ([`PartRoom::fitting`]): on page `page`
    /// with its top-left corner `at`, else (`None`) on a new page made like page `like` at the first part's place.
    pub fn fit(&self, q: &Q, place: Option<PartPlace>, like: Id<Page>, first: usize) -> usize {
        let n = self.extents.len();
        let (room, at) = match place {
            Some((page, at)) => (PartRoom::on_page(q, page, self.terminal), at),
            None => (PartRoom::on_new_page(q, like), self.anchor),
        };
        let Some(room) = room else {
            return 0;
        };
        let cells = first.min(n)..n;
        let frame = SlotFrame::new(room.grid(), at, self.pitch)
            .part(&cells, n)
            .with_cells(&self.extents[cells.clone()]);
        room.fitting(&frame, cells.len())
    }

    /// The parts laid out from cell `from` on ([`flow_parts`]): over the places `places` (a page with a part's top-left
    /// corner), then on new pages, each made after the page before like page `like`; each part's first cell with its
    /// place, `None` for a new page.
    pub fn flow(
        &self,
        q: &Q,
        from: usize,
        places: &[PartPlace],
        like: Id<Page>,
    ) -> Vec<(usize, Option<PartPlace>)> {
        flow_parts(self.extents.len(), from, places, |place, first| {
            self.fit(q, place.copied(), like, first)
        })
    }

    /// The first of the parts `parts` that would not fit where `valve_terminal.draw_parts` stands it (rule 7: the
    /// terminal's boxes in ID order take the parts in order, a box that stays on its page keeps its place, any other
    /// part stands at the first part's place moved inside its page's drawing area): each part's first cell (0-based)
    /// with its page, `None` for a new page made like page `like`. Its cells, its page and how many of them fit there;
    /// `None` where every part fits. The window greys an entry whose parts the command would refuse by it.
    pub fn unfit(
        &self,
        q: &Q,
        parts: &[(usize, Option<Id<Page>>)],
        like: Id<Page>,
    ) -> Option<(Range<usize>, Option<Id<Page>>, usize)> {
        let n = self.extents.len();
        let mut boxes: Vec<(Id<Representation>, Id<Page>)> = self
            .terminal
            .map(|t| terminal_parts(q, t).iter().map(|p| (p.rep, p.page)).collect())
            .unwrap_or_default();
        boxes.sort_by_key(|b| b.0);
        for (k, (first, page)) in parts.iter().enumerate() {
            let end = parts.get(k + 1).map_or(n, |p| p.0).min(n);
            let cells = (*first).min(end)..end;
            let room = match page {
                Some(p) => PartRoom::on_page(q, *p, self.terminal),
                None => PartRoom::on_new_page(q, like),
            };
            let Some(room) = room else { continue };
            let frame = |at: Pt2| {
                SlotFrame::new(room.grid(), at, self.pitch)
                    .part(&cells, n)
                    .with_cells(&self.extents[cells.clone()])
            };
            let stays = boxes.get(k).filter(|(_, p)| Some(*p) == *page);
            let at = match stays.and_then(|(r, _)| q.reps().get(*r)) {
                Some(rep) => rep.pos,
                None => room.inside(&frame(self.anchor), cells.len()),
            };
            let fit = room.fitting(&frame(at), cells.len());
            if fit < cells.len() {
                return Some((cells, *page, fit));
            }
        }
        None
    }
}

/// The frame of box representation `rep` of a valve terminal drawn as its positions (`BoxSpec.slots`) on its page,
/// with the cells of the terminal the box holds (0-based, of [`terminal_cells`]): the cells its part holds
/// ([`terminal_parts`], [`SlotFrame::part`]), each as wide as the valve drawn in it there needs
/// ([`SlotFrame::with_cells`]: the widest symbol of the cell's valve on the box's page), counted from the part's
/// first; `None` for a representation that is no such box or a page that is gone.
pub fn box_part_frame(q: &Q, rep: &ew_schema::Representation) -> Option<(SlotFrame, Range<usize>)> {
    let slots = rep.box_.as_ref()?.slots.as_ref()?;
    let grid = q.pages().get(rep.page)?.grid;
    let terminal = rep
        .functions
        .first()
        .and_then(|f| q.functions().get(*f))
        .and_then(|f| f.device);
    let frame = SlotFrame::new(grid, rep.pos, slots.pitch);
    let Some(terminal) = terminal else {
        return Some((frame, 0..0));
    };
    let all = terminal_cells(q, terminal);
    let held = terminal_parts(q, terminal)
        .into_iter()
        .find(|p| p.rep == rep.id)
        .map_or(0..all.len(), |p| p.cells);
    let frame = frame.part(&held, all.len());
    let (reps, symbols) = (q.reps(), q.symbols());
    let extents: Vec<Option<(Nm, Nm)>> = all[held.clone()]
        .iter()
        .map(|c| match c.slot {
            ValveSlot::Valve { device, .. } => crate::fluid::valve_functions(q, device)
                .into_iter()
                .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                .filter_map(|r| reps.get(r))
                .filter(|r| r.page == rep.page && r.box_.is_none())
                .filter_map(|r| graphics_x_extent(&symbols.get(r.symbol)?.item))
                .max_by_key(|(min, max)| *max - *min),
            _ => None,
        })
        .collect();
    Some((frame.with_cells(&extents), held))
}

/// The symbol of a valve standing in its cell on page `page` (the first of its functions' symbols there without a box),
/// whose tag slot prints under the box ([`SlotFrame::tag_at`]). `None` where a person placed the tag slot: it stands
/// where it was put.
pub fn seated_symbol(q: &Q, page: Id<Page>, device: Id<Device>) -> Option<Id<Representation>> {
    let reps = q.reps();
    let rep = crate::fluid::valve_functions(q, device)
        .into_iter()
        .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
        .filter(|r| reps.get(*r).is_some_and(|r| r.page == page && r.box_.is_none()))
        .min()?;
    let r = reps.get(rep)?;
    let symbol = q.symbols().get(r.symbol)?;
    let slot = symbol
        .item
        .text_slots
        .iter()
        .position(|s| s.kind == SlotKind::Tag)?;
    if r.text_slots.get(&u16::try_from(slot).ok()?).is_some() {
        return None;
    }
    Some(rep)
}

/// Where the tag of valve symbol `rep` prints when the valve stands in its cell ([`seated_symbol`]): under that cell
/// of the first box by ID on its page that holds it ([`SlotFrame::tag_at`]), as the page draws it. `None` for any other
/// representation.
pub fn seated_tag_at(q: &Q, rep: Id<Representation>) -> Option<Pt2> {
    let r = q.reps().get(rep)?;
    let valve = (r.functions.first())
        .and_then(|f| q.functions().get(*f))
        .and_then(|f| f.device)?;
    if seated_symbol(q, r.page, valve) != Some(rep) {
        return None;
    }
    let terminal = *crate::parent_chain(q, valve).last()?;
    let cell = (terminal_cells(q, terminal).iter())
        .position(|c| matches!(c.slot, ValveSlot::Valve { device, .. } if device == valve))?;
    let part = (terminal_parts(q, terminal).into_iter())
        .filter(|p| p.page == r.page && p.cells.contains(&cell))
        .min_by_key(|p| p.rep)?;
    let (frame, held) = box_part_frame(q, q.reps().get(part.rep)?)?;
    Some(frame.tag_at(cell.checked_sub(held.start)?))
}

/// A valve terminal's first box drawn as its positions (doc 11 §3.2): of `reps`, the representations of the terminal's
/// functions, the one with `BoxSpec.slots` and the lowest ID. Seating (`seat_reps`) draws a valve or the supply that is
/// drawn on no page there.
pub fn first_slotted_box<'a>(
    reps: impl IntoIterator<Item = &'a ew_schema::Representation>,
) -> Option<&'a ew_schema::Representation> {
    reps.into_iter()
        .filter(|r| r.box_.as_ref().is_some_and(|b| b.slots.is_some()))
        .min_by_key(|r| r.id)
}

/// The lowest-ID function of `device` that taps a gallery of the valve terminal it belongs to ([`crate::gallery_tap`]):
/// a terminal's own supply ports, a supply plate's. A device that is no terminal and has one is a supply plate.
pub fn tapping_function(q: &Q, device: Id<Device>) -> Option<Id<ew_schema::Function>> {
    let taps = crate::fluid::GALLERIES.iter();
    taps.filter_map(|g| crate::gallery_tap(q, device, g))
        .map(|(f, _)| f)
        .min()
}

/// The [`tapping_function`] with which `device` feeds the valve terminal it belongs to; `None` for a numbered valve,
/// which holds a position. A supply plate with a valve of its own (a shut-off valve) feeds it.
pub fn feeding_function(q: &Q, device: Id<Device>) -> Option<Id<ew_schema::Function>> {
    let numbered = q.devices().get(device)?.position.is_some();
    if numbered && !crate::fluid::valve_functions(q, device).is_empty() {
        return None;
    }
    tapping_function(q, device)
}

/// The supply of a valve terminal drawn in its box's supply end: the function that feeds it ([`feeding_function`]) of
/// the terminal itself, else of a child without a number, else of a numbered child. `None` when it has none.
pub fn terminal_supply(q: &Q, terminal: Id<Device>) -> Option<Id<ew_schema::Function>> {
    let devices = q.devices();
    let mut plates = crate::fluid::ordered_children(q, terminal);
    plates.sort_by_key(|c| devices.get(*c).is_some_and(|d| d.position.is_some()));
    std::iter::once(terminal)
        .chain(plates)
        .find_map(|d| feeding_function(q, d))
}

/// Whether a device is a multipin valve terminal (doc 10 §2.3): no PLC station, and a part whose fluid section
/// names its plug's pins (`fluid.pins`); its solenoids are wired through the plug to outputs of a PLC card elsewhere.
pub fn is_multipin_terminal(q: &Q, device: Id<Device>) -> bool {
    let Some(dev) = q.devices().get(device) else {
        return false;
    };
    let parts = q.parts();
    dev.aspects.plc_station.is_none()
        && dev.parts.iter().any(|u| {
            parts
                .get(u.part.copy)
                .and_then(|c| c.item.sections.fluid.as_ref().map(|f| !f.pins.is_empty()))
                .unwrap_or(false)
        })
}

/// Whether a device is a valve terminal of either kind: with a bus node (a PLC station, [`crate::is_valve_terminal`])
/// or multipin ([`is_multipin_terminal`]).
pub fn is_fluid_terminal(q: &Q, device: Id<Device>) -> bool {
    crate::is_valve_terminal(q, device) || is_multipin_terminal(q, device)
}

/// The plug pin a multipin terminal's map entry `pin` (`fluid.pins`) names at position index `index` (position − 1).
pub fn plug_pin(pin: &ew_schema::MapSpec, index: u32) -> Option<u32> {
    crate::plc::eval_map(pin, ew_plcaddr::MapVar::P, index)
}

/// The plug pin a solenoid of a valve on a multipin valve terminal is wired through: the terminal and the pin's
/// designation, the part's `fluid.pins` entry of `solenoid` at the valve's position index (position − 1); `None` for a
/// valve on no multipin terminal or a solenoid its plug does not name.
pub fn solenoid_pin(q: &Q, valve: Id<Device>, solenoid: &str) -> Option<(Id<Device>, String)> {
    let dev = q.devices().get(valve)?;
    let terminal = dev.parent.filter(|t| is_multipin_terminal(q, *t))?;
    let index = dev.position?.checked_sub(1)?;
    let parts = q.parts();
    let t = q.devices().get(terminal)?;
    let pin = t.parts.iter().find_map(|u| {
        let fluid = parts.get(u.part.copy)?.item.sections.fluid.clone()?;
        let entry = fluid
            .pins
            .iter()
            .find(|e| e.solenoid.as_str() == solenoid)?
            .clone();
        plug_pin(&entry.pin, index)
    })?;
    Some((terminal, pin.to_string()))
}

/// What one pin of a multipin valve terminal's plug carries ([`plug_pins`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PlugPin {
    /// A solenoid of a valve position: the position (1-based), the solenoid, and the valve that holds the position.
    Solenoid {
        /// The position.
        position: u32,
        /// The solenoid ("14").
        solenoid: String,
        /// The valve at the position, if any.
        valve: Option<Id<Device>>,
    },
    /// The common of the solenoids: a pin of the plug's pattern that no position's solenoid takes.
    Common,
}

/// The pins of a multipin valve terminal's plug by designation: each pin a solenoid of a position up to the
/// terminal's count takes (the part's `fluid.pins` at every position index), with the valve that holds the position,
/// and every pin of the terminal's main function that no position of its part's range takes the common (doc 11 §3.2
/// rule 7); a pin that only a position above the count takes is left out, so it prints nothing. Empty for any other
/// device.
pub fn plug_pins(q: &Q, terminal: Id<Device>) -> Vec<(String, PlugPin)> {
    if !is_multipin_terminal(q, terminal) {
        return Vec::new();
    }
    let Some(dev) = q.devices().get(terminal) else {
        return Vec::new();
    };
    let parts = q.parts();
    let Some(fluid) = dev.parts.iter().find_map(|u| {
        parts
            .get(u.part.copy)?
            .item
            .sections
            .fluid
            .clone()
            .filter(|f| !f.pins.is_empty())
    }) else {
        return Vec::new();
    };
    let slots = q.get::<ValveSlots>(terminal);
    let top = crate::valve_count(q, terminal).map_or(slots.count, |c| c.range.map_or(c.own, |r| r.max));
    let mut out: Vec<(String, PlugPin)> = Vec::new();
    let mut above: Vec<String> = Vec::new();
    for p in 1..=u32::from(top) {
        let slot = usize::try_from(p - 1).ok().and_then(|i| slots.slots.get(i));
        let valve = match slot {
            Some(ValveSlot::Valve { device, .. }) => Some(*device),
            _ => None,
        };
        for e in &fluid.pins {
            let Some(pin) = plug_pin(&e.pin, p - 1) else {
                continue;
            };
            if slot.is_none() {
                above.push(pin.to_string());
                continue;
            }
            out.push((
                pin.to_string(),
                PlugPin::Solenoid {
                    position: p,
                    solenoid: e.solenoid.as_str().to_owned(),
                    valve,
                },
            ));
        }
    }
    if let Some(main) = *q.get::<crate::MainFunction>(terminal) {
        for cp in q.get::<crate::FunctionCps>(main).iter() {
            if !out.iter().any(|(d, _)| *d == cp.designation) && !above.contains(&cp.designation) {
                out.push((cp.designation.clone(), PlugPin::Common));
            }
        }
    }
    out
}

/// The output channel wired to the plug pin of solenoid `solenoid` of `valve` on a multipin valve terminal: of
/// the channels whose traced target is the terminal's main function, the lowest-ID one whose traced pin is that pin;
/// `None` for a valve on no multipin terminal or a pin no output reaches.
pub fn wired_solenoid_channel(q: &Q, valve: Id<Device>, solenoid: &str) -> Option<Id<ew_schema::Channel>> {
    let (terminal, pin) = solenoid_pin(q, valve, solenoid)?;
    let main = (*q.get::<crate::MainFunction>(terminal))?;
    let idx = q
        .get::<crate::FunctionCps>(main)
        .iter()
        .find(|c| c.designation == pin)?
        .idx;
    let targeted = q.get::<crate::ChannelsByTarget>(());
    let channels = q.table::<ew_schema::Channel>();
    let mut hits: Vec<Id<ew_schema::Channel>> = targeted
        .targets
        .get(&main)?
        .iter()
        .copied()
        .filter(|c| {
            channels.get(*c).is_some_and(|ch| {
                q.get::<crate::ChannelTargets>(ch.module)
                    .iter()
                    .any(|t| t.channel == *c && t.pin.is_some_and(|p| p.function == main && p.idx == idx))
            })
        })
        .collect();
    hits.sort();
    hits.first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rep(n: u128) -> Id<Representation> {
        Id::from_uuid(ew_ids::Uuid::from_u128(n))
    }

    /// Doc 11 §3.2, *A terminal over several pages*, rule 1: a part ends where the next begins (by beginning, not by
    /// ID), the last holds the rest; a part that begins past the last cell holds none; a box without a first position
    /// holds every cell, beside parts too, and a terminal none of whose boxes carries one is whole in each.
    #[test]
    fn a_part_ends_where_the_next_begins() {
        let (a, b, c) = (rep(1), rep(2), rep(3));
        assert_eq!(
            part_cells(&[(a, Some(1)), (b, Some(9)), (c, Some(17))], 32),
            [0..8, 8..16, 16..32]
        );
        assert_eq!(
            part_cells(&[(c, Some(1)), (a, Some(17)), (b, Some(9))], 32),
            [0..8, 16..32, 8..16]
        );
        assert_eq!(part_cells(&[(a, Some(1)), (b, Some(40))], 12), [0..12, 12..12]);
        assert_eq!(part_cells(&[(a, Some(1)), (b, None)], 12), [0..12, 0..12]);
        assert_eq!(part_cells(&[(a, None), (b, None)], 4), [0..4, 0..4]);
    }

    /// Rule 6: each part holds what fits where it stands, at least one cell, and the next begins at the cell after: over
    /// the places given, then on new pages, until the last cell.
    #[test]
    fn the_parts_flow_on_over_the_places_then_new_pages() {
        let laid = flow_parts(
            32,
            6,
            &["202", "203"],
            |place, _| if place.is_some() { 8 } else { 10 },
        );
        assert_eq!(laid, [(6, Some("202")), (14, Some("203")), (22, None)]);
        let laid = flow_parts(3, 0, &[] as &[&str], |_, _| 0);
        assert_eq!(
            laid,
            [(0, None), (1, None), (2, None)],
            "a part holds one cell at least"
        );
    }
}
