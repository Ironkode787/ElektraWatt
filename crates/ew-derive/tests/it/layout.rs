// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The layout queries on a small fixture: the mountable predicate case by case, `unplaced`,
//! `placement_geometry` on a horizontal and a vertical rail, flipped, on the surface turned 270°, unknown and on a
//! duct, `rail_occupancy` and `carrier_geometry`.

use crate::common;

use common::{Fx, id, uid};
use ew_derive::Q;
use ew_derive::layout::{
    CarrierGeometry, Exempt, MountAs, Mountability, Mountable, PlacementGeometry, RailOccupancy, Unplaced,
    UnplacedUse,
};
use ew_schema::{PartRef, PartUse};
use ew_units::{Nm, Pt2, Rect};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

const LOC_A: u128 = 0x10;
const LOC_B: u128 = 0x11;
const FN_MCB: u128 = 0x500;
const FN_PE: u128 = 0x501;
const P_MCB: u128 = 0x600; // TS 35, 18 × 90 mm, centre clip
const P_BARE: u128 = 0x601; // no mech
const P_PARENT: u128 = 0x602; // on_parent
const P_SCREW: u128 = 0x603; // screw, 50 × 120 mm
const SPACE: u128 = 0x20;
const ENCLOSURE: u128 = 0x21;
const SURFACE: u128 = 0x22;
const RAIL_H: u128 = 0x23; // (0, 0) → (500, 0) mm
const RAIL_V: u128 = 0x24; // (0, 0) → (0, 500) mm
const DUCT: u128 = 0x25; // (0, 600) → (400, 600) → (400, 900) mm, 40 × 60

const D_MCB: u128 = 0xd1; // case 5, on RAIL_H at s = 100
const D_BARE: u128 = 0xd2; // case 7, unplaced
const D_PARENT: u128 = 0xd3; // case 6
const D_PE: u128 = 0xd4; // case 8
const D_NOPART: u128 = 0xd5; // case 9, unplaced
const D_ELSEWHERE: u128 = 0xd6; // case 1 (location B has no space)
const D_MCB_V: u128 = 0xd7; // case 5, on RAIL_V at s = 100
const D_NOFN: u128 = 0xd8; // case 4, no functions
const D_SCREW: u128 = 0xd9; // case 5, on the surface at (200, 300) turned 270°
const D_UNKNOWN: u128 = 0xda; // case 9, on RAIL_H at s = 300
const D_ON_DUCT: u128 = 0xdb; // case 5, a placement on the duct
const D_ENCLOSURE: u128 = 0xe0; // case 2

const PL_MCB: u128 = 0xf1;
const PL_MCB_V: u128 = 0xf7;
const PL_SCREW: u128 = 0xf9;
const PL_UNKNOWN: u128 = 0xfa;
const PL_ON_DUCT: u128 = 0xfb;

fn mm(v: i64) -> i64 {
    v * MM
}

fn pose(t: [i64; 2], k: u8) -> Value {
    json!({"t": [t[0], t[1], 0], "q": ew_derive::layout::Quarter::new(k).quat()})
}

fn part(fx: &mut Fx, n: u128, number: &str, mech: Option<Value>) {
    let mut item = json!({
        "meta": {"key": number}, "part_number": number,
        "manufacturer": {"library": uid(common::LIBRARY), "item": uid(0x9000), "version_req": "^1"},
    });
    if let Some(m) = mech {
        item["mech"] = m;
    }
    fx.lib_item("part", n, item);
}

fn device(
    fx: &mut Fx,
    n: u128,
    letter: &str,
    counter: u32,
    loc: u128,
    parts: &[u128],
    function: Option<u128>,
) {
    fx.device(n, letter, Some(counter))
        .with("structure", json!({"location": uid(loc)}));
    if !parts.is_empty() {
        let uses: Vec<Value> = parts
            .iter()
            .map(|p| json!({"part": {"copy": uid(*p)}, "qty": "1"}))
            .collect();
        fx.with("parts", json!(uses));
    }
    if let Some(def) = function {
        fx.function(n + 0x1000, Some(n), def, true);
    }
}

fn place(fx: &mut Fx, n: u128, device: u128, on: Value, pose: Value) {
    fx.push(json!({"$k": "placement", "id": uid(n), "device": uid(device), "carrier": on, "pose": pose}));
}

/// The fixture; `flip` turns D_MCB's placement by 180°.
fn fixture(flip: bool) -> Fx {
    let mut fx = Fx::new();
    fx.node(LOC_A, "location", "A", None)
        .node(LOC_B, "location", "B", None)
        .fndef(
            FN_MCB,
            ["Protection", "Overcurrent", "CircuitBreaker"],
            &[(1, "1"), (2, "2")],
        )
        .fndef(FN_PE, ["EarthingBar", "ProtectiveEarth", "Point"], &[(1, "PE")]);
    part(
        &mut fx,
        P_MCB,
        "MCB",
        Some(json!({"width": mm(18), "height": mm(90), "mount_kind": "ts35x7_5"})),
    );
    part(&mut fx, P_BARE, "BARE", None);
    part(
        &mut fx,
        P_PARENT,
        "PLUG",
        Some(json!({"mount_kind": "on_parent"})),
    );
    part(
        &mut fx,
        P_SCREW,
        "HEATER",
        Some(json!({"width": mm(50), "height": mm(120), "mount_kind": "screw"})),
    );
    device(&mut fx, D_ENCLOSURE, "U", 1, LOC_A, &[], None);
    device(&mut fx, D_MCB, "F", 1, LOC_A, &[P_MCB], Some(FN_MCB));
    device(&mut fx, D_BARE, "K", 2, LOC_A, &[P_BARE], Some(FN_MCB));
    device(&mut fx, D_PARENT, "X", 3, LOC_A, &[P_PARENT], Some(FN_MCB));
    device(&mut fx, D_PE, "X", 4, LOC_A, &[], Some(FN_PE));
    device(&mut fx, D_NOPART, "K", 5, LOC_A, &[], Some(FN_MCB));
    device(&mut fx, D_ELSEWHERE, "F", 6, LOC_B, &[P_MCB], Some(FN_MCB));
    device(&mut fx, D_MCB_V, "F", 7, LOC_A, &[P_MCB], Some(FN_MCB));
    device(&mut fx, D_NOFN, "F", 8, LOC_A, &[P_MCB], None);
    device(&mut fx, D_SCREW, "E", 9, LOC_A, &[P_SCREW], Some(FN_MCB));
    device(&mut fx, D_UNKNOWN, "S", 10, LOC_A, &[], Some(FN_MCB));
    device(&mut fx, D_ON_DUCT, "F", 11, LOC_A, &[P_MCB], Some(FN_MCB));
    let identity = pose([0, 0], 0);
    fx.push(json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC_A)}))
        .push(
            json!({"$k": "enclosure", "id": uid(ENCLOSURE), "space": uid(SPACE), "device": uid(D_ENCLOSURE),
                     "pose": identity}),
        )
        .push(
            json!({"$k": "mounting_surface", "id": uid(SURFACE), "enclosure": uid(ENCLOSURE), "kind": "plate",
                     "frame": identity}),
        )
        .push(
            json!({"$k": "carrier", "id": uid(RAIL_H), "surface": uid(SURFACE), "kind": "rail",
                     "path": [[0, 0], [mm(500), 0]], "params": {"rail": {"profile": "ts35x7_5"}}}),
        )
        .push(
            json!({"$k": "carrier", "id": uid(RAIL_V), "surface": uid(SURFACE), "kind": "rail",
                     "path": [[0, 0], [0, mm(500)]], "params": {"rail": {"profile": "ts35x7_5"}}}),
        )
        .push(
            json!({"$k": "carrier", "id": uid(DUCT), "surface": uid(SURFACE), "kind": "duct",
                     "path": [[0, mm(600)], [mm(400), mm(600)], [mm(400), mm(900)]],
                     "params": {"duct": {"width": mm(40), "height": mm(60)}}}),
        );
    let rail = |c: u128| json!({"carrier": uid(c)});
    place(
        &mut fx,
        PL_MCB,
        D_MCB,
        rail(RAIL_H),
        pose([mm(100), 0], if flip { 2 } else { 0 }),
    );
    place(&mut fx, PL_MCB_V, D_MCB_V, rail(RAIL_V), pose([mm(100), 0], 0));
    place(
        &mut fx,
        PL_SCREW,
        D_SCREW,
        json!({"surface": uid(SURFACE)}),
        pose([mm(200), mm(300)], 3),
    );
    place(
        &mut fx,
        PL_UNKNOWN,
        D_UNKNOWN,
        rail(RAIL_H),
        pose([mm(300), 0], 0),
    );
    place(&mut fx, PL_ON_DUCT, D_ON_DUCT, rail(DUCT), pose([mm(10), 0], 0));
    fx
}

fn rect(a: (i64, i64), b: (i64, i64)) -> Rect {
    Rect::from_points(
        Pt2::new(Nm(mm(a.0)), Nm(mm(a.1))),
        Pt2::new(Nm(mm(b.0)), Nm(mm(b.1))),
    )
}

fn footprint(q: &Q, p: u128) -> (Rect, bool) {
    let g = q.get::<PlacementGeometry>(id(p));
    let g = g.as_ref().as_ref().expect("a geometry");
    (g.footprint, g.unknown)
}

#[test]
fn the_mountable_predicate_case_by_case() {
    let m = fixture(false).build();
    let q = Q::new(&m);
    let of = |d: u128| q.get::<Mountable>(id(d)).as_ref().clone();
    let mountable = |how, primary: Option<u128>| Mountability::Mountable {
        how,
        primary: primary.map(|p| part_use(p, None)),
        uses: primary.map(|p| part_use(p, None)).into_iter().collect(),
    };
    assert_eq!(of(D_ELSEWHERE), Mountability::NotConsidered, "case 1");
    assert_eq!(of(D_ENCLOSURE), Mountability::Exempt(Exempt::Layout), "case 2");
    assert_eq!(of(D_NOFN), Mountability::Exempt(Exempt::NoFunctions), "case 4");
    assert_eq!(of(D_MCB), mountable(MountAs::Part, Some(P_MCB)), "case 5");
    assert_eq!(
        of(D_SCREW),
        mountable(MountAs::Part, Some(P_SCREW)),
        "case 5, screw"
    );
    assert_eq!(of(D_PARENT), Mountability::Exempt(Exempt::WithParent), "case 6");
    assert_eq!(
        of(D_BARE),
        mountable(MountAs::PartWithoutMountKind, Some(P_BARE)),
        "case 7"
    );
    assert_eq!(of(D_PE), Mountability::Exempt(Exempt::PePoint), "case 8");
    assert_eq!(of(D_NOPART), mountable(MountAs::NoPart, None), "case 9");
    assert_eq!(of(0x9999), Mountability::NotConsidered, "a missing device");
}

#[test]
fn unplaced_lists_the_mountable_devices_without_a_placement_in_tag_order() {
    let m = fixture(false).build();
    let q = Q::new(&m);
    let list: Vec<UnplacedUse> = q.get::<Unplaced>(id(SPACE)).as_ref().clone();
    // D_ELSEWHERE is of location B; the placed devices, the exempt ones and the enclosure are out. A device is listed
    // with its part use to place, a device without parts without one; each waits itself.
    let waits = |d: u128, part: Option<PartUse>| UnplacedUse {
        device: id(d),
        part,
        device_waits: true,
    };
    assert_eq!(
        list,
        vec![waits(D_BARE, Some(part_use(P_BARE, None))), waits(D_NOPART, None)]
    );
    assert!(
        q.get::<Unplaced>(id(0x9999)).is_empty(),
        "a missing space lists nothing"
    );
}

/// A door handle's part: a further part to place, in a door's cut-out.
const P_HANDLE: u128 = 0x604;

/// A device with a primary part (the MCB) and a further part to place (a door handle), placed by `placements` (each
/// `Some(part)` names its part, `None` none), and what Unplaced lists of it.
fn listed_of_two(placements: &[Option<u128>]) -> Vec<Option<PartRef>> {
    const D_TWO: u128 = 0xdc;
    let mut fx = fixture(false);
    part(
        &mut fx,
        P_HANDLE,
        "HANDLE",
        Some(json!({"width": mm(65), "height": mm(65), "mount_kind": "door_cutout"})),
    );
    device(&mut fx, D_TWO, "Q", 12, LOC_A, &[P_MCB, P_HANDLE], Some(FN_MCB));
    for (i, part) in placements.iter().enumerate() {
        let mut p = json!({"$k": "placement", "id": uid(0xfc + i as u128), "device": uid(D_TWO),
            "carrier": {"surface": uid(SURFACE)}, "pose": pose([mm(400), mm(300 + 100 * i as i64)], 0)});
        if let Some(c) = part {
            p["part"] = json!({"copy": uid(*c)});
        }
        fx.push(p);
    }
    let m = fx.build();
    let q = Q::new(&m);
    q.get::<Unplaced>(id(SPACE))
        .iter()
        .filter(|w| w.device == id(D_TWO))
        .map(|w| w.part.as_ref().map(|u| u.part.clone()))
        .collect()
}

/// A part use of the copy `p` with the added-part number `added`, quantity 1.
fn part_use(p: u128, added: Option<u16>) -> PartUse {
    PartUse {
        part: PartRef::new(id(p)),
        qty: ew_units::Dec3::ONE,
        added,
        extra: Default::default(),
    }
}

/// A placement that names no part, as every placement of a project made before part uses were told apart, places the
/// device's primary part use: an existing project reads its devices as placed as it did.
#[test]
fn a_placement_without_a_part_places_the_primary_part_use() {
    assert_eq!(listed_of_two(&[None]), vec![Some(PartRef::new(id(P_HANDLE)))]);
}

/// The further part placed first (a main switch's door handle before the switch) places that part alone: the primary
/// part use stays listed until a placement of it comes.
#[test]
fn a_further_part_placed_first_leaves_the_primary_part_use_listed() {
    assert_eq!(
        listed_of_two(&[Some(P_HANDLE)]),
        vec![Some(PartRef::new(id(P_MCB)))]
    );
    assert!(listed_of_two(&[Some(P_HANDLE), Some(P_MCB)]).is_empty());
    assert!(listed_of_two(&[Some(P_HANDLE), None]).is_empty());
}

#[test]
fn footprints_on_rails_on_the_surface_unknown_and_on_a_duct() {
    let m = fixture(false).build();
    let q = Q::new(&m);
    // Horizontal rail: the centre clip (9, 45) at (100, 0).
    assert_eq!(footprint(&q, PL_MCB), (rect((91, -45), (109, 45)), false));
    // Vertical rail: the part turns 90°, the clip point at (0, 100).
    assert_eq!(footprint(&q, PL_MCB_V), (rect((-45, 91), (45, 109)), false));
    // The surface, origin (200, 300) turned 270°: W × H becomes H × W below the origin.
    assert_eq!(footprint(&q, PL_SCREW), (rect((200, 250), (320, 300)), false));
    // No part: the unknown 20 × 20 mm square about the clip point (300, 0).
    assert_eq!(footprint(&q, PL_UNKNOWN), (rect((290, -10), (310, 10)), true));
    // A duct carries no placements: no geometry.
    assert!(q.get::<PlacementGeometry>(id(PL_ON_DUCT)).is_none());
    // Flipped by 180° the centre-clipped part covers the same rectangle.
    let flipped = fixture(true).build();
    let fq = Q::new(&flipped);
    assert_eq!(footprint(&fq, PL_MCB), footprint(&q, PL_MCB));
    let g = fq.get::<PlacementGeometry>(id(PL_MCB));
    assert_eq!(g.as_ref().as_ref().map(|g| g.turn.k()), Some(2));
}

#[test]
fn rail_occupancy_and_carrier_geometry() {
    let m = fixture(false).build();
    let q = Q::new(&m);
    let occ = q.get::<RailOccupancy>(id(RAIL_H));
    let intervals: Vec<_> = occ.iter().map(|o| (o.s0, o.s1, o.placement, o.unknown)).collect();
    let i = |a: i64, b: i64| (i128::from(mm(a)), i128::from(mm(b)));
    assert_eq!(
        intervals,
        vec![
            (i(91, 109).0, i(91, 109).1, id(PL_MCB), false),
            (i(290, 310).0, i(290, 310).1, id(PL_UNKNOWN), true),
        ]
    );
    let v = q.get::<RailOccupancy>(id(RAIL_V));
    assert_eq!(
        v.iter().map(|o| (o.s0, o.s1)).collect::<Vec<_>>(),
        vec![i(91, 109)]
    );
    assert!(
        q.get::<RailOccupancy>(id(DUCT)).is_empty(),
        "a duct has no occupancy"
    );

    let rail = q.get::<CarrierGeometry>(id(RAIL_H));
    let rail = rail.as_ref().as_ref().expect("a rail geometry");
    assert_eq!(rail.length, Some(i128::from(mm(500))));
    assert_eq!(rail.outline.len(), 1);
    assert_eq!(rail.outline[0].min(), Pt2::new(Nm::ZERO, Nm(-17_500_000)));
    let duct = q.get::<CarrierGeometry>(id(DUCT));
    let duct = duct.as_ref().as_ref().expect("a duct geometry");
    assert_eq!(duct.length, Some(i128::from(mm(700))));
    assert_eq!(
        duct.outline,
        vec![rect((0, 580), (380, 620)), rect((380, 580), (420, 900))]
    );
    assert!(q.get::<CarrierGeometry>(id(0x9999)).is_none());
}

#[test]
fn ducts_butt_joint_with_vertical_longest_and_horizontal_shortest() {
    let interior_overlap = |a: Rect, b: Rect| {
        a.min().x < b.max().x && b.min().x < a.max().x && a.min().y < b.max().y && b.min().y < a.max().y
    };
    let mut fx = fixture(false);
    // Corner and T-junction of separate ducts on the same surface (different widths too):
    // DUCT_V: vertical x=100, y=100..500, width 60 (x in [70, 130])
    // DUCT_H_CORNER: horizontal y=500, x=100..400, width 40 (y in [480, 520]) -> meets DUCT_V at top corner (100, 500)
    // DUCT_H_TEE: horizontal y=300, x=100..300, width 40 (y in [280, 320]) -> T-junctions into DUCT_V's right wall
    // DUCT_U: U-shaped polyline (600, 100)->(600, 400)->(800, 400)->(800, 100), width 40
    const DUCT_V: u128 = 0x2a;
    const DUCT_H_CORNER: u128 = 0x2b;
    const DUCT_H_TEE: u128 = 0x2c;
    const DUCT_U: u128 = 0x2d;
    let push_duct = |fx: &mut Fx, n: u128, path: &[(i64, i64)], w: i64| {
        let path: Vec<Value> = path.iter().map(|(u, v)| json!([mm(*u), mm(*v)])).collect();
        fx.push(json!({
            "$k": "carrier", "id": uid(n), "surface": uid(SURFACE), "kind": "duct",
            "path": path, "params": {"duct": {"width": mm(w), "height": mm(60)}},
        }));
    };
    push_duct(&mut fx, DUCT_V, &[(100, 100), (100, 500)], 60);
    push_duct(&mut fx, DUCT_H_CORNER, &[(100, 500), (400, 500)], 40);
    push_duct(&mut fx, DUCT_H_TEE, &[(100, 300), (300, 300)], 40);
    push_duct(
        &mut fx,
        DUCT_U,
        &[(600, 100), (600, 400), (800, 400), (800, 100)],
        40,
    );
    let m = fx.build();
    let q = Q::new(&m);

    let v = q.get::<CarrierGeometry>(id(DUCT_V)).as_ref().clone().unwrap();
    let hc = q
        .get::<CarrierGeometry>(id(DUCT_H_CORNER))
        .as_ref()
        .clone()
        .unwrap();
    let ht = q.get::<CarrierGeometry>(id(DUCT_H_TEE)).as_ref().clone().unwrap();
    // Vertical extends by +half_other_width (+20) to y=520: length 420 mm.
    assert_eq!(v.outline, vec![rect((70, 100), (130, 520))]);
    assert_eq!(v.length, Some(i128::from(mm(420))));
    // Horizontal corner retracts by -half_vertical_width (-30) to x=130: length 270 mm.
    assert_eq!(hc.outline, vec![rect((130, 480), (400, 520))]);
    assert_eq!(hc.length, Some(i128::from(mm(270))));
    // Horizontal T-junction retracts by -half_vertical_width (-30) to x=130: length 170 mm.
    assert_eq!(ht.outline, vec![rect((130, 280), (300, 320))]);
    assert_eq!(ht.length, Some(i128::from(mm(170))));
    assert!(!interior_overlap(v.outline[0], hc.outline[0]));
    assert!(!interior_overlap(v.outline[0], ht.outline[0]));

    // U-shaped polyline: both verticals extend to y=420 (420-100 = 320), horizontal retracts both ends (620..780).
    let u = q.get::<CarrierGeometry>(id(DUCT_U)).as_ref().clone().unwrap();
    assert_eq!(
        u.outline,
        vec![
            rect((580, 100), (620, 420)),
            rect((620, 380), (780, 420)),
            rect((780, 100), (820, 420)),
        ]
    );
    assert_eq!(u.length, Some(i128::from(mm(320 + 160 + 320))));
    assert!(!interior_overlap(u.outline[0], u.outline[1]));
    assert!(!interior_overlap(u.outline[1], u.outline[2]));

    // The fixing holes stand on the pieces as they are cut, 25 mm from their ends, each piece in the path's direction.
    let holes = |n: u128| -> Vec<Pt2> {
        ew_derive::layout::carrier_fixings(&q, id(n))
            .into_iter()
            .map(|(at, _)| at)
            .collect()
    };
    let at = |u: i64, v: i64| Pt2::new(Nm(mm(u)), Nm(mm(v)));
    assert_eq!(holes(DUCT_H_CORNER), [at(155, 500), at(375, 500)]);
    assert_eq!(holes(DUCT_V), [at(100, 125), at(100, 310), at(100, 495)]);
    assert_eq!(holes(DUCT_U)[4..], [at(800, 395), at(800, 125)]);

    // The surface's holes, which the hole table prints, are those: none of a duct stands under another duct.
    let owners = [
        (DUCT_V, &v),
        (DUCT_H_CORNER, &hc),
        (DUCT_H_TEE, &ht),
        (DUCT_U, &u),
    ];
    for (n, geom) in owners {
        for at in holes(n) {
            assert!(
                geom.outline
                    .iter()
                    .any(|r| r.min().x < at.x && at.x < r.max().x && r.min().y < at.y && at.y < r.max().y),
                "{at:?} of {n:x}"
            );
        }
    }

    // A stretch from the path's start to its middle, and up to its end: the piece's own ends, a cut between them.
    let cut = |n: u128, from: i64, to: i64| {
        let line = ew_derive::layout::DuctLine::of(&q, id(n)).unwrap();
        line.as_cut(i128::from(mm(from)), i128::from(mm(to)))
    };
    let corners =
        |a: (i64, i64), b: (i64, i64)| Some([a, b].map(|(u, v)| (i128::from(mm(u)), i128::from(mm(v)))));
    assert_eq!(cut(DUCT_H_CORNER, 0, 150), corners((130, 480), (250, 520)));
    assert_eq!(cut(DUCT_V, 200, 400), corners((70, 300), (130, 520)));

    // Cut list reflects the butt-jointed duct cut lengths.
    let rows = ew_derive::cut_rows(&q);
    let duct_cuts: Vec<Option<i128>> = rows
        .into_iter()
        .find(|(g, _)| *g == ew_derive::CutGroup::Ducts)
        .unwrap()
        .1
        .into_iter()
        .filter(|r| {
            [
                id::<ew_schema::Carrier>(DUCT_V),
                id(DUCT_H_CORNER),
                id(DUCT_H_TEE),
            ]
            .iter()
            .any(|c| r.source == c.cast())
        })
        .map(|r| r.length)
        .collect();
    assert_eq!(
        duct_cuts,
        vec![
            Some(i128::from(mm(270))),
            Some(i128::from(mm(170))),
            Some(i128::from(mm(420))),
        ]
    );
}

#[test]
fn ducts_extend_near_wall_corners_and_split_four_way_crossings() {
    let interior_overlap = |a: Rect, b: Rect| {
        a.min().x < b.max().x && b.min().x < a.max().x && a.min().y < b.max().y && b.min().y < a.max().y
    };
    let mut fx = fixture(false);
    // 1. Vertical duct drawn to a horizontal duct's near wall (y=480, not centreline y=500):
    //    V_NEAR: x=100, y=100..480, width 60 (x in [70, 130])
    //    H_NEAR: y=500, x=100..400, width 40 (y in [480, 520])
    //    V_NEAR extends to y=520 (no empty corner gap) and H_NEAR retracts to x=130.
    // 2. 4-way through-crossing:
    //    V_CROSS: x=700, y=100..700, width 60 (x in [670, 730])
    //    H_CROSS: y=400, x=500..900, width 40 (y in [380, 420])
    //    V_CROSS stays continuous; H_CROSS splits into [500, 670] and [730, 900] with zero overlap.
    const V_NEAR: u128 = 0x3a;
    const H_NEAR: u128 = 0x3b;
    const V_CROSS: u128 = 0x3c;
    const H_CROSS: u128 = 0x3d;
    let push_duct = |fx: &mut Fx, n: u128, path: &[(i64, i64)], w: i64| {
        let path: Vec<Value> = path.iter().map(|(u, v)| json!([mm(*u), mm(*v)])).collect();
        fx.push(json!({
            "$k": "carrier", "id": uid(n), "surface": uid(SURFACE), "kind": "duct",
            "path": path, "params": {"duct": {"width": mm(w), "height": mm(60)}},
        }));
    };
    push_duct(&mut fx, V_NEAR, &[(100, 100), (100, 480)], 60);
    push_duct(&mut fx, H_NEAR, &[(100, 500), (400, 500)], 40);
    push_duct(&mut fx, V_CROSS, &[(700, 100), (700, 700)], 60);
    push_duct(&mut fx, H_CROSS, &[(500, 400), (900, 400)], 40);

    let m = fx.build();
    let q = Q::new(&m);

    let vn = q.get::<CarrierGeometry>(id(V_NEAR)).as_ref().clone().unwrap();
    let hn = q.get::<CarrierGeometry>(id(H_NEAR)).as_ref().clone().unwrap();
    assert_eq!(vn.outline, vec![rect((70, 100), (130, 520))]);
    assert_eq!(vn.length, Some(i128::from(mm(420))));
    assert_eq!(hn.outline, vec![rect((130, 480), (400, 520))]);
    assert_eq!(hn.length, Some(i128::from(mm(270))));
    assert!(!interior_overlap(vn.outline[0], hn.outline[0]));

    let vc = q.get::<CarrierGeometry>(id(V_CROSS)).as_ref().clone().unwrap();
    let hc = q.get::<CarrierGeometry>(id(H_CROSS)).as_ref().clone().unwrap();
    assert_eq!(vc.outline, vec![rect((670, 100), (730, 700))]);
    assert_eq!(vc.length, Some(i128::from(mm(600))));
    assert_eq!(
        hc.outline,
        vec![rect((500, 380), (670, 420)), rect((730, 380), (900, 420))]
    );
    assert_eq!(hc.length, Some(i128::from(mm(170 + 170))));
    assert!(!interior_overlap(vc.outline[0], hc.outline[0]));
    assert!(!interior_overlap(vc.outline[0], hc.outline[1]));
}

/// Horizontal ducts ending flush against either the left near wall or the right near wall of a vertical duct (at both
/// top and bottom corners) extend the vertical duct across the corner without leaving an open corner square, while far
/// walls and 4-way crossings continue to butt-joint cleanly.
#[test]
fn ducts_close_corners_on_both_left_and_right_near_walls() {
    let interior_overlap = |a: Rect, b: Rect| {
        a.min().x < b.max().x && b.min().x < a.max().x && a.min().y < b.max().y && b.min().y < a.max().y
    };
    let mut fx = fixture(false);
    // Top-right corner: V_TR x=100 (x in [70, 130]), y=100..500; H_TR y=500 (y in [480, 520]), flush at right wall x=130..400.
    // Top-left corner: V_TL x=600 (x in [570, 630]), y=100..500; H_TL y=500 (y in [480, 520]), flush at left wall x=300..570.
    // Bottom-right corner: V_BR x=100 (x in [70, 130]), y=1200..1500; H_BR y=1200 (y in [1180, 1220]), flush at right wall x=130..400.
    // Bottom-left corner: V_BL x=600 (x in [570, 630]), y=1200..1500; H_BL y=1200 (y in [1180, 1220]), flush at left wall x=300..570.
    // Far-wall corner: V_FAR x=1000 (x in [970, 1030]), y=100..500; H_FAR y=500 (y in [480, 520]), drawn to far wall x=970..1300.
    const V_TR: u128 = 0x40;
    const H_TR: u128 = 0x41;
    const V_TL: u128 = 0x42;
    const H_TL: u128 = 0x43;
    const V_BR: u128 = 0x44;
    const H_BR: u128 = 0x45;
    const V_BL: u128 = 0x46;
    const H_BL: u128 = 0x47;
    const V_FAR: u128 = 0x48;
    const H_FAR: u128 = 0x49;
    let push_duct = |fx: &mut Fx, n: u128, path: &[(i64, i64)], w: i64| {
        let path: Vec<Value> = path.iter().map(|(u, v)| json!([mm(*u), mm(*v)])).collect();
        fx.push(json!({
            "$k": "carrier", "id": uid(n), "surface": uid(SURFACE), "kind": "duct",
            "path": path, "params": {"duct": {"width": mm(w), "height": mm(60)}},
        }));
    };
    push_duct(&mut fx, V_TR, &[(100, 100), (100, 500)], 60);
    push_duct(&mut fx, H_TR, &[(130, 500), (400, 500)], 40);
    push_duct(&mut fx, V_TL, &[(600, 100), (600, 500)], 60);
    push_duct(&mut fx, H_TL, &[(300, 500), (570, 500)], 40);
    push_duct(&mut fx, V_BR, &[(100, 1200), (100, 1500)], 60);
    push_duct(&mut fx, H_BR, &[(130, 1200), (400, 1200)], 40);
    push_duct(&mut fx, V_BL, &[(600, 1200), (600, 1500)], 60);
    push_duct(&mut fx, H_BL, &[(300, 1200), (570, 1200)], 40);
    push_duct(&mut fx, V_FAR, &[(1000, 100), (1000, 500)], 60);
    push_duct(&mut fx, H_FAR, &[(970, 500), (1300, 500)], 40);

    let m = fx.build();
    let q = Q::new(&m);

    let vtr = q.get::<CarrierGeometry>(id(V_TR)).as_ref().clone().unwrap();
    let htr = q.get::<CarrierGeometry>(id(H_TR)).as_ref().clone().unwrap();
    assert_eq!(vtr.outline, vec![rect((70, 100), (130, 520))]);
    assert_eq!(htr.outline, vec![rect((130, 480), (400, 520))]);
    assert!(!interior_overlap(vtr.outline[0], htr.outline[0]));

    let vtl = q.get::<CarrierGeometry>(id(V_TL)).as_ref().clone().unwrap();
    let htl = q.get::<CarrierGeometry>(id(H_TL)).as_ref().clone().unwrap();
    assert_eq!(vtl.outline, vec![rect((570, 100), (630, 520))]);
    assert_eq!(htl.outline, vec![rect((300, 480), (570, 520))]);
    assert!(!interior_overlap(vtl.outline[0], htl.outline[0]));

    let vbr = q.get::<CarrierGeometry>(id(V_BR)).as_ref().clone().unwrap();
    let hbr = q.get::<CarrierGeometry>(id(H_BR)).as_ref().clone().unwrap();
    assert_eq!(vbr.outline, vec![rect((70, 1180), (130, 1500))]);
    assert_eq!(hbr.outline, vec![rect((130, 1180), (400, 1220))]);
    assert!(!interior_overlap(vbr.outline[0], hbr.outline[0]));

    let vbl = q.get::<CarrierGeometry>(id(V_BL)).as_ref().clone().unwrap();
    let hbl = q.get::<CarrierGeometry>(id(H_BL)).as_ref().clone().unwrap();
    assert_eq!(vbl.outline, vec![rect((570, 1180), (630, 1500))]);
    assert_eq!(hbl.outline, vec![rect((300, 1180), (570, 1220))]);
    assert!(!interior_overlap(vbl.outline[0], hbl.outline[0]));

    let vfar = q.get::<CarrierGeometry>(id(V_FAR)).as_ref().clone().unwrap();
    let hfar = q.get::<CarrierGeometry>(id(H_FAR)).as_ref().clone().unwrap();
    assert_eq!(vfar.outline, vec![rect((970, 100), (1030, 520))]);
    assert_eq!(hfar.outline, vec![rect((1030, 480), (1300, 520))]);
    assert!(!interior_overlap(vfar.outline[0], hfar.outline[0]));
}

/// `stale_why` handles empty or matching `from`/`to` endpoints without producing a double space (`"from  to"`).
#[test]
fn stale_why_end_changed_avoids_empty_endpoints() {
    use ew_derive::layout::StaleWhy;
    use ew_derive::text::stale_why;
    use ew_mltext::LangTag;
    use ew_schema::Function;

    let fx = fixture(false);
    let m = fx.build();
    let q = Q::new(&m);
    let en = LangTag::parse_lenient("en-GB").unwrap();
    let nl = LangTag::parse_lenient("nl-NL").unwrap();
    let fn_live = id::<Function>(D_MCB + 0x1000);
    let fn_gone = id::<Function>(0x903);

    for why in [
        StaleWhy::EndChanged {
            from: (fn_gone, 1),
            to: (fn_live, 2),
        },
        StaleWhy::EndChanged {
            from: (fn_live, 1),
            to: (fn_live, 1),
        },
        StaleWhy::EndChanged {
            from: (fn_live, 1),
            to: (fn_gone, 2),
        },
        StaleWhy::EndChanged {
            from: (fn_gone, 1),
            to: (fn_gone, 2),
        },
    ] {
        let t = stale_why(&q, why, &ew_derive::short_names(&q));
        let en_text = ew_derive::catalogue().text_for(&t, Some(&en));
        let nl_text = ew_derive::catalogue().text_for(&t, Some(&nl));
        assert!(
            !en_text.contains("from  to") && !en_text.contains("  "),
            "{en_text}"
        );
        assert!(
            !nl_text.contains("van  naar") && !nl_text.contains("  "),
            "{nl_text}"
        );
    }
}

/// The footprint of D_MCB placed on RAIL_H at `s_um` µm, flipped by 180° when `half`.
fn mcb_at(s_um: i64, half: bool) -> Rect {
    let mut fx = fixture(false);
    fx.record(PL_MCB)["pose"] = pose([s_um * 1000, 0], if half { 2 } else { 0 });
    let m = fx.build();
    footprint(&Q::new(&m), PL_MCB).0
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(32))]

    /// On a rail: a centre-clipped part covers `[s − W/2, s + W/2]` across the axis' `±H/2` whatever `s`, and the
    /// 180° flip covers the same rectangle.
    #[test]
    fn a_centre_clipped_part_spans_its_width_about_s_flipped_or_not(s_um in 0i64..500_000) {
        let r = mcb_at(s_um, false);
        let s = Nm(s_um * 1000);
        proptest::prop_assert_eq!(r.min(), Pt2::new(Nm(s.0 - mm(9)), Nm(-mm(45))));
        proptest::prop_assert_eq!(r.max(), Pt2::new(Nm(s.0 + mm(9)), Nm(mm(45))));
        proptest::prop_assert_eq!(mcb_at(s_um, true), r);
    }
}

/// Where a device stands (doc 13 §6.1): on a rail drawn from its right end every position is measured from its left
/// end, the end nearest the bottom-left datum corner, as the hole table measures; a device on the surface itself by its
/// footprint's centre. The rail's list and a device's place say the same.
#[test]
fn a_rail_is_measured_from_the_end_nearest_the_datum_corner() {
    use ew_derive::layout::{DevicePlace, RailStart, device_places, rail_assembly};
    let mut fx = fixture(false);
    // RAIL_H the other way round, (500, 0) → (0, 0): D_MCB at 400 mm from that end, the unknown device at 200 mm.
    fx.record(RAIL_H)["path"] = json!([[mm(500), 0], [0, 0]]);
    fx.record(PL_MCB)["pose"] = pose([mm(400), 0], 0);
    fx.record(PL_UNKNOWN)["pose"] = pose([mm(200), 0], 0);
    let m = fx.build();
    let q = Q::new(&m);
    let n = |v: i64| i128::from(mm(v));
    let rail = rail_assembly(&q, id(RAIL_H)).expect("a rail");
    assert_eq!(
        (rail.start, rail.ends, rail.across),
        (RailStart::Left, (0, n(500)), 0)
    );
    let items: Vec<_> = rail
        .items
        .iter()
        .map(|i| (i.device, i.from, i.to, i.unknown))
        .collect();
    assert_eq!(
        items,
        [
            (id(D_MCB), n(91), n(109), false),
            (id(D_UNKNOWN), n(290), n(310), true)
        ]
    );
    match device_places(&q, id(D_MCB)).as_slice() {
        [
            DevicePlace::Rail {
                from,
                to,
                start,
                number,
                ..
            },
        ] => {
            assert_eq!(
                (*from, *to, *start, *number),
                (n(91), n(109), RailStart::Left, rail.number)
            );
        }
        other => panic!("{other:?}"),
    }
    // The heater, turned 270° with its origin at (200, 300): its footprint (200, 250) to (320, 300).
    assert_eq!(
        device_places(&q, id(D_SCREW)),
        [DevicePlace::Surface {
            surface: id(SURFACE),
            at: (n(260), n(275)),
            holes: Vec::new()
        }]
    );
    assert!(
        device_places(&q, id(D_BARE)).is_empty(),
        "a device not placed has no place"
    );
}

/// A valve terminal takes the width its part gives on its rail (doc 11 §3.2), its positions included: nothing is added
/// for a position, empty or filled by a valve, which mounts on its parent and has no footprint of its own.
#[test]
fn a_valve_terminal_takes_the_width_its_part_gives() {
    let mut fx = fixture(false);
    const P_VT: u128 = 0x690;
    const P_VLV: u128 = 0x691;
    const D_VT: u128 = 0x692;
    const D_V1: u128 = 0x693;
    const PL_VT: u128 = 0x694;

    fx.lib_item(
        "part",
        P_VT,
        json!({
            "meta": {"key": "VT-HEAD"}, "part_number": "VT-HEAD",
            "manufacturer": {"library": uid(common::LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "mech": {"width": mm(40), "height": mm(90), "mount_kind": "ts35x7_5"},
            "sections": {"fluid": {"positions": 4}}
        }),
    );
    part(
        &mut fx,
        P_VLV,
        "VLV-14",
        Some(json!({"width": mm(14), "height": mm(60), "mount_kind": "ts35x7_5"})),
    );
    fx.device(D_VT, "U", Some(9))
        .with("structure", json!({"location": uid(LOC_A)}))
        .with("parts", json!([{"part": {"copy": uid(P_VT)}, "qty": "1"}]));
    fx.push(json!({
        "$k": "placement", "id": uid(PL_VT), "device": uid(D_VT),
        "carrier": {"carrier": uid(RAIL_H)}, "pose": pose([mm(200), 0], 0)
    }));

    // No valve seated: the part's 40 mm, its clip at its centre (20 mm).
    let m0 = fx.build();
    let q0 = Q::new(&m0);
    let (r0, unknown0) = footprint(&q0, PL_VT);
    assert!(!unknown0);
    assert_eq!(r0.width(), Nm(mm(40)), "the part's width: {r0:?}");
    assert_eq!(r0.min().x, Nm(mm(180)), "clip anchored at 200 - 20 = 180 mm");
    assert_eq!(r0.max().x, Nm(mm(220)));

    // One 14 mm valve seated at position 1: still the part's 40 mm, in the same place.
    const FNDEF_VLV: u128 = 0x695;
    fx.lib_item(
        "fndef",
        FNDEF_VLV,
        json!({"meta": {}, "category": ["Valve", "Directional", "5/2"], "contact_kind": "valve", "cps": []}),
    );
    fx.device(D_V1, "Q", Some(1))
        .with("parent", json!(uid(D_VT)))
        .with("position", json!(1))
        .with("parts", json!([{"part": {"copy": uid(P_VLV)}, "qty": "1"}]))
        .function(0x696, Some(D_V1), FNDEF_VLV, true);
    let m1 = fx.build();
    let q1 = Q::new(&m1);
    let (r1, _) = footprint(&q1, PL_VT);
    assert_eq!((r1.min().x, r1.max().x), (Nm(mm(180)), Nm(mm(220))), "{r1:?}");
}

/// The cabinet part of 600 × 800 × 250 mm with two doors, room 200 mm.
const P_CABINET: u128 = 0x605;

/// The enclosure section of a cabinet `w` mm wide with two doors hinged left and right, 800 × 250 mm, room `room` mm.
fn two_doors(w: i64, room: i64) -> Value {
    json!({"width": mm(w), "height": mm(800), "depth": mm(250), "doors": [{"hinge": "left"}, {"hinge": "right"}],
           "usable_depth": mm(room)})
}

/// The fixture with its enclosure's device using the cabinet part `part` (an enclosure section), the enclosure set
/// with `own` (its own section), and a door record at each of `lefts` mm (300 mm wide), in this ID order.
fn cabinet(part: Option<Value>, own: Option<Value>, lefts: &[i64]) -> Fx {
    let mut fx = fixture(false);
    let mut item = json!({
        "meta": {"key": "CAB"}, "part_number": "CAB",
        "manufacturer": {"library": uid(common::LIBRARY), "item": uid(0x9000), "version_req": "^1"},
    });
    if let Some(section) = part {
        item["sections"] = json!({"enclosure": section});
    }
    fx.lib_item("part", P_CABINET, item);
    fx.record(D_ENCLOSURE)["parts"] = json!([{"part": {"copy": uid(P_CABINET)}, "qty": "1"}]);
    if let Some(section) = own {
        fx.record(ENCLOSURE)["section"] = section;
    }
    for (i, left) in lefts.iter().enumerate() {
        fx.push(json!({"$k": "mounting_surface", "id": uid(0x40 + i as u128), "enclosure": uid(ENCLOSURE),
            "kind": "door", "frame": {"t": [mm(*left), 0, mm(250)], "q": ew_derive::layout::Quarter::new(0).quat()},
            "usable": [[0, 0], [mm(300), 0], [mm(300), mm(800)], [0, mm(800)]]}));
    }
    fx
}

/// The doors `surfaces` lists of the enclosure: each one's place and record (by its number in `cabinet`'s order).
fn listed_doors(q: &Q) -> Vec<(Option<usize>, Option<u128>)> {
    ew_derive::layout::surfaces(q, id(ENCLOSURE))
        .into_iter()
        .filter(|f| f.kind == ew_schema::SurfaceKind::Door)
        .map(|f| (f.door, f.record.map(|r| r.as_uuid().as_u128() - 0x40)))
        .collect()
}

/// A door record is the door of its cabinet whose left edge is nearest its frame: a right door made alone on a cabinet
/// of two doors is the right one (the left is offered), and of three records on two doors the third takes none and is
/// listed after them.
#[test]
fn a_door_record_is_the_door_nearest_its_left_edge() {
    let section = two_doors(600, 200);
    let m = cabinet(Some(section.clone()), Some(section.clone()), &[300]).build();
    let q = Q::new(&m);
    assert_eq!(
        ew_derive::layout::door_index(&q, id(0x40)),
        Some(1),
        "the lone right door"
    );
    assert_eq!(listed_doors(&q), [(Some(0), None), (Some(1), Some(0))]);

    let m = cabinet(Some(section.clone()), Some(section), &[300, 0, 300]).build();
    let q = Q::new(&m);
    assert_eq!(
        listed_doors(&q),
        [(Some(0), Some(1)), (Some(1), Some(0)), (Some(2), Some(2))],
        "the third record on two doors takes none and comes last"
    );
}

/// A cabinet's size is its own (doc 12 §2.8): with a section on the enclosure and another on its part, the faces it
/// offers, the plate's place in it and `enclosure_section` read the enclosure's; without one on the enclosure nothing
/// is read from the part: no size.
#[test]
fn a_cabinet_reads_its_own_section_never_its_part_s() {
    let m = cabinet(Some(two_doors(800, 100)), Some(two_doors(600, 200)), &[]).build();
    let q = Q::new(&m);
    let own = ew_derive::layout::enclosure_section(&q, id(ENCLOSURE)).expect("its own section");
    assert_eq!(
        (own.width, own.usable_depth),
        (Some(Nm(mm(600))), Some(Nm(mm(200))))
    );
    let doors: Vec<_> = (ew_derive::layout::surfaces(&q, id(ENCLOSURE)).into_iter())
        .filter(|f| f.kind == ew_schema::SurfaceKind::Door)
        .map(|f| f.size)
        .collect();
    assert_eq!(
        doors,
        [Some((Nm(mm(300)), Nm(mm(800)))); 2],
        "the doors of 600 mm"
    );
    let plate = ew_derive::layout::plate_in_enclosure(&q, id(SURFACE)).expect("the plate");
    assert_eq!(plate.enclosure_width, Some(i128::from(mm(600))));

    let m = cabinet(Some(two_doors(800, 100)), None, &[]).build();
    let q = Q::new(&m);
    assert_eq!(ew_derive::layout::enclosure_section(&q, id(ENCLOSURE)), None);
    let faces = ew_derive::layout::surfaces(&q, id(ENCLOSURE));
    assert!(faces.iter().all(|f| f.size.is_none()), "no size: {faces:?}");
    let plate = ew_derive::layout::plate_in_enclosure(&q, id(SURFACE)).expect("the plate");
    assert_eq!((plate.enclosure_width, plate.span), (None, None));
}
