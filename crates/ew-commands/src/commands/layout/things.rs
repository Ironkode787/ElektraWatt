// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The things on a face moved and measured together (doc 12 §3.7, doc 12-3d §12.6): `layout.shift` moves devices,
//! holes, glands and carriers of one surface by one amount, all of them or none; `layout.centre` gives every free thing
//! named one centre from its surface's datum. What a thing is and where its centre lies is
//! `ew_derive::layout::face_things`' (one list); the checks are the ones `layout.move` and `layout.feature.edit` run.

use std::collections::BTreeSet;

use ew_derive::Q;
use ew_derive::layout::{
    PlacementGeometry, RailAxis, RailItem, ThingRecord, end_gap, from_centre, from_datum, hole_number,
    min_gap, rail_items, start_gap, thing_record, thing_surface,
};
use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_schema::{Carrier, CarrierRef, MountingSurface, Placement, SurfaceFeature};
use ew_units::{Nm, Pose3, Pt2};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::assemblies::rail_in_sentence;
use super::features::on_sheet;
use super::{check_pose_on, tag, target};
use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::{NmS, SurfacePt2S, UuidS};
use crate::tx::TxBuilder;

/// The things named, each with its surface; refused at `/things` when one names nothing on a face, when there are
/// none, or (`one_surface`) when they stand on more than one surface.
fn things_of(
    tx: &TxBuilder<'_>,
    q: &Q,
    name: &'static str,
    ids: &[Id<()>],
) -> Result<Vec<(ThingRecord, Id<MountingSurface>)>, CmdError> {
    if ids.is_empty() {
        return Err(CmdError::invalid_params(
            name,
            "/things",
            text!("refusal-layout-things-none"),
        ));
    }
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let record = thing_record(q, *id);
        let Some((record, surface)) = record.and_then(|r| Some((r, thing_surface(q, r)?))) else {
            return Err(CmdError::invalid_params(
                name,
                "/things",
                text!("refusal-layout-thing-gone"),
            ));
        };
        // Read through the transaction, so a concurrent edit of the thing conflicts.
        match record {
            ThingRecord::Placement(p) => {
                let _ = tx.get::<Placement>(p);
            }
            ThingRecord::Feature(f) => {
                let _ = tx.get::<SurfaceFeature>(f);
            }
            ThingRecord::Carrier(c) => {
                let _ = tx.get::<Carrier>(c);
            }
        }
        if !out.iter().any(|(r, _)| *r == record) {
            out.push((record, surface));
        }
    }
    if out.iter().any(|(_, s)| *s != out[0].1) {
        return tx.reject(text!("refusal-layout-shift-surfaces"));
    }
    Ok(out)
}

/// A hole or a gland in words: "the cable gland of -101W1", "hole H3".
fn feature_words(tx: &TxBuilder<'_>, q: &Q, f: Id<SurfaceFeature>) -> TextArg {
    let cable = q
        .table::<SurfaceFeature>()
        .get(f)
        .and_then(|r| r.cable)
        .filter(|c| q.devices().get(*c).is_some());
    match cable {
        Some(c) => text!("refusal-layout-thing-gland", tag(tx, c)).into(),
        None => text!(
            "refusal-layout-thing-hole",
            hole_number(q, f).map(|n| n.to_string()).unwrap_or_default()
        )
        .into(),
    }
}

/// A thing in words: a device by its tag, a gland or a hole as [`feature_words`], a carrier by its label in a sentence.
fn thing_words(tx: &TxBuilder<'_>, q: &Q, record: ThingRecord) -> TextArg {
    match record {
        ThingRecord::Placement(p) => q
            .table::<Placement>()
            .get(p)
            .map_or_else(|| TextArg::Plain(String::new()), |p| tag(tx, p.device)),
        ThingRecord::Feature(f) => feature_words(tx, q, f),
        ThingRecord::Carrier(c) => rail_in_sentence(q, c).into(),
    }
}

/// The surface `s` in a sentence, by its cabinet's tag: "-UC1 bottom".
fn surface_words(q: &Q, s: Id<MountingSurface>) -> TextArg {
    ew_derive::text::surface_words(q, s)
}

/// The first refusal of a move of several things, with the count of the others that refuse too ("…, and 2 more").
fn first_refusal(tx: &TxBuilder<'_>, mut refusals: Vec<Text>) -> Result<(), CmdError> {
    if refusals.is_empty() {
        return Ok(());
    }
    let first = refusals.remove(0);
    if refusals.is_empty() {
        return tx.reject(first);
    }
    tx.reject(text!(
        "refusal-layout-shift-more",
        first,
        refusals.len().to_string()
    ))
}

/// `p + by` in the `Nm` range; `None` when it leaves it.
fn moved(p: Pt2, (du, dv): (i128, i128)) -> Option<Pt2> {
    let x = i64::try_from(i128::from(p.x.0) + du).ok()?;
    let y = i64::try_from(i128::from(p.y.0) + dv).ok()?;
    Some(Pt2::new(Nm(x), Nm(y)))
}

/// What a planned move writes.
enum Write {
    Placement(Id<Placement>, Pose3),
    Feature(Id<SurfaceFeature>, Pt2),
    Carrier(Id<Carrier>, Vec<Pt2>),
}

/// Writes a planned move in the command's one transaction.
fn write(tx: &mut TxBuilder<'_>, writes: Vec<Write>) -> Result<(), CmdError> {
    for w in writes {
        match w {
            Write::Placement(p, pose) => tx.update::<Placement>(p, |x| x.pose = pose)?,
            Write::Feature(f, at) => tx.update::<SurfaceFeature>(f, |x| x.at = at)?,
            Write::Carrier(c, path) => tx.update::<Carrier>(c, |x| x.path = path)?,
        }
    }
    Ok(())
}

/// Where a free move along `rail` by `d` of the placements `moving` on it is stopped, in words: by a neighbour that
/// does not move, or by the rail's end. The items are the rail's on the base snapshot.
fn rail_stop(
    tx: &TxBuilder<'_>,
    q: &Q,
    rail: Id<Carrier>,
    length: i128,
    own: &RailItem,
    others: &[RailItem],
    d: i128,
) -> Option<Text> {
    let device = |p: Option<Id<Placement>>| p.and_then(|p| q.table::<Placement>().get(p).map(|r| r.device));
    let who = own
        .placement
        .and_then(|p| q.table::<Placement>().get(p))
        .map_or_else(|| TextArg::Plain(String::new()), |p| tag(tx, p.device));
    let to = own.s0 + d;
    let width = own.width();
    let (limit, by) = if d > 0 {
        let next = others
            .iter()
            .filter(|i| i.s0 >= own.s1)
            .min_by_key(|i| (i.s0, i.s1));
        match next {
            Some(n) => (n.s0 - min_gap(own, n) - width, device(n.placement)),
            None => (length - end_gap(own) - width, None),
        }
    } else {
        let prev = others
            .iter()
            .filter(|i| i.s1 <= own.s0)
            .max_by_key(|i| (i.s1, i.s0));
        match prev {
            Some(n) => (n.s1 + min_gap(n, own), device(n.placement)),
            None => (start_gap(own), None),
        }
    };
    let blocked = if d > 0 { to > limit } else { to < limit };
    blocked.then(|| match by {
        Some(b) => text!("refusal-layout-shift-blocked", who.clone(), tag(tx, b)),
        None => text!("refusal-layout-shift-end", who.clone(), rail_in_sentence(q, rail)),
    })
}

/// `layout.shift` (`ShiftThings`, doc 12-3d §12.6): moves the things named by `by` in their surface's frame, all of them
/// or none. A placement on the surface itself, a hole or a gland moves by `by`; a rail or a duct moves its path and
/// everything on it goes with it; a placement on a rail that is not among the things moves along its rail by the
/// component of `by` along the rail. Refused in words, naming the first thing that cannot make the move and counting
/// the others ("Nothing moved: -101F1 stands on rail 1 and moves along it only, and 2 more"): things of more than one
/// surface, a move across a rail of a device on it, a neighbour that does not move or the rail's end in the way, a hole
/// or a gland that would leave its sheet. Interactive. Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShiftThings {
    /// The things: placements, holes and glands, rails and ducts, by their IDs.
    #[schemars(with = "Vec<UuidS>")]
    pub things: Vec<Id<()>>,
    /// The amount, in the surface's frame.
    #[schemars(with = "SurfacePt2S")]
    pub by: Pt2,
}

impl Command for ShiftThings {
    const NAME: &'static str = "layout.shift";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let q = Q::new(tx.base_model());
        let things = things_of(tx, &q, Self::NAME, &self.things)?;
        let by = (i128::from(self.by.x.0), i128::from(self.by.y.0));
        let carriers: BTreeSet<Id<Carrier>> = things
            .iter()
            .filter_map(|(r, _)| match r {
                ThingRecord::Carrier(c) => Some(*c),
                _ => None,
            })
            .collect();
        let moving: BTreeSet<Id<Placement>> = things
            .iter()
            .filter_map(|(r, _)| match r {
                ThingRecord::Placement(p) => Some(*p),
                _ => None,
            })
            .collect();
        let on = |at: Pt2, s: Id<MountingSurface>| {
            q.table::<MountingSurface>()
                .get(s)
                .is_some_and(|sheet| on_sheet(Self::NAME, sheet, at).is_ok())
        };
        let mut writes = Vec::new();
        let mut refusals = Vec::new();
        for (record, surface) in &things {
            match *record {
                ThingRecord::Carrier(c) => {
                    let Some(row) = q.table::<Carrier>().get(c) else {
                        continue;
                    };
                    let path: Option<Vec<Pt2>> = row.path.iter().map(|p| moved(*p, by)).collect();
                    match path {
                        Some(path) => writes.push(Write::Carrier(c, path)),
                        None => refusals.push(text!(
                            "refusal-layout-shift-off",
                            rail_in_sentence(&q, c),
                            surface_words(&q, *surface)
                        )),
                    }
                }
                ThingRecord::Feature(f) => {
                    let Some(row) = q.table::<SurfaceFeature>().get(f) else {
                        continue;
                    };
                    match moved(row.at, by) {
                        Some(at) if on(at, *surface) => writes.push(Write::Feature(f, at)),
                        _ => refusals.push(text!(
                            "refusal-layout-shift-off",
                            feature_words(tx, &q, f),
                            surface_words(&q, *surface)
                        )),
                    }
                }
                ThingRecord::Placement(p) => {
                    let Some(row) = q.table::<Placement>().get(p).cloned() else {
                        continue;
                    };
                    match row.carrier {
                        CarrierRef::Surface(_) => {
                            let t = Pt2::new(row.pose.t[0], row.pose.t[1]);
                            let Some(t) = moved(t, by) else {
                                refusals.push(text!(
                                    "refusal-layout-shift-off",
                                    tag(tx, row.device),
                                    surface_words(&q, *surface)
                                ));
                                continue;
                            };
                            let mut pose = row.pose;
                            pose.t[0] = t.x;
                            pose.t[1] = t.y;
                            let on = target(tx, Self::NAME, "/things", row.carrier.clone())?;
                            check_pose_on(tx, &on, &pose)?;
                            writes.push(Write::Placement(p, pose));
                        }
                        CarrierRef::Carrier(rail) if carriers.contains(&rail) => {}
                        CarrierRef::Carrier(rail) => {
                            let Some(axis) =
                                q.table::<Carrier>().get(rail).and_then(|c| RailAxis::of(&c.path))
                            else {
                                continue;
                            };
                            // The amount along the rail and across it.
                            let (along, across) = match axis.dir.k() {
                                0 => (by.0, by.1),
                                1 => (by.1, by.0),
                                2 => (-by.0, by.1),
                                _ => (-by.1, by.0),
                            };
                            if across != 0 {
                                refusals.push(text!(
                                    "refusal-layout-shift-across",
                                    tag(tx, row.device),
                                    rail_in_sentence(&q, rail)
                                ));
                                continue;
                            }
                            if along == 0 {
                                continue;
                            }
                            let items = rail_items(&q, rail);
                            let Some(own) = items.iter().find(|i| i.placement == Some(p)).cloned() else {
                                continue;
                            };
                            let others: Vec<RailItem> = items
                                .into_iter()
                                .filter(|i| !i.placement.is_some_and(|x| moving.contains(&x)))
                                .collect();
                            if let Some(why) = rail_stop(tx, &q, rail, axis.length, &own, &others, along) {
                                refusals.push(why);
                                continue;
                            }
                            let Ok(s) = i64::try_from(i128::from(row.pose.t[0].0) + along) else {
                                continue;
                            };
                            let mut pose = row.pose;
                            pose.t[0] = Nm(s);
                            writes.push(Write::Placement(p, pose));
                        }
                        CarrierRef::Unknown(_) => {}
                    }
                }
            }
        }
        first_refusal(tx, refusals)?;
        write(tx, writes)?;
        Ok(Outcome::default())
    }
}

/// Moves what stands on `surface` by `(dx, dy)` in its frame, unchecked: each carrier's path (what stands on a rail goes
/// with it), each placement on the surface itself and each hole or gland (`layout.enclosure.set_part`, which keeps them
/// where they are measured from the datum corner while the sheet changes its size).
pub(super) fn shift_on_surface(
    tx: &mut TxBuilder<'_>,
    surface: Id<MountingSurface>,
    dx: Nm,
    dy: Nm,
) -> Result<(), CmdError> {
    let by = (i128::from(dx.0), i128::from(dy.0));
    let mut writes = Vec::new();
    for c in tx.carriers_of_surface(surface) {
        if let Some(row) = tx.get::<Carrier>(c)
            && let Some(path) = row.path.iter().map(|p| moved(*p, by)).collect()
        {
            writes.push(Write::Carrier(c, path));
        }
    }
    for p in tx.placements_on_surface(surface) {
        if let Some(row) = tx.get::<Placement>(p)
            && let Some(t) = moved(Pt2::new(row.pose.t[0], row.pose.t[1]), by)
        {
            let mut pose = row.pose;
            pose.t[0] = t.x;
            pose.t[1] = t.y;
            writes.push(Write::Placement(p, pose));
        }
    }
    let features: Vec<Id<SurfaceFeature>> = (tx.iter::<SurfaceFeature>().into_iter())
        .filter(|f| f.surface == surface)
        .map(|f| f.id)
        .collect();
    for f in features {
        if let Some(row) = tx.get::<SurfaceFeature>(f)
            && let Some(at) = moved(row.at, by)
        {
            writes.push(Write::Feature(f, at));
        }
    }
    write(tx, writes)
}

/// `layout.centre` (`CentreThings`, doc 12-3d §12.6): gives every thing named the centre `x`, `y` from its surface's
/// datum corner, one measure for all (a measure not given keeps each thing's own); the centre typed for one thing in
/// Properties is the same command. A placement's pose and a hole's or a gland's centre move by what their centre moves,
/// checked as `layout.move` and `layout.feature.edit` check them. Refused in words: neither `x` nor `y`, a thing that
/// does not stand free on a face (a device on a rail, a rail, a duct), a hole that would leave its sheet. One step.
/// Outcome: none.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CentreThings {
    /// The things: placements on a surface itself, holes and glands, by their IDs.
    #[schemars(with = "Vec<UuidS>")]
    pub things: Vec<Id<()>>,
    /// The centre's X from the datum corner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub x: Option<Nm>,
    /// The centre's Y from the datum corner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<NmS>")]
    pub y: Option<Nm>,
}

impl Command for CentreThings {
    const NAME: &'static str = "layout.centre";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.x.is_none() && self.y.is_none() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/x",
                text!("refusal-layout-centre-none"),
            ));
        }
        let q = Q::new(tx.base_model());
        let mut writes = Vec::new();
        for (record, surface) in things_of(tx, &q, Self::NAME, &self.things)? {
            let Some(s) = q.table::<MountingSurface>().get(surface).cloned() else {
                continue;
            };
            // Its centre in the surface's frame, and how it is held.
            let now = match record {
                ThingRecord::Placement(p) => {
                    let row = q.table::<Placement>().get(p).cloned();
                    match row.as_ref().map(|r| &r.carrier) {
                        Some(CarrierRef::Carrier(rail)) => {
                            return tx.reject(text!(
                                "refusal-layout-centre-on-rail",
                                thing_words(tx, &q, record),
                                rail_in_sentence(&q, *rail)
                            ));
                        }
                        _ => q
                            .get::<PlacementGeometry>(p)
                            .as_ref()
                            .as_ref()
                            .map(|g| ew_derive::layout::centre_from_datum(&q, &s, g.footprint)),
                    }
                }
                ThingRecord::Feature(f) => q
                    .table::<SurfaceFeature>()
                    .get(f)
                    .map(|r| from_datum(&q, &s, (i128::from(r.at.x.0), i128::from(r.at.y.0)))),
                ThingRecord::Carrier(_) => {
                    return tx.reject(text!(
                        "refusal-layout-centre-carrier",
                        thing_words(tx, &q, record)
                    ));
                }
            };
            let Some(now) = now else { continue };
            let to = (
                self.x.map_or(now.0, |x| i128::from(x.0)),
                self.y.map_or(now.1, |y| i128::from(y.0)),
            );
            let (a, b) = (from_centre(&q, &s, now), from_centre(&q, &s, to));
            let by = (b.0 - a.0, b.1 - a.1);
            match record {
                ThingRecord::Placement(p) => {
                    let Some(row) = q.table::<Placement>().get(p).cloned() else {
                        continue;
                    };
                    let Some(t) = moved(Pt2::new(row.pose.t[0], row.pose.t[1]), by) else {
                        return tx.reject(text!(
                            "refusal-layout-shift-off",
                            tag(tx, row.device),
                            surface_words(&q, surface)
                        ));
                    };
                    let mut pose = row.pose;
                    pose.t[0] = t.x;
                    pose.t[1] = t.y;
                    let on = target(tx, Self::NAME, "/things", row.carrier.clone())?;
                    check_pose_on(tx, &on, &pose)?;
                    writes.push(Write::Placement(p, pose));
                }
                ThingRecord::Feature(f) => {
                    let Some(row) = q.table::<SurfaceFeature>().get(f) else {
                        continue;
                    };
                    let Some(at) = moved(row.at, by) else {
                        return tx.reject(text!(
                            "refusal-layout-shift-off",
                            feature_words(tx, &q, f),
                            surface_words(&q, surface)
                        ));
                    };
                    on_sheet(Self::NAME, &s, at)?;
                    writes.push(Write::Feature(f, at));
                }
                ThingRecord::Carrier(_) => {}
            }
        }
        write(tx, writes)?;
        Ok(Outcome::default())
    }
}
