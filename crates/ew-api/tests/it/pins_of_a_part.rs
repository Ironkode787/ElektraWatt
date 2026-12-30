// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pin of a part a point of a device is (doc 07 §3.3.1), the way a person meets it: a device drawn here or
//! imported from QElectroTech, its wires on it, and then the part he chooses for it. Each part is his own unless a test
//! says otherwise.

use crate::common;
use crate::joined_contacts::{CONTACT, doubled, drawn, join, place};
use crate::qet_bound::{def, diagram, placed, wire};
use crate::qet_elements::{
    add_pieces, choose, drawn_pins, found, functions, imported, kind, offer, own_box, own_part, own_relay,
    run, strs, tagged, wires,
};

use ew_api::output::NavKind;
use ew_api::{AnyCommand, AssignMode, PartTarget, Session};
use ew_derive::{CpRef, WireRecordSet};
use ew_ids::Id;
use ew_schema::{Connection, Device, Function, NumberSpec, WireOverrides};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) const NO: &str = "ew.fn.contact-no";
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
pub(crate) fn lamp(s: &mut Session, col: i64) -> Id<Function> {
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
    s.part_edit_plan(&d).expect("Save").command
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
            format!("-K1 is drawn with {drawn}, but the lists show the pins of its part: {printed}.")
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
    for one in [["13", "14"], ["11", "14"]] {
        // The contact the relay has no piece for keeps the pins it printed.
        let free = ["23", "24"];
        for wired in [false, true] {
            let (mut s, k) = relay_here(2, wired);
            own_relay(&mut s, "K-1NO", &[(NO, one)]);
            // Wired, the contact the part has no free one for greys it; a command gives it all the same.
            assert_eq!(stands(&s, k, "K-1NO").is_ok(), !wired, "{one:?}, wired: {wired}");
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
        let says = format!("{tag} keeps the pin names you entered: 33 and 34, where K-2NO has 43 and 44");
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

/// Replacing a part on a contact whose pin names a person typed says that those names stay, once, in What follows and
/// in the step's notices.
#[test]
fn a_typed_pin_name_is_reported_when_replacing_a_part() {
    let (mut s, k) = relay_here(2, false);
    own_relay(&mut s, "K-OLD", &[(NO, ["13", "14"]), (NO, ["23", "24"])]);
    own_relay(&mut s, "K-NEW", &[(NO, ["13", "14"]), (NO, ["43", "44"])]);
    choose(&mut s, k, "K-OLD");
    let second = (functions(&s, k).into_iter())
        .find(|f| f.2 && f.1 == ["23", "24"])
        .expect("the drawn 23-24")
        .0;
    type_names(&mut s, second, &["33", "34"]);
    let tag = s.device_tag(k.as_uuid()).expect("a tag");
    let says = format!("{tag} keeps the pin names you entered: 33 and 34, where K-NEW has 43 and 44");
    let planned = follows(&s, k, "K-NEW");
    assert_eq!(planned.iter().filter(|t| **t == says).count(), 1, "{planned:?}");
    let cmd = pick(&s, &[k], AssignMode::Own, "K-NEW");
    let notices = said_by(&mut s, &cmd);
    assert_eq!(notices.iter().filter(|t| **t == says).count(), 1, "{notices:?}");
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["33", "34"], &["A1", "A2"]])
    );
    type_names(&mut s, second, &["", ""]);
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["43", "44"], &["A1", "A2"]])
    );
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
/// replaced with no wire on it, it prints the new block's. A part for the contactor itself is judged by the contactor's own pins, not by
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
    s.undo(&ew_api::Origin::Gui).expect("no wire on the block");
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

/// `n` steps of the grid from column or row `origin`, where a box stands.
fn at(origin: i64, n: i64) -> i64 {
    ew_units::Grid::QET_10PX.at(origin + n).expect("on the page").0
}

/// A box drawn at column `col` for `target` (of `box.black`), a pin per entry of `names` in index order; `None`: the
/// part names it.
fn draw_box(s: &mut Session, col: i64, names: &[Option<&str>], target: Value) {
    if let Some(embed) = s.starter_embed("ew.gen.blackbox@qet10") {
        common::run_cmd(s, "library.embed", json!(embed));
    }
    let symbol = (s.starter_symbol_copy("ew.gen.blackbox@qet10")).expect("the starter box");
    let page = common::first_page(s).to_string();
    let step = |origin: i64, n: i64| at(origin, n) - at(origin, 0);
    let pins: Vec<Value> = (names.iter().enumerate())
        .map(|(i, name)| {
            let mut pin = json!({"idx": i, "pos": [step(col, i as i64 + 1), 0], "dir": "up"});
            if let Some(name) = name {
                pin["name"] = json!(name);
            }
            pin
        })
        .collect();
    let (w, h) = (step(col, names.len() as i64 + 1), step(50, 4));
    let draw = json!({
        "page": page, "symbol": symbol.to_string(), "pos": [at(col, 0), at(50, 0)],
        "box": {"outline": [[0, 0], [w, 0], [w, h], [0, h]], "cps": pins},
        "target": target,
    });
    common::run_cmd(s, "box.black", draw);
}

/// A device of its own drawn as a box at column `col` with the pins `names`; the device and its function.
fn own_drawn_box(s: &mut Session, col: i64, names: &[&str]) -> (Id<Device>, Id<Function>) {
    if let Some(embed) = s.starter_embed("ew.gen.blackbox@qet10") {
        common::run_cmd(s, "library.embed", json!(embed));
    }
    let def = {
        let q = s.query();
        let is_box = |c: &ew_schema::LibCopy<ew_schema::FnDef>| {
            (c.item.meta.key.as_ref()).is_some_and(|k| k.as_str() == "ew.fn.blackbox")
        };
        let found = q.fndefs().iter().find(|(_, c)| is_box(c)).map(|(id, _)| id);
        found.expect("its function").to_string()
    };
    let known = devices(s);
    let names: Vec<Option<&str>> = names.iter().copied().map(Some).collect();
    draw_box(
        s,
        col,
        &names,
        json!({"new_device": {"letter": "A", "fndef": def}}),
    );
    let dev = newest(s, &known);
    let func = functions(s, dev)[0].0;
    (dev, func)
}

/// [`own_drawn_box`] with the pins X, Y, Z, a wire on Y.
fn box_wired_at_y(s: &mut Session) -> (Id<Device>, Id<Function>) {
    let (a, thing) = own_drawn_box(s, 50, &["X", "Y", "Z"]);
    let to = lamp(s, 70);
    connect(s, (thing, 1), (to, 0));
    (a, thing)
}

/// The names of the pins the boxes of `f` draw, sorted.
fn on_page(s: &Session, f: Id<Function>) -> Vec<String> {
    let q = s.query();
    let cps = q.get::<ew_derive::FunctionCps>(f);
    let mut out: Vec<String> = (q.reps().iter())
        .filter(|(_, r)| r.functions.contains(&f))
        .flat_map(|(_, r)| r.box_.iter().flat_map(|b| b.cps.iter()))
        .filter_map(|c| cps.iter().find(|p| p.idx == c.idx).map(|p| p.designation.clone()))
        .collect();
    out.sort();
    out
}

/// The index of `f`'s pin at each wire end there, sorted.
fn wired_indices(s: &Session, f: Id<Function>) -> Vec<u16> {
    let q = s.query();
    let mut out: Vec<u16> = (q.connections().iter())
        .flat_map(|(_, c)| [&c.a, &c.b])
        .filter_map(|e| match e {
            ew_schema::Endpoint::Cp(g, idx) if *g == f => Some(*idx),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out
}

/// The name of `f`'s pin at each wire end there, sorted.
fn wired_pins(s: &Session, f: Id<Function>) -> Vec<String> {
    let q = s.query();
    let cps = q.get::<ew_derive::FunctionCps>(f);
    let name = |idx: u16| cps.iter().find(|p| p.idx == idx).map(|p| p.designation.clone());
    let mut out: Vec<String> = wired_indices(s, f).into_iter().filter_map(name).collect();
    out.sort();
    out
}

pub(crate) fn part_copy(s: &Session, number: &str) -> ew_ids::Uuid {
    (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("{number} is held"))
}

/// Names the pins `at` (their places in the part) of `number` PE, which Parts does not take twice.
fn call_pe(s: &mut Session, number: &str, at: [usize; 2]) {
    let copy = part_copy(s, number);
    let mut item = serde_json::to_value(&s.query().parts().get(Id::from_uuid(copy)).expect("held").item)
        .expect("a part as JSON");
    for i in at {
        item["cp_pattern"][i]["designation"] = json!("PE");
    }
    let edit = json!({"copy": copy.to_string(), "part": item});
    common::run_cmd(s, "part.edit_copy", edit);
}

/// The parts of `devices` become the part `number` (`mode`).
pub(crate) fn pick(s: &Session, devices: &[Id<Device>], mode: AssignMode, number: &str) -> AnyCommand {
    let target = PartTarget::Devices {
        devices: devices.iter().map(|d| d.as_uuid()).collect(),
        mode,
    };
    s.part_pick_command(&target, &ew_api::PartPick::Held(part_copy(s, number)))
        .expect("a command")
}

/// `cmd` is refused as the part `number` lacks the wired pin `pin`, in both languages, and changes nothing.
fn refused_for_pin(s: &mut Session, cmd: &AnyCommand, number: &str, pin: &str) {
    let rev = s.world().rev;
    let refused = match s.execute(cmd) {
        // A command that asks for its preview first is refused there.
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(cmd).err(),
        done => done.err(),
    };
    let e = refused.expect("a wired pin is missing");
    let ew_api::CmdError::Rejected { text, .. } = e else {
        panic!("expected Rejected, got {e:?}");
    };
    assert_eq!(text.key(), "refusal-assign-pin-wired");
    for (language, lacks, way_out) in [
        (
            "en-GB",
            format!("{number} has no pin {pin}"),
            "Choose a part that has this pin, or remove the connection first",
        ),
        (
            "nl-NL",
            format!("{number} heeft geen aansluiting {pin}"),
            "Kies een artikel met deze aansluiting, of verwijder eerst de verbinding",
        ),
    ] {
        let said = ew_api::catalogue().text_or_english(&text, language);
        assert!(said.contains(&lacks) && said.contains(way_out), "{said}");
    }
    assert_eq!(s.world().rev, rev, "nothing changed");
}

pub(crate) fn command(name: &str, params: Value) -> AnyCommand {
    AnyCommand {
        name: name.into(),
        params,
    }
}

/// A box drawn here has the pins he gave it, and a part's go by their names (doc 07 §3.3.1 rule 4), for its first part
/// and for the next: an unwired pin the part lacks leaves the box, a new one is drawn. Undo and redo.
#[test]
fn a_drawn_box_takes_the_pins_of_its_part_by_name() {
    let (mut s, _) = drawn();
    let (a, thing) = own_drawn_box(&mut s, 50, &["X", "Y", "Z", "Q"]);
    let to = lamp(&mut s, 70);
    connect(&mut s, (thing, 1), (to, 0));
    own_box(&mut s, "BOX-ZXY", &["Z", "X", "Y"]);
    own_box(&mut s, "BOX-YWX", &["Y", "W", "X"]);
    for (number, pins) in [("BOX-ZXY", ["X", "Y", "Z"]), ("BOX-YWX", ["W", "X", "Y"])] {
        assert_eq!(stands(&s, a, number), Ok(()));
        choose(&mut s, a, number);
        assert_eq!(wired_pins(&s, thing), ["Y"], "{number}");
        assert_eq!(on_page(&s, thing), pins, "{number}");
    }
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(wired_pins(&s, thing), ["Y"]);
}

/// A part that lacks a wired pin is greyed, and refused with the pin; for several devices the part dialog shows the
/// refusal of the one it does not fit, and none changes.
#[test]
fn a_part_without_a_wired_pin_of_a_drawn_box_is_refused() {
    let (mut s, _) = drawn();
    let (a, _) = box_wired_at_y(&mut s);
    own_box(&mut s, "BOX-XYZ", &["X", "Y", "Z"]);
    own_box(&mut s, "BOX-WX", &["W", "X"]);
    choose(&mut s, a, "BOX-XYZ");
    assert!(stands(&s, a, "BOX-WX").is_err(), "greyed");
    let one = pick(&s, &[a], AssignMode::Own, "BOX-WX");
    refused_for_pin(&mut s, &one, "BOX-WX", "Y");

    let (b, other) = own_drawn_box(&mut s, 20, &["X", "W"]);
    let to = lamp(&mut s, 80);
    connect(&mut s, (other, 0), (to, 0));
    let both = PartTarget::Devices {
        devices: vec![b.as_uuid(), a.as_uuid()],
        mode: AssignMode::Own,
    };
    let part = ew_api::PartPick::Held(part_copy(&s, "BOX-WX"));
    let said = s.replace_refusal(&both, &part, false, &Default::default());
    assert_eq!(said.expect("shown").key(), "refusal-assign-pin-wired");
    let two = pick(&s, &[b, a], AssignMode::Own, "BOX-WX");
    refused_for_pin(&mut s, &two, "BOX-WX", "Y");
}

/// The ways round the part dialog: `fields.set` of `parts`, and Remove part or Type not known yet and then another
/// part, the pins' names staying on the box between them.
#[test]
fn a_drawn_box_keeps_its_wire_by_name_while_its_part_is_gone() {
    let (mut s, _) = drawn();
    let (a, thing) = box_wired_at_y(&mut s);
    own_box(&mut s, "BOX-XYZ", &["X", "Y", "Z"]);
    own_box(&mut s, "BOX-YZX", &["Y", "Z", "X"]);
    choose(&mut s, a, "BOX-XYZ");
    let parts = |value: Value| {
        command(
            "fields.set",
            json!({"kind": "device", "targets": [a.to_string()], "path": "parts", "value": value}),
        )
    };
    let yzx = part_copy(&s, "BOX-YZX").to_string();
    run(
        &mut s,
        &parts(json!([{"part": {"copy": yzx.clone()}, "qty": "1"}])),
    );
    assert_eq!(wired_pins(&s, thing), ["Y"], "fields.set");

    run(&mut s, &parts(json!([])));
    assert_eq!(wired_pins(&s, thing), ["Y"], "Remove part");
    choose(&mut s, a, "BOX-XYZ");
    assert_eq!(wired_pins(&s, thing), ["Y"], "the part after it");

    let unknown = json!({"devices": [a.to_string()], "description": "Stand-in box", "mode": "replace_all"});
    run(&mut s, &command("part.placeholder", unknown));
    assert_eq!(wired_pins(&s, thing), ["Y"], "Type not known yet");
    choose(&mut s, a, "BOX-YZX");
    assert_eq!(wired_pins(&s, thing), ["Y"], "the part after it");
}

/// Of repeated names the first pairs with the first and the second with the second; a wired third is refused.
#[test]
fn repeated_pin_names_of_a_drawn_box_pair_in_order() {
    let (mut s, _) = drawn();
    let (c, thing) = own_drawn_box(&mut s, 35, &["PE", "PE", "PE"]);
    let to = lamp(&mut s, 85);
    connect(&mut s, (thing, 0), (to, 0));
    connect(&mut s, (thing, 1), (to, 1));
    own_box(&mut s, "BOX-PE2", &["L", "PE1", "PE2"]);
    call_pe(&mut s, "BOX-PE2", [1, 2]);
    assert_eq!(stands(&s, c, "BOX-PE2"), Ok(()));
    choose(&mut s, c, "BOX-PE2");
    assert_eq!(wired_indices(&s, thing), [1, 2]);

    let (d, thing) = own_drawn_box(&mut s, 5, &["PE", "PE", "PE"]);
    let to = lamp(&mut s, 90);
    for (pin, end) in [(0, 0), (1, 1), (2, 0)] {
        connect(&mut s, (thing, pin), (to, end));
    }
    assert!(stands(&s, d, "BOX-PE2").is_err(), "greyed");
    let third = pick(&s, &[d], AssignMode::Own, "BOX-PE2");
    refused_for_pin(&mut s, &third, "BOX-PE2", "PE");
}

/// A device drawn by a symbol keeps its wire at the same point under a part of the same definition, and the step says
/// that the point prints another number.
#[test]
fn a_drawn_contact_keeps_its_point_and_the_step_says_its_new_number() {
    let (mut s, k) = drawn();
    join(&mut s, k, 30);
    let contact = functions(&s, k)[1].0;
    let to = lamp(&mut s, 95);
    connect(&mut s, (contact, 1), (to, 0));
    own_relay(&mut s, "K-1314", &[(NO, ["13", "14"])]);
    own_relay(&mut s, "K-1413", &[(NO, ["14", "13"])]);
    choose(&mut s, k, "K-1314");
    let cmd = pick(&s, &[k], AssignMode::Own, "K-1413");
    let done = s.execute(&cmd).expect("the symbol keeps its point");
    let said: Vec<String> = (done.outcome.notices.iter()).map(ew_api::Text::english).collect();
    assert!(said.iter().any(|n| n.contains("14 is now 13")), "{said:?}");
    assert_eq!(wired_indices(&s, contact), [1]);
    assert_eq!(wired_pins(&s, contact), ["13"]);
}

/// The part `number` added to `k`, its box drawn at column `col` with `pins` pins: the added part's number and its
/// function.
fn added_box(s: &mut Session, k: Id<Device>, number: &str, col: i64, pins: usize) -> (u16, Id<Function>) {
    let cmd = pick(s, &[k], AssignMode::Append, number);
    run(s, &cmd);
    let copy = part_copy(s, number);
    let (added, f) = {
        let q = s.query();
        let dev = q.devices().get(k).expect("the device");
        let of = |u: &&ew_schema::PartUse| u.part.copy.as_uuid() == copy;
        let added = dev
            .parts
            .iter()
            .find(of)
            .and_then(|u| u.added)
            .expect("an added part");
        let its = |f: &Id<Function>| q.functions().get(*f).and_then(|x| x.added) == Some(added);
        let f = q.idx().functions_of_device(k).find(its).expect("its function");
        (added, f)
    };
    draw_box(
        s,
        col,
        &vec![None; pins],
        json!({"existing_function": {"function": f.to_string()}}),
    );
    (added, f)
}

/// An added part drawn as a box goes by the names of its pins as the device's own does: another order, a wired pin
/// gone, Type not known yet and the part after it; undo and redo.
#[test]
fn an_added_part_drawn_as_a_box_takes_its_replacement_pins_by_name() {
    let (mut s, k) = drawn();
    own_box(&mut s, "MOD-A", &["1", "2", "3"]);
    own_box(&mut s, "MOD-B", &["3", "1", "2"]);
    own_box(&mut s, "MOD-C", &["3", "1"]);
    let (n, f) = added_box(&mut s, k, "MOD-A", 45, 3);
    let to = lamp(&mut s, 70);
    connect(&mut s, (f, 1), (to, 0));
    let instead_of = |from: ew_ids::Uuid| AssignMode::Replace { from, added: Some(n) };

    let cmd = pick(&s, &[k], instead_of(part_copy(&s, "MOD-A")), "MOD-B");
    run(&mut s, &cmd);
    assert_eq!(wired_pins(&s, f), ["2"]);
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(wired_pins(&s, f), ["2"]);
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(wired_pins(&s, f), ["2"]);

    let mod_b = part_copy(&s, "MOD-B");
    let cmd = pick(&s, &[k], instead_of(mod_b), "MOD-C");
    refused_for_pin(&mut s, &cmd, "MOD-C", "2");

    let unknown = json!({
        "devices": [k.to_string()], "description": "Stand-in module",
        "mode": "replace", "from": mod_b.to_string(), "added": n,
    });
    run(&mut s, &command("part.placeholder", unknown));
    assert_eq!(wired_pins(&s, f), ["2"], "Type not known yet");
    let stand_in = {
        let q = s.query();
        let dev = q.devices().get(k).expect("the device");
        let its = dev
            .parts
            .iter()
            .find(|u| u.added == Some(n))
            .expect("the stand-in");
        its.part.copy.as_uuid()
    };
    let cmd = pick(&s, &[k], instead_of(stand_in), "MOD-A");
    run(&mut s, &cmd);
    assert_eq!(wired_pins(&s, f), ["2"], "the part after it");
}

/// Two pins PE of an added part drawn as a box stay two pins.
#[test]
fn repeated_pin_names_of_an_added_box_pair_in_order() {
    let (mut s, k) = drawn();
    own_box(&mut s, "MOD-PE-A", &["PE1", "PE2", "N"]);
    call_pe(&mut s, "MOD-PE-A", [0, 1]);
    own_box(&mut s, "MOD-PE-B", &["N", "PE1", "PE2"]);
    call_pe(&mut s, "MOD-PE-B", [1, 2]);
    let (n, f) = added_box(&mut s, k, "MOD-PE-A", 25, 3);
    let to = lamp(&mut s, 80);
    connect(&mut s, (f, 0), (to, 0));
    connect(&mut s, (f, 1), (to, 1));
    let mode = AssignMode::Replace {
        from: part_copy(&s, "MOD-PE-A"),
        added: Some(n),
    };
    let cmd = pick(&s, &[k], mode, "MOD-PE-B");
    run(&mut s, &cmd);
    assert_eq!(wired_indices(&s, f), [1, 2]);
}

/// A PLC card drawn as a box, replaced in the station view (`plc.set_module_part`) by one of its pins in another order:
/// its wires and its channels stay on the pins of their names; one without a wired pin is refused.
#[test]
fn a_drawn_card_keeps_its_wires_and_channels_by_name() {
    let (mut s, _) = drawn();
    // The first card brings the part into the project.
    crate::plc_window::place(&mut s, "EW-GEN-DI-1", 1);
    let di = part_copy(&s, "EW-GEN-DI-1");
    let known = devices(&s);
    let target = json!({"from_part": {"part": di.to_string(), "template": 0, "letter": "A"}});
    draw_box(&mut s, 45, &[None; 9], target);
    let card = newest(&s, &known);
    let f = functions(&s, card)[0].0;
    let to = lamp(&mut s, 70);
    connect(&mut s, (f, 2), (to, 0));
    connect(&mut s, (f, 8), (to, 1));
    assert_eq!(wired_pins(&s, f), ["3", "M"]);
    let channels = |s: &Session| -> Vec<(u16, u16)> {
        let q = s.query();
        let cps = q.get::<ew_derive::FunctionCps>(f);
        let mut out: Vec<(u16, u16)> = (q.table::<ew_schema::Channel>().iter())
            .filter(|(_, c)| c.module == card)
            .filter_map(|(_, c)| match &c.binding {
                Some(ew_schema::Endpoint::Cp(g, idx)) if *g == f => {
                    let pin = cps.iter().find(|p| p.idx == *idx)?;
                    Some((c.number, pin.designation.parse().ok()?))
                }
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out
    };
    let bound: Vec<(u16, u16)> = (0..8).map(|n| (n, n + 1)).collect();
    assert_eq!(channels(&s), bound);

    let mut replace = |number: &str, pins: &[&str]| {
        let held = s.part_draft(di).expect("a draft");
        let mut sheet = s.new_part_draft_copying(&held).expect("one like it");
        let old: Vec<u16> = sheet.pins.iter().map(|p| p.idx).collect();
        for pin in old {
            sheet.remove_pin(pin);
        }
        for pin in pins {
            sheet.add_pin(Some(pin));
        }
        s.set_draft_field(&mut sheet, "part_number", number)
            .expect("a number");
        let made = s.new_part_command(&sheet).expect("a part");
        run(&mut s, &made.command);
        let copy = part_copy(&s, number).to_string();
        let params = json!({"module": card.to_string(), "parts": [{"part": {"copy": copy}, "qty": "1"}]});
        command("plc.set_module_part", params)
    };
    let without_m = replace("CARD-NO-M", &["1", "2", "3", "4", "5", "6", "7", "8"]);
    let turned = replace("CARD-TURNED", &["M", "8", "7", "6", "5", "4", "3", "2", "1"]);
    refused_for_pin(&mut s, &without_m, "CARD-NO-M", "M");
    run(&mut s, &turned);
    assert_eq!(wired_pins(&s, f), ["3", "M"]);
    assert_eq!(wired_indices(&s, f), [0, 6]);
    assert_eq!(channels(&s), bound);
}

/// A part without pins gets them in Parts under a drawn box: the wire stays on the pin of its name and no pin is said
/// to be renamed; without that pin the Save is refused. Undo and redo.
#[test]
fn a_part_that_gets_its_pins_later_keeps_the_wires_of_a_drawn_box() {
    let (mut s, _) = drawn();
    let (a, thing) = box_wired_at_y(&mut s);
    own_box(&mut s, "BOX-0", &[]);
    let cmd = pick(&s, &[a], AssignMode::Own, "BOX-0");
    run(&mut s, &cmd);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    let with = |s: &Session, pins: &[&str]| {
        let mut sheet = s.part_draft(part_copy(s, "BOX-0")).expect("a draft");
        for pin in pins {
            sheet.add_pin(Some(pin));
        }
        s.part_edit_plan(&sheet).expect("a plan")
    };

    let plan = with(&s, &["X"]);
    let Some(ew_api::CmdError::Rejected { text, .. }) = plan.refused else {
        panic!("Y is wired: {:?}", plan.refused);
    };
    let said = text.english();
    assert!(said.contains(":Y: wire"), "{said}");
    let rev = s.world().rev;
    assert!(s.execute(&plan.command).is_err());
    assert_eq!(s.world().rev, rev, "nothing changed");

    let plan = with(&s, &["Z", "X", "Y"]);
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    assert!(plan.pins.is_empty(), "no pin is renamed: {:?}", plan.pins);
    run(&mut s, &plan.command);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(wired_pins(&s, thing), ["Y"]);
}

/// Type not known yet, and the maker, the number and the pins filled in later in Parts: the wire stays on its pin, an
/// unwired pin the part lacks leaves the box and a new one is drawn.
#[test]
fn a_stand_in_filled_in_later_keeps_the_wires_of_a_drawn_box() {
    let (mut s, _) = drawn();
    let (b, thing) = box_wired_at_y(&mut s);
    // A part of the maker, so that the project knows him.
    own_box(&mut s, "BOX-ANY", &["1"]);
    let unknown = json!({"devices": [b.to_string()], "description": "Control box", "mode": "replace_all"});
    run(&mut s, &command("part.placeholder", unknown));
    let stand_in = {
        let q = s.query();
        let dev = q.devices().get(b).expect("the device");
        dev.own_part().expect("the stand-in").part.copy.as_uuid()
    };
    let mut sheet = s.part_draft(stand_in).expect("a draft");
    for (field, value) in [("manufacturer", "Example"), ("part_number", "BOX-FILLED")] {
        s.set_draft_field(&mut sheet, field, value).expect(field);
    }
    for pin in ["Y", "X", "W"] {
        sheet.add_pin(Some(pin));
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    assert!(plan.pins.is_empty(), "no pin is renamed: {:?}", plan.pins);
    run(&mut s, &plan.command);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    assert_eq!(on_page(&s, thing), ["W", "X", "Y"]);
}

/// The names stored on the box's own connection points (`BoxCp.name`) in `idx` order.
fn box_cp_names(s: &Session, f: Id<Function>) -> Vec<Option<String>> {
    let q = s.query();
    let mut out: Vec<(u16, Option<String>)> = (q.reps().iter())
        .filter(|(_, r)| r.functions.contains(&f))
        .flat_map(|(_, r)| r.box_.iter().flat_map(|b| b.cps.iter()))
        .map(|c| (c.idx, c.name.as_ref().map(|n| n.as_str().to_owned())))
        .collect();
    out.sort_by_key(|(idx, _)| *idx);
    out.into_iter().map(|(_, name)| name).collect()
}

/// Type not known yet, and only maker and part number filled in later in Parts (no pins) on a wired box:
/// every drawn pin and its `BoxCp.name` survive, the wire stays on Y, and Save asks no question about pins.
#[test]
fn a_stand_in_filled_in_without_pins_keeps_the_pins_of_a_wired_box() {
    let (mut s, _) = drawn();
    let (b, thing) = box_wired_at_y(&mut s);
    own_box(&mut s, "BOX-ANY", &["1"]);
    let unknown = json!({"devices": [b.to_string()], "description": "Control box", "mode": "replace_all"});
    run(&mut s, &command("part.placeholder", unknown));
    let stand_in = {
        let q = s.query();
        q.devices()
            .get(b)
            .expect("the device")
            .own_part()
            .expect("the stand-in")
            .part
            .copy
            .as_uuid()
    };
    let mut sheet = s.part_draft(stand_in).expect("a draft");
    for (field, value) in [("manufacturer", "Example"), ("part_number", "NOW-KNOWN")] {
        s.set_draft_field(&mut sheet, field, value).expect(field);
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    let preview = s.preview(&plan.command).expect("preview");
    s.commit(preview).expect("commit");
    let want = [Some("X".to_owned()), Some("Y".to_owned()), Some("Z".to_owned())];
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    assert_eq!(box_cp_names(&s, thing), want);
    assert!(plan.boxes.is_empty(), "box unchanged: {:?}", plan.boxes);
    assert!(plan.pins.is_empty(), "no pin renamed: {:?}", plan.pins);
    assert!(!plan.asks_first(), "nothing drawn or connected changes");
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    assert_eq!(box_cp_names(&s, thing), want);
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    assert_eq!(box_cp_names(&s, thing), want);

    // Because `BoxCp.name` survived, adding pins later still pairs the wire on Y by name and clears `BoxCp.name`.
    let mut sheet = s.part_draft(stand_in).expect("a draft");
    for pin in ["Z", "X", "Y"] {
        sheet.add_pin(Some(pin));
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    let preview = s.preview(&plan.command).expect("preview");
    s.commit(preview).expect("commit");
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(wired_pins(&s, thing), ["Y"]);
    assert_eq!(box_cp_names(&s, thing), [None, None, None]);
}

/// Type not known yet, and only maker and part number filled in later in Parts (no pins) on an unwired box:
/// every drawn pin and its `BoxCp.name` survive, and Save asks no question about pins.
#[test]
fn a_stand_in_filled_in_without_pins_keeps_the_pins_of_an_unwired_box() {
    let (mut s, _) = drawn();
    let (b, thing) = own_drawn_box(&mut s, 50, &["X", "Y", "Z"]);
    own_box(&mut s, "BOX-ANY", &["1"]);
    let unknown = json!({"devices": [b.to_string()], "description": "Control box", "mode": "replace_all"});
    run(&mut s, &command("part.placeholder", unknown));
    let stand_in = {
        let q = s.query();
        q.devices()
            .get(b)
            .expect("the device")
            .own_part()
            .expect("the stand-in")
            .part
            .copy
            .as_uuid()
    };
    let mut sheet = s.part_draft(stand_in).expect("a draft");
    for (field, value) in [("manufacturer", "Example"), ("part_number", "NOW-KNOWN")] {
        s.set_draft_field(&mut sheet, field, value).expect(field);
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    let preview = s.preview(&plan.command).expect("preview");
    s.commit(preview).expect("commit");
    let want = [Some("X".to_owned()), Some("Y".to_owned()), Some("Z".to_owned())];
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(box_cp_names(&s, thing), want);
    assert!(plan.boxes.is_empty(), "box unchanged: {:?}", plan.boxes);
    assert!(!plan.asks_first(), "nothing drawn or connected changes");
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(box_cp_names(&s, thing), want);
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(on_page(&s, thing), ["X", "Y", "Z"]);
    assert_eq!(box_cp_names(&s, thing), want);
}

/// Saving an own part without pins in Parts leaves every drawn pin and its `BoxCp.name` on both wired and unwired
/// boxes.
#[test]
fn an_own_part_without_pins_saved_keeps_the_pins_of_a_drawn_box() {
    let (mut s, _) = drawn();
    let (wired_dev, wired_fn) = box_wired_at_y(&mut s);
    let (free_dev, free_fn) = own_drawn_box(&mut s, 20, &["X", "Y", "Z"]);
    own_box(&mut s, "BOX-0", &[]);
    let assign = pick(&s, &[wired_dev, free_dev], AssignMode::Own, "BOX-0");
    run(&mut s, &assign);
    let want = [Some("X".to_owned()), Some("Y".to_owned()), Some("Z".to_owned())];
    let check = |s: &Session, label: &str| {
        assert_eq!(on_page(s, wired_fn), ["X", "Y", "Z"], "{label} wired on_page");
        assert_eq!(wired_pins(s, wired_fn), ["Y"], "{label} wired wire");
        assert_eq!(box_cp_names(s, wired_fn), want, "{label} wired names");
        assert_eq!(on_page(s, free_fn), ["X", "Y", "Z"], "{label} unwired on_page");
        assert_eq!(box_cp_names(s, free_fn), want, "{label} unwired names");
    };
    check(&s, "assigned");

    let mut sheet = s.part_draft(part_copy(&s, "BOX-0")).expect("a draft");
    s.set_draft_field(&mut sheet, "part_number", "BOX-0-REV")
        .expect("part_number");
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    let preview = s.preview(&plan.command).expect("preview");
    s.commit(preview).expect("commit");
    check(&s, "after part.edit_copy");
    assert!(plan.boxes.is_empty(), "box unchanged: {:?}", plan.boxes);
    assert!(!plan.asks_first(), "nothing drawn or connected changes");
    s.undo(&ew_api::Origin::Gui).expect("undo edit");
    check(&s, "after undo edit");
    s.redo(&ew_api::Origin::Gui).expect("redo edit");
    check(&s, "after redo edit");
}

/// Updating an own part without pins through `library.update` leaves every drawn pin and its `BoxCp.name` on both
/// wired and unwired boxes.
#[test]
fn an_own_part_without_pins_updated_from_library_keeps_the_pins_of_a_drawn_box() {
    let (mut s, _) = drawn();
    let (wired_dev, wired_fn) = box_wired_at_y(&mut s);
    let (free_dev, free_fn) = own_drawn_box(&mut s, 20, &["X", "Y", "Z"]);
    own_box(&mut s, "BOX-0", &[]);
    let assign = pick(&s, &[wired_dev, free_dev], AssignMode::Own, "BOX-0");
    run(&mut s, &assign);
    let want = [Some("X".to_owned()), Some("Y".to_owned()), Some("Z".to_owned())];
    let check = |s: &Session, label: &str| {
        assert_eq!(on_page(s, wired_fn), ["X", "Y", "Z"], "{label} wired on_page");
        assert_eq!(wired_pins(s, wired_fn), ["Y"], "{label} wired wire");
        assert_eq!(box_cp_names(s, wired_fn), want, "{label} wired names");
        assert_eq!(on_page(s, free_fn), ["X", "Y", "Z"], "{label} unwired on_page");
        assert_eq!(box_cp_names(s, free_fn), want, "{label} unwired names");
    };

    let copy = part_copy(&s, "BOX-0");
    let held = {
        let q = s.query();
        let c = q.parts().get(Id::from_uuid(copy)).expect("held");
        ew_schema::LibDocument::Part((**c).clone())
    };
    let mut doc = serde_json::to_value(held).expect("JSON");
    doc["version"] = json!("1.0.2");
    doc["description"] = json!({"en-GB": "Updated pinless box"});
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    let cmd = command("library.update", json!({"copies": [doc]}));
    let preview = s.preview(&cmd).expect("preview update");
    s.commit(preview).expect("commit update");
    check(&s, "after library.update");
    s.undo(&ew_api::Origin::Gui).expect("undo update");
    check(&s, "after undo update");
    s.redo(&ew_api::Origin::Gui).expect("redo update");
    check(&s, "after redo update");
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

    // The drawing and a first part that prints its numbers agree.
    let mut s = imported("drawn-agrees", &change_over());
    let k = tagged(&s, "-K1");
    relay(&mut s, "K-11", &["11", "12", "14"]);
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

const NC: &str = "ew.fn.contact-nc";

/// A contact of a part: what it is and its pins.
pub(crate) type Contact = (&'static str, &'static [&'static str]);

/// A way the part of a device comes to draw otherwise.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Route {
    /// Replace part: K-NEW chosen.
    Replace,
    /// Replace in this project…: K-OLD replaced everywhere with K-NEW.
    ReplaceEverywhere,
    /// Properties' Part field / script `fields.set` of `parts`.
    FieldsSet,
    /// K-OLD corrected in Parts and saved.
    Save,
    /// K-OLD corrected in a newer version, then Update them….
    Update,
    /// Remove part.
    Remove,
    /// Type not known yet….
    Unknown,
}

/// What a route leaves of a relay: the pins its drawn contacts print, those at the contacts' wires, its free contacts,
/// the pins the line names, and whether EW-CORE-045 speaks. Each list is in name order, a contact's pins joined by `-`.
struct Left {
    drawn: &'static str,
    wired: &'static str,
    free: &'static str,
    said: &'static str,
    check: bool,
}

/// A row of the table: a relay with K-OLD of the contacts `old`, of which `shown` are drawn (by their place in `old`;
/// `true`: with a wire at its second pin), and what each route to the contacts `new` leaves.
struct Row {
    case: u8,
    old: &'static [Contact],
    shown: &'static [(usize, bool)],
    new: &'static [Contact],
    by: &'static [(&'static [Route], Left)],
}

/// A part of one's own with the coil and `contacts`.
pub(crate) fn relay_part(s: &mut Session, number: &str, contacts: &[Contact]) {
    let pieces: Vec<_> = [COIL].into_iter().chain(contacts.iter().copied()).collect();
    own_part(s, number, &pieces);
}

/// Where the contacts of a row stand: on the device's own part, a relay with its coil, or on a block added to a relay
/// whose own contact is 93-94.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum On {
    Own,
    Block,
}

impl On {
    /// The part with the contacts before, and the one after.
    fn parts(self) -> (&'static str, &'static str) {
        match self {
            On::Own => ("K-OLD", "K-NEW"),
            On::Block => ("BLK-OLD", "BLK-NEW"),
        }
    }
}

/// A part of one's own with `contacts`: a relay with its coil, or a block without one.
fn contacts_part(s: &mut Session, on: On, number: &str, contacts: &[Contact]) {
    match on {
        On::Own => relay_part(s, number, contacts),
        On::Block => own_part(s, number, contacts),
    }
}

/// The part `number` on `k` as `on` says: its own, or a block added to a relay with 93-94.
fn put_on(s: &mut Session, k: Id<Device>, on: On, number: &str) {
    match on {
        On::Own => choose(s, k, number),
        On::Block => {
            relay_part(s, "K-93", &[(NO, &["93", "94"])]);
            choose(s, k, "K-93");
            let add = pick(s, &[k], AssignMode::Append, number);
            run(s, &add);
        }
    }
}

/// The added-part number of `k`'s block.
pub(crate) fn block_number(s: &Session, k: Id<Device>) -> Option<u16> {
    (s.query().devices().get(k)).and_then(|d| d.parts.iter().find_map(|u| u.added))
}

/// The mode that replaces the part `old`, which stands on `k` as `on` says.
pub(crate) fn replacing(s: &Session, k: Id<Device>, on: On, old: &str) -> AssignMode {
    match on {
        On::Own => AssignMode::Own,
        On::Block => AssignMode::Replace {
            from: part_copy(s, old),
            added: block_number(s, k),
        },
    }
}

/// A relay drawn here with the old part of `on`, the contacts of `shown` placed and wired.
fn shown_relay(row: &Row, on: On) -> (Session, Id<Device>) {
    let (mut s, k) = drawn();
    // Every contact's definition is in the project.
    own_part(
        &mut s,
        "K-ALL",
        &[(NO, &["1", "2"]), (NC, &["3", "4"]), (CO, &["5", "6", "7"])],
    );
    let old = on.parts().0;
    contacts_part(&mut s, on, old, row.old);
    put_on(&mut s, k, on, old);
    for (n, (i, wired)) in (0..).zip(row.shown) {
        let (what, pins) = row.old[*i];
        let free = functions(&s, k).into_iter().find(|f| !f.2 && f.1 == pins);
        let contact = free.expect("the contact is free").0;
        let symbol = match what {
            NO => "ew.iec.contact-no@qet10",
            NC => "ew.iec.contact-nc@qet10",
            _ => "ew.iec.contact-co@qet10",
        };
        let target = json!({"existing_function": {"function": contact.to_string()}});
        place(&mut s, symbol, 30 + 10 * n, &target);
        if *wired {
            let lamp = lamp(&mut s, 70 + 10 * n);
            connect(&mut s, (contact, 1), (lamp, 0));
        }
    }
    (s, k)
}

/// The sheet of the old part corrected to the contacts `new`: a row whose pins stay takes what it is, a row that is not
/// among them is removed, and a row is added for each new one.
fn corrected(s: &Session, row: &Row, on: On) -> ew_api::PartSheet {
    let mut d = s.part_draft(part_copy(s, on.parts().0)).expect("its sheet");
    // A relay's first row is its coil.
    let first = usize::from(on == On::Own);
    for (i, (what, pins)) in row.old.iter().enumerate().rev() {
        match row.new.iter().find(|n| n.1 == *pins) {
            None => {
                d.remove_piece(i + first);
            }
            Some(n) if n.0 != *what => {
                let field = format!("pieces[{}].what", i + first);
                s.set_draft_field(&mut d, &field, n.0).expect("a kind");
            }
            Some(_) => {}
        }
    }
    for (what, pins) in row.new.iter().filter(|n| !row.old.iter().any(|o| o.1 == n.1)) {
        let i = d.pieces.len();
        d.add_piece();
        s.set_draft_field(&mut d, &format!("pieces[{i}].what"), what)
            .expect("a kind");
        for (k, pin) in pins.iter().enumerate() {
            s.set_draft_field(&mut d, &format!("pieces[{i}].pins[{k}]"), pin)
                .expect("a pin");
        }
    }
    d
}

/// The copy of the old part in a newer version that draws as `command` (its Save) writes it.
fn newer_version(s: &Session, on: On, command: &AnyCommand) -> ew_schema::LibDocument {
    let copy = part_copy(s, on.parts().0);
    let held = {
        let q = s.query();
        let c = q.parts().get(Id::from_uuid(copy)).expect("held");
        ew_schema::LibDocument::Part((**c).clone())
    };
    let mut doc = serde_json::to_value(held).expect("JSON");
    for member in ["function_template", "cp_pattern"] {
        doc[member] = command.params["part"][member].clone();
    }
    doc["version"] = json!("9.0.0");
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    ew_schema::LibDocument::from_value(doc).expect("a part document")
}

/// Runs `cmd` and returns what it says.
pub(crate) fn said_by(s: &mut Session, cmd: &AnyCommand) -> Vec<String> {
    let english = |n: &[ew_api::Text]| n.iter().map(ew_api::Text::english).collect();
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => {
            let p = s.preview(cmd).expect("a preview");
            let said = english(&p.outcome().notices);
            s.commit(p).expect("committed");
            said
        }
        done => english(&done.expect("committed").outcome.notices),
    }
}

/// The lines about contacts the part does not have, of `said`.
fn kept_lines(said: Vec<String>) -> Vec<String> {
    (said.into_iter())
        .filter(|t| t.contains("is drawn with"))
        .collect()
}

/// The pins the drawn contacts of `k` print, those at the wires, and its free contacts, as [`Left`] writes them.
pub(crate) fn contacts_of(s: &Session, k: Id<Device>) -> [String; 3] {
    let contacts: Vec<_> = (functions(s, k).into_iter())
        .filter(|f| s.coil_or_contact(f.0.as_uuid()) == Some(false))
        .collect();
    let printed = |shown: bool| {
        let mut out: Vec<String> = (contacts.iter())
            .filter(|f| f.2 == shown)
            .map(|f| f.1.join("-"))
            .collect();
        out.sort();
        out.join(" ")
    };
    let mut at: Vec<String> = wires(s).into_iter().map(|w| w.0).collect();
    at.sort();
    [printed(true), at.join(" "), printed(false)]
}

/// What `route` does with the relay of `row`, held against `want`: what differs, else nothing.
fn after(row: &Row, on: On, route: Route, want: &Left) -> Vec<String> {
    let (mut s, k) = shown_relay(row, on);
    let (old, new) = on.parts();
    let number = match route {
        Route::Replace | Route::ReplaceEverywhere | Route::FieldsSet => new,
        _ => old,
    };
    // The line where the choice is made (What follows, Save's question, the Update card), and after it.
    let (planned, toast) = match route {
        Route::Replace | Route::ReplaceEverywhere => {
            contacts_part(&mut s, on, new, row.new);
            let mode = match route {
                Route::Replace => replacing(&s, k, on, old),
                _ => AssignMode::ReplaceEverywhere {
                    from: part_copy(&s, old),
                },
            };
            let target = PartTarget::Devices {
                devices: vec![k.as_uuid()],
                mode,
            };
            let pick = offer(&s, k, new).pick;
            let plan = s
                .replace_plan(&target, &pick, false, &Default::default())
                .expect("a plan");
            let planned = plan.wires.iter().map(ew_api::Text::english).collect();
            let cmd = s.part_pick_command(&target, &pick).expect("the pick's command");
            (Some(planned), said_by(&mut s, &cmd))
        }
        Route::FieldsSet => {
            contacts_part(&mut s, on, new, row.new);
            let to = part_copy(&s, new).to_string();
            let value = match on {
                On::Own => json!([{"part": {"copy": to}, "qty": "1"}]),
                On::Block => json!([
                    {"part": {"copy": part_copy(&s, "K-93").to_string()}, "qty": "1"},
                    {"part": {"copy": to}, "qty": "1", "added": block_number(&s, k)},
                ]),
            };
            let set = json!({"kind": "device", "targets": [k.to_string()], "path": "parts", "value": value});
            (None, said_by(&mut s, &command("fields.set", set)))
        }
        Route::Save => {
            let plan = s.part_edit_plan(&corrected(&s, row, on)).expect("a plan");
            let planned = plan.kept.iter().map(ew_api::Text::english).collect();
            (Some(planned), said_by(&mut s, &plan.command))
        }
        Route::Update => {
            let save = s.part_edit_plan(&corrected(&s, row, on)).expect("a plan").command;
            let plan = s
                .update_from_documents(&[newer_version(&s, on, &save)], &[])
                .expect("an update");
            let planned = plan.kept.iter().map(ew_api::Text::english).collect();
            (Some(planned), said_by(&mut s, &plan.command))
        }
        Route::Remove => {
            let gone = json!({"kind": "device", "targets": [k.to_string()], "path": "parts", "value": []});
            (None, said_by(&mut s, &command("fields.set", gone)))
        }
        Route::Unknown => {
            let unknown =
                json!({"devices": [k.to_string()], "description": "A relay", "mode": "replace_all"});
            (None, said_by(&mut s, &command("part.placeholder", unknown)))
        }
    };
    let got = contacts_of(&s, k);
    let mut wrong = Vec::new();
    // The relay's own contact stands free beside a block's. A block's new contacts are numbered on where a number they
    // would print is printed already (doc 07 §5.11): the NO 21-22 of case 6 comes as 31-32, the change-over of case 14
    // as 21-22-24.
    let free = match (on, row.case) {
        (On::Own, _) => want.free.to_owned(),
        (On::Block, 6) => "13-14 31-32 93-94".to_owned(),
        (On::Block, 14) => "21-22-24 93-94".to_owned(),
        (On::Block, _) => format!("{} 93-94", want.free).trim_start().to_owned(),
    };
    let held = [want.drawn, want.wired, free.as_str()];
    if got != held {
        wrong.push(format!("drawn, wired, free: {got:?}, not {held:?}"));
    }
    if doubled(&s).is_empty() == want.check {
        wrong.push(format!("EW-CORE-045: {:?}", doubled(&s)));
    }
    let tag = s.device_tag(k.as_uuid()).expect("a tag");
    let says = |lines: &[String]| {
        let (some, many) = (
            want.said.split(' ').filter(|p| !p.is_empty()),
            want.said.contains(' '),
        );
        let end = if many {
            "The symbols keep their old pin names."
        } else {
            "The symbol keeps its old pin names."
        };
        match lines {
            [] => want.said.is_empty(),
            [line] => {
                !want.said.is_empty()
                    && line.starts_with(&format!("{tag} is drawn with "))
                    && line.contains(&format!(", which {number} does not have."))
                    && line.ends_with(end)
                    && some.clone().all(|p| line.contains(&format!("{p} at ")))
            }
            _ => false,
        }
    };
    for (where_, lines) in [("before", planned), ("after", Some(toast))] {
        let lines = lines.map(kept_lines);
        if let Some(lines) = lines.filter(|l| !says(l)) {
            wrong.push(format!("said {where_}: {lines:?}, not {:?}", want.said));
        }
    }
    wrong
}

/// Each row on the device's own part and, but for Remove part and Type not known yet, which refuse a drawn added part or
/// take it for the own, on a block added to it.
fn check_rows(rows: &[Row]) {
    let mut wrong = Vec::new();
    for on in [On::Own, On::Block] {
        for row in rows {
            for (routes, want) in row.by {
                let taken = |r: &&Route| on == On::Own || !matches!(r, Route::Remove | Route::Unknown);
                for route in routes.iter().filter(taken) {
                    for w in after(row, on, *route, want) {
                        wrong.push(format!("case {} on {on:?} by {route:?}: {w}", row.case));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Which contact of the new part a drawn contact is, a row per case, by every route that reaches it: the pins it prints,
/// its wire, the contacts left free, what is said, and EW-CORE-045.
#[test]
fn a_drawn_contact_stays_the_contact_it_was_under_another_part() {
    use Route::{FieldsSet, Remove, Replace, ReplaceEverywhere, Save, Unknown, Update};
    const N13: Contact = (NO, &["13", "14"]);
    const N23: Contact = (NO, &["23", "24"]);
    const N33: Contact = (NO, &["33", "34"]);
    const N43: Contact = (NO, &["43", "44"]);
    const C21: Contact = (NC, &["21", "22"]);
    const C31: Contact = (NC, &["31", "32"]);
    const POLES: [Contact; 3] = [
        (NO, &["1/L1", "2/T1"]),
        (NO, &["3/L2", "4/T2"]),
        (NO, &["5/L3", "6/T3"]),
    ];
    const TWO_AND_TWO: &[Contact] = &[N13, C21, C31, N43];
    /// Both drawn contacts keep their numbers and nothing is said.
    const fn fine(drawn: &'static str, wired: &'static str, free: &'static str) -> Left {
        Left {
            drawn,
            wired,
            free,
            said: "",
            check: false,
        }
    }
    check_rows(&[
        Row {
            case: 1,
            old: TWO_AND_TWO,
            shown: &[(0, false), (3, false)],
            new: &[N13, N43],
            by: &[(
                &[Replace, ReplaceEverywhere, FieldsSet, Save, Update],
                const { fine("13-14 43-44", "", "") },
            )],
        },
        Row {
            case: 3,
            old: TWO_AND_TWO,
            shown: &[(0, false), (3, false)],
            new: &[N13, N23],
            by: &[(&[Replace], const { fine("13-14 23-24", "", "") })],
        },
        // Parts keeps a piece with a wire on it, so no line is owed, and the new contact comes beside it.
        Row {
            case: 4,
            old: TWO_AND_TWO,
            shown: &[(0, false), (3, true)],
            new: &[N13, N23],
            by: &[(&[Save, Update], const { fine("13-14 43-44", "44", "23-24") })],
        },
        // A command that runs all the same gives the wired contact no other pins.
        Row {
            case: 4,
            old: TWO_AND_TWO,
            shown: &[(0, false), (3, true)],
            new: &[N13, N23],
            by: &[(
                &[Replace, ReplaceEverywhere, FieldsSet],
                Left {
                    drawn: "13-14 43-44",
                    wired: "44",
                    free: "23-24",
                    said: "43-44",
                    check: true,
                },
            )],
        },
        // The dialog refuses this one (below); a command that names the part all the same keeps the NC and says so.
        Row {
            case: 6,
            old: &[N13, C21],
            shown: &[(1, true)],
            new: &[N13, (NO, &["21", "22"])],
            by: &[(
                &[Replace],
                Left {
                    drawn: "21-22",
                    wired: "22",
                    free: "13-14 21-22",
                    said: "21-22",
                    check: true,
                },
            )],
        },
        Row {
            case: 5,
            old: TWO_AND_TWO,
            shown: &[(1, false)],
            new: &[N13, N43],
            by: &[(
                &[Replace, ReplaceEverywhere, FieldsSet],
                Left {
                    drawn: "21-22",
                    wired: "",
                    free: "13-14 43-44",
                    said: "21-22",
                    check: true,
                },
            )],
        },
        // The NC's row is replaced by an NO's on the sheet: the NC does not become the NO.
        Row {
            case: 5,
            old: &[N13, C21],
            shown: &[(1, false)],
            new: &[N13, N23],
            by: &[(
                &[Save, Update],
                Left {
                    drawn: "21-22",
                    wired: "",
                    free: "13-14 23-24",
                    said: "21-22",
                    check: true,
                },
            )],
        },
        Row {
            case: 7,
            old: &[N13, N23, N33, N43],
            shown: &[(2, false), (3, false)],
            new: &[N13, N23],
            by: &[(&[Replace], const { fine("13-14 23-24", "", "") })],
        },
        Row {
            case: 9,
            old: &[N13, N23],
            shown: &[(0, false)],
            new: &[N13],
            by: &[(
                &[Replace, ReplaceEverywhere, FieldsSet, Save, Update],
                const { fine("13-14", "", "") },
            )],
        },
        Row {
            case: 11,
            old: &[N13],
            shown: &[(0, false)],
            new: &[N13, N23],
            by: &[(&[Replace, Save, Update], const { fine("13-14", "", "23-24") })],
        },
        Row {
            case: 12,
            old: &[POLES[0], POLES[1], POLES[2], N13],
            shown: &[(3, false)],
            new: &[POLES[0], POLES[1], POLES[2], C21],
            by: &[(
                &[Replace, Save],
                Left {
                    drawn: "13-14",
                    wired: "",
                    free: "1/L1-2/T1 21-22 3/L2-4/T2 5/L3-6/T3",
                    said: "13-14",
                    check: true,
                },
            )],
        },
        Row {
            case: 14,
            old: &[N13],
            shown: &[(0, false)],
            new: &[(CO, &["11", "12", "14"])],
            by: &[(
                &[Replace],
                Left {
                    drawn: "13-14",
                    wired: "",
                    free: "11-12-14",
                    said: "13-14",
                    check: true,
                },
            )],
        },
        Row {
            case: 2,
            old: TWO_AND_TWO,
            shown: &[(0, true), (3, true)],
            new: &[N13, N43],
            by: &[(
                &[Replace, ReplaceEverywhere, FieldsSet, Save, Update],
                Left {
                    drawn: "13-14 43-44",
                    wired: "14 44",
                    free: "",
                    said: "",
                    check: false,
                },
            )],
        },
        Row {
            case: 8,
            old: &[N13, N23],
            shown: &[(0, false), (1, false)],
            new: &[N13],
            by: &[(
                &[Replace, ReplaceEverywhere, FieldsSet, Save, Update],
                Left {
                    drawn: "13-14 23-24",
                    wired: "",
                    free: "",
                    said: "23-24",
                    check: true,
                },
            )],
        },
        Row {
            case: 10,
            old: &[N13, N23],
            shown: &[(0, true), (1, true)],
            new: &[],
            by: &[(
                &[Remove, Unknown],
                Left {
                    drawn: "13-14 23-24",
                    wired: "14 24",
                    free: "",
                    said: "",
                    check: false,
                },
            )],
        },
    ]);
}

/// Whether the part dialog for `target` offers the part `number` as one that can stand there, else the reason, asked
/// as the dialog asks it.
pub(crate) fn offered(s: &Session, target: &PartTarget, number: &str) -> Result<(), String> {
    let devices = s.own_devices(target);
    let function = (devices.first()).and_then(|d| s.main_function(*d)).map(|f| f.0);
    let offers = s.part_offers(&ew_api::PartOfferQuery {
        text: number.to_owned(),
        function,
        devices,
        added: s.added_replaced(target),
        ..ew_api::PartOfferQuery::default()
    });
    let o = (offers.iter().find(|o| o.part_number == number)).expect("listed");
    if o.stands {
        Ok(())
    } else {
        Err(format!("{number}: {:?}", o.misfit))
    }
}

/// The cases of the table that are no drawn contacts of one part's: a part the dialog refuses for a wire, an added
/// block, and a name a person typed on a contact the part does not have.
#[test]
fn a_contact_without_a_piece_is_refused_wired_and_left_as_it_was_unwired() {
    const N13: Contact = (NO, &["13", "14"]);
    const N23: Contact = (NO, &["23", "24"]);
    const C21: Contact = (NC, &["21", "22"]);
    let relay = |old: &'static [Contact], shown, new: &'static [Contact]| {
        let row = Row {
            case: 0,
            old,
            shown,
            new,
            by: &[],
        };
        let (mut s, k) = shown_relay(&row, On::Own);
        relay_part(&mut s, "K-NEW", new);
        (s, k)
    };
    // Case 4: the wired 43-44 has no pin in the new part. Case 6: the new part prints the wired NC's pins on an NO.
    // The dialog refuses both, for the device's own part and for a block added to it.
    for on in [On::Own, On::Block] {
        for (old, new, why) in [
            (
                &[N13, (NO, &["43", "44"])],
                &[N13, N23],
                "MissingPin { pin: \"44\" }",
            ),
            (
                &[N13, C21],
                &[N13, (NO, &["21", "22"])],
                "Contact { pins: \"21-22\" }",
            ),
        ] {
            let row = Row {
                case: 0,
                old,
                shown: &[(1, true)],
                new,
                by: &[],
            };
            let (mut s, k) = shown_relay(&row, on);
            let (was, now) = on.parts();
            contacts_part(&mut s, on, now, new);
            let target = PartTarget::Devices {
                devices: vec![k.as_uuid()],
                mode: replacing(&s, k, on, was),
            };
            let said = offered(&s, &target, now).expect_err("refused");
            assert!(said.contains(why), "{on:?}: {said}");
            let sheet = s.part_draft(part_copy(&s, now)).expect("its sheet");
            assert!(
                s.target_refusal(&target, &sheet).is_some(),
                "{on:?}: Save and use for"
            );
        }
    }

    // The contacts a removed part or a stand-in leaves drawn and wired have no piece to follow, and a part whose 21-22
    // is an NO has no contact for the NC, though it prints its pins.
    for gone in [
        (
            "fields.set",
            json!({"kind": "device", "path": "parts", "value": []}),
        ),
        (
            "part.placeholder",
            json!({"description": "A relay", "mode": "replace_all"}),
        ),
    ] {
        let row = Row {
            case: 0,
            old: &[N13, C21],
            shown: &[(1, true)],
            new: &[],
            by: &[],
        };
        let (mut s, k) = shown_relay(&row, On::Own);
        let (name, mut params) = gone;
        let targets = if name == "fields.set" {
            "targets"
        } else {
            "devices"
        };
        params[targets] = json!([k.to_string()]);
        run(&mut s, &command(name, params));
        relay_part(&mut s, "K-NO2122", &[N13, (NO, &["21", "22"])]);
        let target = PartTarget::Devices {
            devices: vec![k.as_uuid()],
            mode: AssignMode::Own,
        };
        let said = offered(&s, &target, "K-NO2122").expect_err("refused");
        assert!(said.contains("Contact { pins: \"21-22\" }"), "{name}: {said}");
        let sheet = s.part_draft(part_copy(&s, "K-NO2122")).expect("its sheet");
        assert!(
            s.target_refusal(&target, &sheet).is_some(),
            "{name}: Save and use for"
        );
        assert_eq!(
            offered(&s, &target, "K-OLD"),
            Ok(()),
            "{name}: the NC has its piece"
        );
    }

    // Case 13: the NC of an added block stays when the block that takes its place has NO contacts only.
    let (mut s, k) = drawn();
    own_relay(&mut s, "K-13", &[(NO, ["13", "14"])]);
    own_part(&mut s, "BLK-1", &[(NO, &["53", "54"]), (NC, &["61", "62"])]);
    own_part(&mut s, "BLK-2", &[(NO, &["53", "54"]), (NO, &["63", "64"])]);
    choose(&mut s, k, "K-13");
    let add = pick(&s, &[k], AssignMode::Append, "BLK-1");
    run(&mut s, &add);
    let nc = (functions(&s, k).into_iter())
        .find(|f| f.1 == ["61", "62"])
        .expect("the block's NC")
        .0;
    let target = json!({"existing_function": {"function": nc.to_string()}});
    place(&mut s, "ew.iec.contact-nc@qet10", 45, &target);
    let (from, added) = (offer(&s, k, "BLK-1").pick.copy(), {
        (s.query().devices().get(k)).and_then(|d| d.parts.iter().find_map(|u| u.added))
    });
    let instead = AssignMode::Replace { from, added };
    let target = PartTarget::Devices {
        devices: vec![k.as_uuid()],
        mode: instead,
    };
    let before = kept_lines(
        s.replace_plan(&target, &offer(&s, k, "BLK-2").pick, false, &Default::default())
            .expect("a plan")
            .wires
            .iter()
            .map(ew_api::Text::english)
            .collect(),
    );
    assert!(
        matches!(&before[..], [one] if one.contains("61-62 at ") && one.contains("BLK-2")),
        "before: {before:?}"
    );
    let cmd = pick(&s, &[k], instead, "BLK-2");
    let said = kept_lines(said_by(&mut s, &cmd));
    assert!(
        matches!(&said[..], [one] if one.contains("61-62 at ") && one.contains("BLK-2")),
        "{said:?}"
    );
    let now = functions(&s, k);
    let left = now.iter().find(|f| f.0 == nc).expect("the NC stays");
    assert_eq!((&left.1[..], left.2), (&strs(&[&["61", "62"]])[0][..], true));
    let mut free: Vec<String> = (now.iter())
        .filter(|f| !f.2 && s.coil_or_contact(f.0.as_uuid()) == Some(false))
        .map(|f| f.1.join("-"))
        .collect();
    free.sort();
    assert_eq!(free, ["13-14", "53-54", "63-64"]);
    assert!(
        !doubled(&s).is_empty(),
        "EW-CORE-045 names the leftover block contact"
    );

    // Case 16: a name a person typed stays on a contact the part does not have, and the line names it.
    let (mut s, k) = relay(&[N13, N23], &[(0, false), (1, false)], &[N13]);
    let second = (functions(&s, k).into_iter())
        .find(|f| f.2 && !f.1.contains(&"A1".to_owned()) && f.1 == ["23", "24"])
        .expect("the drawn NO")
        .0;
    type_names(&mut s, second, &["33", "34"]);
    let before = kept_lines(follows(&s, k, "K-NEW"));
    assert!(
        matches!(&before[..], [one] if one.contains("33-34 at ") && one.contains("K-NEW")),
        "before: {before:?}"
    );
    let cmd = pick(&s, &[k], AssignMode::Own, "K-NEW");
    let said = kept_lines(said_by(&mut s, &cmd));
    assert!(
        matches!(&said[..], [one] if one.contains("33-34 at ")),
        "{said:?}"
    );
    let now = functions(&s, k);
    let left = now.iter().find(|f| f.0 == second).expect("it stays");
    assert_eq!(left.1, ["33", "34"]);
    assert!(
        !now.iter()
            .any(|f| !f.2 && s.coil_or_contact(f.0.as_uuid()) == Some(false)),
        "no free contacts left"
    );
    assert!(
        !doubled(&s).is_empty(),
        "EW-CORE-045 names the leftover typed contact"
    );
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

/// Saving a project-only part that adds a contact kind the project does not hold yet embeds its function definition and
/// offers the new contact as free on the device.
#[test]
fn saving_a_project_part_embeds_a_new_pieces_function_definition() {
    let (mut s, k) = drawn();
    let has_nc = |s: &Session| {
        (s.query().fndefs().iter()).any(|(_, c)| c.item.meta.key.as_ref().map(|key| key.as_str()) == Some(NC))
    };
    assert!(!has_nc(&s), "NC definition not in project yet");
    relay_part(&mut s, "K-NO", &[(NO, &["13", "14"])]);
    choose(&mut s, k, "K-NO");
    assert!(!has_nc(&s), "choosing K-NO does not load NC");
    let mut d = s.part_draft(part_copy(&s, "K-NO")).expect("its sheet");
    let i = d.pieces.len();
    d.add_piece();
    s.set_draft_field(&mut d, &format!("pieces[{i}].what"), NC)
        .expect("NC kind");
    s.set_draft_field(&mut d, &format!("pieces[{i}].pins[0]"), "21")
        .expect("pin 21");
    s.set_draft_field(&mut d, &format!("pieces[{i}].pins[1]"), "22")
        .expect("pin 22");
    let plan = s.part_edit_plan(&d).expect("save plan");
    run(&mut s, &plan.command);
    assert!(has_nc(&s), "Save embedded the NC FnDef");
    let free: Vec<Vec<String>> = (functions(&s, k).into_iter())
        .filter(|f| !f.2)
        .map(|f| f.1)
        .collect();
    assert!(
        free.iter().any(|pins| pins == &["21", "22"]),
        "free contacts after Save: {free:?}"
    );
}

/// Case 15: a non-contact function of a device (a lamp beside a contact) stays drawn with its old pins and line C when
/// the new part lacks it, and pairs again when a later part has one.
#[test]
fn a_non_contact_function_without_a_piece_stays_and_pairs_again_under_another_part() {
    let (mut s, k) = drawn();
    let lamp_fn: Contact = ("ew.fn.lamp", &["X1", "X2"]);
    let lamp_fn2: Contact = ("ew.fn.lamp", &["L1", "L2"]);
    relay_part(&mut s, "PB-LAMP", &[(NO, &["13", "14"]), lamp_fn]);
    relay_part(&mut s, "PB-PLAIN", &[(NO, &["13", "14"])]);
    relay_part(&mut s, "PB-LAMP-2", &[(NO, &["13", "14"]), lamp_fn2]);
    choose(&mut s, k, "PB-LAMP");
    for (pins, sym, col) in [(["13", "14"], CONTACT, 30), (["X1", "X2"], LAMP, 45)] {
        let f = (functions(&s, k).into_iter())
            .find(|f| !f.2 && f.1 == pins)
            .expect("free function")
            .0;
        place(
            &mut s,
            sym,
            col,
            &json!({"existing_function": {"function": f.to_string()}}),
        );
    }
    let before = kept_lines(follows(&s, k, "PB-PLAIN"));
    assert!(
        matches!(&before[..], [one] if one.contains("X1-X2 at ") && one.contains("PB-PLAIN")),
        "before: {before:?}"
    );
    let cmd = pick(&s, &[k], AssignMode::Own, "PB-PLAIN");
    let after = kept_lines(said_by(&mut s, &cmd));
    assert!(
        matches!(&after[..], [one] if one.contains("X1-X2 at ") && one.contains("PB-PLAIN")),
        "after: {after:?}"
    );
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["A1", "A2"], &["X1", "X2"]])
    );
    assert!(!functions(&s, k).iter().any(|f| !f.2), "nothing left free");

    // Replacing with a part that has a lamp pairs the leftover lamp again.
    let cmd2 = pick(&s, &[k], AssignMode::Own, "PB-LAMP-2");
    assert!(kept_lines(said_by(&mut s, &cmd2)).is_empty());
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["A1", "A2"], &["L1", "L2"]])
    );
}

/// Case 17: an older project already in Case 8 (two drawn NO contacts printing 13-14 on a 1-NO part, no program pin
/// overrides) opens unchanged with no undo step and EW-CORE-045 firing, and replacing with a 2-NO part pairs both.
#[test]
fn an_older_project_with_doubled_contacts_opens_unchanged_and_pairs_on_replace() {
    use ew_api::{Recovery, SessionOptions, StoreOptions};
    use ew_model::{AnyRow, Op};

    let tmp = ew_testdir::Tmp::new("case17-older");
    let dir = tmp.path("older.ew");
    let store = || {
        let mut o = StoreOptions::new("0.0.0-test");
        o.state_dir = Some(tmp.path("state"));
        o
    };
    let (mut s, k) = drawn();
    relay_part(&mut s, "K-2NO", &[(NO, &["13", "14"]), (NO, &["23", "24"])]);
    relay_part(&mut s, "K-1NO", &[(NO, &["13", "14"])]);
    choose(&mut s, k, "K-2NO");
    for (pins, col) in [(["13", "14"], 30), (["23", "24"], 45)] {
        let f = (functions(&s, k).into_iter())
            .find(|f| !f.2 && f.1 == pins)
            .expect("free contact")
            .0;
        place(
            &mut s,
            CONTACT,
            col,
            &json!({"existing_function": {"function": f.to_string()}}),
        );
    }
    choose(&mut s, k, "K-1NO");
    // Rewrite the leftover contact to the pre-0.5.6 Case 8 state (no cp_overrides, so both print 13-14) and save.
    let model = s.world().model.clone();
    let q = ew_derive::Q::new(&model);
    let ops: Vec<Op> = (q.idx().functions_of_device(k))
        .filter_map(|fid| q.functions().get(fid))
        .filter(|f| ew_derive::left_over(f))
        .map(|f| {
            let older = Function {
                cp_overrides: ew_schema::KeyedList::default(),
                ..Function::clone(f)
            };
            Op::update(AnyRow::of(Function::clone(f)), AnyRow::of(older))
        })
        .collect();
    assert_eq!(ops.len(), 1, "one leftover contact to rewrite");
    let older = model
        .apply_history(&ops, model.rev().next())
        .expect("older model");
    let mut s_old = Session::new(older, SessionOptions::default());
    s_old.create(&dir, store()).expect("save older project");
    drop(s_old);

    let (mut s, _) = Session::open(&dir, store(), SessionOptions::default(), Recovery::Keep)
        .expect("reopen older project");
    assert!(!s.is_dirty() && !s.history().can_undo(), "opens unchanged");
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["13", "14"], &["A1", "A2"]])
    );
    assert!(!doubled(&s).is_empty(), "EW-CORE-045 names doubled 13-14");

    // Replacing with a 2-NO part pairs both drawn contacts cleanly.
    relay_part(&mut s, "K-PAIR", &[(NO, &["13", "14"]), (NO, &["43", "44"])]);
    choose(&mut s, k, "K-PAIR");
    assert_eq!(
        drawn_pins(&s, k),
        strs(&[&["13", "14"], &["43", "44"], &["A1", "A2"]])
    );
    assert!(!functions(&s, k).iter().any(|f| !f.2), "no free contacts left");
    assert!(doubled(&s).is_empty(), "EW-CORE-045 clears: {:?}", doubled(&s));
}

/// A maker's parts file of a made-up relay (`MF-1`: coil, NO 13-14, one contact more) or added block (`MF-BLK`: NO
/// 13-14, one contact more).
fn makers_part(s: &Session, on: On, definition: &str, pins: &str) -> ew_api::catalog::PartsImport {
    let (number, descr, coil) = match on {
        On::Own => (
            "MF-1",
            "Relay",
            r#"<functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="4.1.1"/>"#,
        ),
        On::Block => ("MF-BLK", "Aux block", ""),
    };
    let templates = format!(
        r#"{coil}
        <functiontemplate connectionDesignation="13&#10;14" functiondefinition="4.2.1"/>
        <functiontemplate connectionDesignation="{pins}" functiondefinition="{definition}"/>"#
    );
    makers_file(s, number, descr, &templates)
}

/// A maker's parts file of the made-up part `number` with the function templates `templates`.
fn makers_file(s: &Session, number: &str, descr: &str, templates: &str) -> ew_api::catalog::PartsImport {
    let xml = format!(
        r#"<partsmanagement>
        <part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_DESCR1="{descr}">
        {templates}</part>
        </partsmanagement>"#
    );
    let input = ew_api::catalog::ImportInput::new("mf.xml", xml.into_bytes()).expect("a file");
    let fndefs = ew_api::eplan::fndef_map(None).expect("the table");
    s.eplan_parts(&input, &fndefs, None).expect("read")
}

/// A part that had no pieces gets the NO 13-14 and the NC 21-22, in Parts or by a maker's file read again: its devices
/// take them as those of a part chosen then. A contact drawn before takes its piece of the device's own part, never one
/// of an added block, and the rest come in free.
#[test]
fn a_part_that_gets_its_pieces_later_gives_its_devices_their_contacts() {
    let contacts: [Contact; 2] = [(NO, &["13", "14"]), (NC, &["21", "22"])];
    for on in [On::Own, On::Block] {
        let want = match on {
            On::Own => ["13-14", "14", "21-22"],
            On::Block => ["93-94", "94", "13-14 21-22"],
        };
        for maker in [false, true] {
            let (mut s, k) = relay_here(1, true);
            // Every definition the pieces name is in the project.
            relay_part(&mut s, "K-ALL", &contacts);
            let number = match (maker, on) {
                (false, _) => {
                    own_part(&mut s, "K-EMPTY", &[]);
                    "K-EMPTY"
                }
                (true, On::Own) => "MF-1",
                (true, On::Block) => "MF-BLK",
            };
            if maker {
                let first = makers_file(&s, number, "Relay", "");
                let docs: Vec<Value> = (first.manufacturers.iter().chain(&first.parts))
                    .map(|d| serde_json::to_value(d).expect("JSON"))
                    .collect();
                common::run_cmd(&mut s, "parts.import", json!({"copies": docs}));
            }
            put_on(&mut s, k, on, number);
            let plan = if maker {
                let coil =
                    r#"<functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="4.1.1"/>"#;
                let templates = format!(
                    r#"{}<functiontemplate connectionDesignation="13&#10;14" functiondefinition="4.2.1"/>
                    <functiontemplate connectionDesignation="21&#10;22" functiondefinition="4.2.2"/>"#,
                    if on == On::Own { coil } else { "" }
                );
                let again = makers_file(&s, number, "Relay", &templates);
                let update = s.update_parts_from_import(&again).expect("an update");
                update.plan.expect("something changes").command
            } else {
                let mut sheet = s.part_draft(part_copy(&s, number)).expect("its sheet");
                let coil = (on == On::Own).then_some(COIL);
                let pieces: Vec<_> = coil.into_iter().chain(contacts).collect();
                add_pieces(&s, &mut sheet, &pieces);
                s.part_edit_plan(&sheet).expect("a plan").command
            };
            run(&mut s, &plan);
            assert_eq!(contacts_of(&s, k), want, "{on:?}, maker's file: {maker}");
        }
    }
}

/// An added block without pieces that gets its first contacts in Parts or from a maker's file numbers them on past
/// pins already taken on the device, with one pin-renumber notice and no duplicate pins.
#[test]
fn an_added_block_that_gets_its_first_contacts_numbers_on_past_taken_pins() {
    let contacts: [Contact; 2] = [(NO, &["13", "14"]), (NC, &["21", "22"])];
    for maker in [false, true] {
        let (mut s, k) = relay_here(1, false);
        relay_part(&mut s, "K-13", &[(NO, &["13", "14"])]);
        relay_part(&mut s, "K-ALL", &contacts);
        choose(&mut s, k, "K-13");
        let number = if maker {
            let first = makers_file(&s, "MF-BLK-EMPTY", "Aux block", "");
            let docs: Vec<Value> = (first.manufacturers.iter().chain(&first.parts))
                .map(|d| serde_json::to_value(d).expect("JSON"))
                .collect();
            common::run_cmd(&mut s, "parts.import", json!({"copies": docs}));
            "MF-BLK-EMPTY"
        } else {
            own_part(&mut s, "BLK-EMPTY", &[]);
            "BLK-EMPTY"
        };
        let add = pick(&s, &[k], AssignMode::Append, number);
        run(&mut s, &add);
        let plan = if maker {
            let templates = r#"<functiontemplate connectionDesignation="13&#10;14" functiondefinition="4.2.1"/>
                <functiontemplate connectionDesignation="21&#10;22" functiondefinition="4.2.2"/>"#;
            let again = makers_file(&s, number, "Aux block", templates);
            let update = s.update_parts_from_import(&again).expect("an update");
            update.plan.expect("something changes").command
        } else {
            let mut sheet = s.part_draft(part_copy(&s, number)).expect("its sheet");
            add_pieces(&s, &mut sheet, &contacts);
            s.part_edit_plan(&sheet).expect("a plan").command
        };
        let notices: Vec<String> = said_by(&mut s, &plan)
            .into_iter()
            .filter(|n| n.contains("already in use"))
            .collect();
        assert_eq!(notices.len(), 1, "maker={maker}: {notices:?}");
        assert_eq!(
            contacts_of(&s, k),
            ["13-14", "", "23-24 31-32"],
            "maker={maker}"
        );
        assert!(doubled(&s).is_empty(), "maker={maker}: {:?}", doubled(&s));
    }
}

/// A maker's file read again that prints an NO on other pins where it printed the NC: the drawn NC 21-22 never becomes
/// that NO, which comes in free, for the device's own part and for an added block. Unwired, the part loses the NC and
/// the symbol keeps its pins; wired, the NC stays.
#[test]
fn a_makers_file_read_again_never_makes_a_drawn_nc_the_new_no() {
    for on in [On::Own, On::Block] {
        for wired in [false, true] {
            let (mut s, k) = drawn();
            // Every contact's definition is in the project.
            own_part(&mut s, "K-ALL", &[(NO, &["1", "2"]), (NC, &["3", "4"])]);
            let first = makers_part(&s, on, "4.2.2", "21&#10;22");
            let docs: Vec<Value> = (first.manufacturers.iter().chain(&first.parts))
                .map(|d| serde_json::to_value(d).expect("JSON"))
                .collect();
            common::run_cmd(&mut s, "parts.import", json!({"copies": docs}));
            let number = if on == On::Own { "MF-1" } else { "MF-BLK" };
            put_on(&mut s, k, on, number);
            let nc = (functions(&s, k).into_iter())
                .find(|f| f.1 == ["21", "22"])
                .expect("the NC")
                .0;
            let target = json!({"existing_function": {"function": nc.to_string()}});
            place(&mut s, "ew.iec.contact-nc@qet10", 30, &target);
            if wired {
                let to = lamp(&mut s, 70);
                connect(&mut s, (nc, 1), (to, 0));
            }

            let again = makers_part(&s, on, "4.2.1", "23&#10;24");
            let update = s.update_parts_from_import(&again).expect("an update");
            let plan = update.plan.expect("something changes");
            let said = kept_lines(said_by(&mut s, &plan.command));
            let at = if wired { "22" } else { "" };
            let free = if on == On::Own {
                "13-14 23-24"
            } else {
                "13-14 23-24 93-94"
            };
            assert_eq!(contacts_of(&s, k), ["21-22", at, free], "{on:?} wired: {wired}");
            assert_eq!(said.len(), usize::from(!wired), "{on:?}: {said:?}");
        }
    }
}

/// An update from a library copy built outside the part's sheet, which has an NO 23-24 at the pin indices of the NC
/// 21-22: the drawn NC does not become it, which comes in free; with a wire on it the NC stays in the part too.
#[test]
fn a_rebuilt_copy_with_an_no_at_an_ncs_indices_leaves_the_drawn_nc() {
    let row = |wired| Row {
        case: 0,
        old: &[(NO, &["13", "14"]), (NC, &["21", "22"])],
        shown: if wired { &[(1, true)] } else { &[(1, false)] },
        new: &[],
        by: &[],
    };
    for wired in [false, true] {
        let (mut s, k) = shown_relay(&row(wired), On::Own);
        let copy = part_copy(&s, "K-OLD");
        let held = {
            let q = s.query();
            let c = q.parts().get(Id::from_uuid(copy)).expect("held");
            ew_schema::LibDocument::Part((**c).clone())
        };
        let mut doc = serde_json::to_value(held).expect("JSON");
        doc["function_template"][2]["fndef"] = doc["function_template"][1]["fndef"].clone();
        for pin in doc["cp_pattern"].as_array_mut().expect("the pins") {
            let name = match pin["designation"].as_str() {
                Some("21") => "23",
                Some("22") => "24",
                _ => continue,
            };
            pin["designation"] = json!(name);
        }
        doc["version"] = json!("9.0.0");
        let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
        doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
        let doc = ew_schema::LibDocument::from_value(doc).expect("a part document");

        let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
        let said = kept_lines(said_by(&mut s, &plan.command));
        let at = if wired { "22" } else { "" };
        assert_eq!(contacts_of(&s, k), ["21-22", at, "13-14 23-24"], "wired: {wired}");
        assert_eq!(said.len(), usize::from(!wired), "{said:?}");
    }
}

/// A wire on a contact nothing draws, which the new part has no contact for: it stays where it is, and the choice says
/// so with the wired pins, in What follows and after, in English and Dutch.
#[test]
fn a_wire_on_a_contact_nothing_draws_is_named_with_its_pins() {
    type WiredPins = (&'static [&'static str], &'static [u16]);
    let cases: &[(&[WiredPins], &str, &str, &str)] = &[
        (
            &[(&["43", "44"], &[1])],
            "has a wire on 44, which MW-NEW does not have. The wire stays on 44.",
            "heeft een draad op 44, die MW-NEW niet heeft. De draad blijft op 44.",
            "13-14 23-24 43-44",
        ),
        (
            &[(&["43", "44"], &[0, 1])],
            "has wires on 43 and 44, which MW-NEW does not have. The wires stay where they are.",
            "heeft draden op 43 en 44, die MW-NEW niet heeft. De draden blijven waar ze zijn.",
            "13-14 23-24 43-44",
        ),
        (
            &[(&["21", "22"], &[1]), (&["43", "44"], &[1])],
            "has wires on 22 and 44, which MW-NEW does not have. The wires stay where they are.",
            "heeft draden op 22 en 44, die MW-NEW niet heeft. De draden blijven waar ze zijn.",
            "13-14 21-22 23-24 43-44",
        ),
    ];
    for (on, (wired, en, nl, free)) in [On::Own, On::Block]
        .into_iter()
        .flat_map(|on| cases.iter().map(move |c| (on, c)))
    {
        let (mut s, k) = drawn();
        contacts_part(
            &mut s,
            on,
            "MW-OLD",
            &[(NO, &["13", "14"]), (NC, &["21", "22"]), (NO, &["43", "44"])],
        );
        contacts_part(&mut s, on, "MW-NEW", &[(NO, &["13", "14"]), (NO, &["23", "24"])]);
        put_on(&mut s, k, on, "MW-OLD");
        let mut col = 70;
        let mut expected = Vec::new();
        for (pins, indices) in *wired {
            let contact = (functions(&s, k).into_iter())
                .find(|f| f.1 == *pins)
                .expect("the contact")
                .0;
            for idx in *indices {
                let to = lamp(&mut s, col);
                connect(&mut s, (contact, *idx), (to, 0));
                col += 10;
            }
            expected.push((contact, *indices));
        }
        let tag = s.device_tag(k.as_uuid()).expect("a tag");
        let mode = replacing(&s, k, on, "MW-OLD");
        let target = PartTarget::Devices {
            devices: vec![k.as_uuid()],
            mode,
        };
        let plan = s
            .replace_plan(&target, &offer(&s, k, "MW-NEW").pick, false, &Default::default())
            .expect("a plan");
        let cmd = pick(&s, &[k], mode, "MW-NEW");
        let after = match s.execute(&cmd) {
            Err(ew_api::CmdError::NeedsPreview { .. }) => {
                let p = s.preview(&cmd).expect("a preview");
                let out = p.outcome().notices.clone();
                s.commit(p).expect("committed");
                out
            }
            done => done.expect("committed").outcome.notices,
        };
        for (lang, line) in [("en-GB", *en), ("nl-NL", *nl)] {
            let want = format!("{tag} {line}");
            let render = |texts: &[ew_api::Text]| -> Vec<String> {
                (texts.iter())
                    .map(|t| ew_api::catalogue().text_or_english(t, lang))
                    .collect()
            };
            let before = render(&plan.wires);
            let after = render(&after);
            assert!(before.contains(&want), "before ({lang}): {before:?}");
            assert!(after.contains(&want), "after ({lang}): {after:?}");
        }
        for (contact, indices) in expected {
            assert_eq!(wired_indices(&s, contact), indices);
        }
        let free = match on {
            On::Own => (*free).to_owned(),
            On::Block => format!("{free} 93-94"),
        };
        assert_eq!(contacts_of(&s, k)[2], free, "{on:?}");
    }
}

/// Saving a person's own relay or added block in Parts when dropping a wired NC 21-22 and adding NO 23-24 keeps NC
/// 21-22 wired and brings NO 23-24 in free; changing wired NC 21-22 in place to NO 21-22 pairs by the shared pin names.
#[test]
fn saving_a_relay_keeps_a_wired_nc_beside_a_new_no_and_pairs_same_pin_names() {
    for on in [On::Own, On::Block] {
        let row5 = Row {
            case: 5,
            old: &[(NO, &["13", "14"]), (NC, &["21", "22"])],
            shown: &[(1, true)],
            new: &[(NO, &["13", "14"]), (NO, &["23", "24"])],
            by: &[],
        };
        let (mut s, k) = shown_relay(&row5, on);
        let plan = s.part_edit_plan(&corrected(&s, &row5, on)).expect("save plan");
        assert!(!plan.stays.is_empty(), "{on:?}: Rule 8 names the kept wired NC");
        run(&mut s, &plan.command);
        let free5 = if on == On::Own {
            "13-14 23-24"
        } else {
            "13-14 23-24 93-94"
        };
        assert_eq!(contacts_of(&s, k), ["21-22", "22", free5], "{on:?} row5");

        let row6 = Row {
            case: 6,
            old: &[(NO, &["13", "14"]), (NC, &["21", "22"])],
            shown: &[(1, true)],
            new: &[(NO, &["13", "14"]), (NO, &["21", "22"])],
            by: &[],
        };
        let (mut s, k) = shown_relay(&row6, on);
        let plan = s.part_edit_plan(&corrected(&s, &row6, on)).expect("save plan");
        assert!(plan.stays.is_empty(), "{on:?}: {:?}", plan.stays);
        run(&mut s, &plan.command);
        let free6 = if on == On::Own { "13-14" } else { "13-14 93-94" };
        assert_eq!(contacts_of(&s, k), ["21-22", "22", free6], "{on:?} row6");
        let q = s.query();
        let kind = (functions(&s, k).into_iter())
            .find(|f| f.2 && f.1 == ["21", "22"])
            .and_then(|f| q.functions().get(f.0))
            .and_then(|f| q.fndefs().get(f.def))
            .map(|d| d.item.contact_kind.clone());
        assert_eq!(kind, Some(ew_schema::ContactKind::No), "{on:?} kind");
    }
}

/// A relay's own part and its block replaced in one step (`fields.set` of `parts`): each keeps the wired contact that its
/// new part lacks, and each line names its own part.
#[test]
fn the_own_part_and_a_block_replaced_in_one_step_each_keep_their_wired_contact() {
    let (mut s, k) = drawn();
    relay_part(&mut s, "K-OLD", &[(NO, &["13", "14"]), (NO, &["43", "44"])]);
    relay_part(&mut s, "K-NEW", &[(NO, &["13", "14"]), (NO, &["23", "24"])]);
    own_part(&mut s, "BLK-OLD", &[(NO, &["53", "54"]), (NO, &["83", "84"])]);
    own_part(&mut s, "BLK-NEW", &[(NO, &["53", "54"]), (NO, &["63", "64"])]);
    choose(&mut s, k, "K-OLD");
    let add = pick(&s, &[k], AssignMode::Append, "BLK-OLD");
    run(&mut s, &add);
    for (col, pins) in [(30, ["43", "44"]), (40, ["83", "84"])] {
        let contact = (functions(&s, k).into_iter())
            .find(|f| f.1 == pins)
            .expect("the contact")
            .0;
        let target = json!({"existing_function": {"function": contact.to_string()}});
        place(&mut s, "ew.iec.contact-no@qet10", col, &target);
        let to = lamp(&mut s, col + 40);
        connect(&mut s, (contact, 1), (to, 0));
    }
    let value = json!([
        {"part": {"copy": part_copy(&s, "K-NEW").to_string()}, "qty": "1"},
        {"part": {"copy": part_copy(&s, "BLK-NEW").to_string()}, "qty": "1", "added": block_number(&s, k)},
    ]);
    let set = json!({"kind": "device", "targets": [k.to_string()], "path": "parts", "value": value});
    let said = kept_lines(said_by(&mut s, &command("fields.set", set)));
    assert_eq!(
        contacts_of(&s, k),
        ["43-44 83-84", "44 84", "13-14 23-24 53-54 63-64"]
    );
    for (pins, number) in [("43-44 at ", "K-NEW"), ("83-84 at ", "BLK-NEW")] {
        let line = said.iter().filter(|t| t.contains(pins) && t.contains(number));
        assert_eq!(line.count(), 1, "{pins}{number}: {said:?}");
    }
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(!doubled(&s).is_empty(), "EW-CORE-045 names the leftover contacts");
}

/// Remove part and Type not known yet on an added block with wired contacts (the block rows beside case 10):
/// Remove part refuses in words (drawn or undrawn wired) without moving wires; Type not known yet keeps the drawn
/// contacts and wires with no line C and pairs them again once a real block replaces the placeholder.
#[test]
fn remove_part_refuses_and_type_not_known_yet_keeps_wired_contacts_of_a_block() {
    const N13: Contact = (NO, &["13", "14"]);
    const N23: Contact = (NO, &["23", "24"]);
    let row = Row {
        case: 10,
        old: &[N13, N23],
        shown: &[(0, true), (1, true)],
        new: &[],
        by: &[],
    };
    let (mut s, k) = shown_relay(&row, On::Block);
    let added = block_number(&s, k).expect("added block");
    let remove = command(
        "fields.set",
        json!({
            "kind": "device",
            "targets": [k.to_string()],
            "path": "parts",
            "value": [{"part": {"copy": part_copy(&s, "K-93").to_string()}, "qty": "1"}],
        }),
    );
    let Err(ew_api::CmdError::Rejected { text, .. }) = s.execute(&remove) else {
        panic!("Remove part on a block with drawn wired contacts must refuse");
    };
    let why = text.english();
    assert!(
        why.contains("BLK-OLD") && (why.contains("13-14") || why.contains("23-24")),
        "{why}"
    );
    assert_eq!(contacts_of(&s, k), ["13-14 23-24", "14 24", "93-94"]);
    assert!(doubled(&s).is_empty(), "{:?}", doubled(&s));

    // Type not known yet… on the added block keeps both wired contacts and emits no line C.
    let unknown = command(
        "part.placeholder",
        json!({
            "devices": [k.to_string()],
            "description": "Aux block",
            "mode": "replace",
            "from": part_copy(&s, "BLK-OLD").to_string(),
            "added": added,
        }),
    );
    let said = kept_lines(said_by(&mut s, &unknown));
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(contacts_of(&s, k), ["13-14 23-24", "14 24", "93-94"]);

    // Replacing the placeholder later with a matching block pairs both contacts cleanly and clears EW-CORE-045.
    own_part(&mut s, "BLK-OK", &[N13, N23]);
    let tbd = (s.query().devices().get(k))
        .and_then(|d| d.parts.iter().find(|u| u.added == Some(added)))
        .expect("placeholder use")
        .part
        .copy
        .as_uuid();
    let replace = pick(
        &s,
        &[k],
        AssignMode::Replace {
            from: tbd,
            added: Some(added),
        },
        "BLK-OK",
    );
    assert!(kept_lines(said_by(&mut s, &replace)).is_empty());
    assert_eq!(contacts_of(&s, k), ["13-14 23-24", "14 24", "93-94"]);
    assert!(doubled(&s).is_empty(), "{:?}", doubled(&s));

    // Remove part on an undrawn wired block contact refuses in words and leaves the wire intact.
    let (mut s, k) = drawn();
    contacts_part(&mut s, On::Block, "BLK-W", &[N13]);
    put_on(&mut s, k, On::Block, "BLK-W");
    let c = (functions(&s, k).into_iter())
        .find(|f| !f.2 && f.1 == ["13", "14"])
        .expect("undrawn block contact")
        .0;
    let to = lamp(&mut s, 70);
    connect(&mut s, (c, 1), (to, 0));
    let remove = command(
        "fields.set",
        json!({
            "kind": "device",
            "targets": [k.to_string()],
            "path": "parts",
            "value": [{"part": {"copy": part_copy(&s, "K-93").to_string()}, "qty": "1"}],
        }),
    );
    let Err(ew_api::CmdError::Rejected { text, .. }) = s.execute(&remove) else {
        panic!("Remove part on a block with an undrawn wired contact must refuse");
    };
    let why = text.english();
    assert!(why.contains("BLK-W") && why.contains("13-14"), "{why}");
    assert_eq!(contacts_of(&s, k), ["", "14", "13-14 93-94"]);
}

/// A wire on a contact left over is at no piece of the part: Save in Parts takes away the free contact 13-14, whose
/// function has the same definition.
#[test]
fn save_in_parts_takes_a_free_contact_away_beside_a_wired_contact_left_over() {
    let row = Row {
        case: 0,
        old: &[(NO, &["13", "14"]), (NO, &["23", "24"])],
        shown: &[(1, true)],
        new: &[],
        by: &[],
    };
    let (mut s, k) = shown_relay(&row, On::Own);
    relay_part(&mut s, "K-1NO", &[(NO, &["13", "14"])]);
    let replace = pick(&s, &[k], AssignMode::Own, "K-1NO");
    run(&mut s, &replace);
    assert_eq!(contacts_of(&s, k), ["23-24", "24", "13-14"]);
    let mut sheet = s.part_draft(part_copy(&s, "K-1NO")).expect("its sheet");
    sheet.remove_piece(1);
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(plan.stays.is_empty(), "{:?}", plan.stays);
    run(&mut s, &plan.command);
    assert_eq!(contacts_of(&s, k), ["23-24", "24", ""]);
}

/// A wired contact left over without a piece (`by_program` pin names `23-24`) keeps the pins it prints, never stripped
/// back to the part's `14`: a 1-NO part (`13-14` only) has no contact for it and is greyed out with
/// `Contact { pins: "23-24" }`, while a 2-NO part (`13-14`, `23-24`) stands, both for the device's own part and for an
/// added block.
#[test]
fn a_leftover_wired_contact_is_not_stripped_to_another_pieces_pin_in_the_dialog() {
    const N13: Contact = (NO, &["13", "14"]);
    const N23: Contact = (NO, &["23", "24"]);
    for on in [On::Own, On::Block] {
        let row = Row {
            case: 4,
            old: &[N13, N23],
            shown: &[(0, true), (1, true)],
            new: &[],
            by: &[],
        };
        let (mut s, k) = shown_relay(&row, on);
        let (was, one, one_b, two_b) = match on {
            On::Own => ("K-OLD", "K-1NO", "K-1NO-B", "K-2NO-B"),
            On::Block => ("BLK-OLD", "BLK-1NO", "BLK-1NO-B", "BLK-2NO-B"),
        };
        contacts_part(&mut s, on, one, &[N13]);
        contacts_part(&mut s, on, one_b, &[N13]);
        contacts_part(&mut s, on, two_b, &[N13, N23]);
        let cmd = pick(&s, &[k], replacing(&s, k, on, was), one);
        run(&mut s, &cmd);
        let target = PartTarget::Devices {
            devices: vec![k.as_uuid()],
            mode: replacing(&s, k, on, one),
        };
        let refused =
            offered(&s, &target, one_b).expect_err("1-NO part has no contact for the leftover 23-24");
        assert!(
            refused.contains("Contact { pins: \"23-24\" }"),
            "{on:?}: {refused}"
        );
        assert_eq!(offered(&s, &target, two_b), Ok(()), "{on:?}: 2-NO part fits");
    }
}

/// Replacing an added block with one that adds a contact whose tens already fit emits one pin-renumber notice, naming
/// only the pins whose names actually changed (never `63` named `63`), and leaves the unchanged pins unmarked.
#[test]
fn replacing_an_added_block_names_only_changed_pins_once() {
    let (mut s, k) = relay_here(1, false);
    relay_part(&mut s, "K-12", &[(NO, &["13", "14"]), (NC, &["21", "22"])]);
    choose(&mut s, k, "K-12");
    own_part(
        &mut s,
        "BLK-OLD",
        &[(NO, &["13", "14"]), (NC, &["21", "22"]), (NC, &["31", "32"])],
    );
    own_part(
        &mut s,
        "BLK-NEW",
        &[
            (NO, &["63", "64"]),
            (NO, &["33", "34"]),
            (NC, &["21", "22"]),
            (NC, &["31", "32"]),
        ],
    );
    let add = pick(&s, &[k], AssignMode::Append, "BLK-OLD");
    run(&mut s, &add);
    // Draw the shifted 33-34 contact of BLK-OLD so replacing BLK-OLD with BLK-NEW keeps 33-34 on its own piece while
    // renumbering the two NC contacts (21-22 -> 41-42, 31-32 -> 51-52) and adding the undrawn 63-64.
    let f33 = (functions(&s, k).into_iter())
        .find(|f| !f.2 && f.1 == ["33", "34"])
        .expect("shifted 33-34")
        .0;
    place(
        &mut s,
        CONTACT,
        80,
        &json!({"existing_function": {"function": f33.to_string()}}),
    );
    let cmd = pick(&s, &[k], replacing(&s, k, On::Block, "BLK-OLD"), "BLK-NEW");
    let all = said_by(&mut s, &cmd);
    let notices: Vec<String> = all
        .iter()
        .filter(|n| n.contains("already in use"))
        .cloned()
        .collect();
    assert_eq!(notices.len(), 1, "one notice, not two; all={all:?}");
    assert!(
        notices[0].contains("21") && notices[0].contains("41") && notices[0].contains("51"),
        "{notices:?}"
    );
    assert!(
        !notices[0].contains("63") && !notices[0].contains("64"),
        "unchanged pins must not be named: {notices:?}"
    );
    let q = s.query();
    let f63 = (functions(&s, k).into_iter())
        .find(|f| f.1 == ["63", "64"])
        .expect("63-64 contact")
        .0;
    let func = q.functions().get(f63).expect("function");
    assert!(
        func.cp_overrides.iter().all(|o| !o.by_program),
        "unchanged pins must not be marked by_program: {:?}",
        func.cp_overrides
    );
}

/// `part_offers` (`uses_fit`) resolves function definitions held in the project when the library they came from is not
/// installed on this computer, instead of greying out fitting parts as missing a wired contact.
#[test]
fn part_offers_resolves_project_held_fndefs_not_in_installed_libraries() {
    use ew_schema::{ContactKind, FnRole, LibDocument};

    let (project, records, mut lib) = common::sample_records();
    let s0 = common::session_of(project.clone(), records.clone(), lib.clone());
    let q = s0.query();
    let (dev, own_copy, contact_def) = q
        .devices()
        .iter()
        .find_map(|(d, dev)| {
            let own = dev.own_part()?;
            let copy = q.parts().get(own.part.copy)?;
            let f = q.idx().functions_of_device(d).find(|&f| {
                let Some(func) = q.functions().get(f) else {
                    return false;
                };
                let Some(def) = q.fndefs().get(func.def) else {
                    return false;
                };
                func.role != FnRole::Main
                    && matches!(
                        def.item.contact_kind,
                        ContactKind::No | ContactKind::Nc | ContactKind::Co
                    )
                    && !q.idx().connected_cps_of_function(f).is_empty()
            })?;
            let def = q.fndefs().get(q.functions().get(f)?.def)?;
            Some((d, (**copy).clone(), (**def).clone()))
        })
        .expect("a sample device with a wired contact");
    drop(q);
    drop(s0);

    let colleague = ew_ids::Uuid::from_u128(0xc011_ea90_0000_4000_8000_0000_0000_0077);
    let mut col_def = contact_def.clone();
    col_def.library_id = Id::from_uuid(colleague);
    col_def.id = ew_ids::v5::lib_copy_id(colleague, col_def.item_id.as_uuid());
    let mut col_doc = LibDocument::Fndef(col_def);
    let hash = ew_format::library_copy_hash(&col_doc).expect("hash");
    if let LibDocument::Fndef(ref mut c) = col_doc {
        c.sha256 = ew_schema::Sha256(hash);
    }
    lib.push(col_doc);

    let mut col_part = own_copy;
    col_part.library_id = Id::from_uuid(colleague);
    col_part.item_id = Id::from_uuid(ew_ids::Uuid::from_u128(0xc011_ea90_0000_4000_8000_0000_0000_0078));
    col_part.id = ew_ids::v5::lib_copy_id(colleague, col_part.item_id.as_uuid());
    col_part.item.part_number = "K-COL-FIT".parse().expect("ident");
    for entry in &mut col_part.item.function_template {
        if entry.fndef.library == contact_def.library_id && entry.fndef.item == contact_def.item_id {
            entry.fndef.library = Id::from_uuid(colleague);
        }
    }
    let mut part_doc = LibDocument::Part(col_part);
    let hash = ew_format::library_copy_hash(&part_doc).expect("hash");
    if let LibDocument::Part(ref mut c) = part_doc {
        c.sha256 = ew_schema::Sha256(hash);
    }
    lib.push(part_doc);

    let s = common::session_of(project, records, lib);
    let target = PartTarget::Devices {
        devices: vec![dev.as_uuid()],
        mode: AssignMode::Own,
    };
    assert_eq!(
        offered(&s, &target, "K-COL-FIT"),
        Ok(()),
        "uses_fit must resolve project-held FnDefs from q.fndefs()"
    );
}
