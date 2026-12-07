// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The structure overview (FR-REP-017) lists the structure nodes in the one order of the structure, the Project
//! structure panel's (`ew_derive::structure_order`): on a project of its own of two functions and three locations whose
//! `order` puts a location created last first, and a function's child under it.

use ew_derive::Q;
use ew_ids::Uuid;
use ew_model::Model;
use ew_reports::Registry;
use ew_schema::{Project, Record, ReportBlock};
use serde_json::json;

fn uid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

#[test]
fn the_overview_lists_the_nodes_in_the_one_order_of_the_structure() {
    let node = |n: u128, aspect: &str, code: &str, order: u32, parent: Option<u128>| {
        let mut r =
            json!({"$k": "structure_node", "id": uid(n), "aspect": aspect, "code": code, "order": order});
        if let Some(p) = parent {
            r["parent"] = json!(uid(p));
        }
        serde_json::from_value::<Record>(r).expect("a node")
    };
    let records = vec![
        node(0x10, "location", "CAB1", 1, None),
        node(0x11, "location", "CAB2", 2, None),
        node(0x12, "location", "FIELD", 0, None),
        node(0x13, "function", "PUMP2", 1, None),
        node(0x14, "function", "PUMP1", 0, None),
        node(0x15, "function", "MOTOR", 0, Some(0x14)),
    ];
    let project: Project =
        serde_json::from_value(json!({"id": uid(1), "derivation_profile": "2027.1"})).expect("a project");
    let m = Model::from_records(project, records, Vec::new()).expect("a valid model");
    let q = Q::new(&m);
    let block: ReportBlock = serde_json::from_value(
        json!({"id": uid(0x50), "source": {"kind": "structure_overview"}, "form": uid(0x51)}),
    )
    .expect("a report block");
    let set = Registry::builtin()
        .by_name("structure_overview")
        .expect("a registered kind")
        .rows(&q, &block);
    let listed: Vec<String> = set
        .rows
        .iter()
        .filter_map(|r| r.sources.first())
        .map(|s| s.as_uuid().hyphenated().to_string())
        .collect();
    let order: Vec<String> = ew_derive::structure_order(&q)
        .into_iter()
        .map(|(n, _)| n.as_uuid().hyphenated().to_string())
        .collect();
    assert_eq!(listed, order);
    assert_eq!(
        listed,
        [0x14, 0x15, 0x13, 0x12, 0x10, 0x11].map(uid),
        "=PUMP1, its =PUMP1.MOTOR, =PUMP2, then +FIELD, +CAB1, +CAB2"
    );
}
