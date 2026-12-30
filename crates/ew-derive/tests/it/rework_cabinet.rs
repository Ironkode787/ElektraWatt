// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet's rows of the rework list (doc 13-rework-cabinet): what stands where, its holes, the rails and ducts, the
//! terminals' order and what is set on a device, on a cabinet of its own with made-up parts. Each row is read by its
//! action and its words, and beside it what must give no row.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;
use crate::rework_parts::work_on;

use common::{Fx, LIBRARY, uid};
use ew_derive::layout::{Planned, Quarter, RouteScope, plan_routes};
use ew_derive::{
    LengthOf, Q, ReworkAction as A, ReworkItem, ReworkReason, ReworkSubject, WireLength, WireRecordSet,
};
use ew_schema::{CarrierKind, CommittedRoute, WayStep};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

pub(crate) const HOME: u128 = 0xa00;
pub(crate) const SPACE: u128 = 0xa01;
pub(crate) const BOX: u128 = 0xa02;
pub(crate) const ENCLOSURE: u128 = 0xa03;
pub(crate) const PLATE: u128 = 0xa04;
pub(crate) const DOOR: u128 = 0xa05;
pub(crate) const RAIL: u128 = 0xa06;
pub(crate) const RAIL_2: u128 = 0xa07;
pub(crate) const DUCT: u128 = 0xa08;
pub(crate) const STUD: u128 = 0xa09;
pub(crate) const FN: u128 = 0xa10;
const P_BOX: u128 = 0xa20;
pub(crate) const P_BREAKER: u128 = 0xa21; // on a rail, 18 mm wide
pub(crate) const P_LAMP: u128 = 0xa22; // in a door, a hole of 22.3 mm
const P_LAMP_30: u128 = 0xa23; // in a door, a hole of 30.5 mm
const P_HEATER: u128 = 0xa24; // on the plate, two M4 screws
const P_PLAIN: u128 = 0xa25; // on the plate, a person's own part without holes
pub(crate) const P_TERMINAL: u128 = 0xa26;
const P_RAIL: u128 = 0xa27;
const P_DUCT: u128 = 0xa28;
const P_BOX_2: u128 = 0xa2a;
pub(crate) const F1: u128 = 0xa31;
pub(crate) const F2: u128 = 0xa32;
pub(crate) const F3: u128 = 0xa33;
pub(crate) const LAMP: u128 = 0xa34;
pub(crate) const HEATER: u128 = 0xa35;
pub(crate) const PLAIN: u128 = 0xa36;
pub(crate) const STRIP: u128 = 0xa37;
pub(crate) const T: u128 = 0xa40; // terminals 1 … 4
const NEW: u128 = 0xa50; // a device a test adds
/// The placement of the device `n`.
const AT: u128 = 0x100;
const HINGED: &str = "door";

pub(crate) fn pose(x: i64, y: i64, k: u8) -> Value {
    json!({"t": [x, y, 0], "q": Quarter::new(k).quat()})
}

pub(crate) fn rail(c: u128) -> Value {
    json!({"carrier": uid(c)})
}

pub(crate) fn face(s: u128) -> Value {
    json!({"surface": uid(s)})
}

pub(crate) fn place(fx: &mut Fx, device: u128, on: Value, pose: Value) {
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
pub(crate) fn take_out(fx: &mut Fx, d: u128) {
    for n in [d, d + 0x1000, d + AT] {
        gone(fx, n);
    }
}

/// A tag that no page numbers.
pub(crate) fn tag(letter: &str, counter: u32) -> Value {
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
                "Door of +CAB1 · Ø 22.3 at X 215, Y 515 mm from its bottom-left corner, no longer used"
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
                "cut to 500 → 530 mm; Mounting plate of +CAB1 · centre line at Y 500 mm, from X 50 to 580 mm from its bottom-left corner; move everything on it to the new one"
            )
        ]
    );
    let wider = work(|fx| fx.record(DUCT)["params"]["duct"]["width"] = json!(60 * MM));
    assert_eq!(of(&wider, A::ReplaceCarrier), ["duct 40 × 60 → 60 × 60 mm"]);
    // A new duct right across it cuts it in two; the pieces are named, not their sum.
    let crossed = work(|fx| {
        fx.push(
            json!({"$k": "carrier", "id": uid(0xb11), "surface": uid(PLATE), "kind": "duct", "part": {"copy": uid(P_DUCT)},
                "path": [[200 * MM, 280 * MM], [200 * MM, 420 * MM]],
                "params": {"duct": {"width": 40 * MM, "height": 60 * MM}}}),
        );
    });
    assert_eq!(of(&crossed, A::ReplaceCarrier), ["cut to 500 → 130 and 330 mm"]);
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
    assert_eq!(half, [row(A::MoveDevice, "turn it 180° in place")]);
    let quarter = work(|fx| put(fx, HEATER, 470, 60, 1));
    assert_eq!(
        of(&quarter, A::MoveDevice),
        ["turn it 90° anti-clockwise in place"]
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
    assert_eq!(put_in, [row(A::AddTerminal, "after -X1:2; TRM-5")]);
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
                "Door of +CAB1 · Ø 9.0 at X 50, Y 50 mm from its bottom-left corner, no longer used"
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
            .ends_with("; the holes are not known. The part has no hole data."),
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
            .all(|w| w.starts_with("all holes on this face"))
    );
    assert_eq!(
        of(&rows, A::ReplaceDevice),
        ["part BOX-1 → BOX-2; move everything on it to the new one"]
    );
    assert_eq!(of(&rows, A::CloseHole), Vec::<&str>::new());
}

/// A device without a part goes in and comes out by its record: it has no label.
#[test]
fn a_device_without_a_part_goes_in_and_comes_out() {
    let add = |fx: &mut Fx| device(fx, NEW, "K", 1, None);
    assert_eq!(work(add), [row(A::MountDevice, "place missing; no part chosen")]);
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
    let words = reasons_text(&Q::new(&release().build()), &mounted.reasons);
    assert_eq!(
        words.english(),
        "-F2 is still in that place. Take it out first, see step 2."
    );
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
        said.contains(" of +CAB1. Only the parts and wires there"),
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
        said.starts_with("The release has no layout of the door of +CAB1. "),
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
    let words = reasons_text(&Q::new(&release().build()), &rows[0].1);
    assert_eq!(
        words.english(),
        "-E1 is moved; it is 150 mm too short to reach -E1:1. Cut a new wire."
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

/// A bent duct has no centre line in words: its row names the page that draws it and the pieces it is cut to.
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
    assert!(mounted[0].contains("cut to 230 and 80 mm"), "{mounted:?}");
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
    let m = closed.build();
    let words =
        ew_derive::text::device_places(&Q::new(&m), &items[0].places, &|_, _| String::new()).english();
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

/// The reasons of a row in words, the devices of a stale way by their short tags.
fn reasons_text(now: &Q, reasons: &[ReworkReason]) -> ew_l10n::Text {
    ew_derive::text::rework_reasons(now, reasons, &ew_derive::short_names(now))
}

/// What the rows of `action` wait for, each by its words.
fn waits(base: &Fx, action: A, change: impl FnOnce(&mut Fx)) -> Vec<String> {
    let (items, _) = work_on(base, change);
    let now = Q::new(&base.build());
    (items.iter().filter(|i| i.action == action))
        .map(|i| reasons_text(&now, &i.reasons).english())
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
    let there = "-H2 is still there. Take it off first.";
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
        [there, "-H1 is still there. Take it off first."]
    );
    // A hole under the old place of the lamp itself, and under one that comes out in a later step.
    let near = waits(&base, A::MakeHoles, |fx| put(fx, LAMP, 210, 500, 0));
    assert_eq!(near, ["-H1 is still there. Take it off first."]);
    let replaced = waits(&base, A::MakeHoles, |fx| {
        take_out(fx, NEW);
        put(fx, LAMP, 310, 500, 0);
    });
    assert_eq!(
        replaced,
        ["-H2 is still in that place. Take it out first, see step 2."]
    );
    // A run that slides into the place another device leaves for the other rail.
    let slide = waits(&base, A::Slide, |fx| {
        fx.record(F3 + AT)["carrier"] = rail(RAIL_2);
        put(fx, F3, 300, 0, 0);
        put(fx, F2, 130, 0, 0);
    });
    assert_eq!(slide, ["-F3 is still there. Take it off first."]);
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
        ["the existing hole is too large for the new thread. Do not drill it."]
    );
    let mut large = release();
    large.record(LAMP)["parts"] = json!([{"part": {"copy": uid(P_LAMP_30)}, "qty": "1"}]);
    let why = waits(&large, A::MakeHoles, |fx| *fx = release());
    assert_eq!(why.len(), 1, "{why:?}");
    assert!(
        why[0].contains("the existing hole is larger than the new one. Do not drill it."),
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
        .map(|i| (i.action, reasons_text(&q, &i.reasons).english()))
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
            format!("{both}; the length of the new route is not known. Check that the wire is long enough.")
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
    assert_eq!(mount, ["LMP-22: place missing; BRK-18, LMP-22"], "{rows:?}");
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
const DUCT_4: u128 = 0xb43; // a test's own
const OTHER: u128 = 0xb42; // another part for a rail or a duct
const LARGE: u128 = 0xb44; // a part on a rail, four times as wide as the breaker and higher by more than the reserve
const LARGE_FACE: u128 = 0xb45; // one on a face
const LAID: u128 = 0xb60;
const DUCT_B: u128 = 0xe20; // of the second cabinet
const WIRE_B: u128 = 0xe21;

/// `fx` with the ways Route lays in its cabinet, stored as Route stores them.
fn laid(mut fx: Fx) -> Fx {
    fx.records.retain(|r| r["$k"] != json!("committed_route"));
    let q = Q::new(&fx.build());
    for space in records(&fx, "layout_space") {
        let space = space["id"].as_str().expect("an ID").parse().expect("an ID");
        for w in plan_routes(&q, space, &RouteScope::All).wires {
            let Planned::Way(way) = w.planned else { continue };
            let mut r = serde_json::to_value(way.record(space, w.wire.wire.id)).expect("a record");
            r["$k"] = json!("committed_route");
            fx.push(r);
        }
    }
    fx
}

/// The release with three ducts and its wires laid: along one duct and along two, over the hinge of the door, which hangs
/// on the right, directly, and two with both their ends on one thing; and one that has no way.
fn laid_release() -> Fx {
    let mut fx = release();
    let maker = json!({"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"});
    let other = json!({"meta": {}, "kind": "duct", "part_number": "OTHER-1", "manufacturer": maker});
    fx.lib_item("part", OTHER, other);
    for (n, mount) in [(LARGE, "ts35x7_5"), (LARGE_FACE, "screw")] {
        let mech = json!({"width": 72 * MM, "height": 210 * MM, "mount_kind": mount});
        let part =
            json!({"meta": {}, "kind": "device", "part_number": mount, "mech": mech, "manufacturer": maker});
        fx.lib_item("part", n, part);
    }
    fx.record(DOOR)["hinge"] = json!("right");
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
        ((F2, 1), (F2, 2)),
        ((T + 1, 2), (T + 4, 1)),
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

/// The rows of the wires between `base` and `now` that are about the wires themselves: not those of the ends that come
/// off an exchanged device and go back on.
fn wire_rows(base: &Fx, now: &Fx) -> WireRows {
    let mut wires = WireRows::new();
    for i in work_on(base, |fx| *fx = now.clone()).0 {
        if let ReworkSubject::Wire(w) = &i.subject
            && i.action != A::Reconnect
        {
            wires.entry(w.wire.id.to_string()).or_default().push(i);
        }
    }
    wires
}

/// What the row of each wire says moved, each thing once, by the wire's ID.
type Says = BTreeMap<String, BTreeSet<String>>;

/// What the reserve per end of the fixture's shop is.
const RESERVE: i64 = 50 * MM;

/// The length Route gives each wire of `fx`, where its way holds.
fn lengths(fx: &Fx) -> BTreeMap<String, i64> {
    let q = Q::new(&fx.build());
    (q.get::<WireRecordSet>(()).iter())
        .filter_map(|r| match r.length {
            WireLength::Routed { length, .. } => Some((r.wire.id.to_string(), length.0)),
            _ => None,
        })
        .collect()
}

/// The rows of the wires from `base` to `now`, before Route lays them again and after it: one for each wire of `says`,
/// which names what moved, and of the others none by this rule. After Route a wire is cut anew where it is longer than
/// the reserve covers, and a wire without a moved point has a row only where its length differs by more than that.
fn judge(base: &Fx, what: &str, now: Fx, says: &Says) {
    let was = lengths(base);
    for (routed, now) in [(false, now.clone()), (true, laid(now))] {
        let at = format!("{what}, routed {routed}");
        let (q, is) = (Q::new(&now.build()), lengths(&now));
        let mut said = Says::new();
        for (wire, of) in wire_rows(base, &now) {
            assert_eq!(of.len(), 1, "{at}: {of:?}");
            let moved: Vec<String> = (of[0].reasons.iter())
                .filter(|r| matches!(r, ReworkReason::Moved(_) | ReworkReason::Carrier(..)))
                .map(|r| reasons_text(&q, std::slice::from_ref(r)).english())
                .collect();
            let longer = is.get(&wire).zip(was.get(&wire)).map(|(is, was)| is - was);
            if moved.is_empty() {
                let laid_anew = routed && longer.is_none_or(|by| by.abs() > RESERVE);
                assert!(laid_anew, "{at}: {wire} {:?}", of[0]);
                continue;
            }
            let short = routed && longer.is_some_and(|by| by > RESERVE);
            let action = if short { A::Replace } else { A::CheckLength };
            assert_eq!(of[0].action, action, "{at}: {wire} {:?}", of[0].reasons);
            let once: BTreeSet<String> = moved.iter().cloned().collect();
            assert_eq!(once.len(), moved.len(), "{at}: {moved:?}");
            said.insert(wire, once);
        }
        assert_eq!(said, *says, "{at}");
    }
}

/// The device whose place each end of each wire of `fx` stands at: a terminal's strip.
fn ends(fx: &Fx) -> BTreeMap<String, [Value; 2]> {
    let of = |id: &Value| (fx.records.iter().find(|r| r["id"] == *id).cloned()).expect("a record");
    let stands = |cp: &Value| {
        let device = of(&of(&cp["cp"][0])["device"]);
        device["terminal"].get("strip").unwrap_or(&device["id"]).clone()
    };
    (records(fx, "connection").iter())
        .map(|c| {
            let id = c["id"].as_str().expect("an ID").to_owned();
            (id, [stands(&c["a"]), stands(&c["b"])])
        })
        .collect()
}

/// What the wires of `fx` say where the devices `moved` stand elsewhere; one with both its ends on one goes along.
fn at_devices(fx: &Fx, moved: &[Value]) -> Says {
    let name = |d: &Value| {
        let of = fx.records.iter().find(|r| r["id"] == *d).expect("a device");
        format!(
            "-{} is moved",
            of["tag"]["frozen"]["text"].as_str().expect("a tag")
        )
    };
    (ends(fx).into_iter())
        .filter(|(_, [a, b])| a != b)
        .map(|(wire, ends)| {
            (
                wire,
                ends.iter().filter(|d| moved.contains(d)).map(name).collect(),
            )
        })
        .filter(|(_, said): &(String, BTreeSet<String>)| !said.is_empty())
        .collect()
}

/// The record `id` of `fx`.
fn edit<'a>(fx: &'a mut Fx, id: &Value) -> &'a mut Value {
    (fx.records.iter_mut().find(|r| r["id"] == *id)).expect("the record")
}

fn point(p: &Value) -> [i64; 2] {
    [0, 1].map(|i| p[i].as_i64().expect("a number"))
}

/// Every change of the straight duct `duct` of the doc's table, on every wire whose way lies in it: a row where a point of
/// its stretch, of the positions its way names, is more than the reserve away from where a duct runs that way.
fn walk_duct(base: &Fx, duct: &Value) -> usize {
    let id = &duct["id"];
    let [p, q] = [0, 1].map(|i| point(&duct["path"][i]));
    let dir = [0, 1].map(|i| (q[i] - p[i]).signum());
    let len = (q[0] - p[0]).abs() + (q[1] - p[1]).abs();
    // The path with its start and its end each gone so far along the duct, and the whole so far across.
    let path = |start: i64, end: i64, across: i64| {
        let at = |p: [i64; 2], along: i64| [0, 1].map(|i| p[i] + dir[i] * along + dir[1 - i] * across);
        [at(p, start), at(q, end)]
    };
    let there = path(0, 0, 0);
    let again = json!(uid(0xbff));
    type Edit = fn(&mut Value);
    type Lies<'d> = Option<(&'d Value, [[i64; 2]; 2])>;
    let same: Edit = |_| ();
    let (anew, across) = (Some(&again), 70 * MM);
    // What changes; the duct of now by its record and where it lies, `None` for none; whether a point can have left it.
    let changes: Vec<(&str, Lies<'_>, Edit, bool)> = vec![
        ("stays", Some((id, there)), same, false),
        ("goes 40 mm across", Some((id, path(0, 0, 40 * MM))), same, false),
        ("goes 70 mm across", Some((id, path(0, 0, across))), same, true),
        (
            "goes 40 mm along",
            Some((id, path(40 * MM, 40 * MM, 0))),
            same,
            false,
        ),
        (
            "goes along by its length",
            Some((id, path(len, len, 0))),
            same,
            true,
        ),
        ("is 20 mm longer", Some((id, path(0, 20 * MM, 0))), same, false),
        ("is 10 mm shorter", Some((id, path(0, -10 * MM, 0))), same, false),
        (
            "is cut 40 mm at its start",
            Some((id, path(40 * MM, 0, 0))),
            same,
            false,
        ),
        (
            "is cut to a stub",
            Some((id, path(0, 30 * MM - len, 0))),
            same,
            true,
        ),
        (
            "has another part",
            Some((id, there)),
            |d| d["part"] = json!({"copy": uid(OTHER)}),
            false,
        ),
        (
            "is wider",
            Some((id, there)),
            |d| d["params"]["duct"]["width"] = json!(60 * MM),
            false,
        ),
        (
            "is higher",
            Some((id, there)),
            |d| d["params"]["duct"]["height"] = json!(80 * MM),
            false,
        ),
        ("is drawn again there", anew.map(|n| (n, there)), same, false),
        (
            "is drawn again there, longer",
            anew.map(|n| (n, path(0, 20 * MM, 0))),
            same,
            false,
        ),
        (
            "is drawn elsewhere",
            anew.map(|n| (n, path(0, 0, across))),
            same,
            true,
        ),
        (
            "is drawn elsewhere, longer",
            anew.map(|n| (n, path(0, 20 * MM, across))),
            same,
            true,
        ),
        ("is gone", None, same, true),
    ];
    let mut asked = 0;
    for (what, lies, change, leaves) in changes {
        let mut now = base.clone();
        match &lies {
            Some((n, path)) => {
                let d = edit(&mut now, id);
                (d["id"], d["path"]) = ((*n).clone(), json!(path));
                change(d);
            }
            None => now.records.retain(|r| r["id"] != *id),
        }
        // Whether what lies at `pos` along the duct of the release is off the duct of now.
        let left = |pos: i64| {
            let Some((_, [s, e])) = lies else { return true };
            let at = [0, 1].map(|i| p[i] + dir[i] * pos);
            let off = [0, 1].map(|i| at[i] - at[i].clamp(s[i].min(e[i]), s[i].max(e[i])));
            off[0] * off[0] + off[1] * off[1] > RESERVE * RESERVE
        };
        let in_it = |s: &WayStep| match s {
            WayStep::Duct(d) => json!(d.carrier.to_string()) == *id && (left(d.from.0) || left(d.to.0)),
            WayStep::Door(_) | WayStep::Unknown(_) => false,
        };
        let wires: Vec<String> = (ways(base).into_iter())
            .filter(|(_, w)| w.way.iter().any(in_it))
            .map(|(wire, _)| wire)
            .collect();
        assert!(leaves || wires.is_empty(), "{what}: {wires:?}");
        // The name is that of the duct of now, of one that is gone that of the release.
        let name = |fx: &Fx, n: &Value| {
            let n = n.as_str().expect("an ID").parse().expect("an ID");
            (ew_derive::text::carrier_on_page(&Q::new(&fx.build()), n).expect("a name")).english()
        };
        // The word is that of the duct's own row.
        let (items, _) = work_on(base, |fx| *fx = now.clone());
        let own = |n: &Value, action: A| {
            let is = |s: &ReworkSubject| matches!(s, ReworkSubject::Carrier(c) if json!(c.to_string()) == *n);
            items.iter().any(|i| i.action == action && is(&i.subject))
        };
        let words = match &lies {
            Some((n, _)) if own(n, A::MoveCarrier) => format!("{} is moved", name(&now, n)),
            Some((n, _)) if own(n, A::ReplaceCarrier) => format!("{} is replaced", name(&now, n)),
            _ => format!("{} is removed", name(base, id)),
        };
        let says: Says = (wires.into_iter())
            .map(|w| (w, BTreeSet::from([words.clone()])))
            .collect();
        asked += says.len();
        judge(base, &format!("{} {what}", name(base, id)), now, &says);
    }
    asked
}

/// Every change of the rail `rail` of the doc's table: it holds no point, so its devices speak, and those that stand
/// where they stood say nothing.
fn walk_rail(base: &Fx, rail: &Value) -> usize {
    let id = &rail["id"];
    let on_it: Vec<Value> = (records(base, "placement").into_iter())
        .filter(|p| p["carrier"].get("carrier") == Some(id))
        .collect();
    let all: Vec<Value> = on_it.iter().map(|p| p["device"].clone()).collect();
    let [p, q] = [0, 1].map(|i| point(&rail["path"][i]));
    let lies = |fx: &mut Fx, from: i64, to: i64, up: i64| {
        edit(fx, id)["path"] = json!([[p[0] + from, p[1] + up], [q[0] + to, q[1] + up]]);
    };
    let along = |fx: &mut Fx, by: i64| {
        for p in &on_it {
            let x = p["pose"]["t"][0].as_i64().expect("a number");
            edit(fx, &p["id"])["pose"]["t"][0] = json!(x + by);
        }
    };
    let stay = |fx: &mut Fx, carrier: Value| {
        for p in &on_it {
            edit(fx, &p["id"])["carrier"] = carrier.clone();
        }
    };
    type Change<'c> = Box<dyn Fn(&mut Fx) + 'c>;
    let changes: Vec<(&str, Change<'_>, bool)> = vec![
        ("goes 40 mm up", Box::new(|fx| lies(fx, 0, 0, 40 * MM)), false),
        ("goes 70 mm up", Box::new(|fx| lies(fx, 0, 0, 70 * MM)), true),
        (
            "goes 70 mm along",
            Box::new(|fx| lies(fx, 70 * MM, 70 * MM, 0)),
            true,
        ),
        ("is 30 mm longer", Box::new(|fx| lies(fx, 0, 30 * MM, 0)), false),
        (
            "is cut 10 mm shorter",
            Box::new(|fx| lies(fx, 0, -10 * MM, 0)),
            false,
        ),
        (
            "is cut 20 mm at its start",
            Box::new(|fx| {
                lies(fx, 20 * MM, 0, 0);
                along(fx, -20 * MM);
            }),
            false,
        ),
        (
            "has another part",
            Box::new(|fx| edit(fx, id)["part"] = json!({"copy": uid(OTHER)})),
            false,
        ),
        (
            "is drawn again there",
            Box::new(|fx| {
                edit(fx, id)["id"] = json!(uid(0xbff));
                stay(fx, json!({"carrier": uid(0xbff)}));
            }),
            false,
        ),
        (
            "is drawn from its other end",
            Box::new(|fx| edit(fx, id)["path"] = json!([q, p])),
            true,
        ),
        (
            "is gone with the places on it",
            Box::new(|fx| (fx.records).retain(|r| r["id"] != *id && r["carrier"].get("carrier") != Some(id))),
            true,
        ),
    ];
    let mut asked = 0;
    for (what, change, moves) in changes {
        let mut now = base.clone();
        change(&mut now);
        let says = if moves {
            at_devices(base, &all)
        } else {
            Says::new()
        };
        asked += says.len();
        judge(base, &format!("rail {id} {what}"), now, &says);
    }
    asked
}

/// Every change of the place `at` of the doc's table, whose device has an end of a wire.
fn walk_place(base: &Fx, at: &Value) -> usize {
    let device = &at["device"];
    let by = |fx: &mut Fx, by: i64| {
        let x = at["pose"]["t"][0].as_i64().expect("a number");
        edit(fx, &at["id"])["pose"]["t"][0] = json!(x + by);
    };
    let on_rail = at["carrier"].get("carrier").is_some();
    type Change<'c> = Box<dyn Fn(&mut Fx) + 'c>;
    let changes: Vec<(&str, Change<'_>, bool)> = vec![
        ("goes 40 mm", Box::new(|fx| by(fx, 40 * MM)), false),
        ("goes 100 mm", Box::new(|fx| by(fx, 100 * MM)), true),
        (
            "turns",
            Box::new(|fx| {
                edit(fx, &at["id"])["pose"]["q"] = pose(0, 0, if on_rail { 2 } else { 1 })["q"].clone();
            }),
            true,
        ),
        (
            "goes to another face",
            Box::new(|fx| {
                let there = at["carrier"] == face(DOOR);
                edit(fx, &at["id"])["carrier"] = face(if there { PLATE } else { DOOR });
            }),
            true,
        ),
        (
            "has another part of another size there",
            Box::new(|fx| {
                // Keep the placement's kept point as `follow_device_parts` does: left edge on a rail, middle on a face.
                let q_was = Q::new(&fx.build());
                let pl_id: ew_ids::Id<ew_schema::Placement> =
                    at["id"].as_str().expect("an ID").parse().expect("an ID");
                let old_geom = q_was.get::<ew_derive::layout::PlacementGeometry>(pl_id);
                if let Some(parts) = edit(fx, device).get_mut("parts").and_then(Value::as_array_mut) {
                    let part = if on_rail { LARGE } else { LARGE_FACE };
                    parts[0]["part"] = json!({"copy": uid(part)});
                }
                if let Some(gb) = old_geom.as_ref().as_ref() {
                    let q_now = Q::new(&fx.build());
                    if let Some(gn) = q_now
                        .get::<ew_derive::layout::PlacementGeometry>(pl_id)
                        .as_ref()
                        .as_ref()
                    {
                        let pl = edit(fx, &at["id"]);
                        if on_rail {
                            let old_w = (gb.footprint.max().x.0 - gb.footprint.min().x.0)
                                .max(gb.footprint.max().y.0 - gb.footprint.min().y.0);
                            let new_w = (gn.footprint.max().x.0 - gn.footprint.min().x.0)
                                .max(gn.footprint.max().y.0 - gn.footprint.min().y.0);
                            let s = pl["pose"]["t"][0].as_i64().expect("s");
                            pl["pose"]["t"][0] = json!(s + (new_w - old_w) / 2);
                        } else {
                            let mid = |r: ew_units::Rect| {
                                (
                                    (i128::from(r.min().x.0) + i128::from(r.max().x.0)).div_euclid(2),
                                    (i128::from(r.min().y.0) + i128::from(r.max().y.0)).div_euclid(2),
                                )
                            };
                            let (mx, my) = mid(gb.footprint);
                            let (nx, ny) = mid(gn.footprint);
                            let u = pl["pose"]["t"][0].as_i64().expect("u");
                            let v = pl["pose"]["t"][1].as_i64().expect("v");
                            pl["pose"]["t"][0] = json!(u + (mx - nx) as i64);
                            pl["pose"]["t"][1] = json!(v + (my - ny) as i64);
                        }
                    }
                }
            }),
            false,
        ),
        (
            "is gone",
            Box::new(|fx| fx.records.retain(|r| r["id"] != at["id"])),
            true,
        ),
    ];
    let mut asked = 0;
    for (what, change, moves) in changes {
        let mut now = base.clone();
        change(&mut now);
        let says = if moves {
            at_devices(base, std::slice::from_ref(device))
        } else {
            Says::new()
        };
        asked += says.len();
        judge(base, &format!("the place of {device} {what}"), now, &says);
    }
    asked
}

/// Every change of the door `door`, which hangs on the right, of the doc's table, for the wires that cross its hinge.
fn walk_door(base: &Fx, door: &Value) -> usize {
    let narrower = |fx: &mut Fx, by: i64| {
        for corner in [1, 2] {
            let x = &mut fx.record(PLATE)["usable"][corner][0];
            *x = json!(x.as_i64().expect("a number") - by);
        }
    };
    let hung = |fx: &mut Fx, by: i64| edit(fx, door)["frame"]["t"][1] = json!(by);
    let other = |fx: &mut Fx| fx.record(BOX)["parts"][0]["part"] = json!({"copy": uid(P_BOX_2)});
    let hinge = &["the hinge of -U1 door is moved"][..];
    type Change<'c> = Box<dyn Fn(&mut Fx) + 'c>;
    let changes: Vec<(&str, Change<'_>, &[&str])> = vec![
        (
            "hinges on its other side",
            Box::new(|fx| edit(fx, door)["hinge"] = json!("left")),
            hinge,
        ),
        ("hangs 40 mm higher", Box::new(|fx| hung(fx, 40 * MM)), &[]),
        ("hangs 70 mm higher", Box::new(|fx| hung(fx, 70 * MM)), hinge),
        (
            "has a plate 40 mm narrower",
            Box::new(|fx| narrower(fx, 40 * MM)),
            &[],
        ),
        (
            "has a plate 70 mm narrower",
            Box::new(|fx| narrower(fx, 70 * MM)),
            hinge,
        ),
        ("is of another cabinet of its size", Box::new(|fx| other(fx)), &[]),
        (
            "is of another cabinet of another size",
            Box::new(|fx| {
                other(fx);
                narrower(fx, 70 * MM);
            }),
            &["-U1 is replaced"],
        ),
        (
            "is gone",
            Box::new(|fx| {
                (fx.records).retain(|r| {
                    r["id"] != *door && r["surface"] != *door && r["carrier"].get("surface") != Some(door)
                })
            }),
            &["Door of +CAB1 is removed", "-H1 is moved"],
        ),
    ];
    let over: Vec<String> = (ways(base).into_iter())
        .filter(|(_, w)| {
            (w.way.iter()).any(|s| matches!(s, WayStep::Door(d) if json!(d.to_string()) == *door))
        })
        .map(|(wire, _)| wire)
        .collect();
    let mut asked = 0;
    for (what, change, says) in changes {
        let mut now = base.clone();
        change(&mut now);
        let says: Says = (over.iter().filter(|_| !says.is_empty()))
            .map(|w| (w.clone(), says.iter().map(|s| (*s).to_owned()).collect()))
            .collect();
        asked += says.len();
        judge(base, &format!("the door {what}"), now, &says);
    }
    asked
}

/// The rule of doc 13-rework-cabinet §3.5.9, walked over what the release's records say holds a point of a wire: every
/// rail and duct, every place an end is on, every door a way crosses, each changed in each way of the table. A kind of
/// step or of carrier that the format gains does not build here until someone says what it holds.
#[test]
fn a_wire_has_a_row_where_a_point_of_it_moved() {
    let base = laid_release();
    let (mut ducts, mut doors) = (BTreeSet::new(), BTreeSet::new());
    for s in ways(&base).values().flat_map(|w| &w.way) {
        match s {
            WayStep::Duct(d) => ducts.insert(d.carrier.to_string()),
            WayStep::Door(d) => doors.insert(d.to_string()),
            WayStep::Unknown(_) => panic!("Route writes no step of a newer format"),
        };
    }
    assert!(ducts.len() > 1 && !doors.is_empty(), "{ducts:?} {doors:?}");
    for c in records(&base, "carrier") {
        let kind: CarrierKind = serde_json::from_value(c["kind"].clone()).expect("a kind");
        let asked = match kind {
            CarrierKind::Rail => walk_rail(&base, &c),
            CarrierKind::Duct => walk_duct(&base, &c),
            CarrierKind::Unknown(_) => panic!("the fixture holds no carrier of a newer format"),
        };
        let holds = kind == CarrierKind::Rail || ducts.contains(c["id"].as_str().expect("an ID"));
        assert_eq!(asked > 0, holds, "{c}");
    }
    let ends: Vec<Value> = ends(&base).into_values().flatten().collect();
    for p in records(&base, "placement")
        .iter()
        .filter(|p| ends.contains(&p["device"]))
    {
        assert!(walk_place(&base, p) > 0, "{p}");
    }
    for d in doors {
        assert!(walk_door(&base, &json!(d)) > 0, "{d}");
    }
}

/// `fx` with the way of the wire `n` that a test names itself: its steps, laid over the ducts as they are.
fn with_way(mut fx: Fx, n: u128, way: Value) -> Fx {
    let wire = json!(uid(n));
    let route = (fx.records.iter_mut())
        .find(|r| r["$k"] == json!("committed_route") && r["wire"] == wire)
        .expect("a way");
    route["way"] = way;
    fx
}

/// What the row of the wire `n` says moved, before Route; `None` without a row.
fn says(base: &Fx, n: u128, change: impl FnOnce(&mut Fx)) -> Option<String> {
    let mut now = base.clone();
    change(&mut now);
    let rows = wire_rows(base, &now);
    let row = rows.get(&uid(n))?;
    let moved: Vec<ReworkReason> = (row[0].reasons.iter())
        .filter(|r| !matches!(r, ReworkReason::LengthUnknown(_)))
        .cloned()
        .collect();
    Some(reasons_text(&Q::new(&now.build()), &moved).english())
}

fn stretch(duct: u128, from: i64, to: i64) -> Value {
    json!({"duct": {"carrier": uid(duct), "from": from * MM, "to": to * MM}})
}

/// The path of a duct through these points, in millimetres.
fn through(points: &[(i64, i64)]) -> Value {
    points.iter().map(|(x, y)| json!([x * MM, y * MM])).collect()
}

/// The measure is the shop's reserve, that of the release the wire was cut with, and never below the 0.5 mm by which two
/// places are one.
#[test]
fn the_reserve_measures_a_point() {
    let up = |reserve: i64, by: i64| {
        let mut base = laid_release();
        base.project_set("settings", json!({"workshop": {"reserve": reserve}}));
        says(&base, LAID + 1, |fx| {
            let y = 350 * MM + by;
            fx.record(DUCT)["path"] = json!([[50 * MM, y], [550 * MM, y]]);
        })
    };
    assert_eq!(up(0, 400_000), None);
    assert!(up(0, MM).is_some());
    assert_eq!(up(20 * MM, 20 * MM), None);
    assert!(up(20 * MM, 21 * MM).is_some());
    assert_eq!(up(120 * MM, 100 * MM), None);
    let raised = says(&laid_release(), LAID + 1, |fx| {
        fx.project_set("settings", json!({"workshop": {"reserve": 100 * MM}}));
        fx.record(DUCT)["path"] = through(&[(50, 440), (550, 440)]);
    });
    assert!(raised.is_some());
}

/// Points that each moved less than the reserve add up where they went apart: the wires that need more than both their
/// ends spare have a row that names what moved, and are cut anew once Route has given them a length. What went the same
/// way, or less apart, asks nothing.
#[test]
fn moves_within_the_reserve_add_up() {
    let base = laid_release();
    let up = |fx: &mut Fx, n: u128, by: i64| {
        for p in fx.record(n)["path"].as_array_mut().expect("a path") {
            p[1] = json!(p[1].as_i64().expect("a number") + by * MM);
        }
    };
    let hung = |fx: &mut Fx, by: i64| fx.record(DOOR)["frame"]["t"][1] = json!(by * MM);
    // Down over the upright duct it is cut shorter, so it is another one.
    let duct = "Duct 2 · Mounting plate of +CAB1 is replaced";
    let mut apart = base.clone();
    up(&mut apart, RAIL, 40);
    up(&mut apart, DUCT, -40);
    for (n, moved) in [
        (LAID + 1, &["-F1 is moved", "-F3 is moved"][..]),
        (LAID + 2, &["-F2 is moved"]),
        (LAID + 4, &["-F3 is moved"]),
    ] {
        let said = says(&base, n, |fx| *fx = apart.clone()).expect("a row");
        assert!(moved.iter().chain([&duct]).all(|m| said.contains(m)), "{said}");
    }
    assert_eq!(wire_rows(&base, &apart).len(), 3);
    // Route gives the lengths: what still reaches has no row any more, what does not is cut anew.
    let apart = laid(apart);
    let (was, is) = (lengths(&base), lengths(&apart));
    let short: BTreeSet<&String> = (is.iter())
        .filter(|(w, l)| **l - was[*w] > RESERVE)
        .map(|(w, _)| w)
        .collect();
    assert!(short.contains(&uid(LAID + 1)) && !short.contains(&uid(LAID + 4)));
    let rows = wire_rows(&base, &apart);
    assert_eq!(rows.keys().collect::<BTreeSet<_>>(), short);
    assert!(rows.values().all(|r| r[0].action == A::Replace));

    let mut alike = base.clone();
    for n in [RAIL, RAIL_2, DUCT, DUCT_2, DUCT_3] {
        up(&mut alike, n, 40);
    }
    put(&mut alike, HEATER, 400, 90, 0);
    put(&mut alike, PLAIN, 400, 190, 0);
    hung(&mut alike, 40);
    judge(&base, "all of it 40 mm up", alike, &Says::new());
    let mut one = base.clone();
    up(&mut one, DUCT, -49);
    judge(&base, "the duct alone 49 mm down", one, &Says::new());

    // The door counts with the way into it, and so does a way stored from the wire's other end.
    let door = says(&base, LAID + 2, |fx| {
        up(fx, DUCT, -30);
        hung(fx, 45);
    });
    let door = door.expect("a row");
    assert!(
        door.contains(duct) && door.contains("the hinge of -U1 door is moved"),
        "{door}"
    );
    let edge = says(&base, LAID + 2, |fx| {
        fx.record(DUCT_3)["path"] = through(&[(420, 40), (420, 350)]);
        fx.record(PLATE)["usable"] = through(&[(0, 0), (560, 0), (560, 700), (0, 700)]);
        put(fx, LAMP, 240, 500, 0);
    });
    assert!(edge.is_some_and(|e| e.contains("the hinge of -U1 door is moved")));
    let mut turned = base.clone();
    let route = (turned.records.iter_mut())
        .find(|r| r["$k"] == json!("committed_route") && r["wire"] == json!(uid(LAID + 2)))
        .expect("a way");
    route["ends"].as_array_mut().expect("two ends").reverse();
    let steps = route["way"].as_array_mut().expect("steps");
    steps.reverse();
    for d in steps.iter_mut().filter_map(|s| s.get_mut("duct")) {
        let from = d["from"].take();
        d["from"] = std::mem::replace(&mut d["to"], from);
    }
    let turned = says(&turned, LAID + 2, |fx| {
        put(fx, F2, 158, 0, 0);
        fx.record(DUCT_3)["path"] = through(&[(420, 40), (420, 350)]);
    });
    assert_eq!(turned, None);
}

/// A reserve that the shop raised after the release is no lack: a wire whose way is as long as it was is not cut anew, and
/// one that is short is so by what its way grew.
#[test]
fn a_raised_reserve_makes_no_wire_too_short() {
    let base = laid_release();
    let mut now = base.clone();
    now.project_set("settings", json!({"workshop": {"reserve": 80 * MM}}));
    now.record(DUCT)["path"] = through(&[(50, 290), (550, 290)]);
    let rows = wire_rows(&base, &laid(now));
    assert_eq!(rows[&uid(LAID + 4)][0].action, A::CheckLength);
    let short = &rows[&uid(LAID + 1)][0];
    assert_eq!(short.action, A::Replace);
    let by = short.reasons.iter().find_map(|r| match r {
        ReworkReason::TooShort { by, .. } => Some(by.0),
        _ => None,
    });
    assert_eq!(by, Some(120 * MM));
}

/// A way over three ducts: one that only crosses the middle one at its joint lies in it all the same, and neither duct
/// that it meets runs its way; where the middle one goes a step aside and the two follow it, nothing moved.
#[test]
fn a_way_that_crosses_a_duct_at_a_joint_lies_in_it() {
    let mut base = laid_release();
    straight(&mut base, DUCT_4, "duct", 0, (0, 0));
    base.record(DUCT_4)["path"] = through(&[(380, 350), (380, 640)]);
    for across in [0, 10] {
        let way = json!([
            stretch(DUCT_3, 100, 310),
            stretch(DUCT, 330, 330 + across),
            stretch(DUCT_4, 0, 200)
        ]);
        let base = with_way(base.clone(), LAID + 4, way);
        let line = |fx: &mut Fx, y: i64| fx.record(DUCT)["path"] = through(&[(50, y), (550, y)]);
        let down = says(&base, LAID + 4, |fx| line(fx, 250));
        assert_eq!(
            down.as_deref(),
            Some("Duct 3 · Mounting plate of +CAB1 is replaced")
        );
        let step = says(&base, LAID + 4, |fx| {
            line(fx, 345);
            fx.record(DUCT_3)["path"] = through(&[(380, 40), (380, 345)]);
            fx.record(DUCT_4)["path"] = through(&[(380, 345), (380, 640)]);
        });
        assert_eq!(step, None);
        // All three changed: one row, each named once.
        let three = says(&base, LAID + 4, |fx| {
            line(fx, 250);
            gone(fx, DUCT_3);
            fx.record(DUCT_4)["path"] = through(&[(480, 350), (480, 640)]);
        })
        .expect("a row");
        let each = |word: &str| three.matches(word).count();
        assert_eq!((each("Duct "), each(" is removed")), (3, 1), "{three}");
    }
}

/// A way round the bend of a duct holds at the bend for both its legs: the leg that goes elsewhere is asked, and two
/// straight ducts where the bent one lay hold the wire as it did. A step of a newer format holds nothing.
#[test]
fn a_way_round_a_bend_is_asked_of_both_legs() {
    let mut base = laid_release();
    base.record(DUCT)["path"] = through(&[(50, 350), (450, 350), (450, 600)]);
    let base = with_way(base, LAID + 1, json!([stretch(DUCT, 100, 550), {"lift": 1}]));
    let bent =
        |points: &'static [(i64, i64)]| says(&base, LAID + 1, |fx| fx.record(DUCT)["path"] = through(points));
    let moved = Some("Duct 2 · Mounting plate of +CAB1 is replaced".to_owned());
    assert_eq!(bent(&[(50, 350), (520, 350), (520, 600)]), moved);
    assert_eq!(bent(&[(50, 280), (450, 280), (450, 600)]), moved);
    assert_eq!(bent(&[(50, 350), (490, 350), (490, 600)]), None);
    let two = says(&base, LAID + 1, |fx| {
        fx.record(DUCT)["path"] = through(&[(50, 350), (450, 350)]);
        straight(fx, DUCT_4, "duct", 0, (0, 0));
        fx.record(DUCT_4)["path"] = through(&[(450, 350), (450, 600)]);
    });
    assert_eq!(two, None);
}

/// A terminal lies on the face where its strip does and as far along it: what pushes it aside counts, and a strip that
/// grew at its start while the terminal stayed does not, whichever way the strip runs.
#[test]
fn a_terminal_is_asked_where_it_lies_on_the_face() {
    // `n` terminals go in before the last, and the strip goes `by` along the rail.
    let last = |turn: u8, n: u128, by: i64| {
        let mut base = wired(None);
        base.record(WIRE)["a"] = json!({"cp": [uid(T + 4 + 0x1000), 1]});
        put(&mut base, STRIP, 300, 0, turn);
        let now = |fx: &mut Fx| {
            for i in 0..n {
                terminal(fx, T + 0x20 + i);
                fx.record(T + 0x20 + i)["terminal"]["seq"] = json!(31 + i % 9);
            }
            put(fx, STRIP, 300 + by, 0, turn);
        };
        says(&base, WIRE, now)
    };
    for (turn, away) in [(0, 1), (2, -1)] {
        assert_eq!(last(turn, 8, 0), None);
        assert_eq!(last(turn, 12, 0).as_deref(), Some("-X1:4 is moved"));
        assert_eq!(last(turn, 12, -60 * away), None);
        assert_eq!(last(turn, 8, 40 * away).as_deref(), Some("-X1:4 is moved"));
        assert_eq!(last(turn, 0, 70 * away).as_deref(), Some("-X1 is moved"));
    }
    // Past its neighbours to the front: the row is the terminal's own.
    let mut base = wired(None);
    base.record(WIRE)["a"] = json!({"cp": [uid(T + 4 + 0x1000), 1]});
    assert_eq!(
        says(&base, WIRE, |fx| fx.record(T + 4)["terminal"]["seq"] = json!(5)),
        None
    );
}

/// Two cabinets have a Duct 1 each: the row names the face of the one that moved.
#[test]
fn a_duct_is_named_with_its_face() {
    let mut base = laid_release();
    fx_second_cabinet(&mut base);
    let base = laid(base);
    let down = |n: u128| move |fx: &mut Fx| fx.record(n)["path"] = through(&[(50, 250), (550, 250)]);
    assert_eq!(
        says(&base, WIRE_B, down(DUCT_B)).as_deref(),
        Some("Duct 1 · -U2 mounting plate of +CAB2 is moved")
    );
    assert_eq!(says(&base, WIRE_B, down(DUCT)), None);
    assert_eq!(says(&base, LAID + 1, down(DUCT_B)), None);
}

/// A second cabinet with one duct and a wire between two devices beside it.
fn fx_second_cabinet(fx: &mut Fx) {
    let (home, space, enclosure, plate) = (0xe00, 0xe01, 0xe02, 0xe03);
    let identity = pose(0, 0, 0);
    fx.node(home, "location", "CAB2", None);
    fx.device(0xe04, "U", Some(2))
        .with("tag", tag("U", 2))
        .with("structure", json!({"location": uid(home)}));
    fx.push(json!({"$k": "layout_space", "id": uid(space), "location": uid(home)}));
    fx.push(
        json!({"$k": "enclosure", "id": uid(enclosure), "space": uid(space), "device": uid(0xe04), "pose": identity}),
    );
    fx.push(
        json!({"$k": "mounting_surface", "id": uid(plate), "enclosure": uid(enclosure), "kind": "plate",
            "frame": identity, "usable": through(&[(0, 0), (600, 0), (600, 700), (0, 700)])}),
    );
    straight(fx, DUCT_B, "duct", 350, (50, 550));
    fx.record(DUCT_B)["surface"] = json!(uid(plate));
    for (i, n) in [0xe10_u128, 0xe11].into_iter().enumerate() {
        device(fx, n, "E", 11 + i as u32, Some(P_PLAIN));
        fx.record(n)["structure"] = json!({"location": uid(home)});
        place(fx, n, face(plate), pose((100 + 300 * i as i64) * MM, 450 * MM, 0));
    }
    let end = |n: u128| json!({"cp": [uid(n + 0x1000), 1]});
    fx.push(
        json!({"$k": "connection", "id": uid(WIRE_B), "page": uid(0xb21), "kind": "wire",
            "a": end(0xe10), "b": end(0xe11), "number": {"assigned": {"counter": 90}}}),
    );
}

/// What the row of a wire in a moved duct says, before Route and after it, also of one whose length was typed; a wire on
/// one device goes along with its rail, and has a row all the same where its duct moved.
#[test]
fn a_wire_in_a_moved_duct_says_what_moved() {
    let down = |fx: &mut Fx| {
        fx.record(DUCT)["path"] = json!([[50 * MM, 250 * MM], [550 * MM, 250 * MM]]);
    };
    let of_first = |now: &Fx, base: &Fx| {
        let rows = wire_rows(base, now);
        let of = &rows[&uid(LAID + 1)][0];
        let q = Q::new(&now.build());
        (of.action, reasons_text(&q, &of.reasons).english())
    };
    let mut base = laid_release();
    gone(&mut base, DUCT_2);
    gone(&mut base, DUCT_3);
    let mut base = laid(base);
    let mut now = base.clone();
    down(&mut now);
    let there = "Duct 1 · Mounting plate of +CAB1 is moved";
    let unknown = (
        A::CheckLength,
        format!("{there}; the length of the new route is not known. Check that the wire is long enough."),
    );
    assert_eq!(of_first(&now, &base), unknown);
    let (action, words) = of_first(&laid(now.clone()), &base);
    assert_eq!(action, A::Replace);
    assert_eq!(
        words,
        format!(
            "{there}; Route has laid the wire again; it is 200 mm too short to reach -F3:2. Cut a new wire."
        )
    );
    // Its length typed for the old way says nothing of the new one.
    let typed = |fx: &Fx| {
        let mut fx = fx.clone();
        fx.record(LAID + 1)["overrides"] = json!({"length": 800 * MM});
        fx
    };
    assert_eq!(of_first(&typed(&now), &typed(&base)), unknown);
    // Both its ends on one breaker.
    base.record(LAID + 1)["b"] = json!({"cp": [uid(F1 + 0x1000), 2]});
    for r in &mut base.records {
        if r["$k"] == json!("committed_route") && r["wire"] == json!(uid(LAID + 1)) {
            r["ends"][1]["cp"] = json!([uid(F1 + 0x1000), 2]);
        }
    }
    let mut now = base.clone();
    put(&mut now, F1, 300, 0, 0);
    assert!(!wire_rows(&base, &now).contains_key(&uid(LAID + 1)));
    down(&mut now);
    assert_eq!(wire_rows(&base, &now)[&uid(LAID + 1)][0].action, A::CheckLength);
}

/// What Route laid and did not store is not guessed: without the stored ways a duct that moved gives its own rows alone,
/// and the closing line says so, in both languages and also on a list without work.
#[test]
fn what_lies_in_a_duct_unknown_is_named_by_the_closing_line() {
    let mut base = laid_release();
    base.records.retain(|r| r["$k"] != json!("committed_route"));
    let mut now = base.clone();
    now.record(DUCT)["path"] = json!([[50 * MM, 250 * MM], [550 * MM, 250 * MM]]);
    let (items, rows) = work_on(&base, |fx| *fx = now.clone());
    assert!(!rows.is_empty());
    assert!(
        items
            .iter()
            .all(|i| matches!(i.subject, ReworkSubject::Carrier(_))),
        "{rows:?}"
    );
    for now in [&base, &now] {
        let line = ew_derive::text::rework_not_listed(&Q::new(&base.build()), &Q::new(&now.build()));
        let all = ew_derive::text::in_languages(&line);
        for (language, clause) in [
            (
                "en-GB",
                "the earth bond of a rail or a plate; a cable, a tube or a wire that Route has not laid, in a duct that was \
                 moved or removed; a tube or a bus cable that must be taken off and put back when its device is \
                 replaced. No work in the cabinet: ",
            ),
            (
                "nl-NL",
                "; een kabel, een slang of een draad die Routeren niet heeft gelegd, in een kabelgoot die is verplaatst \
                 of verwijderd; een slang of een buskabel die eraf en er weer op moet als het apparaat wordt \
                 vervangen. Geen werk in de kast: ",
            ),
        ] {
            let said = ew_derive::text_in(&all, Some(&language.parse().expect("a tag")));
            assert!(said.contains(clause), "{said}");
        }
    }
}

/// A strip whose terminals are all gone is removed; it is not also re-labelled with a missing page number.
#[test]
fn a_strip_whose_terminals_are_all_gone_is_not_relabelled() {
    let mut base = release();
    base.project_set(
        "settings",
        json!({"numbering": {"default": "page-based", "schemes": [{
            "key": "page-based",
            "format": "{page}{letter}{counter}",
            "rules": [{"select": {"aspect": "strip"}, "format": "{letter}{page}{counter}"}],
        }]}}),
    );
    base.page(0xc00, 104, None, "multi_line", &[], "terminals");
    base.symbol(0xc01, FN, json!("origin"), &[]);
    base.record(STRIP)["tag"] = json!({"letter": "X", "counter": 1});
    for i in 1..=4 {
        base.rep(0xc10 + i, 0xc00, 0xc01, &[T + i + 0x1000], 0, i as i64 * MM);
    }
    let rows = work_on(&base, |fx| {
        for i in 1..=4 {
            take_out(fx, T + i);
            gone(fx, 0xc10 + i);
        }
    })
    .1;
    assert_eq!(of(&rows, A::Relabel), Vec::<&str>::new(), "{rows:?}");
    assert_eq!(of(&rows, A::RemoveDevice).len(), 1, "{rows:?}");
}

/// Every place case A1–A13 (doc 13-rework-cabinet; `layout::kept_point` and D2): on a rail, on a plate, in a door,
/// on a strip, for a device with a person's own part and for one without a part.
#[test]
fn a_device_that_only_loses_its_part_does_not_slide() {
    // Original five rail cases, with the three D2 centre texts updated.
    let rows = work(|fx| fx.record(F1)["parts"] = json!([]));
    assert_eq!(of(&rows, A::Slide), Vec::<&str>::new(), "{rows:?}");
    assert_eq!(of(&rows, A::MoveDevice), Vec::<&str>::new(), "{rows:?}");

    // A 36 mm device on the rail, clear of its neighbours.
    const P_WIDE: u128 = 0xa2b;
    let wide = || {
        let mut base = release();
        base.lib_item(
            "part",
            P_WIDE,
            json!({"meta": {}, "kind": "device", "part_number": "BRK-36",
                "mech": {"width": 36 * MM, "height": 90 * MM, "mount_kind": "ts35x7_5"},
                "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
        );
        base.record(F1)["parts"] = json!([{"part": {"copy": uid(P_WIDE)}, "qty": "1"}]);
        put(&mut base, F2, 200, 0, 0);
        put(&mut base, F3, 218, 0, 0);
        base
    };

    // Input 1: 36 mm device moved 8 mm left while losing its part (clip moves -8 mm).
    let (_, left) = work_on(&wide(), |fx| {
        put(fx, F1, 92, 0, 0);
        fx.record(F1)["parts"] = json!([]);
    });
    assert_eq!(
        of(&left, A::Slide),
        ["Mounting plate of +CAB1 · 8 mm nearer to its left end: -F1 now with its centre at 92 mm"],
        "{left:?}"
    );

    // Input 2: 500 mm rail reversed while its lone device loses its part (pose.t[0] stays 100 mm, clip moves +300 mm).
    let mut solo = release();
    take_out(&mut solo, F2);
    take_out(&mut solo, F3);
    let (_, reversed) = work_on(&solo, |fx| {
        let path = fx.record(RAIL)["path"].as_array().expect("a path").clone();
        fx.record(RAIL)["path"] = json!([path[1], path[0]]);
        fx.record(F1)["parts"] = json!([]);
    });
    assert_eq!(
        of(&reversed, A::MoveDevice),
        [
            "take off part BRK-18; Rail 1 · Mounting plate of +CAB1 · 91–109 → centre at 400 mm from its left end; turn it 180°"
        ],
        "{reversed:?}"
    );

    // Input 3: 36 mm device moved 10 mm right while losing its part (clip moves +10 mm).
    let (_, right) = work_on(&wide(), |fx| {
        put(fx, F1, 110, 0, 0);
        fx.record(F1)["parts"] = json!([]);
    });
    assert_eq!(
        of(&right, A::Slide),
        ["Mounting plate of +CAB1 · 10 mm further from its left end: -F1 now with its centre at 110 mm"],
        "{right:?}"
    );

    // A neighbour that must slide aside because a wider part took the place beside it is still told.
    let mut narrow = release();
    narrow.lib_item(
        "part",
        P_WIDE,
        json!({"meta": {}, "kind": "device", "part_number": "BRK-36",
            "mech": {"width": 36 * MM, "height": 90 * MM, "mount_kind": "ts35x7_5"},
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
    );
    let (_, pushed) = work_on(&narrow, |fx| {
        fx.record(F1)["parts"] = json!([{"part": {"copy": uid(P_WIDE)}, "qty": "1"}]);
        put(fx, F1, 109, 0, 0);
        put(fx, F2, 136, 0, 0);
        put(fx, F3, 154, 0, 0);
    });
    assert_eq!(
        of(&pushed, A::Slide),
        [
            "Mounting plate of +CAB1 · 18 mm further from its left end: -F2 now from 127 mm, -F3 now from 145 mm"
        ],
        "{pushed:?}"
    );

    // Two touching 6 mm slim devices: clearing the right one's part makes its 20 mm unknown placeholder start
    // left of the untouched neighbour, yet neither device moved or swapped places.
    const P_SLIM: u128 = 0xa2c;
    let mut slim = release();
    slim.lib_item(
        "part",
        P_SLIM,
        json!({"meta": {}, "kind": "device", "part_number": "RLY-6",
            "mech": {"width": 6 * MM, "height": 80 * MM, "mount_kind": "ts35x7_5"},
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
    );
    slim.record(F2)["parts"] = json!([{"part": {"copy": uid(P_SLIM)}, "qty": "1"}]);
    slim.record(F3)["parts"] = json!([{"part": {"copy": uid(P_SLIM)}, "qty": "1"}]);
    put(&mut slim, F2, 150, 0, 0);
    put(&mut slim, F3, 156, 0, 0);
    let (_, cleared_slim) = work_on(&slim, |fx| fx.record(F3)["parts"] = json!([]));
    assert_eq!(
        of(&cleared_slim, A::Slide),
        Vec::<&str>::new(),
        "{cleared_slim:?}"
    );
    assert_eq!(
        of(&cleared_slim, A::MoveDevice),
        Vec::<&str>::new(),
        "{cleared_slim:?}"
    );

    // Table of cases A1–A13: each row checks its Move/Slide row and its wire CheckLength row.
    const P_OWN_60: u128 = 0xa2d; // own part 60 × 40, hole at centre (30, 20)
    const P_OWN_40: u128 = 0xa2e; // own part 40 × 40
    const P_OWN_NOSIZE: u128 = 0xa2f; // own part without width/height
    const P_WIDE_200: u128 = 0xa60; // own part 200 × 90 on rail
    const P_BRK_6: u128 = 0xa61; // 6 mm end bracket
    const P_BRK_12: u128 = 0xa62; // 12 mm end bracket
    let add_parts = |fx: &mut Fx| {
        let own = |fx: &mut Fx, n: u128, number: &str, kind: &str, mech: Value| {
            fx.lib_item(
                "part",
                n,
                json!({"meta": {}, "kind": kind, "part_number": number, "mech": mech,
                    "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
            );
        };
        own(
            fx,
            P_OWN_60,
            "OWN-LMP-60",
            "device",
            json!({"width": 60 * MM, "height": 40 * MM, "mount_kind": "door_cutout",
                "holes": [{"x": 30 * MM, "y": 20 * MM, "hole": {"round": {"d": 22_300_000}}}]}),
        );
        own(
            fx,
            P_OWN_40,
            "OWN-LMP-40",
            "device",
            json!({"width": 40 * MM, "height": 40 * MM, "mount_kind": "door_cutout"}),
        );
        own(
            fx,
            P_OWN_NOSIZE,
            "OWN-NOSIZE",
            "device",
            json!({"mount_kind": "door_cutout"}),
        );
        own(
            fx,
            P_WIDE,
            "BRK-36",
            "device",
            json!({"width": 36 * MM, "height": 90 * MM, "mount_kind": "ts35x7_5"}),
        );
        own(
            fx,
            P_WIDE_200,
            "OWN-WIDE-200",
            "device",
            json!({"width": 200 * MM, "height": 90 * MM, "mount_kind": "ts35x7_5"}),
        );
        own(
            fx,
            P_BRK_6,
            "BRK-6",
            "end_bracket",
            json!({"width": 6 * MM, "height": 50 * MM}),
        );
        own(
            fx,
            P_BRK_12,
            "BRK-12",
            "end_bracket",
            json!({"width": 12 * MM, "height": 50 * MM}),
        );
    };
    let wire_actions = |items: &[ReworkItem]| -> Vec<A> {
        items
            .iter()
            .filter(|i| matches!(i.subject, ReworkSubject::Wire(_)) && i.action != A::Reconnect)
            .map(|i| i.action)
            .collect()
    };
    let plate_lamp = || {
        let mut fx = wired(None);
        add_parts(&mut fx);
        fx.record(HEATER)["parts"] = json!([{"part": {"copy": uid(P_OWN_60)}, "qty": "1"}]);
        put(&mut fx, HEATER, 210, 220, 0); // centre (240, 240)
        fx
    };
    let door_lamp = || {
        let mut fx = release();
        add_parts(&mut fx);
        fx.page(0xb21, 101, None, "multi_line", &[], "page");
        fx.push(
            json!({"$k": "connection", "id": uid(WIRE), "page": uid(0xb21), "kind": "wire",
            "a": {"cp": [uid(F1 + 0x1000), 1]}, "b": {"cp": [uid(LAMP + 0x1000), 1]},
            "number": {"assigned": {"counter": 1}}}),
        );
        fx.record(LAMP)["parts"] = json!([{"part": {"copy": uid(P_OWN_60)}, "qty": "1"}]);
        put(&mut fx, LAMP, 210, 220, 0); // centre (240, 240)
        fx
    };
    let strip_wired = || {
        let mut fx = release();
        add_parts(&mut fx);
        fx.page(0xb21, 101, None, "multi_line", &[], "page");
        fx.push(
            json!({"$k": "connection", "id": uid(WIRE), "page": uid(0xb21), "kind": "wire",
            "a": {"cp": [uid(F1 + 0x1000), 1]}, "b": {"cp": [uid(T + 2 + 0x1000), 1]},
            "number": {"assigned": {"counter": 1}}}),
        );
        fx.record(STRIP)["strip"] = json!({"accessories": [
            {"part": {"copy": uid(P_BRK_6)}, "after_seq": 40, "kind": "end_clamp"}
        ]});
        fx
    };
    let wide_rail = || {
        let mut b = wired(None);
        add_parts(&mut b);
        b.record(F1)["parts"] = json!([{"part": {"copy": uid(P_WIDE_200)}, "qty": "1"}]);
        put(&mut b, F1, 150, 0, 0);
        put(&mut b, F2, 350, 0, 0);
        put(&mut b, F3, 368, 0, 0);
        b
    };
    let wide_plate = || {
        let mut b = wide_rail();
        b.record(F1 + AT)["carrier"] = face(PLATE);
        put(&mut b, F1, 100, 455, 0); // footprint [100..300, 455..545], middle (200, 500)
        b
    };
    fn with_fx(mut fx: Fx, f: impl FnOnce(&mut Fx)) -> Fx {
        f(&mut fx);
        fx
    }
    let plate_bare = || {
        with_fx(plate_lamp(), |b| {
            b.record(HEATER)["parts"] = json!([]);
            put(b, HEATER, 240, 240, 0);
        })
    };
    type Case = (
        &'static str,
        Fx,
        Box<dyn Fn(&mut Fx)>,
        Option<(A, &'static str)>,
        bool,
    );
    let cases: Vec<Case> = vec![
        // A1: own part 60×40 loses its part, stays at centre (240, 240); even with 10 mm reserve, no CheckLength.
        (
            "A1: loses part and stays (reserve 10 mm)",
            with_fx(plate_lamp(), |b| {
                b.project_set("settings", json!({"workshop": {"reserve": 10 * MM}}));
            }),
            Box::new(|fx| {
                fx.record(HEATER)["parts"] = json!([]);
                put(fx, HEATER, 240, 240, 0);
            }),
            None,
            false,
        ),
        // A2: placed without a part at (240, 240), then own part 60×40 is chosen -> no Move, hole at (240, 240).
        (
            "A2: placed without part, then part chosen",
            plate_bare(),
            Box::new(|fx| {
                fx.record(HEATER)["parts"] = json!([{"part": {"copy": uid(P_OWN_60)}, "qty": "1"}]);
                put(fx, HEATER, 210, 220, 0);
            }),
            None,
            false,
        ),
        // A3: loses part, goes 20 mm right -> Move X 240 → X 260, no CheckLength (reserve 50 mm).
        (
            "A3: loses part, goes 20 mm right",
            plate_lamp(),
            Box::new(|fx| {
                fx.record(HEATER)["parts"] = json!([]);
                put(fx, HEATER, 260, 240, 0);
            }),
            Some((
                A::MoveDevice,
                "take off part OWN-LMP-60; Mounting plate of +CAB1 · X 240, Y 240 → X 260, Y 240 mm from its bottom-left corner",
            )),
            false,
        ),
        // A4: loses part, goes 60 mm right -> Move X 240 → X 300 AND CheckLength.
        (
            "A4: loses part, goes 60 mm right",
            plate_lamp(),
            Box::new(|fx| {
                fx.record(HEATER)["parts"] = json!([]);
                put(fx, HEATER, 300, 240, 0);
            }),
            Some((
                A::MoveDevice,
                "take off part OWN-LMP-60; Mounting plate of +CAB1 · X 240, Y 240 → X 300, Y 240 mm from its bottom-left corner",
            )),
            true,
        ),
        // A5: own part made without a size, size 60×40 typed later in Parts (middle stays (240, 240)).
        (
            "A5: own part without size gets size in Parts",
            with_fx(plate_lamp(), |b| {
                b.record(HEATER)["parts"] = json!([{"part": {"copy": uid(P_OWN_NOSIZE)}, "qty": "1"}]);
                put(b, HEATER, 240, 240, 0);
            }),
            Box::new(|fx| {
                for p in &mut fx.lib {
                    if p["part_number"] == json!("OWN-NOSIZE") {
                        p["mech"]["width"] = json!(60 * MM);
                        p["mech"]["height"] = json!(40 * MM);
                    }
                }
                put(fx, HEATER, 210, 220, 0);
            }),
            None,
            false,
        ),
        // A6: another size on a rail measured from the far end (rail drawn right-to-left, datum bottom-left).
        (
            "A6: another size on a rail measured from the far end",
            with_fx(wired(None), |b| {
                add_parts(b);
                let path = b.record(RAIL)["path"].as_array().expect("path").clone();
                b.record(RAIL)["path"] = json!([path[1], path[0]]);
                put(b, F1, 100, 0, 0);
                put(b, F2, 300, 0, 0);
                put(b, F3, 318, 0, 0);
            }),
            Box::new(|fx| {
                fx.record(F1)["parts"] = json!([{"part": {"copy": uid(P_WIDE)}, "qty": "1"}]);
                // Keep s0 towards path[0] (91 mm from right end): clip moves +9 mm along path.
                put(fx, F1, 109, 0, 0);
            }),
            None,
            false,
        ),
        // A7a: on a rail, loses part and stays -> no Move/Slide, no CheckLength.
        (
            "A7a: on a rail, loses part and stays",
            wired(None),
            Box::new(|fx| fx.record(F1)["parts"] = json!([])),
            None,
            false,
        ),
        // A7b: device without a part on a rail slides 20 mm -> Slide prints "now with its centre at 120 mm".
        (
            "A7b: device without a part on a rail slides 20 mm",
            with_fx(wired(None), |b| {
                b.record(F1)["parts"] = json!([]);
                put(b, F2, 200, 0, 0);
                put(b, F3, 218, 0, 0);
            }),
            Box::new(|fx| put(fx, F1, 120, 0, 0)),
            Some((
                A::Slide,
                "Mounting plate of +CAB1 · 20 mm further from its left end: -F1 now with its centre at 120 mm",
            )),
            false,
        ),
        // A7c: device without a part on a face goes 60 mm right -> Move AND CheckLength.
        (
            "A7c: device without a part on a face goes 60 mm right",
            plate_bare(),
            Box::new(|fx| put(fx, HEATER, 300, 240, 0)),
            Some((
                A::MoveDevice,
                "Mounting plate of +CAB1 · X 240, Y 240 → X 300, Y 240 mm from its bottom-left corner",
            )),
            true,
        ),
        // A8: on a rail, 200 mm wide, loses part, goes 60 mm right -> Slide with centre at 160 AND CheckLength.
        (
            "A8: 200 mm device on rail loses part, goes 60 mm",
            with_fx(wide_rail(), |b| put(b, F1, 100, 0, 0)),
            Box::new(|fx| {
                fx.record(F1)["parts"] = json!([]);
                put(fx, F1, 160, 0, 0);
            }),
            Some((
                A::Slide,
                "Mounting plate of +CAB1 · 60 mm further from its left end: -F1 now with its centre at 160 mm",
            )),
            true,
        ),
        // A9a: strip whose end bracket gets another width -> no Slide.
        (
            "A9a: strip end bracket gets wider",
            strip_wired(),
            Box::new(|fx| {
                fx.record(STRIP)["strip"] = json!({"accessories": [
                    {"part": {"copy": uid(P_BRK_12)}, "after_seq": 40, "kind": "end_clamp"}
                ]});
            }),
            None,
            false,
        ),
        // A9b: strip whose only terminal is Not fitted -> no Slide.
        (
            "A9b: strip whose only terminal is Not fitted",
            with_fx(strip_wired(), |b| {
                for i in 2..=4 {
                    take_out(b, T + i);
                }
                b.records.retain(|r| r["id"] != json!(uid(WIRE)));
            }),
            Box::new(|fx| fx.record(T + 1)["state"] = json!("not_fitted")),
            None,
            false,
        ),
        // A10: terminal of a strip where another terminal loses its size -> no off-by-10 shift (even at reserve 5 mm).
        (
            "A10: terminal of a strip when another terminal loses its size",
            with_fx(strip_wired(), |b| {
                b.project_set("settings", json!({"workshop": {"reserve": 5 * MM}}));
            }),
            Box::new(|fx| fx.record(T + 4)["parts"] = json!([])),
            None,
            false,
        ),
        // A11a: lamp in a door loses part and goes 60 mm right -> Move in door frame AND CheckLength.
        (
            "A11a: lamp in a door loses part, goes 60 mm",
            door_lamp(),
            Box::new(|fx| {
                fx.record(LAMP)["parts"] = json!([]);
                put(fx, LAMP, 300, 240, 0);
            }),
            Some((
                A::MoveDevice,
                "take off part OWN-LMP-60; Door of +CAB1 · X 240, Y 240 → X 300, Y 240 mm from its bottom-left corner",
            )),
            true,
        ),
        // A11b: added part (handle) in a door keeps middle when resized -> no Move, no CheckLength.
        (
            "A11b: added part in door resized keeping middle",
            {
                let mut b = with_switch();
                add_parts(&mut b);
                b.record(SWITCH)["parts"] = json!([
                    {"part": {"copy": uid(P_BREAKER)}, "qty": "1"},
                    {"part": {"copy": uid(P_OWN_60)}, "qty": "1", "added": 1}
                ]);
                b.record(HANDLE)["part"] = json!({"copy": uid(P_OWN_60)});
                b.record(HANDLE)["pose"] = pose(210 * MM, 220 * MM, 0);
                b
            },
            Box::new(|fx| {
                fx.record(SWITCH)["parts"] = json!([
                    {"part": {"copy": uid(P_BREAKER)}, "qty": "1"},
                    {"part": {"copy": uid(P_OWN_40)}, "qty": "1", "added": 1}
                ]);
                fx.record(HANDLE)["part"] = json!({"copy": uid(P_OWN_40)});
                fx.record(HANDLE)["pose"] = pose(220 * MM, 220 * MM, 0); // centre stays (240, 240)
            }),
            None,
            false,
        ),
        // A12: turned in place on face -> MoveDevice (turn) AND CheckLength.
        (
            "A12: turned on face",
            plate_lamp(),
            Box::new(|fx| {
                // Keep centre (240, 240), turn 90°: corner (260, 210).
                put(fx, HEATER, 260, 210, 1);
            }),
            Some((A::MoveDevice, "turn it 90° anti-clockwise in place")),
            true,
        ),
        // A13: part changed on a face in 0.5.5 with corner kept (60×40 -> 40×40 at corner (210, 220)) -> Move X 240 → X 230.
        (
            "A13: part changed in 0.5.5 with corner kept",
            plate_lamp(),
            Box::new(|fx| {
                fx.record(HEATER)["parts"] = json!([{"part": {"copy": uid(P_OWN_40)}, "qty": "1"}]);
            }),
            Some((
                A::ReplaceDevice,
                "part OWN-LMP-60 → OWN-LMP-40; Mounting plate of +CAB1 · X 240, Y 240 → X 230, Y 240 mm from its bottom-left corner; the holes are not known. The part has no hole data.",
            )),
            false,
        ),
        // M1-1: 200 × 90 on rail (middle X 200, Y 500), put on plate 100 mm further left (middle X 100, Y 500) -> CheckLength.
        (
            "M1-1: 200x90 rail to plate 100 mm left",
            wide_rail(),
            Box::new(|fx| {
                fx.record(F1 + AT)["carrier"] = face(PLATE);
                put(fx, F1, 0, 455, 0); // footprint [0..200, 455..545], middle (100, 500)
            }),
            Some((
                A::MoveDevice,
                "Rail 1 · Mounting plate of +CAB1 · 50–250 mm from its left end → Mounting plate of +CAB1 · X 100, Y 500 mm from its bottom-left corner; the holes are not known. The part has no hole data.",
            )),
            true,
        ),
        // M1-2: 200 × 90 on rail (middle X 200, Y 500), put on plate at the same place (middle X 200, Y 500) -> no wire row.
        (
            "M1-2: 200x90 rail to plate at same place",
            wide_rail(),
            Box::new(|fx| {
                fx.record(F1 + AT)["carrier"] = face(PLATE);
                put(fx, F1, 100, 455, 0); // footprint [100..300, 455..545], middle (200, 500)
            }),
            Some((
                A::MoveDevice,
                "Rail 1 · Mounting plate of +CAB1 · 50–250 mm from its left end → Mounting plate of +CAB1 · X 200, Y 500 mm from its bottom-left corner; the holes are not known. The part has no hole data.",
            )),
            false,
        ),
        // M1-3: rail drawn from its other end, every device turned 180° so all stands as it did -> no Slide, no Move, no CheckLength.
        (
            "M1-3: reversed rail with devices turned so all stands as it did",
            wide_rail(),
            Box::new(|fx| {
                let path = fx.record(RAIL)["path"].as_array().expect("path").clone();
                fx.record(RAIL)["path"] = json!([path[1], path[0]]);
                put(fx, F1, 350, 0, 2);
                put(fx, F2, 150, 0, 2);
                put(fx, F3, 132, 0, 2);
            }),
            None,
            false,
        ),
        // M1-4a: 200 × 90 on plate (middle X 200, Y 500), put on rail at the same place -> no wire row.
        (
            "M1-4a: 200x90 plate to rail at same place",
            wide_plate(),
            Box::new(|fx| {
                fx.record(F1 + AT)["carrier"] = rail(RAIL);
                put(fx, F1, 150, 0, 0);
            }),
            Some((
                A::MoveDevice,
                "Mounting plate of +CAB1 · X 200, Y 500 mm from its bottom-left corner → Rail 1 · Mounting plate of +CAB1 · 50–250 mm from its left end",
            )),
            false,
        ),
        // M1-4b: 200 × 90 on plate (middle X 200, Y 500), put on rail 100 mm further right -> CheckLength.
        (
            "M1-4b: 200x90 plate to rail 100 mm right",
            wide_plate(),
            Box::new(|fx| {
                fx.record(F1 + AT)["carrier"] = rail(RAIL);
                put(fx, F1, 250, 0, 0);
            }),
            Some((
                A::MoveDevice,
                "Mounting plate of +CAB1 · X 200, Y 500 mm from its bottom-left corner → Rail 1 · Mounting plate of +CAB1 · 150–350 mm from its left end",
            )),
            true,
        ),
        // M1-5a: 200 × 90 rail 1 (L->R, y=500) to rail 2 (R->L, y=470, turned 180°, 30 mm shift < reserve 50) -> no wire row.
        (
            "M1-5a: 200x90 rail to reversed rail 30 mm away",
            with_fx(wide_rail(), |b| {
                b.record(RAIL_2)["path"] = json!([[550 * MM, 470 * MM], [50 * MM, 470 * MM]]);
            }),
            Box::new(|fx| {
                fx.record(F1 + AT)["carrier"] = rail(RAIL_2);
                put(fx, F1, 350, 0, 2);
            }),
            Some((
                A::MoveDevice,
                "Rail 1 · Mounting plate of +CAB1 · 50–250 mm from its left end → Rail 2 · Mounting plate of +CAB1 · 50–250 mm from its left end",
            )),
            false,
        ),
        // M1-5b: 200 × 90 rail 1 (L->R, y=500) to rail 2 (L->R, y=470) 100 mm further right -> CheckLength.
        (
            "M1-5b: 200x90 rail to rail 100 mm right",
            with_fx(wide_rail(), |b| {
                b.record(RAIL_2)["path"] = json!([[50 * MM, 470 * MM], [550 * MM, 470 * MM]]);
            }),
            Box::new(|fx| {
                fx.record(F1 + AT)["carrier"] = rail(RAIL_2);
                put(fx, F1, 250, 0, 0);
            }),
            Some((
                A::MoveDevice,
                "Rail 1 · Mounting plate of +CAB1 · 50–250 mm from its left end → Rail 2 · Mounting plate of +CAB1 · 150–350 mm from its left end",
            )),
            true,
        ),
        // D-a: a strip with an unsized terminal slides 20 mm -> Slide prints "now from 120 mm", never "centre at".
        (
            "D-a: unknown-length strip slides 20 mm",
            with_fx(strip_wired(), |b| b.record(T + 4)["parts"] = json!([])),
            Box::new(|fx| put(fx, STRIP, 120, 0, 0)),
            Some((
                A::Slide,
                "Mounting plate of +CAB1 · 20 mm further from its left end: -X1 now from 120 mm",
            )),
            false,
        ),
    ];
    for (name, base, change, expected_place, check_len) in cases {
        let (items, rows) = work_on(&base, change);
        let slides = of(&rows, A::Slide);
        let moves = of(&rows, A::MoveDevice);
        let replaces = of(&rows, A::ReplaceDevice);
        match expected_place {
            None => {
                assert!(slides.is_empty() && moves.is_empty(), "{name}: {rows:?}");
            }
            Some((A::Slide, text)) => {
                assert_eq!(slides, [text], "{name}: {rows:?}");
                assert!(moves.is_empty(), "{name}: {rows:?}");
            }
            Some((A::MoveDevice, text)) => {
                assert_eq!(moves, [text], "{name}: {rows:?}");
                assert!(slides.is_empty(), "{name}: {rows:?}");
            }
            Some((A::ReplaceDevice, text)) => {
                assert_eq!(replaces, [text], "{name}: {rows:?}");
                assert!(slides.is_empty() && moves.is_empty(), "{name}: {rows:?}");
            }
            _ => unreachable!(),
        }
        let expected_wire = if check_len { vec![A::CheckLength] } else { vec![] };
        assert_eq!(wire_actions(&items), expected_wire, "{name}: {items:?}");
    }

    // D2: a device without a part on a rail prints "centre at 100 mm" in device_places (and device labels).
    let mut partless = release();
    partless.record(F1)["parts"] = json!([]);
    let q = Q::new(&partless.build());
    let f1_id: ew_ids::Id<ew_schema::Device> = uid(F1).parse().expect("id");
    let places = ew_derive::layout::device_places(&q, f1_id);
    assert_eq!(places.len(), 1);
    assert_eq!(
        ew_derive::text::device_place(&q, &places[0], &|_, _| String::new()).english(),
        "Rail 1 · Mounting plate of +CAB1 · centre at 100 mm from its left end"
    );

    // D-a: a strip whose terminal has no size prints "starts 100 mm" / "begint 100 mm", never "centre at".
    let mut unsized_strip = release();
    unsized_strip.record(T + 4)["parts"] = json!([]);
    let q_strip = Q::new(&unsized_strip.build());
    let strip_id: ew_ids::Id<ew_schema::Device> = uid(STRIP).parse().expect("id");
    let strip_places = ew_derive::layout::device_places(&q_strip, strip_id);
    assert_eq!(strip_places.len(), 1);
    let strip_text = ew_derive::text::device_place(&q_strip, &strip_places[0], &|_, _| String::new());
    assert_eq!(
        strip_text.english(),
        "Rail 2 · Mounting plate of +CAB1 · starts 100 mm from its left end"
    );
    assert_eq!(
        ew_derive::text_in(
            &ew_derive::text::in_languages(&strip_text),
            Some(&"nl-NL".parse().expect("nl-NL"))
        ),
        "Rail 2 · Montageplaat van +CAB1 · begint 100 mm vanaf het linkeruiteinde"
    );

    // M1 strip rail-to-plate: a strip (H = 90 mm, clip y = 45) rehomed in place onto the plate keeps its start
    // (no false CheckLength even at reserve 30 mm), and shifted 100 mm left reports CheckLength.
    let mut strip_rehome_base = strip_wired();
    strip_rehome_base.project_set("settings", json!({"workshop": {"reserve": 30 * MM}}));
    let (rehome_same_items, _) = work_on(&strip_rehome_base, |fx| {
        fx.record(STRIP + AT)["carrier"] = face(PLATE);
        put(fx, STRIP, 150, 155, 0); // origin = (50 + 100, 200 - 45) = same footprint as on RAIL_2
    });
    assert_eq!(
        wire_actions(&rehome_same_items),
        Vec::<A>::new(),
        "strip rehomed in place: no false CheckLength"
    );
    let (rehome_shifted_items, _) = work_on(&strip_rehome_base, |fx| {
        fx.record(STRIP + AT)["carrier"] = face(PLATE);
        put(fx, STRIP, 50, 155, 0); // 100 mm left
    });
    assert_eq!(
        wire_actions(&rehome_shifted_items),
        vec![A::CheckLength],
        "strip rehomed 100 mm left: CheckLength"
    );

    // A2 hole check: choosing OWN-LMP-60 puts its Ø 22.3 hole at X 240, Y 240.
    let mut a2_base = plate_lamp();
    a2_base.record(HEATER)["parts"] = json!([]);
    put(&mut a2_base, HEATER, 240, 240, 0);
    let (_, a2_rows) = work_on(&a2_base, |fx| {
        fx.record(HEATER)["parts"] = json!([{"part": {"copy": uid(P_OWN_60)}, "qty": "1"}]);
        put(fx, HEATER, 210, 220, 0);
    });
    assert!(
        of(&a2_rows, A::MakeHoles)
            .iter()
            .any(|r| r.contains("X 240 Y 240")),
        "A2 hole at (240, 240): {a2_rows:?}"
    );
}

/// A new strip with neither a location nor a cabinet place still tells the workshop where it goes.
#[test]
fn a_new_strip_without_location_or_place_says_where() {
    let add = |fx: &mut Fx, drawn: bool| {
        fx.device(0xc20, "X", Some(2)).with("strip", json!({}));
        fx.device(0xc21, "X", None).with(
            "terminal",
            json!({"strip": uid(0xc20), "seq": 10, "designation": "1"}),
        );
        fx.function(0xc21 + 0x1000, Some(0xc21), FN, true);
        if drawn {
            fx.page(0xc00, 104, None, "multi_line", &[], "terminals");
            fx.symbol(0xc01, FN, json!("origin"), &[]);
            fx.rep(0xc22, 0xc00, 0xc01, &[0xc21 + 0x1000], 0, MM);
        }
    };
    let drawn = work(|fx| add(fx, true));
    let mount = of(&drawn, A::MountDevice);
    assert!(mount.len() == 1 && mount[0].contains("see page 104"), "{drawn:?}");
    let undrawn = work(|fx| add(fx, false));
    let mount = of(&undrawn, A::MountDevice);
    assert!(
        mount.len() == 1 && mount[0].contains("place missing"),
        "{undrawn:?}"
    );
}
