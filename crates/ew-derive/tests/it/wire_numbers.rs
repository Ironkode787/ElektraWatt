// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wire numbers (doc 08 §5, FR-NUM-019, FR-NUM-028) on synthetic models: devices with
//! one CP each, drawn at chosen cells of the QET frame, wired by single connections. The models store no counter,
//! as a project of an earlier version: [`open`] numbers them as the session does on opening (doc 08 §5.7), so the
//! numbers below are the numbers each wire printed, its place in the drawing order.
//!
//! - `column_comes_before_row`: the From end's cell is compared by column, then row.
//! - `the_to_cell_is_the_second_key`: wires from one From cell are ordered by the To cell, before the wire ID.
//! - `the_to_page_compares_before_the_to_cell`: a wire to another page sorts after the wires that stay on the
//!   From page, whatever the To cell.
//! - `a_tie_is_decided_by_the_wire_id`: equal cells, labels and route, the wire ID decides.
//! - The tie-break among equal cells: `the_from_label_decides_before_the_wire_id_and_the_to_label`,
//!   `the_labels_compare_in_natural_order`, `the_to_label_decides_when_the_from_labels_are_equal`,
//!   `the_first_route_vertex_decides_when_the_labels_are_equal` (y, then x, a wire without a route last) and
//!   `the_route_is_read_from_the_from_end`.
//! - `a_core_takes_no_counter`: a cable core inside a page run is in the order but unnumbered.
//! - `a_wire_on_no_page_is_last_and_unnumbered`.
//! - `a_terminal_in_a_strip_segment_has_a_cell_for_the_orientation`: a wire from a segment-only terminal to a
//!   device below it on one page starts at the terminal.
//! - `counters_run_per_page_and_the_page_token_is_the_folio_label`.
//! - `the_flow_distance_decides_before_the_anchor_cell`: rule 2, a source feeds two wires in a chain.
//! - `an_entry_through_a_pass_through_has_distance_zero`: the downstream CP of a pass-through pair is the
//!   entry of the potential behind it, so the wire from that CP starts there.
//! - `duplicated_pins_of_a_black_box_cost_no_hop`: two equal pins of a black box share one distance.
//! - `a_bridge_and_a_terminal_level_short_are_one_hop_each`.
//! - `a_rail_bond_is_not_a_hop`: a CP reachable only through a rail bond has no distance, rule 3 decides.
//! - `unreached_and_tied_ends_fall_to_the_anchor_cell`: no entry, and two ends at equal distance.
//! - `a_bond_wire_falls_to_the_anchor_cell`: a wire between two potentials is not compared by distance.
//! - The orientation's step 3 without minted IDs:
//!   `the_orientation_tie_is_decided_by_the_cp_label_and_not_by_the_ids` and
//!   `the_cell_of_a_function_drawn_twice_is_its_smallest_not_its_first_minted`.
//! - What a wire prints: `a_frozen_number_prints_and_keeps_its_place_on_open`,
//!   `per_potential_every_wire_of_a_potential_prints_its_code` (no code for a protective earth or a fallback name) and
//!   `a_stored_counter_prints_after_the_folio_and_orders_the_wires`.
//! - The step on open: `a_page_that_holds_counters_numbers_only_its_new_wires`.
//! - `a_repeated_clamp_letter_takes_a_suffix_and_distinct_letters_do_not`: `cp_label` of a terminal whose FnDef
//!   repeats a clamp letter on one level (a third-party FnDef) prints `/a#1`, `/a#2`; distinct letters print
//!   `/a`, `/b`.

use crate::common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::{Fx, id, uid};
use ew_derive::{
    ConnWireProps, CpFlowDistanceOf, CpFlowDistances, CpRef, PhysicalWiresOf, PotentialPartition, Q,
    WireNumbers, cp_label, drawing_order, numbers_on_open, orient_wire,
};
use ew_model::Model;
use ew_units::{Grid, Pt2};
use serde_json::{Value, json};

const P1: u128 = 0x101;
const P2: u128 = 0x102;
const FRAME_COPY: &str = "c80af135-34f8-574c-8f52-756bd24c7bd0";
const FN_PLAIN: u128 = 0x500;
const SYM_PLAIN: u128 = 0x510;
const FN_IP: u128 = 0x501;
const SYM_IP: u128 = 0x511;
const FN_TERM: u128 = 0x502;
const FN_STRIP: u128 = 0x503;
const FN_SRC: u128 = 0x504;
const FN_PASS: u128 = 0x505;
const FN_BOX: u128 = 0x506;
const FN_RAIL: u128 = 0x507;
const FN_TERM2: u128 = 0x508;
const FN_SHORT: u128 = 0x509;
const SYM_SEG: u128 = 0x513;
const SYM_SRC: u128 = 0x514;
const SYM_PASS: u128 = 0x515;
const SYM_BOX: u128 = 0x516;
const SYM_TERM: u128 = 0x517;
const SYM_RAIL: u128 = 0x518;
const SYM_SHORT: u128 = 0x519;
const REP: u128 = 0x10_000;

fn fixture() -> Fx {
    let mut fx = Fx::new();
    fx.lib(
        serde_json::from_str(include_str!(
            "../../../../content/forms/ew.frame.qet-a4-landscape-grid.json"
        ))
        .unwrap(),
    );
    fx.lib(
        serde_json::from_str(include_str!(
            "../../../../content/forms/ew.titleblock.qet-a4.json"
        ))
        .unwrap(),
    );
    fx.fndef(FN_PLAIN, ["Misc", "Misc", "Plain"], &[(0, "1")]);
    fx.symbol(SYM_PLAIN, FN_PLAIN, json!("origin"), &[(0, 0, 0, 0)]);
    fx.fndef(FN_IP, ["Misc", "Misc", "Ip"], &[(0, "1")]);
    fx.symbol(SYM_IP, FN_IP, json!("origin"), &[(0, 0, 0, 0)]);
    fx.fndef(FN_STRIP, ["Misc", "Misc", "Strip"], &[(0, "1")]);
    fx.symbol(SYM_SEG, FN_STRIP, json!("origin"), &[]);
    // The strip segment of the library: a dashed rectangle, three grid steps high, on the QET 10 px grid.
    edit_lib(&mut fx, SYM_SEG, |d| {
        d["grid"] = json!({"num": 7_937_500, "den": 3});
        d["rep_type"] = json!("strip_segment");
        d["graphics"] = json!([{"rect": {"rect": [[0, 0], [5_291_667, 7_937_500]], "stroke": {"pen": {"width": 132_292}}}}]);
    });
    // A terminal: side 1 and side 2.
    fx.lib_item(
        "fndef",
        FN_TERM,
        json!({
            "meta": {}, "category": ["Misc", "Misc", "Terminal"], "contact_kind": "terminal",
            "cps": [
                {"idx": 0, "designation": "1", "level": 1, "side": "side1", "clamp": {"clamp": "a"}},
                {"idx": 1, "designation": "1", "level": 1, "side": "side2", "clamp": {"clamp": "b"}},
            ],
        }),
    );
    for (page, number) in [(P1, 101), (P2, 102)] {
        fx.page(page, number, None, "multi_line", &[], &format!("page {number}"));
        fx.record(page)["form"] = json!(FRAME_COPY);
        fx.record(page)["grid"] = json!({"num": 7_937_500, "den": 3});
    }
    fx
}

fn edit_lib(fx: &mut Fx, n: u128, f: impl FnOnce(&mut Value)) {
    let key = uid(n);
    let doc = fx
        .lib
        .iter_mut()
        .find(|d| d["id"] == json!(key))
        .unwrap_or_else(|| panic!("no library document {key}"));
    f(doc);
}

/// The point of the QET 10 px grid at the lower-left corner of the frame cell `(column, row)`: the frame
/// grid starts two steps in, a cell is 6 steps wide and 8 steps high.
fn at(column: i64, row: i64) -> Pt2 {
    let g = Grid::QET_10PX;
    Pt2::new(
        g.at(2 + 6 * column).expect("fits"),
        g.at(2 + 8 * row).expect("fits"),
    )
}

/// A plain device `n` with one CP, drawn on `page` in cell `(column, row)`.
fn node(fx: &mut Fx, n: u128, page: u128, column: i64, row: i64) {
    let p = at(column, row);
    fx.device(n + 0x20_000, "K", Some(n as u32));
    fx.function(n, Some(n + 0x20_000), FN_PLAIN, true);
    fx.rep(n + REP, page, SYM_PLAIN, &[n], p.x.0, p.y.0);
}

/// Like [`node`], with the device counter `counter` instead of one derived from `n`: two devices with one counter
/// print the same CP label.
fn node_tagged(fx: &mut Fx, n: u128, page: u128, column: i64, row: i64, counter: u32) {
    let p = at(column, row);
    fx.device(n + 0x20_000, "K", Some(counter));
    fx.function(n, Some(n + 0x20_000), FN_PLAIN, true);
    fx.rep(n + REP, page, SYM_PLAIN, &[n], p.x.0, p.y.0);
}

fn ip(fx: &mut Fx, n: u128, page: u128, name: &str, dir: &str, column: i64, row: i64) {
    let p = at(column, row);
    fx.push(json!({
        "$k": "function", "id": uid(n), "def": uid(FN_IP),
        "kind": {"ip": {"name": name, "direction": dir}},
    }));
    fx.rep(n + REP, page, SYM_IP, &[n], p.x.0, p.y.0);
}

fn wire(fx: &mut Fx, n: u128, page: Option<u128>, a: u128, b: u128) {
    wire_kind(fx, n, page, a, b, Value::Null);
}

fn wire_kind(fx: &mut Fx, n: u128, page: Option<u128>, a: u128, b: u128, kind: Value) {
    wire_cp(fx, n, page, (a, 0), (b, 0), kind);
}

/// A connection between CP `a.1` of function `a.0` and CP `b.1` of function `b.0`.
fn wire_cp(fx: &mut Fx, n: u128, page: Option<u128>, a: (u128, u16), b: (u128, u16), kind: Value) {
    let mut r = json!({
        "$k": "connection", "id": uid(n), "a": {"cp": [uid(a.0), a.1]}, "b": {"cp": [uid(b.0), b.1]},
    });
    if let Some(p) = page {
        r["page"] = json!(uid(p));
    }
    if !kind.is_null() {
        r["kind"] = kind;
    }
    fx.push(r);
}

/// The model as the session opens it (doc 08 §5.7): every wire stores the number it printed.
fn open(m: &Model) -> Model {
    let q = Q::new(m);
    let ops: Vec<ew_model::Op> = numbers_on_open(&q)
        .into_iter()
        .map(|(c, counter)| {
            let before = q.connections().get(c).expect("a wire").as_ref().clone();
            let mut after = before.clone();
            after.number = ew_schema::NumberSpec::Assigned(ew_schema::AssignedNumber::new(counter));
            ew_model::Op::update(ew_model::AnyRow::of(before), ew_model::AnyRow::of(after))
        })
        .collect();
    m.apply_with(&ops, m.rev().next(), &ew_model::ApplyOptions::default())
        .expect("the numbers apply")
}

/// The wires in the drawing order: wire ID, and the label the wire prints once the model is opened.
type Row = (u128, Option<String>);

fn order(m: &Model) -> Vec<Row> {
    let m = open(m);
    let q = Q::new(&m);
    let numbers = q.get::<WireNumbers>(());
    drawing_order(&q)
        .iter()
        .map(|w| {
            (
                w.wire.as_uuid().as_u128(),
                numbers.number(w.wire).map(|n| n.label.clone()),
            )
        })
        .collect()
}

fn ids(rows: &[Row]) -> Vec<u128> {
    rows.iter().map(|r| r.0).collect()
}

fn label(rows: &[Row], wire: u128) -> Option<String> {
    rows.iter().find(|r| r.0 == wire).and_then(|r| r.1.clone())
}

#[test]
fn column_comes_before_row() {
    let mut fx = fixture();
    // The sources: column 5 row A, and column 3 row C. A row-first order would put 0x2001 first.
    node(&mut fx, 0x1001, P1, 5, 0);
    node(&mut fx, 0x1002, P1, 3, 2);
    // The sinks share the last cell, after both sources in (row, column), so the sources are From.
    node(&mut fx, 0x1011, P1, 16, 7);
    node(&mut fx, 0x1012, P1, 16, 7);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1011);
    wire(&mut fx, 0x2002, Some(P1), 0x1002, 0x1012);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2002, 0x2001]);
    assert_eq!(label(&rows, 0x2002).as_deref(), Some("101.1"));
    assert_eq!(label(&rows, 0x2001).as_deref(), Some("101.2"));
}

#[test]
fn the_to_cell_is_the_second_key() {
    let mut fx = fixture();
    // Two sources in one cell, a third one column further left.
    node(&mut fx, 0x1001, P1, 2, 0);
    node(&mut fx, 0x1002, P1, 2, 0);
    node(&mut fx, 0x1003, P1, 1, 0);
    // To cells: column 10 for 0x2001 (the lower wire ID), column 8 for 0x2002, the last cell for 0x2003.
    node(&mut fx, 0x1011, P1, 10, 7);
    node(&mut fx, 0x1012, P1, 8, 7);
    node(&mut fx, 0x1013, P1, 16, 7);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1011);
    wire(&mut fx, 0x2002, Some(P1), 0x1002, 0x1012);
    wire(&mut fx, 0x2003, Some(P1), 0x1003, 0x1013);
    let rows = order(&fx.build());
    // The From cell first (0x2003), then the To cell before the wire ID (0x2002 before 0x2001).
    assert_eq!(ids(&rows), vec![0x2003, 0x2002, 0x2001]);
}

#[test]
fn the_to_page_compares_before_the_to_cell() {
    let mut fx = fixture();
    node(&mut fx, 0x1001, P1, 2, 0);
    node(&mut fx, 0x1002, P1, 2, 0);
    // 0x2002 stays on page 1, its To cell is far to the right.
    node(&mut fx, 0x1011, P1, 15, 7);
    wire(&mut fx, 0x2002, Some(P1), 0x1001, 0x1011);
    // The other wire goes through an interruption-point pair to a device on page 2 whose cell (column 0) is
    // left of every cell of page 1; its carrier is the page-2 connection 0x2000, the lowest ID.
    ip(&mut fx, 0x1101, P1, "A", "source", 8, 1);
    ip(&mut fx, 0x1102, P2, "A", "target", 0, 0);
    node(&mut fx, 0x1012, P2, 0, 1);
    wire(&mut fx, 0x2001, Some(P1), 0x1002, 0x1101);
    wire(&mut fx, 0x2000, Some(P2), 0x1102, 0x1012);
    let m = fx.build();
    let rows = order(&m);
    assert_eq!(ids(&rows), vec![0x2002, 0x2000], "{rows:?}");
    // Both are numbered on the From page, folio 101.
    assert_eq!(label(&rows, 0x2002).as_deref(), Some("101.1"));
    assert_eq!(label(&rows, 0x2000).as_deref(), Some("101.2"));
}

#[test]
fn a_tie_is_decided_by_the_wire_id() {
    let mut fx = fixture();
    // Two wires with the same cells and the same CP labels (the two sources are devices of one tag, so are the
    // two sinks), no route; and one more wire elsewhere that sorts first. The wire IDs run against the order
    // of the declaration and of the device IDs.
    node_tagged(&mut fx, 0x1001, P1, 4, 1, 1);
    node_tagged(&mut fx, 0x1002, P1, 4, 1, 1);
    node_tagged(&mut fx, 0x1011, P1, 9, 6, 2);
    node_tagged(&mut fx, 0x1012, P1, 9, 6, 2);
    node(&mut fx, 0x1003, P1, 1, 1);
    node(&mut fx, 0x1013, P1, 2, 6);
    wire(&mut fx, 0x2003, Some(P1), 0x1001, 0x1011);
    wire(&mut fx, 0x2001, Some(P1), 0x1002, 0x1012);
    wire(&mut fx, 0x2002, Some(P1), 0x1003, 0x1013);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2002, 0x2001, 0x2003]);
    // The two wires of the tie keep the ID order.
    assert_eq!(rows[1], (0x2001, Some("101.2".to_owned())));
    assert_eq!(rows[2], (0x2003, Some("101.3".to_owned())));
}

#[test]
fn the_from_label_decides_before_the_wire_id_and_the_to_label() {
    let mut fx = fixture();
    // Two sources in one cell and two sinks in one cell: the same From and To cells. The wire with the lower
    // wire ID starts at the source with the higher label, so the ID order and the label order differ; its To
    // label is the lower one, so the To label would put it first if it came before the From label.
    node(&mut fx, 0x1001, P1, 4, 1);
    node(&mut fx, 0x1002, P1, 4, 1);
    node(&mut fx, 0x1011, P1, 9, 6);
    node(&mut fx, 0x1012, P1, 9, 6);
    wire(&mut fx, 0x2001, Some(P1), 0x1002, 0x1011);
    wire(&mut fx, 0x2002, Some(P1), 0x1001, 0x1012);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2002, 0x2001]);
    assert_eq!(rows[0], (0x2002, Some("101.1".to_owned())));
    assert_eq!(rows[1], (0x2001, Some("101.2".to_owned())));
}

#[test]
fn the_labels_compare_in_natural_order() {
    let mut fx = fixture();
    // Counters whose digit count differs, 0x9 (K9) against 0x10 (K16): a text order would put K16 first.
    node(&mut fx, 0x10, P1, 4, 1);
    node(&mut fx, 0x9, P1, 4, 1);
    node(&mut fx, 0x1011, P1, 9, 6);
    wire(&mut fx, 0x2001, Some(P1), 0x10, 0x1011);
    wire(&mut fx, 0x2002, Some(P1), 0x9, 0x1011);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2002, 0x2001], "K9 comes before K16");
}

#[test]
fn the_to_label_decides_when_the_from_labels_are_equal() {
    let mut fx = fixture();
    // Both wires start at the same CP and end in one cell; the wire with the lower ID ends at the higher label.
    node(&mut fx, 0x1001, P1, 4, 1);
    node(&mut fx, 0x1011, P1, 9, 6);
    node(&mut fx, 0x1012, P1, 9, 6);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1012);
    wire(&mut fx, 0x2002, Some(P1), 0x1001, 0x1011);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2002, 0x2001]);
    assert_eq!(rows[0], (0x2002, Some("101.1".to_owned())));
}

/// A wire with a route, in nm.
fn wire_routed(fx: &mut Fx, n: u128, a: u128, b: u128, route: Value) {
    wire(fx, n, Some(P1), a, b);
    fx.record(n)["route"] = route;
}

#[test]
fn the_first_route_vertex_decides_when_the_labels_are_equal() {
    let mut fx = fixture();
    // Four sources of one tag in one cell, four sinks of one tag in one cell: equal cells and labels. The wire
    // IDs run against the order the routes ask for: the smaller y goes first, for equal y the smaller x, and a
    // wire without a route comes after those with one, whatever its ID.
    for k in 0..4 {
        node_tagged(&mut fx, 0x1001 + k, P1, 4, 1, 1);
        node_tagged(&mut fx, 0x1011 + k, P1, 9, 6, 2);
    }
    wire(&mut fx, 0x2000, Some(P1), 0x1001, 0x1011);
    wire_routed(&mut fx, 0x2001, 0x1002, 0x1012, json!([[0, 300], [10, 300]]));
    wire_routed(&mut fx, 0x2002, 0x1003, 0x1013, json!([[500, 100], [500, 300]]));
    wire_routed(&mut fx, 0x2003, 0x1004, 0x1014, json!([[200, 100], [500, 300]]));
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2003, 0x2002, 0x2001, 0x2000]);
}

#[test]
fn the_route_is_read_from_the_from_end() {
    let mut fx = fixture();
    for k in 0..2 {
        node_tagged(&mut fx, 0x1001 + k, P1, 4, 1, 1);
        node_tagged(&mut fx, 0x1011 + k, P1, 9, 6, 2);
    }
    // 0x2001 runs from the From end (a is the source): its first vertex has y 200. 0x2002 is declared the other
    // way round (a is the sink), so its route runs towards the From end and the From end's vertex is the last
    // one, y 100; read from `a` it would be y 300 and sort after 0x2001.
    wire_routed(&mut fx, 0x2001, 0x1001, 0x1011, json!([[0, 200], [0, 0]]));
    wire_routed(&mut fx, 0x2002, 0x1012, 0x1002, json!([[0, 300], [0, 100]]));
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2002, 0x2001]);
}

#[test]
fn a_core_takes_no_counter() {
    let mut fx = fixture();
    fx.push(json!({"$k": "device", "id": uid(0x6000), "tag": {"letter": "W", "counter": 1}, "cable": {}}));
    fx.push(json!({"$k": "conductor", "id": uid(0x6101), "cable": uid(0x6000), "core": "BK"}));
    node(&mut fx, 0x1001, P1, 1, 0);
    node(&mut fx, 0x1002, P1, 2, 0);
    node(&mut fx, 0x1003, P1, 3, 0);
    node(&mut fx, 0x1011, P1, 16, 7);
    node(&mut fx, 0x1012, P1, 16, 7);
    node(&mut fx, 0x1013, P1, 16, 7);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1011);
    // The core wire sits between the two plain wires in the order.
    wire_kind(
        &mut fx,
        0x2002,
        Some(P1),
        0x1002,
        0x1012,
        json!({"core": uid(0x6101)}),
    );
    wire(&mut fx, 0x2003, Some(P1), 0x1003, 0x1013);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2001, 0x2002, 0x2003]);
    assert_eq!(label(&rows, 0x2001).as_deref(), Some("101.1"));
    assert_eq!(rows[1].1, None, "a cable core is not numbered");
    assert_eq!(
        label(&rows, 0x2003).as_deref(),
        Some("101.2"),
        "the core took no counter"
    );
}

#[test]
fn a_wire_on_no_page_is_last_and_unnumbered() {
    let mut fx = fixture();
    node(&mut fx, 0x1001, P1, 1, 0);
    node(&mut fx, 0x1002, P1, 16, 7);
    node(&mut fx, 0x1003, P2, 1, 0);
    node(&mut fx, 0x1004, P2, 16, 7);
    node(&mut fx, 0x1005, P1, 2, 0);
    node(&mut fx, 0x1006, P1, 16, 7);
    // The page-less wire has the lowest ID.
    wire(&mut fx, 0x2000, None, 0x1005, 0x1006);
    wire(&mut fx, 0x2002, Some(P2), 0x1003, 0x1004);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1002);
    let rows = order(&fx.build());
    assert_eq!(ids(&rows), vec![0x2001, 0x2002, 0x2000]);
    assert_eq!(label(&rows, 0x2001).as_deref(), Some("101.1"));
    assert_eq!(
        label(&rows, 0x2002).as_deref(),
        Some("102.1"),
        "counters run per page"
    );
    assert_eq!(rows[2].1, None);
}

#[test]
fn counters_run_per_page_and_the_page_token_is_the_folio_label() {
    let mut fx = fixture();
    fx.record(P2)["folio"] = json!({"number": 102, "label": "102a"});
    for (i, page) in [P1, P1, P2, P2, P2].into_iter().enumerate() {
        let n = 0x1001 + i as u128;
        node(&mut fx, n, page, i as i64, 0);
        node(&mut fx, n + 0x10, page, 16, 7);
        wire(&mut fx, 0x2001 + i as u128, Some(page), n, n + 0x10);
    }
    let rows = order(&fx.build());
    let labels: Vec<Option<String>> = rows.iter().map(|r| r.1.clone()).collect();
    let want = ["101.1", "101.2", "102a.1", "102a.2", "102a.3"].map(|s| Some(s.to_owned()));
    assert_eq!(labels, want);
}

#[test]
fn a_terminal_in_a_strip_segment_has_a_cell_for_the_orientation() {
    let mut fx = fixture();
    // The strip X1 with one terminal, drawn only by a segment at the top of the page (column 4, row A).
    fx.device(0x4000, "X", Some(1)).with("strip", json!({}));
    fx.function(0x4001, Some(0x4000), FN_STRIP, true);
    let seg = at(4, 0);
    fx.rep(0x4001 + REP, P1, SYM_SEG, &[0x4001], seg.x.0, seg.y.0);
    fx.record(0x4001 + REP)["rep_type"] = json!("strip_segment");
    fx.device(0x4010, "X", None).with(
        "terminal",
        json!({"strip": uid(0x4000), "seq": 1, "designation": "1"}),
    );
    fx.function(0x4011, Some(0x4010), FN_TERM, true);
    // A device below the segment, in row D: it has an anchor cell, the terminal has none.
    node(&mut fx, 0x1001, P1, 8, 3);
    // The terminal's side-1 CP (idx 0) to the device.
    fx.push(json!({
        "$k": "connection", "id": uid(0x2001), "page": uid(P1),
        "a": {"cp": [uid(0x1001), 0]}, "b": {"cp": [uid(0x4011), 0]},
    }));
    let m = fx.build();
    let q = Q::new(&m);
    let partition = q.get::<PotentialPartition>(());
    let mut checked = 0;
    for p in partition.potentials() {
        for w in &q.get::<PhysicalWiresOf>(p.id).wires {
            let mut w = w.clone();
            orient_wire(&q, &mut w);
            // The terminal, at the top, is From; it once had no cell and lost the orientation.
            assert_eq!(w.ends[0].cp.function, id(0x4011), "{w:?}");
            assert_eq!(w.ends[1].cp.function, id(0x1001));
            checked += 1;
        }
    }
    assert_eq!(checked, 1);
    // The wire is numbered, From at the terminal's cell (column 4 + 0, row A).
    let rows = order(&m);
    assert_eq!(label(&rows, 0x2001).as_deref(), Some("101.1"));
}

/// The source-output FnDef `FN_SRC` (one CP `+`) and its symbol `SYM_SRC`.
fn source_def(fx: &mut Fx) {
    fx.lib_item(
        "fndef",
        FN_SRC,
        json!({
            "meta": {}, "category": ["Misc", "Misc", "Source"], "contact_kind": "pole",
            "cps": [{"idx": 0, "designation": "+", "source_output": true}],
        }),
    );
    fx.symbol(SYM_SRC, FN_SRC, json!("origin"), &[(0, 0, 0, 0)]);
}

/// A source `n` (CP 0 is a source output) drawn on P1 in cell `(column, row)`.
fn source(fx: &mut Fx, n: u128, column: i64, row: i64) {
    let p = at(column, row);
    fx.device(n + 0x20_000, "G", Some(n as u32));
    fx.function(n, Some(n + 0x20_000), FN_SRC, true);
    fx.rep(n + REP, P1, SYM_SRC, &[n], p.x.0, p.y.0);
}

/// A FnDef `n` with the CPs `cps` (JSON), `contact_kind` and `internal` links, and a symbol `sym` drawing
/// them all at the origin.
fn def_with(fx: &mut Fx, n: u128, sym: u128, contact_kind: &str, cps: Value, internal: Value) {
    let count = cps.as_array().expect("a list").len() as u16;
    fx.lib_item(
        "fndef",
        n,
        json!({
            "meta": {}, "category": ["Misc", "Misc", "Multi"], "contact_kind": contact_kind,
            "cps": cps, "internal": internal,
        }),
    );
    let cps: Vec<(u16, u16, i64, i64)> = (0..count).map(|i| (i, i, 0, 0)).collect();
    fx.symbol(sym, n, json!("origin"), &cps);
}

/// A multi-CP function `n` of `def` (symbol `sym`) of kind `kind` (`None` is normal), drawn on P1 in cell
/// `(column, row)`.
fn place(fx: &mut Fx, n: u128, (def, sym): (u128, u128), kind: Option<&str>, column: i64, row: i64) {
    let p = at(column, row);
    fx.device(n + 0x20_000, "K", Some(n as u32));
    fx.function(n, Some(n + 0x20_000), def, true);
    if let Some(k) = kind {
        fx.with("kind", json!(k));
    }
    fx.rep(n + REP, P1, sym, &[n], p.x.0, p.y.0);
}

fn cpr(function: u128, idx: u16) -> CpRef {
    CpRef::new(id(function), idx)
}

/// The flow distances of the potential that holds CP `idx` of `function`.
fn flow(q: &Q, function: u128, idx: u16) -> Arc<CpFlowDistances> {
    let partition = q.get::<PotentialPartition>(());
    let p = partition
        .potential_at(cpr(function, idx).key())
        .unwrap_or_else(|| panic!("no potential at {function:#x}:{idx}"));
    q.get::<CpFlowDistanceOf>(p.id)
}

/// Every wire of the model oriented, by wire ID: its From end and its To end.
fn oriented(q: &Q) -> BTreeMap<u128, (CpRef, CpRef)> {
    let partition = q.get::<PotentialPartition>(());
    let mut out = BTreeMap::new();
    for p in partition.potentials() {
        for w in &q.get::<PhysicalWiresOf>(p.id).wires {
            let mut w = w.clone();
            orient_wire(q, &mut w);
            out.insert(w.id.as_uuid().as_u128(), (w.ends[0].cp, w.ends[1].cp));
        }
    }
    out
}

/// Doc 08 §3.8 rule 2: on one page the end with the smaller flow distance is From, before the anchor
/// cell decides. A source S (a source-output CP) in cell (8, D) feeds B in (2, A), and B feeds A in (0, A):
/// by cell A and B would come first, by flow distance S → B and B → A.
#[test]
fn the_flow_distance_decides_before_the_anchor_cell() {
    let mut fx = fixture();
    source_def(&mut fx);
    source(&mut fx, 0x1000, 8, 3);
    node(&mut fx, 0x1002, P1, 2, 0);
    node(&mut fx, 0x1001, P1, 0, 0);
    wire(&mut fx, 0x2001, Some(P1), 0x1002, 0x1000);
    wire(&mut fx, 0x2002, Some(P1), 0x1001, 0x1002);
    let m = fx.build();
    let q = Q::new(&m);
    let partition = q.get::<PotentialPartition>(());
    let mut from = Vec::new();
    for p in partition.potentials() {
        let d = q.get::<CpFlowDistanceOf>(p.id);
        assert_eq!(d.entries.len(), 1, "the source output is the one entry");
        for w in &q.get::<PhysicalWiresOf>(p.id).wires {
            let mut w = w.clone();
            orient_wire(&q, &mut w);
            from.push((w.id, w.ends[0].cp.function, w.ends[1].cp.function));
        }
    }
    from.sort();
    assert_eq!(
        from,
        vec![
            (id(0x2001), id(0x1000), id(0x1002)),
            (id(0x2002), id(0x1002), id(0x1001)),
        ]
    );
}

/// Entry through a pass-through (doc 08 §3.8 rule 2): the potential behind the pair is entered at the
/// pair's CP on its side, at distance 0. P (cell (10, F)) is before the source S in the order of cells and X
/// is the first cell of the page, so rule 3 alone would start both wires at the wrong end.
#[test]
fn an_entry_through_a_pass_through_has_distance_zero() {
    let mut fx = fixture();
    source_def(&mut fx);
    def_with(
        &mut fx,
        FN_PASS,
        SYM_PASS,
        "pole",
        json!([{"idx": 0, "designation": "1"}, {"idx": 1, "designation": "2"}]),
        json!([{"a": 0, "b": 1, "kind": {"pass_through": {"opens": true}}}]),
    );
    source(&mut fx, 0x1000, 14, 6);
    place(&mut fx, 0x1001, (FN_PASS, SYM_PASS), None, 10, 5);
    node(&mut fx, 0x1002, P1, 0, 0);
    wire_cp(&mut fx, 0x2001, Some(P1), (0x1001, 0), (0x1000, 0), Value::Null);
    wire_cp(&mut fx, 0x2002, Some(P1), (0x1002, 0), (0x1001, 1), Value::Null);
    let m = fx.build();
    let q = Q::new(&m);
    let upstream = flow(&q, 0x1000, 0);
    assert_eq!(upstream.entries, vec![cpr(0x1000, 0)]);
    assert_eq!(upstream.get(cpr(0x1000, 0)), Some(0));
    assert_eq!(upstream.get(cpr(0x1001, 0)), Some(1));
    let downstream = flow(&q, 0x1002, 0);
    assert_eq!(
        downstream.entries,
        vec![cpr(0x1001, 1)],
        "the pair's CP on its side"
    );
    assert_eq!(downstream.get(cpr(0x1001, 1)), Some(0));
    assert_eq!(downstream.get(cpr(0x1002, 0)), Some(1));
    assert_eq!(
        downstream.get(cpr(0x1001, 0)),
        None,
        "the upstream side is another potential"
    );
    let from = oriented(&q);
    assert_eq!(from[&0x2001], (cpr(0x1000, 0), cpr(0x1001, 0)));
    assert_eq!(from[&0x2002], (cpr(0x1001, 1), cpr(0x1002, 0)));
}

/// Duplicated pins (doc 03 §9.3): the two `+` CPs of a black box are one pin, so they take the same distance
/// (no hop between them). Were the join a hop, CP 1 and X would tie at 2 and the cell (X first) would decide.
#[test]
fn duplicated_pins_of_a_black_box_cost_no_hop() {
    let mut fx = fixture();
    source_def(&mut fx);
    def_with(
        &mut fx,
        FN_BOX,
        SYM_BOX,
        "pole",
        json!([{"idx": 0, "designation": "+"}, {"idx": 1, "designation": "+"}]),
        json!([]),
    );
    source(&mut fx, 0x1000, 14, 6);
    place(&mut fx, 0x1001, (FN_BOX, SYM_BOX), Some("black_box"), 10, 5);
    node(&mut fx, 0x1002, P1, 0, 0);
    wire_cp(&mut fx, 0x2001, Some(P1), (0x1001, 0), (0x1000, 0), Value::Null);
    wire_cp(&mut fx, 0x2002, Some(P1), (0x1002, 0), (0x1001, 1), Value::Null);
    let m = fx.build();
    let q = Q::new(&m);
    let d = flow(&q, 0x1000, 0);
    assert_eq!(d.entries, vec![cpr(0x1000, 0)]);
    assert_eq!(d.get(cpr(0x1000, 0)), Some(0));
    assert_eq!(d.get(cpr(0x1001, 0)), Some(1));
    assert_eq!(
        d.get(cpr(0x1001, 1)),
        Some(1),
        "the duplicated pin: the same distance"
    );
    assert_eq!(d.get(cpr(0x1002, 0)), Some(2));
    let from = oriented(&q);
    assert_eq!(from[&0x2001], (cpr(0x1000, 0), cpr(0x1001, 0)));
    assert_eq!(from[&0x2002], (cpr(0x1001, 1), cpr(0x1002, 0)));
}

/// A `Bridge` connection and the terminal level rule (side 1 and side 2 of one level are shorted) are one hop
/// each. S - T1:0 (wire), T1:0 ~ T1:1 (level), T1:1 ~ T2:0 (bridge), T2:0 ~ T2:1 (level), T2:1 - X (wire).
#[test]
fn a_bridge_and_a_terminal_level_short_are_one_hop_each() {
    let mut fx = fixture();
    source_def(&mut fx);
    def_with(
        &mut fx,
        FN_TERM2,
        SYM_TERM,
        "terminal",
        json!([
            {"idx": 0, "designation": "1", "level": 1, "side": "side1", "clamp": {"clamp": "a"}},
            {"idx": 1, "designation": "1", "level": 1, "side": "side2", "clamp": {"clamp": "b"}},
        ]),
        json!([]),
    );
    let term = (FN_TERM2, SYM_TERM);
    source(&mut fx, 0x1000, 14, 6);
    place(&mut fx, 0x1001, term, None, 10, 5);
    place(&mut fx, 0x1002, term, None, 11, 5);
    node(&mut fx, 0x1003, P1, 0, 0);
    wire_cp(&mut fx, 0x2001, Some(P1), (0x1001, 0), (0x1000, 0), Value::Null);
    wire_cp(
        &mut fx,
        0x2002,
        None,
        (0x1001, 1),
        (0x1002, 0),
        json!({"bridge": {"kind": "plug_in", "group": 1, "shaft": 1}}),
    );
    wire_cp(&mut fx, 0x2003, Some(P1), (0x1003, 0), (0x1002, 1), Value::Null);
    let m = fx.build();
    let q = Q::new(&m);
    let d = flow(&q, 0x1000, 0);
    assert_eq!(d.entries, vec![cpr(0x1000, 0)]);
    let got: Vec<Option<u32>> = [
        (0x1000, 0),
        (0x1001, 0),
        (0x1001, 1),
        (0x1002, 0),
        (0x1002, 1),
        (0x1003, 0),
    ]
    .into_iter()
    .map(|(f, i)| d.get(cpr(f, i)))
    .collect();
    assert_eq!(got, [0, 1, 2, 3, 4, 5].map(Some));
    let from = oriented(&q);
    assert_eq!(from[&0x2001], (cpr(0x1000, 0), cpr(0x1001, 0)));
    assert_eq!(from[&0x2003], (cpr(0x1002, 1), cpr(0x1003, 0)));
}

/// A rail bond joins the PE CPs of the rail-bonded terminals of one location into one potential, but it is not
/// a hop: T2's PE CP and the X wired to it have no distance, so the wire between them falls to the cell
/// (X first). Were the bond a hop, T2:PE would be 2 and X 3, and T2 would start the wire.
#[test]
fn a_rail_bond_is_not_a_hop() {
    const STRIP: u128 = 0x4000;
    const LOC: u128 = 0x4100;
    let mut fx = fixture();
    source_def(&mut fx);
    def_with(
        &mut fx,
        FN_RAIL,
        SYM_RAIL,
        "pole",
        json!([{"idx": 0, "designation": "1"}, {"idx": 1, "designation": "PE", "clamp": "rail_foot"}]),
        json!([]),
    );
    fx.device(STRIP, "X", Some(1)).with("strip", json!({}));
    fx.node(LOC, "location", "A", None);
    for (dev, f, column) in [(0x4001, 0x1001, 10), (0x4002, 0x1002, 11)] {
        fx.device(dev, "X", None).with(
            "terminal",
            json!({"strip": uid(STRIP), "seq": dev as u32, "designation": dev.to_string(), "rail_bonded": true}),
        );
        fx.with("structure", json!({"location": uid(LOC)}));
        let p = at(column, 5);
        fx.function(f, Some(dev), FN_RAIL, true);
        fx.rep(f + REP, P1, SYM_RAIL, &[f], p.x.0, p.y.0);
    }
    source(&mut fx, 0x1000, 14, 6);
    node(&mut fx, 0x1003, P1, 0, 0);
    wire_cp(&mut fx, 0x2001, Some(P1), (0x1001, 1), (0x1000, 0), Value::Null);
    wire_cp(&mut fx, 0x2002, Some(P1), (0x1003, 0), (0x1002, 1), Value::Null);
    let m = fx.build();
    let q = Q::new(&m);
    let d = flow(&q, 0x1000, 0);
    let partition = q.get::<PotentialPartition>(());
    let of = |f: u128, i: u16| partition.potential_at(cpr(f, i).key()).map(|p| p.id);
    assert_eq!(of(0x1001, 1), of(0x1002, 1), "the rail bond joins the PE CPs");
    assert_eq!(of(0x1002, 1), of(0x1003, 0));
    assert_eq!(d.entries, vec![cpr(0x1000, 0)]);
    assert_eq!(d.get(cpr(0x1000, 0)), Some(0));
    assert_eq!(d.get(cpr(0x1001, 1)), Some(1));
    assert_eq!(
        d.get(cpr(0x1002, 1)),
        None,
        "reachable only through the rail bond"
    );
    assert_eq!(d.get(cpr(0x1003, 0)), None);
    let from = oriented(&q);
    assert_eq!(from[&0x2001], (cpr(0x1000, 0), cpr(0x1001, 1)));
    assert_eq!(from[&0x2002], (cpr(0x1003, 0), cpr(0x1002, 1)));
}

/// Rule 2 needs two reached ends with different distances. A potential without a source has no entry and no
/// distances; two ends at the same distance tie. Both fall to the anchor cell. The tie: S feeds Y:0 and Z:1,
/// each function shorts its two CPs, and the wire joins Y:1 and Z:0, both at distance 2.
#[test]
fn unreached_and_tied_ends_fall_to_the_anchor_cell() {
    let mut fx = fixture();
    source_def(&mut fx);
    let shorted = (FN_SHORT, SYM_SHORT);
    def_with(
        &mut fx,
        FN_SHORT,
        SYM_SHORT,
        "pole",
        json!([{"idx": 0, "designation": "1"}, {"idx": 1, "designation": "2"}]),
        json!([{"a": 0, "b": 1, "kind": "short"}]),
    );
    // No entry: Y (row B) comes before X (row E) although the wire is written from X.
    node(&mut fx, 0x1101, P1, 7, 4);
    node(&mut fx, 0x1102, P1, 1, 1);
    wire(&mut fx, 0x2101, Some(P1), 0x1101, 0x1102);
    // The tie: Z (row D) is before Y (row E) although the wire is written from Y.
    source(&mut fx, 0x1000, 14, 6);
    place(&mut fx, 0x1001, shorted, None, 9, 4);
    place(&mut fx, 0x1002, shorted, None, 3, 3);
    wire_cp(&mut fx, 0x2001, Some(P1), (0x1001, 0), (0x1000, 0), Value::Null);
    wire_cp(&mut fx, 0x2002, Some(P1), (0x1002, 1), (0x1000, 0), Value::Null);
    wire_cp(&mut fx, 0x2003, Some(P1), (0x1001, 1), (0x1002, 0), Value::Null);
    let m = fx.build();
    let q = Q::new(&m);
    let none = flow(&q, 0x1101, 0);
    assert!(none.entries.is_empty() && none.distance.is_empty(), "{none:?}");
    let tied = flow(&q, 0x1000, 0);
    assert_eq!(tied.get(cpr(0x1001, 0)), Some(1));
    assert_eq!(tied.get(cpr(0x1002, 1)), Some(1));
    assert_eq!(tied.get(cpr(0x1001, 1)), Some(2));
    assert_eq!(tied.get(cpr(0x1002, 0)), Some(2));
    let from = oriented(&q);
    assert_eq!(from[&0x2101], (cpr(0x1102, 0), cpr(0x1101, 0)));
    assert_eq!(from[&0x2003], (cpr(0x1002, 0), cpr(0x1001, 1)));
    // The wires from the source are still decided by the distance (S is the last cell).
    assert_eq!(from[&0x2001], (cpr(0x1000, 0), cpr(0x1001, 0)));
    assert_eq!(from[&0x2002], (cpr(0x1000, 0), cpr(0x1002, 1)));
}

/// A bond wire joins two potentials, so rule 2 does not compare its ends even when both have distances: A is
/// at distance 1 in its potential and B at distance 2 in the other, yet B (the first cell) starts the wire.
#[test]
fn a_bond_wire_falls_to_the_anchor_cell() {
    let mut fx = fixture();
    source_def(&mut fx);
    // Potential 1: S1 - A. Potential 2: S2 - C - B.
    source(&mut fx, 0x1000, 14, 6);
    source(&mut fx, 0x1010, 15, 7);
    node(&mut fx, 0x1001, P1, 10, 5);
    node(&mut fx, 0x1011, P1, 12, 6);
    node(&mut fx, 0x1012, P1, 0, 0);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1000);
    wire(&mut fx, 0x2002, Some(P1), 0x1011, 0x1010);
    wire(&mut fx, 0x2003, Some(P1), 0x1012, 0x1011);
    // The bond wire, written from A to B.
    wire(&mut fx, 0x2004, Some(P1), 0x1001, 0x1012);
    fx.push(json!({
        "$k": "bond", "id": uid(0x4001), "a": {"cp": [uid(0x1001), 0]}, "b": {"cp": [uid(0x1012), 0]},
        "kind": "pelv_0v_pe", "via": uid(0x2004),
    }));
    let m = fx.build();
    let q = Q::new(&m);
    let partition = q.get::<PotentialPartition>(());
    assert_eq!(partition.potential_count(), 2);
    let (a, b) = (flow(&q, 0x1001, 0), flow(&q, 0x1012, 0));
    assert_eq!(a.get(cpr(0x1001, 0)), Some(1));
    assert_eq!(b.get(cpr(0x1012, 0)), Some(2));
    let wires: Vec<_> = partition
        .potentials()
        .flat_map(|p| q.get::<PhysicalWiresOf>(p.id).wires.clone())
        .filter(|w| w.id == id(0x2004))
        .collect();
    assert!(!wires.is_empty());
    assert!(wires.iter().all(|w| w.potentials.len() == 2), "{wires:?}");
    let from = oriented(&q);
    assert_eq!(from[&0x2004], (cpr(0x1012, 0), cpr(0x1001, 0)));
    // The wires inside a potential are still decided by the distance.
    assert_eq!(from[&0x2001], (cpr(0x1000, 0), cpr(0x1001, 0)));
    assert_eq!(from[&0x2002], (cpr(0x1010, 0), cpr(0x1011, 0)));
    assert_eq!(from[&0x2003], (cpr(0x1011, 0), cpr(0x1012, 0)));
}

/// In step 3, ends in one cell are told apart by their printed CP labels (natural order), not by the minted
/// function IDs: the wire between K1 and K2 starts at K1 whichever of the two functions has the smaller ID.
#[test]
fn the_orientation_tie_is_decided_by_the_cp_label_and_not_by_the_ids() {
    let from_of = |counter_of_low_id: u32| {
        let mut fx = fixture();
        node_tagged(&mut fx, 0x1001, P1, 4, 1, counter_of_low_id);
        node_tagged(&mut fx, 0x1002, P1, 4, 1, 3 - counter_of_low_id);
        wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1002);
        let m = fx.build();
        let q = Q::new(&m);
        oriented(&q)[&0x2001].0
    };
    assert_eq!(
        from_of(1),
        cpr(0x1001, 0),
        "the lower function ID has the lower label"
    );
    assert_eq!(
        from_of(2),
        cpr(0x1002, 0),
        "the lower function ID has the higher label"
    );
}

/// The cell of a function drawn twice on the page is its smallest cell, not the cell of the representation
/// with the smallest ID: F (rows 1 and 5) starts the wire to G (row 3) whichever representation was minted first.
#[test]
fn the_cell_of_a_function_drawn_twice_is_its_smallest_not_its_first_minted() {
    let from_of = |upper_rep: u128, lower_rep: u128| {
        let mut fx = fixture();
        fx.device(0x1001 + 0x20_000, "K", Some(1));
        fx.function(0x1001, Some(0x1001 + 0x20_000), FN_PLAIN, true);
        for (rep, row) in [(upper_rep, 1), (lower_rep, 5)] {
            let p = at(2, row);
            fx.rep(rep, P1, SYM_PLAIN, &[0x1001], p.x.0, p.y.0);
        }
        node(&mut fx, 0x1002, P1, 2, 3);
        wire(&mut fx, 0x2001, Some(P1), 0x1002, 0x1001);
        let m = fx.build();
        let q = Q::new(&m);
        oriented(&q)[&0x2001].0
    };
    assert_eq!(
        from_of(0x30_001, 0x30_002),
        cpr(0x1001, 0),
        "the upper cell has the smaller rep ID"
    );
    assert_eq!(
        from_of(0x30_002, 0x30_001),
        cpr(0x1001, 0),
        "the upper cell has the larger rep ID"
    );
}

/// `cp_label` of a terminal: a FnDef that repeats a clamp letter on one level (a third-party
/// FnDef; the starter `ew.fn.terminal` names side 2 `b`) prints `#n` in CP index order, a FnDef with
/// distinct letters prints the letters alone.
#[test]
fn a_repeated_clamp_letter_takes_a_suffix_and_distinct_letters_do_not() {
    const FN_TERM_AA: u128 = 0x50a;
    let mut fx = fixture();
    fx.lib_item(
        "fndef",
        FN_TERM_AA,
        json!({
            "meta": {}, "category": ["Misc", "Misc", "Terminal"], "contact_kind": "terminal",
            "cps": [
                {"idx": 0, "designation": "1", "level": 1, "side": "side1", "clamp": {"clamp": "a"}},
                {"idx": 1, "designation": "1", "level": 1, "side": "side2", "clamp": {"clamp": "a"}},
            ],
        }),
    );
    fx.device(0x4000, "X", Some(1)).with("strip", json!({}));
    fx.function(0x4001, Some(0x4000), FN_STRIP, true);
    for (n, seq, def) in [(0x4010, 1, FN_TERM), (0x4020, 2, FN_TERM_AA)] {
        fx.device(n, "X", None).with(
            "terminal",
            json!({"strip": uid(0x4000), "seq": seq, "designation": seq.to_string()}),
        );
        fx.function(n + 1, Some(n), def, true);
    }
    let m = fx.build();
    let q = Q::new(&m);
    let labels: Vec<String> = [(0x4011, 0), (0x4011, 1), (0x4021, 0), (0x4021, 1)]
        .into_iter()
        .map(|(f, idx)| cp_label(&q, cpr(f, idx)))
        .collect();
    // The strip's printed tag (`-?X1` without a location) is not the subject; the part after it is.
    let tails: Vec<&str> = labels
        .iter()
        .map(|l| l.split_once(':').map_or(l.as_str(), |(_, t)| t))
        .collect();
    assert_eq!(tails, ["1/a", "1/b", "2/a#1", "2/a#2"], "{labels:?}");
}

/// `CpRef::label_parts`: a device CP's tag, designation and, for a designation the function shares,
/// its 1-based position in index order (the label's `#n`) with no words; a terminal's clamp has none.
#[test]
fn label_parts_split_a_shared_designation_and_skip_a_terminal() {
    const FN_PSU: u128 = 0x50b;
    let mut fx = fixture();
    fx.lib_item(
        "fndef",
        FN_PSU,
        json!({
            "meta": {}, "category": ["Misc", "Misc", "Supply"], "contact_kind": "none",
            "cps": [
                {"idx": 0, "designation": "L+"},
                {"idx": 1, "designation": "−"},
                {"idx": 2, "designation": "−"},
            ],
        }),
    );
    fx.device(0x5000, "A", Some(4));
    fx.function(0x5001, Some(0x5000), FN_PSU, true);
    fx.device(0x4000, "X", Some(1)).with("strip", json!({}));
    fx.function(0x4001, Some(0x4000), FN_STRIP, true);
    fx.device(0x4010, "X", None).with(
        "terminal",
        json!({"strip": uid(0x4000), "seq": 1, "designation": "1"}),
    );
    fx.function(0x4011, Some(0x4010), FN_TERM, true);
    let m = fx.build();
    let q = Q::new(&m);
    let parts = |f, idx| cpr(f, idx).label_parts(&q).map(|(_, pin, n)| (pin, n));
    assert_eq!(parts(0x5001, 0), Some(("L+".to_owned(), None)));
    assert_eq!(parts(0x5001, 1), Some(("−".to_owned(), Some(1))));
    assert_eq!(parts(0x5001, 2), Some(("−".to_owned(), Some(2))));
    let (tag, _, _) = cpr(0x5001, 2).label_parts(&q).expect("a device CP");
    assert!(cp_label(&q, cpr(0x5001, 2)).starts_with(&format!("{tag}:")));
    assert_eq!(cpr(0x4011, 0).label_parts(&q), None, "a terminal keeps its label");
}

/// What the carrier of `wire` stores.
fn stored(m: &Model, wire: u128) -> ew_schema::NumberSpec {
    Q::new(m)
        .connections()
        .get(id(wire))
        .expect("a wire")
        .number
        .clone()
}

/// A number of one's own prints as written; on open it holds its place among the numbers an earlier version printed
/// and stores nothing more.
#[test]
fn a_frozen_number_prints_and_keeps_its_place_on_open() {
    let mut fx = fixture();
    for i in 0..3 {
        node(&mut fx, 0x1001 + i, P1, 1 + i as i64, 0);
        node(&mut fx, 0x1011 + i, P1, 16, 7);
        wire(&mut fx, 0x2001 + i, Some(P1), 0x1001 + i, 0x1011 + i);
    }
    fx.record(0x2002)["number"] = json!({"frozen": "6A03"});
    let m = fx.build();
    let rows = order(&m);
    let labels: Vec<Option<String>> = rows.iter().map(|r| r.1.clone()).collect();
    let want = ["101.1", "6A03", "101.3"].map(|s| Some(s.to_owned()));
    assert_eq!(
        labels, want,
        "the frozen number prints, the next wire keeps 101.3"
    );
    let opened = open(&m);
    assert_eq!(
        stored(&opened, 0x2002),
        ew_schema::NumberSpec::Frozen("6A03".parse().unwrap())
    );
    assert_eq!(
        stored(&opened, 0x2003),
        ew_schema::NumberSpec::Assigned(ew_schema::AssignedNumber::new(3))
    );
}

/// A stored counter prints after its page's folio label, whatever the drawing order says; the order of the wires is
/// the stored numbers in natural order (`101.9` before `101.10`), a number of one's own among them as written.
#[test]
fn a_stored_counter_prints_after_the_folio_and_orders_the_wires() {
    let mut fx = fixture();
    for i in 0..3 {
        node(&mut fx, 0x1001 + i, P1, 1 + i as i64, 0);
        node(&mut fx, 0x1011 + i, P1, 16, 7);
        wire(&mut fx, 0x2001 + i, Some(P1), 0x1001 + i, 0x1011 + i);
    }
    fx.record(0x2001)["number"] = json!({"assigned": {"counter": 10}});
    fx.record(0x2002)["number"] = json!({"assigned": {"counter": 9}});
    fx.record(0x2003)["number"] = json!({"frozen": "101.20"});
    let m = fx.build();
    let q = Q::new(&m);
    let numbers = q.get::<WireNumbers>(());
    let printed: Vec<(u128, String)> = numbers
        .wires
        .iter()
        .map(|w| {
            (
                w.wire.as_uuid().as_u128(),
                w.number.as_ref().unwrap().label.clone(),
            )
        })
        .collect();
    assert_eq!(
        printed,
        [(0x2002, "101.9"), (0x2001, "101.10"), (0x2003, "101.20")].map(|(w, l)| (w, l.to_owned()))
    );
    assert!(numbers.number(id(0x2003)).unwrap().frozen);
    assert_eq!(numbers.number(id(0x2001)).unwrap().counter, Some(10));
    assert!(numbers_on_open(&q).is_empty(), "every wire holds its number");
}

/// On a page whose wires hold counters, the step on open gives only a wire without one a number: the next free one,
/// above every counter in use there, a number of one's own in the page's form included. Opening twice gives the same.
#[test]
fn a_page_that_holds_counters_numbers_only_its_new_wires() {
    let mut fx = fixture();
    for i in 0..3 {
        node(&mut fx, 0x1001 + i, P1, 1 + i as i64, 0);
        node(&mut fx, 0x1011 + i, P1, 16, 7);
        wire(&mut fx, 0x2001 + i, Some(P1), 0x1001 + i, 0x1011 + i);
    }
    fx.record(0x2002)["number"] = json!({"assigned": {"counter": 4}});
    fx.record(0x2003)["number"] = json!({"frozen": "101.7"});
    let m = fx.build();
    let q = Q::new(&m);
    assert_eq!(numbers_on_open(&q), [(id(0x2001), 8)]);
    let opened = open(&m);
    assert!(
        numbers_on_open(&Q::new(&opened)).is_empty(),
        "a second open numbers nothing"
    );
}

#[test]
fn per_potential_every_wire_of_a_potential_prints_its_code() {
    let mut fx = fixture();
    fx.project_set(
        "settings",
        json!({"drawing": {"wire_numbering": "per_potential"}}),
    );
    // A source and two loads wired from it, one potential named by its definition.
    node(&mut fx, 0x1001, P1, 1, 0);
    node(&mut fx, 0x1011, P1, 5, 7);
    node(&mut fx, 0x1012, P1, 6, 7);
    wire(&mut fx, 0x2001, Some(P1), 0x1001, 0x1011);
    wire(&mut fx, 0x2002, Some(P1), 0x1001, 0x1012);
    fx.push(json!({"$k": "potential_def", "id": uid(0x5001), "at": {"cp": [uid(0x1001), 0]}, "name": "D02"}));
    // A protective earth, named PE and typed so: no code.
    node(&mut fx, 0x1002, P1, 2, 0);
    node(&mut fx, 0x1013, P1, 7, 7);
    wire(&mut fx, 0x2003, Some(P1), 0x1002, 0x1013);
    fx.push(json!({
        "$k": "potential_def", "id": uid(0x5002), "at": {"cp": [uid(0x1002), 0]}, "name": "PE", "ptype": "pe",
    }));
    // A potential known only by its fallback `<tag>:<cp>`: no code.
    node(&mut fx, 0x1003, P1, 3, 0);
    node(&mut fx, 0x1014, P1, 8, 7);
    wire(&mut fx, 0x2004, Some(P1), 0x1003, 0x1014);
    // A frozen number still prints in place of the code.
    node(&mut fx, 0x1004, P1, 4, 0);
    node(&mut fx, 0x1015, P1, 9, 7);
    wire(&mut fx, 0x2005, Some(P1), 0x1004, 0x1015);
    fx.record(0x2005)["number"] = json!({"frozen": "X9"});
    let m = fx.build();
    let rows = order(&m);
    assert_eq!(label(&rows, 0x2001).as_deref(), Some("D02"));
    assert_eq!(
        label(&rows, 0x2002).as_deref(),
        Some("D02"),
        "one code per potential"
    );
    assert_eq!(label(&rows, 0x2003), None, "a protective earth is not coded");
    assert_eq!(label(&rows, 0x2004), None, "a fallback name is no code");
    assert_eq!(label(&rows, 0x2005).as_deref(), Some("X9"));
}

/// `PageWireNumbers` prints each lead wire number once per maximal connected run on the longest
/// segment of that run, rather than repeating it on every collinear/adjacent segment.
#[test]
fn page_wire_numbers_prints_once_per_maximal_connected_run() {
    let mut fx = fixture();
    // Source A -> J (short, 20 mm) -> B (long, 80 mm) and J -> C (branch, 40 mm), bevel junction.
    node(&mut fx, 0x1001, P1, 1, 0);
    node(&mut fx, 0x1011, P1, 5, 0);
    node(&mut fx, 0x1012, P1, 5, 4);
    fx.push(json!({
        "$k": "junction", "id": uid(0x3001), "page": uid(P1), "at": [20_000_000, 0],
        "style": {"bevel": {}}, "sequence": [uid(0x2001), uid(0x2002), uid(0x2003)]
    }));
    // Arm 0 (feed): A -> J, 20 mm
    fx.push(json!({
        "$k": "connection", "id": uid(0x2001), "page": uid(P1),
        "a": {"cp": [uid(0x1001), 0]}, "b": {"junction": uid(0x3001)},
        "route": [[0, 0], [20_000_000, 0]], "kind": "wire"
    }));
    // Arm 1: J -> B, 80 mm (longest segment carrying lead wire 101.1)
    fx.push(json!({
        "$k": "connection", "id": uid(0x2002), "page": uid(P1),
        "a": {"junction": uid(0x3001)}, "b": {"cp": [uid(0x1011), 0]},
        "route": [[20_000_000, 0], [100_000_000, 0]], "kind": "wire"
    }));
    // Arm 2: J -> C, 40 mm (carries second wire 101.2)
    fx.push(json!({
        "$k": "connection", "id": uid(0x2003), "page": uid(P1),
        "a": {"junction": uid(0x3001)}, "b": {"cp": [uid(0x1012), 0]},
        "route": [[20_000_000, 0], [20_000_000, 40_000_000]], "kind": "wire"
    }));
    let m = open(&fx.build());
    let q = Q::new(&m);
    let page_nums = q.get::<ew_derive::PageWireNumbers>(id(P1));
    // Arm 0 and Arm 1 share lead wire 101.1 across J: printed ONCE on the longer segment (0x2002), NOT on 0x2001.
    assert_eq!(page_nums.get(&id(0x2001)), None, "short feed arm suppressed");
    assert_eq!(
        page_nums.get(&id(0x2002)).map(String::as_str),
        Some("101.1"),
        "longest segment of lead run prints 101.1"
    );
    assert_eq!(
        page_nums.get(&id(0x2003)).map(String::as_str),
        Some("101.2"),
        "branch carries its own lead wire 101.2"
    );
}

/// A plain device `n` with one CP, drawn on `page` with its CP at `(x, y)` (nm).
fn node_at(fx: &mut Fx, n: u128, page: u128, (x, y): (i64, i64)) {
    fx.device(n + 0x20_000, "K", Some(n as u32));
    fx.function(n, Some(n + 0x20_000), FN_PLAIN, true);
    fx.rep(n + REP, page, SYM_PLAIN, &[n], x, y);
}

/// A supply's wire to four coils drawn as one line with three bevel taps, as the placer leaves a feed to a row of
/// relays: the feed from G rises to the line, the line runs on to K1, and K2, K3 and K4 each drop from a tap. The
/// wires are G–K1, K1–K4, K4–K3 and K3–K2. K3–K2 runs through K2's drop (alone), along the line between the first two
/// taps and through K3's drop; K4–K3 runs alone nowhere. Each wire's number prints once on the page, on a stretch that
/// wire runs through: K3–K2 on K2's drop, not on K3's as well, and K4–K3 on K3's drop, the drop it runs through that
/// prints nothing else.
#[test]
fn every_wire_of_a_tapped_line_prints_once_on_a_stretch_it_runs_through() {
    let mut fx = fixture();
    let y = 34_395_833;
    let (j1, j2, j3) = (58_208_333, 63_500_000, 66_145_833);
    node_at(&mut fx, 0x1001, P1, (23_812_500, 63_500_000));
    for (n, x) in [
        (0x1011, 111_125_000),
        (0x1012, 148_166_667),
        (0x1013, 182_562_500),
        (0x1014, 219_604_167),
    ] {
        node_at(&mut fx, n, P1, (x, 55_562_500));
    }
    for (n, x, sequence) in [
        (0x3001, j1, [0x2001, 0x2002, 0x2005]),
        (0x3002, j2, [0x2002, 0x2003, 0x2006]),
        (0x3003, j3, [0x2003, 0x2004, 0x2007]),
    ] {
        fx.push(json!({
            "$k": "junction", "id": uid(n), "page": uid(P1), "at": [x, y], "style": {"bevel": {}},
            "sequence": sequence.map(uid),
        }));
    }
    let cp = |f: u128| json!({"cp": [uid(f), 0]});
    let junction = |n: u128| json!({"junction": uid(n)});
    for (n, a, b, route) in [
        (
            0x2001,
            cp(0x1001),
            junction(0x3001),
            json!([
                [23_812_500, 63_500_000],
                [23_812_500, 68_791_667],
                [55_562_500, 68_791_667],
                [55_562_500, y],
                [j1, y]
            ]),
        ),
        (
            0x2002,
            junction(0x3001),
            junction(0x3002),
            json!([[j1, y], [j2, y]]),
        ),
        (
            0x2003,
            junction(0x3002),
            junction(0x3003),
            json!([[j2, y], [j3, y]]),
        ),
        (
            0x2004,
            junction(0x3003),
            cp(0x1011),
            json!([[j3, y], [111_125_000, y], [111_125_000, 55_562_500]]),
        ),
        (
            0x2005,
            cp(0x1012),
            junction(0x3001),
            json!([
                [148_166_667, 55_562_500],
                [148_166_667, 50_270_833],
                [j1, 50_270_833],
                [j1, y]
            ]),
        ),
        (
            0x2006,
            cp(0x1013),
            junction(0x3002),
            json!([
                [182_562_500, 55_562_500],
                [182_562_500, 44_979_167],
                [j2, 44_979_167],
                [j2, y]
            ]),
        ),
        (
            0x2007,
            cp(0x1014),
            junction(0x3003),
            json!([
                [219_604_167, 55_562_500],
                [219_604_167, 42_333_333],
                [j3, 42_333_333],
                [j3, y]
            ]),
        ),
    ] {
        fx.push(json!({
            "$k": "connection", "id": uid(n), "page": uid(P1), "a": a, "b": b, "route": route, "kind": "wire",
        }));
    }
    let m = open(&fx.build());
    let q = Q::new(&m);
    let numbers = q.get::<WireNumbers>(());
    let label = |w| {
        numbers
            .number(w)
            .map(|n| n.label.clone())
            .expect("a numbered wire")
    };
    let printed = q.get::<ew_derive::PageWireNumbers>(id(P1));
    let through: BTreeMap<u128, Vec<String>> = (0x2001..=0x2007)
        .map(|c| {
            (
                c,
                q.get::<ConnWireProps>(id(c))
                    .iter()
                    .map(|(w, _)| label(*w))
                    .collect(),
            )
        })
        .collect();
    let wires: std::collections::BTreeSet<&String> = through.values().flatten().collect();
    assert_eq!(wires.len(), 4, "the four wires of the chain: {through:?}");
    let mut seen: Vec<String> = Vec::new();
    for (c, runs) in &through {
        for number in printed.get(&id(*c)).into_iter().flat_map(|t| t.split(", ")) {
            assert!(
                runs.iter().any(|r| r == number),
                "{number} printed on {c:#x}, which carries {runs:?}"
            );
            seen.push(number.to_owned());
        }
    }
    seen.sort();
    let mut all: Vec<String> = wires.into_iter().cloned().collect();
    all.sort();
    assert_eq!(seen, all, "each wire once: {printed:?} over {through:?}");
    // K2's drop carries one wire alone, and prints it; K3's drop carries that wire and K4–K3, which has no stretch
    // of its own and prints there, the one drop without a number yet.
    assert_eq!(
        printed.get(&id(0x2005)),
        Some(&through[&0x2005][0]),
        "{printed:?}"
    );
    let k4_k3 = through[&0x2006]
        .iter()
        .find(|w| **w != through[&0x2005][0])
        .expect("two wires");
    assert_eq!(
        printed.get(&id(0x2006)),
        Some(k4_k3),
        "{printed:?} over {through:?}"
    );
}
