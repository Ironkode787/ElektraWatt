// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways of a cabinet (doc 12 §8, §9): the ducts of a surface as a graph ([`DuctGraph`]), the one pass that lays
//! the cabinet's wires ([`plan_routes`]), the run of a stored way measured again ([`measure`]) and whether a stored
//! way still holds ([`route_status`]).
//!
//! Every length is a sum of coordinate differences in integer nanometres: carriers are axis-parallel and turns are
//! quarter turns. A way is the shortest path from one pin's entries into the ducts to the other's, the direct way over
//! the fronts included; ties go to the lower duct ID, then the lower position along it (the graph's node order), so
//! the same cabinet gives the same ways in every order of its records. The search shares nothing with the router of
//! schematic pages (`ew-drafting`), whose lattice and prices are a page's.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

use ew_ids::{Id, v5};
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CommittedRoute, Connection, Device, DuctStretch, Enclosure, Extra,
    Function, Hinge, LayoutSpace, MountingSurface, Placement, RouteEnd, SurfaceKind, WayStep,
};
use ew_units::{Nm, Pt2, Rect};

use super::check_path;
use super::fill::{inner_area, wire_area};
use super::pins::{PinSpot, PinSpots, placement_of_function};
use super::queries::{CarrierGeometry, Mountability, Mountable, RailOccupancy};
use crate::query::{Policy, Query};
use crate::wire_record::{WireLength, WireRecord, WireRecordSet};
use crate::wires::{EndKind, PhysicalWire, WireEnd};
use crate::{Q, cut_to};

// ---------------------------------------------------------------------------------------------------------
// The shop's numbers (doc 12 §8.6, §9): one reader each

/// The reserve a fitter adds at each end of a routed wire when the project sets none: 50 mm (PM §6.8: a fixed reserve
/// of 50 to 150 mm per wire; unverified).
pub const RESERVE: Nm = Nm(50_000_000);

/// The duct fill limit when the project sets none: 60 % of a duct's inner area (PM §5.3; unverified).
pub const FILL_LIMIT: u8 = 60;

/// The loop a wire into a door keeps across the hinge when the project sets none: 300 mm (PM §6.7; unverified).
pub const DOOR_LOOP: Nm = Nm(300_000_000);

/// The reserve per end in force: `workshop.reserve`, else [`RESERVE`].
pub fn reserve(q: &Q) -> Nm {
    q.project()
        .settings
        .workshop
        .reserve
        .filter(|n| n.0 >= 0)
        .unwrap_or(RESERVE)
}

/// The duct fill limit in force, in percent: `workshop.fill_limit` (1 … 100), else [`FILL_LIMIT`].
pub fn fill_limit(q: &Q) -> u8 {
    q.project()
        .settings
        .workshop
        .fill_limit
        .filter(|n| (1..=100).contains(n))
        .unwrap_or(FILL_LIMIT)
}

/// The door loop in force: `workshop.door_loop`, else [`DOOR_LOOP`].
pub fn door_loop(q: &Q) -> Nm {
    q.project()
        .settings
        .workshop
        .door_loop
        .filter(|n| n.0 >= 0)
        .unwrap_or(DOOR_LOOP)
}

/// The length of a wire laid along a way of `run` (doc 12 §9): the run, the reserve at both ends and the door loop
/// for a door way, rounded up once to the cut increment.
pub fn routed_length(q: &Q, run: Nm, door: bool) -> Nm {
    let loop_ = if door { i128::from(door_loop(q).0) } else { 0 };
    let raw = i128::from(run.0) + 2 * i128::from(reserve(q).0) + loop_;
    Nm(i64::try_from(cut_to(q, raw)).unwrap_or(i64::MAX))
}

// ---------------------------------------------------------------------------------------------------------
// The ducts of a surface as a graph

/// One duct's centreline (doc 12 §8.1): its path in the surface's frame, length, width and height.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DuctLine {
    /// The duct.
    pub carrier: Id<Carrier>,
    /// Its path's points.
    pub path: Vec<(i128, i128)>,
    /// Its length along the path.
    pub len: i128,
    /// Its nominal width across.
    pub width: i128,
    /// Its height out of the surface: wires lie in it at half of it.
    pub height: i128,
    /// Its outline, per segment.
    pub outline: Vec<Rect>,
}

impl DuctLine {
    /// The duct's centreline, `None` for a carrier that is no duct, a duct of a newer form or one with an invalid path.
    pub fn of(q: &Q, carrier: Id<Carrier>) -> Option<DuctLine> {
        let c = q.table::<Carrier>().get(carrier)?;
        let CarrierParams::Duct(d) = &c.params else {
            return None;
        };
        if c.kind != CarrierKind::Duct || check_path(&c.kind, &c.path).is_err() {
            return None;
        }
        let path: Vec<(i128, i128)> = c
            .path
            .iter()
            .map(|p| (i128::from(p.x.0), i128::from(p.y.0)))
            .collect();
        let len = path.windows(2).map(|s| l1(s[0], s[1])).sum();
        let outline = q
            .get::<CarrierGeometry>(carrier)
            .as_ref()
            .as_ref()
            .map(|g| g.outline.clone())
            .unwrap_or_default();
        Some(DuctLine {
            carrier,
            path,
            len,
            width: i128::from(d.width.0),
            height: i128::from(d.height.0),
            outline,
        })
    }

    /// Where a segment starts along the path.
    fn start_of(&self, seg: usize) -> i128 {
        self.path.windows(2).take(seg).map(|s| l1(s[0], s[1])).sum()
    }

    /// The segment that holds `pos` (the first of two at a vertex) and the point there; `None` outside `[0, len]`.
    pub fn at(&self, pos: i128) -> Option<(usize, (i128, i128))> {
        if !(0..=self.len).contains(&pos) {
            return None;
        }
        let mut s = 0;
        for (i, w) in self.path.windows(2).enumerate() {
            let l = l1(w[0], w[1]);
            if pos <= s + l {
                let t = pos - s;
                let (a, b) = (w[0], w[1]);
                return Some((
                    i,
                    (a.0 + (b.0 - a.0).signum() * t, a.1 + (b.1 - a.1).signum() * t),
                ));
            }
            s += l;
        }
        None
    }

    /// The position along the path of a point on segment `seg`.
    fn pos_on(&self, seg: usize, p: (i128, i128)) -> i128 {
        self.start_of(seg) + l1(self.path[seg], p)
    }

    /// The points of the centreline from position `from` to `to`, its vertices between them included; empty when
    /// either lies outside the path.
    pub fn stretch(&self, from: i128, to: i128) -> Vec<(i128, i128)> {
        let (Some((_, a)), Some((_, b))) = (self.at(from), self.at(to)) else {
            return Vec::new();
        };
        let mut s = 0;
        let mut inner: Vec<(i128, (i128, i128))> = Vec::new();
        for w in self.path.windows(2) {
            s += l1(w[0], w[1]);
            if s > from.min(to) && s < from.max(to) {
                inner.push((s, w[1]));
            }
        }
        if from > to {
            inner.reverse();
        }
        std::iter::once(a)
            .chain(inner.into_iter().map(|(_, p)| p))
            .chain(std::iter::once(b))
            .collect()
    }

    /// Two opposite corners of the stretch from position `from` to `to` across the duct's width, as the duct is cut
    /// (doc 12 §5.2): an end of the stretch at a point of the path lies where the piece cut there ends. `None` where
    /// nothing of the duct is left.
    pub fn as_cut(&self, from: i128, to: i128) -> Option<[(i128, i128); 2]> {
        let half = self.width / 2;
        let stretch = self.stretch(from, to);
        let boxes = stretch.windows(2).flat_map(|w| {
            let along_x = w[0].1 == w[1].1;
            let (a, b) = (w[0].min(w[1]), w[0].max(w[1]));
            let axes = move |p: (i128, i128)| if along_x { p } else { (p.1, p.0) };
            let ((lo, line), (hi, _)) = (axes(a), axes(b));
            self.outline.iter().filter_map(move |r| {
                let of = |p: Pt2| axes((i128::from(p.x.0), i128::from(p.y.0)));
                let ((r_lo, low), (r_hi, high)) = (of(r.min()), of(r.max()));
                if (low, high) != (line - half, line + half) || r_lo >= hi || r_hi <= lo {
                    return None;
                }
                let from = if self.path.contains(&a) {
                    r_lo
                } else {
                    lo.max(r_lo)
                };
                let to = if self.path.contains(&b) {
                    r_hi
                } else {
                    hi.min(r_hi)
                };
                Some([axes((from, low)), axes((to, high))])
            })
        });
        boxes.reduce(|[a, b], [c, d]| [(a.0.min(c.0), a.1.min(c.1)), (b.0.max(d.0), b.1.max(d.1))])
    }

    /// The points that hold what lies in the duct from position `from` to `to` (doc 13-rework-cabinet §3.5.9, rule 1):
    /// the two ends of each straight piece of the stretch ([`DuctLine::stretch`]), each with whether the piece runs along
    /// X; of a stretch of no length its one point, the way the duct runs there.
    pub(crate) fn held(&self, from: i128, to: i128) -> Vec<((i128, i128), bool)> {
        let along_x = |a: (i128, i128), b: (i128, i128)| a.1 == b.1;
        let stretch = self.stretch(from, to);
        if from == to {
            return (stretch.first().zip(self.at(from)))
                .map(|(p, (seg, _))| (*p, along_x(self.path[seg], self.path[seg + 1])))
                .into_iter()
                .collect();
        }
        (stretch.windows(2))
            .flat_map(|w| [w[0], w[1]].map(|p| (p, along_x(w[0], w[1]))))
            .collect()
    }
}

/// The points of a stored or planned way in the frame of the surface it is drawn on ([`way_surface`]), for the
/// window's marks (doc 12 §12.5): from the first pin into its duct, along the ducts and their joints, out to the other
/// pin; a direct way across, then along; an end in a door at the plate's edge on the hinge side ([`mark_ends`]).
pub fn way_points(q: &Q, ends: &[RouteEnd; 2], way: &[WayStep]) -> Vec<Pt2> {
    let [a, b] = mark_ends(q, ends, way);
    let mut out = vec![a];
    let stretches: Vec<&DuctStretch> = way
        .iter()
        .filter_map(|s| match s {
            WayStep::Duct(d) => Some(d),
            _ => None,
        })
        .collect();
    if stretches.is_empty() {
        out.push(Pt2::new(b.x, a.y));
    }
    for s in stretches {
        if let Some(line) = DuctLine::of(q, s.carrier) {
            out.extend(
                line.stretch(i128::from(s.from.0), i128::from(s.to.0))
                    .into_iter()
                    .map(pt),
            );
        }
    }
    out.push(b);
    out.dedup();
    out
}

/// A point of a surface's frame from integer nanometres (0 outside the `Nm` range).
fn pt((x, y): (i128, i128)) -> Pt2 {
    Pt2::new(
        Nm(i64::try_from(x).unwrap_or(0)),
        Nm(i64::try_from(y).unwrap_or(0)),
    )
}

/// The surface a way is drawn on: its ducts' (the plate's), else its first end's (two devices of one door).
pub fn way_surface(q: &Q, ends: &[RouteEnd; 2], way: &[WayStep]) -> Option<Id<MountingSurface>> {
    let carriers = q.table::<Carrier>();
    way.iter()
        .find_map(|s| match s {
            WayStep::Duct(d) => carriers.get(d.carrier).map(|c| c.surface),
            _ => None,
        })
        .or(Some(ends[0].surface))
}

/// Where a way's marks draw its two ends, in the frame of [`way_surface`]: a pin's own place; an end in a door that the
/// way crosses into, the point of the plate's edge on the door's hinge side level with where the way leaves its duct
/// (the way's arrow to the hinge side).
pub fn mark_ends(q: &Q, ends: &[RouteEnd; 2], way: &[WayStep]) -> [Pt2; 2] {
    let into_door = |first: bool| {
        let step = if first { way.first() } else { way.last() };
        let WayStep::Door(door) = step? else {
            return None;
        };
        let (plate, exit) = way_exit(q, way, first)?;
        let (edge, _) = hinge_edges(q, plate, *door)?;
        Some(pt((edge, exit.1)))
    };
    [
        into_door(true).unwrap_or(ends[0].at),
        into_door(false).unwrap_or(ends[1].at),
    ]
}

/// The surface and the point where a way leaves its ducts at its first (`first`) or its last end, in that surface's
/// frame.
fn way_exit(q: &Q, way: &[WayStep], first: bool) -> Option<(Id<MountingSurface>, (i128, i128))> {
    let mut ducts = way.iter().filter_map(|s| match s {
        WayStep::Duct(d) => Some(d),
        _ => None,
    });
    let s = if first { ducts.next() } else { ducts.next_back() }?;
    let line = DuctLine::of(q, s.carrier)?;
    let (_, p) = line.at(i128::from(if first { s.from.0 } else { s.to.0 }))?;
    Some((q.table::<Carrier>().get(s.carrier)?.surface, p))
}

// ---------------------------------------------------------------------------------------------------------
// To the door

/// The plate's edge on a door's hinge side, as `x` in the plate's frame, and the door's hinge edge, as `x` in the
/// enclosure's front view: the left edges for a door hinged on the left (or on a hinge of a newer format), the right
/// ones for one hinged on the right. `None` for a surface that is not a door, or without the two surfaces' sizes.
fn hinge_edges(q: &Q, plate: Id<MountingSurface>, door: Id<MountingSurface>) -> Option<(i128, i128)> {
    let surfaces = q.table::<MountingSurface>();
    let (p, d) = (surfaces.get(plate)?, surfaces.get(door)?);
    if d.kind != SurfaceKind::Door {
        return None;
    }
    let right = matches!(d.hinge, Some(Hinge::Right));
    let edge = |s: &MountingSurface| super::sheet_size(s).map(|(w, _)| if right { w } else { Nm::ZERO });
    let hinge = super::to_enclosure(q, door, Pt2::new(edge(d)?, Nm::ZERO))?;
    Some((i128::from(edge(p)?.0), i128::from(hinge.x.0)))
}

/// What the run of a way from the plate `plate` into the door `door` depends on beside its ends and its ducts
/// ([`door_rest`]): the plate's edge at the hinge, the hinge edge of the door, and how high the door hangs before the
/// plate. `None` as [`hinge_edges`].
pub(crate) fn door_crossing(
    q: &Q,
    plate: Id<MountingSurface>,
    door: Id<MountingSurface>,
) -> Option<[i128; 3]> {
    let (edge, hinge) = hinge_edges(q, plate, door)?;
    let origin = |s| super::to_enclosure(q, s, Pt2::default());
    let (p, d) = (origin(plate)?, origin(door)?);
    Some([
        edge,
        hinge - i128::from(d.x.0),
        i128::from(d.y.0) - i128::from(p.y.0),
    ])
}

/// The rest of a way into a door from the point `exit` of a duct of the plate `plate` (doc 12 §8.1): in free air
/// across to the plate's edge on the door's hinge side, along the door from its hinge edge to the pin (across plus up,
/// the door's points and the plate's in one front view by `to_enclosure`), and up to the pin (its height, half what
/// its device reaches behind the door). `None` for an end that is not in a door, or surfaces without their sizes.
fn door_rest(q: &Q, plate: Id<MountingSurface>, exit: (i128, i128), end: &RouteEnd) -> Option<i128> {
    let (edge, hinge) = hinge_edges(q, plate, end.surface)?;
    let e = super::to_enclosure(q, plate, pt(exit))?;
    let d = super::to_enclosure(q, end.surface, end.at)?;
    let (ey, dx, dy) = (i128::from(e.y.0), i128::from(d.x.0), i128::from(d.y.0));
    Some((exit.0 - edge).abs() + (dx - hinge).abs() + (dy - ey).abs() + i128::from(end.h.0))
}

/// A joint of two ducts (doc 12 §8.1): where their outlines touch or overlap, at the point of the one's centreline
/// nearest the other's; the stretch between the two points belongs to the joint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Joint {
    /// The first duct (its index in [`DuctGraphV::ducts`]) and the position along it.
    pub a: (usize, i128),
    /// The second duct and the position along it.
    pub b: (usize, i128),
    /// The length of the stretch between the two points.
    pub len: i128,
}

/// The value of [`DuctGraph`]: a surface's ducts in ID order and their joints.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DuctGraphV {
    /// The ducts, by ID.
    pub ducts: Vec<DuctLine>,
    /// Their joints, by the pair of ducts.
    pub joints: Vec<Joint>,
}

impl DuctGraphV {
    /// The index of a duct.
    pub fn index(&self, carrier: Id<Carrier>) -> Option<usize> {
        self.ducts.iter().position(|d| d.carrier == carrier)
    }

    /// How far the point `p` lies from the nearest straight piece of a duct that runs along X (`along_x`), else along Y;
    /// `None` where none runs that way.
    pub(crate) fn off(&self, p: (i128, i128), along_x: bool) -> Option<(i128, i128)> {
        (self.ducts.iter())
            .flat_map(|d| d.path.windows(2))
            .filter(|w| (w[0].1 == w[1].1) == along_x)
            .map(|w| {
                let off = |p: i128, a: i128, b: i128| p - p.clamp(a.min(b), a.max(b));
                (off(p.0, w[0].0, w[1].0), off(p.1, w[0].1, w[1].1))
            })
            .min_by_key(|(x, y)| x * x + y * y)
    }
}

/// `duct_graph(surface)`: the ducts of a mounting surface as a graph of their centrelines (doc 12 §8.1).
#[derive(Debug)]
pub struct DuctGraph;

impl Query for DuctGraph {
    type Key = Id<MountingSurface>;
    type Value = DuctGraphV;
    const FAMILY: &'static str = "duct_graph";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, key: &Self::Key) -> Arc<DuctGraphV> {
        let mut ids: Vec<Id<Carrier>> = q.idx().carriers_of_surface(*key).collect();
        ids.sort();
        let ducts: Vec<DuctLine> = ids.into_iter().filter_map(|c| DuctLine::of(q, c)).collect();
        let mut joints = Vec::new();
        for i in 0..ducts.len() {
            for j in i + 1..ducts.len() {
                if let Some(joint) = joint(&ducts[i], &ducts[j], i, j) {
                    joints.push(joint);
                }
            }
        }
        Arc::new(DuctGraphV { ducts, joints })
    }
}

fn l1(a: (i128, i128), b: (i128, i128)) -> i128 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

/// The closest values of two intervals: the lowest common value where they overlap, else their nearest ends.
fn closest_1d(a: (i128, i128), b: (i128, i128)) -> (i128, i128) {
    let (a0, a1) = (a.0.min(a.1), a.0.max(a.1));
    let (b0, b1) = (b.0.min(b.1), b.0.max(b.1));
    if a1 < b0 {
        (a1, b0)
    } else if b1 < a0 {
        (a0, b1)
    } else {
        let v = a0.max(b0);
        (v, v)
    }
}

/// The joint of ducts `a` and `b` (indices `i`, `j`): `None` when their outlines neither touch nor overlap.
fn joint(a: &DuctLine, b: &DuctLine, i: usize, j: usize) -> Option<Joint> {
    let touch = a
        .outline
        .iter()
        .any(|ra| b.outline.iter().any(|rb| ra.intersects(*rb)));
    if !touch {
        return None;
    }
    let mut best: Option<(i128, i128, i128)> = None;
    for (sa, wa) in a.path.windows(2).enumerate() {
        for (sb, wb) in b.path.windows(2).enumerate() {
            let (xa, xb) = closest_1d((wa[0].0, wa[1].0), (wb[0].0, wb[1].0));
            let (ya, yb) = closest_1d((wa[0].1, wa[1].1), (wb[0].1, wb[1].1));
            let (pa, pb) = ((xa, ya), (xb, yb));
            let cand = (l1(pa, pb), a.pos_on(sa, pa), b.pos_on(sb, pb));
            if best.is_none_or(|b| cand < b) {
                best = Some(cand);
            }
        }
    }
    let (len, pa, pb) = best?;
    Some(Joint {
        a: (i, pa),
        b: (j, pb),
        len,
    })
}

// ---------------------------------------------------------------------------------------------------------
// Into a duct

/// One way from a pin into a duct (doc 12 §8.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    /// The duct's index in the graph.
    pub duct: usize,
    /// Where the line meets its centreline, along its path.
    pub pos: i128,
    /// The distance from the pin to the centreline.
    pub stub: i128,
    /// The difference between the pin's height and the duct's half height.
    pub climb: i128,
    /// Whether the line runs back over the front of the pin's own device.
    pub front: bool,
}

/// The entries of a pin: straight out of its edge to the first duct that line meets, and back across its own
/// device's front to the first duct on the other side; a line that meets another footprint first is not taken.
/// Which of them a wire takes is the matter of its way's [`Cost`].
/// `own` is the pin's footprint, `others` the other footprints of its surface.
pub fn entries(graph: &DuctGraphV, spot: &PinSpot, own: Rect, others: &[Rect]) -> Vec<Entry> {
    let p = (i128::from(spot.at.x.0), i128::from(spot.at.y.0));
    let out = (i128::from(spot.out.0), i128::from(spot.out.1));
    let mut found = Vec::new();
    for dir in [out, (-out.0, -out.1)] {
        if dir == (0, 0) {
            continue;
        }
        // The nearest centreline the line crosses: (distance, duct, position).
        let mut best: Option<(i128, usize, i128)> = None;
        for (i, d) in graph.ducts.iter().enumerate() {
            for (s, w) in d.path.windows(2).enumerate() {
                let (a, b) = (w[0], w[1]);
                // A segment across the line: horizontal for a vertical line, vertical for a horizontal one.
                let (across, along_lo, along_hi, c, pc, pa) = if dir.0 == 0 {
                    (a.1 == b.1, a.0.min(b.0), a.0.max(b.0), a.1, p.1, p.0)
                } else {
                    (a.0 == b.0, a.1.min(b.1), a.1.max(b.1), a.0, p.0, p.1)
                };
                if !across || pa < along_lo || pa > along_hi {
                    continue;
                }
                let t = (c - pc) * (dir.0 + dir.1);
                if t <= 0 {
                    continue;
                }
                let foot = if dir.0 == 0 { (p.0, c) } else { (c, p.1) };
                let cand = (t, i, d.pos_on(s, foot));
                if best.is_none_or(|b| cand < b) {
                    best = Some(cand);
                }
            }
        }
        let Some((t, i, pos)) = best else { continue };
        let reach = (t - graph.ducts[i].width / 2).max(0);
        let end = (p.0 + dir.0 * reach, p.1 + dir.1 * reach);
        let blocked = others.iter().filter(|r| **r != own).any(|r| crosses(*r, p, end));
        if !blocked {
            found.push(Entry {
                duct: i,
                pos,
                stub: t,
                climb: (i128::from(spot.h.0) - graph.ducts[i].height / 2).abs(),
                front: dir != out,
            });
        }
    }
    found
}

/// Whether the axis-parallel line from `a` to `b` runs through the inside of `r`.
fn crosses(r: Rect, a: (i128, i128), b: (i128, i128)) -> bool {
    let (x0, x1) = (i128::from(r.min().x.0), i128::from(r.max().x.0));
    let (y0, y1) = (i128::from(r.min().y.0), i128::from(r.max().y.0));
    let (lx, hx) = (a.0.min(b.0), a.0.max(b.0));
    let (ly, hy) = (a.1.min(b.1), a.1.max(b.1));
    if a.0 == b.0 {
        x0 < a.0 && a.0 < x1 && ly < y1 && y0 < hy
    } else {
        y0 < a.1 && a.1 < y1 && lx < x1 && x0 < hx
    }
}

// ---------------------------------------------------------------------------------------------------------
// The run of a way

/// Where the pin of the end `e` stands straight across from the segment of `duct` that holds `pos` (either one at a bend),
/// along the line a wire leaves it: the position there and the distance to it; `None` where it does not any more.
fn hop(q: &Q, duct: &DuctLine, pos: i128, e: &RouteEnd) -> Option<(i128, i128)> {
    let (x, y) = (i128::from(e.at.x.0), i128::from(e.at.y.0));
    let spots = q.get::<PinSpots>(placement_of_function(q, e.cp.0)?);
    let out = spots.as_ref().as_ref()?.spot(e.cp)?.out;
    duct.path.windows(2).enumerate().find_map(|(seg, w)| {
        let (a, b) = (w[0], w[1]);
        let start = duct.start_of(seg);
        let foot = if a.1 == b.1 { (x, a.1) } else { (a.0, y) };
        let holds = (a.1 == b.1) == (out.0 == 0)
            && (start..=start + l1(a, b)).contains(&pos)
            && l1(a, foot) + l1(foot, b) == l1(a, b);
        holds.then(|| (duct.pos_on(seg, foot), l1(foot, (x, y))))
    })
}

/// The run of a way along today's ducts (doc 12 §8.5): from each end the distance to its duct's centreline and the climb
/// to its half height, the stretches along the ducts, the joints between them, and for an end in a door the rest from
/// where the way leaves its duct (free air to the hinge side, along the door, up to the pin); for a direct way (no
/// steps; also two devices of one door) across plus along plus the difference of the two heights. `None` when a duct of the way is gone or no longer holds a
/// position of it ([`StaleWhy::DuctGone`], [`StaleWhy::DuctChanged`]).
pub fn measure(q: &Q, ends: &[RouteEnd; 2], way: &[WayStep]) -> Result<Nm, StaleWhy> {
    let stretches: Vec<&DuctStretch> = way
        .iter()
        .filter_map(|s| match s {
            WayStep::Duct(d) => Some(d),
            _ => None,
        })
        .collect();
    let (e0, e1) = (&ends[0], &ends[1]);
    let climb = |e: &RouteEnd, d: &DuctLine| (i128::from(e.h.0) - d.height / 2).abs();
    let run: i128 = if stretches.is_empty() {
        l1(
            (i128::from(e0.at.x.0), i128::from(e0.at.y.0)),
            (i128::from(e1.at.x.0), i128::from(e1.at.y.0)),
        ) + (i128::from(e0.h.0) - i128::from(e1.h.0)).abs()
    } else {
        let mut lines: Vec<(DuctLine, &DuctStretch)> = Vec::new();
        for s in &stretches {
            if !q.table::<Carrier>().contains(s.carrier) {
                return Err(StaleWhy::DuctGone(s.carrier));
            }
            let line = DuctLine::of(q, s.carrier).ok_or(StaleWhy::DuctChanged(s.carrier))?;
            lines.push((line, s));
        }
        let changed = |c: Id<Carrier>| StaleWhy::DuctChanged(c);
        let (first, f) = &lines[0];
        let (last, l) = &lines[lines.len() - 1];
        // Where an end meets its duct now, and the rest to it: a pin where it lies at the duct (its stored position runs
        // from the duct's start, which a bend before it takes elsewhere); an end the way crosses a door's hinge to takes
        // the rest into the door from where the way leaves its duct.
        let end = |e: &RouteEnd, line: &DuctLine, s: &DuctStretch, pos: Nm, door: bool| {
            let pos = i128::from(pos.0);
            let rest = if door {
                let plate = q.table::<Carrier>().get(s.carrier).map(|c| c.surface);
                line.at(pos)
                    .and_then(|(_, p)| Some((pos, door_rest(q, plate?, p, e)?)))
            } else {
                hop(q, line, pos, e).map(|(pos, h)| (pos, h + climb(e, line)))
            };
            rest.ok_or(changed(s.carrier))
        };
        let door = |step: Option<&WayStep>| matches!(step, Some(WayStep::Door(_)));
        let (start, into) = end(e0, first, f, f.from, door(way.first()))?;
        let (finish, out) = end(e1, last, l, l.to, door(way.last()))?;
        let mut run = into + out;
        for (k, (line, s)) in lines.iter().enumerate() {
            let from = if k == 0 { start } else { i128::from(s.from.0) };
            let to = if k + 1 == lines.len() {
                finish
            } else {
                i128::from(s.to.0)
            };
            let (_, pf) = line.at(from).ok_or(changed(s.carrier))?;
            line.at(to).ok_or(changed(s.carrier))?;
            run += (to - from).abs();
            if k > 0 {
                let (prev, ps) = &lines[k - 1];
                let (_, pt) = prev.at(i128::from(ps.to.0)).ok_or(changed(ps.carrier))?;
                run += l1(pt, pf);
            }
        }
        run
    };
    Ok(Nm(i64::try_from(run).unwrap_or(i64::MAX)))
}

// ---------------------------------------------------------------------------------------------------------
// Whether a stored way holds

/// Why a stored way no longer holds (doc 12 §8.5); the words are [`crate::text::stale_why`]'s.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StaleWhy {
    /// An end's pin is not where it was: its device moved, turned, went to another surface or rail, or took another
    /// part.
    Moved(Id<Device>),
    /// The wire now lands on another pin at an end.
    EndChanged {
        /// The pin it was laid from.
        from: (Id<Function>, u16),
        /// The pin it lands on now.
        to: (Id<Function>, u16),
    },
    /// An end's device is no longer placed.
    Unplaced(Id<Device>),
    /// A duct of its way moved or changed its size: its run measured again is another.
    DuctChanged(Id<Carrier>),
    /// A duct of its way is gone.
    DuctGone(Id<Carrier>),
    /// A pin of an end stands elsewhere on its device, which did not move: its part or its drawing gave it another
    /// edge or place.
    PinMoved((Id<Function>, u16)),
    /// The way runs over the front of this device while the ducts give one over fewer fronts (doc 12 §8.1).
    OverFront(Id<Device>),
    /// A way into a door measures another run, its stretches still on their ducts: the duct or the door changed.
    DuctOrDoor {
        /// The duct.
        duct: Id<Carrier>,
        /// The door.
        door: Id<MountingSurface>,
    },
}

/// The status of a wire's stored way ([`route_status`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RouteStatus {
    /// No way is stored for the wire.
    None,
    /// The stored way holds: its run, and whether it crosses into a door.
    Holds {
        /// The stored run.
        run: Nm,
        /// Whether the way crosses a door's hinge.
        door: bool,
    },
    /// The stored way no longer holds.
    Stale {
        /// The stored run.
        run: Nm,
        /// Whether the way crosses a door's hinge.
        door: bool,
        /// Why.
        why: StaleWhy,
    },
}

/// The way the cabinet lays for a wire (doc 12-3d §8.5), the one question every reader of a stored way asks (the wire
/// record and its length, the lists, Properties, the fill, the rules, the window's marks): the record
/// `v5(wire, "route")` of that wire, when its space exists and the wire is one that space's cabinet routes (both ends
/// on its devices, no cable's core). A record of a wire Route no longer lays (an end re-wired to the field or to an
/// external point, a wire become a core) is a leftover: nothing reads it, and Route's next run on that cabinet removes
/// it in the same undo step as its other changes ([`RoutePlan::gone`]). It changes nothing a person sees until then,
/// so no check names it.
pub fn stored_way(q: &Q, wire: &PhysicalWire) -> Option<Arc<CommittedRoute>> {
    let r = q.table::<CommittedRoute>().get(v5::route_id(wire.id))?;
    (r.wire == wire.id && cabinet_wire(q, r.space, wire) == Some(CabinetWire::Routed)).then(|| r.clone())
}

/// Whether another pin of the device of `cp` that a stored way ends at still stands on the edge it stood on (the line
/// of that edge, across the way out of it), its device's spots `spots` as they are now.
fn others_on_their_edges(q: &Q, cp: (Id<Function>, u16), spots: &super::PinSpotsV) -> bool {
    let placement = placement_of_function(q, cp.0);
    q.table::<CommittedRoute>().iter().any(|(_, r)| {
        r.ends.iter().any(|e| {
            if e.cp == cp || placement_of_function(q, e.cp.0) != placement {
                return false;
            }
            spots.spot(e.cp).is_some_and(|s| match s.out {
                (0, _) => s.at.y == e.at.y,
                _ => s.at.x == e.at.x,
            })
        })
    })
}

/// The layout spaces whose cabinet has a way laid for at least one of its wires ([`stored_way`]), built once per
/// snapshot: what the wire list's Length from reads per row ("site" for a field wire of a cabinet Route has laid).
#[derive(Debug)]
pub struct LaidSpaces;

impl Query for LaidSpaces {
    type Key = ();
    type Value = BTreeSet<Id<LayoutSpace>>;
    const FAMILY: &'static str = "laid_spaces";
    const POLICY: Policy = Policy::Cold;

    fn run(q: &Q, _key: &()) -> Arc<BTreeSet<Id<LayoutSpace>>> {
        Arc::new(
            q.get::<WireRecordSet>(())
                .iter()
                .filter_map(|r| stored_way(q, &r.wire).map(|w| w.space))
                .collect(),
        )
    }
}

/// `route_status(wire)`: whether the wire's stored way holds (doc 12 §8.5): its ends are the pins as they are now, and
/// its run, measured again along its steps over today's ducts, is the run it stored, and it runs over no front the ducts
/// spare it. The first cause found is named: an end that moved to another pin, a device no longer placed, a pin that
/// moved, a duct gone, a duct changed, a front.
pub fn route_status(q: &Q, wire: &PhysicalWire) -> RouteStatus {
    let Some(r) = stored_way(q, wire) else {
        return RouteStatus::None;
    };
    let door = r.way.iter().any(|s| matches!(s, WayStep::Door(_)));
    let stale = |why| RouteStatus::Stale {
        run: r.run,
        door,
        why,
    };
    let now: Vec<(Id<Function>, u16)> = wire.ends.iter().map(|e| (e.cp.function, e.cp.idx)).collect();
    let was: Vec<(Id<Function>, u16)> = r.ends.iter().map(|e| e.cp).collect();
    if let (Some(from), Some(to)) = (
        was.iter().find(|c| !now.contains(c)),
        now.iter().find(|c| !was.contains(c)),
    ) {
        return stale(StaleWhy::EndChanged { from: *from, to: *to });
    }
    for end in &r.ends {
        // The device the layout places: a terminal's strip, else the function's device.
        let device = q.functions().get(end.cp.0).and_then(|f| f.device).map(|d| {
            q.devices()
                .get(d)
                .and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip))
                .unwrap_or(d)
        });
        let spots = placement_of_function(q, end.cp.0).and_then(|p| q.get::<PinSpots>(p).as_ref().clone());
        let Some(spots) = spots else {
            return match device {
                Some(d) => stale(StaleWhy::Unplaced(d)),
                None => stale(StaleWhy::EndChanged {
                    from: end.cp,
                    to: end.cp,
                }),
            };
        };
        let same = spots.surface == end.surface
            && spots.spot(end.cp).is_some_and(|s| s.at == end.at && s.h == end.h);
        if !same {
            // The pin on its other edge, the device where it was: its part or its drawing gave the pin another edge.
            // A device turned half round puts a pin there too; it is told apart by its other pins, which a turn takes
            // to their other edges as well, while another pin's edge leaves them on theirs.
            let flipped = spots.surface == end.surface
                && spots
                    .spot(end.cp)
                    .is_some_and(|s| s.flipped == end.at && s.h == end.h);
            if flipped && others_on_their_edges(q, end.cp, &spots) {
                return stale(StaleWhy::PinMoved(end.cp));
            }
            if let Some(d) = device {
                return stale(StaleWhy::Moved(d));
            }
        }
    }
    match measure(q, &r.ends, &r.way) {
        Ok(run) if run == r.run => match needless_front(q, wire, &r) {
            Some(d) => stale(StaleWhy::OverFront(d)),
            None => RouteStatus::Holds { run: r.run, door },
        },
        Ok(_) => {
            // A way into a door whose stretches all still lie on their ducts: the duct or the door (its size, its
            // hinge, where it hangs) changed, and the stored way does not say which.
            let door_of = r.way.iter().find_map(|s| match s {
                WayStep::Door(d) => Some(*d),
                _ => None,
            });
            let duct = r.way.iter().find_map(|s| match s {
                WayStep::Duct(d) => Some(match door_of {
                    Some(door) => StaleWhy::DuctOrDoor {
                        duct: d.carrier,
                        door,
                    },
                    None => StaleWhy::DuctChanged(d.carrier),
                }),
                _ => None,
            });
            // A direct way's run is its ends': one that differs was stored by another rule; its first end names it.
            let device = || {
                q.functions()
                    .get(r.ends[0].cp.0)
                    .and_then(|f| f.device)
                    .map(StaleWhy::Moved)
            };
            match duct.or_else(device) {
                Some(why) => stale(why),
                None => RouteStatus::None,
            }
        }
        Err(why) => stale(why),
    }
}

// ---------------------------------------------------------------------------------------------------------
// The cabinet's wires

/// What a wire of a cabinet is to Route (doc 12 §8.1, §8.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CabinetWire {
    /// Both ends on devices of the cabinet: Route lays it.
    Routed,
    /// An end outside the cabinet: made on site, no way.
    Site,
    /// A cable's core: cut with its cable, no way.
    Core,
    /// An end not known yet ([`EndPlace::Unknown`]): unfinished, no way, not made on site; why, in Route's words.
    Unfinished(NoWay),
}

/// The cabinet of a layout space: the location node it lays out.
fn location_of_space(q: &Q, space: Id<LayoutSpace>) -> Option<Id<ew_schema::StructureNode>> {
    q.table::<LayoutSpace>().get(space).map(|s| s.location)
}

/// Where an end of a wire lies for the cabinet of a location (doc 13 §2.1, doc 12-3d §8.2): the one answer that the wire
/// record's site ends, Route's plan and card, EW-MFG-001, EW-LAY-011, the glands, the unplaced list, what is not fitted
/// in the cabinet and a terminal's right side read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EndPlace {
    /// On a device in the cabinet: at its location or at one under it ([`apart`]).
    Inside,
    /// Outside the cabinet, made on site: an external point (`None`), or a device of another location (`Some`), also
    /// one whose location has a layout space of its own.
    Outside(Option<Id<ew_schema::StructureNode>>),
    /// Outside every cabinet, made on site: a device that stands on the machine (doc 12 §2.7: an actuator, a sensor
    /// mounted on one), whatever its location, which is given.
    OnMachine(Option<Id<ew_schema::StructureNode>>),
    /// Not known yet: an open end (an interruption point without a partner), or an end on a device without a location.
    /// Its wire is unfinished ([`CabinetWire::Unfinished`]): no way, and not made on site.
    Unknown,
}

/// The location of the cabinet that holds the location `node` ([`super::queries::Cabinets`]); `None` for one no layout
/// space lays out, itself or above it.
pub fn cabinet_of(q: &Q, node: Id<ew_schema::StructureNode>) -> Option<Id<ew_schema::StructureNode>> {
    q.get::<super::queries::Cabinets>(()).get(&node).copied()
}

/// Whether the site lies between two locations (doc 13 §2.1), the one rule of what is in one place: not between two
/// that one cabinet holds, nor, where no cabinet holds either, between a location and one under it. Two cabinets are
/// apart wherever they stand in the tree, and so are a cabinet and what no cabinet holds.
pub fn apart(q: &Q, a: Id<ew_schema::StructureNode>, b: Id<ew_schema::StructureNode>) -> bool {
    match (cabinet_of(q, a), cabinet_of(q, b)) {
        (None, None) => {
            use crate::fluid_rows::steps_up;
            steps_up(q, a, b).is_none() && steps_up(q, b, a).is_none()
        }
        (a, b) => a != b,
    }
}

/// Where a device stands for the cabinet of `loc` ([`EndPlace`]): on the machine whatever its location, else where its
/// location says. `Unknown` for no device, and where only one of the two has a location; `loc` is `None` for the cabinet
/// of a strip without a location, which holds the devices without one.
pub fn device_place(
    q: &Q,
    device: Option<Id<Device>>,
    loc: Option<Id<ew_schema::StructureNode>>,
) -> EndPlace {
    let Some(device) = device else {
        return EndPlace::Unknown;
    };
    let node = super::queries::location_of(q, device);
    if q.get::<super::queries::OnMachine>(()).contains(&device) {
        return EndPlace::OnMachine(node);
    }
    match (node, loc) {
        (None, None) => EndPlace::Inside,
        (Some(a), Some(b)) if !apart(q, a, b) => EndPlace::Inside,
        (Some(_), Some(_)) => EndPlace::Outside(node),
        _ => EndPlace::Unknown,
    }
}

/// Where `end` lies for the cabinet of the location `loc` ([`EndPlace`]).
pub fn end_place(q: &Q, end: &WireEnd, loc: Id<ew_schema::StructureNode>) -> EndPlace {
    match end.kind {
        EndKind::External => EndPlace::Outside(None),
        EndKind::Open => EndPlace::Unknown,
        EndKind::Device => device_place(
            q,
            q.functions().get(end.cp.function).and_then(|f| f.device),
            Some(loc),
        ),
    }
}

/// The locations laid out by the project's layout spaces.
pub fn laid_locations(q: &Q) -> BTreeSet<Id<ew_schema::StructureNode>> {
    q.table::<LayoutSpace>().iter().map(|(_, s)| s.location).collect()
}

/// What the site makes of a two-ended wire or tube ([`site_ends`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SiteEnds {
    /// Whether each end is a site end: the cabinet, which a layout space names, does not hold it.
    pub ends: [bool; 2],
    /// Whether the wire or tube as a whole is cut and laid on site, not in the shop.
    pub made: bool,
}

/// Which ends of a two-ended wire or tube are site ends, and whether it is made on site (doc 13 §2.1, §9.3); `external`:
/// whether each end is outside the project; `devices`: the device each end is on. One rule for a wire and a tube.
///
/// It is made on site with an external end, with an end on the machine in a project with a cabinet (within one location
/// only a drawn cabinet tells the machine apart), and with its ends in two locations that lie [`apart`]. Its site ends
/// are its external ends, its ends on the machine, and, of two locations apart, the ends a cabinet does not hold; between
/// two cabinets, and where a cabinet is drawn but holds neither, both. In a project without a cabinet nothing says whose
/// end is whose: no end but an external one is a site end.
pub(crate) fn site_ends(
    q: &Q,
    external: [bool; 2],
    devices: [Option<Id<Device>>; 2],
    spaces: &BTreeSet<Id<ew_schema::StructureNode>>,
) -> SiteEnds {
    let drawn = spaces.first().copied();
    let machine =
        devices.map(|d| drawn.is_some() && matches!(device_place(q, d, drawn), EndPlace::OnMachine(_)));
    let at = devices.map(|d| d.and_then(|d| super::queries::location_of(q, d)));
    let apart = match (at, machine) {
        ([Some(a), Some(b)], [false, false]) => apart(q, a, b),
        _ => false,
    };
    let held = at.map(|n| n.is_some_and(|n| cabinet_of(q, n).is_some()));
    let ends =
        [0, 1].map(|i| external[i] || machine[i] || (apart && drawn.is_some() && (!held[i] || held[1 - i])));
    SiteEnds {
        ends,
        made: ends[0] || ends[1] || apart,
    }
}

/// `cabinet_wires(space)`: the wires of the cabinet a layout space lays out, in the order of the wire list, each with
/// what it is to Route (doc 12 §8.2): a wire with both ends on devices of the space's location is routed, one with an
/// end outside is made on site, a cable's core is cut with its cable, and an unfinished wire (an end
/// [`EndPlace::Unknown`]) gets no way and says why. The plan, EW-MFG-001 and the card's counts read it.
pub fn cabinet_wires(q: &Q, space: Id<LayoutSpace>) -> Vec<(WireRecord, CabinetWire)> {
    let Some(loc) = location_of_space(q, space) else {
        return Vec::new();
    };
    q.get::<WireRecordSet>(())
        .iter()
        .filter_map(|r| Some((r.clone(), classify(q, &r.wire, loc)?)))
        .collect()
}

/// What a wire is to the cabinet of `space` ([`cabinet_wires`]); `None` for a wire with no end in it.
pub fn cabinet_wire(q: &Q, space: Id<LayoutSpace>, wire: &PhysicalWire) -> Option<CabinetWire> {
    classify(q, wire, location_of_space(q, space)?)
}

/// What a wire is to the cabinet of the location `loc`, by where its ends lie ([`end_place`]); `None` for a wire with
/// no end in it, and for one that is not laid ([`crate::wire_record::not_laid`]).
fn classify(q: &Q, wire: &PhysicalWire, loc: Id<ew_schema::StructureNode>) -> Option<CabinetWire> {
    let at = wire.ends.map(|e| end_place(q, &e, loc));
    if !at.contains(&EndPlace::Inside) || crate::wire_record::not_laid(q, wire).is_some() {
        return None;
    }
    Some(match at {
        _ if wire.core.is_some() => CabinetWire::Core,
        [EndPlace::Inside, EndPlace::Inside] => CabinetWire::Routed,
        _ => match wire.ends.iter().zip(at).find(|(_, p)| *p == EndPlace::Unknown) {
            Some((e, _)) if e.kind == EndKind::Open => {
                CabinetWire::Unfinished(NoWay::OpenEnd((e.cp.function, e.cp.idx)))
            }
            Some((e, _)) => CabinetWire::Unfinished(NoWay::NoLocation((e.cp.function, e.cp.idx))),
            None => CabinetWire::Site,
        },
    })
}

/// The cabinet a wire belongs to and what it is to Route there ([`cabinet_wires`]); `None` for a wire of no cabinet.
pub fn space_of_wire(q: &Q, r: &WireRecord) -> Option<(Id<LayoutSpace>, CabinetWire)> {
    q.table::<LayoutSpace>()
        .iter()
        .find_map(|(space, s)| Some((space, classify(q, &r.wire, s.location)?)))
}

/// The device without a location at an end of a cabinet's wire ([`NoWay::NoLocation`]), which keeps the wire from a
/// way and so from its length: what the cut list and Contents name as why its length is missing; `None` for any other
/// wire.
pub fn unlocated_end(q: &Q, r: &WireRecord) -> Option<Id<Device>> {
    match space_of_wire(q, r)? {
        (_, CabinetWire::Unfinished(NoWay::NoLocation((f, _)))) => q.functions().get(f)?.device,
        _ => None,
    }
}

/// The first panel page in page order that shows a space's plate: where Route runs for its cabinet.
pub fn cabinet_page(q: &Q, space: Id<LayoutSpace>) -> Option<Id<ew_schema::Page>> {
    let plate = plate_of_space(q, space)?;
    let order = q.get::<crate::DrawnPageOrder>(());
    super::surface_pages(q, plate).into_iter().min_by_key(|p| {
        (
            order.position(crate::PageRef::Drawn(*p)).unwrap_or(usize::MAX),
            *p,
        )
    })
}

// ---------------------------------------------------------------------------------------------------------
// The plan

/// Which wires Route plans (doc 12 §8.5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RouteScope {
    /// The wires without a way and those whose way no longer holds.
    Due,
    /// These wires, whatever their state.
    Wires(BTreeSet<Id<Connection>>),
    /// Every wire of the cabinet.
    All,
}

/// Why a wire of the cabinet gets no way (doc 12 §8.2); the words are [`crate::text::no_way`]'s.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoWay {
    /// An end's device is not placed.
    Unplaced(Id<Device>),
    /// An end's device mounts on no surface of its own (exempt from the layout: an earth stud in the plate's hole, a
    /// device on its parent), so it has no place to lay a way to.
    NotMounted(Id<Device>),
    /// An end's pin meets no duct and the wire has no direct way; the rail its device stands on.
    NoDuct {
        /// The pin.
        cp: (Id<Function>, u16),
        /// The rail of its device, if it stands on one.
        rail: Option<Id<Carrier>>,
    },
    /// An end's pin has a duct on its line, another device stands between, and the wire has no direct way.
    Blocked((Id<Function>, u16)),
    /// An end's device stands on a face Route lays no wires on (a side, the top, the bottom): the device and the face.
    OffPlate {
        /// The device.
        device: Id<Device>,
        /// The face it stands on.
        surface: Id<MountingSurface>,
    },
    /// An end's device stands on another mounting plate of the cabinet than the one Route lays wires on.
    OtherPlate {
        /// The device.
        device: Id<Device>,
        /// The plate it stands on.
        surface: Id<MountingSurface>,
    },
    /// The two ends stand in two doors: Route lays no wire from door to door.
    TwoDoors(Id<Device>, Id<Device>),
    /// Both pins meet a duct, but no way through the ducts joins them.
    DuctsApart {
        /// The first pin.
        a: (Id<Function>, u16),
        /// The other pin.
        b: (Id<Function>, u16),
    },
    /// A door gives no size, so the way into it finds no hinge edge.
    DoorWithoutSize(Id<MountingSurface>),
    /// An end is open (an interruption point without a partner): the wire is unfinished.
    OpenEnd((Id<Function>, u16)),
    /// An end is on a device without a location (or on no device): the wire is unfinished.
    NoLocation((Id<Function>, u16)),
}

/// A way laid for a wire: its ends, its steps and its run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Way {
    /// The two ends, From first.
    pub ends: [RouteEnd; 2],
    /// The steps; empty for a direct way.
    pub steps: Vec<WayStep>,
    /// The run.
    pub run: Nm,
}

impl Way {
    /// Whether the way crosses a door's hinge.
    pub fn door(&self) -> bool {
        self.steps.iter().any(|s| matches!(s, WayStep::Door(_)))
    }

    /// The record that stores it for `wire` in `space`.
    pub fn record(&self, space: Id<LayoutSpace>, wire: Id<Connection>) -> CommittedRoute {
        CommittedRoute {
            id: v5::route_id(wire),
            v: 1,
            space,
            wire,
            ends: self.ends.clone(),
            way: self.steps.clone(),
            run: self.run,
            extra: Extra::new(),
        }
    }
}

/// What the plan says of one wire of the cabinet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Planned {
    /// A way laid now.
    Way(Way),
    /// Not planned: its stored way stays.
    Kept,
    /// No way, and why.
    NoWay(NoWay),
    /// Made on site.
    Site,
    /// A cable's core.
    Core,
}

/// One wire of the plan.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlannedWire {
    /// The wire.
    pub wire: WireRecord,
    /// What the plan says of it.
    pub planned: Planned,
}

/// The value of [`plan_routes`]: the cabinet's wires in the order of the wire list, each with what the plan says.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RoutePlan {
    /// The wires.
    pub wires: Vec<PlannedWire>,
    /// The stored ways the next store removes: those of the space whose wire is no longer a wire of the cabinet, and the
    /// old way of a wire with a typed length that the plan lays no way for.
    pub gone: Vec<Id<CommittedRoute>>,
}

/// The plate of a layout space: the plate surface of its enclosure (the smallest ID).
pub fn plate_of_space(q: &Q, space: Id<LayoutSpace>) -> Option<Id<MountingSurface>> {
    let enclosures: BTreeSet<Id<Enclosure>> = q
        .table::<Enclosure>()
        .iter()
        .filter(|(_, e)| e.space == space)
        .map(|(id, _)| id)
        .collect();
    q.table::<MountingSurface>()
        .iter()
        .filter(|(_, s)| enclosures.contains(&s.enclosure) && s.kind == SurfaceKind::Plate)
        .map(|(id, _)| id)
        .min()
}

/// One end of a wire resolved on the layout.
struct End {
    cp: (Id<Function>, u16),
    placement: Id<Placement>,
    device: Id<Device>,
    spot: PinSpot,
    surface: Id<MountingSurface>,
    footprint: Rect,
}

impl End {
    fn record(&self) -> RouteEnd {
        RouteEnd {
            cp: self.cp,
            surface: self.surface,
            at: self.spot.at,
            h: self.spot.h,
            extra: Extra::new(),
        }
    }
}

/// The room each duct holds: per duct index the stretches `(lo, hi, area)` of the ways laid in it.
type Room = BTreeMap<usize, Vec<(i128, i128, i128)>>;

/// The stretches of a way through the ducts: per stretch the duct's index and the positions it runs from and to.
type Stretches = Vec<(usize, i128, i128)>;

/// Whether the stretch `[a, b]` of duct `i` has room for a wire of `area` under the limit.
fn has_room(room: &Room, i: usize, a: i128, b: i128, area: i128, cap: i128) -> bool {
    let (lo, hi) = (a.min(b), a.max(b));
    let held = room.get(&i).map(Vec::as_slice).unwrap_or(&[]);
    let mut cuts: Vec<i128> = vec![lo, hi];
    cuts.extend(
        held.iter()
            .flat_map(|s| [s.0, s.1])
            .filter(|x| lo < *x && *x < hi),
    );
    cuts.sort_unstable();
    cuts.dedup();
    let pieces: Vec<(i128, i128)> = if cuts.len() < 2 {
        vec![(lo, hi)]
    } else {
        cuts.windows(2).map(|w| (w[0], w[1])).collect()
    };
    pieces.iter().all(|(p0, p1)| {
        let sum: i128 = held
            .iter()
            .filter(|s| s.0 <= *p0 && *p1 <= s.1)
            .map(|s| s.2)
            .sum();
        (sum + area) * 100 <= cap
    })
}

/// What a way costs, the one order Route compares ways in (doc 12 §8.1, §8.4), the first member before the next: how
/// often it runs over a device's front, whether it takes a duct over the fill limit, and its length.
type Cost = (i128, bool, i128);

/// The best way through the ducts between the entries of two pins by its [`Cost`], or `None`.
fn best_way(
    graph: &DuctGraphV,
    from: &[Entry],
    to: &[Entry],
    room: &Room,
    area: i128,
    caps: &[i128],
) -> Option<(Stretches, Cost)> {
    [Some(caps), None]
        .into_iter()
        .filter_map(|c| {
            let (way, (fronts, run)) = shortest(graph, from, to, room, area, c)?;
            Some((way, (fronts, c.is_none(), run)))
        })
        .min_by_key(|(_, cost)| *cost)
}

/// The way through the ducts between the entries of two pins over the fewest fronts, the shortest of them, with room
/// under the limit when `caps` is given: its stretches `(duct, from, to)` in order, the fronts and the length, or
/// `None`.
fn shortest(
    graph: &DuctGraphV,
    from: &[Entry],
    to: &[Entry],
    room: &Room,
    area: i128,
    caps: Option<&[i128]>,
) -> Option<(Stretches, (i128, i128))> {
    // The nodes: per duct its joint and entry positions, in (duct, position) order; then the two ends.
    let mut pos: Vec<Vec<i128>> = vec![Vec::new(); graph.ducts.len()];
    for j in &graph.joints {
        pos[j.a.0].push(j.a.1);
        pos[j.b.0].push(j.b.1);
    }
    for e in from.iter().chain(to) {
        pos[e.duct].push(e.pos);
    }
    for p in &mut pos {
        p.sort_unstable();
        p.dedup();
    }
    let mut base = Vec::with_capacity(pos.len());
    let mut n = 0;
    for p in &pos {
        base.push(n);
        n += p.len();
    }
    let node = |d: usize, x: i128| base[d] + pos[d].binary_search(&x).unwrap_or(0);
    let (s, t) = (n, n + 1);
    let mut adj: Vec<Vec<(usize, (i128, i128))>> = vec![Vec::new(); n + 2];
    for (d, p) in pos.iter().enumerate() {
        for k in 1..p.len() {
            let ok = caps.is_none_or(|c| has_room(room, d, p[k - 1], p[k], area, c[d]));
            if ok {
                let (a, b, w) = (base[d] + k - 1, base[d] + k, (0, p[k] - p[k - 1]));
                adj[a].push((b, w));
                adj[b].push((a, w));
            }
        }
    }
    for j in &graph.joints {
        let (a, b) = (node(j.a.0, j.a.1), node(j.b.0, j.b.1));
        adj[a].push((b, (0, j.len)));
        adj[b].push((a, (0, j.len)));
    }
    let enter = |e: &Entry| (i128::from(e.front), e.stub + e.climb);
    for e in from {
        adj[s].push((node(e.duct, e.pos), enter(e)));
    }
    for e in to {
        adj[node(e.duct, e.pos)].push((t, enter(e)));
    }
    let mut dist: Vec<Option<(i128, i128)>> = vec![None; n + 2];
    let mut prev: Vec<Option<usize>> = vec![None; n + 2];
    let mut heap = BinaryHeap::new();
    dist[s] = Some((0, 0));
    heap.push(Reverse(((0, 0), s)));
    while let Some(Reverse((c, u))) = heap.pop() {
        if dist[u].is_some_and(|d| c > d) {
            continue;
        }
        if u == t {
            break;
        }
        for &(v, w) in &adj[u] {
            let nc = (c.0 + w.0, c.1 + w.1);
            if dist[v].is_none_or(|d| nc < d) {
                dist[v] = Some(nc);
                prev[v] = Some(u);
                heap.push(Reverse((nc, v)));
            }
        }
    }
    let cost = dist[t]?;
    let mut path = Vec::new();
    let mut at = prev[t];
    while let Some(u) = at {
        if u == s {
            break;
        }
        path.push(u);
        at = prev[u];
    }
    path.reverse();
    let owner: Vec<usize> = pos
        .iter()
        .enumerate()
        .flat_map(|(d, p)| std::iter::repeat_n(d, p.len()))
        .collect();
    let mut stretches: Stretches = Vec::new();
    for u in path {
        let d = owner[u];
        let x = pos[d][u - base[d]];
        match stretches.last_mut() {
            Some(last) if last.0 == d => last.2 = x,
            _ => stretches.push((d, x, x)),
        }
    }
    Some((stretches, cost))
}

/// The doors of a plate's enclosure: the surfaces Route lays wires into beside the plate.
fn doors_of(q: &Q, plate: Id<MountingSurface>) -> BTreeSet<Id<MountingSurface>> {
    let surfaces = q.table::<MountingSurface>();
    let Some(enclosure) = surfaces.get(plate).map(|s| s.enclosure) else {
        return BTreeSet::new();
    };
    surfaces
        .iter()
        .filter(|(_, s)| s.enclosure == enclosure && s.kind == SurfaceKind::Door)
        .map(|(id, _)| id)
        .collect()
}

/// The footprints of the placements on `surface`.
fn footprints_on(q: &Q, surface: Id<MountingSurface>) -> Vec<(Id<Placement>, Rect)> {
    q.table::<Placement>()
        .iter()
        .filter_map(|(id, _)| {
            let s = q.get::<PinSpots>(id);
            let s = s.as_ref().as_ref()?;
            (s.surface == surface).then_some((id, s.footprint))
        })
        .collect()
}

/// The rail a placement stands on.
fn rail_of(q: &Q, placement: Id<Placement>) -> Option<Id<Carrier>> {
    match q.table::<Placement>().get(placement)?.carrier {
        ew_schema::CarrierRef::Carrier(c) => Some(c),
        _ => None,
    }
}

/// Whether two placements stand side by side on one rail, no footprint between them (or are one).
fn neighbours(q: &Q, a: Id<Placement>, b: Id<Placement>) -> bool {
    if a == b {
        return true;
    }
    let (Some(ra), Some(rb)) = (rail_of(q, a), rail_of(q, b)) else {
        return false;
    };
    if ra != rb {
        return false;
    }
    let occ = q.get::<RailOccupancy>(ra);
    let at = |p| occ.iter().position(|o| o.placement == p);
    matches!((at(a), at(b)), (Some(x), Some(y)) if x.abs_diff(y) == 1)
}

/// `plan_routes(space, scope)`: the one pass of doc 12 §8.4 over the cabinet of `space`. The planned wires are laid one
/// after another in the order of the wire list; each takes, of its ways through the ducts and its direct one, the way of
/// the least [`Cost`]. The ways not planned hold their room. Run by `layout.route` and by Route's preview.
pub fn plan_routes(q: &Q, space: Id<LayoutSpace>, scope: &RouteScope) -> RoutePlan {
    let wires = cabinet_wires(q, space);
    let Some(plate) = plate_of_space(q, space) else {
        return RoutePlan {
            wires: wires
                .into_iter()
                .map(|(wire, kind)| PlannedWire {
                    planned: match kind {
                        CabinetWire::Site => Planned::Site,
                        CabinetWire::Core => Planned::Core,
                        CabinetWire::Unfinished(why) => Planned::NoWay(why),
                        CabinetWire::Routed => Planned::Kept,
                    },
                    wire,
                })
                .collect(),
            gone: Vec::new(),
        };
    };
    let graph = q.get::<DuctGraph>(plate);
    let limit = i128::from(fill_limit(q));
    let caps: Vec<i128> = graph
        .ducts
        .iter()
        .map(|d| limit * inner_area(q, d.carrier).0)
        .collect();
    let footprints = footprints_on(q, plate);
    let on = Surfaces {
        plate,
        doors: doors_of(q, plate),
    };
    let planned = |r: &WireRecord| match scope {
        RouteScope::All => true,
        RouteScope::Wires(set) => set.contains(&r.wire.id),
        RouteScope::Due => !matches!(route_status(q, &r.wire), RouteStatus::Holds { .. }),
    };
    // The room the ways not planned hold.
    let mut room: Room = BTreeMap::new();
    for (r, kind) in &wires {
        if *kind != CabinetWire::Routed || planned(r) {
            continue;
        }
        let (Some(way), Some((area, _))) = (stored_way(q, &r.wire), wire_area(q, r)) else {
            continue;
        };
        hold(&mut room, &graph, &way.way, area);
    }
    // A stored way is current for a wire the cabinet routes; any other record of the space is a leftover to remove.
    let current: BTreeSet<Id<Connection>> = wires
        .iter()
        .filter(|(_, kind)| *kind == CabinetWire::Routed)
        .map(|(r, _)| r.wire.id)
        .collect();
    let mut out = Vec::with_capacity(wires.len());
    // The old ways of typed wires that get no new one.
    let mut dropped = Vec::new();
    for (r, kind) in wires {
        let p = match kind {
            CabinetWire::Site => Planned::Site,
            CabinetWire::Core => Planned::Core,
            CabinetWire::Unfinished(why) => Planned::NoWay(why),
            CabinetWire::Routed if !planned(&r) => Planned::Kept,
            CabinetWire::Routed => {
                let area = wire_area(q, &r).map_or(0, |a| a.0);
                match lay(q, &r.wire, &on, &graph, &footprints, &room, area, &caps) {
                    Ok(way) => {
                        hold(&mut room, &graph, &way.steps, area);
                        Planned::Way(way)
                    }
                    Err(why) => {
                        // A typed length stands without a way: an old way that no longer holds goes, and with it what
                        // EW-LAY-011 says of the wire.
                        if matches!(r.length, WireLength::Typed(_))
                            && matches!(route_status(q, &r.wire), RouteStatus::Stale { .. })
                        {
                            dropped.push(v5::route_id(r.wire.id));
                        }
                        Planned::NoWay(why)
                    }
                }
            }
        };
        out.push(PlannedWire { wire: r, planned: p });
    }
    let mut gone: Vec<Id<CommittedRoute>> = q
        .table::<CommittedRoute>()
        .iter()
        .filter(|(id, c)| c.space == space && (!current.contains(&c.wire) || *id != v5::route_id(c.wire)))
        .map(|(id, _)| id)
        .collect();
    gone.extend(dropped);
    RoutePlan { wires: out, gone }
}

/// Adds the stretches of a way to the room its ducts hold.
fn hold(room: &mut Room, graph: &DuctGraphV, way: &[WayStep], area: i128) {
    for s in way {
        if let WayStep::Duct(d) = s
            && let Some(i) = graph.index(d.carrier)
        {
            let (a, b) = (i128::from(d.from.0), i128::from(d.to.0));
            room.entry(i).or_default().push((a.min(b), a.max(b), area));
        }
    }
}

/// The surfaces Route lays wires on in a cabinet: its plate and its doors.
struct Surfaces {
    plate: Id<MountingSurface>,
    doors: BTreeSet<Id<MountingSurface>>,
}

/// Resolves an end of a wire on the layout: on the plate or in a door.
fn resolve(q: &Q, cp: (Id<Function>, u16), on: &Surfaces) -> Result<End, NoWay> {
    let device = q.functions().get(cp.0).and_then(|f| f.device);
    let unplaced = || match device {
        Some(d) if matches!(*q.get::<Mountable>(d), Mountability::Exempt(_)) => NoWay::NotMounted(d),
        _ => NoWay::Unplaced(device.unwrap_or(Id::from_uuid(ew_ids::Uuid::nil()))),
    };
    let placement = placement_of_function(q, cp.0).ok_or_else(unplaced)?;
    let spots = q.get::<PinSpots>(placement);
    let spots = spots.as_ref().as_ref().ok_or_else(unplaced)?;
    let placed = q.table::<Placement>().get(placement).map_or_else(
        || device.unwrap_or(Id::from_uuid(ew_ids::Uuid::nil())),
        |p| p.device,
    );
    if spots.surface != on.plate && !on.doors.contains(&spots.surface) {
        let plate = q
            .table::<MountingSurface>()
            .get(spots.surface)
            .is_some_and(|s| s.kind == SurfaceKind::Plate);
        return Err(if plate {
            NoWay::OtherPlate {
                device: placed,
                surface: spots.surface,
            }
        } else {
            NoWay::OffPlate {
                device: placed,
                surface: spots.surface,
            }
        });
    }
    let spot = spots.spot(cp).cloned().ok_or(NoWay::NoDuct {
        cp,
        rail: rail_of(q, placement),
    })?;
    Ok(End {
        cp,
        placement,
        device: placed,
        spot,
        surface: spots.surface,
        footprint: spots.footprint,
    })
}

/// The placement whose front the straight way between two pins, across and along, runs over: `None` where one of its two
/// corners keeps it clear of the inside of every footprint, as for a jumper along one edge.
fn direct_front(a: &RouteEnd, b: &RouteEnd, footprints: &[(Id<Placement>, Rect)]) -> Option<Id<Placement>> {
    let at = |e: &RouteEnd| (i128::from(e.at.x.0), i128::from(e.at.y.0));
    let (a, b) = (at(a), at(b));
    let over = |c: (i128, i128)| {
        let hit = footprints
            .iter()
            .find(|(_, r)| crosses(*r, a, c) || crosses(*r, c, b));
        hit.map(|(p, _)| *p)
    };
    let drawn = over((b.0, a.1))?;
    over((a.0, b.1)).map(|_| drawn)
}

/// The placements over whose front a way runs (doc 12 §8.1): from a pin back over its device to a duct behind it, or
/// straight between two pins; as many as its [`Cost`] counts.
fn fronts(q: &Q, ends: &[RouteEnd; 2], way: &[WayStep]) -> Vec<Id<Placement>> {
    let [first, last] = ends;
    let spot = |e: &RouteEnd| {
        let p = placement_of_function(q, e.cp.0)?;
        Some((p, q.get::<PinSpots>(p).as_ref().as_ref()?.spot(e.cp)?.out))
    };
    if way.is_empty() {
        // Two devices of one door are joined behind it: their pins have no way out of an edge.
        return match spot(first) {
            Some((_, out)) if out != (0, 0) => {
                Vec::from_iter(direct_front(first, last, &footprints_on(q, first.surface)))
            }
            _ => Vec::new(),
        };
    }
    let back = |e: &RouteEnd, step: Option<&WayStep>, start: bool| {
        let Some(WayStep::Duct(d)) = step else {
            return None;
        };
        let pos = i128::from(if start { d.from.0 } else { d.to.0 });
        let (_, foot) = DuctLine::of(q, d.carrier)?.at(pos)?;
        let (p, out) = spot(e)?;
        let along = (foot.0 - i128::from(e.at.x.0)) * i128::from(out.0)
            + (foot.1 - i128::from(e.at.y.0)) * i128::from(out.1);
        (along < 0).then_some(p)
    };
    [back(first, way.first(), true), back(last, way.last(), false)]
        .into_iter()
        .flatten()
        .collect()
}

/// Whether a stored way runs over the front of a device (doc 12 §8.1): what a wire's Length says of it.
pub fn over_front(q: &Q, r: &CommittedRoute) -> bool {
    !fronts(q, &r.ends, &r.way).is_empty()
}

/// The device over whose front the stored way `r` of `wire` runs although Route lays the wire over fewer.
fn needless_front(q: &Q, wire: &PhysicalWire, r: &CommittedRoute) -> Option<Id<Device>> {
    let over = fronts(q, &r.ends, &r.way);
    let front = *over.first()?;
    let plate = plate_of_space(q, r.space)?;
    let graph = q.get::<DuctGraph>(plate);
    let on = Surfaces {
        plate,
        doors: doors_of(q, plate),
    };
    // Which fronts a way runs over does not hang on the room in the ducts: they count as empty.
    let caps = vec![0; graph.ducts.len()];
    let way = lay(
        q,
        wire,
        &on,
        &graph,
        &footprints_on(q, plate),
        &Room::new(),
        0,
        &caps,
    )
    .ok()?;
    let fewer = fronts(q, &way.ends, &way.steps).len() < over.len();
    fewer.then(|| q.table::<Placement>().get(front).map(|p| p.device))?
}

/// The steps of a way through the ducts of `graph`.
fn duct_steps(graph: &DuctGraphV, stretches: Stretches) -> Vec<WayStep> {
    stretches
        .into_iter()
        .map(|(d, from, to)| {
            WayStep::Duct(DuctStretch {
                carrier: graph.ducts[d].carrier,
                from: Nm(i64::try_from(from).unwrap_or(0)),
                to: Nm(i64::try_from(to).unwrap_or(0)),
                extra: Extra::new(),
            })
        })
        .collect()
}

/// Why the pin of `end`, without an entry, gets no way: something stands in the way to a duct, else there is none.
fn no_entry(q: &Q, graph: &DuctGraphV, end: &End) -> NoWay {
    if entries(graph, &end.spot, end.footprint, &[]).is_empty() {
        NoWay::NoDuct {
            cp: end.cp,
            rail: rail_of(q, end.placement),
        }
    } else {
        NoWay::Blocked(end.cp)
    }
}

/// Lays one wire: of its best way through the ducts and its direct way the one of the less [`Cost`]; a wire into a
/// door through the ducts and across the hinge ([`lay_door`]); two devices of one door directly.
#[allow(clippy::too_many_arguments)]
fn lay(
    q: &Q,
    wire: &PhysicalWire,
    on: &Surfaces,
    graph: &DuctGraphV,
    footprints: &[(Id<Placement>, Rect)],
    room: &Room,
    area: i128,
    caps: &[i128],
) -> Result<Way, NoWay> {
    let [a, b] = wire.ends.map(|e| (e.cp.function, e.cp.idx));
    let (ea, eb) = (resolve(q, a, on)?, resolve(q, b, on)?);
    let ends = [ea.record(), eb.record()];
    match (ea.surface == on.plate, eb.surface == on.plate) {
        (true, true) => {}
        (false, false) if ea.surface == eb.surface => {
            let run = measure(q, &ends, &[]).unwrap_or(Nm::ZERO);
            return Ok(Way {
                ends,
                steps: Vec::new(),
                run,
            });
        }
        // Between two doors: Route lays no such wire.
        (false, false) => return Err(NoWay::TwoDoors(ea.device, eb.device)),
        (true, false) => return lay_door(q, &ea, &eb, false, on.plate, graph, footprints, room, area, caps),
        (false, true) => return lay_door(q, &eb, &ea, true, on.plate, graph, footprints, room, area, caps),
    }
    let direct_over = direct_front(&ends[0], &ends[1], footprints);
    let footprints: Vec<Rect> = footprints.iter().map(|f| f.1).collect();
    let direct = neighbours(q, ea.placement, eb.placement)
        .then(|| measure(q, &ends, &[]).ok())
        .flatten()
        .map(|run| (i128::from(direct_over.is_some()), false, i128::from(run.0)));
    let na = entries(graph, &ea.spot, ea.footprint, &footprints);
    let nb = entries(graph, &eb.spot, eb.footprint, &footprints);
    let chosen = match (best_way(graph, &na, &nb, room, area, caps), direct) {
        (Some((s, c)), d) if d.is_none_or(|d| c <= d) => Some(duct_steps(graph, s)),
        (_, d) => d.map(|_| Vec::new()),
    };
    let Some(steps) = chosen else {
        // A pin that meets no duct, else two pins whose ducts no way joins.
        return Err(match (na.is_empty(), nb.is_empty()) {
            (true, _) => no_entry(q, graph, &ea),
            (_, true) => no_entry(q, graph, &eb),
            _ => NoWay::DuctsApart {
                a: ea.spot.cp,
                b: eb.spot.cp,
            },
        });
    };
    let run = measure(q, &ends, &steps).unwrap_or(Nm::ZERO);
    Ok(Way { ends, steps, run })
}

/// Lays a wire from the pin `plate_end` on the plate to the pin `door_end` in a door (doc 12 §8.1): through the ducts
/// to the end or the corner of a duct from which the rest into the door is shortest ([`door_rest`]), by the least
/// [`Cost`]; `door_first` when the door's end is the wire's first.
#[allow(clippy::too_many_arguments)]
fn lay_door(
    q: &Q,
    plate_end: &End,
    door_end: &End,
    door_first: bool,
    plate: Id<MountingSurface>,
    graph: &DuctGraphV,
    footprints: &[(Id<Placement>, Rect)],
    room: &Room,
    area: i128,
    caps: &[i128],
) -> Result<Way, NoWay> {
    let into = door_end.record();
    let footprints: Vec<Rect> = footprints.iter().map(|f| f.1).collect();
    let from = entries(graph, &plate_end.spot, plate_end.footprint, &footprints);
    // Every end and corner of a duct, with the rest from there as its stub.
    let exits: Vec<Entry> = graph
        .ducts
        .iter()
        .enumerate()
        .flat_map(|(i, d)| (0..d.path.len()).map(move |k| (i, d.start_of(k), d.path[k])))
        .filter_map(|(duct, pos, p)| {
            Some(Entry {
                duct,
                pos,
                stub: door_rest(q, plate, p, &into)?,
                climb: 0,
                front: false,
            })
        })
        .collect();
    let Some((stretches, _)) = best_way(graph, &from, &exits, room, area, caps) else {
        return Err(if from.is_empty() {
            no_entry(q, graph, plate_end)
        } else {
            NoWay::DoorWithoutSize(door_end.surface)
        });
    };
    let mut steps = duct_steps(graph, stretches);
    steps.push(WayStep::Door(door_end.surface));
    let ends = if door_first {
        steps.reverse();
        for s in &mut steps {
            if let WayStep::Duct(d) = s {
                std::mem::swap(&mut d.from, &mut d.to);
            }
        }
        [into, plate_end.record()]
    } else {
        [plate_end.record(), into]
    };
    let run = measure(q, &ends, &steps).unwrap_or(Nm::ZERO);
    Ok(Way { ends, steps, run })
}
