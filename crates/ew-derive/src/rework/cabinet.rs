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
//! [`Cabinet::of`] pairs the two states once; [`Cabinet::moves`] says where a kept device or terminal goes,
//! [`Cabinet::shifted`] whether the wires at a device must be shown to reach, [`Cabinet::work`] gives the rows of the
//! holes, the rails and the ducts, and [`Cabinet::wait`] names what must come out first.

use std::collections::{BTreeMap, BTreeSet};

use ew_ids::Id;
use ew_l10n::Text;
use ew_schema::{
    Carrier, CarrierKind, CarrierParams, Device, DeviceState, Enclosure, HoleChoice, LayoutSpace,
    MountingSurface, Placement, SurfaceFeature, SurfaceKind,
};
use ew_units::{Pt2, Rect};

use super::words::{self, HoleGroup};
use super::{PartKey, ReworkAction, ReworkChange, ReworkItem, ReworkReason, ReworkSubject, moved, part_key};
use crate::Q;
use crate::layout::{
    CarrierGeometry, DevicePlace, Feature, MEET, Mounted, Owner, PlacementGeometry, StripItemKind,
    StripLayout, SurfaceFeatures, carrier_labels, carrier_length, carriers_in_order, choice_for,
    device_places, face_of, fitted_elsewhere, meets, mounted_from, part_holes, place_of, placement_holes,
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
}

/// How far a thing went between the two states: nothing for one that stands as it did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shift {
    /// Along its face by this vector, in nanometres.
    By(i128, i128),
    /// To another place on its rail or face, or turned: the row of the device names it.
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
    shifts: BTreeMap<Id<Device>, Shift>,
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

/// Whether `d` is there to be fitted in the state `q`.
fn fitted(q: &Q, d: Id<Device>) -> bool {
    q.devices()
        .get(d)
        .is_some_and(|x| x.state != DeviceState::NotFitted)
}

fn spot(q: &Q, now: &Q, p: Id<Placement>) -> Option<Spot> {
    let geom = q.get::<PlacementGeometry>(p);
    let g = geom.as_ref().as_ref()?;
    Some(Spot {
        surface: g.surface,
        footprint: g.footprint,
        turn: g.turn.k(),
        part: g.part.as_ref().and_then(|x| part_key(q, now, x)),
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

/// The placements of a kept device in both states: by record, else the same function and added part, else in order.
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
    take(&|_, _| true);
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
    pub(super) fn of(base: &'a Q, now: &'a Q) -> Cabinet<'a> {
        let mut out = Cabinet {
            base,
            now,
            placements: BTreeMap::new(),
            placed: BTreeMap::new(),
            carriers: pair_carriers(base, now),
            passed: BTreeSet::new(),
            passed_terminals: BTreeSet::new(),
            slides: Vec::new(),
            shifts: BTreeMap::new(),
        };
        for d in now.devices().ids() {
            out.pair_device(d);
        }
        out.pair_rails();
        out.pair_strips();
        for d in now.devices().ids() {
            out.shift(d);
        }
        out
    }

    /// The project as it is now.
    pub(super) fn now(&self) -> &'a Q {
        self.now
    }

    /// What became of every placement of `d`.
    fn pair_device(&mut self, d: Id<Device>) {
        let kept = self.base.devices().get(d).is_some();
        if !kept {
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

    /// Whether the placement `b` of the release stands in `a` where it stood, as the same part.
    fn stays(&self, b: Id<Placement>, a: Id<Placement>) -> bool {
        match (spot(self.base, self.now, b), spot(self.now, self.now, a)) {
            (Some(b), Some(a)) => {
                b.surface == a.surface
                    && b.turn == a.turn
                    && b.part == a.part
                    && step(b.footprint, a.footprint) <= MEET * MEET
            }
            (b, a) => b.is_none() && a.is_none(),
        }
    }

    /// The devices of each kept rail: which slid, and which passed a neighbour.
    fn pair_rails(&mut self) {
        for surface in faces(self.now) {
            for rail in carriers_in_order(self.now, surface) {
                let (Some(was), Some(is)) = (self.carriers.get(&rail), rail_assembly(self.now, rail)) else {
                    continue;
                };
                let was = mounted_from(self.base, *was, is.start);
                let kept: Vec<(usize, i128, Mounted)> = is
                    .items
                    .into_iter()
                    .filter_map(|i| {
                        let b = self.placed.get(&i.placement)?;
                        let k = was.iter().position(|w| w.placement == *b)?;
                        Some((k, i.from - was[k].from, i))
                    })
                    .collect();
                let order: Vec<_> = kept.iter().map(|(k, by, _)| (*k, by.abs() <= MEET)).collect();
                let mut run: Option<Slide> = None;
                for ((_, by, item), stays) in kept.into_iter().zip(in_order(&order)) {
                    if !stays {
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
                .filter_map(|t| Some((was.iter().position(|w| *w == t.id)?, t.id)))
                .collect();
            let order: Vec<_> = kept.iter().map(|(k, _)| (*k, false)).collect();
            let passed = kept.iter().zip(in_order(&order)).filter(|(_, stays)| !stays);
            self.passed_terminals.extend(passed.map(|((_, t), _)| *t));
        }
    }

    /// Where the kept device or terminal `d` goes: to another location, to another device or place on it
    /// ([`moved::moves`]), else to another place of the cabinet. A device whose location changed has that change alone.
    pub(super) fn moves(&self, d: Id<Device>) -> Vec<ReworkChange> {
        let mut out: Vec<ReworkChange> = moved::moves(self.base, self.now, d).collect();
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
        if !out.is_empty() || !fitted(self.base, d) || !fitted(self.now, d) {
            return out;
        }
        for (b, a) in pair_placements(self.base, self.now, d) {
            let went = match (b, a) {
                (Some(b), Some(a)) => self.went(b, a),
                // It stands nowhere now; a piece less of a device that still stands is its parts' change.
                (Some(b), None) if self.now.idx().placements_of_device(d).next().is_none() => {
                    let mountable = self.now.get::<crate::layout::Mountable>(d).is_mountable();
                    (place_of(self.base, b).filter(|_| mountable)).map(|p| {
                        vec![words::from_to(
                            crate::text::device_place(self.base, &p),
                            text!("rework-place-missing"),
                        )]
                    })
                }
                (None, Some(a)) if self.base.idx().placements_of_device(d).next().is_none() => {
                    let anew = self.placements.get(&a) == Some(&Stand::Anew);
                    (place_of(self.now, a).filter(|_| anew)).map(|p| {
                        vec![words::from_to(
                            text!("rework-place-missing"),
                            crate::text::device_place(self.now, &p),
                        )]
                    })
                }
                _ => None,
            };
            let Some(went) = went else { continue };
            out.extend(
                went.into_iter()
                    .map(|t| ReworkChange::Layout(ReworkAction::MoveDevice, t)),
            );
            out.extend(
                a.and_then(|a| self.holes_unknown(a))
                    .map(|t| ReworkChange::Layout(ReworkAction::MoveDevice, t)),
            );
        }
        out
    }

    /// The words of the move of a placement from `b` to `a`; `None` where it stands as it did, or slid along its rail.
    fn went(&self, b: Id<Placement>, a: Id<Placement>) -> Option<Vec<Text>> {
        let (was, is) = (spot(self.base, self.now, b)?, spot(self.now, self.now, a)?);
        let (from, to) = (place_of(self.base, b)?, place_of(self.now, a)?);
        let rail = |q: &Q, p| match q.table::<Placement>().get(p)?.carrier {
            ew_schema::CarrierRef::Carrier(c) => Some(c),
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
                out.push(words::along_rail(self.now, &to, (x.from, x.to)));
            }
        } else if rail_b.is_none() && rail_a.is_none() && was.surface == is.surface {
            // A part of another size on the same place is not moved: its placement says so.
            let at = |q: &Q, p| {
                q.table::<Placement>()
                    .get(p)
                    .map(|x| Pt2::new(x.pose.t[0], x.pose.t[1]))
            };
            let same_pose = matches!((at(self.base, b), at(self.now, a)), (Some(x), Some(y)) if meet(x, y));
            let (cb, ca) = (centre(was.footprint), centre(is.footprint));
            if !meets(cb, ca) && !(same_pose && was.part != is.part && was.turn == is.turn) {
                out.push(words::across_face(self.now, &to, cb));
            }
        } else {
            out.push(words::from_to(
                crate::text::device_place(self.base, &from),
                crate::text::device_place(self.now, &to),
            ));
        }
        if was.turn != is.turn && (one_rail || was.surface == is.surface) {
            out.push(words::turn((is.turn + 4 - was.turn) % 4, out.is_empty()));
        }
        (!out.is_empty()).then_some(out)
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
        let terminals = strip_terminals(self.now, strip);
        let before = terminals
            .iter()
            .position(|x| x.id == t)
            .and_then(|i| terminals.get(i.checked_sub(1)?));
        match before {
            Some(x) => text!("rework-after", crate::short_tag(self.now, x.id)),
            None => text!("rework-first-on", crate::short_tag(self.now, strip)),
        }
    }

    /// Fills the row of the device `d` that goes in: its places in the layout, else what it sits on or in, where it is
    /// fitted outside the cabinet, or that its place is missing; and what its part does not say.
    pub(super) fn mount(&self, d: Id<Device>, item: &mut ReworkItem) {
        let q = self.now;
        let mut say = |t: Text| {
            item.changes
                .push(ReworkChange::Layout(ReworkAction::MountDevice, t))
        };
        let places = device_places(q, d);
        if places.is_empty() {
            if let Some(seat) = moved::seat_words(q, d) {
                item.changes.push(ReworkChange::Seat(None, Some(seat)));
            } else if let Some(t) = stands_in(q, d) {
                say(t);
            } else if q.get::<crate::layout::Mountable>(d).is_mountable() {
                say(text!("rework-place-missing"));
            }
        } else {
            let unknown = q
                .idx()
                .placements_of_device(d)
                .find_map(|p| self.holes_unknown(p));
            unknown.into_iter().for_each(&mut say);
        }
        if crate::lacks_part(q, d) {
            item.changes.push(ReworkChange::Layout(
                ReworkAction::MountDevice,
                text!("rework-part-not-chosen"),
            ));
        }
        item.places = places;
    }

    /// How far each device went, for the wires at it ([`Cabinet::shifted`]).
    fn shift(&mut self, d: Id<Device>) {
        if self.base.devices().get(d).is_none() {
            return;
        }
        if !self.moves(d).is_empty() {
            self.shifts.insert(d, Shift::Moved);
            return;
        }
        let by = pair_placements(self.base, self.now, d)
            .into_iter()
            .find_map(|(b, a)| {
                let (b, a) = (spot(self.base, self.now, b?)?, spot(self.now, self.now, a?)?);
                if b.surface != a.surface {
                    return Some(Shift::Moved);
                }
                let (x, y) = displaced(b.footprint, a.footprint);
                (!meets((x, y), (0, 0))).then_some(Shift::By(x, y))
            });
        if let Some(by) = by {
            self.shifts.insert(d, by);
        }
    }

    /// The kept device at which the end of a wire on `d` stands elsewhere, and how far: `d` itself, else the strip a
    /// terminal stands on or the device it sits on or belongs to. `None` where it stands as it did.
    pub(super) fn shifted(&self, d: Id<Device>) -> Option<(Id<Device>, Shift)> {
        let mut at = d;
        let mut seen = BTreeSet::new();
        while seen.insert(at) {
            if let Some(s) = self.shifts.get(&at) {
                return Some((at, *s));
            }
            let device = self.now.devices().get(at)?;
            if let Some(t) = &device.aspects.terminal
                && let Some(by) = self.along_strip(at, t.strip)
            {
                return Some((at, by));
            }
            if self.now.idx().placements_of_device(at).next().is_some() {
                return None;
            }
            at = device
                .aspects
                .terminal
                .as_ref()
                .map(|t| t.strip)
                .or(device.parent)?;
        }
        None
    }

    /// How far a kept terminal went along its strip, which others that went in or came out before it push aside.
    fn along_strip(&self, t: Id<Device>, strip: Id<Device>) -> Option<Shift> {
        let at = |q: &Q| {
            q.get::<StripLayout>(strip)
                .iter()
                .find(|i| i.kind == StripItemKind::Terminal(t))
                .map(|i| i.s)
        };
        let by = (at(self.now)? - at(self.base)?).abs();
        let (x, y) = match self.shifts.get(&strip) {
            Some(Shift::Moved) => return None,
            Some(Shift::By(x, y)) => (x.abs(), y.abs()),
            None => (0, 0),
        };
        // The strip may run either way: at most both together.
        (by > MEET).then_some(Shift::By(x + by, y + by))
    }

    /// The rows of the holes, the rails and the ducts.
    pub(super) fn work(&self) -> Vec<ReworkItem> {
        let mut out = Vec::new();
        for surface in faces(self.now) {
            self.holes(surface, &mut out);
        }
        for surface in faces(self.now) {
            self.carriers(surface, &mut out);
        }
        for s in &self.slides {
            let subject = ReworkSubject::Carrier(s.rail);
            let t = words::slide(self.now, s.rail, s.by, &s.items);
            out.extend(t.map(|t| row(ReworkAction::Slide, subject, vec![t])));
        }
        for surface in faces(self.base) {
            self.gone_carriers(surface, &mut out);
            self.open_holes(surface, &mut out);
        }
        out
    }

    /// The holes to make in the face `surface` of now, one row per thing: a hole of a thing that is new or stands
    /// elsewhere, of a changed choice, or by hand, where the metal has none.
    fn holes(&self, surface: Id<MountingSurface>, out: &mut Vec<ReworkItem>) {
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
        out.extend(things.into_iter().map(|(subject, groups)| {
            let t = words::holes(self.now, surface, &groups);
            row(ReworkAction::MakeHoles, subject, vec![t])
        }));
    }

    /// Whether the owner of a hole of now, in the metal `metal`, asks for the hole to be made.
    fn needs(&self, owner: &Owner, metal: Metal) -> bool {
        match *owner {
            Owner::Placement { p, index } => {
                let device = self.now.table::<Placement>().get(p).map(|x| x.device);
                device.is_some_and(|d| fitted(self.now, d))
                    && match self.placements.get(&p) {
                        Some(Stand::Anew) => true,
                        Some(Stand::Kept(b)) => {
                            self.placement_choice(self.base, *b, index)
                                != self.placement_choice(self.now, p, index)
                        }
                        Some(Stand::Unknown) | None => false,
                    }
            }
            Owner::Carrier { c, index } => match self.carrier_stand(c, metal) {
                Stand::Anew => true,
                Stand::Kept(b) => carrier_choice(self.base, b, index) != carrier_choice(self.now, c, index),
                Stand::Unknown => false,
            },
            Owner::ByHand { feature } => {
                let table = self.now.table::<SurfaceFeature>();
                let Some(f) = table.get(feature) else { return false };
                match self.base.table::<SurfaceFeature>().get(feature) {
                    Some(b) => b.surface != f.surface || !meet(b.at, f.at) || b.hole != f.hole,
                    None => {
                        metal == Metal::Known || f.cable.is_some_and(|d| self.base.devices().get(d).is_none())
                    }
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
        // Two lengths the shop cuts alike are one piece.
        let cut = |l: Option<i128>| l.map(|l| crate::cut_to(self.now, l));
        let longer = !same_length(length_b, length_a) && cut(length_b) != cut(length_a);
        let elsewhere = cb.surface != ca.surface
            || (!same_path(&cb.path, &ca.path)
                && (longer || !same_cut_place(&cb.path, &ca.path, length_b, length_a)));
        let (part_b, part_a) = (part(self.base, &cb), part(self.now, &ca));
        let mut texts = Vec::new();
        let other_part = part_b != part_a && part_b.is_some() && part_a.is_some();
        let other_size = size(&cb) != size(&ca);
        if longer {
            texts.push(words::cut(
                length_b.map(|l| crate::cut_to(self.base, l)),
                cut(length_a),
            ));
        }
        if other_part {
            let name = |k: Option<PartKey>| k.map_or_else(|| "—".to_owned(), |k| k.0);
            texts.push(text!("rework-change-part", name(part_b), name(part_a)));
        }
        if other_size && let (Some(x), Some(y)) = (size(&cb), size(&ca)) {
            texts.push(words::duct_size(x, y));
        }
        let anew = longer || other_part || other_size;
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
        if bearer(self.base, surface).is_some_and(|d| !fitted(self.now, d)) {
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

    /// Adds to each row of `items` that puts a thing where one of the release stands that comes out in a later step what
    /// must come out first.
    pub(super) fn wait(&self, items: &mut [ReworkItem]) {
        let device_of = |i: &ReworkItem| match &i.subject {
            ReworkSubject::Device(d) => Some(*d),
            ReworkSubject::Label(_, t) => t.device(),
            _ => None,
        };
        let footprints = |q: &Q, d: Id<Device>| -> Vec<(Id<MountingSurface>, Rect, bool)> {
            q.idx()
                .placements_of_device(d)
                .filter_map(|p| {
                    let on_rail = matches!(place_of(q, p)?, DevicePlace::Rail { .. });
                    spot(q, self.now, p).map(|s| (s.surface, s.footprint, on_rail))
                })
                .collect()
        };
        let outlines = |q: &Q, c: Id<Carrier>| -> Vec<(Id<MountingSurface>, Rect)> {
            let geom = q.get::<CarrierGeometry>(c);
            (geom.as_ref().iter())
                .flat_map(|g| g.outline.iter().map(|r| (g.surface, *r)))
                .collect()
        };
        /// A thing that comes out: its name, where it stands, whether on a rail, and whether it is a rail itself.
        struct Out {
            name: Text,
            at: Vec<(Id<MountingSurface>, Rect)>,
            on_rail: bool,
            rail: bool,
        }
        let mut gone: Vec<Out> = Vec::new();
        for i in items.iter() {
            match (i.action, device_of(i), &i.subject) {
                (ReworkAction::RemoveDevice, Some(d), _) => {
                    let at = footprints(self.base, d);
                    gone.push(Out {
                        name: Text::bare(crate::short_tag(self.base, d)),
                        on_rail: at.iter().any(|(_, _, on_rail)| *on_rail),
                        at: at.into_iter().map(|(s, r, _)| (s, r)).collect(),
                        rail: false,
                    });
                }
                (ReworkAction::TakeOut, _, ReworkSubject::Carrier(c)) => {
                    let label = crate::layout::carrier_label(self.base, *c);
                    gone.push(Out {
                        name: label.map_or_else(|| Text::bare("—"), crate::text::carrier_label),
                        at: outlines(self.base, *c),
                        on_rail: false,
                        rail: (self.base.table::<Carrier>().get(*c))
                            .is_some_and(|c| c.kind == CarrierKind::Rail),
                    });
                }
                _ => {}
            }
        }
        for i in items.iter_mut() {
            // Where the thing goes, and whether as a rail or a duct, or as a device on a rail.
            let (to, carrier, on_rail) = match (i.action, device_of(i), &i.subject) {
                (ReworkAction::MountDevice | ReworkAction::MoveDevice, Some(d), _) => {
                    let at = footprints(self.now, d);
                    let on_rail = at.iter().any(|(_, _, r)| *r);
                    (
                        at.into_iter().map(|(s, r, _)| (s, r)).collect::<Vec<_>>(),
                        false,
                        on_rail,
                    )
                }
                (ReworkAction::Mount | ReworkAction::MoveCarrier, _, ReworkSubject::Carrier(c)) => {
                    (outlines(self.now, *c), true, false)
                }
                _ => continue,
            };
            let first = i.reasons.len();
            for g in &gone {
                // A device goes on the rail that goes where the old one lay, and the rail's row says that; what stood
                // on a rail comes off before the rail does.
                if (g.rail && on_rail) || (g.on_rail && carrier) {
                    continue;
                }
                let there =
                    g.at.iter()
                        .any(|(s, r)| to.iter().any(|(t, x)| s == t && overlap(*r, *x)));
                if there {
                    i.reasons.insert(first, ReworkReason::Waits(g.name.clone()));
                }
            }
        }
        // A run that slides goes where one stood as well.
        for (i, s) in items
            .iter_mut()
            .filter(|i| i.action == ReworkAction::Slide)
            .zip(&self.slides)
        {
            for g in gone.iter().filter(|g| !g.rail) {
                let there = s
                    .items
                    .iter()
                    .filter_map(|m| spot(self.now, self.now, m.placement))
                    .any(|x| {
                        g.at.iter()
                            .any(|(surface, r)| *surface == x.surface && overlap(*r, x.footprint))
                    });
                if there {
                    i.reasons.push(ReworkReason::Waits(g.name.clone()));
                }
            }
        }
    }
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

/// How far a footprint went: the smaller of what its two far corners went, so that a strip that grew at one end did not
/// move.
fn displaced(b: Rect, a: Rect) -> (i128, i128) {
    let less = |lo: i128, hi: i128| if lo.abs() <= hi.abs() { lo } else { hi };
    let d = |a: ew_units::Nm, b: ew_units::Nm| i128::from(a.0) - i128::from(b.0);
    (
        less(d(a.min().x, b.min().x), d(a.max().x, b.max().x)),
        less(d(a.min().y, b.min().y), d(a.max().y, b.max().y)),
    )
}

/// The square of how far the farther of two corners of a footprint went.
fn step(b: Rect, a: Rect) -> i128 {
    let d = |a: Pt2, b: Pt2| {
        let (x, y) = (
            i128::from(a.x.0) - i128::from(b.x.0),
            i128::from(a.y.0) - i128::from(b.y.0),
        );
        x * x + y * y
    };
    d(a.min(), b.min()).max(d(a.max(), b.max()))
}

/// Where a device stands that the layout does not place: a plate in its enclosure, an enclosure in its location, a
/// device outside every cabinet in its location or on the machine.
fn stands_in(q: &Q, d: Id<Device>) -> Option<Text> {
    let plate = q
        .table::<MountingSurface>()
        .iter()
        .find(|(_, s)| s.device == Some(d));
    if let Some((_, s)) = plate {
        let enclosure = q.table::<Enclosure>().get(s.enclosure)?.device;
        return Some(text!("rework-in", crate::short_tag(q, enclosure)));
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
