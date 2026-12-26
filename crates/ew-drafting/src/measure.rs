// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one measure of a page (docs/design/06a-drafting.md §1.2): [`measure`] says what is a fault, counts what a
//! reader weighs, and reports the figures `ew layout` prints. It draws the marks from the routes
//! ([`crate::marks::draw_marks`]) and places the labels with [`settle_labels`] first, so it judges the texts where the
//! page shows them. Each fault and each cost has its function below, with its definition.

use std::collections::{BTreeMap, BTreeSet};

use crate::consts::{
    BEND, CROSSING, HALF, HALF_STEP_EXTRA, LABEL_CLASH, LABEL_RANK, MARK_JOG, STEP, TEXT_CROSSED, TEXT_STEP,
    TICKS_PER_STEP,
};
use crate::geom::{self, Seg};
use crate::labels::{Settled, settle_labels};
use crate::model::{
    DraftPage, End, Junction, JunctionId, LabelId, LabelKind, Part, PartId, PinId, Pt, Rect, Side, Tick,
    Wire, WireId,
};

/// What a wire runs through without ending there (F2).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Passed {
    /// A pin.
    Pin(PinId),
    /// A junction.
    Junction(JunctionId),
}

/// A text of the page, as a finding names it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum TextRef {
    /// A label.
    Label(LabelId),
    /// A fixed text, by its owner's ID and its box.
    Fixed(ew_ids::Uuid, Rect),
}

/// What a part lies on (F7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LiesOn {
    /// Nothing: it leaves the drawing area.
    Outside,
    /// The body of another part.
    Body(PartId),
    /// Another part with a pin of each on one point, whether the bodies overlap or not: its own pin, the other's.
    Pin(PartId, [PinId; 2]),
}

impl LiesOn {
    /// The other part, if there is one.
    pub fn part(self) -> Option<PartId> {
        match self {
            LiesOn::Outside => None,
            LiesOn::Body(p) | LiesOn::Pin(p, _) => Some(p),
        }
    }
}

/// The items behind the faults and costs, each list in a fixed order (wires, parts and labels by ID).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Findings {
    /// A wire and the pin or junction it runs through, with the point.
    pub through_points: Vec<(WireId, Passed, Pt)>,
    /// Two wires and the stretches they share.
    pub on_wires: Vec<([WireId; 2], Vec<Seg>)>,
    /// A wire, the part it runs through and the stretches inside.
    pub through_parts: Vec<(WireId, PartId, Vec<Seg>)>,
    /// A junction, its arms and its point.
    pub four_way: Vec<(JunctionId, usize, Pt)>,
    /// Two wires and the point where their corners meet.
    pub false_joints: Vec<([WireId; 2], Pt)>,
    /// A part and what it lies on.
    pub parts_on_parts: Vec<(PartId, LiesOn)>,
    /// Two wires and the point they cross at.
    pub crossings: Vec<([WireId; 2], Pt)>,
    /// Each wire with corners, and how many.
    pub bends: Vec<(WireId, usize)>,
    /// A wire, a text it runs through and the stretches inside.
    pub across_texts: Vec<(WireId, TextRef, Vec<Seg>)>,
    /// A text and the text it lies on: a label on any text, a fixed text the program prints on another fixed text, or
    /// two set texts of one part of which one prints more than its place held.
    pub texts_on_texts: Vec<(TextRef, TextRef)>,
    /// A label and the body of another part it lies on.
    pub texts_on_parts: Vec<(LabelId, PartId)>,
    /// A label outside the drawing area.
    pub texts_outside: Vec<LabelId>,
    /// A fixed text its cell is too small for: no plan of the layout changes it, so it costs nothing.
    pub texts_cramped: Vec<TextRef>,
    /// Each wire from a mark to a tap that bends on its way.
    pub mark_jogs: Vec<WireId>,
    /// Reported: each wire with turn-backs, and how many.
    pub turn_backs: Vec<(WireId, usize)>,
    /// The wires without a route between two different points.
    pub unrouted: Vec<WireId>,
}

/// The counts behind the cost and the reported figures.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Counts {
    /// The routes' length, in ticks.
    pub length: i64,
    /// The corners.
    pub bends: usize,
    /// The crossings.
    pub crossings: usize,
    /// The pairs of a wire and a text it runs through.
    pub across_texts: usize,
    /// The ticks of wire on texts.
    pub on_texts: i64,
    /// The clashes of labels.
    pub label_clashes: usize,
    /// The places down their lists, summed.
    pub label_ranks: i64,
    /// The ticks of runs on the half grid.
    pub half_grid: i64,
    /// The wires from a mark to a tap that bend.
    pub mark_jogs: usize,
    /// The wires drawn straight.
    pub straight: usize,
    /// All wires (routed or not, between two different points).
    pub wires: usize,
    /// The turn-backs.
    pub turn_backs: usize,
    /// The routes' length against the city-block distance of their ends, in percent (100 without routes).
    pub detour: i64,
    /// The labels off their first place.
    pub labels_moved: usize,
}

/// How good a page is: compared by its faults, then its unrouted wires, then its cost (§1.2).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Quality {
    /// The faults F2 to F7.
    pub faults: usize,
    /// The wires without a route.
    pub unrouted: usize,
    /// The cost C1 to C8, in sixteenths of a step.
    pub cost: i64,
    /// The counts behind it.
    pub counts: Counts,
    /// The items behind it.
    pub findings: Findings,
    /// The labels where the text placer set them.
    pub labels: Vec<Settled>,
}

impl Quality {
    /// The triple it is compared by.
    pub fn key(&self) -> (usize, usize, i64) {
        (self.faults, self.unrouted, self.cost)
    }

    /// What a reader takes for wrong on the page, whatever its cost: the faults F2 to F7, and each wire through a text
    /// and each text on a text, on a symbol or outside the drawing area (C4 and C5).
    pub fn faults_with_texts(&self) -> usize {
        self.faults + self.counts.across_texts + self.counts.label_clashes
    }

    /// Whether it is better than `other`.
    pub fn better_than(&self, other: &Quality) -> bool {
        self.key() < other.key()
    }
}

/// F7 of `page` (a part and what it lies on), by part ID: each part with pins (or drawn box) or a cylinder sensor's mark
/// that leaves the drawing area, and each pair with a pin of each on one point or with bodies that overlap, the outlines
/// drawn round other parts left out. Only a wire joins two pins, never that they stand on one point, and the page shows
/// no wire there; so the one pair left out is an interruption point or supply mark on the pin a wire joins it to.
pub fn parts_on_parts(page: &DraftPage) -> Vec<(PartId, LiesOn)> {
    let mut solid: Vec<_> = page
        .parts
        .iter()
        .filter(|p| !p.frame_only && (!p.pins.is_empty() || p.role == crate::model::Role::SensorMark))
        .collect();
    solid.sort_by_key(|p| p.id);
    let mut at: BTreeMap<Pt, Vec<(usize, PinId)>> = BTreeMap::new();
    for (i, p) in solid.iter().enumerate() {
        for (pin, q) in p.pin_points() {
            at.entry(q).or_default().push((i, pin.id));
        }
    }
    // Of each two parts, the pins of theirs on one point.
    let mut met: BTreeMap<(usize, usize), Vec<[PinId; 2]>> = BTreeMap::new();
    for pins in at.values() {
        for (n, &(i, a)) in pins.iter().enumerate() {
            for &(k, b) in pins[n + 1..].iter().filter(|(k, _)| *k != i) {
                met.entry((i, k)).or_default().push([a, b]);
            }
        }
    }
    let joined = |[a, b]: [PinId; 2]| {
        let (a, b) = (End::Pin(a), End::Pin(b));
        page.wires.iter().any(|w| w.ends == [a, b] || w.ends == [b, a])
    };
    let mut out = Vec::new();
    for (i, p) in solid.iter().enumerate() {
        if !page.area.holds(p.bounds()) {
            out.push((p.id, LiesOn::Outside));
        }
        for (k, o) in solid.iter().enumerate().skip(i + 1) {
            match met.get(&(i, k)) {
                Some(pins) if (p.role.is_mark() || o.role.is_mark()) && pins.iter().any(|m| joined(*m)) => {}
                Some(pins) => out.push((p.id, LiesOn::Pin(o.id, pins[0]))),
                None if p.bounds().overlaps(o.bounds()) => out.push((p.id, LiesOn::Body(o.id))),
                None => {}
            }
        }
    }
    out
}

/// A wire as the measure reads it, exact on ticks: its route without consecutive equal points; its segments are the
/// pieces between its vertices, its runs the segments with the vertices it runs straight through left out, its
/// corners the vertices where it changes direction (a reversal is one). A point lies on a segment when it is on the
/// closed segment; a segment runs through a rectangle when it has points strictly inside it. A wire ends at a pin or
/// a junction when one of its two ends names it. Only wires with a route are geometry; a wire without one is
/// unrouted.
struct Line {
    id: WireId,
    ends: [End; 2],
    pts: Vec<Pt>,
    segs: Vec<Seg>,
}

/// Every pin of the page by ID: its point, its side, its part.
type Pins = BTreeMap<PinId, (Pt, Option<Side>, PartId)>;

/// The measure of `page`: its faults F2 to F7, its unrouted wires and its cost in sixteenths of a step (the tick),
/// each fault and each cost as its function below defines it.
pub fn measure(page: &DraftPage) -> Quality {
    // The page as the scene draws it: its marks where its routes put them.
    let page = &*crate::marks::with_marks(page);
    let labels = settle_labels(page);
    let mut parts: Vec<_> = page.parts.iter().collect();
    parts.sort_by_key(|p| p.id);
    // Every pin: its point, its side, its part.
    let pins = page.pins();
    let mut junctions: Vec<_> = page.junctions.iter().collect();
    junctions.sort_by_key(|j| j.id);
    let point_of = |e: End| match e {
        End::Pin(p) => pins.get(&p).map(|v| v.0),
        End::Junction(j) => junctions.iter().find(|x| x.id == j).map(|x| x.at),
    };
    let mut wires: Vec<_> = page.wires.iter().collect();
    wires.sort_by_key(|w| w.id);
    let mut f = Findings::default();
    let mut c = Counts::default();
    let lines = lines(&wires, &point_of, &mut f, &mut c);
    f2(&lines, &pins, &junctions, &point_of, &mut f);
    // F3, F6 and C3, pair by pair.
    for i in 0..lines.len() {
        for k in i + 1..lines.len() {
            pair(&lines[i], &lines[k], &pins, &point_of, &mut f);
        }
    }
    f4(&lines, &parts, &pins, &mut f);
    f5(&lines, &junctions, &mut f);
    c8(&lines, &parts, &wires, &point_of, &mut f);
    f.parts_on_parts = parts_on_parts(page);
    texts(page, &labels, &lines, &parts, &mut f, &mut c);
    c.crossings = f.crossings.len();
    c.across_texts = f.across_texts.len();
    c.label_clashes = f.texts_on_texts.len() + f.texts_on_parts.len() + f.texts_outside.len();
    c.mark_jogs = f.mark_jogs.len();
    let step = i64::from(TICKS_PER_STEP);
    let cost = STEP * c.length
        + BEND * step * c.bends as i64
        + CROSSING * step * c.crossings as i64
        + TEXT_CROSSED * step * c.across_texts as i64
        + TEXT_STEP * c.on_texts
        + LABEL_CLASH * step * c.label_clashes as i64
        + LABEL_RANK * step * c.label_ranks
        + HALF_STEP_EXTRA * c.half_grid
        + MARK_JOG * step * c.mark_jogs as i64;
    let faults = f.through_points.len()
        + f.on_wires.len()
        + f.through_parts.len()
        + f.four_way.len()
        + f.false_joints.len()
        + f.parts_on_parts.len();
    Quality {
        faults,
        unrouted: f.unrouted.len(),
        cost,
        counts: c,
        findings: f,
        labels,
    }
}

/// The routed `wires` as lines, and what each wire alone gives: the unrouted wires; C1 the routes' length; C2
/// [`BEND`] per corner; C7 [`HALF_STEP_EXTRA`] per tick of a run on the half grid (its line at an odd multiple of
/// half a step); and, reported, the wires drawn straight (routed, no corner) against all wires, the turn-backs
/// (three runs in a row of which the third runs against the first) and the detour (the routes' length against the
/// city-block distance of their ends, in percent).
fn lines(
    wires: &[&Wire],
    point_of: &dyn Fn(End) -> Option<Pt>,
    f: &mut Findings,
    c: &mut Counts,
) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let (mut drawn, mut distance) = (0_i64, 0_i64);
    for w in wires {
        let pts = geom::clean(&w.route);
        if pts.is_empty() {
            let (a, b) = (point_of(w.ends[0]), point_of(w.ends[1]));
            if a != b || a.is_none() {
                f.unrouted.push(w.id);
                c.wires += 1;
            }
            continue;
        }
        c.wires += 1;
        let segs = geom::segments(&pts);
        let corners = geom::corners(&pts).len();
        if corners == 0 {
            c.straight += 1;
        } else {
            f.bends.push((w.id, corners));
            c.bends += corners;
        }
        let len: i64 = segs.iter().map(|s| geom::length(*s)).sum();
        c.length += len;
        drawn += len;
        if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
            distance += geom::length((*a, *b));
        }
        for (a, b) in geom::runs(&pts) {
            let half = |v: i32| v.rem_euclid(TICKS_PER_STEP) == HALF;
            if (a.x == b.x && half(a.x)) || (a.y == b.y && half(a.y)) {
                c.half_grid += geom::length((a, b));
            }
        }
        let runs = geom::runs(&pts);
        let backs = runs
            .windows(3)
            .filter(|r| {
                let (d0, d2) = (geom::direction(r[0]), geom::direction(r[2]));
                d0 == (-d2.0, -d2.1)
            })
            .count();
        if backs > 0 {
            f.turn_backs.push((w.id, backs));
            c.turn_backs += backs;
        }
        lines.push(Line {
            id: w.id,
            ends: w.ends,
            pts,
            segs,
        });
    }
    c.detour = if distance > 0 {
        (drawn * 100 + distance / 2) / distance
    } else {
        100
    };
    lines
}

/// F2 (a wire, a point): a pin or junction the wire does not end at lies on it, and the point is not where one of its
/// own ends stands (the clamps of a terminal drawn at one point).
fn f2(
    lines: &[Line],
    pins: &Pins,
    junctions: &[&Junction],
    point_of: &dyn Fn(End) -> Option<Pt>,
    f: &mut Findings,
) {
    let ends_here = |l: &Line, p: Pt| l.ends.iter().any(|e| point_of(*e) == Some(p));
    for l in lines {
        let hit = |p: Pt| l.segs.iter().any(|s| geom::on(p, *s));
        for (id, (q, _, _)) in pins {
            if !l.ends.contains(&End::Pin(*id)) && !ends_here(l, *q) && hit(*q) {
                f.through_points.push((l.id, Passed::Pin(*id), *q));
            }
        }
        for j in junctions {
            if !l.ends.contains(&End::Junction(j.id)) && hit(j.at) {
                f.through_points.push((l.id, Passed::Junction(j.id), j.at));
            }
        }
    }
}

/// F4 (a wire, a part with pins or a drawn box): a stretch of the wire runs through the part's body, but on the ray
/// out of a pin the wire ends at, along the pin's side, through that pin's part or a part with a pin on the same
/// point. An outline drawn round other parts is no body.
fn f4(lines: &[Line], parts: &[&Part], pins: &Pins, f: &mut Findings) {
    for l in lines {
        let rays: Vec<(PartId, Pt, Pt)> = l
            .ends
            .iter()
            .filter_map(|e| match e {
                End::Pin(p) => pins
                    .get(p)
                    .and_then(|(q, s, part)| Some((*part, *q, s.as_ref()?.unit()))),
                End::Junction(_) => None,
            })
            .collect();
        for p in parts.iter().filter(|p| p.frame_only || !p.pins.is_empty()) {
            let body = p.bounds();
            // An outline drawn round other parts: a wire between two points inside it is its own wiring, and a wire
            // leaves it straight out of any pin inside it.
            let held = |q: Pt| body.contains(q);
            if p.frame_only
                && l.pts.first().is_some_and(|q| held(*q))
                && l.pts.last().is_some_and(|q| held(*q))
            {
                continue;
            }
            let mut inside: Vec<Seg> = Vec::new();
            for s in &l.segs {
                if s.0 == s.1 {
                    continue;
                }
                let mut span = geom::inside(*s, body);
                for &(own, q, v) in &rays {
                    let shares = p.pins.iter().any(|pin| p.at.plus(pin.at) == q);
                    if own == p.id || shares || (p.frame_only && held(q)) {
                        span = span.and_then(|sp| geom::minus_ray(*s, sp, q, v));
                    }
                }
                if let Some((lo, hi)) = span {
                    let st = (geom::at(*s, lo), geom::at(*s, hi));
                    if !inside.contains(&st) {
                        inside.push(st);
                    }
                }
            }
            if !inside.is_empty() {
                f.through_parts.push((l.id, p.id, inside));
            }
        }
    }
}

/// F5 (a junction): the wires ending at it leave it in four or more directions.
fn f5(lines: &[Line], junctions: &[&Junction], f: &mut Findings) {
    for j in junctions {
        let at_j = lines.iter().filter(|l| l.ends.contains(&End::Junction(j.id)));
        let arms = geom::arms(j.at, at_j.map(|l| &l.pts), true);
        if arms >= 4 {
            f.four_way.push((j.id, arms, j.at));
        }
    }
}

/// A wire into a mark stays on the mark's line, so its trunk does (§1.2): [`MARK_JOG`] for each wire from a pin
/// of a mark (an interruption point or a supply mark) to a tap (a junction, or a pin another wire ends at too) with a
/// corner, where the trunk it taps goes on along the mark's axis, off its line.
fn c8(
    lines: &[Line],
    parts: &[&Part],
    wires: &[&Wire],
    point_of: &dyn Fn(End) -> Option<Pt>,
    f: &mut Findings,
) {
    let marks_pins: BTreeSet<PinId> = parts
        .iter()
        .filter(|p| p.role.is_mark())
        .flat_map(|p| p.pins.iter().map(|pin| pin.id))
        .collect();
    let mut wires_at: BTreeMap<PinId, usize> = BTreeMap::new();
    for w in wires {
        for e in w.ends {
            if let End::Pin(p) = e {
                *wires_at.entry(p).or_default() += 1;
            }
        }
    }
    let tap = |e: End| match e {
        End::Junction(_) => true,
        End::Pin(p) => !marks_pins.contains(&p) && wires_at.get(&p).is_some_and(|n| *n >= 2),
    };
    // The axis a route leaves its end at `q` along: true across, false up and down.
    let leaves_across = |pts: &[Pt], q: Pt| {
        let next = match pts {
            [first, second, ..] if *first == q => Some(*second),
            [.., before, last] if *last == q => Some(*before),
            _ => None,
        };
        next.map(|n| n.y == q.y)
    };
    for l in lines {
        let at_mark = |e: End| matches!(e, End::Pin(p) if marks_pins.contains(&p));
        let [a, b] = l.ends;
        let (mark, far) = match (at_mark(a), at_mark(b)) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => continue,
        };
        let (Some(m), Some(q)) = (point_of(mark), point_of(far)) else {
            continue;
        };
        if !tap(far) || geom::corners(&l.pts).is_empty() {
            continue;
        }
        // The trunk goes on from the tap along the mark's axis, off its line.
        let across = leaves_across(&l.pts, m);
        let on = lines
            .iter()
            .filter(|o| o.id != l.id && o.ends.contains(&far))
            .any(|o| leaves_across(&o.pts, q) == across && across.is_some());
        if on {
            f.mark_jogs.push(l.id);
        }
    }
}

/// Over the texts where they stand: C4 for each pair of a wire and a text it runs through, [`TEXT_CROSSED`] and
/// [`TEXT_STEP`] per tick inside; C5 [`LABEL_CLASH`] for each pair of a label and a text, a label and another part's
/// body, and each label outside the drawing area; C6 [`LABEL_RANK`] for each place a label stands down its list;
/// and, reported, the labels off their first place.
fn texts(
    page: &DraftPage,
    labels: &[Settled],
    lines: &[Line],
    parts: &[&Part],
    f: &mut Findings,
    c: &mut Counts,
) {
    let mut texts: Vec<(TextRef, Rect)> = labels.iter().map(|s| (TextRef::Label(s.id), s.rect)).collect();
    let mut fixed: Vec<_> = page
        .fixed_texts
        .iter()
        .map(|t| (TextRef::Fixed(t.owner, t.rect), t.rect))
        .collect();
    fixed.sort();
    texts.extend(fixed);
    // A mark's texts (a marker's, a cable's core names) stand on their wires by the marker's rule: no wire counts
    // across them.
    let marks: BTreeSet<ew_ids::Uuid> = page
        .marks
        .iter()
        .map(|m| m.id.0)
        .chain(page.wires.iter().map(|w| w.id.0))
        .collect();
    let crossable = |t: &TextRef| !matches!(t, TextRef::Fixed(o, _) if marks.contains(o));
    for l in lines {
        for (t, r) in texts.iter().filter(|(t, _)| crossable(t)) {
            let inside: Vec<Seg> = l
                .segs
                .iter()
                .filter_map(|s| geom::stretch_inside(*s, r.grown(-1)))
                .collect();
            if !inside.is_empty() {
                c.on_texts += inside.iter().map(|s| geom::length(*s)).sum::<i64>();
                f.across_texts.push((l.id, *t, inside));
            }
        }
    }
    let owner_part = |id: LabelId| {
        page.labels
            .iter()
            .find(|l| l.id == id)
            .and_then(|l| match l.owner {
                crate::model::Owner::Part(p) => Some(p),
                _ => None,
            })
    };
    // Two texts a person set where they stand are his own affair, until one of a symbol's prints more than its place
    // held (a value the program adds) and lies on another of that symbol's. What the program itself prints where no
    // placer reaches it is compared with every fixed text.
    for (i, a) in page.fixed_texts.iter().enumerate() {
        if a.cramped {
            f.texts_cramped.push(TextRef::Fixed(a.owner, a.rect));
        }
        for b in page.fixed_texts.iter().skip(i + 1) {
            let own_affair = a.set && b.set && !(a.owner == b.owner && (a.overfull || b.overfull));
            if !own_affair && geom::texts_meet(a.rect, b.rect) && geom::letters_meet(a, b) {
                let text = |t: &crate::model::FixedText| TextRef::Fixed(t.owner, t.rect);
                f.texts_on_texts.push((text(a), text(b)));
            }
        }
    }
    for (i, s) in labels.iter().enumerate() {
        for (t, r) in texts.iter().skip(i + 1) {
            let owner = match t {
                TextRef::Label(id) => id.owner,
                TextRef::Fixed(owner, _) => *owner,
            };
            if geom::on_each_other(owner == s.id.owner, s.rect, *r) {
                f.texts_on_texts.push((TextRef::Label(s.id), *t));
            }
        }
        let own = owner_part(s.id);
        // A pin's number where its symbol's author put it belongs to its pin, whatever part stands there (F7 names
        // the parts).
        let pin_at_home = s.rank == 0
            && page
                .labels
                .iter()
                .any(|l| l.id == s.id && matches!(l.kind, LabelKind::PinNumber(_)));
        for p in parts
            .iter()
            .filter(|p| !p.frame_only && Some(p.id) != own && !pin_at_home)
        {
            if geom::texts_meet(s.rect, p.bounds()) {
                f.texts_on_parts.push((s.id, p.id));
            }
        }
        if !page.area.holds(s.rect) {
            f.texts_outside.push(s.id);
        }
        c.label_ranks += i64::from(s.rank);
        if s.rank > 0 {
            c.labels_moved += 1;
        }
    }
}

/// For one pair of wires: F3, they share a stretch of positive length on one line, but along their common beginning
/// at a pin both end at (the shared run of §3.4: walked from the pin together until they part); F6 (with the
/// point), a corner of each lies on the other's corner: they meet without joining (a corner or an end on another
/// wire's end, a junction on a crossing and a wire's end on a wire are F2 by their geometry); C3 [`CROSSING`] per
/// point where they meet that is no end of either, on no stretch they share and no F6.
fn pair(a: &Line, b: &Line, pins: &Pins, point_of: &dyn Fn(End) -> Option<Pt>, f: &mut Findings) {
    let mut shared: Vec<Seg> = Vec::new();
    let mut points: Vec<Pt> = Vec::new();
    for &s in &a.segs {
        for &t in &b.segs {
            if let Some(o) = geom::overlap(s, t) {
                if !shared.contains(&o) {
                    shared.push(o);
                }
            } else if let Some(p) = geom::meet(s, t)
                && !points.contains(&p)
            {
                points.push(p);
            }
        }
    }
    let ends = |p: Pt| {
        [a, b]
            .iter()
            .any(|l| l.ends.iter().any(|e| point_of(*e) == Some(p)))
    };
    let (ca, cb): (BTreeSet<Pt>, BTreeSet<Pt>) = (
        geom::corners(&a.pts).into_iter().collect(),
        geom::corners(&b.pts).into_iter().collect(),
    );
    for p in points {
        if ends(p) || shared.iter().any(|s| geom::on(p, *s)) {
            continue;
        }
        if ca.contains(&p) && cb.contains(&p) {
            f.false_joints.push(([a.id, b.id], p));
        } else {
            f.crossings.push(([a.id, b.id], p));
        }
    }
    // The shared run of two wires of one pin: their common beginning from the pin to where they part (§3.4).
    let common: Vec<Seg> = pins
        .iter()
        .filter(|(id, _)| a.ends.contains(&End::Pin(**id)) && b.ends.contains(&End::Pin(**id)))
        .flat_map(|(_, (q, _, _))| common_beginning(&a.pts, &b.pts, *q))
        .collect();
    shared.retain(|s| !common.iter().any(|c| geom::on(s.0, *c) && geom::on(s.1, *c)));
    if !shared.is_empty() {
        f.on_wires.push(([a.id, b.id], shared));
    }
}

/// The stretches two routes share from their common end `q` until they part: walked from `q` together while they
/// run the same way.
pub(crate) fn common_beginning(a: &[Pt], b: &[Pt], q: Pt) -> Vec<Seg> {
    let from_q = |r: &[Pt]| -> Option<Vec<Pt>> {
        if r.first() == Some(&q) {
            Some(r.to_vec())
        } else if r.last() == Some(&q) {
            Some(r.iter().rev().copied().collect())
        } else {
            None
        }
    };
    let (Some(ra), Some(rb)) = (from_q(a), from_q(b)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let (mut ia, mut ib, mut cur) = (1usize, 1usize, q);
    while ia < ra.len() && ib < rb.len() {
        let (ta, tb) = (ra[ia], rb[ib]);
        let h = crate::search::heading(cur, ta);
        if h.is_none() || h != crate::search::heading(cur, tb) {
            break;
        }
        let (la, lb) = (geom::length((cur, ta)), geom::length((cur, tb)));
        let l = Tick::try_from(la.min(lb)).unwrap_or(0);
        let u = h.map_or(Pt::default(), Side::unit);
        let next = cur.plus(Pt::new(u.x * l, u.y * l));
        out.push((cur, next));
        cur = next;
        if cur == ta {
            ia += 1;
        }
        if cur == tb {
            ib += 1;
        }
    }
    out
}
