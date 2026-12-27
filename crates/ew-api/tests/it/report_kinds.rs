// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Over the sample: the list kinds `device_list` and `terminal_overview`, the export by kind, the block parameters and
//! the revision overview's changed pages in the CSV.
//!
//! The kind CSVs `tests/expected/kinds/<kind>.csv` of every kind the export derives are written by the export by kind
//! on the sample (`row_export(q, &RowExport::Kind(kind), None)`, what `ew export report --kind <kind> --format csv`
//! prints); `EW_BLESS=1 cargo nextest run -p ew-api --all-features --test it -E 'test(/^report_kinds::/)'` rewrites
//! them. They are the only pin of the rows of each kind on a whole project.
//!
//! What these tests rely on, quoted:
//! - "a strip with no segment representation prints the cell of its `MainRep` ...; a strip with neither prints an
//!   empty cell".
//! - "`RowsError` gains four variants whose `Display` is the text exactly".
//! - "Every registered kind other than `terminal_diagram` exports (the refusal list is closed)".
//! - "`member` = `report block <first folio> params.<key>` ..., `detail` the lane's sentence".
//! - "`row_export` replaces the `pages` cell of every data row of a `revision_overview` row set with it,
//!   for `--block` and `--kind` alike".

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::common;

use ew_api::output::{RowExport, RowsError, page_layer, report_kinds, row_export};
use ew_api::{AnyCommand, CmdError, Session};
use ew_derive::{PageOrder, PageRef, Q};
use ew_dl::{Item, ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_reports::csv::row_texts;
use ew_reports::{BlockRows, Registry, project_rows};
use ew_scene::page::PageFinding;
use ew_scene::table::TableFinding;
use ew_schema::{Record, ReportBlock, ReportKind};
use serde_json::{Value, json};

fn expected_csv(kind: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/expected/kinds")).join(format!("{kind}.csv"))
}

/// The report block printed from `folio`.
fn block_of(q: &Q, folio: u32) -> ReportBlock {
    q.report_blocks()
        .iter()
        .find(|(_, b)| b.first_folio == Some(folio))
        .map(|(_, b)| (**b).clone())
        .unwrap_or_else(|| panic!("no block of {folio}"))
}

fn export(q: &Q, kind: &str) -> ew_api::output::RowsCsv {
    row_export(q, &RowExport::Kind(kind.to_owned()), None).unwrap_or_else(|e| panic!("{kind}: {e}"))
}

/// The cells of a CSV line of the `ew` dialect (no field of these files is quoted with a comma inside, except the
/// quoted ones, which this splitter keeps together).
fn fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// The data lines of a CSV as cells.
fn data(csv: &str) -> Vec<Vec<String>> {
    csv.lines()
        .filter(|l| l.starts_with("data,"))
        .map(fields)
        .collect()
}

/// Each kind CSV equals the export by kind on the sample; twice-run equal. A kind the export derives has its file;
/// a kind the export by kind gives no rows of on the sample has its header only: the enclosure legend and the part data
/// (rows of an embedded block's selection only), the IO-Link port list, the medium overview, the numbering report (the
/// sample has no frozen tag or wire number; `ew-reports`' `numbering_report.rs` holds its rows), the open items and the
/// safety I/O list.
#[test]
fn the_kind_csvs_equal_the_export_by_kind() {
    let s = common::sample();
    let q = s.query();
    // Every kind the export by kind derives on the sample (`terminal_diagram` refuses: it lists one strip).
    let derived: Vec<(&str, ew_api::output::RowsCsv)> = report_kinds()
        .into_iter()
        .filter_map(|k| {
            row_export(&q, &RowExport::Kind(k.to_owned()), None)
                .ok()
                .map(|out| (k, out))
        })
        .collect();
    for (kind, out) in &derived {
        assert_eq!(export(&q, kind).csv, out.csv, "{kind}: twice-run equal");
        let path = expected_csv(kind);
        ew_testdir::compare_or_bless(&path, &out.csv);
    }
}

/// The designations of folio 910's device rows (the device tag overview), in its order.
fn tags_of_910(q: &Q) -> Vec<String> {
    let set = q.get::<BlockRows>(block_of(q, 910).id);
    (0..set.rows.len())
        .map(|i| row_texts(q, &set, i))
        .filter(|r| r[1] == "Device")
        .map(|r| r[0].clone())
        .collect()
}

/// The header and a row per device, the devices of folio 910 in its order, and the rows the sample's
/// script gives.
#[test]
fn the_device_list_lists_the_devices_of_folio_910() {
    let s = common::sample();
    let q = s.query();
    let out = export(&q, "device_list");
    assert_eq!(out.kind, "device_list");
    assert!(out.blocks.is_empty());
    assert_eq!(
        out.csv.lines().next(),
        Some("row,Tag,Function text,Parts,Technical data,Location (+),Main representation")
    );
    let rows = data(&out.csv);
    assert_eq!(out.rows, rows.len());
    let tags: Vec<String> = rows.iter().map(|r| r[1].clone()).collect();
    assert_eq!(tags, tags_of_910(&q));
    let row = |short: &str| -> Vec<String> {
        rows.iter()
            .find(|r| r[1].ends_with(short))
            .unwrap_or_else(|| panic!("no row {short}"))
            .clone()
    };
    let f1 = row("-101F1");
    assert_eq!(
        (f1[1].as_str(), f1[3].as_str(), f1[6].as_str()),
        ("+CAB-101F1", "EW-GEN-MCB-4", "101-E8")
    );
    let k1 = row("-201K1");
    assert_eq!((k1[3].as_str(), k1[6].as_str()), ("EX-VTM-8", "201-E2"));
    let uc1 = row("-UC1");
    assert_eq!((uc1[3].as_str(), uc1[6].as_str()), ("EW-GEN-ENC-1", ""));
    for short in ["-X1011", "-X1021", "-X1031"] {
        assert_eq!(row(short)[3], "", "{short}: no part");
    }
}

/// FR-REP-010: the four strips' rows whole, in `terminal_diagram`'s default strip order (the natural order of the
/// printed tag). Every terminal of the sample is wired: all used.
#[test]
fn the_terminal_overview_lists_the_four_strips() {
    let s = common::sample();
    let q = s.query();
    let out = export(&q, "terminal_overview");
    assert_eq!(
        out.csv.lines().next(),
        Some("row,Strip,Location (+),Terminals,Used,Spare,Other,Parts,Segments")
    );
    let rows: Vec<Vec<String>> = data(&out.csv)
        .into_iter()
        .map(|r| {
            let mut r = r;
            r.remove(2); // the location, asserted below
            r
        })
        .collect();
    let want = |cells: [&str; 8]| cells.iter().map(|c| (*c).to_owned()).collect::<Vec<String>>();
    assert_eq!(
        rows,
        [
            want([
                "data",
                "+CAB-X1011",
                "5",
                "5",
                "0",
                "0",
                "3 \u{d7} EW-GEN-TRM-1, 1 \u{d7} EW-GEN-TRM-1-BU, 1 \u{d7} EW-GEN-TRM-2",
                "101-B2"
            ]),
            want([
                "data",
                "+CAB-X1021",
                "8",
                "8",
                "0",
                "0",
                "8 \u{d7} EW-GEN-TRM-1",
                "102-B4"
            ]),
            want([
                "data",
                "+CAB-X1031",
                "5",
                "5",
                "0",
                "0",
                "3 \u{d7} EW-GEN-TRM-1, 2 \u{d7} EW-GEN-TRM-2",
                "103-F4"
            ]),
            want([
                "data",
                "+CAB-X1041",
                "8",
                "8",
                "0",
                "0",
                "8 \u{d7} EW-GEN-TRM-1",
                "104-F2"
            ]),
        ]
    );
    // the location as `structure_overview` prints it for the strip devices' location
    let locations: Vec<String> = data(&out.csv).into_iter().map(|r| r[2].clone()).collect();
    assert_eq!(locations, ["+CAB", "+CAB", "+CAB", "+CAB"]);
}

/// Per strip, used, spare and other equal the counts of its `terminal_diagram` rows' State column.
#[test]
fn the_counts_agree_with_the_terminal_diagram_states() {
    let s = common::sample();
    let q = s.query();
    let overview = project_rows(&q, &ReportKind::TerminalOverview, None).expect("the overview");
    for (i, row) in overview.rows.iter().enumerate() {
        let strip = row.id.entities().next().expect("the strip");
        let diagram =
            project_rows(&q, &ReportKind::TerminalDiagram, Some(strip)).expect("the strip's diagram");
        let state = diagram.column("state").unwrap();
        let states: Vec<String> = (0..diagram.rows.len())
            .map(|r| row_texts(&q, &diagram, r)[state].clone())
            .collect();
        let count = |f: &dyn Fn(&str) -> bool| states.iter().filter(|s| f(s)).count().to_string();
        let texts = row_texts(&q, &overview, i);
        assert_eq!(texts[2], states.len().to_string(), "terminals");
        assert_eq!(texts[3], count(&|s| s == "used"), "used");
        assert_eq!(texts[4], count(&|s| s == "spare"), "spare");
        assert_eq!(
            texts[5],
            count(&|s| matches!(s, "reserved" | "not fitted" | "unused")),
            "other"
        );
    }
}

fn run(session: &mut Session, name: &str, params: Value) -> ew_api::Receipt {
    let cmd = AnyCommand {
        name: name.into(),
        params: params.clone(),
    };
    match session.execute(&cmd) {
        Err(CmdError::NeedsPreview { .. }) => session.preview(&cmd).and_then(|p| session.commit(p)),
        other => other,
    }
    .unwrap_or_else(|e| panic!("{name} {params}: {e:?}"))
}

/// The device tagged `tag`.
fn device(s: &Session, tag: &str) -> Id<ew_schema::Device> {
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("no device {tag}: {e:?}")),
    )
}

/// A `reserved` terminal counts in Other; renumbering -X1031 to -X1041 (a frozen tag) keeps the row ID.
#[test]
fn a_reserved_terminal_counts_in_other_and_a_renumber_keeps_the_row() {
    let mut s = common::sample();
    let strip = device(&s, "-X1031");
    let row_of = |q: &Q| -> (ew_reports::RowSet, usize) {
        let set = project_rows(q, &ReportKind::TerminalOverview, None).unwrap();
        let i = set
            .rows
            .iter()
            .position(|r| r.id.entities().next() == Some(strip.as_uuid()))
            .expect("the strip's row");
        (set, i)
    };
    let id_before = {
        let q = s.query();
        let (set, i) = row_of(&q);
        set.rows[i].id.clone()
    };
    // the shield terminal of -X1031 made reserved: one used fewer, one other more
    let shield = device(&s, "-X1031:SH");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [shield.to_string()], "path": "state", "value": "reserved"}),
    );
    let q = s.query();
    let (set, i) = row_of(&q);
    let texts = row_texts(&q, &set, i);
    assert_eq!(
        texts[..7],
        [
            "+CAB-X1031",
            "+CAB",
            "5",
            "4",
            "0",
            "1",
            "3 \u{d7} EW-GEN-TRM-1, 2 \u{d7} EW-GEN-TRM-2"
        ]
    );
    drop(q);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [strip.to_string()], "path": "tag.frozen", "value": {"text": "X1041"}}),
    );
    let q = s.query();
    let set = project_rows(&q, &ReportKind::TerminalOverview, None).unwrap();
    let renamed = set
        .rows
        .iter()
        .position(|r| r.id == id_before)
        .expect("the row keeps its ID");
    assert_eq!(row_texts(&q, &set, renamed)[0], "+CAB-X1041");
}

/// The four refusals as `RowsError::to_string()`, whole.
#[test]
fn the_refusals_of_the_export_by_kind() {
    let s = common::sample();
    let q = s.query();
    let kind = |k: &str| RowExport::Kind(k.to_owned());
    assert_eq!(
        row_export(&q, &kind("device_list"), Some("910")).unwrap_err(),
        RowsError::KindAndBlock
    );
    assert_eq!(
        RowsError::KindAndBlock.to_string(),
        "give `--block` or `--kind`, not both"
    );
    assert_eq!(
        RowsError::KindPages.to_string(),
        "`--kind` exports rows: a kind has pages only through a block, use `--block <block> --format pdf`"
    );
    let names: Vec<String> = Registry::builtin().names().map(str::to_owned).collect();
    let e = row_export(&q, &kind("device_lists"), None).unwrap_err();
    assert_eq!(
        e,
        RowsError::UnknownKind("device_lists".to_owned(), names.clone())
    );
    assert_eq!(
        e.to_string(),
        format!(
            "unknown report kind `device_lists`; the kinds of this build are: {}",
            names.join(", ")
        )
    );
    let e = row_export(&q, &kind("terminal_diagram"), None).unwrap_err();
    assert_eq!(e, RowsError::KindOneStrip);
    assert_eq!(
        e.to_string(),
        "`terminal_diagram` lists one strip: use `ew export terminals`"
    );
}

/// Every registered kind but `terminal_diagram` exports a header line without a panic.
#[test]
fn every_registered_kind_but_terminal_diagram_exports() {
    let s = common::sample();
    let q = s.query();
    for name in Registry::builtin().names().filter(|n| *n != "terminal_diagram") {
        let out = export(&q, name);
        assert!(out.csv.starts_with("row,"), "{name}: {}", out.csv);
        assert_eq!(out.kind, name);
        assert_eq!(out.csv.lines().count(), out.rows + 1, "{name}");
    }
}

/// `--kind parts_summary` writes the component-mode rows, the rows of the bill of materials' export.
#[test]
fn the_parts_summary_kind_is_the_component_bom() {
    let s = common::sample();
    let q = s.query();
    let bom = row_export(&q, &RowExport::Bom(ew_api::BomMode::Component), None).expect("the BOM");
    assert_eq!(export(&q, "parts_summary").csv, bom.csv);
}

/// The revision overview's CSV prints the changed pages as folio 911 does; the export by kind writes the same rows.
#[test]
fn the_revision_overview_csv_prints_the_changed_pages() {
    let s = common::sample();
    let q = s.query();
    let by_block = row_export(&q, &RowExport::Report, Some("911")).expect("folio 911's rows");
    let rows = data(&by_block.csv);
    let printed = s.page_list_table("911").expect("folio 911 has a table");
    assert_eq!(rows.len(), printed.rows.len());
    for (row, page) in rows.iter().zip(&printed.rows) {
        assert_eq!(row[1], page.cells[0], "the revision");
        assert_eq!(row.last(), page.cells.last(), "{}: the changed pages", row[1]);
    }
    assert_eq!(export(&q, "revision_overview").csv, by_block.csv);
}

/// The sample with `block` added (a block value no command writes: `params`).
fn sample_with_block(block: ReportBlock) -> Session {
    let (project, mut records, lib) = common::sample_records();
    records.push(Record::ReportBlock(block));
    common::session_of(project, records, lib)
}

/// A `parts_summary` block at folio 960 on folio 901's form with `params` (a block of the sample's data).
fn parts_block(params: Option<Value>) -> ReportBlock {
    let mut block = block_of(&common::sample().query(), 901);
    block.id = Id::from_uuid(ew_ids::Uuid::from_u128(0x5306_0001));
    block.first_folio = Some(960);
    block.source_ref = None;
    block.extra.remove("params");
    if let Some(p) = params {
        block.extra.insert("params".to_owned(), p);
    }
    block
}

/// A `Q` over the session's snapshot without the report engine.
fn plain(s: &Session) -> Q {
    Q::new(&s.world().model)
}

/// The number of rows of a session's derivation of `block`.
fn rows_of(s: &Session, block: Id<ReportBlock>) -> usize {
    plain(s).get::<BlockRows>(block).rows.len()
}

/// `params.mode` "assembly" gives the assembly rows; "Assembly", 3, an undeclared key and a `params` that is not an
/// object give the component rows. (The sample has no assembly, so its assembly rows list the same parts; the mode
/// shows in the assembly mode's Covers column.)
#[test]
fn the_parts_summary_mode_parameter() {
    let component = sample_with_block(parts_block(None));
    let block = parts_block(None).id;
    let component_rows = rows_of(&component, block);
    let assembly = sample_with_block(parts_block(Some(json!({"mode": "assembly"}))));
    {
        let q = plain(&assembly);
        let set = q.get::<BlockRows>(block);
        assert!(set.column("covers").is_some(), "assembly mode's Covers column");
    }
    for params in [
        json!({"mode": "Assembly"}),
        json!({"mode": 3}),
        json!({"modes": "assembly"}),
        json!(["assembly"]),
    ] {
        let s = sample_with_block(parts_block(Some(params.clone())));
        assert_eq!(rows_of(&s, block), component_rows, "{params}: the component rows");
        let q = plain(&s);
        assert!(
            q.get::<BlockRows>(block).column("covers").is_none(),
            "{params}: no Covers column"
        );
    }
}

/// The form and section of folio 910's block (the house table on `ew.frame.qet-a4-landscape-nogrid`).
fn form_of_910(s: &Session) -> (Value, Value) {
    let q = s.query();
    let b = q
        .report_blocks()
        .get(block_of(&q, 910).id)
        .expect("folio 910's block")
        .clone();
    (json!(b.form), json!(b.section))
}

/// The drawn and generated folios in page order, but those of the given blocks' first folios.
fn folios_but(q: &Q, but: &[&str]) -> Vec<String> {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .map(|e| e.folio.clone())
        .filter(|f| !but.iter().any(|b| f == b || f.starts_with(&format!("{b}."))))
        .collect()
}

/// `device_list` and `terminal_overview` blocks made by `report_block.create` at folios 917 and 918
/// paginate with the house layout, no placeholder page and no overflow (no cell below the 1.8 mm floor); the TOC
/// lists them; every other page keeps its folio and order.
#[test]
fn the_list_kinds_paginate_on_the_house_table() {
    let mut s = common::sample();
    // The table of contents grows by the pages it lists, so its own folios are not compared.
    let before = folios_but(&s.query(), &["2"]);
    let (form, section) = form_of_910(&s);
    for (kind, folio, title) in [
        ("device_list", 917, "Device List {n}"),
        ("terminal_overview", 918, "Terminal Overview {n}"),
    ] {
        run(
            &mut s,
            "report_block.create",
            json!({"source": {"kind": kind}, "form": form, "section": section, "first_folio": folio,
                "title": title}),
        );
    }
    let q = s.query();
    assert_eq!(folios_but(&q, &["917", "918", "2"]), before);
    let order = q.get::<PageOrder>(());
    let pages: Vec<(String, PageRef)> = order
        .entries
        .iter()
        .filter(|e| {
            ["917", "918"]
                .iter()
                .any(|b| e.folio == *b || e.folio.starts_with(&format!("{b}.")))
        })
        .map(|e| (e.folio.clone(), e.page))
        .collect();
    let folios: Vec<&str> = pages.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(folios, ["917", "917.1", "917.2", "918"]);
    let page_910 = order
        .entries
        .iter()
        .find(|e| e.folio == "910")
        .expect("folio 910")
        .page;
    let house_sizes = run_sizes(&page_layer(&q, page_910, Layer::Tables).list.items);
    for (folio, page) in &pages {
        assert!(
            order.generated(*page).is_some_and(|g| g.note.is_none()),
            "folio {folio}: a placeholder page"
        );
        let layer = page_layer(&q, *page, Layer::Tables);
        let overflows: Vec<&PageFinding> = layer
            .findings
            .iter()
            .filter(|f| matches!(f, PageFinding::Table(TableFinding::Overflow { .. })))
            .collect();
        assert!(overflows.is_empty(), "folio {folio}: {overflows:?}");
        // no text shrinks: every glyph run prints at a size folio 910's table prints
        let sizes = run_sizes(&layer.list.items);
        assert!(
            sizes.is_subset(&house_sizes),
            "folio {folio}: {sizes:?} against {house_sizes:?}"
        );
    }
    // the TOC lists the new pages
    let toc = q.get::<BlockRows>(block_of(&q, 2).id);
    let listed: Vec<String> = (0..toc.rows.len())
        .map(|i| row_texts(&q, &toc, i)[0].clone())
        .collect();
    for folio in ["917", "917.1", "917.2", "918"] {
        assert!(
            listed.iter().any(|f| f == folio),
            "the TOC lists {folio}: {listed:?}"
        );
    }
}

/// The sizes of the glyph runs of a display list, nested groups included.
fn run_sizes(items: &[Item]) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    for item in items {
        match &item.kind {
            ItemKind::Glyphs(run) => {
                out.insert(run.size.0);
            }
            ItemKind::Group(g) => out.extend(run_sizes(&g.items)),
            _ => {}
        }
    }
    out
}

/// A cable whose cores run either way (the sample's field cable -104W1: the feed to the switch -104B1 on its brown core,
/// the switch's return on its black one) names each of its ends once in the cable overview: from +CAB-X1041 to
/// +FLD-104B1, each with its location since the cable leaves the cabinet, not both at each end.
#[test]
fn a_cable_whose_cores_run_either_way_names_each_end_once() {
    let s = common::sample();
    let q = s.query();
    let out = export(&q, "cable_overview_diagrams");
    let row = data(&out.csv)
        .into_iter()
        .find(|r| r[1] == "-104W1" && r[2] == "EW-GEN-CBL-6")
        .expect("the field cable's row");
    assert_eq!(
        (row[6].as_str(), row[7].as_str()),
        ("+CAB-X1041", "+FLD-104B1"),
        "{row:?}"
    );
}

/// A core that no wire uses is said to be spare where the cable overview lists it: the field cable -104W1's grey and
/// green-yellow cores, beside its brown and black ones that have their ends.
#[test]
fn a_cable_s_unused_cores_are_spare_in_the_cable_overview() {
    let s = common::sample();
    let q = s.query();
    let out = export(&q, "cable_overview_diagrams");
    let cores: Vec<(String, String)> = data(&out.csv)
        .into_iter()
        .filter(|r| r[1] == "-104W1" && r[2].is_empty())
        .map(|r| (r[3].clone(), r[6].clone()))
        .collect();
    let from = |core: &str| cores.iter().find(|(c, _)| c == core).map(|(_, f)| f.as_str());
    assert_eq!(
        (from("GY"), from("GNYE")),
        (Some("spare"), Some("spare")),
        "{cores:?}"
    );
    assert!(from("BN").is_some_and(|f| f != "spare"), "{cores:?}");
}

/// The sample with `change` made to its records.
fn changed_sample(change: impl FnOnce(&mut Vec<Value>)) -> Session {
    let (project, records, lib) = common::sample_records();
    let mut values: Vec<Value> = records
        .iter()
        .map(|r| serde_json::to_value(r).expect("a record"))
        .collect();
    change(&mut values);
    let records = (values.into_iter())
        .map(|v| Record::from_value(v).expect("a record"))
        .collect();
    common::session_of(project, records, lib)
}

/// The record ID of the core `core` of the cable tagged `-<page>W<counter>` in `values`, and of the connection that
/// draws it, if any.
fn core_of(values: &[Value], cable: &str, core: &str) -> (Value, Option<usize>) {
    let s = common::sample();
    let cable = s.resolve_reference(cable).expect("the cable").to_string();
    let conductor = (values.iter())
        .find(|v| v["$k"] == "conductor" && v["cable"] == cable.as_str() && v["core"] == core)
        .unwrap_or_else(|| panic!("no core {core}"))["id"]
        .clone();
    let drawn = (values.iter()).position(|v| v["$k"] == "connection" && v["kind"]["core"] == conductor);
    (conductor, drawn)
}

/// The cells From and To of the core `core` of `cable` in the cable overview.
fn core_ends(s: &Session, cable: &str, core: &str) -> (String, String) {
    let out = export(&s.query(), "cable_overview_diagrams");
    let row = (data(&out.csv).into_iter())
        .find(|r| r[1] == cable && r[2].is_empty() && r[3] == core)
        .unwrap_or_else(|| panic!("{cable} {core}: {}", out.csv));
    (row[6].clone(), row[7].clone())
}

/// The No. column of the wire list.
fn wire_numbers(s: &Session) -> Vec<String> {
    let out = export(&s.query(), "wire_list");
    data(&out.csv).into_iter().map(|r| r[1].clone()).collect()
}

/// The messages of the findings of `rule`, as Messages prints them.
fn messages(s: &Session, rule: &str) -> Vec<String> {
    let q = s.query();
    let found = ew_api::checks::run(&q, &ew_api::checks::FULL, ew_api::checks::CheckMode::Online);
    (found.findings.iter())
        .filter(|f| f.rule == rule)
        .map(|f| f.message())
        .collect()
}

/// A core that closes a ring is no wire, and no spare core either: the cable overview prints the two ends it is drawn
/// between, the end at the cable's From device first, and the warning of the ring names the core. Here the grey core of
/// -104W1 is drawn beside the brown one, the other way round.
#[test]
fn a_core_that_closes_a_ring_has_its_ends_and_is_named() {
    let s = changed_sample(|values| {
        let (_, brown) = core_of(values, "-104W1", "BN");
        let (grey, _) = core_of(values, "-104W1", "GY");
        let mut drawn = values[brown.expect("the brown core is drawn")].clone();
        let id: Uuid = drawn["id"].as_str().and_then(|i| i.parse().ok()).expect("its ID");
        drawn["id"] = json!(Uuid::from_u128(id.as_u128() + 1).to_string());
        drawn["kind"] = json!({ "core": grey });
        let (a, b) = (drawn["a"].clone(), drawn["b"].clone());
        drawn["a"] = b;
        drawn["b"] = a;
        values.push(drawn);
    });
    let brown = core_ends(&s, "-104W1", "BN");
    assert_eq!(core_ends(&s, "-104W1", "GY"), brown);
    assert_eq!(core_ends(&s, "-104W1", "GNYE").0, "spare");
    let ring = messages(&s, "EW-POT-012");
    assert!(ring.iter().any(|m| m.contains("-104W1 GY")), "{ring:?}");
}

/// A shield drawn beside the protective conductor, between the same two points, is a second conductor and no ring: the
/// wire list, the terminal diagram and the cable overview have both, and nothing warns of a ring.
#[test]
fn a_shield_beside_the_protective_conductor_is_a_wire_of_its_own() {
    let s = changed_sample(|values| {
        let (_, earth) = core_of(values, "-103W1", "GNYE");
        let (_, shield) = core_of(values, "-103W1", "SHIELD");
        let (earth, shield) = (earth.expect("drawn"), shield.expect("drawn"));
        for end in ["a", "b"] {
            values[shield][end] = values[earth][end].clone();
        }
    });
    let numbers = wire_numbers(&s);
    for core in ["-103W1 GNYE", "-103W1 SHIELD"] {
        assert!(numbers.iter().any(|n| n == core), "{core}: {numbers:?}");
    }
    assert_eq!(core_ends(&s, "-103W1", "SHIELD"), core_ends(&s, "-103W1", "GNYE"));
    let strip = s.resolve_reference("-X1031").expect("-X1031");
    let q = s.query();
    let rows = project_rows(&q, &ReportKind::TerminalDiagram, Some(strip)).expect("the strip's diagram");
    let texts: Vec<String> = (0..rows.rows.len())
        .flat_map(|i| row_texts(&q, &rows, i))
        .collect();
    for via in ["via -103W1 GNYE", "via -103W1 SHIELD"] {
        assert!(texts.iter().any(|t| t.contains(via)), "{via}: {texts:?}");
    }
    assert_eq!(messages(&s, "EW-POT-012"), Vec::<String>::new());
}

/// A core is named the same in Messages as in the wire list: its cable, a space and the core.
#[test]
fn a_core_is_named_the_same_in_messages_and_lists() {
    let s = changed_sample(|values| {
        let (brown, _) = core_of(values, "-103W1", "BN");
        let core = values.iter_mut().find(|v| v["id"] == brown).expect("the core");
        core["colour"] = json!(["XX"]);
    });
    assert!(wire_numbers(&s).iter().any(|n| n == "-103W1 BN"));
    let colour = messages(&s, "EW-CORE-031");
    assert!(
        colour
            .iter()
            .any(|m| m.contains(" of core -103W1 BN is not valid.")),
        "{colour:?}"
    );
}

/// Behind a main switch, a breaker or a contact the potential overview says of a potential what its Properties say: the
/// type and the voltage that flow to it.
#[test]
fn the_potential_overview_says_what_properties_say_behind_a_breaker() {
    let s = common::sample();
    let q = s.query();
    let rows = project_rows(&q, &ReportKind::PotentialOverview, None).expect("the kind");
    let column = |key: &str| rows.column(key).expect("the column");
    let (name, kind, voltage) = (column("potential"), column("kind"), column("voltage"));
    let mut checked = Vec::new();
    for (i, row) in rows.rows.iter().enumerate() {
        let cells = row_texts(&q, &rows, i);
        if !["24V/102F1:2", "1L1", "1L1/101F1:2", "I1.1"].contains(&cells[name].as_str()) {
            continue;
        }
        let Some(ew_reports::RowKey::Entity(record)) = row.id.0.first() else {
            panic!("{:?}", row.id);
        };
        let sheet = s.property_sheet(&[*record]);
        let property = |key: &str| {
            let row = (sheet.sections.iter().flat_map(|s| &s.rows)).find(|r| r.key == key);
            match row.map(|r| &r.value) {
                Some(ew_api::output::RowValue::One { text, .. }) => text.clone(),
                _ => String::new(),
            }
        };
        // Properties holds the type as it is stored; the list prints its code.
        let typed: ew_schema::PotentialType =
            serde_json::from_value(json!(property("potential_def/ptype"))).expect("a type");
        assert_eq!(
            (cells[kind].as_str(), cells[voltage].clone()),
            (
                ew_derive::potential_type_code(&typed).expect("a code"),
                property("potential_def/voltage")
            ),
            "{}",
            cells[name]
        );
        checked.push((cells[name].clone(), cells[voltage].clone()));
    }
    assert!(
        checked.iter().any(|(n, v)| n == "24V/102F1:2" && v == "24 V DC"),
        "{checked:?}"
    );
    assert_eq!(checked.len(), 4, "{checked:?}");
}

/// A bridge that passes terminals (doc 08 §6.5): the sample's BR1 over -X1021 1 to 4 drawn again as one bridge from
/// 1 to 4. The terminal diagram says "BR1 passes" on 2 and 3, the wire list's bridge row and the assembly list name
/// what it joins and passes, and the assembly list its poles, its places and where it makes no contact.
#[test]
fn a_bridge_that_passes_terminals_says_so_on_the_papers() {
    let mut s = Session::new(common::sample().world().model.clone(), Default::default());
    let (connections, first, last) = {
        let q = s.query();
        let (_, _, g) = ew_derive::bridge_groups(&q)
            .into_iter()
            .find(|(l, _, _)| l == "BR1")
            .expect("BR1");
        assert_eq!(g.terminals.len(), 4, "BR1 joins four terminals");
        let end = |t: Id<ew_schema::Device>| -> Value {
            g.connections
                .iter()
                .filter_map(|c| q.connections().get(*c))
                .flat_map(|c| [c.a.clone(), c.b.clone()])
                .find_map(|e| match e {
                    ew_schema::Endpoint::Cp(f, i)
                        if q.functions().get(f).and_then(|f| f.device) == Some(t) =>
                    {
                        Some(json!({"cp": {"function": f.to_string(), "idx": i}}))
                    }
                    _ => None,
                })
                .expect("a bridge end")
        };
        let kind =
            serde_json::to_value(&q.connections().get(g.connections[0]).expect("a bridge").kind).unwrap();
        let targets: Vec<Value> = g
            .connections
            .iter()
            .map(|c| json!({"kind": "connection", "id": c.to_string()}))
            .collect();
        ((targets, kind), end(g.terminals[0]), end(g.terminals[3]))
    };
    let ((targets, kind), first, last) = (connections, first, last);
    for cmd in [
        AnyCommand {
            name: "edit.delete".into(),
            params: json!({ "targets": targets }),
        },
        AnyCommand {
            name: "connection.draw".into(),
            params: json!({ "a": first, "b": last, "kind": kind }),
        },
    ] {
        s.execute(&cmd).unwrap_or_else(|e| panic!("{}: {e}", cmd.name));
    }
    let q = s.query();
    let diagram = row_export(&q, &RowExport::Terminals { strip: None }, None)
        .expect("the terminal diagram")
        .csv;
    let passed: Vec<&str> = diagram.lines().filter(|l| l.contains("BR1 passes")).collect();
    assert_eq!(passed.len(), 2, "{diagram}");
    let wires = export(&q, "wire_list").csv;
    assert!(wires.contains("terminals 1 and 4, over 2, 3"), "{wires}");
    let assembly = export(&q, "assembly_list").csv;
    assert!(assembly.contains("1 and 4, over 2, 3"), "{assembly}");
    assert!(
        assembly.contains("2 poles in 4 places · no contact at 2, 3"),
        "{assembly}"
    );
}
