// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where field devices stand (doc 11 §3.4 rule 14, doc 12 §2.7): an actuator and the sensors on it stand on the
//! machine whatever their location, so no layout asks a place for them, their tubes and wires are made on site and a
//! terminal turns its field side to them; a sensor takes its structure from its actuator, a new actuator its location
//! from those drawn. On the sample with parts of one's own made from the starter's.

use std::collections::BTreeSet;

use ew_api::Session;
use ew_api::commands::{DriveValve, SpeedParam};
use ew_api::output::{NavKind, RowExport, row_export};
use ew_derive::layout::{Elsewhere, fitted_elsewhere};
use ew_derive::{Q, StructureOf, TubePlace};
use ew_ids::Id;
use ew_schema::{
    Device, LayoutSpace, Part, Record, SensorPosition, Slot, StructureAssignment, StructureNode,
};
use serde_json::{Value, json};

use crate::common::{self, run_cmd};
use crate::drive_cylinder::{drive, own_part, own_part_with};
use crate::regulator::{cell, like, ports_named};

/// The spare valve of the sample's terminal these tests drive a column from, and the sample's wired sensor on its
/// cylinder.
const SPARE: &str = "-201K1-Q3";
const CYLINDER: &str = "-201M1";
const WIRED: &str = "-201B1";

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("{tag}: {e:?}")),
    )
}

/// The location `code` (`+CAB`).
fn location(s: &Session, code: &str) -> Id<StructureNode> {
    let found = s.layout_locations().into_iter().find(|(_, c)| c == code);
    Id::from_uuid(found.unwrap_or_else(|| panic!("{code}")).0)
}

/// The location a device's tag prints (`+FLD`).
fn stands(q: &Q, d: Id<Device>) -> String {
    (q.get::<StructureOf>(d).node(ew_rds::Aspect::Location))
        .map_or_else(String::new, |n| ew_derive::layout::location_text(q, n))
}

fn set(s: &mut Session, targets: &[Id<Device>], path: &str, value: Value) -> Result<(), String> {
    let targets: Vec<String> = targets.iter().map(ToString::to_string).collect();
    s.execute(&ew_api::AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": "device", "targets": targets, "path": path, "value": value}),
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// `devices` given the location `code`.
pub(crate) fn move_to(s: &mut Session, devices: &[Id<Device>], code: &str) {
    let node = location(s, code).to_string();
    set(s, devices, "structure.location", json!(node)).unwrap_or_else(|e| panic!("{code}: {e}"));
}

/// The findings of `rule` in the release run, each with the devices it names and its sentence.
fn findings(s: &Session, rule: &str) -> Vec<(BTreeSet<Id<Device>>, String)> {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == rule)
        .map(|f| {
            let devices = (f.targets.iter())
                .map(|t| Id::from_uuid(t.id.as_uuid()))
                .collect();
            (devices, f.message().to_string())
        })
        .collect()
}

/// The devices of `wanted` that EW-LAY-001 asks a place for.
fn asked(s: &Session, wanted: &[Id<Device>]) -> Vec<String> {
    findings(s, "EW-LAY-001")
        .into_iter()
        .filter(|(d, _)| wanted.iter().any(|w| d.contains(w)))
        .map(|(_, m)| m)
        .collect()
}

/// A column with flow controls and both sensors driven from the spare valve, all parts one's own, in `at` (absent:
/// where a new actuator stands): the cylinder, its flow controls and its sensors.
struct Column {
    cylinder: Id<Device>,
    flow_controls: Vec<Id<Device>>,
    sensors: Vec<Id<Device>>,
}

impl Column {
    fn devices(&self) -> Vec<Id<Device>> {
        let mut all = vec![self.cylinder];
        all.extend(&self.flow_controls);
        all.extend(&self.sensors);
        all
    }
}

fn column(s: &mut Session, at: Option<&str>) -> Column {
    let flow_control = own_part(s, "EW-GEN-FCV-1", "OWN-FCV-1", 1);
    let cylinder = own_part(s, "EW-GEN-CYL-1", "OWN-CYL-1", 0);
    let sensor = own_part(s, "EW-GEN-CYS-1", "OWN-CYS-1", 2);
    let cmd = DriveValve {
        speed: SpeedParam::FlowControls,
        speed_part: Some(flow_control),
        sensors: vec![SensorPosition::Retracted, SensorPosition::Extended],
        sensor_part: Some(sensor),
        location: at.map(|l| location(s, l)),
        ..drive(device(s, SPARE), Some(cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    let r = s.execute(&any).unwrap_or_else(|e| panic!("{e}"));
    let q = s.query();
    let cylinder: Id<Device> = Id::from_uuid(common::made(&r));
    let made_of = |part: Id<Part>| {
        (q.devices().iter())
            .filter(|(_, d)| d.own_part().is_some_and(|u| u.part.copy == part))
            .map(|(id, _)| id)
            .collect()
    };
    Column {
        cylinder,
        flow_controls: made_of(flow_control),
        sensors: ew_derive::sensors_of(&q, cylinder)
            .into_iter()
            .map(|m| m.sensor)
            .collect(),
    }
}

/// The lines of the list `kind`.
fn lines(s: &Session, kind: &str) -> Vec<String> {
    let out = row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None)
        .unwrap_or_else(|e| panic!("{kind}: {e}"));
    out.csv.lines().map(str::to_owned).collect()
}

/// The tubes at `device`: each whether it is made on site and where its ends stand when it changes location.
fn tubes_at(q: &Q, device: Id<Device>) -> Vec<(bool, Option<[TubePlace; 2]>)> {
    q.get::<ew_derive::TubeRows>(())
        .iter()
        .filter(|t| [t.from.device, t.to.device].contains(&Some(device)))
        .map(|t| (t.site, t.location_change(q)))
        .collect()
}

/// Rule 14: a column driven in the cabinet's own location stands on the machine: the layout asks no place for its
/// cylinder, its flow controls and its sensors, there and in +FLD alike, the tubes at its cylinder are made on site and
/// the tube list says that they go to the machine.
#[test]
fn a_column_in_the_cabinets_location_stands_on_the_machine() {
    for at in ["+CAB", "+FLD"] {
        let mut s = common::sample();
        let c = column(&mut s, Some(at));
        let q = s.query();
        for d in c.devices() {
            assert_eq!(stands(&q, d), at, "{}", ew_derive::short_tag(&q, d));
        }
        drop(q);
        assert_eq!(asked(&s, &c.devices()), Vec::<String>::new(), "{at}");
        let q = s.query();
        let tubes = tubes_at(&q, c.cylinder);
        assert_eq!(tubes.len(), 2, "{at}");
        assert!(tubes.iter().all(|(site, _)| *site), "{at}: {tubes:?}");
        let elsewhere = fitted_elsewhere(&q, c.cylinder);
        let change: Vec<_> = tubes.into_iter().map(|(_, c)| c).collect();
        // EW-FL-014 names the tubes that the list does.
        let crossings = (s
            .check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
            .findings
            .iter())
        .filter(|f| f.rule == "EW-FL-014" && f.message().to_string().contains("the machine"))
        .count();
        assert_eq!(crossings, change.iter().flatten().count(), "{at}");
        if at == "+CAB" {
            assert_eq!(elsewhere, Some(Elsewhere::OnMachine));
            let cab = || TubePlace::In("+CAB".into());
            for ends in change {
                let ends = ends.expect("a tube to the machine changes location");
                assert!(
                    ends.contains(&cab()) && ends.contains(&TubePlace::OnMachine),
                    "{ends:?}"
                );
            }
            drop(q);
            assert!(
                lines(&s, "tube_list")
                    .iter()
                    .any(|l| l.contains("+CAB → on the machine"))
            );
        } else {
            assert!(matches!(elsewhere, Some(Elsewhere::In(_))), "{elsewhere:?}");
            // No cabinet is laid out in +FLD: the flow controls and the cylinder there stand in one place.
            assert_eq!(change, [None, None]);
        }
    }
}

/// Doc 13 §9.3: what is made on site does not change when a cylinder is given the cabinet's location: the cut lists
/// leave out the same tubes and wires, those to its sensors with them.
#[test]
fn a_cylinder_moved_to_the_cabinet_s_location_leaves_the_cut_lists_as_they_are() {
    let mut s = common::sample();
    let cuts = |s: &Session| {
        let q = s.query();
        let mut site: Vec<String> = (q.get::<ew_derive::WireRecordSet>(()).iter())
            .filter(|r| r.flags.field)
            .map(|r| format!("{:?}", r.wire.constituents))
            .collect();
        site.extend(
            (q.get::<ew_derive::TubeRows>(()).iter())
                .filter(|t| t.site)
                .map(|t| format!("{:?}", t.constituents)),
        );
        drop(q);
        (site, lines(s, "cut_list").len(), lines(s, "tube_cut_list").len())
    };
    let before = cuts(&s);
    assert!(
        !before.0.is_empty(),
        "the sample has wires and tubes made on site"
    );
    let cylinder = device(&s, CYLINDER);
    move_to(&mut s, &[cylinder], "+CAB");
    assert_eq!(stands(&s.query(), cylinder), "+CAB");
    assert_eq!(cuts(&s), before);
}

/// A field box laid out under +FLD itself, the location of the devices around it.
fn field_box(s: &mut Session) {
    let field = location(s, "+FLD");
    let part = (s.layout_part_offers("enclosure").into_iter())
        .find(|o| o.number == "EW-GEN-ENC-1" && o.copies.is_empty())
        .expect("the project's enclosure part")
        .part;
    run_cmd(
        s,
        "layout.enclosure.create_from_part",
        json!({"location": field.to_string(), "part": part.to_string()}),
    );
}

/// Doc 12 §2.7: a cabinet laid out under the cylinder's own location (a field box) holds neither the cylinder nor its
/// sensors, so nothing asks a place for them there.
#[test]
fn a_box_laid_out_in_the_cylinder_s_location_does_not_hold_it() {
    let mut s = common::sample();
    field_box(&mut s);
    let c = column(&mut s, Some("+FLD"));
    assert_eq!(asked(&s, &c.devices()), Vec::<String>::new());
    let wired = [device(&s, CYLINDER), device(&s, WIRED)];
    assert_eq!(asked(&s, &wired), Vec::<String>::new());
    let q = s.query();
    assert!(tubes_at(&q, c.cylinder).iter().all(|(site, _)| *site));
}

/// Doc 12 §2.7, the exception: an actuator whose own part mounts in a cabinet stands where its location says: the
/// cabinet's layout asks a place for it and its tubes there are the shop's.
#[test]
fn an_actuator_whose_part_mounts_in_a_cabinet_counts_as_any_device() {
    let mut s = common::sample();
    let mounts = own_part_with(&mut s, "EW-GEN-CYL-1", "OWN-CYL-9", 9, |p| {
        p["mech"]["mount_kind"] = json!("screw");
    });
    let any = s
        .drive_command(DriveValve {
            location: Some(location(&s, "+CAB")),
            ..drive(device(&s, SPARE), Some(mounts))
        })
        .expect("composed");
    let r = s.execute(&any).unwrap_or_else(|e| panic!("{e}"));
    let cylinder: Id<Device> = Id::from_uuid(common::made(&r));
    assert_eq!(asked(&s, &[cylinder]).len(), 1);
    let q = s.query();
    assert_eq!(fitted_elsewhere(&q, cylinder), None);
    let tubes = tubes_at(&q, cylinder);
    assert!(
        !tubes.is_empty() && tubes.iter().all(|(site, change)| !site && change.is_none()),
        "{tubes:?}"
    );
}

/// The other half of the exception: an actuator a person placed in a layout stands there, and its sensors with it.
#[test]
fn an_actuator_placed_in_a_layout_stands_in_its_cabinet() {
    let (project, mut records, lib) = common::sample_records();
    let probe = common::sample();
    let (cylinder, wired) = (device(&probe, CYLINDER), device(&probe, WIRED));
    let cab = location(&probe, "+CAB");
    // The placement of the door lamp -102E1 is the cylinder's.
    let lamp = device(&probe, "-102E1");
    for r in &mut records {
        match r {
            Record::Placement(p) if p.device == lamp => p.device = cylinder,
            Record::Device(d) if d.id == cylinder => d.structure.location = Some(Slot::Node(cab)),
            _ => {}
        }
    }
    let s = common::session_of(project, records, lib);
    let q = s.query();
    assert!(
        q.idx().placements_of_device(cylinder).next().is_some(),
        "the cylinder is placed"
    );
    assert_eq!(fitted_elsewhere(&q, cylinder), None);
    assert_eq!(fitted_elsewhere(&q, wired), None);
    let tubes = tubes_at(&q, cylinder);
    assert!(
        !tubes.is_empty() && tubes.iter().all(|(site, _)| !site),
        "{tubes:?}"
    );
}

/// A project without a layout has no cabinet to stand outside of: its tubes to a cylinder are not made on site and no
/// tube changes location at a cylinder of the valve's own location.
#[test]
fn a_project_without_a_layout_has_nothing_on_site_at_a_cylinder() {
    let mut s = without_a_layout();
    let cylinder = device(&s, CYLINDER);
    move_to(&mut s, &[cylinder], "+CAB");
    let q = s.query();
    let tubes = tubes_at(&q, cylinder);
    assert!(
        !tubes.is_empty() && tubes.iter().all(|(site, change)| !site && change.is_none()),
        "{tubes:?}"
    );
}

/// Rule 14: a sensor stands where its actuator stands: a changed location is printed by both, the sensor alone refuses
/// one in words, and in a selection with its actuator it follows; a location an older project stored on the sensor is
/// not read.
#[test]
fn a_mounted_sensor_takes_its_actuator_s_location() {
    let mut s = common::sample();
    let c = column(&mut s, Some("+FLD"));
    move_to(&mut s, &[c.cylinder], "+CAB");
    for b in &c.sensors {
        assert_eq!(stands(&s.query(), *b), "+CAB");
    }
    let node = location(&s, "+FLD").to_string();
    let b = c.sensors[0];
    let refused = set(&mut s, &[b], "structure.location", json!(node)).expect_err("refused");
    let (sensor, cylinder) = (
        ew_derive::short_tag(&s.query(), b),
        ew_derive::short_tag(&s.query(), c.cylinder),
    );
    assert!(
        refused.ends_with(&format!(
            "{sensor} is mounted on {cylinder} and takes its location from it: change it on {cylinder}"
        )),
        "{refused}"
    );
    move_to(&mut s, &[c.cylinder, b], "+FLD");
    let q = s.query();
    assert_eq!(
        (stands(&q, c.cylinder), stands(&q, b)),
        ("+FLD".into(), "+FLD".into())
    );
    assert!(
        q.devices()
            .get(b)
            .expect("the sensor")
            .structure
            .location
            .is_none(),
        "nothing stored on the sensor"
    );
    drop(q);

    let probe = common::sample();
    let (project, mut records, lib) = common::sample_records();
    let (wired, cab) = (device(&probe, WIRED), location(&probe, "+CAB"));
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == wired
        {
            d.structure.location = Some(Slot::Node(cab));
        }
    }
    let older = common::session_of(project, records, lib);
    let q = older.query();
    assert_eq!(stands(&q, wired), stands(&q, device(&older, CYLINDER)));
}

/// Rule 14: a sensor that loses its actuator, or is copied without it, keeps the location it stood in.
#[test]
fn a_sensor_without_its_actuator_keeps_the_location_it_stood_in() {
    let mut s = common::sample();
    let c = column(&mut s, Some("+FLD"));
    let mark = {
        let q = s.query();
        (q.idx().functions_of_device(c.sensors[1]))
            .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
            .next()
            .expect("its mark")
    };
    let fragment = ew_api::window::parse_fragment(&s.copy_fragment(&[mark.as_uuid()]).expect("copied").text)
        .expect("the copy reads")
        .params;
    run_cmd(&mut s, "page.create", json!({"kind": "fluid", "number": 202}));
    let page = s.page_tables("202").expect("page 202").page;
    let before: BTreeSet<Id<Device>> = s.query().devices().ids().collect();
    run_cmd(
        &mut s,
        "edit.paste",
        json!({"page": page.to_string(), "at": fragment["anchor"], "fragment": fragment}),
    );
    let q = s.query();
    let copies: Vec<Id<Device>> = q.devices().ids().filter(|d| !before.contains(d)).collect();
    assert_eq!(copies.len(), 1);
    assert_eq!(
        (ew_derive::mount_of(&q, copies[0]), stands(&q, copies[0])),
        (None, "+FLD".to_owned())
    );
    drop(q);

    run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "device", "id": c.cylinder.to_string()}]}),
    );
    let q = s.query();
    for b in c.sensors.iter().filter(|b| q.devices().contains(**b)) {
        assert_eq!(
            (ew_derive::mount_of(&q, *b), stands(&q, *b)),
            (None, "+FLD".to_owned())
        );
    }
    assert!(
        c.sensors.iter().any(|b| q.devices().contains(*b)),
        "a sensor stays"
    );
}

/// Rule 14: where a new actuator stands. The locations of the actuators drawn on its page go first, then those of the
/// project's; without one, the location beside the cabinet's that most devices stand in; without a layout, the page's.
#[test]
fn a_new_actuator_takes_the_location_of_those_already_drawn() {
    let mut s = common::sample();
    run_cmd(&mut s, "page.create", json!({"kind": "fluid", "number": 202}));
    let page = Id::from_uuid(s.page_tables("202").expect("page 202").page);
    let (cab, field) = (location(&s, "+CAB"), location(&s, "+FLD"));
    let of = |s: &Session| ew_derive::field_location(&s.query(), page, None);
    assert_eq!(of(&s), Some(field), "the project's cylinders stand in +FLD");
    // Placed by hand it takes that location, not the page's.
    let part = own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-1", 0);
    let first = place_cylinder(&mut s, part, page, 0);
    assert_eq!(stands(&s.query(), first), "+FLD");
    move_to(&mut s, &[first], "+CAB");
    assert_eq!(of(&s), Some(cab), "this page's cylinder stands in +CAB");
    let second = place_cylinder(&mut s, part, page, 1);
    assert_eq!(stands(&s.query(), second), "+CAB");
    // Inside a structure box that assigns a location the box decides, as for any device.
    run_cmd(
        &mut s,
        "box.structure",
        json!({"page": page.to_string(), "outline": [[180_000_000, 20_000_000], [290_000_000, 20_000_000], [290_000_000, 120_000_000], [180_000_000, 120_000_000]],
            "style": "dotted", "assigns": {"location": field.to_string()}}),
    );
    let boxed = place_cylinder(&mut s, part, page, 2);
    assert_eq!(stands(&s.query(), boxed), "+FLD");
    assert!(
        s.query()
            .devices()
            .get(boxed)
            .expect("the cylinder")
            .structure
            .location
            .is_none()
    );
    // Without an actuator the layout tells: +CAB is laid out, +FLD holds the motors.
    delete_actuators(&mut s);
    let on_201 = |s: &Session| {
        let page = Id::from_uuid(s.page_tables("201").expect("page 201").page);
        ew_derive::field_location(&s.query(), page, None)
    };
    assert_eq!(on_201(&s), Some(field), "the page's own +CAB is laid out");
    assert_eq!(of(&s), None, "a page without a location tells nothing");
    let mut bare = without_a_layout();
    delete_actuators(&mut bare);
    assert_eq!(on_201(&bare), Some(cab), "the page's");
}

/// Every actuator of the project deleted.
fn delete_actuators(s: &mut Session) {
    let actuators: Vec<Value> = {
        let q = s.query();
        (q.devices().ids())
            .filter(|d| ew_derive::is_actuator(&q, *d))
            .map(|d| json!({"kind": "device", "id": d.to_string()}))
            .collect()
    };
    run_cmd(s, "edit.delete", json!({"targets": actuators}));
}

/// The sample without its layout.
pub(crate) fn without_a_layout() -> Session {
    let (project, mut records, lib) = common::sample_records();
    records.retain(|r| {
        (r.kind()).is_none_or(|k| ew_schema::Kind::file_rule(k) != ew_schema::FileRule::LayoutFile)
            && !matches!(r, Record::PageItem(i) if format!("{:?}", i.kind).starts_with("SurfaceView"))
            && !matches!(r, Record::ReportBlock(b) if b.layout_page.is_some())
    });
    common::session_of(project, records, lib)
}

/// A cylinder made from `part` placed by hand on `page`, the `n`th; the device.
fn place_cylinder(s: &mut Session, part: Id<Part>, page: Id<ew_schema::Page>, n: i64) -> Id<Device> {
    let key = "ew.iso.cylinder-double-acting@qet10";
    let copies =
        (s.starter_embed_part(part.as_uuid(), key).expect("closure")).map_or_else(Vec::new, |e| e.copies);
    let symbol = s.starter_symbol_copy(key).expect("the cylinder's symbol");
    let at = s
        .slot_box(page.as_uuid(), (74_083_333 + n * 60_000_000, 58_208_333), 1)
        .expect("a point")
        .0;
    let before: BTreeSet<Id<Device>> = s.query().devices().ids().collect();
    run_cmd(
        s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [at.0, at.1],
            "target": {"from_part": {"part": part.to_string(), "template": 0, "letter": "M"}}, "copies": copies}),
    );
    let q = s.query();
    q.devices()
        .ids()
        .find(|d| !before.contains(d))
        .expect("the cylinder")
}

/// ADR-0009 amendment 11: a sensor is not mounted on an actuator that takes its structure from the sensor.
#[test]
fn a_mount_that_goes_round_is_refused_in_words() {
    let probe = common::sample();
    let (project, mut records, lib) = common::sample_records();
    let (cylinder, wired) = (device(&probe, CYLINDER), device(&probe, WIRED));
    records.retain(|r| !matches!(r, Record::DeviceLink(l) if l.from == wired));
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == cylinder
        {
            d.parent = Some(wired);
        }
    }
    let mut s = common::session_of(project, records, lib);
    let refused = s
        .execute(&ew_api::AnyCommand {
            name: "device.link".into(),
            params: json!({"from": wired.to_string(), "to": cylinder.to_string(), "kind": "senses", "at": "retracted"}),
        })
        .expect_err("refused")
        .to_string();
    assert!(
        refused.ends_with(&format!(
            "{WIRED} cannot be mounted on {CYLINDER}: {CYLINDER} takes its structure from {WIRED}"
        )),
        "{refused}"
    );
}

/// Runs the fix of the one finding of `rule`; its command.
pub(crate) fn fix(s: &mut Session, rule: &str) -> String {
    let report = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let fixes: Vec<_> = (report.findings.iter())
        .filter(|f| f.rule == rule)
        .map(|f| f.fix.clone().expect("a fix"))
        .collect();
    let [fix] = &fixes[..] else {
        panic!("one finding of {rule}: {fixes:?}")
    };
    run_cmd(s, &fix.command, fix.params.clone());
    fix.command.clone()
}

/// EW-TERM-007 (doc 08 §6.3): the sample has none; a device wired on the cabinet's side of its terminals and then given
/// its location in the field is found once for the strip, its terminals in strip order, and the fix clears it: the
/// strip's Field side where every wire to the field lies so, Swap sides on the terminals where another one lies right.
#[test]
fn a_terminal_turned_the_wrong_way_is_found_and_fixed() {
    const RULE: &str = "EW-TERM-007";
    let said = |s: &Session| -> Vec<String> { findings(s, RULE).into_iter().map(|(_, m)| m).collect() };
    let mut s = common::sample();
    assert_eq!(said(&s), Vec::<String>::new());
    let moved = [device(&s, "-102Q1"), device(&s, "-102E1")];
    move_to(&mut s, &moved, "+FLD");
    assert_eq!(
        said(&s),
        [
            "-X1021:6 and :7 are turned the wrong way: their wires to +FLD-102Q1 and +FLD-102E1 lie on the cabinet's side"
        ]
    );
    assert_eq!(fix(&mut s, RULE), "fields.set");
    assert_eq!(said(&s), Vec::<String>::new());

    // One of a strip's terminals to the field turned by hand: turned back.
    let mut s = common::sample();
    let turned = device(&s, "-X1041:3");
    run_cmd(
        &mut s,
        "terminal.swap_sides",
        json!({"terminals": [turned.to_string()]}),
    );
    assert_eq!(
        said(&s),
        [format!(
            "-X1041:3 is turned the wrong way: its wire to +FLD{WIRED} lies on the cabinet's side"
        )]
    );
    // The sensor on its cylinder in the cabinet's own location: its wire goes to the machine all the same.
    let cylinder = device(&s, CYLINDER);
    move_to(&mut s, &[cylinder], "+CAB");
    assert_eq!(said(&s).len(), 1);
    assert_eq!(fix(&mut s, RULE), "terminal.swap_sides");
    assert_eq!(said(&s), Vec::<String>::new());
}

/// EW-LAY-001's words: a device whose part does not say how it mounts may stand outside the cabinet, so its sentence
/// says what to do then; one whose part goes on a rail is asked for its place there.
#[test]
fn an_unplaced_device_without_a_mount_kind_is_told_of_its_location() {
    let mut s = common::sample();
    let switch = device(&s, "-104B1");
    move_to(&mut s, &[switch], "+CAB");
    let [said] = &asked(&s, &[switch])[..] else {
        panic!("one finding")
    };
    assert!(
        said.ends_with(
            "is not placed in the layout of +CAB: place it there; where it stands outside the cabinet, give it the \
             location it stands in, or give the cabinet a location of its own, best below +CAB"
        ),
        "{said}"
    );
    let breaker = device(&s, "-102F1");
    let placement = common::placement_of(&s, "-102F1");
    run_cmd(
        &mut s,
        "layout.remove",
        json!({"placement": placement.to_string()}),
    );
    let [said] = &asked(&s, &[breaker])[..] else {
        panic!("one finding")
    };
    assert!(
        said.ends_with("place it on a rail or on the mounting plate"),
        "{said}"
    );
}

/// What the papers and the checks say of a cylinder in the cabinet's own location: its label, the package's Contents
/// and EW-FL-014 put it on the machine, not in +CAB.
#[test]
fn the_papers_say_that_a_cylinder_stands_on_the_machine() {
    let mut s = common::sample();
    let c = column(&mut s, Some("+CAB"));
    let tag = ew_derive::short_tag(&s.query(), c.cylinder);
    let labels = lines(&s, "labels");
    assert!(
        labels
            .iter()
            .any(|l| l.contains(&format!("{tag} · on the machine, not fitted in the cabinet"))),
        "{labels:#?}"
    );
    let (_, entries) = crate::package::package(&s, &crate::package::ask());
    let contents = &crate::package::entry(&entries, |n| n == "Contents.txt").data;
    let contents = String::from_utf8(contents.clone()).expect("UTF-8");
    let on = contents
        .split("on the machine (")
        .nth(1)
        .and_then(|t| t.split(')').next());
    assert!(
        on.is_some_and(|tags| tags.split(", ").any(|t| t == tag)),
        "{contents}"
    );
    let crossing: Vec<String> = s
        .check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-FL-014")
        .map(|f| f.message().to_string())
        .collect();
    assert!(
        crossing
            .iter()
            .any(|m| m.contains("+CAB") && m.contains("the machine")),
        "{crossing:#?}"
    );
}

/// Rule 14 in Properties: a mounted sensor's structure rows show its cylinder's values and take none; the cylinder's
/// own are edited.
#[test]
fn a_mounted_sensor_s_structure_rows_are_read_only() {
    use ew_api::output::RowAction;
    let mut s = common::sample();
    let c = column(&mut s, Some("+FLD"));
    let row = |d: Id<Device>| {
        let sheet = s.property_sheet(&[d.as_uuid()]);
        (sheet.sections.iter().flat_map(|x| &x.rows))
            .find(|r| r.key == "device/derived.structure.location")
            .cloned()
            .expect("the Location row")
    };
    let (own, taken) = (row(c.cylinder), row(c.sensors[0]));
    assert!(own.actions.contains(&RowAction::Edit), "{own:?}");
    assert!(taken.actions.is_empty(), "{taken:?}");
    assert_eq!(taken.value, own.value);
}

/// The sample saved with its `senses` links closed by hand, then opened: `close` gets -201M1, -201B1 and the link of
/// its mount, and changes a line of the devices' files or adds one after it.
fn opened_with(
    tmp: &ew_testdir::Tmp,
    close: impl Fn(&[Id<Device>; 2], &str, &str) -> Option<String>,
) -> Session {
    let dir = tmp.sample("round.ew");
    let clean = common::sample();
    let ids = [device(&clean, CYLINDER), device(&clean, WIRED)];
    let link = ew_derive::mount_of(&clean.query(), ids[1])
        .expect("a mount")
        .link
        .to_string();
    let mut closed = 0;
    for file in std::fs::read_dir(dir.join("devices")).expect("the devices") {
        let file = file.expect("a file").path();
        let text = std::fs::read_to_string(&file).expect("its text");
        let mut out = String::new();
        for line in text.lines() {
            let new = close(&ids, &link, line);
            closed += usize::from(new.is_some());
            out.push_str(new.as_deref().unwrap_or(line));
            out.push('\n');
        }
        std::fs::write(&file, out).expect("written");
    }
    assert_eq!(closed, 1, "one line closes the round");
    let mut store = ew_api::StoreOptions::new("0.0.0-test");
    store.state_dir = Some(tmp.0.join("state"));
    let (s, _) = Session::open(
        &dir,
        store,
        ew_api::SessionOptions::default(),
        ew_api::Recovery::Keep,
    )
    .expect("a file with a round of mounts opens");
    s
}

/// The check, a list and the printed pages of `s` end.
fn whole_project_reads(s: &Session) {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    lines(s, "tube_list");
    s.export_pdf(&ew_api::output::ExportOptions::default())
        .expect("printed");
}

/// The check names the round once, and its fix takes it away.
fn round_is_named_and_mended(mut s: Session, says: &str) {
    let run = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let named: Vec<_> = run.findings.iter().filter(|f| f.rule == "EW-FL-024").collect();
    let [f] = named.as_slice() else {
        panic!("one finding, not {}", named.len());
    };
    assert_eq!(f.message().to_string(), says);
    let fix = f.fix.clone().expect("a fix");
    run_cmd(&mut s, &fix.command, fix.params);
    assert_eq!(findings(&s, "EW-FL-024"), Vec::new());
}

/// ADR-0009 amendment 11: a file whose sensor is mounted on itself opens, and everything that reads it ends.
#[test]
fn a_file_with_a_sensor_mounted_on_itself_opens_and_the_check_names_the_mount() {
    let tmp = ew_testdir::Tmp::new("ew-api-mount-itself");
    let s = opened_with(&tmp, |[cylinder, sensor], link, line| {
        line.contains(&format!("\"id\":\"{link}\""))
            .then(|| line.replace(&cylinder.to_string(), &sensor.to_string()))
    });
    whole_project_reads(&s);
    let sensor = device(&s, WIRED);
    assert_eq!(ew_derive::mount_of(&s.query(), sensor), None);
    round_is_named_and_mended(
        s,
        "-201B1 is mounted on itself, so the mount counts for nothing: remove it",
    );
}

/// The same for a round of two: the cylinder mounted on its own sensor. The mount that closes the round counts for
/// nothing, the sensor's own stays.
#[test]
fn a_file_with_a_cylinder_mounted_on_its_sensor_opens_and_the_check_names_the_mount() {
    let tmp = ew_testdir::Tmp::new("ew-api-mount-round");
    let s = opened_with(&tmp, |[cylinder, sensor], _, line| {
        line.contains(&format!("\"$k\":\"device\",\"id\":\"{cylinder}\""))
            .then(|| {
                let link = json!({"$k": "device_link", "id": "019b76da-ffff-7000-8000-000000000001",
                "from": cylinder.to_string(), "to": sensor.to_string(), "kind": "senses", "at": "retracted"});
                format!("{line}\n{link}")
            })
    });
    whole_project_reads(&s);
    let [cylinder, sensor] = [CYLINDER, WIRED].map(|t| device(&s, t));
    let q = s.query();
    assert_eq!(
        ew_derive::mount_of(&q, sensor).map(|m| m.actuator),
        Some(cylinder)
    );
    assert_eq!(ew_derive::mount_of(&q, cylinder), None);
    assert_eq!(stands(&q, sensor), "+FLD");
    drop(q);
    round_is_named_and_mended(
        s,
        "-201M1 is mounted on -201B1, which takes its place from -201M1, so the mount counts for nothing: remove it",
    );
}

/// The same for a round through a parent: the cylinder is a child of the sensor on it.
#[test]
fn a_file_with_a_cylinder_under_its_own_sensor_opens_and_the_check_names_the_mount() {
    let tmp = ew_testdir::Tmp::new("ew-api-mount-parent");
    let s = opened_with(&tmp, |[cylinder, sensor], _, line| {
        let id = format!("\"$k\":\"device\",\"id\":\"{cylinder}\",");
        line.contains(&id)
            .then(|| line.replace(&id, &format!("{id}\"parent\":\"{sensor}\",")))
    });
    whole_project_reads(&s);
    round_is_named_and_mended(
        s,
        "-201B1 is mounted on -201M1, which takes its place from -201B1, so the mount counts for nothing: remove it",
    );
}

/// A field box laid out under the machine's own location is asked a place for the motor beside it and a gland for the
/// motor's cable, and both sentences say what clears them: a location of the box's own. Following them does (doc 12
/// §2.7).
#[test]
fn a_box_among_the_field_s_motors_is_told_to_take_a_location_of_its_own() {
    let mut s = common::sample();
    field_box(&mut s);
    let (motor, cable) = (device(&s, "-103M1"), device(&s, "-103W1"));
    let said = |s: &Session| {
        let glands = (findings(s, "EW-LAY-018").into_iter())
            .filter(|(d, _)| d.contains(&cable))
            .map(|(_, m)| m);
        (asked(s, &[motor]).into_iter().chain(glands)).collect::<Vec<_>>()
    };
    let before = said(&s);
    assert_eq!(before.len(), 2, "{before:?}");
    for m in &before {
        assert!(
            m.ends_with("give the cabinet a location of its own, best below +FLD"),
            "{m}"
        );
    }
    let field = location(&s, "+FLD");
    let made = run_cmd(
        &mut s,
        "structure.create_node",
        json!({"aspect": "location", "code": "BOX", "parent": field.to_string()}),
    );
    let own: Id<StructureNode> = Id::from_uuid(common::made(&made));
    let space = (s.query().table::<LayoutSpace>().iter())
        .find(|(_, l)| l.location == field)
        .map(|(id, _)| id)
        .expect("the box's layout");
    run_cmd(
        &mut s,
        "layout.space.move",
        json!({"space": space.to_string(), "location": own.to_string()}),
    );
    assert_eq!(said(&s), Vec::<String>::new());
    assert_eq!(stands(&s.query(), motor), "+FLD");
}

/// Rule 14: a mounted sensor stores no structure of its own. One a project of an older version holds goes when the
/// project opens, before any session shows it, so it keeps no location from being deleted.
#[test]
fn an_older_project_s_mounted_sensor_loses_its_stored_location_on_open() {
    let (project, mut records, lib) = common::sample_records();
    let probe = common::sample();
    let (sensor, field) = (device(&probe, WIRED), location(&probe, "+FLD"));
    let old: Id<StructureNode> = "019b76da-ffff-7000-8000-000000000001".parse().expect("an ID");
    let mut node = (records.iter())
        .find_map(|r| match r {
            Record::StructureNode(n) if n.id == field => Some(n.clone()),
            _ => None,
        })
        .expect("+FLD");
    node.id = old;
    node.code = "OLD".parse().expect("a code");
    records.push(Record::StructureNode(node));
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == sensor
        {
            d.structure.location = Some(Slot::Node(old));
        }
    }
    let mut s = common::session_of(project, records, lib);
    assert!(own_slots(&s, sensor).is_empty());
    assert_eq!(stands(&s.query(), sensor), "+FLD");
    let again = ew_commands::normalise::steps_on_open(s.world().model.clone(), &|_, _| None, &|_| None).1;
    assert_eq!(again, Vec::new(), "a second open changes nothing");
    run_cmd(
        &mut s,
        "structure.delete_node",
        json!({"node": old.to_string(), "mode": "fail_if_used"}),
    );
}

/// Rule 14: a sensor that stood on its own and takes a mount stores its own slots no longer.
#[test]
fn a_sensor_that_takes_a_mount_stores_no_location() {
    let mut s = common::sample();
    let sensor = device(&s, WIRED);
    let mount = ew_derive::mount_of(&s.query(), sensor).expect("mounted");
    run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "device_link", "id": mount.link.to_string()}]}),
    );
    assert!(
        !own_slots(&s, sensor).is_empty(),
        "it keeps the place it stood in"
    );
    run_cmd(
        &mut s,
        "device.link",
        json!({"from": sensor.to_string(), "to": mount.actuator.to_string(), "kind": "senses", "at": "retracted"}),
    );
    assert!(own_slots(&s, sensor).is_empty());
    assert_eq!(stands(&s.query(), sensor), "+FLD");
}

/// The structure `d` stores itself.
fn own_slots(s: &Session, d: Id<Device>) -> StructureAssignment {
    s.query().devices().get(d).expect("the device").structure.clone()
}

/// A cylinder of a person's own whose maker names its ports 1 and 2, driven in the cabinet's location, stands on the
/// machine as the starter's does, and has the forces and the air that the starter's has.
#[test]
fn a_cylinder_with_ports_1_and_2_stands_on_the_machine_with_its_force_and_its_air() {
    let driven = |own: bool| {
        let mut s = common::sample();
        let part = if own {
            Id::from_uuid(like(
                &mut s,
                "EW-GEN-CYL-1",
                "OWN-CYL-12",
                &[("pieces[0].pins", "1, 2")],
            ))
        } else {
            own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-AB", 0)
        };
        let cmd = DriveValve {
            location: Some(location(&s, "+CAB")),
            cycles: Some(json!("12")),
            ..drive(device(&s, SPARE), Some(part))
        };
        let any = s.drive_command(cmd).expect("composed");
        let r = s.execute(&any).unwrap_or_else(|e| panic!("{e}"));
        let q = s.query();
        let cylinder: Id<Device> = Id::from_uuid(common::made(&r));
        assert_eq!(fitted_elsewhere(&q, cylinder), Some(Elsewhere::OnMachine));
        let tubes = tubes_at(&q, cylinder);
        assert!(
            tubes.len() == 2 && tubes.iter().all(|(site, _)| *site),
            "{tubes:?}"
        );
        let tag = ew_derive::short_tag(&q, cylinder);
        drop(q);
        assert_eq!(asked(&s, &[cylinder]), Vec::<String>::new());
        let read = ["pressure", "force_adv", "force_retr", "air_cycle", "air_min"]
            .map(|c| cell(&s, NavKind::Actuators, &tag, c));
        (ports_named(&s, &tag), read)
    };
    let ((ab, starter), (own, figures)) = (driven(false), driven(true));
    assert_eq!(
        (ab, own),
        (vec!["A".into(), "B".into()], vec!["1".to_owned(), "2".to_owned()])
    );
    assert_eq!(starter[0], "6");
    assert!(
        starter.iter().all(|c| c.contains(|c: char| c.is_ascii_digit())),
        "{starter:?}"
    );
    assert_eq!(figures, starter);
}

/// Doc 13 §2.1: what is made on site is so whether the cabinet is drawn or not. The sample without its panel layout
/// leaves the same tubes and wires out of the cut lists as with it, as its locations tell; what the shop fits at the
/// ends counts every end until a cabinet says which end is its own. A lamp of +FLD has single wires to the cabinet: the
/// sample's own field devices are on cables.
#[test]
fn without_a_drawn_cabinet_the_locations_say_what_is_made_on_site() {
    let on_site = |s: &Session| {
        let q = s.query();
        let mut out: Vec<String> = (q.get::<ew_derive::WireRecordSet>(()).iter())
            .filter(|r| r.flags.field)
            .map(|r| format!("{:?}", r.wire.constituents))
            .collect();
        out.extend(
            (q.get::<ew_derive::TubeRows>(()).iter())
                .filter(|t| t.site)
                .map(|t| t.tag.clone()),
        );
        out.sort();
        out
    };
    let with_a_lamp = |mut s: Session| {
        let lamp = device(&s, "-102E1");
        move_to(&mut s, &[lamp], "+FLD");
        s
    };
    let drawn = on_site(&with_a_lamp(common::sample()));
    let s = with_a_lamp(without_a_layout());
    assert!(!drawn.is_empty());
    assert_eq!(on_site(&s), drawn);
    let says = |kind: &str, what: &str| lines(&s, kind).iter().any(|l| l.contains(what));
    assert!(says("tube_cut_list", "cut on site"));
    assert!(says("consumables", "Wires to another location"));
    let q = s.query();
    let wires = q.get::<ew_derive::WireRecordSet>(());
    assert!(
        (wires.iter().flat_map(|r| [0, 1].map(|i| (r, i))))
            .all(|(r, i)| r.ends[i].site == (r.wire.ends[i].kind == ew_derive::EndKind::External)),
        "no cabinet says whose end is whose"
    );
}

/// A location below `parent` with the code `code`, with a layout space of its own where `laid`.
pub(crate) fn nested(s: &mut Session, parent: Option<&str>, code: &str, laid: bool) -> String {
    let parent = parent.map(|p| (p.to_owned(), location(s, p).to_string()));
    let made = run_cmd(
        s,
        "structure.create_node",
        json!({"aspect": "location", "code": code, "parent": parent.as_ref().map(|p| p.1.clone())}),
    );
    if laid {
        let at = common::made(&made).to_string();
        run_cmd(s, "layout.space.create", json!({"location": at}));
    }
    format!("{}+{code}", parent.map_or_else(String::new, |p| p.0))
}

/// What the lists for the shop count of the single wires: the cut list's rows, the wires whose length the consumables
/// and so the order list sum, and the ends they give a ferrule or a lug; and the sentence at the consumables' head.
fn counted(s: &Session) -> ([usize; 3], Option<String>) {
    let consumables = lines(s, "consumables");
    let before = |l: &str, what: &str| -> Option<f64> {
        l.split_once(what)?.0.rsplit([',', '"', ' ']).next()?.parse().ok()
    };
    let wires: f64 = (consumables.iter())
        .filter_map(|l| before(l, " wires,").or_else(|| before(l, " wire,")))
        .sum();
    let ends: f64 = (consumables.iter())
        .map(|l| {
            let twins = before(l, " clamps that take two wires").or(before(l, " clamp that takes two wires"));
            before(l, " wire end").unwrap_or_default() + 2.0 * twins.unwrap_or_default()
        })
        .sum();
    let cut = lines(s, "cut_list")
        .iter()
        // A wire no part of the stock matches is named by its size and colour.
        .filter(|l| l.contains("Single-core wire") || l.starts_with("data,,0.75 mm² WH,"))
        .filter(|l| !l.contains("Order length"))
        .count();
    // The order list orders the metres the consumables sum.
    let metres = |all: &[String]| -> Vec<Option<f64>> {
        (all.iter())
            .filter(|l| l.contains("Single-core wire"))
            .map(|l| before(l, ",m,"))
            .collect()
    };
    assert_eq!(metres(&lines(s, "order_list")).len(), metres(&consumables).len());
    let head = consumables.iter().find(|l| l.contains("laid on site")).cloned();
    ([cut, wires as usize, ends as usize], head)
}

/// Doc 13 §2.1, the one rule of two locations: a location contains every location under it, so the door of a cabinet is
/// in the cabinet, unless the lower one has a layout space of its own. The cut list, the consumables with their head and
/// the order list tell one story of the two wires of a lamp, wherever it and what it is wired to stand.
#[test]
fn the_shops_lists_tell_one_story_of_two_locations() {
    let lamp = "-102E1";
    for drawn in [true, false] {
        let fresh = || {
            if drawn {
                common::sample()
            } else {
                without_a_layout()
            }
        };
        // What the lamp is wired to, by the device whose location counts.
        let far = |s: &Session| -> Vec<Id<Device>> {
            let (q, lamp) = (s.query(), device(s, lamp));
            let of = |e: &ew_derive::WireEnd| q.functions().get(e.cp.function).and_then(|f| f.device);
            let mut out: Vec<Id<Device>> = (q.get::<ew_derive::WireRecordSet>(()).iter())
                .map(|r| [of(&r.wire.ends[0]), of(&r.wire.ends[1])])
                .filter(|d| d.contains(&Some(lamp)))
                .flat_map(|d| d.into_iter().flatten())
                .filter(|d| *d != lamp)
                .map(|d| ew_derive::structure_parent(&q, d).unwrap_or(d))
                .collect();
            out.sort();
            out.dedup();
            out
        };
        // The door, and a compartment in the door: the lists of the sample, to the letter but for the lamp's new
        // place in its name; the cut list's From and To name it too, so of it the heads and the pieces count.
        let told = |s: &Session| {
            let mut heads = lines(s, "cut_list");
            heads.retain(|l| l.starts_with("heading,"));
            let bought = ["consumables", "order_list"].map(|k| {
                let of = |place: &str| format!("{place}{lamp}");
                (lines(s, k).iter())
                    .map(|l| l.replace(&of("+CAB+DOOR+LID"), &of("+CAB")))
                    .map(|l| l.replace(&of("+CAB+DOOR"), &of("+CAB")))
                    .collect::<Vec<_>>()
            });
            (heads, ew_derive::cut_rows(&s.query()), bought)
        };
        let mut s = fresh();
        let before = told(&s);
        let door = nested(&mut s, Some("+CAB"), "DOOR", false);
        let lit = device(&s, lamp);
        move_to(&mut s, &[lit], &door);
        assert_eq!(told(&s), before, "{drawn}");
        let deeper = nested(&mut s, Some(&door), "LID", false);
        move_to(&mut s, &[lit], &deeper);
        assert_eq!(told(&s), before, "{drawn}");

        // A box below another location, neither with a layout: one place too.
        let mut s = fresh();
        let machine = nested(&mut s, None, "MA", false);
        let boxed = nested(&mut s, Some(&machine), "JB1", false);
        let (l, f) = (device(&s, lamp), far(&s));
        move_to(&mut s, &f, &machine);
        move_to(&mut s, &[l], &machine);
        let (at_machine, head) = counted(&s);
        move_to(&mut s, &[l], &boxed);
        assert_eq!(counted(&s), (at_machine, head), "{drawn}");
        // Another location: laid on site, and with a cabinet drawn both ends are outside it.
        let field = nested(&mut s, None, "OTHER", false);
        move_to(&mut s, &[l], &field);
        let ([cut, wires, ends], head) = counted(&s);
        let gone = if drawn { 4 } else { 0 };
        assert_eq!(
            [cut, wires, ends],
            [at_machine[0] - 2, at_machine[1] - 2, at_machine[2] - gone],
            "{drawn}"
        );
        assert_eq!(head.expect("a head").contains("are crimped on site"), drawn);

        // A box in the cabinet's location that has a layout of its own is a cabinet beside it: laid on site, no end of
        // either cabinet counted.
        let mut s = common::sample();
        let own = nested(&mut s, Some("+CAB"), "BOX", true);
        let l = device(&s, lamp);
        move_to(&mut s, &[l], &own);
        let (sample, _) = counted(&common::sample());
        assert_eq!(counted(&s).0, [sample[0] - 2, sample[1] - 2, sample[2] - 4]);
    }
}

/// The sentences at the head of the list `kind` in the language `lang`.
fn head(s: &Session, kind: &ew_schema::ReportKind, lang: &str) -> Vec<String> {
    let q = s.query();
    let opts = ew_reports::render::RenderOptions {
        lang: Some(lang.parse().expect("a language")),
        ..Default::default()
    };
    (ew_reports::project_rows(&q, kind, None)
        .expect("the list")
        .rows
        .iter())
    .filter(|r| r.kind == ew_reports::RowKind::GroupFooter)
    .map(|r| ew_reports::render::render(&q, &r.cells[0], &opts))
    .collect()
}

/// Doc 13-workshop-lists §3.6: a cable core's end outside the cabinet is made on site as a wire's is, so a cabinet that
/// only cables leave, the sample's and one with a field box, says how many ferrules and lugs the consumables and the
/// order list do not count, at the head of both and of the cut list, in English and in Dutch.
#[test]
fn the_ferrules_of_cables_ends_outside_the_cabinet_are_left_out_and_said() {
    let mut boxed = common::sample();
    field_box(&mut boxed);
    for s in [common::sample(), boxed] {
        let ([_, _, counted], _) = counted(&s);
        let q = s.query();
        let records = q.get::<ew_derive::WireRecordSet>(());
        assert!(
            !records.iter().any(|r| r.wire.core.is_none() && r.flags.field),
            "only cables leave the cabinet"
        );
        // Every end the wire list gives a ferrule or a lug, less the ends the lists count.
        let taken = (records.iter().flat_map(|r| &r.ends))
            .filter(|e| {
                use ew_derive::EndTreatment::{Ferrule, RingLug, TwinFerrule};
                matches!(e.treatment, Ferrule { .. } | TwinFerrule { .. } | RingLug)
            })
            .count();
        let left = taken - counted;
        assert!(left > 1, "{left} ends");
        let en = format!(
            "{left} ferrules and lugs at ends of wires and cable cores outside the cabinet are crimped on site: the \
             consumables and the order list do not count them."
        );
        let nl = format!(
            "{left} adereindhulzen en kabelschoenen aan einden van draden en kabeladers buiten de kast worden ter \
             plaatse geperst: de verbruiksmaterialen en de bestellijst tellen ze niet mee."
        );
        use ew_schema::ReportKind::{Consumables, CutList, OrderList};
        for kind in [Consumables, OrderList, CutList] {
            for (lang, says) in [("en-GB", &en), ("nl-NL", &nl)] {
                let head = head(&s, &kind, lang);
                assert!(
                    head.iter().any(|h| h.contains(says.as_str())),
                    "{kind:?} {lang}: {head:#?}"
                );
            }
        }
    }
}

/// Doc 13-workshop-lists §3.6: the ends of a lamp outside the cabinet take no ferrule from the consumables and keep
/// their markers, which the label files print for every end, and the head of the consumables and of the order list says
/// both.
#[test]
fn an_end_outside_the_cabinet_leaves_its_ferrule_out_and_keeps_its_marker() {
    // How many wire markers each row of the list orders, as its For cell counts them.
    let markers = |s: &Session, kind: &str| -> Vec<String> {
        (lines(s, kind).iter())
            .filter(|l| l.starts_with("data,"))
            .filter_map(|l| Some(l.split_once("Wire markers ")?.1.split(',').next()?.to_owned()))
            .collect()
    };
    let mut s = common::sample();
    let ([_, _, ends], _) = counted(&s);
    let before = ["consumables", "order_list"].map(|k| markers(&s, k));
    assert!(before.iter().all(|m| !m.is_empty()), "{before:?}");
    let lamp = device(&s, "-102E1");
    move_to(&mut s, &[lamp], "+FLD");
    assert_eq!(counted(&s).0[2], ends - 2, "the lamp's two ends");
    for (kind, before) in ["consumables", "order_list"].into_iter().zip(before) {
        assert_eq!(markers(&s, kind), before, "{kind}");
        let head = lines(&s, kind)[1].clone();
        for says in [
            "at ends of wires and cable cores outside the cabinet are crimped on site",
            "Wire markers are counted for every end, as the label files print them",
        ] {
            assert!(head.contains(says), "{kind}: {head}");
        }
    }
}

/// The door of a cabinet is in the cabinet for its layout as well (doc 13 §2.1): a lamp at +CAB+DOOR on the door is where
/// it belongs, off it it waits among the cabinet's devices, and it is not fitted elsewhere.
#[test]
fn a_device_of_the_cabinets_door_belongs_to_its_layout() {
    let mut s = common::sample();
    let door = nested(&mut s, Some("+CAB"), "DOOR", false);
    let lamp = device(&s, "-102E1");
    move_to(&mut s, &[lamp], &door);
    let elsewhere = |s: &Session| {
        let mut all = findings(s, "EW-LAY-004");
        all.retain(|(d, _)| d.contains(&lamp));
        all
    };
    assert_eq!(elsewhere(&s), Vec::new());
    assert_eq!(asked(&s, &[lamp]), Vec::<String>::new(), "it is placed");
    let placement = (s.query().table::<ew_schema::Placement>().iter())
        .find(|(_, p)| p.device == lamp)
        .map(|(id, _)| id.to_string())
        .expect("on the door");
    run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "placement", "id": placement}]}),
    );
    assert_eq!(asked(&s, &[lamp]).len(), 1, "it waits for its place");
    assert_eq!(fitted_elsewhere(&s.query(), lamp), None);
}

/// Every table of the window, and so the file `ew export table` writes of it, names a device as a list of the whole
/// project does (doc 09 §3.6): one of the field with its location, whatever else its row says. On the sample with a
/// strip and the valve terminal in the field, where a channel, its card and its station stand in one location. A wire's
/// marker is quoted as it is printed on it.
#[test]
fn every_table_names_a_field_device_with_its_location() {
    let mut s = common::sample();
    let moved = ["-X1041", "-201K1"].map(|t| device(&s, t));
    move_to(&mut s, &moved, "+FLD");
    let q = s.query();
    let field: Vec<String> = (q.devices().ids())
        .filter(|d| stands(&q, *d) == "+FLD")
        .map(|d| ew_derive::short_tag(&q, d))
        .collect();
    drop(q);
    let short = |text: &str, tag: &str| {
        text.match_indices(tag).any(|(at, _)| {
            let (before, after) = (&text[..at], &text[at + tag.len()..]);
            !before.ends_with("+FLD")
                && !before.ends_with(char::is_alphanumeric)
                && !after.starts_with(char::is_alphanumeric)
        })
    };
    let mut bare = std::collections::BTreeSet::new();
    for kind in NavKind::ALL.into_iter().filter(|k| k.has_table()) {
        let table = s
            .table_export(&format!("nav:{}", kind.word()))
            .expect("a table");
        for row in &table.rows {
            for (column, cell) in table.columns.iter().zip(&row.cells) {
                let own_words = column.key.ends_with("_marker");
                if !own_words && field.iter().any(|t| short(cell.text(), t)) {
                    bare.insert(format!("{} {}: {}", kind.word(), column.key, cell.text()));
                }
            }
        }
    }
    assert!(bare.is_empty(), "{bare:#?}");
}
