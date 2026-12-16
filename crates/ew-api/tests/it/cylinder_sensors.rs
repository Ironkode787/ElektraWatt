// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cylinder sensors on their actuators (doc 11 §3.4) on the sample's -201M1, with a sensor part of one's own made
//! from the starter's: `sensor.add` mounts them and N-FL-6 draws their marks beside the cylinder and keeps them there,
//! `sensor.connect` plugs them into free inputs, and the refusals are whole and in words.

use ew_api::{AnyCommand, Session};
use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_schema::{Device, Dir4, Representation, SensorPosition};
use ew_units::Pt2;
use serde_json::{Value, json};

use crate::common;

fn run(s: &mut Session, name: &str, params: Value) -> ew_api::Receipt {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn refusal(s: &mut Session, name: &str, params: Value) -> String {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .expect_err("refused")
    .to_string()
}

fn notices(r: &ew_api::Receipt) -> Vec<String> {
    r.outcome.notices.iter().map(ew_api::Text::english).collect()
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).unwrap_or_else(|e| panic!("{tag}: {e:?}")))
}

fn tag(q: &Q, d: Id<Device>) -> String {
    ew_derive::short_tag(q, d)
}

/// A cylinder sensor of a library of one's own ("OWN-CYS-1", the starter's EW-GEN-CYS-1 under another number) with
/// what the project lacks to draw it on the sample's pages: its copy ID and the documents `sensor.add` embeds.
fn own_sensor(s: &Session) -> (String, Vec<Value>) {
    let starter = common::library_part(s, "EW-GEN-CYS-1");
    let mut copies = s
        .starter_embed_part(starter, "ew.iso.cylinder-sensor@qet10")
        .expect("the closure resolves")
        .map_or_else(Vec::new, |e| e.copies);
    let part = copies
        .iter_mut()
        .find(|d| d["part_number"] == "EW-GEN-CYS-1")
        .expect("the part's document");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0c01);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0c02);
    let id: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    part["id"] = json!(id.to_string());
    part["library_id"] = json!(library.to_string());
    part["item_id"] = json!(item.to_string());
    part["part_number"] = json!("OWN-CYS-1");
    let parsed = ew_schema::LibDocument::from_value(part.clone()).expect("a part document");
    part["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (id.to_string(), copies)
}

/// Adds sensors of one's own at `at` on `actuators`.
fn add(s: &mut Session, actuators: &[Id<Device>], at: Value) -> ew_api::Receipt {
    let (part, copies) = own_sensor(s);
    let actuators: Vec<String> = actuators.iter().map(ToString::to_string).collect();
    run(
        s,
        "sensor.add",
        json!({"actuators": actuators, "at": at, "part": part, "copies": copies}),
    )
}

/// The mark of a sensor: the representation of its mark function.
fn mark(q: &Q, sensor: Id<Device>) -> Representation {
    let f = ew_derive::mark_function(q, sensor).expect("a mark function");
    let r = q.idx().reps_of_function(f).next().expect("the mark is drawn");
    (**q.reps().get(r).expect("the mark")).clone()
}

/// The main representation of a device.
fn main_rep(q: &Q, d: Id<Device>) -> Representation {
    let r = (*q.get::<ew_derive::MainRep>(d)).expect("drawn");
    (**q.reps().get(r).expect("the representation")).clone()
}

/// The page box of a representation's graphics.
fn outline(q: &Q, rep: &Representation) -> (Pt2, Pt2) {
    let symbol = &q.symbols().get(rep.symbol).expect("its symbol").item;
    let grid = ew_derive::page_grid(q, rep.page);
    let (lo, hi) = symbol.graphic_bounds().expect("graphics");
    let corners: Vec<Pt2> = [lo, hi, Pt2::new(lo.x, hi.y), Pt2::new(hi.x, lo.y)]
        .into_iter()
        .map(|p| ew_derive::rep_point(rep, grid, p).expect("on the page"))
        .collect();
    let x = corners.iter().map(|p| p.x.0);
    let y = corners.iter().map(|p| p.y.0);
    (
        Pt2::new(ew_units::Nm(x.clone().min().unwrap()), ew_units::Nm(y.clone().min().unwrap())),
        Pt2::new(ew_units::Nm(x.max().unwrap()), ew_units::Nm(y.max().unwrap())),
    )
}

/// Ports A and B of a cylinder where its main representation draws them, with their directions.
fn ports(q: &Q, cylinder: Id<Device>) -> [(Pt2, Dir4); 2] {
    let rep = main_rep(q, cylinder);
    let symbol = &q.symbols().get(rep.symbol).expect("its symbol").item;
    let grid = ew_derive::page_grid(q, rep.page);
    let main = (*q.get::<ew_derive::MainFunction>(cylinder)).expect("a main function");
    [0, 1].map(|idx| {
        let (p, d) = ew_derive::rep_cp_end(&rep, symbol, grid, main, idx).expect("a port");
        (p, d.expect("a direction"))
    })
}

/// Rule 3 for the sensors of `cylinder`: each mark on the cylinder's page, wholly beyond its outline on the side
/// opposite port A, the retracted one across from port A and the extended one across from port B.
fn assert_beside(q: &Q, cylinder: Id<Device>, sensors: &[(SensorPosition, Id<Device>)]) {
    let rep = main_rep(q, cylinder);
    let (lo, hi) = outline(q, &rep);
    let [a, b] = ports(q, cylinder);
    for (at, sensor) in sensors {
        let m = mark(q, *sensor);
        assert_eq!(m.page, rep.page, "{at:?}");
        assert_eq!(m.arrangement.as_ref().map(|a| a.as_str()), Some("mark"));
        let (mlo, mhi) = outline(q, &m);
        let beyond = match a.1 {
            Dir4::Left => mlo.x > hi.x,
            Dir4::Right => mhi.x < lo.x,
            Dir4::Up => mlo.y > hi.y,
            _ => mhi.y < lo.y,
        };
        assert!(beyond, "{at:?}: the mark {mlo:?}..{mhi:?} beside the outline {lo:?}..{hi:?} away from {:?}", a.1);
        let port = match at {
            SensorPosition::Retracted => a.0,
            _ => b.0,
        };
        let across = if matches!(a.1, Dir4::Left | Dir4::Right) {
            m.pos.y == port.y
        } else {
            m.pos.x == port.x
        };
        if !matches!(at, SensorPosition::Intermediate(_)) {
            assert!(across, "{at:?}: the mark at {:?} across from its port at {port:?}", m.pos);
        }
    }
}

/// The sensors on an actuator by position.
fn mounted(q: &Q, actuator: Id<Device>) -> Vec<(SensorPosition, Id<Device>)> {
    ew_derive::sensors_of(q, actuator)
        .into_iter()
        .filter_map(|m| Some((m.at?, m.sensor)))
        .collect()
}

/// Rules 1, 2, 3, 4 and 11: two sensors of one's own on -201M1 are made with letter B and the cylinder's structure,
/// mounted at retracted and extended; their marks stand beside the cylinder away from port A, across from their
/// ports; they follow a plain move by the same distance and a turn to their derived place; a held position is
/// skipped with a notice and an intermediate one fills in.
#[test]
fn sensors_of_ones_own_stand_beside_their_cylinder_and_follow_it() {
    let mut s = common::sample();
    let m1 = device(&s, "-201M1");
    let r = add(&mut s, &[m1], json!(["extended", "retracted"]));
    let q = s.query();
    let sensors = mounted(&q, m1);
    assert_eq!(
        sensors.iter().map(|(at, _)| at.clone()).collect::<Vec<_>>(),
        [SensorPosition::Retracted, SensorPosition::Extended]
    );
    let tags: Vec<String> = sensors.iter().map(|(_, d)| tag(&q, *d)).collect();
    assert!(tags.iter().all(|t| t.starts_with("-201B")), "{tags:?}");
    assert_eq!(
        notices(&r),
        [format!(
            "Added {} (retracted) and {} (extended). Connect each to an input: Draw on an electrical page… to wire it, \
             or Plug into an input… where it plugs into a terminal or a hub.",
            tags[0], tags[1]
        )]
    );
    let structure = q.devices().get(m1).expect("-201M1").structure.clone();
    for (_, d) in &sensors {
        assert_eq!(q.devices().get(*d).expect("the sensor").structure, structure);
    }
    assert_beside(&q, m1, &sensors);
    // A plain move: the marks go by the same distance.
    let before: Vec<Pt2> = sensors.iter().map(|(_, d)| mark(&q, *d).pos).collect();
    let rep = main_rep(&q, m1).id;
    drop(q);
    run(&mut s, "rep.move", json!({"reps": [rep.to_string()], "delta": [7_937_500, -7_937_500]}));
    let q = s.query();
    for ((_, d), was) in sensors.iter().zip(&before) {
        let now = mark(&q, *d).pos;
        assert_eq!((now.x.0 - was.x.0, now.y.0 - was.y.0), (7_937_500, -7_937_500));
    }
    drop(q);
    // A turn: the marks go to their derived place, beside the turned cylinder.
    run(&mut s, "rep.transform", json!({"reps": [rep.to_string()], "rotate": 1}));
    let q = s.query();
    assert_beside(&q, m1, &sensors);
    drop(q);
    // The held positions are skipped, the intermediate one is added between them.
    let r = add(&mut s, &[m1], json!(["retracted", {"intermediate": 1}]));
    let q = s.query();
    let now = mounted(&q, m1);
    assert_eq!(now.len(), 3, "{now:?}");
    assert_eq!(now[1].0, SensorPosition::Intermediate(1));
    let english = notices(&r);
    assert!(
        english.contains(&format!("{} has {} at retracted already", tag(&q, m1), tags[0])),
        "{english:?}"
    );
    assert_beside(&q, m1, &now);
    drop(q);
    // Every position held: refused whole.
    let (part, copies) = own_sensor(&s);
    assert_eq!(
        refusal(
            &mut s,
            "sensor.add",
            json!({"actuators": [m1.to_string()], "at": ["extended"], "part": part, "copies": copies})
        ),
        "sensor.add: -201M1 holds a sensor at every position asked for"
    );
}

/// Rules 7, 8, 9 and 10: a sensor plugged into the first free input prints that input's address on its mark and gives
/// the input "the actuator's function text and the position"; an input that is not free is refused naming its sensor;
/// unplugging frees it and says so; a sensor not plugged is refused.
#[test]
fn a_plugged_sensor_prints_its_input_and_is_unplugged_in_words() {
    let mut s = common::sample();
    let m1 = device(&s, "-201M1");
    add(&mut s, &[m1], json!(["retracted", "extended"]));
    let q = s.query();
    let sensors = mounted(&q, m1);
    let (retracted, extended) = (sensors[0].1, sensors[1].1);
    let free = ew_derive::free_inputs(&q, None);
    let input = free.first().expect("the sample has a free input").clone();
    drop(q);
    let plug = |sensor: Id<Device>| json!({"sensors": [{"sensor": sensor.to_string(), "input": input.channel.to_string()}]});
    run(&mut s, "sensor.connect", plug(retracted));
    let q = s.query();
    let got = ew_derive::sensor_input(&q, retracted).expect("plugged");
    assert_eq!((got.channel, got.way), (input.channel, ew_derive::SensorWay::Plugged));
    let mark_fn = ew_derive::mark_function(&q, retracted).expect("the mark");
    let address = ew_derive::channel_address_text(&q, input.channel).expect("an address");
    assert_eq!(q.get::<ew_derive::PlcAddressText>(mark_fn).text.as_deref(), Some(address.as_str()));
    let texts = q.get::<ew_derive::ChannelTexts>(input.module);
    let function = texts
        .iter()
        .find(|(c, _)| *c == input.channel)
        .and_then(|(_, t)| t.function_text.as_ref())
        .map(|t| ew_derive::printed_text(&q, t).to_owned())
        .expect("the input's function text");
    assert!(function.ends_with(" retracted"), "{function}");
    assert!(!ew_derive::free_inputs(&q, None).iter().any(|f| f.channel == input.channel));
    let station = tag(&q, input.station);
    let held = tag(&q, retracted);
    drop(q);
    // Taken by the other sensor: refused in words.
    assert_eq!(
        refusal(&mut s, "sensor.connect", plug(extended)),
        format!("sensor.connect: {address} of {station} is not free: {held} is plugged into it")
    );
    // Unplugged: the input is free again, and the toast says so.
    let r = run(&mut s, "sensor.connect", json!({"sensors": [{"sensor": retracted.to_string()}]}));
    assert_eq!(notices(&r), [format!("Unplugged {held} from {address} of {station}")]);
    assert!(ew_derive::sensor_input(&s.query(), retracted).is_none());
    assert_eq!(
        refusal(&mut s, "sensor.connect", json!({"sensors": [{"sensor": retracted.to_string()}]})),
        format!("sensor.connect: {held} is not plugged into an input")
    );
}

/// Rule 12: the refusals of `sensor.add`, `device.link` of a senses link and `sensor.connect`, whole and in words.
#[test]
fn the_sensor_refusals_are_in_words() {
    let mut s = common::sample();
    let m1 = device(&s, "-201M1");
    let m2 = device(&s, "-201M2");
    let valve = device(&s, "-201K1-Q1");
    let (part, copies) = own_sensor(&s);
    let sensor_add = |actuator: Id<Device>, at: Value| {
        json!({"actuators": [actuator.to_string()], "at": at, "part": part, "copies": copies})
    };
    assert_eq!(
        refusal(&mut s, "sensor.add", sensor_add(valve, json!(["retracted"]))),
        "sensor.add: -201K1-Q1 is no actuator: a sensor is mounted on a cylinder, a gripper or a drive"
    );
    let intermediate_zero = refusal(&mut s, "sensor.add", sensor_add(m1, json!([{"intermediate": 0}])));
    assert!(intermediate_zero.contains("intermediate positions count from 1"), "{intermediate_zero}");
    let cylinder_part = s
        .query()
        .devices()
        .get(m1)
        .and_then(|d| d.parts.first().map(|u| u.part.copy))
        .expect("the cylinder's part");
    assert_eq!(
        refusal(
            &mut s,
            "sensor.add",
            json!({"actuators": [m1.to_string()], "at": ["retracted"], "part": cylinder_part.to_string()})
        ),
        "sensor.add: EW-GEN-CYL-1 has no cylinder sensor mark: choose a part whose Drawn as starts with the mark, \
         or add it in Parts"
    );
    run(&mut s, "sensor.add", sensor_add(m1, json!(["retracted"])));
    let q = s.query();
    let b1 = mounted(&q, m1)[0].1;
    let b1_tag = tag(&q, b1);
    drop(q);
    let link = |from: Id<Device>, to: Id<Device>, kind: &str, at: Option<Value>| {
        let mut p = json!({"from": from.to_string(), "to": to.to_string(), "kind": kind});
        if let Some(at) = at {
            p["at"] = at;
        }
        p
    };
    assert_eq!(
        refusal(&mut s, "device.link", link(b1, m2, "senses", None)),
        "device.link: a senses link names the position the sensor is mounted at: retracted, extended or intermediate n"
    );
    assert_eq!(
        refusal(&mut s, "device.link", link(valve, m2, "drives", Some(json!("retracted")))),
        "device.link: a position belongs to a senses link only"
    );
    assert_eq!(
        refusal(&mut s, "device.link", link(b1, m2, "senses", Some(json!("extended")))),
        format!("device.link: {b1_tag} is mounted on -201M1 already")
    );
    assert_eq!(
        refusal(&mut s, "device.link", link(valve, m1, "senses", Some(json!("extended")))),
        "device.link: -201K1-Q1 is no cylinder sensor: only a device whose main function is the cylinder sensor mark \
         is mounted on an actuator"
    );
    assert_eq!(
        refusal(&mut s, "sensor.connect", json!({"sensors": [{"sensor": m1.to_string()}]})),
        "sensor.connect: -201M1 is no cylinder sensor: only a sensor with the cylinder sensor mark is plugged here"
    );
}

/// Rule 13: deleting a sensor deletes its link and frees its input.
#[test]
fn a_deleted_sensor_frees_its_input() {
    let mut s = common::sample();
    let m1 = device(&s, "-201M1");
    add(&mut s, &[m1], json!(["retracted"]));
    let q = s.query();
    let b1 = mounted(&q, m1)[0].1;
    let input = ew_derive::free_inputs(&q, None)[0].clone();
    drop(q);
    run(
        &mut s,
        "sensor.connect",
        json!({"sensors": [{"sensor": b1.to_string(), "input": input.channel.to_string()}]}),
    );
    run(&mut s, "edit.delete", json!({"targets": [{"kind": "device", "id": b1.to_string()}]}));
    let q = s.query();
    assert!(mounted(&q, m1).is_empty());
    assert!(ew_derive::free_inputs(&q, None).iter().any(|f| f.channel == input.channel));
}
