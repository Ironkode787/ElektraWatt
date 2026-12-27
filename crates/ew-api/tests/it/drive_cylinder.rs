// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drive a cylinder (doc 11 §7.1) on the sample's valve terminal -201K1, with parts of one's own made from the
//! starter's: `valve.drive` makes in one undo step the records a person draws by hand, and refuses whole and in words.

use std::collections::BTreeSet;

use ew_api::commands::{DriveValve, ExtendsParam, SpeedParam};
use ew_api::{AnyCommand, Session};
use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_schema::{
    ConnectionKind, Device, DeviceState, LibDocument, Part, Representation, SensorPosition, SlotKind,
};
use ew_units::{Nm, Pt2};
use serde_json::{Value, json};

use crate::common;

/// What these tests need of the sample, in one place: the valve on position 1 of its valve terminal -201K1 (page 201),
/// which drives -201M1, and the spare valve on position 3 (function text Spare); a changed sample moves here.
const TERMINAL: &str = "-201K1";
const DRIVING: &str = "-201K1-Q1";
const DRIVEN: &str = "-201M1";
const SPARE: &str = "-201K1-Q3";
/// The other spare valve beside it, and the sample's wired sensor at -201M1's retracted end.
const SPARE_2: &str = "-201K1-Q4";
const WIRED: &str = "-201B1";

fn run(s: &mut Session, name: &str, params: Value) -> ew_api::Receipt {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("{tag}: {e:?}")),
    )
}

/// A part of a library of one's own (`number`, the starter's `starter` under another number), embedded in the project
/// as Parts leaves a part one makes there.
pub(crate) fn own_part(s: &mut Session, starter: &str, number: &str, n: u128) -> Id<Part> {
    own_part_with(s, starter, number, n, |_| {})
}

/// [`own_part`] with `edit` made to its document.
pub(crate) fn own_part_with(
    s: &mut Session,
    starter: &str,
    number: &str,
    n: u128,
    edit: impl FnOnce(&mut Value),
) -> Id<Part> {
    let copy = s
        .library_parts()
        .into_iter()
        .find(|c| c.item.part_number.as_str() == starter)
        .unwrap_or_else(|| panic!("{starter}"));
    let mut copies: Vec<Value> = s
        .starter_embed_part(copy.id.as_uuid(), "")
        .expect("the closure resolves")
        .map_or_else(Vec::new, |e| e.copies)
        .into_iter()
        .filter(|d| d["$k"] != "part")
        .collect();
    let mut part = serde_json::to_value(LibDocument::Part(copy)).expect("a part document");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d00 + 2 * n);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d01 + 2 * n);
    let id: Id<Part> = ew_ids::v5::lib_copy_id(library, item);
    part["id"] = json!(id.to_string());
    part["library_id"] = json!(library.to_string());
    part["item_id"] = json!(item.to_string());
    part["part_number"] = json!(number);
    edit(&mut part);
    let parsed = LibDocument::from_value(part.clone()).expect("a part document");
    part["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    copies.push(part);
    run(s, "library.embed", json!({ "copies": copies }));
    id
}

/// The parts of one's own a column is made of: a cylinder, a one-way flow control and a cylinder sensor.
struct Own {
    cylinder: Id<Part>,
    flow_control: Id<Part>,
    sensor: Id<Part>,
}

fn own_parts(s: &mut Session) -> Own {
    Own {
        cylinder: own_part(s, "EW-GEN-CYL-1", "OWN-CYL-1", 0),
        flow_control: own_part(s, "EW-GEN-FCV-1", "OWN-FCV-1", 1),
        sensor: own_part(s, "EW-GEN-CYS-1", "OWN-CYS-1", 2),
    }
}

/// The card's `valve.drive` for `valve` with `actuator` and nothing else.
pub(crate) fn drive(valve: Id<Device>, actuator: Option<Id<Part>>) -> DriveValve {
    DriveValve {
        valve: Some(valve),
        terminal: None,
        module: None,
        position: None,
        fill: None,
        actuator,
        extends: ExtendsParam::With14,
        speed: SpeedParam::None,
        speed_part: None,
        plug_part: None,
        sensors: Vec::new(),
        sensor_part: None,
        location: None,
        function: None,
        cycles: None,
        load: None,
        copies: Vec::new(),
        sketch: false,
    }
}

/// `cmd` composed as the card sends it, run; the refusal in English.
fn refused(s: &mut Session, cmd: DriveValve) -> String {
    let any = s.drive_command(cmd).expect("composed");
    s.execute(&any).expect_err("refused").to_string()
}

/// The fluid lines of the project.
fn tubes(q: &Q) -> usize {
    q.connections()
        .iter()
        .filter(|(_, c)| matches!(c.kind, ConnectionKind::Fluid(_)))
        .count()
}

/// The findings of `rule` in the release run.
fn findings(s: &Session, rule: &str) -> usize {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == rule)
        .count()
}

/// The devices made from part `part`.
fn made_of(q: &Q, part: Id<Part>) -> Vec<Id<Device>> {
    q.devices()
        .iter()
        .filter(|(_, d)| d.own_part().is_some_and(|u| u.part.copy == part))
        .map(|(id, _)| id)
        .collect()
}

/// Rule 12 with parts of one's own: driving the spare -201K1-Q3 with flow controls, both sensors, a function text and a
/// duty makes one cylinder, two flow controls, two sensors and four tubes; the valve drives the cylinder through its
/// tubes, is used and carries no function text, its plugs gone; no port stays open and no `drives` link disagrees
/// (EW-FL-001, EW-FL-011); the toast names what it made; one Undo removes it all.
#[test]
fn a_column_of_ones_own_parts_drives_a_spare_valve_in_one_step() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    let q3 = device(&s, SPARE);
    let (open, disagree) = (findings(&s, "EW-FL-001"), findings(&s, "EW-FL-011"));
    let untyped = findings(&s, "EW-FL-007");
    let before = tubes(&s.query());
    let was = (**s.query().devices().get(q3).expect(SPARE)).clone();
    let cmd = DriveValve {
        speed: SpeedParam::FlowControls,
        speed_part: Some(own.flow_control),
        sensors: vec![SensorPosition::Retracted, SensorPosition::Extended],
        sensor_part: Some(own.sensor),
        function: Some("Clamp 1".into()),
        cycles: Some(json!(12)),
        load: Some(json!("300 N")),
        ..drive(q3, Some(own.cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    let r = s.execute(&any).unwrap_or_else(|e| panic!("{e}"));
    let q = s.query();
    let cylinder: Id<Device> = Id::from_uuid(common::made(&r));
    assert_eq!(made_of(&q, own.cylinder), [cylinder]);
    assert_eq!(made_of(&q, own.flow_control).len(), 2);
    assert_eq!(ew_derive::tracked_target(&q, q3), Some(cylinder));
    let sensors: Vec<(Option<SensorPosition>, Id<Device>)> = ew_derive::sensors_of(&q, cylinder)
        .into_iter()
        .map(|m| (m.at, m.sensor))
        .collect();
    assert_eq!(
        sensors.iter().map(|s| s.0.clone()).collect::<Vec<_>>(),
        [Some(SensorPosition::Retracted), Some(SensorPosition::Extended)]
    );
    assert!(sensors.iter().all(|(_, d)| made_of(&q, own.sensor).contains(d)));
    assert_eq!(tubes(&q) - before, 4);
    // Each of the four has a tube specification: the stretch behind a flow control, between threaded ports, takes the
    // part of its line, which the valve's push-in port asks.
    drop(q);
    assert_eq!(findings(&s, "EW-FL-007"), untyped);
    let q = s.query();
    let valve = q.devices().get(q3).expect(SPARE).clone();
    assert_eq!(valve.state, DeviceState::Used);
    assert!(valve.function_text.is_empty(), "{:?}", valve.function_text);
    let made = q.devices().get(cylinder).expect("the cylinder").clone();
    assert_eq!(ew_derive::text_in(&made.function_text, None), "Clamp 1");
    // The valve's output prints the function text of the cylinder its tubes reach (doc 10 §3.4): the valve has none.
    let k1 = device(&s, TERMINAL);
    let texts = q.get::<ew_derive::ChannelTexts>(k1);
    let printed: Vec<String> = q
        .get::<ew_derive::ChannelTargets>(k1)
        .iter()
        .filter(|t| t.device == Some(q3))
        .filter_map(|t| texts.iter().find(|(c, _)| *c == t.channel))
        .filter_map(|(_, t)| {
            t.function_text
                .as_ref()
                .map(|f| ew_derive::text_in(f, None).to_owned())
        })
        .collect();
    assert_eq!(printed, ["Clamp 1"]);
    let duty = made.duty.clone().expect("a duty");
    assert_eq!(
        (
            duty.cycles.map(|d| d.to_string()),
            duty.load.map(|d| d.to_string())
        ),
        (Some("12".into()), Some("300".into()))
    );
    let tag = ew_derive::short_tag(&q, cylinder);
    drop(q);
    assert_eq!(
        (findings(&s, "EW-FL-001"), findings(&s, "EW-FL-011")),
        (open, disagree)
    );
    let notices: Vec<String> = r.outcome.notices.iter().map(ew_api::Text::english).collect();
    assert_eq!(
        notices.first().map(String::as_str),
        Some(
            format!("Added {tag}, driven by {SPARE}, with 2 flow controls, 2 sensors and 4 tubes.").as_str()
        ),
        "{notices:?}"
    );
    // The command makes the `drives` link itself: N-FL-4 does not say again what "driven by" says.
    assert!(!notices.iter().any(|n| n.contains(" now drives ")), "{notices:?}");
    // One Undo removes the column and gives the valve back as it was.
    s.undo(&ew_api::Origin::Gui).unwrap();
    let q = s.query();
    assert!(made_of(&q, own.cylinder).is_empty());
    assert!(made_of(&q, own.flow_control).is_empty());
    assert_eq!(tubes(&q), before);
    let valve = (**q.devices().get(q3).expect(SPARE)).clone();
    assert_eq!((valve.state, valve.function_text), (was.state, was.function_text));
}

/// Rule 19: a valve that drives already, no actuator, a part of another kind, a missing or wrong speed part, exhaust
/// throttles on a terminal's valve and a sensor list without its part are refused whole and in words, nothing made.
#[test]
fn a_column_that_cannot_be_made_is_refused_in_words() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    let (q1, q3) = (device(&s, DRIVING), device(&s, SPARE));
    let before = tubes(&s.query());
    assert_eq!(
        refused(&mut s, drive(q1, Some(own.cylinder))),
        format!(
            "valve.drive: {DRIVING} already drives {DRIVEN}. Choose a position that does not drive anything."
        )
    );
    assert_eq!(
        refused(&mut s, drive(q3, None)),
        "valve.drive: choose an actuator: a cylinder, a gripper or a swivel unit. If the list is empty, create one with New part… at the bottom of the list."
    );
    assert_eq!(
        refused(&mut s, drive(q3, Some(own.flow_control))),
        "valve.drive: OWN-FCV-1 is not an actuator. Choose a cylinder, a gripper or a swivel unit."
    );
    let speed = |speed, part| DriveValve {
        speed,
        speed_part: part,
        ..drive(q3, Some(own.cylinder))
    };
    assert_eq!(
        refused(&mut s, speed(SpeedParam::FlowControls, None)),
        "valve.drive: choose the flow control part"
    );
    assert_eq!(
        refused(&mut s, speed(SpeedParam::FlowControls, Some(own.cylinder))),
        "valve.drive: OWN-CYL-1 is not a one-way flow control. Choose one from the list."
    );
    assert_eq!(
        refused(
            &mut s,
            speed(SpeedParam::ExhaustThrottles, Some(own.flow_control))
        ),
        format!(
            "valve.drive: {SPARE} exhausts through the galleries of {TERMINAL}. Throttle the working lines instead."
        )
    );
    let sensors = DriveValve {
        sensors: vec![SensorPosition::Retracted],
        ..drive(q3, Some(own.cylinder))
    };
    assert_eq!(refused(&mut s, sensors), "valve.drive: choose the sensor part");
    assert_eq!(tubes(&s.query()), before);
}

/// Rule 19 on an empty position: the valve the command would put there is named as the terminal names it, -201K1-Q4,
/// not by its letter and counter alone, both where the valve refuses (exhaust throttles, rule 7) and where its column
/// does not fit (rule 11).
#[test]
fn a_refusal_on_an_empty_position_names_its_valve_as_the_terminal_does() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    let (terminal, q4) = (device(&s, TERMINAL), device(&s, "-201K1-Q4"));
    let fill = s
        .query()
        .devices()
        .get(q4)
        .and_then(|d| d.own_part())
        .map(|u| u.part.copy);
    run(
        &mut s,
        "valve.set_occupancy",
        json!({"module": terminal.to_string(), "position": 4, "occupancy": "empty"}),
    );
    let on_empty = |speed, speed_part| DriveValve {
        valve: None,
        terminal: Some(terminal),
        position: Some(4),
        fill,
        speed,
        speed_part,
        ..drive(q4, Some(own.cylinder))
    };
    assert_eq!(
        refused(
            &mut s,
            on_empty(SpeedParam::ExhaustThrottles, Some(own.flow_control))
        ),
        format!(
            "valve.drive: {TERMINAL}-Q4 exhausts through the galleries of {TERMINAL}. Throttle the working lines instead."
        )
    );
    // An air supply drawn on a bend of the column's first tube.
    let ghost = s
        .drive_ghost(&on_empty(SpeedParam::None, None), None)
        .expect("the ghost");
    let at = ghost
        .tubes
        .first()
        .and_then(|t| t.get(1).copied())
        .expect("a bend");
    let key = "ew.iso.air-supply@qet10";
    if let Some(embed) = s.starter_embed(key) {
        run(&mut s, "library.embed", json!(embed));
    }
    let symbol = s.starter_symbol_copy(key).expect("the starter air supply");
    run(
        &mut s,
        "device.place",
        json!({"page": ghost.page.to_string(), "symbol": symbol.to_string(), "pos": [at.0, at.1],
            "target": {"new_device": {"letter": "X"}}}),
    );
    let words = refused(&mut s, on_empty(SpeedParam::None, None));
    assert!(
        words.starts_with(&format!("valve.drive: the column of {TERMINAL}-Q4 would cross")),
        "{words}"
    );
}

/// §3.4 rule 3 on a column's cylinder: a sensor's mark stands one grid step beyond the outline or beyond the actuator's
/// texts on that side, whichever lies further. Its tag and function text, which the column stands above it, lift the
/// marks over them; moved beside the outline, they lift nothing, and the marks stand one step above the outline (two
/// at most, rounded outward to the grid).
#[test]
fn the_marks_of_a_columns_sensors_clear_the_texts_on_their_side_alone() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    let cmd = DriveValve {
        speed: SpeedParam::FlowControls,
        speed_part: Some(own.flow_control),
        sensors: vec![SensorPosition::Retracted, SensorPosition::Extended],
        sensor_part: Some(own.sensor),
        function: Some("Clamp 1".into()),
        ..drive(device(&s, SPARE), Some(own.cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    s.execute(&any).expect("driven");
    let q = s.query();
    let [cylinder] = made_of(&q, own.cylinder)[..] else {
        panic!("one cylinder")
    };
    let rid = (*q.get::<ew_derive::MainRep>(cylinder)).expect("drawn");
    let rep: Representation = (**q.reps().get(rid).expect("the representation")).clone();
    let symbol = q.symbols().get(rep.symbol).expect("its symbol").item.clone();
    let grid = ew_derive::page_grid(&q, rep.page);
    let step = i64::try_from(grid.num() / grid.den()).expect("a step");
    let (lo, hi) = symbol.graphic_bounds().expect("graphics");
    let top = [lo, hi]
        .into_iter()
        .map(|p| ew_derive::rep_point(&rep, grid, p).expect("on the page").y.0)
        .min()
        .expect("a top");
    // How far the retracted mark's foot stands above the outline, where rule 3 places it now.
    let foot = |q: &Q| {
        let m = ew_derive::sensors_of(q, cylinder)
            .into_iter()
            .find(|m| m.at == Some(SensorPosition::Retracted))
            .expect("the retracted sensor");
        let f = ew_derive::mark_function(q, m.sensor).expect("a mark function");
        let r = q.idx().reps_of_function(f).next().expect("the mark is drawn");
        let mut mark: Representation = (**q.reps().get(r).expect("the mark")).clone();
        let mark_symbol = q.symbols().get(mark.symbol).expect("its symbol").item.clone();
        let place = ew_derive::sensor_mark_place(q, cylinder, &SensorPosition::Retracted, &mark_symbol)
            .expect("a place");
        (mark.pos, mark.orient) = (place.pos, place.orient);
        let (mlo, mhi) = mark_symbol.graphic_bounds().expect("graphics");
        let bottom = [mlo, mhi]
            .into_iter()
            .map(|p| ew_derive::rep_point(&mark, grid, p).expect("on the page").y.0)
            .max()
            .expect("a foot");
        top - bottom
    };
    assert!(
        foot(&q) > 2 * step + 1,
        "the texts above the outline lift the marks over them"
    );
    drop(q);
    // The tag and the function text moved beside the outline, nine steps left of it and a step above its top: higher
    // than the outline, but not over the marks. The point of the text frame that lands there, whatever the turn.
    let x0 = [lo, hi, Pt2::new(lo.x, hi.y), Pt2::new(hi.x, lo.y)]
        .into_iter()
        .map(|p| ew_derive::rep_point(&rep, grid, p).expect("on the page").x.0)
        .min()
        .expect("a left edge");
    let target = Pt2::new(Nm(x0 - 9 * step), Nm(top - step));
    let frame = ew_derive::text_frame(&rep, &symbol);
    let (tx, ty) = (target.x.0 - rep.pos.x.0, target.y.0 - rep.pos.y.0);
    let left = [
        (tx, ty),
        (-ty, tx),
        (-tx, -ty),
        (ty, -tx),
        (-tx, ty),
        (ty, tx),
        (tx, -ty),
        (-ty, -tx),
    ]
    .into_iter()
    .map(|(x, y)| Pt2::new(Nm(x), Nm(y)))
    .min_by_key(|l| {
        frame.place(*l).map_or(i64::MAX, |p| {
            (p.x.0 - target.x.0).abs() + (p.y.0 - target.y.0).abs()
        })
    })
    .map(|l| [l.x.0, l.y.0])
    .expect("a point");
    for (i, slot) in symbol.text_slots.iter().enumerate() {
        if matches!(slot.kind, SlotKind::Tag | SlotKind::FunctionText) {
            run(
                &mut s,
                "rep.text_set",
                json!({"rep": rid.to_string(), "slot": i, "pos": left}),
            );
        }
    }
    let gap = foot(&s.query());
    // A step and a nanometre more: the grid's points are rounded to the nanometre.
    assert!(
        (step..=2 * step + 1).contains(&gap),
        "the mark's foot {gap} above the outline, a step is {step}"
    );
}

/// The drafting findings of the project in the online run, each its rule and message.
fn drafting(s: &Session) -> BTreeSet<(String, String)> {
    s.check(&ew_api::checks::DRAFTING, ew_api::checks::CheckMode::Online)
        .findings
        .iter()
        .map(|f| (f.rule.to_owned(), f.message().clone()))
        .collect()
}

/// Rules 4 and 11: the column's rows make room for the texts that print in them, so driving the spare valve of the
/// sample, with flow controls and without, adds no layout finding (EW-CORE: a tube through a text, a number on a
/// symbol, …), compared by rule and message; what a new tube or device asks of its data (a length, a place in the
/// cabinet) is no layout finding.
#[test]
fn a_column_on_the_sample_adds_no_layout_finding() {
    for speed in [SpeedParam::FlowControls, SpeedParam::None] {
        let mut s = common::sample();
        assert_eq!(spare_column(&mut s, speed), [], "{speed:?}");
    }
}

/// The layout findings driving the sample's spare valve with `speed` and both sensors adds, by rule and message.
fn spare_column(s: &mut Session, speed: SpeedParam) -> Vec<(String, String)> {
    let own = own_parts(s);
    let before = drafting(s);
    let cmd = DriveValve {
        speed,
        speed_part: (speed == SpeedParam::FlowControls).then_some(own.flow_control),
        sensors: vec![SensorPosition::Retracted, SensorPosition::Extended],
        sensor_part: Some(own.sensor),
        function: Some("Clamp 1".into()),
        ..drive(device(s, SPARE), Some(own.cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    s.execute(&any).unwrap_or_else(|e| panic!("{speed:?}: {e}"));
    (drafting(s).difference(&before))
        .filter(|(rule, _)| rule.starts_with("EW-CORE-"))
        .cloned()
        .collect()
}

/// The texts a column was drawn with stand where the command chose: a function text typed longer afterwards that then
/// prints on its neighbour's is a finding. Where a person sets the places, and in a project whose places do not say
/// who chose them (an older one), the overlap is the person's own; the texts put back keep nothing of the command.
#[test]
fn a_text_drive_a_cylinder_placed_is_measured_until_a_person_places_it() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    for valve in [SPARE, SPARE_2] {
        let cmd = DriveValve {
            function: Some("Eject".into()),
            ..drive(device(&s, valve), Some(own.cylinder))
        };
        let any = s.drive_command(cmd).expect("composed");
        s.execute(&any).unwrap_or_else(|e| panic!("{valve}: {e}"));
    }
    let long = "Clamp the workpiece at the infeed of the station";
    let on = |s: &Session| {
        (s.layout_report(Some("201"))
            .expect("measured")
            .iter()
            .flat_map(|p| &p.texts_on_texts))
        .filter(|t| t.text == long || t.other == long)
        .count()
    };
    let cylinders = made_of(&s.query(), own.cylinder);
    let reps: Vec<Representation> = (cylinders.iter())
        .map(|d| crate::cylinder_sensors::main_rep(&s.query(), *d))
        .collect();
    assert_eq!(reps.len(), 2);
    let left = usize::from(reps[1].pos.x < reps[0].pos.x);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [cylinders[left].to_string()], "path": "function_text", "value": long}),
    );
    assert!(on(&s) > 0, "the long text prints on its neighbour's");
    // As a file of an earlier version holds the places.
    let slots = |r: &Representation, older: bool| {
        let mut v = serde_json::to_value(&r.text_slots).expect("the places");
        for o in v.as_array_mut().into_iter().flatten().filter(|_| older) {
            o.as_object_mut().map(|o| o.remove("by_program"));
        }
        v
    };
    for older in [true, false] {
        for r in &reps {
            run(
                &mut s,
                "fields.set",
                json!({"kind": "representation", "targets": [r.id.to_string()], "path": "text_slots", "value": slots(r, older)}),
            );
        }
        assert_eq!(on(&s) == 0, older);
    }
    for r in &reps {
        for o in r.text_slots.iter() {
            let at = o.pos.expect("a place");
            run(
                &mut s,
                "rep.text_set",
                json!({"rep": r.id.to_string(), "slot": o.slot, "pos": [at.x.0, at.y.0]}),
            );
        }
    }
    assert_eq!(on(&s), 0, "a person's own places");
    for r in &reps {
        run(
            &mut s,
            "fields.set",
            json!({"kind": "representation", "targets": [r.id.to_string()], "path": "text_slots", "value": slots(r, false)}),
        );
        run(&mut s, "rep.texts_reset", json!({"reps": [r.id.to_string()]}));
        assert!(
            s.query()
                .reps()
                .get(r.id)
                .expect("the cylinder")
                .text_slots
                .is_empty()
        );
    }
}

/// Rule 9 and §3.4 rule 3 for cylinders in the field: a driven cylinder stands in +FLD, so its tag prints the location
/// before it and starts left of the outline, under the texts of its retracted sensor. With the three lines a connected
/// sensor prints, whether it is wired (the sample's -201B1, mounted on the new cylinder) or plugged, and with a second
/// column beside it, no text lies on another and none on a symbol.
#[test]
fn a_field_cylinders_long_tag_and_its_sensors_texts_stand_clear() {
    for (valves, wired) in [
        (&[SPARE][..], true),
        (&[SPARE], false),
        (&[SPARE, SPARE_2], false),
    ] {
        let mut s = common::sample();
        let own = own_parts(&mut s);
        let before = drafting(&s);
        for valve in valves {
            let sensors = if wired {
                vec![SensorPosition::Extended]
            } else {
                vec![SensorPosition::Retracted, SensorPosition::Extended]
            };
            let cmd = DriveValve {
                sensors,
                sensor_part: Some(own.sensor),
                function: Some("Lift".into()),
                ..drive(device(&s, valve), Some(own.cylinder))
            };
            let any = s.drive_command(cmd).expect("composed");
            s.execute(&any).unwrap_or_else(|e| panic!("{valve}: {e}"));
        }
        let cylinders = made_of(&s.query(), own.cylinder);
        if wired {
            // Its mount and its mark go in one step, and the new mount draws the mark at the new cylinder.
            let sensor = device(&s, WIRED);
            let (link, mark) = {
                let q = s.query();
                let function = ew_derive::mark_function(&q, sensor).expect("its mark's function");
                let mark = q.idx().reps_of_function(function).next().expect("its mark");
                (ew_derive::mount_of(&q, sensor).expect("mounted").link, mark)
            };
            run(
                &mut s,
                "edit.delete",
                json!({"targets": [
                    {"kind": "device_link", "id": link.to_string()},
                    {"kind": "representation", "id": mark.to_string()},
                ]}),
            );
            run(
                &mut s,
                "device.link",
                json!({"from": sensor.to_string(), "to": cylinders[0].to_string(), "kind": "senses", "at": "retracted"}),
            );
        }
        for sensor in made_of(&s.query(), own.sensor) {
            let input = ew_derive::free_inputs(&s.query(), None)[0].channel;
            run(
                &mut s,
                "sensor.connect",
                json!({"sensors": [{"sensor": sensor.to_string(), "input": input.to_string()}]}),
            );
        }
        let page = Id::from_uuid(s.resolve_reference("folio:201").expect("201"));
        for cylinder in &cylinders {
            let tag = (s.query().get::<ew_derive::DisplayedTag>((*cylinder, page))).to_string();
            assert!(tag.starts_with("+FLD-"), "{tag}");
        }
        let on_another: Vec<_> = (drafting(&s).difference(&before))
            .filter(|(rule, _)| rule == "EW-CORE-075" || rule == "EW-CORE-076")
            .cloned()
            .collect();
        assert_eq!(on_another, [], "{valves:?}, wired: {wired}");
    }
}

/// Rules 4 and 11 on a terminal's second part: the sample's terminal cut after its first position draws the spare
/// valve on a page of its own, where its column with flow controls adds no layout finding either.
#[test]
fn a_column_on_a_terminals_second_part_adds_no_layout_finding() {
    let mut s = common::sample();
    let p201 = s.resolve_reference("folio:201").expect("201");
    let terminal = device(&s, TERMINAL).as_uuid();
    crate::terminal_parts::draw_parts(&mut s, terminal, &[(1, Some(p201)), (2, None)]).expect("the cut");
    let q = s.query();
    let page = ew_derive::cell_part(&q, Id::from_uuid(terminal), 2).map(|p| p.page);
    assert_ne!(
        page,
        Some(Id::from_uuid(p201)),
        "the spare valve on the second part"
    );
    drop(q);
    assert_eq!(spare_column(&mut s, SpeedParam::FlowControls), []);
}

/// Rule 9 and the fault of a turned actuator's tag: the column writes where each of its texts stands, so that every
/// text its pieces print (the cylinder, turned a quarter, with its tag and function text, and the flow controls with
/// their tags) lies inside a box the fit measures for that piece; and so does the tag of the valve, which stands in its
/// terminal's cell and prints under the box, where a neighbouring column's fit measures it.
#[test]
fn a_columns_texts_print_inside_the_boxes_its_fit_measures() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    let spare = device(&s, SPARE);
    let seated = (s.query().reps().iter())
        .filter(|(_, r)| r.box_.is_none())
        .find(|(_, r)| {
            (r.functions.first()).and_then(|f| s.query().functions().get(*f)?.device) == Some(spare)
        })
        .map(|(id, _)| id)
        .expect("the spare valve's symbol");
    let mut before: BTreeSet<_> = s.query().reps().iter().map(|(id, _)| id).collect();
    before.remove(&seated);
    let cmd = DriveValve {
        speed: SpeedParam::FlowControls,
        speed_part: Some(own.flow_control),
        function: Some("Clamp 1".into()),
        ..drive(device(&s, SPARE), Some(own.cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    s.execute(&any).expect("driven");
    let q = s.query();
    let made: Vec<_> = (q.reps().iter()).filter(|(id, _)| !before.contains(id)).collect();
    let page = made.first().map(|(_, r)| r.page).expect("pieces drawn");
    let printed = crate::cylinder_sensors::page_runs(&q, page);
    let mut seen = 0;
    for (id, rec) in &made {
        let Some(d) = rec
            .functions
            .first()
            .and_then(|f| q.functions().get(*f))
            .and_then(|f| f.device)
        else {
            continue;
        };
        let (symbol, rep) = ew_derive::drawn(&q, rec).expect("drawn");
        let boxes: Vec<_> = ew_derive::drive_column::rep_fit_items(&q, &rep, &symbol, Some(d), true)
            .into_iter()
            .filter_map(|i| match i.shape {
                ew_derive::drive_column::FitShape::Text(r) => Some(r),
                _ => None,
            })
            .collect();
        // A printed run (its line's box, higher than the em the fit takes) lies in a box when its middle does and its
        // length along the box's line stays inside it, but for a few hundredths of a millimetre of rounding.
        let within = |(lo, hi): (ew_units::Pt2, ew_units::Pt2)| {
            let (mx, my) = ((lo.x.0 + hi.x.0) / 2, (lo.y.0 + hi.y.0) / 2);
            boxes.iter().any(|b| {
                let (b0, b1) = (b.min(), b.max());
                let middle = (b0.x.0..=b1.x.0).contains(&mx) && (b0.y.0..=b1.y.0).contains(&my);
                let along = if b1.x.0 - b0.x.0 >= b1.y.0 - b0.y.0 {
                    lo.x.0 >= b0.x.0 - 50_000 && hi.x.0 <= b1.x.0 + 50_000
                } else {
                    lo.y.0 >= b0.y.0 - 50_000 && hi.y.0 <= b1.y.0 + 50_000
                };
                middle && along
            })
        };
        // The texts the column places: the tag and the actuator's function text (a port's name stays at its slot).
        let tag = (*q.get::<ew_derive::DisplayedTag>((d, page))).clone();
        let placed = [tag.as_str(), "Clamp 1"];
        let ours = |(owner, words, _): &&(Uuid, String, _)| {
            *owner == id.as_uuid() && placed.contains(&words.as_str())
        };
        for (_, _, run) in printed.iter().filter(ours) {
            assert!(within(*run), "{tag}: a text at {run:?} outside {boxes:?}");
            seen += 1;
        }
    }
    let turned = made.iter().any(|(_, r)| r.orient != ew_units::Orient2::R0);
    assert!(
        turned && seen == 5,
        "a turned piece, the column's four texts and the valve's tag: {seen}"
    );
}

/// The project's devices, representations and connections as written, by ID.
fn records(q: &Q) -> std::collections::BTreeMap<Uuid, Value> {
    let mut out = std::collections::BTreeMap::new();
    for (id, r) in q.reps().iter() {
        out.insert(id.as_uuid(), serde_json::to_value(&**r).expect("JSON"));
    }
    for (id, d) in q.devices().iter() {
        out.insert(id.as_uuid(), serde_json::to_value(&**d).expect("JSON"));
    }
    for (id, c) in q.connections().iter() {
        out.insert(id.as_uuid(), serde_json::to_value(&**c).expect("JSON"));
    }
    out
}

/// Rules 9 and 11 over the class: neighbouring positions of a valve terminal of one's own, eight of 5/2 valves or five
/// of the wider 5/3 ones the page's width holds, each filled and driven in turn as Next position drives them (with flow
/// controls or without, both sensors), on a fluid page whose folio has one to four digits and with a terminal whose
/// counter has one or two digits, so that the tags run from -3R1 to -1201R16 and from -3K1-Q1 to -1201K12-Q8: every
/// column is applied, the page then has no layout finding (EW-CORE) it had not before, and every record a column made is
/// the same, as written, after each neighbour is made.
#[test]
fn neighbouring_columns_fit_on_pages_of_every_folio() {
    let folios = [3u32, 21, 201, 1201].into_iter().enumerate();
    for ((seed, folio), counter) in folios.flat_map(|f| [(f, 1u32), (f, 12)]) {
        for speed in [SpeedParam::FlowControls, SpeedParam::None] {
            for (valve, positions) in [("EW-GEN-VLV-3", 8), ("EW-GEN-VLV-53", 5)] {
                let case = format!("page {folio}, terminal K{counter}, {speed:?}, {valve}");
                let mut s = common::new_project(seed as u64);
                run(&mut s, "page.create", json!({"kind": "fluid", "number": folio}));
                let page = s.page_tables(&folio.to_string()).expect("the page").page;
                let (_, doc) = crate::valve_count::own_terminal(&s, "VT-8", None, 8);
                let terminal = crate::valve_count::place_on(
                    &mut s,
                    page,
                    &doc,
                    Some(8),
                    (20_000_000, 110_000_000),
                    None,
                )
                .unwrap_or_else(|e| panic!("{case}: {e}"));
                let target = json!([terminal.to_string()]);
                let set =
                    json!({"kind": "device", "targets": target, "path": "tag.counter", "value": counter});
                run(&mut s, "fields.set", set);
                let own = own_parts(&mut s);
                let fill = common::library_part(&s, valve);
                let copies = crate::valve_count::valve_copies(&s, terminal, fill);
                let before = drafting(&s);
                let mut made = std::collections::BTreeMap::new();
                for position in 1..=positions {
                    let start = records(&s.query());
                    let cmd = DriveValve {
                        valve: None,
                        terminal: Some(Id::from_uuid(terminal)),
                        position: Some(position),
                        fill: Some(Id::from_uuid(fill)),
                        copies: copies.clone(),
                        speed,
                        speed_part: (speed == SpeedParam::FlowControls).then_some(own.flow_control),
                        sensors: vec![SensorPosition::Retracted, SensorPosition::Extended],
                        sensor_part: Some(own.sensor),
                        function: Some(format!("Clamp {position}")),
                        ..drive(Id::from_uuid(terminal), Some(own.cylinder))
                    };
                    let any = s.drive_command(cmd).expect("composed");
                    s.execute(&any)
                        .unwrap_or_else(|e| panic!("{case}, position {position}: {e}"));
                    let now = records(&s.query());
                    for (id, was) in &made {
                        assert_eq!(
                            now.get(id),
                            Some(was),
                            "{case}: {id} changed at position {position}"
                        );
                    }
                    made.extend(now.into_iter().filter(|(id, _)| !start.contains_key(id)));
                }
                let added: Vec<_> = (drafting(&s).difference(&before))
                    .filter(|(rule, _)| rule.starts_with("EW-CORE-"))
                    .cloned()
                    .collect();
                assert_eq!(added, [], "{case}");
            }
        }
    }
}

/// Rule 11: a neighbour's tag is measured as the page prints it. A cylinder left of the spare valve's column whose tag
/// alone ("-201M3") ends before the column leaves the column its room; in another location than the page's its tag
/// prints as "+FLD-201M3" and reaches into the column, so that the drive is refused and names the neighbour.
#[test]
fn a_neighbour_s_tag_printed_with_its_location_takes_its_room_from_the_column() {
    let mut s = common::sample();
    let own = own_parts(&mut s);
    let [cabinet, field] = ["CAB", "FLD"].map(|code| {
        (s.query().structure_nodes().iter())
            .find(|(_, n)| n.code.as_str() == code)
            .map(|(id, _)| id.to_string())
            .expect("the location")
    });
    let page = s.page_tables("201").expect("page 201").page;
    let key = "ew.iso.cylinder-double-acting@qet10";
    let symbol = s.starter_symbol_copy(key).expect("a cylinder's symbol");
    let copies = s.starter_embed(key).map_or_else(Vec::new, |e| e.copies);
    let at = s
        .slot_box(page, (111_458_330, 84_666_667), 1)
        .expect("a grid point")
        .0;
    let start: BTreeSet<_> = s.query().devices().iter().map(|(id, _)| id).collect();
    run(
        &mut s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [at.0, at.1],
            "target": {"new_device": {"letter": "M"}}, "copies": copies}),
    );
    let neighbour = (s.query().devices().iter().map(|(id, _)| id))
        .find(|d| !start.contains(d))
        .expect("the neighbour");
    // A new cylinder stands with those already drawn, in +FLD: this one first in its page's own location.
    let stand = |s: &mut Session, location: &str| {
        run(
            s,
            "fields.set",
            json!({"kind": "device", "targets": [neighbour.to_string()], "path": "structure.location",
                "value": location}),
        );
    };
    stand(&mut s, &cabinet);
    let any = |s: &mut Session| {
        let spare = device(s, SPARE);
        s.drive_command(drive(spare, Some(own.cylinder)))
            .expect("composed")
    };
    let cmd = any(&mut s);
    s.execute(&cmd).expect("the column has its room");
    s.undo(&ew_api::Origin::Gui).expect("undone");
    stand(&mut s, &field);
    let cmd = any(&mut s);
    let refusal = s.execute(&cmd).expect_err("refused").to_string();
    let tag = ew_derive::short_tag(&s.query(), neighbour);
    assert!(refusal.contains(&format!("would cross {tag}")), "{refusal}");
}

/// A valve without a text of its own says in Properties that it follows the cylinder it drives, with that cylinder's
/// text, as its output prints it; a text typed there is the valve's own, and emptying it brings the cylinder's back. The
/// row showed "—", as if nothing were printed.
#[test]
fn a_valve_without_a_text_shows_the_text_of_its_cylinder() {
    let mut s = common::sample();
    let valve = device(&s, "-201K1-Q1");
    let row = |s: &Session| {
        let sheet = s.property_sheet(&[valve.as_uuid()]);
        (sheet.sections.iter().flat_map(|x| &x.rows))
            .find(|r| r.key == "device/function_text")
            .map(|r| (r.value.clone(), r.provenance.clone()))
            .expect("the row")
    };
    let follows = |s: &Session| {
        let (value, from) = row(s);
        assert!(
            matches!(&value, ew_api::output::RowValue::One { text, .. } if text == "Clamp"),
            "{value:?}"
        );
        let from_cylinder = ew_api::Text::bare("-201M1".to_owned());
        assert_eq!(
            from,
            ew_api::output::Provenance::Inherited { from: from_cylinder }
        );
    };
    follows(&s);
    let mut set = |text: serde_json::Value| {
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [valve.to_string()], "path": "function_text", "value": text}),
        );
        (
            row(&s),
            s.query()
                .devices()
                .get(valve)
                .expect("the valve")
                .function_text
                .is_empty(),
        )
    };
    let ((value, from), _) = set(json!("Own"));
    assert!(matches!(&value, ew_api::output::RowValue::One { text, .. } if text == "Own"));
    assert!(!matches!(from, ew_api::output::Provenance::Inherited { .. }));
    let (_, emptied) = set(json!(null));
    assert!(emptied, "nothing of the cylinder is stored on the valve");
    follows(&s);
}

/// Several devices whose texts differ say that the text varies, as every other row does, also where each has its text
/// from another device; the row showed "—".
#[test]
fn devices_that_follow_different_texts_say_that_the_text_varies() {
    let s = common::sample();
    let (valve, spare) = (device(&s, DRIVING), device(&s, SPARE));
    let sensor = {
        let q = s.query();
        let cylinder = device(&s, DRIVEN);
        let sensors = ew_derive::sensors_of(&q, cylinder);
        (sensors.into_iter().map(|m| m.sensor))
            .find(|d| q.devices().get(*d).is_some_and(|x| x.function_text.is_empty()))
            .expect("a sensor without a text of its own")
    };
    let texts = |targets: &[Id<Device>]| {
        let targets: Vec<_> = targets.iter().map(|d| d.as_uuid()).collect();
        let sheet = s.property_sheet(&targets);
        let row = (sheet.sections.iter().flat_map(|x| &x.rows))
            .find(|r| r.key == "device/function_text")
            .expect("the row");
        match &row.value {
            ew_api::output::RowValue::Varies { texts, .. } => texts.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(texts(&[valve, sensor]).len(), 2);
    // One that follows beside one with a text of its own.
    assert!(texts(&[valve, spare]).contains(&"Clamp".to_owned()));
}

/// A valve set spare that still has its cylinder prints "Spare", on the page and in the lists: its Properties do not say
/// that it follows the cylinder's text.
#[test]
fn a_spare_valve_does_not_follow_the_text_of_its_cylinder() {
    let mut s = common::sample();
    let valve = device(&s, DRIVING);
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [valve.to_string()], "path": "state", "value": "spare"}),
    );
    let q = s.query();
    assert!(
        ew_derive::tracked_target(&q, valve).is_some(),
        "it still drives its cylinder"
    );
    assert!(
        !ew_derive::auto_function_text(&q, valve).is_empty(),
        "it prints Spare"
    );
    let sheet = s.property_sheet(&[valve.as_uuid()]);
    let row = (sheet.sections.iter().flat_map(|x| &x.rows))
        .find(|r| r.key == "device/function_text")
        .expect("the row");
    assert!(
        !matches!(row.provenance, ew_api::output::Provenance::Inherited { .. }),
        "{:?} {:?}",
        row.value,
        row.provenance
    );
}

/// On `ew.iso.cylinder-single-acting` without a function text, the cylinder's value stands clear of the cylinder's
/// lower edge and of its port label at rank 0 (starter symbol layout).
#[test]
fn single_acting_cylinder_value_stands_clear_of_its_edge() {
    let mut s = common::sample();
    let q3 = device(&s, SPARE);
    let cylinder = own_part(&mut s, "EW-GEN-CYL-2", "OWN-SA-1", 40);
    let cmd = DriveValve {
        function: None,
        ..drive(q3, Some(cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    run(&mut s, &any.name, any.params);
    let cyl = {
        let q = s.query();
        made_of(&q, cylinder)[0]
    };
    let rep_id = {
        let q = s.query();
        (*q.get::<ew_derive::MainRep>(cyl)).expect("cylinder rep")
    };
    run(&mut s, "rep.texts_reset", json!({"reps": [rep_id.to_string()]}));
    let draft = s.page_draft("201").expect("page 201 draft");
    let part = draft
        .parts
        .iter()
        .find(|p| p.id.0 == rep_id.as_uuid())
        .expect("cylinder part in draft");
    let body = part.bounds();
    let settled = ew_drafting::settle_labels(&draft);
    let value = settled
        .iter()
        .find_map(|st| {
            let l = draft.labels.iter().find(|l| l.id == st.id)?;
            (matches!(l.owner, ew_drafting::Owner::Part(p) if p.0 == rep_id.as_uuid()) && l.overfull)
                .then_some((st.rect, st.rank))
        })
        .expect("value label on cylinder");
    let pin = settled
        .iter()
        .find_map(|st| {
            let l = draft.labels.iter().find(|l| l.id == st.id)?;
            (matches!(l.owner, ew_drafting::Owner::Part(p) if p.0 == rep_id.as_uuid())
                && matches!(l.kind, ew_drafting::LabelKind::PinNumber(_)))
            .then_some(st.rect)
        })
        .expect("port label on cylinder");
    // The barrel runs from y = 5 mm to y = 11 mm in symbol coordinates (6 mm = 24 drafting ticks).
    let barrel_bottom = body.y0 + 24;
    assert_eq!(value.1, 0, "value moved from its slot: {value:?}, pin={pin:?}");
    assert!(
        value.0.y0 > barrel_bottom,
        "value stands on or above barrel bottom {barrel_bottom}: {value:?}"
    );
    assert!(
        value.0.x0 > pin.x1,
        "value overlaps port label {pin:?}: {value:?}"
    );
}
