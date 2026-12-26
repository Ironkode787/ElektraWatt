// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pin of a part a point of a device is (doc 07 §3.3.1), the way a person meets it: a device drawn here or
//! imported from QElectroTech, its wires on it, and then the part he chooses for it. Each part is his own unless a test
//! says otherwise.

use crate::common;
use crate::joined_contacts::{CONTACT, doubled, drawn, join, place};
use crate::qet_bound::{def, diagram, placed, wire};
use crate::qet_elements::{
    choose, drawn_pins, found, functions, imported, kind, offer, own_box, own_part, own_relay, run, strs,
    tagged, wires,
};

use ew_api::output::NavKind;
use ew_api::{AnyCommand, AssignMode, PartTarget, Session};
use ew_derive::{CpRef, WireRecordSet};
use ew_ids::Id;
use ew_schema::{Connection, Device, Function, NumberSpec, WireOverrides};
use serde_json::json;
use std::collections::BTreeMap;

const NO: &str = "ew.fn.contact-no";
const CO: &str = "ew.fn.contact-co";
const COIL: (&str, &[&str]) = ("ew.fn.coil", &["A1", "A2"]);
const LAMP: &str = "ew.iec.lamp@qet10";

/// A QElectroTech element with its points and, at each, its name drawn as a text.
fn numbered(name: &str, link: &str, kind: &str, n: u32, points: &[(i32, i32, &str, &str)]) -> String {
    let texts: String = (points.iter())
        .map(|(x, y, _, t)| {
            format!(
                r##"<text x="{x}" y="{y}" text="{t}" font="Sans Serif,5,-1,5,50,0,0,0,0,0" rotation="0" color="#000000"/>"##
            )
        })
        .collect();
    def("", name, link, kind, n, points).replacen("<line ", &format!("{texts}<line "), 1)
}

/// A file with `defs` (numbered from 1), a box of five points a to e (definition 9, element 9), `elements` and `wires`.
pub(crate) fn file(defs: &[String], elements: &[String], wires: &[String]) -> String {
    let points = [
        (-20, -10, "n", "a"),
        (-10, -10, "n", "b"),
        (0, -10, "n", "c"),
        (10, -10, "n", "d"),
        (20, -10, "n", "e"),
    ];
    let defs = defs.concat() + &def("", "thing", "simple", "", 9, &points);
    let mut all = elements.to_vec();
    all.push(placed("thing.elmt", 9, (500, 400), 5, "-A9", true, "", &[]));
    let f = diagram(1, &all, wires);
    format!(
        r#"<project version="0.80" title="Pins">{f}<collection><category name="import">{defs}</category></collection></project>"#
    )
}

/// The relay -K1 with the change-over contact 11, 12, 14 linked to its coil, a wire at each point of the contact.
fn change_over() -> String {
    let coil = numbered(
        "coil",
        "master",
        &kind(&[("type", "coil")]),
        1,
        &[(0, -10, "n", "A1"), (0, 10, "s", "A2")],
    );
    let contact = numbered(
        "contact",
        "slave",
        &kind(&[("type", "simple"), ("state", "SW")]),
        2,
        &[(0, -10, "n", "11"), (-10, 10, "s", "12"), (10, 10, "s", "14")],
    );
    file(
        &[coil, contact],
        &[
            placed("coil.elmt", 1, (100, 100), 2, "-K1", true, "", &[2]),
            placed("contact.elmt", 2, (300, 100), 3, "", false, "", &[1]),
        ],
        &[
            wire(2, 2, 0, 9, 9, 0, &[]),
            wire(2, 2, 1, 9, 9, 1, &[]),
            wire(2, 2, 2, 9, 9, 2, &[]),
        ],
    )
}

/// A wire numbered `number` from point `at` of element `element` to point `to` of the box.
fn numbered_wire(element: u32, at: u32, to: u32, number: &str) -> String {
    wire(element, element, at, 9, 9, to, &[]).replace(r#"num="""#, &format!(r#"num="{number}""#))
}

/// The wires' ends, `(this end, that end)`, as [`wires`] lists them.
fn ends(v: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut v: Vec<_> = (v.iter())
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    v.sort();
    v
}

/// A wire on the first page from pin `idx` of `a` to pin `to` of `b`.
pub(crate) fn connect(s: &mut Session, (a, idx): (Id<Function>, u16), (b, to): (Id<Function>, u16)) {
    let page = common::first_page(s).to_string();
    let draw = json!({
        "a": {"cp": [a.to_string(), idx]}, "b": {"cp": [b.to_string(), to]}, "page": page,
    });
    common::run_cmd(s, "connection.draw", draw);
}

/// The device of the project that is not among `known`.
pub(crate) fn newest(s: &Session, known: &[Id<Device>]) -> Id<Device> {
    let q = s.query();
    let new = q.devices().iter().map(|(d, _)| d).find(|d| !known.contains(d));
    new.expect("a new device")
}

pub(crate) fn devices(s: &Session) -> Vec<Id<Device>> {
    s.query().devices().iter().map(|(d, _)| d).collect()
}

/// A lamp of its own placed at column `col`; its function.
fn lamp(s: &mut Session, col: i64) -> Id<Function> {
    let known = devices(s);
    place(s, LAMP, col, &json!({"new_device": {"letter": "P"}}));
    functions(s, newest(s, &known))[0].0
}

/// A relay's coil drawn here with `contacts` contacts placed onto it, and, where `wired`, a wire at the second pin of
/// each to a lamp.
fn relay_here(contacts: i64, wired: bool) -> (Session, Id<Device>) {
    let (mut s, k) = drawn();
    for i in 0..contacts {
        join(&mut s, k, 30 + 10 * i);
    }
    if wired {
        wire_contacts(&mut s, k);
    }
    (s, k)
}

/// A wire from the second pin of each contact of `k` to a lamp of its own.
fn wire_contacts(s: &mut Session, k: Id<Device>) {
    for (i, (f, _, _)) in functions(s, k).into_iter().skip(1).enumerate() {
        let lamp = lamp(s, 60 + 10 * i as i64);
        connect(s, (f, 1), (lamp, 0));
    }
}

/// The pins the drawn contacts and the coil print, then the contact's pin of each wire.
fn relay_prints(s: &Session, k: Id<Device>) -> (Vec<Vec<String>>, Vec<String>) {
    let mut at: Vec<String> = wires(s).into_iter().map(|(a, _)| a).collect();
    at.sort();
    (drawn_pins(s, k), at)
}

/// Whether the part `number` can stand at `device`, else the reason.
pub(crate) fn stands(s: &Session, device: Id<Device>, number: &str) -> Result<(), String> {
    let o = offer(s, device, number);
    if o.stands {
        Ok(())
    } else {
        Err(format!("{number}: {:?}", o.misfit))
    }
}

/// The sentences What follows says of choosing the part `number` for `device`, beside those of the page, the layout
/// and the lists.
fn follows(s: &Session, device: Id<Device>, number: &str) -> Vec<String> {
    let target = PartTarget::Devices {
        devices: vec![device.as_uuid()],
        mode: AssignMode::Own,
    };
    let plan = s
        .replace_plan(
            &target,
            &offer(s, device, number).pick,
            false,
            &Default::default(),
        )
        .expect("a plan");
    plan.wires.iter().map(ew_api::Text::english).collect()
}

/// Names the pins of `f` as a person does in Properties ▸ Connection points; an empty name is Reset.
fn type_names(s: &mut Session, f: Id<Function>, names: &[&str]) {
    for (idx, name) in (0..).zip(names) {
        let cmd = s.cp_designation_command(f.as_uuid(), idx, name).expect("a name");
        run(s, &cmd);
    }
}

#[test]
fn a_point_is_the_pin_of_its_function_whatever_the_part_prints_there() {
    let relay: &[(&str, &[&str])] = &[COIL, (CO, &["9", "1", "5"])];
    // Imported, its own drawing kept; and with the symbol map beside its file.
    let map = "element,function,cps\ncontact.elmt,ew.fn.contact-co,11 12 14\n";
    for map in ["", map] {
        let folder = common::qet_folder("ew-pins-co", "drawn.qet", &change_over(), map);
        let mut s = common::import_qet_file(&folder).session.expect("a session");
        let k = tagged(&s, "-K1");
        own_part(&mut s, "K-CO", relay);
        assert_eq!(stands(&s, k, "K-CO"), Ok(()), "map: {map}");
        choose(&mut s, k, "K-CO");
        assert_eq!(
            wires(&s),
            ends(&[("9", "a"), ("1", "b"), ("5", "c")]),
            "map: {map}"
        );
    }
    // Drawn here.
    let (mut s, k) = drawn();
    let onto = json!({"join_device": {"device": k.to_string(), "role": "aux"}});
    place(&mut s, "ew.iec.contact-co@qet10", 30, &onto);
    let (contact, lamp) = (functions(&s, k)[1].0, lamp(&mut s, 50));
    connect(&mut s, (contact, 0), (lamp, 0));
    connect(&mut s, (contact, 1), (lamp, 1));
    own_part(&mut s, "K-CO", relay);
    assert_eq!(stands(&s, k, "K-CO"), Ok(()));
    choose(&mut s, k, "K-CO");
    assert_eq!(wires(&s), ends(&[("9", "X1"), ("1", "X2")]));
}

/// What each wire holds: its number, and what a person set on it.
fn held(s: &Session) -> Vec<(Id<Connection>, NumberSpec, WireOverrides)> {
    let q = s.query();
    let wires = q.connections().iter();
    wires
        .map(|(id, c)| (id, c.number.clone(), c.overrides.clone()))
        .collect()
}

/// Its two wires at a device change index with the part's pins, by the choice and by Save in Parts: each keeps its number,
/// its colour, its length and its end.
#[test]
fn a_coil_and_a_lamp_whose_points_stand_the_other_way_round_are_wired_by_name() {
    let coil = def(
        "",
        "coil",
        "master",
        &kind(&[("type", "coil")]),
        1,
        &[(0, -10, "n", "A2"), (0, 10, "s", "A1")],
    );
    let lamp = def(
        "40_signaling",
        "lamp",
        "simple",
        "",
        2,
        &[(0, -10, "n", "X2"), (0, 10, "s", "X1")],
    );
    let text = file(
        &[coil, lamp],
        &[
            placed("coil.elmt", 1, (100, 100), 2, "-K1", true, "", &[]),
            placed("40_signaling/lamp.elmt", 2, (300, 100), 2, "-P1", true, "", &[]),
        ],
        &[
            numbered_wire(1, 0, 0, "5"),
            numbered_wire(1, 1, 1, "6"),
            numbered_wire(2, 0, 2, "7"),
            numbered_wire(2, 1, 3, "8"),
        ],
    );
    let mut s = imported("turned", &text);
    for ((i, colour), (wire, ..)) in (1..).zip(["BU", "RD", "BK", "WH"]).zip(held(&s)) {
        for (path, value) in [
            ("overrides.length", json!(i * 100_000_000_i64)),
            ("overrides.colour", json!([colour])),
            (
                "overrides.end_a",
                json!({"treatment": if i % 2 == 0 { "bare" } else { "ring_lug" }}),
            ),
        ] {
            let set =
                json!({"kind": "connection", "targets": [wire.to_string()], "path": path, "value": value});
            common::run_cmd(&mut s, "fields.set", set);
        }
    }
    let was = held(&s);
    let (k, p) = (tagged(&s, "-K1"), tagged(&s, "-P1"));
    own_part(&mut s, "K-1314", &[("ew.fn.coil", &["13", "14"])]);
    own_part(&mut s, "P-PM", &[("ew.fn.lamp", &["+", "-"])]);
    assert_eq!(stands(&s, k, "K-1314"), Ok(()));
    assert_eq!(stands(&s, p, "P-PM"), Ok(()));
    choose(&mut s, k, "K-1314");
    choose(&mut s, p, "P-PM");
    assert_eq!(
        wires(&s),
        ends(&[("14", "a"), ("13", "b"), ("-", "c"), ("+", "d")])
    );
    assert_eq!(held(&s), was);

    // The names of the part's two pins, corrected in Parts.
    let save = pins_exchanged(&s);
    run(&mut s, &save);
    assert_eq!(held(&s), was);
}

/// The two ends of `wire` as the wire list reads them: each clamp with how its end is made.
pub(crate) fn made(s: &Session, wire: Id<Connection>) -> BTreeMap<CpRef, String> {
    let q = s.query();
    let all = q.get::<WireRecordSet>(());
    let r = all
        .iter()
        .find(|r| r.wire.id == wire)
        .expect("a wire of the lists");
    (r.wire.ends.iter().zip(&r.ends))
        .map(|(end, made)| (end.cp, format!("{:?}", made.treatment)))
        .collect()
}

/// A wire between two pins of one device that change index, by the choice of a part and by Save in Parts: each end set by
/// hand stays at its pin, and undo puts it back.
#[test]
fn a_wire_between_two_pins_of_a_device_keeps_each_end_at_its_pin() {
    let points = [(0, -10, "n", "A2"), (0, 10, "s", "A1")];
    let coil = def("", "coil", "master", &kind(&[("type", "coil")]), 1, &points);
    let placed = placed("coil.elmt", 1, (100, 100), 2, "-K1", true, "", &[]);
    let mut s = imported("jumper", &file(&[coil], &[placed], &[]));
    let k = tagged(&s, "-K1");
    let coil = functions(&s, k)[0].0;
    connect(&mut s, (coil, 1), (coil, 0));
    let wire = held(&s)[0].0;
    for (path, treatment) in [("overrides.end_a", "bare"), ("overrides.end_b", "ring_lug")] {
        let set = json!({"kind": "connection", "targets": [wire.to_string()], "path": path,
            "value": {"treatment": treatment}});
        common::run_cmd(&mut s, "fields.set", set);
    }
    let at_pins = |s: &Session| -> BTreeMap<String, String> {
        let pins = &functions(s, k)[0].1;
        let ends = made(s, wire).into_iter();
        ends.map(|(cp, made)| (pins[usize::from(cp.idx)].clone(), made))
            .collect()
    };
    let ends = |a: &str, b: &str| BTreeMap::from([(a.into(), "Bare".into()), (b.into(), "RingLug".into())]);
    let mut seen = vec![at_pins(&s)];
    own_part(&mut s, "K-1314", &[("ew.fn.coil", &["13", "14"])]);
    choose(&mut s, k, "K-1314");
    seen.push(at_pins(&s));
    s.undo(&ew_api::Origin::Gui).expect("the choice undone");
    seen.push(at_pins(&s));
    choose(&mut s, k, "K-1314");
    seen.push(at_pins(&s));
    let save = pins_exchanged(&s);
    run(&mut s, &save);
    seen.push(at_pins(&s));
    s.undo(&ew_api::Origin::Gui).expect("the save undone");
    seen.push(at_pins(&s));
    let (drawn, chosen) = (ends("A1", "A2"), ends("13", "14"));
    assert_eq!(
        seen,
        [&drawn, &chosen, &drawn, &chosen, &chosen, &chosen].map(Clone::clone)
    );
}

/// Save of the part K-1314 with the names of its two pins exchanged in Parts.
fn pins_exchanged(s: &Session) -> AnyCommand {
    let copy = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "K-1314")
        .map(|(id, _)| id.as_uuid());
    let mut d = s.part_draft(copy.expect("the part")).expect("its sheet");
    for (field, pin) in [("pieces[0].pins[0]", "14"), ("pieces[0].pins[1]", "13")] {
        s.set_draft_field(&mut d, field, pin).expect(field);
    }
    s.part_edit_command(&d).expect("Save")
}

/// The file of -K1, an element of the starter function `what` whose two points are called `points` in the file's order and
/// drawn so, a wire at each; a contact is linked to the coil of a relay.
fn two_points(what: &str, points: [&str; 2]) -> String {
    let ends = [(0, -10, "n", points[0]), (0, 10, "s", points[1])];
    let contact = |state| kind(&[("type", "simple"), ("state", state)]);
    let coil = kind(&[("type", "coil")]);
    let (name, link, kind) = match what {
        NO => ("contact", "slave", contact("NO")),
        "ew.fn.contact-nc" => ("contact", "slave", contact("NC")),
        "ew.fn.coil" => ("relay", "master", coil.clone()),
        "ew.fn.lamp" => ("lamp", "simple", String::new()),
        "ew.fn.mcb-1p" => ("breaker", "simple", String::new()),
        other => panic!("{other}"),
    };
    let mut defs = vec![numbered(name, link, &kind, 1, &ends)];
    let path = format!("{name}.elmt");
    let elements = if link == "slave" {
        let ends = [(0, -10, "n", "A1"), (0, 10, "s", "A2")];
        defs.push(def("", "coil", "master", &coil, 2, &ends));
        vec![
            placed("coil.elmt", 2, (100, 100), 2, "-K1", true, "", &[1]),
            placed(&path, 1, (300, 100), 2, "", false, "", &[2]),
        ]
    } else {
        vec![placed(&path, 1, (300, 100), 2, "-K1", true, "", &[])]
    };
    file(
        &defs,
        &elements,
        &[wire(1, 1, 0, 9, 9, 0, &[]), wire(1, 1, 1, 9, 9, 1, &[])],
    )
}

/// The names of all points together say which pins they are: the function's names, then the part's, then a contact's last
/// figures; where none tells them all, each goes by its name and the rest by place. What a point is called and the part
/// prints is never listed at another pin; where the lists print another name, What follows and Check project say it.
#[test]
fn a_point_called_as_the_part_prints_it_is_that_pin() {
    const NC: &str = "ew.fn.contact-nc";
    // What it is, its points in the file's order, the part's pins, what the lists print at the points, and the drawn
    // numbers with what is printed for them.
    type Case<'a> = (
        &'a str,
        [&'a str; 2],
        [&'a str; 2],
        [&'a str; 2],
        Option<[&'a str; 2]>,
    );
    let cases: [Case<'_>; 12] = [
        (NO, ["1", "3"], ["1", "3"], ["1", "3"], None),
        (NC, ["96", "95"], ["95", "96"], ["96", "95"], None),
        (NO, ["18", "17"], ["17", "18"], ["18", "17"], None),
        ("ew.fn.lamp", ["-", "+"], ["+", "-"], ["-", "+"], None),
        ("ew.fn.coil", ["14", "13"], ["13", "14"], ["14", "13"], None),
        ("ew.fn.coil", ["A2-", "A1+"], ["A1+", "A2-"], ["A2-", "A1+"], None),
        (
            "ew.fn.mcb-1p",
            ["2/T1", "1/L1"],
            ["1/L1", "2/T1"],
            ["2/T1", "1/L1"],
            None,
        ),
        (NO, ["14", "11"], ["11", "14"], ["14", "11"], None),
        (
            NO,
            ["24", "23"],
            ["9", "5"],
            ["5", "9"],
            Some(["24 and 23", "5 and 9"]),
        ),
        (
            NO,
            ["1", "3"],
            ["9", "5"],
            ["9", "5"],
            Some(["1 and 3", "9 and 5"]),
        ),
        (
            NC,
            ["96", "95"],
            ["11", "12"],
            ["11", "12"],
            Some(["96 and 95", "11 and 12"]),
        ),
        (
            "ew.fn.coil",
            ["+", "A2"],
            ["A1", "A2"],
            ["A1", "A2"],
            Some(["+", "A1"]),
        ),
    ];
    let mut wrong = Vec::new();
    for (what, points, pins, prints, said) in cases {
        let case = format!("{what} {points:?} with {pins:?}");
        let mut s = imported("two-points", &two_points(what, points));
        let k = tagged(&s, "-K1");
        let piece: (&str, &[&str]) = (what, &pins);
        let pieces = [COIL, piece];
        let of_a_relay = matches!(what, NO | NC);
        own_part(&mut s, "OWN-1", if of_a_relay { &pieces } else { &pieces[1..] });
        if let Err(why) = stands(&s, k, "OWN-1") {
            wrong.push(format!("{case}: {why}"));
            continue;
        }
        let target = PartTarget::Devices {
            devices: vec![k.as_uuid()],
            mode: AssignMode::Own,
        };
        let pick = offer(&s, k, "OWN-1").pick;
        let plan = s
            .replace_plan(&target, &pick, false, &Default::default())
            .expect("a plan");
        let told = plan.drawn.is_some_and(|d| d.numbers.is_some());
        choose(&mut s, k, "OWN-1");
        let listed = wires(&s);
        let finding: Vec<String> = (found(&s, "EW-IMP-124").iter())
            .map(|f| f.message().to_string())
            .collect();
        let says = said.map(|[drawn, printed]| {
            format!("-K1 is drawn with {drawn}, and the lists print the pins of its part there: {printed}.")
        });
        let right = match &says {
            Some(says) => told && finding.len() == 1 && finding[0].starts_with(says.as_str()),
            None => !told && finding.is_empty(),
        };
        if listed != ends(&[(prints[0], "a"), (prints[1], "b")]) || !right {
            wrong.push(format!("{case}: {listed:?}, told: {told}, {finding:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn contacts_placed_onto_a_relay_take_the_pins_of_the_part_chosen_after() {
    for wired in [false, true] {
        let at = |pins: [&str; 2]| -> Vec<String> {
            let pins = pins.iter().map(|p| (*p).to_owned());
            pins.filter(|_| wired).collect()
        };
        let (s, k) = relay_here(2, wired);
        let before = strs(&[&["13", "14"], &["23", "24"], &["A1", "A2"]]);
        assert_eq!(relay_prints(&s, k), (before, at(["14", "24"])));

        for (number, pins) in [
            ("K-13-43", [["13", "14"], ["43", "44"]]),
            ("K-11-21", [["11", "14"], ["21", "24"]]),
        ] {
            let (mut s, k) = relay_here(2, wired);
            own_relay(&mut s, number, &pins.map(|p| (NO, p)));
            assert_eq!(stands(&s, k, number), Ok(()), "wired: {wired}");
            choose(&mut s, k, number);
            let drawn = strs(&[&pins[0], &pins[1], &["A1", "A2"]]);
            assert_eq!(
                relay_prints(&s, k),
                (drawn, at([pins[0][1], pins[1][1]])),
                "{number}"
            );
            assert!(s.unplaced_contacts(k.as_uuid()).is_empty(), "{number}");
            // The Devices tree names them by the pins they print.
            let tree = s.navigator_table(NavKind::Devices);
            for pins in pins {
                let label = format!("NO contact {}", pins.join("-"));
                let named = tree.nodes.iter().filter(|n| n.label.as_str() == label).count();
                assert_eq!(named, 1, "{label}");
            }
            assert_eq!(doubled(&s), Vec::<String>::new());
        }
    }
}

#[test]
fn a_contact_more_than_the_relay_has_stays_and_takes_a_piece_of_the_next_relay() {
    for (one, free) in [(["13", "14"], ["23", "24"]), (["11", "14"], ["21", "24"])] {
        for wired in [false, true] {
            let (mut s, k) = relay_here(2, wired);
            own_relay(&mut s, "K-1NO", &[(NO, one)]);
            assert_eq!(stands(&s, k, "K-1NO"), Ok(()), "{one:?}, wired: {wired}");
            choose(&mut s, k, "K-1NO");
            assert_eq!(drawn_pins(&s, k), strs(&[&one, &free, &["A1", "A2"]]));
            let said = doubled(&s);
            assert!(said.len() == 1 && said[0].contains("2 NO"), "{said:?}");

            own_relay(&mut s, "K-13-43", &[(NO, ["13", "14"]), (NO, ["43", "44"])]);
            assert_eq!(stands(&s, k, "K-13-43"), Ok(()), "{one:?}, wired: {wired}");
            choose(&mut s, k, "K-13-43");
            let (drawn, at) = relay_prints(&s, k);
            assert_eq!(drawn, strs(&[&["13", "14"], &["43", "44"], &["A1", "A2"]]));
            assert!(!wired || at == ["14", "44"], "{at:?}");
            assert_eq!(doubled(&s), Vec::<String>::new());
        }
    }
}

#[test]
fn a_typed_pin_name_stays_and_the_step_says_what_the_part_prints_there() {
    for wired in [false, true] {
        let (mut s, k) = relay_here(2, wired);
        let second = functions(&s, k)[2].0;
        type_names(&mut s, second, &["33", "34"]);
        own_relay(&mut s, "K-2NO", &[(NO, ["13", "14"]), (NO, ["43", "44"])]);
        assert_eq!(stands(&s, k, "K-2NO"), Ok(()), "wired: {wired}");
        let tag = s.device_tag(k.as_uuid()).expect("a tag");
        let says = format!("{tag} keeps the pin names you gave: 33 and 34, where K-2NO prints 43 and 44");
        let said = follows(&s, k, "K-2NO");
        assert_eq!(said.iter().filter(|t| **t == says).count(), 1, "{said:?}");
        choose(&mut s, k, "K-2NO");
        let print = |second: &[&str]| strs(&[&["13", "14"], second, &["A1", "A2"]]);
        assert_eq!(drawn_pins(&s, k), print(&["33", "34"]));
        // Reset gives the part's.
        type_names(&mut s, second, &["", ""]);
        assert_eq!(drawn_pins(&s, k), print(&["43", "44"]));
    }
}

/// The representation of function `f`, by its ID text.
fn rep(s: &Session, f: Id<Function>) -> String {
    let q = s.query();
    let rep = q.idx().reps_of_function(f).next();
    rep.expect("drawn").to_string()
}

/// A contact drawn as a device of its own, joined to a relay (Join device…), is as one placed onto it.
#[test]
fn a_contact_joined_to_a_relay_takes_the_pins_of_the_part_chosen_after() {
    for wired in [false, true] {
        let (mut s, k) = relay_here(1, false);
        let known = devices(&s);
        place(&mut s, CONTACT, 45, &json!({"new_device": {"letter": "K"}}));
        let contact = functions(&s, newest(&s, &known))[0].0;
        let join = json!({"rep": rep(&s, contact), "device": k.to_string()});
        common::run_cmd(&mut s, "rep.join_device", join);
        assert_eq!(
            drawn_pins(&s, k),
            strs(&[&["13", "14"], &["23", "24"], &["A1", "A2"]])
        );
        if wired {
            wire_contacts(&mut s, k);
        }
        own_relay(&mut s, "K-13-43", &[(NO, ["13", "14"]), (NO, ["43", "44"])]);
        assert_eq!(stands(&s, k, "K-13-43"), Ok(()), "wired: {wired}");
        choose(&mut s, k, "K-13-43");
        assert_eq!(
            drawn_pins(&s, k),
            strs(&[&["13", "14"], &["43", "44"], &["A1", "A2"]])
        );
    }
}

/// An auxiliary block joined with its part (Join device…): its contact is named beside the contactor's; its block
/// replaced, it prints the new block's. A part for the contactor itself is judged by the contactor's own pins, not by
/// the block's, which is wired.
#[test]
fn a_joined_block_prints_its_part_and_never_judges_the_contactors() {
    let (mut s, k) = drawn();
    own_relay(&mut s, "K-13", &[(NO, ["13", "14"])]);
    own_relay(&mut s, "K-53", &[(NO, ["53", "54"])]);
    own_part(&mut s, "AUX-13", &[(NO, &["13", "14"])]);
    own_part(&mut s, "AUX-53", &[(NO, &["53", "54"])]);
    choose(&mut s, k, "K-13");
    let known = devices(&s);
    place(&mut s, CONTACT, 45, &json!({"new_device": {"letter": "K"}}));
    let block = newest(&s, &known);
    choose(&mut s, block, "AUX-13");
    let contact = functions(&s, block)[0].0;
    let join = json!({"rep": rep(&s, contact), "device": k.to_string()});
    common::run_cmd(&mut s, "rep.join_device", join);
    let prints = |s: &Session| -> Vec<String> {
        (functions(s, k).into_iter())
            .find(|f| f.0 == contact)
            .expect("the block's")
            .1
    };
    assert_eq!(prints(&s), ["23", "24"]);
    let lamp = lamp(&mut s, 70);
    connect(&mut s, (contact, 1), (lamp, 0));

    assert_eq!(stands(&s, k, "K-53"), Ok(()));
    choose(&mut s, k, "K-53");
    assert_eq!(prints(&s), ["23", "24"], "a name that doubles nothing stays");

    let (from, to) = (offer(&s, k, "AUX-13").pick.copy(), offer(&s, k, "AUX-53").pick);
    let added = (s.query().devices().get(k)).and_then(|d| d.parts.iter().find_map(|u| u.added));
    let target = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Replace { from, added },
    };
    s.undo(&ew_api::Origin::Gui)
        .expect("the contactor's own part again");
    let cmd = s.part_pick_command(&target, &to).expect("the pick's command");
    run(&mut s, &cmd);
    assert_eq!(prints(&s), ["53", "54"]);
}

/// A supply with one + and one -, drawn here and wired, takes the starter's, which has two of each.
#[test]
fn a_supply_wired_at_its_plus_takes_one_that_prints_plus_one() {
    let (mut s, _) = drawn();
    let known = devices(&s);
    let target = json!({"new_device": {"letter": "T"}});
    place(&mut s, "ew.iec.psu-ac-dc@qet10", 45, &target);
    let g = newest(&s, &known);
    let supply = functions(&s, g)[0].0;
    let pin = |s: &Session, name: &str| {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(supply);
        cps.iter().find(|c| c.designation == name).expect("a pin").idx
    };
    let lamp = lamp(&mut s, 70);
    let (plus, minus) = (pin(&s, "+"), pin(&s, "-"));
    connect(&mut s, (supply, plus), (lamp, 0));
    connect(&mut s, (supply, minus), (lamp, 1));
    assert_eq!(stands(&s, g, "EW-GEN-PSU-1"), Ok(()));
    choose(&mut s, g, "EW-GEN-PSU-1");
    assert_eq!(wires(&s), ends(&[("+1", "X1"), ("-1", "X2")]));
}

/// A box drawn here has the pins he gave it, and a part's go by their names, both for its first part and when
/// another part replaces it (doc 07 §3.3.1 rule 4, §5.11): same names in another order, an unwired name gone and a
/// new name drawn, a wired name gone or fewer pins than wires refused in en and nl, repeated names paired in order,
/// a mixed selection refused and shown by `replace_refusal`, `fields.set` of `parts`, Remove part and Type not known
/// yet keeping pin names for the next part, a symbol-drawn contact keeping its point with a notice (D3), and undo.
#[test]
fn a_drawn_box_takes_the_pins_of_its_part_by_name() {
    let grid = ew_units::Grid::QET_10PX;
    // `n` steps from column or row `origin`, where a box stands.
    let at = |origin: i64, n: i64| grid.at(origin + n).expect("on the page").0;
    let step = |origin: i64, n: i64| at(origin, n) - at(origin, 0);
    let (mut s, k) = drawn();
    let embed = s.starter_embed("ew.gen.blackbox@qet10").expect("the starter box");
    common::run_cmd(&mut s, "library.embed", json!(embed));
    let symbol = s
        .starter_symbol_copy("ew.gen.blackbox@qet10")
        .expect("the starter box");
    let def = {
        let q = s.query();
        let is = |c: &ew_schema::LibCopy<ew_schema::FnDef>| {
            c.item
                .meta
                .key
                .as_ref()
                .is_some_and(|k| k.as_str() == "ew.fn.blackbox")
        };
        let found = q.fndefs().iter().find(|(_, c)| is(c)).map(|(id, _)| id);
        found.expect("its function")
    };
    let page = common::first_page(&s).to_string();
    let place_box = |s: &mut Session, col: i64, names: &[&str]| -> (Id<Device>, Id<Function>) {
        let known = devices(s);
        let pins: Vec<_> = (names.iter().enumerate())
            .map(
                |(i, name)| json!({"idx": i, "pos": [step(col, i as i64 + 1), 0], "dir": "up", "name": name}),
            )
            .collect();
        let width = names.len() as i64 + 1;
        let outline = [
            [0, 0],
            [step(col, width), 0],
            [step(col, width), step(50, 4)],
            [0, step(50, 4)],
        ];
        let draw = json!({
            "page": page, "symbol": symbol.to_string(), "pos": [at(col, 0), at(50, 0)],
            "box": {"outline": outline, "cps": pins},
            "target": {"new_device": {"letter": "A", "fndef": def.to_string()}},
        });
        common::run_cmd(s, "box.black", draw);
        let dev = newest(s, &known);
        let func = functions(s, dev)[0].0;
        (dev, func)
    };
    let on_page = |s: &Session, f: Id<Function>| -> Vec<String> {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(f);
        (q.reps().iter())
            .filter(|(_, r)| r.functions.contains(&f))
            .flat_map(|(_, r)| r.box_.iter().flat_map(|b| b.cps.iter()))
            .filter_map(|c| cps.iter().find(|p| p.idx == c.idx).map(|p| p.designation.clone()))
            .collect()
    };
    let box_wire_ends = |s: &Session, f: Id<Function>| -> Vec<String> {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(f);
        let mut out: Vec<String> = q
            .connections()
            .iter()
            .flat_map(|(_, c)| [&c.a, &c.b])
            .filter_map(|e| match e {
                ew_schema::Endpoint::Cp(g, idx) if *g == f => {
                    cps.iter().find(|p| p.idx == *idx).map(|p| p.designation.clone())
                }
                _ => None,
            })
            .collect();
        out.sort();
        out
    };
    let part_copy = |s: &Session, number: &str| -> ew_ids::Uuid {
        s.query()
            .parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("{number} is held"))
    };
    let check_refusal = |err: ew_api::CmdError, part: &str, pin: &str| {
        let ew_api::CmdError::Rejected { text, .. } = err else {
            panic!("expected Rejected, got {err:?}");
        };
        assert_eq!(text.key(), "refusal-assign-pin-wired");
        let en = ew_api::catalogue().text_or_english(&text, "en-GB");
        let nl = ew_api::catalogue().text_or_english(&text, "nl-NL");
        assert!(
            en.contains(&format!("{part} has no pin {pin}"))
                && en.contains("Choose a part that has this pin, or remove the connection first"),
            "en: {en}"
        );
        assert!(
            nl.contains(&format!("{part} heeft geen pin {pin}"))
                && nl.contains("Kies een artikel met deze pin, of verwijder eerst de verbinding"),
            "nl: {nl}"
        );
    };

    // 1. First part (BOX-ZYX): nothing is on Q, which leaves; wire stays on Y.
    let (a, thing) = place_box(&mut s, 50, &["X", "Y", "Z", "Q"]);
    let lamp1 = lamp(&mut s, 70);
    connect(&mut s, (thing, 1), (lamp1, 0));
    own_box(&mut s, "BOX-ZYX", &["Z", "X", "Y"]);
    assert_eq!(stands(&s, a, "BOX-ZYX"), Ok(()));
    choose(&mut s, a, "BOX-ZYX");
    assert_eq!(box_wire_ends(&s, thing), ["Y"]);
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);

    // 2. Same names in another order, unwired Z gone, new W drawn (reproducing case E).
    own_box(&mut s, "BOX-YWX", &["Y", "W", "X"]);
    assert_eq!(stands(&s, a, "BOX-YWX"), Ok(()));
    choose(&mut s, a, "BOX-YWX");
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "wire stays on Y");
    let mut drawn_after = on_page(&s, thing);
    drawn_after.sort();
    assert_eq!(drawn_after, ["W", "X", "Y"], "Z left and W is drawn");

    // Undo restores BOX-ZYX and its drawn pins; redo brings BOX-YWX back.
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(box_wire_ends(&s, thing), ["Y"]);
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(box_wire_ends(&s, thing), ["Y"]);

    // 3. Wired pin gone (BOX-WX lacks Y): refused in en and nl, nothing changed.
    own_box(&mut s, "BOX-WX", &["W", "X"]);
    assert!(stands(&s, a, "BOX-WX").is_err(), "dialog greys BOX-WX");
    let rev = s.world().rev;
    let target_a = PartTarget::Devices {
        devices: vec![a.as_uuid()],
        mode: AssignMode::Own,
    };
    let cmd = s
        .part_pick_command(&target_a, &ew_api::PartPick::Held(part_copy(&s, "BOX-WX")))
        .expect("part.assign");
    check_refusal(s.execute(&cmd).unwrap_err(), "BOX-WX", "Y");
    assert_eq!(s.world().rev, rev, "nothing changed");

    // 4. Fewer pins than wires: wire W as well, then try BOX-Y (only Y) -> refused naming W.
    let w_idx = {
        let q = s.query();
        q.get::<ew_derive::FunctionCps>(thing)
            .iter()
            .find(|c| c.designation == "W")
            .expect("pin W")
            .idx
    };
    own_box(&mut s, "BOX-Y", &["Y"]);
    let lamp2 = lamp(&mut s, 75);
    connect(&mut s, (thing, w_idx), (lamp2, 0));
    assert_eq!(box_wire_ends(&s, thing), ["W", "Y"]);
    let rev = s.world().rev;
    let cmd = s
        .part_pick_command(&target_a, &ew_api::PartPick::Held(part_copy(&s, "BOX-Y")))
        .expect("part.assign");
    check_refusal(s.execute(&cmd).unwrap_err(), "BOX-Y", "W");
    assert_eq!(s.world().rev, rev, "nothing changed");
    s.undo(&ew_api::Origin::Gui).expect("remove wire on W");
    assert_eq!(box_wire_ends(&s, thing), ["Y"]);

    // 5. Via `fields.set` of `parts` (station view's Replace / script path): BOX-WXY keeps wire on Y.
    own_box(&mut s, "BOX-WXY", &["W", "X", "Y"]);
    let wxy = part_copy(&s, "BOX-WXY").to_string();
    run(
        &mut s,
        &AnyCommand {
            name: "fields.set".into(),
            params: json!({
                "kind": "device",
                "targets": [a.to_string()],
                "path": "parts",
                "value": [{"part": {"copy": wxy}, "qty": "1"}],
            }),
        },
    );
    assert_eq!(box_wire_ends(&s, thing), ["Y"]);

    // 6. Remove part (`fields.set parts = []`) keeps pin names on the box; next part in another order keeps wire on Y.
    run(
        &mut s,
        &AnyCommand {
            name: "fields.set".into(),
            params: json!({"kind": "device", "targets": [a.to_string()], "path": "parts", "value": []}),
        },
    );
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "Remove part keeps pin names");
    own_box(&mut s, "BOX-XWY", &["X", "W", "Y"]);
    choose(&mut s, a, "BOX-XWY");
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "part after Remove part keeps Y");

    // 7. Type not known yet (`part.placeholder`) keeps pin names on the box; next part in another order keeps wire on Y.
    let xwy = part_copy(&s, "BOX-XWY").to_string();
    run(
        &mut s,
        &AnyCommand {
            name: "part.placeholder".into(),
            params: json!({
                "devices": [a.to_string()],
                "description": "Stand-in box",
                "mode": "replace",
                "from": xwy,
            }),
        },
    );
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "placeholder keeps pin names");
    choose(&mut s, a, "BOX-YWX");
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "part after placeholder keeps Y");

    // 8. Two devices (mixed selection): second box wired on X, first wired on Y; BOX-WX fits second, lacks Y on first.
    let (b, thing_b) = place_box(&mut s, 20, &["X", "W"]);
    let lamp3 = lamp(&mut s, 80);
    connect(&mut s, (thing_b, 0), (lamp3, 0));
    choose(&mut s, b, "BOX-WX");
    let mixed = PartTarget::Devices {
        devices: vec![b.as_uuid(), a.as_uuid()],
        mode: AssignMode::Own,
    };
    let pick_wx = ew_api::PartPick::Held(part_copy(&s, "BOX-WX"));
    assert!(
        s.replace_plan(&mixed, &pick_wx, false, &Default::default())
            .is_none()
    );
    let refusal = s
        .replace_refusal(&mixed, &pick_wx, false, &Default::default())
        .expect("dialog shows refusal for mixed selection");
    assert_eq!(refusal.key(), "refusal-assign-pin-wired");
    let rev = s.world().rev;
    let cmd = s.part_pick_command(&mixed, &pick_wx).expect("part.assign");
    check_refusal(s.execute(&cmd).unwrap_err(), "BOX-WX", "Y");
    assert_eq!(s.world().rev, rev, "neither device changed");

    // 9. Repeated pin names (PE, PE): first pairs with first, second with second; a wired third is refused.
    let (c, thing_c) = place_box(&mut s, 35, &["PE", "PE", "PE"]);
    let lamp4 = lamp(&mut s, 85);
    connect(&mut s, (thing_c, 0), (lamp4, 0));
    connect(&mut s, (thing_c, 1), (lamp4, 1));
    own_box(&mut s, "BOX-PE2", &["L", "PE1", "PE2"]);
    let pe2_copy = part_copy(&s, "BOX-PE2");
    let mut pe2_item = serde_json::to_value(
        &s.query()
            .parts()
            .get(Id::from_uuid(pe2_copy))
            .expect("BOX-PE2")
            .item,
    )
    .expect("part json");
    pe2_item["cp_pattern"][1]["designation"] = json!("PE");
    pe2_item["cp_pattern"][2]["designation"] = json!("PE");
    common::run_cmd(
        &mut s,
        "part.edit_copy",
        json!({"copy": pe2_copy.to_string(), "part": pe2_item}),
    );
    assert_eq!(stands(&s, c, "BOX-PE2"), Ok(()));
    choose(&mut s, c, "BOX-PE2");
    let pe_indices: Vec<u16> = {
        let q = s.query();
        let mut idxs: Vec<u16> = q
            .connections()
            .iter()
            .flat_map(|(_, conn)| [&conn.a, &conn.b])
            .filter_map(|e| match e {
                ew_schema::Endpoint::Cp(g, idx) if *g == thing_c => Some(*idx),
                _ => None,
            })
            .collect();
        idxs.sort_unstable();
        idxs
    };
    assert_eq!(pe_indices, [1, 2], "two PEs land on distinct indices");
    // A third PE wired on a part that has only two is refused.
    let (d, thing_d) = place_box(&mut s, 5, &["PE", "PE", "PE"]);
    let lamp5 = lamp(&mut s, 90);
    connect(&mut s, (thing_d, 0), (lamp5, 0));
    connect(&mut s, (thing_d, 1), (lamp5, 1));
    connect(&mut s, (thing_d, 2), (lamp5, 0));
    assert!(stands(&s, d, "BOX-PE2").is_err(), "fit greys third PE");
    let target_d = PartTarget::Devices {
        devices: vec![d.as_uuid()],
        mode: AssignMode::Own,
    };
    let cmd = s
        .part_pick_command(&target_d, &ew_api::PartPick::Held(part_copy(&s, "BOX-PE2")))
        .expect("part.assign");
    check_refusal(s.execute(&cmd).unwrap_err(), "BOX-PE2", "PE");

    // 10. Symbol-drawn device beside the box (D3): contact keeps its point when replaced by another relay of the same
    // definition whose contact prints swapped numbers, and the step says so.
    join(&mut s, k, 30);
    let contact = functions(&s, k)[1].0;
    let lamp6 = lamp(&mut s, 95);
    connect(&mut s, (contact, 1), (lamp6, 0));
    own_relay(&mut s, "K-1314", &[(NO, ["13", "14"])]);
    own_relay(&mut s, "K-1413", &[(NO, ["14", "13"])]);
    choose(&mut s, k, "K-1314");
    let target_k = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Own,
    };
    let cmd = s
        .part_pick_command(&target_k, &ew_api::PartPick::Held(part_copy(&s, "K-1413")))
        .expect("part.assign");
    let receipt = s.execute(&cmd).expect("symbol keeps its point");
    let noticed: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    assert!(
        noticed.iter().any(|n| n.contains("14 is now 13")),
        "D3 notice: {noticed:?}"
    );
    let contact_pin = {
        let q = s.query();
        q.get::<ew_derive::FunctionCps>(contact)
            .iter()
            .find(|p| p.idx == 1)
            .expect("point 1")
            .designation
            .clone()
    };
    assert_eq!(contact_pin, "13", "point 1 kept the wire and now prints 13");
}

/// An added part drawn as a box pairs its pins by name when replaced (another order, missing wired pin refused, undo,
/// placeholder keeping names, and repeated pin names on an own part).
#[test]
fn an_added_part_drawn_as_a_box_takes_its_replacement_pins_by_name() {
    let grid = ew_units::Grid::QET_10PX;
    let at = |origin: i64, n: i64| grid.at(origin + n).expect("on the page").0;
    let step = |origin: i64, n: i64| at(origin, n) - at(origin, 0);
    let (mut s, k) = drawn();
    let embed = s.starter_embed("ew.gen.blackbox@qet10").expect("the starter box");
    common::run_cmd(&mut s, "library.embed", json!(embed));
    let symbol = s
        .starter_symbol_copy("ew.gen.blackbox@qet10")
        .expect("the starter box");
    let page = common::first_page(&s).to_string();
    let part_copy = |s: &Session, number: &str| -> ew_ids::Uuid {
        s.query()
            .parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("{number} is held"))
    };
    let box_wire_ends = |s: &Session, f: Id<Function>| -> Vec<String> {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(f);
        let mut out: Vec<String> = q
            .connections()
            .iter()
            .flat_map(|(_, c)| [&c.a, &c.b])
            .filter_map(|e| match e {
                ew_schema::Endpoint::Cp(g, idx) if *g == f => {
                    cps.iter().find(|p| p.idx == *idx).map(|p| p.designation.clone())
                }
                _ => None,
            })
            .collect();
        out.sort();
        out
    };
    let draw_existing_box = |s: &mut Session, col: i64, f: Id<Function>, count: usize| {
        let pins: Vec<_> = (0..count)
            .map(|i| json!({"idx": i, "pos": [step(col, i as i64 + 1), 0], "dir": "up"}))
            .collect();
        let width = count as i64 + 1;
        let outline = [
            [0, 0],
            [step(col, width), 0],
            [step(col, width), step(50, 4)],
            [0, step(50, 4)],
        ];
        common::run_cmd(
            s,
            "box.black",
            json!({
                "page": page, "symbol": symbol.to_string(), "pos": [at(col, 0), at(50, 0)],
                "box": {"outline": outline, "cps": pins},
                "target": {"existing_function": {"function": f.to_string()}},
            }),
        );
    };

    own_box(&mut s, "MOD-A", &["1", "2", "3"]);
    own_box(&mut s, "MOD-B", &["3", "1", "2"]);
    own_box(&mut s, "MOD-C", &["3", "1"]);
    let mod_a = part_copy(&s, "MOD-A");
    let append = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Append,
    };
    let cmd = s
        .part_pick_command(&append, &ew_api::PartPick::Held(mod_a))
        .expect("append MOD-A");
    run(&mut s, &cmd);
    let added_num = s
        .query()
        .devices()
        .get(k)
        .and_then(|d| d.parts.iter().find_map(|u| u.added))
        .expect("added number");
    let mod_fn = s
        .query()
        .idx()
        .functions_of_device(k)
        .find(|f| s.query().functions().get(*f).and_then(|x| x.added) == Some(added_num))
        .expect("added box function");
    draw_existing_box(&mut s, 45, mod_fn, 3);
    let lamp1 = lamp(&mut s, 70);
    connect(&mut s, (mod_fn, 1), (lamp1, 0));
    assert_eq!(box_wire_ends(&s, mod_fn), ["2"]);

    // 1. Replace added MOD-A [1,2,3] with MOD-B [3,1,2]: wire stays on pin "2"; undo/redo restores.
    let replace_a = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Replace {
            from: mod_a,
            added: Some(added_num),
        },
    };
    let cmd = s
        .part_pick_command(&replace_a, &ew_api::PartPick::Held(part_copy(&s, "MOD-B")))
        .expect("replace with MOD-B");
    run(&mut s, &cmd);
    assert_eq!(box_wire_ends(&s, mod_fn), ["2"], "wire stays on 2");
    s.undo(&ew_api::Origin::Gui).expect("undo replace");
    assert_eq!(box_wire_ends(&s, mod_fn), ["2"], "undo keeps wire on 2");
    s.redo(&ew_api::Origin::Gui).expect("redo replace");
    assert_eq!(box_wire_ends(&s, mod_fn), ["2"], "redo keeps wire on 2");

    // 2. Replace added MOD-B with MOD-C [3,1] (lacks wired "2"): refused with refusal-assign-pin-wired.
    let mod_b = part_copy(&s, "MOD-B");
    let replace_b = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Replace {
            from: mod_b,
            added: Some(added_num),
        },
    };
    let rev = s.world().rev;
    let cmd = s
        .part_pick_command(&replace_b, &ew_api::PartPick::Held(part_copy(&s, "MOD-C")))
        .expect("replace with MOD-C");
    let ew_api::CmdError::Rejected { text, .. } = s.execute(&cmd).unwrap_err() else {
        panic!("expected Rejected");
    };
    assert_eq!(text.key(), "refusal-assign-pin-wired");
    assert!(
        text.english().contains("MOD-C has no pin 2"),
        "{}",
        text.english()
    );
    assert_eq!(s.world().rev, rev, "nothing changed");

    // 3. Replace added MOD-B with Type not known yet (placeholder), then MOD-A: names survive and wire stays on "2".
    run(
        &mut s,
        &AnyCommand {
            name: "part.placeholder".into(),
            params: json!({
                "devices": [k.to_string()],
                "description": "Stand-in module",
                "mode": "replace",
                "from": mod_b.to_string(),
                "added": added_num,
            }),
        },
    );
    assert_eq!(box_wire_ends(&s, mod_fn), ["2"], "placeholder keeps pin names");
    let placeholder_copy = s
        .query()
        .devices()
        .get(k)
        .and_then(|d| {
            d.parts
                .iter()
                .find(|u| u.added == Some(added_num))
                .map(|u| u.part.copy.as_uuid())
        })
        .expect("placeholder copy");
    let replace_ph = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Replace {
            from: placeholder_copy,
            added: Some(added_num),
        },
    };
    let cmd = s
        .part_pick_command(&replace_ph, &ew_api::PartPick::Held(mod_a))
        .expect("replace placeholder with MOD-A");
    run(&mut s, &cmd);
    assert_eq!(box_wire_ends(&s, mod_fn), ["2"], "part after placeholder keeps 2");

    // 4. Added own part with two pins of one name (PE, PE): both wires stay on distinct indices.
    own_box(&mut s, "MOD-PE-A", &["PE1", "PE2", "N"]);
    let pe_a = part_copy(&s, "MOD-PE-A");
    let mut item_a =
        serde_json::to_value(&s.query().parts().get(Id::from_uuid(pe_a)).expect("MOD-PE-A").item)
            .expect("json");
    item_a["cp_pattern"][0]["designation"] = json!("PE");
    item_a["cp_pattern"][1]["designation"] = json!("PE");
    common::run_cmd(
        &mut s,
        "part.edit_copy",
        json!({"copy": pe_a.to_string(), "part": item_a}),
    );

    own_box(&mut s, "MOD-PE-B", &["N", "PE1", "PE2"]);
    let pe_b = part_copy(&s, "MOD-PE-B");
    let mut item_b =
        serde_json::to_value(&s.query().parts().get(Id::from_uuid(pe_b)).expect("MOD-PE-B").item)
            .expect("json");
    item_b["cp_pattern"][1]["designation"] = json!("PE");
    item_b["cp_pattern"][2]["designation"] = json!("PE");
    common::run_cmd(
        &mut s,
        "part.edit_copy",
        json!({"copy": pe_b.to_string(), "part": item_b}),
    );

    let cmd = s
        .part_pick_command(&append, &ew_api::PartPick::Held(pe_a))
        .expect("append MOD-PE-A");
    run(&mut s, &cmd);
    let pe_added = s
        .query()
        .devices()
        .get(k)
        .and_then(|d| {
            d.parts
                .iter()
                .find(|u| u.part.copy.as_uuid() == pe_a)
                .and_then(|u| u.added)
        })
        .expect("pe added");
    let pe_fn = s
        .query()
        .idx()
        .functions_of_device(k)
        .find(|f| s.query().functions().get(*f).and_then(|x| x.added) == Some(pe_added))
        .expect("pe fn");
    draw_existing_box(&mut s, 25, pe_fn, 3);
    let lamp2 = lamp(&mut s, 80);
    connect(&mut s, (pe_fn, 0), (lamp2, 0));
    connect(&mut s, (pe_fn, 1), (lamp2, 1));
    let replace_pe = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: AssignMode::Replace {
            from: pe_a,
            added: Some(pe_added),
        },
    };
    let cmd = s
        .part_pick_command(&replace_pe, &ew_api::PartPick::Held(pe_b))
        .expect("replace MOD-PE-A with MOD-PE-B");
    run(&mut s, &cmd);
    let pe_indices: Vec<u16> = {
        let q = s.query();
        let mut idxs: Vec<u16> = q
            .connections()
            .iter()
            .flat_map(|(_, c)| [&c.a, &c.b])
            .filter_map(|e| match e {
                ew_schema::Endpoint::Cp(g, idx) if *g == pe_fn => Some(*idx),
                _ => None,
            })
            .collect();
        idxs.sort_unstable();
        idxs
    };
    assert_eq!(
        pe_indices,
        [1, 2],
        "two PEs on added box land on distinct indices"
    );
}

/// A box given a part without pins (or Type not known yet) whose pins are filled in later in Parts keeps wires on
/// their named pins with no false rename, refuses when a wired pin is missing, and undoes cleanly.
#[test]
fn a_placeholder_box_taking_pins_in_parts_keeps_wires_by_name() {
    let grid = ew_units::Grid::QET_10PX;
    let at = |origin: i64, n: i64| grid.at(origin + n).expect("on the page").0;
    let step = |origin: i64, n: i64| at(origin, n) - at(origin, 0);
    let (mut s, _) = drawn();
    let embed = s.starter_embed("ew.gen.blackbox@qet10").expect("the starter box");
    common::run_cmd(&mut s, "library.embed", json!(embed));
    let symbol = s
        .starter_symbol_copy("ew.gen.blackbox@qet10")
        .expect("the starter box");
    let def = {
        let q = s.query();
        q.fndefs()
            .iter()
            .find(|(_, c)| {
                c.item
                    .meta
                    .key
                    .as_ref()
                    .is_some_and(|k| k.as_str() == "ew.fn.blackbox")
            })
            .map(|(id, _)| id)
            .expect("blackbox def")
    };
    let page = common::first_page(&s).to_string();
    let place_box = |s: &mut Session, col: i64, names: &[&str]| -> (Id<Device>, Id<Function>) {
        let known = devices(s);
        let pins: Vec<_> = (names.iter().enumerate())
            .map(
                |(i, name)| json!({"idx": i, "pos": [step(col, i as i64 + 1), 0], "dir": "up", "name": name}),
            )
            .collect();
        let width = names.len() as i64 + 1;
        let outline = [
            [0, 0],
            [step(col, width), 0],
            [step(col, width), step(50, 4)],
            [0, step(50, 4)],
        ];
        common::run_cmd(
            s,
            "box.black",
            json!({
                "page": page, "symbol": symbol.to_string(), "pos": [at(col, 0), at(50, 0)],
                "box": {"outline": outline, "cps": pins},
                "target": {"new_device": {"letter": "A", "fndef": def.to_string()}},
            }),
        );
        let dev = newest(s, &known);
        let func = functions(s, dev)[0].0;
        (dev, func)
    };
    let box_wire_ends = |s: &Session, f: Id<Function>| -> Vec<String> {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(f);
        let mut out: Vec<String> = q
            .connections()
            .iter()
            .flat_map(|(_, c)| [&c.a, &c.b])
            .filter_map(|e| match e {
                ew_schema::Endpoint::Cp(g, idx) if *g == f => {
                    cps.iter().find(|p| p.idx == *idx).map(|p| p.designation.clone())
                }
                _ => None,
            })
            .collect();
        out.sort();
        out
    };
    let part_copy = |s: &Session, number: &str| -> ew_ids::Uuid {
        s.query()
            .parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("{number} is held"))
    };

    // 1. Drawn box X, Y, Z with wire on Y, assigned own pinless part BOX-0; fill in Z, X, Y in Parts.
    let (a, thing) = place_box(&mut s, 40, &["X", "Y", "Z"]);
    let lamp1 = lamp(&mut s, 70);
    connect(&mut s, (thing, 1), (lamp1, 0));
    own_box(&mut s, "BOX-0", &[]);
    let box0 = part_copy(&s, "BOX-0");
    let target_a = PartTarget::Devices {
        devices: vec![a.as_uuid()],
        mode: AssignMode::Own,
    };
    let cmd = s
        .part_pick_command(&target_a, &ew_api::PartPick::Held(box0))
        .expect("assign BOX-0");
    run(&mut s, &cmd);
    assert_eq!(box_wire_ends(&s, thing), ["Y"]);

    // Missing wired pin (only X): plan refuses naming Y and the wire; model unchanged.
    let mut bad_draft = s.part_draft(box0).expect("draft of BOX-0");
    bad_draft.add_pin(Some("X"));
    let bad_plan = s.part_edit_plan(&bad_draft).expect("plan builds");
    let ew_api::CmdError::Rejected { text, .. } = bad_plan.refused.expect("missing Y refused") else {
        panic!("expected Rejected");
    };
    assert!(
        text.english().contains(":Y") && text.english().contains("wire"),
        "refusal names Y and wire: {}",
        text.english()
    );
    let rev = s.world().rev;
    assert!(s.execute(&bad_plan.command).is_err());
    assert_eq!(s.world().rev, rev, "nothing changed");

    // Fill in Z, X, Y in Parts: no false rename in plan, wire stays on Y, undo/redo restores.
    let mut draft = s.part_draft(box0).expect("draft of BOX-0");
    for pin in ["Z", "X", "Y"] {
        draft.add_pin(Some(pin));
    }
    let plan = s.part_edit_plan(&draft).expect("plan succeeds");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    assert!(plan.pins.is_empty(), "no false rename: {:?}", plan.pins);
    run(&mut s, &plan.command);
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "wire stays on Y");
    s.undo(&ew_api::Origin::Gui).expect("undo Save");
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "undo keeps wire on Y");
    s.redo(&ew_api::Origin::Gui).expect("redo Save");
    assert_eq!(box_wire_ends(&s, thing), ["Y"], "redo keeps wire on Y");

    // 2. Type not known yet (`part.placeholder`), then fill in maker, number and pins Y, X, W in Parts (unwired Z
    // leaves, W is drawn, wire stays on Y).
    let (b, thing_b) = place_box(&mut s, 10, &["X", "Y", "Z"]);
    let lamp2 = lamp(&mut s, 80);
    connect(&mut s, (thing_b, 1), (lamp2, 0));
    run(
        &mut s,
        &AnyCommand {
            name: "part.placeholder".into(),
            params: json!({
                "devices": [b.to_string()],
                "description": "Control box TBD",
                "mode": "replace_all",
            }),
        },
    );
    let ph_copy = s
        .query()
        .devices()
        .get(b)
        .and_then(|d| d.own_part().map(|u| u.part.copy.as_uuid()))
        .expect("placeholder copy");
    let mut ph_draft = s.part_draft(ph_copy).expect("draft of placeholder");
    for (f, v) in [("manufacturer", "Example"), ("part_number", "BOX-FILLED")] {
        s.set_draft_field(&mut ph_draft, f, v).expect(f);
    }
    for pin in ["Y", "X", "W"] {
        ph_draft.add_pin(Some(pin));
    }
    let ph_plan = s.part_edit_plan(&ph_draft).expect("placeholder plan");
    assert!(ph_plan.refused.is_none(), "{:?}", ph_plan.refused);
    assert!(ph_plan.pins.is_empty(), "no false rename: {:?}", ph_plan.pins);
    run(&mut s, &ph_plan.command);
    assert_eq!(
        box_wire_ends(&s, thing_b),
        ["Y"],
        "placeholder box wire stays on Y"
    );
    let mut drawn_b: Vec<String> = {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(thing_b);
        q.reps()
            .iter()
            .filter(|(_, r)| r.functions.contains(&thing_b))
            .flat_map(|(_, r)| r.box_.iter().flat_map(|bx| bx.cps.iter()))
            .filter_map(|c| cps.iter().find(|p| p.idx == c.idx).map(|p| p.designation.clone()))
            .collect()
    };
    drawn_b.sort();
    assert_eq!(drawn_b, ["W", "X", "Y"], "unwired Z left and W is drawn");
    s.undo(&ew_api::Origin::Gui).expect("undo placeholder Save");
    assert_eq!(
        box_wire_ends(&s, thing_b),
        ["Y"],
        "undo restores placeholder wire on Y"
    );
}

/// An element that keeps the drawing it came with can show numbers the lists do not print: Check project says so as long
/// as it is so, and of no other device.
#[test]
fn check_project_names_an_imported_drawing_whose_numbers_are_not_the_parts() {
    const RULE: &str = "EW-IMP-124";
    let relay = |s: &mut Session, number: &str, pins: &[&str]| own_part(s, number, &[COIL, (CO, pins)]);
    let mut s = imported("drawn-numbers", &change_over());
    let k = tagged(&s, "-K1");
    relay(&mut s, "K-CO", &["9", "1", "5"]);
    relay(&mut s, "K-11", &["11", "12", "14"]);
    assert_eq!(found(&s, RULE).len(), 0, "without a part it prints its own");
    choose(&mut s, k, "K-CO");
    let said: Vec<String> = found(&s, RULE).iter().map(|f| f.message().to_string()).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    for word in ["-K1", "11, 12 and 14", "9, 1 and 5", "Change symbol…"] {
        assert!(said[0].contains(word), "{word}: {said:?}");
    }
    let project = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let named = project.findings.iter().filter(|f| f.rule == RULE).count();
    assert_eq!(named, 1, "Check project says it");
    // The way out it names: a symbol of the program prints the part's pins, the wires on them.
    let contact = functions(&s, k)
        .into_iter()
        .find(|f| f.1[0] == "9")
        .expect("the contact")
        .0;
    let at = wires(&s);
    if let Some(embed) = s.starter_embed("ew.iec.contact-co@qet10") {
        common::run_cmd(&mut s, "library.embed", json!(embed));
    }
    let symbol = s
        .starter_symbol_copy("ew.iec.contact-co@qet10")
        .expect("a symbol");
    let exchange = json!({"rep": rep(&s, contact), "symbol": symbol.to_string()});
    common::run_cmd(&mut s, "rep.exchange_symbol", exchange);
    assert_eq!(found(&s, RULE).len(), 0, "drawn as its part");
    assert_eq!(wires(&s), at);
    s.undo(&ew_api::Origin::Gui).expect("undone");
    choose(&mut s, k, "K-11");
    assert_eq!(found(&s, RULE).len(), 0, "drawing and part agree");

    // Drawn here, the page prints the part's.
    let (mut s, k) = drawn();
    let onto = json!({"join_device": {"device": k.to_string(), "role": "aux"}});
    place(&mut s, "ew.iec.contact-co@qet10", 30, &onto);
    relay(&mut s, "K-CO", &["9", "1", "5"]);
    choose(&mut s, k, "K-CO");
    assert_eq!(found(&s, RULE).len(), 0);
}

/// A name an older project holds says not who gave it: it stays, as a person's.
#[test]
fn a_name_without_the_mark_is_a_persons() {
    let (mut s, k) = relay_here(2, true);
    let second = functions(&s, k)[2].0;
    let cmd = AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": "function", "targets": [second.to_string()], "path": "cp_overrides",
            "value": [{"idx": 0, "designation": "23"}, {"idx": 1, "designation": "24"}]}),
    };
    run(&mut s, &cmd);
    own_relay(&mut s, "K-13-43", &[(NO, ["13", "14"]), (NO, ["43", "44"])]);
    assert_eq!(stands(&s, k, "K-13-43"), Ok(()));
    choose(&mut s, k, "K-13-43");
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["23", "24"], &["A1", "A2"]])
    );
}
