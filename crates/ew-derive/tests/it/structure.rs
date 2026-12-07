// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

//! Request-scoped settings and linear structure paths: `structure_path` is built from the parent's path,
//! `numbering_settings` is parsed once per `Q` and a malformed member is noted; the structure a list's page prints its
//! tags against; what a page, a device and a generated page take from a section; the one order of the nodes.

use crate::common;

use common::{Fx, id};
use ew_derive::{
    NumberingSettingsOf, PageRef, PageStructure, PageTitle, Q, SectionStructure, SlotSource, StructurePath,
    list_display_structure,
};
use ew_rds::Aspect;
use ew_schema::StructureNode;
use serde_json::json;

#[test]
fn structure_path_of_a_deep_chain_is_built_from_the_parent() {
    const DEPTH: u128 = 50;
    let mut fx = Fx::new();
    for level in 0..DEPTH {
        let parent = (level > 0).then(|| 0x2000 + level - 1);
        fx.node(0x2000 + level, "function", &format!("F{level}"), parent);
    }
    let m = fx.build();
    let mut q = Q::new(&m);
    let leaf = id::<StructureNode>(0x2000 + DEPTH - 1);
    let path = q.get::<StructurePath>(leaf);
    assert_eq!(path.aspect, Some(Aspect::Function));
    assert_eq!(path.nodes.len(), 50);
    assert_eq!(path.nodes.first(), Some(&id::<StructureNode>(0x2000)));
    assert_eq!(path.nodes.last(), Some(&leaf));
    let codes: Vec<String> = (0..DEPTH).map(|l| format!("F{l}")).collect();
    assert_eq!(path.codes, codes, "root first");
    // One evaluation per node of the chain, not one walk per node.
    assert_eq!(q.diagnostics().cached("structure_path"), 50);
    // The ancestors' paths are the cached prefixes.
    let mid = q.get::<StructurePath>(id::<StructureNode>(0x2000 + 9));
    assert_eq!(mid.codes, codes[..10]);
    assert_eq!(q.diagnostics().cached("structure_path"), 50);
    // A missing node has an empty path.
    let missing = q.get::<StructurePath>(id::<StructureNode>(0x9999));
    assert!(missing.nodes.is_empty() && missing.codes.is_empty() && missing.aspect.is_none());
}

fn numbering_model(member: Option<serde_json::Value>) -> ew_model::Model {
    let mut fx = Fx::new();
    if let Some(member) = member {
        fx.project_set("settings", json!({"numbering": member}));
    }
    fx.build()
}

#[test]
fn numbering_settings_are_parsed_once_per_q() {
    let m = numbering_model(Some(json!({
        "default": "page-based",
        "schemes": [{"key": "page-based", "format": "{page}{letter}{counter}"}],
    })));
    let mut q = Q::new(&m);
    for _ in 0..3 {
        let s = q.get::<NumberingSettingsOf>(());
        assert_eq!(
            s.as_ref().as_ref().map(|s| s.default.as_str()),
            Some("page-based")
        );
    }
    assert_eq!(q.diagnostics().cached("numbering_settings"), 1);
    // The public function agrees.
    assert_eq!(
        ew_derive::numbering_settings(m.project()).as_ref(),
        q.get::<NumberingSettingsOf>(()).as_ref().as_ref()
    );
}

#[test]
fn absent_numbering_settings_give_none_without_a_note() {
    let m = numbering_model(None);
    let q = Q::new(&m);
    assert!(q.get::<NumberingSettingsOf>(()).is_none());
}

#[test]
fn malformed_numbering_settings_are_noted() {
    let m = numbering_model(Some(json!({"schemes": 3})));
    let q = Q::new(&m);
    assert!(q.get::<NumberingSettingsOf>(()).is_none());
}

const CAB: u128 = 0x3000;
const FLD: u128 = 0x3001;
const PAGE_NONE: u128 = 0x3100;
const PAGE_FLD: u128 = 0x3101;

/// `list_display_structure`: a page that names a location of its own keeps it; one that names none takes the location of
/// the project's one cabinet, and none in a project of no cabinet or of two.
#[test]
fn a_list_page_of_no_location_prints_against_the_projects_one_cabinet() {
    let location = |cabinets: &[u128], page: u128| {
        let mut fx = Fx::new();
        fx.node(CAB, "location", "CAB", None)
            .node(FLD, "location", "FLD", None)
            .page(PAGE_NONE, 1, None, "multi_line", &[], "parts")
            .page(PAGE_FLD, 2, None, "multi_line", &[("location", FLD)], "field");
        for (k, c) in (0u128..).zip(cabinets) {
            fx.push(
                json!({"$k": "layout_space", "id": common::uid(0x3200 + k), "location": common::uid(*c)}),
            );
        }
        let m = fx.build();
        let q = Q::new(&m);
        list_display_structure(&q, PageRef::Drawn(id(page)))
            .node(Aspect::Location)
            .map(|n| n.as_uuid().as_u128())
    };
    assert_eq!(location(&[CAB], PAGE_NONE), Some(CAB), "the one cabinet");
    assert_eq!(location(&[], PAGE_NONE), None, "no cabinet");
    assert_eq!(location(&[CAB, FLD], PAGE_NONE), None, "two cabinets");
    assert_eq!(location(&[CAB], PAGE_FLD), Some(FLD), "its own location");
}

// The structure of the section tests: two functions, three locations and two document kinds.
const F1: u128 = 0x4001;
const F2: u128 = 0x4002;
const L1: u128 = 0x4003;
const L2: u128 = 0x4004;
const L3: u128 = 0x4005;
const D1: u128 = 0x4006;
const D2: u128 = 0x4007;
const SEC: u128 = 0x4010;
const FNDEF: u128 = 0x4500;
const SYM: u128 = 0x4510;

/// Two functions, three locations and two document kinds, and a symbol to draw devices with.
fn two_functions_three_locations() -> Fx {
    let mut fx = Fx::new();
    fx.node(F1, "function", "PUMP1", None)
        .node(F2, "function", "PUMP2", None)
        .node(L1, "location", "CAB1", None)
        .node(L2, "location", "CAB2", None)
        .node(L3, "location", "FIELD", None)
        .node(D1, "document_kind", "EFS", None)
        .node(D2, "document_kind", "EFB", None)
        .fndef(
            FNDEF,
            ["ProtectionOvercurrent", "MCB", "1P"],
            &[(0, "1"), (1, "2")],
        )
        .symbol(
            SYM,
            FNDEF,
            json!("origin"),
            &[(0, 0, 0, 0), (1, 1, 0, 16_000_000)],
        );
    fx
}

/// A page with folio `number` in `section` holding `slots` (`"none"` or a node's ID) as its own, and a device drawn on
/// it: device `n + 0x10`, its function `n + 0x11`, its representation `n + 0x12`.
fn page_with_device(fx: &mut Fx, n: u128, number: u32, section: Option<u128>, slots: serde_json::Value) {
    let mut folio = json!({"number": number});
    if let Some(s) = section {
        folio["section"] = json!(common::uid(s));
    }
    fx.push(json!({
        "$k": "page", "id": common::uid(n), "folio": folio, "kind": "multi_line", "structure": slots,
        "title": {"en": "Page"}, "grid": {"num": 4_000_000, "den": 1},
    }))
    .device(n + 0x10, "F", Some(1))
    .function(n + 0x11, Some(n + 0x10), FNDEF, true)
    .rep(n + 0x12, n, SYM, &[n + 0x11], 40_000_000, 40_000_000);
}

/// Rule 2 of doc 03 §5 per aspect: a page stands in its own node; its own `none` is no node, also where its section
/// gives one; a page without a slot stands in its section's node, and outside a section in none. A device drawn on it
/// stands where its page stands (rule 3), and `page_assignment` carries the page's nodes out of its section.
#[test]
fn a_page_stands_in_its_own_node_else_its_sections_and_a_device_where_its_page_stands() {
    const OWN: u128 = 0x4100;
    const NONE: u128 = 0x4200;
    const FROM_SECTION: u128 = 0x4300;
    const BARE: u128 = 0x4400;
    let mut fx = two_functions_three_locations();
    fx.section(SEC, 1, (100, 199), "Pump 1", false).with(
        "structure",
        json!({"function": common::uid(F1), "location": common::uid(L1), "document_kind": common::uid(D1)}),
    );
    page_with_device(
        &mut fx,
        OWN,
        101,
        Some(SEC),
        json!({"function": common::uid(F2), "location": common::uid(L2), "document_kind": common::uid(D2)}),
    );
    page_with_device(
        &mut fx,
        NONE,
        102,
        Some(SEC),
        json!({"function": "none", "location": "none", "document_kind": "none"}),
    );
    page_with_device(&mut fx, FROM_SECTION, 103, Some(SEC), json!({}));
    page_with_device(&mut fx, BARE, 201, None, json!({}));
    let m = fx.build();
    let q = Q::new(&m);
    let cases: [(u128, Option<[u128; 3]>, SlotSource); 4] = [
        (OWN, Some([F2, L2, D2]), SlotSource::Explicit),
        (NONE, None, SlotSource::Explicit),
        (FROM_SECTION, Some([F1, L1, D1]), SlotSource::Section),
        (BARE, None, SlotSource::Explicit),
    ];
    let aspects = [Aspect::Function, Aspect::Location, Aspect::DocumentKind];
    for (page, nodes, source) in cases {
        let s = q.get::<PageStructure>(id(page));
        let device = q.get::<ew_derive::StructureOf>(id(page + 0x10));
        for (i, aspect) in aspects.into_iter().enumerate() {
            let want = nodes.map(|n| id::<StructureNode>(n[i]));
            assert_eq!(s.node(aspect), want, "page {page:#x}, {aspect:?}");
            if want.is_some() {
                assert_eq!(s.slots[&aspect].source, source, "page {page:#x}, {aspect:?}");
            }
            if aspect != Aspect::DocumentKind {
                assert_eq!(
                    device.node(aspect),
                    want,
                    "the device of page {page:#x}, {aspect:?}"
                );
            }
        }
        // The page's nodes travel with it: read without its section, its assignment gives the same nodes.
        let carried = ew_derive::page_assignment(&q, id(page));
        for aspect in aspects {
            let own = match carried.slot(aspect) {
                Some(ew_schema::Slot::Node(n)) => Some(*n),
                _ => None,
            };
            assert_eq!(
                own,
                s.node(aspect),
                "the carried slot of page {page:#x}, {aspect:?}"
            );
        }
    }
}

/// Rule 4 of doc 03 §5: a divider and a list page of a section print per aspect the node the section's pages share,
/// the function they share although their locations differ; the project's contents the same at project level.
#[test]
fn generated_pages_print_per_aspect_what_the_drawn_pages_share() {
    const P1: u128 = 0x4101;
    const P2: u128 = 0x4102;
    const LIST: u128 = 0x4600;
    const CONTENTS: u128 = 0x4601;
    const FORM: u128 = 0x4700;
    let mut fx = two_functions_three_locations();
    fx.lib_item(
        "form",
        FORM,
        json!({"kind": "frame", "sheet": {"width": 420_000_000, "height": 297_000_000}}),
    )
    .section(SEC, 1, (100, 199), "Pump 1", true)
    .page(
        P1,
        101,
        Some(SEC),
        "multi_line",
        &[("function", F1), ("location", L1)],
        "Cabinet",
    )
    .page(
        P2,
        102,
        Some(SEC),
        "multi_line",
        &[("function", F1), ("location", L3)],
        "Field",
    );
    for (block, section) in [(LIST, Some(SEC)), (CONTENTS, None)] {
        fx.push(
            json!({"$k": "report_block", "id": common::uid(block), "source": {"kind": "toc"},
            "form": common::uid(FORM), "first_folio": 190}),
        );
        if let Some(s) = section {
            fx.with("section", json!(common::uid(s)));
        }
    }
    let m = fx.build();
    let q = Q::new(&m);
    for page in [
        PageRef::Divider(id(SEC)),
        PageRef::Generated {
            block: id(LIST),
            index: 0,
        },
        PageRef::Generated {
            block: id(CONTENTS),
            index: 0,
        },
    ] {
        let s = q.get::<ew_derive::PageRefStructure>(page);
        assert_eq!(s.node(Aspect::Function), Some(id(F1)), "{page:?}");
        assert_eq!(s.node(Aspect::Location), None, "{page:?}");
    }
    assert_eq!(
        q.get::<SectionStructure>(id(SEC)).node(Aspect::Function),
        Some(id(F1))
    );
    let divider = q.get::<PageTitle>(PageRef::Divider(id(SEC)));
    assert!(
        ew_derive::text_in(&divider, None).starts_with("=PUMP1 - "),
        "the divider's title: {divider:?}"
    );
}

/// A location only a section gives is the project's own, also where an external reference names it; a location only
/// an external reference names is another installation's.
#[test]
fn a_location_a_section_gives_is_the_projects_own() {
    let mut fx = two_functions_three_locations();
    fx.section(SEC, 1, (100, 199), "Pump 1", false)
        .with("structure", json!({"location": common::uid(L1)}))
        .page(0x4101, 101, Some(SEC), "multi_line", &[], "Cabinet");
    for (n, location) in [(0x4800, L1), (0x4801, L3)] {
        fx.push(
            json!({"$k": "external_ref", "id": common::uid(n), "location": common::uid(location),
            "device": "N1", "connection": "L"}),
        );
    }
    let m = fx.build();
    let q = Q::new(&m);
    let own = ew_derive::own_locations(&q);
    assert!(own.contains(&id(L1)), "the section's location: {own:?}");
    assert!(
        !own.contains(&id(L3)),
        "the external reference's location: {own:?}"
    );
}

/// `structure_order`: the trees in aspect order (functions before locations before document kinds), each depth
/// first, siblings by their `order`, then their code in natural order.
#[test]
fn the_structure_order_is_depth_first_by_order_then_code() {
    let mut fx = Fx::new();
    fx.node(0x10, "document_kind", "EFS", None)
        .node(0x11, "location", "CAB", None)
        .node(0x12, "function", "M10", None)
        .with("order", json!(1))
        .node(0x13, "function", "M9", None)
        .with("order", json!(1))
        .node(0x14, "function", "Z", None)
        .node(0x15, "function", "C", Some(0x12));
    let m = fx.build();
    let q = Q::new(&m);
    let order: Vec<(u128, usize)> = ew_derive::structure_order(&q)
        .into_iter()
        .map(|(n, depth)| (n.as_uuid().as_u128(), depth))
        .collect();
    assert_eq!(
        order,
        [(0x14, 0), (0x13, 0), (0x12, 0), (0x15, 1), (0x11, 0), (0x10, 0)]
    );
}
