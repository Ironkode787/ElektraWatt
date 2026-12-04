// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The things on a face (doc 12 §2.9): a device, a cable gland, a hole of one's own, a rail and a duct, as a person
//! selects, measures and moves them, with how each is held and, for one that stands free, its centre from the surface's
//! datum corner ([`face_things`]). They stay two records (a `Placement`, a `SurfaceFeature`) and a carrier; this is the
//! one list of them. [`centre_from_datum`] and [`from_centre`] are the one pair of maps between a free thing's centre
//! and its place in the surface's frame, which Properties, the ghost, the hole table and the assembly list share.

use ew_ids::Id;
use ew_schema::{Carrier, CarrierKind, CarrierRef, Device, MountingSurface, Placement, SurfaceFeature};
use ew_units::Rect;

use super::carrier::RailAxis;
use super::holes::{Owner, SurfaceFeatures};
use super::queries::PlacementGeometry;
use super::surfaces::from_datum;
use crate::Q;

/// What a thing on a face is, by the word a person has for it (doc 12-3d §12.6).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ThingKind {
    /// A device: on the face itself or on a rail.
    Device,
    /// A cable gland: a hole made for a cable that is in the project.
    Gland,
    /// A hole a person made himself (a gland's hole whose cable is gone among them).
    Hole,
    /// A rail.
    Rail,
    /// A duct.
    Duct,
}

/// The record a thing is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ThingRecord {
    /// A device's placement.
    Placement(Id<Placement>),
    /// A hole or a gland.
    Feature(Id<SurfaceFeature>),
    /// A rail or a duct.
    Carrier(Id<Carrier>),
}

/// How a thing is held on its face.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    /// Free on the face: a device in a cut-out or screwed on, a gland, a hole; its place is its centre.
    Free,
    /// On this rail: its place is its Position along it.
    OnRail(Id<Carrier>),
    /// A rail or a duct itself.
    Carrier,
}

/// One thing on a face ([`face_things`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FaceThing {
    /// What it is.
    pub kind: ThingKind,
    /// Its record.
    pub record: ThingRecord,
    /// How it is held.
    pub held: Held,
    /// The device of a placement, the cable of a gland.
    pub of: Option<Id<Device>>,
    /// Its centre in the surface's frame (a carrier's: the middle of its path's bounds).
    pub at: (i128, i128),
    /// The centre from the surface's datum corner of a thing that stands free; `None` for the others.
    pub centre: Option<(i128, i128)>,
}

/// The centre of a footprint measured from a surface's datum corner (doc 12 §3.8): its distances from the corner's two
/// edges, positive into the sheet.
pub fn centre_from_datum(q: &Q, s: &MountingSurface, fp: Rect) -> (i128, i128) {
    from_datum(q, s, rect_centre(fp))
}

/// The point of the surface's frame whose centre from the datum is `centre`: [`centre_from_datum`] back, so that a
/// centre typed for a free thing moves it by `from_centre(centre) − its centre in the frame`.
pub fn from_centre(q: &Q, s: &MountingSurface, centre: (i128, i128)) -> (i128, i128) {
    // The map from the datum is its own inverse: each axis is either kept or mirrored at the sheet's size.
    from_datum(q, s, centre)
}

/// The middle of a rectangle, rounded down.
fn rect_centre(fp: Rect) -> (i128, i128) {
    (
        (i128::from(fp.min().x.0) + i128::from(fp.max().x.0)) / 2,
        (i128::from(fp.min().y.0) + i128::from(fp.max().y.0)) / 2,
    )
}

/// `face_things(surface)`: every thing on `surface` in reading order (row by row from the top, each row from the left; a
/// rail's devices as one row with their rail, a rail before its devices); empty for a missing surface. A placement
/// without geometry and a carrier of a newer kind are left out.
pub fn face_things(q: &Q, surface: Id<MountingSurface>) -> Vec<FaceThing> {
    let Some(s) = q.table::<MountingSurface>().get(surface).cloned() else {
        return Vec::new();
    };
    let placements = q.table::<Placement>();
    let carriers = q.table::<Carrier>();
    let features = q.table::<SurfaceFeature>();
    let devices = q.devices();
    let geometry = |p: Id<Placement>| {
        q.get::<PlacementGeometry>(p)
            .as_ref()
            .as_ref()
            .map(|g| g.footprint)
    };
    // (row key, thing): the row is the top of the thing, or of its rail.
    let mut out: Vec<((i128, i128, i128), FaceThing)> = Vec::new();
    let mut rail_rows: Vec<(Id<Carrier>, i128, i128)> = Vec::new();
    let mut ids: Vec<Id<Carrier>> = q.idx().carriers_of_surface(surface).collect();
    ids.sort();
    for c in ids {
        let Some(carrier) = carriers.get(c) else { continue };
        let kind = match carrier.kind {
            CarrierKind::Rail => ThingKind::Rail,
            CarrierKind::Duct => ThingKind::Duct,
            CarrierKind::Unknown(_) => continue,
        };
        let us = carrier.path.iter().map(|p| i128::from(p.x.0));
        let vs = carrier.path.iter().map(|p| i128::from(p.y.0));
        let (u0, u1) = (us.clone().min().unwrap_or(0), us.max().unwrap_or(0));
        let (v0, v1) = (vs.clone().min().unwrap_or(0), vs.max().unwrap_or(0));
        let at = ((u0 + u1) / 2, (v0 + v1) / 2);
        rail_rows.push((c, v1, u0));
        out.push((
            (-v1, u0, 0),
            FaceThing {
                kind,
                record: ThingRecord::Carrier(c),
                held: Held::Carrier,
                of: None,
                at,
                centre: None,
            },
        ));
        let mut on: Vec<Id<Placement>> = q.idx().placements_by_carrier(c).collect();
        on.sort();
        for p in on {
            let Some(fp) = geometry(p) else { continue };
            let Some(row) = placements.get(p) else { continue };
            let at = rect_centre(fp);
            // Along the rail: left to right across, top to bottom up.
            let along = RailAxis::of(&carrier.path).map_or(at.0, |a| {
                if a.dir.k() % 2 == 0 { at.0 } else { -at.1 }
            });
            out.push((
                (-v1, u0, 1 + along),
                FaceThing {
                    kind: ThingKind::Device,
                    record: ThingRecord::Placement(p),
                    held: Held::OnRail(c),
                    of: Some(row.device),
                    at,
                    centre: None,
                },
            ));
        }
    }
    let mut free: Vec<Id<Placement>> = q.idx().placements_on_surface(surface).collect();
    free.sort();
    for p in free {
        let (Some(fp), Some(row)) = (geometry(p), placements.get(p)) else {
            continue;
        };
        let at = rect_centre(fp);
        out.push((
            (-i128::from(fp.max().y.0), at.0, 0),
            FaceThing {
                kind: ThingKind::Device,
                record: ThingRecord::Placement(p),
                held: Held::Free,
                of: Some(row.device),
                at,
                centre: Some(from_datum(q, &s, at)),
            },
        ));
    }
    let mut holes: Vec<Id<SurfaceFeature>> = q.idx().features_of_surface(surface).collect();
    holes.sort();
    for f in holes {
        let Some(row) = features.get(f) else { continue };
        let at = (i128::from(row.at.x.0), i128::from(row.at.y.0));
        let cable = row.cable.filter(|c| devices.get(*c).is_some());
        out.push((
            (-at.1, at.0, 0),
            FaceThing {
                kind: if cable.is_some() {
                    ThingKind::Gland
                } else {
                    ThingKind::Hole
                },
                record: ThingRecord::Feature(f),
                held: Held::Free,
                of: cable,
                at,
                centre: Some(from_datum(q, &s, at)),
            },
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.record.cmp(&b.1.record)));
    out.into_iter().map(|(_, t)| t).collect()
}

/// The number of a hole or a gland in the hole table of its surface ("H3" is 3); `None` for another thing.
pub fn hole_number(q: &Q, feature: Id<SurfaceFeature>) -> Option<u32> {
    let f = q.table::<SurfaceFeature>().get(feature)?;
    q.get::<SurfaceFeatures>(f.surface)
        .iter()
        .find(|x| x.owners.contains(&Owner::ByHand { feature }))
        .map(|x| x.no)
}

/// The surface a thing stands on: a placement's carrier's or its own surface, a feature's, a carrier's.
pub fn thing_surface(q: &Q, record: ThingRecord) -> Option<Id<MountingSurface>> {
    match record {
        ThingRecord::Placement(p) => match q.table::<Placement>().get(p)?.carrier {
            CarrierRef::Surface(s) => Some(s),
            CarrierRef::Carrier(c) => q.table::<Carrier>().get(c).map(|c| c.surface),
            CarrierRef::Unknown(_) => None,
        },
        ThingRecord::Feature(f) => q.table::<SurfaceFeature>().get(f).map(|f| f.surface),
        ThingRecord::Carrier(c) => q.table::<Carrier>().get(c).map(|c| c.surface),
    }
}

/// The record of an ID that names a thing on a face: a placement, a hole or gland, a carrier.
pub fn thing_record(q: &Q, id: Id<()>) -> Option<ThingRecord> {
    if q.table::<Placement>().get(id.cast()).is_some() {
        Some(ThingRecord::Placement(id.cast()))
    } else if q.table::<SurfaceFeature>().get(id.cast()).is_some() {
        Some(ThingRecord::Feature(id.cast()))
    } else if q.table::<Carrier>().get(id.cast()).is_some() {
        Some(ThingRecord::Carrier(id.cast()))
    } else {
        None
    }
}

/// A position `s` along `rail` from its path's first point as from the rail's start, the end its assembly list counts
/// from (doc 12-3d §12.6, doc 13 §6.1); the same map takes it back. Unchanged for a rail without a straight axis.
pub fn rail_position(q: &Q, rail: Id<Carrier>, s: i128) -> i128 {
    let length = q
        .table::<Carrier>()
        .get(rail)
        .and_then(|c| RailAxis::of(&c.path))
        .map(|a| a.length);
    match length {
        Some(l) if super::mounting::rail_measured_back(q, rail) => l - s,
        _ => s,
    }
}
