// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page display lists of a synthetic page: CP resolution, wires, junctions, link roles, slot
//! texts, wire markers, findings, layer independence and the sheet list.

use std::sync::Arc;

use ew_dl::{Destination, EntityRef, ItemKind, Layer, Link, PathEl};
use ew_ids::{Id, Uuid};
use ew_mltext::Ident;
use ew_scene::forms::{FrameGeometry, PageBindings, SheetMap};
use ew_scene::page::{
    ConnectionView, FrameView, ItemLink, JunctionView, PageFinding, PageKind, PageView, RepView, SlotValue,
    SymbolRef, page_display_list, page_scene,
};
use ew_schema::{Connection, FormDef, Junction, LibCopy, LibDocument, Representation, SymbolDef};
use ew_text::{builtin, bundled};
use ew_units::{Angle2, Nm, Pt2};
use serde_json::json;

use crate::common::blank_page;

const TERMINAL: &str = include_str!("../../../../content/symbols/qet10/ew.iec.terminal@qet10.json");
const DOT: &str = include_str!("../../../../content/symbols/qet10/ew.gen.junction-dot@qet10.json");
const FRAME: &str = include_str!("../../../../content/forms/ew.frame.qet-a4-landscape-grid.json");
const TITLE_BLOCK: &str = include_str!("../../../../content/forms/ew.titleblock.qet-a4.json");

fn symbol(text: &str) -> SymbolRef {
    match LibDocument::from_json(text).unwrap() {
        LibDocument::Symbol(LibCopy { id, item, .. }) => SymbolRef {
            id,
            def: Arc::new(item),
        },
        _ => panic!("not a symbol"),
    }
}

fn form(text: &str) -> Arc<FormDef> {
    match LibDocument::from_json(text).unwrap() {
        LibDocument::Form(LibCopy { item, .. }) => Arc::new(item),
        _ => panic!("not a form"),
    }
}

fn uuid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

const PAGE: u128 = 0x100;

/// QET 10 px = 7 937 500 / 3 nm; positions on that grid.
fn g(k: i64) -> i64 {
    k * 7_937_500 / 3
}

fn rep(n: u128, function: u128, symbol: Id<SymbolDef>, x: i64, y: i64, orient: &str) -> Arc<Representation> {
    Arc::new(
        serde_json::from_value(json!({
            "id": uuid(n), "functions": [uuid(function)], "page": uuid(PAGE),
            "symbol": symbol.as_uuid().hyphenated().to_string(), "pos": [g(x), g(y)], "orient": orient,
        }))
        .unwrap(),
    )
}

fn cp(function: u128, idx: u16) -> serde_json::Value {
    json!({ "cp": [uuid(function), idx] })
}

fn connection(n: u128, a: serde_json::Value, b: serde_json::Value) -> Arc<Connection> {
    Arc::new(serde_json::from_value(json!({ "id": uuid(n), "a": a, "b": b, "page": uuid(PAGE) })).unwrap())
}

/// `connection` with the stored route `route` (page nm, both ends included): a wire without one is
/// unrouted and drawn dashed.
fn routed(n: u128, a: serde_json::Value, b: serde_json::Value, route: &[(i64, i64)]) -> Arc<Connection> {
    let route: Vec<[i64; 2]> = route.iter().map(|&(x, y)| [x, y]).collect();
    Arc::new(
        serde_json::from_value(json!({ "id": uuid(n), "a": a, "b": b, "page": uuid(PAGE), "route": route }))
            .unwrap(),
    )
}

/// Two terminals (functions 0xF1 at grid (10, 20), 0xF2 at (50, 50)), a junction at (40, 20) joining a
/// wire from F1's top CP and one to F2's top CP, a direct wire F1 bottom → F2 bottom with a marker, and a
/// wire to a function that is not on the page.
fn view() -> PageView {
    let t = symbol(TERMINAL);
    let j: Arc<Junction> = Arc::new(
        serde_json::from_value(json!({
            "id": uuid(0x31), "page": uuid(PAGE), "at": [g(40), g(20)], "style": "dot",
            "sequence": [uuid(0x21), uuid(0x22)],
        }))
        .unwrap(),
    );
    let junction = json!({ "junction": uuid(0x31) });
    // The terminals' CPs: idx 0 one grid step above the origin, idx 1 one below, where the routes end on them.
    let xy = |p: Pt2| (p.x.0, p.y.0);
    let (below, above) = (
        |x: i64, y: i64| xy(pin(x, y + 1)),
        |x: i64, y: i64| xy(pin(x, y - 1)),
    );
    PageView {
        frame: Some(FrameView {
            form: form(FRAME),
            title_block: Some(form(TITLE_BLOCK)),
            bindings: PageBindings::new(),
        }),
        reps: vec![
            RepView {
                rep: rep(0x12, 0xF2, t.id, 50, 50, "r0"),
                symbol: Some(t.def.clone()),
                terminal: true,
                slots: vec![SlotValue {
                    fit: Default::default(),
                    slot: 0,
                    text: "-X2".into(),
                    link: Some(Destination::Representation(Uuid::from_u128(0x11))),
                    item_links: Vec::new(),
                    before_name: false,
                }],
                terminals: Vec::new(),
                pins: Vec::new(),
            },
            RepView {
                rep: rep(0x11, 0xF1, t.id, 10, 20, "r0"),
                symbol: Some(t.def.clone()),
                terminal: true,
                slots: vec![
                    SlotValue {
                        fit: Default::default(),
                        slot: 0,
                        text: "-X1".into(),
                        link: None,
                        item_links: Vec::new(),
                        before_name: false,
                    },
                    SlotValue {
                        fit: Default::default(),
                        slot: 1,
                        text: String::new(),
                        link: None,
                        item_links: Vec::new(),
                        before_name: false,
                    },
                ],
                terminals: Vec::new(),
                pins: Vec::new(),
            },
            RepView {
                rep: rep(0x13, 0xF3, Id::from_uuid(Uuid::from_u128(0xDEAD)), 60, 60, "r0"),
                symbol: None,
                terminal: false,
                slots: Vec::new(),
                terminals: Vec::new(),
                pins: Vec::new(),
            },
        ],
        connections: vec![
            ConnectionView {
                connection: routed(
                    0x23,
                    cp(0xF1, 1),
                    cp(0xF2, 1),
                    &[below(10, 20), (g(10), below(50, 50).1), below(50, 50)],
                ),
                marker: Some("2.5 BU".into()),
                number: None,
                joint: false,
            },
            ConnectionView {
                connection: routed(
                    0x21,
                    cp(0xF1, 0),
                    junction.clone(),
                    &[above(10, 20), (g(40), above(10, 20).1), (g(40), g(20))],
                ),
                marker: None,
                number: None,
                joint: false,
            },
            ConnectionView {
                connection: routed(
                    0x22,
                    junction,
                    cp(0xF2, 0),
                    &[(g(40), g(20)), (above(50, 50).0, g(20)), above(50, 50)],
                ),
                marker: None,
                number: None,
                joint: false,
            },
            ConnectionView {
                connection: connection(0x24, cp(0xF1, 0), cp(0xF9, 0)),
                marker: None,
                number: None,
                joint: false,
            },
        ],
        junctions: vec![JunctionView {
            junction: j,
            symbol: Some(symbol(DOT)),
        }],
        ..blank_page(PAGE)
    }
}

fn polylines(list: &ew_dl::DisplayList) -> Vec<(Uuid, Vec<Pt2>)> {
    list.items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) => Some((
                i.entity.unwrap().0,
                p.path
                    .els
                    .iter()
                    .filter_map(|e| match e {
                        PathEl::MoveTo(q) | PathEl::LineTo(q) => Some(*q),
                        _ => None,
                    })
                    .collect(),
            )),
            _ => None,
        })
        .collect()
}

fn p(x: i64, y: i64) -> Pt2 {
    Pt2::new(Nm(g(x)), Nm(g(y)))
}

/// A connection point drawn at grid position `(x, y)`: the grid's own number for it (`Grid::at`), where [`g`]
/// truncates (docs/design/06a-drafting.md §2.1).
fn pin(x: i64, y: i64) -> Pt2 {
    let at = |k: i64| ew_units::Grid::QET_10PX.at(k).expect("in range");
    Pt2::new(at(x), at(y))
}

#[test]
fn wires_run_between_the_drawn_cps_and_junction_arms_meet_at_the_junction() {
    let v = view();
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    let lines = polylines(&wires.list);
    // Sorted by connection ID; 0x24 is unresolved (function 0xF9 is not on the page).
    let ids: Vec<u128> = lines.iter().map(|(u, _)| u.as_u128()).collect();
    assert_eq!(ids, [0x21, 0x22, 0x23]);
    // Terminal CPs: idx 0 one grid step above the origin, idx 1 below.
    let below = |x: i64, y: i64| pin(x, y + 1);
    let above = |x: i64, y: i64| pin(x, y - 1);
    // F1 top (the CP at y = 20 - 1 step) → junction, along their stored routes.
    assert_eq!(lines[0].1.first(), Some(&above(10, 20)));
    assert_eq!(lines[0].1.last(), Some(&p(40, 20)));
    assert_eq!(lines[1].1.first(), Some(&p(40, 20)));
    assert_eq!(lines[1].1.last(), Some(&above(50, 50)));
    assert_eq!(lines[2].1.first(), Some(&below(10, 20)));
    assert_eq!(lines[2].1.last(), Some(&below(50, 50)));
    for (_, pts) in &lines {
        assert!(pts.len() <= 3, "{pts:?}");
        for w in pts.windows(2) {
            assert!(w[0].x == w[1].x || w[0].y == w[1].y, "orthogonal: {pts:?}");
        }
    }
    // The junction dot instance follows the wires.
    let last = wires.list.items.last().unwrap();
    assert!(matches!(last.kind, ItemKind::Instance(_)));
    assert_eq!(last.entity, Some(EntityRef(Uuid::from_u128(0x31))));
    assert_eq!(
        wires.findings,
        [PageFinding::UnresolvedEnd {
            connection: Id::from_uuid(Uuid::from_u128(0x24))
        }]
    );
}

/// A page stored by an older build (docs/design/06a-drafting.md §2.1, §9.3 row 8): its terminals stand 1 nm beside
/// their grid positions and its wire's route ends on the pins' place plus offset, 1 nm beside the grid's own numbers
/// that the pins' points now are. The page draws the wire along its stored route, joined to each pin by a step of
/// 1 nm, and the layout reads it as the Z it is: no fault, two bends, no turn-back. Nothing is rewritten.
#[test]
fn a_page_stored_by_an_older_build_draws_the_same_and_measures_without_a_fault() {
    let t = symbol(TERMINAL);
    // The terminals' pins as the older build added them up: idx 1 one step below F1, idx 0 one step above F2.
    let (from, to) = ((g(10), g(20) + 2_645_833), (g(50), g(50) - 2_645_833));
    let route = [from, (from.0, g(30)), (to.0, g(30)), to];
    let stored = routed(0x61, cp(0xF1, 1), cp(0xF2, 0), &route);
    let v = PageView {
        reps: [(0x11, 0xF1, 10, 20), (0x12, 0xF2, 50, 50)]
            .into_iter()
            .map(|(r, f, x, y)| RepView {
                rep: rep(r, f, t.id, x, y, "r0"),
                symbol: Some(t.def.clone()),
                terminal: false,
                slots: Vec::new(),
                terminals: Vec::new(),
                pins: Vec::new(),
            })
            .collect(),
        connections: vec![ConnectionView {
            connection: Arc::clone(&stored),
            marker: None,
            number: None,
            joint: false,
        }],
        ..blank_page(PAGE)
    };
    // The pins' points are the grid's own numbers, 1 nm beside the route's ends.
    let pins = ew_scene::page::cp_points(&v);
    let (a, b) = (
        pins[&(Uuid::from_u128(0xF1), 1)],
        pins[&(Uuid::from_u128(0xF2), 0)],
    );
    assert_eq!((a, b), (pin(10, 21), pin(50, 49)));
    assert!(a != Pt2::new(Nm(from.0), Nm(from.1)) && b != Pt2::new(Nm(to.0), Nm(to.1)));
    // Drawn: the stored route between the two pins, every vertex within 1 nm of a stored one.
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    let lines = polylines(&wires.list);
    let [(_, drawn)] = lines.as_slice() else {
        panic!("one wire: {lines:?}")
    };
    assert_eq!((drawn.first(), drawn.last()), (Some(&a), Some(&b)));
    let near = |p: &Pt2| {
        stored
            .route
            .iter()
            .any(|q| (p.x.0 - q.x.0).abs() <= 1 && (p.y.0 - q.y.0).abs() <= 1)
    };
    assert!(drawn.iter().all(near), "{drawn:?}");
    // Measured: one Z, without a fault.
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    let q = ew_drafting::measure(labels.draft.as_deref().expect("the page as the layout sees it"));
    assert_eq!(q.faults, 0, "{:?}", q.findings);
    assert_eq!((q.counts.bends, q.counts.turn_backs), (2, 0), "{:?}", q.counts);
    assert_eq!(
        v.connections[0].connection.route, stored.route,
        "nothing is rewritten"
    );
}

/// On the QET grid a grid position is up to half a nm off its own line, so a text set on a tick of its symbol lies a
/// fraction of a nm beside that tick (docs/design/06a-drafting.md §2.1). The layout's page of a terminal with two slot
/// texts is the same, relative to the part, wherever on the grid the terminal stands: its labels' sizes and places and
/// its body, in ticks.
#[test]
fn a_texts_box_in_ticks_does_not_depend_on_where_its_symbol_stands() {
    let t = symbol(TERMINAL);
    let slot = |slot: u16, text: &str| SlotValue {
        fit: Default::default(),
        slot,
        text: text.into(),
        link: None,
        item_links: Vec::new(),
        before_name: false,
    };
    let draft_at = |k: i64| {
        let mut r = (*rep(0x11, 0xF1, t.id, 0, 20, "r0")).clone();
        r.pos = Pt2::new(
            ew_units::Grid::QET_10PX.at(k).expect("on the grid"),
            ew_units::Grid::QET_10PX.at(20).expect("on the grid"),
        );
        let v = PageView {
            reps: vec![RepView {
                rep: Arc::new(r),
                symbol: Some(t.def.clone()),
                terminal: false,
                slots: vec![slot(0, "-X1"), slot(1, "Feed")],
                terminals: Vec::new(),
                pins: Vec::new(),
            }],
            ..blank_page(PAGE)
        };
        let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
        let d = labels.draft.expect("the page as the layout sees it");
        let texts: Vec<_> = d.labels.iter().map(|l| (l.size, l.places.clone())).collect();
        (texts, d.parts.iter().map(|p| p.body).collect::<Vec<_>>())
    };
    let first = draft_at(10);
    assert_eq!(first.0.len(), 2, "two labels: {first:?}");
    for k in 11..22 {
        assert_eq!(draft_at(k), first, "the terminal at grid position {k}");
    }
}

#[test]
fn symbols_are_instances_tagged_and_link_targets() {
    let v = view();
    let symbols = page_display_list(&v, Layer::Symbols, bundled(), builtin());
    let instances: Vec<_> = symbols
        .list
        .items
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::Instance(_)))
        .collect();
    assert_eq!(instances.len(), 2);
    // Sorted by representation ID: 0x11 first.
    assert_eq!(instances[0].entity, Some(EntityRef(Uuid::from_u128(0x11))));
    assert_eq!(
        instances[0].link,
        Some(Link::Target(Destination::Representation(Uuid::from_u128(0x11))))
    );
    let ItemKind::Instance(inst) = &instances[0].kind else {
        unreachable!()
    };
    assert_eq!(inst.transform.translate, p(10, 20));
    assert!(symbols.geometry.contains_key(&inst.symbol));
    assert_eq!(
        symbols.findings,
        [PageFinding::MissingSymbol {
            rep: Id::from_uuid(Uuid::from_u128(0x13))
        }]
    );
}

#[test]
fn slot_texts_print_their_values_with_links_and_markers_their_text() {
    let v = view();
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    let runs: Vec<(&str, Option<Link>, Angle2)> = labels
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(r) => Some((r.text.as_str(), i.link, r.transform.angle)),
            _ => None,
        })
        .collect();
    // -X1 (rep 0x11), -X2 (rep 0x12, linked), the marker of 0x23; the empty slot prints nothing.
    assert_eq!(runs.len(), 3, "{runs:?}");
    assert_eq!(runs[0].0, "-X1");
    assert_eq!(runs[0].1, None);
    assert_eq!(runs[1].0, "-X2");
    assert_eq!(
        runs[1].1,
        Some(Link::Source(Destination::Representation(Uuid::from_u128(0x11))))
    );
    assert_eq!(runs[2].0, "2.5 BU");
    // The marker sits on the longest segment of an L whose long leg is horizontal: not turned.
    assert_eq!(runs[2].2, Angle2::ZERO);
    // The marker's line across the wire is drawn before its text.
    assert!(
        labels.list.items.iter().any(
            |i| matches!(i.kind, ItemKind::Path(_)) && i.entity == Some(EntityRef(Uuid::from_u128(0x23)))
        )
    );
}

/// The em size of the run printing `text` on the labels layer of `v`.
fn run_size(v: &PageView, text: &str) -> Nm {
    let labels = page_display_list(v, Layer::Labels, bundled(), builtin());
    labels
        .list
        .items
        .iter()
        .find_map(|i| match &i.kind {
            ItemKind::Glyphs(r) if r.text == text => Some(r.size),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no run {text}"))
}

fn style_size(key: &str) -> Nm {
    ew_text::builtin().resolve(key).expect("a built-in style").size
}

#[test]
fn a_slot_style_replaces_the_style_of_the_slot_kind() {
    let mut v = view();
    // Without the member the tag slot prints in `tag.main`.
    assert_eq!(run_size(&v, "-X1"), style_size("tag.main"));
    // `xref.device` is 7 QET px = 5.25 pt native; the QET sheet map prints it at 5.18 pt.
    let mut def = (**v.reps[1].symbol.as_ref().unwrap()).clone();
    def.text_slots[0].style = Some(Ident::from_input("xref.device").unwrap());
    v.reps[1].symbol = Some(Arc::new(def));
    assert_eq!(run_size(&v, "-X1"), style_size("xref.device"));
    assert_ne!(style_size("xref.device"), style_size("tag.main"));
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    assert!(
        !labels
            .findings
            .iter()
            .any(|f| matches!(f, PageFinding::UnknownSlotStyle { .. })),
        "{:?}",
        labels.findings
    );
}

/// The project's effective table (ADR-0032) reaches the slot texts: an override of `terminal` resizes a terminal's tag, and a
/// slot naming a key the project extends the table with prints in that style without a note.
#[test]
fn the_callers_style_table_overrides_and_extends_the_slot_styles() {
    let mut v = view();
    let mut rows: Vec<(String, Nm, ew_text::Weight, ew_text::Family)> = builtin()
        .rows()
        .iter()
        .map(|r| {
            (
                r.key.clone(),
                // `-X1` is a terminal: its tag prints in the terminal's number style.
                if r.key == "terminal" { Nm(4_000_000) } else { r.em },
                r.weight,
                r.family,
            )
        })
        .collect();
    rows.push((
        "note.big".to_owned(),
        Nm(6_000_000),
        ew_text::Weight::Regular,
        ew_text::Family::Default,
    ));
    let table = ew_text::TextStyleTable::from_rows(rows);
    let size_in = |v: &PageView, table: &ew_text::TextStyleTable| {
        page_display_list(v, Layer::Labels, bundled(), table)
            .list
            .items
            .iter()
            .find_map(|i| match &i.kind {
                ItemKind::Glyphs(r) if r.text == "-X1" => Some(r.size),
                _ => None,
            })
            .expect("the tag run")
    };
    assert_eq!(size_in(&v, &table), Nm(4_000_000));
    assert_eq!(size_in(&v, builtin()), style_size("tag.main"));
    let mut def = (**v.reps[1].symbol.as_ref().unwrap()).clone();
    def.text_slots[0].style = Some(Ident::from_input("note.big").unwrap());
    v.reps[1].symbol = Some(Arc::new(def));
    assert_eq!(size_in(&v, &table), Nm(6_000_000));
    let labels = page_display_list(&v, Layer::Labels, bundled(), &table);
    assert!(
        !labels
            .findings
            .iter()
            .any(|f| matches!(f, PageFinding::UnknownSlotStyle { .. })),
        "{:?}",
        labels.findings
    );
    // Without the extension the slot falls back to the kind's style, as before.
    assert_eq!(size_in(&v, builtin()), style_size("tag.main"));
}

#[test]
fn an_unknown_slot_style_falls_back_to_the_kind_style_with_a_note() {
    let mut v = view();
    let mut def = (**v.reps[1].symbol.as_ref().unwrap()).clone();
    def.text_slots[0].style = Some(Ident::from_input("no.such.style").unwrap());
    v.reps[1].symbol = Some(Arc::new(def));
    assert_eq!(run_size(&v, "-X1"), style_size("tag.main"));
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    let notes: Vec<&PageFinding> = labels
        .findings
        .iter()
        .filter(|f| matches!(f, PageFinding::UnknownSlotStyle { .. }))
        .collect();
    assert_eq!(notes.len(), 1, "{:?}", labels.findings);
    let PageFinding::UnknownSlotStyle {
        entity,
        symbol,
        slot,
        name,
    } = notes[0]
    else {
        unreachable!()
    };
    assert_eq!(*entity, Uuid::from_u128(0x11));
    assert_eq!(*symbol, v.reps[1].rep.symbol.as_uuid());
    assert_eq!(*slot, 0);
    assert_eq!(name, "no.such.style");
}

#[test]
fn a_text_with_several_items_carries_one_link_per_item_over_its_own_span() {
    let mut v = view();
    let text = "∞ 3-B2, 106-G3";
    let first = text.find("3-B2").unwrap();
    let second = text.find("106-G3").unwrap();
    let link = |range: std::ops::Range<usize>, n: u128| ItemLink {
        range,
        dest: Destination::Representation(Uuid::from_u128(n)),
    };
    v.reps[1].slots = vec![SlotValue {
        fit: Default::default(),
        slot: 0,
        text: text.into(),
        link: None,
        item_links: vec![
            link(first..first + "3-B2".len(), 0x71),
            link(second..second + "106-G3".len(), 0x72),
        ],
        before_name: false,
    }];
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    // The text itself carries no link; each item has an invisible box with its own.
    let mut boxes = Vec::new();
    let mut text_items = Vec::new();
    for item in labels
        .list
        .items
        .iter()
        .filter(|i| i.entity == Some(EntityRef(Uuid::from_u128(0x11))))
    {
        match &item.kind {
            ItemKind::Path(p) => {
                let Some(Link::Source(d)) = item.link else {
                    panic!("a path of the text without a link");
                };
                assert!(p.stroke.is_none() && p.fill.is_none(), "an invisible box");
                let list = ew_dl::DisplayList {
                    items: vec![item.clone()],
                };
                boxes.push((d, list.bounds().unwrap()));
            }
            _ => {
                assert_eq!(item.link, None, "the text itself carries no link");
                text_items.push(item.clone());
            }
        }
    }
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    assert_eq!(boxes[0].0, Destination::Representation(Uuid::from_u128(0x71)));
    assert_eq!(boxes[1].0, Destination::Representation(Uuid::from_u128(0x72)));
    // Disjoint and in reading order, both inside the text's own box, the first right of the "∞ " prefix.
    let whole = ew_dl::DisplayList { items: text_items }.bounds().unwrap();
    assert!(boxes[0].1.max().x < boxes[1].1.min().x, "{boxes:?}");
    assert!(boxes[0].1.min().x > whole.min().x, "after the prefix");
    assert!(boxes[1].1.max().x <= whole.max().x, "inside the text");
}

#[test]
fn a_whole_text_link_and_item_links_are_exclusive() {
    let mut v = view();
    let text = "3-B2, 106-G3";
    let dest = |n: u128| Destination::Representation(Uuid::from_u128(n));
    v.reps[1].slots = vec![SlotValue {
        fit: Default::default(),
        slot: 0,
        text: text.into(),
        link: Some(dest(0x70)),
        item_links: vec![ItemLink {
            range: 0..4,
            dest: dest(0x71),
        }],
        before_name: false,
    }];
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    let notes: Vec<&PageFinding> = labels
        .findings
        .iter()
        .filter(|f| matches!(f, PageFinding::ConflictingLinks { .. }))
        .collect();
    assert_eq!(notes.len(), 1, "{:?}", labels.findings);
    // The item links win: one link box, and the text items carry no link.
    let links: Vec<(bool, Link)> = labels
        .list
        .items
        .iter()
        .filter(|i| i.entity == Some(EntityRef(Uuid::from_u128(0x11))))
        .filter_map(|i| i.link.map(|l| (matches!(i.kind, ItemKind::Path(_)), l)))
        .collect();
    assert_eq!(links, [(true, Link::Source(dest(0x71)))]);
    // Either kind alone raises no finding.
    for (link, item_links) in [
        (Some(dest(0x70)), Vec::new()),
        (
            None,
            vec![ItemLink {
                range: 0..4,
                dest: dest(0x71),
            }],
        ),
    ] {
        v.reps[1].slots[0].link = link;
        v.reps[1].slots[0].item_links = item_links;
        let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
        assert!(
            !labels
                .findings
                .iter()
                .any(|f| matches!(f, PageFinding::ConflictingLinks { .. })),
            "{:?}",
            labels.findings
        );
    }
}

#[test]
fn hidden_slots_stay_hidden_and_overrides_move_texts() {
    let mut v = view();
    let r = Arc::make_mut(&mut v.reps[1].rep);
    r.text_slots = serde_json::from_value(json!([
        { "slot": 0, "visible": false },
    ]))
    .unwrap();
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    let texts: Vec<String> = labels
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(r) => Some(r.text.clone()),
            _ => None,
        })
        .collect();
    assert!(!texts.contains(&"-X1".to_owned()), "{texts:?}");
    assert!(texts.contains(&"-X2".to_owned()));
}

#[test]
fn the_frame_layer_reads_only_the_frame_and_record_order_does_not_matter() {
    let v = view();
    let mut bare = v.clone();
    bare.reps.clear();
    bare.connections.clear();
    bare.junctions.clear();
    assert_eq!(
        page_display_list(&v, Layer::Frame, bundled(), builtin()),
        page_display_list(&bare, Layer::Frame, bundled(), builtin())
    );
    let mut reversed = v.clone();
    reversed.reps.reverse();
    reversed.connections.reverse();
    reversed.junctions.reverse();
    for layer in Layer::SCHEMATIC {
        assert_eq!(
            page_display_list(&v, layer, bundled(), builtin()),
            page_display_list(&reversed, layer, bundled(), builtin()),
            "{layer:?}"
        );
    }
    for layer in [Layer::Tables, Layer::Revision, Layer::Highlights] {
        assert!(page_display_list(&v, layer, bundled(), builtin()).list.is_empty());
    }
}

#[test]
fn the_sheet_list_maps_the_page_and_inlines_instances() {
    let v = view();
    let scene = page_scene(&v, bundled(), builtin());
    assert_eq!(scene.layers.len(), Layer::SCHEMATIC.len());
    assert_eq!(
        (scene.sheet_width, scene.sheet_height),
        (Nm(297_000_000), Nm(210_000_000))
    );
    let frame = form(FRAME);
    assert_eq!(scene.map, SheetMap::of(&frame));
    let sheet = scene.sheet_list();
    fn no_instances(items: &[ew_dl::Item]) -> bool {
        items.iter().all(|i| match &i.kind {
            ItemKind::Instance(_) => false,
            ItemKind::Group(g) => no_instances(&g.items),
            _ => true,
        })
    }
    assert!(no_instances(&sheet.items));
    // The frame's outer rectangle prints at 9.79 mm from the sheet's corner.
    let geom = FrameGeometry::of(&frame, Some(&form(TITLE_BLOCK))).unwrap();
    assert_eq!(
        scene.map.apply(geom.outer.min()),
        Pt2::new(Nm(9_790_000), Nm(9_790_000))
    );
    let first = sheet.items.first().unwrap();
    let ItemKind::Path(path) = &first.kind else {
        panic!("the frame comes first")
    };
    assert_eq!(
        path.path.points().next(),
        Some(Pt2::new(Nm(9_790_000), Nm(9_790_000)))
    );
}

#[test]
fn a_page_without_frame_uses_a4_and_the_identity_map() {
    let mut v = view();
    v.frame = None;
    let scene = page_scene(&v, bundled(), builtin());
    assert_eq!(scene.map, SheetMap::IDENTITY);
    assert_eq!(scene.sheet_width, Nm(297_000_000));
    assert!(scene.layer(Layer::Frame).unwrap().is_empty());
    let mut panel = view();
    panel.kind = PageKind::Panel;
    let s = page_scene(&panel, bundled(), builtin());
    assert_eq!(s.layers.len(), Layer::PANEL.len());
    assert!(s.layer(Layer::Wires).is_none());
}

const BLACKBOX: &str = include_str!("../../../../content/symbols/qet10/ew.gen.blackbox@qet10.json");
const SEGMENT: &str = include_str!("../../../../content/symbols/qet10/ew.gen.strip-segment@qet10.json");

/// A view with only `reps` and `connections` (no frame) on the QET grid.
fn bare(reps: Vec<RepView>, connections: Vec<ConnectionView>) -> PageView {
    PageView {
        reps,
        connections,
        ..blank_page(PAGE)
    }
}

fn wire(n: u128, a: serde_json::Value, b: serde_json::Value) -> ConnectionView {
    ConnectionView {
        connection: connection(n, a, b),
        marker: None,
        number: None,
        joint: false,
    }
}

fn stroke_widths(list: &ew_dl::DisplayList) -> Vec<i64> {
    list.items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) => p.stroke.as_ref().map(|s| s.width.0),
            _ => None,
        })
        .collect()
}

#[test]
fn wires_use_the_1_px_pen_on_the_qet_grid_and_the_house_pen_elsewhere() {
    let mut v = view();
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    let w = stroke_widths(&wires.list);
    assert_eq!(w.len(), 3);
    assert!(w.iter().all(|&w| w == ew_scene::page::QET_PEN_1PX.0), "{w:?}");
    v.grid = ew_units::Grid::MM4;
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    assert!(stroke_widths(&wires.list).iter().all(|&w| w == 260_000));
}

/// A fluid pilot or drain line is dashed 4:2 in the wire pen; a working, exhaust or flexible
/// line is solid, as a wire is.
#[test]
fn fluid_pilot_and_drain_lines_are_dashed_and_working_lines_solid() {
    let mut v = view();
    let kinds = [
        json!({"fluid": {"line_kind": "pilot"}}),
        json!({"fluid": {}}),
        json!({"fluid": {"line_kind": "drain"}}),
    ];
    for (c, kind) in v.connections.iter_mut().zip(kinds) {
        let mut record = (*c.connection).clone();
        record.kind = serde_json::from_value(kind).unwrap();
        c.connection = Arc::new(record);
    }
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    let dashes: Vec<(Uuid, Option<ew_dl::Dash>)> = wires
        .list
        .items
        .iter()
        .filter_map(|i| match (&i.kind, i.entity) {
            (ItemKind::Path(p), Some(EntityRef(e))) => p.stroke.as_ref().map(|s| (e, s.dash.clone())),
            _ => None,
        })
        .collect();
    let dash_of = |n: u128| {
        let id = v.connections[n as usize].connection.id.as_uuid();
        dashes
            .iter()
            .find(|(e, _)| *e == id)
            .map(|(_, d)| d.clone())
            .expect("drawn")
    };
    let dashed = ew_dl::Stroke::solid(ew_scene::page::QET_PEN_1PX)
        .dashed(ew_dl::DashPattern::Dash42)
        .dash;
    assert_eq!(dash_of(0), dashed);
    assert_eq!(dash_of(1), None);
    assert_eq!(dash_of(2), dashed);
}

/// A connection without a route is unrouted: a dashed right-angled line between its ends, in the
/// thinnest pen, whatever its kind.
#[test]
fn an_unrouted_connection_is_a_dashed_right_angled_line_in_the_thinnest_pen() {
    let mut v = view();
    let mut record = (*v.connections[0].connection).clone();
    record.route.clear();
    v.connections[0].connection = Arc::new(record);
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    let id = Uuid::from_u128(0x23);
    let strokes: Vec<Option<ew_dl::Stroke>> = wires
        .list
        .items
        .iter()
        .filter_map(|i| match (&i.kind, i.entity) {
            (ItemKind::Path(p), Some(EntityRef(e))) if e == id => Some(p.stroke.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        strokes,
        [Some(
            ew_dl::Stroke::pen(ew_dl::Pen::P013).dashed(ew_dl::DashPattern::Dash42)
        )]
    );
    let below = |x: i64, y: i64| pin(x, y + 1);
    let line = polylines(&wires.list)
        .into_iter()
        .find(|(u, _)| *u == id)
        .map(|(_, pts)| pts);
    let line = line.expect("the unrouted line");
    assert_eq!(
        (line.first(), line.last()),
        (Some(&below(10, 20)), Some(&below(50, 50)))
    );
    assert_eq!(line.len(), 3, "one corner: {line:?}");
    assert!(
        line.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y),
        "a diagonal: {line:?}"
    );
}

#[test]
fn a_black_box_draws_its_box_cps() {
    let bb = symbol(BLACKBOX);
    let t = symbol(TERMINAL);
    let mut boxed: Representation = serde_json::from_value(json!({
        "id": uuid(0x41), "functions": [uuid(0xB1)], "page": uuid(PAGE),
        "symbol": bb.id.as_uuid().hyphenated().to_string(), "pos": [g(10), g(10)],
        "box": {
            "outline": [[0, 0], [g(10), 0], [g(10), g(6)], [0, g(6)]],
            "cps": [{"idx": 3, "pos": [g(1), 0], "dir": "up"}, {"idx": 7, "pos": [g(3), g(6)], "dir": "down"}],
        },
    }))
    .unwrap();
    let reps = |boxed: Representation| {
        vec![
            RepView {
                rep: Arc::new(boxed),
                symbol: Some(bb.def.clone()),
                terminal: false,
                slots: Vec::new(),
                terminals: Vec::new(),
                pins: Vec::new(),
            },
            RepView {
                rep: rep(0x42, 0xF1, t.id, 40, 40, "r0"),
                symbol: Some(t.def.clone()),
                terminal: false,
                slots: Vec::new(),
                terminals: Vec::new(),
                pins: Vec::new(),
            },
        ]
    };
    let conns = vec![
        wire(0x51, cp(0xB1, 3), cp(0xF1, 0)),
        wire(0x52, cp(0xB1, 7), cp(0xF1, 1)),
    ];
    let v = bare(reps(boxed.clone()), conns.clone());
    let lines = polylines(&page_display_list(&v, Layer::Wires, bundled(), builtin()).list);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].1.first(), Some(&pin(11, 10)));
    assert_eq!(lines[1].1.first(), Some(&pin(13, 16)));
    // The box CPs turn with the representation: R90 maps (x, y) to (-y, x).
    boxed.orient = ew_units::Orient2::R90;
    let v = bare(reps(boxed.clone()), conns.clone());
    let lines = polylines(&page_display_list(&v, Layer::Wires, bundled(), builtin()).list);
    assert_eq!(lines[0].1.first(), Some(&pin(10, 11)));
    // Without a box nothing is drawn: both connections have an unresolved end.
    boxed.box_ = None;
    let v = bare(reps(boxed), conns);
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    assert!(polylines(&wires.list).is_empty());
    assert_eq!(wires.findings.len(), 2);
}

#[test]
fn a_strip_segment_draws_one_point_per_terminal_and_side() {
    use ew_scene::page::SegmentTerminal;
    let seg = symbol(SEGMENT);
    let t = symbol(TERMINAL);
    let terminal = |f: u128| SegmentTerminal {
        function: Id::from_uuid(Uuid::from_u128(f)),
        side1: vec![0],
        side2: vec![1, 2],
    };
    let v = bare(
        vec![
            RepView {
                rep: rep(0x61, 0xC0, seg.id, 21, 9, "r0"),
                symbol: Some(seg.def.clone()),
                terminal: false,
                slots: Vec::new(),
                terminals: vec![terminal(0xC1), terminal(0xC2), terminal(0xC3)],
                pins: Vec::new(),
            },
            RepView {
                rep: rep(0x62, 0xF1, t.id, 60, 60, "r0"),
                symbol: Some(t.def.clone()),
                terminal: false,
                slots: Vec::new(),
                terminals: Vec::new(),
                pins: Vec::new(),
            },
        ],
        vec![
            wire(0x71, cp(0xC1, 0), cp(0xF1, 0)),
            wire(0x72, cp(0xC3, 2), cp(0xF1, 1)),
            wire(0x73, cp(0xC2, 1), cp(0xF1, 1)),
            wire(0x74, cp(0xC2, 3), cp(0xF1, 1)),
        ],
    );
    let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
    let lines = polylines(&wires.list);
    assert_eq!(lines.len(), 3);
    // Terminal k at x = (k + 1) grid steps right of the origin; side 1 on y = 0, side 2 on the segment's
    // bottom edge (3 grid steps, the height of the dashed rectangle).
    let q = |x: i64, y: i64| {
        let at = |k| ew_units::Grid::QET_10PX.at(k).unwrap();
        Pt2::new(at(x), at(y))
    };
    assert_eq!(lines[0].1.first(), Some(&q(22, 9)));
    assert_eq!(lines[1].1.first(), Some(&q(24, 12)));
    assert_eq!(lines[2].1.first(), Some(&q(23, 12)));
    // A CP the caller lists on no side (here idx 3) is not drawn.
    assert_eq!(
        wires.findings,
        [PageFinding::UnresolvedEnd {
            connection: Id::from_uuid(Uuid::from_u128(0x74))
        }]
    );
}

#[test]
fn cp_targets_are_named_destinations_at_the_cp_else_at_the_representation() {
    let t = symbol(TERMINAL);
    let reps = vec![RepView {
        rep: rep(0x42, 0xF1, t.id, 40, 40, "r0"),
        symbol: Some(t.def.clone()),
        terminal: false,
        slots: Vec::new(),
        terminals: Vec::new(),
        pins: Vec::new(),
    }];
    let mut v = bare(reps, Vec::new());
    let target = |idx: u16| ew_scene::page::CpTarget {
        rep: Id::from_uuid(Uuid::from_u128(0x42)),
        function: Id::from_uuid(Uuid::from_u128(0xF1)),
        idx,
    };
    v.cp_targets = vec![target(9), target(0), target(0)];
    let list = page_display_list(&v, Layer::Symbols, bundled(), builtin()).list;
    let dest = |idx: u16| {
        let cp: Id<()> = ew_ids::v5::cp_id(Id::<()>::from_uuid(Uuid::from_u128(0xF1)), u32::from(idx));
        Destination::Cp(cp.as_uuid())
    };
    let at = |idx: u16| -> Vec<Pt2> {
        list.items
            .iter()
            .filter(|i| i.link == Some(Link::Target(dest(idx))))
            .filter_map(|i| match &i.kind {
                ItemKind::Group(g) => g.transform.map(|t| t.translate),
                _ => None,
            })
            .collect()
    };
    // CP 0 is drawn by the terminal symbol (once, deduplicated); CP 9 is not, so it sits at the anchor.
    assert_eq!(at(0).len(), 1);
    assert_ne!(at(0), vec![p(40, 40)]);
    assert_eq!(at(9), vec![p(40, 40)]);
}

#[test]
fn break_marks_close_the_overview_at_the_symbol_bounds() {
    use ew_scene::page::{BREAK_GAP, BreakMarkView, BreakSide};
    let t = symbol(TERMINAL);
    let reps = vec![RepView {
        rep: rep(0x42, 0xF1, t.id, 40, 40, "r0"),
        symbol: Some(t.def.clone()),
        terminal: false,
        slots: Vec::new(),
        terminals: Vec::new(),
        pins: Vec::new(),
    }];
    let mut v = bare(reps, Vec::new());
    let mark = |side| BreakMarkView {
        rep: Id::from_uuid(Uuid::from_u128(0x42)),
        side,
    };
    // A mark of a representation that is not on the page draws nothing; a repeated mark draws once.
    v.break_marks = vec![
        mark(BreakSide::Right),
        mark(BreakSide::Left),
        mark(BreakSide::Right),
        BreakMarkView {
            rep: Id::from_uuid(Uuid::from_u128(0x99)),
            side: BreakSide::Left,
        },
    ];
    let lines = polylines(&page_display_list(&v, Layer::Symbols, bundled(), builtin()).list);
    assert_eq!(lines.len(), 2, "one path per side");
    let bounds = ew_scene::symbol::lower(&t.def, ew_units::Orient2::R0).bounds;
    let pos = p(40, 40);
    for (uuid, pts) in &lines {
        assert_eq!(uuid.as_u128(), 0x42, "tagged with the representation");
        assert_eq!(pts.len(), 6, "a vertical stroke with a zig-zag");
        assert_eq!(pts[0].x, pts[5].x);
        assert_eq!(pts[0].y, pos.y + bounds.min().y - BREAK_GAP);
        assert_eq!(pts[5].y, pos.y + bounds.max().y + BREAK_GAP);
    }
    // Left mark first (BreakSide order), left of the bounds; then the right one, right of them.
    assert_eq!(lines[0].1[0].x, pos.x + bounds.min().x - BREAK_GAP);
    assert_eq!(lines[1].1[0].x, pos.x + bounds.max().x + BREAK_GAP);
}

/// The x extent of a geometry's path points.
fn x_extent(list: &ew_dl::DisplayList) -> (i64, i64) {
    let xs: Vec<i64> = list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) => Some(p.path.els.iter().filter_map(|e| match e {
                PathEl::MoveTo(q) | PathEl::LineTo(q) => Some(q.x.0),
                _ => None,
            })),
            _ => None,
        })
        .flatten()
        .collect();
    (*xs.iter().min().unwrap(), *xs.iter().max().unwrap())
}

/// FR-DEV-039: a black box whose stored outline is not the symbol's rectangle draws that outline
/// under a geometry key of its own; a box equal to the rectangle keeps the symbol's instance; two equal widened boxes
/// share one geometry and two different ones do not.
#[test]
fn a_widened_black_box_draws_its_stored_outline_under_its_own_geometry_key() {
    let bb = symbol(BLACKBOX);
    let boxed = |n: u128, x: i64, w: i64| -> RepView {
        let r: Representation = serde_json::from_value(json!({
            "id": uuid(n), "functions": [uuid(n + 0x100)], "page": uuid(PAGE),
            "symbol": bb.id.as_uuid().hyphenated().to_string(), "pos": [g(x), g(10)],
            "box": {"outline": [[0, 0], [g(w), 0], [g(w), g(6)], [0, g(6)]]},
        }))
        .unwrap();
        RepView {
            rep: Arc::new(r),
            symbol: Some(bb.def.clone()),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        }
    };
    let v = bare(
        vec![
            boxed(0x61, 10, 10),
            boxed(0x62, 30, 12),
            boxed(0x63, 50, 12),
            boxed(0x64, 70, 14),
        ],
        Vec::new(),
    );
    let symbols = page_display_list(&v, Layer::Symbols, bundled(), builtin());
    let keys: Vec<ew_dl::SymbolGeomId> = symbols
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Instance(inst) => Some(inst.symbol),
            _ => None,
        })
        .collect();
    assert_eq!(keys.len(), 4);
    // The 10 × 6 box is the symbol's own rectangle: the symbol's instance, as Golden A's boxes draw.
    assert_eq!(keys[0].extra, None);
    assert_eq!(x_extent(&symbols.geometry[&keys[0]]), (0, g(10)));
    // The widened boxes: their own keys, their outlines' extent; equal outlines share one geometry.
    assert!(keys[1].extra.is_some());
    assert_eq!(keys[1], keys[2]);
    assert_ne!(keys[1], keys[3]);
    assert_eq!(x_extent(&symbols.geometry[&keys[1]]), (0, g(12)));
    assert_eq!(x_extent(&symbols.geometry[&keys[3]]), (0, g(14)));
    assert_eq!(symbols.geometry.len(), 3);
}

#[test]
fn bevel_junction_trims_wire_arms_cleanly_without_protruding_through_junction() {
    type ArmSpec = (u128, u128, (i64, i64), (i64, i64));
    let t = symbol(TERMINAL);
    let bevel_ref = symbol(include_str!(
        "../../../../content/symbols/qet10/ew.gen.junction-bevel@qet10.json"
    ));
    let arm = 1_322_917i64;
    let j_end = json!({ "junction": uuid(0x31) });
    let xy = |p: Pt2| (p.x.0, p.y.0);
    let at = xy(pin(40, 20));
    let left = xy(pin(20, 20));
    let right = xy(pin(60, 20));
    let down = xy(pin(40, 40));
    let up = xy(pin(40, 10));
    let reps = vec![
        RepView {
            rep: rep(0x11, 0xF1, t.id, 20, 21, "r0"),
            symbol: Some(t.def.clone()),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        },
        RepView {
            rep: rep(0x12, 0xF2, t.id, 60, 21, "r0"),
            symbol: Some(t.def.clone()),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        },
        RepView {
            rep: rep(0x13, 0xF3, t.id, 40, 41, "r0"),
            symbol: Some(t.def.clone()),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        },
        RepView {
            rep: rep(0x14, 0xF4, t.id, 40, 11, "r0"),
            symbol: Some(t.def.clone()),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        },
    ];

    // Helper: build a PageView with a bevel junction of `orient` and routed arms `(conn_id, fn_id, from, to)`.
    let render = |orient: &str, arms: &[ArmSpec]| {
        let seq: Vec<String> = arms.iter().map(|(n, _, _, _)| uuid(*n)).collect();
        let j: Arc<Junction> = Arc::new(
            serde_json::from_value(json!({
                "id": uuid(0x31), "page": uuid(PAGE), "at": [at.0, at.1],
                "style": { "bevel": { "orient": orient } },
                "sequence": seq,
            }))
            .unwrap(),
        );
        let connections = arms
            .iter()
            .map(|(n, f, a, b)| {
                let (ea, eb) = if *a == at {
                    (j_end.clone(), cp(*f, 0))
                } else {
                    (cp(*f, 0), j_end.clone())
                };
                ConnectionView {
                    connection: routed(*n, ea, eb, &[*a, *b]),
                    marker: None,
                    number: None,
                    joint: false,
                }
            })
            .collect();
        let v = PageView {
            reps: reps.clone(),
            connections,
            junctions: vec![JunctionView {
                junction: j,
                symbol: Some(bevel_ref.clone()),
            }],
            ..blank_page(PAGE)
        };
        let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
        polylines(&wires.list)
    };

    // 1. Horizontal T-junction (Left, Right, Down) with R0 bevel ((-arm, 0) -> (0, +arm)):
    // Left trims back to (at.x - arm, at.y), breaking the top line cleanly into the bevel;
    // Right and Down meet at `at` so Right connects cleanly to Down.
    let lines = render(
        "r0",
        &[
            (0x21, 0xF1, left, at),
            (0x22, 0xF2, at, right),
            (0x23, 0xF3, at, down),
        ],
    );
    assert_eq!(
        lines[0].1,
        vec![
            Pt2::new(Nm(left.0), Nm(left.1)),
            Pt2::new(Nm(at.0 - arm), Nm(at.1))
        ]
    );
    assert_eq!(
        lines[1].1,
        vec![Pt2::new(Nm(at.0), Nm(at.1)), Pt2::new(Nm(right.0), Nm(right.1))]
    );
    assert_eq!(
        lines[2].1,
        vec![Pt2::new(Nm(at.0), Nm(at.1)), Pt2::new(Nm(down.0), Nm(down.1))]
    );

    // 2. Mirrored M0 bevel ((+arm, 0) -> (0, +arm)) on the same T: Right trims back to (at.x + arm, at.y).
    let lines = render(
        "m0",
        &[
            (0x21, 0xF1, left, at),
            (0x22, 0xF2, at, right),
            (0x23, 0xF3, at, down),
        ],
    );
    assert_eq!(
        lines[0].1,
        vec![Pt2::new(Nm(left.0), Nm(left.1)), Pt2::new(Nm(at.0), Nm(at.1))]
    );
    assert_eq!(
        lines[1].1,
        vec![
            Pt2::new(Nm(at.0 + arm), Nm(at.1)),
            Pt2::new(Nm(right.0), Nm(right.1))
        ]
    );
    assert_eq!(
        lines[2].1,
        vec![Pt2::new(Nm(at.0), Nm(at.1)), Pt2::new(Nm(down.0), Nm(down.1))]
    );

    // 3. Vertical T-junction (Up, Down, Left) with R90 bevel ((0, -arm) -> (-arm, 0)):
    // Up trims back to (at.x, at.y - arm) so vertical trunk breaks into the bevel while Left meets Down at `at`.
    let lines = render(
        "r90",
        &[
            (0x21, 0xF4, up, at),
            (0x22, 0xF3, at, down),
            (0x23, 0xF1, left, at),
        ],
    );
    assert_eq!(
        lines[0].1,
        vec![Pt2::new(Nm(up.0), Nm(up.1)), Pt2::new(Nm(at.0), Nm(at.1 - arm))]
    );
    assert_eq!(
        lines[1].1,
        vec![Pt2::new(Nm(at.0), Nm(at.1)), Pt2::new(Nm(down.0), Nm(down.1))]
    );
    assert_eq!(
        lines[2].1,
        vec![Pt2::new(Nm(left.0), Nm(left.1)), Pt2::new(Nm(at.0), Nm(at.1))]
    );

    // 4. 2-arm 90° bevel corner (Left, Down) with R0: both arms trim back to the bevel endpoints.
    let lines = render("r0", &[(0x21, 0xF1, left, at), (0x23, 0xF3, at, down)]);
    assert_eq!(
        lines[0].1,
        vec![
            Pt2::new(Nm(left.0), Nm(left.1)),
            Pt2::new(Nm(at.0 - arm), Nm(at.1))
        ]
    );
    assert_eq!(
        lines[1].1,
        vec![
            Pt2::new(Nm(at.0), Nm(at.1 + arm)),
            Pt2::new(Nm(down.0), Nm(down.1))
        ]
    );
}

/// Doc 11 §2.8 rule 16: a joint is one solid line of its own width, whatever kind of line it was drawn as; the lines
/// beside it keep theirs.
#[test]
fn a_joint_is_drawn_as_a_thick_solid_line() {
    let drawn = |joint: bool| -> Vec<(i64, bool)> {
        let mut v = view();
        v.grid = ew_units::Grid::MM4;
        let c = &mut v.connections[1];
        let mut pilot = (*c.connection).clone();
        pilot.kind = serde_json::from_value(json!({"fluid": {"line_kind": "pilot"}})).unwrap();
        c.connection = Arc::new(pilot);
        c.joint = joint;
        let wires = page_display_list(&v, Layer::Wires, bundled(), builtin());
        let mut out: Vec<(i64, bool)> = (wires.list.items.iter())
            .filter_map(|i| match &i.kind {
                ItemKind::Path(p) => p.stroke.as_ref().map(|s| (s.width.0, s.dash.is_some())),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out
    };
    assert_eq!(
        drawn(true),
        [(260_000, false), (260_000, false), (650_000, false)]
    );
    assert_eq!(
        drawn(false),
        [(260_000, false), (260_000, false), (260_000, true)]
    );
}
