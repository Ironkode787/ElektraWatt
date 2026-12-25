// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Memory of the CSV path (doc 14 §11): cells are spans into the input, the cell budget refuses a table that
//! would cost too much, and the project ID of the context is checked against the one the tables derive.

use crate::common;

use ew_ids::Id;
use ew_import_tables::csv::{self, TableLimits};
use ew_import_tables::{TablesImporter, bootstrap_context, ids};
use ew_interop_api::{ImportError, ImportMode, Limits};

/// A table of 1,024 columns: header `key,c1,…,c1023`, then `rows` rows of a short key and only commas, so every
/// cell is one input byte.
fn comma_table(rows: usize) -> String {
    let mut text = String::from("key");
    for c in 1..1_024 {
        text.push_str(&format!(",c{c}"));
    }
    text.push('\n');
    let commas = ",".repeat(1_023);
    for r in 0..rows {
        text.push_str(&format!("k{r:04}{commas}\n"));
    }
    text
}

/// Every cell of a comma-heavy table is an 8-byte span and costs at least one input byte, so the table's storage is
/// at most 9 times the input and a little.
#[test]
fn a_comma_heavy_table_stays_within_the_memory_bound() {
    let text = comma_table(64);
    let len = text.len();
    let t = csv::parse(text.as_bytes(), &TableLimits::default()).unwrap();
    assert_eq!((t.row_count(), t.column_count()), (64, 1_024));
    assert_eq!(t.cell(text.as_bytes(), 63, 0), "k0063");
    assert_eq!(t.cell(text.as_bytes(), 63, 1_023), "");
    let accounted = t.accounted_bytes();
    assert!(
        accounted <= 9 * len + 64 * 1024,
        "{accounted} bytes accounted for {len} input bytes"
    );
}

/// The shipped bootstrap runs under the preset for table files, strict, for no project yet; a single table has bounds of
/// its own.
#[test]
fn the_bootstrap_runs_strict_under_its_own_limits() {
    let ctx = bootstrap_context();
    assert_eq!(ctx.limits, Limits::bootstrap_tables());
    assert_eq!(ctx.mode, ImportMode::Strict);
    assert_eq!(ctx.project, Id::from_uuid(ew_ids::Uuid::nil()));
    let table = TableLimits {
        max_file_bytes: 16 * 1024 * 1024,
        max_rows: 1_000_000,
        max_columns: 1_024,
        max_cell_bytes: 32 * 1024,
        max_cells: 4_000_000,
    };
    assert_eq!(TableLimits::default(), table);
}

/// The importer reads its tables under its own limits and turns each of them into `LimitExceeded` with the limit's
/// name.
#[test]
fn the_importer_refuses_a_table_above_a_limit() {
    let d = TableLimits::default();
    for (limits, said) in [
        (
            TableLimits { max_cells: 3, ..d },
            "cell-count, file=project.csv, limit=3",
        ),
        (
            TableLimits { max_rows: 0, ..d },
            "row-count, file=project.csv, limit=0",
        ),
        (
            TableLimits { max_columns: 1, ..d },
            "column-count, file=project.csv, limit=1",
        ),
        (
            TableLimits {
                max_cell_bytes: 17,
                ..d
            },
            "cell-size, file=project.csv, limit=17",
        ),
        (
            TableLimits {
                max_file_bytes: 16,
                ..d
            },
            "file-size, file=project.csv, limit=16",
        ),
    ] {
        let importer = TablesImporter::new(common::library()).with_limits(limits);
        let r = importer.import(
            &common::inputs(&[("project.csv", common::PROJECT_CSV)]),
            &common::context(),
        );
        match r {
            Err(ImportError::LimitExceeded { say }) => {
                assert_eq!(say.to_string(), format!("refused-limit-of: limit_what={said}"));
            }
            other => panic!("{said}: {other:?}"),
        }
    }
}

fn import_into(project: Id<ew_schema::Project>) -> Result<(), ImportError> {
    let mut ctx = common::context();
    ctx.project = project;
    let inputs = common::inputs(&[("project.csv", common::PROJECT_CSV)]);
    TablesImporter::new(common::library())
        .import(&inputs, &ctx)
        .map(|_| ())
}

/// `ctx.project` must be nil or the derived ID.
#[test]
fn ctx_project_must_be_nil_or_the_derived_id() {
    let derived = ids::project_id("J-E-2416");
    import_into(Id::from_uuid(ew_ids::Uuid::nil())).expect("nil is accepted");
    import_into(derived).expect("the derived ID is accepted");

    let other = Id::from_uuid(ew_ids::Uuid::from_u128(0x1234));
    assert_ne!(other, derived);
    match import_into(other) {
        Err(ImportError::Malformed { say, line }) => {
            assert_eq!(line, Some(2));
            assert_eq!(say.kind, "refused-tables-project-mismatch");
            let arg = |name: &str| match say.arg(name) {
                Some(ew_interop_api::Arg::Text(t)) => t.clone(),
                other => panic!("{name}: {other:?}"),
            };
            assert_eq!(arg("context"), other.to_string());
            assert_eq!(arg("project"), derived.to_string());
            assert_eq!(arg("key"), "J-E-2416");
        }
        r => panic!("{r:?}"),
    }
}
