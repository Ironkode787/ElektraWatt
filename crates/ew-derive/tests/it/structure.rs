// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

//! Request-scoped settings and linear structure paths: `structure_path` is built from the parent's path,
//! `numbering_settings` is parsed once per `Q` and a malformed member is noted; the structure a list's page prints its
//! tags against.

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

#[test]
fn section_structure_inheritance_and_consensus() {
    const FN_P01: u128 = 0x4001;
    const FN_P02: u128 = 0x4002;
    const LOC_CAB: u128 = 0x4003;
    const SEC: u128 = 0x4010;
    const P_INHERIT: u128 = 0x4101;
    const P_EXPLICIT_SAME: u128 = 0x4102;
    const P_OVERRIDE: u128 = 0x4103;
    const P_BLOCKED: u128 = 0x4104;

    let mut fx = Fx::new();
    fx.node(FN_P01, "function", "P01", None)
        .node(FN_P02, "function", "P02", None)
        .node(LOC_CAB, "location", "CAB", None);
    fx.push(json!({
        "$k": "section", "id": common::uid(SEC), "number": 1, "folio_range": [100, 199],
        "title": {"en": "Power"}, "divider": true,
        "structure": {"function": common::uid(FN_P01)},
    }));
    // Inherits =P01 from section.
    fx.page(
        P_INHERIT,
        101,
        Some(SEC),
        "multi_line",
        &[("location", LOC_CAB)],
        "In",
    );
    // Explicitly sets =P01 (same node as section).
    fx.page(
        P_EXPLICIT_SAME,
        102,
        Some(SEC),
        "multi_line",
        &[("function", FN_P01), ("location", LOC_CAB)],
        "Same",
    );
    // Explicitly overrides with =P02.
    fx.page(
        P_OVERRIDE,
        103,
        Some(SEC),
        "multi_line",
        &[("function", FN_P02), ("location", LOC_CAB)],
        "Over",
    );
    // Explicitly blocks function inheritance with "none".
    fx.push(json!({
        "$k": "page", "id": common::uid(P_BLOCKED), "folio": {"number": 104, "section": common::uid(SEC)},
        "kind": "multi_line", "structure": {"function": "none", "location": common::uid(LOC_CAB)},
        "title": {"en": "Blocked"}, "grid": {"num": 4_000_000, "den": 1},
    }));

    let m = fx.build();
    let q = Q::new(&m);

    let s_inherit = q.get::<PageStructure>(id(P_INHERIT));
    assert_eq!(s_inherit.slots[&Aspect::Function].node, id(FN_P01));
    assert_eq!(s_inherit.slots[&Aspect::Function].source, SlotSource::Section);

    let s_same = q.get::<PageStructure>(id(P_EXPLICIT_SAME));
    assert_eq!(s_same.slots[&Aspect::Function].node, id(FN_P01));
    assert_eq!(s_same.slots[&Aspect::Function].source, SlotSource::Explicit);

    let s_over = q.get::<PageStructure>(id(P_OVERRIDE));
    assert_eq!(s_over.slots[&Aspect::Function].node, id(FN_P02));
    assert_eq!(s_over.slots[&Aspect::Function].source, SlotSource::Explicit);

    let s_blocked = q.get::<PageStructure>(id(P_BLOCKED));
    assert!(!s_blocked.slots.contains_key(&Aspect::Function));

    // SectionStructure resolves function from Section.structure (=P01) and location from consensus (+CAB).
    let sec_struct = q.get::<SectionStructure>(id(SEC));
    assert_eq!(sec_struct.node(Aspect::Function), Some(id(FN_P01)));
    assert_eq!(sec_struct.node(Aspect::Location), Some(id(LOC_CAB)));

    // Divider title prints =P01+CAB prefix.
    let div_title = q.get::<PageTitle>(PageRef::Divider(id(SEC)));
    assert!(
        ew_derive::text_in(&div_title, None).starts_with("=P01+CAB - "),
        "divider title was: {:?}",
        div_title
    );
}
