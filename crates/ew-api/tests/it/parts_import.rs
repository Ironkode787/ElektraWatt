// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The test tables' parts table (`fixtures/tables/`) read through `read_parts_tables` and dispatched as `parts.import`
//! into a new project: a part copy per row, project-local, the starter FnDefs resolved; a second import skips
//! every key; the picker lists the parts with a function template.

use std::path::Path;

use ew_api::import::{ImportError, PartsReadError, read_parts_tables};
use ew_api::{AnyCommand, Session, SessionOptions};

fn session() -> Session {
    let project = serde_json::from_str(
        r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#,
    )
    .unwrap();
    let mut s = Session::from_records(project, [], [], SessionOptions::default()).unwrap();
    s.execute(&AnyCommand {
        name: "page.create".into(),
        params: serde_json::json!({"number": 1, "title": "Cover"}),
    })
    .unwrap();
    s
}

fn table_parts() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tables/parts.csv")
}

fn import(s: &mut Session) -> ew_api::Receipt {
    let parts = read_parts_tables(&table_parts(), s).expect("the parts table reads");
    assert_eq!(parts.source, "parts.csv");
    assert_eq!(parts.siblings.len(), 4, "every sibling table lies beside it");
    let preview = s
        .preview_with(&parts.params(), ew_api::Submit::from(ew_api::Origin::Gui))
        .unwrap();
    s.commit(preview).unwrap()
}

#[test]
fn the_parts_table_imports_into_a_new_project_once() {
    let mut s = session();
    let r = import(&mut s);
    let rows = ew_testdir::table_rows("parts.csv");
    assert_eq!(r.outcome.counts.map(|c| (c.created, c.skipped)), Some((rows, 0)));
    assert_eq!(s.query().parts().iter().count(), rows);
    let r = import(&mut s);
    assert_eq!(r.outcome.counts.map(|c| (c.created, c.skipped)), Some((0, rows)));
    assert_eq!(s.query().parts().iter().count(), rows);
    let folio = s.page_labels().first().cloned().unwrap();
    let cat = s.place_catalogue(&folio).expect("a drawn page");
    assert!(
        !cat.parts.is_empty(),
        "the picker lists the parts with a template"
    );
    // The embedded parts, then the starter parts the project does not hold, each by
    // maker then part number.
    let order: Vec<(bool, &str, &str)> = cat
        .parts
        .iter()
        .map(|p| {
            (
                p.library.is_some(),
                p.manufacturer.as_str(),
                p.part_number.as_str(),
            )
        })
        .collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(
        order, sorted,
        "the embedded first, then maker, then part-number order"
    );
    assert!(cat.parts.iter().any(|p| p.library.is_none()), "embedded rows");
    assert!(cat.parts.iter().any(|p| p.library.is_some()), "library rows");
}

#[test]
fn a_parts_table_above_the_size_limit_is_refused_before_it_is_read() {
    let dir = ew_testdir::Tmp::new("ew-parts-limit");
    let path = dir.join("parts.csv");
    let limit = ew_import_tables::TableLimits::default().max_file_bytes;
    let file = std::fs::File::create(&path).unwrap();
    file.set_len(limit + 1).unwrap();
    drop(file);
    let result = read_parts_tables(&path, &session());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        matches!(
            result,
            Err(PartsReadError::Import(ImportError::LimitExceeded { .. }))
        ),
        "{result:?}"
    );
}

/// A cell of a parts table that a spreadsheet wrote with its accent as a character of its own comes in composed
/// (FT-2543): the part copy holds the composed text and none of the decomposed.
#[test]
fn a_decomposed_cell_of_a_parts_table_comes_in_composed() {
    let dir = ew_testdir::Tmp::new("ew-parts-nfc");
    let plain_path = table_parts();
    let tables = plain_path.parent().unwrap();
    for file in [
        "parts.csv",
        "part_cps.csv",
        "part_templates.csv",
        "cable_cores.csv",
        "part_plc.csv",
    ] {
        let mut text = std::fs::read_to_string(tables.join(file)).unwrap();
        if file == "parts.csv" {
            text = text.replacen(
                "Miniature circuit breaker 1P+N",
                "Miniature circuit breaker 1P+N Cafe\u{301}",
                1,
            );
        }
        std::fs::write(dir.join(file), text).unwrap();
    }
    let read = read_parts_tables(&dir.join("parts.csv"), &session());
    std::fs::remove_dir_all(&dir).unwrap();
    let copies = serde_json::to_string(&read.expect("the tables read").copies).unwrap();
    assert!(
        copies.contains("1P+N Caf\u{e9}") && !copies.contains('\u{301}'),
        "the composed text"
    );
}

/// A `parts.csv` and sibling tables that a spreadsheet saved with a byte-order mark import the same copies
/// as the tables without it, through the user's path (`read_parts_tables`, which `parts.import` and `ew import parts`
/// both call); the bootstrap's own reader stays strict.
#[test]
fn a_bom_prefixed_parts_table_imports_the_same_copies() {
    let dir = ew_testdir::Tmp::new("ew-parts-bom");
    let plain_path = table_parts();
    let tables = plain_path.parent().unwrap();
    for file in [
        "parts.csv",
        "part_cps.csv",
        "part_templates.csv",
        "cable_cores.csv",
        "part_plc.csv",
    ] {
        let text = std::fs::read_to_string(tables.join(file)).unwrap();
        assert!(!text.starts_with('\u{feff}'), "{file} has no BOM of its own");
        std::fs::write(dir.join(file), format!("\u{feff}{text}")).unwrap();
    }
    let s = session();
    let plain = read_parts_tables(&plain_path, &s).expect("the tables read");
    let marked = read_parts_tables(&dir.join("parts.csv"), &s);
    std::fs::remove_dir_all(&dir).unwrap();
    let marked = marked.expect("the BOM-prefixed tables read");
    assert_eq!(marked.siblings, plain.siblings);
    assert_eq!(marked.copies.len(), ew_testdir::table_rows("parts.csv"));
    assert_eq!(marked.copies, plain.copies, "the same part copies");
    // The bootstrap's reader keeps refusing the mark.
    let strict = ew_import_tables::csv::parse(
        "\u{feff}a\n".as_bytes(),
        &ew_import_tables::TableLimits::default(),
    );
    assert!(strict.is_err(), "ew_import_tables stays strict");
    // And `parts.import` commits them like the plain ones.
    let mut s = session();
    let preview = s
        .preview_with(&marked.params(), ew_api::Submit::from(ew_api::Origin::Gui))
        .unwrap();
    let r = s.commit(preview).unwrap();
    let rows = ew_testdir::table_rows("parts.csv");
    assert_eq!(r.outcome.counts.map(|c| (c.created, c.skipped)), Some((rows, 0)));
}
