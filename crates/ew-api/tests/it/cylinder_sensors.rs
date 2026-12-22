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
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("{tag}: {e:?}")),
    )
}

/// The sample without the four sensors of its machine and the input module two of them plug into, so that its
/// cylinders take the sensors of these tests.
fn sample() -> Session {
    let mut s = common::sample();
    let targets: Vec<Value> = ["-201B1", "-201B2", "-201B3", "-201B4", "-201K1-K1"]
        .iter()
        .map(|t| json!({"kind": "device", "id": device(&s, t).to_string()}))
        .collect();
    run(&mut s, "edit.delete", json!({"targets": targets}));
    s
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
    // The sample holds the starter's sensor (its machine's sensors): its copy is the document to make one's own from.
    if !copies.iter().any(|d| d["part_number"] == "EW-GEN-CYS-1") {
        let held = (common::sample_records().2.into_iter())
            .map(|d| serde_json::to_value(d).expect("a document"))
            .find(|d| d["part_number"] == "EW-GEN-CYS-1")
            .expect("the sample's sensor part");
        copies.push(held);
    }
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

/// The EW-POT-009 findings ("has no wire") of the check that name the sensor tagged `sensor_tag`, in English.
fn unwired_pins(s: &Session, sensor_tag: &str) -> Vec<String> {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-POT-009")
        .map(|f| ew_checks::render(f, "en-GB"))
        .filter(|t| t.contains(sensor_tag))
        .collect()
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
        Pt2::new(
            ew_units::Nm(x.clone().min().unwrap()),
            ew_units::Nm(y.clone().min().unwrap()),
        ),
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
        assert!(
            beyond,
            "{at:?}: the mark {mlo:?}..{mhi:?} beside the outline {lo:?}..{hi:?} away from {:?}",
            a.1
        );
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
            assert!(
                across,
                "{at:?}: the mark at {:?} across from its port at {port:?}",
                m.pos
            );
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
    let mut s = sample();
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
    // They stand where their cylinder stands and store no structure of their own (rule 14).
    let slots = |d: Id<Device>| q.get::<ew_derive::StructureOf>(d).designation(|_| true);
    for (_, d) in &sensors {
        assert_eq!(slots(*d), slots(m1));
        assert_eq!(
            q.devices().get(*d).expect("the sensor").structure,
            ew_schema::StructureAssignment::default()
        );
    }
    assert_beside(&q, m1, &sensors);
    // A plain move: the marks go by the same distance.
    let before: Vec<Pt2> = sensors.iter().map(|(_, d)| mark(&q, *d).pos).collect();
    let rep = main_rep(&q, m1).id;
    drop(q);
    run(
        &mut s,
        "rep.move",
        json!({"reps": [rep.to_string()], "delta": [7_937_500, -7_937_500]}),
    );
    let q = s.query();
    for ((_, d), was) in sensors.iter().zip(&before) {
        let now = mark(&q, *d).pos;
        assert_eq!((now.x.0 - was.x.0, now.y.0 - was.y.0), (7_937_500, -7_937_500));
    }
    drop(q);
    // A turn: the marks go to their derived place, beside the turned cylinder.
    run(
        &mut s,
        "rep.transform",
        json!({"reps": [rep.to_string()], "rotate": 1}),
    );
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

/// Rules 2, 7, 8, 9 and 10: a sensor plugged into the first free input prints that input's address on its mark and
/// gives the input "the actuator's function text and the position", its card's cell the sensor on a line of its own;
/// its mark takes none of the part's pins, so the plugged sensor has no pin without a wire; an input that is not free
/// is refused naming its sensor; unplugging frees it and says so; a sensor not plugged is refused.
#[test]
fn a_plugged_sensor_prints_its_input_and_is_unplugged_in_words() {
    let mut s = sample();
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
    assert_eq!(
        (got.channel, got.way),
        (input.channel, ew_derive::SensorWay::Plugged)
    );
    let mark_fn = ew_derive::mark_function(&q, retracted).expect("the mark");
    let address = ew_derive::channel_address_text(&q, input.channel).expect("an address");
    assert_eq!(
        q.get::<ew_derive::PlcAddressText>(mark_fn).text.as_deref(),
        Some(address.as_str())
    );
    let texts = q.get::<ew_derive::ChannelTexts>(input.module);
    let function = texts
        .iter()
        .find(|(c, _)| *c == input.channel)
        .and_then(|(_, t)| t.function_text.as_ref())
        .map(|t| ew_derive::printed_text(&q, t).to_owned())
        .expect("the input's function text");
    assert!(function.ends_with(" retracted"), "{function}");
    // The input's cell of the card drawn in one row: the sensor and its mark's place on a line of their own, so that the
    // cell holds its lines at their size, then the input's text.
    let held = tag(&q, retracted);
    let place = (q.idx().reps_of_function(mark_fn).next())
        .and_then(|r| ew_derive::rep_place_text(&q, r))
        .expect("the mark's place");
    let cells: Vec<String> = (q.pages().iter())
        .flat_map(|(page, _)| {
            let slots = q.get::<ew_api::output::PageSlotsOf>(page);
            (slots.iter())
                .flat_map(|(_, _, pins)| pins.iter().filter_map(|p| p.cell.clone()))
                .collect::<Vec<_>>()
        })
        .filter(|c| c.contains(&held))
        .collect();
    assert_eq!(cells, [format!("{held} ({place})\n{function}")]);
    assert!(
        !ew_derive::free_inputs(&q, None)
            .iter()
            .any(|f| f.channel == input.channel)
    );
    assert!(
        q.get::<ew_derive::FunctionCps>(mark_fn).is_empty(),
        "the mark has no pin"
    );
    let station = tag(&q, input.station);
    drop(q);
    assert_eq!(unwired_pins(&s, &held), Vec::<String>::new());
    // Taken by the other sensor: refused in words.
    assert_eq!(
        refusal(&mut s, "sensor.connect", plug(extended)),
        format!("sensor.connect: {address} of {station} is not free: {held} is plugged into it")
    );
    // Unplugged: the input is free again, and the toast says so.
    let r = run(
        &mut s,
        "sensor.connect",
        json!({"sensors": [{"sensor": retracted.to_string()}]}),
    );
    assert_eq!(
        notices(&r),
        [format!("Unplugged {held} from {address} of {station}")]
    );
    assert!(ew_derive::sensor_input(&s.query(), retracted).is_none());
    assert_eq!(
        refusal(
            &mut s,
            "sensor.connect",
            json!({"sensors": [{"sensor": retracted.to_string()}]})
        ),
        format!("sensor.connect: {held} is not plugged into an input")
    );
}

/// EW-POT-009 counts the pin of an input a cylinder sensor is plugged into as connected (rule 7: the plug is its
/// connection): four sensors plugged into the inputs of -104A1 leave no finding on the card, while an input of the same
/// card whose typed target is no sensor still wants its wire.
#[test]
fn a_plugged_input_s_pin_needs_no_wire() {
    let mut s = sample();
    let (m1, m2) = (device(&s, "-201M1"), device(&s, "-201M2"));
    add(&mut s, &[m1, m2], json!(["retracted", "extended"]));
    let q = s.query();
    let sensors: Vec<Uuid> = [m1, m2]
        .iter()
        .flat_map(|a| mounted(&q, *a))
        .map(|(_, d)| d.as_uuid())
        .collect();
    drop(q);
    let station = device(&s, "-104A1");
    let (cmd, pairs) = s
        .plug_into_station(&sensors, station.as_uuid())
        .expect("free inputs");
    assert_eq!(pairs.len(), 4, "{pairs:?}");
    s.execute(&cmd).expect("plugged");
    assert_eq!(unwired_pins(&s, "-104A1-A1:"), Vec::<String>::new());
    let q = s.query();
    let free = (ew_derive::free_inputs(&q, None).into_iter())
        .find(|f| f.station == station)
        .expect("a free input of -104A1");
    let cylinder = (q.functions().iter())
        .find(|(_, f)| f.device == Some(m1))
        .map(|(id, _)| id)
        .expect("-201M1's function");
    drop(q);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [free.channel.to_string()], "path": "target", "value": cylinder.to_string()}),
    );
    assert_eq!(
        unwired_pins(&s, "-104A1-A1:").len(),
        1,
        "{:?}",
        unwired_pins(&s, "-104A1-A1:")
    );
}

/// Rules 2, 6, 8 and 10, wired: a sensor of -201M1 whose electrical symbol is drawn beside a free input's pin and wired
/// to it reaches that input, its way wired: its mark prints the input's address, its Input row the address, the
/// place of its electrical symbol and "wired"; once its supply is wired too no pin of it lacks a wire; and it is
/// plugged in only with its drawing going.
#[test]
fn a_wired_sensor_reaches_its_input_through_its_wires() {
    let mut s = sample();
    let m1 = device(&s, "-201M1");
    add(&mut s, &[m1], json!(["retracted"]));
    let q = s.query();
    let b1 = mounted(&q, m1)[0].1;
    let electrical = ew_derive::electrical_function(&q, b1).expect("an electrical function");
    let signal = (q.get::<ew_derive::FunctionCps>(electrical).iter())
        .find(|c| c.designation == "BK")
        .map(|c| c.idx)
        .expect("the signal pin BK");
    // The first free input whose pin is drawn, the card that draws it, and the symbol -104B1 is drawn with.
    let (input, pin, card) = ew_derive::free_inputs(&q, None)
        .into_iter()
        .find_map(|i| {
            let binding = q.table::<ew_schema::Channel>().get(i.channel)?.binding.clone();
            let Some(ew_schema::Endpoint::Cp(f, idx)) = binding else {
                return None;
            };
            let rep = ew_derive::cp_rep(&q, f, idx)?;
            Some((i, (f, idx), (**q.reps().get(rep)?).clone()))
        })
        .expect("a free input with a drawn pin");
    let symbol = main_rep(&q, device(&s, "-104B1")).symbol;
    let folio = q
        .pages()
        .get(card.page)
        .map(|p| ew_derive::folio_label(p))
        .expect("the page");
    drop(q);
    let page = card.page.to_string();
    // 24 steps of the page's grid away from the card, on its grid.
    let grid = s.page_grid(&folio).expect("the page's grid");
    let away = grid.num_nm * 24 / grid.den;
    run(
        &mut s,
        "device.place",
        json!({"page": page, "symbol": symbol.to_string(),
            "pos": [card.pos.x.0 + away, card.pos.y.0 + away],
            "target": {"existing_function": {"function": electrical.to_string()}}}),
    );
    run(
        &mut s,
        "connection.draw",
        json!({"page": page, "a": {"cp": {"function": electrical.to_string(), "idx": signal}},
            "b": {"cp": {"function": pin.0.to_string(), "idx": pin.1}}}),
    );
    let q = s.query();
    let got = ew_derive::sensor_input(&q, b1).expect("wired to an input");
    assert_eq!(
        (got.channel, got.way),
        (input.channel, ew_derive::SensorWay::Wired)
    );
    let mark_fn = ew_derive::mark_function(&q, b1).expect("the mark");
    assert_eq!(
        q.get::<ew_derive::PlcAddressText>(mark_fn).text.as_deref(),
        Some(input.address.as_str())
    );
    let place = (q.idx().reps_of_function(electrical).min())
        .and_then(|r| ew_derive::rep_place_text(&q, r))
        .expect("the electrical symbol's place");
    let b1_tag = tag(&q, b1);
    drop(q);
    let sheet = s.property_sheet(&[b1.as_uuid()]);
    let row = (sheet.sections.iter().flat_map(|x| &x.rows))
        .find(|r| r.key == "device/derived.sensor_input")
        .expect("the Input row");
    let words: Vec<String> = row.words.iter().map(ew_api::Text::english).collect();
    assert_eq!(words.join(""), format!("{} ({place}), wired", input.address));
    // Its supply: BN to an L+ of the cards on the page, BU to an M. Its pins are its electrical function's alone (the
    // mark takes none), so with these two wires and the signal's no pin of the sensor is left without a wire.
    let q = s.query();
    let station_pin = |designation: &str| {
        (q.functions().iter())
            .find_map(|(f, _)| {
                let cps = q.get::<ew_derive::FunctionCps>(f);
                let idx = cps.iter().find(|c| c.designation == designation)?.idx;
                let rep = ew_derive::cp_rep(&q, f, idx)?;
                (q.reps().get(rep)?.page == card.page).then_some((f, idx))
            })
            .unwrap_or_else(|| panic!("a drawn {designation} on the card's page"))
    };
    let own_pin = |designation: &str| {
        (q.get::<ew_derive::FunctionCps>(electrical).iter())
            .find(|c| c.designation == designation)
            .map(|c| c.idx)
            .unwrap_or_else(|| panic!("the sensor's {designation}"))
    };
    let supply = [
        (own_pin("BN"), station_pin("L+")),
        (own_pin("BU"), station_pin("M")),
    ];
    drop(q);
    let before = unwired_pins(&s, &b1_tag);
    assert!(
        before.iter().any(|t| t.contains("BN")) && before.iter().any(|t| t.contains("BU")),
        "{before:?}"
    );
    for (own, (f, idx)) in supply {
        run(
            &mut s,
            "connection.draw",
            json!({"page": page, "a": {"cp": {"function": electrical.to_string(), "idx": own}},
                "b": {"cp": {"function": f.to_string(), "idx": idx}}}),
        );
    }
    assert_eq!(unwired_pins(&s, &b1_tag), Vec::<String>::new());
    let free = ew_derive::free_inputs(&s.query(), None)[0].channel;
    assert_eq!(
        refusal(
            &mut s,
            "sensor.connect",
            json!({"sensors": [{"sensor": b1.to_string(), "input": free.to_string()}]})
        ),
        format!(
            "sensor.connect: {b1_tag} is drawn on page {folio}: choose Plug in instead… to remove its drawing"
        )
    );
}

/// Rule 12: the refusals of `sensor.add`, `device.link` of a senses link and `sensor.connect`, whole and in words.
#[test]
fn the_sensor_refusals_are_in_words() {
    let mut s = sample();
    let m1 = device(&s, "-201M1");
    let m2 = device(&s, "-201M2");
    let valve = device(&s, "-201K1-Q1");
    let (part, copies) = own_sensor(&s);
    let sensor_add = |actuator: Id<Device>, at: Value| json!({"actuators": [actuator.to_string()], "at": at, "part": part, "copies": copies});
    assert_eq!(
        refusal(&mut s, "sensor.add", sensor_add(valve, json!(["retracted"]))),
        "sensor.add: -201K1-Q1 is no actuator: a sensor is mounted on a cylinder, a gripper or a drive"
    );
    let intermediate_zero = refusal(&mut s, "sensor.add", sensor_add(m1, json!([{"intermediate": 0}])));
    assert!(
        intermediate_zero.contains("intermediate positions count from 1"),
        "{intermediate_zero}"
    );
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
        "sensor.add: EW-GEN-CYL-3 has no cylinder sensor mark: choose a part whose Drawn as starts with the mark, \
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
        refusal(
            &mut s,
            "device.link",
            link(valve, m2, "drives", Some(json!("retracted")))
        ),
        "device.link: a position belongs to a senses link only"
    );
    assert_eq!(
        refusal(
            &mut s,
            "device.link",
            link(b1, m2, "senses", Some(json!("extended")))
        ),
        format!("device.link: {b1_tag} is mounted on -201M1 already")
    );
    assert_eq!(
        refusal(
            &mut s,
            "device.link",
            link(valve, m1, "senses", Some(json!("extended")))
        ),
        "device.link: -201K1-Q1 is no cylinder sensor: only a device whose main function is the cylinder sensor mark \
         is mounted on an actuator"
    );
    assert_eq!(
        refusal(
            &mut s,
            "sensor.connect",
            json!({"sensors": [{"sensor": m1.to_string()}]})
        ),
        "sensor.connect: -201M1 is no cylinder sensor: only a sensor with the cylinder sensor mark is plugged here"
    );
}

/// Rule 13: deleting a sensor deletes its link and frees its input.
#[test]
fn a_deleted_sensor_frees_its_input() {
    let mut s = sample();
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
    run(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "device", "id": b1.to_string()}]}),
    );
    let q = s.query();
    assert!(mounted(&q, m1).is_empty());
    assert!(
        ew_derive::free_inputs(&q, None)
            .iter()
            .any(|f| f.channel == input.channel)
    );
}

/// The starter input module EW-GEN-VTI-1 put into the sample's valve terminal `k1`, and its card drawn on the PLC page
/// 104: one box of its eight inputs X1 … X8 on its upper edge. The module and the page.
fn input_module_on_104(s: &mut Session, k1: Id<Device>) -> (Id<Device>, Uuid) {
    let starter = common::library_part(s, "EW-GEN-VTI-1");
    let copy = (s.library_parts().into_iter())
        .find(|c| c.id.as_uuid() == starter)
        .expect("the starter input module");
    let doc = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let part = json!({"part": {"copy": starter.to_string()}, "qty": "1"});
    let r = run(
        s,
        "plc.add_module",
        json!({"station": k1.to_string(), "part": part, "copies": [doc]}),
    );
    let module: Id<Device> = Id::from_uuid(r.outcome.primary.expect("the module").1.as_uuid());
    let page = s.resolve_reference("folio:104").expect("page 104");
    let draw = s
        .station_draw_params(k1.as_uuid(), page)
        .expect("the page's frame");
    let step = 7_937_500_i64;
    let cps: Vec<Value> = (0..8_i64)
        .map(|i| json!({"idx": i, "pos": [(i + 1) * step, 0], "dir": "up"}))
        .collect();
    run(
        s,
        "plc.draw_station",
        json!({
            "station": k1.to_string(), "page": page.to_string(), "symbol": draw.symbol.to_string(),
            "copies": draw.copies,
            "boxes": [{"device": module.to_string(), "pos": [draw.at.0, draw.at.1 + 2 * step],
                "box": {"outline": [[0, 0], [9 * step, 0], [9 * step, 2 * step], [0, 2 * step]], "cps": cps}}],
        }),
    );
    (module, page)
}

/// The cells of the cards on `page` that print `held`.
fn card_cells(s: &Session, page: Uuid, held: &str) -> Vec<String> {
    let q = s.query();
    (q.get::<ew_api::output::PageSlotsOf>(Id::from_uuid(page)).iter())
        .flat_map(|(_, _, pins)| pins.iter().filter_map(|p| p.cell.clone()))
        .filter(|c| c.contains(held))
        .collect()
}

/// Doc 10 §3.3 and §3.7, a sensor plugged into an input module of a valve terminal: -201K1 drives -201M1, so the inputs
/// of the starter input module put into it are offered first; plugged, the module's cell on its card prints the sensor,
/// and the Actuator table and the I/O list name the input with the terminal's tag; deleting the module frees the
/// sensor, which EW-FL-017 then names. Each is one undo step.
#[test]
fn a_sensor_plugs_into_the_input_module_of_the_terminal_that_drives_it() {
    let mut s = sample();
    let (k1, m1) = (device(&s, "-201K1"), device(&s, "-201M1"));
    let (module, page) = input_module_on_104(&mut s, k1);
    add(&mut s, &[m1], json!(["extended"]));
    let q = s.query();
    let sensor = mounted(&q, m1)[0].1;
    let held = tag(&q, sensor);
    let offered = ew_derive::free_inputs(&q, ew_derive::driving_station(&q, m1));
    let first = offered.first().expect("a free input").clone();
    assert_eq!(
        (first.station, first.module, first.number),
        (k1, module, 0),
        "{offered:?}"
    );
    drop(q);
    let plug = json!({"sensors": [{"sensor": sensor.to_string(), "input": first.channel.to_string()}]});
    run(&mut s, "sensor.connect", plug.clone());
    s.undo(&ew_api::Origin::Gui).expect("undo the plug");
    assert!(
        ew_derive::sensor_input(&s.query(), sensor).is_none(),
        "one undo step"
    );
    run(&mut s, "sensor.connect", plug);
    // The module's cell of the input: the sensor and its mark's place, then the input's function text.
    let cells = card_cells(&s, page, &held);
    assert_eq!(cells.len(), 1, "{cells:?}");
    assert!(
        cells[0].starts_with(&format!("{held} (")) && cells[0].ends_with(")\nClamp extended"),
        "{cells:?}"
    );
    assert_eq!(
        [
            table_cell(&s, m1, "extended_input"),
            table_cell(&s, m1, "extended_through")
        ],
        [first.address.clone(), "plugged into -201K1".to_owned()]
    );
    // The I/O list names it on the input of the terminal's module in slot 1.
    let form = (s.query().report_blocks().iter())
        .find(|(_, b)| b.source == ew_schema::ReportSource::Kind(ew_schema::ReportKind::PlcOverview))
        .map(|(_, b)| b.form)
        .expect("the PLC overview's block");
    let r = run(
        &mut s,
        "report_block.create",
        json!({"source": {"kind": "io_list"}, "form": form, "first_folio": 950, "title": "I/O List {n}"}),
    );
    let block: Id<ew_schema::ReportBlock> = Id::from_uuid(r.outcome.primary.expect("the block").1.as_uuid());
    let q = s.query();
    let set = q.get::<ew_reports::BlockRows>(block);
    let rows: Vec<Vec<String>> = (0..set.rows.len())
        .map(|i| ew_reports::csv::row_texts(&q, &set, i))
        .filter(|r| r.iter().any(|c| c == &held))
        .collect();
    // Station, slot, address, target and state.
    let cells: Vec<[&str; 5]> = (rows.iter())
        .map(|r| [&r[2], &r[4], &r[10], &r[16], &r[19]].map(String::as_str))
        .collect();
    assert_eq!(
        cells,
        [["-201K1", "1", first.address.as_str(), held.as_str(), "used"]]
    );
    drop(q);
    // The module deleted: the sensor is free again, and EW-FL-017 names it; one undo brings both back.
    run(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "device", "id": module.to_string()}]}),
    );
    assert!(ew_derive::sensor_input(&s.query(), sensor).is_none());
    let found: Vec<String> = (s
        .check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings)
        .iter()
        .filter(|f| f.rule == "EW-FL-017")
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect();
    assert_eq!(
        found,
        [format!(
            "{held} (extended on -201M1) reaches no input: plug it into an input, or draw it on an electrical page and \
             wire it"
        )]
    );
    s.undo(&ew_api::Origin::Gui).expect("undo the deletion");
    assert_eq!(
        ew_derive::sensor_input(&s.query(), sensor).map(|i| i.channel),
        Some(first.channel)
    );
}

/// Doc 11 §3.2, *A terminal over several pages*, rule 9: a sensor of -201M2 plugged into the input module of -201K1,
/// whose position 2 drives -201M2, keeps its input when the terminal is drawn in parts and the cut moves that valve to
/// a page of its own, its tubes kept through pairs: the terminal still drives the cylinder, the Actuator table's row
/// reads as before, and the module's cell on its card page prints the same.
#[test]
fn a_plugged_sensor_keeps_its_input_when_a_cut_moves_its_cylinder_s_valve() {
    let mut s = sample();
    let (k1, m2) = (device(&s, "-201K1"), device(&s, "-201M2"));
    let (_, page) = input_module_on_104(&mut s, k1);
    add(&mut s, &[m2], json!(["extended"]));
    let q = s.query();
    let sensor = mounted(&q, m2)[0].1;
    let held = tag(&q, sensor);
    let driving = ew_derive::driving_station(&q, m2);
    let first = ew_derive::free_inputs(&q, driving)[0].clone();
    drop(q);
    run(
        &mut s,
        "sensor.connect",
        json!({"sensors": [{"sensor": sensor.to_string(), "input": first.channel.to_string()}]}),
    );
    let columns = ["valve", "outputs", "extended", "extended_input", "page"];
    let row = |s: &Session| columns.map(|c| table_cell(s, m2, c));
    let (row_before, card_before) = (row(&s), card_cells(&s, page, &held));
    assert_eq!(card_before.len(), 1, "{card_before:?}");
    let p201 = s.resolve_reference("folio:201").expect("201");
    crate::terminal_parts::draw_parts(&mut s, k1.as_uuid(), &[(1, Some(p201)), (2, None)]).expect("the cut");
    let q = s.query();
    let valve_page = ew_derive::cell_part(&q, k1, 1).map(|p| p.page);
    assert_ne!(
        valve_page,
        Some(Id::from_uuid(p201)),
        "position 2 is drawn on another page"
    );
    assert_eq!(ew_derive::driving_station(&q, m2), driving);
    drop(q);
    assert_eq!(row(&s), row_before);
    assert_eq!(card_cells(&s, page, &held), card_before);
}

/// EW-FL-017 (rule 8): a mounted sensor that reaches no input is named with its position and actuator; its quick fix
/// plugs it into the first free input, after which the finding is gone.
#[test]
fn a_sensor_without_an_input_is_found_and_fixed() {
    let mut s = sample();
    let m1 = device(&s, "-201M1");
    add(&mut s, &[m1], json!(["extended"]));
    let q = s.query();
    let sensor = mounted(&q, m1)[0].1;
    let sensor_tag = tag(&q, sensor);
    let first = ew_derive::free_inputs(&q, ew_derive::driving_station(&q, m1))[0].clone();
    let station = tag(&q, first.station);
    drop(q);
    let found = |s: &Session| -> Vec<ew_api::checks::Finding> {
        s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-FL-017")
            .collect()
    };
    let findings = found(&s);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(
        ew_checks::render(&findings[0], "en-GB"),
        format!(
            "{sensor_tag} (extended on -201M1) reaches no input: plug it into an input, or draw it on an electrical page \
             and wire it"
        )
    );
    let fix = findings[0].fix.clone().expect("the plug fix");
    assert_eq!(
        fix.label.english(),
        format!("Plug into {} of {station}", first.address)
    );
    run(&mut s, &fix.command, fix.params);
    assert!(found(&s).is_empty());
    assert_eq!(
        ew_derive::sensor_input(&s.query(), sensor).map(|i| i.channel),
        Some(first.channel)
    );
}

/// Doc 11 §8.2 on the sample's machine: an input cell holds the address alone, and Connected through says how the signal
/// gets there, in English and in Dutch: -201M1's sensors are wired through the terminals of -X1041, -201M2's plugged
/// into the input module of -201K1. Both Connected through columns are offered: Columns and List columns… add them.
#[test]
fn an_input_cell_holds_its_address_and_connected_through_names_the_way() {
    let s = common::sample();
    let q = s.query();
    let words = |t: &ew_mltext::MlText, lang: &str| {
        let lang: ew_mltext::LangTag = lang.parse().expect("a language");
        t.text_for(&lang).map(|w| w.to_string()).unwrap_or_default()
    };
    let cells: Vec<[String; 5]> = (q.get::<ew_derive::ActuatorRows>(()).iter())
        .flat_map(|r| r.sensors.iter().map(move |c| (r, c)))
        .filter(|(_, c)| c.at == Some(SensorPosition::Retracted))
        .map(|(r, c)| {
            [
                r.tag.clone(),
                words(&c.input_text, "en-GB"),
                words(&c.input_text, "nl-NL"),
                words(&c.through, "en-GB"),
                words(&c.through, "nl-NL"),
            ]
        })
        .collect();
    assert_eq!(
        cells,
        [
            [
                "-201M1",
                "I1.4",
                "I1.4",
                "through -X1041:3,4,5",
                "via -X1041:3,4,5"
            ],
            [
                "-201M2",
                "I0.0",
                "I0.0",
                "plugged into -201K1",
                "ingestoken in -201K1"
            ],
        ]
        .map(|r| r.map(str::to_owned))
    );
    drop(q);
    let m2 = device(&s, "-201M2");
    assert_eq!(
        ["retracted_input", "retracted_through"].map(|c| table_cell(&s, m2, c)),
        ["I0.0", "plugged into -201K1"].map(str::to_owned)
    );
    let offered: Vec<String> = (ew_reports::Registry::builtin().get(&ew_schema::ReportKind::ActuatorList))
        .expect("the kind")
        .columns()
        .into_iter()
        .filter(|c| c.key.ends_with("_through"))
        .map(|c| format!("{} {}", c.key, c.offered))
        .collect();
    assert_eq!(offered, ["retracted_through true", "extended_through true"]);
}

/// Connected through follows a sensor's wires through a junction: a wire from a corner of -201B1's BU wire to the clamp
/// that -201B2's BU wire lands on splits the BU wire there, and -201M1's retracted cell names both clamps the junction
/// reaches, not the junction's absence of a terminal.
#[test]
fn connected_through_follows_a_wire_through_its_junction() {
    let mut s = common::sample();
    let q = s.query();
    // The connection at the BU pin of a sensor's electrical symbol.
    let bu_wire = |tag: &str| {
        let f = ew_derive::electrical_function(&q, device(&s, tag)).expect("an electrical symbol");
        let idx = (q.get::<ew_derive::FunctionCps>(f).iter())
            .find(|c| c.designation == "BU")
            .map(|c| c.idx)
            .expect("the BU pin");
        let at = ew_schema::Endpoint::Cp(f, idx);
        (q.connections().iter())
            .find(|(_, c)| c.a == at || c.b == at)
            .map(|(_, c)| (ew_schema::Connection::clone(c), at))
            .expect("the BU wire")
    };
    let (b1, _) = bu_wire("-201B1");
    let (b2, b2_pin) = bu_wire("-201B2");
    let Some(ew_schema::Endpoint::Cp(clamp, idx)) =
        [&b2.a, &b2.b].into_iter().find(|e| **e != b2_pin).cloned()
    else {
        panic!("-201B2's BU wire ends on a clamp");
    };
    let corner = *b1
        .route
        .get(1)
        .filter(|_| b1.route.len() > 2)
        .expect("a corner of -201B1's BU wire");
    let page = b1.page.expect("drawn on a page").to_string();
    drop(q);
    run(
        &mut s,
        "connection.draw",
        json!({"page": page,
            "a": {"on_connection": {"connection": b1.id.to_string(), "at": [corner.x.0, corner.y.0]}},
            "b": {"cp": {"function": clamp.to_string(), "idx": idx}}}),
    );
    let q = s.query();
    let m1 = device(&s, "-201M1");
    let through = (q.get::<ew_derive::ActuatorRows>(()).iter())
        .find(|r| r.device == m1)
        .and_then(|r| r.sensors.iter().find(|c| c.at == Some(SensorPosition::Retracted)))
        .and_then(|c| {
            c.through
                .text_for(&"en-GB".parse().expect("a language"))
                .map(|w| w.to_string())
        })
        .expect("-201M1's retracted cell");
    assert_eq!(through, "through -X1041:3,4,5,8");
}

/// The cell of `column` in the Actuator table's row of `actuator`.
fn table_cell(s: &Session, actuator: Id<Device>, column: &str) -> String {
    let t = s.navigator_table(ew_api::output::NavKind::Actuators);
    let at = t
        .columns
        .iter()
        .position(|c| c.key == column)
        .unwrap_or_else(|| panic!("no column {column}"));
    let row = (t.nodes.iter())
        .find(|n| n.records.first() == Some(&actuator.as_uuid()))
        .expect("the actuator's row");
    row.cells[at].clone()
}

/// The window's view of a cylinder and its sensors (doc 11 §3.4, "Properties" and "The Actuator table"): the table's
/// row prints each sensor with its input, Page last after Sensor part, no tubes; the Sensor part cell gives the row's
/// sensors another mountable part and refuses one that is not; an actuator's Properties show Driven by and a row per
/// position (Retracted and Extended always, "— add…" with Add sensors… where none is mounted); a sensor's show its
/// automatic function text inherited from the cylinder, Mounted on and Input with Plug into an input… while it is not
/// connected; the facts and the plug into a station's inputs.
#[test]
fn the_window_shows_a_cylinder_s_sensors_and_sets_their_part() {
    let mut s = sample();
    let m1 = device(&s, "-201M1");
    add(&mut s, &[m1], json!(["retracted"]));
    let q = s.query();
    let b1 = mounted(&q, m1)[0].1;
    let b1_tag = tag(&q, b1);
    drop(q);
    // The table: the retracted sensor and its input in words, the part of its sensors after the sensors (the duty and
    // the air follow it, doc 11 §5.7), Page last.
    let t = s.navigator_table(ew_api::output::NavKind::Actuators);
    let keys: Vec<&str> = t.columns.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys.last(), Some(&"page"), "{keys:?}");
    let sensor_part = keys
        .iter()
        .position(|k| *k == "sensor_part")
        .expect("Sensor part");
    assert_eq!(keys[sensor_part - 1], "intermediate", "{keys:?}");
    assert!(
        !keys.contains(&"tubes"),
        "the printed list keeps the tubes: {keys:?}"
    );
    assert_eq!(table_cell(&s, m1, "retracted"), b1_tag);
    assert_eq!(table_cell(&s, m1, "retracted_input"), "not connected");
    assert_eq!(table_cell(&s, m1, "sensor_part"), "OWN-CYS-1");
    // The Sensor part cell: the starter's mountable part replaces the sensor's own.
    let starter = common::library_part(&s, "EW-GEN-CYS-1");
    // The sample holds it already (its machine's sensors were made of it).
    let held = s.embed_command(&[s.library_part_ref(starter).expect("a library part")]);
    assert!(held.is_err(), "the sample holds the starter's sensor");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [m1.to_string()], "path": "sensor_part", "value": {"copy": starter.to_string()}}),
    );
    assert_eq!(table_cell(&s, m1, "sensor_part"), "EW-GEN-CYS-1");
    assert_eq!(mounted(&s.query(), m1)[0].1, b1, "the sensor stays mounted");
    // A part that is no sensor is refused, on the cell and on Replace part… of the sensor alike.
    let cylinder_part = s
        .query()
        .devices()
        .get(m1)
        .and_then(|d| d.parts.first().map(|u| u.part.copy))
        .expect("the cylinder's part");
    let not_mountable = "EW-GEN-CYL-3 has no cylinder sensor mark: choose a part whose Drawn as starts with the mark, \
                         or add it in Parts";
    assert_eq!(
        refusal(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [m1.to_string()], "path": "sensor_part",
                "value": {"copy": cylinder_part.to_string()}})
        ),
        format!("fields.set: {not_mountable}")
    );
    assert_eq!(
        refusal(
            &mut s,
            "part.assign",
            json!({"devices": [b1.to_string()], "part": cylinder_part.to_string(), "mode": "replace"})
        ),
        format!("part.assign: {not_mountable}")
    );
    // Properties of the cylinder: Driven by, the retracted sensor with its input, Extended to add.
    let sheet = s.property_sheet(&[m1.as_uuid()]);
    let rows: Vec<&ew_api::output::PropRow> = sheet.sections.iter().flat_map(|x| &x.rows).collect();
    let row = |key: &str| {
        *rows
            .iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("no row {key}"))
    };
    let words = |r: &ew_api::output::PropRow| {
        r.words
            .iter()
            .map(ew_api::Text::english)
            .collect::<Vec<_>>()
            .join(ew_api::output::PropRow::BETWEEN_WORDS)
    };
    assert!(row("device/derived.driven_by").label.text().is_some());
    assert_eq!(
        words(row("device/derived.sensor[0]")),
        format!("{b1_tag} · not connected")
    );
    let extended = row("device/derived.sensor[1]");
    assert_eq!(words(extended), "— add…");
    let link = extended.link.as_ref().expect("Add sensors…");
    assert_eq!(link.label.english(), "Add sensors…");
    assert_eq!(link.actions[0].0, "fluid.add_sensors");
    assert_eq!(link.actions[0].1["at"], json!(["extended"]));
    // Properties of the sensor: Mounted on and Input, with Plug into an input….
    let sheet = s.property_sheet(&[b1.as_uuid()]);
    let rows: Vec<&ew_api::output::PropRow> = sheet.sections.iter().flat_map(|x| &x.rows).collect();
    let row = |key: &str| {
        *rows
            .iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("no row {key}"))
    };
    assert_eq!(words(row("device/derived.mounted_on")), "-201M1 · retracted");
    // Its Function text row shows the automatic text it prints, inherited from its cylinder.
    let function = row("device/function_text");
    assert!(
        matches!(&function.value, ew_api::output::RowValue::One { text, .. } if text == "Clamp retracted"),
        "{:?}",
        function.value
    );
    assert_eq!(
        function.provenance,
        ew_api::output::Provenance::Inherited {
            from: ew_api::Text::bare("-201M1".to_owned())
        }
    );
    let input = row("device/derived.sensor_input");
    assert_eq!(words(input), "not connected");
    assert_eq!(
        input.link.as_ref().map(|l| l.actions[0].0),
        Some("fluid.plug_sensor")
    );
    // And Draw on an electrical page…, the other way, above it, as the sensor's menu offers them.
    let drawn = row("device/derived.sensor_draw");
    assert_eq!(words(drawn), "not drawn");
    assert_eq!(
        drawn.link.as_ref().map(|l| (l.label.english(), l.actions[0].0)),
        Some(("Draw on an electrical page…".to_owned(), "fluid.draw_sensor"))
    );
    let at = |key: &str| rows.iter().position(|r| r.key == key).expect(key);
    assert!(at("device/derived.sensor_draw") < at("device/derived.sensor_input"));
    // The facts and Plug into inputs of the driving station: the sensor takes its first free input.
    let facts = s.sensor_facts(b1.as_uuid()).expect("a mounted sensor");
    assert_eq!(
        (facts.actuator, facts.at.clone()),
        (m1.as_uuid(), json!("retracted"))
    );
    assert_eq!(facts.connection, ew_api::output::SensorConnection::None);
    let first = s.sensor_inputs(b1.as_uuid())[0].clone();
    let (cmd, pairs) = s
        .plug_into_station(&[b1.as_uuid()], first.station)
        .expect("a free input");
    assert_eq!(pairs, [(b1_tag.clone(), first.address.clone())]);
    s.execute(&cmd).expect("plugged");
    assert!(matches!(
        s.sensor_facts(b1.as_uuid()).map(|f| f.connection),
        Some(ew_api::output::SensorConnection::Plugged { channel, .. }) if channel == first.channel
    ));
    // Plugged, it has its input: the Electrical symbol row goes.
    let sheet = s.property_sheet(&[b1.as_uuid()]);
    let mut keys = sheet
        .sections
        .iter()
        .flat_map(|x| &x.rows)
        .map(|r| r.key.as_str());
    assert!(!keys.any(|k| k == "device/derived.sensor_draw"));
    assert_eq!(
        s.plug_into_station(&[b1.as_uuid()], first.station)
            .map(|_| ())
            .map_err(|e| e.english()),
        Err("none of these sensors waits for an input: each is plugged in or wired".to_owned())
    );
}

/// What `key` is in the window's words, as the What it is list of a piece shows it; `None` when it is no kind of piece.
fn piece_words(key: &str) -> Option<String> {
    ew_api::part_pieces::piece_kinds_ref()
        .iter()
        .find(|k| k.key == key)
        .map(|k| k.words.english())
}

/// Rule 2's "His own part", through Parts itself: a three-wire sensor on the device start and a two-wire one on the
/// fluid start, each made from nothing as the mark and its electrical piece, save; each sheet reopens with the mark
/// as its first piece, in words; a sheet like the starter's EW-GEN-CYS-1 shows the mark too. `sensor.add` mounts the
/// two on -201M1, whose marks take no pin while the electrical functions take the sensors' pins, and the project keeps
/// them through a save and a reopen.
#[test]
fn sensors_made_in_parts_from_nothing_are_mounted_and_kept() {
    const MARK: &str = "ew.fn.cylinder-sensor";
    let tmp = ew_testdir::Tmp::new("own-sensors");
    let dir = tmp.path("sample.ew");
    ew_testdir::copy_dir(&common::repo().join("fixtures/sample/sample.ew"), &dir);
    let open = || {
        let mut store = ew_api::StoreOptions::new("0.0.0-test");
        store.state_dir = Some(tmp.path("state"));
        let options = ew_api::SessionOptions {
            libraries: Some(common::tiers(&tmp.path("libraries"))),
            ..ew_api::SessionOptions::default()
        };
        Session::open(&dir, store, options, ew_api::Recovery::Keep)
            .expect("the sample opens")
            .0
    };
    let mut s = open();
    assert_eq!(piece_words(MARK).as_deref(), Some("Cylinder sensor mark"));
    let mut made = Vec::new();
    for (start, number, electrical, pins) in [
        (
            "device",
            "OWN-CYS-3",
            "ew.fn.proximity-sensor-pnp",
            ["BN", "BK", "BU"].as_slice(),
        ),
        ("fluid", "OWN-REED-2", "ew.fn.contact-no", ["BN", "BU"].as_slice()),
    ] {
        let mut d = s
            .start_sheet(ew_api::parts::start_named(start).expect(start))
            .expect("a sheet");
        let set = |d: &mut ew_api::PartSheet, field: &str, text: &str| {
            s.set_draft_field(d, field, text)
                .unwrap_or_else(|e| panic!("{start}: {field} = {text}: {e:?}"));
        };
        set(&mut d, "manufacturer", "Example");
        set(&mut d, "part_number", number);
        d.add_piece();
        set(&mut d, "pieces[0].what", MARK);
        d.add_piece();
        set(&mut d, "pieces[1].what", electrical);
        set(&mut d, "pieces[1].pins", &pins.join(", "));
        let new = s
            .new_part_command(&d)
            .unwrap_or_else(|e| panic!("{number} saves: {e:?}"));
        match s.execute(&new.command) {
            Err(ew_api::CmdError::NeedsPreview { .. }) => {
                let preview = s.preview(&new.command).expect("a preview");
                s.commit(preview).expect("committed");
            }
            other => {
                other.expect("committed");
            }
        }
        let copy = (s.query().parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, _)| id)
            .expect("the project holds the part");
        let again = s.part_draft(copy.as_uuid()).expect("its sheet");
        let pieces: Vec<(&str, Vec<&str>)> = (again.pieces.iter())
            .map(|p| (p.what.as_str(), p.named().collect()))
            .collect();
        assert_eq!(pieces, [(MARK, vec![]), (electrical, pins.to_vec())], "{number}");
        made.push((copy, pins));
    }
    // A part like the starter's: its first piece is the mark, in words.
    let starter = (s.library_parts().into_iter())
        .find(|c| c.item.part_number.as_str() == "EW-GEN-CYS-1")
        .expect("the starter's sensor");
    let held = s
        .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
        .expect("its sheet");
    let like = s.new_part_draft_copying(&held).expect("a sheet like it");
    assert_eq!(like.pieces.first().map(|p| p.what.as_str()), Some(MARK));
    // Both mounted on -201M1 in place of the sample's two, then saved and reopened.
    let m1 = device(&s, "-201M1");
    let samples: Vec<Value> = ["-201B1", "-201B2"]
        .iter()
        .map(|t| json!({"kind": "device", "id": device(&s, t).to_string()}))
        .collect();
    run(&mut s, "edit.delete", json!({"targets": samples}));
    for ((copy, _), at) in made.iter().zip(["retracted", "extended"]) {
        run(
            &mut s,
            "sensor.add",
            json!({"actuators": [m1.to_string()], "at": [at], "part": copy.to_string()}),
        );
    }
    s.save().expect("the project saves");
    drop(s);
    let s = open();
    let q = s.query();
    let sensors = mounted(&q, m1);
    assert_eq!(sensors.len(), made.len(), "{sensors:?}");
    for ((_, sensor), (copy, pins)) in sensors.iter().zip(&made) {
        let device = q.devices().get(*sensor).expect("the sensor");
        assert_eq!(device.parts.first().map(|u| u.part.copy), Some(*copy));
        let mark = ew_derive::mark_function(&q, *sensor).expect("its mark");
        assert!(
            q.get::<ew_derive::FunctionCps>(mark).is_empty(),
            "the mark takes no pin"
        );
        let electrical = ew_derive::electrical_function(&q, *sensor).expect("its electrical function");
        let mut got: Vec<String> = (q.get::<ew_derive::FunctionCps>(electrical).iter())
            .map(|c| c.designation.to_string())
            .collect();
        let mut want: Vec<String> = pins.iter().map(|p| (*p).to_owned()).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want);
    }
}

/// Rule 3, neighbouring marks: on two neighbouring cylinders ([`own_cylinders`]) with sensors on both, each plugged so that its mark
/// prints its tag, its input's address and the cross-reference to that input, every mark prints its three texts as
/// one block, in their order and aligned on its outer side, each line nearer its own mark than any other, and the
/// check finds no text on a text or on a symbol on the page: where the blocks of two marks meet between the
/// cylinders, one stands above its mark.
#[test]
fn neighbouring_marks_print_their_texts_as_blocks_at_their_own_marks() {
    let mut s = sample();
    let cylinders = own_cylinders(&mut s, CELL);
    add(&mut s, &cylinders, json!(["retracted", "extended"]));
    let q = s.query();
    let sensors: Vec<Id<Device>> = (cylinders.iter())
        .flat_map(|m| mounted(&q, *m))
        .map(|(_, d)| d)
        .collect();
    drop(q);
    for sensor in &sensors {
        let input = ew_derive::free_inputs(&s.query(), None)[0].channel;
        run(
            &mut s,
            "sensor.connect",
            json!({"sensors": [{"sensor": sensor.to_string(), "input": input.to_string()}]}),
        );
    }
    let q = s.query();
    let marks: Vec<(Id<Device>, Representation)> = sensors.iter().map(|d| (*d, mark(&q, *d))).collect();
    let page = marks[0].1.page;
    let squares: Vec<(Uuid, (Pt2, Pt2))> = (marks.iter())
        .map(|(_, r)| (r.id.as_uuid(), outline(&q, r)))
        .collect();
    for (sensor, rep) in &marks {
        let lines = printed_lines(&q, page, rep.id.as_uuid());
        let words: Vec<&str> = lines.iter().map(|(t, _)| t.as_str()).collect();
        let function = ew_derive::mark_function(&q, *sensor).expect("the mark");
        let address = q.get::<ew_derive::PlcAddressText>(function).text.clone();
        let xref = q.get::<ew_derive::XrefTextOf>(rep.id).text.clone();
        assert_eq!(words.len(), 3, "{words:?}");
        assert!(words[0].ends_with(&tag(&q, *sensor)), "{words:?}");
        assert_eq!((Some(words[1].to_owned()), words[2]), (address, xref.as_str()));
        // Aligned on the outer side: a mirrored mark's lines end at one x, the others' start at one.
        let edge =
            |(_, (lo, hi)): &(String, (Pt2, Pt2))| if rep.orient.is_mirrored() { hi.x.0 } else { lo.x.0 };
        let first = edge(&lines[0]);
        assert!(
            lines.iter().all(|l| (edge(l) - first).abs() < 50_000),
            "{lines:?}"
        );
        // At its own mark: every line nearer its own square than any other mark's.
        let own = squares
            .iter()
            .find(|(r, _)| *r == rep.id.as_uuid())
            .expect("its square")
            .1;
        for (text, b) in &lines {
            let near = gap(*b, own);
            assert!(
                squares
                    .iter()
                    .all(|(r, o)| *r == rep.id.as_uuid() || gap(*b, *o) > near),
                "{text} of {} stands nearer another mark",
                tag(&q, *sensor)
            );
        }
    }
    drop(q);
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let on_texts: Vec<String> = (check.findings.iter())
        .filter(|f| f.page == Some(page) && (f.rule == "EW-CORE-075" || f.rule == "EW-CORE-076"))
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect();
    assert_eq!(on_texts, Vec::<String>::new());
}

/// The lines the labels layer of `page` prints for the representation `rep`, top to bottom: the glyph runs of one line
/// joined left to right, with the line's box.
fn printed_lines(q: &Q, page: Id<ew_schema::Page>, rep: Uuid) -> Vec<(String, (Pt2, Pt2))> {
    let order = q.get::<ew_derive::PageOrder>(());
    let entry = (order.entries.iter())
        .find(|e| e.page == ew_derive::PageRef::Drawn(page))
        .expect("the page in the page order");
    let scene = ew_api::output::page_scene(q, entry);
    let mut all = Vec::new();
    for (layer, list) in &scene.layers {
        if *layer == ew_dl::Layer::Labels {
            glyph_runs(&list.items, &[], None, &mut all);
        }
    }
    let mut mine: Vec<(String, (Pt2, Pt2))> = (all.into_iter())
        .filter(|(owner, _, _)| *owner == rep)
        .map(|(_, text, quad)| {
            let (x, y) = (quad.map(|p| p.x), quad.map(|p| p.y));
            let lo = Pt2::new(*x.iter().min().unwrap(), *y.iter().min().unwrap());
            (
                text,
                (lo, Pt2::new(*x.iter().max().unwrap(), *y.iter().max().unwrap())),
            )
        })
        .collect();
    mine.sort_by_key(|(_, (lo, _))| (lo.y.0, lo.x.0));
    let mut lines: Vec<(String, (Pt2, Pt2))> = Vec::new();
    for (text, (lo, hi)) in mine {
        match lines.last_mut() {
            Some((t, (l, h))) if l.y == lo.y => {
                t.push_str(&text);
                *h = Pt2::new(hi.x.max(h.x), hi.y.max(h.y));
            }
            _ => lines.push((text, (lo, hi))),
        }
    }
    lines
}

/// The glyph runs of `items`, each with the entity it belongs to (its own, else its group's) and its quad on the page.
fn glyph_runs(
    items: &[ew_dl::Item],
    groups: &[ew_dl::Transform],
    owner: Option<Uuid>,
    out: &mut Vec<(Uuid, String, [Pt2; 4])>,
) {
    for item in items {
        let owner = item.entity.map(|e| e.0).or(owner);
        match &item.kind {
            ew_dl::ItemKind::Glyphs(run) => {
                if let Some(owner) = owner {
                    let quad = run
                        .layout_quad()
                        .map(|q| groups.iter().rev().fold(q, |p, t| t.apply(p)));
                    out.push((owner, run.text.clone(), quad));
                }
            }
            ew_dl::ItemKind::Group(g) => {
                let mut inner = groups.to_vec();
                inner.extend(g.transform);
                glyph_runs(&g.items, &inner, owner, out);
            }
            _ => {}
        }
    }
}

/// The gap between two boxes: their distances across and down summed, 0 where they meet.
fn gap((a0, a1): (Pt2, Pt2), (b0, b1): (Pt2, Pt2)) -> i64 {
    let dx = (b0.x.0 - a1.x.0).max(a0.x.0 - b1.x.0).max(0);
    let dy = (b0.y.0 - a1.y.0).max(a0.y.0 - b1.y.0).max(0);
    dx + dy
}

/// One valve cell of the sample's terminal: the distance between its two cylinders.
const CELL: i64 = 29_104_167;

/// Two cylinders of the test's own on a fluid page of its own, 202, in the page's location: the starter EW-GEN-CYL-1
/// placed `apart` from each other (one [`CELL`] as the sample's two stand) and turned as they are, ports down. A test of
/// the marks stands on them, not on the sample's machine, whose cylinders carry long tags and sensors of their own.
fn own_cylinders(s: &mut Session, apart: i64) -> [Id<Device>; 2] {
    run(s, "page.create", json!({"kind": "fluid", "number": 202}));
    let page = s.page_tables("202").expect("page 202").page;
    let part = common::library_part(s, "EW-GEN-CYL-1");
    let qet = s.query().pages().get(Id::from_uuid(page)).map(|p| p.grid) == Some(ew_units::Grid::QET_10PX);
    let key = if qet {
        "ew.iso.cylinder-double-acting@qet10"
    } else {
        "ew.iso.cylinder-double-acting"
    };
    let mut made = Vec::new();
    for x in [74_083_333, 74_083_333 + apart] {
        let copies = (s.starter_embed_part(part, key).expect("closure")).map_or_else(Vec::new, |e| e.copies);
        let symbol = s.starter_symbol_copy(key).expect("the cylinder's symbol");
        let at = s.slot_box(page, (x, 58_208_333), 1).expect("a point").0;
        let before: Vec<Id<Device>> = s.query().devices().iter().map(|(id, _)| id).collect();
        run(
            s,
            "device.place",
            json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [at.0, at.1],
                "target": {"from_part": {"part": part.to_string(), "template": 0, "letter": "M"}}, "copies": copies}),
        );
        let q = s.query();
        let cylinder = (q.devices().iter().map(|(id, _)| id))
            .find(|id| !before.contains(id))
            .expect("the cylinder");
        let rep = main_rep(&q, cylinder).id;
        drop(q);
        run(
            s,
            "rep.transform",
            json!({"reps": [rep.to_string()], "rotate": 3}),
        );
        made.push(cylinder);
    }
    [made[0], made[1]]
}

/// Sensors of one's own at retracted and extended on both of the test's own cylinders `apart` ([`own_cylinders`]), each
/// plugged into the next free input so that its mark prints its tag, its address and its cross-reference: the
/// cylinders and the sensors.
fn plugged_on_both(s: &mut Session, apart: i64) -> ([Id<Device>; 2], Vec<Id<Device>>) {
    let cylinders = own_cylinders(s, apart);
    add(s, &cylinders, json!(["retracted", "extended"]));
    let q = s.query();
    let sensors: Vec<Id<Device>> = (cylinders.iter())
        .flat_map(|m| mounted(&q, *m))
        .map(|(_, d)| d)
        .collect();
    drop(q);
    for sensor in &sensors {
        let input = ew_derive::free_inputs(&s.query(), None)[0].channel;
        run(
            s,
            "sensor.connect",
            json!({"sensors": [{"sensor": sensor.to_string(), "input": input.to_string()}]}),
        );
    }
    (cylinders, sensors)
}

/// A box on the page, its top-left and bottom-right corners.
type Box2 = (Pt2, Pt2);

/// Whether the insides of two boxes share a point.
fn meet(a: Box2, b: Box2) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

/// Rule 3 over the turns and mirrors: with plugged sensors on both of two cylinders of its own ([`own_cylinders`]), the first, the second and
/// both of them mirrored or not and turned by each quarter, every mark prints its three texts as one block at a place
/// of the rule, worked out here from the mark's square as it stands: beside the square on the side away from its
/// cylinder's middle (a quarter step off; beside a right side with the tag above the square's top, beside a left side
/// with it at the square's middle, else above the square's top there too), else
/// above the square on the page (one step beyond the place beside, over the square's edge nearer the middle). A block
/// that lies on another block, another mark or a symbol has no free place of the rule left, and the check names it.
#[test]
fn a_mark_s_block_keeps_to_its_places_after_any_turn_and_mirror() {
    for which in [&[0usize, 1][..], &[0], &[1]] {
        for rotate in 0..4u8 {
            for mirror in [false, true] {
                if rotate == 0 && !mirror && which.len() == 1 {
                    continue;
                }
                let case = format!("cylinders {which:?} turned {rotate} mirrored {mirror}");
                let mut s = sample();
                // Two cells apart, so that neither cylinder's blocks reach the other's: the test reads a block's places
                // under its own cylinder's turn and mirror, not two neighbours meeting.
                let (cylinders, sensors) = plugged_on_both(&mut s, 2 * CELL);
                let q = s.query();
                let reps: Vec<String> = (which.iter())
                    .map(|&i| main_rep(&q, cylinders[i]).id.to_string())
                    .collect();
                drop(q);
                run(
                    &mut s,
                    "rep.transform",
                    json!({"reps": reps, "rotate": rotate, "mirror": mirror}),
                );
                blocks_keep_to_the_rule(&s, &cylinders, &sensors, &case);
            }
        }
    }
}

/// The assertions of [`a_mark_s_block_keeps_to_its_places_after_any_turn_and_mirror`] for one case.
fn blocks_keep_to_the_rule(s: &Session, cylinders: &[Id<Device>; 2], sensors: &[Id<Device>], case: &str) {
    let q = s.query();
    let page = mark(&q, sensors[0]).page;
    let grid = ew_derive::page_grid(&q, page);
    let step = i64::try_from(grid.num() / grid.den()).expect("a step");
    // Two ticks: the layout rounds the boxes to sixteenths of a step.
    let near = step / 8;
    let marks: Vec<(Id<Device>, Representation)> = sensors.iter().map(|d| (*d, mark(&q, *d))).collect();
    let mark_ids: Vec<Uuid> = marks.iter().map(|(_, r)| r.id.as_uuid()).collect();
    let blocks: Vec<(Vec<(String, Box2)>, Box2)> = (marks.iter())
        .map(|(_, r)| {
            let lines = printed_lines(&q, page, r.id.as_uuid());
            let block = (lines.iter().map(|l| l.1))
                .reduce(|a, b| {
                    (
                        Pt2::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)),
                        Pt2::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)),
                    )
                })
                .unwrap_or_else(|| panic!("{case}: a block"));
            (lines, block)
        })
        .collect();
    // What a block may not lie on: the other marks, the symbols and the other texts of the page.
    let squares: Vec<Box2> = marks.iter().map(|(_, r)| outline(&q, r)).collect();
    let bodies: Vec<Box2> = (q.reps().iter())
        .filter(|(id, r)| r.page == page && !mark_ids.contains(&id.as_uuid()) && r.box_.is_none())
        .filter(|(_, r)| (q.symbols().get(r.symbol)).is_some_and(|d| d.item.graphic_bounds().is_some()))
        .map(|(_, r)| outline(&q, r))
        .collect();
    let texts: Vec<Box2> = (page_texts(&q, page).into_iter())
        .filter(|(owner, _)| !mark_ids.contains(owner))
        .map(|(_, b)| b)
        .collect();
    drop(q);
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let named: Vec<String> = (check.findings.iter())
        .filter(|f| f.page == Some(page) && (f.rule == "EW-CORE-075" || f.rule == "EW-CORE-076"))
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect();
    let q = s.query();
    for (m, ((sensor, _), (lines, block))) in marks.iter().zip(&blocks).enumerate() {
        let words: Vec<&str> = lines.iter().map(|(t, _)| t.as_str()).collect();
        let who = format!("{case}: {}", tag(&q, *sensor));
        assert_eq!(words.len(), 3, "{who}: {words:?}");
        assert!(words[0].ends_with(&tag(&q, *sensor)), "{who}: {words:?}");
        let (lo, hi) = squares[m];
        let cylinder = outline(&q, &main_rep(&q, cylinders[m / 2]));
        let middle = Pt2::new(
            ew_units::Nm((cylinder.0.x.0 + cylinder.1.x.0) / 2),
            ew_units::Nm((cylinder.0.y.0 + cylinder.1.y.0) / 2),
        );
        let centre = Pt2::new(
            ew_units::Nm((lo.x.0 + hi.x.0) / 2),
            ew_units::Nm((lo.y.0 + hi.y.0) / 2),
        );
        let (w, h) = (block.1.x.0 - block.0.x.0, block.1.y.0 - block.0.y.0);
        let tag_h = lines[0].1.1.y.0 - lines[0].1.0.y.0;
        let at = |x0: i64, y0: i64| {
            (
                Pt2::new(ew_units::Nm(x0), ew_units::Nm(y0)),
                Pt2::new(ew_units::Nm(x0 + w), ew_units::Nm(y0 + h)),
            )
        };
        let right = centre.x > middle.x;
        // The places of the rule: on a side above or below the cylinder the outer side is left or right of the
        // square, on a side left or right of it the outer side is above or below the square.
        let places: Vec<Box2> = if centre.y < cylinder.0.y || centre.y > cylinder.1.y {
            let beside = if right {
                at(hi.x.0 + step / 4, lo.y.0 - tag_h)
            } else {
                at(lo.x.0 - step / 4 - w, (lo.y.0 + hi.y.0) / 2 - tag_h / 2)
            };
            let x0 = if right { lo.x.0 } else { hi.x.0 - w };
            let above = at(x0, beside.0.y.0.min(lo.y.0) - step - h);
            if right {
                vec![beside, above]
            } else {
                vec![beside, at(beside.0.x.0, lo.y.0 - tag_h), above]
            }
        } else {
            let x0 = if right { lo.x.0 } else { hi.x.0 - w };
            if centre.y > middle.y {
                vec![at(x0, hi.y.0 + step / 4), at(x0, lo.y.0 - step - h)]
            } else {
                vec![at(x0, lo.y.0 - step / 4 - h)]
            }
        };
        let close = |a: Box2, b: Box2| (a.0.x.0 - b.0.x.0).abs() <= near && (a.0.y.0 - b.0.y.0).abs() <= near;
        let k = (places.iter().position(|p| close(*p, *block)))
            .unwrap_or_else(|| panic!("{who}: the block {block:?} at none of the rule's places {places:?}"));
        // Its lines one under the other, aligned at the edge they start from.
        let edge = |b: Box2| if right { b.0.x.0 } else { b.1.x.0 };
        let start = edge(lines[0].1);
        assert!(
            lines.iter().all(|l| (edge(l.1) - start).abs() <= near)
                && lines.windows(2).all(|p| p[0].1.0.y < p[1].1.0.y),
            "{who}: {lines:?}"
        );
        let others = |b: Box2| -> bool {
            (blocks.iter().enumerate()).any(|(n, (_, o))| n != m && meet(b, *o))
                || squares.iter().enumerate().any(|(n, o)| n != m && meet(b, *o))
                || bodies.iter().chain(&texts).any(|o| meet(b, *o))
        };
        if others(*block) {
            let free: Vec<&Box2> = (places.iter().enumerate())
                .filter(|(n, p)| *n != k && !others(**p))
                .map(|(_, p)| p)
                .collect();
            assert!(free.is_empty(), "{who}: lies on another while {free:?} is free");
            // The finding names the block's owner, or its tag or address as the text another lies on.
            let names = |t: &String| {
                t.contains(&format!(" of {}", words[0]))
                    || words[..2].iter().any(|w| t.contains(&format!("“{w}”")))
            };
            assert!(
                named.iter().any(names),
                "{who}: lies on another and no finding names it: {named:?}"
            );
        }
    }
}

/// Every glyph run the labels layer of `page` prints, by the representation it belongs to, with its box.
fn page_texts(q: &Q, page: Id<ew_schema::Page>) -> Vec<(Uuid, Box2)> {
    (page_runs(q, page).into_iter())
        .map(|(owner, _, b)| (owner, b))
        .collect()
}

/// [`page_texts`] with each run's words.
pub(crate) fn page_runs(q: &Q, page: Id<ew_schema::Page>) -> Vec<(Uuid, String, Box2)> {
    let order = q.get::<ew_derive::PageOrder>(());
    let entry = (order.entries.iter())
        .find(|e| e.page == ew_derive::PageRef::Drawn(page))
        .expect("the page in the page order");
    let scene = ew_api::output::page_scene(q, entry);
    let mut all = Vec::new();
    for (layer, list) in &scene.layers {
        if *layer == ew_dl::Layer::Labels {
            glyph_runs(&list.items, &[], None, &mut all);
        }
    }
    (all.into_iter())
        .map(|(owner, words, quad)| {
            let (x, y) = (quad.map(|p| p.x), quad.map(|p| p.y));
            (
                owner,
                words,
                (
                    Pt2::new(*x.iter().min().unwrap(), *y.iter().min().unwrap()),
                    Pt2::new(*x.iter().max().unwrap(), *y.iter().max().unwrap()),
                ),
            )
        })
        .collect()
}

/// Rule 3: with a second cylinder closer than a mark's height and two grid steps ([`own_cylinders`]), a quarter turn of
/// the first puts the derived mark of its extended sensor on the second's body; N-FL-6 leaves it there, on its side,
/// and EW-CORE-077 names it, telling the person to drag the mark (a mark has no connection points, yet the rule
/// counts it); dragged to a free place, the mark stays there and the finding goes.
#[test]
fn a_mark_on_a_symbol_is_named_and_dragged_clear_stays() {
    let mut s = sample();
    let [m1, m2] = own_cylinders(&mut s, 10_583_333);
    add(&mut s, &[m1], json!(["retracted", "extended"]));
    let q = s.query();
    let extended = (mounted(&q, m1).into_iter())
        .find(|(at, _)| *at == SensorPosition::Extended)
        .expect("the extended sensor")
        .1;
    let rep = main_rep(&q, m1).id;
    drop(q);
    run(
        &mut s,
        "rep.transform",
        json!({"reps": [rep.to_string()], "rotate": 1}),
    );
    let on_symbols = |s: &Session| -> Vec<String> {
        (s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
            .findings
            .iter())
        .filter(|f| f.rule == "EW-CORE-077")
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect()
    };
    let q = s.query();
    let name = tag(&q, extended);
    let m2 = tag(&q, m2);
    let on = mark(&q, extended);
    drop(q);
    let found = on_symbols(&s);
    assert!(
        found.iter().any(|t| t.starts_with("The mark of sensor ")
            && t.contains(&format!("{name} lies on "))
            && t.contains(&m2)
            && t.ends_with("Drag the mark to a free place; it stays where it is put.")),
        "{found:?}"
    );
    run(
        &mut s,
        "rep.move",
        json!({"reps": [on.id.to_string()], "delta": [0, -15_875_000]}),
    );
    let q = s.query();
    let moved = mark(&q, extended).pos;
    assert_eq!((moved.x.0 - on.pos.x.0, moved.y.0 - on.pos.y.0), (0, -15_875_000));
    drop(q);
    let found = on_symbols(&s);
    assert!(
        !found.iter().any(|t| t.contains(&format!("{name} lies on "))),
        "{found:?}"
    );
}

/// Plug all sensors of the valve terminal: every waiting sensor of the cylinders -201K1 drives, into its inputs in one
/// step, the first valve's cylinder first, retracted before extended; one already plugged is left where it is, and
/// without inputs enough the step is refused whole, saying how many would be left.
#[test]
fn a_valve_terminals_waiting_sensors_plug_in_one_step() {
    let mut s = common::sample();
    let targets: Vec<Value> = ["-201B1", "-201B2", "-201B3", "-201B4"]
        .iter()
        .map(|t| json!({"kind": "device", "id": device(&s, t).to_string()}))
        .collect();
    run(&mut s, "edit.delete", json!({"targets": targets}));
    let cylinders = [device(&s, "-201M2"), device(&s, "-201M1")];
    add(&mut s, &cylinders, json!(["retracted", "extended"]));
    let terminal = device(&s, "-201K1").as_uuid();
    let sensor_of = |s: &Session, cylinder: &str, at: usize| {
        let sensors = s
            .actuator_sensors(device(s, cylinder).as_uuid())
            .expect("an actuator");
        sensors[at].clone()
    };
    let one = sensor_of(&s, "-201M1", 0);
    let input = s.sensor_inputs(one.sensor)[0].channel.to_string();
    run(
        &mut s,
        "sensor.connect",
        json!({"sensors": [{"sensor": one.sensor.to_string(), "input": input}]}),
    );

    let (cmd, pairs, left) = s.plug_terminal(terminal).expect("they fit");
    assert!(left.is_empty(), "{left:?}");
    let waiting: Vec<String> = [("-201M1", 1), ("-201M2", 0), ("-201M2", 1)]
        .iter()
        .map(|(c, at)| sensor_of(&s, c, *at).tag)
        .collect();
    let plugged: Vec<&String> = pairs.iter().map(|(tag, _)| tag).collect();
    assert_eq!(
        plugged,
        waiting.iter().collect::<Vec<_>>(),
        "in the order of the valve positions"
    );
    let preview = s.preview(&cmd).expect("previews");
    s.commit(preview).expect("applies");
    for c in ["-201M1", "-201M2"] {
        for at in [0, 1] {
            assert_ne!(
                sensor_of(&s, c, at).connection,
                ew_api::output::SensorConnection::None,
                "{c}"
            );
        }
    }
    let none = s.plug_terminal(terminal).expect_err("none waits").english();
    assert!(none.contains("none of these sensors waits"), "{none}");

    // Without the input module the terminal's own inputs take none of them.
    let mut s = sample();
    let cylinders = [device(&s, "-201M1")];
    add(&mut s, &cylinders, json!(["retracted", "extended"]));
    let why = s
        .plug_terminal(device(&s, "-201K1").as_uuid())
        .expect_err("too few")
        .english();
    assert_eq!(
        why,
        "-201K1 has too few free inputs (free: 0, sensors waiting: 2, left without one: 2). Add an input module to \
         -201K1, or plug them one at a time."
    );
}

/// A drawn sensor with a wire does not wait, although it reaches no input (doc 11 §3.4 rule 7): Plug all leaves it,
/// its symbol and its wires alone and names it, and the station's own plug refuses it as a drawn one.
#[test]
fn plug_all_leaves_a_half_wired_sensor_alone_and_names_it() {
    let mut s = common::sample();
    let b1 = device(&s, "-201B1");
    // The wire at its input taken away: still drawn and wired on its other pins, at no input.
    let at_input: Vec<Value> = {
        let q = s.query();
        let channel = ew_derive::sensor_input(&q, b1)
            .expect("wired to an input")
            .channel;
        let binding = q
            .table::<ew_schema::Channel>()
            .get(channel)
            .and_then(|c| c.binding.clone());
        let Some(ew_schema::Endpoint::Cp(f, idx)) = binding else {
            panic!("a bound channel")
        };
        (q.idx().connections_at_cp(f, idx))
            .map(|c| json!({"kind": "connection", "id": c.to_string()}))
            .collect()
    };
    run(&mut s, "edit.delete", json!({"targets": at_input}));
    let others = [device(&s, "-201B3"), device(&s, "-201B4")];
    let unplug: Vec<Value> = others.iter().map(|d| json!({"sensor": d.to_string()})).collect();
    run(&mut s, "sensor.connect", json!({"sensors": unplug}));
    // Its electrical symbol and the wires at it.
    let drawing = |s: &Session| {
        let q = s.query();
        let f = ew_derive::electrical_function(&q, b1).expect("its electrical piece");
        (
            q.idx().reps_of_function(f).count(),
            q.idx().connected_cps_of_function(f),
        )
    };
    let before = drawing(&s);
    assert!(
        before.0 == 1 && !before.1.is_empty(),
        "drawn and half wired: {before:?}"
    );
    assert!(ew_derive::sensor_input(&s.query(), b1).is_none(), "at no input");

    let terminal = device(&s, "-201K1").as_uuid();
    let (station, _) = s
        .plug_into_station(&[b1.as_uuid()], terminal)
        .expect("an input is free");
    let why = s.preview(&station).expect_err("a drawn sensor").to_string();
    assert!(why.contains("-201B1 is drawn on page"), "{why}");

    let (cmd, pairs, left) = s.plug_terminal(terminal).expect("the others fit");
    assert_eq!(left, ["-201B1"]);
    let plugged: Vec<&str> = pairs.iter().map(|(tag, _)| tag.as_str()).collect();
    assert_eq!(plugged, ["-201B3", "-201B4"]);
    let preview = s.preview(&cmd).expect("previews");
    s.commit(preview).expect("applies");
    assert_eq!(drawing(&s), before, "its symbol and wires stay");
    for d in others {
        assert!(ew_derive::sensor_input(&s.query(), d).is_some());
    }
}

/// Rule 3 for neighbours one valve cell apart ([`own_cylinders`] on [`CELL`]), both turned by each quarter, mirrored
/// or not, with a function text each: every sensor's mark stands beside its own cylinder, nearer to it than to the
/// other, and meets neither the other cylinder nor its marks. The level tag beside a standing cylinder runs away from
/// the side and lifts no mark.
#[test]
fn marks_stand_at_their_own_cylinder_with_a_neighbour_one_cell_away() {
    for rotate in 0..4u8 {
        for mirror in [false, true] {
            let case = format!("turned {rotate} mirrored {mirror}");
            let mut s = sample();
            let cylinders = own_cylinders(&mut s, CELL);
            for (m, text) in cylinders
                .iter()
                .zip(["Clamp the workpiece", "Eject the workpiece"])
            {
                run(
                    &mut s,
                    "fields.set",
                    json!({"kind": "device", "targets": [m.to_string()], "path": "function_text",
                        "value": {"en": text}}),
                );
            }
            add(&mut s, &cylinders, json!(["retracted", "extended"]));
            let q = s.query();
            let reps: Vec<String> = cylinders
                .iter()
                .map(|m| main_rep(&q, *m).id.to_string())
                .collect();
            drop(q);
            run(
                &mut s,
                "rep.transform",
                json!({"reps": reps, "rotate": rotate, "mirror": mirror}),
            );
            let q = s.query();
            for (i, m) in cylinders.iter().enumerate() {
                let sensors = mounted(&q, *m);
                assert_beside(&q, *m, &sensors);
                let other = cylinders[1 - i];
                let own = outline(&q, &main_rep(&q, *m));
                let neighbour = outline(&q, &main_rep(&q, other));
                for (at, sensor) in &sensors {
                    let square = outline(&q, &mark(&q, *sensor));
                    assert!(
                        gap(square, own) < gap(square, neighbour) && !meet(square, neighbour),
                        "{case}, cylinder {i}, {at:?}: {square:?} at {own:?}, not at {neighbour:?}"
                    );
                    for (_, theirs) in mounted(&q, other) {
                        let theirs = outline(&q, &mark(&q, theirs));
                        assert!(!meet(square, theirs), "{case}, cylinder {i}, {at:?}: on a mark");
                    }
                }
            }
        }
    }
}

/// Rule 3, the texts that lift: beside a standing cylinder the level tag lifts no mark, a long one no more than a short
/// one, so the mark's foot stands one grid step beyond the outline (two at most, rounded outward to the grid); the same
/// tag turned a quarter runs along the side and lifts the marks past it.
#[test]
fn a_text_lifts_the_marks_only_where_it_runs_along_their_side() {
    let mut s = sample();
    let [m, _] = own_cylinders(&mut s, 2 * CELL);
    let rep = main_rep(&s.query(), m).id;
    run(
        &mut s,
        "rep.transform",
        json!({"reps": [rep.to_string()], "rotate": 1}),
    );
    add(&mut s, &[m], json!(["retracted"]));
    let q = s.query();
    let sensor = mounted(&q, m)[0].1;
    let symbol = q
        .symbols()
        .get(mark(&q, sensor).symbol)
        .expect("the mark")
        .item
        .clone();
    let grid = ew_derive::page_grid(&q, mark(&q, sensor).page);
    let step = i64::try_from(grid.num() / grid.den()).expect("a step");
    drop(q);
    // How far the foot stands right of the outline, on the side away from the ports.
    let foot = |s: &Session| {
        let q = s.query();
        let place =
            ew_derive::sensor_mark_place(&q, m, &SensorPosition::Retracted, &symbol).expect("a place");
        place.pos.x.0 - outline(&q, &main_rep(&q, m)).1.x.0
    };
    let level = foot(&s);
    assert!(
        (step..=2 * step + 1).contains(&level),
        "{level}, a step is {step}"
    );
    let slot = {
        let q = s.query();
        let drawn = q
            .symbols()
            .get(main_rep(&q, m).symbol)
            .expect("its symbol")
            .item
            .clone();
        (drawn.text_slots.iter())
            .position(|t| t.kind == ew_schema::SlotKind::Tag)
            .expect("a tag slot")
    };
    // Its point four steps right of the outline, so that it stands on that side whichever way it runs.
    let q = s.query();
    let (own, at) = (outline(&q, &main_rep(&q, m)), main_rep(&q, m).pos);
    let pos = [
        own.1.x.0 + 4 * step - at.x.0,
        (own.0.y.0 + own.1.y.0) / 2 - at.y.0,
    ];
    drop(q);
    run(
        &mut s,
        "rep.text_set",
        json!({"rep": rep.to_string(), "slot": slot, "pos": pos}),
    );
    assert_eq!(foot(&s), level, "a level text runs away from the side");
    run(
        &mut s,
        "rep.text_set",
        json!({"rep": rep.to_string(), "slot": slot, "pos": pos, "angle": 90_000}),
    );
    assert!(
        foot(&s) > 4 * step,
        "a text along the side lifts the mark: {}",
        foot(&s)
    );
}

/// Rule 3 over the turns of a cylinder whose location is not its page's: its tag prints with its location
/// ("+FLD-202M1"), and the marks stand clear of the tag as it is printed, so that the tag keeps its place when the
/// sensors come. Measured by the tag alone ("-202M1") the marks of a cylinder turned a quarter stood on the printed
/// tag, and the drawing moved it over the cylinder.
#[test]
fn a_cylinder_s_tag_printed_with_its_location_keeps_its_place_beside_the_marks() {
    let node = |s: &Session, code: &str| {
        (s.query().structure_nodes().iter())
            .find(|(_, n)| n.code.as_str() == code)
            .map(|(id, _)| id.to_string())
            .expect("the location")
    };
    for rotate in 0..4u8 {
        for mirror in [false, true] {
            let case = format!("turned {rotate} mirrored {mirror}");
            let mut s = sample();
            let (cab, field) = (node(&s, "CAB"), node(&s, "FLD"));
            let [cylinder, _] = own_cylinders(&mut s, 4 * CELL);
            let page = s.page_tables("202").expect("page 202").page.to_string();
            for (kind, target, value) in [("page", page, cab), ("device", cylinder.to_string(), field)] {
                run(
                    &mut s,
                    "fields.set",
                    json!({"kind": kind, "targets": [target], "path": "structure.location", "value": value}),
                );
            }
            if rotate > 0 || mirror {
                let rep = main_rep(&s.query(), cylinder).id;
                run(
                    &mut s,
                    "rep.transform",
                    json!({"reps": [rep.to_string()], "rotate": rotate, "mirror": mirror}),
                );
            }
            let printed = |s: &Session| {
                let q = s.query();
                let (rep, short) = (main_rep(&q, cylinder), tag(&q, cylinder));
                (page_runs(&q, rep.page).into_iter())
                    .find(|(owner, words, _)| {
                        *owner == rep.id.as_uuid() && *words == format!("+FLD{short}")
                    })
                    .map(|(_, _, b)| b)
                    .unwrap_or_else(|| panic!("{case}: the tag printed with its location"))
            };
            let before = printed(&s);
            add(&mut s, &[cylinder], json!(["retracted", "extended"]));
            assert_eq!(printed(&s), before, "{case}: the marks move the tag");
        }
    }
}
