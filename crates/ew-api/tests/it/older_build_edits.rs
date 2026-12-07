// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an older build (0.3.0) leaves in a project of this one, which this build still opens (ADR-0011 amendment 4):
//! 0.3.0 keeps a member it does not know in `extra` and does not apply its link, so a target it deletes can stay named.

use crate::common;

use ew_derive::{PageOrder, PageRef};
use ew_ids::{Id, Uuid};
use ew_schema::{Record, ReportBlock};

/// The sample's legend list (`layout_page`, on 902) after 0.3.0 deleted its layout page and kept the block: the project
/// opens, and the list has no pages.
#[test]
fn a_legend_list_whose_layout_page_an_older_build_deleted_opens_and_lists_no_pages() {
    let (project, mut records, lib) = common::sample_records();
    let mut legend: Option<Id<ReportBlock>> = None;
    for r in &mut records {
        if let Record::ReportBlock(b) = r
            && b.layout_page.is_some()
        {
            b.layout_page = Some(Id::from_uuid(Uuid::from_u128(0x0d1e_7e0d)));
            legend = Some(b.id);
        }
    }
    let legend = legend.expect("the sample's legend list");
    let s = common::session_of(project, records, lib);
    let order = s.query().get::<PageOrder>(());
    assert!(
        !order
            .entries
            .iter()
            .any(|e| matches!(e.page, PageRef::Generated { block, .. } if block == legend)),
        "a legend list without its layout page has no pages"
    );
}

/// Every function's printed pins in `s`, by its ID.
fn pins_of(s: &ew_api::Session) -> Vec<(Id<ew_schema::Function>, Vec<String>)> {
    let q = s.query();
    let mut out: Vec<_> = (q.functions().iter())
        .map(|(id, _)| {
            let pins = (q.get::<ew_derive::FunctionCps>(id).iter())
                .map(|c| c.designation.to_string())
                .collect();
            (id, pins)
        })
        .collect();
    out.sort_by_key(|(id, _)| *id);
    out
}

/// A project of 0.4.0 has no added parts (`PartUse.added`, `Function.added`): every part use is the device's own and
/// every function follows the search it followed then. The sample read without its numbers opens, and every function
/// prints the pins it prints with them, the main switch of two part uses (its handle) among them.
#[test]
fn a_project_without_added_parts_reads_as_before() {
    let (project, records, lib) = common::sample_records();
    assert!(
        records
            .iter()
            .any(|r| matches!(r, Record::Device(d) if d.parts.len() > 1)),
        "a device of two part uses"
    );
    let now = common::session_of(project.clone(), records.clone(), lib.clone());
    let mut old = records;
    for r in &mut old {
        match r {
            Record::Device(d) => d.parts.iter_mut().for_each(|u| u.added = None),
            Record::Function(f) => f.added = None,
            _ => {}
        }
    }
    let before = common::session_of(project, old, lib);
    assert_eq!(pins_of(&before), pins_of(&now));
}

/// A project a build after 0.4.0 wrote may hold `function.part_use`, a position in `Device.parts` this build no longer
/// types: it opens, the member stays verbatim and is written back, and every function derives as without it.
#[test]
fn a_function_with_the_retired_part_use_member_opens_keeps_it_and_derives_as_without() {
    let (project, records, lib) = common::sample_records();
    let plain = common::session_of(project.clone(), records.clone(), lib.clone());
    let mut marked = records;
    for r in &mut marked {
        if let Record::Function(f) = r {
            f.extra.insert("part_use".to_owned(), serde_json::json!(1));
        }
    }
    // Read from its line, as a file holds it: the member is unknown, kept in `extra`.
    let line = marked
        .iter()
        .find_map(|r| match r {
            Record::Function(f) => Some(serde_json::to_value(f).expect("a JSON form")),
            _ => None,
        })
        .expect("a function");
    let read: ew_schema::Function = serde_json::from_value(line.clone()).expect("the line reads");
    assert_eq!(read.extra.get("part_use"), Some(&serde_json::json!(1)));
    assert_eq!(
        serde_json::to_value(&read).expect("written back"),
        line,
        "kept verbatim"
    );
    let s = common::session_of(project, marked, lib);
    assert_eq!(pins_of(&s), pins_of(&plain));
}
