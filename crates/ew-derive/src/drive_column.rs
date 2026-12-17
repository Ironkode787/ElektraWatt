// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column of Drive a cylinder (doc 11 §7.1 rules 1 to 11): where an actuator, its speed control and its tubes
//! stand above a valve, in grid steps of the valve's page ([`drive_column`]), and whether they fit there
//! ([`column_fit`]).
//!
//! The column is geometry over the valve's frame ([`ValveFrame`]: read from the project by [`valve_frame`], or from
//! the cell a valve will fill by [`ValveFrame::of_symbol`]) and the symbols it places. `valve.drive` places its records
//! by it and the Drive card draws its ghost by it, so both read one rule. The numbers of the rules are the constants
//! below; a column of another shape changes them and nothing else.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_schema::{
    Align, Connection, Device, Dir4, FluidPortRole, Page, PageItemKind, Representation, SlotKind, SymbolCp,
    SymbolDef, TextAlign,
};
use ew_units::{Angle2, Grid, Nm, Orient2, Pt2, Rect};

use crate::{
    FunctionCps, MainFunction, MainRep, Q, oriented_dir, page_grid, rep_point, short_tag, slot_shown,
};

/// Rule 4: the row the actuator's lowest point stands on without flow controls.
const ACTUATOR_ROW: i64 = 4;
/// Rule 4: the rows between the flow controls' top row `t` and the actuator's lowest point (`t + 2`).
const ABOVE_FLOW_CONTROLS: i64 = 2;
/// Rule 5: the row a working line turns across on above its valve port (and above a flow control's top port, `t + 1`).
const TURN_ROW: i64 = 1;
/// Rule 6: the row a flow control's port 2 stands on.
const FLOW_CONTROL_ROW: i64 = 2;
/// Rule 6: how far a flow control stands outside its working port, in columns.
const FLOW_CONTROL_OUT: i64 = 1;
/// Rule 3: a symbol whose ports point two ways stands with its middle this many columns right of W4.
const MIDDLE_OUT: i64 = 1;
/// Rule 5: how far outside the actuator a line rises to a port that points sideways, in columns.
const APPROACH_OUT: i64 = 1;
/// Rule 7: the rows an exhaust line drops below its port before it turns out, and the row of a throttle's port 1.
const EXHAUST_TURN: i64 = 1;
/// Rule 7: the rows a throttle's port 1 stands under the exhaust ports' row.
const THROTTLE_ROW: i64 = 2;
/// Rule 7: how far a throttle stands outside its exhaust port's working column, in columns.
const THROTTLE_OUT: i64 = 1;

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
    /// roles `roles` (`(idx, role)`): the frame of a valve a cell will hold, before it is placed.
    pub fn of_symbol(
        page: Id<Page>,
        grid: Grid,
        symbol: &SymbolDef,
        pos: Pt2,
        orient: Orient2,
        roles: &[(u16, FluidPortRole)],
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
/// a fluid page draws them ([`column_rep`]).
pub fn valve_frame(q: &Q, valve: Id<Device>) -> Result<ValveFrame, FrameMisfit> {
    let (rid, page) = column_rep(q, valve).ok_or(FrameMisfit::NotDrawn)?;
    let main = (*q.get::<MainFunction>(valve)).ok_or(FrameMisfit::NotDrawn)?;
    let rep = q.reps().get(rid).ok_or(FrameMisfit::NotDrawn)?;
    let (symbol, rep) = crate::drawn(q, rep).ok_or(FrameMisfit::NotDrawn)?;
    let grid = page_grid(q, page);
    let ports = q
        .get::<FunctionCps>(main)
        .iter()
        .filter_map(|c| {
            let role = c.port_role.clone()?;
            let (at, dir) = crate::rep_cp_end(&rep, &symbol, grid, main, c.idx)?;
            Some(ValvePort {
                role,
                idx: c.idx,
                at,
                dir,
            })
        })
        .collect();
    Ok(ValveFrame { page, grid, ports })
}

/// A symbol the column places, with the function CPs it draws as its ports, in the order the rules read them: an
/// actuator's `consumer` ports A and B, a flow control's or a throttle's port 1 and port 2.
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
}

/// A column: the symbols it places, its tubes and the working port it closes (rule 8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Column {
    /// The symbols, the actuator first.
    pub placed: Vec<Placed>,
    /// The tubes, port A's line first.
    pub tubes: Vec<ColumnTube>,
    /// The valve CP closed with a blanking plug: the other working port of a single-acting actuator.
    pub plug: Option<u16>,
    /// The row the valve's working ports stand on (row 0), as a page y.
    pub row0: Nm,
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
}

/// `a + b`, or the overflow misfit.
fn add(a: Pt2, b: Pt2) -> Result<Pt2, ColumnMisfit> {
    a.checked_add(b).ok_or(ColumnMisfit::Overflow)
}

/// `a − b`, or the overflow misfit.
fn sub(a: Pt2, b: Pt2) -> Result<Pt2, ColumnMisfit> {
    a.checked_sub(b).ok_or(ColumnMisfit::Overflow)
}

/// A speed device standing upright (rule 6): turned so that its port 1 points up; its turn and its ports 1 and 2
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

/// The column of `choice` on the valve of `frame` (rules 1 to 8; see the module documentation). Its places are
/// grid points of the page, the ends of its routes the ports' own points.
pub fn drive_column(frame: &ValveFrame, choice: &ColumnChoice<'_>) -> Result<Column, ColumnMisfit> {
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

    // Rule 6: the flow controls' geometry (their top row `t`), before the actuator's height (rule 4).
    let flow = match (choice.speed, &choice.speed_symbol) {
        (Speed::FlowControls, Some(sym)) => Some((sym, upright(sym)?)),
        _ => None,
    };
    let top_row = match &flow {
        Some((_, (_, p1, p2))) => FLOW_CONTROL_ROW + s.grid.snap(p2.y - p1.y).max(1),
        None => 0,
    };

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
    // Rule 4: its lowest point (its outline's or a port's) on row 4, or 2 rows above the flow controls.
    let lowest = ports.iter().map(|p| p.0.y).fold(hi.y, Nm::max);
    let row = if flow.is_some() {
        top_row + ABOVE_FLOW_CONTROLS
    } else {
        ACTUATOR_ROW
    };
    let pos = s.on_grid(Pt2::new(x, Nm(s.y(row)?.0 - lowest.0)))?;
    let mut placed = vec![Placed {
        piece: Piece::Actuator,
        pos,
        orient,
    }];
    let (left, right) = (Nm(pos.x.0 + lo.x.0), Nm(pos.x.0 + hi.x.0));

    // Rule 5: the lines, port A's from the extend port first.
    let mut tubes = Vec::new();
    let lines: Vec<(&ValvePort, usize)> = std::iter::once((extend, 0))
        .chain(other.filter(|_| n == 2).map(|o| (o, 1)))
        .collect();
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
        match &flow {
            Some((sym, (fo, p1, p2))) => {
                let col = outer(valve, FLOW_CONTROL_OUT);
                let at = s.on_grid(sub(Pt2::new(s.x(col)?, s.y(FLOW_CONTROL_ROW)?), *p2)?)?;
                let piece = Piece::Speed(i);
                placed.push(Placed {
                    piece,
                    pos: at,
                    orient: *fo,
                });
                let (top, bottom) = (s.point(at, *p1)?, s.point(at, *p2)?);
                let turn = s.y(TURN_ROW)?;
                tubes.push(ColumnTube {
                    a: TubeEnd::Valve(valve.idx),
                    b: TubeEnd::Piece(piece, sym.ports[1]),
                    route: tidy(vec![
                        valve.at,
                        Pt2::new(valve.at.x, turn),
                        Pt2::new(bottom.x, turn),
                        bottom,
                    ]),
                });
                tubes.push(ColumnTube {
                    a: TubeEnd::Piece(piece, sym.ports[0]),
                    b: a_end,
                    route: into(top, s.y(s.row(top.y) + TURN_ROW)?),
                });
            }
            None => tubes.push(ColumnTube {
                a: TubeEnd::Valve(valve.idx),
                b: a_end,
                route: into(valve.at, s.y(TURN_ROW)?),
            }),
        }
    }

    // Rule 7: a throttle under each exhaust port, its port 2 open.
    if let (Speed::ExhaustThrottles, Some(sym)) = (choice.speed, &choice.speed_symbol) {
        let (to, p1, _) = upright(sym)?;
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
            let at = s.on_grid(sub(Pt2::new(s.x(col)?, s.y(row - THROTTLE_ROW)?), p1)?)?;
            let piece = Piece::Speed(k);
            k += 1;
            placed.push(Placed {
                piece,
                pos: at,
                orient: to,
            });
            let top = s.point(at, p1)?;
            let turn = s.y(row - EXHAUST_TURN)?;
            tubes.push(ColumnTube {
                a: TubeEnd::Valve(e.idx),
                b: TubeEnd::Piece(piece, sym.ports[0]),
                route: tidy(vec![e.at, Pt2::new(e.at.x, turn), Pt2::new(top.x, turn), top]),
            });
        }
    }

    // Rule 8: a single-acting actuator's other working port is closed.
    let plug = other.filter(|_| n == 1).map(|o| o.idx);
    Ok(Column {
        placed,
        tubes,
        plug,
        row0: s.y(0)?,
    })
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

/// The box of a text of `chars` characters at `anchor`, `em` high: it lies on the side of the anchor `into` points to
/// (`-1`, `0` or `1` per axis: before, centred on, after), along x, or along y for an upright text (`vertical`).
fn text_box(anchor: Pt2, into: (i64, i64), em: i64, chars: usize, vertical: bool) -> Rect {
    let long = em
        .saturating_mul(6)
        .saturating_mul(i64::try_from(chars).unwrap_or(i64::MAX))
        / 10;
    let (w, h) = if vertical { (em, long) } else { (long, em) };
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
fn into_of(align: &Align) -> (i64, i64) {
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
fn reads_upward(angle: Angle2) -> bool {
    let a = angle.normalized().0.rem_euclid(180_000);
    (45_000..135_000).contains(&a)
}

/// The fit items of representation `rep` drawn with `symbol` (its symbol copy's item) for `device`: its graphics as a
/// body and its shown tag and function text as text boxes (`texts`: the tag and the function text it prints, else
/// read from the project), each on the side of its anchor its alignment and the turn put it.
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
    let frame = crate::text_frame(rep, symbol);
    let tag = short_tag(q, device);
    let function = crate::printed_text(q, &crate::auto_function_text(q, device)).to_owned();
    for (i, slot) in symbol.text_slots.iter().enumerate() {
        let content = match slot.kind {
            SlotKind::Tag => &tag,
            SlotKind::FunctionText => &function,
            _ => continue,
        };
        let Ok(i) = u16::try_from(i) else { continue };
        if content.is_empty() || !slot_shown(rep, symbol, i) {
            continue;
        }
        let over = rep.text_slots.iter().find(|o| o.slot == i);
        let local = over.and_then(|o| o.pos).unwrap_or(slot.pos);
        let Some(anchor) = frame.place(local) else {
            continue;
        };
        let style = slot
            .style
            .as_ref()
            .map(|s| s.as_str().to_owned())
            .unwrap_or_else(|| ew_schema::slot_default_style(false, &slot.kind).to_owned());
        let (ix, iy) = into_of(&slot.align);
        let into = frame.orient.apply(Pt2::new(Nm(ix), Nm(iy)));
        out.push(FitItem {
            owner,
            shape: FitShape::Text(text_box(
                anchor,
                (into.x.0, into.y.0),
                style_em(q, &style),
                content.chars().count(),
                reads_upward(slot.rot),
            )),
        });
    }
    out
}

/// The fit items of `page` (rule 11): each representation's graphics and its shown tag and function text, each
/// connection's segments and each free text, but those of the devices and connections `leave` names (the valve, its
/// terminal and the column itself).
pub fn page_fit_items(
    q: &Q,
    page: Id<Page>,
    leave_device: &BTreeSet<Id<Device>>,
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
        if device.is_some_and(|d| leave_device.contains(&d)) {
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
fn spans_overlap(a: (i64, i64), b: (i64, i64)) -> bool {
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

/// The shapes of a column's symbols and tubes before it is placed: each placed symbol's graphics (`symbols`, by its
/// piece) and each tube's segments. The window outlines what the column would cross by them; the command reads the
/// records it made ([`rep_fit_items`]).
pub fn column_shapes(column: &Column, symbol_of: impl Fn(Piece) -> Option<SymbolDef>) -> Vec<FitShape> {
    let mut out: Vec<FitShape> = column
        .placed
        .iter()
        .filter_map(|p| {
            let symbol = symbol_of(p.piece)?;
            let (lo, hi) = turned_bounds(&symbol, p.orient)?;
            Some(FitShape::Body(Rect::from_points(
                p.pos.checked_add(lo)?,
                p.pos.checked_add(hi)?,
            )))
        })
        .collect();
    out.extend(
        column
            .tubes
            .iter()
            .flat_map(|t| t.route.windows(2).map(|w| FitShape::Segment(w[0], w[1]))),
    );
    out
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
        let port = crate::port_data(q, *f, &designation)?.push_in_od?;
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
/// two.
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
