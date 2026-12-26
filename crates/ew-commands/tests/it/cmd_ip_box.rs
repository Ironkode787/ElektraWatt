// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption-point and black-box commands: `connection.draw_to_ip`,
//! `ip.arrange` and `box.reshape`.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use std::fmt::Debug;

use common::*;
use ew_commands::commands::{ArrangeIps, DrawToIp, EndpointParam, IpAtEnd, ReshapeBox};
use ew_commands::geometry::point_on_grid;
use ew_commands::{CmdError, Engine, Origin};
use ew_ids::{Id, Uuid};
use ew_model::fixture::*;
use ew_model::{Entity, Model};
use ew_schema::{
    BoxCp, BoxSpec, Connection, Device, Dir4, Endpoint, Extra, FnRole, Function, FunctionKind, IpDirection,
    Junction, Kind, LibDocument, Page, Record, Representation, SymbolCp, SymbolDef,
};
use ew_units::{Nm, Orient2, Pt2};

// ---------------------------------------------------------------------------------------------------------
// Helpers

fn row<T: Entity<Marker = T>>(e: &Engine, id: Id<T>) -> T {
    (**e.model().table::<T>().get(&id).expect("record exists")).clone()
}

fn has<T: Entity<Marker = T>>(e: &Engine, id: Id<T>) -> bool {
    e.model().table::<T>().get(&id).is_some()
}

/// The reason of a rejection, or a panic naming what came back instead.
#[track_caller]
fn rejection<T: Debug>(r: Result<T, CmdError>) -> String {
    match r {
        Err(CmdError::Rejected { text, .. }) => text.english(),
        other => panic!("expected a rejection, got {other:?}"),
    }
}

/// A rejection whose reason contains `needle`.
#[track_caller]
fn rejected_with<T: Debug>(r: Result<T, CmdError>, needle: &str) {
    match r {
        Err(CmdError::Rejected { text, .. }) => {
            assert!(
                text.english().contains(needle),
                "text.to_string() `{text}` lacks `{needle}`",
                text = text.english()
            );
        }
        other => panic!("expected a rejection mentioning `{needle}`, got {other:?}"),
    }
}

#[track_caller]
fn invalid_at<T: Debug>(r: Result<T, CmdError>, at: &str) {
    match r {
        Err(CmdError::InvalidParams { path, .. }) => assert_eq!(path, at),
        other => panic!("expected InvalidParams at {at}, got {other:?}"),
    }
}

/// The grid position `k` steps from the origin (a step is a third of [`G`], so not always a whole nanometre).
fn grid_at(k: i64) -> Nm {
    grid().at(k).expect("on the grid")
}

fn cp_param(f: Id<Function>, idx: u16) -> EndpointParam {
    EndpointParam::Cp { function: f, idx }
}

fn cp_lib(idx: u16, fn_cp: u16, pos: Pt2, dir: Dir4) -> SymbolCp {
    SymbolCp {
        idx,
        fn_cp,
        pos,
        dir,
        discipline: Default::default(),
        interface: None,
        port_label: None,
        extra: Extra::new(),
    }
}

/// Every segment of a route is horizontal or vertical.
fn orthogonal(route: &[Pt2]) -> bool {
    route.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y)
}

// ---------------------------------------------------------------------------------------------------------
// The library of these tests

/// An item whose FnDef has exactly one CP ("1", index 0).
const ITEM_IP1: Uuid = Uuid::from_u128(0x9301);
/// An item whose FnDef is never embedded.
const ITEM_GONE: Uuid = Uuid::from_u128(0x9309);

/// An IP symbol with one CP at (G, 0) drawing FnDef CP 0; its FnDef resolves to `ITEM_IP1`'s copy.
const SYM_IP: Id<SymbolDef> = id(0x80);
/// The same FnDef, a symbol that draws no CP.
const SYM_IP_BARE: Id<SymbolDef> = id(0x81);
/// A symbol whose FnDef is not embedded.
const SYM_IP_GONE: Id<SymbolDef> = id(0x82);
/// A symbol with one CP at the insertion point drawing FnDef CP 1 (a start `connection.draw_to_ip` accepts).
const SYM_CP1: Id<SymbolDef> = id(0x83);
/// The representation of `FN_102G1` by [`SYM_CP1`]: its CP 1 at (0, 0) on page 102.
const REP_DRAWN_CP1: Id<Representation> = id(0x308);

fn ip_library() -> Vec<LibDocument> {
    let mut lib = library();
    lib.push(LibDocument::Fndef(fndef_copy_for(LIBRARY_X, ITEM_IP1, &["1"])));
    let mut ip = symbol_using(SYM_IP, LIBRARY_X, ITEM_IP1);
    ip.item.cps = ew_schema::KeyedList::from_vec(vec![cp_lib(0, 0, pt(G, 0), Dir4::Up)]).expect("one CP");
    lib.push(LibDocument::Symbol(ip));
    lib.push(LibDocument::Symbol(symbol_using(
        SYM_IP_BARE,
        LIBRARY_X,
        ITEM_IP1,
    )));
    let mut gone = symbol_using(SYM_IP_GONE, LIBRARY_X, ITEM_GONE);
    gone.item.cps = ew_schema::KeyedList::from_vec(vec![cp_lib(0, 0, pt(G, 0), Dir4::Up)]).expect("one CP");
    lib.push(LibDocument::Symbol(gone));
    let mut cp1 = symbol(SYM_CP1);
    cp1.item.cps = ew_schema::KeyedList::from_vec(vec![cp_lib(0, 1, pt(0, 0), Dir4::Up)]).expect("one CP");
    lib.push(LibDocument::Symbol(cp1));
    lib
}

/// The mini project's records with `f` applied, over [`ip_library`].
fn ip_model(f: impl FnOnce(&mut Vec<Record>)) -> Model {
    let (project, mut records, _) = mini_project_parts();
    // A wire may start at `FN_102G1`'s CP 1 on page 102; the mini model's `SYM` draws no CP, so
    // [`SYM_CP1`] draws it at the origin.
    let mut drawn = rep(REP_DRAWN_CP1, PAGE_102, vec![FN_102G1]);
    drawn.symbol = SYM_CP1;
    records.push(Record::Representation(drawn));
    f(&mut records);
    Model::from_records(project, records, ip_library()).expect("valid model")
}

// ---------------------------------------------------------------------------------------------------------
// connection.draw_to_ip

/// The wire `W`: on page 102 from `cp(FN_102F2, 4)` to `cp(FN_102F2, 5)`, 4 G long.
const W: Id<Connection> = id(0x4100);

fn model_with_wire() -> Model {
    ip_model(|records| {
        let mut w = connection(W, Some(PAGE_102), cp(FN_102F2, 4), cp(FN_102F2, 5));
        w.route = vec![pt(0, 0), pt(4 * G, 0)];
        records.push(Record::Connection(w));
    })
}

const IP_NAME: &str = "24VDC-2";

fn ip_at_end(pos: Pt2) -> IpAtEnd {
    IpAtEnd {
        symbol: SYM_IP,
        fndef: None,
        pos,
        orient: Orient2::default(),
        name: ident(IP_NAME),
        direction: IpDirection::Source,
        star_source: false,
        sort: None,
        external: None,
    }
}

/// A wire from `a` to an IP at `pos` (its CP is at `pos + (G, 0)`) over `route`.
fn draw_to_ip(a: EndpointParam, pos: Pt2, route: Vec<Pt2>) -> DrawToIp {
    DrawToIp {
        a,
        page: PAGE_102,
        route,
        kind: None,
        ip: ip_at_end(pos),
        copies: Vec::new(),
    }
}

/// The IP functions of the model named [`IP_NAME`].
fn new_ips(e: &Engine) -> Vec<Function> {
    e.model()
        .table::<Function>()
        .iter()
        .map(|(_, f)| (**f).clone())
        .filter(|f| matches!(&f.kind, FunctionKind::Ip(s) if s.name == ident(IP_NAME)))
        .collect()
}

fn reps_of(e: &Engine, f: Id<Function>) -> Vec<Representation> {
    e.model()
        .table::<Representation>()
        .iter()
        .map(|(_, r)| (**r).clone())
        .filter(|r| r.functions == vec![f])
        .collect()
}

#[test]
fn draw_to_ip_from_a_cp_creates_function_representation_and_connection_in_one_undo_step() {
    let mut e = engine(ip_model(|_| {}));
    let before = lines(e.model());
    let cmd = draw_to_ip(cp_param(FN_102G1, 1), pt(5 * G, 0), vec![pt(0, 0), pt(6 * G, 0)]);
    let r = e.execute(&cmd).expect("connection.draw_to_ip");
    let ips = new_ips(&e);
    assert_eq!(ips.len(), 1, "one IP function");
    let f = &ips[0];
    assert_eq!(f.device, None);
    assert_eq!(
        f.def,
        ew_ids::v5::lib_copy_id(LIBRARY_X, ITEM_IP1),
        "the symbol's FnDef copy"
    );
    let FunctionKind::Ip(spec) = &f.kind else {
        panic!("an IP function");
    };
    assert_eq!(spec.name, ident(IP_NAME));
    assert_eq!(spec.direction, IpDirection::Source);
    assert_eq!(spec.external, None);
    let reps = reps_of(&e, f.id);
    assert_eq!(reps.len(), 1, "one representation");
    assert_eq!(reps[0].page, PAGE_102);
    assert_eq!(reps[0].symbol, SYM_IP);
    assert_eq!(reps[0].pos, pt(5 * G, 0));
    assert_eq!(reps[0].rep_type, ew_schema::RepType::MultiLine);
    // One connection, ending at the IP's CP; it is the receipt's primary.
    let key = r.outcome.primary.expect("primary");
    assert_eq!(key.0, Kind::Connection);
    let cons: Vec<Id<Connection>> = created(&r, Kind::Connection);
    assert_eq!(cons, vec![typed::<Connection>(key)]);
    let c = row(&e, typed::<Connection>(key));
    assert_eq!(c.a, cp(FN_102G1, 1));
    assert_eq!(c.b, cp(f.id, 0));
    assert_eq!(c.page, Some(PAGE_102));
    assert_eq!(c.route, vec![pt(0, 0), pt(6 * G, 0)]);
    assert!(
        matches!(c.number, ew_schema::NumberSpec::Assigned(_)),
        "a new wire is numbered"
    );
    assert_eq!(r.created.len(), 3, "function, representation, connection");
    // One undo removes all of it.
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
    assert!(!has(&e, f.id));
    assert!(!has(&e, reps[0].id));
    assert!(!has(&e, c.id));
}

#[test]
fn draw_to_ip_from_a_point_on_a_connection_splits_it_at_a_new_junction() {
    let mut e = engine(model_with_wire());
    let before = lines(e.model());
    let cmd = draw_to_ip(
        EndpointParam::OnConnection {
            connection: W,
            at: pt(2 * G, 0),
        },
        pt(G, 3 * G),
        vec![pt(2 * G, 0), pt(2 * G, 3 * G)],
    );
    let r = e.execute(&cmd).expect("connection.draw_to_ip");
    let junctions: Vec<Id<Junction>> = created(&r, Kind::Junction);
    assert_eq!(junctions.len(), 1, "one junction");
    let j = row(&e, junctions[0]);
    assert_eq!(j.page, PAGE_102);
    assert_eq!(j.at, pt(2 * G, 0));
    let new: Id<Connection> = typed(r.outcome.primary.expect("primary"));
    let created_cons: Vec<Id<Connection>> = created(&r, Kind::Connection);
    assert_eq!(created_cons.len(), 2, "the feed half of W and the new wire");
    let first = *created_cons.iter().find(|c| **c != new).expect("feed half");
    // The new wire taps the line, so it comes before the rest of it (doc 08 §3.2).
    assert_eq!(j.sequence, vec![first, new, W]);
    assert_eq!(row(&e, first).b, Endpoint::Junction(j.id));
    assert_eq!(row(&e, first).route, vec![pt(0, 0), pt(2 * G, 0)]);
    assert_eq!(row(&e, W).a, Endpoint::Junction(j.id));
    assert_eq!(row(&e, W).route, vec![pt(2 * G, 0), pt(4 * G, 0)]);
    let ips = new_ips(&e);
    assert_eq!(ips.len(), 1);
    let c = row(&e, new);
    assert_eq!(c.a, Endpoint::Junction(j.id));
    assert_eq!(c.b, cp(ips[0].id, 0));
    assert_eq!(c.route, vec![pt(2 * G, 0), pt(2 * G, 3 * G)]);
    // One undo.
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
}

#[test]
fn draw_to_ip_with_the_explicit_fndef_and_no_route_creates_the_wire() {
    let mut e = engine(ip_model(|_| {}));
    let mut cmd = draw_to_ip(cp_param(FN_102G1, 1), pt(5 * G, 0), vec![]);
    cmd.ip.fndef = Some(ew_ids::v5::lib_copy_id(LIBRARY_X, ITEM_IP1));
    let r = e.execute(&cmd).expect("connection.draw_to_ip");
    let c = row(&e, typed::<Connection>(r.outcome.primary.expect("primary")));
    assert!(c.route.is_empty());
    assert_eq!(c.kind, ew_schema::ConnectionKind::Wire);
}

#[test]
fn draw_to_ip_rejections_write_nothing() {
    let mut e = engine(model_with_wire());
    let rev = e.model().rev();
    let before = lines(e.model());
    let good = || draw_to_ip(cp_param(FN_102G1, 1), pt(5 * G, 0), vec![pt(0, 0), pt(6 * G, 0)]);
    // On a fluid page the tool sends the fluid kind; an interruption point's CP is no fluid port, so the line is
    // refused in words (T1) before EW-INV-024.
    let mut cmd = good();
    cmd.kind = Some(ew_schema::ConnectionKind::Fluid(Box::default()));
    assert_eq!(
        rejection(e.execute(&cmd)),
        "a tube can only connect fluid ports. An interruption point is not a fluid port."
    );
    // A missing page.
    let mut cmd = good();
    cmd.page = id::<Page>(0xdead);
    not_found(e.execute(&cmd));
    // A missing symbol copy.
    let mut cmd = good();
    cmd.ip.symbol = id(0xdeae);
    not_found(e.execute(&cmd));
    // A FnDef that is not embedded: the symbol's, and an explicit one.
    let mut cmd = good();
    cmd.ip.symbol = SYM_IP_GONE;
    not_found(e.execute(&cmd));
    let mut cmd = good();
    cmd.ip.fndef = Some(id(0xdeaf));
    not_found(e.execute(&cmd));
    // `ip.pos` off the grid.
    let mut cmd = good();
    cmd.ip.pos = pt(5 * G + 1, 0);
    assert_eq!(
        rejection(e.execute(&cmd)),
        "the position at x 39.7, y 0 mm on page 102 is not on the drawing grid. Move it onto the grid."
    );
    // A FnDef with two CPs.
    let mut cmd = good();
    cmd.ip.symbol = SYM_TWO;
    rejected_with(e.execute(&cmd), "exactly one");
    // A symbol that does not draw the FnDef's CP.
    let mut cmd = good();
    cmd.ip.symbol = SYM_IP_BARE;
    rejected_with(e.execute(&cmd), "does not show");
    // A route that does not end at the IP's CP (6 G).
    let mut cmd = good();
    cmd.route = vec![pt(0, 0), pt(5 * G, 0)];
    // A refusal text is words, with no JSON pointer, UUID, requirement ID or nanometres
    assert_eq!(
        rejection(e.execute(&cmd)),
        "the wire's end at x 39.7, y 0 mm on page 102 does not meet the connection point of interruption point \
         24VDC-2 at x 47.6, y 0 mm. End the wire at the connection point."
    );
    // A route vertex off the grid.
    let mut cmd = good();
    cmd.route = vec![pt(1, 0), pt(6 * G, 0)];
    assert_eq!(
        rejection(e.execute(&cmd)),
        "the wire's start at x 0, y 0 mm on page 102 misses connection point -102G1:N by less than 0.1 mm. End the wire at the connection point."
    );
    // A missing `a` record: a function, a junction, a connection.
    let mut cmd = good();
    cmd.a = cp_param(id(0xdeb0), 1);
    not_found(e.execute(&cmd));
    let mut cmd = good();
    cmd.a = EndpointParam::Junction { junction: id(0xdeb1) };
    not_found(e.execute(&cmd));
    let mut cmd = good();
    cmd.a = EndpointParam::OnConnection {
        connection: id(0xdeb2),
        at: pt(0, 0),
    };
    not_found(e.execute(&cmd));
    // A split point that is not on the wire's route.
    let mut cmd = good();
    cmd.a = EndpointParam::OnConnection {
        connection: W,
        at: pt(2 * G, G),
    };
    assert!(matches!(e.execute(&cmd), Err(CmdError::Rejected { .. })));
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
}

/// An `a` end not drawn on the wire's page is refused before anything is inserted, naming the page it is
/// drawn on and the wire's page; the model stays as it was. A black-box CP and a terminal CP drawn by its strip's
/// segment on the page are accepted starts.
#[test]
fn draw_to_ip_refuses_a_start_on_another_page() {
    const OTHER_PAGE: Id<Page> = id(0x32);
    const J_OTHER: Id<Junction> = id(0x510);
    const CON_OTHER: Id<Connection> = id(0x4300);
    const DEV_BOX: Id<Device> = id(0x108);
    const FN_BOX: Id<Function> = id(0x20a);
    const REP_BOX: Id<Representation> = id(0x309);
    let model = ip_model(|records| {
        records.push(Record::Page(page(OTHER_PAGE, Some(SEC1), 103, "Another page")));
        records.push(Record::Junction(junction(J_OTHER, OTHER_PAGE, vec![])));
        records.push(Record::Connection(connection(
            CON_OTHER,
            Some(OTHER_PAGE),
            cp(FN_T2, 0),
            cp(FN_T3, 1),
        )));
        // A black-box function whose box is on page 102.
        records.push(Record::Device(device(DEV_BOX, "B", 1)));
        let mut box_function = function(FN_BOX, DEV_BOX, FNDEF_MICO, FnRole::Main);
        box_function.kind = FunctionKind::BlackBox;
        records.push(Record::Function(box_function));
        let mut box_rep = rep(REP_BOX, PAGE_102, vec![FN_BOX]);
        box_rep.box_ = Some(BoxSpec {
            outline: vec![pt(0, 0), pt(4 * G, 0), pt(4 * G, 3 * G), pt(0, 3 * G)],
            cps: vec![BoxCp {
                idx: 0,
                pos: pt(0, 0),
                dir: Dir4::Left,
                name: None,
                extra: Extra::new(),
            }],
            inner: vec![],
            slots: None,
            extra: Extra::new(),
        });
        records.push(Record::Representation(box_rep));
    });
    let mut e = engine(model);
    let rev = e.model().rev();
    let before = lines(e.model());
    let good = || draw_to_ip(cp_param(FN_102G1, 1), pt(5 * G, 0), vec![pt(0, 0), pt(6 * G, 0)]);
    // The pages by their folios, never their IDs
    let refusal = |other: &str| {
        format!("the start of the wire is drawn on page {other}, not on page 102. Start the wire on page 102")
    };
    // A CP of a function whose only representation is on the other page.
    let mut cmd = good();
    cmd.a = cp_param(FN_101F1, 0);
    rejected_with(e.execute(&cmd), &refusal("101"));
    // A junction on the other page.
    let mut cmd = good();
    cmd.a = EndpointParam::Junction { junction: J_OTHER };
    rejected_with(e.execute(&cmd), &refusal("103"));
    // A point on a connection drawn on the other page.
    let mut cmd = good();
    cmd.a = EndpointParam::OnConnection {
        connection: CON_OTHER,
        at: pt(0, 0),
    };
    rejected_with(e.execute(&cmd), &refusal("103"));
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
    // A black-box CP whose box is on page 102 is a start.
    let mut cmd = good();
    cmd.a = cp_param(FN_BOX, 0);
    cmd.ip.name = ident("BOX-1");
    let r = e.execute(&cmd).expect("a black-box CP on the page is a start");
    let c = row(&e, typed::<Connection>(r.outcome.primary.expect("primary")));
    assert_eq!(c.a, cp(FN_BOX, 0));
    // A terminal CP drawn only by its strip's segment on page 102 is a start.
    let mut cmd = good();
    cmd.a = cp_param(FN_T2, 0);
    cmd.ip.name = ident("TERM-1");
    let r = e
        .execute(&cmd)
        .expect("a terminal CP drawn by the strip segment is a start");
    let c = row(&e, typed::<Connection>(r.outcome.primary.expect("primary")));
    assert_eq!(c.a, cp(FN_T2, 0));
}

// ---------------------------------------------------------------------------------------------------------
// ip.arrange

const IP_A: Id<Function> = id(0x210);
const IP_B: Id<Function> = id(0x211);
const IP_C: Id<Function> = id(0x212);
const REP_A: Id<Representation> = id(0x310);
const REP_B: Id<Representation> = id(0x311);
const REP_C: Id<Representation> = id(0x312);
const CON_A: Id<Connection> = id(0x4200);
const CON_B: Id<Connection> = id(0x4201);

fn ip_rep(rep_id: Id<Representation>, page: Id<Page>, f: Id<Function>, pos: Pt2) -> Record {
    let mut r = rep(rep_id, page, vec![f]);
    r.symbol = SYM_IP;
    r.pos = pos;
    Record::Representation(r)
}

fn ip_with_sort(f: Id<Function>, name: &str, sort: Option<i32>) -> Record {
    let mut function = ip_function(f, name, IpDirection::Source);
    let FunctionKind::Ip(spec) = &mut function.kind else {
        unreachable!("an IP function");
    };
    spec.sort = sort;
    Record::Function(function)
}

/// A at (6 G, 6 G), B at (2 G, 2 G), C at (4 G, 2 G) on page 102, with a wire from A's CP and a wire to B's CP.
fn arrange_model(f: impl FnOnce(&mut Vec<Record>)) -> Model {
    ip_model(|records| {
        records.push(ip_with_sort(IP_A, "A-1", Some(7)));
        records.push(ip_with_sort(IP_B, "B-1", None));
        records.push(ip_with_sort(IP_C, "C-1", Some(1)));
        records.push(ip_rep(REP_A, PAGE_102, IP_A, pt(6 * G, 6 * G)));
        records.push(ip_rep(REP_B, PAGE_102, IP_B, pt(2 * G, 2 * G)));
        records.push(ip_rep(REP_C, PAGE_102, IP_C, pt(4 * G, 2 * G)));
        // A's CP (7 G, 6 G) is the first vertex; B's CP (3 G, 2 G) the last.
        let mut a = connection(CON_A, Some(PAGE_102), cp(IP_A, 0), cp(FN_T3, 2));
        a.route = vec![pt(7 * G, 6 * G), pt(7 * G, 8 * G)];
        records.push(Record::Connection(a));
        let mut b = connection(CON_B, Some(PAGE_102), cp(FN_T2, 2), cp(IP_B, 0));
        b.route = vec![pt(3 * G, 6 * G), pt(3 * G, 2 * G)];
        records.push(Record::Connection(b));
        f(records);
    })
}

fn arrange(ips: &[Id<Function>], set_sort: bool) -> ArrangeIps {
    ArrangeIps {
        ips: ips.to_vec(),
        set_sort,
    }
}

fn sort_of(e: &Engine, f: Id<Function>) -> Option<i32> {
    match row(e, f).kind {
        FunctionKind::Ip(spec) => spec.sort,
        _ => panic!("an IP function"),
    }
}

#[test]
fn arrange_ips_gives_each_its_slot_in_the_new_order_and_routes_follow() {
    let mut e = engine(arrange_model(|_| {}));
    let before = lines(e.model());
    // Slots: (2 G, 2 G), (4 G, 2 G), (6 G, 6 G), sorted by (y, x).
    let r = e
        .execute(&arrange(&[IP_A, IP_B, IP_C], false))
        .expect("ip.arrange");
    assert_eq!(r.outcome.primary, None);
    assert_eq!(row(&e, REP_A).pos, pt(2 * G, 2 * G));
    assert_eq!(row(&e, REP_B).pos, pt(4 * G, 2 * G));
    assert_eq!(row(&e, REP_C).pos, pt(6 * G, 6 * G));
    // Symbol, orientation and type are kept.
    assert_eq!(row(&e, REP_A).symbol, SYM_IP);
    assert_eq!(row(&e, REP_A).orient, Orient2::default());
    // A's CP moved from (7 G, 6 G) to (3 G, 2 G): the first vertex follows.
    let a = row(&e, CON_A).route;
    assert_eq!(a[0], pt(3 * G, 2 * G));
    assert_eq!(*a.last().expect("vertex"), pt(7 * G, 8 * G), "the far end stays");
    assert!(orthogonal(&a), "{a:?}");
    // B's CP moved from (3 G, 2 G) to (5 G, 2 G): the last vertex follows.
    let b = row(&e, CON_B).route;
    assert_eq!(*b.last().expect("vertex"), pt(5 * G, 2 * G));
    assert_eq!(b[0], pt(3 * G, 6 * G), "the far end stays");
    assert!(orthogonal(&b), "{b:?}");
    // set_sort false leaves `sort` alone.
    assert_eq!(sort_of(&e, IP_A), Some(7));
    assert_eq!(sort_of(&e, IP_B), None);
    assert_eq!(sort_of(&e, IP_C), Some(1));
    // One undo.
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
}

#[test]
fn arrange_ips_with_set_sort_numbers_them_in_the_new_order() {
    let mut e = engine(arrange_model(|_| {}));
    e.execute(&arrange(&[IP_C, IP_A, IP_B], true))
        .expect("ip.arrange");
    // C takes the first slot, A the second, B the third.
    assert_eq!(row(&e, REP_C).pos, pt(2 * G, 2 * G));
    assert_eq!(row(&e, REP_A).pos, pt(4 * G, 2 * G));
    assert_eq!(row(&e, REP_B).pos, pt(6 * G, 6 * G));
    assert_eq!(sort_of(&e, IP_C), Some(1));
    assert_eq!(sort_of(&e, IP_A), Some(2));
    assert_eq!(sort_of(&e, IP_B), Some(3));
}

#[test]
fn arrange_ips_rejections_write_nothing() {
    // One IP.
    let mut e = engine(arrange_model(|_| {}));
    let rev = e.model().rev();
    let before = lines(e.model());
    invalid_at(e.execute(&arrange(&[IP_A], false)), "/ips");
    invalid_at(e.execute(&arrange(&[], false)), "/ips");
    // An IP twice.
    invalid_at(e.execute(&arrange(&[IP_A, IP_B, IP_A], false)), "/ips/2");
    invalid_at(e.execute(&arrange(&[IP_A, IP_A], false)), "/ips/1");
    // A missing function.
    not_found(e.execute(&arrange(&[IP_A, id(0xdead)], false)));
    // A function that is not an interruption point.
    // The whole text, the function named by its device's tag.
    match e.execute(&arrange(&[IP_A, FN_102F2], false)) {
        Err(CmdError::Rejected { text, .. }) => assert_eq!(
            text.english(),
            "-102F2 is not an interruption point. Only interruption points can be arranged."
        ),
        other => panic!("expected a rejection, got {other:?}"),
    }
    // IPs on two pages (FN_IP_101 is on page 101).
    rejected_with(e.execute(&arrange(&[IP_A, FN_IP_101], false)), "different pages");
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
    // An IP with two representations cannot be built: the model refuses it (EW-INV-013), so that refusal of the
    // command is a guard no valid model reaches.
}

// ---------------------------------------------------------------------------------------------------------
// box.reshape

/// The box: `REP_102F2` (function `FN_102F2`) at (G, G), a rectangle of 18 × 12 grid steps (6 G × 4 G) with the
/// top CP 2 at (2 G, 0) and the bottom CP 6 at (4 G, 4 G); CP 2 is wired by `CON_W22`, CP 6 by `CON_W29`.
const BOX_POS: i64 = G;

fn rect(w: i64, h: i64) -> Vec<Pt2> {
    let (w, h) = (grid_at(w), grid_at(h));
    vec![
        Pt2::new(Nm(0), Nm(0)),
        Pt2::new(w, Nm(0)),
        Pt2::new(w, h),
        Pt2::new(Nm(0), h),
    ]
}

fn box_cp(idx: u16, pos: Pt2, dir: Dir4) -> BoxCp {
    BoxCp {
        idx,
        pos,
        dir,
        name: None,
        extra: Extra::new(),
    }
}

fn box_spec(outline: Vec<Pt2>, cps: Vec<BoxCp>) -> BoxSpec {
    BoxSpec {
        outline,
        cps,
        inner: vec![],
        slots: None,
        extra: Extra::new(),
    }
}

/// Absolute page position of a box-relative point (the box is unrotated at (G, G)).
fn at_box(p: Pt2) -> Pt2 {
    pt(BOX_POS + p.x.0, BOX_POS + p.y.0)
}

fn box_model(cps: Vec<BoxCp>, outline: Vec<Pt2>) -> Model {
    ip_model(|records| {
        for rec in records.iter_mut() {
            match rec {
                Record::Representation(r) if r.id == REP_102F2 => {
                    r.pos = pt(BOX_POS, BOX_POS);
                    r.box_ = Some(box_spec(outline.clone(), cps.clone()));
                }
                Record::Connection(c) if c.id == CON_W22 => {
                    // From J5 to CP 2 at (3 G, G).
                    c.route = vec![pt(3 * G, -G), pt(3 * G, G)];
                }
                Record::Connection(c) if c.id == CON_W29 => {
                    // From CP 6 at (5 G, 5 G) to a terminal.
                    c.route = vec![pt(5 * G, 5 * G), pt(5 * G, 7 * G), pt(9 * G, 7 * G)];
                }
                _ => {}
            }
        }
    })
}

fn standard_cps() -> Vec<BoxCp> {
    vec![
        box_cp(2, pt(2 * G, 0), Dir4::Up),
        box_cp(6, pt(4 * G, 4 * G), Dir4::Down),
    ]
}

fn standard_box() -> Model {
    box_model(standard_cps(), rect(18, 12))
}

fn reshape(outline: Vec<Pt2>, cps: Option<Vec<BoxCp>>) -> ReshapeBox {
    ReshapeBox {
        rep: REP_102F2,
        outline,
        cps,
        centre: false,
    }
}

fn box_of(e: &Engine) -> BoxSpec {
    row(e, REP_102F2).box_.expect("a box")
}

/// A box of an older file whose pin's page point lies 1 nm beside the grid's number of its position (its place plus
/// the pin's offset, each rounded, on the QET grid). It is a pin on the grid to a reader, and the box is reshaped
/// with it: with the pins it has, and with its pins placed anew.
#[test]
fn a_box_with_a_pin_one_nm_beside_the_grid_is_reshaped() {
    let mut cps = standard_cps();
    // A pin of the upper edge, 1 nm along the edge beside its grid number.
    let k = cps
        .iter()
        .position(|c| c.pos.y == Nm(0) && c.pos.x != Nm(0))
        .expect("a pin on the upper edge");
    cps[k].pos = pt(cps[k].pos.x.0 - 1, 0);
    assert!(!point_on_grid(grid(), at_box(cps[k].pos)), "1 nm beside the grid");
    let mut e = engine(box_model(cps.clone(), rect(18, 12)));
    e.execute(&reshape(rect(18, 12), Some(cps)))
        .expect("reshaped with the pins it has");
    e.execute(&reshape(rect(20, 12), None))
        .expect("reshaped with its pins placed anew");
}

fn cp_of(spec: &BoxSpec, idx: u16) -> BoxCp {
    spec.cps.iter().find(|c| c.idx == idx).expect("the CP").clone()
}

/// Whether the absolute point lies on the closed axis-aligned rectangle outline of `outline` (relative vertices).
fn on_rect_outline(outline: &[Pt2], p: Pt2) -> bool {
    let (l, t) = (BOX_POS + outline[0].x.0, BOX_POS + outline[0].y.0);
    let (r, b) = (BOX_POS + outline[2].x.0, BOX_POS + outline[2].y.0);
    let on_vertical = (p.x.0 == l || p.x.0 == r) && (t..=b).contains(&p.y.0);
    let on_horizontal = (p.y.0 == t || p.y.0 == b) && (l..=r).contains(&p.x.0);
    on_vertical || on_horizontal
}

#[test]
fn reshape_with_cps_replaces_the_outline_and_the_cps_and_routes_follow() {
    let mut e = engine(standard_box());
    let before = lines(e.model());
    let outline = rect(20, 12);
    let cps = vec![
        box_cp(6, pt(grid_at(14).0, grid_at(12).0), Dir4::Down),
        box_cp(2, pt(4 * G, 0), Dir4::Up),
    ];
    let r = e
        .execute(&reshape(outline.clone(), Some(cps.clone())))
        .expect("box.reshape");
    assert_eq!(r.outcome.primary, Some((Kind::Representation, REP_102F2.cast())));
    assert!(r.outcome.notices.is_empty(), "{:?}", r.outcome.notices);
    let spec = box_of(&e);
    assert_eq!(spec.outline, outline);
    assert_eq!(spec.cps, cps, "the CPs as given, in the given order");
    // CP 2 moved from (3 G, G) to (5 G, G): the last vertex of the wire to it follows.
    let w22 = row(&e, CON_W22).route;
    assert_eq!(*w22.last().expect("vertex"), pt(5 * G, G));
    assert_eq!(w22[0], pt(3 * G, -G));
    assert!(orthogonal(&w22), "{w22:?}");
    // CP 6 moved from (5 G, 5 G) by two grid steps to the right.
    let w29 = row(&e, CON_W29).route;
    assert_eq!(w29[0], at_box(pt(grid_at(14).0, grid_at(12).0)));
    assert_eq!(*w29.last().expect("vertex"), pt(9 * G, 7 * G));
    assert!(orthogonal(&w29), "{w29:?}");
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
}

/// The pins of a side stay centred on it as
/// a group when the box is resized, on grid points; a side whose extent did not change keeps them where they are.
#[test]
fn reshape_without_cps_keeps_each_sides_pins_centred() {
    let mut e = engine(standard_box());
    let before = lines(e.model());
    let outline = rect(20, 12);
    let r = e.execute(&reshape(outline.clone(), None)).expect("box.reshape");
    assert!(r.outcome.notices.is_empty(), "{:?}", r.outcome.notices);
    let spec = box_of(&e);
    assert_eq!(spec.outline, outline);
    assert_eq!(spec.cps.len(), 2);
    // Twenty steps wide: the one pin of each side stands in the middle, ten steps in.
    let top = cp_of(&spec, 2);
    assert_eq!(top.pos, pt(grid_at(10).0, 0));
    assert_eq!(top.dir, Dir4::Up);
    let bottom = cp_of(&spec, 6);
    assert_eq!(bottom.pos, pt(grid_at(10).0, grid_at(12).0));
    assert_eq!(bottom.dir, Dir4::Down);
    // Every CP lies on the outline and on the grid (absolute positions).
    for c in &spec.cps {
        let abs = at_box(c.pos);
        assert!(on_rect_outline(&spec.outline, abs), "CP {} at {abs:?}", c.idx);
        assert!(point_on_grid(grid(), abs), "CP {} at {abs:?}", c.idx);
    }
    // The wires follow their CPs.
    let w22 = row(&e, CON_W22).route;
    assert_eq!(*w22.last().expect("vertex"), at_box(top.pos));
    let w29 = row(&e, CON_W29).route;
    assert_eq!(w29[0], at_box(bottom.pos));
    assert_eq!(*w29.last().expect("vertex"), pt(9 * G, 7 * G));
    assert!(orthogonal(&w29), "{w29:?}");
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
    // Made two steps higher only: the top and bottom sides keep their extent, so their pins keep their places along
    // them; the bottom pin goes down with its side.
    e.execute(&reshape(rect(18, 14), None)).expect("box.reshape");
    let spec = box_of(&e);
    assert_eq!(cp_of(&spec, 6).pos, pt(4 * G, grid_at(14).0));
    assert_eq!(cp_of(&spec, 2).pos, pt(2 * G, 0));
}

/// The pins of a side keep their order and spacing; where the side becomes too short the spacing closes up, down to
/// one grid step; shorter still, the box is refused in words, and nothing changes.
#[test]
fn a_shorter_side_closes_up_its_pins_and_stops_at_one_step_apart() {
    let cps = vec![
        box_cp(2, pt(G, 0), Dir4::Up),
        box_cp(3, pt(2 * G, 0), Dir4::Up),
        box_cp(4, pt(3 * G, 0), Dir4::Up),
        box_cp(6, pt(4 * G, 4 * G), Dir4::Down),
    ];
    let mut e = engine(box_model(cps, rect(18, 12)));
    // Fifteen steps: the three keep their three steps apart, centred (6 steps between first and last pin, from 4).
    e.execute(&reshape(rect(15, 12), None)).expect("box.reshape");
    let xs = |e: &Engine| -> Vec<Nm> { [2, 3, 4].map(|i| cp_of(&box_of(e), i).pos.x).to_vec() };
    assert_eq!(xs(&e), [grid_at(4), grid_at(7), grid_at(10)]);
    // Six steps: room for four steps between the first and the last, so two apart.
    e.execute(&reshape(rect(6, 12), None)).expect("box.reshape");
    assert_eq!(xs(&e), [grid_at(1), grid_at(3), grid_at(5)]);
    // Four steps: one apart, one to spare at each corner.
    e.execute(&reshape(rect(4, 12), None)).expect("box.reshape");
    assert_eq!(xs(&e), [grid_at(1), grid_at(2), grid_at(3)]);
    let rev = e.model().rev();
    assert_eq!(
        rejection(e.execute(&reshape(rect(3, 12), None))),
        "the symbol of -102F2 is too small for the pins. A side with 3 pins needs at least 4 grid steps. Make the box larger."
    );
    assert_eq!(e.model().rev(), rev);
}

/// Made smaller from its left side, the box's position becomes its new top-left corner, so that its texts (stored
/// relative to the position) keep their place relative to that corner; the pins stay where the rule puts them.
#[test]
fn a_box_made_smaller_from_the_left_takes_its_new_corner_as_its_position() {
    let mut e = engine(standard_box());
    let outline = vec![pt(G, 0), pt(6 * G, 0), pt(6 * G, 4 * G), pt(G, 4 * G)];
    e.execute(&reshape(outline, None)).expect("box.reshape");
    let r = row(&e, REP_102F2);
    assert_eq!(r.pos, pt(BOX_POS + G, BOX_POS));
    let spec = r.box_.expect("a box");
    assert_eq!(spec.outline, rect(15, 12));
    // Fifteen steps: the one pin of a side seven steps in (half a step to the left of the middle).
    assert_eq!(cp_of(&spec, 2).pos, pt(grid_at(7).0, 0));
    assert_eq!(
        r.pos + cp_of(&spec, 2).pos,
        pt(BOX_POS + G + grid_at(7).0, BOX_POS)
    );
}

/// Centre the pins: a box as stored with a pin on its corner (made smaller before the pins were centred) puts its pins right without a
/// resize; a pin moved onto a corner is refused.
#[test]
fn centre_the_pins_puts_a_pin_off_its_corner() {
    let cps = vec![
        box_cp(2, pt(2 * G, 0), Dir4::Up),
        box_cp(6, pt(6 * G, 4 * G), Dir4::Down),
    ];
    let mut e = engine(box_model(cps, rect(18, 12)));
    e.execute(&ReshapeBox {
        centre: true,
        ..reshape(rect(18, 12), None)
    })
    .expect("box.reshape");
    let spec = box_of(&e);
    assert_eq!(cp_of(&spec, 2).pos, pt(3 * G, 0));
    assert_eq!(cp_of(&spec, 6).pos, pt(3 * G, 4 * G));
    invalid_at(
        e.execute(&reshape(
            rect(18, 12),
            Some(vec![
                box_cp(2, pt(3 * G, 0), Dir4::Up),
                box_cp(6, pt(6 * G, 4 * G), Dir4::Down),
            ]),
        )),
        "/cps/1/pos",
    );
    // Two pins on one point: refused.
    invalid_at(
        e.execute(&reshape(
            rect(18, 12),
            Some(vec![
                box_cp(2, pt(3 * G, 0), Dir4::Up),
                box_cp(6, pt(3 * G, 0), Dir4::Up),
            ]),
        )),
        "/cps/1/pos",
    );
}

#[test]
fn reshape_to_a_triangle_moves_the_cp_of_the_vanished_edge_to_the_nearest_edge_with_a_notice() {
    // CP 8 lies on the left edge (edge 3) at (0, 2 G); the triangle has three edges, 0 to 2.
    let cps = vec![
        box_cp(2, pt(2 * G, 0), Dir4::Up),
        box_cp(8, pt(0, 2 * G), Dir4::Left),
    ];
    let mut e = engine(box_model(cps, rect(18, 12)));
    let outline = vec![pt(0, 0), pt(6 * G, 0), pt(6 * G, 4 * G)];
    let r = e.execute(&reshape(outline.clone(), None)).expect("box.reshape");
    let spec = box_of(&e);
    assert_eq!(spec.outline, outline);
    assert_eq!(cp_of(&spec, 2).pos, pt(2 * G, 0));
    assert_eq!(cp_of(&spec, 2).dir, Dir4::Up);
    // The nearest remaining edge is edge 0 (the top), its nearest grid point (0, 0); the outward normal is up.
    assert_eq!(cp_of(&spec, 8).pos, pt(0, 0));
    assert_eq!(cp_of(&spec, 8).dir, Dir4::Up);
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        vec!["connection point 8 moved to edge 0 because edge 3 no longer exists".to_owned()]
    );
}

/// `box.reshape` reshapes a drifted box's untouched vertices, the drift kept: the box sits 1.2 mm
/// off the grid; widening it moves the right edge to a grid point and keeps the left vertices where they were, off
/// the grid. A touched vertex off the grid is still refused.
#[test]
fn a_drifted_box_reshapes_with_its_untouched_vertices_kept() {
    const DRIFT: i64 = 1_200_000;
    let mut e = engine(ip_model(|records| {
        for rec in records.iter_mut() {
            if let Record::Representation(r) = rec {
                if r.id == REP_102F2 {
                    r.pos = pt(BOX_POS + DRIFT, BOX_POS);
                    r.box_ = Some(box_spec(rect(18, 12), standard_cps()));
                }
            }
        }
    }));
    let old = rect(18, 12);
    // the right edge on the grid in page coordinates: the drift less in box coordinates
    let right = Nm(grid_at(20).0 - DRIFT);
    let outline = vec![
        old[0],
        Pt2::new(right, old[1].y),
        Pt2::new(right, old[2].y),
        old[3],
    ];
    e.execute(&reshape(outline.clone(), None))
        .expect("box.reshape of a drifted box");
    assert_eq!(box_of(&e).outline, outline);
    let touched_off_grid = vec![
        old[0],
        Pt2::new(grid_at(20), old[1].y),
        Pt2::new(grid_at(20), old[2].y),
        old[3],
    ];
    assert_eq!(
        rejection(e.execute(&reshape(touched_off_grid, None))),
        "the outline's corner at x 62.1, y 7.9 mm on page 102 is not on the drawing grid. Move it onto the grid."
    );
}

#[test]
fn reshape_rejections_write_nothing() {
    let mut e = engine(standard_box());
    let rev = e.model().rev();
    let before = lines(e.model());
    let good = || rect(20, 12);
    // No such representation; a representation without a box.
    let mut cmd = reshape(good(), None);
    cmd.rep = id(0x3ff);
    not_found(e.execute(&cmd));
    let mut cmd = reshape(good(), None);
    cmd.rep = REP_102G1;
    rejected_with(e.execute(&cmd), "no box");
    // Two outline vertices.
    invalid_at(e.execute(&reshape(vec![pt(0, 0), pt(G, 0)], None)), "/outline");
    // An off-grid vertex: 2 nm beside the grid (1 nm beside it is the grid's own number, doc 06a §2.1).
    let mut outline = good();
    outline[2] = pt(outline[2].x.0, outline[2].y.0 + 2);
    assert_eq!(
        rejection(e.execute(&reshape(outline, None))),
        "the outline's corner at x 60.9, y 39.7 mm on page 102 is not on the drawing grid. Move it onto the grid."
    );
    // Two CPs with one index.
    invalid_at(
        e.execute(&reshape(
            good(),
            Some(vec![
                box_cp(2, pt(2 * G, 0), Dir4::Up),
                box_cp(2, pt(4 * G, 0), Dir4::Up),
            ]),
        )),
        "/cps/1/idx",
    );
    // A CP off the outline (on the grid, inside the box).
    invalid_at(
        e.execute(&reshape(
            good(),
            Some(vec![
                box_cp(2, pt(2 * G, 0), Dir4::Up),
                box_cp(6, pt(2 * G, 2 * G), Dir4::Down),
            ]),
        )),
        "/cps/1/pos",
    );
    // A CP off the grid (on the outline), 2 nm along its edge.
    assert_eq!(
        rejection(e.execute(&reshape(
            good(),
            Some(vec![
                box_cp(6, pt(4 * G, 4 * G), Dir4::Down),
                box_cp(2, pt(2 * G + 2, 0), Dir4::Up),
            ]),
        ))),
        "the box's connection point at x 23.8, y 7.9 mm on page 102 is not on the drawing grid. Move it onto the grid."
    );
    // `cps` that leave out CP 6, at which a connection on the page ends.
    rejected_with(
        e.execute(&reshape(good(), Some(vec![box_cp(2, pt(2 * G, 0), Dir4::Up)]))),
        "Keep it in `cps`",
    );
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
}

// ---------------------------------------------------------------------------------------------------------
// An interruption point's members through `fields.set`

fn set_ip(f: Id<Function>, member: &str, value: serde_json::Value) -> ew_commands::commands::SetFields {
    ew_commands::commands::SetFields {
        kind: ew_commands::commands::KindName::Function,
        targets: vec![f.cast()],
        path: format!("kind.ip.{member}"),
        value,
        copies: Vec::new(),
    }
}

fn spec_of(e: &Engine, f: Id<Function>) -> ew_schema::IpSpec {
    match row(e, f).kind {
        FunctionKind::Ip(spec) => spec,
        _ => panic!("an IP function"),
    }
}

/// `kind.ip.name`, `direction`, `sort` and `star_source` are settable on an interruption point (renaming it from the
/// grid), each one undo step; `null` clears the sort; the external target and the rest of the record stay.
#[test]
fn fields_set_renames_an_ip_and_sets_its_direction_sort_and_star() {
    let mut e = engine(arrange_model(|_| {}));
    let before = row(&e, IP_A);
    e.execute(&set_ip(IP_A, "name", serde_json::json!("L-9")))
        .unwrap();
    e.execute(&set_ip(IP_A, "direction", serde_json::json!("undirected")))
        .unwrap();
    assert_eq!(spec_of(&e, IP_A).direction, IpDirection::Undirected);
    // A star source is a source point, so the direction is source before the star.
    e.execute(&set_ip(IP_A, "direction", serde_json::json!("source")))
        .unwrap();
    e.execute(&set_ip(IP_A, "star_source", serde_json::json!(true)))
        .unwrap();
    e.execute(&set_ip(IP_A, "sort", serde_json::json!(3))).unwrap();
    let spec = spec_of(&e, IP_A);
    assert_eq!(spec.name.as_str(), "L-9");
    assert_eq!(spec.direction, IpDirection::Source);
    assert!(spec.star_source);
    assert_eq!(spec.sort, Some(3));
    e.execute(&set_ip(IP_A, "sort", serde_json::Value::Null)).unwrap();
    assert_eq!(spec_of(&e, IP_A).sort, None);
    let after = row(&e, IP_A);
    assert_eq!(
        (after.def, after.device, after.role),
        (before.def, before.device, before.role)
    );
    // Undo takes the steps back one at a time.
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(spec_of(&e, IP_A).sort, Some(3));
}

/// An IP member on a function that is no interruption point is refused at `/path`; a value the member does not take
/// at `/value`; the external target is not settable here.
#[test]
fn fields_set_refuses_ip_members_on_other_functions_and_bad_values() {
    let mut e = engine(arrange_model(|_| {}));
    let rev = e.model().rev();
    invalid_at(
        e.execute(&set_ip(FN_T3, "name", serde_json::json!("L-9"))),
        "/path",
    );
    // The refusal names the function by its device's tag, never by its ID.
    match e.execute(&set_ip(FN_T3, "name", serde_json::json!("L-9"))) {
        Err(CmdError::InvalidParams { text, .. }) => {
            assert!(
                !text.english().contains(&FN_T3.to_string()),
                "{text}",
                text = text.english()
            );
            assert!(!text.english().contains('@'), "{text}", text = text.english());
            assert!(
                text.english().starts_with('-'),
                "a tag first: {text}",
                text = text.english()
            );
            assert!(
                text.english()
                    .contains(" is not an interruption point. It has no field"),
                "{text}",
                text = text.english()
            );
        }
        other => panic!("expected InvalidParams, got {other:?}"),
    }
    invalid_at(
        e.execute(&set_ip(IP_A, "direction", serde_json::json!("sideways"))),
        "/value",
    );
    invalid_at(e.execute(&set_ip(IP_A, "name", serde_json::json!(""))), "/value");
    invalid_at(
        e.execute(&set_ip(IP_A, "external", serde_json::Value::Null)),
        "/path",
    );
    assert_eq!(e.model().rev(), rev);
}

// ---------------------------------------------------------------------------------------------------------
// `copies` on connection.draw_to_ip and ip.place

/// The library of the copies (another library than the fixture's, so the copy is a new item).
const LIBRARY_F673: Uuid = Uuid::from_u128(0xf673_0000);

/// [`SYM_IP`] as a document of a new item of [`LIBRARY_F673`] (`lib/` JSON form, its copy identity as its ID and the
/// hash of its item), drawing the held FnDef of `ITEM_IP1`; with its copy ID.
fn new_ip_symbol() -> (Id<SymbolDef>, serde_json::Value) {
    let doc = ip_library()
        .into_iter()
        .find(|d| matches!(d, LibDocument::Symbol(c) if c.id == SYM_IP))
        .expect("the IP symbol");
    let (library, item) = (LIBRARY_F673, Uuid::from_u128(0xf673_0001));
    let identity: Id<SymbolDef> = ew_ids::v5::lib_copy_id(library, item);
    let mut v = serde_json::to_value(&doc).expect("a library document");
    v["library_id"] = serde_json::json!(library.to_string());
    v["item_id"] = serde_json::json!(item.to_string());
    v["id"] = serde_json::json!(identity.to_string());
    let hash = ew_format::library_copy_hash(&LibDocument::from_value(v.clone()).expect("a document"))
        .expect("a known kind");
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    v["sha256"] = serde_json::json!(format!("sha256:{hex}"));
    (identity, v)
}

fn held_symbols(e: &Engine) -> usize {
    e.model().table::<ew_schema::LibCopy<SymbolDef>>().iter().count()
}

#[test]
fn draw_to_ip_embeds_its_copies_in_the_same_undo_step() {
    let mut e = engine(ip_model(|_| {}));
    let before = lines(e.model());
    let symbols = held_symbols(&e);
    let (symbol, doc) = new_ip_symbol();
    let mut cmd = draw_to_ip(cp_param(FN_102G1, 1), pt(5 * G, 0), vec![pt(0, 0), pt(6 * G, 0)]);
    cmd.ip.symbol = symbol;
    not_found(e.execute(&cmd));
    cmd.copies = vec![doc];
    let r = e.execute(&cmd).expect("connection.draw_to_ip with copies");
    assert_eq!(created::<SymbolDef>(&r, Kind::Symbol), vec![symbol]);
    assert_eq!(held_symbols(&e), symbols + 1);
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before, "one undo step");
    assert_eq!(held_symbols(&e), symbols, "the copy went with the undo");
}

#[test]
fn ip_place_embeds_its_copies_in_the_same_undo_step() {
    let mut e = engine(ip_model(|_| {}));
    let before = lines(e.model());
    let symbols = held_symbols(&e);
    let (symbol, doc) = new_ip_symbol();
    let mut cmd = ew_commands::commands::PlaceIp {
        page: PAGE_102,
        symbol,
        fndef: None,
        pos: pt(5 * G, 0),
        orient: Orient2::default(),
        name: ident(IP_NAME),
        direction: IpDirection::Source,
        star_source: false,
        sort: None,
        external: None,
        copies: Vec::new(),
    };
    not_found(e.execute(&cmd));
    cmd.copies = vec![doc];
    let r = e.execute(&cmd).expect("ip.place with copies");
    assert_eq!(created::<SymbolDef>(&r, Kind::Symbol), vec![symbol]);
    assert_eq!(new_ips(&e).len(), 1);
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before, "one undo step");
    assert_eq!(held_symbols(&e), symbols, "the copy went with the undo");
}

// ---------------------------------------------------------------------------------------------------------
// A star source is a source point, and an external point takes no star; an external
// point at the end of a wire

/// The refusal of a starred point with another direction.
const NOT_SOURCE: &str =
    "a star source must be a source point. Set the direction to source, or clear the star.";
/// The refusal of a starred external point.
const EXTERNAL: &str = "an external point cannot be paired, so it cannot have a star. Clear the star.";

/// An external reference for the external points.
const XREF: Id<ew_schema::ExternalRef> = id(0x4e46);
/// An external interruption point "X-1", a source, drawn on page 102.
const IP_X: Id<Function> = id(0x213);
const REP_X: Id<Representation> = id(0x313);

fn xref_record() -> Record {
    Record::ExternalRef(ew_schema::ExternalRef {
        id: XREF,
        v: 1,
        project: None,
        location: Some(LOC),
        device: Some(ident("JE-N1000-03")),
        connection: None,
        source_ref: None,
        extra: Extra::new(),
    })
}

/// [`arrange_model`] with the external point [`IP_X`]; `A-1` starred when `star_a`.
fn star_model(star_a: bool) -> Model {
    arrange_model(|records| {
        records.push(xref_record());
        let mut x = ip_function(IP_X, "X-1", IpDirection::Source);
        if let FunctionKind::Ip(spec) = &mut x.kind {
            spec.external = Some(XREF);
        }
        records.push(Record::Function(x));
        records.push(ip_rep(REP_X, PAGE_102, IP_X, pt(8 * G, 2 * G)));
        if star_a {
            for r in records.iter_mut() {
                if let Record::Function(f) = r
                    && f.id == IP_A
                    && let FunctionKind::Ip(spec) = &mut f.kind
                {
                    spec.star_source = true;
                }
            }
        }
    })
}

fn place_ip_cmd(
    direction: IpDirection,
    star_source: bool,
    external: Option<Id<ew_schema::ExternalRef>>,
) -> ew_commands::commands::PlaceIp {
    ew_commands::commands::PlaceIp {
        page: PAGE_102,
        symbol: SYM_IP,
        fndef: None,
        pos: pt(5 * G, 0),
        orient: Orient2::default(),
        name: ident(IP_NAME),
        direction,
        star_source,
        sort: None,
        external,
        copies: Vec::new(),
    }
}

fn draw_to_ip_cmd(
    direction: IpDirection,
    star_source: bool,
    external: Option<Id<ew_schema::ExternalRef>>,
) -> DrawToIp {
    let mut cmd = draw_to_ip(cp_param(FN_102G1, 1), pt(5 * G, 0), vec![pt(0, 0), pt(6 * G, 0)]);
    cmd.ip.direction = direction;
    cmd.ip.star_source = star_source;
    cmd.ip.external = external;
    cmd
}

/// `ip.place` and `connection.draw_to_ip` refuse a starred target or undirected point and a starred external point,
/// in words, nothing made; a starred source is placed (and `ip.place` places an unstarred external point).
#[test]
fn ip_place_and_draw_to_ip_refuse_a_star_on_a_point_that_is_no_source_or_is_external() {
    type Make = fn(IpDirection, bool, Option<Id<ew_schema::ExternalRef>>) -> Box<dyn ew_commands::DynCommand>;
    let makers: [(&str, Make); 2] = [
        ("ip.place", |d, s, x| Box::new(place_ip_cmd(d, s, x))),
        ("connection.draw_to_ip", |d, s, x| {
            Box::new(draw_to_ip_cmd(d, s, x))
        }),
    ];
    for (name, make) in makers {
        let mut e = engine(ip_model(|r| r.push(xref_record())));
        let (rev, before) = (e.model().rev(), lines(e.model()));
        for direction in [IpDirection::Target, IpDirection::Undirected] {
            assert_eq!(
                rejection(e.execute(&*make(direction, true, None))),
                NOT_SOURCE,
                "{name}"
            );
        }
        assert_eq!(
            rejection(e.execute(&*make(IpDirection::Source, true, Some(XREF)))),
            EXTERNAL,
            "{name}"
        );
        if name == "ip.place" {
            assert_eq!(
                rejection(e.execute(&*make(IpDirection::Target, true, Some(XREF)))),
                EXTERNAL,
                "the external refusal first: clearing the star answers both"
            );
        }
        assert_eq!(e.model().rev(), rev, "{name}");
        assert_eq!(lines(e.model()), before, "{name}");
        e.execute(&*make(IpDirection::Source, true, None))
            .expect("a starred source");
        if name == "ip.place" {
            e.execute(&*make(IpDirection::Target, false, Some(XREF)))
                .expect("an unstarred external point");
        } else {
            assert!(spec_of(&e, new_ips(&e)[0].id).star_source);
        }
    }
}

/// `connection.draw_to_ip` takes an external target as `ip.place` does: the point is external and wired, in
/// one undo step; a missing external reference is not found.
#[test]
fn draw_to_ip_writes_the_external_target_in_one_undo_step() {
    let mut e = engine(ip_model(|r| r.push(xref_record())));
    let before = lines(e.model());
    not_found(e.execute(&draw_to_ip_cmd(IpDirection::Source, false, Some(id(0xdeaf)))));
    let r = e
        .execute(&draw_to_ip_cmd(IpDirection::Source, false, Some(XREF)))
        .expect("connection.draw_to_ip with an external target");
    let f = new_ips(&e)[0].id;
    assert_eq!(spec_of(&e, f).external, Some(XREF));
    let c = row(&e, typed::<Connection>(r.outcome.primary.expect("primary")));
    assert_eq!(c.b, cp(f, 0));
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before, "one undo step");
}

fn set_ips(
    targets: &[Id<Function>],
    member: &str,
    value: serde_json::Value,
) -> ew_commands::commands::SetFields {
    let mut cmd = set_ip(targets[0], member, value);
    cmd.targets = targets.iter().map(|t| t.cast()).collect();
    cmd
}

/// `fields.set` refuses a star on a target point, a direction other than source on a starred point and a star on an
/// external point, naming the point; a call over two points with one bad point writes nothing.
#[test]
fn fields_set_refuses_a_bad_star_naming_the_point() {
    let mut e = engine(star_model(false));
    e.execute(&set_ip(IP_B, "direction", serde_json::json!("target")))
        .unwrap();
    let (rev, before) = (e.model().rev(), lines(e.model()));
    assert_eq!(
        rejection(e.execute(&set_ip(IP_B, "star_source", serde_json::json!(true)))),
        format!("interruption point B-1: {NOT_SOURCE}")
    );
    assert_eq!(
        rejection(e.execute(&set_ip(IP_X, "star_source", serde_json::json!(true)))),
        format!("interruption point X-1: {EXTERNAL}")
    );
    // Two points, the second bad: the whole call is refused, nothing written.
    assert_eq!(
        rejection(e.execute(&set_ips(&[IP_A, IP_B], "star_source", serde_json::json!(true)))),
        format!("interruption point B-1: {NOT_SOURCE}")
    );
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
    // A starred source refuses another direction.
    e.execute(&set_ip(IP_A, "star_source", serde_json::json!(true)))
        .expect("a starred source");
    let (rev, before) = (e.model().rev(), lines(e.model()));
    assert_eq!(
        rejection(e.execute(&set_ip(IP_A, "direction", serde_json::json!("undirected")))),
        format!("interruption point A-1: {NOT_SOURCE}")
    );
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
}

fn set_many(edits: Vec<ew_commands::commands::SetFields>) -> ew_commands::commands::SetManyFields {
    ew_commands::commands::SetManyFields {
        edits,
        copies: Vec::new(),
    }
}

/// `fields.set_many` judges each point after all of its entries: setting target and clearing the star passes;
/// setting target alone on a starred point, or one bad point among two, refuses the whole call.
#[test]
fn fields_set_many_judges_each_point_after_all_its_entries() {
    let mut e = engine(star_model(true));
    let (rev, before) = (e.model().rev(), lines(e.model()));
    assert_eq!(
        rejection(e.execute(&set_many(vec![set_ip(
            IP_A,
            "direction",
            serde_json::json!("target")
        )]))),
        format!("interruption point A-1: {NOT_SOURCE}")
    );
    assert_eq!(
        rejection(e.execute(&set_many(vec![
            set_ip(IP_C, "star_source", serde_json::json!(true)),
            set_ip(IP_X, "star_source", serde_json::json!(true)),
        ]))),
        format!("interruption point X-1: {EXTERNAL}")
    );
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
    // The direction first, the star cleared after: the point is judged once, at the end.
    e.execute(&set_many(vec![
        set_ip(IP_A, "direction", serde_json::json!("target")),
        set_ip(IP_A, "star_source", serde_json::json!(false)),
    ]))
    .expect("a set_many that sets target and clears the star");
    let spec = spec_of(&e, IP_A);
    assert_eq!((spec.direction, spec.star_source), (IpDirection::Target, false));
}

/// The star cleared first and the direction after passes as the other order does; a call that fixes one point
/// (A's star cleared with its direction) and breaks another (B made a starred target) is refused whole, naming B.
#[test]
fn fields_set_many_star_in_either_order_and_one_point_fixed_another_broken() {
    let mut e = engine(star_model(true));
    let (rev, before) = (e.model().rev(), lines(e.model()));
    assert_eq!(
        rejection(e.execute(&set_many(vec![
            set_ip(IP_A, "direction", serde_json::json!("target")),
            set_ip(IP_A, "star_source", serde_json::json!(false)),
            set_ip(IP_B, "star_source", serde_json::json!(true)),
            set_ip(IP_B, "direction", serde_json::json!("target")),
        ]))),
        format!("interruption point B-1: {NOT_SOURCE}")
    );
    assert_eq!(e.model().rev(), rev);
    assert_eq!(lines(e.model()), before);
    // The star cleared first, the direction after.
    e.execute(&set_many(vec![
        set_ip(IP_A, "star_source", serde_json::json!(false)),
        set_ip(IP_A, "direction", serde_json::json!("target")),
    ]))
    .expect("a set_many that clears the star and sets target");
    let spec = spec_of(&e, IP_A);
    assert_eq!((spec.direction, spec.star_source), (IpDirection::Target, false));
}
