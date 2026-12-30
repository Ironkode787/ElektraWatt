// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list decides for every kind of record of the format (doc 13 §3.5, "What it compares"): a row, a name in
//! its line of what it does not compare, or nothing where nobody sees it in the cabinet. The project is that of
//! `rework_parts` with a sensor and its input, a bus cable, a cable of three black cores, a strip and two locations, and the
//! cabinet of `rework_cabinet`.

use std::collections::BTreeSet;

use crate::common;
use crate::rework_cabinet::{DUCT, ENCLOSURE, F1, HEATER, PLATE, RAIL, STUD, cabinet, face, pose};
use crate::rework_parts::{
    BREAKER, CYLINDER, FITTING, FNDEF, NEW, OLD, PAGE, SYM, TUBE, VALVE, release, uses, work_on,
};

use common::{Fx, LIBRARY, uid};
use ew_derive::{NotListed, ReworkAction, ReworkItem, ReworkReason, ReworkSubject, rework_scope};
use ew_schema::{ConnectionKind, Kind};
use serde_json::{Value, json};

const PAGE_FLD: u128 = 0x101;
const SECTION: u128 = 0x110;
const CAB: u128 = 0x900;
const FLD: u128 = 0x901;
const HALL: u128 = 0x902;
const CYLINDER_2: u128 = 0x208;
const SENSOR: u128 = 0x209;
const SENSED: u128 = 0x20a;
const SWITCH: u128 = 0x20b;
const PINS: u128 = 0x501;
const PINS_SYM: u128 = 0x511;
const STATION: u128 = 0x210;
const MODULE: u128 = 0x211;
const INPUT: u128 = 0x220;
const BUS_PORTS: [u128; 3] = [0x230, 0x231, 0x232];
const BUS_CABLE: u128 = 0x233;
const BUS: u128 = 0x234;
const CORES: u128 = 0x240;
const CORE_CABLE: u128 = 0x243;
const CORE_WIRE: u128 = 0x250;
const LOOSE_WIRE: u128 = 0x252;
const POTENTIAL: u128 = 0x253;
const STRIP: u128 = 0x260;
const STRIP_2: u128 = 0x261;
const TERMINAL: u128 = 0x262;
const AIR: u128 = 0x270;
const NITROGEN: u128 = 0x271;
const MEDIUM_DEF: u128 = 0x272;
const LINE_TUBE: u128 = 0x303;
const TEE: u128 = 0x280;
const ON_RAIL: u128 = 0x281; // a place on a rail

fn at(device: u128, idx: u16) -> Value {
    json!({"cp": [uid(device + 0x1000), idx]})
}

fn connection(fx: &mut Fx, n: u128, a: Value, b: Value, kind: Value) {
    fx.push(
        json!({"$k": "connection", "id": uid(n), "page": uid(PAGE), "a": a, "b": b, "kind": kind,
        "number": {"assigned": {"counter": n & 0xff}}}),
    );
}

/// The release of `rework_parts` with everything a kind of record needs to show itself.
fn full() -> Fx {
    let mut fx = release();
    fx.node(HALL, "location", "HALL", None);
    fx.node(CAB, "location", "CAB", None);
    fx.node(FLD, "location", "FLD", None);
    fx.section(SECTION, 2, (200, 299), "Air", false)
        .with("structure", json!({"location": uid(CAB)}));
    fx.record(PAGE)["folio"]["section"] = json!(uid(SECTION));
    fx.page(PAGE_FLD, 301, None, "multi_line", &[("location", FLD)], "field");
    fx.fndef(PINS, ["Misc", "Misc", "Plain"], &[(0, "1"), (1, "2"), (2, "3")]);
    let pins = [(0, 0, 0, 0), (1, 1, 0, 1_000_000), (2, 2, 0, 2_000_000)];
    fx.symbol(PINS_SYM, PINS, json!("origin"), &pins);
    let device = |fx: &mut Fx, n: u128, letter: &str, counter: u32, (def, symbol): (u128, u128)| {
        fx.device(n, letter, Some(counter));
        fx.function(n + 0x1000, Some(n), def, true);
        fx.rep(n + 0x2000, PAGE, symbol, &[n + 0x1000], 0, n as i64 * 1_000_000);
    };
    let electrical = (PINS, PINS_SYM);
    device(&mut fx, CYLINDER_2, "M", 2, (FNDEF, SYM));
    device(&mut fx, SENSOR, "B", 1, electrical);
    device(&mut fx, SWITCH, "S", 1, electrical);
    fx.push(
        json!({"$k": "device_link", "id": uid(SENSED), "from": uid(SENSOR), "to": uid(CYLINDER),
        "kind": "senses", "at": "retracted"}),
    );
    // A station of one module with three inputs; the sensor's plug sits in the first.
    fx.push(json!({"$k": "plc_config_project", "id": uid(0x212), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}));
    fx.device(STATION, "K", Some(1)).with(
        "plc_station",
        json!({"config_project": uid(0x212), "role": "cpu"}),
    );
    fx.device(MODULE, "A", Some(1))
        .with("parent", json!(uid(STATION)))
        .with("position", json!(1))
        .with("plc_module", json!({}));
    fx.function(MODULE + 0x1000, Some(MODULE), PINS, true);
    for n in 0..3_u16 {
        fx.push(
            json!({"$k": "channel", "id": uid(INPUT + u128::from(n)), "module": uid(MODULE), "number": n,
            "kind": "di", "binding": at(MODULE, n)}),
        );
    }
    fx.record(INPUT)["target"] = json!(uid(SENSOR + 0x1000));
    // A bus cable between the first two of three ports.
    for (i, n) in BUS_PORTS.into_iter().enumerate() {
        device(&mut fx, n, "U", i as u32 + 1, electrical);
        fx.record(n + 0x1000)["bus_port"] =
            json!({"interface": "X1", "bus": "profinet", "role": "slave", "address": "tbd"});
    }
    fx.device(BUS_CABLE, "W", Some(2)).with("cable", json!({}));
    connection(
        &mut fx,
        BUS,
        at(BUS_PORTS[0], 0),
        at(BUS_PORTS[1], 0),
        json!({"bus": {"cable": uid(BUS_CABLE)}}),
    );
    // A cable of three black cores, one of them a wire, and a separate wire.
    fx.device(CORE_CABLE, "W", Some(3)).with("cable", json!({}));
    for n in 0..3_u128 {
        fx.push(
            json!({"$k": "conductor", "id": uid(CORES + n), "cable": uid(CORE_CABLE),
            "core": (n + 1).to_string(), "colour": ["BK"], "csa": "1.5"}),
        );
    }
    connection(
        &mut fx,
        CORE_WIRE,
        at(SWITCH, 0),
        at(BUS_PORTS[0], 2),
        json!({"core": uid(CORES)}),
    );
    connection(
        &mut fx,
        LOOSE_WIRE,
        at(SWITCH, 1),
        at(BUS_PORTS[1], 2),
        json!("wire"),
    );
    fx.push(
        json!({"$k": "potential_def", "id": uid(POTENTIAL), "at": at(SWITCH, 1), "name": "24V",
        "props": {"csa": "1"}}),
    );
    for (n, counter) in [(STRIP, 1), (STRIP_2, 2)] {
        fx.device(n, "X", Some(counter)).with("strip", json!({}));
    }
    fx.device(TERMINAL, "X", None).with(
        "terminal",
        json!({"strip": uid(STRIP), "seq": 1, "designation": "1"}),
    );
    // A tube that takes its size from its medium.
    for (n, od) in [(AIR, 6_000_000_i64), (NITROGEN, 8_000_000)] {
        fx.push(
            json!({"$k": "medium", "id": uid(n), "name": {"en": "Gas"}, "p_nom": "6",
            "default_tube": {"od": od, "id": 4_000_000}}),
        );
    }
    fx.push(json!({"$k": "medium_def", "id": uid(MEDIUM_DEF), "at": at(VALVE, 1), "medium": uid(AIR)}));
    connection(
        &mut fx,
        LINE_TUBE,
        at(VALVE, 1),
        at(CYLINDER, 1),
        json!({"fluid": {}}),
    );
    // Two tubes that meet in a tee.
    fx.push(
        json!({"$k": "junction", "id": uid(TEE), "page": uid(PAGE), "at": [0, 0], "style": "dot",
        "sequence": [uid(TUBE + 5), uid(TUBE + 6)]}),
    );
    for (n, end) in [(TUBE + 5, at(VALVE, 2)), (TUBE + 6, at(CYLINDER_2, 0))] {
        connection(
            &mut fx,
            n,
            json!({"junction": uid(TEE)}),
            end,
            json!({"fluid": {}}),
        );
    }
    cabinet(&mut fx);
    fx
}

/// A change of a record of `kind` alone, for every kind that gives a row; `None` for a kind this project cannot show
/// (a laid way needs a routed layout: the tests of `ew-api` change one on the sample).
fn change_of(kind: Kind) -> Option<fn(&mut Fx)> {
    Some(match kind {
        Kind::Project => |fx| {
            fx.project_set("settings", json!({}));
        },
        Kind::StructureNode => |fx| fx.record(CAB)["parent"] = json!(uid(HALL)),
        Kind::Section => |fx| fx.record(SECTION)["structure"] = json!({"location": uid(FLD)}),
        Kind::Page => |fx| fx.record(PAGE)["folio"]["number"] = json!(210),
        Kind::StructureBox => |fx| {
            let y = (BREAKER as i64) * 1_000_000;
            let (l, r, t, b) = (-500_000, 500_000, y - 400_000, y + 400_000);
            fx.push(
                json!({"$k": "structure_box", "id": uid(0x120), "page": uid(PAGE), "style": "dotted",
                "outline": [[l, t], [r, t], [r, b], [l, b]], "assigns": {"location": uid(FLD)}}),
            );
        },
        Kind::Representation => |fx| fx.record(BREAKER + 0x2000)["page"] = json!(uid(PAGE_FLD)),
        Kind::Device => {
            |fx| fx.record(CORE_CABLE)["parts"] = json!([{"part": {"copy": uid(NEW)}, "qty": "1"}])
        }
        Kind::Function => |fx| {
            fx.record(VALVE + 0x1000)["cp_overrides"] = json!([{"idx": 2, "closure": {"kind": "silencer"}}]);
        },
        Kind::Connection => |fx| fx.record(BUS)["b"] = at(BUS_PORTS[2], 0),
        Kind::Junction => |fx| fx.record(TEE)["fitting"] = json!({"copy": uid(FITTING)}),
        Kind::Conductor => |fx| fx.record(CORES)["colour"] = json!(["BU"]),
        Kind::Channel => |fx| fx.record(INPUT)["target"] = Value::Null,
        Kind::PotentialDef => |fx| fx.record(POTENTIAL)["props"] = json!({"csa": "2.5"}),
        Kind::Medium => |fx| fx.record(AIR)["default_tube"]["od"] = json!(8_000_000),
        Kind::MediumDef => |fx| fx.record(MEDIUM_DEF)["medium"] = json!(uid(NITROGEN)),
        Kind::DeviceLink => |fx| fx.record(SENSED)["to"] = json!(uid(CYLINDER_2)),
        Kind::Part => |fx| lib(fx, OLD)["part_number"] = json!("OLD-2"),
        Kind::Enclosure => |fx| fx.record(ENCLOSURE)["device"] = json!(uid(HEATER)),
        Kind::MountingSurface => |fx| fx.record(PLATE)["device"] = json!(uid(HEATER)),
        Kind::Carrier => |fx| {
            fx.record(DUCT)["path"] = json!([[50_000_000, 300_000_000], [550_000_000, 300_000_000]]);
        },
        Kind::SurfaceFeature => |fx| fx.record(STUD)["at"] = json!([80_000_000, 50_000_000]),
        Kind::Placement => |fx| fx.record(HEATER + 0x100)["pose"]["t"] = json!([300_000_000, 50_000_000, 0]),
        _ => return None,
    })
}

/// The library document `n`.
fn lib(fx: &mut Fx, n: u128) -> &mut Value {
    let id = json!(uid(n));
    (fx.lib.iter_mut())
        .find(|d| d["id"] == id)
        .expect("the library document")
}

/// Every kind of record the format has is decided, and each decision holds: a kind with rows gives one of them when a
/// record of it alone changes, and a kind without is named by the list's line or by the document as nothing a fitter
/// sees. A kind added without a decision fails here.
#[test]
fn every_kind_of_record_is_a_row_or_a_named_exception() {
    let base = full();
    let document = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/design/13-rework-list.md");
    let document = std::fs::read_to_string(document).expect("the document of the list");
    let mut named: BTreeSet<NotListed> = BTreeSet::new();
    for kind in Kind::ALL {
        let name = kind.name();
        let scope = rework_scope(kind).unwrap_or_else(|| {
            panic!(
                "{name} is undecided: give it a row, or a name in the line of what the list does not compare"
            )
        });
        named.extend(scope.not_listed);
        let cell = format!("`{name}`");
        assert!(
            document
                .lines()
                .any(|l| l.starts_with('|') && l.split('|').nth(1).is_some_and(|c| c.contains(&cell))),
            "{name} has no row in the document's table of what the list compares"
        );
        if scope.rows.is_empty() || kind == Kind::CommittedRoute {
            continue;
        }
        let change = change_of(kind).unwrap_or_else(|| panic!("no change of a {name} proves its rows"));
        let (_, rows) = work_on(&base, change);
        assert!(
            rows.iter().any(|(a, _)| scope.rows.contains(a)),
            "a changed {name} gives none of {:?}: {rows:?}",
            scope.rows
        );
    }
    assert_eq!(named, NotListed::ALL.into_iter().collect());
}

/// Whether a connection of `kind` is a thing with a length a fitter cuts. A kind added to the format does not compile here
/// until someone decides it, and one with a length then needs its row below.
fn has_length(kind: &ConnectionKind) -> bool {
    match kind {
        ConnectionKind::Wire
        | ConnectionKind::Core(_)
        | ConnectionKind::Bus(_)
        | ConnectionKind::Fluid(_) => true,
        ConnectionKind::Bridge(_)
        | ConnectionKind::Overview
        | ConnectionKind::Internal
        | ConnectionKind::Unknown(_) => false,
    }
}

/// The record with the ID `id`.
fn by_id<'a>(fx: &'a mut Fx, id: &Value) -> &'a mut Value {
    (fx.records.iter_mut())
        .find(|r| r["id"] == *id)
        .expect("the record")
}

/// Everything with a length, walked by the connections of the project: one end of it stands on something that moved, so
/// it has a row, its cable's for one that has a cable, and says what moved and that its new length is not known. On a
/// rail it has one where its device went further than the reserve, and none where the rail alone is another one.
#[test]
fn everything_with_a_length_at_a_moved_device_is_checked() {
    let mut base = full();
    // A bus line without a cable of its own beside the one that has one.
    connection(
        &mut base,
        BUS + 0x10,
        at(BUS_PORTS[1], 0),
        at(BUS_PORTS[2], 0),
        json!({"bus": {}}),
    );
    let mut walked = BTreeSet::new();
    for c in base
        .records
        .clone()
        .iter()
        .filter(|r| r["$k"] == json!("connection"))
    {
        let kind: ConnectionKind = serde_json::from_value(c["kind"].clone()).expect("a kind");
        let end = ["a", "b"].iter().find_map(|e| c[e]["cp"][0].as_str());
        let Some(function) = end.filter(|_| has_length(&kind)) else {
            continue;
        };
        let device = (base.records.iter())
            .find(|r| r["id"] == json!(function))
            .expect("the function")["device"]
            .clone();
        let cable = match &kind {
            ConnectionKind::Core(core) => {
                Some(by_id(&mut base.clone(), &json!(core.to_string()))["cable"].clone())
            }
            ConnectionKind::Bus(line) => line.cable.map(|d| json!(d.to_string())),
            _ => None,
        };
        walked.insert(serde_json::to_string(&c["kind"]).expect("a kind"));
        let its_row = |(items, rows): (Vec<ReworkItem>, Vec<(ReworkAction, String)>)| {
            let of: Vec<ReworkItem> = (items.into_iter())
                .filter(|i| i.action == ReworkAction::CheckLength)
                .filter(|i| {
                    let id = match &i.subject {
                        ReworkSubject::Wire(w) => w.wire.id.to_string(),
                        ReworkSubject::Tube(t) => t.id.to_string(),
                        ReworkSubject::Bus(b) => b.id.to_string(),
                        ReworkSubject::Device(d) => d.to_string(),
                        _ => return false,
                    };
                    json!(id) == *cable.as_ref().unwrap_or(&c["id"])
                })
                .collect();
            assert!(of.len() < 2, "{c}: {rows:?}");
            of.first().map(|i| i.reasons.clone())
        };
        let says_moved = |row: Option<Vec<ReworkReason>>| {
            let row = row.unwrap_or_default();
            assert!(
                matches!(row[..], [ReworkReason::Moved(_), ReworkReason::LengthUnknown(_)]),
                "{c}: {row:?}"
            );
        };
        says_moved(its_row(work_on(&base, |fx| {
            by_id(fx, &device)["structure"] = json!({"location": uid(FLD)});
        })));
        let mut on_rail = base.clone();
        let stands = by_id(&mut on_rail, &device)["terminal"].get("strip").cloned();
        on_rail.records.retain(|r| r["id"] != json!(uid(ON_RAIL)));
        on_rail.push(
            json!({"$k": "placement", "id": uid(ON_RAIL), "device": stands.unwrap_or(device.clone()),
            "carrier": {"carrier": uid(RAIL)}, "pose": pose(300_000_000, 0, 0)}),
        );
        let goes = |by: i64| {
            its_row(work_on(&on_rail, |fx| {
                fx.record(ON_RAIL)["pose"] = pose(300_000_000 + by, 0, 0);
            }))
        };
        says_moved(goes(60_000_000));
        assert_eq!(goes(40_000_000), None, "{c}");
        let exchanged = its_row(work_on(&on_rail, |fx| {
            fx.record(RAIL)["path"][1][0] = json!(580_000_000);
        }));
        assert_eq!(exchanged, None, "{c}");
    }
    assert!(!walked.is_empty());
    // And the lead of a device plugged into an input, which is no connection.
    let (items, rows) = work_on(&base, |fx| fx.record(SENSED)["to"] = json!(uid(CYLINDER_2)));
    let lead = |i: &ReworkItem| {
        i.action == ReworkAction::CheckLength && i.subject == ReworkSubject::Device(common::id(SENSOR))
    };
    assert_eq!(items.iter().filter(|i| lead(i)).count(), 1, "{rows:?}");
}

/// The rows of a change of [`full`], as `work` gives them.
fn rows(change: impl FnOnce(&mut Fx)) -> Vec<(ReworkAction, String)> {
    work_on(&full(), change).1
}

fn row(action: ReworkAction, words: &str) -> (ReworkAction, String) {
    (action, words.to_owned())
}

/// A project that did not change has no row: none of the comparisons finds work in it.
#[test]
fn an_unchanged_project_has_no_row() {
    assert_eq!(rows(|_| {}), []);
}

/// A sensor's plug moved to another input, pulled out, or put in for a sensor that is new.
#[test]
fn a_plug_that_goes_to_another_input_is_a_row() {
    let target = |fx: &mut Fx, n: u128, on: bool| {
        fx.record(INPUT + n)["target"] = if on {
            json!(uid(SENSOR + 0x1000))
        } else {
            Value::Null
        };
    };
    let (items, moved) = work_on(&full(), |fx| {
        target(fx, 0, false);
        target(fx, 2, true);
    });
    assert_eq!(moved.len(), 1, "{moved:?}");
    // Its lead must reach the other input.
    assert!(
        matches!(items[0].reasons[..], [ReworkReason::LengthUnknown(_)]),
        "{:?}",
        items[0].reasons
    );
    assert_eq!(moved[0].0, ReworkAction::MovePlug);
    assert!(
        moved[0].1.starts_with("plug ") && moved[0].1.contains(" → "),
        "{moved:?}"
    );
    let out = rows(|fx| target(fx, 0, false));
    assert_eq!(out.len(), 1, "{out:?}");
    assert_eq!(out[0].0, ReworkAction::Unplug);
    // A wire at the input's pin says how it is reached: the target is no plug then.
    let wired = |fx: &mut Fx| {
        connection(fx, 0x290, at(MODULE, 0), at(SWITCH, 2), json!("wire"));
    };
    let mut base = full();
    wired(&mut base);
    let (_, none) = work_on(&base, |fx| target(fx, 0, false));
    assert_eq!(none, []);
}

/// A bus cable whose end goes to another port keeps its other end; one that is gone while its cable stays is pulled; one
/// that goes with its cable is the cable's row, which says between which ports it lay.
#[test]
fn a_bus_cable_is_compared_by_its_ends() {
    let (items, moved) = work_on(&full(), |fx| fx.record(BUS)["b"] = at(BUS_PORTS[2], 0));
    assert_eq!(
        moved,
        [row(ReworkAction::MoveEnd, "end +CAB-201U2:X1 → +CAB-201U3:X1")]
    );
    assert!(matches!(&items[0].subject, ReworkSubject::Bus(_)));
    let gone = |fx: &mut Fx, n: u128| fx.records.retain(|r| r["id"] != json!(uid(n)));
    let pulled = rows(|fx| gone(fx, BUS));
    assert!(pulled.contains(&row(ReworkAction::PullBus, "")), "{pulled:?}");
    let with_cable = rows(|fx| {
        gone(fx, BUS);
        gone(fx, BUS_CABLE);
    });
    assert_eq!(
        with_cable,
        [row(
            ReworkAction::RemoveCable,
            "from +CAB-201U1:X1 to +CAB-201U2:X1"
        )]
    );
    // Drawn anew with the same cable it is the cable it was.
    let anew = rows(|fx| fx.record(BUS)["id"] = json!(uid(0x23f)));
    assert_eq!(anew, []);
    // A plug is the cable's, not a part beside the device's own.
    let plug = rows(|fx| {
        fx.record(BUS)["kind"]["bus"]["plug_a"] = json!({"part": {"copy": uid(NEW)}});
    });
    assert_eq!(
        plug,
        [row(ReworkAction::RemakeEnd, "plug at +CAB-201U1:X1: — → NEW-1")]
    );
}

/// A wire put on another core of the same colour and size is a row, and so are two wires whose cores changed places.
#[test]
fn a_wire_on_another_core_says_which() {
    let other = rows(|fx| fx.record(CORE_WIRE)["kind"] = json!({"core": uid(CORES + 2)}));
    assert_eq!(other, [row(ReworkAction::ChangeCore, "core 1 → 3")]);
    let mut base = full();
    connection(
        &mut base,
        CORE_WIRE + 1,
        at(SWITCH, 2),
        at(BUS_PORTS[2], 2),
        json!({"core": uid(CORES + 1)}),
    );
    let (_, both) = work_on(&base, |fx| {
        fx.record(CORE_WIRE)["kind"] = json!({"core": uid(CORES + 1)});
        fx.record(CORE_WIRE + 1)["kind"] = json!({"core": uid(CORES)});
    });
    assert_eq!(
        both,
        [
            row(ReworkAction::ChangeCore, "core 1 → 2"),
            row(ReworkAction::ChangeCore, "core 2 → 1")
        ]
    );
}

/// A sensor goes to another cylinder, or along its own.
#[test]
fn a_sensor_that_goes_elsewhere_is_moved() {
    let other = rows(|fx| fx.record(SENSED)["to"] = json!(uid(CYLINDER_2)));
    // Its plug stays in its input, so its lead must reach from there.
    assert_eq!(
        other,
        [
            row(
                ReworkAction::MoveDevice,
                "on +CAB-201M1, retracted → on +CAB-201M2, retracted"
            ),
            row(ReworkAction::CheckLength, "")
        ]
    );
    let along = rows(|fx| fx.record(SENSED)["at"] = json!("extended"));
    assert_eq!(
        along,
        [
            row(
                ReworkAction::MoveDevice,
                "on +CAB-201M1, retracted → on +CAB-201M1, extended"
            ),
            row(ReworkAction::CheckLength, "")
        ]
    );
}

/// A kept terminal that goes to another strip is moved.
#[test]
fn a_terminal_on_another_strip_is_moved() {
    let moved = rows(|fx| fx.record(TERMINAL)["terminal"]["strip"] = json!(uid(STRIP_2)));
    let of_terminals: Vec<_> = (moved.iter())
        .filter(|(a, words)| *a == ReworkAction::MoveTerminal && words.contains(" → "))
        .collect();
    assert_eq!(of_terminals.len(), 1, "{moved:?}");
}

/// A device that goes to another location says both; what hangs on it goes along without a row; a location with another
/// name is where it was.
#[test]
fn a_device_in_another_location_is_moved() {
    let place = |n: u128| move |fx: &mut Fx| fx.record(n)["structure"] = json!({"location": uid(FLD)});
    assert_eq!(
        rows(place(BREAKER)),
        [row(ReworkAction::MoveDevice, "location +CAB → +FLD")]
    );
    let (items, _) = work_on(&full(), place(CYLINDER));
    let moved: Vec<&ReworkItem> = items
        .iter()
        .filter(|i| i.action == ReworkAction::MoveDevice)
        .collect();
    assert_eq!(moved.len(), 1, "{moved:#?}");
    assert_eq!(moved[0].subject, ReworkSubject::Device(common::id(CYLINDER)));
    let renamed = rows(|fx| fx.record(CAB)["code"] = json!("CAB2"));
    assert!(
        renamed.iter().all(|(a, _)| *a != ReworkAction::MoveDevice),
        "{renamed:?}"
    );
}

/// A port closed another way, without any part, says how; its part is named with it and is no piece of its own.
#[test]
fn a_port_closed_another_way_is_a_row() {
    let mut base = full();
    let close = |fx: &mut Fx, closure: Value| {
        fx.record(VALVE + 0x1000)["cp_overrides"] = json!([{"idx": 2, "closure": closure}]);
    };
    close(&mut base, json!({"kind": "plug"}));
    let (_, silencer) = work_on(&base, |fx| close(fx, json!({"kind": "silencer"})));
    assert_eq!(
        silencer,
        [row(ReworkAction::ChangeParts, "at +CAB-201Q1:3: plug → silencer")]
    );
    let (_, part) = work_on(&base, |fx| {
        close(fx, json!({"kind": "silencer", "part": {"copy": uid(NEW)}}))
    });
    assert_eq!(
        part,
        [row(
            ReworkAction::ChangeParts,
            "at +CAB-201Q1:3: plug → silencer NEW-1"
        )]
    );
    let (_, open) = work_on(&base, |fx| {
        fx.record(VALVE + 0x1000)["cp_overrides"] = json!([]);
    });
    assert_eq!(
        open,
        [row(ReworkAction::ChangeParts, "at +CAB-201Q1:3: plug → —")]
    );
}

/// A device that loses its part stays, and so does one that gets its first: neither is taken out or mounted.
#[test]
fn a_device_that_loses_or_gets_its_part_stays() {
    let lost = rows(|fx| uses(fx, BREAKER, json!([])));
    assert_eq!(lost, [row(ReworkAction::ChangeParts, "take off part OLD-1")]);
    let mut base = full();
    uses(&mut base, BREAKER, json!([]));
    let (_, got) = work_on(&base, |fx| {
        uses(fx, BREAKER, json!([{"part": {"copy": uid(OLD)}, "qty": "1"}]))
    });
    assert_eq!(got, [row(ReworkAction::ChangeParts, "fit part OLD-1")]);
}

/// A device taken off its rail and screwed on the plate at the same place needs its holes. Those that the release's
/// hole table had are made. Those typed in Parts after the release are not: they are a row for the device put on the
/// plate, and none for one that stays on its rail (rule 6: it keeps its place and its part).
#[test]
fn a_device_put_from_its_rail_on_the_plate_asks_for_the_holes_the_release_did_not_have() {
    const P_BOTH: u128 = 0xb45; // a person's own part, on a rail or on two screws
    const AT: u128 = 0x100; // the placement of a device of the cabinet
    const MM: i64 = 1_000_000;
    let holes_made = |rows: Vec<(ReworkAction, String)>| -> Vec<String> {
        (rows.into_iter().filter(|(a, _)| *a == ReworkAction::MakeHoles))
            .map(|(_, w)| w)
            .collect()
    };
    let holes = || {
        let hole = |x: i64| json!({"x": x * MM, "y": 10 * MM, "hole": {"fixing": "m4"}});
        json!([hole(10), hole(190)])
    };
    let mut without = Fx::new();
    cabinet(&mut without);
    without.lib_item(
        "part",
        P_BOTH,
        json!({"meta": {}, "kind": "device", "part_number": "OWN-BOTH", "mech": {"width": 200 * MM, "height": 90 * MM},
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1", "key": "Maker A"}}),
    );
    without.record(F1)["parts"] = json!([{"part": {"copy": uid(P_BOTH)}, "qty": "1"}]);
    for (d, s) in [(F1, 150), (F1 + 1, 350), (F1 + 2, 368)] {
        without.record(d + AT)["pose"] = pose(s * MM, 0, 0);
    }
    let type_holes = |fx: &mut Fx| {
        let own = |p: &&mut Value| p["part_number"] == json!("OWN-BOTH");
        fx.lib.iter_mut().find(own).expect("the part")["mech"]["holes"] = holes();
    };
    let on_plate = |fx: &mut Fx| {
        fx.record(F1 + AT)["carrier"] = face(PLATE);
        fx.record(F1 + AT)["pose"] = pose(100 * MM, 455 * MM, 0);
    };
    let mut with = without.clone();
    type_holes(&mut with);
    let none = Vec::<String>::new();
    assert_eq!(holes_made(work_on(&with, on_plate).1), none);
    assert_eq!(holes_made(work_on(&without, type_holes).1), none);
    let made = holes_made(
        work_on(&without, |fx| {
            type_holes(fx);
            on_plate(fx);
        })
        .1,
    );
    assert_eq!(made.len(), 1, "{made:?}");
    assert!(
        made[0].contains("X 110 Y 465") && made[0].contains("X 290 Y 465"),
        "{made:?}"
    );
}
