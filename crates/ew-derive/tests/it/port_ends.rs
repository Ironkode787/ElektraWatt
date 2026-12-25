// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an end of a pneumatic part is (doc 11 §2.8) on a circuit of parts a person made: a valve, two flow controls and
//! a cylinder. The part's word for a port makes the line at it a joint or a tube, and every list follows.

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{
    ActuatorRows, AirRows, DevicePartLines, FluidTubes, LineSource, NotProposed, PortEnd, PortSize, Q,
    TubeRows, joints,
    layout::{Unplaced, on_parents},
    mounted_port, port_mounted, port_name, tube_ends, tube_tag,
};
use ew_schema::{FluidPortData, PortConnection};
use ew_units::Nm;
use serde_json::{Value, json};

const VALVE: u128 = 0x800;
const CYL: u128 = 0x801;
const FLOW: u128 = 0x802;
const GAUGE: u128 = 0x803;
const SILENCER: u128 = 0x804;
const CYL_PART: u128 = 0x810;
const FLOW_PART: u128 = 0x811;
const GAUGE_PART: u128 = 0x812;
const SILENCER_PART: u128 = 0x813;
const FITTING_PART: u128 = 0x814;
const AIR: u128 = 0x820;
const PAGE: u128 = 0x10;

const Q1: u128 = 0x900;
const M1: u128 = 0x901;
const R1: u128 = 0x902;
const R2: u128 = 0x903;
const P1: u128 = 0x904;
const X1: u128 = 0x905;

/// The lines: port 4 to -R1, -R1 to A, port 2 to -R2, -R2 to B, the gauge at -R1's port 1, the silencer at port 3.
const L4: u128 = 0xb00;
const LA: u128 = 0xb01;
const L2: u128 = 0xb02;
const LB: u128 = 0xb03;
const LX: u128 = 0xb05;

fn port(idx: u16, designation: &str, role: &str) -> Value {
    json!({"idx": idx, "designation": designation, "discipline": "pneumatic", "port_role": role})
}

fn at(n: u128, idx: u16) -> Value {
    json!({"cp": [uid(n + 0x100), idx]})
}

fn mm(n: i64) -> i64 {
    n * 1_000_000
}

/// The circuit, the flow controls' port data `flow` and the silencer's `silencer`; the two tubes to the valve are 1 m
/// long, and nothing is typed on a line at the cylinder.
fn circuit(flow: Value, silencer: Value) -> Fx {
    let mut fx = Fx::new();
    let mut def = |n: u128, category: [&str; 3], kind: &str, cps: Value, model: Value| {
        let mut item = json!({"meta": {}, "category": category, "contact_kind": kind, "cps": cps});
        if !model.is_null() {
            item["valve_model"] = json!({"sections": [{"positions": model}]});
        }
        fx.lib_item("fndef", n, item);
    };
    let path = |from: u16, to: u16| json!({"flow": {"from": from, "to": to}});
    def(
        VALVE,
        ["ValveDirectional", "Test", "Test"],
        "valve",
        json!([
            port(0, "1", "supply1"),
            port(1, "2", "working2"),
            port(2, "3", "exhaust3"),
            port(3, "4", "working4")
        ]),
        json!([{"label": "a", "paths": [path(0, 3), path(1, 2)]}, {"label": "b", "paths": [path(0, 1)]}]),
    );
    def(
        CYL,
        ["CylinderFluid", "Cylinder", "Test"],
        "pole",
        json!([port(0, "A", "consumer"), port(1, "B", "consumer")]),
        Value::Null,
    );
    // A category of one's own: nothing asks for it.
    let two = json!([port(0, "1", "generic"), port(1, "2", "generic")]);
    let open = json!([{"label": "0", "paths": [{"open": {"a": 0, "b": 1}}]}]);
    def(FLOW, ["Own", "Own", "Test"], "pole", two, open);
    let one = json!([port(0, "1", "generic")]);
    def(GAUGE, ["Own", "Gauge", "Test"], "pole", one.clone(), Value::Null);
    def(
        SILENCER,
        ["FluidFitting", "Silencer", "Test"],
        "pole",
        one,
        Value::Null,
    );
    for (n, number, fluid) in [
        (
            CYL_PART,
            "OWN-CYL",
            json!({"ports": [{"designation": "A", "thread": "G1/8"}, {"designation": "B", "thread": "G1/8"}],
                   "cylinder": {"piston": mm(32), "rod": mm(12), "stroke": mm(100), "acting": "double"}}),
        ),
        (FLOW_PART, "OWN-FCV-7", json!({"ports": flow})),
        (
            GAUGE_PART,
            "OWN-GAU",
            json!({"ports": [{"designation": "1", "connection": "external_thread", "thread": "G1/8"}]}),
        ),
        (SILENCER_PART, "OWN-SIL", json!({"ports": [silencer]})),
        (
            FITTING_PART,
            "OWN-FIT",
            json!({"fitting": {"port_thread": "G1/8", "tube_od": mm(6)}}),
        ),
    ] {
        fx.lib_item(
            "part",
            n,
            json!({
                "meta": {}, "kind": "device", "part_number": number, "sections": {"fluid": fluid},
                "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            }),
        );
    }
    fx.push(json!({
        "$k": "medium", "id": uid(AIR), "name": {"en": "Compressed air"}, "p_nom": "6",
        "default_tube": {"od": mm(6), "id": mm(4)}, "colour": ["BU"],
    }));
    fx.project_set("settings", json!({"fluid": {"line_tags": "page_counter"}}));
    fx.page(PAGE, 1, None, "fluid", &[], "fluid");
    for (n, letter, counter, def, part) in [
        (Q1, "Q", 1, VALVE, None),
        (M1, "M", 1, CYL, Some(CYL_PART)),
        (R1, "R", 1, FLOW, Some(FLOW_PART)),
        (R2, "R", 2, FLOW, Some(FLOW_PART)),
        (P1, "P", 1, GAUGE, Some(GAUGE_PART)),
        (X1, "X", 1, SILENCER, Some(SILENCER_PART)),
    ] {
        fx.device(n, letter, Some(counter))
            .function(n + 0x100, Some(n), def, true);
        if let Some(p) = part {
            fx.record(n)["parts"] = json!([{"part": {"copy": uid(p)}, "qty": "1"}]);
        }
    }
    let metre = json!({"length": {"manual": mm(1000)}});
    let bare = json!({});
    for (i, (n, a, b, fluid)) in [
        (L4, at(Q1, 3), at(R1, 0), &metre),
        (LA, at(R1, 1), at(M1, 0), &bare),
        (L2, at(Q1, 1), at(R2, 0), &metre),
        // Drawn from the cylinder: the end that goes in is found at either end.
        (LB, at(M1, 1), at(R2, 1), &bare),
        (LX, at(Q1, 2), at(X1, 0), &bare),
    ]
    .into_iter()
    .enumerate()
    {
        fx.push(
            json!({"$k": "connection", "id": uid(n), "page": uid(PAGE), "a": a, "b": b,
            "kind": {"fluid": fluid}, "number": {"assigned": {"counter": i + 1}}}),
        );
    }
    fx.push(json!({"$k": "medium_def", "id": uid(0xc00), "at": at(Q1, 0), "medium": uid(AIR)}));
    fx
}

fn threads(connection: Option<&str>) -> Value {
    let mut two = json!({"designation": "2", "thread": "G1/8"});
    if let Some(c) = connection {
        two["connection"] = json!(c);
    }
    json!([{"designation": "1", "push_in_od": mm(6)}, two])
}

fn silencer() -> Value {
    json!({"designation": "1", "thread": "G1/8"})
}

/// What the lists say of the circuit `m`: the tubes' numbers, the actuator's Tubes, the open and the listed ends at the
/// cylinder and at the flow controls, and whether the air figure lacks a tube's length.
fn said(m: &ew_model::Model) -> (Vec<String>, String, Vec<String>, bool) {
    let q = Q::new(m);
    let tubes = q.get::<TubeRows>(()).iter().map(|r| r.tag.clone()).collect();
    let actuators = q
        .get::<ActuatorRows>(())
        .iter()
        .map(|r| r.tube_words(&q, &ew_derive::short_names(&q)).english())
        .collect();
    let (open, listed) = tube_ends(&q, &[]);
    let not_valve = |p: &String| !p.starts_with("-?Q1");
    let mut ends: Vec<String> = (open.into_iter().map(|e| e.port))
        .chain(listed.into_iter().map(|l| l.port))
        .filter(not_valve)
        .collect();
    ends.sort();
    let air = q.get::<AirRows>(()).actuators[&id(M1)].approx;
    (tubes, actuators, ends, air)
}

/// Rules 5, 6, 8 and 9: a flow control whose port 2 is an external thread stands in the cylinder's port. Its line there
/// is a joint: two tubes in all, no end at the cylinder asks for a fitting, the
/// air is that of the two tubes, and the cylinder's port has the tube behind the flow control. The same part without
/// the word, or said to have an internal thread, is one in the line: four tubes, as before.
#[test]
fn an_external_thread_makes_the_line_to_the_cylinder_a_joint_in_every_list() {
    let m = circuit(threads(Some("external_thread")), silencer()).build();
    assert_eq!(
        said(&m),
        (
            vec!["1.1".to_owned(), "1.3".to_owned()],
            "A 1.1 6×4, B 1.3 6×4".to_owned(),
            vec![],
            false
        )
    );
    let q = Q::new(&m);
    let named: Vec<(String, String)> = joints(&q)
        .iter()
        .map(|j| (port_name(&q, j.end), ew_derive::cp_label(&q, j.port)))
        .collect();
    let want = [("2", "-?M1:A"), ("2", "-?M1:B"), ("1", "-?Q1:3")];
    assert_eq!(named, want.map(|(a, b)| (a.to_owned(), b.to_owned())));
    let stands = mounted_port(&q, id(R2)).map(|p| ew_derive::cp_label(&q, p));
    assert_eq!(
        stands.as_deref(),
        Some("-?M1:B"),
        "held by the port, though it has a tube"
    );
    assert_eq!(tube_tag(&q, id(LA)), "", "no number on the page that no list has");

    for word in [None, Some("internal_thread")] {
        let (tubes, actuators, ends, approx) = said(&circuit(threads(word), silencer()).build());
        assert_eq!(tubes, ["1.1", "1.2", "1.3", "1.4"], "{word:?}");
        assert_eq!(actuators, "A 1.2 6×4, B 1.4 6×4", "{word:?}");
        assert_eq!(ends, ["-?M1:A", "-?M1:B", "-?R1:2", "-?R2:2"], "{word:?}");
        assert!(approx, "{word:?}: two tubes without a length");
    }
}

/// Rule 9, in a cabinet: what stands in a port of another device is held by it, whatever its part says of its mounting:
/// a flow control in a cylinder's port and in a valve's, a gauge and a silencer of one's own whose parts say nothing.
/// None of them waits for a place and each is listed with its port. On a tube, or placed by a person, the same gauge is
/// a device of the cabinet as before.
#[test]
fn what_stands_in_a_port_waits_for_no_place_in_the_cabinet() {
    const CAB: u128 = 0x40;
    const SPACE: u128 = 0x41;
    let held = |change: &dyn Fn(&mut Fx)| {
        let mut fx = circuit(threads(Some("external_thread")), silencer());
        fx.node(CAB, "location", "CAB", None);
        fx.push(json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(CAB)}));
        for d in [Q1, M1, R1, R2, P1, X1] {
            fx.record(d)["structure"] = json!({"location": uid(CAB)});
        }
        // R2 stands in the valve's port 1, the gauge in the cylinder's port B.
        fx.record(L2)["a"] = at(R2, 1);
        fx.record(L2)["b"] = at(Q1, 1);
        fx.record(L2)["kind"]["fluid"] = json!({});
        fx.record(LB)["b"] = at(P1, 0);
        change(&mut fx);
        let m = fx.build();
        let q = Q::new(&m);
        let tag_of = |d| ew_derive::short_tag(&q, d).replace('?', "");
        let mut waits: Vec<String> = (q.get::<Unplaced>(id(SPACE)).iter())
            .map(|w| tag_of(w.device))
            .collect();
        waits.sort();
        let on: Vec<String> = (on_parents(&q, id(SPACE)).iter())
            .map(|(d, _, on)| {
                let on = ew_derive::text::on_device(&q, on, &ew_derive::short_names(&q)).english();
                format!("{} {}", tag_of(*d), on.replace('?', ""))
            })
            .collect();
        (waits, on)
    };
    let (waits, on) = held(&|_| {});
    assert_eq!(waits, ["-Q1"], "the valve alone is placed");
    assert_eq!(
        on,
        [
            "-P1 in port -M1:B",
            "-R1 in port -M1:A",
            "-R2 in port -Q1:2",
            "-X1 in port -Q1:3"
        ]
    );
    let (waits, on) = held(&|fx| fx.record(LB)["kind"]["fluid"] = json!({"length": {"manual": mm(300)}}));
    assert_eq!(waits, ["-P1", "-Q1"], "a gauge on a tube");
    assert_eq!(on.len(), 3);
    let (waits, on) = held(&|fx| {
        let identity = json!({"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]});
        fx.device(0x45, "U", Some(1));
        fx.push(json!({"$k": "enclosure", "id": uid(0x44), "space": uid(SPACE), "device": uid(0x45), "pose": identity.clone()}));
        fx.push(
            json!({"$k": "mounting_surface", "id": uid(0x42), "enclosure": uid(0x44), "kind": "plate",
            "frame": identity}),
        );
        fx.push(
            json!({"$k": "placement", "id": uid(0x43), "device": uid(P1), "carrier": {"surface": uid(0x42)},
            "pose": {"t": [mm(100), mm(100), 0], "q": [1_000_000_000, 0, 0, 0]}}),
        );
    });
    assert_eq!(
        (waits, on.len()),
        (vec!["-Q1".to_owned()], 3),
        "a gauge with a place"
    );
}

/// Rule 5: what a person sets on the line makes it a tube again, and so does a second end that goes in (rule 7); a line
/// to a tee is none. A gauge of one's own joins as a flow control does.
#[test]
fn a_joint_is_one_end_that_goes_in_a_port_of_another_device_and_nothing_set_on_the_line() {
    let joint = |change: &dyn Fn(&mut Fx)| {
        let mut fx = circuit(threads(Some("external_thread")), silencer());
        change(&mut fx);
        let m = fx.build();
        let q = Q::new(&m);
        port_mounted(&q, q.connections().get(id(LA)).expect("the line")).is_some()
    };
    assert!(joint(&|_| {}));
    let fluid = |v: Value| move |fx: &mut Fx| fx.record(LA)["kind"]["fluid"] = v.clone();
    assert!(!joint(&fluid(json!({"tube": {"od": mm(6)}}))));
    assert!(!joint(&fluid(json!({"length": {"manual": mm(300)}}))));
    // A fitting set for the tube stays counted when the part's word comes later; on a silencer's line, whose part says
    // nothing, it is read as it always was.
    let fitted = json!({"fitting_b": {"copy": uid(FITTING_PART)}});
    assert!(!joint(&fluid(fitted.clone())));
    let mut fx = circuit(threads(Some("external_thread")), silencer());
    fx.record(LA)["kind"]["fluid"] = fitted.clone();
    fx.record(LX)["kind"]["fluid"] = fitted;
    let m = fx.build();
    let q = Q::new(&m);
    let fittings = (q.get::<DevicePartLines>(id(M1)).iter())
        .filter(|l| l.source == LineSource::Fitting)
        .count();
    assert_eq!(fittings, 1, "in the parts list");
    assert!(port_mounted(&q, q.connections().get(id(LX)).expect("the silencer's line")).is_some());
    assert!(!joint(&|fx| fx.record(LA)["number"] = json!({"frozen": "S1"})));
    assert!(joint(&|fx| fx.record(LA)["a"] = at(P1, 0)), "the gauge");
    assert!(!joint(&|fx| {
        fx.record(LA)["a"] = at(P1, 0);
        fx.record(LA)["b"] = at(R1, 1);
    }));
    assert!(!joint(&|fx| {
        fx.record(LA)["a"] = at(R1, 0);
        fx.record(LA)["b"] = at(R1, 1);
    }));
    assert!(!joint(&|fx| {
        fx.push(
            json!({"$k": "junction", "id": uid(0xa00), "page": uid(PAGE), "at": [0, 0], "style": "dot",
            "sequence": [uid(LA)]}),
        );
        fx.record(LA)["b"] = json!({"junction": uid(0xa00)});
    }));
}

/// Rule 2: a silencer's port goes in as its function says, a stem where its part gives a push-in size; the part's word
/// wins over that, and a silencer with an internal thread stands on a tube.
#[test]
fn a_parts_word_wins_over_its_function() {
    let read = |port: Value| {
        let m = circuit(threads(None), port).build();
        let q = Q::new(&m);
        let tube = q.get::<FluidTubes>(()).iter().any(|t| t.id == id(LX));
        let listed = (tube_ends(&q, &[]).1.iter()).any(|l| l.why == NotProposed::ScrewsIn);
        assert!(!listed, "a joint has no end");
        let pushed = joints(&q)
            .iter()
            .find(|j| j.end.function == id(X1 + 0x100))
            .map(|j| j.pushed);
        (tube, pushed)
    };
    assert_eq!(read(silencer()), (false, Some(false)));
    assert_eq!(read(json!({"designation": "1"})), (false, Some(false)));
    assert_eq!(
        read(json!({"designation": "1", "push_in_od": mm(6)})),
        (false, Some(true))
    );
    let said = |c: &str| json!({"designation": "1", "thread": "G1/8", "push_in_od": mm(6), "connection": c});
    assert_eq!(read(said("internal_thread")), (true, None));
    assert_eq!(read(said("external_thread")), (false, Some(false)));
    assert_eq!(
        read(said("flange")),
        (false, Some(true)),
        "a newer word is read as absent"
    );
}

/// Rules 1 to 3: the word's size alone is read, and what goes together with what.
#[test]
fn the_word_of_a_port_picks_its_size() {
    let read = |v: Value, closes: bool| {
        let mut port = json!({"designation": "2"});
        for (k, x) in v.as_object().expect("members") {
            port[k] = x.clone();
        }
        let data: FluidPortData = serde_json::from_value(port).expect("a port");
        let e = PortEnd::read(Some(&data), closes);
        (e.said, e.size())
    };
    let thread = |t: &str| PortSize::Thread(t.to_owned());
    let all = json!({"thread": "g1/8", "push_in_od": mm(6), "barb_id": mm(4)});
    let with = |c: &str| {
        let mut v = all.clone();
        v["connection"] = json!(c);
        read(v, false).1.expect("a size")
    };
    assert_eq!(with("internal_thread"), thread("G1/8"));
    assert_eq!(
        with("external_thread"),
        PortSize::ExternalThread("G1/8".to_owned())
    );
    assert_eq!(with("push_in"), PortSize::PushIn(Nm(mm(6))));
    assert_eq!(with("stem"), PortSize::Stem(Nm(mm(6))));
    assert_eq!(with("barb"), PortSize::Barb(Nm(mm(4))));
    assert_eq!(with("stem").counterpart(), Some(PortSize::PushIn(Nm(mm(6)))));
    assert_eq!(with("external_thread").counterpart(), Some(thread("G1/8")));
    assert_eq!(with("barb").counterpart(), None);
    // Without a word the push-in size counts before the thread.
    assert_eq!(
        read(all.clone(), false),
        (false, Some(PortSize::PushIn(Nm(mm(6)))))
    );
    assert_eq!(read(json!({"thread": "M5"}), false), (false, Some(thread("M5"))));
    assert_eq!(
        read(json!({"connection": "external_thread", "push_in_od": 1}), false),
        (true, None)
    );
    let none = PortEnd::read(None, true);
    assert_eq!(
        (none.what.clone(), none.size()),
        (Some(PortConnection::ExternalThread), None)
    );
    assert_eq!(PortEnd::read(None, false), PortEnd::default());
}
