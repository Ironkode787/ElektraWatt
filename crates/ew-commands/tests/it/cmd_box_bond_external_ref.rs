// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `box.black`, `bond.create`, `external_ref.create` and `ip.supply_in`.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::CmdError;
use ew_commands::commands::{
    CreateBond, CreateExternalRef, EndpointParam, KindName, MarkSupplyIn, PlaceBlackBox, PlaceTarget,
    SetFields,
};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_schema::{
    Bond, BondKind, BoxCp, BoxSpec, Dir4, ExternalRef, Extra, FnRole, Function, FunctionKind, Kind,
    Representation,
};
use ew_units::{Orient2, Pt2};

// ---------------------------------------------------------------------------------------------------------
// box.black

fn box_cp(idx: u16, pos: Pt2) -> BoxCp {
    BoxCp {
        idx,
        pos,
        dir: Dir4::Down,
        name: None,
        extra: Extra::new(),
    }
}

fn spec() -> BoxSpec {
    BoxSpec {
        outline: vec![pt(0, 0), pt(4 * G, 0), pt(4 * G, 3 * G), pt(0, 3 * G)],
        cps: vec![box_cp(0, pt(G, 3 * G)), box_cp(1, pt(2 * G, 3 * G))],
        inner: vec![],
        slots: None,
        extra: Extra::new(),
    }
}

fn new_device(letter: &str) -> PlaceTarget {
    PlaceTarget::NewDevice {
        letter: ident(letter),
        fndef: None,
        kind: None,
    }
}

fn black(pos: Pt2, box_: Option<BoxSpec>, target: PlaceTarget) -> PlaceBlackBox {
    PlaceBlackBox {
        copies: Vec::new(),
        positions: None,
        page: PAGE_102,
        symbol: SYM_TWO,
        pos,
        orient: Orient2::R0,
        rep_type: None,
        box_,
        target,
    }
}

#[test]
fn black_box_new_device_creates_function_and_representation() {
    let mut e = engine(mini_model());
    let r = e
        .execute(&black(pt(3 * G, 4 * G), Some(spec()), new_device("A")))
        .expect("box.black");
    let devs: Vec<Id<ew_schema::Device>> = created(&r, Kind::Device);
    let fns: Vec<Id<Function>> = created(&r, Kind::Function);
    let reps: Vec<Id<Representation>> = created(&r, Kind::Representation);
    assert_eq!((devs.len(), fns.len(), reps.len()), (1, 1, 1));
    assert_eq!(primary::<Representation>(&r), reps[0]);
    let f = row(&e, fns[0]);
    assert_eq!(f.kind, FunctionKind::BlackBox);
    assert_eq!(f.role, FnRole::Main);
    assert_eq!(f.device, Some(devs[0]));
    let rep = row(&e, reps[0]);
    assert_eq!(rep.box_, Some(spec()));
    assert_eq!(rep.functions, vec![fns[0]]);
    assert_eq!(
        (rep.page, rep.symbol, rep.pos),
        (PAGE_102, SYM_TWO, pt(3 * G, 4 * G))
    );
}

#[test]
fn black_box_join_device_creates_aux_black_box_function() {
    let mut e = engine(mini_model());
    let target = PlaceTarget::JoinDevice {
        device: DEV_102F2,
        fndef: None,
        role: FnRole::Aux,
    };
    let r = e
        .execute(&black(pt(3 * G, 4 * G), Some(spec()), target))
        .expect("box.black join");
    let fns: Vec<Id<Function>> = created(&r, Kind::Function);
    assert_eq!(fns.len(), 1);
    assert!(created::<ew_schema::Device>(&r, Kind::Device).is_empty());
    let f = row(&e, fns[0]);
    assert_eq!(f.kind, FunctionKind::BlackBox);
    assert_eq!(f.role, FnRole::Aux);
    assert_eq!(f.device, Some(DEV_102F2));
}

#[test]
fn black_box_existing_function_must_be_a_black_box() {
    let mut e = engine(mini_model());
    let target = PlaceTarget::ExistingFunction { function: FN_102F2 };
    rejected(e.execute(&black(pt(3 * G, 4 * G), Some(spec()), target)));

    let r = e
        .execute(&black(pt(3 * G, 4 * G), Some(spec()), new_device("A")))
        .unwrap();
    let f: Id<Function> = created::<Function>(&r, Kind::Function)[0];
    let target = PlaceTarget::ExistingFunction { function: f };
    let r2 = e
        .execute(&black(pt(6 * G, 8 * G), Some(spec()), target))
        .expect("second representation");
    assert!(created::<Function>(&r2, Kind::Function).is_empty());
    let rep2 = row(&e, primary::<Representation>(&r2));
    assert_eq!(rep2.functions, vec![f]);
    assert_eq!(rep2.pos, pt(6 * G, 8 * G));
}

#[test]
fn black_box_invalid_specs_are_named_by_their_path() {
    let mut e = engine(mini_model());
    let mut b = spec();
    b.outline = vec![pt(0, 0), pt(G, G)];
    let path = invalid_path(e.execute(&black(pt(0, 0), Some(b), new_device("A"))), "box.black");
    assert_eq!(path, "/box/outline", "an outline of two points");
    let mut b = spec();
    b.cps = vec![box_cp(0, pt(G, 3 * G)), box_cp(0, pt(2 * G, 3 * G))];
    let path = invalid_path(e.execute(&black(pt(0, 0), Some(b), new_device("A"))), "box.black");
    assert_eq!(path, "/box/cps/1/idx", "a duplicate CP index");
}

#[test]
fn black_box_refusals_change_nothing() {
    let mut e = engine(mini_model());
    let before = lines(e.model());
    // A CP off the grid.
    let mut b = spec();
    b.cps = vec![box_cp(0, pt(G, 3 * G)), box_cp(1, pt(2 * G + 1000, 3 * G))];
    rejected(e.execute(&black(pt(0, 0), Some(b), new_device("A"))));
    // A position off the grid.
    rejected(e.execute(&black(pt(G + 1000, 0), Some(spec()), new_device("A"))));
    // A representation type the box does not allow.
    let mut cmd = black(pt(3 * G, 4 * G), Some(spec()), new_device("A"));
    cmd.rep_type = Some(ew_schema::RepType::Overview);
    rejected(e.execute(&cmd));
    // A second main function of a device (EW-INV-002).
    let target = PlaceTarget::JoinDevice {
        device: DEV_102F2,
        fndef: None,
        role: FnRole::Main,
    };
    let err = e
        .execute(&black(pt(3 * G, 4 * G), Some(spec()), target))
        .unwrap_err();
    assert!(matches!(err, CmdError::Model(..)), "{err:?}");
    assert_eq!(lines(e.model()), before);
}

#[test]
fn black_box_undo_and_redo() {
    let mut e = engine(mini_model());
    let before = mini_model();
    e.execute(&black(pt(3 * G, 4 * G), Some(spec()), new_device("A")))
        .unwrap();
    let after = lines(e.model());
    assert_ne!(after, lines(&before));
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert!(e.model().content_eq(&before));
    e.redo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(lines(e.model()), after);
}

// ---------------------------------------------------------------------------------------------------------
// bond.create

fn bond(a: EndpointParam, b: EndpointParam, via: Id<ew_schema::Connection>) -> CreateBond {
    CreateBond {
        a,
        b,
        kind: BondKind::Equipotential,
        via,
    }
}

fn cp_param(function: Id<Function>, idx: u16) -> EndpointParam {
    EndpointParam::Cp { function, idx }
}

/// `bond.create` makes the bond on its wire, either way round; on a wire that is a bond already it changes that bond's
/// kind and makes no second one.
#[test]
fn bond_create_makes_one_bond_on_a_wire() {
    let mut e = engine(mini_model());
    // W22 runs from the junction J5 to -102F2's third CP; the fixture's bond is on W27.
    let w22 = row(&e, CON_W22);
    let param = |e: &ew_schema::Endpoint| match e {
        ew_schema::Endpoint::Cp(f, i) => cp_param(*f, *i),
        ew_schema::Endpoint::Junction(j) => EndpointParam::Junction { junction: *j },
        other => panic!("{other:?}"),
    };
    let mut cmd = bond(param(&w22.b), param(&w22.a), CON_W22);
    let r = e.execute(&cmd).expect("bond.create");
    let id: Id<Bond> = primary(&r);
    let made = row(&e, id);
    assert_eq!((&made.a, &made.b), (&w22.b, &w22.a));
    assert_eq!(made.kind, BondKind::Equipotential);
    assert_eq!(made.via, Some(CON_W22));
    let count = lines(e.model()).len();
    cmd.kind = BondKind::Shield;
    let again = e.execute(&cmd).expect("the kind changed");
    assert_eq!(primary::<Bond>(&again), id);
    assert_eq!(row(&e, id).kind, BondKind::Shield);
    assert_eq!(lines(e.model()).len(), count, "no second bond");
}

/// A wire that does not run between the bond's two ends is refused, in words that name the two points it does join;
/// nothing is written.
#[test]
fn bond_create_refuses_a_wire_between_other_points() {
    let mut e = engine(mini_model());
    let wrong = bond(cp_param(FN_102F2, 1), cp_param(FN_102G1, 1), CON_W27);
    let words = reason(e.execute(&wrong));
    assert!(
        words.contains("does not run between the two ends") && words.contains("the junction at "),
        "{words}"
    );
    // One end right is not enough.
    let half = bond(cp_param(FN_T2, 0), cp_param(FN_102G1, 1), CON_W27);
    rejected(e.execute(&half));
    assert_eq!(e.model().rev().0, 0);
}

#[test]
fn bond_create_refusals_write_nothing() {
    let mut e = engine(mini_model());
    let on_conn = EndpointParam::OnConnection {
        connection: CON_W27,
        at: pt(0, 0),
    };
    rejected(e.execute(&bond(on_conn, cp_param(FN_102G1, 1), CON_W27)));
    rejected(e.execute(&bond(cp_param(FN_102G1, 1), cp_param(FN_102G1, 1), CON_W27)));
    let mut cmd = bond(cp_param(FN_102F2, 1), cp_param(FN_102G1, 1), CON_W27);
    cmd.kind = BondKind::Unknown(serde_json::json!("future_kind"));
    assert_eq!(invalid_path(e.execute(&cmd), "bond.create"), "/kind");
    not_found(e.execute(&bond(cp_param(id(0xbeef), 0), cp_param(FN_102G1, 1), CON_W27)));
    let missing_via = bond(cp_param(FN_102F2, 1), cp_param(FN_102G1, 1), id(0xdead));
    not_found(e.execute(&missing_via));
    assert_eq!(e.model().rev().0, 0);
}

// ---------------------------------------------------------------------------------------------------------
// external_ref.create

fn xref(location: Id<ew_schema::StructureNode>) -> CreateExternalRef {
    CreateExternalRef {
        location: Some(location),
        device: Some(ident("JE-N1000-03")),
        connection: Some(ident("L")),
        project: Some(ident("OTHER")),
    }
}

#[test]
fn external_ref_create_inserts_the_reference() {
    let mut e = engine(mini_model());
    let r = e.execute(&xref(LOC)).expect("external_ref.create");
    let x = row(&e, primary::<ExternalRef>(&r));
    assert_eq!(x.location, Some(LOC));
    assert_eq!(x.device, Some(ident("JE-N1000-03")));
    assert_eq!(x.connection, Some(ident("L")));
    assert_eq!(x.project, Some(ident("OTHER")));
}

#[test]
fn external_ref_create_needs_an_existing_location_node() {
    let mut e = engine(mini_model());
    rejected(e.execute(&xref(FUNC_P01)));
    not_found(e.execute(&xref(id(0xbeef))));
}

#[test]
fn external_ref_device_is_editable_with_fields_set() {
    let mut e = engine(mini_model());
    let r = e.execute(&xref(LOC)).unwrap();
    let x: Id<ExternalRef> = primary(&r);
    e.execute(&SetFields {
        kind: KindName::ExternalRef,
        targets: vec![x.cast()],
        path: "device".into(),
        value: serde_json::json!("JE-N2000-01"),
        copies: Vec::new(),
    })
    .expect("fields.set device");
    assert_eq!(row(&e, x).device, Some(ident("JE-N2000-01")));
}

// ---------------------------------------------------------------------------------------------------------
// ip.supply_in

/// The external reference of interruption point `f`, if any.
fn external_of(e: &ew_commands::Engine, f: Id<Function>) -> Option<Id<ExternalRef>> {
    match &row(e, f).kind {
        FunctionKind::Ip(ip) => ip.external,
        _ => None,
    }
}

/// Two points marked as where the supply comes in become external points of one new reference at a new
/// location node, in one undo step; a second mark of the same place reuses both; the mark comes off again; a
/// target that is no interruption point is refused.
#[test]
fn ip_supply_in_marks_the_points_with_one_external_reference() {
    let mut e = engine(mini_model());
    let mark = |points: Vec<Id<Function>>| MarkSupplyIn {
        points,
        location: Some(ident("Supply")),
        location_node: None,
        device: Some(ident("-X0")),
        remove: false,
        group: None,
    };
    let r = e
        .execute(&mark(vec![FN_IP_101, FN_IP_102]))
        .expect("ip.supply_in");
    let x = row(&e, primary::<ExternalRef>(&r));
    assert_eq!(x.device, Some(ident("-X0")));
    assert_eq!(row(&e, x.location.expect("a location")).code, ident("Supply"));
    assert_eq!(external_of(&e, FN_IP_101), Some(x.id));
    assert_eq!(external_of(&e, FN_IP_102), Some(x.id));
    // The same place again: the same reference (and nothing changes).
    let again = e.execute(&mark(vec![FN_IP_101])).expect("again");
    assert_eq!(primary::<ExternalRef>(&again), x.id);
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(external_of(&e, FN_IP_101), None, "one undo step");
    e.execute(&mark(vec![FN_IP_101])).expect("mark");
    let off = MarkSupplyIn {
        points: vec![FN_IP_101],
        location: None,
        location_node: None,
        device: None,
        remove: true,
        group: None,
    };
    e.execute(&off).expect("remove");
    assert_eq!(external_of(&e, FN_IP_101), None);
    rejected(e.execute(&mark(vec![FN_101F1])));
    for bad in ["++UP", "UP=1", "UP&2", "=UP"] {
        let cmd = MarkSupplyIn {
            location: Some(ident(bad)),
            ..mark(vec![FN_IP_101])
        };
        assert!(e.execute(&cmd).is_err(), "{bad} should be refused");
    }
}
