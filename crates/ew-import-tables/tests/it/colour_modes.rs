// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Strict and lenient colour import (D-17, doc 14 §4.12 and §8.4, doc 15 §2.6 and §4.10): a foreign
//! colour code such as `BR` fails its row in a strict import (EW-IMP-002) and is kept and reported with a quick
//! fix in a lenient one (EW-IMP-008). Which cells hold a foreign code is tested in `src/table.rs`.

use crate::common::{context, findings, run_in};

use ew_import_tables::bootstrap_context;
use ew_import_tables::ids::record_id;
use ew_interop_api::{Datum, ImportBatch, ImportMode, QuickFixProposal, TablesSay};
use ew_schema::{Conductor, Connection, LibDocument, Record};
use serde_json::{Value, json};

fn lenient(files: &[(&str, &str)]) -> ImportBatch {
    let mut ctx = context();
    ctx.mode = ImportMode::Lenient;
    run_in(&ctx, files)
}

/// The record of ID `id` as JSON, `null` where the batch holds none.
fn record(b: &ImportBatch, id: &str) -> Value {
    let found = (b.records.iter()).find(|r| r.id().is_some_and(|i| i.to_string() == id));
    serde_json::to_value(found).expect("a record is JSON")
}

/// The quick fix a person clicks: `fields.set` with the IEC codes, labelled with those the cell did not have.
fn fix(kind: &str, id: &str, path: &str, codes: &str, value: &[&str]) -> QuickFixProposal {
    QuickFixProposal {
        label: TablesSay::FixUseColours {
            codes: Datum::from_file(codes),
        }
        .into(),
        command: "fields.set".into(),
        params: json!({"kind": kind, "targets": [id], "path": path, "value": value}),
    }
}

/// The four places of a colour. A strict import, which the bootstrap's own context runs, refuses the row; a lenient
/// one keeps the code as it stands, with a warning at the row and the quick fix where a command can edit the place.
#[test]
fn a_foreign_colour_is_refused_strict_and_kept_lenient_with_its_fix() {
    let conductor = record_id::<Conductor>("conductors", "-1W1:1").to_string();
    let connection = record_id::<Connection>("connections", "W1").to_string();
    type Place<'a> = (
        &'a [(&'a str, &'a str)],
        &'a str,
        [&'a str; 3],
        Option<QuickFixProposal>,
        &'a dyn Fn(&ImportBatch) -> Value,
    );
    let places: [Place; 4] = [
        (
            &[("conductors.csv", "key,cable,core,colour\n-1W1:1,-1W1,1,BR\n")],
            "conductors|-1W1:1",
            ["colour", "BR", "BN"],
            Some(fix("conductor", &conductor, "colour", "BN", &["BN"])),
            &|b| record(b, &conductor)["colour"].clone(),
        ),
        (
            &[("connections.csv", "key,a,b,colour\nW1,-1F1:1,-2F1:1,GE\n")],
            "connections|W1",
            ["colour", "GE", "YE"],
            Some(fix("connection", &connection, "overrides.colour", "YE", &["YE"])),
            &|b| record(b, &connection)["overrides"]["colour"].clone(),
        ),
        // No command edits a part copy or a profile of the settings: no fix.
        (
            &[
                (
                    "parts.csv",
                    "key,manufacturer,part_number,kind\nC1,ACME,C1,cable\n",
                ),
                ("cable_cores.csv", "key,part,n,core,colour\nC1:1,C1,0,1,RT\n"),
            ],
            "cable_cores|C1:1",
            ["colour", "RT", "RD"],
            None,
            &|b| {
                let part = (b.lib.iter()).find(|d| matches!(d, LibDocument::Part(_)));
                serde_json::to_value(part).expect("a part is JSON")["sections"]["cable_cores"][0]["colour"]
                    .clone()
            },
        ),
        (
            &[
                (
                    "colour_profile.csv",
                    "key,voltage_class,function,code\n3,24 VDC,0V,WS\n",
                ),
                (
                    "profiles.csv",
                    "key,profile,name,basis\nc.p,colour,P,company_convention\n",
                ),
            ],
            "colour_profile|3",
            ["code", "WS", "WH"],
            None,
            &|b| {
                let project = (b.records.iter()).find(|r| matches!(r, Record::Project(_)));
                let settings = &serde_json::to_value(project).expect("a record is JSON")["settings"];
                settings["colour_profile"]["rows"][0]["colour"].clone()
            },
        ),
    ];
    for (files, at, [column, alias, code], fix, colour) in places {
        let args = format!("column={column}, alias={alias}, code={code}");
        let b = run_in(&bootstrap_context(), files);
        assert_eq!(
            findings(&b),
            [format!("002 {at} tables-colour-foreign-refused: {args}")]
        );
        assert_eq!(colour(&b), Value::Null, "{at}: the row is dropped");

        let b = lenient(files);
        assert_eq!(
            findings(&b),
            [format!("warning 008 {at} tables-colour-foreign: {args}")]
        );
        assert_eq!(b.report.entries[0].fix, fix, "{at}");
        assert_eq!(colour(&b), json!([{"foreign": alias}]), "{at}: the code is kept");
    }
}

/// A two-chunk cell keeps its IEC chunk, and the fix maps the other; two aliases in one cell are one finding that
/// lists both.
#[test]
fn a_two_chunk_cell_is_kept_lenient_and_maps_both_chunks() {
    let files = [(
        "conductors.csv",
        "key,cable,core,colour\n-1W1:1,-1W1,1,BRWH\n-1W1:2,-1W1,2,WSBR\n",
    )];
    let id = |key| record_id::<Conductor>("conductors", key).to_string();
    let b = lenient(&files);
    assert_eq!(
        findings(&b),
        [
            "warning 008 conductors|-1W1:1 tables-colour-foreign: column=colour, alias=BR, code=BN",
            "warning 008 conductors|-1W1:2 tables-colour-foreign-many: column=colour, pairs=`WS` → `WH`, `BR` → `BN`"
        ]
    );
    assert_eq!(
        record(&b, &id("-1W1:1"))["colour"],
        json!([{"foreign": "BR"}, "WH"])
    );
    let fixes: Vec<_> = b.report.entries.iter().map(|e| e.fix.clone()).collect();
    assert_eq!(
        fixes,
        [
            Some(fix("conductor", &id("-1W1:1"), "colour", "BN", &["BN", "WH"])),
            Some(fix("conductor", &id("-1W1:2"), "colour", "WH, BN", &["WH", "BN"])),
        ]
    );
    assert_eq!(
        findings(&run_in(&context(), &files)),
        [
            "002 conductors|-1W1:1 tables-colour-foreign-refused: column=colour, alias=BR, code=BN",
            "002 conductors|-1W1:2 tables-colour-foreign-many-refused: column=colour, pairs=`WS` → `WH`, `BR` → `BN`"
        ]
    );
}
