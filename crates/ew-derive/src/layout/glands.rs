// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cable glands of a cabinet (doc 12 §3.9): every cable that leaves the cabinet's location gets one gland, the part
//! its Properties chose or the first gland of the workshop stock whose clamping range holds the cable's outer
//! diameter; a pre-assembled cable gets one only where a person chose or placed it; placed, it is a `SurfaceFeature` of the cable. [`cable_outer_diameter`] is the one reader of a cable's
//! outer diameter.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{
    Device, GlandSection, LayoutSpace, LibCopy, MountingSurface, Part, PartKind, PartRef, SurfaceFeature,
    TechVal, Unit,
};
use ew_units::Nm;

use crate::Q;
use crate::query::{Policy, Query};

/// A cable's outer diameter, the one reader of it (doc 12 §3.9): its part's `sections.cable.outer_diameter`, else
/// the technical value `outer_diameter` in millimetres a part of an older build holds.
pub fn cable_outer_diameter(part: &Part) -> Option<Nm> {
    if let Some(d) = part.sections.cable.as_ref().and_then(|c| c.outer_diameter) {
        return Some(d);
    }
    part.tech_data
        .iter()
        .find(|t| t.key.as_str() == "outer_diameter")
        .and_then(|t| match &t.value {
            TechVal::Quantity(q) if q.unit == Unit::Mm => q.value.0.checked_mul(1_000).map(Nm),
            _ => None,
        })
}

/// A gland's nut across its flats: its own, else 1.4 × its thread (doc 12 §3.9).
pub fn gland_nut(g: &GlandSection) -> Nm {
    g.nut
        .unwrap_or_else(|| Nm(i64::from(g.thread.mm().unwrap_or(0)) * 1_400_000))
}

/// The gap between two glands in a row as the workshop keeps it: `nut_a / 2 + nut_b / 2 + web` ([`gland_nut`]).
pub fn gland_pitch(a: &GlandSection, b: &GlandSection, web: Nm) -> Nm {
    nut_pitch(gland_nut(a), gland_nut(b), web)
}

/// The gap between the centres of two glands whose nuts are `a` and `b` across their flats: half of each and the web.
fn nut_pitch(a: Nm, b: Nm, web: Nm) -> Nm {
    Nm(a.0 / 2 + b.0 / 2 + web.0)
}

/// The nut of the gland that sits in a placed gland hole `hole` (doc 12 §3.9): that of the first gland of `glands`
/// made for the hole's thread (its cable's gland, then the workshop stock's), else 1.4 × the thread. The hole is a
/// fact, so a cable whose gland changed since still has the gland of its hole in it. `None` for a hole that is no
/// gland's.
pub fn hole_nut<'g>(
    hole: &ew_schema::Hole,
    mut glands: impl Iterator<Item = &'g GlandSection>,
) -> Option<Nm> {
    let ew_schema::Hole::Gland(thread) = hole else {
        return None;
    };
    Some(match glands.find(|g| g.thread == *thread) {
        Some(g) => gland_nut(g),
        None => Nm(i64::from(thread.mm().unwrap_or(0)) * 1_400_000),
    })
}

/// Where a single gland whose nut is `nut`, dropped at `at` (the surface frame), goes beside the glands placed already
/// on its surface (`placed`: each one's centre and nut) (doc 12 §3.9): at an end of a row of them, at the pitch of the
/// two nuts and `web`, where the drop lies within one pitch of that place (the nearest such end); `None` beside no
/// row. The one rule of the drop and of the outline that floats before it.
pub fn gland_snap(placed: &[((i128, i128), Nm)], nut: Nm, web: Nm, at: (i128, i128)) -> Option<(i128, i128)> {
    let mut best: Option<(i128, (i128, i128))> = None;
    for ((u, v), other) in placed {
        let pitch = i128::from(nut_pitch(*other, nut, web).0);
        for side in [-1, 1] {
            let place = (u + side * pitch, *v);
            // A row's end only: no gland of the row stands closer to that place than the pitch.
            if placed
                .iter()
                .any(|((pu, pv), _)| pv == v && (pu - place.0).abs() < pitch)
            {
                continue;
            }
            let d = (place.0 - at.0).abs().max((place.1 - at.1).abs());
            if d < pitch && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, place));
            }
        }
    }
    best.map(|(_, place)| place)
}

/// How far in from the datum corner a row of glands starts at the least.
const START: i128 = 40_000_000;

/// The step a start further in is rounded up to.
const START_STEP: i128 = 5_000_000;

/// Where a row of glands starts when no place is given for it ([`gland_start`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GlandStart {
    /// The centre of its first gland, in the surface frame.
    pub at: (i128, i128),
    /// The surface has no room for it inside its edge margin: it stands over it, which EW-LAY-012 reports.
    pub over_margin: bool,
}

/// Where a row of glands (`row`, each one's centre from the first's and its nut: [`gland_row`]) starts on the surface
/// `s` when no place is given for it (doc 12 §3.9): to the right of the glands placed there already (`placed`, as
/// [`gland_snap`] reads them), else in a row beyond them, else beside any of them, else in from the corner nearest the
/// plate (the left one of the bottom and the top, the lower one of a side), whatever corner the workshop measures from;
/// each so that no nut stands closer to the sheet's edge than the edge margin and `web`. A sheet without that room takes it
/// over the margin (`over_margin`), and one without any room gives `None`: never on a gland placed already.
pub fn gland_start(
    s: &MountingSurface,
    placed: &[((i128, i128), Nm)],
    row: &[(i128, i128)],
    web: Nm,
) -> Option<GlandStart> {
    let nut = row.iter().map(|(_, n)| *n).max().unwrap_or(0);
    let half = (nut + 1) / 2;
    let keep = i128::from(s.edge_margin.unwrap_or(Nm::ZERO).0) + i128::from(web.0) + half;
    let inset = ((keep + START_STEP - 1) / START_STEP * START_STEP).max(START);
    let (w, h) = super::sheet_size(s)?;
    let (w, h) = (i128::from(w.0), i128::from(h.0));
    // Where the plate stands as each face is seen (doc 12 §2.8).
    let first = match s.kind {
        ew_schema::SurfaceKind::Top => (inset, h - inset),
        ew_schema::SurfaceKind::Right => (w - inset, inset),
        _ => (inset, inset),
    };
    let len = row.last().map_or(0, |(at, _)| *at);
    // From the right edge the row would run off the sheet: it ends where it would have started.
    let first = (first.0.min(w - keep - len).max(keep.min(first.0)), first.1);
    let pitch = |other: Nm, nut: i128| (i128::from(other.0) + nut + 1) / 2 + i128::from(web.0);
    // The places beside, beyond and before the glands placed, the last gland's and the farthest row's first.
    let up = first.1 * 2 <= h;
    let side = if up { 1 } else { -1 };
    let mut by_u: Vec<_> = placed.iter().collect();
    by_u.sort_by_key(|((u, _), _)| -*u);
    let mut by_v: Vec<_> = placed.iter().collect();
    by_v.sort_by_key(|((_, v), _)| -side * *v);
    let nut_at = |r: Option<&(i128, i128)>| r.map_or(0, |(_, n)| *n);
    let right = |((u, v), n): &((i128, i128), Nm)| (u + pitch(*n, nut_at(row.first())), *v);
    let left = |((u, v), n): &((i128, i128), Nm)| (u - pitch(*n, nut_at(row.last())) - len, *v);
    let mut places: Vec<(i128, i128)> = by_u.first().map(|g| right(g)).into_iter().collect();
    places.extend(
        by_v.first()
            .map(|((_, v), n)| (first.0, v + side * pitch(*n, nut))),
    );
    places.extend(by_u.iter().map(|g| right(g)));
    places.extend(by_u.iter().map(|g| left(g)));
    for ((u, v), n) in by_v {
        places.extend([(*u, v + side * pitch(*n, nut)), (*u, v - side * pitch(*n, nut))]);
    }
    places.push(first);
    let clear = |(u, v): (i128, i128)| {
        row.iter().all(|(at, n)| {
            placed.iter().all(|((pu, pv), other)| {
                let (du, dv, d) = (u + at - pu, v - pv, pitch(*other, *n));
                du * du + dv * dv >= d * d
            })
        })
    };
    // Inside the margin; else the nuts on the sheet; else the holes' centres.
    [keep, half, 0].into_iter().find_map(|k| {
        let fits = |(u, v): (i128, i128)| u >= k && u + len <= w - k && v >= k && v <= h - k;
        let at = places.iter().copied().find(|p| fits(*p) && clear(*p))?;
        Some(GlandStart {
            at,
            over_margin: k != keep,
        })
    })
}

/// The centres of a row of glands along the surface's first axis, from the first's (0), each one pitch from the one
/// before it ([`gland_pitch`]): the row `layout.glands_place` lays, and the outline a drag of the glands floats.
pub fn gland_row(sections: &[GlandSection], web: Nm) -> Vec<i64> {
    let mut at = 0_i64;
    let mut out = Vec::with_capacity(sections.len());
    for (i, s) in sections.iter().enumerate() {
        if let Some(before) = i.checked_sub(1).and_then(|b| sections.get(b)) {
            at = at.saturating_add(gland_pitch(before, s, web).0);
        }
        out.push(at);
    }
    out
}

/// Why a cable has no gland the program can propose.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NoGland {
    /// Its part gives no outer diameter (or it has no cable part).
    NoDiameter,
    /// No gland of the workshop stock seals it.
    NoneSeals {
        /// Its outer diameter.
        od: Nm,
    },
    /// It is pre-assembled ([`crate::pre_assembled`]) and none is asked for it: a moulded plug passes no gland, and the
    /// leads of a machine's sensors come in through an entry they share. One chosen for it, or placed for it already,
    /// is its gland as any cable's.
    PreAssembled,
}

/// The gland of one cable that leaves a cabinet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableGland {
    /// The cable.
    pub cable: Id<Device>,
    /// Its gland part: the chosen one, else the proposal; why there is none.
    pub part: Result<PartRef, NoGland>,
    /// The part is the cable's own choice (`Device.gland`).
    pub chosen: bool,
    /// Its outer diameter, where its part gives one.
    pub od: Option<Nm>,
    /// The feature that is its hole, once placed.
    pub placed: Option<Id<SurfaceFeature>>,
}

impl CableGland {
    /// Where the gland chosen for the cable does not clamp it: the gland's section, whose range does not hold the
    /// cable's outer diameter, and that diameter. `None` for a proposal, which is taken by the range, and for a cable
    /// whose part gives no diameter. EW-LAY-018 and the cable's Gland row say it from here.
    pub fn misfit(&self, q: &Q) -> Option<(GlandSection, Nm)> {
        let (true, Ok(part), Some(od)) = (self.chosen, &self.part, self.od) else {
            return None;
        };
        gland_section(q, part).filter(|g| !clamps(g, od)).map(|g| (g, od))
    }
}

/// Whether the clamping range of the gland `g` holds a cable `od` across.
fn clamps(g: &GlandSection, od: Nm) -> bool {
    g.clamp_min <= od && od <= g.clamp_max
}

/// The gland section of a part copy.
pub fn gland_section(q: &Q, part: &PartRef) -> Option<GlandSection> {
    q.table::<LibCopy<Part>>()
        .get(part.copy)
        .and_then(|c| c.item.sections.gland.clone())
}

/// `cable_glands(space)` (memo): every cable with an end in the space's location and an end outside it (an external
/// point, another location or the machine, [`super::end_place`]), in natural order of its tag, with its gland in this cabinet (doc 12 §3.9): a
/// cable between two cabinets has one in each, and `placed` is the hole made for it on a surface of this space. A cable
/// that runs inside the cabinet only, and a field wire in no cable, get none.
#[derive(Debug)]
pub struct CableGlands;

impl Query for CableGlands {
    type Key = Id<LayoutSpace>;
    type Value = Vec<CableGland>;
    const FAMILY: &'static str = "cable_glands";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<CableGland>> {
        Arc::new(cable_glands(q, *key))
    }
}

fn cable_glands(q: &Q, space: Id<LayoutSpace>) -> Vec<CableGland> {
    let Some(location) = q.table::<LayoutSpace>().get(space).map(|s| s.location) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cables: Vec<(ew_mltext::NaturalKey, Id<Device>)> = q
        .devices()
        .iter()
        .filter(|(id, d)| d.aspects.cable.is_some() && crate::is_fitted(q, *id))
        .map(|(id, _)| (ew_mltext::natural_key(&crate::short_tag(q, id)), id))
        .collect();
    cables.sort();
    let stock = &q.project().settings.workshop.stock;
    let features = q.table::<SurfaceFeature>();
    let surfaces = q.table::<ew_schema::MountingSurface>();
    let enclosures = q.table::<ew_schema::Enclosure>();
    let in_space = |s: Id<ew_schema::MountingSurface>| {
        surfaces
            .get(s)
            .and_then(|s| enclosures.get(s.enclosure))
            .is_some_and(|e| e.space == space)
    };
    // Pre-index the cables' ends (whether each has an end inside and an end outside this location) and SurfaceFeature
    // by cable ID (lowest feature ID in this space), avoiding O(C * (W + F)) scans.
    let ends = cable_ends(q, location);
    let mut placed_by_cable: BTreeMap<Id<Device>, Id<SurfaceFeature>> = BTreeMap::new();
    for (id, f) in features.iter() {
        if let Some(cable) = f.cable {
            if in_space(f.surface) {
                placed_by_cable
                    .entry(cable)
                    .and_modify(|cur| {
                        if id < *cur {
                            *cur = id;
                        }
                    })
                    .or_insert(id);
            }
        }
    }
    for (_, cable) in cables {
        // Where its cores' ends lie, as for every wire of the cabinet: it leaves the cabinet where one is inside and
        // another outside; an unfinished end (open, or on a device without a location) is neither.
        if !ends.get(&cable).is_some_and(|e| e.leaves()) {
            continue;
        }
        let Some(device) = q.devices().get(cable) else {
            continue;
        };
        let od = cable_part(q, device).and_then(|p| cable_outer_diameter(&p.item));
        // Its gland in this cabinet: a hole made for it on a surface of this space. A cable that leaves two cabinets
        // has a gland in each, and placing one says nothing about the other.
        let placed = placed_by_cable.get(&cable).copied();
        let (part, chosen) = match &device.gland {
            Some(g) => (Ok(g.clone()), true),
            None if placed.is_none() && crate::pre_assembled(q, cable) => (Err(NoGland::PreAssembled), false),
            None => (propose(q, stock, od), false),
        };
        out.push(CableGland {
            cable,
            part,
            chosen,
            od,
            placed,
        });
    }
    out
}

/// Where the ends of a cable's cores lie for the cabinet of one location ([`super::end_place`]).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct CableEnds {
    /// An end lies inside the location.
    pub inside: bool,
    /// An end lies outside it: an external point, another location or the machine.
    pub outside: bool,
    /// An end is unfinished: open, or on a device without a location.
    pub unfinished: bool,
}

impl CableEnds {
    /// Whether the cable leaves the cabinet: an end inside and an end outside (an unfinished end is neither).
    pub fn leaves(self) -> bool {
        self.inside && self.outside
    }
}

/// The ends of every cable with a connected core, for the cabinet of the location `location`: the one reading of
/// whether a cable leaves a cabinet ([`CableGlands`]) and why one does not.
pub fn cable_ends(q: &Q, location: Id<ew_schema::StructureNode>) -> BTreeMap<Id<Device>, CableEnds> {
    let records = q.get::<crate::WireRecordSet>(());
    let conductors = q.conductors();
    let mut out: BTreeMap<Id<Device>, CableEnds> = BTreeMap::new();
    for r in records.iter() {
        let Some(cable) = r.wire.core.and_then(|c| conductors.get(c)).map(|c| c.cable) else {
            continue;
        };
        let entry = out.entry(cable).or_default();
        for e in &r.wire.ends {
            match super::end_place(q, e, location) {
                super::EndPlace::Inside => entry.inside = true,
                super::EndPlace::Outside(_) | super::EndPlace::OnMachine(_) => entry.outside = true,
                super::EndPlace::Unknown => entry.unfinished = true,
            }
        }
    }
    out
}

/// The cable's part copy: its own part, when that part is of kind cable.
fn cable_part<'q>(q: &'q Q, device: &Device) -> Option<&'q LibCopy<Part>> {
    let copies = q.table::<LibCopy<Part>>();
    cable_part_use(q, device)
        .and_then(|p| copies.get(p.copy))
        .map(|c| &**c)
}

/// A cable's own part use ([`Device::own_part`]) when its part is of kind cable: the part whose outer diameter its
/// gland is proposed from, and where a person enters that diameter (the sheet's Cable section); `None` without one. An
/// added part never gives it.
pub fn cable_part_use(q: &Q, device: &Device) -> Option<PartRef> {
    let copies = q.table::<LibCopy<Part>>();
    device
        .own_part()
        .filter(|u| {
            copies
                .get(u.part.copy)
                .is_some_and(|c| c.item.kind == PartKind::Cable)
        })
        .map(|u| u.part.clone())
}

/// The first gland of the stock whose clamping range holds `od`.
fn propose(q: &Q, stock: &[PartRef], od: Option<Nm>) -> Result<PartRef, NoGland> {
    let od = od.ok_or(NoGland::NoDiameter)?;
    stock
        .iter()
        .find(|p| gland_section(q, p).is_some_and(|g| clamps(&g, od)))
        .cloned()
        .ok_or(NoGland::NoneSeals { od })
}
