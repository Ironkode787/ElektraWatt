// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A strip's bridge drawn on a schematic page (doc 08 §6.5): a line across the leads of the terminals it
//! joins where they stand in one row, with a dot on each; a terminal between them that it does not join is crossed
//! without a dot; a terminal of it in another row joins no line, and a row with one terminal of it draws nothing.

use std::sync::Arc;

use ew_dl::{Brush, Item, ItemKind, Layer, PathEl};
use ew_ids::{Id, Uuid};
use ew_scene::page::{BridgeView, JUNCTION_DOT_RADIUS, PageView, RepView, cp_points, page_display_list};
use ew_schema::{LibCopy, LibDocument, SymbolDef};
use ew_text::{builtin, bundled};
use ew_units::{Nm, Pt2};
use serde_json::json;

use crate::common::blank_page;

const TERMINAL: &str = include_str!("../../../../content/symbols/qet10/ew.iec.terminal@qet10.json");
const PAGE: u128 = 0x100;

fn uuid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

/// QET 10 px = 7 937 500 / 3 nm.
fn g(k: i64) -> i64 {
    k * 7_937_500 / 3
}

fn symbol() -> (Id<SymbolDef>, Arc<SymbolDef>) {
    match LibDocument::from_json(TERMINAL).unwrap() {
        LibDocument::Symbol(LibCopy { id, item, .. }) => (id, Arc::new(item)),
        _ => panic!("not a symbol"),
    }
}

/// Terminal `n` (function `0xF0 + n`) at grid `(x, y)`, unturned: its clamp 0 one step above its centre, leaving up.
fn terminal(n: u128, x: i64, y: i64) -> RepView {
    let (id, def) = symbol();
    let rep = serde_json::from_value(json!({
        "id": uuid(n), "functions": [uuid(0xF0 + n)], "page": uuid(PAGE),
        "symbol": id.as_uuid().hyphenated().to_string(), "pos": [g(x), g(y)], "orient": "r0",
    }))
    .unwrap();
    RepView {
        rep: Arc::new(rep),
        symbol: Some(def),
        terminal: false,
        slots: Vec::new(),
        terminals: Vec::new(),
        pins: Vec::new(),
    }
}

/// The bridge joining clamp 0 of the terminals `ns`.
fn bridge(ns: &[u128]) -> BridgeView {
    BridgeView {
        clamps: ns
            .iter()
            .map(|n| (Id::from_uuid(Uuid::from_u128(0xF0 + n)), 0))
            .collect(),
    }
}

/// Half way along terminal `(x, y)`'s upper lead, from its centre to its clamp 0 one step above.
fn mid(x: i64, y: i64) -> Pt2 {
    Pt2::new(Nm(g(x)), Nm(g(y) + (g(y - 1) - g(y)).div_euclid(2)))
}

/// The bridge lines (paths without an entity, stroked, from their first point to their last; a hop's apex off the
/// line ends one of its curves) and the dots (filled, by their centres).
fn drawn(v: &PageView) -> (Vec<(Pt2, Pt2)>, Vec<Pt2>) {
    let (lines, dots) = drawn_with_hops(v);
    (lines.into_iter().map(|(a, b, _)| (a, b)).collect(), dots)
}

/// A bridge line: its first point, its last and the x of each hop's apex, in drawing order.
type Line = (Pt2, Pt2, Vec<Nm>);

/// [`drawn`] with each line's hops.
fn drawn_with_hops(v: &PageView) -> (Vec<Line>, Vec<Pt2>) {
    let list = page_display_list(v, Layer::Wires, bundled(), builtin()).list;
    let (mut lines, mut dots) = (Vec::new(), Vec::new());
    for item in list.items.iter().filter(|i: &&Item| i.entity.is_none()) {
        let ItemKind::Path(p) = &item.kind else { continue };
        match (&p.path.els[..], &p.fill) {
            ([PathEl::MoveTo(a), .., PathEl::LineTo(b)], None) => {
                let apexes = p
                    .path
                    .els
                    .iter()
                    .filter_map(|e| match e {
                        PathEl::CubicTo(_, _, end) if end.y != a.y => Some(end.x),
                        _ => None,
                    })
                    .collect();
                lines.push((*a, *b, apexes));
            }
            (_, Some(fill)) if *fill == Brush::BLACK => {
                let b = p.path.bounds().expect("a dot");
                assert_eq!(
                    b.width(),
                    Nm(2 * JUNCTION_DOT_RADIUS.0),
                    "a dot of the junction's size"
                );
                dots.push(Pt2::new(
                    b.min().x + Nm(JUNCTION_DOT_RADIUS.0),
                    b.min().y + Nm(JUNCTION_DOT_RADIUS.0),
                ));
            }
            _ => {}
        }
    }
    (lines, dots)
}

#[test]
fn a_bridge_across_a_row_of_terminals_is_a_line_with_a_dot_on_each() {
    // Four terminals in a row six steps apart; the bridge joins the first, the second and the fourth. A fifth
    // terminal of the bridge stands in another row.
    let v = PageView {
        reps: vec![
            terminal(1, 10, 20),
            terminal(2, 16, 20),
            terminal(3, 22, 20),
            terminal(4, 28, 20),
            terminal(5, 34, 40),
        ],
        bridges: vec![bridge(&[1, 2, 4, 5])],
        ..blank_page(PAGE)
    };
    let (lines, dots) = drawn_with_hops(&v);
    // The third terminal's lead, crossed without a dot, is hopped over.
    assert_eq!(lines, [(mid(10, 20), mid(28, 20), vec![Nm(g(22))])]);
    assert_eq!(dots, [mid(10, 20), mid(16, 20), mid(28, 20)]);
}

/// A hop is the crossings' half circle (doc 06: 1 mm), towards the clamps, away from the passed terminal's circle,
/// across leads that leave up as across leads that leave sideways: terminals turned a quarter in a column, the first and
/// the third bridged, the second between them.
#[test]
fn a_bridge_hops_over_a_terminal_it_passes_with_the_crossings_half_circle() {
    let turned = |n: u128, x: i64, y: i64| {
        let mut r = terminal(n, x, y);
        let mut rep = (*r.rep).clone();
        rep.orient = serde_json::from_value(json!("r90")).unwrap();
        r.rep = Arc::new(rep);
        r
    };
    let r = Nm(ew_scene::hops::HOP_RADIUS);
    for (v, across) in [
        (
            PageView {
                reps: vec![terminal(1, 10, 20), terminal(2, 16, 20), terminal(3, 22, 20)],
                bridges: vec![bridge(&[1, 3])],
                ..blank_page(PAGE)
            },
            false,
        ),
        (
            PageView {
                reps: vec![turned(1, 20, 10), turned(2, 20, 16), turned(3, 20, 22)],
                bridges: vec![bridge(&[1, 3])],
                ..blank_page(PAGE)
            },
            true,
        ),
    ] {
        let points = cp_points(&v);
        let centre = |n: u128| v.reps[n as usize - 1].rep.pos;
        let clamp = |n: u128| points[&(Uuid::from_u128(0xF0 + n), 0)];
        let half = |a: Pt2, b: Pt2| {
            Pt2::new(
                Nm(a.x.0 + (b.x.0 - a.x.0).div_euclid(2)),
                Nm(a.y.0 + (b.y.0 - a.y.0).div_euclid(2)),
            )
        };
        let mid = |n: u128| half(centre(n), clamp(n));
        // Towards the clamp: the sign of the clamp's offset from the centre, across the bar.
        let toward = |n: u128| {
            let (c, k) = (centre(n), clamp(n));
            if across {
                Pt2::new(mid(n).x + Nm(r.0 * (k.x.0 - c.x.0).signum()), centre(n).y)
            } else {
                Pt2::new(centre(n).x, mid(n).y + Nm(r.0 * (k.y.0 - c.y.0).signum()))
            }
        };
        let list = page_display_list(&v, Layer::Wires, bundled(), builtin()).list;
        let bars: Vec<(Pt2, Pt2, Vec<Pt2>)> = list
            .items
            .iter()
            .filter(|i| i.entity.is_none())
            .filter_map(|i| match &i.kind {
                ItemKind::Path(p) if p.fill.is_none() => match &p.path.els[..] {
                    [PathEl::MoveTo(a), .., PathEl::LineTo(b)] => Some((
                        *a,
                        *b,
                        p.path
                            .els
                            .iter()
                            .filter_map(|e| match e {
                                PathEl::CubicTo(_, _, end)
                                    if (if across { end.x != a.x } else { end.y != a.y }) =>
                                {
                                    Some(*end)
                                }
                                _ => None,
                            })
                            .collect(),
                    )),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(bars, [(mid(1), mid(3), vec![toward(2)])], "across: {across}");
    }
}

/// The two symbols of a block of two levels read as one block (doc 08 §6.3): a dashed tie at their bodies' height
/// between them; two symbols of two terminals get none.
#[test]
fn the_two_symbols_of_a_block_are_tied() {
    // Terminal 1's second level drawn by symbol 2 through its pin map, two steps to the right.
    let level_two = {
        let mut r = terminal(2, 12, 20);
        let mut rep = (*r.rep).clone();
        rep.functions = vec![Id::from_uuid(Uuid::from_u128(0xF1))];
        rep.pin_map = serde_json::from_value(json!([
            {"symbol_cp": 0, "function": uuid(0xF1), "idx": 2},
            {"symbol_cp": 1, "function": uuid(0xF1), "idx": 3},
        ]))
        .unwrap();
        r.rep = Arc::new(rep);
        r
    };
    let ties = |v: &PageView| {
        let list = page_display_list(v, Layer::Wires, bundled(), builtin()).list;
        list.items
            .iter()
            .filter(|i| i.entity.is_none())
            .filter_map(|i| match &i.kind {
                ItemKind::Path(p) if p.stroke.as_ref().is_some_and(|s| s.dash.is_some()) => p.path.bounds(),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let block = PageView {
        reps: vec![terminal(1, 10, 20), level_two],
        ..blank_page(PAGE)
    };
    let tie = ties(&block);
    assert_eq!(tie.len(), 1, "one tie");
    let y = Nm(g(20) - block.grid.at(1).expect("a step").0 / 2);
    assert_eq!(
        (tie[0].min().y, tie[0].max().y),
        (y, y),
        "half a step above the bodies' middle, clear of their numbers"
    );
    assert!(
        Nm(g(10)) < tie[0].min().x && tie[0].max().x < Nm(g(12)),
        "between the bodies"
    );
    let two_terminals = PageView {
        reps: vec![terminal(1, 10, 20), terminal(2, 12, 20)],
        ..blank_page(PAGE)
    };
    assert!(ties(&two_terminals).is_empty());
}

#[test]
fn a_bridge_with_one_terminal_in_a_row_draws_nothing() {
    let v = PageView {
        reps: vec![terminal(1, 10, 20), terminal(2, 16, 30)],
        bridges: vec![bridge(&[1, 2])],
        ..blank_page(PAGE)
    };
    assert_eq!(drawn(&v), (Vec::new(), Vec::new()));
    // The same terminals without the bridge: the layer holds no line without an entity either.
    let plain = PageView {
        bridges: Vec::new(),
        ..v
    };
    assert_eq!(drawn(&plain), (Vec::new(), Vec::new()));
}

/// The layout's page keeps texts off a drawn bridge: its line, from the first terminal's point to the last,
/// lies inside a keep-out of the labels layer's draft page, which the same terminals without the bridge do not have.
#[test]
fn the_layout_keeps_texts_off_a_bridge() {
    let v = PageView {
        reps: vec![terminal(1, 10, 20), terminal(2, 16, 20), terminal(3, 22, 20)],
        bridges: vec![bridge(&[1, 3])],
        ..blank_page(PAGE)
    };
    let keep_out = |v: &PageView| {
        let layer = page_display_list(v, Layer::Labels, bundled(), builtin());
        layer
            .draft
            .expect("the labels layer's draft page")
            .keep_out
            .clone()
    };
    let ticks = ew_scene::ticks::Ticks::of(v.grid);
    let (a, b) = (ticks.point(mid(10, 20)).0, ticks.point(mid(22, 20)).0);
    let line = ew_drafting::Rect {
        x0: a.x,
        y0: a.y,
        x1: b.x,
        y1: b.y,
    };
    assert!(
        keep_out(&v)
            .iter()
            .any(|k| k.holds(line) && k.overlaps(line.grown(1))),
        "{:?} holds {line:?}",
        keep_out(&v)
    );
    let plain = PageView {
        bridges: Vec::new(),
        ..v
    };
    assert!(!keep_out(&plain).iter().any(|k| k.holds(line)));
}

const NATIVE_TERMINAL: &str = include_str!("../../../../content/symbols/ew.iec.terminal.json");

/// Two blocks of two levels, each a terminal symbol and its level-2 symbol two steps beside it (drawn through a pin
/// map, CPs 2 and 3), the second block six steps on: `(the page with the level-1 bridge, the page with the level-2
/// bridge, the page with both)`. Each bridge passes the other level's symbol of the first or the second block. Upright
/// in a row, or turned a quarter in a column.
fn two_level_blocks(terminal: &str, grid: ew_units::Grid, turned: bool) -> [PageView; 3] {
    let LibDocument::Symbol(LibCopy { id, item, .. }) = LibDocument::from_json(terminal).unwrap() else {
        panic!("not a symbol")
    };
    let def = Arc::new(item);
    let step = grid.at(1).expect("a step").0 - grid.at(0).expect("the origin").0;
    let rep = |n: u128, function: u128, at: i64, level_two: bool| {
        let pos = if turned {
            [step * 20, step * at]
        } else {
            [step * at, step * 20]
        };
        let mut rep = json!({
            "id": uuid(n), "functions": [uuid(function)], "page": uuid(PAGE),
            "symbol": id.as_uuid().hyphenated().to_string(), "pos": pos, "orient": if turned { "r90" } else { "r0" },
        });
        if level_two {
            rep["pin_map"] = json!([
                {"symbol_cp": 0, "function": uuid(function), "idx": 2},
                {"symbol_cp": 1, "function": uuid(function), "idx": 3},
            ]);
        }
        RepView {
            rep: Arc::new(serde_json::from_value(rep).unwrap()),
            symbol: Some(Arc::clone(&def)),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        }
    };
    let mut reps = vec![
        rep(1, 0xF1, 10, false),
        rep(2, 0xF1, 12, true),
        rep(3, 0xF3, 16, false),
        rep(4, 0xF3, 18, true),
    ];
    // Each bridged clamp's wire runs straight out of it to a terminal four leads away, as a page draws it.
    let points = cp_points(&PageView {
        reps: reps.clone(),
        grid,
        ..blank_page(PAGE)
    });
    let mut connections = Vec::new();
    for (k, (f, idx)) in [(0xF1, 0), (0xF1, 2), (0xF3, 0), (0xF3, 2)]
        .into_iter()
        .enumerate()
    {
        let (pin, centre) = (points[&(Uuid::from_u128(f), idx)], reps[k].rep.pos);
        let out = |n: i64| {
            Pt2::new(
                pin.x + Nm((pin.x.0 - centre.x.0) * n),
                pin.y + Nm((pin.y.0 - centre.y.0) * n),
            )
        };
        let n = 0x10 + k as u128;
        let far = out(5);
        let mut r = (*rep(n, 0x100 + n, 0, false).rep).clone();
        r.pos = far;
        reps.push(RepView {
            rep: Arc::new(r),
            ..rep(n, 0x100 + n, 0, false)
        });
        let c: ew_schema::Connection = serde_json::from_value(json!({
            "id": uuid(0x200 + n), "page": uuid(PAGE),
            "a": {"cp": [uuid(f), idx]}, "b": {"cp": [uuid(0x100 + n), 1]},
            "route": [[pin.x.0, pin.y.0], [out(4).x.0, out(4).y.0]],
        }))
        .unwrap();
        connections.push(ew_scene::page::ConnectionView {
            connection: Arc::new(c),
            marker: None,
            number: None,
            joint: false,
        });
    }
    let level = |idx: u16| BridgeView {
        clamps: [0xF1, 0xF3]
            .map(|f| (Id::from_uuid(Uuid::from_u128(f)), idx))
            .to_vec(),
    };
    let page = |bridges: Vec<BridgeView>| PageView {
        reps: reps.clone(),
        connections: connections.clone(),
        bridges,
        grid,
        ..blank_page(PAGE)
    };
    [
        page(vec![level(0)]),
        page(vec![level(2)]),
        page(vec![level(0), level(2)]),
    ]
}

/// The outlines of a page's bridge items (paths without an entity that are not a block's dashed tie: the bars with
/// their hops and the dots), each grown by half the wire's stroke.
fn bridge_items(v: &PageView) -> Vec<ew_units::Rect> {
    let half = ew_scene::page::wire_stroke(v.grid).width.0 / 2;
    let list = page_display_list(v, Layer::Wires, bundled(), builtin()).list;
    list.items
        .iter()
        .filter(|i| i.entity.is_none())
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) if !p.stroke.as_ref().is_some_and(|s| s.dash.is_some()) => p.path.bounds(),
            _ => None,
        })
        .map(|b| {
            ew_units::Rect::from_points(
                Pt2::new(b.min().x - Nm(half), b.min().y - Nm(half)),
                Pt2::new(b.max().x + Nm(half), b.max().y + Nm(half)),
            )
        })
        .collect()
}

/// A block of two levels bridged on both levels, each bridge passing the other level's symbol: no bar, hop or dot of
/// one level meets one of the other, on the QET terminal and the native one, upright and turned; and with both drawn
/// each still hops over the lead it passes.
#[test]
fn the_two_levels_of_a_bridged_block_never_meet() {
    for (name, terminal, grid) in [
        ("qet10", TERMINAL, ew_units::Grid::QET_10PX),
        ("native", NATIVE_TERMINAL, ew_units::Grid::MM4),
    ] {
        for turned in [false, true] {
            let [one, two, both] = two_level_blocks(terminal, grid, turned);
            let (a, b) = (bridge_items(&one), bridge_items(&two));
            assert!(
                !a.is_empty() && !b.is_empty(),
                "{name} turned {turned}: both levels draw"
            );
            for r in &a {
                for o in &b {
                    let apart = r.max().x < o.min().x
                        || o.max().x < r.min().x
                        || r.max().y < o.min().y
                        || o.max().y < r.min().y;
                    assert!(apart, "{name} turned {turned}: level 1 {r:?} meets level 2 {o:?}");
                }
            }
            assert_eq!(
                bridge_items(&both).len(),
                a.len() + b.len(),
                "{name} turned {turned}: both levels drawn together"
            );
            let hops = |v: &PageView| {
                page_display_list(v, Layer::Wires, bundled(), builtin())
                    .list
                    .items
                    .iter()
                    .filter(|i| i.entity.is_none())
                    .filter(|i| {
                        matches!(&i.kind, ItemKind::Path(p) if p.fill.is_none() && p.path.els.iter().any(|e| matches!(e, PathEl::CubicTo(..))))
                    })
                    .count()
            };
            assert_eq!(
                (hops(&one), hops(&two)),
                (1, 1),
                "{name} turned {turned}: a hop on each level"
            );
        }
    }
}

/// A row of single terminals of one strip, terminal `n` (function `0xF0 + n`) standing at the place `order` gives it
/// four steps apart, each clamp 0 wired straight out to a terminal five leads away; `bridges` join clamp 0 of their
/// terminals. Upright in a row, or turned a quarter in a column.
fn strip_row(
    terminal: &str,
    grid: ew_units::Grid,
    turned: bool,
    order: &[u128],
    bridges: &[&[u128]],
) -> PageView {
    strip_row_wired(terminal, grid, turned, order, bridges, true)
}

/// [`strip_row`], with each clamp's wire only where `wired`.
fn strip_row_wired(
    terminal: &str,
    grid: ew_units::Grid,
    turned: bool,
    order: &[u128],
    bridges: &[&[u128]],
    wired: bool,
) -> PageView {
    let LibDocument::Symbol(LibCopy { id, item, .. }) = LibDocument::from_json(terminal).unwrap() else {
        panic!("not a symbol")
    };
    let def = Arc::new(item);
    let step = grid.at(1).expect("a step").0 - grid.at(0).expect("the origin").0;
    let rep = |n: u128, pos: Pt2| RepView {
        rep: Arc::new(
            serde_json::from_value(json!({
                "id": uuid(n), "functions": [uuid(0xF0 + n)], "page": uuid(PAGE),
                "symbol": id.as_uuid().hyphenated().to_string(), "pos": [pos.x.0, pos.y.0],
                "orient": if turned { "r90" } else { "r0" },
            }))
            .unwrap(),
        ),
        symbol: Some(Arc::clone(&def)),
        terminal: false,
        slots: Vec::new(),
        terminals: Vec::new(),
        pins: Vec::new(),
    };
    let place = |k: i64| {
        let (along, across) = (step * (10 + 4 * k), step * 30);
        if turned {
            Pt2::new(Nm(across), Nm(along))
        } else {
            Pt2::new(Nm(along), Nm(across))
        }
    };
    let mut reps: Vec<RepView> = order
        .iter()
        .enumerate()
        .map(|(k, n)| rep(*n, place(k as i64)))
        .collect();
    let points = cp_points(&PageView {
        reps: reps.clone(),
        grid,
        ..blank_page(PAGE)
    });
    let mut connections = Vec::new();
    for (k, n) in order.iter().enumerate().filter(|_| wired) {
        let (pin, centre) = (points[&(Uuid::from_u128(0xF0 + n), 0)], place(k as i64));
        let out = |m: i64| {
            Pt2::new(
                pin.x + Nm((pin.x.0 - centre.x.0) * m),
                pin.y + Nm((pin.y.0 - centre.y.0) * m),
            )
        };
        reps.push(rep(0x40 + n, out(5)));
        let c: ew_schema::Connection = serde_json::from_value(json!({
            "id": uuid(0x200 + n), "page": uuid(PAGE),
            "a": {"cp": [uuid(0xF0 + n), 0]}, "b": {"cp": [uuid(0x130 + n), 1]},
            "route": [[pin.x.0, pin.y.0], [out(4).x.0, out(4).y.0]],
        }))
        .unwrap();
        connections.push(ew_scene::page::ConnectionView {
            connection: Arc::new(c),
            marker: None,
            number: None,
            joint: false,
        });
    }
    PageView {
        reps,
        connections,
        bridges: bridges.iter().map(|b| bridge(b)).collect(),
        grid,
        ..blank_page(PAGE)
    }
}

/// What a page draws of each bridge of `bridges`, its bar found by its span from its first terminal on the page to
/// its last: its hops' places along the bar, its dots' places along it, and the outlines of the bar and its dots, each
/// grown by half the wire's stroke.
type Drawn = (Vec<i64>, Vec<i64>, Vec<ew_units::Rect>);

fn drawn_bridges(v: &PageView, bridges: &[&[u128]], turned: bool) -> Vec<Drawn> {
    let half = ew_scene::page::wire_stroke(v.grid).width.0 / 2;
    let grow = |b: ew_units::Rect| {
        ew_units::Rect::from_points(
            Pt2::new(b.min().x - Nm(half), b.min().y - Nm(half)),
            Pt2::new(b.max().x + Nm(half), b.max().y + Nm(half)),
        )
    };
    let along = |p: Pt2| if turned { p.y.0 } else { p.x.0 };
    let across = |p: Pt2| if turned { p.x.0 } else { p.y.0 };
    let list = page_display_list(v, Layer::Wires, bundled(), builtin()).list;
    let mut bars = Vec::new();
    let mut dots = Vec::new();
    for item in list.items.iter().filter(|i| i.entity.is_none()) {
        let ItemKind::Path(p) = &item.kind else { continue };
        let Some(b) = p.path.bounds() else { continue };
        if p.fill.is_some() {
            dots.push((
                Pt2::new(b.min().x + Nm(b.width().0 / 2), b.min().y + Nm(b.height().0 / 2)),
                b,
            ));
        } else if !p.stroke.as_ref().is_some_and(|s| s.dash.is_some())
            && let [PathEl::MoveTo(a), .., PathEl::LineTo(z)] = &p.path.els[..]
        {
            // A hop's first quarter circle ends at its apex, off the bar's line.
            let hops: Vec<i64> = p
                .path
                .els
                .iter()
                .filter_map(|e| match e {
                    PathEl::CubicTo(_, _, end) if across(*end) != across(*a) => Some(along(*end)),
                    _ => None,
                })
                .collect();
            bars.push((*a, *z, hops, b));
        }
    }
    let points = cp_points(v);
    let pin = |n: u128| points[&(Uuid::from_u128(0xF0 + n), 0)];
    bridges
        .iter()
        .map(|b| {
            let mut on_page: Vec<i64> = b.iter().map(|n| along(pin(*n))).collect();
            on_page.sort_unstable();
            let (lo, hi) = (on_page[0], on_page[on_page.len() - 1]);
            let (a, _, hops, outline) = bars
                .iter()
                .find(|(a, z, _, _)| along(*a) == lo && along(*z) == hi)
                .unwrap_or_else(|| panic!("a bar from {lo} to {hi}: {bars:?}"))
                .clone();
            let mine: Vec<&(Pt2, ew_units::Rect)> = dots
                .iter()
                .filter(|(c, _)| across(*c) == across(a) && lo <= along(*c) && along(*c) <= hi)
                .collect();
            let mut items = vec![grow(outline)];
            items.extend(mine.iter().map(|(_, r)| grow(*r)));
            (hops, mine.iter().map(|(c, _)| along(*c)).collect(), items)
        })
        .collect()
}

/// Bridges of one level whose spans on the page overlap (the strip's order differs from the page's) each take a lane
/// of their own across the leads: every joined terminal has its dot on its own bridge's bar, every lead a bar passes
/// its hop, and no bar, hop or dot of one bridge meets one of another; on the QET terminal and the native one, upright
/// and turned. Bridges that do not overlap keep the one place a lone bridge has.
#[test]
fn overlapping_bridges_of_one_level_each_take_a_lane_of_their_own() {
    let cases: [(&[u128], &[&[u128]]); 3] = [
        // Terminals 1 to 3 bridged and 4 to 5, the page standing them 1, 4, 6, 7, 2, 5, 8, 9, 3, 10, 11.
        (&[1, 4, 6, 7, 2, 5, 8, 9, 3, 10, 11], &[&[1, 2, 3], &[4, 5]]),
        // Three bridges over one another.
        (
            &[1, 2, 3, 4, 5, 6, 7, 8, 9],
            &[&[1, 4, 7], &[2, 5, 8], &[3, 6, 9]],
        ),
        // Two bridges side by side.
        (&[1, 2, 3, 4, 5, 6], &[&[1, 2], &[4, 5, 6]]),
    ];
    for (name, terminal, grid) in [
        ("qet10", TERMINAL, ew_units::Grid::QET_10PX),
        ("native", NATIVE_TERMINAL, ew_units::Grid::MM4),
    ] {
        for turned in [false, true] {
            for (order, bridges) in cases {
                let v = strip_row(terminal, grid, turned, order, bridges);
                let drawn = drawn_bridges(&v, bridges, turned);
                let at = |n: u128| order.iter().position(|m| *m == n).unwrap();
                for (k, (b, (hops, dots, items))) in bridges.iter().zip(&drawn).enumerate() {
                    let case = format!("{name} turned {turned} {order:?} bridge {b:?}");
                    // Its dots on its own bar, one at each terminal it joins.
                    assert_eq!(dots.len(), b.len(), "{case}: {dots:?}");
                    // A hop over every terminal between its first and its last that it does not join.
                    let (lo, hi) = (
                        b.iter().map(|n| at(*n)).min().unwrap(),
                        b.iter().map(|n| at(*n)).max().unwrap(),
                    );
                    assert_eq!(hops.len(), hi - lo + 1 - b.len(), "{case}: {hops:?}");
                    for (other, (_, _, theirs)) in drawn.iter().enumerate().filter(|(o, _)| *o != k) {
                        for r in items {
                            for o in theirs {
                                let apart = r.max().x < o.min().x
                                    || o.max().x < r.min().x
                                    || r.max().y < o.min().y
                                    || o.max().y < r.min().y;
                                assert!(apart, "{case}: {r:?} meets bridge {:?}'s {o:?}", bridges[other]);
                            }
                        }
                    }
                }
                // Bridges that do not overlap stand where each stands alone.
                if order.len() == 6 {
                    for b in bridges {
                        let alone = strip_row(terminal, grid, turned, order, &[b]);
                        let one = drawn_bridges(&alone, &[b], turned);
                        let k = bridges.iter().position(|x| x == b).unwrap();
                        assert_eq!(
                            one[0].2[0], drawn[k].2[0],
                            "{name} turned {turned}: {b:?} keeps its place"
                        );
                    }
                }
            }
        }
    }
}

/// A bridge in a lane past a short lead's clamp, on a row whose clamps no wire leaves: each of its dots is joined to its
/// terminal's clamp by the lead drawn on, so the dot never floats apart from the terminal it joins (the QET terminal,
/// whose lane 1 lies past its clamp).
#[test]
fn a_lane_past_the_clamp_draws_the_lead_on_to_its_dot() {
    let order: &[u128] = &[1, 4, 6, 7, 2, 5, 8, 9, 3];
    let bridges: &[&[u128]] = &[&[1, 2, 3], &[4, 5]];
    let v = strip_row_wired(TERMINAL, ew_units::Grid::QET_10PX, false, order, bridges, false);
    let pins = cp_points(&v);
    let list = page_display_list(&v, Layer::Wires, bundled(), builtin()).list;
    let stubs: Vec<(Pt2, Pt2)> = list
        .items
        .iter()
        .filter(|i| i.entity.is_none())
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) if p.fill.is_none() => match &p.path.els[..] {
                [PathEl::MoveTo(a), PathEl::LineTo(b)] if a.x == b.x => Some((*a, *b)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    // The lane-1 bridge joins 4 and 5: one lead drawn on from each clamp, straight up to the dot.
    for n in [4, 5] {
        let pin = pins[&(Uuid::from_u128(0xF0 + n), 0)];
        assert!(
            stubs
                .iter()
                .any(|(a, b)| *a == pin && b.x == pin.x && b.y < pin.y),
            "terminal {n}: {stubs:?}"
        );
    }
    // The lane-0 bridge stands on its leads: nothing drawn on for 1, 2 and 3.
    for n in [1, 2, 3] {
        let pin = pins[&(Uuid::from_u128(0xF0 + n), 0)];
        assert!(!stubs.iter().any(|(a, _)| *a == pin), "terminal {n}: {stubs:?}");
    }
}

/// Two rows of terminals stand one under the other, column under column, each row with a bridge of its own: the page
/// draws the two bars and no line between the rows, which would read as a wire from one potential to the other.
#[test]
fn bridged_rows_one_under_the_other_are_not_joined() {
    let mut v = blank_page(PAGE);
    v.reps = (0..3)
        .flat_map(|k| {
            let x = 30 + 6 * i64::try_from(k).unwrap();
            [terminal(1 + k, x, 13), terminal(11 + k, x, 50)]
        })
        .collect();
    v.bridges = vec![bridge(&[1, 2, 3]), bridge(&[11, 12, 13])];
    let (lines, dots) = drawn(&v);
    assert_eq!(
        lines,
        [(mid(30, 13), mid(42, 13)), (mid(30, 50), mid(42, 50))],
        "the two bars alone"
    );
    assert_eq!(dots.len(), 6);
}
