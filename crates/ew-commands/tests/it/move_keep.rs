// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `rep.move` to another page with `keep` (doc 06 §3.4): a wire whose other end stays behind is kept as a pair of
//! interruption points, the source where the wire left the page left, the target away from the moved pin; a junction stays
//! with the larger part, in a net of several junctions too; a pair's name taken goes on in its series; a wire with no
//! free grid point on its path is refused in words; one undo step.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeSet;

use crate::common;

use common::*;
use ew_commands::commands::{KeepAsIps, MoveReps};
use ew_commands::{DrawnPages, Made, Origin, Worse};
use ew_ids::{Id, Uuid};
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{
    Connection, Device, Dir4, Endpoint, Extra, FnRole, Function, FunctionKind, IpDirection, Junction,
    LibCopy, LibDocument, Record, Representation, SymbolCp, SymbolDef,
};
use ew_units::{Nm, Pt2};

/// An item whose FnDef has one CP, the interruption point's.
const ITEM_IP: Uuid = Uuid::from_u128(0x9311);
/// An interruption-point symbol: one CP at its insertion point.
const SYM_IP: Id<SymbolDef> = id(0x84);

/// A symbol of the two-CP item that draws the first CP alone.
const SYM_FIRST: Id<SymbolDef> = id(0x85);

const DEVS: [Id<Device>; 4] = [id(0x1a0), id(0x1a1), id(0x1a2), id(0x1a3)];
const FNS: [Id<Function>; 4] = [id(0x2a0), id(0x2a1), id(0x2a2), id(0x2a3)];
const REPS: [Id<Representation>; 4] = [id(0x3a0), id(0x3a1), id(0x3a2), id(0x3a3)];
const J1: Id<Junction> = id(0x5a0);
const J2: Id<Junction> = id(0x5a1);

/// The symbols A, B, C, D on page 102: their CP 0 at (8G, 4G), (2G, 4G), (2G, 8G) and (8G, 8G).
const AT: [(i64, i64); 4] = [(8, 4), (2, 4), (2, 8), (8, 8)];

fn at(i: usize) -> Pt2 {
    pt(AT[i].0 * G, AT[i].1 * G)
}

/// An interruption-point symbol `symbol` drawing the FnDef `item` of `library`: one CP at its insertion point.
fn ip_symbol(symbol: Id<SymbolDef>, library: Uuid, item: Uuid) -> LibCopy<SymbolDef> {
    let mut ip = symbol_using(symbol, library, item);
    ip.item.cps = ew_schema::KeyedList::from_vec(vec![SymbolCp {
        idx: 0,
        fn_cp: 0,
        pos: pt(0, 0),
        dir: Dir4::Left,
        discipline: Default::default(),
        interface: None,
        port_label: None,
        extra: Extra::new(),
    }])
    .expect("one CP");
    ip
}

/// The library of these tests: the mini project's, the two-CP symbol and the interruption-point symbol.
fn lib() -> Vec<LibDocument> {
    let mut lib = library();
    lib.push(LibDocument::Fndef(fndef_copy_for(LIBRARY_X, ITEM_IP, &["1"])));
    lib.push(LibDocument::Symbol(ip_symbol(SYM_IP, LIBRARY_X, ITEM_IP)));
    lib.push(LibDocument::Symbol(ip_symbol(SYM_FIRST, LIBRARY_X, ITEM_X)));
    lib
}

/// The library of interruption-point documents the project does not hold.
const LIBRARY_NEW: Uuid = Uuid::from_u128(0x9320_0000);

/// `doc` as the document of `item` of [`LIBRARY_NEW`] (`lib/` JSON form: its copy identity as its ID and the hash of
/// its item), with its copy ID.
fn new_document(doc: LibDocument, item: Uuid) -> (Uuid, serde_json::Value) {
    let identity: Id<()> = ew_ids::v5::lib_copy_id(LIBRARY_NEW, item);
    let mut v = serde_json::to_value(&doc).expect("a library document");
    v["library_id"] = serde_json::json!(LIBRARY_NEW.to_string());
    v["item_id"] = serde_json::json!(item.to_string());
    v["id"] = serde_json::json!(identity.to_string());
    let hash = ew_format::library_copy_hash(&LibDocument::from_value(v.clone()).expect("a document"))
        .expect("a known kind");
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    v["sha256"] = serde_json::json!(format!("sha256:{hex}"));
    (identity.as_uuid(), v)
}

/// `keep` with an interruption-point symbol and its FnDef the project does not hold, as their documents.
fn keep_new() -> KeepAsIps {
    let (fn_item, sym_item) = (Uuid::from_u128(0x9320_0001), Uuid::from_u128(0x9320_0002));
    let (_, fndef) = new_document(
        LibDocument::Fndef(fndef_copy_for(LIBRARY_NEW, fn_item, &["1"])),
        fn_item,
    );
    let (symbol, doc) = new_document(
        LibDocument::Symbol(ip_symbol(id(0x85), LIBRARY_NEW, fn_item)),
        sym_item,
    );
    KeepAsIps {
        source: Id::from_uuid(symbol),
        target: Id::from_uuid(symbol),
        copies: vec![fndef, doc],
        alone: false,
    }
}

/// The mini project with the symbols A to D on page 102, wired by `wires` (each `(id, a, b, route)`), with the
/// junctions `junctions` (each `(id, at, wires)`).
fn model(
    wires: &[(u128, Endpoint, Endpoint, Vec<Pt2>)],
    junctions: &[(Id<Junction>, Pt2, Vec<u128>)],
) -> Model {
    model_with(wires, junctions, |_| {})
}

/// [`model`] with its records changed by `edit` before the model is made.
fn model_with(
    wires: &[(u128, Endpoint, Endpoint, Vec<Pt2>)],
    junctions: &[(Id<Junction>, Pt2, Vec<u128>)],
    edit: impl FnOnce(&mut Vec<Record>),
) -> Model {
    let (project, mut records, _) = mini_project_parts();
    for i in 0..4 {
        records.push(Record::Device(device(DEVS[i], "K", 71 + i as u32)));
        records.push(Record::Function(function(
            FNS[i],
            DEVS[i],
            fndef_two(),
            FnRole::Main,
        )));
        let mut r = rep(REPS[i], PAGE_102, vec![FNS[i]]);
        r.symbol = SYM_TWO;
        r.pos = at(i);
        records.push(Record::Representation(r));
    }
    for (n, a, b, route) in wires {
        let mut c = connection(id(*n), Some(PAGE_102), a.clone(), b.clone());
        c.route = route.clone();
        records.push(Record::Connection(c));
    }
    for (j, p, seq) in junctions {
        let mut jr = junction(*j, PAGE_102, seq.iter().map(|n| id(*n)).collect());
        jr.at = *p;
        records.push(Record::Junction(jr));
    }
    edit(&mut records);
    Model::from_records(project, records, lib()).expect("valid model")
}

fn keep() -> KeepAsIps {
    KeepAsIps {
        source: SYM_IP,
        target: SYM_IP,
        copies: Vec::new(),
        alone: false,
    }
}

/// `rep.move` of the symbols `which` to page 101 with `keep`.
fn move_to_101(which: &[usize]) -> MoveReps {
    MoveReps {
        reps: which.iter().map(|i| REPS[*i]).collect(),
        delta: pt(0, 0),
        page: Some(PAGE_101),
        steps: None,
        items: Vec::new(),
        routes: Vec::new(),
        connect: Vec::new(),
        into: None,
        keep: Some(keep()),
    }
}

/// The interruption points the move made: (name, direction, page, the point of its CP), the source first.
fn ips(e: &ew_commands::Engine) -> Vec<(String, IpDirection, Id<ew_schema::Page>, Pt2)> {
    let mut out = Vec::new();
    for f in rows::<Function>(e) {
        let FunctionKind::Ip(spec) = &f.kind else { continue };
        if [FN_IP_101, FN_IP_102].contains(&f.id) {
            continue;
        }
        let r = rows::<Representation>(e)
            .into_iter()
            .find(|r| r.functions == vec![f.id])
            .expect("its representation");
        out.push((spec.name.to_string(), spec.direction.clone(), r.page, r.pos));
    }
    out.sort_by_key(|(_, d, _, _)| *d != IpDirection::Source);
    out
}

/// The wire whose ends are `x` and `y`, in either order.
fn wire_between(e: &ew_commands::Engine, x: &Endpoint, y: &Endpoint) -> Option<Connection> {
    rows::<Connection>(e)
        .into_iter()
        .find(|c| (c.a == *x && c.b == *y) || (c.a == *y && c.b == *x))
}

/// The CP of the point of `direction` the move made.
fn ip_end(e: &ew_commands::Engine, direction: IpDirection) -> Endpoint {
    let f = rows::<Function>(e)
        .into_iter()
        .filter(|f| ![FN_IP_101, FN_IP_102].contains(&f.id))
        .find(|f| matches!(&f.kind, FunctionKind::Ip(s) if s.direction == direction))
        .expect("the point");
    Endpoint::Cp(f.id, 0)
}

/// Whether `at` lies on the drawn `path`.
fn on_path(at: Pt2, path: &[Pt2]) -> bool {
    path.windows(2).any(|w| {
        let within = |a: Nm, v: Nm, b: Nm| a.min(b) <= v && v <= a.max(b);
        within(w[0].x, at.x, w[1].x) && within(w[0].y, at.y, w[1].y)
    })
}

/// Checks that `joined` is drawn from the target point at `point` to `end`, with a straight stretch that has room for a
/// wire's number (8 mm).
fn assert_led(joined: &Connection, point: Pt2, end: Pt2) {
    let route = &joined.route;
    let mut ends = [route.first(), route.last()].map(|p| *p.expect("a drawn wire"));
    ends.sort();
    let mut wanted = [point, end];
    wanted.sort();
    assert_eq!(ends, wanted, "from the point to the pin");
    let long = |w: &[Pt2]| (w[0].x.0 - w[1].x.0).abs() + (w[0].y.0 - w[1].y.0).abs();
    assert!(route.windows(2).any(|w| long(w) >= 8_000_000), "{route:?}");
}

/// A plain wire: the source point stands where the wire left page 102, the wire shortened to it; the target point
/// stands on page 101 away from the moved pin, joined to it by a wire with room for its number; one name for the pair,
/// said in the move's notice; one undo step.
#[test]
fn a_wire_to_a_symbol_that_stays_becomes_a_pair_of_interruption_points() {
    let w = 0x4a0;
    let mut e = engine(model(
        &[(w, cp(FNS[0], 0), cp(FNS[1], 0), vec![at(0), at(1)])],
        &[],
    ));
    let before = lines(e.model());
    let r = e.execute(&move_to_101(&[0])).expect("the move");
    let pair = ips(&e);
    assert_eq!(pair.len(), 2, "{pair:?}");
    let (source, target) = (&pair[0], &pair[1]);
    assert_eq!((&source.1, source.2), (&IpDirection::Source, PAGE_102));
    assert_eq!((&target.1, target.2), (&IpDirection::Target, PAGE_101));
    assert_eq!(source.0, target.0, "one name for the pair");
    assert_eq!(source.3, at(0), "the source where the wire left the page");
    let kept = row::<Connection>(&e, id(w));
    assert_eq!(kept.page, Some(PAGE_102));
    assert_eq!(
        (kept.a.clone(), kept.b.clone()),
        (ip_end(&e, IpDirection::Source), cp(FNS[1], 0))
    );
    assert_eq!(kept.route, vec![at(0), at(1)]);
    let joined =
        wire_between(&e, &ip_end(&e, IpDirection::Target), &cp(FNS[0], 0)).expect("the joining wire");
    assert_eq!(joined.page, Some(PAGE_101));
    assert_led(&joined, target.3, at(0));
    assert!(
        r.outcome.notices.iter().any(|n| n.english().ends_with(&format!(
            "is kept as the pair of interruption points {}",
            source.0
        ))),
        "{:?}",
        r.outcome.notices
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before, "one undo step");
}

/// A wire to a connection point that no symbol of the page draws has no line there: it is cut nowhere and holds nothing
/// back, but goes with the symbol at its other end, with `keep` and without.
#[test]
fn a_wire_without_a_line_on_the_page_goes_with_its_drawn_end() {
    let w = 0x4a0;
    let undrawn = |records: &mut Vec<Record>| {
        for r in records {
            if let Record::Representation(r) = r
                && r.id == REPS[1]
            {
                r.symbol = SYM_FIRST;
            }
        }
    };
    for keep in [Some(keep()), None] {
        let mut e = engine(model_with(
            &[(w, cp(FNS[0], 0), cp(FNS[1], 1), vec![])],
            &[],
            undrawn,
        ));
        let kept = keep.is_some();
        let cmd = MoveReps {
            keep,
            ..move_to_101(&[0])
        };
        e.execute(&cmd).unwrap_or_else(|why| panic!("keep {kept}: {why}"));
        assert_eq!(ips(&e), []);
        let wire = row::<Connection>(&e, id(w));
        assert_eq!(
            (wire.page, &wire.a, &wire.b),
            (Some(PAGE_101), &cp(FNS[0], 0), &cp(FNS[1], 1))
        );
    }
}

/// A symbol whose copy says none of its function's points draws the function as a whole: its wire is one the page has,
/// with nowhere to cut it, so the move is refused in words.
#[test]
fn a_wire_whose_symbol_says_no_point_is_refused_in_words() {
    let mut e = engine(mini_model());
    let cmd = MoveReps {
        reps: vec![REP_101F1],
        page: Some(PAGE_102),
        ..move_to_101(&[])
    };
    assert!(cmd.keep.is_some());
    let why = e.execute(&cmd).expect_err("nowhere to cut").to_string();
    assert!(why.contains("on the old page; move both ends together"), "{why}");
}

/// A junction with more wires to symbols that stay stays; the wire from it to the moved symbol becomes the pair.
#[test]
fn a_junction_stays_with_the_symbols_that_stay() {
    let j = pt(5 * G, 4 * G);
    let wires = [
        (0x4a1, cp(FNS[0], 0), at_junction(J1), vec![at(0), j]),
        (0x4a2, at_junction(J1), cp(FNS[1], 0), vec![j, at(1)]),
        (
            0x4a3,
            at_junction(J1),
            cp(FNS[2], 0),
            vec![j, pt(5 * G, 8 * G), at(2)],
        ),
    ];
    let mut e = engine(model(&wires, &[(J1, j, vec![0x4a1, 0x4a2, 0x4a3])]));
    e.execute(&move_to_101(&[0])).expect("the move");
    assert_eq!(row::<Junction>(&e, J1).page, PAGE_102, "the junction stays");
    let pair = ips(&e);
    assert_eq!(pair.len(), 2, "{pair:?}");
    assert_eq!(pair[0].3, at(0), "the source where the wire left");
    let kept = row::<Connection>(&e, id(0x4a1));
    assert_eq!((kept.page, kept.b.clone()), (Some(PAGE_102), at_junction(J1)));
}

/// A junction with more wires to moved symbols goes with them, those wires too; the wire from it to the symbol that
/// stays becomes the pair, its target point joined to the junction on the new page.
#[test]
fn a_junction_goes_with_the_moved_symbols_when_they_are_more() {
    let j = pt(5 * G, 4 * G);
    let wires = [
        (0x4a1, cp(FNS[0], 0), at_junction(J1), vec![at(0), j]),
        (0x4a2, at_junction(J1), cp(FNS[1], 0), vec![j, at(1)]),
        (
            0x4a3,
            at_junction(J1),
            cp(FNS[2], 0),
            vec![j, pt(5 * G, 8 * G), at(2)],
        ),
    ];
    let mut e = engine(model(&wires, &[(J1, j, vec![0x4a1, 0x4a2, 0x4a3])]));
    e.execute(&move_to_101(&[0, 1])).expect("the move");
    let junction = row::<Junction>(&e, J1);
    assert_eq!(junction.page, PAGE_101, "the junction goes with the larger part");
    for w in [0x4a1, 0x4a2] {
        assert_eq!(
            row::<Connection>(&e, id(w)).page,
            Some(PAGE_101),
            "its wires to the moved symbols"
        );
    }
    let pair = ips(&e);
    assert_eq!(pair.len(), 2, "{pair:?}");
    assert_eq!(
        (pair[0].2, pair[0].3),
        (PAGE_102, j),
        "the source where the junction stood"
    );
    assert_eq!(pair[1].2, PAGE_101);
    let kept = row::<Connection>(&e, id(0x4a3));
    assert_eq!(kept.page, Some(PAGE_102));
    assert_eq!(
        kept.route.first(),
        Some(&j),
        "shortened to the source point: {:?}",
        kept.route
    );
    let joined =
        wire_between(&e, &ip_end(&e, IpDirection::Target), &at_junction(J1)).expect("the joining wire");
    assert_led(&joined, pair[1].3, j);
    assert!(
        junction.sequence.contains(&joined.id),
        "the junction's wire order names the new wire"
    );
    assert!(!junction.sequence.contains(&id(0x4a3)));
}

/// A net of several junctions is settled junction by junction: a line that runs on past the moved symbols stays whole
/// (a pair for each moved symbol), a junction most of whose wires go goes with them (the wire on to the next junction
/// is the pair), and a net that goes whole is not cut. The pair takes the name of the net's potential, wherever it is cut.
#[test]
fn a_net_with_two_junctions_is_cut_where_it_parts() {
    let (j1, j2) = (pt(5 * G, 4 * G), pt(5 * G, 8 * G));
    let wires = [
        (0x4a1, cp(FNS[0], 0), at_junction(J1), vec![at(0), j1]),
        (0x4a2, at_junction(J1), cp(FNS[1], 0), vec![j1, at(1)]),
        (0x4a3, at_junction(J1), at_junction(J2), vec![j1, j2]),
        (0x4a4, at_junction(J2), cp(FNS[2], 0), vec![j2, at(2)]),
        (0x4a5, at_junction(J2), cp(FNS[3], 0), vec![j2, at(3)]),
    ];
    let mut names: BTreeSet<String> = BTreeSet::new();
    // Moves `which`: the page of each junction, the wires that end at a source point there, the wires that are on
    // page 101 as they were.
    let mut moved = |which: &[usize]| {
        let mut e = engine(model(
            &wires,
            &[
                (J1, j1, vec![0x4a1, 0x4a2, 0x4a3]),
                (J2, j2, vec![0x4a3, 0x4a4, 0x4a5]),
            ],
        ));
        e.execute(&move_to_101(which)).expect("the move");
        if which.len() < 4 {
            names.insert(ips(&e)[0].0.clone());
        }
        let sources: BTreeSet<Id<Function>> = (rows::<Function>(&e).into_iter())
            .filter(|f| ![FN_IP_101, FN_IP_102].contains(&f.id))
            .filter(|f| matches!(&f.kind, FunctionKind::Ip(s) if s.direction == IpDirection::Source))
            .map(|f| f.id)
            .collect();
        let at_source = |end: &Endpoint| matches!(end, Endpoint::Cp(f, _) if sources.contains(f));
        let cut: Vec<u128> = [0x4a1, 0x4a2, 0x4a3, 0x4a4, 0x4a5]
            .into_iter()
            .filter(|w| {
                let c = row::<Connection>(&e, id(*w));
                c.page == Some(PAGE_102) && (at_source(&c.a) || at_source(&c.b))
            })
            .collect();
        assert_eq!(sources.len(), cut.len(), "a source for each wire cut");
        let went: Vec<u128> = [0x4a1, 0x4a2, 0x4a3, 0x4a4, 0x4a5]
            .into_iter()
            .filter(|w| row::<Connection>(&e, id(*w)).page == Some(PAGE_101))
            .collect();
        let pages = [J1, J2].map(|j| row::<Junction>(&e, j).page);
        (pages, cut, went)
    };
    assert_eq!(moved(&[0]), ([PAGE_102; 2], vec![0x4a1], vec![]));
    assert_eq!(moved(&[0, 2]), ([PAGE_102; 2], vec![0x4a1, 0x4a4], vec![]));
    assert_eq!(
        moved(&[0, 1]),
        ([PAGE_101, PAGE_102], vec![0x4a3], vec![0x4a1, 0x4a2])
    );
    assert_eq!(
        moved(&[0, 1, 2, 3]),
        ([PAGE_101; 2], vec![], vec![0x4a1, 0x4a2, 0x4a3, 0x4a4, 0x4a5])
    );
    assert_eq!(names.len(), 1, "one potential: {names:?}");
    assert!(!names.contains("IP"), "{names:?}");
}

/// The interruption point's symbol and FnDef copies `keep` brings are embedded only when the move cuts a wire: a move
/// that cuts none leaves the project's library copies as they were; one that cuts a wire embeds both and draws its
/// pair with them.
#[test]
fn the_points_documents_are_embedded_only_when_the_move_cuts_a_wire() {
    let held = |e: &ew_commands::Engine| {
        (
            e.model().table::<LibCopy<SymbolDef>>().iter().count(),
            e.model().table::<LibCopy<ew_schema::FnDef>>().iter().count(),
        )
    };
    let keep = keep_new();
    let mut e = engine(model(&[], &[]));
    let before = held(&e);
    e.execute(&MoveReps {
        keep: Some(keep.clone()),
        ..move_to_101(&[0])
    })
    .expect("the move");
    assert_eq!(
        row::<Representation>(&e, REPS[0]).page,
        PAGE_101,
        "the symbol moves"
    );
    assert_eq!(held(&e), before, "no library copy is added");
    let mut e = engine(model(
        &[(0x4a0, cp(FNS[0], 0), cp(FNS[1], 0), vec![at(0), at(1)])],
        &[],
    ));
    e.execute(&MoveReps {
        keep: Some(keep.clone()),
        ..move_to_101(&[0])
    })
    .expect("the move");
    assert_eq!(
        held(&e),
        (before.0 + 1, before.1 + 1),
        "the point's symbol and FnDef"
    );
    let drawn = rows::<Representation>(&e)
        .into_iter()
        .filter(|r| r.symbol == keep.source)
        .count();
    assert_eq!(drawn, 2, "the pair is drawn with the new symbol");
}

/// The name of the pair of the plain wire from A to B, the one move of A makes on the mini project.
fn plain_pair_name() -> String {
    let mut e = engine(model(
        &[(0x4a0, cp(FNS[0], 0), cp(FNS[1], 0), vec![at(0), at(1)])],
        &[],
    ));
    e.execute(&move_to_101(&[0])).expect("the move");
    ips(&e)[0].0.clone()
}

/// A pair whose name an interruption point of the project has already takes the next name of its series.
#[test]
fn a_pair_whose_name_is_taken_goes_on_in_its_series() {
    let name = plain_pair_name();
    let mut e = engine(model_with(
        &[(0x4a0, cp(FNS[0], 0), cp(FNS[1], 0), vec![at(0), at(1)])],
        &[],
        |records| {
            for r in records.iter_mut() {
                if let Record::Function(f) = r
                    && [FN_IP_101, FN_IP_102].contains(&f.id)
                    && let FunctionKind::Ip(spec) = &mut f.kind
                {
                    spec.name = name.parse().expect("an identifier");
                }
            }
        },
    ));
    e.execute(&move_to_101(&[0])).expect("the move");
    let pair = ips(&e);
    let next = ew_commands::commands::next_in_series(&name);
    assert_eq!(
        pair.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(),
        [next.as_str(), next.as_str()],
        "{name} is taken"
    );
}

/// Two wires of one potential cut by one move make two pairs: the second takes the next name of the series, each source
/// point stands on its own wire's old path, and no two points share a place.
#[test]
fn two_pairs_of_one_potential_in_one_move_take_two_names_and_two_places() {
    let name = plain_pair_name();
    let mut e = engine(model(
        &[
            (0x4a0, cp(FNS[0], 0), cp(FNS[1], 0), vec![at(0), at(1)]),
            (
                0x4a1,
                cp(FNS[0], 0),
                cp(FNS[2], 0),
                vec![at(0), pt(8 * G, 6 * G), pt(2 * G, 6 * G), at(2)],
            ),
        ],
        &[],
    ));
    let r = e.execute(&move_to_101(&[0])).expect("the move");
    let next = ew_commands::commands::next_in_series(&name);
    let pairs = ips(&e);
    assert_eq!(pairs.len(), 4, "{pairs:?}");
    let places: BTreeSet<_> = pairs.iter().map(|p| (p.2, p.3)).collect();
    assert_eq!(places.len(), 4, "{pairs:?}");
    let corner = [at(0), pt(8 * G, 6 * G), pt(2 * G, 6 * G), at(2)];
    for (n, path) in [(&name, &[at(0), at(1)][..]), (&next, &corner)] {
        let of: Vec<_> = pairs.iter().filter(|p| &p.0 == n).collect();
        assert_eq!(of.len(), 2, "{n}: {pairs:?}");
        assert!(
            of.iter()
                .any(|p| (&p.1, p.2) == (&IpDirection::Source, PAGE_102) && on_path(p.3, path)),
            "{n}: {pairs:?}"
        );
        assert!(
            of.iter().any(|p| (&p.1, p.2) == (&IpDirection::Target, PAGE_101)),
            "{n}: {pairs:?}"
        );
    }
    assert_eq!(r.outcome.notices.len(), 2, "{:?}", r.outcome.notices);
}

/// A wire whose old path has no free grid point left is refused in words, and nothing is written: the unrouted wire
/// from A to C runs on no grid line, so its only point is A's pin, where the pin of B stands that stays.
#[test]
fn a_wire_without_a_free_grid_point_on_its_path_is_refused_in_words() {
    let mut e = engine(model_with(
        &[(0x4a0, cp(FNS[0], 0), cp(FNS[2], 0), Vec::new())],
        &[],
        |records| {
            for r in records.iter_mut() {
                if let Record::Representation(rep) = r
                    && rep.id == REPS[1]
                {
                    rep.pos = at(0);
                }
            }
        },
    ));
    let rev = e.model().rev();
    let why = reason(e.execute(&move_to_101(&[0])));
    assert!(why.contains("has no free grid point left on its path"), "{why}");
    assert_eq!(e.model().rev(), rev, "nothing is written");
}

/// A wire kept as a pair of interruption points is one wire still (doc 13 §2.3): it keeps its typed length, its colour
/// and each end set by hand at its clamp, whichever of its ends moves, and each end is held once (the joining wire on
/// the new page takes no copy of the wire's values).
#[test]
fn a_wire_kept_as_a_pair_keeps_its_values_each_end_once() {
    let w = 0x4a0;
    let (x, y) = (cp(FNS[0], 0), cp(FNS[1], 0));
    for moving in [0, 1] {
        let plain = model(&[(w, x.clone(), y.clone(), vec![at(0), at(1)])], &[]);
        let mut e = engine(with_wire_values(
            &plain,
            (&x, &y),
            400,
            Some("BU"),
            [Some("bare"), Some("ring_lug")],
        ));
        e.execute(&move_to_101(&[moving])).expect("the move");
        assert_eq!(
            wire_seen(e.model(), &x, &y),
            Some((
                Some(400),
                Some("[\"BU\"]".into()),
                [Some("bare".into()), Some("ring_lug".into())]
            )),
            "symbol {moving} moved"
        );
        let held: usize = rows::<Connection>(&e)
            .iter()
            .map(|c| usize::from(c.overrides.end_a.is_some()) + usize::from(c.overrides.end_b.is_some()))
            .sum();
        assert_eq!(held, 2, "symbol {moving} moved: each end held once");
    }
}

/// A judge that takes each point's third place, or its last, and finds the page left worse.
struct Third;

impl DrawnPages for Third {
    fn choose(
        &self,
        _: &Model,
        _: &Model,
        _: &[ew_model::Op],
        _: &BTreeSet<Id<Representation>>,
        made: &[Made],
    ) -> Vec<usize> {
        made.iter().map(|m| 2.min(m.places() - 1)).collect()
    }

    fn worse(
        &self,
        _: &Model,
        _: &Model,
        _: &[ew_model::Op],
        pages: &BTreeSet<Id<ew_schema::Page>>,
    ) -> Vec<Worse> {
        assert_eq!(*pages, BTreeSet::from([PAGE_101, PAGE_102]));
        vec![Worse {
            page: PAGE_102,
            faults: 2,
            unmarked: 1,
        }]
    }
}

/// Doc 06a §6.1 rules 6 and 7: a judge of the drawn pages sets the points and their wires elsewhere in the move's own
/// transaction, one undo step, and what it finds worse is said, a wire off its mark by a sentence of its own.
#[test]
fn a_judge_of_the_drawn_pages_sets_the_points_in_the_moves_own_step() {
    let wire = (
        0x4a0,
        Endpoint::Cp(FNS[0], 0),
        Endpoint::Cp(FNS[1], 0),
        vec![at(0), at(1)],
    );
    let mut planned = engine(model(std::slice::from_ref(&wire), &[]));
    planned.execute(&move_to_101(&[0])).expect("the move");
    let mut e = engine(model(&[wire], &[]));
    e.read_drawn_pages(Box::new(Third));
    let r = e.execute(&move_to_101(&[0])).expect("the move");
    let (first, now) = (ips(&planned), ips(&e));
    assert_eq!(now.len(), 2);
    for ((_, direction, page, was), (_, _, _, at)) in first.iter().zip(&now) {
        assert_ne!(was, at, "{direction:?} on {page}");
        let end = ip_end(&e, direction.clone());
        let led = rows::<Connection>(&e)
            .into_iter()
            .find(|c| c.a == end || c.b == end);
        let route = led.expect("its wire").route;
        assert!(
            route.first() == Some(at) || route.last() == Some(at),
            "{route:?} to {at:?}"
        );
    }
    let said: Vec<String> = r.outcome.notices.iter().map(|n| n.english()).collect();
    for line in [
        "page 102 gets 2 new faults in what it draws; Check project names them",
        "1 wire on page 102 no longer crosses a mark that names it: lead it across its mark, or draw a mark across it",
    ] {
        assert!(said.iter().any(|n| n == line), "{line}: {said:?}");
    }
    e.undo(&Origin::Gui).expect("one step");
    assert!(ips(&e).is_empty());
    assert!(wire_between(&e, &Endpoint::Cp(FNS[0], 0), &Endpoint::Cp(FNS[1], 0)).is_some());
}
