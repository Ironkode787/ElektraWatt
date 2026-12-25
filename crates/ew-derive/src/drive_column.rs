// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column of Drive a cylinder (doc 11 §7.1 rules 1 to 11): where an actuator, its speed control and its tubes
//! stand above a valve, in grid steps of the valve's page ([`drive_column`]), and whether they fit there
//! ([`ColumnFit`]).
//!
//! The column is geometry over the valve's frame ([`ValveFrame`]: read from the project by [`valve_frame`], or from a
//! symbol by [`ValveFrame::of_symbol`]), the symbols it places and the sizes of the texts its rows make room for
//! ([`ColumnTexts`]). `valve.drive` places its records by it and measures them by [`ColumnFit`], which the Drive
//! card's ghost reads too, so both read one rule. The numbers of the rules are the constants below; a column of another
//! shape changes them and nothing else.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_schema::{
    Align, Connection, Device, Dir4, Endpoint, FluidPortRole, Page, PageItemKind, Representation, SlotKind,
    SymbolCp, SymbolDef, TextAlign, TextSlot, Typeface,
};
use ew_units::{Angle2, Grid, Nm, Orient2, Pt2, Rect};

use crate::fluid_printed::FieldText;
use crate::{FunctionCps, MainFunction, MainRep, Q, oriented_dir, page_grid, rep_point, slot_shown};

/// Rule 4: the least row the actuator's lowest point stands on without flow controls.
const ACTUATOR_ROW: i64 = 4;
/// Rule 5: the least rows a line runs from a port before it turns across (more where the port's name reaches further).
const TURN_ROW: i64 = 1;
/// Rule 6: how far a flow control stands outside its working port, in columns.
const FLOW_CONTROL_OUT: i64 = 1;
/// Rule 3: a symbol whose ports point two ways stands with its middle this many columns right of W4.
const MIDDLE_OUT: i64 = 1;
/// Rule 5: how far outside the actuator a line rises to a port that points sideways, in columns.
const APPROACH_OUT: i64 = 1;
/// Rule 7: the least rows an exhaust line drops below its port before it turns out.
const EXHAUST_TURN: i64 = 1;
/// Rule 7: how far a throttle stands outside its exhaust port's working column, in columns.
const THROTTLE_OUT: i64 = 1;
/// Rule 4: the steps a tube's number keeps clear of either end of the stretch it stands on.
const NUMBER_CLEAR: i64 = 1;
/// Rules 5 to 7: the most tubes a column draws (two working lines of two tubes each, or two lines and two exhausts).
const MOST_TUBES: usize = 4;
/// Rule 9: how far a column's texts reach outside its working ports, in half steps: 4½ steps, so that the columns of
/// neighbouring positions of an 11-step terminal keep their texts in spans that touch and never overlap.
const TEXT_OUT: i64 = 9;

/// Which working port drives the actuator's port A (rule 3, `extends`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Extends {
    /// Port 4, the port solenoid 14 pressurises.
    #[default]
    With14,
    /// Port 2: the actuator is mirrored left to right (rule 2).
    With12,
}

/// The speed control of a column (rule 12, `speed`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Speed {
    /// None.
    #[default]
    None,
    /// One-way flow controls in the working lines (rule 6).
    FlowControls,
    /// Throttles at exhaust ports 5 and 3 of a stand-alone valve (rule 7).
    ExhaustThrottles,
}

/// A port of the valve as its page draws it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ValvePort {
    /// Its role.
    pub role: FluidPortRole,
    /// The valve function's CP index.
    pub idx: u16,
    /// Where the page draws it.
    pub at: Pt2,
    /// The direction a tube leaves it in; `None` when unknown.
    pub dir: Option<Dir4>,
    /// How far its name reaches beyond it along its tube ([`name_reach`]).
    pub reach: Nm,
}

/// The sizes of the texts a column's rows make room for (rule 4), as rule 11 measures a text: an em high, 0.6 em
/// a character.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ColumnTexts {
    /// The length of the longest number a tube of the column can print; nothing where tubes print none.
    pub number: Nm,
    /// The em of a port's name.
    pub name: Nm,
}

impl ColumnTexts {
    /// The texts of a column on `page`: its tubes' numbers under the scheme `page_counter`, `{page}.{counter}` with a
    /// counter up to the page's numbered lines and the column's own (N-FL-5 gives each the lowest free one), in the
    /// style of a wire's number; the ports' names in a CP designation's style.
    pub fn of(q: &Q, page: Id<Page>) -> ColumnTexts {
        let name = name_em(q);
        let counted = q.project().settings.fluid.line_tags == Some(ew_schema::LineTagScheme::PageCounter);
        let label = q.pages().get(page).map(|p| crate::folio_label(p));
        let (true, Some(label)) = (counted, label) else {
            return ColumnTexts {
                number: Nm::ZERO,
                name,
            };
        };
        let held = q
            .idx()
            .connections_by_page(page)
            .filter_map(|c| q.connections().get(c))
            .filter(|c| matches!(c.number, ew_schema::NumberSpec::Assigned(_)))
            .count();
        let chars = label.chars().count() + 1 + (held + MOST_TUBES).to_string().len();
        ColumnTexts {
            number: Nm(text_length(style_em(q, ew_schema::MARKER_STYLE), chars)),
            name,
        }
    }
}

/// The em of a port's name: a CP designation's style.
fn name_em(q: &Q) -> Nm {
    Nm(style_em(
        q,
        ew_schema::slot_default_style(false, &SlotKind::CpDesignation(0)),
    ))
}

/// How far the name of a port at `at` reaches beyond it along a tube that leaves it towards `dir` (rule 4): its
/// anchor `anchor`'s distance past the port and an em `em` beyond it; nothing without a name.
fn name_reach(at: Pt2, dir: Option<&Dir4>, anchor: Option<Pt2>, em: Nm) -> Nm {
    let (Some(anchor), Some(dir)) = (anchor, dir) else {
        return Nm::ZERO;
    };
    let (dx, dy) = (anchor.x.0 - at.x.0, anchor.y.0 - at.y.0);
    let past = match dir {
        Dir4::Up => -dy,
        Dir4::Down => dy,
        Dir4::Left => -dx,
        Dir4::Right => dx,
        _ => return Nm::ZERO,
    };
    Nm(past.saturating_add(em.0).max(0))
}

/// The name slot of symbol CP `cp`: its slot index and the slot.
fn name_slot<'a>(symbol: &'a SymbolDef, cp: &SymbolCp) -> Option<(u16, &'a ew_schema::TextSlot)> {
    symbol
        .text_slots
        .iter()
        .enumerate()
        .find_map(|(i, s)| match s.kind {
            SlotKind::CpDesignation(idx) if idx == cp.idx => Some((u16::try_from(i).ok()?, s)),
            _ => None,
        })
}

/// How far the name of `cp`, a CP of `symbol` placed at `pos` in `orient` and showing its slots as drawn, reaches
/// beyond its port ([`name_reach`]).
fn placed_reach(symbol: &SymbolDef, cp: &SymbolCp, pos: Pt2, orient: Orient2, em: Nm) -> Nm {
    let place = |p: Pt2| pos.checked_add(orient.checked_apply(p)?);
    let anchor = name_slot(symbol, cp)
        .filter(|(_, s)| s.visible)
        .and_then(|(_, s)| place(s.pos));
    match place(cp.pos) {
        Some(at) => name_reach(at, oriented_dir(&cp.dir, orient).as_ref(), anchor, em),
        None => Nm::ZERO,
    }
}

/// The valve a column stands on (rule 1): its page, the page's grid and its fluid ports as drawn.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ValveFrame {
    /// The page the valve is drawn on.
    pub page: Id<Page>,
    /// The page's grid.
    pub grid: Grid,
    /// The working, exhaust and supply ports, in CP order.
    pub ports: Vec<ValvePort>,
}

impl ValveFrame {
    /// The frame of a valve drawn with `symbol` at `pos` in `orient` on `page` of `grid`, whose function's CPs have the
    /// roles `roles` (`(idx, role)`), its slots shown as the symbol draws them and its ports' names `name` em high.
    pub fn of_symbol(
        page: Id<Page>,
        grid: Grid,
        symbol: &SymbolDef,
        (pos, orient): (Pt2, Orient2),
        roles: &[(u16, FluidPortRole)],
        name: Nm,
    ) -> ValveFrame {
        let ports = roles
            .iter()
            .filter_map(|(idx, role)| {
                let cp = symbol.cps.as_slice().iter().find(|c| c.fn_cp == *idx)?;
                let at = grid.settle_point(pos.checked_add(orient.checked_apply(cp.pos)?)?);
                Some(ValvePort {
                    role: role.clone(),
                    idx: *idx,
                    at,
                    dir: oriented_dir(&cp.dir, orient),
                    reach: placed_reach(symbol, cp, pos, orient, name),
                })
            })
            .collect();
        ValveFrame { page, grid, ports }
    }

    /// The port of `role`.
    pub fn port(&self, role: &FluidPortRole) -> Option<&ValvePort> {
        self.ports.iter().find(|p| p.role == *role)
    }

    /// The working ports, port 4 first.
    fn working(&self) -> Vec<&ValvePort> {
        [FluidPortRole::Working4, FluidPortRole::Working2]
            .iter()
            .filter_map(|r| self.port(r))
            .collect()
    }

    /// Whether the valve has a working port: whether a column can drive anything from it.
    pub fn has_working_port(&self) -> bool {
        !self.working().is_empty()
    }

    /// Rule 9: the span across the page a column of this valve keeps its texts in, as page x: from [`TEXT_OUT`] half
    /// steps left of W4 to as far right of W2 (a valve's one working port taken as W4, a port 2 alone as W2). It is the
    /// valve's alone: what a neighbour holds never moves it. `None` without a working port.
    pub fn text_span(&self) -> Option<(Nm, Nm)> {
        let col = |p: &ValvePort| self.grid.snap(p.at.x);
        let w4 = match (
            self.port(&FluidPortRole::Working4),
            self.port(&FluidPortRole::Working2),
        ) {
            (Some(p), _) => col(p),
            (None, Some(p)) => col(p) - 2,
            (None, None) => return None,
        };
        let out = i64::try_from(
            i128::from(TEXT_OUT) * i128::from(self.grid.num()) / (2 * i128::from(self.grid.den())),
        )
        .ok()?;
        Some((
            Nm(self.grid.at(w4)?.0.checked_sub(out)?),
            Nm(self.grid.at(w4 + 2)?.0.checked_add(out)?),
        ))
    }
}

/// Why a valve has no frame for a column ([`valve_frame`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FrameMisfit {
    /// The valve is drawn on no fluid page.
    NotDrawn,
}

/// The fluid representation a column of `valve` stands on and its page: the one place that says on which page a
/// valve's column stands. A valve in a cell of a terminal drawn as its positions stands on the page of the part that
/// holds the cell (`crate::cell_part`), where its symbol is seated; any other valve on its main representation's page.
pub fn column_rep(q: &Q, valve: Id<Device>) -> Option<(Id<Representation>, Id<Page>)> {
    let fluid = |rid: Id<Representation>| {
        q.reps()
            .get(rid)
            .filter(|r| r.rep_type == ew_schema::RepType::Fluid)
            .map(|r| (rid, r.page))
    };
    let device = q.devices().get(valve)?;
    if let (Some(module), Some(position)) = (device.parent, device.position)
        && let Some(&terminal) = crate::parent_chain(q, valve).last()
        && let Some(cell) = crate::terminal_cells(q, terminal)
            .iter()
            .position(|c| c.module == module && c.position == position)
        && let Some(part) = crate::cell_part(q, terminal, cell)
    {
        let main = (*q.get::<MainFunction>(valve))?;
        return q
            .idx()
            .reps_of_function(main)
            .filter_map(fluid)
            .find(|(_, page)| *page == part.page);
    }
    fluid((*q.get::<MainRep>(valve))?)
}

/// The frame of `valve` as the project draws it (rule 1): its main function's fluid ports where its representation on
/// a fluid page draws them ([`column_rep`]), with how far their names reach.
pub fn valve_frame(q: &Q, valve: Id<Device>) -> Result<ValveFrame, FrameMisfit> {
    let (rid, page) = column_rep(q, valve).ok_or(FrameMisfit::NotDrawn)?;
    let main = (*q.get::<MainFunction>(valve)).ok_or(FrameMisfit::NotDrawn)?;
    let rep = q.reps().get(rid).ok_or(FrameMisfit::NotDrawn)?;
    let (symbol, rep) = crate::drawn(q, rep).ok_or(FrameMisfit::NotDrawn)?;
    let grid = page_grid(q, page);
    let em = name_em(q);
    let frame = crate::text_frame(&rep, &symbol);
    let ports = q
        .get::<FunctionCps>(main)
        .iter()
        .filter_map(|c| {
            let role = c.port_role.clone()?;
            let (at, dir) = crate::rep_cp_end(&rep, &symbol, grid, main, c.idx)?;
            let anchor = symbol
                .cps
                .as_slice()
                .iter()
                .find(|s| s.fn_cp == c.idx)
                .and_then(|cp| name_slot(&symbol, cp))
                .filter(|(i, _)| slot_shown(&rep, &symbol, *i))
                .and_then(|(i, s)| {
                    let over = rep.text_slots.iter().find(|o| o.slot == i).and_then(|o| o.pos);
                    frame.place(over.unwrap_or(s.pos))
                });
            let reach = name_reach(at, dir.as_ref(), anchor, em);
            Some(ValvePort {
                role,
                idx: c.idx,
                at,
                dir,
                reach,
            })
        })
        .collect();
    Ok(ValveFrame { page, grid, ports })
}

/// A symbol the column places, with the function CPs it draws as its ports, in the order the rules read them: an
/// actuator's `consumer` ports A and B, a flow control's or a throttle's port that faces the actuator or the valve's
/// exhaust port and the other ([`facing`]).
#[derive(Clone, Copy, Debug)]
pub struct ColumnSymbol<'a> {
    /// The symbol.
    pub symbol: &'a SymbolDef,
    /// The function CP indices of its ports.
    pub ports: &'a [u16],
}

impl ColumnSymbol<'_> {
    /// The symbol CP that draws port `i` of [`Self::ports`].
    fn cp(&self, i: usize) -> Option<&SymbolCp> {
        let idx = *self.ports.get(i)?;
        self.symbol.cps.as_slice().iter().find(|c| c.fn_cp == idx)
    }
}

/// What a column is asked to hold (rule 12).
#[derive(Clone, Copy, Debug)]
pub struct ColumnChoice<'a> {
    /// The actuator's main symbol.
    pub actuator: ColumnSymbol<'a>,
    /// Which working port drives port A.
    pub extends: Extends,
    /// The speed control.
    pub speed: Speed,
    /// The flow control's or the throttle's symbol, with `speed` other than none.
    pub speed_symbol: Option<ColumnSymbol<'a>>,
    /// Whether the first port of `speed_symbol` stands in the port it faces, so that the line there is a joint and no
    /// tube (doc 11 §2.8 rule 18).
    pub joint: bool,
}

/// A piece of a column: its actuator, or its speed control's `i`-th device (the flow control of the line of port A
/// first, a throttle at port 5 first).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Piece {
    /// The actuator.
    Actuator,
    /// A flow control or a throttle.
    Speed(usize),
}

/// A symbol the column places.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Placed {
    /// What it is.
    pub piece: Piece,
    /// Its insertion point, on the page's grid.
    pub pos: Pt2,
    /// Its orientation.
    pub orient: Orient2,
}

/// One end of a column's tube.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TubeEnd {
    /// The valve's CP `idx`.
    Valve(u16),
    /// CP `idx` of a piece's function.
    Piece(Piece, u16),
}

/// One tube of a column, from `a` to `b` along `route` (both ends included).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColumnTube {
    /// The end it starts at.
    pub a: TubeEnd,
    /// The end it ends at.
    pub b: TubeEnd,
    /// The route, its ends included.
    pub route: Vec<Pt2>,
    /// Whether it is a joint ([`ColumnChoice::joint`]), no tube.
    pub joint: bool,
}

/// A column: the symbols it places, its tubes and the working port it closes (rule 8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Column {
    /// The symbols, the actuator first.
    pub placed: Vec<Placed>,
    /// The tubes, port A's line first, then the joints.
    pub tubes: Vec<ColumnTube>,
    /// The valve CP closed with a blanking plug: the other working port of a single-acting actuator.
    pub plug: Option<u16>,
}

/// Why a column cannot be drawn from a valve (rule 19), before it is placed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ColumnMisfit {
    /// The valve has no working port.
    NoWorkingPort,
    /// The valve's working ports point `0`, not up.
    NotUpright(Dir4),
    /// The actuator has this many ports a valve drives (none, or more than two).
    PortCount(usize),
    /// The actuator has two ports and the valve one working port.
    OneWorkingPort,
    /// A place lies beyond the page's coordinates.
    Overflow,
}

/// The orientation that turns a direction `d` to point `to` by the fewest quarter turns, counter-clockwise first;
/// `None` for an unknown direction.
fn turn_to(d: &Dir4, to: &Dir4) -> Option<Orient2> {
    [Orient2::R0, Orient2::R270, Orient2::R90, Orient2::R180]
        .into_iter()
        .find(|o| oriented_dir(d, *o).as_ref() == Some(to))
}

/// `o`, then mirrored left to right on the page.
fn mirrored(o: Orient2) -> Orient2 {
    o.then(Orient2::M0)
}

/// The least and greatest corners of a symbol's graphics (else its CPs) under `orient`, relative to its insertion point.
fn turned_bounds(symbol: &SymbolDef, orient: Orient2) -> Option<(Pt2, Pt2)> {
    let points: Vec<Pt2> = match symbol.graphic_bounds() {
        Some((lo, hi)) => vec![lo, hi, Pt2::new(lo.x, hi.y), Pt2::new(hi.x, lo.y)],
        None => symbol.cps.as_slice().iter().map(|c| c.pos).collect(),
    };
    let turned: Vec<Pt2> = points
        .into_iter()
        .map(|p| orient.checked_apply(p))
        .collect::<Option<_>>()?;
    let lo = Pt2::new(
        turned.iter().map(|p| p.x).min()?,
        turned.iter().map(|p| p.y).min()?,
    );
    let hi = Pt2::new(
        turned.iter().map(|p| p.x).max()?,
        turned.iter().map(|p| p.y).max()?,
    );
    Some((lo, hi))
}

/// A route with its repeated and its straight-through vertices left out.
fn tidy(points: Vec<Pt2>) -> Vec<Pt2> {
    let mut out: Vec<Pt2> = Vec::with_capacity(points.len());
    for p in points {
        if out.last() == Some(&p) {
            continue;
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            if (a.x == b.x && b.x == p.x) || (a.y == b.y && b.y == p.y) {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// The grid of a column: columns and rows counted from row 0 upward.
struct Steps {
    grid: Grid,
    row0: i64,
}

impl Steps {
    fn col(&self, x: Nm) -> i64 {
        self.grid.snap(x)
    }

    fn row(&self, y: Nm) -> i64 {
        self.row0 - self.grid.snap(y)
    }

    fn x(&self, col: i64) -> Result<Nm, ColumnMisfit> {
        self.grid.at(col).ok_or(ColumnMisfit::Overflow)
    }

    fn y(&self, row: i64) -> Result<Nm, ColumnMisfit> {
        self.grid.at(self.row0 - row).ok_or(ColumnMisfit::Overflow)
    }

    /// The page point of `local`, a turned point of a symbol placed at `at`, as the page draws it (the sum of
    /// `crate::rep_point`).
    fn point(&self, at: Pt2, local: Pt2) -> Result<Pt2, ColumnMisfit> {
        Ok(self.grid.settle_point(add(at, local)?))
    }

    /// A point snapped onto the grid.
    fn on_grid(&self, p: Pt2) -> Result<Pt2, ColumnMisfit> {
        let x = self.grid.at(self.grid.snap(p.x)).ok_or(ColumnMisfit::Overflow)?;
        let y = self.grid.at(self.grid.snap(p.y)).ok_or(ColumnMisfit::Overflow)?;
        Ok(Pt2::new(x, y))
    }

    /// The whole steps a length `d` takes, rounded up.
    fn steps(&self, d: Nm) -> i64 {
        let (num, den) = (i128::from(self.grid.num()), i128::from(self.grid.den()));
        let n = (i128::from(d.0.max(0)) * den + num - 1) / num.max(1);
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    /// Rule 5: the rows a line runs from a port whose name reaches `reach` before it turns across: past the name.
    fn turn(&self, reach: Nm, least: i64) -> i64 {
        self.steps(reach).max(least)
    }

    /// Rule 4: the rows a straight stretch of tube rises between ends whose names reach `lo` and `hi` along it: room for
    /// a number `number` long at its middle, [`NUMBER_CLEAR`] and the names clear of either end; without a number, for
    /// the names.
    fn rise(&self, number: Nm, lo: Nm, hi: Nm) -> i64 {
        if number.0 <= 0 {
            return self.steps(Nm(lo.0.saturating_add(hi.0))).max(1);
        }
        let clear = self.grid.at(NUMBER_CLEAR).unwrap_or(Nm::ZERO);
        let need = number
            .0
            .saturating_add(lo.max(clear).0)
            .saturating_add(hi.max(clear).0);
        self.steps(Nm(need))
    }

    /// The rows a joint's stretch rises (doc 11 §2.8 rule 18): past the name `reach` of the port that goes in,
    /// whichever it is, and the quarter step a page's text keeps from a line and from the name at the stretch's other
    /// end, so that the page prints the name at its port and not on the symbol.
    fn joint_rise(&self, reach: Nm) -> i64 {
        let clear = self.grid.nm_of_tick(1, 4).unwrap_or(Nm::ZERO);
        self.steps(Nm(reach.0.saturating_add(clear.0))).max(1)
    }
}

/// `a + b`, or the overflow misfit.
fn add(a: Pt2, b: Pt2) -> Result<Pt2, ColumnMisfit> {
    a.checked_add(b).ok_or(ColumnMisfit::Overflow)
}

/// `a − b`, or the overflow misfit.
fn sub(a: Pt2, b: Pt2) -> Result<Pt2, ColumnMisfit> {
    a.checked_sub(b).ok_or(ColumnMisfit::Overflow)
}

/// A speed device standing upright (rule 6): turned so that its first port points up; its turn and its two ports
/// relative to its insertion point.
fn upright(s: &ColumnSymbol<'_>) -> Result<(Orient2, Pt2, Pt2), ColumnMisfit> {
    let (p1, p2) = (s.cp(0), s.cp(1));
    let orient = p1.and_then(|c| turn_to(&c.dir, &Dir4::Up)).unwrap_or(Orient2::R0);
    let turned = |c: Option<&SymbolCp>| -> Result<Pt2, ColumnMisfit> {
        let c = c.ok_or(ColumnMisfit::Overflow)?;
        orient.checked_apply(c.pos).ok_or(ColumnMisfit::Overflow)
    };
    Ok((orient, turned(p1)?, turned(p2)?))
}

/// The column of `choice` on the valve of `frame` (rules 1 to 8; see the module documentation), its rows high enough for
/// the texts `texts` (rule 4). Its places are grid points of the page, the ends of its routes the ports' own points.
pub fn drive_column(
    frame: &ValveFrame,
    choice: &ColumnChoice<'_>,
    texts: &ColumnTexts,
) -> Result<Column, ColumnMisfit> {
    let working = frame.working();
    let (Some(first), w4) = (working.first(), frame.port(&FluidPortRole::Working4)) else {
        return Err(ColumnMisfit::NoWorkingPort);
    };
    if let Some(d) = working
        .iter()
        .filter_map(|p| p.dir.clone())
        .find(|d| *d != Dir4::Up)
    {
        return Err(ColumnMisfit::NotUpright(d));
    }
    let w2 = frame.port(&FluidPortRole::Working2);
    let n = choice.actuator.ports.len();
    if !(1..=2).contains(&n) {
        return Err(ColumnMisfit::PortCount(n));
    }
    if n == 2 && working.len() < 2 {
        return Err(ColumnMisfit::OneWorkingPort);
    }
    // Rule 3: the extend port drives port A; on one working port that port is the extend port (rule 8).
    let (extend, other) = match (w4, w2, choice.extends) {
        (Some(a), Some(b), Extends::With14) => (a, Some(b)),
        (Some(a), Some(b), Extends::With12) => (b, Some(a)),
        _ => (*first, None),
    };
    let s = Steps {
        grid: frame.grid,
        row0: frame.grid.snap(extend.at.y),
    };
    // The column a line's flow control (or a valve port's throttle) stands on: one step outside its working port.
    let outer = |p: &ValvePort, by: i64| -> i64 {
        let c = s.col(p.at.x);
        if p.role == FluidPortRole::Working2 {
            c + by
        } else {
            c - by
        }
    };

    // Rule 5: the lines, port A's from the extend port first, and the row they turn across on above the valve: past
    // the names of the ports they leave.
    let lines: Vec<(&ValvePort, usize)> = std::iter::once((extend, 0))
        .chain(other.filter(|_| n == 2).map(|o| (o, 1)))
        .collect();
    let turn_row = s.turn(
        lines.iter().map(|(v, _)| v.reach).max().unwrap_or_default(),
        TURN_ROW,
    );
    // The reach of port `i` of a speed device standing upright in `orient` (rule 4).
    let speed_reach = |sym: &ColumnSymbol<'_>, orient: Orient2, i: usize| {
        sym.cp(i).map_or(Nm::ZERO, |c| {
            placed_reach(sym.symbol, c, Pt2::default(), orient, texts.name)
        })
    };

    // The rows of the stretch at the speed device's first port, whose name reaches `reach`: a joint prints no number.
    let first_rise = |reach: Nm| {
        if choice.joint {
            s.joint_rise(reach)
        } else {
            s.rise(texts.number, reach, Nm::ZERO)
        }
    };

    // Rule 6: the flow controls' rows, before the actuator's height (rule 4): the lower port a rise above the turn, the
    // upper its body above that, and the turn back to the actuator a rise above the upper port.
    let flow = match (choice.speed, &choice.speed_symbol) {
        (Speed::FlowControls, Some(sym)) => Some((sym, upright(sym)?)),
        _ => None,
    };
    let flow_rows = flow.as_ref().map(|(sym, (o, p1, p2))| {
        let port2 = turn_row + s.rise(texts.number, Nm::ZERO, speed_reach(sym, *o, 1));
        let port1 = port2 + s.grid.snap(p2.y - p1.y).max(1);
        (port2, port1 + first_rise(speed_reach(sym, *o, 0)))
    });

    // Rule 2: the actuator's turn.
    let act = &choice.actuator;
    let cps: Vec<&SymbolCp> = (0..n).filter_map(|i| act.cp(i)).collect();
    if cps.len() != n {
        return Err(ColumnMisfit::PortCount(cps.len()));
    }
    let one_way = cps.windows(2).all(|w| w[0].dir == w[1].dir);
    let turn = if one_way {
        turn_to(&cps[0].dir, &Dir4::Down).unwrap_or(Orient2::R0)
    } else {
        Orient2::R0
    };
    let orient = match choice.extends {
        Extends::With12 if other.is_some() => mirrored(turn),
        _ => turn,
    };
    let (lo, hi) = turned_bounds(act.symbol, orient).ok_or(ColumnMisfit::Overflow)?;
    let ports: Vec<(Pt2, Option<Dir4>)> = cps
        .iter()
        .map(|c| {
            let at = orient.checked_apply(c.pos).ok_or(ColumnMisfit::Overflow)?;
            Ok((at, oriented_dir(&c.dir, orient)))
        })
        .collect::<Result<_, ColumnMisfit>>()?;
    // Rule 3: port A on the extend port's column; a symbol whose ports point two ways with its middle on W4 + 1.
    let x = if one_way {
        Nm(s.x(s.col(extend.at.x))?.0 - ports[0].0.x.0)
    } else {
        let w4c = s.col(w4.unwrap_or(extend).at.x);
        Nm(s.x(w4c + MIDDLE_OUT)?.0 - (lo.x.0 + hi.x.0) / 2)
    };
    // Rule 4: its lowest point (its outline's or a port's) past its ports' names above the turn back from the flow
    // controls; without them a rise above the turn, on row 4 at least.
    let reach = cps
        .iter()
        .map(|c| placed_reach(act.symbol, c, Pt2::default(), orient, texts.name))
        .max()
        .unwrap_or_default();
    let lowest = ports.iter().map(|p| p.0.y).fold(hi.y, Nm::max);
    let row = match flow_rows {
        Some((_, back)) => back + s.turn(reach, TURN_ROW),
        None => (turn_row + s.rise(texts.number, Nm::ZERO, reach)).max(ACTUATOR_ROW),
    };
    let pos = s.on_grid(Pt2::new(x, Nm(s.y(row)?.0 - lowest.0)))?;
    let mut placed = vec![Placed {
        piece: Piece::Actuator,
        pos,
        orient,
    }];
    let (left, right) = (Nm(pos.x.0 + lo.x.0), Nm(pos.x.0 + hi.x.0));

    let mut tubes = Vec::new();
    for (i, (valve, k)) in lines.iter().enumerate() {
        let (local, dir) = &ports[*k];
        let port = s.point(pos, *local)?;
        // The approach column: the port's own for a port that points down, one step outside the actuator for one
        // that points sideways.
        let approach = match dir {
            Some(Dir4::Left) => s.x(s.col(left) - APPROACH_OUT)?,
            Some(Dir4::Right) => s.x(s.col(right) + APPROACH_OUT)?,
            _ => port.x,
        };
        let a_end = TubeEnd::Piece(Piece::Actuator, act.ports[*k]);
        let into = |from: Pt2, turn: Nm| {
            tidy(vec![
                from,
                Pt2::new(from.x, turn),
                Pt2::new(approach, turn),
                Pt2::new(approach, port.y),
                port,
            ])
        };
        match (&flow, flow_rows) {
            (Some((sym, (fo, p1, p2))), Some((port2, back))) => {
                let col = outer(valve, FLOW_CONTROL_OUT);
                let at = s.on_grid(sub(Pt2::new(s.x(col)?, s.y(port2)?), *p2)?)?;
                let piece = Piece::Speed(i);
                placed.push(Placed {
                    piece,
                    pos: at,
                    orient: *fo,
                });
                let (top, bottom) = (s.point(at, *p1)?, s.point(at, *p2)?);
                let turn = s.y(turn_row)?;
                tubes.push(ColumnTube {
                    a: TubeEnd::Valve(valve.idx),
                    b: TubeEnd::Piece(piece, sym.ports[1]),
                    route: tidy(vec![
                        valve.at,
                        Pt2::new(valve.at.x, turn),
                        Pt2::new(bottom.x, turn),
                        bottom,
                    ]),
                    joint: false,
                });
                tubes.push(ColumnTube {
                    a: TubeEnd::Piece(piece, sym.ports[0]),
                    b: a_end,
                    route: into(top, s.y(back)?),
                    joint: choice.joint,
                });
            }
            _ => tubes.push(ColumnTube {
                a: TubeEnd::Valve(valve.idx),
                b: a_end,
                route: into(valve.at, s.y(turn_row)?),
                joint: false,
            }),
        }
    }

    // Rule 7: a throttle under each exhaust port, its lower port open: the line drops past the port's name, turns out
    // and drops a rise to the throttle's upper port.
    if let (Speed::ExhaustThrottles, Some(sym)) = (choice.speed, &choice.speed_symbol) {
        let (to, p1, _) = upright(sym)?;
        let rise = first_rise(speed_reach(sym, to, 0));
        let exhausts = [
            (FluidPortRole::Exhaust5, w4, -THROTTLE_OUT),
            (FluidPortRole::Exhaust3, w2, THROTTLE_OUT),
        ];
        let mut k = 0;
        for (role, working, by) in exhausts {
            let Some(e) = frame.port(&role) else {
                continue;
            };
            let col = s.col(working.map_or(e.at.x, |w| w.at.x)) + by;
            let row = s.row(e.at.y);
            let drop = s.turn(e.reach, EXHAUST_TURN);
            let at = s.on_grid(sub(Pt2::new(s.x(col)?, s.y(row - drop - rise)?), p1)?)?;
            let piece = Piece::Speed(k);
            k += 1;
            placed.push(Placed {
                piece,
                pos: at,
                orient: to,
            });
            let top = s.point(at, p1)?;
            let turn = s.y(row - drop)?;
            tubes.push(ColumnTube {
                a: TubeEnd::Valve(e.idx),
                b: TubeEnd::Piece(piece, sym.ports[0]),
                route: tidy(vec![e.at, Pt2::new(e.at.x, turn), Pt2::new(top.x, turn), top]),
                joint: choice.joint,
            });
        }
    }

    // Rule 8: a single-acting actuator's other working port is closed.
    let plug = other.filter(|_| n == 1).map(|o| o.idx);
    // The tubes first, so that their numbers follow one another.
    tubes.sort_by_key(|t: &ColumnTube| t.joint);
    Ok(Column { placed, tubes, plug })
}

/// What owns an item of the fit (rule 11).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FitOwner {
    /// A device's symbol or one of its texts.
    Device(Id<Device>),
    /// A tube (or another connection) of the page.
    Tube(Id<Connection>),
    /// A free text of the page.
    Text,
}

/// The shape of an item of the fit (rule 11).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FitShape {
    /// A symbol's graphics (or a mark's square).
    Body(Rect),
    /// A text, taken as a box: an em high, 0.6 em per character.
    Text(Rect),
    /// A tube's segment.
    Segment(Pt2, Pt2),
}

impl FitShape {
    /// The rectangle it covers (a segment's, of no width).
    pub fn rect(self) -> Rect {
        match self {
            FitShape::Body(r) | FitShape::Text(r) => r,
            FitShape::Segment(a, b) => Rect::from_points(a, b),
        }
    }
}

/// One item of the fit: its shape and what owns it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FitItem {
    /// What owns it.
    pub owner: FitOwner,
    /// Its shape.
    pub shape: FitShape,
}

/// The em of a text style, as §3.4 rule 3 reads it (3.5 mm where the project names none).
fn style_em(q: &Q, style: &str) -> i64 {
    crate::text_styles(q)
        .iter()
        .find(|s| s.key.as_str() == style)
        .map_or(3_500_000, |s| s.em.0)
}

/// The height of one line of a text style ([`crate::line_height`]), its em as [`style_em`] reads it.
fn style_line(q: &Q, style: &str) -> Nm {
    let styles = crate::text_styles(q);
    let face = (styles.iter().find(|s| s.key.as_str() == style)).map_or(&Typeface::Standard, |s| &s.face);
    crate::line_height(Nm(style_em(q, style)), face)
}

/// The length of a text of `chars` characters, `em` high (rule 11): 0.6 em a character.
fn text_length(em: i64, chars: usize) -> i64 {
    em.saturating_mul(6)
        .saturating_mul(i64::try_from(chars).unwrap_or(i64::MAX))
        / 10
}

/// A text's longest line in characters, and the height of its lines for an `em` of its style: an em for one, and a line
/// spacing of 1.2 em for each further one.
fn text_measure(em: i64, text: &str) -> (usize, i64) {
    let chars = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    let further = i64::try_from(text.lines().count().saturating_sub(1)).unwrap_or(0);
    (chars, em.saturating_add(em.saturating_mul(12 * further) / 10))
}

/// The box of the text `text` at `anchor`, of one line or several ([`text_measure`]), as [`text_box`] lays one line.
fn lined_box(anchor: Pt2, into: (i64, i64), em: i64, text: &str, vertical: bool) -> Rect {
    let (chars, high) = text_measure(em, text);
    laid_box(anchor, into, (text_length(em, chars), high), vertical)
}

/// The box of a text of `chars` characters at `anchor`, `em` high: it lies on the side of the anchor `into` points to
/// (`-1`, `0` or `1` per axis: before, centred on, after), along x, or along y for an upright text (`vertical`).
pub(crate) fn text_box(anchor: Pt2, into: (i64, i64), em: i64, chars: usize, vertical: bool) -> Rect {
    laid_box(anchor, into, (text_length(em, chars), em), vertical)
}

/// The box of a text `long` along its line and `high` across it, at `anchor` as [`text_box`] lays it.
fn laid_box(anchor: Pt2, into: (i64, i64), (long, high): (i64, i64), vertical: bool) -> Rect {
    let (w, h) = if vertical { (high, long) } else { (long, high) };
    let span = |at: i64, size: i64, side: i64| match side.signum() {
        1 => (at, at.saturating_add(size)),
        -1 => (at.saturating_sub(size), at),
        _ => (at.saturating_sub(size / 2), at.saturating_add(size / 2)),
    };
    let (x0, x1) = span(anchor.x.0, w, into.0);
    let (y0, y1) = span(anchor.y.0, h, into.1);
    Rect::from_points(Pt2::new(Nm(x0), Nm(y0)), Pt2::new(Nm(x1), Nm(y1)))
}

/// The direction from a text's anchor into its box, per axis, of an alignment.
pub(crate) fn into_of(align: &Align) -> (i64, i64) {
    match align {
        Align::TopLeft => (1, 1),
        Align::TopCentre => (0, 1),
        Align::TopRight => (-1, 1),
        Align::MiddleLeft => (1, 0),
        Align::Centre | Align::Unknown(_) => (0, 0),
        Align::MiddleRight => (-1, 0),
        Align::BottomLeft | Align::BaselineLeft => (1, -1),
        Align::BottomCentre | Align::BaselineCentre => (0, -1),
        Align::BottomRight | Align::BaselineRight => (-1, -1),
    }
}

/// Whether a text at `angle` reads upward (its readable angle nearer 90° than 0°).
pub(crate) fn reads_upward(angle: Angle2) -> bool {
    let a = angle.normalized().0.rem_euclid(180_000);
    (45_000..135_000).contains(&a)
}

/// The angle a text an override turns to `angle` prints at, and whether the turn of 180° that keeps it readable was
/// applied to reach it: a direction in `(90°, 270°]` is turned half round ([`crate::upright_angle`]).
fn readable(angle: Angle2) -> (Angle2, bool) {
    let a = i64::from(angle.normalized().0);
    let turned = a > 90_000 && a <= 270_000;
    let a = if turned { a - 180_000 } else { a };
    (Angle2(i32::try_from(a.rem_euclid(360_000)).unwrap_or(0)), turned)
}

/// The direction from a text's anchor into its box on the page, per axis, of a slot aligned `align` that an override
/// turns to `angle`, as the page prints it ([`crate::placed_align`] in the representation's own frame): the
/// alignment read along the printed text, reversed by the turn that keeps it readable; a text reading upward runs up
/// the page with the feet of its glyphs to the right.
fn text_into(align: &Align, angle: Angle2) -> (i64, i64) {
    let (printed, turned) = readable(angle);
    let (ix, iy) = into_of(align);
    let (dx, dy) = if turned { (-ix, -iy) } else { (ix, iy) };
    if reads_upward(printed) {
        (dy, -dx)
    } else {
        (dx, dy)
    }
}

/// The box of the text `text` that slot `i` of `symbol` prints on `rep` (rule 11), and whether it reads upward (else
/// level): an em of its style high (more for a text of several lines, [`text_measure`]) and 0.6 em a character long, at
/// its point (the representation's override of it, else where the page places the slot, [`crate::slot_places`]), on the
/// side of the point its alignment and the turn put it; a slot an override turns lies as the page prints it ([`text_into`]), and the tag of a valve standing in its terminal's cell under that
/// cell ([`crate::seated_tag_at`]). The fit of a column and the place of a sensor's mark measure a symbol's texts by it
/// alone.
pub(crate) fn slot_box(
    q: &Q,
    rep: &Representation,
    symbol: &SymbolDef,
    i: u16,
    text: &str,
) -> Option<(Rect, bool)> {
    let slot = symbol.text_slots.get(usize::from(i))?;
    let em = style_em(q, &slot_style(slot));
    if slot.kind == SlotKind::Tag
        && let Some(at) = crate::seated_tag_at(q, rep.id)
    {
        return Some((
            lined_box(at, into_of(&Align::BottomCentre), em, text, false),
            false,
        ));
    }
    let over = rep.text_slots.iter().find(|o| o.slot == i);
    let frame = crate::text_frame(rep, symbol);
    let (moved, turned) = (over.and_then(|o| o.pos), over.and_then(|o| o.angle));
    let (anchor, into, upward) = match (moved, turned) {
        (_, Some(a)) => (
            frame.place(moved.unwrap_or(slot.pos))?,
            text_into(&slot.align, a),
            reads_upward(readable(a).0),
        ),
        (moved, None) => {
            // Where the page prints it: the other lines of its column that print, and it.
            let line = |n: usize| {
                let n = u16::try_from(n).unwrap_or(u16::MAX);
                crate::slot_line(rep, n, n == i || crate::slot_prints(q, rep, symbol, n))
            };
            let places = crate::slot_places(
                symbol,
                frame.orient,
                |slot| style_line(q, &slot_style(slot)),
                line,
            );
            let (at, align) = places.get(usize::from(i))?;
            let angle = crate::slot_angle(symbol, slot.rot, frame.orient);
            let anchor = match moved {
                Some(pos) => frame.place(pos)?,
                None => frame.origin.checked_add(*at)?,
            };
            (anchor, text_into(align, angle), reads_upward(angle))
        }
    };
    Some((lined_box(anchor, into, em, text, upward), upward))
}

/// The way the lines grow that a text prints beyond those its place holds, in the text's own frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Growth {
    /// Upward: its last lines stand in its place.
    Up,
    /// Downward: its first lines stand in its place.
    Down,
}

/// How a text field's text stands in the place it has ([`field_fit`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FieldFit {
    /// It prints more than its place was made for: the device's value, or more than one line. Its place
    /// is no layout of the symbol's author, so the text placer sets it clear of the symbol's other texts.
    pub overfull: bool,
    /// The way its further lines grow and how many they are, where the text set about its place would lie on the
    /// symbol's tag; `None`: it stands about its place, as its alignment says.
    pub grows: Option<(Growth, usize)>,
    /// Its last line is the device's value: the text keeps its lines, which the fit of a column measures.
    pub value: bool,
}

/// How `text` stands in the place of text slot `i` of `symbol` on `rep` (doc 11 §8.4 rule 3). A place holds one line,
/// the symbol's own as one an override gives (a drive sets it before the second line is typed). Where the text about
/// its place would lie on the symbol's tag `tag`, its further lines grow away from the tag. The page prints by it, and
/// the fit of a column and a sensor's mark measure by it ([`field_box`]).
pub fn field_fit(
    q: &Q,
    rep: &Representation,
    symbol: &SymbolDef,
    i: u16,
    text: &FieldText,
    tag: &str,
) -> FieldFit {
    let further = text.text.lines().count().saturating_sub(1);
    // (On a symbol turned a quarter the page places the slots anew, line under line and away from the tag.)
    let placed_anew =
        !rep.text_slots.iter().any(|o| o.slot == i) && rep.orient.apply(Pt2::new(Nm(1), Nm(0))).x.0 == 0;
    let grows = || {
        let (b, upward) = slot_box(q, rep, symbol, i, &text.text)?;
        let t = crate::tag_slot_shown(rep, symbol).filter(|t| *t != i && !tag.is_empty())?;
        let (t, _) = slot_box(q, rep, symbol, t, tag)?;
        let apart = |a0: Nm, a1: Nm, b0: Nm, b1: Nm| a1 <= b0 || b1 <= a0;
        if apart(b.min().x, b.max().x, t.min().x, t.max().x)
            || apart(b.min().y, b.max().y, t.min().y, t.max().y)
        {
            return None;
        }
        // The middle of the line its place holds against the tag's, down the text (a text reading upward runs down
        // the page's x).
        let (own, _) = slot_box(q, rep, symbol, i, text.text.lines().next()?)?;
        let middle = |r: Rect| {
            if upward {
                r.min().x.0.saturating_add(r.max().x.0)
            } else {
                r.min().y.0.saturating_add(r.max().y.0)
            }
        };
        match middle(t).cmp(&middle(own)) {
            std::cmp::Ordering::Greater => Some((Growth::Up, further)),
            std::cmp::Ordering::Less => Some((Growth::Down, further)),
            std::cmp::Ordering::Equal => None,
        }
    };
    FieldFit {
        overfull: text.value || further > 0,
        grows: if further > 0 && !placed_anew {
            grows()
        } else {
            None
        },
        value: text.value,
    }
}

/// The box of `text` in slot `i` of `symbol` on `rep` ([`slot_box`]), its further lines grown as the page prints them
/// ([`field_fit`]), and whether it reads upward.
pub(crate) fn field_box(
    q: &Q,
    rep: &Representation,
    symbol: &SymbolDef,
    i: u16,
    text: &FieldText,
    tag: &str,
) -> Option<(Rect, bool)> {
    let (b, upward) = slot_box(q, rep, symbol, i, &text.text)?;
    let Some((way, _)) = field_fit(q, rep, symbol, i, text, tag).grows else {
        return Some((b, upward));
    };
    let (own, _) = slot_box(q, rep, symbol, i, text.text.lines().next()?)?;
    // From the edge of the line its place holds that stays, the whole block's height on.
    let along = |r: Rect| {
        if upward {
            (r.min().x.0, r.max().x.0)
        } else {
            (r.min().y.0, r.max().y.0)
        }
    };
    let ((b0, b1), (own0, own1)) = (along(b), along(own));
    let d = match way {
        Growth::Up => own1.saturating_sub(b1),
        Growth::Down => own0.saturating_sub(b0),
    };
    let d = if upward {
        Pt2::new(Nm(d), Nm::ZERO)
    } else {
        Pt2::new(Nm::ZERO, Nm(d))
    };
    Some((Rect::from_points(b.min() + d, b.max() + d), upward))
}

/// The text style of slot `slot`: its own, else its kind's default.
fn slot_style(slot: &TextSlot) -> String {
    slot.style.as_ref().map_or_else(
        || ew_schema::slot_default_style(false, &slot.kind).to_owned(),
        |s| s.as_str().to_owned(),
    )
}

/// Rule 9: where the tag (and an actuator's function text) of a piece of a column stands, as the overrides the column
/// writes on its representation `rep` (drawn with `symbol` for `device`, on the valve of `frame`): each its slot, its
/// point in the representation's frame and its angle, so that the page prints the text where the fit measures it. Each
/// text, taken as rule 11 takes it, keeps inside the valve's span ([`ValveFrame::text_span`]) and a quarter step clear
/// of the body and of the span's edges, so that a column's texts never reach a neighbour's, whatever stands there:
/// - the actuator's tag above its outline and its function text above the tag, level, from the outline's left edge,
///   moved left as far as the span's right edge asks;
/// - a flow control's or a throttle's tag beside its body, on the side away from the column's middle, level and at
///   the body's middle where it is no longer than the room to the span's edge, else turned a quarter, reading upward,
///   its end at most half a step above the body: a longer one (its location before it) reaches further down.
pub fn piece_text_places(
    q: &Q,
    frame: &ValveFrame,
    rep: &Representation,
    symbol: &SymbolDef,
    device: Id<Device>,
    actuator: bool,
) -> Vec<ew_schema::SlotOverride> {
    let (Some((lo, hi)), Some(FitShape::Body(body))) = (
        frame.text_span(),
        rep_fit_items(q, rep, symbol, Some(device), false)
            .first()
            .map(|i| i.shape),
    ) else {
        return Vec::new();
    };
    let step = i64::try_from(i128::from(frame.grid.num()) / i128::from(frame.grid.den().max(1))).unwrap_or(0);
    let clear = step / 4;
    let (lo, hi) = (lo.0 + clear / 2, hi.0 - clear / 2);
    let (b0, b1) = (body.min(), body.max());
    let left = b0.x.0 + b1.x.0 < lo + hi;
    let middle = b0.y.0 + (b1.y.0 - b0.y.0) / 2;
    // The tag as the page prints it (its location where it differs from the page's), the text the fit measures.
    let tag = (*q.get::<crate::DisplayedTag>((device, rep.page))).clone();
    let function = crate::printed_text(q, &crate::auto_function_text(q, device)).to_owned();
    let function = crate::text_with_value(q, rep, symbol, device, &function);
    let tframe = crate::text_frame(rep, symbol);
    let kinds: &[SlotKind] = if actuator {
        &[SlotKind::Tag, SlotKind::FunctionText]
    } else {
        &[SlotKind::Tag]
    };
    let mut bottom = b0.y.0 - clear;
    let mut out = Vec::new();
    for kind in kinds {
        let Some((i, slot)) = (symbol.text_slots.iter().enumerate()).find(|(_, s)| s.kind == *kind) else {
            continue;
        };
        let Ok(i) = u16::try_from(i) else { continue };
        let content = if *kind == SlotKind::Tag {
            &tag
        } else {
            &function.text
        };
        if content.is_empty() || !slot_shown(rep, symbol, i) {
            continue;
        }
        let em = style_em(q, &slot_style(slot));
        let (chars, high) = text_measure(em, content);
        let len = text_length(em, chars);
        let rect = |x0: i64, y0: i64, x1: i64, y1: i64| (x0, y0, x1, y1);
        // The box, whether it stands turned, and the side of its anchor wanted along its line (where the printed text,
        // shorter than its box, begins).
        let (b, upward, want) = if actuator {
            let x0 = if b0.x.0 + len > hi {
                (hi - len).max(lo)
            } else {
                b0.x.0
            };
            let b = rect(x0, bottom - high, x0 + len, bottom);
            bottom -= high + clear;
            (b, false, 1)
        } else {
            let room = if left {
                b0.x.0 - clear - lo
            } else {
                hi - b1.x.0 - clear
            };
            let (near, side) = if left {
                (b0.x.0 - clear, -1)
            } else {
                (b1.x.0 + clear, 1)
            };
            let across = |w: i64| if left { (near - w, near) } else { (near, near + w) };
            if len <= room {
                let (x0, x1) = across(len);
                (rect(x0, middle - em / 2, x1, middle + em / 2), false, side)
            } else {
                let (x0, x1) = across(em);
                let top = (middle - len / 2).max(b0.y.0 - step / 2);
                (rect(x0, top, x1, top + len), true, -1)
            }
        };
        let angles: [i32; 2] = if upward { [90_000, 270_000] } else { [0, 180_000] };
        let into_of_angle = |a: i32| text_into(&slot.align, Angle2(a));
        let along = |into: (i64, i64)| if upward { into.1 } else { into.0 };
        let angle = angles
            .into_iter()
            .find(|a| along(into_of_angle(*a)) == want)
            .unwrap_or(angles[0]);
        let into = into_of_angle(angle);
        let end = |d: i64, a: i64, z: i64| match d.signum() {
            1 => a,
            -1 => z,
            _ => a + (z - a) / 2,
        };
        let anchor = Pt2::new(Nm(end(into.0, b.0, b.2)), Nm(end(into.1, b.1, b.3)));
        let Some(pos) = anchor
            .checked_sub(tframe.origin)
            .and_then(|d| tframe.orient.inverse().checked_apply(d))
        else {
            continue;
        };
        let was = rep.text_slots.iter().find(|o| o.slot == i);
        out.push(ew_schema::SlotOverride {
            slot: i,
            pos: Some(pos),
            angle: Some(Angle2(angle)),
            visible: was.and_then(|o| o.visible),
            by_program: true,
            extra: was.map(|o| o.extra.clone()).unwrap_or_default(),
        });
    }
    out
}

/// The fit items of representation `rep` drawn with `symbol` (its symbol copy's item) for `device`: its graphics as a
/// body and, with `texts`, its shown tag, function text and ports' names as text boxes, each on the side of its anchor
/// its alignment and the turn put it.
pub fn rep_fit_items(
    q: &Q,
    rep: &Representation,
    symbol: &SymbolDef,
    device: Option<Id<Device>>,
    texts: bool,
) -> Vec<FitItem> {
    let Some(owner) = device.map(FitOwner::Device) else {
        return Vec::new();
    };
    let grid = page_grid(q, rep.page);
    let mut out = Vec::new();
    let body = match (symbol.graphic_bounds(), &rep.box_) {
        (Some((lo, hi)), _) => Some((lo, hi)),
        (None, Some(b)) if !b.outline.is_empty() => {
            let xs = b.outline.iter().map(|p| p.x);
            let ys = b.outline.iter().map(|p| p.y);
            Some((
                Pt2::new(
                    xs.clone().min().unwrap_or_default(),
                    ys.clone().min().unwrap_or_default(),
                ),
                Pt2::new(xs.max().unwrap_or_default(), ys.max().unwrap_or_default()),
            ))
        }
        _ => None,
    };
    if let Some((lo, hi)) = body {
        let corners: Option<Vec<Pt2>> = [lo, hi, Pt2::new(lo.x, hi.y), Pt2::new(hi.x, lo.y)]
            .into_iter()
            .map(|p| rep_point(rep, grid, p))
            .collect();
        if let Some(c) = corners {
            let r = c
                .iter()
                .skip(1)
                .fold(Rect::from_point(c[0]), |r, p| r.union(Rect::from_point(*p)));
            out.push(FitItem {
                owner,
                shape: FitShape::Body(r),
            });
        }
    }
    if !texts {
        return out;
    }
    let Some(device) = device else {
        return out;
    };
    // The tag as the page prints it (its location where it differs from the page's), the text the fit measures.
    let tag = (*q.get::<crate::DisplayedTag>((device, rep.page))).clone();
    let function = crate::printed_text(q, &crate::auto_function_text(q, device)).to_owned();
    let function = crate::text_with_value(q, rep, symbol, device, &function);
    // The name of symbol CP `idx`: its function CP's designation.
    let name = |idx: u16| -> String {
        let Some(cp) = symbol.cps.as_slice().iter().find(|c| c.idx == idx) else {
            return String::new();
        };
        rep.functions
            .iter()
            .find_map(|f| {
                (q.get::<FunctionCps>(*f).iter())
                    .find(|c| c.idx == cp.fn_cp)
                    .map(|c| c.designation.clone())
            })
            .unwrap_or_default()
    };
    for (i, slot) in symbol.text_slots.iter().enumerate() {
        let Ok(i) = u16::try_from(i) else { continue };
        let of = |text: &str| {
            let shown = !text.is_empty() && slot_shown(rep, symbol, i) && !crate::slot_quiet(q, rep, i);
            shown.then(|| slot_box(q, rep, symbol, i, text)).flatten()
        };
        let found = match slot.kind {
            SlotKind::Tag => of(&tag),
            SlotKind::FunctionText => {
                of(&function.text).and_then(|_| field_box(q, rep, symbol, i, &function, &tag))
            }
            SlotKind::CpDesignation(idx) => of(&name(idx)),
            _ => continue,
        };
        if let Some((b, _)) = found {
            out.push(FitItem {
                owner,
                shape: FitShape::Text(b),
            });
        }
    }
    out
}

/// The box of the number fluid line `c` prints (rule 11): its tube's in the style of a wire's number, beside the
/// middle of its longest straight stretch (the first of equal ones), where the text placer stands it first: right of a
/// vertical stretch, reading upward, above a horizontal one. `None` for a line that prints none.
fn number_box(q: &Q, c: &Connection) -> Option<Rect> {
    if !matches!(c.kind, ew_schema::ConnectionKind::Fluid(_)) {
        return None;
    }
    let tag = crate::tube_tag(q, c.id);
    if tag.is_empty() {
        return None;
    }
    let (_, w) = c
        .route
        .windows(2)
        .filter(|w| w[0] != w[1] && (w[0].x == w[1].x || w[0].y == w[1].y))
        .enumerate()
        .min_by_key(|(i, w)| {
            let length = (w[1].x.0 - w[0].x.0).abs() + (w[1].y.0 - w[0].y.0).abs();
            (std::cmp::Reverse(length), *i)
        })?;
    let (a, b) = (w[0], w[1]);
    let em = style_em(q, ew_schema::MARKER_STYLE);
    let chars = tag.chars().count();
    Some(if a.x == b.x {
        let mid = Pt2::new(a.x, Nm(a.y.0 + (b.y.0 - a.y.0) / 2));
        text_box(mid, (1, 0), em, chars, true)
    } else {
        let mid = Pt2::new(Nm(a.x.0 + (b.x.0 - a.x.0) / 2), a.y);
        text_box(mid, (0, -1), em, chars, false)
    })
}

/// The fit items of `page` (rule 11): each representation's graphics and its shown tag, function text and ports'
/// names, each connection's segments and its number, and each free text, but those of the representations (each with its
/// device) and connections `leave` names (the valve, its terminal and the column itself).
pub fn page_fit_items(
    q: &Q,
    page: Id<Page>,
    leave_rep: &dyn Fn(Id<Representation>, Option<Id<Device>>) -> bool,
    leave_connection: &BTreeSet<Id<Connection>>,
) -> Vec<FitItem> {
    let mut out = Vec::new();
    let mut left_reps: BTreeSet<Id<Representation>> = BTreeSet::new();
    let device_of = |r: &Representation| {
        r.functions
            .first()
            .and_then(|f| q.functions().get(*f))
            .and_then(|f| f.device)
    };
    for rid in q.idx().reps_by_page(page) {
        let Some(rec) = q.reps().get(rid) else {
            continue;
        };
        let device = device_of(rec);
        if leave_rep(rid, device) {
            left_reps.insert(rid);
            continue;
        }
        let Some((symbol, rep)) = crate::drawn(q, rec) else {
            continue;
        };
        out.extend(rep_fit_items(q, &rep, &symbol, device, true));
    }
    for cid in q.idx().connections_by_page(page) {
        if leave_connection.contains(&cid) {
            continue;
        }
        let Some(c) = q.connections().get(cid) else {
            continue;
        };
        out.extend(c.route.windows(2).map(|w| FitItem {
            owner: FitOwner::Tube(cid),
            shape: FitShape::Segment(w[0], w[1]),
        }));
        out.extend(number_box(q, c).map(|r| FitItem {
            owner: FitOwner::Tube(cid),
            shape: FitShape::Text(r),
        }));
    }
    for (_, item) in q.page_items().iter() {
        let PageItemKind::FreeText(t) = &item.kind else {
            continue;
        };
        if item.page != page || t.of.is_some_and(|r| left_reps.contains(&r)) {
            continue;
        }
        let text = crate::free_text(q, page, t);
        if text.is_empty() {
            continue;
        }
        let em = t.height.map_or_else(
            || style_em(q, t.style.as_ref().map_or("text.normal", |s| s.as_str())),
            |h| h.0,
        );
        let into = match t.align {
            Some(TextAlign::Centre) => 0,
            Some(TextAlign::Right) => -1,
            _ => 1,
        };
        let upward = reads_upward(t.angle);
        let into = if upward { (0, -into) } else { (into, 0) };
        out.push(FitItem {
            owner: FitOwner::Text,
            shape: FitShape::Text(text_box(t.at, into, em, text.chars().count(), upward)),
        });
    }
    out
}

/// A side of the page's drawing area.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AreaSide {
    /// The left edge.
    Left,
    /// The right edge.
    Right,
    /// The bottom edge.
    Bottom,
}

/// Why a column does not fit (rule 11).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Misfit {
    /// The column needs `needs` grid steps above row 0 and the drawing area leaves `leaves`.
    Room {
        /// The steps it needs.
        needs: i64,
        /// The steps the area leaves.
        leaves: i64,
    },
    /// The column reaches `steps` grid steps past `side`.
    Past {
        /// The edge.
        side: AreaSide,
        /// How far.
        steps: i64,
    },
    /// The column would cross these things of the page, in the page's order of them, each once.
    Crosses(Vec<FitOwner>),
}

/// The drawing area of `page` in page nm: from the frame grid's origin (its header band) over its columns and rows;
/// `None` without a frame grid.
pub fn drawing_area(q: &Q, page: Id<Page>) -> Option<Rect> {
    let frame = crate::frame_grid(q, page)?;
    let (hn, hd) = frame
        .header_band
        .map_or((0, 1), |h| (i128::from(h.num()), i128::from(h.den())));
    let end = |step: Grid, count: u16| -> Option<Nm> {
        let (n, d) = (i128::from(step.num()), i128::from(step.den()));
        let num = hn
            .checked_mul(d)?
            .checked_add(i128::from(count).checked_mul(n)?.checked_mul(hd)?)?;
        let den = hd.checked_mul(d)?;
        i64::try_from((2 * num + den) / (2 * den)).ok().map(Nm)
    };
    let origin = i64::try_from((2 * hn + hd) / (2 * hd)).ok().map(Nm)?;
    let x1 = end(frame.columns.width, frame.columns.count)?;
    let y1 = end(frame.rows.height, frame.rows.count)?;
    Some(Rect::from_points(Pt2::new(origin, origin), Pt2::new(x1, y1)))
}

/// Whether two spans overlap: share more than an end (a span of no length lies inside the other).
pub(crate) fn spans_overlap(a: (i64, i64), b: (i64, i64)) -> bool {
    if a.0 == a.1 {
        b.0 < a.0 && a.0 < b.1
    } else if b.0 == b.1 {
        a.0 < b.0 && b.0 < a.1
    } else {
        a.0.max(b.0) < a.1.min(b.1)
    }
}

/// Whether two rectangles overlap ([`spans_overlap`] on both axes).
fn overlap(a: Rect, b: Rect) -> bool {
    spans_overlap((a.min().x.0, a.max().x.0), (b.min().x.0, b.max().x.0))
        && spans_overlap((a.min().y.0, a.max().y.0), (b.min().y.0, b.max().y.0))
}

/// Whether two rectangles lie less than `step` apart on both axes.
fn near(a: Rect, b: Rect, step: i64) -> bool {
    let gap = |a0: i64, a1: i64, b0: i64, b1: i64| (b0 - a1).max(a0 - b1);
    gap(a.min().x.0, a.max().x.0, b.min().x.0, b.max().x.0) < step
        && gap(a.min().y.0, a.max().y.0, b.min().y.0, b.max().y.0) < step
}

/// Whether column item `c` crosses page item `p` (rule 11): a text of either overlaps the other; two symbols or tubes
/// lie within one grid step.
fn crosses(c: &FitShape, p: &FitShape, step: i64) -> bool {
    match (c, p) {
        (FitShape::Text(_), _) | (_, FitShape::Text(_)) => overlap(c.rect(), p.rect()),
        _ => near(c.rect(), p.rect(), step),
    }
}

/// The fit of a column whose items are `column` above row 0 at page y `row0`, on a page of `grid` with the drawing area
/// `area` and the items `page` (rule 11): it fits when every item lies inside the area and none crosses a page item
/// ([`crosses`]). The room above is told before a side, a side before what it crosses.
pub fn column_fit(
    grid: Grid,
    row0: Nm,
    area: Option<Rect>,
    column: &[FitShape],
    page: &[FitItem],
) -> Result<(), Misfit> {
    let step = i64::try_from(grid.num() / grid.den()).unwrap_or(1).max(1);
    let steps_up = |d: i64| (d + step - 1).div_euclid(step);
    if let Some(area) = area {
        let r = column.iter().map(|c| c.rect()).reduce(Rect::union);
        if let Some(r) = r {
            if r.min().y < area.min().y {
                return Err(Misfit::Room {
                    needs: steps_up(row0.0 - r.min().y.0),
                    leaves: (row0.0 - area.min().y.0).div_euclid(step).max(0),
                });
            }
            let past = [
                (AreaSide::Left, area.min().x.0 - r.min().x.0),
                (AreaSide::Right, r.max().x.0 - area.max().x.0),
                (AreaSide::Bottom, r.max().y.0 - area.max().y.0),
            ];
            if let Some((side, d)) = past.into_iter().find(|(_, d)| *d > 0) {
                return Err(Misfit::Past {
                    side,
                    steps: steps_up(d),
                });
            }
        }
    }
    let mut crossed: Vec<FitOwner> = Vec::new();
    for p in page {
        if !crossed.contains(&p.owner) && column.iter().any(|c| crosses(c, &p.shape, step)) {
            crossed.push(p.owner);
        }
    }
    if crossed.is_empty() {
        Ok(())
    } else {
        Err(Misfit::Crosses(crossed))
    }
}

/// A column as the project holds it, measured for its fit (rule 11): its own shapes, the page's items it keeps off and
/// the page's drawing area. The one measure of `valve.drive`, which refuses a column that does not fit, and of the
/// Drive card's ghost, which outlines what the column would cross.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColumnFit {
    /// The page's grid.
    pub grid: Grid,
    /// Row 0, the valve's working ports' row, as a page y.
    pub row0: Nm,
    /// The page's drawing area.
    pub area: Option<Rect>,
    /// The column's shapes: its pieces' graphics and texts, its sensors' marks, its tubes and their numbers.
    pub shapes: Vec<FitShape>,
    /// The page's items but those of the valve, its terminal and the column ([`page_fit_items`]).
    pub items: Vec<FitItem>,
}

impl ColumnFit {
    /// The fit of the column of `valve` its tubes `tubes` draw, as the project holds them (after the normalisers, so
    /// that the texts are those the page prints): its pieces are the devices the tubes reach but the valve, each with
    /// its texts, and their sensors' marks, their squares without their blocks (rule 9). `None` for a valve drawn on no
    /// fluid page.
    pub fn of(q: &Q, valve: Id<Device>, tubes: &[Id<Connection>]) -> Option<ColumnFit> {
        let frame = valve_frame(q, valve).ok()?;
        let row0 = frame.grid.at(frame.grid.snap(frame.working().first()?.at.y))?;
        let mut leave: BTreeSet<Id<Device>> = crate::parent_chain(q, valve).into_iter().collect();
        leave.insert(valve);
        let lines: Vec<&Connection> = tubes
            .iter()
            .filter_map(|t| q.connections().get(*t).map(|c| &**c))
            .collect();
        let pieces: BTreeSet<Id<Device>> = lines
            .iter()
            .flat_map(|c| [&c.a, &c.b])
            .filter_map(|e| match e {
                Endpoint::Cp(f, _) => q.functions().get(*f).and_then(|f| f.device),
                _ => None,
            })
            .filter(|d| !leave.contains(d))
            .collect();
        let mut reps: Vec<(Id<Representation>, Id<Device>, bool)> = Vec::new();
        for d in &pieces {
            reps.extend((*q.get::<MainRep>(*d)).map(|r| (r, *d, true)));
            for mount in crate::sensors_of(q, *d) {
                leave.insert(mount.sensor);
                let mark =
                    crate::mark_function(q, mount.sensor).and_then(|f| q.idx().reps_of_function(f).next());
                reps.extend(mark.map(|r| (r, mount.sensor, false)));
            }
        }
        leave.extend(pieces);
        let mut shapes = Vec::new();
        for (r, device, texts) in reps {
            let Some((symbol, rep)) = q.reps().get(r).and_then(|rec| crate::drawn(q, rec)) else {
                continue;
            };
            shapes.extend(
                rep_fit_items(q, &rep, &symbol, Some(device), texts)
                    .into_iter()
                    .map(|i| i.shape),
            );
        }
        for c in &lines {
            shapes.extend(c.route.windows(2).map(|w| FitShape::Segment(w[0], w[1])));
            shapes.extend(number_box(q, c).map(FitShape::Text));
        }
        let left: BTreeSet<Id<Connection>> = tubes.iter().copied().collect();
        Some(ColumnFit {
            grid: frame.grid,
            row0,
            area: drawing_area(q, frame.page),
            shapes,
            items: page_fit_items(
                q,
                frame.page,
                &|_, device| device.is_some_and(|d| leave.contains(&d)),
                &left,
            ),
        })
    }

    /// Whether the column fits ([`column_fit`]).
    pub fn misfit(&self) -> Result<(), Misfit> {
        column_fit(self.grid, self.row0, self.area, &self.shapes, &self.items)
    }
}

/// The outer diameter a push-in port at an end of fluid line `line` asks that the line's tube does not give (rule 10):
/// the first end's (a, then b) whose port has a push-in size other than the tube's effective outer diameter, or that
/// the tube has none; `None` where every end takes the tube, and for a line that is not in the project.
pub fn push_in_need(q: &Q, line: Id<Connection>) -> Option<Nm> {
    let c = q.connections().get(line)?;
    let od = q.get::<crate::TubePropsOf>(line).od.as_ref().map(|o| o.value);
    [&c.a, &c.b].into_iter().find_map(|end| {
        let ew_schema::Endpoint::Cp(f, idx) = end else {
            return None;
        };
        let designation = q
            .get::<FunctionCps>(*f)
            .iter()
            .find(|cp| cp.idx == *idx)
            .map(|cp| cp.designation.clone())?;
        let port = crate::port_end(q, *f, &designation).push_in()?;
        (Some(port) != od).then_some(port)
    })
}

/// The ports of an actuator a column drives (rule 3): its FnDef's CPs of role `consumer` in CP order, port A first.
pub fn actuator_ports(def: &ew_schema::FnDef) -> Vec<u16> {
    def.cps
        .iter()
        .filter(|c| c.port_role == Some(FluidPortRole::Consumer))
        .map(|c| c.idx)
        .collect()
}

/// The ports of a flow control or a throttle (rules 6 and 7), port 1 first: its CPs designated 1 and 2, else its first
/// two. The order they stand in is [`facing`]'s.
pub fn speed_ports(def: &ew_schema::FnDef) -> Vec<u16> {
    let by = |d: &str| {
        def.cps
            .iter()
            .find(|c| c.designation.as_str() == d)
            .map(|c| c.idx)
    };
    match (by("1"), by("2")) {
        (Some(a), Some(b)) => vec![a, b],
        _ => def.cps.iter().take(2).map(|c| c.idx).collect(),
    }
}

/// The ports of a flow control or a throttle in the order they stand in, the one that faces the actuator, or the
/// valve's exhaust port, first (doc 11 §2.8 rule 17): the only one of the two that goes in, else port 1; each with what
/// it is.
pub fn facing(ports: Vec<(u16, crate::PortEnd)>) -> Vec<(u16, crate::PortEnd)> {
    let mut ports = ports;
    if let [first, second] = &ports[..]
        && !first.1.goes_in()
        && second.1.goes_in()
    {
        ports.swap(0, 1);
    }
    ports
}
