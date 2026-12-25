// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Device, representation, terminal and cable commands: `device.create`, `device.place`, `rep.move`,
//! `rep.transform`, `terminal.add`, `cable.create`, `conductor.add`.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    AddConductors, AddTerminals, ConductorSpec, ConnectHint, CreateCable, CreateDevice, DeleteCable,
    EndpointParam, MoveReps, PlaceSymbol, PlaceTarget, SetAnchorPolicy, TerminalSpec, TransformReps,
};
use ew_commands::{AnyCommand, CmdError, Engine, Receipt};
use ew_model::fixture::*;
use ew_model::{Entity, Model};
use ew_schema::{
    AnchorPolicy, Cable, Conductor, Connection, ConnectionKind, Device, DeviceAspects, DeviceKind, Function,
    Kind, LibCopy, NumberSpec, PartRef, PartUse, Record, Representation, SymbolDef,
};
use ew_units::{Orient2, Pt2};

// ---------------------------------------------------------------------------------------------------------
// Helpers

fn mini_model_with(f: impl FnOnce(&mut Vec<Record>)) -> Model {
    let (p, mut records, _) = mini_project_parts();
    f(&mut records);
    Model::from_records(p, records, library()).expect("valid model")
}

fn maybe_row<T: Entity<Marker = T>>(e: &Engine, id: ew_ids::Id<T>) -> Option<std::sync::Arc<T>> {
    e.model().table::<T>().get(&id).cloned()
}

fn create(letter: &str) -> CreateDevice {
    CreateDevice {
        letter: ident(letter),
        counter: None,
        kind: None,
        parts: vec![],
        function_text: Default::default(),
        structure: Default::default(),
        strip: None,
        main_fndef: None,
        frozen_tag: None,
    }
}

fn new_device(letter: &str) -> PlaceTarget {
    PlaceTarget::NewDevice {
        letter: ident(letter),
        fndef: None,
        kind: None,
    }
}

fn place(page: ew_ids::Id<ew_schema::Page>, pos: Pt2, target: PlaceTarget) -> PlaceSymbol {
    PlaceSymbol {
        copies: Vec::new(),
        page,
        symbol: SYM_TWO,
        pos,
        orient: Orient2::R0,
        rep_type: None,
        variant: 0,
        target,
        connect: vec![],
        into: None,
        replace: false,
    }
}

/// A device row as `device.create` writes it: no structure assignment.
fn expected_device(id: ew_ids::Id<Device>, letter: &str, counter: Option<u32>) -> Device {
    let mut d = device(id, letter, 0);
    d.tag.counter = counter;
    d.structure = Default::default();
    d
}

fn conductor_spec(core: &str) -> ConductorSpec {
    ConductorSpec {
        core: ident(core),
        colour: None,
        csa: None,
        shield: false,
        pair: None,
        wires: vec![],
    }
}

fn terminal_spec(designation: &str, seq: Option<u32>) -> TerminalSpec {
    TerminalSpec {
        designation: ident(designation),
        seq,
        function_text: Default::default(),
        levels: vec![],
        rail_bonded: false,
    }
}

fn kinds(model: &Model, kind: Kind) -> Vec<(ew_model::AnyKey, String)> {
    lines(model).into_iter().filter(|(k, _)| k.0 == kind).collect()
}

fn add_terminals(strip: ew_ids::Id<Device>, terminals: Vec<TerminalSpec>) -> AddTerminals {
    AddTerminals {
        strip,
        fndef: FNDEF_TERMINAL,
        terminals,
    }
}

// ---------------------------------------------------------------------------------------------------------
// device.create

#[test]
fn create_device_without_function_stays_unnumbered() {
    let mut e = engine(mini_model());
    let mut cmd = create("F");
    cmd.kind = Some(DeviceKind::Psu);
    cmd.function_text = ew_mltext::MlText::neutral("Protection");
    cmd.parts = vec![PartUse {
        part: PartRef::new(PART_MCB),
        qty: dec3("1"),
        added: None,
        extra: Default::default(),
    }];
    let r = e.execute(&cmd).expect("device.create");
    let id: ew_ids::Id<Device> = primary(&r);
    assert_eq!(r.created.len(), 1);
    let mut expected = expected_device(id, "F", None);
    expected.kind = Some(DeviceKind::Psu);
    expected.function_text = ew_mltext::MlText::neutral("Protection");
    expected.parts = cmd.parts.clone();
    assert_eq!(*row(&e, id), expected);
    assert!(
        e.model()
            .table::<Function>()
            .iter()
            .all(|(_, f)| f.device != Some(id))
    );
}

#[test]
fn create_device_with_main_function_and_explicit_counter() {
    let mut e = engine(mini_model());
    let mut cmd = create("K");
    cmd.counter = Some(9);
    cmd.main_fndef = Some(FNDEF_MCB);
    let r = e.execute(&cmd).unwrap();
    let id: ew_ids::Id<Device> = primary(&r);
    let fns: Vec<ew_ids::Id<Function>> = created(&r, Kind::Function);
    assert_eq!(fns.len(), 1);
    assert_eq!(*row(&e, id), expected_device(id, "K", Some(9)));
    assert_eq!(
        *row(&e, fns[0]),
        function(fns[0], id, FNDEF_MCB, ew_schema::FnRole::Main)
    );
}

/// A frozen tag given to `device.create` is the new device's, in the creating commit; by JSON too.
#[test]
fn create_device_with_a_frozen_tag_freezes_it_in_the_same_commit() {
    let mut e = engine(mini_model());
    let r = e
        .execute(&AnyCommand {
            name: "device.create".into(),
            params: serde_json::json!({"letter": "X", "strip": {}, "frozen_tag": {"text": "X90"}}),
        })
        .expect("device.create");
    let id: ew_ids::Id<Device> = primary(&r);
    assert_eq!(r.created.len(), 1);
    let frozen = row(&e, id).tag.frozen.clone().expect("frozen");
    assert_eq!(
        (frozen.text.as_str(), frozen.sign),
        ("X90", ew_schema::TagSign::Shown)
    );
    // Without one the tag stays derived.
    let r = e.execute(&create("F")).expect("device.create");
    assert_eq!(row(&e, primary::<Device>(&r)).tag.frozen, None);
}

#[test]
fn create_strip_device_carries_the_strip_aspect() {
    let mut e = engine(mini_model());
    let mut cmd = create("X");
    cmd.counter = Some(2000);
    cmd.strip = strip(DEV_X1031, "X", 1).aspects.strip;
    cmd.main_fndef = Some(FNDEF_STRIP);
    let r = e.execute(&cmd).unwrap();
    let id: ew_ids::Id<Device> = primary(&r);
    let mut expected = expected_device(id, "X", Some(2000));
    expected.aspects = DeviceAspects {
        strip: cmd.strip.clone(),
        ..Default::default()
    };
    assert_eq!(*row(&e, id), expected);
}

#[test]
fn create_device_needs_existing_parts_and_fndef() {
    let mut e = engine(mini_model());
    let mut cmd = create("F");
    cmd.main_fndef = Some(id(0xdead));
    not_found(e.execute(&cmd));
    let mut cmd = create("F");
    cmd.parts = vec![PartUse {
        part: PartRef::new(id(0xbeef)),
        qty: dec3("1"),
        added: None,
        extra: Default::default(),
    }];
    not_found(e.execute(&cmd));
    assert_eq!(e.model().rev().0, 0);
}

// ---------------------------------------------------------------------------------------------------------
// device.place and online numbering

#[test]
fn place_new_device_creates_device_function_and_representation() {
    let mut e = engine(mini_model());
    let target = PlaceTarget::NewDevice {
        letter: ident("F"),
        fndef: None,
        kind: Some(DeviceKind::Psu),
    };
    let mut cmd = place(PAGE_102, pt(3 * G, 4 * G), target);
    cmd.orient = Orient2::R90;
    cmd.variant = 2;
    let r = e.execute(&cmd).expect("device.place");
    let rep_id: ew_ids::Id<Representation> = primary(&r);
    let devs: Vec<ew_ids::Id<Device>> = created(&r, Kind::Device);
    let fns: Vec<ew_ids::Id<Function>> = created(&r, Kind::Function);
    assert_eq!((devs.len(), fns.len(), r.created.len()), (1, 1, 3));
    let mut expected_dev = expected_device(devs[0], "F", Some(1));
    expected_dev.kind = Some(DeviceKind::Psu);
    assert_eq!(*row(&e, devs[0]), expected_dev);
    assert_eq!(
        *row(&e, fns[0]),
        function(fns[0], devs[0], fndef_two(), ew_schema::FnRole::Main)
    );
    let mut expected_rep = rep(rep_id, PAGE_102, vec![fns[0]]);
    expected_rep.symbol = SYM_TWO;
    expected_rep.pos = pt(3 * G, 4 * G);
    expected_rep.orient = Orient2::R90;
    expected_rep.variant = 2;
    assert_eq!(*row(&e, rep_id), expected_rep);
}

#[test]
fn online_numbering_fills_the_page_scope() {
    let mut e = engine(mini_model());
    let mut counters = Vec::new();
    for _ in 0..2 {
        let r = e
            .execute(&place(PAGE_102, pt(0, 0), new_device("F")))
            .expect("device.place");
        let d: ew_ids::Id<Device> = created(&r, Kind::Device)[0];
        counters.push(row(&e, d).tag.counter);
    }
    // F2 exists on the page: the first free counter is 1, then 3.
    assert_eq!(counters, vec![Some(1), Some(3)]);
    // Another letter has its own counters.
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("K"))).unwrap();
    let d: ew_ids::Id<Device> = created(&r, Kind::Device)[0];
    assert_eq!(row(&e, d).tag.counter, Some(1));
}

/// An unplaced device with no counter gets the lowest free one when its main function is placed; an explicit
/// counter is kept.
#[test]
fn placing_the_main_function_numbers_an_unplaced_device_and_keeps_an_explicit_counter() {
    for (given, placed) in [(None, Some(1)), (Some(7), Some(7))] {
        let mut e = engine(mini_model());
        let mut cmd = create("F");
        cmd.counter = given;
        cmd.main_fndef = Some(fndef_two());
        let r = e.execute(&cmd).unwrap();
        let dev: ew_ids::Id<Device> = primary(&r);
        let f: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
        assert_eq!(row(&e, dev).tag.counter, given, "unplaced, given {given:?}");
        e.execute(&place(
            PAGE_102,
            pt(0, 0),
            PlaceTarget::ExistingFunction { function: f },
        ))
        .unwrap();
        assert_eq!(row(&e, dev).tag.counter, placed, "placed, given {given:?}");
    }
}

#[test]
fn place_existing_function_adds_a_representation_and_keeps_the_device() {
    let mut e = engine(mini_model());
    let before = row(&e, DEV_102F2);
    let r = e
        .execute(&place(
            PAGE_101,
            pt(G, 0),
            PlaceTarget::ExistingFunction { function: FN_102F2 },
        ))
        .unwrap();
    let rep_id: ew_ids::Id<Representation> = primary(&r);
    assert_eq!(row(&e, rep_id).functions, vec![FN_102F2]);
    assert_eq!(row(&e, rep_id).page, PAGE_101);
    assert_eq!(r.created, vec![(Kind::Representation, rep_id.cast())]);
    assert_eq!(
        row(&e, DEV_102F2),
        before,
        "the main representation stays on page 102"
    );
}

#[test]
fn place_rejects_an_interruption_point_and_bad_references() {
    let mut e = engine(mini_model());
    rejected(e.execute(&place(
        PAGE_101,
        pt(0, 0),
        PlaceTarget::ExistingFunction { function: FN_IP_101 },
    )));
    not_found(e.execute(&place(id(0xaaa), pt(0, 0), new_device("F"))));
    let mut cmd = place(PAGE_101, pt(0, 0), new_device("F"));
    cmd.symbol = id(0xbbb);
    not_found(e.execute(&cmd));
    // The symbol SYM names a FnDef that is not embedded: pass `fndef`.
    let mut cmd = place(PAGE_101, pt(0, 0), new_device("F"));
    cmd.symbol = SYM;
    rejected(e.execute(&cmd));
    cmd.target = PlaceTarget::NewDevice {
        letter: ident("F"),
        fndef: Some(FNDEF_MCB),
        kind: None,
    };
    e.execute(&cmd).expect("an explicit fndef places it");
}

#[test]
fn place_join_device_adds_an_auxiliary_function() {
    let mut e = engine(mini_model());
    let r = e
        .execute(&place(
            PAGE_102,
            pt(0, 0),
            PlaceTarget::JoinDevice {
                device: DEV_102F2,
                fndef: None,
                role: ew_schema::FnRole::Aux,
            },
        ))
        .unwrap();
    let f: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    assert_eq!(
        *row(&e, f),
        function(f, DEV_102F2, fndef_two(), ew_schema::FnRole::Aux)
    );
    assert!(created::<Device>(&r, Kind::Device).is_empty());
    // A second main function is refused by EW-INV-002.
    let err = e
        .execute(&place(
            PAGE_102,
            pt(0, 0),
            PlaceTarget::JoinDevice {
                device: DEV_102F2,
                fndef: None,
                role: ew_schema::FnRole::Main,
            },
        ))
        .unwrap_err();
    assert!(matches!(err, CmdError::Model(..)), "{err:?}");
}

#[test]
fn place_hints_create_wires_and_extend_junctions() {
    let mut e = engine(mini_model());
    let mut cmd = place(PAGE_102, pt(0, 0), new_device("F"));
    cmd.connect = vec![
        ConnectHint {
            route: Vec::new(),
            cp: 1,
            to: EndpointParam::Cp {
                function: FN_102G1,
                idx: 1,
            },
        },
        ConnectHint {
            route: Vec::new(),
            cp: 0,
            to: EndpointParam::Junction { junction: J5 },
        },
    ];
    let r = e.execute(&cmd).unwrap();
    let f: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    let wires: Vec<ew_ids::Id<Connection>> = created(&r, Kind::Connection);
    assert_eq!(wires.len(), 2);
    // The wire numbers are `wire_numbering`'s (doc 08 §5.3): the new wire to -102G1 takes one.
    let unnumbered = |c: &Connection| Connection {
        number: NumberSpec::Unassigned,
        ..c.clone()
    };
    assert!(matches!(row(&e, wires[0]).number, NumberSpec::Assigned(_)));
    assert_eq!(
        unnumbered(&row(&e, wires[0])),
        connection(wires[0], Some(PAGE_102), cp(f, 1), cp(FN_102G1, 1))
    );
    assert_eq!(
        unnumbered(&row(&e, wires[1])),
        connection(wires[1], Some(PAGE_102), cp(f, 0), at_junction(J5))
    );
    assert_eq!(
        row(&e, J5).sequence,
        vec![CON_J5_IN, CON_W22, CON_W27, wires[1]],
        "the wire is appended to the junction sequence"
    );
}

#[test]
fn place_hints_reject_bad_cps_and_connections_and_drop_missing_targets() {
    let mut e = engine(mini_model());
    let mut cmd = place(PAGE_102, pt(0, 0), new_device("F"));
    cmd.connect = vec![ConnectHint {
        route: Vec::new(),
        cp: 5,
        to: EndpointParam::Cp {
            function: FN_102G1,
            idx: 1,
        },
    }];
    rejected(e.execute(&cmd));
    // a page-less connection cannot take a junction; the split point must be on the grid
    for (connection, at) in [(CON_BR1, pt(0, 0)), (CON_W11B, pt(1, 0))] {
        cmd.connect = vec![ConnectHint {
            route: Vec::new(),
            cp: 0,
            to: EndpointParam::OnConnection { connection, at },
        }];
        rejected(e.execute(&cmd));
    }
    cmd.connect = vec![ConnectHint {
        route: Vec::new(),
        cp: 0,
        to: EndpointParam::Junction { junction: id(0xccc) },
    }];
    // a hint whose target no longer exists is dropped with a notice; the symbol is still placed
    let r = e.execute(&cmd).unwrap();
    // The notice names the gone record in words, never by its ID.
    assert!(
        r.outcome.notices.iter().any(
            |n| n.english() == "autoconnect hint 1 dropped: the junction it connects to no longer exists"
        ),
        "{:?}",
        r.outcome.notices
    );
    assert!(created::<Connection>(&r, Kind::Connection).is_empty());
}

#[test]
fn place_hint_on_a_connection_splits_it_at_a_junction() {
    let mut e = engine(mini_model());
    let mut cmd = place(PAGE_102, pt(0, 0), new_device("F"));
    cmd.connect = vec![ConnectHint {
        route: Vec::new(),
        cp: 0,
        to: EndpointParam::OnConnection {
            connection: CON_W11B,
            at: pt(G, 0),
        },
    }];
    let r = e.execute(&cmd).unwrap();
    let junctions: Vec<ew_ids::Id<ew_schema::Junction>> = created(&r, Kind::Junction);
    assert_eq!(junctions.len(), 1);
    assert_eq!(row(&e, junctions[0]).at, pt(G, 0));
    assert_eq!(row(&e, junctions[0]).sequence.len(), 3);
}

#[test]
fn place_on_a_wire_splits_it() {
    let wire: ew_ids::Id<Connection> = id(0x4100);
    let mut original = connection(wire, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    original.route = vec![pt(0, -MM10), pt(0, 2 * MM10)];
    original.number = NumberSpec::Assigned(ew_schema::AssignedNumber::new(7));
    original.overrides.csa = Some(ew_schema::Csa::Mm2(ew_units::Dec3(2_500)));
    original.overrides.colour = Some(ew_schema::ColourSpec::one(ew_schema::ColourCode::Iec(
        ew_schema::IecColour::Bu,
    )));
    let model = mini_model_with(|r| r.push(Record::Connection(original.clone())));
    let mut e = engine(model);
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("F"))).unwrap();
    assert!(
        r.passes <= ew_commands::normalise::MAX_PASSES + 1,
        "passes: {}",
        r.passes
    );
    let f: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    let first = row(&e, wire);
    assert_eq!(first.a, cp(FN_102G1, 0));
    assert_eq!(first.b, cp(f, 0));
    assert_eq!(first.route, vec![pt(0, -MM10), pt(0, 0)]);
    assert_eq!(first.number, original.number);
    assert_eq!(first.overrides, original.overrides);
    assert_eq!(first.kind, original.kind);
    let wires: Vec<ew_ids::Id<Connection>> = created(&r, Kind::Connection);
    assert_eq!(wires.len(), 1);
    let second = row(&e, wires[0]);
    assert_eq!(second.a, cp(f, 1));
    assert_eq!(second.b, cp(FN_T1, 1));
    assert_eq!(second.route, vec![pt(0, MM10), pt(0, 2 * MM10)]);
    assert_eq!(
        second.number,
        NumberSpec::Assigned(ew_schema::AssignedNumber::new(8)),
        "the other part is a new wire: the next free number of the page"
    );
    assert_eq!(second.overrides, original.overrides);
    assert_ne!(second.overrides, Default::default());
    assert_eq!(second.kind, original.kind);
    assert_eq!(second.page, Some(PAGE_102));
}

/// A wire of 400 mm that a placed device cuts is two wires nobody measured (doc 13 §2.3): neither part keeps the typed
/// length, so the list prints both as missing; its other values stay with both.
#[test]
fn a_typed_length_goes_when_a_placed_device_cuts_the_wire() {
    let wire: ew_ids::Id<Connection> = id(0x4100);
    let mut original = connection(wire, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    original.route = vec![pt(0, -MM10), pt(0, 2 * MM10)];
    original.overrides.csa = Some(ew_schema::Csa::Mm2(ew_units::Dec3(2_500)));
    original.overrides.length = Some(ew_units::Nm(400_000_000));
    let model = mini_model_with(|r| r.push(Record::Connection(original.clone())));
    let mut e = engine(model);
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("F"))).unwrap();
    let second: ew_ids::Id<Connection> = created(&r, Kind::Connection)[0];
    for part in [wire, second] {
        let o = &row(&e, part).overrides;
        assert_eq!(o.length, None, "{part}");
        assert_eq!(o.csa, original.overrides.csa, "{part}");
    }
}

/// A device placed on a star's feed arm cuts every wire through it (doc 13 §2.3): each branch's wire, now from the
/// device, keeps what divides (its colour) and its end set by hand at its clamp, but not the length typed on it, which
/// measured another wire; the feed arm's wire, now to the device, keeps the end at its clamp and no length either.
#[test]
fn a_device_on_a_stars_feed_arm_keeps_what_divides_and_no_length() {
    let j: ew_ids::Id<ew_schema::Junction> = id(0x4200);
    let (feed, b1, b2): (
        ew_ids::Id<Connection>,
        ew_ids::Id<Connection>,
        ew_ids::Id<Connection>,
    ) = (id(0x4100), id(0x4101), id(0x4102));
    let (top, one_end, two_end) = (cp(FN_102G1, 0), cp(FN_T1, 1), cp(FN_T2, 1));
    let mut f = connection(
        feed,
        Some(PAGE_102),
        top.clone(),
        ew_schema::Endpoint::Junction(j),
    );
    f.route = vec![pt(0, -MM10), pt(0, 2 * MM10)];
    let mut one = connection(
        b1,
        Some(PAGE_102),
        ew_schema::Endpoint::Junction(j),
        one_end.clone(),
    );
    one.route = vec![pt(0, 2 * MM10), pt(MM10, 2 * MM10)];
    let mut two = connection(
        b2,
        Some(PAGE_102),
        ew_schema::Endpoint::Junction(j),
        two_end.clone(),
    );
    two.route = vec![pt(0, 2 * MM10), pt(-MM10, 2 * MM10)];
    let mut star = junction(j, PAGE_102, vec![feed, b1, b2]);
    star.at = pt(0, 2 * MM10);
    let model = mini_model_with(|r| {
        r.push(Record::Connection(f.clone()));
        r.push(Record::Connection(one.clone()));
        r.push(Record::Connection(two.clone()));
        r.push(Record::Junction(star.clone()));
    });
    let model = with_wire_values(
        &model,
        (&top, &one_end),
        300,
        Some("BU"),
        [Some("bare"), Some("ring_lug")],
    );
    let model = with_wire_values(
        &model,
        (&top, &two_end),
        500,
        Some("RD"),
        [Some("ring_lug"), Some("bare")],
    );
    let mut e = engine(model);
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("F"))).unwrap();
    let dev: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    let (upper, lower) = (cp(dev, 0), cp(dev, 1));
    let colour = |c: &str| Some(format!("[\"{c}\"]"));
    assert_eq!(
        wire_seen(e.model(), &lower, &one_end),
        Some((None, colour("BU"), [None, Some("ring_lug".into())]))
    );
    assert_eq!(
        wire_seen(e.model(), &lower, &two_end),
        Some((None, colour("RD"), [None, Some("bare".into())]))
    );
    // Made from both wires, the feed arm's wire takes the values of the first by ID, the one to -T1:1.
    assert_eq!(
        wire_seen(e.model(), &top, &upper),
        Some((None, colour("BU"), [Some("bare".into()), None]))
    );
}

/// A symbol dropped on the shared run of two wires of one pin (docs/design/06a-drafting.md §3.4) is refused in words:
/// cut, the other wire would run on through its pins.
#[test]
fn place_on_a_shared_run_is_refused_in_words() {
    let (one, two): (ew_ids::Id<Connection>, ew_ids::Id<Connection>) = (id(0x4100), id(0x4101));
    let mut a = connection(one, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    a.route = vec![pt(0, -MM10), pt(0, 2 * MM10)];
    let mut b = connection(two, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 2));
    b.route = vec![pt(0, -MM10), pt(0, 2 * MM10), pt(MM10, 2 * MM10)];
    let model = mini_model_with(|r| {
        r.push(Record::Connection(a.clone()));
        r.push(Record::Connection(b.clone()));
    });
    let mut e = engine(model);
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("F")));
    assert!(
        matches!(&r, Err(ew_commands::CmdError::Rejected { text, .. }) if text.english().contains("two wires run here")),
        "{r:?}"
    );
    assert_eq!((&*row(&e, one), &*row(&e, two)), (&a, &b), "nothing changed");
}

/// A wire that a `connect` hint made, so without a route, on page 102. Device A of `SYM_TWO` stands at
/// (0, 0) (CP 1 at (0, 10 mm), leaving down); device B at `b_at` with the hint from its CP 0 (leaving up) to A's CP 1.
/// Returns the engine, the wire and the functions of A and B.
fn hinted_wire(
    b_at: Pt2,
) -> (
    Engine,
    ew_ids::Id<Connection>,
    ew_ids::Id<Function>,
    ew_ids::Id<Function>,
) {
    hinted_wire_in(mini_model(), b_at)
}

/// [`hinted_wire`] in `model`.
fn hinted_wire_in(
    model: Model,
    b_at: Pt2,
) -> (
    Engine,
    ew_ids::Id<Connection>,
    ew_ids::Id<Function>,
    ew_ids::Id<Function>,
) {
    let mut e = engine(model);
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("K"))).unwrap();
    let fa: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    let mut cmd = place(PAGE_102, b_at, new_device("K"));
    cmd.connect = vec![ConnectHint {
        route: Vec::new(),
        cp: 0,
        to: EndpointParam::Cp { function: fa, idx: 1 },
    }];
    let r = e.execute(&cmd).unwrap();
    let fb: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    let wires: Vec<ew_ids::Id<Connection>> = created(&r, Kind::Connection);
    assert_eq!(wires.len(), 1);
    let w = row(&e, wires[0]);
    // The hint's wire stores its straight run (none for ends off one line); cleared here, it is the wire
    // without a route.
    assert_eq!((w.a.clone(), w.b.clone()), (cp(fb, 0), cp(fa, 1)));
    assert!(w.route.is_empty() || w.route.len() == 2, "a straight run or none");
    e.execute(&ew_commands::commands::RouteConnection {
        connection: wires[0],
        route: Vec::new(),
    })
    .expect("the route cleared");
    (e, wires[0], fa, fb)
}

/// `place` dropped a symbol on the hinted wire `wire`, which has no
/// route. An unrouted wire has no wire geometry (it is drawn as the dashed straight line between its ends), so
/// normaliser 7 does not split it: no new part, and the wire is as it was.
fn assert_not_split(e: &Engine, r: &Receipt, wire: ew_ids::Id<Connection>, before: &Connection) {
    assert!(
        created::<Connection>(r, Kind::Connection).is_empty(),
        "no new part"
    );
    assert_eq!(*row(e, wire), *before);
}

#[test]
fn a_two_pin_symbol_or_a_terminal_dropped_on_an_unrouted_wire_does_not_split_it() {
    // The unrouted wire's straight line runs up from B's CP 0 at (0, 6G) to A's CP 1 at (0, 10 mm).
    let terminal = PlaceTarget::NewTerminal {
        strip: DEV_X1031,
        designation: ident("9"),
        seq: None,
        part: None,
        part_variant: None,
    };
    for target in [new_device("F"), terminal] {
        let (mut e, wire, _, _) = hinted_wire(pt(0, 6 * G));
        let before = (*row(&e, wire)).clone();
        let r = e.execute(&place(PAGE_102, pt(0, 2 * G), target)).unwrap();
        assert_not_split(&e, &r, wire, &before);
    }
}

#[test]
fn an_unrouted_wire_is_split_nowhere() {
    // B at (4G, 6G): the retired provisional path drew the wire up to the corner (4G, 10 mm), then left to A's CP 1 at
    // (0, 10 mm). Neither leg is a wire now: a drop on either splits nothing.
    for at in [pt(0, 2 * G), pt(4 * G, 2 * G)] {
        let (mut e, wire, _, _) = hinted_wire(pt(4 * G, 6 * G));
        let before = (*row(&e, wire)).clone();
        let r = e.execute(&place(PAGE_102, at, new_device("F"))).unwrap();
        assert_not_split(&e, &r, wire, &before);
    }
}

#[test]
fn a_routed_wire_drawn_on_the_line_of_a_wire_without_a_route_is_split_first() {
    // A routed wire along x = 0 from (0, 10 mm) to (0, 6G), with an ID above every minted one, under the hinted wire.
    let routed: ew_ids::Id<Connection> = id(u128::MAX - 1);
    let mut original = connection(routed, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    original.route = vec![pt(0, MM10), pt(0, 6 * G)];
    let model = mini_model_with(|r| r.push(Record::Connection(original.clone())));
    let (mut e, hinted, _, _) = hinted_wire_in(model, pt(0, 6 * G));
    assert!(hinted < routed);
    let before = (*row(&e, hinted)).clone();
    let r = e
        .execute(&place(PAGE_102, pt(0, 2 * G), new_device("F")))
        .unwrap();
    let f: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    assert_eq!(*row(&e, hinted), before, "the wire without a route stays");
    let first = row(&e, routed);
    assert_eq!(
        (first.b.clone(), first.route.clone()),
        (cp(f, 0), vec![pt(0, MM10), pt(0, 2 * G)])
    );
    let wires: Vec<ew_ids::Id<Connection>> = created(&r, Kind::Connection);
    assert_eq!(wires.len(), 1);
    let second = row(&e, wires[0]);
    assert_eq!(
        (second.a.clone(), second.b.clone(), second.route.clone()),
        (cp(f, 1), cp(FN_T1, 1), vec![pt(0, 2 * G + MM10), pt(0, 6 * G)])
    );
}

// ---------------------------------------------------------------------------------------------------------
// rep.move

fn mv(reps: Vec<ew_ids::Id<Representation>>, delta: Pt2) -> MoveReps {
    MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        steps: None,
        reps,
        delta,
        page: None,
        into: None,
        keep: None,
    }
}

/// The mini model with a routed wire between the representations of `FN_102F2` and `FN_T1`.
fn routed_mini() -> Model {
    mini_model_with(|records| {
        for rec in records {
            if let Record::Connection(c) = rec {
                if c.id == CON_W29 {
                    c.route = vec![pt(0, 0), pt(G, 0), pt(G, 3 * G), pt(2 * G, 3 * G)];
                }
            }
        }
    })
}

#[test]
fn move_translates_the_whole_route_when_both_ends_move() {
    let mut e = engine(routed_mini());
    let delta = pt(G, 2 * G);
    let r = e.execute(&mv(vec![REP_102F2, REP_T1], delta)).unwrap();
    assert_eq!(r.outcome.primary, None);
    assert_eq!(row(&e, REP_102F2).pos, delta);
    assert_eq!(row(&e, REP_T1).pos, delta);
    assert_eq!(row(&e, REP_102G1).pos, pt0(), "other representations stay");
    assert_eq!(
        row(&e, CON_W29).route,
        vec![pt(G, 2 * G), pt(2 * G, 2 * G), pt(2 * G, 5 * G), pt(3 * G, 5 * G)]
    );
}

#[test]
fn move_follows_the_end_when_one_end_moves() {
    let mut e = engine(routed_mini());
    e.execute(&mv(vec![REP_102F2], pt(0, G))).unwrap();
    assert_eq!(
        row(&e, CON_W29).route,
        vec![pt(0, G), pt(G, G), pt(G, 3 * G), pt(2 * G, 3 * G)]
    );
    // The end at B follows too, keeping its neighbour orthogonal.
    let mut e = engine(routed_mini());
    e.execute(&mv(vec![REP_T1], pt(G, 0))).unwrap();
    assert_eq!(
        row(&e, CON_W29).route,
        vec![pt(0, 0), pt(G, 0), pt(G, 3 * G), pt(3 * G, 3 * G)]
    );
}

#[test]
fn move_across_pages_moves_wires_with_both_ends_and_renumbers() {
    let mut e = engine(mini_model());
    let placed = e.execute(&place(PAGE_102, pt(0, 0), new_device("F"))).unwrap();
    let new_dev: ew_ids::Id<Device> = created(&placed, Kind::Device)[0];
    assert_eq!(row(&e, new_dev).tag.counter, Some(1));
    e.execute(&MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        steps: None,
        reps: vec![REP_101F1, REP_IP_101],
        delta: pt0(),
        page: Some(PAGE_102),
        into: None,
        keep: None,
    })
    .unwrap();
    assert_eq!(row(&e, REP_101F1).page, PAGE_102);
    assert_eq!(row(&e, REP_IP_101).page, PAGE_102);
    assert_eq!(row(&e, CON_W11A).page, Some(PAGE_102));
    assert_eq!(
        row(&e, DEV_101F1).tag.counter,
        Some(3),
        "FR-NUM-029: the moved device renumbers"
    );
    assert_eq!(
        row(&e, new_dev).tag.counter,
        Some(1),
        "the device that stayed keeps its counter"
    );
}

#[test]
fn move_across_pages_rejects_a_wire_with_one_end_left_behind() {
    let mut e = engine(mini_model());
    let cmd = MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        steps: None,
        reps: vec![REP_101F1],
        delta: pt0(),
        page: Some(PAGE_102),
        into: None,
        keep: None,
    };
    rejected(e.execute(&cmd));
    // A wire to a junction stays behind as well.
    let cmd = MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        steps: None,
        reps: vec![REP_102G1],
        delta: pt0(),
        page: Some(PAGE_101),
        into: None,
        keep: None,
    };
    rejected(e.execute(&cmd));
    assert_eq!(e.model().rev().0, 0);
}

#[test]
fn move_rejects_empty_lists_and_unknown_references() {
    let mut e = engine(mini_model());
    rejected(e.execute(&mv(vec![], pt(G, 0))));
    not_found(e.execute(&mv(vec![id(0x999)], pt(G, 0))));
    not_found(e.execute(&MoveReps {
        routes: Vec::new(),
        connect: Vec::new(),
        items: Vec::new(),
        steps: None,
        reps: vec![REP_102F2],
        delta: pt0(),
        page: Some(id(0x998)),
        into: None,
        keep: None,
    }));
}

#[test]
fn move_changes_only_the_position_without_wires() {
    let mut e = engine(mini_model());
    let before = row(&e, REP_102F2_AUX);
    e.execute(&mv(vec![REP_102F2_AUX], pt(5 * G, -G))).unwrap();
    let mut expected = (*before).clone();
    expected.pos = pt(5 * G, -G);
    assert_eq!(*row(&e, REP_102F2_AUX), expected);
}

// ---------------------------------------------------------------------------------------------------------
// rep.transform

fn transform(reps: Vec<ew_ids::Id<Representation>>, rotate: u8, mirror: bool) -> TransformReps {
    TransformReps {
        reps,
        rotate,
        mirror,
        variant: None,
    }
}

/// The mini model with `REP_102F2` drawn by the two-CP symbol at the origin and a vertical wire at its
/// CP 1.
fn two_cp_mini() -> Model {
    mini_model_with(|records| {
        for rec in records.iter_mut() {
            if let Record::Representation(r) = rec {
                if r.id == REP_102F2 {
                    r.symbol = SYM_TWO;
                }
            }
        }
        let mut wire = connection(id(0x4101), Some(PAGE_102), cp(FN_102F2, 1), cp(FN_T1, 2));
        wire.route = vec![pt(0, MM10), pt(0, 3 * MM10)];
        records.push(Record::Connection(wire));
    })
}

#[test]
fn transform_composes_orientation_and_sets_the_variant() {
    let mut e = engine(mini_model());
    let mut cmd = transform(vec![REP_102G1], 1, true);
    cmd.variant = Some(3);
    let r = e.execute(&cmd).unwrap();
    assert_eq!(r.outcome.primary, None);
    let rep = row(&e, REP_102G1);
    assert_eq!(rep.orient, Orient2::R0.then(Orient2::R90).then(Orient2::M0));
    assert_eq!(rep.orient, Orient2::M270);
    assert_eq!(rep.variant, 3);
    // A second turn composes with the stored orientation.
    e.execute(&transform(vec![REP_102G1], 0, false)).unwrap();
    assert_eq!(row(&e, REP_102G1).orient, Orient2::M270);
    e.execute(&transform(vec![REP_102G1], 1, false)).unwrap();
    assert_eq!(row(&e, REP_102G1).orient, Orient2::M270.then(Orient2::R90));
}

#[test]
fn transform_makes_the_route_follow_the_moved_cp() {
    let mut e = engine(two_cp_mini());
    e.execute(&transform(vec![REP_102F2], 1, false)).unwrap();
    assert_eq!(row(&e, REP_102F2).orient, Orient2::R90);
    // CP 1 at (0, 10 mm) turns to (-10 mm, 0): a displacement of (-10 mm, -10 mm). The far end stays, so the
    // vertical segment keeps its axis with a dog-leg at the grid y nearest the middle; the CP now leaves left, so the
    // wire leaves it left for one grid step and turns down there (FT-2209: it ran down across the CP's side).
    let ym = grid().snap_point(ew_units::Nm(3 * MM10 / 2)).expect("in range").0;
    let step = grid()
        .at(grid().snap(ew_units::Nm(-MM10)) - 1)
        .expect("in range")
        .0;
    assert_eq!(
        row(&e, id::<Connection>(0x4101)).route,
        vec![
            pt(-MM10, 0),
            pt(step, 0),
            pt(step, ym),
            pt(0, ym),
            pt(0, 3 * MM10)
        ]
    );
}

/// A turned symbol does not jump onto its neighbour, as it did when turned about its insertion point. It turns about the grid point
/// nearest the middle of its body, its wire follows its connection point, and four quarter turns bring it back.
#[test]
fn a_turned_symbol_keeps_the_middle_of_its_body_and_four_turns_bring_it_back() {
    let (p, mut records, _) = mini_project_parts();
    for rec in records.iter_mut() {
        if let Record::Representation(r) = rec
            && r.id == REP_102F2
        {
            r.symbol = SYM_TWO;
        }
    }
    let mut wire = connection(id(0x4101), Some(PAGE_102), cp(FN_102F2, 1), cp(FN_T1, 2));
    wire.route = vec![pt(0, MM10), pt(0, 3 * MM10)];
    records.push(Record::Connection(wire));
    // A body four positions wide and one high, as a cylinder lies, its insertion point at its top left corner.
    let (w, h) = (4 * G, G);
    let mut lib = library();
    for d in &mut lib {
        if let ew_schema::LibDocument::Symbol(s) = d
            && s.id == SYM_TWO
        {
            s.item.graphics = vec![
                serde_json::from_value(serde_json::json!({"rect": {"rect": [[0, 0], [w, h]]}}))
                    .expect("a rectangle"),
            ];
        }
    }
    let mut e = engine(Model::from_records(p, records, lib).expect("valid model"));
    let middle = |e: &Engine| {
        let r = row(e, REP_102F2);
        let (a, b) = (r.pos + r.orient.apply(pt(0, 0)), r.pos + r.orient.apply(pt(w, h)));
        ((a.x.0 + b.x.0) / 2, (a.y.0 + b.y.0) / 2)
    };
    // Half a step, rounded up: the QET grid's step is a third of a whole number of nanometres.
    let half = (grid().at(1).expect("a step").0 - grid().at(0).expect("the origin").0 + 1) / 2;
    let start = (row(&e, REP_102F2).pos, row(&e, REP_102F2).orient);
    let before = middle(&e);
    e.execute(&transform(vec![REP_102F2], 1, false)).unwrap();
    let after = middle(&e);
    assert!(
        (after.0 - before.0).abs() <= half && (after.1 - before.1).abs() <= half,
        "the body's middle stays within half a grid step: {before:?} to {after:?}"
    );
    let r = row(&e, REP_102F2);
    assert_eq!(
        row(&e, id::<Connection>(0x4101)).route.first(),
        Some(&(r.pos + r.orient.apply(pt(0, MM10)))),
        "the wire follows connection point 1"
    );
    for _ in 0..3 {
        e.execute(&transform(vec![REP_102F2], 1, false)).unwrap();
    }
    assert_eq!(
        (row(&e, REP_102F2).pos, row(&e, REP_102F2).orient),
        start,
        "back where it stood"
    );
}

#[test]
fn transform_without_cp_geometry_leaves_routes_alone() {
    let mut e = engine(routed_mini());
    let before = kinds(e.model(), Kind::Connection);
    e.execute(&transform(vec![REP_102F2, REP_T1], 2, true)).unwrap();
    assert_eq!(kinds(e.model(), Kind::Connection), before);
}

#[test]
fn transform_rejects_empty_lists_and_bad_rotations() {
    let mut e = engine(mini_model());
    rejected(e.execute(&transform(vec![], 1, false)));
    rejected(e.execute(&transform(vec![REP_102G1], 4, false)));
    not_found(e.execute(&transform(vec![id(0x997)], 1, false)));
    assert_eq!(e.model().rev().0, 0);
}

// ---------------------------------------------------------------------------------------------------------
// terminal.add

#[test]
fn add_terminals_defaults_the_sequence_numbers() {
    let mut e = engine(mini_model());
    let mut with_text = terminal_spec("4", None);
    with_text.function_text = ew_mltext::MlText::neutral("2+");
    with_text.rail_bonded = true;
    let r = e
        .execute(&add_terminals(
            DEV_X1031,
            vec![with_text.clone(), terminal_spec("5", None)],
        ))
        .unwrap();
    let devs: Vec<ew_ids::Id<Device>> = created(&r, Kind::Device);
    let fns: Vec<ew_ids::Id<Function>> = created(&r, Kind::Function);
    assert_eq!((devs.len(), fns.len()), (2, 2));
    assert_eq!(primary::<Device>(&r), devs[0]);
    let mut t4 = terminal(devs[0], DEV_X1031, 4, "4");
    t4.tag.counter = Some(4);
    t4.function_text = ew_mltext::MlText::neutral("2+");
    t4.aspects.terminal.as_mut().unwrap().rail_bonded = true;
    assert_eq!(*row(&e, devs[0]), t4);
    let mut t5 = terminal(devs[1], DEV_X1031, 5, "5");
    t5.tag.counter = Some(5);
    assert_eq!(*row(&e, devs[1]), t5);
    assert_eq!(
        *row(&e, fns[0]),
        function(fns[0], devs[0], FNDEF_TERMINAL, ew_schema::FnRole::Main)
    );
}

#[test]
fn add_terminals_starts_at_one_in_an_empty_strip_and_keeps_explicit_sequences() {
    let mut e = engine(mini_model());
    let mut cmd = create("X");
    cmd.counter = Some(2000);
    cmd.strip = strip(DEV_X1031, "X", 1).aspects.strip;
    let strip_id: ew_ids::Id<Device> = primary(&e.execute(&cmd).unwrap());
    let r = e
        .execute(&add_terminals(
            strip_id,
            vec![terminal_spec("A", Some(10)), terminal_spec("B", None)],
        ))
        .unwrap();
    let devs: Vec<ew_ids::Id<Device>> = created(&r, Kind::Device);
    let seq = |d: ew_ids::Id<Device>| row(&e, d).aspects.terminal.clone().unwrap().seq;
    assert_eq!((seq(devs[0]), seq(devs[1])), (10, 1));
    // The tag carries the strip's letter and the sequence number.
    assert_eq!(row(&e, devs[0]).tag.letter, ident("X"));
    assert_eq!(row(&e, devs[0]).tag.counter, Some(10));
}

#[test]
fn add_terminals_rejections() {
    let mut e = engine(mini_model());
    rejected(e.execute(&add_terminals(DEV_102F2, vec![terminal_spec("9", None)])));
    rejected(e.execute(&add_terminals(DEV_X1031, vec![])));
    // Designation of an existing terminal.
    rejected(e.execute(&add_terminals(DEV_X1031, vec![terminal_spec("2", None)])));
    // Designation twice in the list.
    rejected(e.execute(&add_terminals(
        DEV_X1031,
        vec![terminal_spec("7", None), terminal_spec("7", None)],
    )));
    // Sequence number in use.
    rejected(e.execute(&add_terminals(DEV_X1031, vec![terminal_spec("8", Some(2))])));
    not_found(e.execute(&add_terminals(id(0x996), vec![terminal_spec("8", None)])));
    assert_eq!(e.model().rev().0, 0);
}

// ---------------------------------------------------------------------------------------------------------
// cable.create and conductor.add

fn cable_cmd(cores: &[&str]) -> CreateCable {
    CreateCable {
        letter: ident("W"),
        counter: None,
        parts: vec![],
        function_text: Default::default(),
        structure: Default::default(),
        cable: Cable::default(),
        conductors: cores.iter().map(|c| conductor_spec(c)).collect(),
        copies: vec![],
        frozen_tag: None,
    }
}

#[test]
fn create_cable_creates_conductors_in_order() {
    let mut e = engine(mini_model());
    let mut cmd = cable_cmd(&["1", "2", "SH"]);
    cmd.counter = Some(5);
    cmd.conductors[2].shield = true;
    cmd.conductors[1].pair = Some(1);
    let r = e.execute(&cmd).unwrap();
    let id: ew_ids::Id<Device> = primary(&r);
    let mut expected = expected_device(id, "W", Some(5));
    expected.aspects.cable = Some(Cable::default());
    assert_eq!(*row(&e, id), expected);
    let conductors: Vec<ew_ids::Id<Conductor>> = created(&r, Kind::Conductor);
    assert_eq!(conductors.len(), 3);
    assert_eq!(*row(&e, conductors[0]), conductor(conductors[0], id, "1"));
    let mut c2 = conductor(conductors[1], id, "2");
    c2.pair = Some(1);
    assert_eq!(*row(&e, conductors[1]), c2);
    let mut c3 = conductor(conductors[2], id, "SH");
    c3.shield = true;
    assert_eq!(*row(&e, conductors[2]), c3);
    assert!(
        e.model()
            .table::<Function>()
            .iter()
            .all(|(_, f)| f.device != Some(id))
    );
}

#[test]
fn create_cable_letter_defaults_to_w_and_rejects_duplicate_cores() {
    let cmd: CreateCable = serde_json::from_value(serde_json::json!({})).unwrap();
    assert_eq!(cmd.letter, ident("W"));
    let mut e = engine(mini_model());
    rejected(e.execute(&cable_cmd(&["1", "2", "1"])));
    assert_eq!(e.model().rev().0, 0);
    // No conductors is fine.
    let r = e.execute(&cable_cmd(&[])).unwrap();
    assert_eq!(r.created.len(), 1);
}

/// The wires a conductor lists become its core in the creating transaction (the Cable form makes the cable
/// and puts the wires in it in one step); a wire listed twice is refused and nothing changes.
#[test]
fn create_cable_makes_the_listed_wires_its_cores() {
    let wire: ew_ids::Id<Connection> = id(0x4100);
    let model = mini_model_with(|r| {
        r.push(Record::Connection(connection(
            wire,
            Some(PAGE_102),
            cp(FN_102G1, 0),
            cp(FN_T1, 1),
        )))
    });
    let mut e = engine(model);
    let mut twice = cable_cmd(&["BN", "BU"]);
    twice.conductors[0].wires = vec![wire];
    twice.conductors[1].wires = vec![wire];
    rejected(e.execute(&twice));
    assert_eq!(e.model().rev().0, 0);
    let mut cmd = cable_cmd(&["BN", "BU"]);
    cmd.conductors[1].wires = vec![wire];
    let r = e.execute(&cmd).unwrap();
    let conductors: Vec<ew_ids::Id<Conductor>> = created(&r, Kind::Conductor);
    assert_eq!(row(&e, wire).kind, ConnectionKind::Core(conductors[1]));
}

/// The wires of each page with their marks: per wire-marker item of the cable's pages, the connections it lists.
fn marks_on(e: &Engine, page: ew_ids::Id<ew_schema::Page>) -> Vec<Vec<ew_ids::Id<Connection>>> {
    e.model()
        .table::<ew_schema::PageItem>()
        .iter()
        .filter(|(_, i)| i.page == page)
        .filter_map(|(_, i)| i.kind.wire_marker().map(|m| m.connections.clone()))
        .collect()
}

/// Wires made a cable's cores get the cable's mark on their page in the same step, one per page they lie on,
/// over the wires that run side by side in the order the line crosses them; a core added later on a page with a mark
/// joins that mark.
#[test]
fn a_cable_made_from_wires_gets_its_mark_on_each_page() {
    let mm = |x: i64, y: i64| Pt2::new(ew_units::Nm(x * 1_000_000), ew_units::Nm(y * 1_000_000));
    let routed = |n: u128, page, x: i64| {
        let (a, b) = if page == PAGE_101 {
            (cp(FN_101F1, 0), cp(FN_IP_101, 0))
        } else {
            (cp(FN_102G1, 0), cp(FN_T1, 1))
        };
        let mut c = connection(id(n), Some(page), a, b);
        c.route = vec![mm(x, 20), mm(x, 60)];
        Record::Connection(c)
    };
    let model = mini_model_with(|r| {
        r.push(routed(0x4101, PAGE_102, 48));
        r.push(routed(0x4102, PAGE_102, 40));
        r.push(routed(0x4103, PAGE_101, 40));
        r.push(routed(0x4104, PAGE_102, 56));
    });
    let mut e = engine(model);
    let mut cmd = cable_cmd(&["BN", "BU", "GNYE"]);
    cmd.conductors[0].wires = vec![id(0x4101)];
    cmd.conductors[1].wires = vec![id(0x4102)];
    cmd.conductors[2].wires = vec![id(0x4103)];
    let r = e.execute(&cmd).unwrap();
    assert_eq!(
        marks_on(&e, PAGE_102),
        [vec![id(0x4102), id(0x4101)]],
        "left to right"
    );
    assert_eq!(marks_on(&e, PAGE_101), [vec![id(0x4103)]]);
    // A fourth core on the first page joins its mark.
    let cable: ew_ids::Id<Device> = primary(&r);
    let mut more = conductor_spec("BK");
    more.wires = vec![id(0x4104)];
    e.execute(&AddConductors {
        cable,
        conductors: vec![more],
    })
    .unwrap();
    assert_eq!(marks_on(&e, PAGE_102), [vec![id(0x4102), id(0x4101), id(0x4104)]]);
}

/// Doc 08 §7.2, every core is marked on its page: a core that does not run beside those a mark crosses gets a further
/// mark of the cable, in the same step; one added later joins the mark whose line crosses it, else it gets one more, and
/// one without a route joins the first. The marks there before stay where they stand.
#[test]
fn a_core_no_mark_crosses_gets_a_further_mark() {
    let mm = |x: i64, y: i64| Pt2::new(ew_units::Nm(x * 1_000_000), ew_units::Nm(y * 1_000_000));
    let wire = |n: u128, route: Vec<Pt2>| {
        let mut c = connection(id(n), Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
        c.route = route;
        Record::Connection(c)
    };
    // A sensor's lead: brown and blue go up side by side, black goes down.
    let model = mini_model_with(|r| {
        r.push(wire(0x4101, vec![mm(40, 20), mm(40, 60)]));
        r.push(wire(0x4102, vec![mm(48, 20), mm(48, 60)]));
        r.push(wire(0x4103, vec![mm(40, 80), mm(40, 110)]));
        r.push(wire(0x4104, vec![mm(56, 80), mm(56, 110)]));
        r.push(wire(0x4105, vec![mm(70, 150), mm(70, 170)]));
        r.push(wire(0x4106, Vec::new()));
    });
    let mut e = engine(model);
    let mut cmd = cable_cmd(&["BN", "BU", "BK"]);
    for (spec, n) in cmd.conductors.iter_mut().zip([0x4101, 0x4102, 0x4103]) {
        spec.wires = vec![id(n)];
    }
    let r = e.execute(&cmd).unwrap();
    assert_eq!(
        marks_on(&e, PAGE_102),
        [vec![id(0x4101), id(0x4102)], vec![id(0x4103)]]
    );
    let places = |e: &Engine| -> Vec<Pt2> {
        (e.model().table::<ew_schema::PageItem>().iter())
            .filter(|(_, i)| i.page == PAGE_102)
            .filter_map(|(_, i)| i.kind.wire_marker().map(|m| m.at))
            .collect()
    };
    let before = places(&e);
    let cable: ew_ids::Id<Device> = primary(&r);
    let more = [("1", 0x4104), ("2", 0x4105), ("3", 0x4106)].map(|(core, n)| {
        let mut c = conductor_spec(core);
        c.wires = vec![id(n)];
        c
    });
    e.execute(&AddConductors {
        cable,
        conductors: more.to_vec(),
    })
    .unwrap();
    assert_eq!(
        marks_on(&e, PAGE_102),
        [
            vec![id(0x4101), id(0x4102), id(0x4106)],
            vec![id(0x4103), id(0x4104)],
            vec![id(0x4105)]
        ]
    );
    assert_eq!(places(&e)[..2], before[..]);
}

/// A cable part with the cores `cores` of 1.5 mm² (`GNYE` green-yellow, the others their own code as colour).
fn cable_part(item: u128, cores: &[&str]) -> LibCopy<ew_schema::Part> {
    let mut c = lib_part(0x7700, item, &format!("CAB-{item}"));
    c.item.kind = ew_schema::PartKind::Cable;
    c.item.sections.cable_cores = cores
        .iter()
        .map(|k| {
            serde_json::from_value(serde_json::json!({
                "core": k,
                "colour": if *k == "GNYE" { serde_json::json!(["GN", "YE"]) } else { serde_json::json!([k]) },
                "csa": "1.5",
            }))
            .unwrap()
        })
        .collect();
    c
}

/// Wires made a cable's cores by `fields.set_many` (Connect cores…) get the cable's mark on their page, as
/// the Cable form's do; a wire set back to a plain wire leaves the mark, and the mark goes with its last core.
#[test]
fn a_wire_made_a_core_by_its_kind_gets_the_mark_and_leaves_it_again() {
    let mm = |x: i64, y: i64| Pt2::new(ew_units::Nm(x * 1_000_000), ew_units::Nm(y * 1_000_000));
    let routed = |n: u128, x: i64| {
        let mut c = connection(id(n), Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
        c.route = vec![mm(x, 20), mm(x, 60)];
        Record::Connection(c)
    };
    let model = mini_model_with(|r| {
        r.push(routed(0x4121, 40));
        r.push(routed(0x4122, 48));
    });
    let mut e = engine(model);
    let cable: ew_ids::Id<Device> = primary(&e.execute(&cable_cmd(&["BN", "BU"])).unwrap());
    let mut cores: Vec<(String, ew_ids::Id<Conductor>)> = e
        .model()
        .table::<Conductor>()
        .iter()
        .filter(|(_, c)| c.cable == cable)
        .map(|(i, c)| (c.core.as_str().to_owned(), *i))
        .collect();
    cores.sort();
    assert!(marks_on(&e, PAGE_102).is_empty(), "no wire, no mark");
    let kind = |k: ConnectionKind| serde_json::to_value(k).unwrap();
    let set = |e: &mut Engine, edits: Vec<(u128, serde_json::Value)>| {
        let edits: Vec<_> = edits
            .into_iter()
            .map(|(w, v)| serde_json::json!({"kind": "connection", "targets": [id::<Connection>(w).to_string()], "path": "kind", "value": v}))
            .collect();
        e.execute(&AnyCommand {
            name: "fields.set_many".into(),
            params: serde_json::json!({ "edits": edits }),
        })
        .expect("fields.set_many");
    };
    set(
        &mut e,
        vec![
            (0x4121, kind(ConnectionKind::Core(cores[0].1))),
            (0x4122, kind(ConnectionKind::Core(cores[1].1))),
        ],
    );
    assert_eq!(
        marks_on(&e, PAGE_102),
        [vec![id(0x4121), id(0x4122)]],
        "one mark over both"
    );
    set(&mut e, vec![(0x4121, kind(ConnectionKind::Wire))]);
    assert_eq!(
        marks_on(&e, PAGE_102),
        [vec![id(0x4122)]],
        "the wire left the mark"
    );
    set(&mut e, vec![(0x4122, kind(ConnectionKind::Wire))]);
    assert!(marks_on(&e, PAGE_102).is_empty(), "no core left, no mark");
}

/// A part given to a cable that exists sets its cores from the part: a wire's core keeps its wire and takes
/// the part's designation, cross-section and colour; the cores the cable lacks are added. A part with fewer cores than
/// the cable has wires is refused and nothing changes.
#[test]
fn a_part_given_to_a_cable_sets_its_cores() {
    let wires = [id::<Connection>(0x4111), id(0x4112)];
    let (p, mut records, _) = mini_project_parts();
    for (n, w) in wires.iter().enumerate() {
        records.push(Record::Connection(connection(
            *w,
            Some(PAGE_102),
            cp(FN_102G1, 0),
            cp(FN_T1, u16::try_from(n).unwrap()),
        )));
    }
    let mut lib = library();
    lib.extend(
        [
            cable_part(1, &["BN", "BU", "GNYE"]),
            cable_part(2, &["BN"]),
            cable_part(3, &["BN", "GNYE"]),
        ]
        .map(ew_schema::LibDocument::Part),
    );
    let mut e = engine(Model::from_records(p, records, lib).expect("valid model"));
    let mut cmd = cable_cmd(&["1", "2"]);
    cmd.conductors[0].wires = vec![wires[0]];
    cmd.conductors[1].wires = vec![wires[1]];
    let cable: ew_ids::Id<Device> = primary(&e.execute(&cmd).unwrap());
    let assign = |item| ew_commands::commands::AssignPart {
        devices: vec![cable],
        part: lib_part_id(0x7700, item),
        copies: vec![],
        mode: ew_commands::commands::AssignModeParam::ReplaceAll,
        from: None,
        added: None,
        qty: None,
        variant: None,
        on_rail: Default::default(),
        take_off: Vec::new(),
    };
    let rev = e.model().rev();
    rejected(e.execute(&assign(2)));
    // Doc 08 §7.2.1: a wire whose potential does not say PE no longer lands on a green-yellow core.
    rejected(e.execute(&assign(3)));
    assert_eq!(e.model().rev(), rev, "too few non-PE cores: nothing changes");
    e.execute(&assign(1)).unwrap();
    let cores = |e: &Engine| {
        let mut out: Vec<(String, String)> = e
            .model()
            .table::<Conductor>()
            .iter()
            .filter(|(_, c)| c.cable == cable)
            .map(|(_, c)| {
                let csa = serde_json::to_value(&c.csa).unwrap().to_string();
                (c.core.as_str().to_owned(), csa)
            })
            .collect();
        out.sort();
        out
    };
    let csa = "\"1.5\"".to_owned();
    assert_eq!(
        cores(&e),
        [
            ("BN".to_owned(), csa.clone()),
            ("BU".to_owned(), csa.clone()),
            ("GNYE".to_owned(), csa)
        ]
    );
    let core_of = |w: ew_ids::Id<Connection>| match row(&e, w).kind {
        ConnectionKind::Core(k) => row(&e, k).core.as_str().to_owned(),
        ref other => panic!("{other:?}"),
    };
    assert_eq!(
        (core_of(wires[0]), core_of(wires[1])),
        ("BN".to_owned(), "BU".to_owned())
    );
}

#[test]
fn add_conductors_extends_a_cable() {
    let mut e = engine(mini_model());
    let mut shield = conductor_spec("SH2");
    shield.shield = true;
    let r = e
        .execute(&AddConductors {
            cable: DEV_3W1,
            conductors: vec![conductor_spec("C"), shield],
        })
        .unwrap();
    let ids: Vec<ew_ids::Id<Conductor>> = created(&r, Kind::Conductor);
    assert_eq!(ids.len(), 2);
    assert_eq!(primary::<Conductor>(&r), ids[0]);
    assert_eq!(*row(&e, ids[0]), conductor(ids[0], DEV_3W1, "C"));
    let mut sh = conductor(ids[1], DEV_3W1, "SH2");
    sh.shield = true;
    assert_eq!(*row(&e, ids[1]), sh);
    assert!(maybe_row(&e, COND_A).is_some());
}

#[test]
fn add_conductors_rejections() {
    let mut e = engine(mini_model());
    let add = |cable, cores: &[&str]| AddConductors {
        cable,
        conductors: cores.iter().map(|c| conductor_spec(c)).collect(),
    };
    rejected(e.execute(&add(DEV_102F2, &["C"])));
    rejected(e.execute(&add(DEV_3W1, &["A"])));
    rejected(e.execute(&add(DEV_3W1, &["C", "C"])));
    rejected(e.execute(&add(DEV_3W1, &[])));
    not_found(e.execute(&add(id(0x995), &["C"])));
    assert_eq!(e.model().rev().0, 0);
}

// ---------------------------------------------------------------------------------------------------------
// rep.set_anchor_policy

/// The anchor override of a representation.
fn anchor_of(e: &Engine, rep: ew_ids::Id<Representation>) -> Option<AnchorPolicy> {
    e.model()
        .table::<Representation>()
        .get(&rep)
        .expect("representation")
        .anchor
        .clone()
}

/// The anchor policy of the shared symbol copy.
fn symbol_anchor(e: &Engine) -> AnchorPolicy {
    e.model()
        .table::<LibCopy<SymbolDef>>()
        .get(&SYM)
        .expect("symbol copy")
        .item
        .anchor
        .clone()
}

fn set_anchor(reps: Vec<ew_ids::Id<Representation>>, anchor: Option<AnchorPolicy>) -> SetAnchorPolicy {
    SetAnchorPolicy { reps, anchor }
}

fn invalid_at<T: std::fmt::Debug>(r: Result<T, CmdError>, at: &str) {
    match r {
        Err(CmdError::InvalidParams { path, .. }) => assert_eq!(path, at),
        other => panic!("expected InvalidParams at {at}, got {other:?}"),
    }
}

#[test]
fn set_anchor_policy_overrides_one_representation_and_undoes() {
    let mut e = engine(mini_model());
    assert_eq!(anchor_of(&e, REP_102F2), None);
    let r = e
        .execute(&set_anchor(vec![REP_102F2], Some(AnchorPolicy::GraphicCentre)))
        .unwrap();
    assert!(r.outcome.notices.is_empty());
    assert_eq!(anchor_of(&e, REP_102F2), Some(AnchorPolicy::GraphicCentre));
    // The symbol copy and the other representations of it keep their policy.
    assert_eq!(symbol_anchor(&e), AnchorPolicy::Origin);
    assert_eq!(anchor_of(&e, REP_101F1), None);
    e.execute(&set_anchor(
        vec![REP_102F2, REP_101F1],
        Some(AnchorPolicy::Origin),
    ))
    .unwrap();
    assert_eq!(anchor_of(&e, REP_102F2), Some(AnchorPolicy::Origin));
    assert_eq!(anchor_of(&e, REP_101F1), Some(AnchorPolicy::Origin));
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(anchor_of(&e, REP_102F2), Some(AnchorPolicy::GraphicCentre));
    assert_eq!(anchor_of(&e, REP_101F1), None);
}

#[test]
fn set_anchor_policy_rejections() {
    let mut e = engine(mini_model());
    invalid_at(
        e.execute(&set_anchor(vec![], Some(AnchorPolicy::Origin))),
        "/reps",
    );
    invalid_at(
        e.execute(&set_anchor(
            vec![REP_102F2, REP_102F2],
            Some(AnchorPolicy::Origin),
        )),
        "/reps/1",
    );
    invalid_at(
        e.execute(&set_anchor(
            vec![REP_102F2],
            Some(AnchorPolicy::Unknown(serde_json::json!("future"))),
        )),
        "/anchor",
    );
    not_found(e.execute(&set_anchor(vec![id(0x999)], Some(AnchorPolicy::GraphicCentre))));
    assert_eq!(e.model().rev().0, 0);
}

#[test]
fn set_anchor_policy_with_the_same_value_changes_nothing() {
    let mut e = engine(mini_model());
    let r = e.execute(&set_anchor(vec![REP_102F2], None));
    assert!(r.map_or(true, |r| r.outcome.notices.is_empty()));
    assert_eq!(anchor_of(&e, REP_102F2), None);
}

#[test]
fn set_anchor_policy_parses_from_json() {
    let mut e = engine(mini_model());
    let cmd = AnyCommand {
        name: "rep.set_anchor_policy".into(),
        params: serde_json::json!({ "reps": [REP_102F2.to_string()], "anchor": "graphic_centre" }),
    };
    e.execute(&cmd).unwrap();
    assert_eq!(anchor_of(&e, REP_102F2), Some(AnchorPolicy::GraphicCentre));
    let cmd = AnyCommand {
        name: "rep.set_anchor_policy".into(),
        params: serde_json::json!({ "reps": [REP_102F2.to_string()], "anchor": { "slot": "tag" } }),
    };
    e.execute(&cmd).unwrap();
    assert!(matches!(anchor_of(&e, REP_102F2), Some(AnchorPolicy::Slot(_))));
    // `null` resets to the symbol copy's policy.
    let cmd = AnyCommand {
        name: "rep.set_anchor_policy".into(),
        params: serde_json::json!({ "reps": [REP_102F2.to_string()], "anchor": null }),
    };
    e.execute(&cmd).unwrap();
    assert_eq!(anchor_of(&e, REP_102F2), None);
}

/// A device placed on a bond's wire cuts it, so its end moves to the device's pin and it no longer joins the bond's
/// two ends: the bond goes in the placing's step, with the notice that says so.
#[test]
fn a_device_placed_on_a_bond_s_wire_ends_the_bond() {
    let wire: ew_ids::Id<Connection> = id(0x4100);
    let bond: ew_ids::Id<ew_schema::Bond> = id(0x4180);
    let mut original = connection(wire, Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
    original.route = vec![pt(0, -MM10), pt(0, 2 * MM10)];
    let model = mini_model_with(|r| {
        r.push(Record::Connection(original.clone()));
        r.push(Record::Bond(ew_schema::Bond {
            id: bond,
            v: 1,
            a: cp(FN_102G1, 0),
            b: cp(FN_T1, 1),
            kind: ew_schema::BondKind::Equipotential,
            via: Some(wire),
            source_ref: None,
            extra: ew_schema::Extra::new(),
        }));
    });
    let mut e = engine(model);
    let r = e.execute(&place(PAGE_102, pt(0, 0), new_device("F"))).unwrap();
    let f: ew_ids::Id<Function> = created(&r, Kind::Function)[0];
    assert_eq!(
        row(&e, wire).b,
        cp(f, 0),
        "the wire's end moved to the device's pin"
    );
    assert!(
        e.model().table::<ew_schema::Bond>().get(&bond).is_none(),
        "a bond is its wire"
    );
    assert!(
        r.outcome
            .notices
            .iter()
            .any(|n| n.english().contains("so the bond is gone")),
        "{:?}",
        r.outcome.notices
    );
}

#[test]
fn delete_cable_converts_cores_to_wires_removes_marks_and_is_undoable() {
    let mm = |x: i64, y: i64| Pt2::new(ew_units::Nm(x * 1_000_000), ew_units::Nm(y * 1_000_000));
    let w1: ew_ids::Id<Connection> = id(0x4101);
    let w2: ew_ids::Id<Connection> = id(0x4102);
    let other_wire: ew_ids::Id<Connection> = id(0x4103);
    let make = |n: u128, x: i64, num: NumberSpec| {
        let mut c = connection(id(n), Some(PAGE_102), cp(FN_102G1, 0), cp(FN_T1, 1));
        c.route = vec![mm(x, 20), mm(x, 60)];
        c.number = num;
        c
    };
    let mut c1 = make(0x4101, 40, NumberSpec::Frozen(ident("W-101")));
    c1.overrides.colour = Some(ew_schema::ColourSpec::one(ew_schema::ColourCode::Iec(
        ew_schema::IecColour::Bu,
    )));
    let c2 = make(0x4102, 48, NumberSpec::Unassigned);
    let c3 = make(0x4103, 56, NumberSpec::Unassigned);
    let model = mini_model_with(|r| {
        r.push(Record::Connection(c1.clone()));
        r.push(Record::Connection(c2.clone()));
        r.push(Record::Connection(c3));
        // An unrelated wire marker on `other_wire` that must remain untouched.
        r.push(Record::PageItem(ew_schema::PageItem {
            id: id(0x4201),
            v: 1,
            page: PAGE_102,
            layer: None,
            kind: ew_schema::PageItemKind::WireMarker(ew_schema::WireMarker {
                connections: vec![other_wire],
                at: mm(56, 40),
                angle: ew_units::Angle2::ZERO,
                fields: vec![ew_schema::MarkerField::Csa],
                tag_at: None,
                extra: Default::default(),
            }),
            extra: Default::default(),
        }));
    });
    let mut e = engine(model);
    let mut cmd = cable_cmd(&["BN", "BU"]);
    cmd.conductors[0].wires = vec![w1];
    cmd.conductors[1].wires = vec![w2];
    let created_res = e.execute(&cmd).unwrap();
    let cable_id: ew_ids::Id<Device> = primary(&created_res);
    let conductors: Vec<ew_ids::Id<Conductor>> = created(&created_res, Kind::Conductor);
    assert_eq!(marks_on(&e, PAGE_102).len(), 2);

    // Deleting the cable converts cores back to wires, deletes conductors & cable-only mark, and keeps other marks.
    e.execute(&DeleteCable { cable: cable_id }).unwrap();
    e.model()
        .integrity_check()
        .expect("integrity check after cable.delete");
    assert!(maybe_row(&e, cable_id).is_none());
    for cond in &conductors {
        assert!(maybe_row(&e, *cond).is_none());
    }
    let w1_after = row(&e, w1);
    assert_eq!(w1_after.kind, ConnectionKind::Wire);
    assert_eq!(w1_after.a, c1.a);
    assert_eq!(w1_after.b, c1.b);
    assert_eq!(w1_after.route, c1.route);
    assert_eq!(w1_after.number, NumberSpec::Frozen(ident("W-101")));
    assert_eq!(w1_after.overrides.colour, c1.overrides.colour);

    let w2_after = row(&e, w2);
    assert_eq!(w2_after.kind, ConnectionKind::Wire);
    assert_eq!(w2_after.route, c2.route);
    assert_eq!(marks_on(&e, PAGE_102), vec![vec![other_wire]]);

    // Undo restores the cable, conductors, core links, and cable mark.
    e.undo(&ew_commands::Origin::Gui).unwrap();
    e.model().integrity_check().expect("integrity check after undo");
    assert!(maybe_row(&e, cable_id).is_some());
    assert_eq!(row(&e, w1).kind, ConnectionKind::Core(conductors[0]));
    assert_eq!(row(&e, w2).kind, ConnectionKind::Core(conductors[1]));
    assert_eq!(marks_on(&e, PAGE_102).len(), 2);
}

#[test]
fn delete_cable_rejects_missing_or_non_cable_device() {
    let mut e = engine(mini_model());
    not_found(e.execute(&DeleteCable { cable: id(0x9999) }));
    rejected(e.execute(&DeleteCable { cable: DEV_102F2 }));
    assert_eq!(e.model().rev().0, 0);
}
