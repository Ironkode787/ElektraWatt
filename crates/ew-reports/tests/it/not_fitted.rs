// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a list that keeps a device set Not fitted prints of it (doc 03 §4.2): "not fitted" where its part goes, in the
//! list's language, on the sample.

use crate::names_in_lists::{device, model, printed, record, sample};

use ew_derive::Q;
use ew_reports::Registry;
use ew_reports::render::RenderOptions;
use ew_schema::ReportBlock;
use serde_json::json;

/// Per list the device set Not fitted and the column that says it: that of its part, of a terminal its note.
const CASES: [(&str, &str, &str); 5] = [
    ("device_list", "-101F1", "parts"),
    ("structure_overview", "-101F1", "part"),
    ("cable_overview_diagrams", "-103W1", "part"),
    ("part_data", "-101F1", "part_number"),
    ("assembly_list", "-X1031:U", "note"),
];

#[test]
fn a_list_that_keeps_a_device_not_fitted_says_so_where_its_part_goes() {
    let mut wrong = Vec::new();
    for (kind, tag, column) in CASES {
        let mut records = sample();
        let id = device(&model(&records), tag);
        for (state, want) in [("used", 0), ("not_fitted", 1)] {
            record(&mut records, &id)["state"] = json!(state);
            let m = model(&records);
            let q = Q::new(&m);
            let block: ReportBlock = serde_json::from_value(json!({"id": ew_ids::Uuid::from_u128(0x50),
                "source": {"kind": kind}, "form": ew_ids::Uuid::from_u128(0x51), "manual": {"include": [id]}}))
            .expect("a block");
            let set = (Registry::builtin().by_name(kind).expect("a list")).rows(&q, &block);
            let notes = (printed(&q, &set, &RenderOptions::default()).into_iter())
                .flat_map(|(_, cells)| cells)
                .filter(|(c, text)| c == column && text == "not fitted")
                .count();
            if notes != want {
                wrong.push(format!("{kind} of {tag}, {state}: {notes} cells say it"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
