// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet's work of the rework list (doc 13 §3.5, [the cabinet](13-rework-cabinet.md)): the state of the metal in
//! the release and now, what stands where and which holes are in it.
//!
//! A device, a face, a rail and a duct are the same by their record, a hole by its place; the numbers the drawings give
//! them (H4, Rail 1) are no key, since one moved lamp renumbers a face. Everything is compared in the frame of its face,
//! a thing on a rail along its rail from the end it is measured from now, and [`MEET`] is the least that counts. **What
//! the release does not know is unknown, not absent**: on a face it has no layout of, nothing that may have been there
//! already is called new or moved, no hole is drilled for it, and the list names the face ([`left_out`]).
//!
//! [`Cabinet::of`] pairs the two states once; [`Cabinet::moves`] says where a kept device or terminal goes, placement by
//! placement, [`Cabinet::stretched`] and [`Cabinet::carried`] which points of a thing with a length lie elsewhere than in
//! the release (its ends, and what held its way), [`Cabinet::work`] gives the rows of the holes, the rails and the ducts,
//! and [`Cabinet::wait`] names what must come off first.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_l10n::Text;
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, CarrierRef, CommittedRoute, Device, DuctStretch, Enclosure,
    Function, HoleChoice, LayoutSpace, MountingSurface, Placement, SurfaceFeature, SurfaceKind, WayStep,
};
use ew_units::{Pt2, Rect};

use super::reach::End;
use super::words::{self, HoleGroup};
use super::{
    CarrierFate, PartKey, ReworkAction, ReworkChange, ReworkItem, ReworkReason, ReworkSubject, moved,
    part_key,
};
use crate::Q;
use crate::layout::{
    CarrierGeometry, DevicePlace, DuctGraph, DuctLine, Feature, MEET, Made, Mounted, Owner,
    PlacementGeometry, Quarter, StripItemKind, StripLayout, SurfaceFeatures, Unplaced, UnplacedUse,
    along_from, carrier_label, carrier_labels, carrier_length, carrier_pieces, carriers_in_order, choice_for,
    device_placement, device_places, door_crossing, face_of, fitted_elsewhere, kept_point,
    kept_point_on_face, meets, mounted_from, part_holes, place_of, placement_holes, placement_of_function,
    rail_assembly, strip_terminals, surface_page,
};

/// The metal of a face of now, as the release knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Metal {
    /// It came with a new or a replaced plate or enclosure: no hole is in it yet.
    New,
    /// The release has its layout, with every hole in it.
    Known,
    /// It is the metal of the release, which has no layout of it.
    Unknown,
}

/// What became of a thing that needs holes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stand<T> {
    /// It is new, or stands elsewhere, turned or as another part: every hole it needs must be there.
    Anew,
    /// It keeps its place and its part since the release, where it was this record.
    Kept(T),
    /// The release does not say.
    Unknown,
}

/// A placement in the frame of its face.
struct Spot {
    surface: Id<MountingSurface>,
    footprint: Rect,
    turn: u8,
    part: Option<PartKey>,
    unknown: bool,
}

/// How far a thing went between the two states: nothing for one that stands as it did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shift {
    /// Along its face by this vector, in nanometres.
    By(i128, i128),
    /// Where no distance can be taken: to another location, seat, strip or face, turned, or placed in one state only.
    Moved,
}

/// The two states' cabinets, paired (see the module documentation).
pub(super) struct Cabinet<'a> {
    base: &'a Q,
    now: &'a Q,
    /// By placement of now, what became of it since the release.
    placements: BTreeMap<Id<Placement>, Stand<Id<Placement>>>,
    /// By placement of now, the placement of the release it is.
    placed: BTreeMap<Id<Placement>, Id<Placement>>,
    /// The rails and ducts in both states: now's by the release's.
    carriers: BTreeMap<Id<Carrier>, Id<Carrier>>,
    /// The placements of now that passed a neighbour on their rail.
    passed: BTreeSet<Id<Placement>>,
    /// The terminals of now that passed a neighbour in their strip.
    passed_terminals: BTreeSet<Id<Device>>,
    slides: Vec<Slide>,
    /// The devices in both states; a strip only where it holds terminals in both, or in neither.
    kept: BTreeSet<Id<Device>>,
    /// Those that went to another location, seat or strip.
    elsewhere: BTreeSet<Id<Device>>,
    /// The heading the list names its devices against, in both states ([`crate::project_heading`] of now).
    heading: crate::ResolvedStructure,
}

/// A placement of a kept device that is gone, new or stands elsewhere: what the fitter does with it.
struct Piece {
    /// Move device, or Change parts for one that comes or goes with its part.
    action: ReworkAction,
    from: Option<Id<Placement>>,
    to: Option<Id<Placement>>,
    words: Vec<Text>,
}

/// A device with one of its places; `None` for one the layout gives none.
type OnPlace = (Id<Device>, Option<Id<Placement>>);

/// Where a thing covers a face.
type Covered = Vec<(Id<MountingSurface>, Rect)>;

/// The places of the holes of a Make holes row.
pub(super) type Drilled = Vec<(Id<MountingSurface>, Pt2)>;

/// A thing of the release that a row takes from its place.
struct Leaves {
    /// Its name.
    name: Text,
    at: Covered,
    /// The rail it stands on.
    on: Option<Id<Carrier>>,
    /// The rail or duct it is, both by the release's record.
    carrier: Option<Id<Carrier>>,
}

/// What a row takes from its place and where it puts a thing or makes a hole ([`Cabinet::wait`]).
#[derive(Default)]
struct Going {
    leaves: Vec<Leaves>,
    to: Covered,
    /// Whether it goes on a rail.
    on_rail: bool,
    holes: Drilled,
}

/// Neighbours of one rail that slid the same distance the same way.
struct Slide {
    rail: Id<Carrier>,
    by: i128,
    items: Vec<Mounted>,
}

/// Whether two points of a face are one place.
fn meet(a: Pt2, b: Pt2) -> bool {
    let of = |p: Pt2| (i128::from(p.x.0), i128::from(p.y.0));
    meets(of(a), of(b))
}

/// Whether a rectangle of a face covers the point `p`.
fn covers(r: Rect, p: Pt2) -> bool {
    r.min().x < p.x && p.x < r.max().x && r.min().y < p.y && p.y < r.max().y
}

/// The centre of a footprint.
fn centre(r: Rect) -> (i128, i128) {
    let mid = |a: ew_units::Nm, b: ew_units::Nm| (i128::from(a.0) + i128::from(b.0)) / 2;
    (mid(r.min().x, r.max().x), mid(r.min().y, r.max().y))
}

/// Whether two rectangles of a face cover each other by more than they may meet.
fn overlap(a: Rect, b: Rect) -> bool {
    let side = |a0: ew_units::Nm, a1: ew_units::Nm, b0: ew_units::Nm, b1: ew_units::Nm| {
        i128::from(a1.0.min(b1.0)) - i128::from(a0.0.max(b0.0)) > MEET
    };
    side(a.min().x, a.max().x, b.min().x, b.max().x) && side(a.min().y, a.max().y, b.min().y, b.max().y)
}

/// Which of the things `was` keep their order among each other: `was[i]` is the place in the release of the `i`-th thing
/// of now and whether it stands where it did. The longest such order, of two as long the one with more things that stand
/// where they did: a person who swapped two neighbours moved the one, not the whole rail. Read for the devices of a rail
/// and for the terminals of a strip.
fn in_order(was: &[(usize, bool)]) -> Vec<bool> {
    let mut best: Vec<((usize, usize), Option<usize>)> = Vec::with_capacity(was.len());
    for (i, (place, stays)) in was.iter().enumerate() {
        let before = (0..i)
            .filter(|j| was[*j].0 < *place)
            .max_by_key(|j| (best[*j].0, std::cmp::Reverse(*j)));
        let (n, stay) = before.map_or((0, 0), |j| best[j].0);
        best.push(((n + 1, stay + usize::from(*stays)), before));
    }
    let mut out = vec![false; was.len()];
    let mut at = (0..was.len()).max_by_key(|i| (best[*i].0, std::cmp::Reverse(*i)));
    while let Some(i) = at {
        out[i] = true;
        at = best[i].1;
    }
    out
}

fn spot(q: &Q, now: &Q, p: Id<Placement>) -> Option<Spot> {
    let geom = q.get::<PlacementGeometry>(p);
    let g = geom.as_ref().as_ref()?;
    Some(Spot {
        surface: g.surface,
        footprint: g.footprint,
        turn: g.turn.k(),
        part: g.part.as_ref().and_then(|x| part_key(q, now, x)),
        unknown: g.unknown,
    })
}

/// The choice of the hole at `index` of an owner's pattern: how far it is moved, and whether it is left out.
fn chosen(c: Option<&HoleChoice>) -> (Option<Pt2>, bool) {
    c.map_or((None, false), |c| (c.offset, c.omit))
}

/// The device that bears a face: a mounting plate's own, else its enclosure's.
fn bearer(q: &Q, surface: Id<MountingSurface>) -> Option<Id<Device>> {
    let s = q.table::<MountingSurface>().get(surface)?;
    s.device
        .or_else(|| Some(q.table::<Enclosure>().get(s.enclosure)?.device))
}

/// The faces a device bears: a plate its own, an enclosure those of it that no plate device bears.
fn borne(q: &Q, d: Id<Device>) -> Vec<Id<MountingSurface>> {
    let surfaces = q.table::<MountingSurface>();
    surfaces.ids().filter(|s| bearer(q, *s) == Some(d)).collect()
}

/// Whether `d` is an enclosure or a mounting plate of the state `q`'s layout.
pub(super) fn is_metal(q: &Q, d: Id<Device>) -> bool {
    q.table::<Enclosure>().iter().any(|(_, e)| e.device == d)
        || (q.table::<MountingSurface>().iter()).any(|(_, s)| s.device == Some(d))
}

/// Whether anything stands on a face that `d` bears.
pub(super) fn bears_things(q: &Q, d: Id<Device>) -> bool {
    borne(q, d).into_iter().any(|s| {
        q.idx().carriers_of_surface(s).next().is_some() || q.idx().placements_on_surface(s).next().is_some()
    })
}

/// The own part of a kept device in both states where they differ.
fn replaced(base: &Q, now: &Q, d: Id<Device>) -> bool {
    let own = |q: &Q| {
        let device = q.devices().get(d)?;
        part_key(q, now, &device.own_part()?.part)
    };
    matches!((own(base), own(now)), (Some(b), Some(a)) if b != a)
}

/// The metal of the face `surface` of now: new where the device that bears it is new, another than in the release or
/// replaced.
fn metal(base: &Q, now: &Q, surface: Id<MountingSurface>) -> Metal {
    let new = bearer(now, surface).is_some_and(|d| {
        base.devices().get(d).is_none()
            || bearer(base, surface).is_some_and(|b| b != d)
            || replaced(base, now, d)
    });
    if new {
        Metal::New
    } else if base.table::<MountingSurface>().get(surface).is_some() {
        Metal::Known
    } else {
        Metal::Unknown
    }
}

/// The faces of a state in the order of their first layout page, one without a page after them.
fn faces(q: &Q) -> Vec<Id<MountingSurface>> {
    let order = q.get::<crate::DrawnPageOrder>(());
    let mut out: Vec<_> = q
        .table::<MountingSurface>()
        .ids()
        .map(|s| {
            let at = surface_page(q, s).and_then(|p| order.position(crate::PageRef::Drawn(p)));
            (at.unwrap_or(usize::MAX), s)
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, s)| s).collect()
}

/// A placement of the release and the one of now it is, `None` for one that is gone or new.
type PlacementPair = (Option<Id<Placement>>, Option<Id<Placement>>);

/// The placements and the carriers of the release that keep their place, each with its record of now.
type KeptOwners = (
    BTreeMap<Id<Placement>, Id<Placement>>,
    BTreeMap<Id<Carrier>, Id<Carrier>>,
);

/// The placements of a kept device in both states: by record, else the same function and added part, else in order, the
/// device's own place apart from those of its added parts.
fn pair_placements(base: &Q, now: &Q, d: Id<Device>) -> Vec<PlacementPair> {
    let of = |q: &Q| -> Vec<Id<Placement>> {
        let mut out: Vec<_> = q.idx().placements_of_device(d).collect();
        out.sort();
        out
    };
    let role = |q: &Q, p: Id<Placement>| q.table::<Placement>().get(p).map(|x| (x.function, x.added));
    let (mut gone, new) = (of(base), of(now));
    let mut found: Vec<Option<Id<Placement>>> = vec![None; new.len()];
    let mut take = |same: &dyn Fn(Id<Placement>, Id<Placement>) -> bool| {
        for (slot, a) in found.iter_mut().zip(&new).filter(|(s, _)| s.is_none()) {
            if let Some(i) = gone.iter().position(|b| same(*b, *a)) {
                *slot = Some(gone.remove(i));
            }
        }
    };
    take(&|b, a| b == a);
    take(&|b, a| role(base, b) == role(now, a));
    let own = |q: &Q, p| role(q, p).is_some_and(|(_, added)| added.is_none());
    take(&|b, a| own(base, b) == own(now, a));
    let mut out: Vec<_> = found.into_iter().zip(new).map(|(b, a)| (b, Some(a))).collect();
    out.extend(gone.into_iter().map(|b| (Some(b), None)));
    out
}

/// Whether two paths of a face are one line, drawn from either end.
fn same_path(b: &[Pt2], a: &[Pt2]) -> bool {
    b.len() == a.len()
        && (b.iter().zip(a).all(|(x, y)| meet(*x, *y)) || b.iter().rev().zip(a).all(|(x, y)| meet(*x, *y)))
}

/// Whether two lengths are one.
fn same_length(b: Option<i128>, a: Option<i128>) -> bool {
    match (b, a) {
        (Some(b), Some(a)) => (b - a).abs() <= MEET,
        _ => b == a,
    }
}

/// The rails and ducts in both states, now's by the release's: the same record, else one gone and a new one on the same
/// face, of one kind, part and length: the pair at the same place first, then in legend order.
fn pair_carriers(base: &Q, now: &Q) -> BTreeMap<Id<Carrier>, Id<Carrier>> {
    let (was, is) = (base.table::<Carrier>(), now.table::<Carrier>());
    let mut out: BTreeMap<_, _> = is
        .ids()
        .filter(|c| was.get(*c).is_some())
        .map(|c| (c, c))
        .collect();
    for surface in now.table::<MountingSurface>().ids() {
        let mut gone: Vec<_> = carriers_in_order(base, surface);
        gone.retain(|c| is.get(*c).is_none());
        let mut new = carriers_in_order(now, surface);
        new.retain(|c| was.get(*c).is_none());
        let part = |q: &Q, c: &Carrier| c.part.as_ref().and_then(|p| part_key(q, now, p));
        for at_place in [true, false] {
            new.retain(|a| {
                let Some(ca) = is.get(*a) else { return false };
                let found = gone.iter().position(|b| {
                    was.get(*b).is_some_and(|cb| {
                        cb.kind == ca.kind
                            && part(base, cb) == part(now, ca)
                            && same_length(carrier_length(base, *b), carrier_length(now, *a))
                            && (!at_place || same_path(&cb.path, &ca.path))
                    })
                });
                if let Some(i) = found {
                    out.insert(*a, gone.remove(i));
                }
                found.is_none()
            });
        }
    }
    out
}

impl<'a> Cabinet<'a> {
    /// The two states paired.
    pub(super) fn of(base: &'a Q, now: &'a Q, points: &super::Points) -> Cabinet<'a> {
        let mut out = Cabinet {
            base,
            now,
            placements: BTreeMap::new(),
            placed: BTreeMap::new(),
            carriers: pair_carriers(base, now),
            passed: BTreeSet::new(),
            passed_terminals: BTreeSet::new(),
            slides: Vec::new(),
            kept: BTreeSet::new(),
            elsewhere: BTreeSet::new(),
            heading: crate::project_heading(now),
        };
        // A strip that holds its first terminals, or none any more, goes in or comes out, and so does a device that is
        // fitted in one state only: one that is fitted in neither is not there.
        let (stood, stand) = (super::strips(base), super::strips(now));
        let kept = |d: &Id<Device>| {
            [base, now].iter().all(|q| crate::is_fitted(q, *d)) && stood.contains(d) == stand.contains(d)
        };
        out.kept = now.devices().ids().filter(kept).collect();
        for d in now.devices().ids() {
            out.pair_device(d);
        }
        out.pair_rails();
        out.pair_strips();
        let went = |d: &Id<Device>| moved::moves(&out, base, now, points, *d).next().is_some();
        out.elsewhere = out.kept.iter().copied().filter(went).collect();
        out
    }

    /// How the list names the devices of the state `q`, the release or now: against the one heading of both.
    pub(super) fn names<'q>(&'q self, q: &'q Q) -> impl Fn(Id<Device>, Option<u8>) -> String + 'q {
        crate::list_names(q, &self.heading)
    }

    /// The device `d` of the state `q` as the list names it ([`Cabinet::names`]).
    pub(super) fn tag(&self, q: &Q, d: Id<Device>) -> String {
        self.names(q)(d, None)
    }

    /// The project as it is now.
    pub(super) fn now(&self) -> &'a Q {
        self.now
    }

    /// What became of every placement of `d`.
    fn pair_device(&mut self, d: Id<Device>) {
        if !self.kept.contains(&d) {
            let new = self.now.idx().placements_of_device(d);
            self.placements.extend(new.map(|p| (p, Stand::Anew)));
            return;
        }
        let had_place = self.base.idx().placements_of_device(d).next().is_some();
        for (b, a) in pair_placements(self.base, self.now, d) {
            let Some(a) = a else { continue };
            let stand = match b {
                Some(b) => {
                    self.placed.insert(a, b);
                    if self.stays(b, a) {
                        Stand::Kept(b)
                    } else {
                        Stand::Anew
                    }
                }
                // Another piece of a device the release places.
                None if had_place => Stand::Anew,
                // A device the release places nowhere: on a face it has a layout of, it is placed now.
                None => match spot(self.now, self.now, a).map(|s| metal(self.base, self.now, s.surface)) {
                    Some(Metal::Known) => Stand::Anew,
                    _ => Stand::Unknown,
                },
            };
            self.placements.insert(a, stand);
        }
    }

    /// The compared points of the paired placements `b` (in the release) and `a` (now) in their surface's frame,
    /// always the same point in both states (doc 13-rework-cabinet rule 5):
    /// - one on a rail and the other on a face: the footprint's middle (of a strip, its start);
    /// - both on a rail: [`kept_point`], sized only when both sizes are known and neither the turn on the face nor
    ///   the turn on the rail changed (so a rail drawn from its other end compares clip points);
    /// - both on a face: [`kept_point`] (the footprint's middle; of a strip, its stored start).
    fn kept_pair(&self, b: Id<Placement>, a: Id<Placement>) -> Option<((i128, i128), (i128, i128))> {
        let (pb, pa) = (
            self.base.table::<Placement>().get(b)?,
            self.now.table::<Placement>().get(a)?,
        );
        let (rail_b, rail_a) = (
            matches!(pb.carrier, CarrierRef::Carrier(_)),
            matches!(pa.carrier, CarrierRef::Carrier(_)),
        );
        if rail_b != rail_a {
            return Some((
                kept_point_on_face(self.base, b)?,
                kept_point_on_face(self.now, a)?,
            ));
        }
        let (gb, ga) = (
            self.base.get::<PlacementGeometry>(b),
            self.now.get::<PlacementGeometry>(a),
        );
        let (gb, ga) = (gb.as_ref().as_ref()?, ga.as_ref().as_ref()?);
        let same_rail_turn = !rail_b || Quarter::of(pb.pose.q) == Quarter::of(pa.pose.q);
        let sized = !gb.unknown && !ga.unknown && gb.turn == ga.turn && same_rail_turn;
        Some((kept_point(self.base, b, sized)?, kept_point(self.now, a, sized)?))
    }

    /// Whether the placement `b` of the release stands in `a` where it stood, as the same part.
    fn stays(&self, b: Id<Placement>, a: Id<Placement>) -> bool {
        let on_rail = |q: &Q, p| {
            q.table::<Placement>()
                .get(p)
                .is_some_and(|x| matches!(x.carrier, CarrierRef::Carrier(_)))
        };
        match (spot(self.base, self.now, b), spot(self.now, self.now, a)) {
            (Some(sb), Some(sa)) => {
                on_rail(self.base, b) == on_rail(self.now, a)
                    && sb.surface == sa.surface
                    && sb.turn == sa.turn
                    && sb.part == sa.part
                    && sb.unknown == sa.unknown
                    && self.kept_pair(b, a).is_some_and(|(kb, ka)| meets(kb, ka))
            }
            (b, a) => b.is_none() && a.is_none(),
        }
    }

    /// The devices of each kept rail: which slid, and which passed a neighbour.
    fn pair_rails(&mut self) {
        for surface in faces(self.now) {
            for rail in carriers_in_order(self.now, surface) {
                let (Some(&was_rail), Some(is)) = (self.carriers.get(&rail), rail_assembly(self.now, rail))
                else {
                    continue;
                };
                let mut was = mounted_from(self.base, was_rail, is.start);
                was.sort_by_key(|w| (w.clip, w.bare.0, w.placement));
                let mut items = is.items;
                items.sort_by_key(|i| (i.clip, i.bare.0, i.placement));
                let kept: Vec<(usize, i128, Mounted)> = items
                    .into_iter()
                    .filter_map(|i| {
                        let b = *self.placed.get(&i.placement)?;
                        let k = was.iter().position(|w| w.placement == b)?;
                        let (kb, ka) = self.kept_pair(b, i.placement)?;
                        let sb = along_from(self.base, was_rail, is.start, kb)?;
                        let sa = along_from(self.now, rail, is.start, ka)?;
                        Some((k, sa - sb, i))
                    })
                    .collect();
                let order: Vec<_> = kept.iter().map(|(k, by, _)| (*k, by.abs() <= MEET)).collect();
                let mut run: Option<Slide> = None;
                for ((_, by, item), stays) in kept.into_iter().zip(in_order(&order)) {
                    // One that is turned as well says both in its own row (a rail drawn from its other end).
                    if !stays || (by.abs() > MEET && self.turned(item.placement)) {
                        self.passed.insert(item.placement);
                        continue;
                    }
                    let joins = by.abs() > MEET && run.as_ref().is_some_and(|r| (r.by - by).abs() <= MEET);
                    if !joins {
                        self.slides.extend(run.take());
                    }
                    if by.abs() > MEET {
                        let slide = run.get_or_insert_with(|| Slide {
                            rail,
                            by,
                            items: Vec::new(),
                        });
                        slide.items.push(item);
                    }
                }
                self.slides.extend(run);
            }
        }
    }

    /// Whether the placement `a` of now is turned since the release.
    fn turned(&self, a: Id<Placement>) -> bool {
        let turn = |q: &Q, p| spot(q, self.now, p).map(|s| s.turn);
        let was = self.placed.get(&a).and_then(|b| turn(self.base, *b));
        was.is_some() && was != turn(self.now, a)
    }

    /// The terminals of each strip in both states that passed a neighbour.
    fn pair_strips(&mut self) {
        let strips = self.now.devices();
        for strip in strips
            .iter()
            .filter(|(_, d)| d.aspects.strip.is_some())
            .map(|(s, _)| s)
        {
            let was: Vec<_> = strip_terminals(self.base, strip).iter().map(|t| t.id).collect();
            let kept: Vec<(usize, Id<Device>)> = strip_terminals(self.now, strip)
                .iter()
                .filter(|t| self.kept.contains(&t.id))
                .filter_map(|t| Some((was.iter().position(|w| *w == t.id)?, t.id)))
                .collect();
            let order: Vec<_> = kept.iter().map(|(k, _)| (*k, false)).collect();
            let passed = kept.iter().zip(in_order(&order)).filter(|(_, stays)| !stays);
            self.passed_terminals.extend(passed.map(|((_, t), _)| *t));
        }
    }

    /// Where the kept device or terminal `d` goes: to another location, to another device or place on it
    /// ([`moved::moves`]), and to another place of the cabinet, placement by placement: a device may stand in several (a
    /// main switch and its door handle), each then named by its part. A part beside the device's own that comes or goes
    /// says where it stands as a change of its parts.
    pub(super) fn moves(&self, d: Id<Device>, points: &super::Points) -> Vec<ReworkChange> {
        let mut out: Vec<ReworkChange> = moved::moves(self, self.base, self.now, points, d).collect();
        let device = self.now.devices().get(d);
        if let Some(t) = device.and_then(|x| x.aspects.terminal.clone()) {
            let strip = self
                .base
                .devices()
                .get(d)
                .and_then(|x| Some(x.aspects.terminal.as_ref()?.strip));
            let other = strip.is_some_and(|s| s != t.strip);
            if other || self.passed_terminals.contains(&d) {
                out.push(ReworkChange::Layout(ReworkAction::MoveTerminal, self.after(d)));
            }
            return out;
        }
        for piece in self.pieces(d) {
            let action = piece.action;
            let holes = piece.to.and_then(|a| self.holes_unknown(a));
            out.extend((piece.words.into_iter().chain(holes)).map(|t| ReworkChange::Layout(action, t)));
        }
        out
    }

    /// The placements of the kept device `d` that a fitter handles: gone, new or standing elsewhere on their own, not
    /// along with their rail.
    fn pieces(&self, d: Id<Device>) -> Vec<Piece> {
        let pairs = pair_placements(self.base, self.now, d);
        let several = [self.base, self.now]
            .iter()
            .any(|q| q.idx().placements_of_device(d).count() > 1);
        let mut out = Vec::new();
        for (b, a) in pairs {
            let place = |q: &Q, p| place_of(q, p).map(|p| self.place_words(q, &p));
            let missing = || text!("rework-place-missing");
            let (action, words) = match (b, a) {
                (Some(b), Some(a)) => (ReworkAction::MoveDevice, self.went(b, a)),
                (Some(b), None) => {
                    let Some(from) = place(self.base, b) else { continue };
                    if self.has_use(self.now, d, self.base, b) {
                        let waits = self.unplaced(d).next().is_some();
                        let words = waits.then(|| vec![words::from_to(from, missing())]);
                        (ReworkAction::MoveDevice, words)
                    } else {
                        let words = text!("rework-piece-stood", piece_name(self.base, b), from);
                        (ReworkAction::ChangeParts, Some(vec![words]))
                    }
                }
                (None, Some(a)) => {
                    let Some(to) = place(self.now, a) else { continue };
                    if !self.has_use(self.base, d, self.now, a) {
                        let words = text!("rework-piece-goes", piece_name(self.now, a), to);
                        (ReworkAction::ChangeParts, Some(vec![words]))
                    } else {
                        let anew = self.placements.get(&a) == Some(&Stand::Anew);
                        let words = anew.then(|| vec![words::from_to(missing(), to)]);
                        (ReworkAction::MoveDevice, words)
                    }
                }
                (None, None) => continue,
            };
            let Some(mut words) = words else { continue };
            if several
                && action == ReworkAction::MoveDevice
                && let Some(first) = words.first_mut()
                && let Some(name) = a.map(|a| (self.now, a)).or(b.map(|b| (self.base, b)))
            {
                *first = text!("rework-piece", piece_name(name.0, name.1), first.clone());
            }
            out.push(Piece {
                action,
                from: b,
                to: a,
                words,
            });
        }
        out
    }

    /// Whether the device `d` of the state `q` has the part use that the placement `p` of the state `of` stands for: its
    /// place or its own part, or the added part of that number.
    fn has_use(&self, q: &Q, d: Id<Device>, of: &Q, p: Id<Placement>) -> bool {
        let added = of.table::<Placement>().get(p).and_then(|x| x.added);
        let Some(device) = q.devices().get(d) else {
            return false;
        };
        added.is_none() || device.parts.iter().any(|u| u.added == added)
    }

    /// The part uses of the device `d` of now that the layout gives no place.
    fn unplaced(&self, d: Id<Device>) -> impl Iterator<Item = UnplacedUse> + use<'a> {
        let now = self.now;
        (now.table::<LayoutSpace>().ids().collect::<Vec<_>>().into_iter())
            .flat_map(move |s| now.get::<Unplaced>(s).as_ref().clone())
            .filter(move |u| u.device == d)
    }

    /// The words of the move of a placement from `b` to `a`; `None` where it stands as it did, or slid along its rail.
    fn went(&self, b: Id<Placement>, a: Id<Placement>) -> Option<Vec<Text>> {
        let (was, is) = (spot(self.base, self.now, b)?, spot(self.now, self.now, a)?);
        let (from, to) = (place_of(self.base, b)?, place_of(self.now, a)?);
        let rail = |q: &Q, p| match q.table::<Placement>().get(p)?.carrier {
            CarrierRef::Carrier(c) => Some(c),
            _ => None,
        };
        let (rail_b, rail_a) = (rail(self.base, b), rail(self.now, a));
        let one_rail = rail_a.is_some_and(|c| self.carriers.get(&c).copied() == rail_b);
        let mut out = Vec::new();
        if one_rail {
            if self.passed.contains(&a)
                && let Some(assembly) = rail_a.and_then(|c| rail_assembly(self.now, c))
                && let Some(x) = (rail_b.map(|c| mounted_from(self.base, c, assembly.start)))
                    .and_then(|items| items.into_iter().find(|i| i.placement == b))
            {
                let (was_from, was_to) = if x.unknown { x.bare } else { (x.from, x.to) };
                out.push(words::along_rail(
                    self.now,
                    &to,
                    (was_from, was_to, x.unknown, x.strip),
                    &self.names(self.now),
                ));
            }
        } else if rail_b.is_none() && rail_a.is_none() && was.surface == is.surface {
            if let Some((kb, ka)) = self.kept_pair(b, a)
                && !meets(kb, ka)
            {
                out.push(words::across_face(
                    self.now,
                    &to,
                    centre(was.footprint),
                    &self.names(self.now),
                ));
            }
        } else {
            out.push(words::from_to(
                self.place_words(self.base, &from),
                self.place_words(self.now, &to),
            ));
        }
        if was.turn != is.turn && (one_rail || was.surface == is.surface) {
            out.push(words::turn((is.turn + 4 - was.turn) % 4, out.is_empty()));
        }
        (!out.is_empty()).then_some(out)
    }

    /// A place of a device of the state `q` in words.
    fn place_words(&self, q: &Q, place: &DevicePlace) -> Text {
        crate::text::device_place(q, place, &self.names(q))
    }

    /// What a thing on a face says whose part gives no holes; `None` for one on a rail, or whose part gives them.
    fn holes_unknown(&self, p: Id<Placement>) -> Option<Text> {
        let on_face = matches!(place_of(self.now, p)?, DevicePlace::Surface { .. });
        let part = self
            .now
            .get::<PlacementGeometry>(p)
            .as_ref()
            .as_ref()?
            .part
            .is_some();
        (on_face && part && placement_holes(self.now, p).is_empty()).then(|| text!("rework-holes-not-known"))
    }

    /// Where the terminal `t` of now stands in its strip: after which terminal, or first.
    pub(super) fn after(&self, t: Id<Device>) -> Text {
        let strip = (self.now.devices().get(t)).and_then(|x| Some(x.aspects.terminal.as_ref()?.strip));
        let Some(strip) = strip else { return Text::bare("") };
        let mut terminals = strip_terminals(self.now, strip);
        terminals.retain(|x| crate::is_fitted(self.now, x.id));
        let before = terminals
            .iter()
            .position(|x| x.id == t)
            .and_then(|i| terminals.get(i.checked_sub(1)?));
        match before {
            Some(x) => text!("rework-after", self.tag(self.now, x.id)),
            None => text!("rework-first-on", self.tag(self.now, strip)),
        }
    }

    /// Fills the row `action` of `d`, which goes in (Mount device, Add terminal, Add cable): where, then its parts.
    pub(super) fn goes_in(&self, action: ReworkAction, d: Id<Device>, item: &mut ReworkItem) {
        match action {
            ReworkAction::MountDevice => self.mount(d, item),
            ReworkAction::AddTerminal => (item.changes).push(ReworkChange::Layout(action, self.after(d))),
            ReworkAction::AddCable => {}
            _ => return,
        }
        let parts = super::parts_of_new(self.now, d).map(|t| ReworkChange::Layout(action, t));
        item.changes.extend(parts);
    }

    /// Fills the row of the device `d` that goes in: its places in the layout, else what it sits on or in, where it is
    /// fitted outside the cabinet, that its place is missing, or, where no cabinet is drawn, its location and the page
    /// that shows it; and what its part does not say.
    pub(super) fn mount(&self, d: Id<Device>, item: &mut ReworkItem) {
        let q = self.now;
        let mut say = |t: Text| {
            item.changes
                .push(ReworkChange::Layout(ReworkAction::MountDevice, t))
        };
        let is_strip = q.devices().get(d).is_some_and(|x| x.aspects.strip.is_some());
        let places = device_places(q, d);
        if places.is_empty() {
            if let Some(seat) = moved::seat_words(self, q, d) {
                item.changes.push(ReworkChange::Seat(None, Some(seat)));
            } else if let Some(t) = stands_in(q, d, &self.names(q)) {
                say(t);
            } else if q.get::<crate::layout::Mountable>(d).is_mountable() {
                say(text!("rework-place-missing"));
            } else if let Some(page) = crate::valve_cells::main_place(q, d).or_else(|| {
                is_strip
                    .then(|| {
                        strip_terminals(q, d)
                            .into_iter()
                            .filter(|t| crate::is_fitted(q, t.id))
                            .find_map(|t| crate::valve_cells::main_place(q, t.id))
                    })
                    .flatten()
            }) {
                let location = crate::fluid_rows::location_text(q, d);
                say(if location.is_empty() {
                    text!("rework-see-page", page)
                } else {
                    text!("rework-in-see-page", location, page)
                });
            } else if is_strip {
                say(text!("rework-place-missing"));
            }
        } else {
            let unknown = q
                .idx()
                .placements_of_device(d)
                .find_map(|p| self.holes_unknown(p));
            unknown.into_iter().for_each(&mut say);
            // Another part of it that has a place of its own, and none yet.
            for part in self.unplaced(d).filter_map(|u| u.part) {
                let Some(device) = q.devices().get(d) else {
                    continue;
                };
                let name = crate::layout::use_name(q, device, &part.part, part.added);
                say(text!("rework-piece", name, text!("rework-place-missing")));
            }
        }
        if crate::lacks_part(q, d) {
            item.changes.push(ReworkChange::Layout(
                ReworkAction::MountDevice,
                text!("rework-part-not-chosen"),
            ));
        }
        item.places = places;
    }

    /// How far the end of a thing on the device `d` went with it, at the place of its function `f` where the device has
    /// several (a main switch and its door handle): as far as that place went on its face, however it got there. `None`
    /// where it stands as it did.
    fn shift(&self, d: Id<Device>, f: Option<Id<Function>>) -> Option<Shift> {
        if self.elsewhere.contains(&d) {
            return Some(Shift::Moved);
        }
        if !self.kept.contains(&d) {
            return None;
        }
        let at = |q: &Q| self.place(q, d, f).and_then(|p| Some((p, spot(q, self.now, p)?)));
        match (at(self.base), at(self.now)) {
            (Some((pb, b)), Some((pa, a))) if b.surface == a.surface && b.turn == a.turn => {
                let (kb, ka) = self.kept_pair(pb, pa)?;
                let (x, y) = (ka.0 - kb.0, ka.1 - kb.1);
                (!meets((x, y), (0, 0))).then_some(Shift::By(x, y))
            }
            (Some(_), _) => Some(Shift::Moved),
            (None, Some((a, _))) => (self.placements.get(&a) == Some(&Stand::Anew)).then_some(Shift::Moved),
            (None, None) => None,
        }
    }

    /// The placement of the device `d` in the state `q` that carries its function `f`, else the device's own.
    fn place(&self, q: &Q, d: Id<Device>, f: Option<Id<Function>>) -> Option<Id<Placement>> {
        let own = |p: &Id<Placement>| q.table::<Placement>().get(*p).is_some_and(|x| x.device == d);
        f.and_then(|f| placement_of_function(q, f))
            .filter(own)
            .or_else(|| device_placement(q, q.devices().get(d)?))
    }

    /// What carries the device `d` of now, which the layout gives no place of its own: the strip a terminal stands on, the
    /// device it sits on, or the one it belongs to.
    fn carried_by(&self, d: Id<Device>) -> Option<Id<Device>> {
        if self.now.idx().placements_of_device(d).next().is_some() {
            return None;
        }
        moved::seat(self.now, d)
            .map(|(on, _)| on)
            .or_else(|| self.now.devices().get(d)?.parent)
    }

    /// What a cut piece has to spare at one place: the workshop's Reserve per end of the release it was cut with, and no
    /// less than a move that counts ([`MEET`]).
    pub(super) fn spare(&self) -> i128 {
        i128::from(crate::layout::reserve(self.base).0).max(MEET)
    }

    /// Whether the points of a thing went apart by more in all than both its ends spare together, though none of them
    /// went that far (doc 13-rework-cabinet §3.5.9, rule 2). `ends` come in pairs, of a cable one for each core.
    pub(super) fn adds_up(&self, ends: &[End], way: Option<&CommittedRoute>) -> bool {
        (ends.chunks(2)).any(|pair| self.apart(pair, way).is_some_and(|by| by > 2 * self.spare()))
    }

    /// What the moves of neighbouring points between two ends differ by, added up over X and Y: nothing where all went the
    /// same way. A duct holds a point across its line only, and beyond its end along it too. `None` where no distance can
    /// be taken.
    fn apart(&self, ends: &[End], way: Option<&CommittedRoute>) -> Option<i128> {
        let [a, b] = ends else { return None };
        let went = |e: &End| match self.shifted(e) {
            None => Some((0, 0)),
            Some((_, Shift::By(x, y))) => Some((x, y)),
            Some((_, Shift::Moved)) => None,
        };
        let mut at = [went(a)?, went(b)?];
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        if let Some(way) = way {
            if a.function == Some(way.ends[1].cp.0) || b.function == Some(way.ends[0].cp.0) {
                at.reverse();
            }
            for (i, step) in way.way.iter().enumerate() {
                match step {
                    WayStep::Duct(d) => {
                        for (off, along_x) in self.held(d) {
                            let (x, y) = off?;
                            xs.extend((!along_x || x != 0).then_some(-x));
                            ys.extend((along_x || y != 0).then_some(-y));
                        }
                    }
                    // The wire runs on from the hinge along the door: the end in it goes as the hinge and the door do.
                    WayStep::Door(door) => {
                        let plate = crate::layout::way_surface(self.base, &way.ends, &way.way)?;
                        let [was, is] = [self.base, self.now].map(|q| door_crossing(q, plate, *door));
                        let ([e0, h0, y0], [e1, h1, y1]) = was.zip(is)?;
                        xs.push(e1 - e0);
                        let end = &mut at[usize::from(i > 0)];
                        *end = (end.0 + (e1 - e0) - (h1 - h0), end.1 + y1 - y0);
                    }
                    WayStep::Unknown(_) => {}
                }
            }
        }
        let [a, b] = at;
        let sum = |first: i128, between: Vec<i128>, last: i128| -> i128 {
            let all: Vec<i128> = (std::iter::once(first).chain(between).chain([last])).collect();
            all.windows(2).map(|w| (w[1] - w[0]).abs()).sum()
        };
        Some(sum(a.0, xs, b.0) + sum(a.1, ys, b.1))
    }

    /// Those of `ends` that went further than `least`, each with the device that did. None where every end stands on one
    /// device, at one place of it, which takes them all along.
    pub(super) fn stretched(&self, ends: &[End], least: i128) -> Vec<(usize, Id<Device>)> {
        if self.goes_along(ends) {
            return Vec::new();
        }
        (ends.iter().enumerate())
            .filter_map(|(i, e)| {
                let (at, shift) = self.shifted(e)?;
                let far = match shift {
                    Shift::Moved => true,
                    Shift::By(x, y) => far((x, y), least),
                };
                far.then_some((i, at))
            })
            .collect()
    }

    /// Whether every one of `ends` stands on one device, at one place of it, which takes them all along.
    fn goes_along(&self, ends: &[End]) -> bool {
        let stands: Option<Vec<_>> = ends.iter().map(|e| self.stands_on(e)).collect();
        stands.is_some_and(|stands| {
            let along = || stands.iter().map(|(_, s)| *s);
            stands.windows(2).all(|w| w[0].0 == w[1].0)
                && along().max().unwrap_or(0) - along().min().unwrap_or(0) <= self.spare()
        })
    }

    /// What held a point of the way `way` of the release that went further than `least`, a duct or the hinge of a door:
    /// the points of every step are asked, never whether the duct or the door is the record it was. Without a way nothing
    /// is known.
    pub(super) fn carried(&self, way: Option<&CommittedRoute>, least: i128) -> Vec<ReworkReason> {
        let Some(way) = way else { return Vec::new() };
        let plate = crate::layout::way_surface(self.base, &way.ends, &way.way);
        (way.way.iter())
            .filter_map(|step| match step {
                WayStep::Duct(d) => (self.held(d).into_iter())
                    .any(|(off, _)| off.is_none_or(|by| far(by, least)))
                    .then(|| self.carrier_fate(d.carrier)),
                WayStep::Door(door) => self.door_fate(plate?, *door, least),
                WayStep::Unknown(_) => None,
            })
            .map(|(name, fate)| ReworkReason::Carrier(name, fate))
            .collect()
    }

    /// How far each point of the stretch `d` of the release lies from the nearest duct of now on its face that runs the
    /// way the stretch ran there, whichever duct it is, and whether that is along X; `None` where none does.
    fn held(&self, d: &DuctStretch) -> Vec<(Option<(i128, i128)>, bool)> {
        let face = self.base.table::<Carrier>().get(d.carrier).map(|c| c.surface);
        let Some((line, face)) = DuctLine::of(self.base, d.carrier).zip(face) else {
            return Vec::new();
        };
        let ducts = self.now.get::<DuctGraph>(face);
        (line.held(i128::from(d.from.0), i128::from(d.to.0)).into_iter())
            .map(|(p, along_x)| (ducts.off(p, along_x), along_x))
            .collect()
    }

    /// The name of the duct `b` of the release that a point of a way has left, and what became of it: the word is that of
    /// the duct's own row.
    fn carrier_fate(&self, b: Id<Carrier>) -> (Text, CarrierFate) {
        let kept = self.carriers.iter().find(|(_, was)| **was == b).map(|(a, _)| *a);
        let fate = match kept.map(|a| self.carrier_changes(b, a)) {
            None => CarrierFate::Removed,
            Some(Some((ReworkAction::ReplaceCarrier, _))) => CarrierFate::Replaced,
            Some(_) => CarrierFate::Moved,
        };
        let name = kept
            .and_then(|a| crate::text::carrier_on_page(self.now, a))
            .or_else(|| crate::text::carrier_on_page(self.base, b));
        (name.unwrap_or_else(|| Text::bare("\u{2014}")), fate)
    }

    /// What became of the door `door` of the release, or of its hinge, where a way crossed it from `plate` and the
    /// crossing went further than `least`: the plate's edge, or the door's edge and height.
    fn door_fate(
        &self,
        plate: Id<MountingSurface>,
        door: Id<MountingSurface>,
        least: i128,
    ) -> Option<(Text, CarrierFate)> {
        if self.now.table::<MountingSurface>().get(door).is_none() {
            return Some((
                crate::text::surface_on_page(self.base, door),
                CarrierFate::Removed,
            ));
        }
        let [edge, hinge, height] = door_crossing(self.base, plate, door)?;
        let holds = door_crossing(self.now, plate, door)
            .is_some_and(|[e, h, y]| !far((e - edge, 0), least) && !far((h - hinge, y - height), least));
        if holds {
            return None;
        }
        // Another enclosure or plate in its place is what the fitter knows it by.
        let new = [door, plate]
            .into_iter()
            .find(|s| metal(self.base, self.now, *s) == Metal::New);
        Some(match new.and_then(|s| bearer(self.now, s)) {
            Some(d) => (Text::bare(self.tag(self.now, d)), CarrierFate::Replaced),
            None => {
                let hinge = text!("rework-reason-hinge", crate::text::surface_words(self.now, door));
                (hinge, CarrierFate::Moved)
            }
        })
    }

    /// The device that carries the end `e` ([`Cabinet::carried_by`]) with the place of it, and how far the end went along
    /// it: a terminal along its strip. `None` where the end's device or what carries it went elsewhere on it.
    fn stands_on(&self, e: &End) -> Option<(OnPlace, i128)> {
        let d = e.device?;
        let (mut at, mut along) = (d, 0);
        let mut seen = BTreeSet::new();
        while let Some(on) = self.carried_by(at).filter(|_| seen.insert(at)) {
            let terminal = self.now.devices().get(at)?.aspects.terminal.is_some();
            if terminal {
                along += self.along_strip(at, on)?;
            } else if self.shift(at, None).is_some() {
                return None;
            }
            at = on;
        }
        let f = e.function.filter(|_| at == d);
        Some(((at, self.place(self.now, at, f)), along))
    }

    /// The kept device at which the end `e` stands elsewhere, and how far: its own, else what carries it
    /// ([`Cabinet::carried_by`]). `None` where it stands as it did.
    fn shifted(&self, e: &End) -> Option<(Id<Device>, Shift)> {
        let mut at = e.device?;
        let mut function = e.function;
        let mut seen = BTreeSet::new();
        while seen.insert(at) {
            if let Some(s) = self.shift(at, function.take()) {
                return Some((at, s));
            }
            let on = self.carried_by(at)?;
            // The terminals of a strip go aside for others that went in or came out before them.
            if self.now.devices().get(at)?.aspects.terminal.is_some()
                && let Some(along) = self.along_strip(at, on)
                && self.shift(on, None) != Some(Shift::Moved)
            {
                let named = if along.abs() > MEET { at } else { on };
                match self.with_strip(on, along) {
                    Some((x, y)) => {
                        return (!meets((x, y), (0, 0))).then_some((named, Shift::By(x, y)));
                    }
                    None if named == at => return Some((at, Shift::By(along, 0))),
                    None => {}
                }
            }
            at = on;
        }
        None
    }

    /// How far a terminal that went `along` its strip lies from where it lay on the face: the strip's kept start plus
    /// its way along the strip, the way the strip is turned. `None` for a strip without a place in both states.
    fn with_strip(&self, strip: Id<Device>, along: i128) -> Option<(i128, i128)> {
        let (pb, pa) = (
            self.place(self.base, strip, None)?,
            self.place(self.now, strip, None)?,
        );
        let (kb, ka) = self.kept_pair(pb, pa)?;
        let turn = self.now.get::<PlacementGeometry>(pa).as_ref().as_ref()?.turn;
        let (dx, dy) = turn.rotate((along, 0));
        Some((ka.0 - kb.0 + dx, ka.1 - kb.1 + dy))
    }

    /// How far a kept terminal went along its strip.
    fn along_strip(&self, t: Id<Device>, strip: Id<Device>) -> Option<i128> {
        let at = |q: &Q| {
            q.get::<StripLayout>(strip)
                .iter()
                .find(|i| i.kind == StripItemKind::Terminal(t))
                .map(|i| i.s)
        };
        Some(at(self.now)? - at(self.base)?)
    }

    /// The rows of the holes, the rails and the ducts, and the places of the holes of each Make holes row, in their order.
    pub(super) fn work(&self) -> (Vec<ReworkItem>, Vec<Drilled>) {
        let (mut out, mut drilled) = (Vec::new(), Vec::new());
        for surface in faces(self.now) {
            self.holes(surface, &mut out, &mut drilled);
        }
        for surface in faces(self.now) {
            self.carriers(surface, &mut out);
        }
        for s in &self.slides {
            let subject = ReworkSubject::Carrier(s.rail);
            let t = words::slide(self.now, s.rail, s.by, &s.items, &self.names(self.now));
            out.extend(t.map(|t| row(ReworkAction::Slide, subject, vec![t])));
        }
        for surface in faces(self.base) {
            self.gone_carriers(surface, &mut out);
            self.open_holes(surface, &mut out);
        }
        (out, drilled)
    }

    /// The holes to make in the face `surface` of now, one row per thing: a hole of a thing that is new or stands
    /// elsewhere, of a changed choice, or by hand, where the metal has none.
    fn holes(&self, surface: Id<MountingSurface>, out: &mut Vec<ReworkItem>, drilled: &mut Vec<Drilled>) {
        let features = self.now.get::<SurfaceFeatures>(surface);
        let metal = metal(self.base, self.now, surface);
        if metal == Metal::New {
            if !features.is_empty() {
                let t = words::every_hole(self.now, surface);
                out.push(row(
                    ReworkAction::MakeHoles,
                    ReworkSubject::Face(surface),
                    vec![t],
                ));
                drilled.push(Vec::new());
            }
            return;
        }
        let there: Vec<Feature> = if metal == Metal::Known {
            self.base.get::<SurfaceFeatures>(surface).to_vec()
        } else {
            Vec::new()
        };
        let mut things: Vec<(ReworkSubject, Vec<HoleGroup>)> = Vec::new();
        for f in features.iter() {
            let at_place: Vec<&Feature> = there.iter().filter(|h| meet(h.at, f.at)).collect();
            if at_place.iter().any(|h| h.hole == f.hole || h.made == f.made) {
                continue;
            }
            let Some(owner) = f.owners.iter().find(|o| self.needs(o, metal)) else {
                continue;
            };
            let Some(subject) = subject(self.now, owner) else {
                continue;
            };
            let was = at_place.first().map(|h| h.made.clone());
            let groups = match things.iter().position(|(s, _)| *s == subject) {
                Some(i) => &mut things[i].1,
                None => {
                    things.push((subject, Vec::new()));
                    let last = things.len() - 1;
                    &mut things[last].1
                }
            };
            match groups.iter_mut().find(|g| g.was == was && g.made == f.made) {
                Some(g) => g.holes.push((f.no, f.at)),
                None => groups.push(HoleGroup {
                    was,
                    made: f.made.clone(),
                    holes: vec![(f.no, f.at)],
                }),
            }
        }
        for (subject, groups) in things {
            let t = words::holes(self.now, surface, &groups);
            let mut item = row(ReworkAction::MakeHoles, subject, vec![t]);
            // Nobody drills a smaller hole into a larger one.
            let larger = |g: &&HoleGroup| {
                let across = |m: &Made| m.extent().0.min(m.extent().1);
                g.was.as_ref().is_some_and(|w| across(w) > across(&g.made))
            };
            if let Some(g) = groups.iter().find(larger) {
                let thread = matches!(g.made, Made::Tap { .. });
                item.reasons.push(ReworkReason::LargerHole(thread));
            }
            out.push(item);
            let at = groups.iter().flat_map(|g| &g.holes);
            drilled.push(at.map(|(_, at)| (surface, *at)).collect());
        }
    }

    /// Whether the owner of a hole of now, in the metal `metal`, asks for the hole to be made.
    fn needs(&self, owner: &Owner, metal: Metal) -> bool {
        match *owner {
            Owner::Placement { p, index } => match self.placements.get(&p) {
                Some(Stand::Anew) => true,
                Some(Stand::Kept(b)) => {
                    self.placement_choice(self.base, *b, index) != self.placement_choice(self.now, p, index)
                }
                Some(Stand::Unknown) | None => false,
            },
            Owner::Carrier { c, index } => match self.carrier_stand(c, metal) {
                Stand::Anew => true,
                Stand::Kept(b) => carrier_choice(self.base, b, index) != carrier_choice(self.now, c, index),
                Stand::Unknown => false,
            },
            Owner::ByHand { feature } => {
                let table = self.now.table::<SurfaceFeature>();
                let Some(f) = table.get(feature) else { return false };
                // The hole of a cable that the release did not fit was not made.
                let new = |cable: Option<Id<Device>>| cable.is_some_and(|d| !crate::is_fitted(self.base, d));
                match self.base.table::<SurfaceFeature>().get(feature) {
                    Some(b) => {
                        new(b.cable) || b.surface != f.surface || !meet(b.at, f.at) || b.hole != f.hole
                    }
                    None => metal == Metal::Known || new(f.cable),
                }
            }
        }
    }

    fn placement_choice(&self, q: &Q, p: Id<Placement>, index: u16) -> (Option<Pt2>, bool) {
        let named = part_holes(q, p);
        let index = usize::from(index);
        q.table::<Placement>().get(p).map_or((None, false), |x| {
            chosen(choice_for(&x.hole_choices, index, named.get(index)))
        })
    }

    /// What became of the rail or duct `c` of now, on the metal `metal`.
    fn carrier_stand(&self, c: Id<Carrier>, metal: Metal) -> Stand<Id<Carrier>> {
        match self.carriers.get(&c) {
            Some(b) if self.carrier_changes(*b, c).is_some() => Stand::Anew,
            Some(b) => Stand::Kept(*b),
            None if metal == Metal::Unknown => Stand::Unknown,
            None => Stand::Anew,
        }
    }

    /// The rails and ducts of the face `surface` of now that go in, elsewhere, or are exchanged.
    fn carriers(&self, surface: Id<MountingSurface>, out: &mut Vec<ReworkItem>) {
        let metal = metal(self.base, self.now, surface);
        for (c, _) in carrier_labels(self.now, surface) {
            let row = |action, texts| row(action, ReworkSubject::Carrier(c), texts);
            match self.carriers.get(&c) {
                Some(b) => {
                    if let Some((action, texts)) = self.carrier_changes(*b, c) {
                        out.push(row(action, texts));
                    }
                }
                None if metal == Metal::Unknown => {}
                None => {
                    let texts = words::carrier(self.now, c, true).into_iter().collect();
                    out.push(row(ReworkAction::Mount, texts));
                }
            }
        }
    }

    /// Whether the kept rail or duct `b` → `a` is cut into the same pieces, whichever end its line starts at; two lengths
    /// the shop cuts alike are one piece.
    fn cut_alike(&self, b: Id<Carrier>, a: Id<Carrier>) -> bool {
        let pieces = |q: &Q, c| {
            let mut pieces = carrier_pieces(q, c);
            pieces.iter_mut().for_each(|p| p.sort_unstable());
            pieces
        };
        let cut = |l: i128| crate::cut_to(self.now, l);
        match (pieces(self.base, b), pieces(self.now, a)) {
            (Some(b), Some(a)) => {
                b.len() == a.len()
                    && (b.iter().zip(&a)).all(|(b, a)| same_length(Some(*b), Some(*a)) || cut(*b) == cut(*a))
            }
            (b, a) => b == a,
        }
    }

    /// What the kept rail or duct `b` → `a` asks of the fitter: another one in its place (its length, its part or its
    /// size differ), or to another place; `None` where it lies as it did.
    fn carrier_changes(&self, b: Id<Carrier>, a: Id<Carrier>) -> Option<(ReworkAction, Vec<Text>)> {
        let (cb, ca) = (
            self.base.table::<Carrier>().get(b)?.clone(),
            self.now.table::<Carrier>().get(a)?.clone(),
        );
        let part = |q: &Q, c: &Carrier| c.part.as_ref().and_then(|p| part_key(q, self.now, p));
        let size = |c: &Carrier| match &c.params {
            CarrierParams::Duct(d) => Some((d.width, d.height)),
            _ => None,
        };
        let (length_b, length_a) = (carrier_length(self.base, b), carrier_length(self.now, a));
        let recut = !self.cut_alike(b, a);
        let elsewhere = cb.surface != ca.surface
            || (!same_path(&cb.path, &ca.path)
                && (recut || !same_cut_place(&cb.path, &ca.path, length_b, length_a)));
        let (part_b, part_a) = (part(self.base, &cb), part(self.now, &ca));
        let mut texts = Vec::new();
        let other_part = part_b != part_a && part_b.is_some() && part_a.is_some();
        let other_size = size(&cb) != size(&ca);
        if recut {
            texts.push(words::cut(
                &crate::carrier_cuts(self.base, b),
                &crate::carrier_cuts(self.now, a),
            ));
        }
        if other_part {
            let name = |k: Option<PartKey>| k.map_or_else(|| "—".to_owned(), |k| k.0);
            texts.push(text!("rework-change-part", name(part_b), name(part_a)));
        }
        if other_size && let (Some(x), Some(y)) = (size(&cb), size(&ca)) {
            texts.push(words::duct_size(x, y));
        }
        let anew = recut || other_part || other_size;
        let holds = ca.kind == CarrierKind::Rail && self.now.idx().placements_by_carrier(a).next().is_some();
        if anew {
            if elsewhere {
                texts.extend(words::carrier(self.now, a, false));
            }
            if holds {
                texts.push(text!("rework-goes-over"));
            }
            return Some((ReworkAction::ReplaceCarrier, texts));
        }
        if !elsewhere {
            return None;
        }
        texts.extend(words::carrier_moved((self.base, b), (self.now, a)));
        if holds {
            texts.push(text!("rework-with-everything"));
        }
        Some((ReworkAction::MoveCarrier, texts))
    }

    /// The rails and ducts of the face `surface` of the release that come out. Those of a plate or an enclosure that is
    /// gone go with it.
    fn gone_carriers(&self, surface: Id<MountingSurface>, out: &mut Vec<ReworkItem>) {
        if bearer(self.base, surface).is_some_and(|d| !crate::is_fitted(self.now, d)) {
            return;
        }
        let kept: BTreeSet<_> = self.carriers.values().copied().collect();
        let labels = carrier_labels(self.base, surface);
        for c in labels.into_iter().map(|(c, _)| c).filter(|c| !kept.contains(c)) {
            let texts = words::carrier(self.base, c, false).into_iter().collect();
            out.push(row(ReworkAction::TakeOut, ReworkSubject::Carrier(c), texts));
        }
    }

    /// The holes of the face `surface` of the release that nothing needs now, where an open hole lets in dust and water:
    /// in a door and in a wall, never in a plate. A thing that keeps its place keeps its holes, whatever its part or the
    /// workshop says of them now.
    fn open_holes(&self, surface: Id<MountingSurface>, out: &mut Vec<ReworkItem>) {
        let kind = self
            .now
            .table::<MountingSurface>()
            .get(surface)
            .map(|s| s.kind.clone());
        if !kind.is_some_and(|k| !matches!(k, SurfaceKind::Plate | SurfaceKind::Unknown(_)))
            || metal(self.base, self.now, surface) != Metal::Known
        {
            return;
        }
        let kept = self.kept_owners();
        let now = self.now.get::<SurfaceFeatures>(surface);
        for f in self.base.get::<SurfaceFeatures>(surface).iter() {
            if now.iter().any(|n| meet(n.at, f.at)) || f.owners.iter().any(|o| self.keeps(o, &kept)) {
                continue;
            }
            let Some(subject) = f.owners.first().and_then(|o| subject(self.base, o)) else {
                continue;
            };
            let t = words::close_hole(self.base, surface, f);
            out.push(row(ReworkAction::CloseHole, subject, vec![t]));
        }
    }

    /// The placements and carriers of the release that keep their place, each with its record of now.
    fn kept_owners(&self) -> KeptOwners {
        let placements = (self.placements.iter())
            .filter_map(|(a, s)| match s {
                Stand::Kept(b) => Some((*b, *a)),
                _ => None,
            })
            .collect();
        let carriers = (self.carriers.iter())
            .filter(|(a, b)| self.carrier_changes(**b, **a).is_none())
            .map(|(a, b)| (*b, *a))
            .collect();
        (placements, carriers)
    }

    /// Whether an owner of a hole of the release keeps its place and its choice of that hole.
    fn keeps(&self, owner: &Owner, (placements, carriers): &KeptOwners) -> bool {
        match *owner {
            Owner::Placement { p, index } => placements.get(&p).is_some_and(|a| {
                self.placement_choice(self.base, p, index) == self.placement_choice(self.now, *a, index)
            }),
            Owner::Carrier { c, index } => carriers
                .get(&c)
                .is_some_and(|a| carrier_choice(self.base, c, index) == carrier_choice(self.now, *a, index)),
            Owner::ByHand { .. } => false,
        }
    }

    /// Adds to each row of `items`, in the order they are worked, that puts a thing or makes a hole where one of the
    /// release still stands what must come off first: a thing whose own row, below, takes it out or puts it elsewhere.
    /// `drilled` are the places of the holes of each Make holes row, in their order.
    pub(super) fn wait(&self, items: &mut [ReworkItem], drilled: &[Drilled]) {
        let (mut slides, mut drilled) = (self.slides.iter(), drilled.iter());
        let goings: Vec<Going> = (items.iter())
            .map(|i| self.going(i, &mut slides, &mut drilled))
            .collect();
        let mut done = vec![false; items.len()];
        for (i, going) in goings.iter().enumerate() {
            let mut there: Vec<(usize, &Leaves)> = Vec::new();
            for (j, other) in goings.iter().enumerate().filter(|(j, _)| *j != i && !done[*j]) {
                there.extend((other.leaves.iter()).filter(|l| going.meets(l)).map(|l| (j, l)));
            }
            // What stands on a rail comes off before the rail does, and a device goes on the rail that goes where the
            // old one lay: the rail's row says that.
            let rails: Vec<Id<Carrier>> = there.iter().filter_map(|(_, l)| l.carrier).collect();
            there.retain(|(_, l)| {
                !(l.on.is_some_and(|r| rails.contains(&r)) || (l.carrier.is_some() && going.on_rail))
            });
            done[i] = there.is_empty();
            let reasons = there.into_iter().map(|(j, l)| {
                if items[j].action.step() == items[i].action.step() {
                    ReworkReason::StillThere(l.name.clone())
                } else {
                    ReworkReason::Waits(l.name.clone())
                }
            });
            let reasons: Vec<ReworkReason> = reasons.collect();
            items[i].reasons.extend(reasons);
        }
    }

    /// What the row `item` takes from its place and where it puts a thing or makes a hole. `slides` and `drilled` give
    /// those of the rows of their actions, in their order.
    fn going<'s>(
        &self,
        item: &ReworkItem,
        slides: &mut impl Iterator<Item = &'s Slide>,
        drilled: &mut impl Iterator<Item = &'s Drilled>,
    ) -> Going {
        use ReworkAction as A;
        let device = match &item.subject {
            ReworkSubject::Device(d) => Some(*d),
            ReworkSubject::Label(_, t) => t.device(),
            _ => None,
        };
        let carrier = match &item.subject {
            ReworkSubject::Carrier(c) => Some(*c),
            _ => None,
        };
        let mut out = Going::default();
        let every = |q: &Q, d| q.idx().placements_of_device(d).collect::<Vec<_>>();
        match (item.action, device, carrier) {
            (A::MakeHoles, ..) => out.holes = drilled.next().cloned().unwrap_or_default(),
            (A::Slide, ..) => {
                for m in slides.next().iter().flat_map(|s| &s.items) {
                    out.takes(self, self.placed.get(&m.placement).copied(), Some(m.device));
                    out.puts(self, m.placement);
                }
            }
            (A::MountDevice, Some(d), _) => every(self.now, d).into_iter().for_each(|p| out.puts(self, p)),
            (A::RemoveDevice, Some(d), _) => {
                (every(self.base, d).into_iter()).for_each(|p| out.takes(self, Some(p), None))
            }
            (A::ReplaceDevice, Some(d), _) => {
                (every(self.base, d).into_iter()).for_each(|p| out.takes(self, Some(p), Some(d)));
                every(self.now, d).into_iter().for_each(|p| out.puts(self, p));
            }
            (A::MoveDevice | A::ChangeParts, Some(d), _) => {
                for piece in self.pieces(d) {
                    out.takes(self, piece.from, Some(d));
                    piece.to.into_iter().for_each(|p| out.puts(self, p));
                }
            }
            (A::TakeOut, _, Some(c)) => out.lifts(self, c, None),
            (A::Mount, _, Some(c)) => out.to = outlines(self.now, c),
            (A::MoveCarrier | A::ReplaceCarrier, _, Some(c)) => {
                if let Some(b) = self.carriers.get(&c) {
                    out.lifts(self, *b, Some(c));
                }
                out.to = outlines(self.now, c);
            }
            _ => {}
        }
        out
    }
}

impl Going {
    /// The row takes the placement `p` of the release from its place, of the device `now` of today, else one that is gone.
    fn takes(&mut self, cabinet: &Cabinet<'_>, p: Option<Id<Placement>>, now: Option<Id<Device>>) {
        let base = cabinet.base;
        let Some(p) = p else { return };
        let (Some(spot), Some(row)) = (spot(base, cabinet.now, p), base.table::<Placement>().get(p)) else {
            return;
        };
        let name = now.map_or_else(|| cabinet.tag(base, row.device), |d| cabinet.tag(cabinet.now, d));
        self.leaves.push(Leaves {
            name: Text::bare(name),
            at: vec![(spot.surface, spot.footprint)],
            on: match row.carrier {
                CarrierRef::Carrier(c) => Some(c),
                _ => None,
            },
            carrier: None,
        });
    }

    /// The row puts the placement `p` of now where it goes.
    fn puts(&mut self, cabinet: &Cabinet<'_>, p: Id<Placement>) {
        self.to
            .extend(spot(cabinet.now, cabinet.now, p).map(|s| (s.surface, s.footprint)));
        self.on_rail |= matches!(place_of(cabinet.now, p), Some(DevicePlace::Rail { .. }));
    }

    /// The row takes the rail or duct `b` of the release from its place, with everything on it that goes along: `now` as
    /// it is today, else one that is gone.
    fn lifts(&mut self, cabinet: &Cabinet<'_>, b: Id<Carrier>, now: Option<Id<Carrier>>) {
        let label = now.map_or_else(
            || carrier_label(cabinet.base, b),
            |c| carrier_label(cabinet.now, c),
        );
        let mut at = outlines(cabinet.base, b);
        if let Some(c) = now {
            let along = (cabinet.now.idx().placements_by_carrier(c))
                .filter_map(|p| cabinet.placed.get(&p))
                .filter_map(|p| spot(cabinet.base, cabinet.now, *p));
            at.extend(along.map(|s| (s.surface, s.footprint)));
        }
        self.leaves.push(Leaves {
            name: label.map_or_else(|| Text::bare("\u{2014}"), crate::text::carrier_label),
            at,
            on: None,
            carrier: Some(b),
        });
    }

    /// Whether the thing `l` of the release stands where the row puts a thing or makes a hole.
    fn meets(&self, l: &Leaves) -> bool {
        l.at.iter().any(|(s, r)| {
            self.to.iter().any(|(t, x)| s == t && overlap(*r, *x))
                || self.holes.iter().any(|(t, p)| s == t && covers(*r, *p))
        })
    }
}

/// Where the rail or duct `c` lies.
fn outlines(q: &Q, c: Id<Carrier>) -> Covered {
    let geom = q.get::<CarrierGeometry>(c);
    (geom.as_ref().iter())
        .flat_map(|g| g.outline.iter().map(|r| (g.surface, *r)))
        .collect()
}

/// What the part a placement stands for is called.
fn piece_name(q: &Q, p: Id<Placement>) -> Text {
    let row = q.table::<Placement>().get(p);
    let device = row.and_then(|x| q.devices().get(x.device));
    (row.zip(device))
        .and_then(|(row, device)| {
            let of = crate::layout::realisation(q, device, row);
            Some(crate::layout::use_name(q, device, &of.part?, of.added))
        })
        .unwrap_or_else(|| Text::bare("\u{2014}"))
}

/// A row of the cabinet's work, its texts one change each.
fn row(action: ReworkAction, subject: ReworkSubject, texts: Vec<Text>) -> ReworkItem {
    let changes = texts
        .into_iter()
        .map(|t| ReworkChange::Layout(action, t))
        .collect();
    ReworkItem::new(action, subject, changes)
}

/// What a row of a hole names under No.: the device, the rail or duct, the cable of a gland, else the hole itself.
fn subject(q: &Q, owner: &Owner) -> Option<ReworkSubject> {
    Some(match owner {
        Owner::Placement { p, .. } => ReworkSubject::Device(q.table::<Placement>().get(*p)?.device),
        Owner::Carrier { c, .. } => ReworkSubject::Carrier(*c),
        Owner::ByHand { feature } => match q.table::<SurfaceFeature>().get(*feature)?.cable {
            Some(cable) => ReworkSubject::Device(cable),
            None => ReworkSubject::Hole(*feature),
        },
    })
}

fn carrier_choice(q: &Q, c: Id<Carrier>, index: u16) -> (Option<Pt2>, bool) {
    q.table::<Carrier>().get(c).map_or((None, false), |x| {
        chosen(choice_for(&x.hole_choices, usize::from(index), None))
    })
}

/// Whether two straight pieces the shop cuts alike lie on one line and start at one end: the drawn length differs by less
/// than the shop cuts to.
fn same_cut_place(b: &[Pt2], a: &[Pt2], length_b: Option<i128>, length_a: Option<i128>) -> bool {
    !same_length(length_b, length_a)
        && b.len() == a.len()
        && match (b.first(), b.last(), a.first(), a.last()) {
            (Some(b0), Some(b1), Some(a0), Some(a1)) => {
                meet(*b0, *a0) || meet(*b1, *a1) || meet(*b0, *a1) || meet(*b1, *a0)
            }
            _ => false,
        }
}

/// Whether a point of a thing with a length that went by this vector went further than `least`: the one measure of every
/// point (doc 13-rework-cabinet §3.5.9, rule 2).
fn far((x, y): (i128, i128), least: i128) -> bool {
    x * x + y * y > least * least
}

/// Where a device stands that the layout does not place: a plate in its enclosure, an enclosure in its location, a
/// device outside every cabinet in its location or on the machine.
fn stands_in(q: &Q, d: Id<Device>, name: &crate::Naming) -> Option<Text> {
    let plate = q
        .table::<MountingSurface>()
        .iter()
        .find(|(_, s)| s.device == Some(d));
    if let Some((_, s)) = plate {
        let enclosure = q.table::<Enclosure>().get(s.enclosure)?.device;
        return Some(text!("rework-in", name(enclosure, None)));
    }
    let at = |node| text!("rework-in", crate::layout::location_text(q, node));
    if let Some((_, e)) = q.table::<Enclosure>().iter().find(|(_, e)| e.device == d) {
        return (q.table::<LayoutSpace>().get(e.space)).map(|s| at(s.location));
    }
    fitted_elsewhere(q, d).map(|e| match e {
        crate::layout::Elsewhere::In(node) => at(node),
        crate::layout::Elsewhere::OnMachine => text!("rework-on-machine"),
    })
}

/// A cabinet or a face of now that the release has no layout of, on which something stands that may have been there
/// already: the list says that it did not compare it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LeftOut {
    /// A cabinet the release's layout does not hold.
    Cabinet(Id<Enclosure>),
    /// A face of a cabinet the release's layout holds.
    Face(Id<MountingSurface>),
}

/// What the rework list between `base` and `now` leaves out because the release has no layout of it, in the order of the
/// layout pages.
pub fn left_out(base: &Q, now: &Q) -> Vec<LeftOut> {
    let mut out = Vec::new();
    for surface in faces(now) {
        if metal(base, now, surface) != Metal::Unknown {
            continue;
        }
        let Some(enclosure) = now.table::<MountingSurface>().get(surface).map(|s| s.enclosure) else {
            continue;
        };
        let placed = |d: Id<Device>| base.idx().placements_of_device(d).next().is_some();
        let stood = |p: Id<Placement>| {
            let device = now.table::<Placement>().get(p).map(|x| x.device);
            device.is_some_and(|d| base.devices().get(d).is_some() && !placed(d))
        };
        let of_carriers = |c: Id<Carrier>| {
            base.table::<Carrier>().get(c).is_none() || now.idx().placements_by_carrier(c).any(stood)
        };
        let by_hand = |f: Id<SurfaceFeature>| {
            let cable = now.table::<SurfaceFeature>().get(f).and_then(|x| x.cable);
            base.table::<SurfaceFeature>().get(f).is_none()
                && cable.is_none_or(|d| base.devices().get(d).is_some())
        };
        let idx = now.idx();
        let skipped = idx.carriers_of_surface(surface).any(of_carriers)
            || idx.placements_on_surface(surface).any(stood)
            || idx.features_of_surface(surface).any(by_hand);
        if !skipped {
            continue;
        }
        let left = if base.table::<Enclosure>().get(enclosure).is_none() {
            LeftOut::Cabinet(enclosure)
        } else {
            LeftOut::Face(surface)
        };
        if !out.contains(&left) && face_of(now, surface).is_some() {
            out.push(left);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::in_order;

    /// The longest order stays, of two as long the one of which more stands where it did.
    #[test]
    fn the_longest_order_stays() {
        let of = |places: &[(usize, bool)]| in_order(places);
        assert_eq!(of(&[(0, true), (1, true), (2, true)]), [true, true, true]);
        // One went from the end to the front.
        assert_eq!(
            of(&[(3, false), (0, false), (1, false), (2, false)]),
            [false, true, true, true]
        );
        // Two neighbours changed places, and the second kept its own.
        assert_eq!(of(&[(1, true), (0, false)]), [true, false]);
        assert_eq!(of(&[(1, false), (0, true)]), [false, true]);
        assert_eq!(of(&[]), Vec::<bool>::new());
    }
}
