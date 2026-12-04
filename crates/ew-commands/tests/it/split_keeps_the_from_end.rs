// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A device put onto a wire leaves the wire's record on the part that keeps the wire's From end (FR-CON-008, doc 06
//! §5.3), so the number the page printed for the wire stays where it was printed.

use crate::common;

use common::*;
use ew_commands::commands::{PlaceSymbol, PlaceTarget};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_model::{EndpointKey, Model};
use ew_schema::{AssignedNumber, Connection, Endpoint, Function, Kind, NumberSpec, Record};
use ew_units::Orient2;

/// The From end of the physical wire `wire` (doc 08 §3.8): the end its number is counted from.
fn from_end(model: &Model, wire: Id<Connection>) -> Endpoint {
    let q = ew_derive::Q::new(model);
    let c = q.connections().get(wire).expect("the wire").clone();
    let partition = q.get::<ew_derive::PotentialPartition>(());
    let potential = partition
        .potential_at(EndpointKey::of(&c.a).expect("a CP"))
        .expect("a potential");
    let wires = q.get::<ew_derive::PhysicalWiresOf>(potential.id);
    let mut physical = wires.get(wire).expect("a physical wire of its own").clone();
    ew_derive::orient_wire(&q, &mut physical);
    Endpoint::Cp(physical.ends[0].cp.function, physical.ends[0].cp.idx)
}

#[test]
fn the_part_with_the_from_end_keeps_the_wire_and_its_number() {
    let wire: Id<Connection> = id(0x4100);
    // The one wire drawn both ways round: whichever end the numbering counts from, its part keeps the wire.
    for reversed in [false, true] {
        let (mut a, mut b) = (cp(FN_102G1, 0), cp(FN_T1, 1));
        let mut route = vec![pt(0, -MM10), pt(0, 2 * MM10)];
        if reversed {
            std::mem::swap(&mut a, &mut b);
            route.reverse();
        }
        let mut original = connection(wire, Some(PAGE_102), a, b);
        original.route = route;
        original.number = NumberSpec::Assigned(AssignedNumber::new(7));
        let model = {
            let (p, mut records, _) = mini_project_parts();
            records.push(Record::Connection(original.clone()));
            Model::from_records(p, records, library()).expect("valid model")
        };
        let from = from_end(&model, wire);
        let mut e = engine(model);
        let r = e
            .execute(&PlaceSymbol {
                copies: Vec::new(),
                page: PAGE_102,
                symbol: SYM_TWO,
                pos: pt(0, 0),
                orient: Orient2::R0,
                rep_type: None,
                variant: 0,
                target: PlaceTarget::NewDevice {
                    letter: ident("F"),
                    fndef: None,
                    kind: None,
                },
                connect: vec![],
                into: None,
                replace: false,
            })
            .unwrap();
        let f: Id<Function> = created(&r, Kind::Function)[0];
        let kept = row(&e, wire);
        assert!(
            kept.a == from || kept.b == from,
            "reversed {reversed}: the wire keeps its From end {from:?}: {:?} to {:?}",
            kept.a,
            kept.b
        );
        assert_eq!(kept.number, original.number, "reversed {reversed}");
        let new: Vec<Id<Connection>> = created(&r, Kind::Connection);
        let half = row(&e, new[0]);
        assert!(
            matches!(&half.number, NumberSpec::Assigned(_)) && half.number != original.number,
            "reversed {reversed}: the other part is a new wire with a number of its own: {:?}",
            half.number
        );
        assert_eq!(half.overrides, original.overrides);
        assert!(
            [&half.a, &half.b]
                .iter()
                .any(|end| matches!(end, Endpoint::Cp(fun, _) if *fun == f)),
            "the new part ends at the device"
        );
    }
}

/// Branching onto a wire via `connection.draw` preserves the original `Id<Connection>` as the
/// physical wire's carrier (`PhysicalWire.id`), so `NumberSpec::Frozen` and `CommittedRoute`
/// (`v5::route_id(wire.id)`) are never orphaned across a split.
#[test]
fn branch_split_preserves_wire_id_frozen_number_and_committed_route() {
    use ew_commands::commands::{Connect, EndpointParam};
    use ew_schema::{CommittedRoute, ConnectionKind, Extra, LayoutSpace, MountingSurface, RouteEnd};
    use ew_units::Nm;

    let wire: Id<Connection> = id(0x4100);
    let space: Id<LayoutSpace> = id(0x4200);
    let surface: Id<MountingSurface> = id(0x4201);
    let route_id = ew_ids::v5::route_id(wire);

    let (p, mut records, _) = mini_project_parts();
    let mut original = connection(wire, Some(PAGE_102), cp(FN_102F2, 4), cp(FN_102F2, 5));
    original.route = vec![pt(0, 0), pt(4 * G, 0)];
    original.number = NumberSpec::Frozen(ident("W-FRZ-1"));
    records.push(Record::Connection(original));
    records.push(Record::LayoutSpace(LayoutSpace {
        id: space,
        v: 1,
        location: LOC,
        name: Default::default(),
        extra: Extra::new(),
    }));
    records.push(Record::CommittedRoute(CommittedRoute {
        id: route_id,
        v: 1,
        wire,
        space,
        ends: [
            RouteEnd {
                cp: (FN_102F2, 4),
                surface,
                at: pt(0, 0),
                h: Nm::ZERO,
                extra: Extra::new(),
            },
            RouteEnd {
                cp: (FN_102F2, 5),
                surface,
                at: pt(100_000_000, 0),
                h: Nm::ZERO,
                extra: Extra::new(),
            },
        ],
        way: Vec::new(),
        run: Nm(100_000_000),
        extra: Extra::new(),
    }));

    let model = Model::from_records(p, records, library()).expect("valid model");
    let mut e = engine(model);
    e.execute(&Connect {
        a: EndpointParam::OnConnection {
            connection: wire,
            at: pt(2 * G, 0),
        },
        b: EndpointParam::Cp {
            function: FN_T2,
            idx: 1,
        },
        page: None,
        route: Vec::new(),
        kind: ConnectionKind::Wire,
        computed: false,
        dot: false,
    })
    .expect("branch split");

    let q = ew_derive::Q::new(e.model());
    let part = q.get::<ew_derive::PotentialPartition>(());
    let pot = part
        .potential_at(EndpointKey::Cp(FN_102F2, 5))
        .expect("potential");
    let wires = q.get::<ew_derive::PhysicalWiresOf>(pot.id);
    let kept_wire = wires
        .get(wire)
        .expect("original wire ID stays PhysicalWire.id after branch split");
    assert_eq!(kept_wire.id, wire);
    assert_eq!(row(&e, wire).number, NumberSpec::Frozen(ident("W-FRZ-1")));
    assert!(
        ew_derive::layout::stored_way(&q, kept_wire).is_some(),
        "CommittedRoute keyed by v5::route_id(wire) still resolves"
    );
}
