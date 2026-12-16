// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a function CP is drawn: `cp_point`, `cp_end`, `rep_cp_end` and `cp_cell` (doc 06 §5.1, doc 08 §6.7).
//!
//! The position rules are those of the page scene (`ew-scene`, module `page`), restated over `Q` so that a
//! derived query (the wire numbers) can order wires by the frame cell of their ends:
//!
//! - A symbol CP `c` of a representation sits at `pos + orient(c.pos)` and draws the function CP of its
//!   `pin_map` entry, else `(functions[0], c.fn_cp)`; a representation of the bus symbol is drawn with its derived
//!   symbol and pin map ([`crate::drawn`]). When several representations on the page draw the same function CP, the
//!   smallest representation ID wins.
//! - A **black box** (a symbol without CPs on a representation that carries `Representation.box`) draws box
//!   CP `c` of its first function at `pos + orient(c.pos)`.
//! - A **strip segment** draws the terminals of its strip (doc 08 §6.7): segment
//!   `j` of the strip's `m` segments, in (page position, y, x, ID) order, draws the terminals
//!   `⌊jN/m⌋ … ⌊(j+1)N/m⌋ − 1` of its `N` terminals in (`seq`, ID) order. Terminal `k` of the segment has its
//!   side-1 point `k + 1` grid steps along the segment's x axis and its side-2 point the same distance from
//!   the bottom of the symbol (the maximum y of its graphics, CPs and text positions in `R0`, snapped to the
//!   symbol grid) below it; the steps turn with the orientation. The terminal's main function (else its first)
//!   draws the CPs of its sides; CPs without a side are not drawn.
//!
//! A point within 1 nm of a position of the page's grid is the grid's own number for it (`Grid::at`, by
//! [`Grid::settle_point`]): on a grid whose step is not a whole number of nm the sum of a rounded place and a rounded offset
//! can lie 1 nm beside it, and one grid position has one number (docs/design/06a-drafting.md §2.1).
//!
//! A wire leaves a CP in the direction the page draws it with ([`cp_end`]): a symbol CP's or a box CP's `dir` turned
//! by the representation's orientation, and for a strip segment up from a side-1 point and down from a side-2 point,
//! turned by the segment's orientation.

use ew_ids::Id;
use ew_schema::{Device, Dir4, FnRole, Function, Page, Primitive, RepType, Representation, Side, SymbolDef};
use ew_units::{Grid, Nm, Pt2};

use crate::cell::Cell;
use crate::drawn_path::oriented_dir;
use crate::{CellOf, DrawnPageOrder, FunctionCps, PageRef, Q};

/// The point of function CP `(function, idx)` as drawn on `page`, in nm on the page; `None` when no
/// representation or strip segment on that page draws it or a symbol copy is missing.
pub fn cp_point(q: &Q, function: Id<Function>, idx: u16, page: Id<Page>) -> Option<Pt2> {
    cp_end(q, function, idx, page).map(|(point, _)| point)
}

/// [`cp_point`] with the direction a wire leaves the CP in on `page` (see the module documentation); the direction is
/// `None` when it is unknown (a value of a newer format). The end of a connection as the page draws it.
pub fn cp_end(q: &Q, function: Id<Function>, idx: u16, page: Id<Page>) -> Option<(Pt2, Option<Dir4>)> {
    let grid = q.pages().get(page).map_or(Grid::MM4, |p| p.grid);
    let mut reps: Vec<Id<Representation>> = q
        .idx()
        .reps_of_function(function)
        .filter(|r| q.reps().get(*r).is_some_and(|r| r.page == page))
        .collect();
    reps.sort();
    reps.into_iter()
        .find_map(|rid| {
            let (symbol, rep) = crate::drawn(q, q.reps().get(rid)?)?;
            rep_cp_end(&rep, &symbol, grid, function, idx)
        })
        .or_else(|| segment_cp_end(q, function, idx, page).map(|(p, dir)| (grid.settle_point(p), dir)))
}

/// The representation that draws function CP `(function, idx)` ([`rep_drawn_cps`]): of a function drawn as several
/// representations (a PLC card's shares over pages of its own, doc 10 §3.6), the one whose symbol or box holds that
/// pin, the first in drawn page order (then by ID) where several do; contact images are passed over. `None` where no
/// representation draws it: the one answer to "where is this pin drawn" for the reports, the navigators and Go to.
pub fn cp_rep(q: &Q, function: Id<Function>, idx: u16) -> Option<Id<Representation>> {
    let order = q.get::<DrawnPageOrder>(());
    let reps = q.reps();
    let mut drawing: Vec<(usize, Id<Representation>)> = q
        .idx()
        .reps_of_function(function)
        .filter_map(|r| {
            let rec = reps.get(r)?;
            if rec.rep_type == RepType::ContactImage {
                return None;
            }
            let (symbol, rep) = crate::drawn(q, rec)?;
            rep_drawn_cps(&rep, &symbol)
                .iter()
                .any(|c| (c.function, c.idx) == (function, idx))
                .then(|| (order.position(PageRef::Drawn(rec.page)).unwrap_or(usize::MAX), r))
        })
        .collect();
    drawing.sort_unstable();
    drawing.first().map(|(_, r)| *r)
}

/// The frame cell of function CP `(function, idx)` as drawn on `page` (the cell of [`cp_point`]); `None`
/// when it is not drawn there or its point lies outside the frame grid.
pub fn cp_cell(q: &Q, function: Id<Function>, idx: u16, page: Id<Page>) -> Option<Cell> {
    let point = cp_point(q, function, idx, page)?;
    q.get::<CellOf>((page, point)).as_ref().clone()
}

/// The point at which `rep`, drawn with `symbol` (its symbol copy's item) on a page of `grid`, draws `(function, idx)`
/// by the symbol's CPs or its black box, and the direction a wire leaves it in (see the module documentation); `None`
/// when `rep` does not draw it or the point would overflow. The part of [`cp_end`] that reads no index.
pub fn rep_cp_end(
    rep: &Representation,
    symbol: &SymbolDef,
    grid: Grid,
    function: Id<Function>,
    idx: u16,
) -> Option<(Pt2, Option<Dir4>)> {
    rep_drawn_cps(rep, symbol)
        .into_iter()
        .filter(|c| (c.function, c.idx) == (function, idx))
        .find_map(|c| Some((rep_point(rep, grid, c.local)?, c.dir)))
}

/// The page point of `local`, a point in `rep`'s own frame (a symbol CP's or a box CP's place, a corner of its black
/// box's outline), as the page draws it on a page of `grid`: `pos + orient(local)`, the grid's own number where it
/// lies within 1 nm of a grid position (see the module documentation); `None` on overflow. The one sum of a
/// representation's place and an offset in it: a reader of a pin's place or of a box's corner takes it from here.
pub fn rep_point(rep: &Representation, grid: Grid, local: Pt2) -> Option<Pt2> {
    let point = rep.pos.checked_add(rep.orient.checked_apply(local)?)?;
    Some(grid.settle_point(point))
}

/// One function CP a representation draws by a symbol CP or a box CP ([`rep_drawn_cps`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RepDrawnCp {
    /// The symbol's CP index (`SymbolCp.idx`); a box CP's own index.
    pub symbol_cp: u16,
    /// The function the CP belongs to.
    pub function: Id<Function>,
    /// The function's CP index.
    pub idx: u16,
    /// The CP's place in the symbol frame (`R0`), before the representation's position and orientation.
    pub local: Pt2,
    /// The direction a wire leaves it in on the page: the CP's `dir` turned by the representation's orientation;
    /// `None` when it is unknown.
    pub dir: Option<Dir4>,
}

/// The function CPs `rep` draws with `symbol` (its symbol copy's item), in symbol-CP order: each symbol CP stands for
/// the function CP of its `pin_map` entry, else `(functions[0], cp.fn_cp)`. A black box (a symbol without CPs on a
/// representation with a `box`) draws its box CPs instead, in stored order, each as `(functions[0], cp.idx)`. Where the
/// page places them is [`rep_cp_end`]'s rule; a caller that holds the records another way (a transaction of
/// `ew-commands`) lists a representation's CPs by the same rule.
pub fn rep_drawn_cps(rep: &Representation, symbol: &SymbolDef) -> Vec<RepDrawnCp> {
    if !symbol.cps.is_empty() {
        return symbol
            .cps
            .as_slice()
            .iter()
            .filter_map(|cp| {
                let (function, idx) = rep.fn_cp_of(cp)?;
                Some(RepDrawnCp {
                    symbol_cp: cp.idx,
                    function,
                    idx,
                    local: cp.pos,
                    dir: oriented_dir(&cp.dir, rep.orient),
                })
            })
            .collect();
    }
    let (Some(b), Some(&function)) = (&rep.box_, rep.functions.first()) else {
        return Vec::new();
    };
    b.cps
        .iter()
        .map(|cp| RepDrawnCp {
            symbol_cp: cp.idx,
            function,
            idx: cp.idx,
            local: cp.pos,
            dir: oriented_dir(&cp.dir, rep.orient),
        })
        .collect()
}

/// The point at which a strip segment on `page` draws terminal CP `(function, idx)`, and the direction a wire leaves
/// it in.
fn segment_cp_end(q: &Q, function: Id<Function>, idx: u16, page: Id<Page>) -> Option<(Pt2, Option<Dir4>)> {
    let terminal = q.functions().get(function)?.device?;
    let strip = q.devices().get(terminal)?.aspects.terminal.as_ref()?.strip;
    let functions = q.functions();
    let fns = q
        .idx()
        .functions_of_device(terminal)
        .filter_map(|f| Some((f, functions.get(f)?.role.clone())));
    if terminal_drawn_function(fns)? != function {
        return None;
    }
    let side = q
        .get::<FunctionCps>(function)
        .iter()
        .find(|c| c.idx == idx)
        .and_then(|c| c.side.clone())?;
    let order = q.get::<DrawnPageOrder>(());
    let segments = q
        .idx()
        .functions_of_device(strip)
        .collect::<Vec<_>>()
        .into_iter()
        .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
        .filter_map(|r| q.reps().get(r))
        .map(|r| (order.position(PageRef::Drawn(r.page)).unwrap_or(usize::MAX), &**r));
    let terminals = q
        .idx()
        .terminals_of_strip(strip)
        .filter_map(|t| Some((q.devices().get(t)?.aspects.terminal.as_ref()?.seq, t)));
    let (seg, k) = strip_segment_of(segments, terminals, terminal)?;
    if seg.page != page {
        return None;
    }
    strip_terminal_end(seg, &q.symbols().get(seg.symbol)?.item, k, &side)
}

/// The function whose CPs a terminal's sides draw on a strip segment, of the terminal's functions `(ID, role)`: its
/// main function, else its first in ID order.
pub fn terminal_drawn_function(
    fns: impl IntoIterator<Item = (Id<Function>, FnRole)>,
) -> Option<Id<Function>> {
    let mut fns: Vec<(Id<Function>, FnRole)> = fns.into_iter().collect();
    fns.sort_by_key(|(f, _)| *f);
    fns.iter()
        .find(|(_, role)| *role == FnRole::Main)
        .or_else(|| fns.first())
        .map(|(f, _)| *f)
}

/// The strip segment that draws `terminal` and the terminal's place among those it draws (from 0), of a strip's
/// representations, each with its page's place in the page order (a key of [`crate::drawn_page_key`] or a position in
/// [`DrawnPageOrder`]; the two order alike), and the strip's terminals `(seq, ID)`. The segments, the strip's
/// representations of [`RepType::StripSegment`], stand in (page place, y, x, ID) order and the terminals in (`seq`,
/// ID) order; segment `j` of `m` draws the terminals `⌊jN/m⌋ … ⌊(j+1)N/m⌋ − 1` of `N`. `None` when no segment draws
/// it.
pub fn strip_segment_of<'a, K: Ord>(
    reps: impl IntoIterator<Item = (K, &'a Representation)>,
    terminals: impl IntoIterator<Item = (u32, Id<Device>)>,
    terminal: Id<Device>,
) -> Option<(&'a Representation, usize)> {
    let mut segments: Vec<(K, i64, i64, Id<Representation>, &Representation)> = reps
        .into_iter()
        .filter(|(_, r)| r.rep_type == RepType::StripSegment)
        .map(|(at, r)| (at, r.pos.y.0, r.pos.x.0, r.id, r))
        .collect();
    segments.sort_unstable_by(|a, b| (&a.0, a.1, a.2, a.3).cmp(&(&b.0, b.1, b.2, b.3)));
    segments.dedup_by_key(|s| s.3);
    let m = segments.len();
    let mut terminals: Vec<(u32, Id<Device>)> = terminals.into_iter().collect();
    terminals.sort_unstable();
    let n = terminals.len();
    let t = terminals.iter().position(|(_, d)| *d == terminal)?;
    // Segment j draws terminals j·n/m .. (j+1)·n/m: the segment of terminal t and its place in it.
    let j = (0..m).find(|j| (j * n / m..(j + 1) * n / m).contains(&t))?;
    Some((segments[j].4, t - j * n / m))
}

/// The point at which strip segment `seg`, drawn with `symbol` (its symbol copy's item), draws side `side` of the
/// `k`-th terminal it draws (from 0), and the direction a wire leaves it in (see the module documentation); `None` for
/// a side of a newer format and on overflow.
pub fn strip_terminal_end(
    seg: &Representation,
    symbol: &SymbolDef,
    k: usize,
    side: &Side,
) -> Option<(Pt2, Option<Dir4>)> {
    let side2 = match side {
        Side::Side1 => false,
        Side::Side2 => true,
        _ => return None,
    };
    let grid = symbol.grid;
    let bottom = grid.snap(Nm(symbol_bottom(symbol)));
    let steps = i64::try_from(k + 1).ok()?;
    let point = segment_point(grid, seg, steps, if side2 { bottom } else { 0 })?;
    let leaves = if side2 { Dir4::Down } else { Dir4::Up };
    Some((point, oriented_dir(&leaves, seg.orient)))
}

/// The page point `(i, j)` grid steps from a strip segment's origin in its symbol frame: the step vector
/// turns with the orientation; on a grid-point origin the result is the exact grid point (the rounding of each
/// absolute coordinate, so no 1 nm drift), else the origin plus the rounded offset. `None` on overflow. The page
/// scene places a segment's terminals by it.
pub fn segment_point(grid: Grid, rep: &Representation, i: i64, j: i64) -> Option<Pt2> {
    let v = rep.orient.checked_apply(Pt2::new(Nm(i), Nm(j)))?;
    let axis = |origin: Nm, steps: i64| {
        let k = grid.snap(origin);
        if grid.at(k) == Some(origin) {
            grid.at(k.checked_add(steps)?)
        } else {
            Some(Nm(origin.0.checked_add(grid.at(steps)?.0)?))
        }
    };
    Some(Pt2::new(axis(rep.pos.x, v.x.0)?, axis(rep.pos.y, v.y.0)?))
}

/// The largest y of a symbol in `R0`: its drawn graphics, CPs, text slots and text primitives, as the page
/// scene's symbol bounds take them (`ew-scene`, `symbol::lower`); 0 for a symbol without any point, whose
/// bounds are the origin.
fn symbol_bottom(def: &SymbolDef) -> i64 {
    let mut max: Option<i64> = None;
    let mut add = |y: Nm| max = Some(max.map_or(y.0, |m| m.max(y.0)));
    for prim in &def.graphics {
        match prim {
            Primitive::Line(p) if p.stroke.is_some() => {
                add(p.from.y);
                add(p.to.y);
            }
            Primitive::Polyline(p) if p.stroke.is_some() => p.points.iter().for_each(|p| add(p.y)),
            Primitive::Polygon(p) if p.stroke.is_some() || p.fill.is_some() => {
                p.points.iter().for_each(|p| add(p.y));
            }
            Primitive::Rect(p) if p.stroke.is_some() || p.fill.is_some() => {
                add(p.rect.0.min().y);
                add(p.rect.0.max().y);
            }
            Primitive::Circle(p) if p.stroke.is_some() || p.fill.is_some() => {
                add(Nm(p.centre.y.0.saturating_add(p.r.0)));
                add(Nm(p.centre.y.0.saturating_sub(p.r.0)));
            }
            Primitive::Ellipse(p) if p.stroke.is_some() || p.fill.is_some() => {
                add(p.rect.0.min().y);
                add(p.rect.0.max().y);
            }
            Primitive::Arc(p) if p.stroke.is_some() => {
                add(p.rect.0.min().y);
                add(p.rect.0.max().y);
            }
            Primitive::Image(p) => {
                add(p.rect.0.min().y);
                add(p.rect.0.max().y);
            }
            Primitive::Text(t) => add(t.pos.y),
            _ => {}
        }
    }
    def.cps.as_slice().iter().for_each(|c| add(c.pos.y));
    def.text_slots.iter().for_each(|s| add(s.pos.y));
    max.unwrap_or(0)
}
