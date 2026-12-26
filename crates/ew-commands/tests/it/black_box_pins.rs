// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A black box's pins are connection points as a symbol's pins are:
//!
//! - a black box dragged by grid steps, mirrored or turned still takes a wire on every pin: its pins (stored as nm
//!   offsets from `pos`, `BoxCp.pos`) add up to 1 nm beside a position of the rational QET grid, and a pin's point is
//!   then the grid's own number for it (docs/design/06a-drafting.md §2.1), which the CP-exact rule of
//!   `geometry::require_route` holds a wire's end to, as it does for a symbol's pins;
//! - a project saved with a pin 1 nm off the grid still wires, to the pin's grid number (nothing rewrites stored
//!   coordinates);
//! - a route to a pin follows the box on a drag;
//! - `box.reshape` judges what it sets where the page draws it (doc 06 §5.7): a box moved by grid steps is reshaped by
//!   its sides and pins, a box off the grid on the sides it changes, and nothing it sets goes off the grid;
//! - a black box mirrors and turns within its own bounding box (a 90° turn about its centre, snapped to the grid),
//!   while a symbol keeps its insertion-point pivot;
//! - the grid refusals name the point in words: its position in mm and its page, no nm, no JSON Pointer.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    Connect, EndpointParam, MoveReps, PasteFragment, PlaceBlackBox, PlaceSymbol, PlaceTarget, ReshapeBox,
    SetPageGrid, TransformReps,
};
use ew_commands::{CmdError, Engine, Origin};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_model::{Entity, Model};
use ew_schema::{
    BoxCp, BoxSpec, Connection, ConnectionKind, Dir4, Endpoint, Extra, FnRole, Function, FunctionKind,
    Record, Representation,
};
use ew_units::{Grid, Nm, Orient2, Pt2};
use serde_json::json;

// ---------------------------------------------------------------------------------------------------------
// Helpers

fn row<T: Entity<Marker = T>>(e: &Engine, id: Id<T>) -> T {
    (**e.model().table::<T>().get(&id).expect("record exists")).clone()
}

/// The coordinate of grid index `k` of the fixture pages' QET grid (`7_937_500/3` nm).
fn at(k: i64) -> i64 {
    grid().at(k).expect("in range").0
}

/// The grid point at indices `(kx, ky)`.
fn gp(kx: i64, ky: i64) -> Pt2 {
    pt(at(kx), at(ky))
}

fn on_grid(p: Pt2) -> bool {
    grid().snap_point(p.x) == Some(p.x) && grid().snap_point(p.y) == Some(p.y)
}

/// One grid step, rounded down: 2_645_833 nm.
const STEP: i64 = 2_645_833;

/// The box of the black-box tool with corners at grid indices `(kx0, ky0)` and `(kx1, ky1)`: the insertion point is
/// the top-left corner, the outline the rectangle relative to it (top-left first, clockwise), and the CPs, indices 0,
/// 1, …, on the top edge at `kx0 + tops[i]` leaving up, then on the bottom edge at `kx0 + bottoms[i]` leaving down,
/// each stored as `grid.at(k) − pos` (`ew_viewmodel::tools::black_box::layout`).
fn tool_box(k0: (i64, i64), k1: (i64, i64), tops: &[i64], bottoms: &[i64]) -> (Pt2, BoxSpec) {
    let pos = gp(k0.0, k0.1);
    let (w, h) = (at(k1.0) - pos.x.0, at(k1.1) - pos.y.0);
    let outline = vec![pt(0, 0), pt(w, 0), pt(w, h), pt(0, h)];
    let mut cps = Vec::new();
    for (i, k) in tops.iter().enumerate() {
        cps.push(box_cp(i, pt(at(k0.0 + k) - pos.x.0, 0), Dir4::Up));
    }
    for (i, k) in bottoms.iter().enumerate() {
        cps.push(box_cp(tops.len() + i, pt(at(k0.0 + k) - pos.x.0, h), Dir4::Down));
    }
    let spec = BoxSpec {
        outline,
        cps,
        inner: vec![],
        slots: None,
        extra: Extra::new(),
    };
    (pos, spec)
}

fn box_cp(i: usize, pos: Pt2, dir: Dir4) -> BoxCp {
    BoxCp {
        idx: u16::try_from(i).expect("few CPs"),
        pos,
        dir,
        name: None,
        extra: Extra::new(),
    }
}

/// The box: 6 by 4 steps at grid index (31, 46), five pins on the top edge and four on the bottom,
/// at every grid residue (the bottom edge at index 50, residue 2 against the top's 1), so that a move by a step
/// count that is not a multiple of 3, on either axis, leaves some pins 1 nm off.
fn play_box() -> (Pt2, BoxSpec) {
    tool_box((31, 46), (37, 50), &[1, 2, 3, 4, 5], &[1, 2, 4, 5])
}

/// Places a black box with `box.black` on page 101 and returns its representation and function.
fn place_box(e: &mut Engine, pos: Pt2, spec: BoxSpec) -> (Id<Representation>, Id<Function>) {
    let r = e
        .execute(&PlaceBlackBox {
            copies: Vec::new(),
            positions: None,
            page: PAGE_101,
            symbol: SYM,
            pos,
            orient: Orient2::R0,
            rep_type: None,
            box_: Some(spec),
            target: PlaceTarget::NewDevice {
                letter: ident("A"),
                fndef: Some(fndef_two()),
                kind: None,
            },
        })
        .expect("box.black");
    let rep: Id<Representation> = typed(r.outcome.primary.expect("primary"));
    let f = row(e, rep).functions[0];
    (rep, f)
}

/// The way a wire leaves a pin.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Heading {
    Up,
    Down,
    Left,
    Right,
}

impl Heading {
    /// The unit step in grid indices.
    fn step(self) -> (i64, i64) {
        match self {
            Heading::Up => (0, -1),
            Heading::Down => (0, 1),
            Heading::Left => (-1, 0),
            Heading::Right => (1, 0),
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Heading::Up | Heading::Down)
    }
}

fn heading(orient: Orient2, dir: &Dir4) -> Heading {
    let v = match dir {
        Dir4::Up => pt(0, -1),
        Dir4::Right => pt(1, 0),
        Dir4::Down => pt(0, 1),
        Dir4::Left | Dir4::Unknown(_) => pt(-1, 0),
    };
    match orient.apply(v) {
        p if p.y.0 < 0 => Heading::Up,
        p if p.x.0 > 0 => Heading::Right,
        p if p.y.0 > 0 => Heading::Down,
        _ => Heading::Left,
    }
}

/// The pins of a black box on the page, as the Wire tool's targets give them (`pos + orient(cp.pos)`, the editing
/// tables of `ew-api`): `(function CP index, point, leaving heading)`.
fn pins(e: &Engine, rep: Id<Representation>) -> Vec<(u16, Pt2, Heading)> {
    let r = row(e, rep);
    let b = r.box_.as_ref().expect("a black box");
    let q = ew_derive::Q::new(e.model());
    b.cps
        .iter()
        .map(|c| {
            let at = ew_derive::cp_point(&q, r.functions[0], c.idx, r.page).expect("a drawn pin");
            (c.idx, at, heading(r.orient, &c.dir))
        })
        .collect()
}

/// The absolute bounding box of a black box's outline: `(min, max)`.
fn bbox(e: &Engine, rep: Id<Representation>) -> (Pt2, Pt2) {
    let r = row(e, rep);
    let pts: Vec<Pt2> = r
        .box_
        .as_ref()
        .expect("a black box")
        .outline
        .iter()
        .map(|v| r.pos + r.orient.apply(*v))
        .collect();
    let min = pt(
        pts.iter().map(|p| p.x.0).min().expect("an outline"),
        pts.iter().map(|p| p.y.0).min().expect("an outline"),
    );
    let max = pt(
        pts.iter().map(|p| p.x.0).max().expect("an outline"),
        pts.iter().map(|p| p.y.0).max().expect("an outline"),
    );
    (min, max)
}

fn place_two(e: &mut Engine, page: Id<ew_schema::Page>, pos: Pt2) -> (Id<Representation>, Id<Function>) {
    let r = e
        .execute(&PlaceSymbol {
            copies: Vec::new(),
            page,
            symbol: SYM_TWO,
            pos,
            orient: Orient2::R0,
            rep_type: None,
            variant: 0,
            target: PlaceTarget::NewDevice {
                letter: ident("F"),
                fndef: None,
                kind: None,
            },
            connect: vec![],
            into: None,
            replace: false,
        })
        .expect("device.place");
    let rep: Id<Representation> = typed(r.outcome.primary.expect("primary"));
    let f = row(e, rep).functions[0];
    (rep, f)
}

/// A route from `a` to `b` as a router draws it between two pins with nothing between: each end leaves along its side
/// by one grid step, the two stubs are joined by one corner, and the vertices next to the ends take the ends' own
/// coordinates across their segments (a pin may lie off the grid).
fn routed(a: (Pt2, Heading), b: (Pt2, Heading)) -> Vec<Pt2> {
    let g = grid();
    let stub = |(p, h): (Pt2, Heading)| {
        let (dx, dy) = h.step();
        let at = |v: Nm, d: i64| g.at(g.snap(v) + d).expect("on the page");
        Pt2::new(at(p.x, dx), at(p.y, dy))
    };
    let (mut s, mut t) = (stub(a), stub(b));
    // The stubs run straight out of their pins.
    if a.1.vertical() {
        s.x = a.0.x;
    } else {
        s.y = a.0.y;
    }
    if b.1.vertical() {
        t.x = b.0.x;
    } else {
        t.y = b.0.y;
    }
    let corner = if a.1.vertical() {
        Pt2::new(t.x, s.y)
    } else {
        Pt2::new(s.x, t.y)
    };
    let mut route = vec![a.0, s, corner, t, b.0];
    route.dedup();
    route
}
/// Draws, for every pin of the black box, a wire from the pin to a new two-CP symbol placed beyond it (above a pin
/// leaving up, below one leaving down, and so on), with the route the Wire tool's router gives; panics with the
/// refusal when one is refused. Returns the connections.
fn wire_every_pin(e: &mut Engine, rep: Id<Representation>, f: Id<Function>) -> Vec<Id<Connection>> {
    let mut out = Vec::new();
    for (idx, pin, h) in pins(e, rep) {
        let (kx, ky) = (grid().snap(pin.x), grid().snap(pin.y));
        // The other end: CP 1 (leaving down) of a symbol above, CP 0 (leaving up) of one below; a pin leaving
        // sideways goes to CP 1 of a symbol beside it and above.
        let (sym_at, other_idx, other_h) = match h {
            Heading::Up => (gp(kx + 2, ky - 12), 1, Heading::Down),
            Heading::Down => (gp(kx + 2, ky + 6), 0, Heading::Up),
            Heading::Left => (gp(kx - 6, ky - 9), 1, Heading::Down),
            Heading::Right => (gp(kx + 6, ky - 9), 1, Heading::Down),
        };
        let (_, other) = place_two(e, PAGE_101, sym_at);
        let other_at = if other_idx == 0 {
            sym_at
        } else {
            sym_at + pt(0, MM10)
        };
        let route = routed((pin, h), (other_at, other_h));
        assert_eq!(route.first(), Some(&pin));
        let r = e
            .execute(&Connect {
                a: EndpointParam::Cp { function: f, idx },
                b: EndpointParam::Cp {
                    function: other,
                    idx: other_idx,
                },
                page: Some(PAGE_101),
                route: route.clone(),
                kind: ConnectionKind::Wire,
                computed: false,
                dot: false,
                copies: Vec::new(),
            })
            .unwrap_or_else(|err| {
                panic!("the wire to pin {idx} at {pin:?} (route {route:?}) is refused: {err}")
            });
        out.push(typed(r.outcome.primary.expect("primary")));
    }
    out
}

fn steps(rep: Id<Representation>, s: [i64; 2]) -> MoveReps {
    MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        reps: vec![rep],
        delta: Pt2::ORIGIN,
        page: None,
        steps: Some(s),
        into: None,
        keep: None,
    }
}

fn transform(rep: Id<Representation>, rotate: u8, mirror: bool) -> TransformReps {
    TransformReps {
        reps: vec![rep],
        rotate,
        mirror,
        variant: None,
    }
}

/// The reason of a rejection, or a panic naming what came back instead.
fn rejection<T: std::fmt::Debug>(r: Result<T, CmdError>) -> String {
    match r {
        Err(CmdError::Rejected { text, .. }) => text.english(),
        other => panic!("expected a rejection, got {other:?}"),
    }
}

/// Runs the reshape `cmd` of the box `rep`, then its undo and its redo: undone, the representation is as before, to
/// the nm; redone, as the reshape left it. The representation as the reshape left it.
fn reshaped(e: &mut Engine, cmd: &ReshapeBox) -> Result<Representation, CmdError> {
    let before = row(e, cmd.rep);
    e.execute(cmd)?;
    let after = row(e, cmd.rep);
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(row(e, cmd.rep), before, "undone, the box is as before");
    e.redo(&Origin::Gui).expect("redo");
    assert_eq!(
        row(e, cmd.rep),
        after,
        "redone, the box is as the reshape left it"
    );
    Ok(after)
}

// ---------------------------------------------------------------------------------------------------------
// Findings 1 and 2: every pin wires after a drag, a mirror or a turn

#[test]
fn a_black_box_dragged_by_grid_steps_wires_to_every_pin() {
    for s in [[1, 0], [2, 0], [4, 0], [0, 1], [0, 2], [0, 4]] {
        let mut e = engine(mini_model());
        let (pos, spec) = play_box();
        let (rep, f) = place_box(&mut e, pos, spec);
        e.execute(&steps(rep, s)).expect("rep.move by steps");
        // The case: a pin's place and offset add up to 1 nm beside its grid position; its point is the
        // grid's own number.
        assert!(
            pins(&e, rep).iter().all(|(_, p, _)| on_grid(*p)),
            "steps {s:?}: every pin's point is a grid position"
        );
        let wires = wire_every_pin(&mut e, rep, f);
        assert_eq!(wires.len(), pins(&e, rep).len(), "steps {s:?}");
    }
}

/// A black box dragged down by grid steps has its lower side 1 nm beside the grid (its place plus a height of four
/// steps, which is no whole number of nm). The Select tool reshapes it from the points the page holds: a pin moved along
/// that side keeps the side's coordinate, and a side dragged further keeps the coordinate it does not move. Each reshape
/// commits, and its undo and redo give the box back exactly.
#[test]
fn a_black_box_dragged_by_grid_steps_is_reshaped_by_its_pins_and_sides() {
    for s in [[0, 1], [0, 2]] {
        let mut e = engine(mini_model());
        let (pos, spec) = play_box();
        let (rep, _) = place_box(&mut e, pos, spec);
        e.execute(&steps(rep, s)).expect("rep.move by steps");
        let r = row(&e, rep);
        let b = r.box_.expect("a box");
        let (p, o) = (r.pos, b.outline.clone());
        assert!(
            !on_grid(p + o[2]),
            "steps {s:?}: the lower side lies beside the grid"
        );
        let reshape = |outline: Vec<Pt2>, cps: Option<Vec<BoxCp>>| ReshapeBox {
            rep,
            outline,
            cps,
            centre: false,
        };
        // The rightmost lower pin moved to the side's free grid point, three steps from its left corner.
        let mut cps = b.cps.clone();
        let pin = (cps.iter_mut().filter(|c| c.dir == Dir4::Down))
            .max_by_key(|c| c.pos.x)
            .expect("a lower pin");
        pin.pos.x = Nm(at(grid().snap(p.x) + 3) - p.x.0);
        reshaped(&mut e, &reshape(o.clone(), Some(cps)))
            .unwrap_or_else(|err| panic!("steps {s:?}: a pin moved along the lower side: {err:?}"));
        // One step beyond the side at `offset` from the place `from`, relative to it.
        let beyond = |from: Nm, offset: Nm| Nm(at(grid().snap(Nm(from.0 + offset.0)) + 1) - from.0);
        let x = beyond(p.x, o[1].x);
        let wider = vec![o[0], Pt2::new(x, o[1].y), Pt2::new(x, o[2].y), o[3]];
        reshaped(&mut e, &reshape(wider.clone(), None))
            .unwrap_or_else(|err| panic!("steps {s:?}: the right side dragged: {err:?}"));
        let y = beyond(p.y, o[2].y);
        let taller = vec![wider[0], wider[1], Pt2::new(x, y), Pt2::new(o[3].x, y)];
        reshaped(&mut e, &reshape(taller, None))
            .unwrap_or_else(|err| panic!("steps {s:?}: the lower side dragged: {err:?}"));
    }
}

/// A black box dragged a step to the right has pins of its upper side 1 nm beside the grid (its place plus each pin's
/// offset). A script that moves that side a step up with its pins, each keeping its offset along the side, sets nothing
/// off the grid: each pin's point along the side is the grid's own number (docs/design/06a-drafting.md §2.1). The
/// reshape commits, and its undo and redo give the box back exactly.
#[test]
fn a_side_moved_with_its_pins_beside_the_grid_is_reshaped() {
    let mut e = engine(mini_model());
    let (pos, spec) = play_box();
    let (rep, _) = place_box(&mut e, pos, spec);
    e.execute(&steps(rep, [1, 0])).expect("rep.move by steps");
    let r = row(&e, rep);
    let b = r.box_.expect("a box");
    let (p, o) = (r.pos, b.outline.clone());
    assert!(
        b.cps.iter().any(|c| c.dir == Dir4::Up && !on_grid(p + c.pos)),
        "a pin of the upper side lies beside the grid"
    );
    let y = Nm(at(grid().snap(p.y) - 1) - p.y.0);
    let outline = vec![Pt2::new(o[0].x, y), Pt2::new(o[1].x, y), o[2], o[3]];
    let cps: Vec<BoxCp> = (b.cps.iter())
        .map(|c| match c.dir {
            Dir4::Up => BoxCp {
                pos: Pt2::new(c.pos.x, y),
                ..c.clone()
            },
            _ => c.clone(),
        })
        .collect();
    reshaped(
        &mut e,
        &ReshapeBox {
            rep,
            outline,
            cps: Some(cps),
            centre: false,
        },
    )
    .unwrap_or_else(|err| panic!("the upper side moved up with its pins: {err:?}"));
    assert!(
        pins(&e, rep).iter().all(|(_, p, _)| on_grid(*p)),
        "every pin is drawn on the grid"
    );
}

/// A page's grid changed to 4 mm leaves a black box drawn on the QElectroTech grid off the new grid: the change fits
/// its first pin onto the grid, and its sides stand off it. The box is still reshaped on a side, and what the reshape
/// does not change stays where it was; but nothing it sets goes off the grid: a new pin of the upper side at the point
/// where the right side stood is refused in words, and nothing changes; one at a grid position along the side is taken.
#[test]
fn a_box_the_grid_change_left_off_the_grid_takes_no_new_pin_off_it() {
    let mut e = engine(mini_model());
    let (pos, spec) = play_box();
    let (rep, _) = place_box(&mut e, pos, spec);
    e.execute(&SetPageGrid {
        page: PAGE_101,
        grid: Grid::MM4,
        area: None,
    })
    .expect("page.set_grid");
    let mm4 = Grid::MM4;
    let r = row(&e, rep);
    let b = r.box_.clone().expect("a box");
    let (p, o) = (r.pos, b.outline.clone());
    let right = Nm(p.x.0 + o[1].x.0);
    assert!(
        mm4.snap_point(right).is_some_and(|g| (g.0 - right.0).abs() > 1),
        "the right side stands off the 4 mm grid"
    );
    // The right side dragged to a line of the grid beyond it.
    let k = mm4.snap(right) + 1;
    let line = |k: i64| Nm(mm4.at(k).expect("on the page").0 - p.x.0);
    let wider = vec![o[0], Pt2::new(line(k), o[1].y), Pt2::new(line(k), o[2].y), o[3]];
    let idx = b.cps.iter().map(|c| c.idx).max().expect("pins") + 1;
    let with_pin = |x: Nm| {
        let mut cps = b.cps.clone();
        cps.push(box_cp(usize::from(idx), Pt2::new(x, o[0].y), Dir4::Up));
        ReshapeBox {
            rep,
            outline: wider.clone(),
            cps: Some(cps),
            centre: false,
        }
    };
    let rev = e.model().rev();
    assert_eq!(
        rejection(e.execute(&with_pin(o[1].x))),
        "the box's connection point at x 97.2, y 120 mm on page 101 is not on the drawing grid. Move it onto the grid."
    );
    assert_eq!(e.model().rev(), rev, "nothing changed");
    let after = reshaped(&mut e, &with_pin(line(k - 1)))
        .unwrap_or_else(|err| panic!("a new pin on a grid line along the upper side: {err:?}"));
    assert_eq!(
        after.pos, r.pos,
        "the left and the upper side stay where they were"
    );
}

/// A page's grid changed to 4 mm leaves a black box off the new grid, its pins off it along their sides. Its lower side
/// moved down to a line of the grid carries its pins across with it, each keeping its place along the side: so with the
/// pins implied, and so with them given at those places by a script, one law for both (doc 06 §5.7: a coordinate the
/// reshape leaves where it was is not judged).
#[test]
fn a_side_off_the_grid_moved_with_its_pins_given_or_implied_keeps_them_along_it() {
    let mut e = engine(mini_model());
    let (pos, spec) = play_box();
    let (rep, _) = place_box(&mut e, pos, spec);
    e.execute(&SetPageGrid {
        page: PAGE_101,
        grid: Grid::MM4,
        area: None,
    })
    .expect("page.set_grid");
    let mm4 = Grid::MM4;
    let r = row(&e, rep);
    let b = r.box_.clone().expect("a box");
    let (p, o) = (r.pos, b.outline.clone());
    let off = |v: Nm| mm4.snap_point(v) != Some(v);
    assert!(
        (b.cps.iter()).any(|c| c.dir == Dir4::Down && off(Nm(p.x.0 + c.pos.x.0))),
        "a lower pin stands off the 4 mm grid along the side"
    );
    // The lower side a line of the grid further down.
    let y = Nm(mm4.at(mm4.snap(Nm(p.y.0 + o[2].y.0)) + 1).expect("on the page").0 - p.y.0);
    let lower = vec![o[0], o[1], Pt2::new(o[2].x, y), Pt2::new(o[3].x, y)];
    let reshape = |cps: Option<Vec<BoxCp>>| ReshapeBox {
        rep,
        outline: lower.clone(),
        cps,
        centre: false,
    };
    let implied = reshaped(&mut e, &reshape(None)).expect("the lower side moved, its pins implied");
    e.undo(&Origin::Gui).expect("undo");
    let given: Vec<BoxCp> = (b.cps.iter())
        .map(|c| match c.dir {
            Dir4::Down => BoxCp {
                pos: Pt2::new(c.pos.x, y),
                ..c.clone()
            },
            _ => c.clone(),
        })
        .collect();
    let after = reshaped(&mut e, &reshape(Some(given))).unwrap_or_else(|err| {
        panic!("the lower side moved, its pins given where they were along it: {err:?}")
    });
    assert_eq!(after, implied, "given or implied, the box is reshaped alike");
}

#[test]
fn a_mirrored_or_turned_black_box_wires_to_every_pin() {
    // X (mirror left to right), Y (mirror top to bottom), then one to four quarter turns clockwise.
    let cases: Vec<Vec<(u8, bool)>> = vec![
        vec![(0, true)],
        vec![(2, true)],
        vec![(1, false)],
        vec![(1, false), (1, false)],
        vec![(1, false), (1, false), (1, false)],
        vec![(1, false), (1, false), (1, false), (1, false)],
        vec![(2, false)],
        vec![(3, false)],
    ];
    for case in cases {
        let mut e = engine(mini_model());
        let (pos, spec) = play_box();
        let (rep, f) = place_box(&mut e, pos, spec);
        for (rotate, mirror) in &case {
            e.execute(&transform(rep, *rotate, *mirror))
                .expect("rep.transform");
        }
        // The case: a pin's place and offset add up to 1 nm beside its grid position.
        assert!(
            pins(&e, rep).iter().all(|(_, p, _)| on_grid(*p)),
            "{case:?}: every pin's point is a grid position"
        );
        let wires = wire_every_pin(&mut e, rep, f);
        assert_eq!(wires.len(), pins(&e, rep).len(), "{case:?}");
    }
}

#[test]
fn a_black_box_saved_with_a_pin_one_nm_off_the_grid_still_wires() {
    let (dev, f, r): (Id<ew_schema::Device>, Id<Function>, Id<Representation>) =
        (id(0x7001), id(0x7101), id(0x7201));
    let (pos, mut spec) = play_box();
    spec.cps[1].pos.x = Nm(spec.cps[1].pos.x.0 + 1);
    let stored = pos + spec.cps[1].pos;
    assert!(!on_grid(stored));
    let pin = grid().settle_point(stored);
    assert!(on_grid(pin) && pin != stored);
    let (p, mut records, _) = mini_project_parts();
    records.push(Record::Device(device(dev, "A", 7)));
    let mut func = function(f, dev, fndef_two(), FnRole::Main);
    func.kind = FunctionKind::BlackBox;
    records.push(Record::Function(func));
    let mut rec = rep(r, PAGE_101, vec![f]);
    rec.pos = pos;
    rec.box_ = Some(spec.clone());
    records.push(Record::Representation(rec));
    let model = Model::from_records(p, records, library()).expect("valid model");
    let mut e = engine(model);
    let before = row(&e, r);
    let wires = wire_every_pin(&mut e, r, f);
    assert_eq!(wires.len(), spec.cps.len());
    let w = row(&e, wires[1]);
    assert_eq!(
        w.route.first(),
        Some(&pin),
        "the wire ends on the pin's grid number"
    );
    assert_eq!(row(&e, r), before, "nothing rewrites the stored box");
}

/// A drawing of an older build: a box whose pin adds up to 1 nm beside its grid position, and a wire from that pin to a
/// symbol stored on the pin's sum. Moved by grid steps and by a script's `delta`, the box takes the wire's end along
/// onto its pin's point, and the wire keeps its right angles.
#[test]
fn an_older_drawing_s_wire_follows_its_box_onto_the_pin() {
    let (dev, f, r): (Id<ew_schema::Device>, Id<Function>, Id<Representation>) =
        (id(0x7001), id(0x7101), id(0x7201));
    let (dev2, f2, r2): (Id<ew_schema::Device>, Id<Function>, Id<Representation>) =
        (id(0x7002), id(0x7102), id(0x7202));
    let wire: Id<Connection> = id(0x7301);
    let (pos, mut spec) = play_box();
    spec.cps[1].pos.x = Nm(spec.cps[1].pos.x.0 + 1);
    let stored = pos + spec.cps[1].pos;
    let (p, mut records, _) = mini_project_parts();
    records.push(Record::Device(device(dev, "A", 7)));
    let mut func = function(f, dev, fndef_two(), FnRole::Main);
    func.kind = FunctionKind::BlackBox;
    records.push(Record::Function(func));
    let mut rec = rep(r, PAGE_101, vec![f]);
    rec.pos = pos;
    rec.box_ = Some(spec);
    records.push(Record::Representation(rec));
    records.push(Record::Device(device(dev2, "K", 8)));
    records.push(Record::Function(function(f2, dev2, FNDEF_CONTACT, FnRole::Main)));
    let mut other = rep(r2, PAGE_101, vec![f2]);
    other.symbol = SYM_TWO;
    other.pos = gp(45, 40);
    records.push(Record::Representation(other));
    let mut c = connection(wire, Some(PAGE_101), Endpoint::Cp(f, 1), Endpoint::Cp(f2, 0));
    c.route = vec![stored, pt(stored.x.0, at(40)), gp(45, 40)];
    records.push(Record::Connection(c));
    let model = Model::from_records(p, records, library()).expect("valid model");
    let mut e = engine(model);
    let check = |e: &Engine, what: &str| {
        let pin = ew_derive::cp_point(&ew_derive::Q::new(e.model()), f, 1, PAGE_101).expect("drawn");
        let c = row(e, wire);
        assert_eq!(c.route.first(), Some(&pin), "{what}: the end on the pin's point");
        assert_eq!(c.route.last(), Some(&gp(45, 40)), "{what}: the far end stays");
        assert!(
            c.route.windows(2).all(|s| s[0].x == s[1].x || s[0].y == s[1].y),
            "{what}: {:?}",
            c.route
        );
    };
    e.execute(&steps(r, [1, 0])).expect("rep.move by steps");
    check(&e, "a step right");
    let mut by = steps(r, [0, 0]);
    by.steps = None;
    by.delta = pt(at(3), 0);
    e.execute(&by).expect("rep.move by delta");
    check(&e, "three steps right as a delta");
}

#[test]
fn a_route_to_a_black_box_pin_follows_the_box_on_a_drag_and_a_transform() {
    let mut e = engine(mini_model());
    let (pos, spec) = play_box();
    let (rep, f) = place_box(&mut e, pos, spec);
    let wires = wire_every_pin(&mut e, rep, f);
    let check = |e: &Engine, what: &str| {
        for (w, (idx, pin, _)) in wires.iter().zip(pins(e, rep)) {
            let c = row(e, *w);
            assert_eq!(c.a, Endpoint::Cp(f, idx));
            assert_eq!(
                c.route.first(),
                Some(&pin),
                "{what}: the route of pin {idx} follows it"
            );
            let orthogonal = c.route.windows(2).all(|s| s[0].x == s[1].x || s[0].y == s[1].y);
            assert!(orthogonal, "{what}: pin {idx}: {:?}", c.route);
        }
    };
    e.execute(&steps(rep, [1, 0])).expect("a step right");
    check(&e, "a step right");
    e.execute(&steps(rep, [0, -2])).expect("two steps up");
    check(&e, "two steps up");
    e.execute(&MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        reps: vec![rep],
        delta: pt(G, 0),
        page: None,
        steps: None,
        into: None,
        keep: None,
    })
    .expect("a move by a delta");
    check(&e, "a delta");
    e.execute(&transform(rep, 2, true)).expect("mirror top to bottom");
    check(&e, "a mirror");
}

// ---------------------------------------------------------------------------------------------------------
// Findings 3 and 4: a black box mirrors and turns within its bounding box

#[test]
fn a_black_box_mirrors_and_turns_within_its_bounding_box() {
    for (rotate, mirror) in [(0, true), (2, true), (2, false), (1, false), (3, false)] {
        let mut e = engine(mini_model());
        let (pos, spec) = play_box();
        let (rep, _) = place_box(&mut e, pos, spec);
        let (min0, max0) = bbox(&e, rep);
        e.execute(&transform(rep, rotate, mirror)).expect("rep.transform");
        let after = row(&e, rep);
        assert!(on_grid(after.pos), "the insertion point stays on the grid");
        let (min1, max1) = bbox(&e, rep);
        let case = format!("rotate {rotate}, mirror {mirror}");
        if rotate % 2 == 0 {
            // The bounding box stays, to the 1 nm of the rational grid's rounding.
            for (a, b) in [
                (min0.x, min1.x),
                (min0.y, min1.y),
                (max0.x, max1.x),
                (max0.y, max1.y),
            ] {
                assert!(
                    (a.0 - b.0).abs() <= 1,
                    "{case}: {min0:?} {max0:?} became {min1:?} {max1:?}"
                );
            }
        } else {
            // A quarter turn about the bounding box's centre, snapped to the grid: the sides swap exactly and the
            // centre stays within half a step.
            assert_eq!(max1.x.0 - min1.x.0, max0.y.0 - min0.y.0, "{case}");
            assert_eq!(max1.y.0 - min1.y.0, max0.x.0 - min0.x.0, "{case}");
            let twice = |a: Nm, b: Nm| a.0 + b.0;
            assert!(
                (twice(min1.x, max1.x) - twice(min0.x, max0.x)).abs() <= STEP + 1,
                "{case}"
            );
            assert!(
                (twice(min1.y, max1.y) - twice(min0.y, max0.y)).abs() <= STEP + 1,
                "{case}"
            );
        }
    }
}

/// The fixture with `SYM` given the generic black box's text slots (`content/symbols/ew.gen.blackbox.json`): tag 0,
/// function text 1, cross-reference 2, part number 3.
fn texts_model() -> Model {
    let (p, records, _) = mini_project_parts();
    let mut lib = library();
    let slots: Vec<ew_schema::TextSlot> = serde_json::from_value(json!([
        {"kind": "tag", "pos": [0, -1_000_000], "align": "bottom_left", "visible": true},
        {"kind": "function_text", "pos": [20_000_000, 12_000_000], "align": "centre", "visible": true},
        {"kind": "xref", "pos": [1_000_000, 1_000_000], "align": "top_left", "visible": true},
        {"kind": "part_number", "pos": [40_000_000, -1_000_000], "align": "bottom_right", "visible": true}
    ]))
    .expect("text slots");
    for doc in &mut lib {
        if let ew_schema::LibDocument::Symbol(s) = doc {
            if s.id == SYM {
                s.item.text_slots = slots.clone();
            }
        }
    }
    Model::from_records(p, records, lib).expect("valid model")
}

/// The tag of `rep` moved by the user, through the generic field edit.
fn move_tag(e: &mut Engine, rep: Id<Representation>) {
    e.execute(&ew_commands::commands::SetFields {
        kind: ew_commands::commands::KindName::Representation,
        targets: vec![rep.cast()],
        path: "text_slots".into(),
        value: json!([{"slot": 0, "pos": [2_000_000, -3_000_000]}]),
        copies: Vec::new(),
    })
    .expect("the tag moved");
}

/// A half turn of a black box writes no text override; the drawing places its texts as on the same
/// box unturned (`ew_derive::text_frame`, tested through the page scene in `ew-api`'s `half_turned_black_box`). A
/// second half turn gives back the record as it was before the first.
#[test]
fn a_half_turn_of_a_black_box_writes_no_text_override_and_a_second_gives_the_record_back() {
    for moved in [false, true] {
        let mut e = engine(texts_model());
        let (pos, spec) = play_box();
        let (rep, _) = place_box(&mut e, pos, spec);
        if moved {
            move_tag(&mut e, rep);
        }
        let start = row(&e, rep);
        e.execute(&transform(rep, 2, false)).expect("a half turn");
        let after = row(&e, rep);
        assert_eq!(after.orient, Orient2::R180);
        assert_eq!(after.text_slots, start.text_slots, "moved tag: {moved}");
        e.execute(&transform(rep, 2, false)).expect("a second half turn");
        assert_eq!(row(&e, rep), start, "moved tag: {moved}");
    }
}

#[test]
fn a_quarter_turn_snaps_the_centre_to_the_grid_and_four_turns_bring_the_box_back() {
    let mut e = engine(mini_model());
    let (pos, spec) = play_box();
    let (rep, _) = place_box(&mut e, pos, spec);
    let start = bbox(&e, rep);
    // The 6 by 4 steps box turned about its centre (34, 48): the new top-left is the grid point at
    // (34 − 2, 48 − 3) = (32, 45).
    e.execute(&transform(rep, 1, false)).expect("a quarter turn");
    let (min, _) = bbox(&e, rep);
    assert!(
        (min.x.0 - at(32)).abs() <= 1 && (min.y.0 - at(45)).abs() <= 1,
        "{min:?}"
    );
    for _ in 0..3 {
        e.execute(&transform(rep, 1, false)).expect("a quarter turn");
    }
    let end = bbox(&e, rep);
    for (a, b) in [
        (start.0.x, end.0.x),
        (start.0.y, end.0.y),
        (start.1.x, end.1.x),
        (start.1.y, end.1.y),
    ] {
        assert!((a.0 - b.0).abs() <= 1, "{start:?} became {end:?}");
    }
    assert_eq!(row(&e, rep).orient, Orient2::R0);
}

/// A box whose width plus height is an odd number of steps (its centre falls between
/// grid points on every quarter turn) comes back to the nanometre after four `rep.transform` quarter turns either way,
/// and after a turn and its reverse; the review's cases, 5 by 4 and 3 by 2 steps at (31, 46), crept toward the origin.
#[test]
fn a_box_with_an_odd_width_plus_height_comes_back_after_four_quarter_turns() {
    for (k1, tops, bottoms) in [
        ((36, 50), &[1, 2, 3, 4][..], &[1, 3][..]),
        ((34, 48), &[1, 2][..], &[1, 2][..]),
    ] {
        for rotate in [1, 3] {
            let mut e = engine(mini_model());
            let (pos, spec) = tool_box((31, 46), k1, tops, bottoms);
            let (rep, _) = place_box(&mut e, pos, spec);
            for _ in 0..4 {
                e.execute(&transform(rep, rotate, false)).expect("a quarter turn");
            }
            let after = row(&e, rep);
            assert_eq!(
                (after.pos, after.orient),
                (pos, Orient2::R0),
                "to {k1:?}, rotate {rotate}"
            );
            e.execute(&transform(rep, rotate, false)).expect("a quarter turn");
            e.execute(&transform(rep, 4 - rotate, false))
                .expect("the reverse");
            let back = row(&e, rep);
            assert_eq!(
                (back.pos, back.orient),
                (pos, Orient2::R0),
                "to {k1:?}, rotate {rotate} and back"
            );
        }
    }
}

#[test]
fn a_symbol_keeps_its_insertion_point_pivot() {
    let mut e = engine(mini_model());
    let (rep, _) = place_two(&mut e, PAGE_101, gp(9, 9));
    for (rotate, mirror) in [(1, false), (0, true), (2, true)] {
        e.execute(&transform(rep, rotate, mirror)).expect("rep.transform");
        assert_eq!(row(&e, rep).pos, gp(9, 9));
    }
}

// ---------------------------------------------------------------------------------------------------------
// The grid refusals in words

#[test]
fn an_off_grid_wire_corner_is_refused_in_words() {
    let mut e = engine(mini_model());
    let (_, fa) = place_two(&mut e, PAGE_102, pt(G, G));
    let (_, fb) = place_two(&mut e, PAGE_102, pt(4 * G, G));
    let reason = rejection(e.execute(&Connect {
        a: EndpointParam::Cp { function: fa, idx: 0 },
        b: EndpointParam::Cp { function: fb, idx: 0 },
        page: Some(PAGE_102),
        route: vec![
            pt(G, G),
            pt(2 * G + 1, G),
            pt(2 * G + 1, 2 * G),
            pt(4 * G, 2 * G),
            pt(4 * G, G),
        ],
        kind: ConnectionKind::Wire,
        computed: false,
        dot: false,
        copies: Vec::new(),
    }));
    assert_eq!(
        reason,
        "the wire's corner at x 15.9, y 7.9 mm on page 102 is not on the drawing grid. Move the corner onto the grid."
    );
}

#[test]
fn an_off_grid_position_is_refused_in_words() {
    let mut e = engine(mini_model());
    let reason = rejection(e.execute(&PlaceSymbol {
        copies: Vec::new(),
        page: PAGE_102,
        symbol: SYM_TWO,
        pos: pt(G + 500_000, 2 * G),
        orient: Orient2::R0,
        rep_type: None,
        variant: 0,
        target: PlaceTarget::NewDevice {
            letter: ident("K"),
            fndef: None,
            kind: None,
        },
        connect: vec![],
        into: None,
        replace: false,
    }));
    assert_eq!(
        reason,
        "the position at x 8.4, y 15.9 mm on page 102 is not on the drawing grid. Move it onto the grid."
    );
}

/// A symbol off the grid (a page an importer brought in, an arrow an earlier version set down 1 nm beside it) goes onto
/// the grid with the first move by steps, as Change and fit puts it there: its first pin on the grid point nearest.
#[test]
fn a_step_move_brings_an_off_grid_symbol_back_onto_the_grid() {
    let (dev, f, r): (Id<ew_schema::Device>, Id<Function>, Id<Representation>) =
        (id(0x7002), id(0x7102), id(0x7202));
    let (p, mut records, _) = mini_project_parts();
    records.push(Record::Device(device(dev, "K", 7)));
    records.push(Record::Function(function(f, dev, fndef_two(), FnRole::Main)));
    let mut rec = rep(r, PAGE_101, vec![f]);
    rec.symbol = SYM_TWO;
    let step = |k: i64| Grid::QET_10PX.at(k).expect("a grid point");
    for off in [500_000, 1, -1] {
        rec.pos = pt(G + off, 3 * G);
        let mut records = records.clone();
        records.push(Record::Representation(rec.clone()));
        let mut e = engine(Model::from_records(p.clone(), records, library()).expect("valid model"));
        e.execute(&steps(r, [1, 0])).expect("moved");
        let at = rows::<Representation>(&e).into_iter().find(|x| x.id == r);
        assert_eq!(at.expect("the symbol").pos, Pt2::new(step(4), step(9)), "{off}");
    }
}

#[test]
fn an_off_grid_paste_point_is_refused_in_words() {
    let mut e = engine(mini_model());
    let fragment = json!({"format": "0.1", "project": uuid(0x7300).to_string(), "grid": [7_937_500, 3],
        "page_kind": "multi_line", "anchor": [0, 0],
        "records": [{"$k": "device", "id": uuid(0x7301).to_string(), "tag": {"letter": "F", "counter": 9}}]});
    let err = e
        .execute(&PasteFragment {
            page: PAGE_101,
            at: pt(G + 500_000, 2 * G),
            fragment: serde_json::from_value(fragment).expect("a fragment"),
            adapt: Vec::new(),
            strips: Vec::new(),
        })
        .unwrap_err();
    match err {
        CmdError::InvalidParams { path, text, .. } => {
            assert_eq!(path, "/at");
            assert_eq!(
                text.english(),
                "the paste point at x 8.4, y 15.9 mm on page 101 is not on the drawing grid. Paste at a point on the grid."
            );
        }
        other => panic!("{other:?}"),
    }
}
