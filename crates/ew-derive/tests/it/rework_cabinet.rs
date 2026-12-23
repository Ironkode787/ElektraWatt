// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cabinet's rows of the rework list (doc 13-rework-cabinet): what stands where, its holes, the rails and ducts, the
//! terminals' order and what is set on a device, on a cabinet of its own with made-up parts. Each row is read by its
//! action and its words, and beside it what must give no row.

use crate::common;
use crate::rework_parts::work_on;

use common::{Fx, LIBRARY, uid};
use ew_derive::layout::Quarter;
use ew_derive::{Q, ReworkAction as A, ReworkItem, ReworkReason};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;

pub(crate) const HOME: u128 = 0xa00;
const SPACE: u128 = 0xa01;
pub(crate) const BOX: u128 = 0xa02;
pub(crate) const ENCLOSURE: u128 = 0xa03;
pub(crate) const PLATE: u128 = 0xa04;
const DOOR: u128 = 0xa05;
const RAIL: u128 = 0xa06;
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

fn pose(x: i64, y: i64, k: u8) -> Value {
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
                "Door, page — · Ø 22.3: H2 X 315 Y 35 mm from its bottom-left corner"
            ),
            row(
                A::MoveDevice,
                "Door, page — · X 215, Y 515 → X 315, Y 35 mm from its bottom-left corner, in hole H2"
            ),
            row(
                A::CloseHole,
                "Door, page — · Ø 22.3 at X 215, Y 515 mm from its bottom-left corner: nothing stands in it any more"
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
                "Mounting plate, page — · Ø 4.2, tap M5: H3 X 75 Y 560, H6 X 300 Y 560, H11 X 525 Y 560 mm from its bottom-left corner"
            ),
            row(
                A::MoveCarrier,
                "Mounting plate, page — · centre line at Y 500 mm, from X 50 to 550 mm → centre line at Y 560 mm, from X 50 to 550 mm from its bottom-left corner; \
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
                "Mounting plate, page — · Ø 3.3, tap M4: H4 X 75 Y 620, H8 X 300 Y 620, H14 X 525 Y 620 mm from its bottom-left corner"
            ),
            row(
                A::Mount,
                "Mounting plate, page — · centre line at Y 620 mm, from X 50 to 550 mm from its bottom-left corner · cut to 500 mm · DUCT-40"
            )
        ]
    );
    let longer = work(|fx| fx.record(RAIL)["path"] = json!([[50 * MM, 500 * MM], [580 * MM, 500 * MM]]));
    assert_eq!(
        longer,
        [
            row(
                A::MakeHoles,
                "Mounting plate, page — · Ø 4.2, tap M5: H6 X 315 Y 500, H11 X 555 Y 500 mm from its bottom-left corner"
            ),
            row(
                A::ReplaceCarrier,
                "cut to 500 → 530 mm; Mounting plate, page — · centre line at Y 500 mm, from X 50 to 580 mm from its bottom-left corner; what stands on it goes over \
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
            "Mounting plate, page — · centre line at Y 350 mm, from X 50 to 550 mm from its bottom-left corner"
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
            "Mounting plate, page — · 12 mm further from its left end: -F2 now from 121 mm, -F3 now from 139 mm"
        )]
    );
    let nearer = work(|fx| put(fx, F1, 80, 0, 0));
    assert_eq!(
        nearer,
        [row(
            A::Slide,
            "Mounting plate, page — · 20 mm nearer to its left end: -F1 now from 71 mm"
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
        ["Rail 1 · Mounting plate, page — · 91–109 → 127–145 mm from its left end"]
    );
    assert_eq!(
        of(&passed, A::Slide),
        ["Mounting plate, page — · 18 mm nearer to its left end: -F2 now from 91 mm, -F3 now from 109 mm"]
    );
    let other_rail = work(|fx| {
        fx.record(F3 + AT)["carrier"] = rail(RAIL_2);
        put(fx, F3, 300, 0, 0);
    });
    assert_eq!(
        other_rail,
        [row(
            A::MoveDevice,
            "Rail 1 · Mounting plate, page — · 127–145 mm from its left end → Rail 2 · Mounting plate, page — · 291–309 mm from its left end"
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
        ["Door, page — · Ø 22.3 → Ø 30.5: H2 X 215 Y 515 mm from its bottom-left corner"]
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
                "Door, page — · Ø 9.0: H1 X 80 Y 50 mm from its bottom-left corner"
            ),
            row(
                A::CloseHole,
                "Door, page — · Ø 9.0 at X 50, Y 50 mm from its bottom-left corner: nothing stands in it any more"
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
            "Mounting plate, page — · Ø 3.3, tap M4: H8 X 455 Y 120 mm from its bottom-left corner"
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
    let why = vec![ReworkReason::Moved("-E1".to_owned()), ReworkReason::LengthUnknown];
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
            vec![ReworkReason::Moved("-F1".to_owned()), ReworkReason::LengthUnknown]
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
    assert!(rows[0].1.ends_with(" 4 A → 6 A"), "{rows:?}");
}

/// A device that stands nowhere now misses its place; one that the release placed nowhere is placed and drilled for.
#[test]
fn a_place_that_is_missing_is_said() {
    let off = work(|fx| gone(fx, HEATER + AT));
    let there = "Mounting plate, page — · X 430, Y 90 mm from its bottom-left corner, in holes H7, H8";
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
    assert!(mounted[0].contains("see its line on page"), "{mounted:?}");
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
