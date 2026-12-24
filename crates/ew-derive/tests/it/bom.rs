// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bill of materials: part lines, aggregation, row order and assembly mode.
//!
//! Devices are placed at one common point, so rows of one page are told apart by part number only (the
//! anchor-cell tie-break is covered where cells exist).

use crate::common;

use common::{Fx, LIBRARY, id, uid};
use ew_derive::{BomMode, BomRow, BomRows, DevicePartLines, LineSource, PageRef, Q};
use ew_ids::Id;
use ew_schema::OrderUnit;
use ew_units::Dec3;
use serde_json::{Value, json};

const PAGE3: u128 = 0x3;
const PAGE101: u128 = 0x101;
const PAGE103: u128 = 0x103;
const PAGE201: u128 = 0x201;
const PAGE202: u128 = 0x202;
const FNDEF: u128 = 0x500;
const SYM: u128 = 0x510;

// Parts (copy IDs).
const P_PROFIBUS_PLUG: u128 = 0x601; // 532216
const P_MCB_A: u128 = 0x602; // A9P52610
const P_MCB_B: u128 = 0x603; // 5SY4204-7
const P_UK5N: u128 = 0x604; // UK 5 N
const P_USLKG5: u128 = 0x605; // USLKG 5
const P_PT25: u128 = 0x606; // PT 2.5-TWIN
const P_END_BRACKET: u128 = 0x607;
const P_LINK_BLOCK: u128 = 0x608; // 550208
const P_ENCLOSURE: u128 = 0x609;
const P_PLATE: u128 = 0x60a;
const P_RAIL: u128 = 0x60b;
const P_DUCT: u128 = 0x60c;
const P_SPARE: u128 = 0x60d;
const P_BUS_NODE: u128 = 0x60e; // 195740
const P_CONF_CPX: u128 = 0x60f;
const P_CONF_MPA: u128 = 0x610;
const P_MODULE: u128 = 0x611; // 533361
const P_VALVE: u128 = 0x612; // 571334

fn part(fx: &mut Fx, n: u128, number: &str, kind: &str, unit: &str, description: &str) {
    fx.lib_item(
        "part",
        n,
        json!({
            "meta": {},
            "kind": kind,
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "part_number": number,
            "description": description,
            "unit": unit,
        }),
    );
}

/// Pages, one function definition with a symbol, and every part.
fn base() -> Fx {
    let mut fx = Fx::new();
    for (n, folio) in [
        (PAGE3, 3),
        (PAGE101, 101),
        (PAGE103, 103),
        (PAGE201, 201),
        (PAGE202, 202),
    ] {
        fx.page(n, folio, None, "multi_line", &[], "Page");
    }
    fx.fndef(
        FNDEF,
        ["ProtectionOvercurrent", "MCB", "1P"],
        &[(0, "1"), (1, "2")],
    );
    fx.symbol(
        SYM,
        FNDEF,
        json!("origin"),
        &[(0, 0, 0, 0), (1, 1, 0, 16_000_000)],
    );
    let parts = [
        (P_PROFIBUS_PLUG, "532216", "device", "piece", "PROFIBUS DP plug"),
        (
            P_MCB_A,
            "A9P52610",
            "device",
            "piece",
            "Miniature circuit breaker 1P+N, C, 10 A",
        ),
        (
            P_MCB_B,
            "5SY4204-7",
            "device",
            "piece",
            "Miniature circuit breaker 1P+N, C, 4 A",
        ),
        (P_UK5N, "UK 5 N", "terminal", "piece", "Feed-through terminal"),
        (P_USLKG5, "USLKG 5", "terminal", "piece", "PE terminal"),
        (
            P_PT25,
            "PT 2.5-TWIN",
            "terminal",
            "piece",
            "Feed-through terminal, 3 connections",
        ),
        (P_END_BRACKET, "C-EB", "end_bracket", "piece", "End bracket"),
        (
            P_LINK_BLOCK,
            "550208",
            "device",
            "piece",
            "Interlinking block with supply",
        ),
        (
            P_ENCLOSURE,
            "NSYPLA1074G",
            "enclosure",
            "piece",
            "Enclosure, polyester",
        ),
        (P_PLATE, "NSYPMM107", "mounting_plate", "piece", "Mounting plate"),
        (P_RAIL, "A-RAIL", "rail", "m", "DIN rail TS 35"),
        (P_DUCT, "B-DUCT", "duct", "m", "Wiring duct 40x60"),
        (P_SPARE, "D-SPARE", "device", "piece", "Spare"),
        (P_BUS_NODE, "195740", "device", "piece", "CPX-FB13 bus node"),
        (
            P_CONF_CPX,
            "51E-F13GCQP-D+H2GG",
            "configured",
            "set",
            "CPX terminal",
        ),
        (P_CONF_MPA, "32P-VGL-R", "configured", "set", "MPA valve terminal"),
        (P_MODULE, "533361", "device", "piece", "Electronic module"),
        (
            P_VALVE,
            "571334",
            "device",
            "piece",
            "5/2 monostable solenoid valve",
        ),
    ];
    for (n, number, kind, unit, d) in parts {
        part(&mut fx, n, number, kind, unit, d);
    }
    fx
}

fn part_uses(parts: &[(u128, &str)]) -> Value {
    Value::Array(
        parts
            .iter()
            .map(|(p, qty)| json!({"part": {"copy": uid(*p)}, "qty": qty}))
            .collect(),
    )
}

/// Places device `n` (function `n + 1`, representation `n + 2`) on `page`, all at one point.
fn place(fx: &mut Fx, n: u128, page: u128) {
    fx.function(n + 1, Some(n), FNDEF, true)
        .rep(n + 2, page, SYM, &[n + 1], 40_000_000, 40_000_000);
}

/// A device with a frozen tag and part uses, placed on `page` when given.
fn dev(fx: &mut Fx, n: u128, tag: &str, hidden: bool, parts: &[(u128, &str)], page: Option<u128>) {
    let mut frozen = json!({"text": tag});
    if hidden {
        frozen["sign"] = json!("hidden");
    }
    fx.push(json!({
        "$k": "device", "id": uid(n), "tag": {"letter": "F", "frozen": frozen},
        "parts": part_uses(parts),
    }));
    if let Some(page) = page {
        place(fx, n, page);
    }
}

/// A strip device with a frozen tag.
fn strip(fx: &mut Fx, n: u128, tag: &str, hidden: bool, accessories: &[u128]) {
    let mut frozen = json!({"text": tag});
    if hidden {
        frozen["sign"] = json!("hidden");
    }
    let acc: Vec<Value> = accessories
        .iter()
        .zip(1u32..)
        .map(|(p, seq)| json!({"after_seq": seq, "kind": "end_clamp", "part": {"copy": uid(*p)}}))
        .collect();
    fx.push(json!({
        "$k": "device", "id": uid(n), "tag": {"letter": "X", "frozen": frozen},
        "strip": {"accessories": acc},
    }));
}

/// A terminal of `strip_dev` with one part, placed on `page`.
fn terminal(fx: &mut Fx, n: u128, strip_dev: u128, seq: u32, designation: &str, part: u128, page: u128) {
    fx.push(json!({
        "$k": "device", "id": uid(n), "tag": {"letter": "X"},
        "terminal": {"strip": uid(strip_dev), "seq": seq, "designation": designation},
        "parts": part_uses(&[(part, "1")]),
    }));
    place(fx, n, page);
}

fn rows(fx: &Fx, mode: BomMode) -> Vec<BomRow> {
    let m = fx.build();
    let q = Q::new(&m);
    q.get::<BomRows>(mode).as_ref().clone()
}

fn numbers(rows: &[BomRow]) -> Vec<&str> {
    rows.iter().map(|r| r.part_number.as_str()).collect()
}

fn row<'a>(rows: &'a [BomRow], number: &str) -> &'a BomRow {
    rows.iter()
        .find(|r| r.part_number == number)
        .unwrap_or_else(|| panic!("no row {number}"))
}

/// The parts of a small control cabinet with a valve terminal.
fn fixture() -> Fx {
    let mut fx = base();
    // Page 3: a plug.
    dev(
        &mut fx,
        0x1000,
        "3X1",
        false,
        &[(P_PROFIBUS_PLUG, "1")],
        Some(PAGE3),
    );
    // Page 101: two MCBs with different parts.
    dev(&mut fx, 0x1010, "101F1", false, &[(P_MCB_A, "1")], Some(PAGE101));
    dev(&mut fx, 0x1020, "F55", true, &[(P_MCB_B, "1")], Some(PAGE101));
    // Strip 1X1 (hidden sign), two UK 5 N terminals and a PE terminal.
    strip(&mut fx, 0x1100, "1X1", true, &[]);
    terminal(&mut fx, 0x1110, 0x1100, 1, "1", P_UK5N, PAGE101);
    terminal(&mut fx, 0x1120, 0x1100, 2, "2", P_UK5N, PAGE101);
    terminal(&mut fx, 0x1130, 0x1100, 3, "PE", P_USLKG5, PAGE101);
    // Strip -X1031 on page 103: terminals 10 and 2 (the lower ID is the higher designation), two end
    // brackets as strip accessories; the strip has no segment, so it is placed through its first terminal
    // (terminal 2 on page 103: `MainRep` of a strip without a segment).
    strip(&mut fx, 0x1200, "X1031", false, &[P_END_BRACKET, P_END_BRACKET]);
    terminal(&mut fx, 0x1210, 0x1200, 10, "10", P_PT25, PAGE103);
    terminal(&mut fx, 0x1220, 0x1200, 2, "2", P_PT25, PAGE103);
    // 550208 on -201U1 and -202U1.
    dev(
        &mut fx,
        0x2000,
        "201U1",
        false,
        &[(P_LINK_BLOCK, "1")],
        Some(PAGE201),
    );
    dev(
        &mut fx,
        0x2100,
        "202U1",
        false,
        &[(P_LINK_BLOCK, "1")],
        Some(PAGE202),
    );
    // A placed device without parts.
    dev(&mut fx, 0x1300, "F99", false, &[], Some(PAGE101));
    // A device that is not fitted.
    dev(&mut fx, 0x1310, "F98", false, &[(P_SPARE, "1")], Some(PAGE101));
    fx.record(0x1310)["state"] = json!("not_fitted");
    // Unplaced: enclosure, plate, rail (two devices, metres), duct.
    dev(
        &mut fx,
        0x3000,
        "UC1",
        false,
        &[(P_DUCT, "2"), (P_RAIL, "1.5"), (P_PLATE, "1"), (P_ENCLOSURE, "1")],
        None,
    );
    dev(&mut fx, 0x3010, "UC2", false, &[(P_RAIL, "2.25")], None);
    fx
}

#[test]
fn component_rows_are_ordered_and_numbered() {
    let out = rows(&fixture(), BomMode::Component);
    assert_eq!(
        numbers(&out),
        [
            "532216",      // page 3
            "5SY4204-7",   // page 101, part number order
            "A9P52610",    //
            "UK 5 N",      //
            "USLKG 5",     //
            "PT 2.5-TWIN", // page 103
            "550208",      // pages 201, 202
            "NSYPLA1074G", // unplaced: enclosure, plate, rail, duct, other
            "NSYPMM107",   //
            "A-RAIL",      //
            "B-DUCT",      //
            "C-EB",        // a layout-only accessory: with the legend rows, pages 103
        ]
    );
    let pos: Vec<u32> = out.iter().map(|r| r.pos).collect();
    assert_eq!(pos, (1..=12).collect::<Vec<u32>>());
    assert!(out.iter().all(|r| !r.configured));
    // Page 3 sorts before page 101.
    assert_eq!(out[0].pages, [PageRef::Drawn(id(PAGE3))]);
    // Unplaced rows follow the placed ones by legend rank.
    assert!(out[7..11].iter().all(|r| r.pages.is_empty()));
    // A layout-only accessory sorts with the legend rows although its strip is placed (
    // 26, 27); the strip's end brackets print the panel pages of the rails holding them: none, on no rail.
    assert!(out[11].pages.is_empty(), "{:?}", out[11].pages);
}

#[test]
fn terminals_aggregate_with_devices_in_natural_tag_order() {
    let out = rows(&fixture(), BomMode::Component);
    let uk = row(&out, "UK 5 N");
    assert_eq!(uk.qty, Dec3(2_000));
    assert_eq!(uk.devices, [id(0x1110), id(0x1120)]);
    assert_eq!(uk.pages, [PageRef::Drawn(id(PAGE101))]);
    assert_eq!(uk.unit, OrderUnit::Piece);
    assert_eq!(uk.description.as_neutral(), Some("Feed-through terminal"));

    let pe = row(&out, "USLKG 5");
    assert_eq!(pe.qty, Dec3(1_000));
    assert_eq!(pe.devices, [id(0x1130)]);

    // "2" sorts before "10" although its ID is larger.
    let pt = row(&out, "PT 2.5-TWIN");
    assert_eq!(pt.qty, Dec3(2_000));
    assert_eq!(pt.devices, [id(0x1220), id(0x1210)]);
    assert_eq!(pt.pages, [PageRef::Drawn(id(PAGE103))]);
}

/// The strip's own end clamps are its end brackets, counted as every strip's brackets are (doc 12 §3.4): two for a strip
/// on no rail, one line, whatever number of entries the strip holds.
#[test]
fn a_strips_own_end_clamps_are_its_end_brackets() {
    let m = fixture().build();
    let q = Q::new(&m);
    let lines: Vec<(Dec3, LineSource)> = q
        .get::<DevicePartLines>(id(0x1200))
        .iter()
        .map(|l| (l.qty, l.source))
        .collect();
    assert_eq!(lines, [(Dec3(2_000), LineSource::Accessory { rail_group: true })]);

    let out = rows(&fixture(), BomMode::Component);
    let eb = row(&out, "C-EB");
    assert_eq!(eb.qty, Dec3(2_000));
    assert_eq!(eb.devices, [id(0x1200)]);
    // End brackets print the panel pages of their rails: none for a strip on no rail.
    assert!(eb.pages.is_empty(), "{:?}", eb.pages);
}

#[test]
fn one_part_on_two_pages_is_one_row() {
    let out = rows(&fixture(), BomMode::Component);
    let r = row(&out, "550208");
    assert_eq!(r.qty, Dec3(2_000));
    assert_eq!(r.devices, [id(0x2000), id(0x2100)]);
    assert_eq!(
        r.pages,
        [PageRef::Drawn(id(PAGE201)), PageRef::Drawn(id(PAGE202))]
    );
}

#[test]
fn devices_without_parts_and_not_fitted_devices_have_no_rows() {
    let out = rows(&fixture(), BomMode::Component);
    assert!(out.iter().all(|r| r.part_number != "D-SPARE"));
    for r in &out {
        assert!(!r.devices.contains(&id(0x1300)));
        assert!(!r.devices.contains(&id(0x1310)));
    }
    let m = fixture().build();
    let q = Q::new(&m);
    assert!(q.get::<DevicePartLines>(id(0x1300)).is_empty());
    assert!(q.get::<DevicePartLines>(id(0x1310)).is_empty());
    assert!(q.get::<DevicePartLines>(id(0x7777)).is_empty());
}

#[test]
fn metre_quantities_add_up_in_dec3() {
    let out = rows(&fixture(), BomMode::Component);
    let rail = row(&out, "A-RAIL");
    assert_eq!(rail.qty, Dec3(3_750));
    assert_eq!(rail.unit, OrderUnit::Metre);
    assert_eq!(rail.devices, [id(0x3000), id(0x3010)]);
    assert_eq!(row(&out, "B-DUCT").qty, Dec3(2_000));
}

#[test]
fn an_overflowing_sum_saturates() {
    let mut fx = base();
    dev(
        &mut fx,
        0x1000,
        "F1",
        false,
        &[(P_MCB_A, "9223372036854775.807")],
        Some(PAGE101),
    );
    dev(&mut fx, 0x1010, "F2", false, &[(P_MCB_A, "2")], Some(PAGE101));
    let out = rows(&fx, BomMode::Component);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].qty, Dec3(i64::MAX));
}

#[test]
fn variants_are_separate_rows() {
    let mut fx = base();
    fx.push(json!({
        "$k": "device", "id": uid(0x1000), "tag": {"letter": "F", "frozen": {"text": "F1"}},
        "parts": [
            {"part": {"copy": uid(P_MCB_A), "variant": "b"}, "qty": "1"},
            {"part": {"copy": uid(P_MCB_A), "variant": "a"}, "qty": "2"},
            {"part": {"copy": uid(P_MCB_A)}, "qty": "1"},
        ],
    }));
    place(&mut fx, 0x1000, PAGE101);
    let out = rows(&fx, BomMode::Component);
    assert_eq!(out.len(), 3);
    let by_variant: Vec<(Option<&str>, Dec3)> = out
        .iter()
        .map(|r| (r.key.variant.as_ref().map(|v| v.as_str()), r.qty))
        .collect();
    // Same part number and position: the key (None before Some, then the text) breaks the tie.
    assert_eq!(
        by_variant,
        [
            (None, Dec3(1_000)),
            (Some("a"), Dec3(2_000)),
            (Some("b"), Dec3(1_000))
        ]
    );
}

#[test]
fn lines_follow_the_model_order_and_carry_the_configured_flag() {
    // A reference to a missing part copy cannot occur in a valid snapshot (EW-INV-001); the drop of such
    // a line in `device_part_lines` is defensive.
    let mut fx = base();
    dev(
        &mut fx,
        0x2000,
        "201U1",
        false,
        &[(P_BUS_NODE, "1"), (P_LINK_BLOCK, "1"), (P_CONF_CPX, "1")],
        Some(PAGE201),
    );
    let m = fx.build();
    let q = Q::new(&m);
    let lines = q.get::<DevicePartLines>(id(0x2000));
    let seen: Vec<(Id<ew_schema::Part>, bool)> = lines.iter().map(|l| (l.part, l.configured)).collect();
    assert_eq!(
        seen,
        [
            (id(P_BUS_NODE), false),
            (id(P_LINK_BLOCK), false),
            (id(P_CONF_CPX), true)
        ]
    );
    assert!(
        lines
            .iter()
            .all(|l| l.device == Some(id(0x2000)) && l.source == LineSource::Device)
    );
}

/// An assembly config: its configured part (if any) and the devices it covers.
fn config(order_code: &str, part: Option<u128>, covers: &[u128]) -> Value {
    let mut c = json!({"order_code": order_code});
    if let Some(p) = part {
        c["part"] = json!({"copy": uid(p)});
    }
    let mut covers: Vec<String> = covers.iter().map(|d| uid(*d)).collect();
    covers.sort();
    if !covers.is_empty() {
        c["covers"] = json!(covers);
    }
    c
}

/// Head -201U1 (195740 and 550208) with its assembly aspect: order code 1 (the CPX product) covers the head,
/// order code 2 (the MPA product) covers the module -201U3 and its valve -201U3-Q1. -202U1
/// is a child that no order code names.
fn assembly_with(configs: Value) -> Fx {
    let mut fx = base();
    dev(
        &mut fx,
        0x2000,
        "201U1",
        false,
        &[(P_BUS_NODE, "1"), (P_LINK_BLOCK, "1")],
        Some(PAGE201),
    );
    fx.record(0x2000)["assembly"] = json!({"configs": configs});
    dev(&mut fx, 0x2010, "201U3", false, &[(P_MODULE, "1")], Some(PAGE201));
    fx.record(0x2010)["parent"] = json!(uid(0x2000));
    // A grandchild: a valve of the module.
    dev(
        &mut fx,
        0x2020,
        "201U3-Q1",
        false,
        &[(P_VALVE, "1")],
        Some(PAGE201),
    );
    fx.record(0x2020)["parent"] = json!(uid(0x2010));
    // -202U1 is a child that no order code covers: its link block stays.
    dev(
        &mut fx,
        0x2100,
        "202U1",
        false,
        &[(P_LINK_BLOCK, "1")],
        Some(PAGE202),
    );
    fx.record(0x2100)["parent"] = json!(uid(0x2000));
    fx
}

fn assembly() -> Fx {
    assembly_with(json!([
        config("51E-F13GCQP-D+H2GG", Some(P_CONF_CPX), &[0x2000]),
        config("32P-VGL-R", Some(P_CONF_MPA), &[0x2010, 0x2020]),
    ]))
}

#[test]
fn component_mode_ignores_the_assembly() {
    let out = rows(&assembly(), BomMode::Component);
    // All on page 201 at one point: part number order.
    assert_eq!(numbers(&out), ["195740", "533361", "550208", "571334"]);
    assert!(out.iter().all(|r| !r.configured && r.covers.is_empty()));
    let pos: Vec<u32> = out.iter().map(|r| r.pos).collect();
    assert_eq!(pos, [1, 2, 3, 4]);
    assert_eq!(row(&out, "550208").qty, Dec3(2_000));
}

#[test]
fn component_mode_drops_configured_part_uses() {
    let mut fx = base();
    dev(
        &mut fx,
        0x2000,
        "201U1",
        false,
        &[(P_BUS_NODE, "1"), (P_CONF_CPX, "1")],
        Some(PAGE201),
    );
    assert_eq!(numbers(&rows(&fx, BomMode::Component)), ["195740"]);
}

#[test]
fn assembly_mode_replaces_the_covered_rows_by_configured_rows() {
    let out = rows(&assembly(), BomMode::Assembly);
    // Both configured products sit on the head: same position, the config order decides (CPX first), not
    // the part number.
    assert_eq!(numbers(&out), ["51E-F13GCQP-D+H2GG", "32P-VGL-R", "550208"]);
    let configured: Vec<&BomRow> = out.iter().filter(|r| r.configured).collect();
    assert_eq!(configured.len(), 2);
    assert_eq!(configured.iter().map(|r| r.pos).collect::<Vec<_>>(), [1, 2]);
    assert!(
        configured
            .iter()
            .all(|r| r.qty == Dec3::ONE && r.unit == OrderUnit::Set)
    );
    assert!(configured.iter().all(|r| r.devices == [id(0x2000)]));
    assert_eq!(configured[0].covers, [id(0x2000)]);
    assert_eq!(configured[1].covers, [id(0x2010), id(0x2020)]);

    // The head's own components, the module and the valve are gone; -202U1's link block stays (no order
    // code covers it), numbered 1 in the component sequence.
    let rest = row(&out, "550208");
    assert!(!rest.configured);
    assert!(rest.covers.is_empty());
    assert_eq!(rest.pos, 1);
    assert_eq!(rest.qty, Dec3::ONE);
    assert_eq!(rest.devices, [id(0x2100)]);
    assert_eq!(rest.pages, [PageRef::Drawn(id(PAGE202))]);
}

#[test]
fn covers_are_explicit_not_transitive() {
    // Order code 2 names the module but not its valve: the valve keeps its row (one cell for all devices: the
    // head rank orders A2 after the component rows of the cell).
    let fx = assembly_with(json!([
        config("51E-F13GCQP-D+H2GG", Some(P_CONF_CPX), &[0x2000]),
        config("32P-VGL-R", Some(P_CONF_MPA), &[0x2010]),
    ]));
    let out = rows(&fx, BomMode::Assembly);
    assert_eq!(
        numbers(&out),
        ["51E-F13GCQP-D+H2GG", "571334", "32P-VGL-R", "550208"]
    );
}

#[test]
fn a_config_without_a_part_prints_and_covers_nothing() {
    let fx = assembly_with(json!([
        config("51E-F13GCQP-D+H2GG", Some(P_CONF_CPX), &[0x2000]),
        config("32P-VGL-R", None, &[0x2010, 0x2020]),
    ]));
    let out = rows(&fx, BomMode::Assembly);
    assert_eq!(
        numbers(&out),
        ["51E-F13GCQP-D+H2GG", "533361", "571334", "550208"]
    );
}

#[test]
fn a_cover_outside_the_heads_subtree_is_ignored() {
    // Order code 2 also names an unrelated device (-101F1, no descendant of -201U1): its part stays.
    let mut fx = assembly_with(json!([
        config("51E-F13GCQP-D+H2GG", Some(P_CONF_CPX), &[0x2000]),
        config("32P-VGL-R", Some(P_CONF_MPA), &[0x2010, 0x2020, 0x3000]),
    ]));
    dev(&mut fx, 0x3000, "101F1", false, &[(P_MCB_A, "1")], Some(PAGE101));
    let out = rows(&fx, BomMode::Assembly);
    let mcb = row(&out, "A9P52610");
    assert_eq!(mcb.devices, [id(0x3000)]);
    let mpa = row(&out, "32P-VGL-R");
    assert_eq!(
        mpa.covers,
        [id(0x2010), id(0x2020)],
        "the outside cover is not listed"
    );
}

#[test]
fn a_head_covered_by_another_assembly_prints_no_config_rows() {
    // The module -201U3 is itself an assembly head (order code X, covering its valve); -201U1's order code 2
    // covers it, so the outer assembly replaces it: no row X, and the valve is covered by -201U1 only.
    let mut fx = assembly();
    fx.record(0x2010)["assembly"] = json!({"configs": [config("X-INNER", Some(P_SPARE), &[0x2020])]});
    let out = rows(&fx, BomMode::Assembly);
    assert_eq!(numbers(&out), ["51E-F13GCQP-D+H2GG", "32P-VGL-R", "550208"]);
    assert!(out.iter().all(|r| r.part_number != "D-SPARE"));
    // Without the outer cover the inner head prints its row.
    let mut fx = assembly_with(json!([config("51E-F13GCQP-D+H2GG", Some(P_CONF_CPX), &[0x2000])]));
    fx.record(0x2010)["assembly"] = json!({"configs": [config("X-INNER", Some(P_SPARE), &[0x2020])]});
    let out = rows(&fx, BomMode::Assembly);
    assert!(out.iter().any(|r| r.part_number == "D-SPARE" && r.configured));
}

#[test]
fn a_components_basis_keeps_the_components_in_assembly_mode() {
    let mut fx = assembly();
    fx.record(0x2000)["assembly"]["bom_basis"] = json!("components");
    let assembly_rows = rows(&fx, BomMode::Assembly);
    assert_eq!(numbers(&assembly_rows), numbers(&rows(&fx, BomMode::Component)));
    assert!(assembly_rows.iter().all(|r| !r.configured));
}

#[test]
fn a_configured_part_use_without_an_aspect_stays_and_covers_nothing() {
    let mut fx = base();
    dev(
        &mut fx,
        0x2000,
        "201U1",
        false,
        &[(P_BUS_NODE, "1"), (P_CONF_CPX, "1")],
        Some(PAGE201),
    );
    let out = rows(&fx, BomMode::Assembly);
    // A part no config names ranks after the configs: after the component row of the cell.
    assert_eq!(numbers(&out), ["195740", "51E-F13GCQP-D+H2GG"]);
    assert!(out[1].configured && out[1].covers.is_empty());
}

#[test]
fn configured_rows_follow_the_assembly_config_order() {
    // The part numbers sort 32P-... < 51E-...; the config order decides either way.
    let cpx_first = assembly();
    assert_eq!(
        numbers(&rows(&cpx_first, BomMode::Assembly))[..2],
        ["51E-F13GCQP-D+H2GG", "32P-VGL-R"]
    );
    let mpa_first = assembly_with(json!([
        config("32P-VGL-R", Some(P_CONF_MPA), &[0x2010, 0x2020]),
        config("51E-F13GCQP-D+H2GG", Some(P_CONF_CPX), &[0x2000]),
    ]));
    assert_eq!(
        numbers(&rows(&mpa_first, BomMode::Assembly))[..2],
        ["32P-VGL-R", "51E-F13GCQP-D+H2GG"]
    );
}

/// A bridge connection `n` of `group` between CP 0 of the main functions of terminals `a` and `b` (function = device
/// + 1), with `part` on `overrides.wire_part` when given.
fn bridge(fx: &mut Fx, n: u128, group: u16, a: u128, b: u128, part: Option<u128>) {
    let mut r = json!({
        "$k": "connection", "id": uid(n),
        "a": {"cp": [uid(a + 1), 0]}, "b": {"cp": [uid(b + 1), 0]},
        "kind": {"bridge": {"kind": "plug_in", "group": group, "shaft": 1}},
    });
    if let Some(p) = part {
        r["overrides"] = json!({"wire_part": {"copy": uid(p)}});
    }
    fx.push(r);
}

/// A strip with four terminals: BR group 1 over :1 to :3 (two connections, the part on the second, which has the
/// smaller ID but the higher sequence), group 2 over :3 and :4 without a part.
fn bridged() -> Fx {
    let mut fx = base();
    strip(&mut fx, 0x4000, "X9", false, &[]);
    for (k, seq) in [(0x4010, 1), (0x4020, 2), (0x4030, 3), (0x4040, 4)] {
        terminal(&mut fx, k, 0x4000, seq, &seq.to_string(), P_UK5N, PAGE103);
    }
    // Connection IDs chosen against the (seq, ID) order: 2-3 has the smaller ID.
    bridge(&mut fx, 0x4102, 1, 0x4010, 0x4020, None);
    bridge(&mut fx, 0x4101, 1, 0x4020, 0x4030, Some(P_SPARE));
    bridge(&mut fx, 0x4103, 2, 0x4030, 0x4040, None);
    fx
}

#[test]
fn strip_bridges_group_the_connections_and_name_the_carrier() {
    use ew_derive::StripBridges;
    let m = bridged().build();
    let q = Q::new(&m);
    let groups = q.get::<StripBridges>(id(0x4000));
    assert_eq!(groups.len(), 2);
    let g1 = &groups[0];
    assert_eq!(g1.group, 1);
    assert_eq!(g1.terminals, [id(0x4010), id(0x4020), id(0x4030)]);
    // (lower seq, ID) order: 1-2 (seq 1) before 2-3 (seq 2) although 2-3 has the smaller ID.
    assert_eq!(g1.connections, [id(0x4102), id(0x4101)]);
    // The first connection with a part is the carrier.
    assert_eq!(g1.carrier, id(0x4101));
    assert_eq!(g1.part.as_ref().map(|p| p.copy), Some(id(P_SPARE)));
    let g2 = &groups[1];
    assert_eq!(g2.group, 2);
    assert_eq!(g2.carrier, id(0x4103));
    assert!(g2.part.is_none());
    // A terminal is not a strip: it has no bridges of its own.
    assert!(q.get::<StripBridges>(id(0x4010)).is_empty());

    // One Bridge line, for group 1 only.
    let lines = q.get::<DevicePartLines>(id(0x4000));
    let bridge_lines: Vec<_> = lines.iter().filter(|l| l.source == LineSource::Bridge).collect();
    assert_eq!(bridge_lines.len(), 1);
    assert_eq!(bridge_lines[0].part, id(P_SPARE));
    assert_eq!(bridge_lines[0].qty, Dec3::ONE);

    // The BOM counts it once, on the strip.
    let out = rows(&bridged(), BomMode::Component);
    let spare = row(&out, "D-SPARE");
    assert_eq!(spare.qty, Dec3(1_000));
    assert_eq!(spare.devices, [id(0x4000)]);
}

#[test]
fn a_bridge_without_any_part_takes_its_first_connection_as_carrier() {
    use ew_derive::StripBridges;
    let mut fx = bridged();
    if let Some(o) = fx.record(0x4101).as_object_mut() {
        o.remove("overrides");
    }
    let m = fx.build();
    let q = Q::new(&m);
    let groups = q.get::<StripBridges>(id(0x4000));
    assert_eq!(groups[0].carrier, id(0x4102));
    assert!(groups[0].part.is_none());
    assert!(
        q.get::<DevicePartLines>(id(0x4000))
            .iter()
            .all(|l| l.source != LineSource::Bridge)
    );
}

/// A group of mixed kinds takes the kind of its first connection in (lower seq, ID) order, whichever connection has
/// the smaller ID (NFR-REL-07): the kind follows what is printed, not random IDs.
#[test]
fn a_mixed_kind_group_takes_the_kind_of_its_first_connection_in_seq_order() {
    use ew_derive::StripBridges;
    use ew_schema::BridgeKind;
    for (first, second) in [(0x4102, 0x4101), (0x4101, 0x4102)] {
        let mut fx = base();
        strip(&mut fx, 0x4000, "X9", false, &[]);
        for (k, seq) in [(0x4010, 1), (0x4020, 2), (0x4030, 3)] {
            terminal(&mut fx, k, 0x4000, seq, &seq.to_string(), P_UK5N, PAGE103);
        }
        bridge(&mut fx, first, 1, 0x4010, 0x4020, None);
        bridge(&mut fx, second, 1, 0x4020, 0x4030, None);
        fx.record(second)["kind"]["bridge"]["kind"] = json!("saddle");
        let m = fx.build();
        let q = Q::new(&m);
        let groups = q.get::<StripBridges>(id(0x4000));
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].connections, [id(first), id(second)]);
        assert_eq!(groups[0].kind, BridgeKind::PlugIn, "first {first:#x}");
    }
}

/// A cable and a tube without a length count none and say so (`length_missing`, which the lists print as "length
/// missing"): the cable does not fall back to its part use's 1 m, and the tube is on the parts list with its length
/// missing rather than left off it.
#[test]
fn missing_length_cable_and_tube_count_none_and_say_so() {
    let mut fx = base();
    const P_CBL_M: u128 = 0x620;
    const P_TUBE_M: u128 = 0x621;
    const FN_FLUID: u128 = 0x520;
    const SYM_FLUID: u128 = 0x521;
    part(&mut fx, P_CBL_M, "CBL-M", "cable", "m", "Control cable");
    part(&mut fx, P_TUBE_M, "TUBE-M", "tube", "m", "Pneumatic tube");
    fx.lib_item(
        "fndef",
        FN_FLUID,
        json!({
            "meta": {},
            "category": ["Fluid", "Fluid", "Test"],
            "contact_kind": "valve",
            "cps": [
                {"idx": 0, "designation": "1", "discipline": "pneumatic", "port_role": "supply1"},
                {"idx": 1, "designation": "2", "discipline": "pneumatic", "port_role": "working2"},
            ],
        }),
    );
    fx.symbol(
        SYM_FLUID,
        FN_FLUID,
        json!("origin"),
        &[(0, 0, 0, 0), (1, 1, 0, 16_000_000)],
    );
    // Cable with missing length: must not fall back to PartUse.qty (1 m).
    fx.push(json!({
        "$k": "device", "id": uid(0x5000), "tag": {"letter": "W", "counter": 1},
        "cable": {"length": "missing"},
        "parts": part_uses(&[(P_CBL_M, "1")]),
    }));
    // Cable with manual length 2.5 m.
    fx.push(json!({
        "$k": "device", "id": uid(0x5001), "tag": {"letter": "W", "counter": 2},
        "cable": {"length": {"manual": 2_500_000_000_i64}},
        "parts": part_uses(&[(P_CBL_M, "1")]),
    }));
    // Two valves and a tube without a length: a Tube line that counts none and says its length is missing.
    dev(&mut fx, 0x5100, "Q1", false, &[(P_VALVE, "1")], None);
    fx.function(0x5101, Some(0x5100), FN_FLUID, true).rep(
        0x5102,
        PAGE201,
        SYM_FLUID,
        &[0x5101],
        40_000_000,
        40_000_000,
    );
    dev(&mut fx, 0x5110, "Q2", false, &[(P_VALVE, "1")], None);
    fx.function(0x5111, Some(0x5110), FN_FLUID, true).rep(
        0x5112,
        PAGE201,
        SYM_FLUID,
        &[0x5111],
        60_000_000,
        40_000_000,
    );
    fx.push(json!({
        "$k": "connection", "id": uid(0x5200),
        "a": {"cp": [uid(0x5101), 0]}, "b": {"cp": [uid(0x5111), 0]},
        "page": uid(PAGE201),
        "kind": {"fluid": {"line_kind": "working", "tube": {"part": {"copy": uid(P_TUBE_M)}}, "length": "missing"}},
    }));

    let m = fx.build();
    let q = Q::new(&m);
    let w1_lines = q.get::<DevicePartLines>(id(0x5000));
    assert_eq!(w1_lines.len(), 1);
    assert_eq!((w1_lines[0].qty, w1_lines[0].length_missing), (Dec3::ZERO, true));
    let w2_lines = q.get::<DevicePartLines>(id(0x5001));
    assert_eq!(
        (w2_lines[0].qty, w2_lines[0].length_missing),
        (Dec3(2_500), false)
    );

    let bom = rows(&fx, BomMode::Component);
    let cable = row(&bom, "CBL-M");
    assert_eq!((cable.qty, cable.length_missing), (Dec3(2_500), 1));
    let tube = row(&bom, "TUBE-M");
    assert_eq!((tube.qty, tube.length_missing), (Dec3::ZERO, 1));
    let tubes: Vec<(Dec3, bool)> = q
        .get::<DevicePartLines>(id(0x5100))
        .iter()
        .filter(|l| l.source == LineSource::Tube)
        .map(|l| (l.qty, l.length_missing))
        .collect();
    assert_eq!(tubes, [(Dec3::ZERO, true)]);
}

#[test]
fn cable_and_gland_folios_populate_from_cores_markers_and_surface_views() {
    let mut fx = base();
    const P_CBL: u128 = 0x630;
    const P_GLAND: u128 = 0x631;
    const PAGE_PANEL: u128 = 0x902;
    const LOC_CAB: u128 = 0x700;
    const LOC_FLD: u128 = 0x701;
    const SPACE: u128 = 0x710;
    const ENC: u128 = 0x711;
    const WALL: u128 = 0x712;
    const FEAT: u128 = 0x713;
    const CBL: u128 = 0x720;
    const COND: u128 = 0x721;
    const D_CAB: u128 = 0x730;
    const D_FLD: u128 = 0x740;

    fx.page(PAGE_PANEL, 902, None, "panel_layout", &[], "Panel");
    fx.lib_item(
        "part",
        P_CBL,
        json!({
            "meta": {},
            "kind": "cable",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "part_number": "CBL-OD8",
            "description": "Field cable",
            "unit": "m",
            "sections": {"cable": {"outer_diameter": 8_000_000}},
        }),
    );
    fx.lib_item(
        "part",
        P_GLAND,
        json!({
            "meta": {},
            "kind": "gland",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "part_number": "GLAND-M20",
            "description": "Gland M20",
            "unit": "piece",
            "sections": {"gland": {"thread": "m20", "clamp_min": 6_000_000, "clamp_max": 12_000_000}},
        }),
    );
    fx.node(LOC_CAB, "location", "CAB", None);
    fx.node(LOC_FLD, "location", "FLD", None);
    fx.push(json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC_CAB)}));
    dev(&mut fx, 0x719, "UC1", false, &[(P_ENCLOSURE, "1")], None);
    fx.push(json!({
        "$k": "enclosure", "id": uid(ENC), "space": uid(SPACE), "device": uid(0x719),
        "pose": {"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]},
    }));
    fx.push(json!({
        "$k": "mounting_surface", "id": uid(WALL), "enclosure": uid(ENC), "kind": "bottom",
        "frame": {"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]},
        "usable": [[0, 0], [300_000_000, 0], [300_000_000, 200_000_000], [0, 200_000_000]],
    }));
    fx.push(json!({
        "$k": "page_item", "id": uid(0x714), "page": uid(PAGE_PANEL),
        "kind": {"surface_view": {"surface": uid(WALL), "datum_at": [0, 0]}},
    }));
    // Cable without a MainRep: core 1 on PAGE101 and core 2 + cable marker on PAGE103.
    fx.push(json!({
        "$k": "device", "id": uid(CBL), "tag": {"letter": "W", "counter": 1},
        "cable": {"length": {"manual": 5_000_000_000_i64}},
        "gland": {"copy": uid(P_GLAND)},
        "parts": part_uses(&[(P_CBL, "1")]),
    }));
    fx.push(json!({"$k": "conductor", "id": uid(COND), "cable": uid(CBL), "core": "BN"}));
    fx.push(json!({"$k": "conductor", "id": uid(COND + 1), "cable": uid(CBL), "core": "BK"}));
    dev(&mut fx, D_CAB, "F1", false, &[], Some(PAGE101));
    fx.record(D_CAB)["structure"] = json!({"location": uid(LOC_CAB)});
    dev(&mut fx, D_FLD, "B1", false, &[], Some(PAGE101));
    fx.record(D_FLD)["structure"] = json!({"location": uid(LOC_FLD)});
    fx.push(json!({
        "$k": "connection", "id": uid(0x750),
        "a": {"cp": [uid(D_CAB + 1), 0]}, "b": {"cp": [uid(D_FLD + 1), 0]},
        "page": uid(PAGE101),
        "route": [[0, 0], [40_000_000, 0]],
        "kind": {"core": uid(COND)},
    }));
    dev(&mut fx, D_CAB + 4, "F2", false, &[], Some(PAGE103));
    fx.record(D_CAB + 4)["structure"] = json!({"location": uid(LOC_CAB)});
    dev(&mut fx, D_FLD + 4, "B2", false, &[], Some(PAGE103));
    fx.record(D_FLD + 4)["structure"] = json!({"location": uid(LOC_FLD)});
    fx.push(json!({
        "$k": "connection", "id": uid(0x752),
        "a": {"cp": [uid(D_CAB + 5), 0]}, "b": {"cp": [uid(D_FLD + 5), 0]},
        "page": uid(PAGE103),
        "route": [[0, 0], [40_000_000, 0]],
        "kind": {"core": uid(COND + 1)},
    }));
    // Cable marker on PAGE103 crossing connection 0x752.
    fx.push(json!({
        "$k": "page_item", "id": uid(0x751), "page": uid(PAGE103),
        "kind": {"wire_marker": {"at": [20_000_000, 0], "fields": ["csa", "colour"], "connections": [uid(0x752)]}},
    }));
    // Placed gland feature on WALL.
    fx.push(json!({
        "$k": "surface_feature", "id": uid(FEAT), "surface": uid(WALL),
        "at": [50_000_000, 50_000_000], "hole": {"gland": "m20"},
        "cable": uid(CBL), "for_cable": true,
    }));

    let bom = rows(&fx, BomMode::Component);
    assert_eq!(
        row(&bom, "CBL-OD8").pages,
        vec![PageRef::Drawn(id(PAGE101)), PageRef::Drawn(id(PAGE103))]
    );
    assert_eq!(row(&bom, "GLAND-M20").pages, vec![PageRef::Drawn(id(PAGE_PANEL))]);
}

#[test]
fn promoted_strip_bracket_does_not_double_count_strip_accessory_end_clamp() {
    let mut fx = base();
    const P_TRM_WITH_EB: u128 = 0x640;
    fx.lib_item(
        "part",
        P_TRM_WITH_EB,
        json!({
            "meta": {},
            "kind": "terminal",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
            "part_number": "TRM-EB",
            "description": "Terminal with declared bracket",
            "unit": "piece",
            "accessories": [{
                "part": {"library": uid(LIBRARY), "item": uid(P_END_BRACKET), "version_req": "^1"},
                "qty": "1",
                "per": "rail_group",
                "kind": "end_clamp",
            }],
        }),
    );
    // Align copy ID of P_END_BRACKET to lib_copy_id(LIBRARY, P_END_BRACKET) so accessory_part resolves it.
    let eb_copy = ew_ids::v5::lib_copy_id(
        ew_ids::Uuid::from_u128(LIBRARY),
        ew_ids::Uuid::from_u128(P_END_BRACKET),
    );
    fx.lib(json!({
        "$k": "part", "id": eb_copy.to_string(), "library_id": uid(LIBRARY), "item_id": uid(P_END_BRACKET),
        "version": "1.0.0", "sha256": common::sha(7), "kind": "end_bracket",
        "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        "part_number": "EB-DECL", "description": "End bracket", "unit": "piece",
    }));
    // Strip with both a terminal declaring the rail_group bracket and a Strip.accessories end_clamp for it.
    fx.push(json!({
        "$k": "device", "id": uid(0x8000), "tag": {"letter": "X", "frozen": {"text": "X50"}},
        "strip": {"accessories": [{"after_seq": 1, "kind": "end_clamp", "part": {"copy": eb_copy.to_string()}}]},
    }));
    terminal(&mut fx, 0x8010, 0x8000, 1, "1", P_TRM_WITH_EB, PAGE103);

    let m = fx.build();
    let q = Q::new(&m);
    let lines = q.get::<DevicePartLines>(id(0x8000));
    let eb_lines: Vec<_> = lines.iter().filter(|l| l.part == eb_copy).collect();
    assert_eq!(eb_lines.len(), 1);
    assert_eq!(eb_lines[0].source, LineSource::Accessory { rail_group: true });
    assert_eq!(eb_lines[0].qty, Dec3(2_000));
}
