// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The things on a face (doc 12 §2.9, doc 12-3d §12.6) on the sample: a free thing's centre is the one the hole table
//! prints, a centre typed and read back under each datum corner is the same place, `layout.centre` gives one measure
//! and keeps the other, `layout.shift` moves all the things named or none, and a rail takes its devices along.

use crate::common;

use ew_api::{AnyCommand, Origin, Session};
use ew_derive::layout::{Owner, SurfaceFeatures, ThingRecord, face_things, from_datum};
use ew_ids::Id;
use ew_schema::{Carrier, CarrierKind, CarrierRef, MountingSurface, Placement, SurfaceFeature};
use serde_json::json;

const MM: i128 = 1_000_000;

/// The placement of the device printed as `tag`.
fn placement_of(s: &Session, tag: &str) -> Id<Placement> {
    let device = s.resolve_reference(tag).expect(tag);
    s.query()
        .table::<Placement>()
        .iter()
        .find(|(_, p)| p.device.as_uuid() == device)
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("{tag}'s placement"))
}

/// The gland of the cable printed as `tag`.
fn gland_of(s: &Session, tag: &str) -> Id<SurfaceFeature> {
    let cable = s.resolve_reference(tag).expect(tag);
    s.query()
        .table::<SurfaceFeature>()
        .iter()
        .find(|(_, f)| f.cable.is_some_and(|c| c.as_uuid() == cable))
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("{tag}'s gland"))
}

/// The surface a placement stands on itself.
fn surface_of(s: &Session, p: Id<Placement>) -> Id<MountingSurface> {
    match s
        .query()
        .table::<Placement>()
        .get(p)
        .expect("the placement")
        .carrier
    {
        CarrierRef::Surface(x) => x,
        _ => panic!("not on a surface itself"),
    }
}

/// The centre of `record` from its surface's datum, as `face_things` gives it.
fn centre(s: &Session, surface: Id<MountingSurface>, record: ThingRecord) -> Option<(i128, i128)> {
    face_things(&s.query(), surface)
        .into_iter()
        .find(|t| t.record == record)
        .and_then(|t| t.centre)
}

fn run(s: &mut Session, name: &str, params: serde_json::Value) {
    s.execute(&AnyCommand {
        name: name.into(),
        params: params.clone(),
    })
    .unwrap_or_else(|e| panic!("{name} {params}: {e:?}"));
}

fn refused(s: &mut Session, name: &str, params: serde_json::Value) -> String {
    match s.execute(&AnyCommand {
        name: name.into(),
        params: params.clone(),
    }) {
        Err(e) => format!("{e}"),
        Ok(_) => panic!("{name} {params} was done"),
    }
}

/// The poses of the placements and the centres of the features, to compare a model before and after.
fn layout_state(s: &Session) -> (Vec<String>, Vec<String>, Vec<String>) {
    let q = s.query();
    let mut p: Vec<String> = q
        .table::<Placement>()
        .iter()
        .map(|(id, p)| format!("{id} {:?}", p.pose))
        .collect();
    let mut f: Vec<String> = q
        .table::<SurfaceFeature>()
        .iter()
        .map(|(id, f)| format!("{id} {:?}", f.at))
        .collect();
    let mut c: Vec<String> = q
        .table::<Carrier>()
        .iter()
        .map(|(id, c)| format!("{id} {:?}", c.path))
        .collect();
    p.sort();
    f.sort();
    c.sort();
    (p, f, c)
}

/// -102S1 in the door and -101W1's gland in the bottom stand where the hole table puts their holes.
#[test]
fn a_free_thing_s_centre_is_the_centre_the_hole_table_prints() {
    let s = common::sample();
    let q = s.query();
    let s1 = placement_of(&s, "-102S1");
    let door = surface_of(&s, s1);
    let sheet = q.table::<MountingSurface>().get(door).unwrap().clone();
    let holes = q.get::<SurfaceFeatures>(door);
    let cut_out = holes
        .iter()
        .find(|h| {
            h.owners
                .iter()
                .any(|o| matches!(o, Owner::Placement { p, .. } if *p == s1))
        })
        .expect("-102S1's cut-out");
    let printed = from_datum(
        &q,
        &sheet,
        (i128::from(cut_out.at.x.0), i128::from(cut_out.at.y.0)),
    );
    assert_eq!(centre(&s, door, ThingRecord::Placement(s1)), Some(printed));
    assert_eq!(printed, (270 * MM, 480 * MM));

    let w1 = gland_of(&s, "-101W1");
    let bottom = q.table::<SurfaceFeature>().get(w1).unwrap().surface;
    let sheet = q.table::<MountingSurface>().get(bottom).unwrap().clone();
    let hole = q
        .get::<SurfaceFeatures>(bottom)
        .iter()
        .find(|h| h.owners.contains(&Owner::ByHand { feature: w1 }))
        .expect("-101W1's hole")
        .clone();
    let printed = from_datum(&q, &sheet, (i128::from(hole.at.x.0), i128::from(hole.at.y.0)));
    assert_eq!(centre(&s, bottom, ThingRecord::Feature(w1)), Some(printed));
    assert_eq!(printed, (80 * MM, 125 * MM));
}

/// Under each of the four datum corners the centre read is the centre typed: typed again it moves nothing, typed 10 mm
/// over and 5 mm up it reads so.
#[test]
fn a_centre_typed_reads_back_the_same_from_each_datum_corner() {
    let mut s = common::sample();
    let s1 = placement_of(&s, "-102S1");
    let door = surface_of(&s, s1);
    let thing = ThingRecord::Placement(s1);
    for corner in ["bottom_left", "bottom_right", "top_left", "top_right"] {
        run(
            &mut s,
            "layout.surface.edit",
            json!({"surface": door.to_string(), "datum": corner}),
        );
        let (x, y) = centre(&s, door, thing).expect("a centre");
        let before = layout_state(&s);
        run(
            &mut s,
            "layout.centre",
            json!({"things": [s1.to_string()], "x": x as i64, "y": y as i64}),
        );
        assert_eq!(layout_state(&s), before, "{corner}");
        let to = (x + 10 * MM, y + 5 * MM);
        run(
            &mut s,
            "layout.centre",
            json!({"things": [s1.to_string()], "x": to.0 as i64, "y": to.1 as i64}),
        );
        assert_eq!(centre(&s, door, thing), Some(to), "{corner}");
    }
}

/// One measure given keeps the other; a thing on a rail is refused in words and nothing changes.
#[test]
fn a_centre_x_alone_keeps_y_and_a_rail_device_is_refused() {
    let mut s = common::sample();
    let s1 = placement_of(&s, "-102S1");
    let door = surface_of(&s, s1);
    let (_, y) = centre(&s, door, ThingRecord::Placement(s1)).unwrap();
    run(
        &mut s,
        "layout.centre",
        json!({"things": [s1.to_string()], "x": 370_000_000}),
    );
    assert_eq!(centre(&s, door, ThingRecord::Placement(s1)), Some((370 * MM, y)));
    let before = layout_state(&s);
    // -101W2's stud stands free on the plate beside -101F1 on rail 1.
    let stud = placement_of(&s, "-101W2");
    let f1 = placement_of(&s, "-101F1");
    let words = refused(
        &mut s,
        "layout.centre",
        json!({"things": [stud.to_string(), f1.to_string()], "x": 100_000_000}),
    );
    assert!(words.contains("-101F1") && words.contains("rail 1"), "{words}");
    assert_eq!(layout_state(&s), before);
}

/// Everything on the bottom moves 10 mm down together and one undo puts it back.
#[test]
fn the_things_of_the_bottom_move_together_and_one_undo_puts_them_back() {
    let mut s = common::sample();
    let w1 = gland_of(&s, "-101W1");
    let bottom = s.query().table::<SurfaceFeature>().get(w1).unwrap().surface;
    let things = face_things(&s.query(), bottom);
    assert!(things.len() > 1);
    let before: Vec<_> = things.iter().map(|t| (t.record, t.centre.unwrap())).collect();
    let ids: Vec<String> = things
        .iter()
        .map(|t| ew_api::output::thing_uuid(t.record).to_string())
        .collect();
    let state = layout_state(&s);
    run(
        &mut s,
        "layout.shift",
        json!({"things": ids, "by": [0, -10_000_000]}),
    );
    for (record, (x, y)) in &before {
        assert_eq!(centre(&s, bottom, *record), Some((*x, y - 10 * MM)));
    }
    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(layout_state(&s), state);
}

/// A device on a rail without its rail moves along it only: across, or into its neighbour, nothing moves; with its rail
/// the rail's path moves and the devices keep their poses on it.
#[test]
fn a_rail_device_moves_along_its_rail_or_with_it() {
    let mut s = common::sample();
    let f1 = placement_of(&s, "-101F1");
    let rail = match s.query().table::<Placement>().get(f1).unwrap().carrier {
        CarrierRef::Carrier(c) => c,
        _ => panic!("-101F1 on a rail"),
    };
    let s1 = placement_of(&s, "-102S1");
    let before = layout_state(&s);
    let words = refused(
        &mut s,
        "layout.shift",
        json!({"things": [f1.to_string()], "by": [0, 5_000_000]}),
    );
    assert!(words.contains("-101F1") && words.contains("along"), "{words}");
    assert_eq!(layout_state(&s), before);
    // Of two surfaces.
    let words = refused(
        &mut s,
        "layout.shift",
        json!({"things": [f1.to_string(), s1.to_string()], "by": [5_000_000, 0]}),
    );
    assert!(words.contains("more than one face"), "{words}");
    // Far along the rail: its neighbour stops it.
    let words = refused(
        &mut s,
        "layout.shift",
        json!({"things": [f1.to_string()], "by": [400_000_000, 0]}),
    );
    assert!(words.contains("Nothing moved: -101F1"), "{words}");
    assert_eq!(layout_state(&s), before);
    // The rail with everything on it.
    let poses: Vec<String> = s
        .query()
        .table::<Placement>()
        .iter()
        .filter(|(_, p)| p.carrier == CarrierRef::Carrier(rail))
        .map(|(id, p)| format!("{id} {:?}", p.pose))
        .collect();
    let path = s.query().table::<Carrier>().get(rail).unwrap().path.clone();
    let mut ids = vec![rail.to_string()];
    ids.extend(poses.iter().map(|p| p.split(' ').next().unwrap().to_owned()));
    run(
        &mut s,
        "layout.shift",
        json!({"things": ids, "by": [0, 5_000_000]}),
    );
    let q = s.query();
    let after: Vec<String> = q
        .table::<Placement>()
        .iter()
        .filter(|(_, p)| p.carrier == CarrierRef::Carrier(rail))
        .map(|(id, p)| format!("{id} {:?}", p.pose))
        .collect();
    assert_eq!(after, poses);
    let moved = &q.table::<Carrier>().get(rail).unwrap().path;
    assert_eq!(
        moved.iter().map(|p| p.y.0 - 5_000_000).collect::<Vec<_>>(),
        path.iter().map(|p| p.y.0).collect::<Vec<_>>()
    );
    assert_eq!(q.table::<Carrier>().get(rail).unwrap().kind, CarrierKind::Rail);
}
