// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A sensor's lead is a pre-assembled cable of the project (doc 08 §7.2, §7.3; doc 11 §3.4 rules 6 and 7): the one
//! reading `pre_assembled` through every list, check, form and drawing. On the sample's two wired sensors, given a
//! part of one's own, their wires taken out of any cable first.

use ew_api::Session;
use ew_api::output::{RowExport, row_export};
use ew_derive::{EndTreatment, MarkerText, Q, TreatedBy, WireRecordSet};
use ew_dl::Layer;
use ew_ids::Id;
use ew_schema::{Connection, ConnectionKind, Device, Endpoint, Function};
use serde_json::{Value, json};

use crate::common::{self, run_cmd};
use crate::drive_cylinder::own_part_with;
use crate::list_words_dutch::page_texts;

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
        .map(|(c, w)| json!({"core": c, "colour": [c], "csa": "0.25", "wires": [w.to_string()]}))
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
                let at = q
                    .functions()
                    .get(r.wire.ends[i].cp.function)
                    .and_then(|f| f.device);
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

/// Doc 07 §5.14.2: a sensor with a cable moulded on it has its ends made: single wires drawn to its BN, BK and BU get no
/// ferrule, no lug and no marker there, and the wire list says none; their ends at the strip are made as any wire's.
#[test]
fn a_loose_wire_at_a_moulded_pin_ends_in_the_maker_s_own_end() {
    let clamps = |part: &mut Value| {
        for c in part["cp_pattern"].as_array_mut().expect("pins") {
            c["clamp_type"] = json!("screw");
        }
    };
    let own = |s: &Session, b: Id<Device>| -> Vec<(bool, EndTreatment, TreatedBy, bool)> {
        let loose = wires(s, b);
        let q = s.query();
        (q.get::<WireRecordSet>(()).iter())
            .filter(|r| r.wire.constituents.iter().any(|c| loose.contains(c)))
            .flat_map(|r| {
                (0..2).map(|i| {
                    let at = q
                        .functions()
                        .get(r.wire.ends[i].cp.function)
                        .and_then(|f| f.device);
                    let e = &r.ends[i];
                    let marked = matches!(e.marker, MarkerText::Lines(_));
                    (at == Some(b), e.treatment, e.treated_by, marked)
                })
            })
            .collect()
    };
    // The cells of the wire list that name a ferrule, on the lines of the sensor's wires.
    let ferrules = |s: &Session, b: Id<Device>| -> usize {
        (lines(s, "wire_list", &tag(s, b)).iter())
            .map(|l| l.to_lowercase().matches("ferrule").count())
            .sum()
    };
    let (reel, [b, _]) = sample_with(common::sample(), clamps);
    let landed = own(&reel, b);
    assert_eq!(landed.len(), 6);
    assert!(
        landed.iter().all(|e| matches!(e.1, EndTreatment::Ferrule { .. })),
        "{landed:?}"
    );
    let (made, [b, _]) = sample_with(common::sample(), |part| {
        clamps(part);
        part["sections"]["lead"] = json!({"moulded": true});
    });
    for (at_sensor, treatment, by, marked) in own(&made, b) {
        if at_sensor {
            assert_eq!(
                (treatment, by, marked),
                (EndTreatment::External, TreatedBy::Maker, false)
            );
        } else {
            assert!(matches!(treatment, EndTreatment::Ferrule { .. }), "{treatment:?}");
        }
    }
    assert_eq!(
        (ferrules(&reel, b), ferrules(&made, b)),
        (6, 3),
        "none at the sensor"
    );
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
        assert_eq!(
            lines(s, "cut_list", &name).len(),
            1,
            "a cable from the reel is cut"
        );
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
                assert_eq!(
                    (treatment, by, marked),
                    (EndTreatment::External, TreatedBy::Maker, false)
                );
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

/// A lead between two locations with the site between them (doc 13 §2.1), a cabinet drawn or not: laid on site as any
/// wire there, it is still not cut and its cores add no metre to the consumables or the order; the shop lands its end at
/// the strip, not the maker's at the sensor.
#[test]
fn a_lead_to_another_location_is_not_cut() {
    for drawn in [true, false] {
        let base = if drawn {
            common::sample()
        } else {
            crate::field_devices::without_a_layout()
        };
        let (mut s, [b1, _]) = sample_with(base, |_| {});
        let cable = cable_of(&mut s, b1, 2_000_000_000);
        let name = tag(&s, cable);
        let lists = |s: &Session| {
            let all = |kind: &str| lines(s, kind, "");
            let mut cut = all("cut_list");
            // Nor the ferrules its head counts: the maker's end takes none.
            cut.retain(|l| !l.contains(&name) && !l.contains("are crimped on site"));
            // The rows of the wire itself: its metres, not the ferrules of its ends.
            let mut metres = [all("consumables"), all("order_list")].concat();
            metres.retain(|l| l.contains("Single-core wire"));
            (cut, metres)
        };
        let reel = lists(&s);
        assert_eq!(lines(&s, "cut_list", &name).len(), 1, "from the reel: cut");
        set(&mut s, cable, "cable.pre_assembled", json!(true));
        assert_eq!(lines(&s, "cut_list", &name), Vec::<String>::new(), "{drawn}");
        assert_eq!(lists(&s), reel, "nothing else changes: {drawn}");
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let cores: Vec<_> = (records.iter())
            .filter(|r| {
                let core = r.wire.core.and_then(|c| q.conductors().get(c));
                core.is_some_and(|c| c.cable == cable)
            })
            .collect();
        assert_eq!(cores.len(), 3);
        for r in cores {
            assert!(r.flags.field, "laid on site: {drawn}");
            assert_eq!(
                r.ends.iter().filter(|e| e.treated_by == TreatedBy::Maker).count(),
                1
            );
            assert_eq!(r.ends.iter().filter(|e| e.site).count(), usize::from(drawn));
        }
    }
}

/// Rule 2 of doc 08 §7.3 with the card in the cabinet's door: a location of its own, in the cabinet all the same (doc 13
/// §2.1), so of a sensor in +FLD and the card the lead is the sensor's.
#[test]
fn of_a_sensor_and_a_card_in_the_door_the_lead_is_the_sensors() {
    let (mut s, b1, cable) = lead_straight_to_a_card(common::sample());
    // A sensor of no cylinder: only its location says that it stands outside.
    let cylinder = device(&s, "-201M1");
    run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "device", "id": cylinder.to_string()}]}),
    );
    crate::field_devices::move_to(&mut s, &[b1], "+FLD");
    assert_eq!(ew_derive::lead_device(&s.query(), cable), Some(b1));
    let card = {
        let q = s.query();
        let wire = (q.get::<WireRecordSet>(()).iter())
            .find(|r| (r.wire.core.and_then(|c| q.conductors().get(c))).is_some_and(|c| c.cable == cable))
            .map(|r| r.wire.ends)
            .expect("a core");
        (wire.iter())
            .filter_map(|e| q.functions().get(e.cp.function)?.device)
            .find(|d| *d != b1)
            .expect("the card")
    };
    let door = crate::field_devices::nested(&mut s, Some("+CAB"), "DOOR", false);
    crate::field_devices::move_to(&mut s, &[card], &door);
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

fn lead_straight_to_a_card(base: Session) -> (Session, Id<Device>, Id<Device>) {
    let (mut s, [b1, _]) = sample_with(base, |_| {});
    let q = s.query();
    let f = ew_derive::electrical_function(&q, b1).expect("an electrical function");
    let pins: Vec<u16> = (q.get::<ew_derive::FunctionCps>(f).iter())
        .map(|c| c.idx)
        .collect();
    let page = q
        .connections()
        .get(wires(&s, b1)[0])
        .and_then(|c| c.page)
        .expect("drawn on a page");
    let inputs: Vec<(Id<Function>, u16)> = ew_derive::free_inputs(&q, None)
        .into_iter()
        .filter_map(
            |i| match q.table::<ew_schema::Channel>().get(i.channel)?.binding.clone()? {
                Endpoint::Cp(f, idx) => Some((f, idx)),
                _ => None,
            },
        )
        .filter(|(f, idx)| ew_derive::cp_rep(&q, *f, *idx).is_some())
        .take(3)
        .collect();
    let cards: std::collections::BTreeSet<_> = (inputs.iter())
        .map(|(f, _)| q.functions().get(*f).and_then(|f| f.device))
        .collect();
    assert_eq!(
        (pins.len(), inputs.len(), cards.len()),
        (3, 3, 1),
        "three inputs of one card"
    );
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
    (s, b1, cable)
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
    assert_eq!(
        findings(&s, "EW-LAY-018", &name).len(),
        1,
        "a cable from the reel"
    );
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    assert_eq!(findings(&s, "EW-LAY-018", &name), Vec::<String>::new());
    let diag = s.gland_diagnostics(bottom);
    assert_eq!(
        (diag.pre_assembled, diag.no_diameter),
        (vec![cable.as_uuid()], Vec::new())
    );
    assert_eq!(diag.cabinet, "+CAB");
    let why = s.cable_no_gland_why(cable.as_uuid()).expect("why it has none");
    assert_eq!(
        why.english(),
        format!(
            "{name} is pre-assembled and normally needs no gland. If it does need one, choose it in the Gland row."
        )
    );
    let place = ew_api::AnyCommand {
        name: "layout.glands_place".into(),
        params: json!({"surface": bottom.to_string(), "at": [200_000_000, 125_000_000], "cables": [cable.to_string()]}),
    };
    assert_eq!(
        s.execute(&place).expect_err("refused").to_string(),
        format!(
            "layout.glands_place: {name} is pre-assembled and normally needs no gland. If it does need one, choose the gland in the \
             Properties of the cable and then place it."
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

/// A cable part of one's own sold by the piece, `OWN-CBL-M8`, with the cores BN, BK and BU.
fn cable_part(s: &mut Session) -> Id<ew_schema::Part> {
    own_part_with(s, "EW-GEN-CBL-4", "OWN-CBL-M8", 41, |p| {
        p["unit"] = json!("pc");
        p["sections"]["cable_cores"] =
            json!(["BN", "BK", "BU"].map(|c| json!({"core": c, "colour": [c], "csa": "0.25"})));
    })
}

/// [`cable_part`] in the project, and the edit that makes it an accessory of a sensor's part.
fn connecting_cable(s: &mut Session) -> (Id<ew_schema::Part>, impl FnOnce(&mut Value) + use<>) {
    let cable = cable_part(s);
    let q = s.query();
    let copy = q.parts().get(cable).expect("held");
    let part =
        json!({"library": copy.library_id.to_string(), "item": copy.item_id.to_string(), "version_req": "*"});
    (cable, move |p| {
        p["accessories"] = json!([{"part": part, "qty": "1", "per": "unit"}]);
    })
}

/// The pieces of the part `number` in the parts of `devices`.
fn pieces(s: &Session, devices: &[Id<Device>], number: &str) -> i64 {
    let q = s.query();
    (devices.iter())
        .flat_map(|d| {
            q.get::<ew_derive::DevicePartLines>(*d)
                .iter()
                .cloned()
                .collect::<Vec<_>>()
        })
        .filter(|l| l.part_number(&q).as_deref() == Some(number))
        .map(|l| l.qty.to_string().parse::<i64>().expect("whole pieces"))
        .sum()
}

/// `t` in English and in Dutch.
fn both(t: &ew_mltext::MlText) -> [String; 2] {
    ["en-GB", "nl-NL"].map(|l| {
        let lang: ew_mltext::LangTag = l.parse().expect("a language");
        t.text_for(&lang).map(|w| w.to_string()).unwrap_or_default()
    })
}

/// The actuator list's Connected through cell of `sensor`, in English and in Dutch.
fn through(s: &Session, sensor: Id<Device>) -> [String; 2] {
    let q = s.query();
    let rows = q.get::<ew_derive::ActuatorRows>(());
    let cell = (rows.iter().flat_map(|r| r.sensors.iter()))
        .find(|c| c.sensor == sensor)
        .expect("a sensor of an actuator");
    let short = ew_derive::short_names(&q);
    both(&ew_derive::through_words(&q, sensor, cell.input.as_ref(), &short))
}

/// Rule 3 of doc 08 §7.3: a lead without a part comes with its sensor, in the cable overview, the device list, the
/// structure overview and the Cables panel, and EW-CORE-041 asks no part of it; one from the reel is asked for one, and so is a pre-assembled
/// cable that belongs to no device.
#[test]
fn a_lead_without_a_part_comes_with_its_sensor() {
    let (mut s, [b1, _]) = sample();
    let cable = cable_of(&mut s, b1, 2_000_000_000);
    let name = tag(&s, cable);
    let words = "comes with -201B1";
    assert_eq!(findings(&s, "EW-CORE-041", &name).len(), 1);
    assert!(lines(&s, "cable_overview_diagrams", words).is_empty());
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    assert_eq!(findings(&s, "EW-CORE-041", &name), Vec::<String>::new());
    // The cable overview says it in the cable's row and in the heading over its cores.
    let words_there = "comes with +FLD-201B1";
    let named = |list: &str| lines(&s, list, words_there);
    let overview = lines(&s, "cable_overview_diagrams", words_there);
    assert_eq!(overview.len(), 2, "{overview:?}");
    assert!(
        overview[1].starts_with(&format!("heading,{name} {words_there},")),
        "{overview:?}"
    );
    assert_eq!(named("device_list").len(), 1);
    let structure = named("structure_overview");
    assert_eq!(structure.len(), 1, "{structure:?}");
    assert!(structure[0].contains(&name), "{structure:?}");
    assert_eq!(
        both(&ew_derive::text::comes_with("-201B1")),
        [words, "hoort bij -201B1"]
    );
    assert!(lines(&s, "parts_list", &name).is_empty());
    // With a part it is ordered, and no longer comes with anything.
    let part = cable_part(&mut s);
    run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [cable.to_string()], "part": part.to_string(), "mode": "replace"}),
    );
    assert!(lines(&s, "cable_overview_diagrams", words_there).is_empty());
    assert!(!lines(&s, "cable_overview_diagrams", "OWN-CBL-M8").is_empty());
    // The sample's supply cable, without its part and ticked, belongs to no device.
    let free = device(&s, "-101W1");
    set(&mut s, free, "parts", json!([]));
    set(&mut s, free, "cable.pre_assembled", json!(true));
    assert_eq!(ew_derive::lead_device(&s.query(), free), None);
    assert_eq!(findings(&s, "EW-CORE-041", "-101W1").len(), 1);
}

/// Doc 08 §7.3 rule 3: a cable without a part wired as a sensor's own lead may come with that sensor, so EW-CORE-041 names
/// both ways out, a part and the tick, and its fix opens the Cable form on the cores; ticked there, nothing is asked.
#[test]
fn a_cable_wired_as_a_lead_is_asked_for_its_part_or_its_tick() {
    let (mut s, [b1, b2]) = sample();
    let cable = cable_of(&mut s, b1, 2_000_000_000);
    assert_eq!(ew_derive::lead_device(&s.query(), cable), None, "not ticked");
    let of = |s: &Session, d: Id<Device>| {
        let run = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
        let found = (run.findings.iter())
            .find(|f| f.rule == "EW-CORE-041" && f.targets.iter().any(|t| t.id.as_uuid() == d.as_uuid()))
            .expect("asked for a part");
        let words = ["en-GB", "nl-NL"].map(|l| ew_checks::messages::render(found, l));
        (words, found.fix.clone())
    };
    let (words, fix) = of(&s, cable);
    assert!(
        words[0].ends_with(
            "Choose one in Properties (Part). If the cable comes with +FLD-201B1, tick Pre-assembled instead."
        ),
        "{words:?}"
    );
    assert!(
        words[1].ends_with("(Artikel), of vink Voorgemonteerd aan als de kabel bij +FLD-201B1 hoort."),
        "{words:?}"
    );
    let fix = fix.expect("the form offered");
    let mut named: Vec<ew_ids::Uuid> =
        serde_json::from_value(fix.params["wires"].clone()).expect("the wires");
    named.sort();
    let mut lead = uuids(&wires(&s, b1));
    lead.sort();
    assert_eq!((fix.command.as_str(), named), ("cable.from_wires", lead));
    // Not ticked, it is no lead a person made: the next sensor of the part is proposed nothing from it.
    assert_eq!(ew_derive::last_lead(&s.query(), b2), None);
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    assert_eq!(ew_derive::last_lead(&s.query(), b2), Some(cable));
    assert_eq!(findings(&s, "EW-CORE-041", "-201B1"), Vec::<String>::new());
}

/// Rule 3 of doc 08 §7.3 and doc 07 §2.5: the connecting cable of a sensor part of one's own is counted once, for a
/// plugged sensor with the sensor, for a wired one with a lead without a part as that lead, and with a lead that has a
/// part as the lead alone. How the signal gets to the input names the cable (doc 11 §8.2). A part without one brings
/// none.
#[test]
fn a_connecting_cable_is_counted_once_and_named_on_the_way_to_the_input() {
    let mut s = common::sample();
    let (cable, accessory) = connecting_cable(&mut s);
    let (mut s, [b1, b2]) = sample_with(s, accessory);
    let b3 = device(&s, "-201B3");
    let own = {
        let q = s.query();
        q.devices()
            .get(b1)
            .and_then(|d| d.own_part())
            .expect("a part")
            .part
            .copy
    };
    assert_eq!(
        through(&s, b3),
        ["plugged into -201K1-K1:X1", "ingestoken in -201K1-K1:X1"]
    );
    run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [b3.to_string()], "part": own.to_string(), "mode": "replace"}),
    );
    assert_eq!(pieces(&s, &[b3], "OWN-CBL-M8"), 1);
    assert_eq!(
        through(&s, b3),
        [
            "plugged into -201K1-K1:X1 with OWN-CBL-M8",
            "ingestoken in -201K1-K1:X1 met OWN-CBL-M8"
        ]
    );
    let [strip, _] = through(&s, b1);
    let strip = strip
        .strip_prefix("through ")
        .expect("through its strip")
        .to_owned();
    let lead = lead_of(&mut s, b1);
    let name = tag(&s, lead);
    assert_eq!(
        through(&s, b1),
        [
            format!("by {name} through {strip}"),
            format!("met {name} via {strip}")
        ]
    );
    // The lead without a part is the accessory: ordered with the sensor.
    assert_eq!(
        (pieces(&s, &[b1], "OWN-CBL-M8"), pieces(&s, &[lead], "OWN-CBL-M8")),
        (1, 0)
    );
    run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [lead.to_string()], "part": cable.to_string(), "mode": "replace"}),
    );
    assert_eq!(
        (pieces(&s, &[b1], "OWN-CBL-M8"), pieces(&s, &[lead], "OWN-CBL-M8")),
        (0, 1)
    );
    // The other sensor has no cable of the project, so its accessory still counts; a cable from the reel changes none.
    assert_eq!(pieces(&s, &[b2], "OWN-CBL-M8"), 1);
    set(&mut s, lead, "cable.pre_assembled", json!(false));
    assert_eq!(pieces(&s, &[b1], "OWN-CBL-M8"), 1);
}

/// Rule 5 of doc 08 §7.3: the blue core of a cable from the reel on 0 V is found by EW-POT-005, a lead's is not, for its
/// colours are its maker's.
#[test]
fn the_colours_of_a_leads_cores_are_not_judged() {
    let (mut s, [b1, _]) = sample();
    let count = |s: &Session| findings(s, "EW-POT-005", "").len();
    let before = count(&s);
    let cable = cable_of(&mut s, b1, 2_000_000_000);
    assert_eq!(count(&s), before + 1, "the blue core on 0 V");
    set(&mut s, cable, "cable.pre_assembled", json!(true));
    assert_eq!(count(&s), before);
}

fn uuids(wires: &[Id<Connection>]) -> Vec<ew_ids::Uuid> {
    wires.iter().map(|w| w.as_uuid()).collect()
}

/// The form of `wires` applied as it opened, or with the type and the length `typed` and Pre-assembled ticked by hand
/// where given: its cable.
fn apply_form(s: &mut Session, wires: &[ew_ids::Uuid], typed: Option<(&str, i64)>) -> Id<Device> {
    let form = s.cable_form(wires);
    let (type_text, nm) = match typed {
        Some((t, nm)) => (t.to_owned(), nm),
        None => {
            let metres: i64 = form.length.parse().expect("the length proposed");
            (form.type_text.clone(), metres * 1_000_000_000)
        }
    };
    let (cores, _) = s.cable_type(None, wires, &type_text).expect("a type");
    let rows = s.assign_cores(&cores, &form.rows);
    let cmd = s
        .cable_apply(
            None,
            None,
            &type_text,
            &rows,
            Some(json!({"manual": nm})),
            Some(typed.is_some() || form.pre_assembled),
        )
        .expect("applies")
        .expect("a command");
    assert_eq!(cmd.name, "cable.apply");
    s.execute(&cmd).expect("one step");
    Id::from_uuid(s.cable_of_wire(wires[0]).expect("a cable"))
}

/// Doc 08 §7.2, a device's lead in the Cable form: the wires at a sensor's BN, BK and BU, in any order, take the cores
/// of their pins' colours and a type of three cores has those colours; the tick is off while nothing says that a maker
/// made the ends, and one Apply stores cores, length and tick in one step. The next sensor of the same part gets the last one's type, length and tick, so its form as it
/// opens makes a lead the checks have nothing to say of.
#[test]
fn the_cable_form_knows_a_sensors_lead_and_the_next_one_is_apply_alone() {
    let (mut s, [b1, b2]) = sample();
    let [bn, bk, bu]: [ew_ids::Uuid; 3] = uuids(&wires(&s, b1)).try_into().unwrap();
    let mixed = [bu, bn, bk];
    let form = s.cable_form(&mixed);
    assert_eq!(
        (form.cable, form.pre_assembled, form.length.as_str()),
        (None, false, "")
    );
    assert_eq!(form.type_text, "EW-GEN-CBL-29");
    let named = |s: &Session, t: &str| {
        let (cores, _) = s.cable_type(None, &mixed, t).expect(t);
        s.assign_cores(&cores, &mixed.map(|w| (w, String::new())))
            .into_iter()
            .map(|(_, c)| c)
            .collect::<Vec<_>>()
    };
    assert_eq!(named(&s, "3x0.25"), ["BU", "BN", "BK"]);
    // By the core's colour, not its name: the starter's IO-Link cable, its brown core named L+.
    assert_eq!(named(&s, "EW-GEN-CBL-29"), ["L-", "L+", "CQ"]);
    // A type of another number of cores is a cable's as anywhere, the pins' colours first.
    assert_eq!(named(&s, "5G1.5"), ["BU", "BN", "BK"]);
    let first = apply_form(&mut s, &mixed, Some(("3x0.25", 2_000_000_000)));
    let q = s.query();
    let held = q.devices().get(first).unwrap().aspects.cable.clone().unwrap();
    assert!(held.pre_assembled);
    assert_eq!(
        held.length,
        ew_schema::LengthSource::Manual(ew_units::Nm(2_000_000_000))
    );
    drop(q);
    assert_eq!(
        s.cable_wires(first.as_uuid()),
        [(bk, "BK"), (bn, "BN"), (bu, "BU")].map(|(w, c)| (w, c.to_owned()))
    );
    let next = uuids(&wires(&s, b2));
    let form = s.cable_form(&next);
    assert_eq!(
        (form.type_text.as_str(), form.length.as_str(), form.pre_assembled),
        ("3X0.25", "2", true)
    );
    let second = apply_form(&mut s, &next, None);
    assert_eq!(ew_derive::lead_device(&s.query(), second), Some(b2));
    let name = tag(&s, second);
    let said: Vec<String> = [
        "EW-CORE-033",
        "EW-CORE-034",
        "EW-CORE-041",
        "EW-LAY-018",
        "EW-POT-005",
    ]
    .iter()
    .flat_map(|r| findings(&s, r, ""))
    .filter(|t| t.contains(&name) || t.contains("-201B2"))
    .collect();
    assert_eq!(said, Vec::<String>::new());
    // Undone, the whole Apply goes; a lead whose length is its part's proposes those words.
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(s.cable_of_wire(next[0]), None);
    set(&mut s, first, "cable.length", json!("from_part"));
    assert_eq!(s.cable_form(&next).length, "from part");
}

/// Doc 08 §7.7: the single wires of a sensor outside the cabinet are one finding per sensor, in the text of the document,
/// until they are its lead; its fix names those wires. A sensor plugged into a station has none, and without a layout
/// nothing leaves a cabinet.
#[test]
fn the_loose_wires_of_a_sensor_are_named_until_they_are_its_lead() {
    let (mut s, [b1, b2]) = sample();
    let said = |s: &Session| findings(s, "EW-CORE-034", "");
    let all = said(&s);
    assert_eq!(all.len(), 2, "{all:?}");
    for t in SENSORS {
        let start = format!("the wires from -X1041 to +FLD{t} are not in a cable: ");
        assert!(all.iter().any(|x| x.starts_with(&start)), "{all:?}");
    }
    let report = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let fix = (report.findings.iter())
        .filter(|f| f.rule == "EW-CORE-034")
        .find(|f| f.targets.iter().any(|t| t.id == b1.cast()))
        .and_then(|f| f.fix.clone())
        .expect("a fix");
    assert_eq!(
        ["en-GB", "nl-NL"].map(|l| ew_checks::messages::fix_label(&fix, l)),
        ["Make a cable of them…", "Maak er een kabel van…"]
    );
    let mut named: Vec<ew_ids::Uuid> =
        serde_json::from_value(fix.params["wires"].clone()).expect("the wires");
    named.sort();
    let mut own = uuids(&wires(&s, b1));
    own.sort();
    assert_eq!(named, own);
    lead_of(&mut s, b1);
    assert_eq!(said(&s).len(), 1);
    lead_of(&mut s, b2);
    assert_eq!(said(&s), Vec::<String>::new());
    let (bare, _) = sample_with(crate::field_devices::without_a_layout(), |_| {});
    assert_eq!(said(&bare), Vec::<String>::new());
}

/// Doc 08 §7.2: a lead cut from the reel is proposed for the next sensor as a pre-assembled one is, without its length,
/// which is its own way's; for a sensor of another part too, whose pins have the same colours. Before the first one the
/// cable part of one's own whose cores have the pins' colours is proposed, never one that only has cores enough.
#[test]
fn a_lead_from_the_reel_is_proposed_the_cable_of_the_pins_colours_and_the_next_one_the_same() {
    let (mut s, [b1, b2]) = sample();
    let own = |s: &mut Session, number: &str, n: u128, csa: &str| {
        own_part_with(s, "EW-GEN-CBL-29", number, n, |p| {
            p["sections"]["cable_cores"] = ["BN", "BK", "BU"]
                .into_iter()
                .map(|c| json!({"core": c, "colour": [c], "csa": csa}))
                .collect();
        });
    };
    let first = uuids(&wires(&s, b1));
    assert_eq!(s.cable_form(&first).type_text, "EW-GEN-CBL-29");
    let size = "0.75";
    own(&mut s, "OWN-SENS-A", 60, size);
    own(&mut s, "OWN-SENS-B", 61, size);
    assert_eq!(s.cable_form(&first).type_text, "OWN-SENS-A");
    let of = |s: &mut Session, wires: &[ew_ids::Uuid], number: &str| {
        let form = s.cable_form(wires);
        let (cores, _) = s.cable_type(None, wires, number).expect("a type");
        let rows = s.assign_cores(&cores, &form.rows);
        let length = Some(json!({"manual": 7_000_000_000_i64}));
        let cmd = (s.cable_apply(None, None, number, &rows, length, Some(false)))
            .expect("applies")
            .expect("a command");
        s.execute(&cmd).expect("one step");
    };
    of(&mut s, &first, "OWN-SENS-B");
    let next = uuids(&wires(&s, b2));
    let form = s.cable_form(&next);
    assert_eq!(
        (form.type_text.as_str(), form.length.as_str(), form.pre_assembled),
        ("OWN-SENS-B", "", false)
    );
    // Of the parts that fit alike, the one of the cable made last leads the list.
    let listed = s.cable_type_offers(&next);
    assert_eq!(listed[0].number, "OWN-SENS-B", "{listed:?}");
    let other = own_part_with(&mut s, "EW-GEN-CYS-1", "OWN-CYS-2", 62, |_| {});
    run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [b2.to_string()], "part": other.to_string(), "mode": "replace"}),
    );
    assert_eq!(s.cable_form(&next).type_text, "OWN-SENS-B");
}

/// Doc 08 §7.2: with no lead of its part yet, a sensor whose part names a connecting cable (Goes with it) is proposed
/// that cable, ticked. Wires that are no device's lead, and an existing cable, stand as before: the tick is off, or as
/// the cable has it, and the form as it opens changes nothing.
#[test]
fn a_lead_is_proposed_the_connecting_cable_of_its_part_and_other_wires_nothing() {
    let mut s = common::sample();
    let (_, accessory) = connecting_cable(&mut s);
    let (mut s, [b1, _]) = sample_with(s, accessory);
    let own = uuids(&wires(&s, b1));
    let form = s.cable_form(&own);
    assert_eq!(
        (form.type_text.as_str(), form.pre_assembled),
        ("OWN-CBL-M8", true)
    );
    assert_eq!(
        form.rows.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(),
        ["BN", "BK", "BU"]
    );
    // Two of the lead's wires and one that does not end at the sensor are no lead.
    let other = (s.query().connections().iter())
        .find(|(id, c)| c.kind == ConnectionKind::Wire && !own.contains(&id.as_uuid()))
        .map(|(id, _)| id.as_uuid())
        .expect("another wire");
    assert!(!s.cable_form(&[own[0], own[1], other]).pre_assembled);
    // An existing cable from the reel.
    let cable = cable_of(&mut s, b1, 2_000_000_000);
    for tick in [false, true] {
        set(&mut s, cable, "cable.pre_assembled", json!(tick));
        let form = s.cable_form(&own);
        assert_eq!((form.cable, form.pre_assembled), (Some(cable.as_uuid()), tick));
        let unchanged = s
            .cable_apply(
                form.cable,
                None,
                &form.type_text,
                &form.rows,
                None,
                Some(form.pre_assembled),
            )
            .expect("applies");
        assert!(unchanged.is_none());
        let other = s
            .cable_apply(form.cable, None, &form.type_text, &form.rows, None, Some(!tick))
            .expect("applies")
            .expect("the tick alone");
        assert_eq!(
            other.params,
            json!({"cable": {"existing": cable.to_string()}, "pre_assembled": !tick})
        );
    }
}

/// Doc 08 §7.3: Pre-assembled is ticked for a new cable where the data say that its maker made the ends, never for a
/// cable part sold by the metre: neither the colours of the pins nor a cable sold by the piece says so by itself.
#[test]
fn the_tick_of_a_new_cable_is_what_its_parts_say() {
    let own = |s: &mut Session, number: &str, n: u128, unit: &str, pre_assembled: bool| {
        own_part_with(s, "EW-GEN-CBL-29", number, n, |p| {
            p["unit"] = json!(unit);
            if pre_assembled {
                p["sections"]["cable"] = json!({"pre_assembled": true});
            }
        });
    };
    let types = [
        "3x0.25",
        "EW-GEN-CBL-29",
        "OWN-PIECE",
        "OWN-MADE",
        "OWN-REEL",
        "OWN-CBL-M8",
    ];
    // The ticks for `types` on the sensor's three wires, its part's document changed by `edit`.
    let ticks = |edit: fn(&mut Value), named: bool| {
        let mut s = common::sample();
        own(&mut s, "OWN-PIECE", 50, "piece", false);
        own(&mut s, "OWN-MADE", 51, "piece", true);
        own(&mut s, "OWN-REEL", 52, "m", true);
        let (_, accessory) = connecting_cable(&mut s);
        let (s, [b1, _]) = sample_with(s, |p| {
            edit(p);
            if named {
                accessory(p);
            }
        });
        let lead = uuids(&wires(&s, b1));
        let said = types.map(|t| s.maker_made(&lead, t));
        // Two of the wires are no device's lead: the cable's own part alone speaks of them.
        let other = (s.query().connections().iter())
            .find(|(id, c)| c.kind == ConnectionKind::Wire && !lead.contains(&id.as_uuid()))
            .map(|(id, _)| id.as_uuid())
            .expect("another wire");
        assert_eq!(
            types.map(|t| s.maker_made(&[lead[0], other], t)),
            [false, false, false, true, false, false]
        );
        said
    };
    let moulded = |p: &mut Value| p["sections"]["lead"] = json!({"moulded": true});
    assert_eq!(ticks(|_| {}, false), [false, false, false, true, false, false]);
    assert_eq!(ticks(moulded, false), [true, false, false, true, false, false]);
    assert_eq!(ticks(|_| {}, true), [true, false, false, true, false, true]);
}

/// EW-CORE-038 (doc 08 §7.3): a cable ticked Pre-assembled whose part is sold by the metre is named with that part, and
/// its fix opens the form on its cores; neither the tick with another part nor the reel without the tick is.
#[test]
fn a_ticked_cable_from_the_reel_is_named_with_its_part() {
    let (mut s, [b1, _]) = sample();
    let made = cable_part(&mut s);
    let reel = own_part_with(&mut s, "EW-GEN-CBL-29", "OWN-REEL", 52, |_| {});
    let cable = lead_of(&mut s, b1);
    let name = tag(&s, cable);
    let said = |s: &Session| findings(s, "EW-CORE-038", "");
    assert_eq!(said(&s), Vec::<String>::new());
    let assign = |s: &mut Session, part: Id<ew_schema::Part>| {
        run_cmd(
            s,
            "part.assign",
            json!({"devices": [cable.to_string()], "part": part.to_string(), "mode": "replace"}),
        );
    };
    assign(&mut s, reel);
    let all = said(&s);
    let start = format!("{name} is set to Pre-assembled, but part OWN-REEL is sold by the metre. ");
    assert!(all.len() == 1 && all[0].starts_with(&start), "{all:?}");
    let report = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let fix = (report.findings.iter())
        .find(|f| f.rule == "EW-CORE-038")
        .and_then(|f| f.fix.clone())
        .expect("a fix");
    let mut named: Vec<ew_ids::Uuid> =
        serde_json::from_value(fix.params["wires"].clone()).expect("the wires");
    named.sort();
    let mut lead = uuids(&wires(&s, b1));
    lead.sort();
    assert_eq!((fix.command.as_str(), named), ("cable.from_wires", lead));
    set(&mut s, cable, "cable.pre_assembled", json!(false));
    assert_eq!(said(&s), Vec::<String>::new());
    set(&mut s, cable, "cable.length", json!("from_part"));
    assert!(
        said(&s)[0].contains("has the fixed length of its part"),
        "{:?}",
        said(&s)
    );
    assign(&mut s, made);
    assert_eq!(said(&s), Vec::<String>::new());
}

/// The marks of the cable tagged `name` on the page of the wire `wire`, with their page items' IDs.
fn marks_of(s: &Session, wire: Id<Connection>, name: &str) -> Vec<(ew_ids::Uuid, ew_derive::CableMark)> {
    let q = s.query();
    let page = q.connections().get(wire).and_then(|c| c.page).expect("a page");
    ew_api::output::page_items(&q, page, true)
        .into_iter()
        .filter_map(|i| Some((i.item.id.as_uuid(), i.cable?)))
        .filter(|(_, m)| m.tag == name)
        .collect()
}

/// Deletes the marks `marks` and places one across each of `groups`, on the first of its wires, as a person does.
fn mark_anew(s: &mut Session, marks: &[ew_ids::Uuid], groups: &[Vec<Id<Connection>>]) {
    for id in marks {
        run_cmd(
            s,
            "edit.delete",
            json!({"targets": [{"kind": "page_item", "id": id.to_string()}]}),
        );
    }
    for group in groups {
        let place = {
            let q = s.query();
            let first = q.connections().get(group[0]).expect("a wire");
            let (a, b) = (first.route.windows(2).map(|p| (p[0], p[1])))
                .max_by_key(|(a, b)| (a.x.0 - b.x.0).abs() + (a.y.0 - b.y.0).abs())
                .expect("a route");
            json!({"page": first.page.expect("a page").to_string(),
                "connections": group.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "at": [(a.x.0 + b.x.0) / 2, (a.y.0 + b.y.0) / 2]})
        };
        run_cmd(s, "marker.place", place);
    }
}

/// Doc 08 §7.2: every mark of a cable names the cores it crosses, and of its marks on one page the one that crosses the
/// most prints the cable's type as well. Every core of the lead is crossed once. Once the first mark is gone the further
/// one is the cable's mark, and prints as one.
#[test]
fn a_further_mark_prints_the_tag_and_its_cores_without_the_type() {
    let (mut s, [b1, _]) = sample();
    let [bn, bk, bu]: [Id<Connection>; 3] = wires(&s, b1).try_into().unwrap();
    let cable = lead_of(&mut s, b1);
    let name = tag(&s, cable);
    let marks = |s: &Session| marks_of(s, bn, &name);
    let all = marks(&s);
    let mut crossed: Vec<Id<Connection>> = (all.iter())
        .flat_map(|(_, m)| m.cores.iter().map(|c| c.0))
        .collect();
    crossed.sort();
    let mut lead = vec![bn, bk, bu];
    lead.sort();
    assert_eq!(crossed, lead, "each core once: {all:?}");
    // The further mark as a person deletes and draws marks: the lead's mark split in two.
    let ids: Vec<_> = all.iter().map(|(id, _)| *id).collect();
    mark_anew(&mut s, &ids, &[vec![bk], vec![bn, bu]]);
    let printed = |s: &Session| -> Vec<(String, Vec<String>)> {
        (marks(s).into_iter())
            .map(|(_, m)| (m.kind, m.cores.into_iter().map(|c| c.1).collect()))
            .collect()
    };
    let words = |cores: &[&str]| cores.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        printed(&s),
        [
            (String::new(), words(&["BK"])),
            ("3X0.25".to_owned(), words(&["BN", "BU"]))
        ]
    );
    let first = marks(&s)[1].0;
    mark_anew(&mut s, &[first], &[]);
    assert_eq!(printed(&s), [("3X0.25".to_owned(), words(&["BK"]))]);
}

/// Doc 08 §7.2: cores that share no cross-section make no type (`3X`), so the mark names the cable's own part: by its
/// type designation, else by its number; cores that share one print their size as before.
#[test]
fn a_mark_names_the_part_of_a_cable_whose_cores_give_no_cross_section() {
    let printed = |csa: [Option<&str>; 3], designation: Option<&str>| {
        let (mut s, [b1, _]) = sample();
        let part = own_part_with(&mut s, "EW-GEN-CBL-29", "OWN-CBL-BUS", 42, |p| {
            let cores = ["BN", "BK", "BU"].into_iter().zip(csa).map(|(c, csa)| {
                let mut core = json!({"core": c, "colour": [c]});
                if let Some(csa) = csa {
                    core["csa"] = json!(csa);
                }
                core
            });
            p["sections"]["cable_cores"] = cores.collect();
            if let Some(d) = designation {
                p["type_designation"] = json!(d);
            }
        });
        let cable = lead_of(&mut s, b1);
        run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [cable.to_string()], "part": part.to_string(), "mode": "replace"}),
        );
        let wire = wires(&s, b1)[0];
        let kinds: Vec<String> = (marks_of(&s, wire, &tag(&s, cable)).into_iter())
            .map(|(_, m)| m.kind)
            .filter(|k| !k.is_empty())
            .collect();
        kinds.join("|")
    };
    let (none, all) = ([None; 3], [Some("0.34"); 3]);
    let mixed = [Some("0.34"), Some("0.34"), Some("0.75")];
    assert_eq!(printed(none, None), "OWN-CBL-BUS");
    assert_eq!(printed(mixed, None), "OWN-CBL-BUS");
    assert_eq!(printed(none, Some("BUS 3")), "BUS 3");
    assert_eq!(printed(all, None), "3X0.34");
    assert_eq!(printed(all, Some("BUS 3")), "BUS 3 3X0.34");
}

/// Doc 08 §7.2: every place that shows a cable's type words it alike. Cores without a cross-section they share make a
/// count, not a type, so the form, its list of parts, the part dialog's Data column, its now and then, and the part
/// editor's preview name the part instead.
#[test]
fn every_place_that_shows_a_cable_s_type_names_the_part_its_cores_say_nothing_of() {
    let (mut s, [b1, _]) = sample();
    let bus = own_part_with(&mut s, "EW-GEN-CBL-27", "OWN-CBL-BUS", 42, |_| {});
    let mixed = own_part_with(&mut s, "EW-GEN-CBL-29", "OWN-CBL-MIX", 43, |p| {
        let cores = [("BN", "0.34"), ("BK", "0.34"), ("BU", "0.75")];
        p["sections"]["cable_cores"] = (cores.into_iter())
            .map(|(c, csa)| json!({"core": c, "colour": [c], "csa": csa}))
            .collect();
        p["type_designation"] = json!("MIX 3");
    });
    let lead = uuids(&wires(&s, b1));
    // The Cable form's list of parts.
    let listed = s.cable_type_offers(&lead);
    let words = |number: &str| {
        listed
            .iter()
            .find(|o| o.number == number)
            .map(|o| o.words.as_str())
    };
    assert_eq!(
        words("OWN-CBL-MIX"),
        Some("OWN-CBL-MIX \u{b7} MIX 3 \u{b7} BN BK BU")
    );
    // The form on a cable of the part, whose type reads back as the cable's own cores.
    let cable = lead_of(&mut s, b1);
    run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [cable.to_string()], "part": bus.to_string(), "mode": "replace"}),
    );
    let form = s.cable_form(&lead);
    assert_eq!(form.type_text, "OWN-CBL-BUS");
    let unchanged = s
        .cable_apply(form.cable, None, &form.type_text, &form.rows, None, None)
        .expect("applies");
    assert!(unchanged.is_none(), "{unchanged:?}");
    // The Data column, and the value now and then of a replacement.
    let offers = s.part_offers(&ew_api::PartOfferQuery {
        kinds: vec!["cable".to_owned()],
        ..Default::default()
    });
    let data = |number: &str| {
        offers
            .iter()
            .find(|o| o.part_number == number)
            .map(|o| o.data.as_str())
    };
    assert_eq!(data("OWN-CBL-BUS"), Some("OWN-CBL-BUS"));
    assert_eq!(data("OWN-CBL-MIX"), Some("MIX 3"));
    let target = ew_api::PartTarget::Devices {
        devices: vec![cable.as_uuid()],
        mode: ew_api::AssignMode::Replace {
            from: bus.as_uuid(),
            added: None,
        },
    };
    let pick = ew_api::PartPick::Held(mixed.as_uuid());
    let plan = s
        .replace_plan(&target, &pick, false, &Default::default())
        .expect("a plan");
    let value = plan.values.iter().find(|v| v.field == "data").expect("the type");
    assert_eq!(
        (value.now.as_str(), value.then.as_str()),
        ("OWN-CBL-BUS", "MIX 3")
    );
    // The part editor's preview, and the description a new part takes from it.
    let mut d = s.part_draft(bus.as_uuid()).expect("its sheet");
    let reads = |d: &ew_api::PartSheet| d.cable.preview(true, d.name()).expect("it reads");
    assert!(reads(&d).starts_with("OWN-CBL-BUS \u{b7} "), "{}", reads(&d));
    s.set_draft_field(&mut d, "type_designation", "BUS 1.5")
        .expect("a type");
    assert!(reads(&d).starts_with("BUS 1.5 \u{b7} "), "{}", reads(&d));
}

/// Types `text` into `field` of the sheet `d`.
fn typed(s: &Session, d: &mut ew_api::PartSheet, field: &str, text: &str) {
    s.set_draft_field(d, field, text)
        .unwrap_or_else(|e| panic!("{field} {text}: {e:?}"));
}

/// Doc 08 §7.3: a cable part is not pre-assembled and sold by the metre at once. The tick makes Sold by the piece and the
/// metre takes the tick off, each in the one step of its Save, and taking either back brings the other back.
#[test]
fn a_cable_part_s_tick_and_its_unit_never_contradict() {
    use ew_api::TickAndUnit as T;
    const TICK: &str = "sections.cable.pre_assembled";
    let (mut s, _) = sample();
    // A new cable part of the project's own, by the metre as the start makes it.
    let mut d = s
        .start_sheet(ew_api::parts::start_named("cable").expect("a start"))
        .expect("a sheet");
    d.to_library = false;
    for (field, text) in [("manufacturer", "Example"), ("part_number", "OWN-REEL")] {
        typed(&s, &mut d, field, text);
    }
    let made = s.new_part_command(&d).expect("saved").command;
    run_cmd(&mut s, &made.name, made.params);
    let reel = (s.query().parts().iter())
        .find(|(_, p)| p.item.part_number.as_str() == "OWN-REEL")
        .map(|(id, _)| id)
        .expect("held");
    let stored = |s: &Session| {
        let p = s.query().parts().get(reel).expect("the part").item.clone();
        let ticked = p.sections.cable.as_ref().is_some_and(|c| c.pre_assembled);
        (ticked, p.unit)
    };
    use ew_schema::OrderUnit::{Metre, Piece};
    assert_eq!(stored(&s), (false, Metre));
    let opened = s.part_draft(reel.as_uuid()).expect("its sheet");
    let save = |s: &mut Session, d: &ew_api::PartSheet| {
        let cmd = s.part_edit_plan(d).expect("the edit").command;
        run_cmd(s, &cmd.name, cmd.params);
    };
    // Tick: sold by the piece. The tick taken off again: by the metre again, the sheet as it was opened.
    let mut d = opened.clone();
    typed(&s, &mut d, TICK, "true");
    assert_eq!(
        (d.text("unit"), d.tick_and_unit()),
        ("piece", Some(T::SoldByPiece))
    );
    let mut back = d.clone();
    typed(&s, &mut back, TICK, "false");
    assert_eq!((back.text("unit"), back.tick_and_unit()), ("m", None));
    // One Save, one undo.
    save(&mut s, &d);
    assert_eq!(stored(&s), (true, Piece));
    s.undo(&ew_api::Origin::default()).expect("undone");
    assert_eq!(stored(&s), (false, Metre));
    s.redo(&ew_api::Origin::default()).expect("redone");
    // By the metre: the tick is off. The piece again: ticked again.
    let mut d = s.part_draft(reel.as_uuid()).expect("its sheet");
    assert_eq!(d.tick_and_unit(), None);
    typed(&s, &mut d, "unit", "m");
    assert_eq!((d.text(TICK), d.tick_and_unit()), ("", Some(T::TickOff)));
    let mut back = d.clone();
    typed(&s, &mut back, "unit", "piece");
    assert_eq!((back.text(TICK), back.tick_and_unit()), ("yes", None));
    save(&mut s, &d);
    assert_eq!(stored(&s), (false, Metre));
    s.undo(&ew_api::Origin::default()).expect("undone");
    assert_eq!(stored(&s), (true, Piece));
    // A part made before the two were kept apart holds both: its sheet says so until one of them changes.
    let both = own_part_with(&mut s, "EW-GEN-CBL-29", "OWN-BOTH", 53, |p| {
        p["sections"]["cable"] = json!({"pre_assembled": true});
    });
    let mut d = s.part_draft(both.as_uuid()).expect("its sheet");
    assert_eq!(d.tick_and_unit(), Some(T::Both));
    typed(&s, &mut d, "unit", "piece");
    assert_eq!((d.text(TICK), d.tick_and_unit()), ("yes", None));
}

/// Doc 08 §7.2 on a cable marked in two places on its page: the sample's motor cable -103W1, its phases on one line and
/// GNYE and SHIELD on another, prints the name of every core and its type once.
#[test]
fn a_cable_marked_in_two_places_names_every_core_on_its_page() {
    let mut s = common::sample();
    let wire = {
        let q = s.query();
        let cable = device(&s, "-103W1");
        q.connections()
            .iter()
            .find(|(_, c)| matches!(c.kind, ConnectionKind::Core(k) if q.conductors().get(k).is_some_and(|k| k.cable == cable)))
            .map(|(id, _)| id)
            .expect("a core on a page")
    };
    let printed = |s: &Session| -> Vec<String> {
        let mut t: Vec<String> = page_texts(s, "103", &Layer::ALL)
            .into_iter()
            .filter(|t| {
                ["BN", "BK", "GY", "GNYE", "SHIELD", "4G2.5"]
                    .iter()
                    .any(|w| t.contains(w))
            })
            .collect();
        t.sort();
        t
    };
    let before = printed(&s);
    let [(id, mark)] = marks_of(&s, wire, "-103W1").try_into().expect("one mark");
    let (rest, phases): (Vec<_>, Vec<_>) =
        (mark.cores.iter()).partition(|(_, core)| ["GNYE", "SHIELD"].contains(&core.as_str()));
    assert_eq!(rest.len(), 2, "{mark:?}");
    let ids = |of: Vec<&(Id<Connection>, String)>| of.into_iter().map(|c| c.0).collect::<Vec<_>>();
    mark_anew(&mut s, &[id], &[ids(phases), ids(rest)]);
    assert_eq!(marks_of(&s, wire, "-103W1").len(), 2);
    assert_eq!(printed(&s), before, "no name less, no type more");
}

/// Starter sensor cable EW-GEN-CBL-29 states 3 × 0.25 mm²: giving both sensors EW-GEN-CBL-29 from the Cable form's
/// offers prints 0.25 on page 906, prints 0.25 and a 0.25 ferrule on the wire list, and counts the 0.25 ferrule (not
/// the wire rule's 0.75) in consumables.
#[test]
fn starter_sensor_cable_prints_its_own_size_and_ferrule_on_lists_and_consumables() {
    let (mut s, [b1, b2]) = sample();
    for sensor in [b1, b2] {
        let ws = uuids(&wires(&s, sensor));
        let form = s.cable_form(&ws);
        let offers = s.cable_type_offers(&ws);
        let c29 = offers
            .iter()
            .find(|o| o.number == "EW-GEN-CBL-29")
            .expect("EW-GEN-CBL-29 offered");
        assert!(
            matches!(
                c29.fit,
                ew_api::window::CableFit::Fits | ew_api::window::CableFit::Thinner
            ),
            "EW-GEN-CBL-29 must state its cross-section and fit the cores: {c29:?}"
        );
        let (cores, _) = s.cable_type(None, &ws, "EW-GEN-CBL-29").expect("type");
        let rows = s.assign_cores(&cores, &form.rows);
        let cmd = s
            .cable_apply(None, None, "EW-GEN-CBL-29", &rows, None, Some(false))
            .expect("applies")
            .expect("command");
        s.execute(&cmd).expect("execute");
    }
    let csv = |kind: &str| -> String {
        ew_api::output::row_export(
            &s.query(),
            &ew_api::output::RowExport::Kind(kind.to_owned()),
            None,
        )
        .unwrap_or_else(|e| panic!("{kind}: {e}"))
        .csv
    };
    let cable_csv = csv("cable_overview_diagrams");
    for line in cable_csv
        .lines()
        .filter(|l| l.contains("-104W2") || l.contains("-104W3"))
    {
        if line.starts_with("data,") {
            assert!(
                line.contains(",0.25,"),
                "page 906 row must print 0.25 mm²: {line}"
            );
            assert!(
                !line.contains(",0.75,"),
                "page 906 row must not print wire rule's 0.75: {line}"
            );
        }
    }
    let wire_csv = csv("wire_list");
    let sensor_wires: Vec<&str> = wire_csv
        .lines()
        .filter(|l| l.starts_with("data,-104W2 ") || l.starts_with("data,-104W3 "))
        .collect();
    assert_eq!(sensor_wires.len(), 6, "six sensor cores in wire list");
    for line in sensor_wires {
        assert!(line.contains(",0.25,"), "wire list must print 0.25: {line}");
        assert!(
            line.contains("ferrule 0.25") && line.contains("EW-GEN-FER-0.25"),
            "wire list must propose 0.25 ferrule: {line}"
        );
    }
    let cons_csv = csv("consumables");
    let fer_075 = |c: &str| -> u64 {
        c.lines()
            .find(|l| l.starts_with("data,EW-GEN-FER-0.75,"))
            .and_then(|l| l.split(",pc,").next())
            .and_then(|head| head.rsplit(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("EW-GEN-FER-0.75 row in:\n{c}"))
    };
    let sample_cons = ew_api::output::row_export(
        &common::sample().query(),
        &ew_api::output::RowExport::Kind("consumables".to_owned()),
        None,
    )
    .expect("sample consumables")
    .csv;
    assert!(
        cons_csv
            .lines()
            .any(|l| l.starts_with("data,EW-GEN-FER-0.25,") && l.contains(",6,pc,")),
        "consumables must count 6 of 0.25 ferrule:\n{cons_csv}"
    );
    assert_eq!(
        fer_075(&cons_csv),
        fer_075(&sample_cons),
        "consumables must not add sensor cores to 0.75 ferrule:\n{cons_csv}"
    );
}

/// A cable whose part states no cross-section (a bus cable part on non-lead wires) never takes the wire rule's size:
/// page 906 notes "no cross-section" on the cable's row and prints no size on its cores, the wire list prints no size
/// Table test for cores without a cross-section (section 3 of the design): per scenario checks EW-POT-024, the
/// consumables/order-list ferrule row, the wire list's end, and package wire-list lacks; keeps the -104W1 0.75 count
/// and hand-typed size checks.
#[test]
fn a_core_without_cross_section_is_said_counted_and_keeps_hand_size() {
    let csv = |s: &Session, kind: &str| -> String {
        ew_api::output::row_export(
            &s.query(),
            &ew_api::output::RowExport::Kind(kind.to_owned()),
            None,
        )
        .unwrap_or_else(|e| panic!("{kind}: {e}"))
        .csv
    };
    let fer_075 = |c: &str| -> u64 {
        c.lines()
            .find(|l| l.starts_with("data,EW-GEN-FER-0.75,"))
            .and_then(|l| l.split(",pc,").next())
            .and_then(|head| head.rsplit(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("EW-GEN-FER-0.75 row in:\n{c}"))
    };
    let no_csa_count = |c: &str| -> u64 {
        c.lines()
            .find(|l| l.contains("no ferrule chosen, core without a cross-section"))
            .and_then(|l| l.split(",pc,").next())
            .and_then(|head| head.rsplit(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    let pot024_on = |s: &Session, cable: Id<Device>| -> Vec<ew_api::checks::Finding> {
        s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
            .findings
            .into_iter()
            .filter(|f| {
                f.is_open()
                    && f.rule == "EW-POT-024"
                    && f.targets.iter().any(|t| t.id.as_uuid() == cable.as_uuid())
            })
            .collect()
    };
    let pkg_wire_lacks = |s: &Session| -> Vec<String> {
        s.package_plan(&ew_api::PackageAsk::default())
            .members
            .into_iter()
            .find(|m| m.member == ew_api::PackageMember::List("wire_list"))
            .map(|m| m.lacks.into_iter().map(|l| l.text.english()).collect())
            .unwrap_or_default()
    };
    // Find a motor cable behind >= 10 A (16 A breaker in the sample) and its non-shield wired cores.
    let motor_cable_and_cores =
        |s: &Session| -> (Id<Device>, Vec<Id<ew_schema::Conductor>>, Vec<Id<Connection>>) {
            let q = s.query();
            let mut cores = Vec::new();
            let mut conns = Vec::new();
            let mut cable = None;
            for (id, c) in q.connections().iter() {
                let ConnectionKind::Core(core) = c.kind else {
                    continue;
                };
                let Some(p) = [&c.a, &c.b]
                    .into_iter()
                    .find_map(ew_model::EndpointKey::of)
                    .and_then(|e| ew_derive::potential_id_at(&q, e))
                else {
                    continue;
                };
                let wires = q.get::<ew_derive::PhysicalWiresOf>(p);
                let rated = (wires.wires.iter().find(|w| w.constituents.contains(&id)))
                    .and_then(|w| ew_derive::required_rating(&q, p, w))
                    .is_some_and(|r| {
                        r.current >= ew_units::Dec3(10_000) && matches!(r.by, ew_derive::Protector::Device(_))
                    });
                if rated && let Some(k) = q.conductors().get(core).filter(|k| !k.shield) {
                    let c_id = *cable.get_or_insert(k.cable);
                    if k.cable == c_id {
                        cores.push(core);
                        conns.push(id);
                    }
                }
            }
            (cable.expect("a cable behind a 16 A breaker"), cores, conns)
        };
    let set_all_cores = |s: &mut Session, cable: Id<Device>, csa: Value| {
        let ids: Vec<String> = {
            let q = s.query();
            q.conductors()
                .iter()
                .filter(|(_, c)| c.cable == cable && !c.shield)
                .map(|(id, _)| id.to_string())
                .collect()
        };
        run_cmd(
            s,
            "fields.set",
            json!({"kind": "conductor", "targets": ids, "path": "csa", "value": csa}),
        );
    };
    let own_cable_with = |s: &mut Session, cable: Id<Device>, new_no: &str, n: u128, edit: fn(&mut Value)| {
        let base_no = {
            let q = s.query();
            let copy = q.devices().get(cable).unwrap().own_part().unwrap().part.copy;
            q.parts().get(copy).unwrap().item.part_number.as_str().to_owned()
        };
        own_part_with(s, &base_no, new_no, n, edit)
    };
    let assign_part = |s: &mut Session, cable: Id<Device>, part: Id<ew_schema::Part>| {
        run_cmd(
            s,
            "part.assign",
            json!({"devices": [cable.to_string()], "part": part.to_string(), "mode": "replace"}),
        );
    };

    // Baseline: sample has no unsized core ferrule row (including its bus cables on bus lines/plugs).
    let base = common::sample();
    assert_eq!(no_csa_count(&csv(&base, "consumables")), 0);
    assert_eq!(no_csa_count(&csv(&base, "order_list")), 0);

    // Table of project scenarios.
    enum Scenario {
        OwnPowerNoSize16A,
        OwnPowerOneCoreNoSize16A,
        OwnPowerNoSize6A,
        OwnShieldedSized,
        BusCableOnMotor16A,
        NoPartBehind16A,
        NoSizePartWireTyped034,
        NoSizeSpringClamp,
        PreAssembledOneEndOnTerminals,
    }
    let cases = [
        ("own power, no size, 16 A", Scenario::OwnPowerNoSize16A),
        (
            "own power, one core without size, 16 A",
            Scenario::OwnPowerOneCoreNoSize16A,
        ),
        ("own power, no size, 6 A", Scenario::OwnPowerNoSize6A),
        ("own shielded, all cores sized", Scenario::OwnShieldedSized),
        ("bus cable on motor, 16 A", Scenario::BusCableOnMotor16A),
        ("cable without part, no size, 16 A", Scenario::NoPartBehind16A),
        (
            "no size in part, 0.34 typed on wire, 16 A",
            Scenario::NoSizePartWireTyped034,
        ),
        (
            "spring clamp, not into spring clamps",
            Scenario::NoSizeSpringClamp,
        ),
        (
            "pre-assembled, no size, one end on terminals",
            Scenario::PreAssembledOneEndOnTerminals,
        ),
    ];
    for (name, case) in cases {
        let mut s = common::sample();
        match case {
            Scenario::OwnPowerNoSize16A => {
                let (cable, _, conns) = motor_cable_and_cores(&s);
                let part = own_cable_with(&mut s, cable, "OWN-PWR-0", 61, |p| {
                    for c in p["sections"]["cable_cores"].as_array_mut().unwrap() {
                        c.as_object_mut().unwrap().remove("csa");
                    }
                });
                assign_part(&mut s, cable, part);
                set_all_cores(&mut s, cable, Value::Null);
                let hits = pot024_on(&s, cable);
                assert_eq!(hits.len(), 1, "{name}: {hits:?}");
                assert!(hits[0].fix.is_none(), "{name}: Edit part… expected");
                assert_eq!(
                    hits[0].part_lack.map(|l| l.field),
                    Some("sections.cable_cores[].csa"),
                    "{name}"
                );
                let count = conns.len() as u64 * 2;
                let site = s
                    .query()
                    .get::<WireRecordSet>(())
                    .iter()
                    .filter(|r| conns.iter().any(|c| r.wire.constituents.contains(c)))
                    .flat_map(|r| r.ends.iter())
                    .filter(|e| e.site)
                    .count() as u64;
                assert_eq!(no_csa_count(&csv(&s, "consumables")), count - site, "{name}");
                assert_eq!(no_csa_count(&csv(&s, "order_list")), count - site, "{name}");
                let wl = csv(&s, "wire_list");
                let ctag = tag(&s, cable);
                assert!(
                    wl.lines()
                        .any(|l| l.starts_with(&format!("data,{ctag} ")) && l.contains(",?,")),
                    "{name}:\n{wl}"
                );
                assert!(
                    pkg_wire_lacks(&s).iter().any(|l| l.contains("OWN-PWR-0:")),
                    "{name}: {:?}",
                    pkg_wire_lacks(&s)
                );
            }
            Scenario::OwnPowerOneCoreNoSize16A => {
                let (cable, cores, _) = motor_cable_and_cores(&s);
                let part = own_cable_with(&mut s, cable, "OWN-PWR-1", 62, |p| {
                    if let Some(first) = p["sections"]["cable_cores"].as_array_mut().unwrap().first_mut() {
                        first.as_object_mut().unwrap().remove("csa");
                    }
                });
                assign_part(&mut s, cable, part);
                let one = cores[0];
                let core_name = s.query().conductors().get(one).unwrap().core.to_string();
                run_cmd(
                    &mut s,
                    "fields.set",
                    json!({"kind": "conductor", "targets": [one.to_string()], "path": "csa", "value": null}),
                );
                let hits = pot024_on(&s, cable);
                assert_eq!(hits.len(), 1, "{name}: {hits:?}");
                assert!(
                    hits[0].message().contains(&format!("for core {core_name}")),
                    "{name}: {}",
                    hits[0].message()
                );
                assert!(no_csa_count(&csv(&s, "consumables")) > 0, "{name}");
                assert!(
                    pkg_wire_lacks(&s).iter().any(|l| l.contains("OWN-PWR-1:")),
                    "{name}"
                );
            }
            Scenario::OwnPowerNoSize6A => {
                let (cable, _, _) = motor_cable_and_cores(&s);
                // Lower the protecting breaker's rated current to 6 A (<= 8.5 A threshold).
                let breaker = {
                    let q = s.query();
                    let p_id = q
                        .connections()
                        .iter()
                        .find_map(|(_, c)| {
                            let ConnectionKind::Core(k) = c.kind else {
                                return None;
                            };
                            if q.conductors().get(k)?.cable != cable {
                                return None;
                            }
                            [&c.a, &c.b]
                                .into_iter()
                                .find_map(ew_model::EndpointKey::of)
                                .and_then(|e| ew_derive::potential_id_at(&q, e))
                        })
                        .expect("potential");
                    let w = q
                        .get::<ew_derive::PhysicalWiresOf>(p_id)
                        .wires
                        .iter()
                        .find(|w| {
                            w.core
                                .and_then(|k| q.conductors().get(k))
                                .is_some_and(|k| k.cable == cable)
                        })
                        .expect("wire")
                        .clone();
                    match ew_derive::required_rating(&q, p_id, &w).expect("rating").by {
                        ew_derive::Protector::Device(d) => d,
                        other => panic!("{name}: unexpected protector {other:?}"),
                    }
                };
                let b_part = s
                    .query()
                    .devices()
                    .get(breaker)
                    .unwrap()
                    .own_part()
                    .unwrap()
                    .part
                    .copy;
                let base_no = s
                    .query()
                    .parts()
                    .get(b_part)
                    .unwrap()
                    .item
                    .part_number
                    .as_str()
                    .to_owned();
                let b6 = own_part_with(&mut s, &base_no, "OWN-BRK-6", 63, |p| {
                    for t in p["tech_data"].as_array_mut().unwrap() {
                        if t["key"] == "rated_current" {
                            t["value"] = json!("6");
                        }
                    }
                });
                run_cmd(
                    &mut s,
                    "part.assign",
                    json!({"devices": [breaker.to_string()], "part": b6.to_string(), "mode": "replace"}),
                );
                set_all_cores(&mut s, cable, Value::Null);
                assert!(pot024_on(&s, cable).is_empty(), "{name}: must be silent at 6 A");
                assert!(
                    no_csa_count(&csv(&s, "consumables")) > 0,
                    "{name}: row still counted"
                );
            }
            Scenario::OwnShieldedSized => {
                let (cable, _, _) = motor_cable_and_cores(&s);
                let part = own_cable_with(&mut s, cable, "OWN-SHD-OK", 64, |_| {});
                assign_part(&mut s, cable, part);
                assert_eq!(no_csa_count(&csv(&s, "consumables")), 0, "{name}");
                assert!(
                    !pkg_wire_lacks(&s).iter().any(|l| l.contains("OWN-SHD-OK:")),
                    "{name}"
                );
            }
            Scenario::BusCableOnMotor16A => {
                let (cable, _, _) = motor_cable_and_cores(&s);
                let bus = own_cable_with(&mut s, cable, "OWN-BUS-0", 66, |p| {
                    for c in p["sections"]["cable_cores"].as_array_mut().unwrap() {
                        c.as_object_mut().unwrap().remove("csa");
                    }
                    p["sections"]["bus"] = json!({"cable_for": ["profibus_dp"]});
                });
                assign_part(&mut s, cable, bus);
                set_all_cores(&mut s, cable, Value::Null);
                let hits = pot024_on(&s, cable);
                assert_eq!(hits.len(), 1, "{name}: {hits:?}");
                assert!(hits[0].fix.is_none(), "{name}");
                assert!(no_csa_count(&csv(&s, "consumables")) > 0, "{name}");
                assert!(
                    !pkg_wire_lacks(&s).iter().any(|l| l.contains("OWN-BUS-0:")),
                    "{name}: bus cable not Incomplete in package"
                );
            }
            Scenario::NoPartBehind16A => {
                let (cable, _, _) = motor_cable_and_cores(&s);
                set(&mut s, cable, "parts", json!([]));
                set_all_cores(&mut s, cable, Value::Null);
                let hits = pot024_on(&s, cable);
                assert_eq!(hits.len(), 1, "{name}: {hits:?}");
                assert!(hits[0].part_lack.is_none(), "{name}");
                assert_eq!(
                    hits[0].fix.as_ref().map(|f| f.command.as_str()),
                    Some("part.choose"),
                    "{name}"
                );
                assert!(no_csa_count(&csv(&s, "consumables")) > 0, "{name}");
            }
            Scenario::NoSizePartWireTyped034 => {
                let (cable, _, conns) = motor_cable_and_cores(&s);
                set_all_cores(&mut s, cable, Value::Null);
                for w in &conns {
                    run_cmd(
                        &mut s,
                        "fields.set",
                        json!({"kind": "connection", "targets": [w.to_string()], "path": "overrides.csa", "value": "0.34"}),
                    );
                }
                let hits = pot024_on(&s, cable);
                assert_eq!(hits.len(), 1, "{name}: {hits:?}");
                assert!(
                    hits[0].message().contains("of 0.34 mm²"),
                    "{name}: {}",
                    hits[0].message()
                );
                assert_eq!(
                    hits[0].fix.as_ref().map(|f| f.command.as_str()),
                    Some("part.choose"),
                    "{name}"
                );
                assert_eq!(no_csa_count(&csv(&s, "consumables")), 0, "{name}");
            }
            Scenario::NoSizeSpringClamp => {
                // On a sensor lead whose cabinet end is a terminal, give that terminal spring clamps:
                // under the default "not into spring clamps" rule the end is bare, so no unsized row is added.
                let (mut s2, [b1, _]) = sample();
                let lead = lead_of(&mut s2, b1);
                let terms: Vec<Id<Device>> = {
                    let q = s2.query();
                    q.get::<WireRecordSet>(())
                        .iter()
                        .filter(|r| {
                            r.wire
                                .core
                                .and_then(|k| q.conductors().get(k))
                                .is_some_and(|k| k.cable == lead)
                        })
                        .flat_map(|r| r.wire.ends.iter())
                        .filter_map(|e| q.functions().get(e.cp.function)?.device)
                        .filter(|d| *d != b1)
                        .collect()
                };
                assert!(!terms.is_empty(), "{name}: terminal ends");
                let term_part = s2
                    .query()
                    .devices()
                    .get(terms[0])
                    .unwrap()
                    .own_part()
                    .unwrap()
                    .part
                    .copy;
                let base_no = s2
                    .query()
                    .parts()
                    .get(term_part)
                    .unwrap()
                    .item
                    .part_number
                    .as_str()
                    .to_owned();
                let spring = own_part_with(&mut s2, &base_no, "OWN-TRM-SPR", 65, |p| {
                    for c in p["cp_pattern"].as_array_mut().unwrap() {
                        c["clamp_type"] = json!("spring");
                    }
                });
                let ids: Vec<String> = terms.iter().map(|d| d.to_string()).collect();
                run_cmd(
                    &mut s2,
                    "part.assign",
                    json!({"devices": ids, "part": spring.to_string(), "mode": "replace"}),
                );
                set_all_cores(&mut s2, lead, Value::Null);
                let q = s2.query();
                let ends: Vec<_> = q
                    .get::<WireRecordSet>(())
                    .iter()
                    .filter(|r| {
                        r.wire
                            .core
                            .and_then(|k| q.conductors().get(k))
                            .is_some_and(|k| k.cable == lead)
                    })
                    .flat_map(|r| r.ends.iter())
                    .filter(|e| e.treated_by != TreatedBy::Maker)
                    .map(|e| e.treatment)
                    .collect();
                drop(q);
                assert!(
                    ends.iter().all(|t| matches!(t, EndTreatment::Bare)),
                    "{name}: {ends:?}"
                );
                assert_eq!(no_csa_count(&csv(&s2, "consumables")), 0, "{name}");
            }
            Scenario::PreAssembledOneEndOnTerminals => {
                let (mut s2, [b1, _]) = sample();
                let lead = lead_of(&mut s2, b1);
                set_all_cores(&mut s2, lead, Value::Null);
                let q = s2.query();
                let expected = q
                    .get::<WireRecordSet>(())
                    .iter()
                    .filter(|r| {
                        r.wire
                            .core
                            .and_then(|k| q.conductors().get(k))
                            .is_some_and(|k| k.cable == lead)
                    })
                    .flat_map(|r| r.ends.iter())
                    .filter(|e| !e.site && e.treated_by != TreatedBy::Maker)
                    .count() as u64;
                drop(q);
                assert_eq!(expected, 3, "{name}: three terminal ends alone");
                assert_eq!(
                    no_csa_count(&csv(&s2, "consumables")),
                    expected,
                    "{name}: terminal end alone"
                );
            }
        }
    }

    // Existing -104W1 bus-cable scenario: keeps the 0.75 count drop and hand-typed size assertions,
    // and now counts the 2 unsized core ends in consumables without guessing 0.75.
    let mut s = common::sample();
    let before_075 = fer_075(&csv(&s, "consumables"));
    let old_cable = device(&s, "-104W1");
    let ws: Vec<ew_ids::Uuid> = s
        .cable_wires(old_cable.as_uuid())
        .into_iter()
        .map(|(w, _)| w)
        .collect();
    assert_eq!(ws.len(), 2, "two wires of -104W1");
    run_cmd(&mut s, "cable.delete", json!({"cable": old_cable.to_string()}));
    let form = s.cable_form(&ws);
    assert!(!form.lead, "ordinary non-lead wires");
    let (cores, _) = s.cable_type(None, &ws, "EW-GEN-CBL-2").expect("bus cable part");
    let rows = s.assign_cores(&cores, &form.rows);
    let cmd = s
        .cable_apply(None, None, "EW-GEN-CBL-2", &rows, None, Some(false))
        .expect("applies")
        .expect("command");
    s.execute(&cmd).expect("execute");
    let cable_id = s.cable_of_wire(ws[0]).expect("new cable");
    let cable_tag = tag(&s, Id::from_uuid(cable_id));

    let cable_csv = csv(&s, "cable_overview_diagrams");
    let overview_row = cable_csv
        .lines()
        .find(|l| l.starts_with(&format!("data,{cable_tag},EW-GEN-CBL-2")))
        .unwrap_or_else(|| panic!("overview row for {cable_tag}:\n{cable_csv}"));
    assert!(
        overview_row.contains("EW-GEN-CBL-2 \u{b7} no cross-section") && overview_row.contains(",2 ×,,,"),
        "overview row must note no cross-section and empty mm²: {overview_row}"
    );
    let core_rows: Vec<&str> = cable_csv
        .lines()
        .filter(|l| l.starts_with(&format!("data,{cable_tag},,")) && !l.contains(",SHIELD,"))
        .collect();
    assert_eq!(core_rows.len(), 2, "two non-shield cores:\n{cable_csv}");
    for row in &core_rows {
        assert!(
            !row.contains(",0.75,"),
            "core row must not print wire rule's 0.75: {row}"
        );
    }
    let wire_csv = csv(&s, "wire_list");
    let wire_rows: Vec<&str> = wire_csv
        .lines()
        .filter(|l| l.starts_with(&format!("data,{cable_tag} ")))
        .collect();
    assert_eq!(wire_rows.len(), 2, "two core rows in wire list:\n{wire_csv}");
    for row in &wire_rows {
        assert!(!row.contains(",0.75,"), "wire list must not print 0.75: {row}");
        assert!(
            !row.contains("ferrule") && !row.contains("EW-GEN-FER-"),
            "no ferrule proposed: {row}"
        );
    }
    let cons_csv = csv(&s, "consumables");
    assert_eq!(
        fer_075(&cons_csv),
        before_075 - 2,
        "0.75 ferrules drop by 2:\n{cons_csv}"
    );
    assert_eq!(
        no_csa_count(&cons_csv),
        2,
        "2 unsized cabinet ends counted:\n{cons_csv}"
    );
    for rule in ["EW-POT-022", "EW-POT-006", "EW-MFG-008"] {
        let hits: Vec<String> = findings(&s, rule, "")
            .into_iter()
            .filter(|t| t.contains(&cable_tag))
            .collect();
        assert_eq!(hits, Vec::<String>::new(), "{rule} must not fire: {hits:?}");
    }
    // Check whether -104W1 stands behind > 8.5 A in the sample: EW-POT-024 agrees with required_rating.
    let over_85 = {
        let q = s.query();
        q.get::<WireRecordSet>(()).iter().any(|r| {
            r.wire.constituents.iter().any(|c| ws.contains(&c.as_uuid()))
                && [
                    &q.connections().get(r.wire.id).unwrap().a,
                    &q.connections().get(r.wire.id).unwrap().b,
                ]
                .into_iter()
                .find_map(ew_model::EndpointKey::of)
                .and_then(|e| ew_derive::potential_id_at(&q, e))
                .and_then(|p| ew_derive::required_rating(&q, p, &r.wire))
                .is_some_and(|prot| ew_derive::csa_short_of(ew_units::Dec3::ZERO, prot.current).is_some())
        })
    };
    assert_eq!(
        !pot024_on(&s, Id::from_uuid(cable_id)).is_empty(),
        over_85,
        "-104W1 EW-POT-024 vs rating"
    );

    // Hand-typed sizes stay and print.
    run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [ws[0].to_string()], "path": "overrides.csa", "value": "0.5"}),
    );
    let cond1 = {
        let q = s.query();
        match q.connections().get(Id::from_uuid(ws[1])).unwrap().kind {
            ConnectionKind::Core(c) => c,
            _ => panic!("expected core"),
        }
    };
    run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "conductor", "targets": [cond1.to_string()], "path": "csa", "value": "1"}),
    );
    let wire_csv2 = csv(&s, "wire_list");
    let wire_rows2: Vec<&str> = wire_csv2
        .lines()
        .filter(|l| l.starts_with(&format!("data,{cable_tag} ")))
        .collect();
    assert!(
        wire_rows2
            .iter()
            .any(|r| r.contains(",0.5,") && r.contains("ferrule 0.5")),
        "{wire_rows2:?}"
    );
    assert!(
        wire_rows2
            .iter()
            .any(|r| r.contains(",1,") && r.contains("ferrule 1")),
        "{wire_rows2:?}"
    );
    let cable_csv2 = csv(&s, "cable_overview_diagrams");
    let overview_row2 = cable_csv2
        .lines()
        .find(|l| l.starts_with(&format!("data,{cable_tag},EW-GEN-CBL-2")))
        .expect("overview row after typing sizes");
    assert!(!overview_row2.contains("no cross-section"), "{overview_row2}");
}
