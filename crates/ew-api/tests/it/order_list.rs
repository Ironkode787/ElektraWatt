// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The order list and the columns the parts lists offer (doc 13 §3.7, FR-REP-025) on the sample: the order list holds
//! the parts summary's rows under a heading per kind of part, then the consumables' under theirs, numbered through; a
//! list that chooses no columns prints what it printed; Counted from says why a quantity is what it is.

use crate::common;

use ew_api::Session;
use ew_api::output::{RowExport, row_export};

/// The cells of a CSV line, a quoted cell whole.
fn cells(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            c => out.last_mut().expect("a cell").push(c),
        }
    }
    out
}

/// The rows of the kind `kind`'s every-column CSV: the header's cells and each row's cells.
fn table(s: &Session, kind: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let csv = row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None)
        .unwrap_or_else(|e| panic!("{kind}: {e}"))
        .csv;
    let mut lines = csv.lines().map(cells);
    let header = lines.next().expect("a header");
    (header, lines.collect())
}

/// The cell of `column` (by its heading) of `row`.
fn cell<'r>(header: &[String], row: &'r [String], column: &str) -> &'r str {
    let at = header
        .iter()
        .position(|h| h == column)
        .unwrap_or_else(|| panic!("no column {column}: {header:?}"));
    &row[at]
}

/// The order list holds every row of the parts summary, then the consumables' rows in their order, numbered 1, 2, …
/// through, each under a heading; the parts are grouped by their kind, the consumables keep their three headings.
#[test]
fn the_order_list_is_the_parts_summary_then_the_consumables_numbered_through() {
    let s = common::sample();
    let (oh, order) = table(&s, "order_list");
    let (sh, summary) = table(&s, "parts_summary");
    let (ch, consumables) = table(&s, "consumables");
    let data = |rows: &[Vec<String>]| -> Vec<Vec<String>> {
        rows.iter().filter(|r| r[0] == "data").cloned().collect()
    };
    let order = data(&order);
    let (summary, consumables) = (data(&summary), data(&consumables));
    assert_eq!(order.len(), summary.len() + consumables.len());
    for (i, row) in order.iter().enumerate() {
        assert_eq!(cell(&oh, row, "Pos"), (i + 1).to_string(), "{row:?}");
    }
    // The parts: the summary's rows, each once, grouped by kind.
    let key = |h: &[String], r: &[String]| {
        (
            cell(h, r, "Part number").to_owned(),
            cell(h, r, "Qty").to_owned(),
            cell(h, r, "Counted from").to_owned(),
        )
    };
    let mut ours: Vec<_> = order[..summary.len()].iter().map(|r| key(&oh, r)).collect();
    let mut theirs: Vec<_> = summary.iter().map(|r| key(&sh, r)).collect();
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs);
    // The consumables: their rows in their order, under their headings.
    let ours: Vec<(String, String)> = order[summary.len()..]
        .iter()
        .map(|r| {
            (
                cell(&oh, r, "Part number").to_owned(),
                cell(&oh, r, "Qty").to_owned(),
            )
        })
        .collect();
    let theirs: Vec<(String, String)> = consumables
        .iter()
        .map(|r| {
            (
                cell(&ch, r, "Part number").to_owned(),
                cell(&ch, r, "Quantity").to_owned(),
            )
        })
        .collect();
    assert_eq!(ours, theirs);
    let categories: Vec<&str> = order[summary.len()..]
        .iter()
        .map(|r| cell(&oh, r, "Category"))
        .collect();
    assert!(
        categories.contains(&"Wire") && categories.contains(&"Markers"),
        "{categories:?}"
    );
    // Every row of one kind of part stands under its kind's heading.
    let rails = order
        .iter()
        .find(|r| cell(&oh, r, "Part number") == "EW-GEN-RAIL-1")
        .expect("the rail's row");
    assert_eq!(cell(&oh, rails, "Category"), "Rails");
}

/// What a quantity is counted from, in the row (doc 13 §3.7's table): the end brackets by the rail groups, the rails
/// summed, a cable by its length, the glands by the cables that leave the cabinet.
#[test]
fn counted_from_says_why_a_quantity_is_what_it_is() {
    let s = common::sample();
    let (h, rows) = table(&s, "parts_summary");
    let counted = |number: &str| {
        let row = rows
            .iter()
            .find(|r| r.get(1).is_some() && cell(&h, r, "Part number") == number)
            .unwrap_or_else(|| panic!("no {number}"));
        cell(&h, row, "Counted from").to_owned()
    };
    assert_eq!(
        counted("EW-GEN-EB-1"),
        "with EW-GEN-TRM-1, per rail group: 4 strips + 4 groups"
    );
    assert_eq!(counted("EW-GEN-RAIL-1"), "2 rails, lengths summed");
    assert_eq!(counted("EW-GEN-CBL-17"), "length of -101W1");
    assert_eq!(counted("EW-GEN-GLD-M20"), "2 cables that leave +CAB");
    assert_eq!(counted("EW-GEN-TRM-1"), "16 tags");
}

/// A list that chooses no columns prints what it printed: the sample's parts list and consumables print none of the
/// columns they now offer; List columns… lists the offered ones after the printed ones, unticked, the order number with
/// the rows that lack it.
#[test]
fn a_list_that_chooses_no_columns_prints_what_it_printed() {
    let s = common::sample();
    let q = s.query();
    let block = |kind: &str| {
        q.report_blocks()
            .iter()
            .find(|(_, b)| b.embedded.is_none() && ew_api::output::block_kind(b) == kind)
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("the sample's {kind}"))
    };
    let shown = |kind: &str| -> Vec<String> {
        let look = s.block_look(block(kind), "en-GB").expect("its look");
        look.columns
            .iter()
            .filter(|c| c.shown)
            .map(|c| c.key.clone())
            .collect()
    };
    assert_eq!(
        shown("parts_summary"),
        [
            "pos",
            "qty",
            "unit",
            "manufacturer",
            "part_number",
            "description",
            "tags",
            "folios"
        ]
    );
    assert_eq!(
        shown("consumables"),
        ["part_number", "description", "for", "quantity", "unit"]
    );
    let look = s.block_look(block("parts_summary"), "en-GB").unwrap();
    let offered: Vec<&str> = look
        .columns
        .iter()
        .filter(|c| !c.shown)
        .map(|c| c.key.as_str())
        .collect();
    assert_eq!(offered, ["order_number", "type", "gtin", "counted"]);
    let note = look
        .columns
        .iter()
        .find(|c| c.key == "order_number")
        .and_then(|c| c.note.as_ref())
        .expect("what the order number holds")
        .to_string();
    assert!(note.contains("Identity"), "{note}");
    // The sample's own order list prints its columns, and the project opens with it.
    let order = s.block_look(block("order_list"), "en-GB").unwrap();
    assert!(order.columns.iter().any(|c| c.key == "counted" && c.shown));
    // Its page shows the headings and prints no Category; its file (Export list…) carries Category to sort by.
    assert!(order.columns.iter().any(|c| c.key == "category" && !c.shown));
    let file = ew_api::output::list_output(
        &q,
        &RowExport::Report,
        Some(&block("order_list").to_string()),
        &ew_api::output::ListFormat::Csv(ew_api::output::CsvOptions::preset(
            ew_api::output::Preset::ExcelEn,
        )),
    )
    .expect("the order list's file");
    let ew_api::output::RowsOutput::Csv(csv) = file.output else {
        panic!("a CSV")
    };
    let header = csv.lines().next().unwrap_or_default();
    assert!(
        header.contains("Counted from") && header.contains("Category"),
        "{header}"
    );
}

/// A part of one's own carries its order number to the lists: chosen in List columns… it prints where the part gives
/// one, and a starter part's cell stays empty (the generic starter parts carry none); the cell links to the part's
/// Order number in Parts.
#[test]
fn an_own_parts_order_number_prints_and_a_starter_parts_cell_is_empty() {
    use ew_ids::Uuid;
    use serde_json::json;
    const STARTER: &str = "d76f5765-c456-5393-935c-4cec32a87b01";
    let item = Uuid::from_u128(0x5b0b);
    let copy = ew_ids::v5::lib_copy_id::<()>(STARTER.parse().unwrap(), item).as_uuid();
    let (project, records, mut lib) = common::sample_records();
    let maker = lib
        .iter()
        .find_map(|d| match d {
            ew_schema::LibDocument::Part(p) if p.item.part_number.as_str() == "EW-GEN-PB-1" => {
                Some(serde_json::to_value(&p.item.manufacturer).unwrap())
            }
            _ => None,
        })
        .expect("the generic maker");
    let mut doc = json!({
        "$k": "part", "id": copy.to_string(), "library_id": STARTER,
        "item_id": item.to_string(), "version": "1.0.0",
        "sha256": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
        "manufacturer": maker, "part_number": "SHOP-PB-1", "description": "Pushbutton of the shop",
        "order_number": "700-2241"
    });
    let hash =
        ew_format::library_copy_hash(&ew_schema::LibDocument::from_value(doc.clone()).unwrap()).unwrap();
    doc["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    lib.push(ew_schema::LibDocument::from_value(doc).unwrap());
    let mut s = common::session_of(project, records, lib);
    let device = s.resolve_reference("-102S1").expect("-102S1");
    s.execute(&ew_api::AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": "device", "targets": [device.to_string()], "path": "parts",
            "value": [{"part": {"copy": copy.to_string()}, "qty": "1"}]}),
    })
    .expect("-102S1 takes the shop's pushbutton");
    let (h, rows) = table(&s, "order_list");
    let number = |part: &str| {
        let row = rows
            .iter()
            .find(|r| r[0] == "data" && cell(&h, r, "Part number") == part)
            .unwrap_or_else(|| panic!("no {part}"));
        cell(&h, row, "Order number").to_owned()
    };
    assert_eq!(number("SHOP-PB-1"), "700-2241");
    assert_eq!(number("EW-GEN-PB-2"), "");
}
