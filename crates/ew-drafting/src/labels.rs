// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one text placer (docs/design/06a-drafting.md §5): [`settle_labels`] gives every label of a page its place
//! from the places of its kind, against the parts' bodies, the wires, the fixed texts and the labels placed before
//! it. The scene calls it when it draws a page, and [`crate::measure`] calls it, so the canvas, the PDF and the checks
//! see one page. The places of each kind, the rules that change them and the choice are on the functions that make
//! them, each citing its section of §5.

use std::collections::{BTreeMap, BTreeSet};

use crate::consts::{LABEL_CLASH, LABEL_CLEAR, LABEL_RANK, TEXT_CROSSED, TEXT_STEP, TICKS_PER_STEP};
use ew_ids::Uuid;

use crate::geom::{self, Buckets, Seg};
use crate::model::{
    DraftPage, End, LabelId, LabelKind, Owner, Part, PartId, PinId, Places, Pt, Rect, Side, Tick, WireId,
};

mod hold;
mod places;
mod units;

pub use hold::{Held, Stood, hold};

use places::{bx, candidates, mark_name_before};
use units::{stacked_marks, stagger, units};

/// Where the text placer set a label.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settled {
    /// The label.
    pub id: LabelId,
    /// Its box on the page.
    pub rect: Rect,
    /// Its place down its list: 0 at its first place; a kept text's (§5.5) is 0 at its symbol's own place, else 1.
    pub rank: u32,
    /// It reads turned a quarter, from the bottom (a wire number along a vertical stretch): its box is its size
    /// turned.
    pub turned: bool,
}

/// One label, or the block of labels of one side of a part, as the placer moves it.
#[derive(Clone, Debug)]
struct Unit {
    /// The labels (by index into the page's labels) and the offset of each one's box from the unit's box.
    members: Vec<(usize, Pt)>,
    size: (Tick, Tick),
    kind: LabelKind,
    owner: Owner,
    /// The adapter's places on the page.
    given: Vec<Rect>,
    along: bool,
    /// The two-rows rule gives it "one line lower" as its second place.
    stagger: bool,
    /// The box it is kept in (§5.5), on the page: its one place.
    kept: Option<Rect>,
    /// One of its labels prints more than its author's place was made for ([`Label::overfull`](crate::Label)).
    overfull: bool,
}

/// What a text at a place is not clear of ([`Ground::things`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Thing {
    /// The drawing area's edge.
    Edge,
    /// What no text may stand on (the frame's bands, the title block).
    KeepOut,
    /// The body of another part.
    Body(PartId),
    /// A wire, by its segment ([`Ground::segs`]).
    Wire(usize),
    /// A fixed text, by its number ([`Ground::fixed`]).
    Fixed(usize),
    /// The outline of its own part, one without pins.
    Outline,
    /// Another part of its part's kind, nearer than its own: it reads as that one's.
    ReadsAs(PartId),
}

/// The things a label keeps clear of, filed in buckets.
struct Ground<'a> {
    page: &'a DraftPage,
    parts: BTreeMap<PartId, &'a Part>,
    /// Each pin on the page: its point, its side and its part.
    pins: BTreeMap<PinId, (Pt, Option<Side>, PartId)>,
    /// The pins a wire ends at.
    wired: BTreeSet<PinId>,
    bodies: Vec<(PartId, Rect)>,
    body_grid: Buckets,
    /// Wire segments, each with whether an endpoint meets a pin (pin-leaving wire segment).
    segs: Vec<(WireId, Seg, bool)>,
    seg_grid: Buckets,
    /// The fixed texts, each with the record that prints it.
    fixed: Vec<(Rect, Uuid)>,
    fixed_grid: Buckets,
}

impl<'a> Ground<'a> {
    fn of(page: &'a DraftPage) -> Ground<'a> {
        let mut parts = BTreeMap::new();
        let pins = page.pins();
        let mut bodies = Vec::new();
        let mut body_grid = Buckets::over(page.area);
        let mut sorted: Vec<&Part> = page.parts.iter().collect();
        sorted.sort_by_key(|p| p.id);
        for p in sorted {
            parts.insert(p.id, p);
            if !p.frame_only {
                body_grid.insert(bodies.len(), p.bounds());
                bodies.push((p.id, p.bounds()));
            }
        }
        let wired = page.wired();
        let mut segs = Vec::new();
        let mut seg_grid = Buckets::over(page.area);
        let mut wires: Vec<_> = page.wires.iter().collect();
        wires.sort_by_key(|w| w.id);
        for w in wires {
            let pin_ends: Vec<Pt> = w
                .ends
                .iter()
                .filter_map(|e| match e {
                    End::Pin(pin) => pins.get(pin).map(|(p, _, _)| *p),
                    End::Junction(_) => None,
                })
                .collect();
            for s in geom::segments(&geom::clean(&w.route)) {
                let incident_pin = pin_ends.contains(&s.0) || pin_ends.contains(&s.1);
                seg_grid.insert(segs.len(), geom::seg_box(s));
                segs.push((w.id, s, incident_pin));
            }
        }
        let mut fixed: Vec<(Rect, Uuid)> = page.fixed_texts.iter().map(|t| (t.rect, t.owner)).collect();
        fixed.sort();
        let mut fixed_grid = Buckets::over(page.area);
        for (i, (r, _)) in fixed.iter().enumerate() {
            fixed_grid.insert(i, *r);
        }
        Ground {
            page,
            parts,
            pins,
            wired,
            bodies,
            body_grid,
            segs,
            seg_grid,
            fixed,
            fixed_grid,
        }
    }

    /// The part whose body a label of `owner` may stand on: its own part, for a label of a part; none for another
    /// owner.
    fn own_part(&self, owner: Owner) -> Option<PartId> {
        match owner {
            Owner::Part(p) => Some(p),
            _ => None,
        }
    }

    /// Whether `r` lies across the outline of its owner's body, the owner a part without pins: such a part (a mark
    /// drawn as a symbol, a module's glyph) holds its texts inside its body or keeps them beside it, so one across its
    /// outline is in its way.
    fn across_own(&self, owner: Owner, r: Rect) -> bool {
        let Owner::Part(p) = owner else { return false };
        self.parts
            .get(&p)
            .is_some_and(|x| x.pins.is_empty() && x.bounds().overlaps(r) && !x.bounds().holds(r))
    }

    /// Whether `r` lies in the drawing area and off the frame's bands.
    fn inside(&self, r: Rect) -> bool {
        self.page.area.holds(r) && !self.page.keep_out.iter().any(|k| k.overlaps(r))
    }

    /// Whether a label of `owner` at `r` is clear of every body but its own part's (with `bodies`), every wire and every
    /// fixed text; at its author's place (`at_first`), and of its own part anywhere, a fixed text only must not lie on
    /// it ([`geom::on_each_other`]).
    fn clear(&self, owner: Owner, r: Rect, mode: (bool, bool)) -> bool {
        self.things(owner, r, mode).next().is_none()
    }

    /// Everything a label of `owner` at `r` is not clear of, as [`Self::clear`] asks it: the same question, answered
    /// with what is in the way (§5.5 asks what an edit set there).
    fn things(
        &self,
        owner: Owner,
        r: Rect,
        (bodies, at_first): (bool, bool),
    ) -> impl Iterator<Item = Thing> + '_ {
        let g = r.grown(LABEL_CLEAR);
        let own = self.own_part(owner);
        let edge = (!self.page.area.holds(r)).then_some(Thing::Edge);
        let keep_out = (self.page.keep_out.iter().any(|k| k.overlaps(r))).then_some(Thing::KeepOut);
        let near_bodies = if bodies {
            self.body_grid.near(g)
        } else {
            Vec::new()
        };
        edge.into_iter()
            .chain(keep_out)
            .chain(
                near_bodies
                    .into_iter()
                    .filter(move |&i| Some(self.bodies[i].0) != own && self.bodies[i].1.overlaps(g))
                    .map(|i| Thing::Body(self.bodies[i].0)),
            )
            .chain(
                std::iter::once_with(move || self.seg_grid.near(g))
                    .flatten()
                    .filter(move |&i| geom::crosses(self.segs[i].1, g))
                    .map(Thing::Wire),
            )
            .chain(
                std::iter::once_with(move || self.fixed_grid.near(g))
                    .flatten()
                    .filter(move |&i| {
                        let mine = self.is_own(owner, i);
                        if at_first || mine {
                            geom::on_each_other(mine, self.fixed[i].0, r)
                        } else {
                            self.fixed[i].0.overlaps(g)
                        }
                    })
                    .map(Thing::Fixed),
            )
            .chain(
                std::iter::once_with(move || self.across_own(owner, r))
                    .filter(|x| *x)
                    .map(|_| Thing::Outline),
            )
            .chain(std::iter::once_with(move || self.reads_as(owner, r)).flatten())
    }

    /// The other parts of its part's kind (a part with a body of the same size: the terminals of a strip, the contacts
    /// of a row) a label of a part at `r` stands nearer to than to its own: it reads as theirs, and §1.3 asks of every
    /// label that it reads as its own.
    fn reads_as(&self, owner: Owner, r: Rect) -> Vec<Thing> {
        let Owner::Part(p) = owner else { return Vec::new() };
        let Some(own) = self.parts.get(&p).map(|x| x.bounds()) else {
            return Vec::new();
        };
        let d = geom::gap(r, own);
        (self.body_grid.near(r.grown(d)).into_iter())
            .filter(|&i| {
                self.bodies[i].0 != p
                    && self.bodies[i].1.size() == own.size()
                    && geom::gap(r, self.bodies[i].1) < d
            })
            .map(|i| Thing::ReadsAs(self.bodies[i].0))
            .collect()
    }

    /// Whether fixed text `i` belongs to the part `owner`.
    fn is_own(&self, owner: Owner, i: usize) -> bool {
        matches!(owner, Owner::Part(p) if p.0 == self.fixed[i].1)
    }

    /// The fixed texts a label of `owner` in `boxes` lies on.
    fn fixed_met(&self, owner: Owner, boxes: &[Rect]) -> i64 {
        met(&self.fixed_grid, boxes, |i, r| {
            geom::on_each_other(self.is_own(owner, i), self.fixed[i].0, r)
        })
    }

    /// Whether `r` lies on the body of another part than `owner`'s.
    fn on_another(&self, owner: Owner, r: Rect) -> bool {
        let own = self.own_part(owner);
        (self.body_grid.near(r).into_iter())
            .any(|i| Some(self.bodies[i].0) != own && geom::texts_meet(self.bodies[i].1, r))
    }

    /// What a label of `owner` in `boxes` (a block's lines, else its one box) costs against the ground:
    /// [`LABEL_CLASH`] for each body but its own and each fixed text it lies on and for leaving the drawing area;
    /// [`TEXT_CROSSED`] and [`TEXT_STEP`] per tick inside for each wire across it. In sixteenths of a step.
    fn cost(&self, owner: Owner, boxes: &[Rect]) -> i64 {
        let own = self.own_part(owner);
        let step = i64::from(TICKS_PER_STEP);
        let mut clashes = i64::from(!boxes.iter().all(|r| self.inside(*r)))
            + i64::from(boxes.iter().any(|r| self.across_own(owner, *r)));
        clashes += met(&self.body_grid, boxes, |i, r| {
            Some(self.bodies[i].0) != own && geom::texts_meet(self.bodies[i].1, r)
        });
        clashes += self.fixed_met(owner, boxes);
        // A wire nearer than LABEL_CLEAR runs across the text as a reader sees it (§1.3): one along its edge too.
        // A segment incident to a pin costs half again, so that another wire is crossed before it; a wire across never
        // costs as much as a body under the text. Texts on texts are counted before any of this (`unit_cost`). Sliding
        // clear beats any wire by the bound of the rank penalty (`unit_cost`).
        let mut across: BTreeMap<WireId, (i64, bool)> = BTreeMap::new();
        for g in boxes.iter().map(|r| r.grown(LABEL_CLEAR)) {
            for i in self.seg_grid.near(g) {
                if let Some(s) = geom::stretch_inside(self.segs[i].1, g) {
                    let entry = across.entry(self.segs[i].0).or_default();
                    entry.0 += geom::length(s);
                    entry.1 |= self.segs[i].2;
                }
            }
        }
        let clash = LABEL_CLASH * step;
        clashes * clash
            + across
                .values()
                .map(|&(t, pin_wire)| {
                    let pin_extra = if pin_wire { TEXT_CROSSED * step / 2 } else { 0 };
                    (TEXT_CROSSED * step + pin_extra + TEXT_STEP * t).min(clash - 1)
                })
                .sum::<i64>()
    }
}

/// How many of the things of `grid` one of `boxes` meets.
fn met(grid: &Buckets, boxes: &[Rect], meets: impl Fn(usize, Rect) -> bool) -> i64 {
    (boxes.iter())
        .flat_map(|r| grid.near(*r).into_iter().filter(|&i| meets(i, *r)))
        .collect::<BTreeSet<usize>>()
        .len() as i64
}

/// The geometry of a part that its labels' places follow from.
struct Shape {
    body: Rect,
    /// Its pins on the page with their sides.
    pins: Vec<(Pt, Option<Side>)>,
    /// Its pins leave up or down, or none has a side.
    upright: bool,
    /// A wire leaves it upward.
    wire_up: bool,
    /// Its pins a wire leaves, with their sides: their ways out.
    ways: Vec<(Pt, Side)>,
    /// The right edge of the body and of its pins' numbers at their first places, which a text at a right corner
    /// stands beyond.
    right: Tick,
}

impl Shape {
    fn of(ground: &Ground<'_>, part: &Part) -> Shape {
        let pins: Vec<(Pt, Option<Side>)> = part.pins.iter().map(|p| (part.at.plus(p.at), p.side)).collect();
        let upright =
            pins.iter().any(|(_, s)| s.is_some_and(Side::vertical)) || pins.iter().all(|(_, s)| s.is_none());
        let wire_up = part
            .pins
            .iter()
            .any(|p| p.side == Some(Side::Up) && ground.wired.contains(&p.id));
        let ways = part
            .pins
            .iter()
            .filter(|p| ground.wired.contains(&p.id))
            .filter_map(|p| p.side.map(|s| (part.at.plus(p.at), s)))
            .collect();
        let body = part.bounds();
        let right = ground
            .page
            .labels
            .iter()
            .filter(|l| l.owner == Owner::Part(part.id) && matches!(l.kind, LabelKind::PinNumber(_)))
            .filter_map(|l| match &l.places {
                Places::At(at) => at.first().map(|a| Rect::sized(part.at.plus(*a), l.size).x1),
                Places::AlongWire => None,
            })
            .fold(body.x1, Tick::max);
        Shape {
            body,
            pins,
            upright,
            wire_up,
            ways,
            right,
        }
    }
}

/// The labels of `page` where the text placer sets them, by label ID; a label without a place (an owner not on the
/// page, a wire without a route and no place given) is left out. The choice (§5.3):
///
/// Labels (blocks) are placed in the order of their kind's priority, then of their owner's place (top, then left),
/// then of their ID. Each takes its first place that lies in the drawing area and off the frame's bands and is clear
/// by [`LABEL_CLEAR`] of every part's body but its own (an outline drawn round other parts is no body), every wire
/// segment, every fixed text and every label placed before it; on a text of its own part it only must not lie, and may
/// stand flush with it ([`geom::on_each_other`]). A block is asked line by line. At its author's place it only must not
/// lie on a fixed text either, and a pin's number there may stand on another part's body. A label
/// stands nowhere it reads as another part's (nearer another part of the same body size than its own); a label of a
/// part without pins stays inside its outline or clear of it; a place that is the first place of a label not yet
/// placed is taken only when no other is clear. A text whose author's place lies on a text of its own part placed
/// before it has the place under that text second.
///
/// A label without a clear place takes, of those inside the drawing area (a text never stands outside it), its place on
/// the fewest texts, then of least cost ([`LABEL_CLASH`] for each text and body it lies on and for leaving the drawing
/// area, [`TEXT_CROSSED`] and [`TEXT_STEP`] per tick for each wire across it or nearer than [`LABEL_CLEAR`],
/// [`LABEL_RANK`] for each place down its list; ties to the earlier place). Where every place leaves the area, its
/// places moved in (onto its own part's body too) are its places. There a symbol's text does not count the first place of another text of its symbol against itself. A
/// sensor mark's block without a clear place stays at its first place in the area instead. One repair round follows: for each such
/// label, each label it lies on, then each on its place of least cost whatever stands there, is tried at each of its
/// other clear places in turn, and that label then at its first clear place; the first change that lowers the labels'
/// texts on texts, or at the same number their cost, on the page is kept, and while the label still lies on another, the
/// next one is tried. Every list is read in a fixed order, so the result does not depend on the order of the page's
/// lists.
///
/// A text the program keeps ([`Label::kept`](crate::Label), §5.5) stands in its box, fitted to its present words, and
/// is placed before every other. A free text of a part in a row with it takes the place it has, where that is clear.
/// The texts of a plan's page ([`DraftPage::stood`]) stand where the edit that takes the plan will hold them
/// ([`hold`]).
pub fn settle_labels(page: &DraftPage) -> Vec<Settled> {
    match &page.stood {
        Some(stood) => hold(page, stood).settled,
        None => settle(page),
    }
}

/// [`settle_labels`] of the page as its labels stand.
fn settle(page: &DraftPage) -> Vec<Settled> {
    let ground = Ground::of(page);
    let mut units = units(&ground, true);
    stacked_marks(&ground, &mut units);
    stagger(&mut units);
    // The order of §5.3.
    let mut order: Vec<usize> = (0..units.len()).collect();
    let key = |u: &Unit| {
        let at = match u.owner {
            Owner::Part(p) => ground.parts.get(&p).map(|p| p.at),
            Owner::Wire(w) => page
                .wires
                .iter()
                .find(|x| x.id == w)
                .and_then(|x| x.route.iter().min_by_key(|p| (p.y, p.x)).copied()),
            Owner::Mark(m) => page.marks.iter().find(|x| x.id == m).map(|x| x.line.top_left()),
        }
        .or_else(|| u.given.first().map(|r| r.top_left()))
        .unwrap_or_default();
        (u.kind.priority(), at.y, at.x, page.labels[u.members[0].0].id)
    };
    order.sort_by_key(|&i| key(&units[i]));
    let mut placed: Vec<Option<(Rect, u32, bool)>> = vec![None; units.len()];
    let mut lists: Vec<Vec<(Rect, bool)>> = vec![Vec::new(); units.len()];
    let mut grid = Buckets::over(page.area);
    // The first places the adapters gave: a label that has to leave its own does not take another's.
    let mut firsts = Buckets::over(page.area);
    for (u, unit) in units.iter().enumerate() {
        if let Some(r) = unit.given.first() {
            firsts.insert(u, *r);
        }
    }
    let mut numbers: Vec<(Rect, bool, Seg)> = Vec::new();
    // The units without a clear place, each with the place of least cost whatever stands there.
    let mut clashing: Vec<(usize, Rect)> = Vec::new();
    let rows = like_rows(&ground, &units);
    let mut row_of: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        for &u in row {
            row_of.insert(u, i);
        }
    }
    let mut tried = vec![false; rows.len()];
    for (u, unit) in units.iter().enumerate() {
        if let Some(r) = unit.kept {
            let own = candidates(&ground, unit, (&[], None)).first().map(|x| x.0);
            placed[u] = Some((r, u32::from(own != Some(r)), false));
            grid.insert(u, r);
        }
    }
    for &u in &order {
        // A unit its row's decision placed.
        if placed[u].is_some() {
            continue;
        }
        if let Some(&i) = row_of.get(&u)
            && !tried[i]
        {
            tried[i] = true;
            let mut state = (&mut placed[..], &mut grid, &mut lists[..]);
            if place_row(&ground, &units, &rows[i], (&firsts, &numbers), &mut state) {
                continue;
            }
        }
        let mut list = list_of(&ground, &units, &placed, &numbers, u);
        if list.is_empty() {
            continue;
        }
        // The place of the row's kept texts, before its own.
        let row = row_places(&ground, &units, u).into_iter().find(|r| {
            let at_first = list[0].0 == *r && authors(&units[u], 0);
            unit_clear(&ground, &units, &placed, &grid, u, *r, at_first)
        });
        if let Some(r) = row {
            let k = list.iter().position(|x| x.0 == r).unwrap_or_else(|| {
                list.push((r, false));
                list.len() - 1
            });
            placed[u] = Some((r, k as u32, false));
            grid.insert(u, r);
            lists[u] = list;
            continue;
        }
        // The place of a mark's name before its pin, where the mark's own cross-reference gives way.
        let before = match units[u].owner {
            Owner::Part(p) if units[u].kind == LabelKind::MarkName => (ground.parts.get(&p))
                .and_then(|p| Some((p, p.pins.first()?)))
                .and_then(|(p, pin)| mark_name_before((p.at.plus(pin.at), pin.side), units[u].size)),
            _ => None,
        };
        let same: Vec<usize> = (0..units.len())
            .filter(|&v| units[v].owner == units[u].owner)
            .collect();
        let clear = list.iter().enumerate().position(|(k, (r, _))| {
            let at_first = authors(&units[u], k);
            unit_clear(&ground, &units, &placed, &grid, u, *r, at_first)
                && (at_first
                    || before == Some(*r) && reserved_except(&units, &placed, &firsts, &same, *r) == 0
                    || reserved(&units, &placed, &firsts, u, *r) == 0)
        });
        // Without a clear place, the place of least cost of those in the drawing area (§5.3): a text never stands
        // outside it. For a symbol's text, the first place of another text of its symbol not yet placed costs nothing
        // there (that text moves on): a symbol's texts stand by their own symbol before a neighbour's.
        let inside: Vec<usize> = (0..list.len()).filter(|&k| ground.inside(list[k].0)).collect();
        let pool = if inside.is_empty() {
            (0..list.len()).collect()
        } else {
            inside
        };
        let own: Vec<usize> = (0..units.len())
            .filter(|&v| {
                units[v].owner == units[u].owner && units[v].kind.own_text() && units[u].kind.own_text()
            })
            .collect();
        // A sensor mark's block without a clear place stays at its first place in the area, beside its mark, where the
        // check names it.
        let (k, wanted) = match clear {
            Some(k) => (k, None),
            None if units[u].kind == LabelKind::SensorMark => {
                let k = pool.first().copied().unwrap_or(0);
                (k, Some(k))
            }
            None => {
                let costs: Vec<((i64, i64), usize)> = (pool.iter())
                    .map(|&k| {
                        let taken = if authors(&units[u], k) {
                            0
                        } else {
                            reserved_except(&units, &placed, &firsts, &own, list[k].0)
                        };
                        let (texts, cost) = unit_cost(&ground, &units, &placed, &grid, u, list[k].0, k);
                        (
                            (
                                texts,
                                cost + taken as i64 * LABEL_CLASH * i64::from(TICKS_PER_STEP),
                            ),
                            k,
                        )
                    })
                    .collect();
                let k = costs.iter().min().map_or(0, |c| c.1);
                // At home on its own pins' numbers alone, it does not go onto another symbol instead.
                let stays = pool.first() == Some(&0)
                    && authors(&units[u], 0)
                    && on_pin_numbers_alone(&ground, &units, &placed, &grid, u, list[0].0)
                    && lines(&ground, &units[u], list[k].0).any(|r| ground.on_another(units[u].owner, r));
                let k = if stays { 0 } else { k };
                (k, costs.iter().min_by_key(|c| (c.0.1, c.1)).map(|c| c.1))
            }
        };
        if let Some(wanted) = wanted {
            clashing.push((u, list[wanted].0));
        }
        let (r, turned) = list[k];
        placed[u] = Some((r, k as u32, turned));
        grid.insert(u, r);
        if units[u].along
            && let Owner::Wire(w) = units[u].owner
            && let Some(s) = nearest_stretch(page, w, r)
        {
            numbers.push((r, turned, s));
        }
        lists[u] = list;
    }
    repair(&ground, &units, &lists, &clashing, &mut placed, &mut grid);
    let mut out: Vec<Settled> = Vec::new();
    for (u, unit) in units.iter().enumerate() {
        let Some((r, rank, turned)) = placed[u] else {
            continue;
        };
        for (&(i, _), rect) in unit.members.iter().zip(lines(&ground, unit, r)) {
            out.push(Settled {
                id: page.labels[i].id,
                rect,
                rank,
                turned,
            });
        }
    }
    out.sort_by_key(|s| s.id);
    out
}

/// The places of unit `u` in order (its [`candidates`]), with line under line: a text whose author's place lies on a
/// text of its own part placed before it (a turned symbol sets them on one row) has the place under that text second.
fn list_of(
    ground: &Ground<'_>,
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    numbers: &[(Rect, bool, Seg)],
    u: usize,
) -> Vec<(Rect, bool)> {
    // A mark's cross-reference reads where its name stands.
    let name = (units[u].kind == LabelKind::MarkXref)
        .then(|| {
            (0..units.len()).find_map(|v| {
                let (r, _, _) = placed[v]?;
                let &(i, offset) = units[v]
                    .members
                    .iter()
                    .find(|&&(i, _)| ground.page.labels[i].kind == LabelKind::MarkName)?;
                (v != u && units[v].owner == units[u].owner)
                    .then(|| Rect::sized(r.top_left().plus(offset), ground.page.labels[i].size))
            })
        })
        .flatten();
    let beside: Vec<Rect> = (0..units.len())
        .filter(|&v| v != u && units[v].owner == units[u].owner)
        .filter_map(|v| placed[v].map(|(r, _, _)| r))
        .collect();
    places_of(ground, &units[u], (numbers, name), &beside)
}

/// The places of `unit` in order ([`list_of`]): its [`candidates`] by the wire `numbers` placed and the `name` of its
/// mark, and the place under a text of its own part (`beside`) that its author's place lies on, second. A text that
/// prints more than that place was made for has there the line next to the text it lies on, on the side it stands on,
/// then the one on the other side.
fn places_of(
    ground: &Ground<'_>,
    unit: &Unit,
    by: (&[(Rect, bool, Seg)], Option<Rect>),
    beside: &[Rect],
) -> Vec<(Rect, bool)> {
    let mut list = candidates(ground, unit, by);
    if let (Some(first), Owner::Part(_)) = (unit.given.first(), unit.owner)
        && !matches!(unit.kind, LabelKind::PinNumber(_))
        && let Some(on) = (beside.iter().copied())
            .filter(|r| geom::on_each_other(true, *r, *first))
            .reduce(Rect::union)
    {
        let under = bx(first.x0, on.y1 + LABEL_CLEAR, first.size());
        let over = bx(first.x0, on.y0 - LABEL_CLEAR - first.h(), first.size());
        let next = match (unit.overfull, first.centre().y < on.centre().y) {
            (false, _) => vec![under],
            (true, true) => vec![over, under],
            (true, false) => vec![under, over],
        };
        for r in next
            .into_iter()
            .rev()
            .filter(|r| !list.contains(&(*r, false)))
            .collect::<Vec<_>>()
        {
            list.insert(1.min(list.len()), (r, false));
        }
    }
    list
}

/// The rows of the row rule ([`place_row`]): the units of one kind and label number on parts of one shape (the
/// same body and pins) whose origins stand level, two or more, left to right. A pin's number, a text along a wire,
/// a text of the two-rows rule (wider than its row's pitch: staggered) and a sensor mark's block (it goes above its
/// mark only where its own place is taken) are no row's.
fn like_rows(ground: &Ground<'_>, units: &[Unit]) -> Vec<Vec<usize>> {
    // A row's key: the kind, the label number, the block's size in labels, the parts' body, their line and their pins.
    type Key = (LabelKind, u32, usize, Rect, (Tick, Vec<(Pt, Option<Side>)>));
    let mut rows: BTreeMap<Key, Vec<(Tick, usize)>> = BTreeMap::new();
    for (u, unit) in units.iter().enumerate() {
        let Owner::Part(p) = unit.owner else { continue };
        if unit.kept.is_some() || !in_rows(unit) {
            continue;
        }
        let Some(part) = ground.parts.get(&p) else {
            continue;
        };
        let n = ground.page.labels[unit.members[0].0].id.n;
        rows.entry((unit.kind, n, unit.members.len(), part.body, part.row_key()))
            .or_default()
            .push((part.at.x, u));
    }
    rows.into_values()
        .filter(|row| row.len() > 1)
        .map(|mut row| {
            row.sort();
            row.into_iter().map(|(_, u)| u).collect()
        })
        .collect()
}

/// Whether a unit takes part in the row rule.
fn in_rows(unit: &Unit) -> bool {
    !(unit.along || unit.stagger || matches!(unit.kind, LabelKind::PinNumber(_) | LabelKind::SensorMark))
}

/// The places the kept texts of `u`'s row give it (§5.5 rule 2), the nearest part's first: where the kept text of its
/// first label's kind and number stands to a part of its part's shape on the same line, taken over to its own part and
/// fitted to its words.
fn row_places(ground: &Ground<'_>, units: &[Unit], u: usize) -> Vec<Rect> {
    let unit = &units[u];
    let part = |o: Owner| match o {
        Owner::Part(p) => ground.parts.get(&p).copied(),
        _ => None,
    };
    let Some(mine) = part(unit.owner).filter(|_| in_rows(unit)) else {
        return Vec::new();
    };
    let (lead, offset) = unit.members[0];
    let lead = &ground.page.labels[lead];
    let mut row: Vec<(u32, Rect)> = (units.iter())
        .filter_map(|v| {
            let (kept, other) = (v.kept?, part(v.owner)?);
            let label = &ground.page.labels[v.members[0].0];
            if label.kind != lead.kind
                || label.id.n != lead.id.n
                || other.id == mine.id
                || other.body != mine.body
                || other.row_key() != mine.row_key()
            {
                return None;
            }
            let d = mine.at.minus(other.at);
            let there = units::refit(mine.bounds(), &[(kept.moved(d), lead.size, lead.align)])[0];
            Some((
                d.x.unsigned_abs(),
                Rect::sized(there.top_left().minus(offset), unit.size),
            ))
        })
        .collect();
    row.sort();
    row.dedup();
    row.into_iter().map(|(_, r)| r).collect()
}

/// What the choice writes as it places units: each unit's place (its box, its place down its list, turned), the
/// buckets of the placed boxes, and each unit's list.
type Placing<'s> = (
    &'s mut [Option<(Rect, u32, bool)>],
    &'s mut Buckets,
    &'s mut [Vec<(Rect, bool)>],
);

/// **The row rule.** Like parts that stand level (one shape: the same body and pins; their origins on one line) take
/// one place for each of their texts: when the first of them comes in the order, the place the same number down every
/// one's list at which all of them are clear is taken for all, so the tags and cross-references of a row of relays
/// stand alike. Where their lists are not alike or no place is clear for all, each is placed on its own; texts wider
/// than their row's pitch keep the two-rows rule.
///
/// The units of `row` take the first place, the same number down each one's list,
/// at which every one of them is clear, each tried against the ones before it. `false`, with nothing placed, where
/// their lists are not alike (a wire leaves one of them upward) or no place is clear for all: then each is placed on
/// its own.
fn place_row(
    ground: &Ground<'_>,
    units: &[Unit],
    row: &[usize],
    (firsts, numbers): (&Buckets, &[(Rect, bool, Seg)]),
    (placed, grid, lists): &mut Placing<'_>,
) -> bool {
    let row_lists: Vec<Vec<(Rect, bool)>> = row
        .iter()
        .map(|&u| list_of(ground, units, placed, numbers, u))
        .collect();
    let n = row_lists.first().map_or(0, Vec::len);
    if n == 0 || row_lists.iter().any(|l| l.len() != n) {
        return false;
    }
    for k in 0..n {
        let mut set: Vec<usize> = Vec::new();
        let all = row.iter().zip(&row_lists).all(|(&u, list)| {
            let (r, turned) = list[k];
            let at_first = authors(&units[u], k);
            // The row's own first places are not reserved against it: its members move together.
            let taken = reserved_except(units, placed, firsts, row, r);
            let free = unit_clear(ground, units, placed, grid, u, r, at_first) && (at_first || taken == 0);
            if free {
                placed[u] = Some((r, k as u32, turned));
                grid.insert(u, r);
                set.push(u);
            }
            free
        });
        if all {
            for (&u, list) in row.iter().zip(row_lists) {
                lists[u] = list;
            }
            return true;
        }
        for u in set {
            if let Some((r, _, _)) = placed[u].take() {
                grid.remove(u, r);
            }
        }
    }
    false
}

/// [`reserved`] for a member of `row`: the first places of the units not yet placed, the row's own left out.
fn reserved_except(
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    firsts: &Buckets,
    row: &[usize],
    r: Rect,
) -> usize {
    let g = r.grown(LABEL_CLEAR);
    firsts
        .near(g)
        .into_iter()
        .filter(|&v| {
            !row.contains(&v) && placed[v].is_none() && units[v].given.first().is_some_and(|f| f.overlaps(g))
        })
        .count()
}

/// Each label of a part at the first place of its list, by label ID: where it stands when nothing is in its way. The
/// placer reads a part's footprint from these, so a text that stepped aside on the page as drawn does not change where
/// the part is set. A kept text's is its own as well: where it would stand if it were free.
pub(crate) fn first_places(page: &DraftPage) -> Vec<(LabelId, Rect)> {
    let ground = Ground::of(page);
    let mut units = units(&ground, false);
    stacked_marks(&ground, &mut units);
    own_places(&ground, &units)
}

/// Each label of a part at the first place of its unit's list, by label ID.
fn own_places(ground: &Ground<'_>, units: &[Unit]) -> Vec<(LabelId, Rect)> {
    let page = ground.page;
    let mut out: Vec<(LabelId, Rect)> = Vec::new();
    for unit in units {
        if !matches!(unit.owner, Owner::Part(_)) {
            continue;
        }
        let Some((r, _)) = candidates(ground, unit, (&[], None)).first().copied() else {
            continue;
        };
        for (&(i, _), rect) in unit.members.iter().zip(lines(ground, unit, r)) {
            out.push((page.labels[i].id, rect));
        }
    }
    out.sort_by_key(|x| x.0);
    out
}

/// The stretch of wire `w`'s route that the number at `r` stands beside: the nearest one.
fn nearest_stretch(page: &DraftPage, w: WireId, r: Rect) -> Option<Seg> {
    let wire = page.wires.iter().find(|x| x.id == w)?;
    let c = r.centre();
    geom::runs(&geom::clean(&wire.route))
        .into_iter()
        .min_by_key(|(a, b)| {
            let box_ = Rect::new(*a, *b);
            let dx = (box_.x0 - c.x).max(c.x - box_.x1).max(0);
            let dy = (box_.y0 - c.y).max(c.y - box_.y1).max(0);
            i64::from(dx) + i64::from(dy)
        })
}

/// Whether a unit at a place keeps clear of the other parts' bodies: every label but a pin's number at its author's
/// place, which belongs to its pin wherever the author drew the symbol.
fn bodies(unit: &Unit, at_first: bool) -> bool {
    !(at_first && matches!(unit.kind, LabelKind::PinNumber(_)))
}

/// The first places of the units not yet placed that `r` comes within [`LABEL_CLEAR`] of.
fn reserved(
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    firsts: &Buckets,
    u: usize,
    r: Rect,
) -> usize {
    let g = r.grown(LABEL_CLEAR);
    firsts
        .near(g)
        .into_iter()
        .filter(|&v| v != u && placed[v].is_none() && units[v].given.first().is_some_and(|f| f.overlaps(g)))
        .count()
}

/// Whether place `k` of a unit is the one its adapter gave first: its author's.
fn authors(unit: &Unit, k: usize) -> bool {
    k == 0 && !unit.given.is_empty()
}

/// The box of each label of `unit` where the unit stands at `r`.
fn lines<'a>(ground: &'a Ground<'_>, unit: &'a Unit, r: Rect) -> impl Iterator<Item = Rect> + 'a {
    let one = unit.members.len() == 1;
    unit.members.iter().map(move |&(i, offset)| match one {
        true => r,
        false => Rect::sized(r.top_left().plus(offset), ground.page.labels[i].size),
    })
}

/// Whether unit `u` is clear at `r`, at its author's place with `at_first`, against the ground and the labels placed. A
/// block is asked line by line, as a held one is (§5.5): its box takes in the empty room beside its short lines, where
/// a neighbour's pin may be named. Whether it reads as another part's is its whole box's to say.
fn unit_clear(
    ground: &Ground<'_>,
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    grid: &Buckets,
    u: usize,
    r: Rect,
    at_first: bool,
) -> bool {
    let unit = &units[u];
    let mode = (bodies(unit, at_first), at_first);
    ground.reads_as(unit.owner, r).is_empty()
        && lines(ground, unit, r).all(|line| {
            (ground.things(unit.owner, line, mode)).all(|t| matches!(t, Thing::ReadsAs(_)))
                && labels_clear(ground, units, placed, grid, u, line)
        })
}

/// Whether unit `u` at `r` lies on no other symbol and on no text but its own symbol's pin numbers.
fn on_pin_numbers_alone(
    ground: &Ground<'_>,
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    grid: &Buckets,
    u: usize,
    r: Rect,
) -> bool {
    let owner = units[u].owner;
    let boxes: Vec<Rect> = lines(ground, &units[u], r).collect();
    let on_text = |v: usize, r: Rect| {
        let own = units[v].owner == owner;
        !(own && matches!(units[v].kind, LabelKind::PinNumber(_)))
            && placed[v]
                .is_some_and(|(o, _, _)| lines(ground, &units[v], o).any(|o| geom::on_each_other(own, o, r)))
    };
    ground.fixed_met(owner, &boxes) == 0
        && met(grid, &boxes, on_text) == 0
        && !boxes.iter().any(|r| ground.on_another(owner, *r))
}

/// Whether the line `r` of unit `u` lies on no placed label of its own part ([`geom::on_each_other`]) and keeps
/// [`LABEL_CLEAR`] from every other but `u`'s.
fn labels_clear(
    ground: &Ground<'_>,
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    grid: &Buckets,
    u: usize,
    r: Rect,
) -> bool {
    let g = r.grown(LABEL_CLEAR);
    !grid.near(g).into_iter().any(|v| {
        let Some((o, _, _)) = placed[v] else { return false };
        v != u
            && lines(ground, &units[v], o).any(|o| {
                if units[v].owner == units[u].owner {
                    geom::on_each_other(true, o, r)
                } else {
                    o.overlaps(g)
                }
            })
    })
}

/// What unit `u` costs at `r`, `k` places down its list (a block by its lines, as [`unit_clear`] asks it), against the
/// ground and the labels placed but itself: the texts it lies on, which are compared first (two texts on each other cannot be read, doc 06a-measure-model §1.2: no number
/// of wires across a text is worse), and the cost.
fn unit_cost(
    ground: &Ground<'_>,
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    grid: &Buckets,
    u: usize,
    r: Rect,
    k: usize,
) -> (i64, i64) {
    let step = i64::from(TICKS_PER_STEP);
    let boxes: Vec<Rect> = lines(ground, &units[u], r).collect();
    let on_labels = met(grid, &boxes, |v, r| {
        let own = units[v].owner == units[u].owner;
        let on = |o| lines(ground, &units[v], o).any(|o| geom::on_each_other(own, o, r));
        v != u && placed[v].is_some_and(|(o, _, _)| on(o))
    });
    // Bound rank penalty strictly below TEXT_CROSSED so sliding clear along a candidate list always beats
    // crossing any wire (§5.3); ties at the cap still prefer earlier ranks via `min_by_key(..., k)`.
    let rank_cost = (k as i64 * LABEL_RANK * step).min(TEXT_CROSSED * step - 1);
    let cost = ground.cost(units[u].owner, &boxes) + on_labels * LABEL_CLASH * step + rank_cost;
    (on_labels + ground.fixed_met(units[u].owner, &boxes), cost)
}

/// The labels' texts on texts and their cost on the page, every placed unit at its place ([`unit_cost`]).
fn total(
    ground: &Ground<'_>,
    units: &[Unit],
    placed: &[Option<(Rect, u32, bool)>],
    grid: &Buckets,
) -> (i64, i64) {
    (0..units.len())
        .filter_map(|u| placed[u].map(|(r, k, _)| unit_cost(ground, units, placed, grid, u, r, k as usize)))
        .fold((0, 0), |(texts, cost), (t, c)| (texts + t, cost + c))
}

/// The one repair round of §5.3.
fn repair(
    ground: &Ground<'_>,
    units: &[Unit],
    lists: &[Vec<(Rect, bool)>],
    clashing: &[(usize, Rect)],
    placed: &mut [Option<(Rect, u32, bool)>],
    grid: &mut Buckets,
) {
    let clear_at = |placed: &[Option<(Rect, u32, bool)>], grid: &Buckets, u: usize, k: usize| {
        unit_clear(
            ground,
            units,
            placed,
            grid,
            u,
            lists[u][k].0,
            authors(&units[u], k),
        )
    };
    for &(u, wanted) in clashing {
        let Some((ur, _, _)) = placed[u] else { continue };
        // The labels it stands on, then those on the place of least cost: with one of them moved aside, that place
        // may be clear.
        let on = |r: Rect| {
            (grid.near(r).into_iter())
                .filter(|&v| v != u && placed[v].is_some_and(|(o, _, _)| o.overlaps(r)))
                .collect::<Vec<usize>>()
        };
        let mut under = on(ur);
        let aside: Vec<usize> = on(wanted).into_iter().filter(|v| !under.contains(v)).collect();
        under.extend(aside);
        'under: for v in under {
            let (Some((vr, vk, vt)), Some(uplace)) = (placed[v], placed[u]) else {
                continue;
            };
            let before = total(ground, units, placed, grid);
            // Each other clear place of the label it stands on, in order (a mark's name above its arrow, one line
            // higher, frees its cross-reference's places beside it): the first where the change costs less stands.
            for nk in (0..lists[v].len()).filter(|&k| k != vk as usize) {
                if !clear_at(placed, grid, v, nk) {
                    continue;
                }
                let (nr, nt) = lists[v][nk];
                grid.remove(v, vr);
                placed[v] = Some((nr, nk as u32, nt));
                grid.insert(v, nr);
                // The label it stood on takes its first clear place now.
                if let Some(uk) = (0..lists[u].len()).find(|&k| clear_at(placed, grid, u, k)) {
                    grid.remove(u, uplace.0);
                    placed[u] = Some((lists[u][uk].0, uk as u32, lists[u][uk].1));
                    grid.insert(u, lists[u][uk].0);
                }
                if total(ground, units, placed, grid) < before {
                    // Kept; the next label it lies on is tried while it still lies on one (a mark's cross-reference
                    // on a pin's number and on its own name: both move).
                    let Some((now, _, _)) = placed[u] else {
                        break 'under;
                    };
                    let still = grid
                        .near(now)
                        .into_iter()
                        .any(|w| w != u && placed[w].is_some_and(|(o, _, _)| o.overlaps(now)));
                    if still {
                        continue 'under;
                    }
                    break 'under;
                }
                // Not better: both go back.
                if let Some((r, _, _)) = placed[u] {
                    grid.remove(u, r);
                }
                grid.remove(v, nr);
                placed[u] = Some(uplace);
                placed[v] = Some((vr, vk, vt));
                grid.insert(u, uplace.0);
                grid.insert(v, vr);
            }
        }
    }
}
