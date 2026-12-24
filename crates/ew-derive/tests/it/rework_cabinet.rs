// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet's rows of the rework list (doc 13-rework-cabinet): what stands where, its holes, the rails and ducts, the
//! terminals' order and what is set on a device, on a cabinet of its own with made-up parts. Each row is read by its
//! action and its words, and beside it what must give no row.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;
use crate::rework_parts::work_on;

use common::{Fx, LIBRARY, uid};
use ew_derive::layout::{Planned, Quarter, RouteScope, plan_routes, routed_length};
use ew_derive::{CarrierFate, LengthOf, Q, ReworkAction as A, ReworkItem, ReworkReason, ReworkSubject};
use ew_schema::{CommittedRoute, WayStep};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

pub(crate) const HOME: u128 = 0xa00;
const SPACE: u128 = 0xa01;
pub(crate) const BOX: u128 = 0xa02;
pub(crate) const ENCLOSURE: u128 = 0xa03;
pub(crate) const PLATE: u128 = 0xa04;
const DOOR: u128 = 0xa05;
pub(crate) const RAIL: u128 = 0xa06;
const RAIL_2: u128 = 0xa07;
pub(crate) const DUCT: u128 = 0xa08;
pub(crate) const STUD: u128 = 0xa09;
const FN: u128 = 0xa10;
const P_BOX: u128 = 0xa20;
const P_BREAKER: u128 = 0xa21; // on a rail, 18 mm wide
const P_LAMP: u128 = 0xa22; // in a door, a hole of 22.3 mm
const P_LAMP_30: u128 = 0xa23; // in a door, a hole of 30.5 mm
const P_HEATER: u128 = 0xa24; // on the plate, two M4 screws
const P_PLAIN: u128 = 0xa25; // on the plate, a person's own part without holes
const P_TERMINAL: u128 = 0xa26;
const P_RAIL: u128 = 0xa27;
const P_DUCT: u128 = 0xa28;
const P_BOX_2: u128 = 0xa2a;
const F1: u128 = 0xa31;
const F2: u128 = 0xa32;
const F3: u128 = 0xa33;
const LAMP: u128 = 0xa34;
pub(crate) const HEATER: u128 = 0xa35;
const PLAIN: u128 = 0xa36;
const STRIP: u128 = 0xa37;
const T: u128 = 0xa40; // terminals 1 … 4
const NEW: u128 = 0xa50; // a device a test adds
/// The placement of the device `n`.
const AT: u128 = 0x100;
const HINGED: &str = "door";

pub(crate) fn pose(x: i64, y: i64, k: u8) -> Value {
    json!({"t": [x, y, 0], "q": Quarter::new(k).quat()})
}

fn rail(c: u128) -> Value {
    json!({"carrier": uid(c)})
}

fn face(s: u128) -> Value {
    json!({"surface": uid(s)})
}

fn place(fx: &mut Fx, device: u128, on: Value, pose: Value) {
    fx.push(
        json!({"$k": "placement", "id": uid(device + AT), "device": uid(device), "carrier": on, "pose": pose}),
    );
}

fn device(fx: &mut Fx, n: u128, letter: &str, counter: u32, part: Option<u128>) {
    fx.device(n, letter, Some(counter))
        .with("tag", tag(letter, counter))
        .with("structure", json!({"location": uid(HOME)}));
    if let Some(p) = part {
        fx.with("parts", json!([{"part": {"copy": uid(p)}, "qty": "1"}]));
    }
    fx.function(n + 0x1000, Some(n), FN, true);
}

fn terminal(fx: &mut Fx, n: u128) {
    let i = n - T;
    fx.device(n, "X", None)
        .with(
            "terminal",
            json!({"strip": uid(STRIP), "seq": i * 10, "designation": i.to_string()}),
        )
        .with("parts", json!([{"part": {"copy": uid(P_TERMINAL)}, "qty": "1"}]));
    fx.function(n + 0x1000, Some(n), FN, true);
}

/// The release's cabinet: a plate with two rails and a duct, three breakers on the first rail from 100 mm on, a strip of
/// four terminals on the second, a heater and a part of a person's own on the plate, a lamp and an earth stud in the
/// door.
pub(crate) fn cabinet(fx: &mut Fx) {
    let part = |fx: &mut Fx, n: u128, number: &str, kind: &str, mech: Value| {
        fx.lib_item(
            "part",
            n,
            json!({"meta": {}, "kind": kind, "part_number": number, "mech": mech,
                "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
        );
    };
    let on_rail = |w: i64| json!({"width": w * MM, "height": 90 * MM, "mount_kind": "ts35x7_5"});
    let hole = |x: i64, y: i64, hole: Value| json!({"x": x * MM, "y": y * MM, "hole": hole});
    let round = |d: i64| {
        json!({"width": 30 * MM, "height": 30 * MM, "mount_kind": "door_cutout",
            "holes": [{"x": 15 * MM, "y": 15 * MM, "hole": {"round": {"d": d}}}]})
    };
    part(fx, P_BOX, "BOX-1", "enclosure", json!({}));
    part(fx, P_BOX_2, "BOX-2", "enclosure", json!({}));
    part(fx, P_BREAKER, "BRK-18", "device", on_rail(18));
    part(fx, P_LAMP, "LMP-22", "device", round(22_300_000));
    part(fx, P_LAMP_30, "LMP-30", "device", round(30_500_000));
    let screws = [
        hole(10, 10, json!({"fixing": "m4"})),
        hole(50, 70, json!({"fixing": "m4"})),
    ];
    let heater = json!({"width": 60 * MM, "height": 80 * MM, "mount_kind": "screw", "holes": screws});
    part(fx, P_HEATER, "HTR-1", "device", heater);
    let plain = json!({"width": 40 * MM, "height": 40 * MM, "mount_kind": "screw"});
    part(fx, P_PLAIN, "OWN-1", "device", plain);
    part(fx, P_TERMINAL, "TRM-5", "terminal", on_rail(5));
    part(fx, P_RAIL, "RAIL-35", "rail", json!({}));
    part(fx, P_DUCT, "DUCT-40", "duct", json!({}));
    fx.node(HOME, "location", "CAB1", None);
    fx.fndef(
        FN,
        ["Protection", "Overcurrent", "CircuitBreaker"],
        &[(1, "1"), (2, "2")],
    );
    fx.device(BOX, "U", Some(1))
        .with("tag", tag("U", 1))
        .with("structure", json!({"location": uid(HOME)}))
        .with("parts", json!([{"part": {"copy": uid(P_BOX)}, "qty": "1"}]));
    let identity = pose(0, 0, 0);
    fx.push(json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(HOME)}));
    fx.push(
        json!({"$k": "enclosure", "id": uid(ENCLOSURE), "space": uid(SPACE), "device": uid(BOX), "pose": identity}),
    );
    for (n, kind, (w, h)) in [(PLATE, "plate", (600, 700)), (DOOR, HINGED, (600, 800))] {
        let usable = [[0, 0], [w * MM, 0], [w * MM, h * MM], [0, h * MM]];
        fx.push(
            json!({"$k": "mounting_surface", "id": uid(n), "enclosure": uid(ENCLOSURE), "kind": kind,
                "frame": identity, "usable": usable}),
        );
    }
    for (n, y) in [(RAIL, 500), (RAIL_2, 200)] {
        straight(fx, n, "rail", y, (50, 550));
    }
    straight(fx, DUCT, "duct", 350, (50, 550));
    for (i, n) in [F1, F2, F3].into_iter().enumerate() {
        device(fx, n, "F", i as u32 + 1, Some(P_BREAKER));
        place(fx, n, rail(RAIL), pose((100 + 18 * i as i64) * MM, 0, 0));
    }
    device(fx, LAMP, "H", 1, Some(P_LAMP));
    place(fx, LAMP, face(DOOR), pose(200 * MM, 500 * MM, 0));
    device(fx, HEATER, "E", 1, Some(P_HEATER));
    place(fx, HEATER, face(PLATE), pose(400 * MM, 50 * MM, 0));
    device(fx, PLAIN, "E", 2, Some(P_PLAIN));
    place(fx, PLAIN, face(PLATE), pose(50 * MM, 50 * MM, 0));
    fx.device(STRIP, "X", Some(1))
        .with("tag", tag("X", 1))
        .with("structure", json!({"location": uid(HOME)}))
        .with("strip", json!({}));
    place(fx, STRIP, rail(RAIL_2), pose(100 * MM, 0, 0));
    for i in 1..=4 {
        terminal(fx, T + i);
    }
    fx.push(
        json!({"$k": "surface_feature", "id": uid(STUD), "surface": uid(DOOR), "at": [50 * MM, 50 * MM],
            "hole": {"round": {"d": 9_000_000}}, "purpose": {"en": "Earth stud"}}),
    );
}

/// The rail or duct `n` across the plate at `y`, from `x` to `to`, in millimetres.
fn straight(fx: &mut Fx, n: u128, kind: &str, y: i64, (x, to): (i64, i64)) {
    let (part, params) = if kind == "rail" {
        (P_RAIL, json!({"rail": {"profile": "ts35x7_5"}}))
    } else {
        (P_DUCT, json!({"duct": {"width": 40 * MM, "height": 60 * MM}}))
    };
    fx.push(
        json!({"$k": "carrier", "id": uid(n), "surface": uid(PLATE), "kind": kind, "part": {"copy": uid(part)},
            "path": [[x * MM, y * MM], [to * MM, y * MM]], "params": params}),
    );
}

fn release() -> Fx {
    let mut fx = Fx::new();
    cabinet(&mut fx);
    fx
}

fn work(change: impl FnOnce(&mut Fx)) -> Vec<(A, String)> {
    work_on(&release(), change).1
}

/// The rows of `action`, in words.
fn of(rows: &[(A, String)], action: A) -> Vec<&str> {
    (rows.iter().filter(|(a, _)| *a == action))
        .map(|(_, w)| w.as_str())
        .collect()
}

fn row(action: A, words: &str) -> (A, String) {
    (action, words.to_owned())
}

fn gone(fx: &mut Fx, n: u128) {
    fx.records.retain(|r| r["id"] != json!(uid(n)));
}

/// The device `d` taken out, with its function and its placement.
fn take_out(fx: &mut Fx, d: u128) {
    for n in [d, d + 0x1000, d + AT] {
        gone(fx, n);
    }
}

/// A tag that no page numbers.
fn tag(letter: &str, counter: u32) -> Value {
    json!({"letter": letter, "frozen": {"text": format!("{letter}{counter}")}})
}

/// Where the placement of `device` stands.
fn put(fx: &mut Fx, device: u128, x: i64, y: i64, k: u8) {
    fx.record(device + AT)["pose"] = pose(x * MM, y * MM, k);
}

/// A lamp in the door that goes elsewhere: a new hole where it goes, its old one closed, and the row of the lamp says
/// both places. The stud's hole, which the lamp's new place numbers anew, is no work.
#[test]
fn a_moved_lamp_is_drilled_moved_and_its_hole_closed() {
    let rows = work(|fx| put(fx, LAMP, 300, 20, 0));
    assert_eq!(
        rows,
        [
            row(
                A::MakeHoles,
                "Door of +CAB1 · Ø 22.3: H2 X 315 Y 35 mm from its bottom-left corner"
            ),
            row(
                A::MoveDevice,
                "Door of +CAB1 · X 215, Y 515 → X 315, Y 35 mm from its bottom-left corner, in hole H2"
            ),
            row(
                A::CloseHole,
                "Door of +CAB1 · Ø 22.3 at X 215, Y 515 mm from its bottom-left corner: nothing stands in it any more"
            ),
        ]
    );
}

/// What changes a number, a corner or how the shop makes a hole is no work: the metal is as it was.
#[test]
fn a_number_a_corner_and_the_shops_fixing_are_no_work() {
    let none: [fn(&mut Fx); 5] = [
        |fx| fx.record(PLATE)["datum"] = json!("top_right"),
        |fx| fx.record(DOOR)["datum"] = json!("top_left"),
        |fx| {
            fx.project_set("settings", json!({"workshop": {"fixing": "through"}}));
        },
        // A rail drawn from its other end, and everything on it where it was.
        |fx| {
            let path = fx.record(DUCT)["path"].as_array().expect("a path").clone();
            fx.record(DUCT)["path"] = json!([path[1], path[0]]);
        },
        |fx| fx.record(SPACE)["name"] = json!("Main"),
    ];
    for (i, change) in none.into_iter().enumerate() {
        assert_eq!(work(change), [], "change {i}");
    }
}

/// A device taken off and placed again at its place, and a rail and a duct deleted and drawn again there, are the ones
/// they were.
#[test]
fn what_was_drawn_again_at_its_place_is_no_work() {
    let again = work(|fx| {
        fx.record(LAMP + AT)["id"] = json!(uid(0xb01));
        fx.record(DUCT)["id"] = json!(uid(0xb02));
        fx.record(RAIL)["id"] = json!(uid(0xb03));
        for d in [F1, F2, F3] {
            fx.record(d + AT)["carrier"] = rail(0xb03);
        }
    });
    assert_eq!(again, []);
}

/// A rail that goes elsewhere takes what stands on it along: one row, and the holes that fix it.
#[test]
fn a_moved_rail_is_one_row_with_everything_on_it() {
    let rows = work(|fx| {
        fx.record(RAIL)["path"] = json!([[50 * MM, 560 * MM], [550 * MM, 560 * MM]]);
    });
    assert_eq!(
        rows,
        [
            row(
                A::MakeHoles,
                "Mounting plate of +CAB1 · Ø 4.2, tap M5: H3 X 75 Y 560, H6 X 300 Y 560, H11 X 525 Y 560 mm from its bottom-left corner"
            ),
            row(
                A::MoveCarrier,
                "Mounting plate of +CAB1 · centre line at Y 500 mm, from X 50 to 550 mm → centre line at Y 560 mm, from X 50 to 550 mm from its bottom-left corner; \
                 with everything on it"
            )
        ]
    );
}

/// A rail or a duct that is new, longer or gone; one the shop cuts to the same length is the one it was.
#[test]
fn rails_and_ducts_go_in_come_out_and_are_exchanged() {
    let new = work(|fx| straight(fx, 0xb10, "duct", 620, (50, 550)));
    assert_eq!(
        new,
        [
            row(
                A::MakeHoles,
                "Mounting plate of +CAB1 · Ø 3.3, tap M4: H4 X 75 Y 620, H8 X 300 Y 620, H14 X 525 Y 620 mm from its bottom-left corner"
            ),
            row(
                A::Mount,
                "Mounting plate of +CAB1 · centre line at Y 620 mm, from X 50 to 550 mm from its bottom-left corner · cut to 500 mm · DUCT-40"
            )
        ]
    );
    let longer = work(|fx| fx.record(RAIL)["path"] = json!([[50 * MM, 500 * MM], [580 * MM, 500 * MM]]));
    assert_eq!(
        longer,
        [
            row(
                A::MakeHoles,
                "Mounting plate of +CAB1 · Ø 4.2, tap M5: H6 X 315 Y 500, H11 X 555 Y 500 mm from its bottom-left corner"
            ),
            row(
                A::ReplaceCarrier,
                "cut to 500 → 530 mm; Mounting plate of +CAB1 · centre line at Y 500 mm, from X 50 to 580 mm from its bottom-left corner; what stands on it goes over \
                 to the new one"
            )
        ]
    );
    let wider = work(|fx| fx.record(DUCT)["params"]["duct"]["width"] = json!(60 * MM));
    assert_eq!(of(&wider, A::ReplaceCarrier), ["duct 40 × 60 → 60 × 60 mm"]);
    let out = work(|fx| gone(fx, DUCT));
    // An open hole in a plate is no work.
    assert_eq!(
        out,
        [row(
            A::TakeOut,
            "Mounting plate of +CAB1 · centre line at Y 350 mm, from X 50 to 550 mm from its bottom-left corner"
        )]
    );
    let alike = work(|fx| {
        fx.record(DUCT)["path"] = json!([[50 * MM, 350 * MM], [549 * MM, 350 * MM]]);
    });
    assert_eq!(alike, []);
}

/// Neighbours that make room slide in one row, and one that went past them is moved.
#[test]
fn devices_slide_or_pass_each_other() {
    let slid = work(|fx| {
        put(fx, F2, 130, 0, 0);
        put(fx, F3, 148, 0, 0);
    });
    assert_eq!(
        slid,
        [row(
            A::Slide,
            "Mounting plate of +CAB1 · 12 mm further from its left end: -F2 now from 121 mm, -F3 now from 139 mm"
        )]
    );
    let nearer = work(|fx| put(fx, F1, 80, 0, 0));
    assert_eq!(
        nearer,
        [row(
            A::Slide,
            "Mounting plate of +CAB1 · 20 mm nearer to its left end: -F1 now from 71 mm"
        )]
    );
    let passed = work(|fx| {
        put(fx, F1, 136, 0, 0);
        put(fx, F2, 100, 0, 0);
        put(fx, F3, 118, 0, 0);
    });
    assert_eq!(passed.len(), 2, "{passed:?}");
    assert_eq!(
        of(&passed, A::MoveDevice),
        ["Rail 1 · Mounting plate of +CAB1 · 91–109 → 127–145 mm from its left end"]
    );
    assert_eq!(
        of(&passed, A::Slide),
        ["Mounting plate of +CAB1 · 18 mm nearer to its left end: -F2 now from 91 mm, -F3 now from 109 mm"]
    );
    let other_rail = work(|fx| {
        fx.record(F3 + AT)["carrier"] = rail(RAIL_2);
        put(fx, F3, 300, 0, 0);
    });
    assert_eq!(
        other_rail,
        [row(
            A::MoveDevice,
            "Rail 1 · Mounting plate of +CAB1 · 127–145 mm from its left end → Rail 2 · Mounting plate of +CAB1 · 291–309 mm from its left end"
        )]
    );
}

/// A heater turned on its place needs its holes elsewhere, and the row says the turn.
#[test]
fn a_turned_device_says_the_turn() {
    // A half turn about its middle: its pattern falls on the two holes that are there.
    let half = work(|fx| put(fx, HEATER, 460, 130, 2));
    assert_eq!(half, [row(A::MoveDevice, "turn it 180° on its place")]);
    let quarter = work(|fx| put(fx, HEATER, 470, 60, 1));
    assert_eq!(
        of(&quarter, A::MoveDevice),
        ["turn it 90° anti-clockwise on its place"]
    );
    assert_eq!(of(&quarter, A::MakeHoles).len(), 1, "{quarter:?}");
}

/// A terminal put into the middle of a strip moves no terminal; one that passes a neighbour says after which it stands.
#[test]
fn a_strip_is_read_by_its_order() {
    let put_in = work(|fx| {
        terminal(fx, T + 5);
        fx.record(T + 5)["terminal"]["seq"] = json!(25);
    });
    assert_eq!(put_in, [row(A::AddTerminal, "after -X1:2")]);
    let passed = work(|fx| fx.record(T + 4)["terminal"]["seq"] = json!(5));
    assert_eq!(passed, [row(A::MoveTerminal, "first on -X1")]);
    let gone = work(|fx| take_out(fx, T + 2));
    assert_eq!(gone, [row(A::RemoveTerminal, "")]);
}

/// A device put in the hole another left: no hole is made and none is closed. One that needs a larger one says so.
#[test]
fn a_hole_another_left_is_used() {
    let swap = |part: u128| {
        work(move |fx| {
            take_out(fx, LAMP);
            device(fx, NEW, "S", 1, Some(part));
            place(fx, NEW, face(DOOR), pose(200 * MM, 500 * MM, 0));
        })
    };
    let same = swap(P_LAMP);
    assert_eq!(same.len(), 2, "{same:?}");
    assert_eq!((same[0].0, same[1].0), (A::MountDevice, A::RemoveDevice));
    let larger = swap(P_LAMP_30);
    assert_eq!(
        of(&larger, A::MakeHoles),
        ["Door of +CAB1 · Ø 22.3 → Ø 30.5: H2 X 215 Y 515 mm from its bottom-left corner"]
    );
    assert_eq!(of(&larger, A::CloseHole), Vec::<&str>::new());
}

/// An open hole lets in dust and water in a door; in a plate it is no work.
#[test]
fn an_open_hole_is_closed_in_a_door_alone() {
    let take = |d: u128| {
        work(move |fx| {
            take_out(fx, d);
        })
    };
    assert_eq!(of(&take(LAMP), A::CloseHole).len(), 1);
    assert_eq!(of(&take(HEATER), A::CloseHole), Vec::<&str>::new());
}

/// A hole by hand that is new, elsewhere or gone.
#[test]
fn a_hole_by_hand_is_drilled_and_closed() {
    let moved = work(|fx| fx.record(STUD)["at"] = json!([80 * MM, 50 * MM]));
    assert_eq!(
        moved,
        [
            row(
                A::MakeHoles,
                "Door of +CAB1 · Ø 9.0: H1 X 80 Y 50 mm from its bottom-left corner"
            ),
            row(
                A::CloseHole,
                "Door of +CAB1 · Ø 9.0 at X 50, Y 50 mm from its bottom-left corner: nothing stands in it any more"
            )
        ]
    );
    let gone = work(|fx| gone(fx, STUD));
    assert_eq!(gone, [moved[1].clone()]);
}

/// A hole of a device left out or moved by its choice, on a device that stays.
#[test]
fn a_changed_hole_choice_is_work_on_that_hole_alone() {
    let moved = work(|fx| {
        fx.record(HEATER + AT)["hole_choices"] = json!([{"index": 1, "offset": [5 * MM, 0]}]);
    });
    assert_eq!(
        moved,
        [row(
            A::MakeHoles,
            "Mounting plate of +CAB1 · Ø 3.3, tap M4: H8 X 455 Y 120 mm from its bottom-left corner"
        )]
    );
    let left_out = work(|fx| fx.record(HEATER + AT)["hole_choices"] = json!([{"index": 1, "omit": true}]));
    assert_eq!(left_out, []);
}

/// A part a person made himself without holes: the row of the device says that they are not known.
#[test]
fn a_part_without_holes_says_so() {
    let moved = work(|fx| put(fx, PLAIN, 150, 50, 0));
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert!(
        moved[0]
            .1
            .ends_with("; its holes are not known: its part gives none"),
        "{moved:?}"
    );
}

/// Another enclosure: its metal has no hole yet, one row for each face, and what stands on it goes over.
#[test]
fn new_metal_needs_every_hole() {
    let rows = work(|fx| {
        fx.record(BOX)["parts"] = json!([{"part": {"copy": uid(P_BOX_2)}, "qty": "1"}]);
    });
    assert_eq!(of(&rows, A::MakeHoles).len(), 2, "{rows:?}");
    assert!(
        of(&rows, A::MakeHoles)
            .iter()
            .all(|w| w.starts_with("every hole of this face: "))
    );
    assert_eq!(
        of(&rows, A::ReplaceDevice),
        ["part BOX-1 → BOX-2; what stands on it goes over to the new one"]
    );
    assert_eq!(of(&rows, A::CloseHole), Vec::<&str>::new());
}

/// A device without a part goes in and comes out by its record: it has no label.
#[test]
fn a_device_without_a_part_goes_in_and_comes_out() {
    let add = |fx: &mut Fx| device(fx, NEW, "K", 1, None);
    assert_eq!(
        work(add),
        [row(A::MountDevice, "place missing; no part is chosen for it")]
    );
    let mut base = release();
    add(&mut base);
    let (_, out) = work_on(&base, |fx| take_out(fx, NEW));
    assert_eq!(out, [row(A::RemoveDevice, "")]);
}

/// What goes where one stands that comes out in a later step says what to take out first.
#[test]
fn a_device_waits_for_the_one_in_its_place() {
    let (items, _) = work_on(&release(), |fx| {
        take_out(fx, F2);
        device(fx, NEW, "K", 1, Some(P_BREAKER));
        place(fx, NEW, rail(RAIL), pose(118 * MM, 0, 0));
    });
    let mounted: &ReworkItem = items.iter().find(|i| i.action == A::MountDevice).expect("a row");
    assert_eq!(mounted.reasons, [ReworkReason::Waits(ew_l10n::Text::bare("-F2"))]);
    let words = ew_derive::text::rework_reasons(&Q::new(&release().build()), &mounted.reasons);
    assert_eq!(words.english(), "-F2 stands there: take it out first, step 2");
}

/// The release without the layout, or without the door: what stands there now may have stood there then. No hole is made
/// for it, nothing is called new, and the closing line names what was not compared.
#[test]
fn what_the_release_does_not_know_is_not_new() {
    let of_layout = [
        "layout_space",
        "enclosure",
        "mounting_surface",
        "carrier",
        "surface_feature",
        "placement",
    ];
    let line = |base: &Fx| {
        let (b, a) = (base.build(), release().build());
        ew_derive::text::rework_not_listed(&Q::new(&b), &Q::new(&a)).english()
    };
    let full = line(&release());
    assert!(full.starts_with("Not on this list"), "{full}");
    let mut none = release();
    none.records
        .retain(|r| !of_layout.contains(&r["$k"].as_str().expect("a kind")));
    let (_, rows) = work_on(&none, |fx| *fx = release());
    assert_eq!(rows, []);
    let said = line(&none);
    assert_eq!(said.matches("The release has no layout of ").count(), 1, "{said}");
    assert!(
        said.contains(" of +CAB1: what stands there is compared by its parts and wires alone"),
        "{said}"
    );
    let mut no_door = release();
    for n in [DOOR, LAMP + AT, STUD] {
        gone(&mut no_door, n);
    }
    let (_, rows) = work_on(&no_door, |fx| *fx = release());
    assert_eq!(rows, []);
    let said = line(&no_door);
    assert!(
        said.starts_with("The release has no layout of the door of +CAB1: "),
        "{said}"
    );
}

/// The release's parts had no holes: the holes of today's are no work on what stands where it stood.
#[test]
fn a_part_that_got_its_holes_later_is_not_drilled_again() {
    let mut old = release();
    for p in old.lib.iter_mut() {
        if let Some(mech) = p.get_mut("mech").and_then(Value::as_object_mut) {
            mech.remove("holes");
        }
    }
    let (_, rows) = work_on(&old, |fx| *fx = release());
    assert_eq!(rows, []);
}

/// What moved less than half a millimetre did not move, in the door and on the plate alike.
#[test]
fn half_a_millimetre_is_no_move() {
    let by = |nm: i64| {
        work(|fx| {
            fx.record(LAMP + AT)["pose"] = pose(200 * MM + nm, 500 * MM, 0);
            fx.record(HEATER + AT)["pose"] = pose(400 * MM, 50 * MM + nm, 0);
        })
    };
    assert_eq!(by(400_000), []);
    assert_eq!(of(&by(600_000), A::MoveDevice).len(), 2);
}

/// A lamp that keeps its place keeps its hole, also where its part's hole was typed at another spot since: nothing is
/// closed behind it.
#[test]
fn what_keeps_its_place_keeps_its_hole() {
    let rows = work(|fx| {
        for p in &mut fx.lib {
            if p["part_number"] == json!("LMP-22") {
                p["mech"]["holes"][0]["y"] = json!(20 * MM);
            }
        }
    });
    assert_eq!(of(&rows, A::CloseHole), Vec::<&str>::new(), "{rows:?}");
}

/// The wire between a breaker and the heater, its length typed.
const WIRE: u128 = 0xb20;

fn wired(length: Option<&str>) -> Fx {
    let mut fx = release();
    fx.page(0xb21, 101, None, "multi_line", &[], "page");
    let mut wire = json!({"$k": "connection", "id": uid(WIRE), "page": uid(0xb21), "kind": "wire",
        "a": {"cp": [uid(F1 + 0x1000), 1]}, "b": {"cp": [uid(HEATER + 0x1000), 1]},
        "number": {"assigned": {"counter": 1}}});
    if let Some(l) = length {
        wire["overrides"] = json!({"length": l.parse::<i64>().expect("a length") * MM});
    }
    fx.push(wire);
    fx
}

/// A wire at a device that moved must be shown to reach; at one that slid less than the shop's reserve it does.
#[test]
fn a_wire_at_a_moved_device_is_checked() {
    let moved = |fx: &mut Fx| put(fx, HEATER, 500, 50, 0);
    let of_wire = |items: &[ReworkItem]| -> Vec<(A, Vec<ReworkReason>)> {
        (items.iter())
            .filter(|i| matches!(i.subject, ew_derive::ReworkSubject::Wire(_)))
            .map(|i| (i.action, i.reasons.clone()))
            .collect()
    };
    let why = vec![
        ReworkReason::Moved("-E1".to_owned()),
        ReworkReason::LengthUnknown(LengthOf::Wire),
    ];
    // Its length is not known, or was typed for the old way.
    for base in [wired(None), wired(Some("800"))] {
        let (items, _) = work_on(&base, moved);
        assert_eq!(of_wire(&items), [(A::CheckLength, why.clone())]);
    }
    // Typed anew: longer is a new wire, shorter only says its length.
    let typed = |mm: i64| {
        move |fx: &mut Fx| {
            moved(fx);
            fx.record(WIRE)["overrides"]["length"] = json!(mm * MM);
        }
    };
    let (items, _) = work_on(&wired(Some("800")), typed(950));
    let rows = of_wire(&items);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, A::Replace);
    let words = ew_derive::text::rework_reasons(&Q::new(&release().build()), &rows[0].1);
    assert_eq!(
        words.english(),
        "-E1 is moved; it is 150 mm too short to reach -E1:1: a new wire is cut"
    );
    let (items, _) = work_on(&wired(Some("800")), typed(700));
    assert_eq!(
        of_wire(&items),
        [(A::CheckLength, vec![ReworkReason::Moved("-E1".to_owned())])]
    );
    // The breakers slide 10 mm, less than the reserve; then 200 mm.
    let slide = |by: i64| {
        move |fx: &mut Fx| {
            for (i, d) in [F1, F2, F3].into_iter().enumerate() {
                put(fx, d, 100 + 18 * i as i64 + by, 0, 0);
            }
        }
    };
    let (items, _) = work_on(&wired(None), slide(10));
    assert_eq!(of_wire(&items), []);
    let (items, _) = work_on(&wired(None), slide(200));
    assert_eq!(
        of_wire(&items),
        [(
            A::CheckLength,
            vec![
                ReworkReason::Moved("-F1".to_owned()),
                ReworkReason::LengthUnknown(LengthOf::Wire)
            ]
        )]
    );
}

/// What a fitter sets on a device: a technical value of its own, by the name Properties gives it.
#[test]
fn a_changed_setting_is_checked() {
    let mut base = release();
    base.record(F1)["tech_data"] = json!([{"key": "trip_current", "value": "4 A"}]);
    let (_, rows) = work_on(&base, |fx| {
        fx.record(F1)["tech_data"] = json!([{"key": "trip_current", "value": "6 A"}]);
    });
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, A::CheckSetting);
    assert!(rows[0].1.contains("Trip current"), "{rows:?}");
    assert!(rows[0].1.ends_with(" 4 A → 6 A"), "{rows:?}");
}

/// A device that stands nowhere now misses its place; one that the release placed nowhere is placed and drilled for.
#[test]
fn a_place_that_is_missing_is_said() {
    let off = work(|fx| gone(fx, HEATER + AT));
    let there = "Mounting plate of +CAB1 · X 430, Y 90 mm from its bottom-left corner, in holes H7, H8";
    assert_eq!(of(&off, A::MoveDevice), [format!("{there} → place missing")]);
    let mut base = release();
    gone(&mut base, HEATER + AT);
    let (_, placed) = work_on(&base, |fx| *fx = release());
    assert_eq!(of(&placed, A::MoveDevice), [format!("place missing → {there}")]);
    assert_eq!(of(&placed, A::MakeHoles).len(), 1, "{placed:?}");
}

/// A bent duct has no centre line in words: its row names the page that draws it.
#[test]
fn a_bent_duct_names_its_page() {
    let rows = work(|fx| {
        straight(fx, 0xb10, "duct", 620, (50, 550));
        fx.with(
            "path",
            json!([[50 * MM, 620 * MM], [300 * MM, 620 * MM], [300 * MM, 680 * MM]]),
        );
    });
    let mounted = of(&rows, A::Mount);
    assert_eq!(mounted.len(), 1, "{rows:?}");
    assert!(mounted[0].contains("see its line on the layout"), "{mounted:?}");
    assert!(mounted[0].contains("cut to 310 mm"), "{mounted:?}");
}

/// The words in Dutch write a size with a comma, a size of a text's own and one with a tag's point beside it alike.
#[test]
fn a_size_is_written_in_the_readers_language() {
    let (items, _) = work_on(&release(), |fx| put(fx, LAMP, 300, 20, 0));
    let nl = "nl-NL".parse().expect("a tag");
    let hole = items.iter().find(|i| i.action == A::MakeHoles).expect("a row");
    let all = ew_derive::text::in_languages(&ew_derive::text::rework_changes(&hole.changes));
    let words = ew_derive::text_in(&all, Some(&nl));
    assert!(words.contains("Ø 22,3"), "{words}");
}

/// A main switch on the first rail with its handle in the door, a part beside its own.
const SWITCH: u128 = 0xc30;
const HANDLE: u128 = 0xc31;

fn with_switch() -> Fx {
    let mut fx = release();
    device(&mut fx, SWITCH, "Q", 9, Some(P_BREAKER));
    fx.record(SWITCH)["parts"] = json!([
        {"part": {"copy": uid(P_BREAKER)}, "qty": "1"},
        {"part": {"copy": uid(P_LAMP)}, "qty": "1", "added": 1}
    ]);
    place(&mut fx, SWITCH, rail(RAIL), pose(300 * MM, 0, 0));
    fx.with("part", json!({"copy": uid(P_BREAKER)}));
    fx.push(
        json!({"$k": "placement", "id": uid(HANDLE), "device": uid(SWITCH), "carrier": face(DOOR),
            "part": {"copy": uid(P_LAMP)}, "added": 1, "pose": pose(300 * MM, 300 * MM, 0)}),
    );
    fx
}

/// The records of `kind`, each with its ID.
fn records(fx: &Fx, kind: &str) -> Vec<Value> {
    (fx.records.iter().filter(|r| r["$k"] == json!(kind)))
        .cloned()
        .collect()
}

/// The records with the ID `id`, and what names it as its device or its strip, taken out.
fn take_all(fx: &mut Fx, id: &Value) {
    let of = |r: &Value| r["id"] == *id || r["device"] == *id || r["terminal"]["strip"] == *id;
    let gone: Vec<Value> = (fx.records.iter().filter(|r| of(r)))
        .map(|r| r["id"].clone())
        .collect();
    fx.records.retain(|r| !of(r) && !gone.contains(&r["device"]));
}

fn is_of(i: &ReworkItem, id: &Value) -> bool {
    let is = |d: String| json!(d) == *id;
    match &i.subject {
        ReworkSubject::Device(d) => is(d.to_string()),
        ReworkSubject::Label(_, t) => t.device().is_some_and(|d| is(d.to_string())),
        ReworkSubject::Carrier(c) => is(c.to_string()),
        _ => false,
    }
}

/// Everything that stands in the cabinet, walked by the records of the fixture and not by kinds a test names: what is new
/// says where it goes in one row, a strip with its terminals too, and what is gone where it stood.
#[test]
fn everything_new_or_gone_says_where_it_stands() {
    let full = with_switch();
    let mut things: Vec<Value> = (records(&full, "placement").iter())
        .map(|p| p["device"].clone())
        .chain(records(&full, "carrier").iter().map(|c| c["id"].clone()))
        .collect();
    things.sort_by_key(ToString::to_string);
    things.dedup();
    assert!(!things.is_empty());
    let places = |id: &Value| {
        (records(&full, "placement").iter())
            .filter(|p| p["device"] == *id)
            .count()
    };
    for id in &things {
        // What stands on a rail that is not there goes with it.
        let mut without = full.clone();
        take_all(&mut without, id);
        let on_it: Vec<Value> = (records(&full, "placement").iter())
            .filter(|p| p["carrier"]["carrier"] == *id)
            .map(|p| p["device"].clone())
            .collect();
        on_it.iter().for_each(|d| take_all(&mut without, d));
        for (base, now, actions) in [
            (&without, &full, [A::MountDevice, A::Mount]),
            (&full, &without, [A::RemoveDevice, A::TakeOut]),
        ] {
            let (items, rows) = work_on(base, |fx| *fx = now.clone());
            let of: Vec<usize> = (0..items.len())
                .filter(|i| is_of(&items[*i], id) && actions.contains(&items[*i].action))
                .collect();
            assert_eq!(of.len(), 1, "one row of {id}: {rows:?}");
            let words = &rows[of[0]].1;
            let said = items[of[0]]
                .places
                .len()
                .max(usize::from(words.contains(" of +CAB1 · ")));
            assert_eq!(said, places(id).max(1), "where {id} stands: {rows:?}");
            let terminals = [A::AddTerminal, A::RemoveTerminal];
            assert!(rows.iter().all(|(a, _)| !terminals.contains(a)), "{rows:?}");
        }
    }
}

/// Each place of each device, walked the same way: one that stands elsewhere or nowhere has a row of its device, also
/// where another place of the same device stays.
#[test]
fn each_place_that_changed_has_a_row() {
    let full = with_switch();
    let there = |rows: &[ReworkItem], p: &Value| {
        let rail = p["carrier"].get("carrier").cloned().unwrap_or_default();
        (rows.iter()).any(|i| {
            (i.action == A::MoveDevice && is_of(i, &p["device"])) || (i.action == A::Slide && is_of(i, &rail))
        })
    };
    for p in records(&full, "placement") {
        let id = p["id"].clone();
        let (items, rows) = work_on(&full, |fx| {
            let r = fx.records.iter_mut().find(|r| r["id"] == id).expect("a place");
            let x = r["pose"]["t"][0].as_i64().expect("a number");
            r["pose"]["t"][0] = json!(x + 5 * MM);
        });
        assert!(there(&items, &p), "{p} went 5 mm: {rows:?}");
        let (items, rows) = work_on(&full, |fx| fx.records.retain(|r| r["id"] != id));
        assert!(there(&items, &p), "{p} is gone: {rows:?}");
        let missing = of(&rows, A::MoveDevice);
        assert!(
            missing.len() == 1 && missing[0].ends_with(" → place missing"),
            "{p} is gone: {rows:?}"
        );
    }
}

/// The review's finding: eight rows "Add terminal" for a new strip, and none said on which rail. One row says where it
/// goes, which terminals it has and what closes it; a terminal added to a strip the release had keeps its own row.
#[test]
fn a_new_strip_is_one_row_with_its_terminals_and_its_brackets() {
    let mut closed = release();
    for (n, number, kind) in [(0xc40, "BRK-6", "end_bracket"), (0xc41, "PLT-2", "accessory")] {
        closed.lib_item(
            "part",
            n,
            json!({"meta": {}, "kind": kind, "part_number": number, "mech": {"width": 2 * MM, "height": 50 * MM},
                "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
        );
    }
    closed.record(STRIP)["strip"] = json!({"accessories": [
        {"part": {"copy": uid(0xc40)}, "after_seq": 40, "kind": "end_clamp"},
        {"part": {"copy": uid(0xc41)}, "after_seq": 40, "kind": "end_plate"}
    ]});
    let mut base = closed.clone();
    take_all(&mut base, &json!(uid(STRIP)));
    let (items, rows) = work_on(&base, |fx| *fx = closed.clone());
    let place = "Rail 2 · Mounting plate of +CAB1 · ";
    assert_eq!(
        rows,
        [row(
            A::MountDevice,
            "terminals 1 to 4, 4 in all; End bracket: 2 × BRK-6; End plate: 1 × PLT-2"
        )]
    );
    let words = ew_derive::text::device_places(&Q::new(&closed.build()), &items[0].places).english();
    assert!(words.starts_with(place), "{words}");
    let (_, rows) = work_on(&closed, |fx| *fx = base.clone());
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, A::RemoveDevice);
    // A strip of the release that had no terminal stood nowhere.
    let mut bare = closed.clone();
    for i in 1..=4 {
        take_out(&mut bare, T + i);
    }
    let (_, rows) = work_on(&bare, |fx| *fx = closed.clone());
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, A::MountDevice);
}

/// A part beside the device's own that has a place says where it goes and where it stood; the device stays.
#[test]
fn a_part_with_a_place_of_its_own_says_where() {
    let mut base = with_switch();
    gone(&mut base, HANDLE);
    base.record(SWITCH)["parts"] = json!([{"part": {"copy": uid(P_BREAKER)}, "qty": "1"}]);
    let (_, added) = work_on(&base, |fx| *fx = with_switch());
    let there = "Door of +CAB1 · X 315, Y 315 mm from its bottom-left corner, in hole H";
    let said = of(&added, A::ChangeParts);
    assert_eq!(said.len(), 1, "{added:?}");
    assert!(
        said[0].starts_with(&format!("LMP-22 goes here: {there}")) && said[0].ends_with("; fit 1 × LMP-22"),
        "{added:?}"
    );
    assert_eq!(of(&added, A::MakeHoles).len(), 1, "{added:?}");
    let (_, off) = work_on(&with_switch(), |fx| *fx = base.clone());
    let said = of(&off, A::ChangeParts);
    assert!(
        said.len() == 1 && said[0].starts_with(&format!("LMP-22 comes off here: {there}")),
        "{off:?}"
    );
    // The switch loses its place on the rail while its handle keeps its own.
    let (_, off_rail) = work_on(&with_switch(), |fx| gone(fx, SWITCH + AT));
    assert_eq!(
        off_rail,
        [row(
            A::MoveDevice,
            "BRK-18: Rail 1 · Mounting plate of +CAB1 · 291–309 mm from its left end → place missing"
        )]
    );
}

/// What the rows of `action` wait for, each by its words.
fn waits(base: &Fx, action: A, change: impl FnOnce(&mut Fx)) -> Vec<String> {
    let (items, _) = work_on(base, change);
    let now = Q::new(&base.build());
    (items.iter().filter(|i| i.action == action))
        .map(|i| ew_derive::text::rework_reasons(&now, &i.reasons).english())
        .collect()
}

/// The list is worked from top to bottom: what still stands where a thing goes or a hole is made is named, whether it
/// comes out or goes elsewhere, and is not where its own row stands above.
#[test]
fn what_still_stands_in_the_way_is_named() {
    let mut base = release();
    device(&mut base, NEW, "H", 2, Some(P_LAMP));
    place(&mut base, NEW, face(DOOR), pose(300 * MM, 500 * MM, 0));
    // The first lamp goes where the second leaves.
    let chain = |fx: &mut Fx| {
        put(fx, LAMP, 300, 500, 0);
        put(fx, NEW, 400, 500, 0);
    };
    let there = "-H2 is still there: take it off first";
    assert_eq!(waits(&base, A::MoveDevice, chain), [there, ""]);
    // The other way round the second stands free when the first has gone.
    let back = |fx: &mut Fx| {
        put(fx, LAMP, 100, 500, 0);
        put(fx, NEW, 200, 500, 0);
    };
    assert_eq!(waits(&base, A::MoveDevice, back), ["", ""]);
    let swap = |fx: &mut Fx| {
        put(fx, LAMP, 300, 500, 0);
        put(fx, NEW, 200, 500, 0);
    };
    assert_eq!(
        waits(&base, A::MoveDevice, swap),
        [there, "-H1 is still there: take it off first"]
    );
    // A hole under the old place of the lamp itself, and under one that comes out in a later step.
    let near = waits(&base, A::MakeHoles, |fx| put(fx, LAMP, 210, 500, 0));
    assert_eq!(near, ["-H1 is still there: take it off first"]);
    let replaced = waits(&base, A::MakeHoles, |fx| {
        take_out(fx, NEW);
        put(fx, LAMP, 310, 500, 0);
    });
    assert_eq!(replaced, ["-H2 stands there: take it out first, step 2"]);
    // A run that slides into the place another device leaves for the other rail.
    let slide = waits(&base, A::Slide, |fx| {
        fx.record(F3 + AT)["carrier"] = rail(RAIL_2);
        put(fx, F3, 300, 0, 0);
        put(fx, F2, 130, 0, 0);
    });
    assert_eq!(slide, ["-F3 is still there: take it off first"]);
    // A rail and a duct change places.
    let line = |y: i64| json!([[50 * MM, y * MM], [550 * MM, y * MM]]);
    let carriers = waits(&base, A::MoveCarrier, |fx| {
        fx.record(RAIL)["path"] = line(350);
        fx.record(DUCT)["path"] = line(500);
    });
    assert_eq!(carriers.len(), 2, "{carriers:?}");
    assert!(
        carriers[0].starts_with("Duct 1 is still there") || carriers[0].starts_with("Rail 1 is still there"),
        "{carriers:?}"
    );
}

/// A device that is not fitted any more leaves its hole open in a door; one the release did not fit either is as it was.
#[test]
fn a_device_not_fitted_leaves_its_hole() {
    let off = |fx: &mut Fx| fx.record(LAMP)["state"] = json!("not_fitted");
    let rows = work(off);
    assert_eq!(of(&rows, A::RemoveDevice).len(), 1, "{rows:?}");
    assert_eq!(
        of(&rows, A::CloseHole),
        [
            "Door of +CAB1 · Ø 22.3 at X 215, Y 515 mm from its bottom-left corner: nothing stands in it any more"
        ]
    );
    let mut base = release();
    off(&mut base);
    let (_, rows) = work_on(&base, |fx| fx.record(SPACE)["name"] = json!("Main"));
    assert_eq!(rows, []);
}

/// A smaller hole where a larger one is cannot be made: the row stays and says so.
#[test]
fn a_larger_hole_takes_no_smaller_one() {
    let mut base = release();
    base.record(STUD)["surface"] = json!(uid(PLATE));
    base.record(STUD)["at"] = json!([410 * MM, 60 * MM]);
    gone(&mut base, HEATER + AT);
    let why = waits(&base, A::MakeHoles, |fx| {
        gone(fx, STUD);
        place(fx, HEATER, face(PLATE), pose(400 * MM, 50 * MM, 0));
    });
    assert_eq!(
        why,
        ["the hole there is larger and cannot take the new thread: do not drill it"]
    );
    let mut large = release();
    large.record(LAMP)["parts"] = json!([{"part": {"copy": uid(P_LAMP_30)}, "qty": "1"}]);
    let why = waits(&large, A::MakeHoles, |fx| *fx = release());
    assert_eq!(why.len(), 1, "{why:?}");
    assert!(
        why[0].contains("the hole there is larger than the new one: do not drill it"),
        "{why:?}"
    );
}

/// A rail drawn from its other end turns what stands on it and takes it to the other side: one row for each device.
#[test]
fn a_rail_drawn_the_other_way_is_one_row_a_device() {
    let (items, rows) = work_on(&release(), |fx| {
        let path = fx.record(RAIL)["path"].as_array().expect("a path").clone();
        fx.record(RAIL)["path"] = json!([path[1], path[0]]);
    });
    assert_eq!(of(&rows, A::Slide), Vec::<&str>::new());
    for d in [F1, F2, F3] {
        let of: Vec<_> = items.iter().filter(|i| is_of(i, &json!(uid(d)))).collect();
        assert_eq!(of.len(), 1, "{rows:?}");
    }
}

/// The review's finding: wires that went along with a rail had no row, or one that said too little. What stands beside
/// the rail stays, so the way of each is another; only a wire on one device goes along with it. How much longer it may be
/// is the shop's reserve.
#[test]
fn a_wire_that_went_along_with_a_rail_is_checked() {
    let up = |fx: &mut Fx| fx.record(RAIL)["path"] = json!([[50 * MM, 600 * MM], [550 * MM, 600 * MM]]);
    let between = |a: (u128, u16), b: (u128, u16), length: i64| {
        let mut fx = wired(Some("800"));
        fx.record(WIRE)["a"] = json!({"cp": [uid(a.0 + 0x1000), a.1]});
        fx.record(WIRE)["b"] = json!({"cp": [uid(b.0 + 0x1000), b.1]});
        fx.record(WIRE)["overrides"]["length"] = json!(length * MM);
        fx
    };
    let of_wire = |base: &Fx, now: Fx| -> Vec<(A, String)> {
        let (items, _) = work_on(base, |fx| *fx = now);
        let q = Q::new(&base.build());
        (items
            .iter()
            .filter(|i| matches!(i.subject, ReworkSubject::Wire(_))))
        .map(|i| {
            (
                i.action,
                ew_derive::text::rework_reasons(&q, &i.reasons).english(),
            )
        })
        .collect()
    };
    let moved = |length: i64| {
        let mut now = between((F1, 1), (F3, 1), length);
        up(&mut now);
        of_wire(&between((F1, 1), (F3, 1), 500), now)
    };
    let both = "-F1 is moved; -F3 is moved";
    // Before Route the way's length is the old one; after it, longer than the reserve covers, or not.
    assert_eq!(
        moved(500),
        [(
            A::CheckLength,
            format!("{both}; the new way's length is not known: check that the wire reaches")
        )]
    );
    assert_eq!(moved(540), [(A::CheckLength, both.to_owned())]);
    let short = moved(660);
    assert_eq!(short.len(), 1, "{short:?}");
    assert_eq!(short[0].0, A::Replace);
    assert!(
        short[0].1.contains("it is 160 mm too short to reach -F1:1"),
        "{short:?}"
    );
    // A jumper on the device itself, and one between two terminals of a strip that moved.
    let mut jumper = between((F1, 1), (F1, 2), 100);
    let base = jumper.clone();
    up(&mut jumper);
    assert_eq!(of_wire(&base, jumper), []);
    let base = between((T + 1, 1), (T + 4, 1), 100);
    let mut strip = base.clone();
    strip.record(RAIL_2)["path"] = json!([[50 * MM, 100 * MM], [550 * MM, 100 * MM]]);
    assert_eq!(of_wire(&base, strip), []);
}

/// A device with two places takes along what ends at the place that moved: the handle of a switch goes elsewhere in the
/// door, and the wires at the switch on its rail stay as they are; one at the handle's own contact is checked.
#[test]
fn a_wire_ends_at_one_place_of_its_device() {
    let at_handle = SWITCH + 0x1001;
    let between = |function: u128| {
        let mut fx = with_switch();
        fx.function(at_handle, Some(SWITCH), FN, false)
            .with("added", json!(1));
        fx.page(0xb21, 101, None, "multi_line", &[], "page");
        fx.push(
            json!({"$k": "connection", "id": uid(WIRE), "page": uid(0xb21), "kind": "wire",
            "a": {"cp": [uid(function), 1]}, "b": {"cp": [uid(F1 + 0x1000), 1]},
            "number": {"assigned": {"counter": 1}}, "overrides": {"length": 500 * MM}}),
        );
        fx
    };
    let checked = |function: u128, moved: u128| {
        let rows = work_on(&between(function), |fx| {
            let x = fx.record(moved)["pose"]["t"][0].as_i64().expect("a number");
            fx.record(moved)["pose"]["t"][0] = json!(x + 150 * MM);
        });
        of(&rows.1, A::CheckLength).len()
    };
    assert_eq!(checked(SWITCH + 0x1000, HANDLE), 0);
    assert_eq!(checked(SWITCH + 0x1000, SWITCH + AT), 1);
    assert_eq!(checked(at_handle, HANDLE), 1);
    assert_eq!(checked(at_handle, SWITCH + AT), 0);
}

/// A new device whose own place is known and that of its handle is not says both.
#[test]
fn a_new_device_names_its_part_without_a_place() {
    let mut now = with_switch();
    gone(&mut now, HANDLE);
    let (_, rows) = work_on(&release(), |fx| *fx = now);
    let mount = of(&rows, A::MountDevice);
    assert_eq!(mount, ["LMP-22: place missing"], "{rows:?}");
}

/// A wire whose part the release did not name is the wire it was; one part for another is another wire.
#[test]
fn a_wire_part_that_is_only_named_now_is_no_work() {
    let with = |part: Option<u128>| {
        let mut fx = wired(Some("800"));
        for (n, number) in [(0xc50, "WIRE-A"), (0xc51, "WIRE-B")] {
            let maker =
                json!({"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"});
            fx.lib_item(
                "part",
                n,
                json!({"meta": {}, "kind": "wire", "part_number": number, "unit": "metre", "manufacturer": maker}),
            );
        }
        if let Some(p) = part {
            fx.record(WIRE)["overrides"]["wire_part"] = json!({"copy": uid(p)});
        }
        fx
    };
    let rows = |base: Option<u128>, now: Option<u128>| work_on(&with(base), |fx| *fx = with(now)).1;
    assert_eq!(rows(None, Some(0xc50)), []);
    let other = rows(Some(0xc50), Some(0xc51));
    assert_eq!(other, [row(A::Replace, "wire part WIRE-A → WIRE-B")]);
}

const DUCT_2: u128 = 0xb40; // of no wire
const DUCT_3: u128 = 0xb41; // upright, from the release's duct down past the heater
const OTHER: u128 = 0xb42; // another part for a rail or a duct
const LAID: u128 = 0xb60;

/// `fx` with the ways Route lays in its cabinet, stored as Route stores them.
fn laid(mut fx: Fx) -> Fx {
    fx.records.retain(|r| r["$k"] != json!("committed_route"));
    let plan = plan_routes(&Q::new(&fx.build()), common::id(SPACE), &RouteScope::All);
    for w in plan.wires {
        let Planned::Way(way) = w.planned else { continue };
        let mut r = serde_json::to_value(way.record(common::id(SPACE), w.wire.wire.id)).expect("a record");
        r["$k"] = json!("committed_route");
        fx.push(r);
    }
    fx
}

/// The release with three ducts and its wires laid: along one duct and along two, into the door, along none; and one that
/// has no way.
fn laid_release() -> Fx {
    let mut fx = release();
    let maker = json!({"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"});
    let other = json!({"meta": {}, "kind": "duct", "part_number": "OTHER-1", "manufacturer": maker});
    fx.lib_item("part", OTHER, other);
    straight(&mut fx, DUCT_2, "duct", 650, (50, 550));
    straight(&mut fx, DUCT_3, "duct", 0, (0, 0));
    fx.record(DUCT_3)["path"] = json!([[380 * MM, 40 * MM], [380 * MM, 350 * MM]]);
    // Over the heater: its wires go down the upright duct.
    put(&mut fx, PLAIN, 400, 150, 0);
    fx.page(0xb21, 101, None, "multi_line", &[], "page");
    let ends = [
        ((F1, 2), (HEATER, 1)),
        ((F1, 1), (F3, 2)),
        ((F2, 1), (LAMP, 1)),
        ((F2, 2), (F3, 1)),
        ((PLAIN, 1), (F3, 2)),
        ((T + 1, 1), (HEATER, 2)),
    ];
    for (n, (a, b)) in ends.into_iter().enumerate() {
        let end = |(d, idx): (u128, u16)| json!({"cp": [uid(d + 0x1000), idx]});
        fx.push(
            json!({"$k": "connection", "id": uid(LAID + n as u128), "page": uid(0xb21), "kind": "wire",
            "a": end(a), "b": end(b), "number": {"assigned": {"counter": n + 1}}}),
        );
    }
    laid(fx)
}

/// The way of each wire of `fx` that Route laid, by the wire's ID.
fn ways(fx: &Fx) -> BTreeMap<String, CommittedRoute> {
    (records(fx, "committed_route").into_iter())
        .map(|r| {
            let way: CommittedRoute = serde_json::from_value(r).expect("a way");
            (way.wire.to_string(), way)
        })
        .collect()
}

/// The rows of each wire, by the wire's ID.
type WireRows = BTreeMap<String, Vec<ReworkItem>>;

/// The rows between `base` and `now`: of the wires, and what the list says of each rail and duct.
fn wire_rows(base: &Fx, now: &Fx) -> (WireRows, Vec<(Value, A)>) {
    let (mut wires, mut carriers) = (WireRows::new(), Vec::new());
    for i in work_on(base, |fx| *fx = now.clone()).0 {
        match &i.subject {
            ReworkSubject::Wire(w) => wires.entry(w.wire.id.to_string()).or_default().push(i),
            ReworkSubject::Carrier(c) if !matches!(i.action, A::MakeHoles | A::Slide) => {
                carriers.push((json!(c.to_string()), i.action));
            }
            _ => {}
        }
    }
    (wires, carriers)
}

/// The wires that the rail or duct `carrier` carried in `fx`: those whose way ran in it, and those with an end on a device
/// that stands on it.
fn carried_by(fx: &Fx, carrier: &Value) -> BTreeSet<String> {
    let of = |id: &Value| {
        fx.records
            .iter()
            .find(|r| r["id"] == *id)
            .expect("a record")
            .clone()
    };
    let on_it = |cp: &Value| {
        let device = of(&of(&cp["cp"][0])["device"]);
        let stands = device["terminal"].get("strip").unwrap_or(&device["id"]);
        (records(fx, "placement").iter())
            .any(|p| p["device"] == *stands && p["carrier"].get("carrier") == Some(carrier))
    };
    let at_it = (records(fx, "connection").into_iter())
        .filter(|c| on_it(&c["a"]) || on_it(&c["b"]))
        .map(|c| c["id"].as_str().expect("an ID").to_owned());
    let in_it = (ways(fx).into_iter())
        .filter(|(_, w)| {
            (w.way.iter()).any(|s| matches!(s, WayStep::Duct(d) if json!(d.carrier.to_string()) == *carrier))
        })
        .map(|(wire, _)| wire);
    at_it.chain(in_it).collect()
}

/// The review's finding: a wire in a duct that went elsewhere had no row, or one that did not say it is too short. Every
/// rail and every duct of the cabinet is walked, read from its records: moved, gone, and exchanged for another part, each
/// before Route lays the wires again and after it. Whatever rail or duct the list then has a row of, every wire it carried
/// has one row that says what became of it, or names the device that went along, and no other wire has one; after Route
/// a wire that is longer than the reserve covers is cut anew.
#[test]
fn everything_a_rail_or_a_duct_carried_is_checked() {
    let base = laid_release();
    let was = ways(&base);
    assert!(was.values().any(|w| w.way.len() > 1), "{was:?}");
    let length = |fx: &Fx, w: &CommittedRoute| {
        let door = w.way.iter().any(|s| matches!(s, WayStep::Door(_)));
        routed_length(&Q::new(&fx.build()), w.run, door).0
    };
    let (mut carried, mut short) = (BTreeSet::new(), 0);
    for c in records(&base, "carrier") {
        let id = c["id"].clone();
        let mut changed: Vec<(&str, Fx)> = ["moved", "gone", "exchanged"].map(|w| (w, base.clone())).into();
        for (what, now) in &mut changed {
            let at = now.records.iter().position(|r| r["id"] == id).expect("a carrier");
            match *what {
                "moved" => {
                    for p in now.records[at]["path"].as_array_mut().expect("a path") {
                        p[1] = json!(p[1].as_i64().expect("a number") - 70 * MM);
                    }
                }
                // What stands on a rail that is gone has no place.
                "gone" => (now.records).retain(|r| r["id"] != id && r["carrier"].get("carrier") != Some(&id)),
                _ => now.records[at]["part"] = json!({"copy": uid(OTHER)}),
            }
        }
        for (what, before) in changed {
            for (routed, now) in [(false, before.clone()), (true, laid(before))] {
                let at = format!("{id} {what}, routed {routed}");
                let (rows, carriers) = wire_rows(&base, &now);
                assert!(carriers.iter().any(|(c, _)| *c == id), "{at}: {carriers:?}");
                let mut wires = BTreeSet::new();
                for (c, action) in &carriers {
                    let fate = match action {
                        A::MoveCarrier => CarrierFate::Moved,
                        A::ReplaceCarrier => CarrierFate::Replaced,
                        A::TakeOut => CarrierFate::Removed,
                        _ => continue,
                    };
                    for wire in carried_by(&base, c) {
                        let of = rows.get(&wire).map_or(&[][..], Vec::as_slice);
                        assert_eq!(of.len(), 1, "{at}: {wire} {of:?}");
                        let said = of[0].reasons.iter().any(|r| match r {
                            ReworkReason::Carrier(_, f) => *f == fate,
                            ReworkReason::Moved(_) => fate != CarrierFate::Replaced,
                            _ => false,
                        });
                        assert!(said, "{at}: {:?}", of[0].reasons);
                        wires.insert(wire);
                    }
                }
                let is = ways(&now);
                for (wire, of) in &rows {
                    // A wire that Route laid another way since says that, and nothing of a rail or duct.
                    if !wires.contains(wire) {
                        let why = &of[0].reasons;
                        assert!(routed && why[..] == [ReworkReason::Rerouted], "{at}: {why:?}");
                        continue;
                    }
                    let longer = routed
                        && matches!((was.get(wire), is.get(wire)), (Some(b), Some(a))
                            if length(&now, a) - length(&base, b) > 50 * MM);
                    assert_eq!(of[0].action == A::Replace, longer, "{at}: {of:?}");
                    short += usize::from(longer);
                }
                carried.extend(wires);
            }
        }
    }
    assert!(short > 0);
    assert_eq!(carried.len(), records(&base, "connection").len());
}

/// What the row of a wire in a moved duct says, before Route and after it; a wire on one device goes along with its rail,
/// and has a row all the same where its duct moved.
#[test]
fn a_wire_in_a_moved_duct_says_what_moved() {
    let down = |fx: &mut Fx| {
        fx.record(DUCT)["path"] = json!([[50 * MM, 250 * MM], [550 * MM, 250 * MM]]);
    };
    let of_first = |now: &Fx, base: &Fx| {
        let rows = wire_rows(base, now).0;
        let of = &rows[&uid(LAID + 1)][0];
        let q = Q::new(&now.build());
        (
            of.action,
            ew_derive::text::rework_reasons(&q, &of.reasons).english(),
        )
    };
    let mut base = laid_release();
    gone(&mut base, DUCT_2);
    gone(&mut base, DUCT_3);
    let mut base = laid(base);
    let mut now = base.clone();
    down(&mut now);
    assert_eq!(
        of_first(&now, &base),
        (
            A::CheckLength,
            "Duct 1 is moved; the new way's length is not known: check that the wire reaches".to_owned()
        )
    );
    let (action, words) = of_first(&laid(now), &base);
    assert_eq!(action, A::Replace);
    assert_eq!(
        words,
        "Duct 1 is moved; Route laid its way again; it is 200 mm too short to reach -F3:2: a new wire is cut"
    );
    // Both its ends on one breaker.
    base.record(LAID + 1)["b"] = json!({"cp": [uid(F1 + 0x1000), 2]});
    for r in &mut base.records {
        if r["$k"] == json!("committed_route") && r["wire"] == json!(uid(LAID + 1)) {
            r["ends"][1]["cp"] = json!([uid(F1 + 0x1000), 2]);
        }
    }
    let mut now = base.clone();
    now.record(RAIL)["part"] = json!({"copy": uid(OTHER)});
    assert!(!wire_rows(&base, &now).0.contains_key(&uid(LAID + 1)));
    down(&mut now);
    assert_eq!(wire_rows(&base, &now).0[&uid(LAID + 1)][0].action, A::CheckLength);
}

/// A way runs over a door's hinge as it runs in a duct: another hinge side, another cabinet or no door any more is said
/// of the wire that crosses there and of no other.
#[test]
fn a_wire_over_a_doors_hinge_is_checked() {
    let base = laid_release();
    let over: Vec<String> = (ways(&base).into_iter())
        .filter(|(_, w)| w.way.iter().any(|s| matches!(s, WayStep::Door(_))))
        .map(|(wire, _)| wire)
        .collect();
    assert!(!over.is_empty());
    let says = |change: &dyn Fn(&mut Fx)| {
        let mut now = base.clone();
        change(&mut now);
        let rows = wire_rows(&base, &now).0;
        assert_eq!(rows.keys().collect::<Vec<_>>(), over.iter().collect::<Vec<_>>());
        let q = Q::new(&now.build());
        ew_derive::text::rework_reasons(&q, &rows[&over[0]][0].reasons).english()
    };
    let hinge = says(&|fx| fx.record(DOOR)["hinge"] = json!("right"));
    assert!(hinge.starts_with("the hinge of -U1 door is moved; "), "{hinge}");
    let other = says(&|fx| fx.record(BOX)["parts"][0]["part"] = json!({"copy": uid(P_BOX_2)}));
    assert!(other.starts_with("-U1 is replaced"), "{other}");
    let no_door = says(&|fx| {
        for n in [DOOR, STUD, LAMP + AT] {
            gone(fx, n);
        }
    });
    assert!(no_door.contains("Door of +CAB1 is removed"), "{no_door}");
}
