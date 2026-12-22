// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A sensor's lead is a pre-assembled cable of the project (doc 08 §7.2, §7.3; doc 11 §3.4 rules 6 and 7): the one
//! reading `pre_assembled` through every list, check, form and drawing. On the sample's two wired sensors, given a
//! part of one's own, their wires taken out of any cable first.

use ew_api::output::{RowExport, row_export};
use ew_api::Session;
use ew_derive::{EndTreatment, MarkerText, Q, TreatedBy, WireRecordSet};
use ew_ids::Id;
use ew_schema::{Connection, ConnectionKind, Device, Endpoint, Function};
use serde_json::{Value, json};

use crate::common::{self, run_cmd};
use crate::drive_cylinder::own_part_with;

/// The sample's two wired sensors, on one cylinder and one strip.
const SENSORS: [&str; 2] = ["-201B1", "-201B2"];

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("{tag}: {e:?}")),
    )
}

/// The sample `s`, its two wired sensors `SENSORS` made from a sensor part of one's own whose document `edit` changed, and
/// their wires in no cable.
fn sample_with(mut s: Session, edit: impl FnOnce(&mut Value)) -> (Session, [Id<Device>; 2]) {
    let sensors = SENSORS.map(|t| device(&s, t));
    for sensor in sensors {
        for w in wires(&s, sensor) {
            if let Some(cable) = s.cable_of_wire(w.as_uuid()) {
                run_cmd(&mut s, "cable.delete", json!({"cable": cable.to_string()}));
            }
        }
    }
    let part = own_part_with(&mut s, "EW-GEN-CYS-1", "OWN-CYS-1", 40, edit);
    let devices = sensors.map(|d| d.to_string());
    run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": devices, "part": part.to_string(), "mode": "replace"}),
    );
    (s, sensors)
}

/// [`sample_with`] the starter's sensor under a number of one's own.
fn sample() -> (Session, [Id<Device>; 2]) {
    sample_with(common::sample(), |_| {})
}

/// The wires at the pins BN, BK and BU of a sensor's electrical symbol, in that order.
fn wires(s: &Session, sensor: Id<Device>) -> Vec<Id<Connection>> {
    let q = s.query();
    let f = ew_derive::electrical_function(&q, sensor).expect("an electrical function");
    ["BN", "BK", "BU"]
        .into_iter()
        .map(|pin| {
            let idx = (q.get::<ew_derive::FunctionCps>(f).iter())
                .find(|c| c.designation == pin)
                .unwrap_or_else(|| panic!("the pin {pin}"))
                .idx;
            let at = Endpoint::Cp(f, idx);
            (q.connections().iter())
                .find(|(_, c)| c.a == at || c.b == at)
                .map(|(id, _)| id)
                .unwrap_or_else(|| panic!("a wire at {pin}"))
        })
        .collect()
}

/// The wires of `sensor` made the cores BN, BK and BU of a new cable of `length` nanometres; the cable.
fn cable_of(s: &mut Session, sensor: Id<Device>, length: i64) -> Id<Device> {
    let cores: Vec<Value> = (["BN", "BK", "BU"].into_iter().zip(wires(s, sensor)))
        .map(|(c, w)| {
            json!({"core": c, "colour": [c], "csa": "0.25", "wires": [w.to_string()]})
        })
        .collect();
    let r = run_cmd(
        s,
        "cable.apply",
        json!({"cable": {"new": {"conductors": cores}}, "length": {"manual": length}}),
    );
    Id::from_uuid(common::made(&r))
}

fn set(s: &mut Session, target: Id<Device>, path: &str, value: Value) {
    run_cmd(
        s,
        "fields.set",
        json!({"kind": "device", "targets": [target.to_string()], "path": path, "value": value}),
    );
}

/// A lead of 2 m on `sensor`, ticked Pre-assembled.
fn lead_of(s: &mut Session, sensor: Id<Device>) -> Id<Device> {
    let cable = cable_of(s, sensor, 2_000_000_000);
    set(s, cable, "cable.pre_assembled", json!(true));
    cable
}

/// The lines of the list `kind` that name `text`.
fn lines(s: &Session, kind: &str, text: &str) -> Vec<String> {
    let out = row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None)
        .unwrap_or_else(|e| panic!("{kind}: {e}"));
    (out.csv.lines().filter(|l| l.contains(text)))
        .map(str::to_owned)
        .collect()
}

fn tag(s: &Session, d: Id<Device>) -> String {
    ew_derive::short_tag(&s.query(), d)
}

/// The ends of the cores of `cable`: whether each stands on `device`, with its treatment and its marker.
fn ends(q: &Q, cable: Id<Device>, device: Id<Device>) -> Vec<(bool, EndTreatment, TreatedBy, bool)> {
    (q.get::<WireRecordSet>(()).iter())
        .filter(|r| {
            r.wire
                .core
                .and_then(|c| q.conductors().get(c))
                .is_some_and(|c| c.cable == cable)
        })
        .flat_map(|r| {
            (0..2).map(|i| {
                let e = &r.ends[i];
                let at = q.functions().get(r.wire.ends[i].cp.function).and_then(|f| f.device);
                (
                    at == Some(device),
                    e.treatment,
                    e.treated_by,
                    matches!(e.marker, MarkerText::Lines(_)),
                )
            })
        })
        .collect()
}

/// Rules 1 and 2 of doc 08 §7.3: the tick alone makes a cable pre-assembled, and so does a length from its part. It is
/// not cut, its cores' ends at the sensor are the maker's (no treatment, no marker in a shop that marks cores), and at
/// the strip they are landed as any core's; without either it is a cable from the reel.
#[test]
fn a_ticked_lead_is_not_cut_and_its_end_at_the_sensor_is_the_makers() {
    let (mut s, [b1, _]) = sample();
    run_cmd(
        &mut s,
        "project.settings.set",
        json!({"member": "workshop.mark_cores", "value": true}),
    );
    let cable = cable_of(&mut s, b1, 2_000_000_000);
    let name = tag(&s, cable);
    let reel = |s: &Session| {
        assert_eq!(ew_derive::lead_device(&s.query(), cable), None);
        assert_eq!(lines(s, "cut_list", &name).len(), 1, "a cable from the reel is cut");
        let all = ends(&s.query(), cable, b1);
        assert_eq!(all.len(), 6);
        assert!(
            all.iter()
                .all(|e| matches!(e.1, EndTreatment::Ferrule { .. }) && e.3),
            "{all:?}"
        );
    };
    let made = |s: &Session| {
        assert_eq!(ew_derive::lead_device(&s.query(), cable), Some(b1));
        assert_eq!(lines(s, "cut_list", &name), Vec::<String>::new());
        for (at_sensor, treatment, by, marked) in ends(&s.query(), cable, b1) {
            if at_sensor {
                assert_eq!((treatment, by, marked), (EndTreatment::External, TreatedBy::Maker, false));
            } else {
                assert!(matches!(treatment, EndTreatment::Ferrule { .. }), "{treatment:?}");
                assert!(marked, "the shop marks the end at the strip");
            }
        }
    };
    reel(&s);
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    made(&s);
    set(&mut s, cable, "cable.pre_assembled", json!(false));
    reel(&s);
    set(&mut s, cable, "cable.length", json!("from_part"));
    made(&s);
}

/// Rule 2 of doc 08 §7.3: a pre-assembled cable whose cores end at two sensors belongs to none; left with the cores of one,
/// it belongs to that one.
#[test]
fn a_lead_belongs_to_the_one_device_its_cores_end_at() {
    let (mut s, [b1, b2]) = sample();
    let both: Vec<Value> = [b1, b2]
        .into_iter()
        .flat_map(|d| wires(&s, d))
        .enumerate()
        .map(|(i, w)| json!({"core": (i + 1).to_string(), "wires": [w.to_string()]}))
        .collect();
    let r = run_cmd(
        &mut s,
        "cable.apply",
        json!({"cable": {"new": {"conductors": both}}, "length": {"manual": 2_000_000_000_i64}}),
    );
    let cable: Id<Device> = Id::from_uuid(common::made(&r));
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    assert_eq!(ew_derive::lead_device(&s.query(), cable), None);
    // The cores of the second sensor left out of it: the first sensor's.
    for w in wires(&s, b2) {
        run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "connection", "targets": [w.to_string()], "path": "kind",
                "value": ConnectionKind::Wire}),
        );
    }
    assert_eq!(ew_derive::lead_device(&s.query(), cable), Some(b1));
}

/// Rule 2 of doc 08 §7.3, of two devices: a lead wired straight to the inputs of a card, no terminal between them, belongs
/// to the sensor, which stands on the machine, in a project without a layout too.
#[test]
fn of_a_sensor_and_a_card_the_lead_is_the_sensors() {
    for base in [common::sample(), crate::field_devices::without_a_layout()] {
        lead_straight_to_a_card(base);
    }
}

fn lead_straight_to_a_card(base: Session) {
    let (mut s, [b1, _]) = sample_with(base, |_| {});
    let q = s.query();
    let f = ew_derive::electrical_function(&q, b1).expect("an electrical function");
    let pins: Vec<u16> = (q.get::<ew_derive::FunctionCps>(f).iter()).map(|c| c.idx).collect();
    let page = q
        .connections()
        .get(wires(&s, b1)[0])
        .and_then(|c| c.page)
        .expect("drawn on a page");
    let inputs: Vec<(Id<Function>, u16)> = ew_derive::free_inputs(&q, None)
        .into_iter()
        .filter_map(|i| match q.table::<ew_schema::Channel>().get(i.channel)?.binding.clone()? {
            Endpoint::Cp(f, idx) => Some((f, idx)),
            _ => None,
        })
        .filter(|(f, idx)| ew_derive::cp_rep(&q, *f, *idx).is_some())
        .take(3)
        .collect();
    let cards: std::collections::BTreeSet<_> = (inputs.iter())
        .map(|(f, _)| q.functions().get(*f).and_then(|f| f.device))
        .collect();
    assert_eq!((pins.len(), inputs.len(), cards.len()), (3, 3, 1), "three inputs of one card");
    drop(q);
    let old: Vec<Value> = (wires(&s, b1).iter())
        .map(|w| json!({"kind": "connection", "id": w.to_string()}))
        .collect();
    run_cmd(&mut s, "edit.delete", json!({"targets": old}));
    for (pin, (g, idx)) in pins.iter().zip(&inputs) {
        run_cmd(
            &mut s,
            "connection.draw",
            json!({"page": page.to_string(), "a": {"cp": {"function": f.to_string(), "idx": pin}},
                "b": {"cp": {"function": g.to_string(), "idx": idx}}}),
        );
    }
    let cable = lead_of(&mut s, b1);
    assert_eq!(ew_derive::lead_device(&s.query(), cable), Some(b1));
}

/// The surface of `kind` of the cabinet.
fn surface(s: &Session, kind: ew_schema::SurfaceKind) -> ew_ids::Uuid {
    let q = s.query();
    (q.table::<ew_schema::MountingSurface>().iter())
        .find(|(_, m)| m.kind == kind)
        .map(|(id, _)| id.as_uuid())
        .expect("the surface")
}

/// The messages of the findings of `rule` that name `text`, in English.
fn findings(s: &Session, rule: &str, text: &str) -> Vec<String> {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == rule)
        .map(|f| ew_checks::render(f, "en-GB"))
        .filter(|t| t.contains(text))
        .collect()
}

/// Rule 4 of doc 08 §7.3 (doc 12 §3.9): a cable from the reel to a sensor asks a gland where it leaves the cabinet;
/// ticked it asks none, waits nowhere and says so; a gland chosen in its Gland row waits, is counted and checked as any
/// cable's; one placed for it stays its gland after the choice is taken back.
#[test]
fn no_gland_is_asked_for_a_lead_unless_one_is_chosen() {
    let (mut s, [b1, _]) = sample();
    let cable = cable_of(&mut s, b1, 2_000_000_000);
    let name = tag(&s, cable);
    let bottom = surface(&s, ew_schema::SurfaceKind::Bottom);
    assert_eq!(findings(&s, "EW-LAY-018", &name).len(), 1, "a cable from the reel");
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    assert_eq!(findings(&s, "EW-LAY-018", &name), Vec::<String>::new());
    let diag = s.gland_diagnostics(bottom);
    assert_eq!((diag.pre_assembled, diag.no_diameter), (vec![cable.as_uuid()], Vec::new()));
    assert_eq!(diag.cabinet, "+CAB");
    let why = s.cable_no_gland_why(cable.as_uuid()).expect("why it has none");
    assert_eq!(
        why.english(),
        format!(
            "{name} is pre-assembled, so no gland is asked for it. Choose one in its Gland row where it takes its own."
        )
    );
    let place = ew_api::AnyCommand {
        name: "layout.glands_place".into(),
        params: json!({"surface": bottom.to_string(), "at": [200_000_000, 125_000_000], "cables": [cable.to_string()]}),
    };
    assert_eq!(
        s.execute(&place).expect_err("refused").to_string(),
        format!(
            "layout.glands_place: {name} is pre-assembled, so no gland is asked for it: choose its gland in its \
             Properties where it takes its own, then place it."
        )
    );
    // One chosen: it waits, is counted, and the check asks its place.
    let gland = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-GLD-M20")
        .map(|(id, _)| id)
        .expect("a gland of the project");
    let glands_of = |s: &Session| {
        (s.query().get::<ew_derive::DevicePartLines>(cable).iter())
            .filter(|l| l.source == ew_derive::LineSource::Gland)
            .count()
    };
    assert_eq!(glands_of(&s), 0);
    set(&mut s, cable, "gland", json!({"copy": gland.to_string()}));
    assert_eq!(s.waiting_glands(bottom), [cable.as_uuid()]);
    assert_eq!(glands_of(&s), 1);
    assert_eq!(findings(&s, "EW-LAY-018", &name).len(), 1);
    s.execute(&place).expect("placed");
    assert_eq!(findings(&s, "EW-LAY-018", &name), Vec::<String>::new());
    // The choice taken back: the hole placed for it still makes it a cable with a gland, checked as any.
    set(&mut s, cable, "gland", Value::Null);
    assert!(s.gland_diagnostics(bottom).pre_assembled.is_empty());
    assert_eq!(findings(&s, "EW-LAY-018", &name).len(), 1);
}
