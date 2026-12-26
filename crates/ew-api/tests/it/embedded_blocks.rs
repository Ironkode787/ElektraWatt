// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embedded report blocks drawn through one path, on the sample project as 0.3.0 held it: its legend a box on the panel
//! page 902 (`common::sample_records_with_legend_box`), and blocks
//! a test adds to the sample's records (a PART DATA box on 902; a wire list, a block of a newer source and three
//! linking kinds on 101).
//!
//! - `part_data_on_902_lists_the_enclosure_and_the_plate_under_its_title`
//! - `a_kind_without_a_layout_draws_its_printed_columns_and_reports_the_rows_it_cannot_hold`,
//!   `a_block_whose_rows_do_not_derive_draws_its_reason`, `the_tables_layer_does_not_depend_on_record_order`
//! - `the_legend_exports_through_the_named_block_path_and_no_default_export_changes`
//! - `an_embedded_block_draws_no_back_links`
//! - `the_cover_tables_print_the_profiles_rows_in_their_tables`
//! - `part_data_lists_an_assemblys_configurations_and_the_parts_list_its_configured_row`
//!
//! How a boxed table fills its flow columns, reports the rows beyond its capacity and draws PART DATA's order codes is
//! `ew-scene`'s `embedded.rs`; the legend's rows are `ew-derive`'s `layout_bom.rs` and `ew-reports`'
//! `enclosure_legend.rs`. Every page's bytes are the expected files of `page_output`.

use crate::common;

use ew_api::Session;
use ew_api::output::{RowExport, page_layer, page_view, row_export};
use ew_derive::{PageOrder, PageRef, Q};
use ew_dl::{DisplayList, ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_reports::BlockRows;
use ew_reports::RowKind;
use ew_reports::render::{RenderOptions, render};
use ew_scene::embedded::{EmbeddedContent, EmbeddedTable};
use ew_scene::forms::SheetMap;
use ew_scene::page::PageFinding;
use ew_scene::table::TableFinding;
use ew_scene::table::TableLink;
use ew_schema::{Bounds, Page, Record, ReportBlock, ReportKind, ReportSource};
use ew_units::{Nm, Pt2, Rect};
use serde_json::json;

/// The frame form's page-to-sheet map (the QET frames of the sample's pages).
const SHEET: SheetMap = SheetMap {
    scale_ppb: 986_282_578,
    offset: Pt2 {
        x: Nm(9_790_000),
        y: Nm(9_790_000),
    },
};

fn drawn(q: &Q, folio: &str) -> PageRef {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == folio)
        .map(|e| e.page)
        .unwrap_or_else(|| panic!("no folio {folio}"))
}

fn texts(list: &DisplayList) -> Vec<String> {
    list.items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(run) => Some(run.text.clone()),
            _ => None,
        })
        .collect()
}

/// The tables layer of a folio: its texts and findings.
fn tables(q: &Q, folio: &str) -> (Vec<String>, Vec<PageFinding>) {
    let l = page_layer(q, drawn(q, folio), Layer::Tables);
    (texts(&l.list), l.findings.clone())
}

/// A page rectangle from printed hundredths of a millimetre.
fn printed_rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Bounds {
    let p = |x: i64, y: i64| SHEET.unapply(Pt2::new(Nm(x * 10_000), Nm(y * 10_000)));
    Bounds(Rect::from_points(p(x0, y0), p(x1, y1)))
}

/// The sample's one embedded block: the enclosure legend on 902.
fn legend(records: &[Record]) -> ReportBlock {
    records
        .iter()
        .find_map(|r| match r {
            Record::ReportBlock(b) if b.embedded.is_some() => Some(b.clone()),
            _ => None,
        })
        .expect("the sample's legend")
}

/// The ID of folio `folio`'s page among the records.
fn page_id(records: &[Record], folio: u32) -> Id<Page> {
    records
        .iter()
        .find_map(|r| match r {
            Record::Page(p) if p.folio.number == folio => Some(p.id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("folio {folio}"))
}

/// A block of the legend's form with its own ID, source, page and rect, and the kind's own columns and title.
fn fixture_block(
    records: &[Record],
    n: u128,
    source: ReportSource,
    page: Id<Page>,
    rect: Bounds,
) -> ReportBlock {
    let mut b = legend(records);
    b.id = Id::from_uuid(Uuid::from_u128(0x4b42_0000 + n));
    b.source = source;
    b.columns = Vec::new();
    b.sort = Vec::new();
    b.group = None;
    b.title = Default::default();
    b.source_ref = None;
    let embed = b.embedded.as_mut().expect("embedded");
    embed.page = page;
    embed.rect = rect;
    b
}

/// A session over the sample's records, `edit` applied first.
fn sample_with(edit: impl FnOnce(&mut Vec<Record>)) -> Session {
    let (project, mut records, lib) = common::sample_records_with_legend_box();
    edit(&mut records);
    common::session_of(project, records, lib)
}

/// A PART DATA box on the panel page 902 lists exactly the enclosure's and the plate's parts, EW-GEN-ENC-1 and
/// EW-GEN-PLT-1 (no carrier line), under the title "PART DATA" (the source through the surface view). It stands in
/// place of the legend, whose rows the sample's box does not hold.
#[test]
fn part_data_on_902_lists_the_enclosure_and_the_plate_under_its_title() {
    let s = sample_with(|records| {
        let legend = legend(records);
        let rect = legend.embedded.as_ref().unwrap().rect;
        let page = legend.embedded.as_ref().unwrap().page;
        let part_data = fixture_block(records, 3, ReportSource::Kind(ReportKind::PartData), page, rect);
        records.retain(|r| !matches!(r, Record::ReportBlock(b) if b.id == legend.id));
        records.push(Record::ReportBlock(part_data));
    });
    let q = s.query();
    let (texts, findings) = tables(&q, "902");
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(texts, ["PART DATA", "EW-GEN-ENC-1", "EW-GEN-PLT-1"]);
}

/// `ew export report --block <the legend's ID> --format csv` writes a header and every row of the legend, all
/// of them, whatever its box draws (the named-block path); the default blocks of `bom`, `cables`, `wires` and
/// `terminals` are not embedded blocks.
#[test]
fn the_legend_exports_through_the_named_block_path_and_no_default_export_changes() {
    let s = common::sample_with_legend_box();
    let q = s.query();
    let (_, records, _) = common::sample_records_with_legend_box();
    let legend = legend(&records);
    let out = row_export(&q, &RowExport::Report, Some(&legend.id.to_string())).expect("the legend's rows");
    assert_eq!(out.rows, q.get::<BlockRows>(legend.id).rows.len());
    assert_eq!(out.kind, "enclosure_legend");
    assert_eq!(out.blocks, [legend.id.to_string()]);
    assert_eq!(out.csv.lines().count(), out.rows + 1);
    let header = out.csv.lines().next().expect("a header");
    assert!(header.starts_with("row,Pos,DT,"), "{header}");
    // The legend's first rows: the enclosure and its plate.
    let lines: Vec<&str> = out.csv.lines().collect();
    assert!(lines[1].starts_with("data,1,+CAB-UC1,"), "{}", lines[1]);
    assert!(lines[2].starts_with("data,2,+CAB-UC1-U1,"), "{}", lines[2]);
    for what in [
        RowExport::Bom(ew_api::BomMode::Component),
        RowExport::Cables,
        RowExport::Wires,
        RowExport::Terminals { strip: None },
    ] {
        let out = row_export(&q, &what, None).expect("a default block");
        assert!(
            !out.blocks.contains(&legend.id.to_string()),
            "{what:?}: {:?}",
            out.blocks
        );
    }
}

/// A `wire_list` block (a kind that declares no layout) embedded on schematic page 101 draws the columns a page of the
/// list prints (`ReportKindDef::printed`, doc 09 §3.8) under a header row, the rows its rect holds, and reports the
/// rest.
#[test]
fn a_kind_without_a_layout_draws_its_printed_columns_and_reports_the_rows_it_cannot_hold() {
    let id = Id::from_uuid(Uuid::from_u128(0x4b42_0001));
    let s = sample_with(|records| {
        // 16.31–277.27 × 20.00–88.00 mm printed: 68 mm hold ten rows of 6.52 mm, a header and nine data rows.
        let wires = fixture_block(
            records,
            1,
            ReportSource::Kind(ReportKind::WireList),
            page_id(records, 101),
            printed_rect(1_631, 2_000, 27_727, 8_800),
        );
        records.push(Record::ReportBlock(wires));
    });
    let q = s.query();
    let set = q.get::<BlockRows>(id);
    let printed = ew_reports::Registry::builtin()
        .get(&ReportKind::WireList)
        .and_then(|k| k.printed())
        .expect("the wire list's printed columns");
    let labels: Vec<String> = (printed.iter())
        .filter_map(|k| set.column(k))
        .map(|i| set.columns[i].english().to_owned())
        .collect();
    assert!(
        set.rows.len() > 9,
        "the wire list has more rows than the rect holds"
    );
    let (texts, findings) = tables(&q, "101");
    // The header's texts are the labels, a long one cut as a cell is.
    let cut = |drawn: &str, full: &str| {
        drawn == full || (drawn.ends_with('…') && full.starts_with(drawn.trim_end_matches('…')))
    };
    for (drawn, label) in texts.iter().zip(&labels) {
        assert!(cut(drawn, label), "{drawn} for {label}");
    }
    assert_eq!(
        findings[0],
        PageFinding::Table(TableFinding::TooManyRows {
            given: set.rows.len(),
            drawn: 9
        })
    );
    // The printed columns at weight 1 leave the longest wire-list texts too wide: they shrink, are cut with an ellipsis at
    // the smallest size and reported (never printed over the next cell), and only the header and the nine drawn rows
    // report.
    for f in &findings[1..] {
        match f {
            PageFinding::Table(TableFinding::Overflow { row, text, .. }) => {
                assert!(row.is_none_or(|r| r < 9), "{f:?}");
                assert!(
                    texts
                        .iter()
                        .any(|t| t.ends_with('…') && text.starts_with(t.trim_end_matches('…'))),
                    "{text} is drawn cut"
                );
            }
            other => panic!("{other:?}"),
        }
    }
}

/// A block whose rows do not derive draws its reason.
#[test]
fn a_block_whose_rows_do_not_derive_draws_its_reason() {
    let s = sample_with(|records| {
        let newer = fixture_block(
            records,
            2,
            ReportSource::Unknown(json!({"newer": {}})),
            page_id(records, 101),
            printed_rect(1_631, 2_000, 27_727, 4_000),
        );
        records.push(Record::ReportBlock(newer));
    });
    let q = s.query();
    let (texts, findings) = tables(&q, "101");
    assert!(findings.is_empty(), "{findings:?}");
    assert_eq!(
        texts,
        ["Not computed: this list is not available in this version"]
    );
}

/// The tables layer of the page with the embedded legend does not depend on the record order.
#[test]
fn the_tables_layer_does_not_depend_on_record_order() {
    let a = common::sample_with_legend_box();
    let b = sample_with(|records| records.reverse());
    let (qa, qb) = (a.query(), b.query());
    let (la, lb) = (
        page_layer(&qa, drawn(&qa, "902"), Layer::Tables),
        page_layer(&qb, drawn(&qb, "902"), Layer::Tables),
    );
    assert!(!la.list.items.is_empty(), "the legend is drawn");
    assert_eq!(*la.list, *lb.list);
    assert_eq!(la.findings, lb.findings);
}

/// An embedded block draws no back-links. `parts_summary`, `toc` and
/// `structure_overview` blocks embedded on 101 have rows that link (their generated pages draw those links), and their
/// boxes on 101 draw none.
#[test]
fn an_embedded_block_draws_no_back_links() {
    let kinds = [
        ReportKind::PartsSummary,
        ReportKind::Toc,
        ReportKind::StructureOverview,
    ];
    let ids: Vec<Id<ReportBlock>> = (0..3u128)
        .map(|n| Id::from_uuid(Uuid::from_u128(0x4b42_0000 + 10 + n)))
        .collect();
    let s = sample_with(|records| {
        let page = page_id(records, 101);
        let blocks: Vec<ReportBlock> = kinds
            .iter()
            .zip(0i64..)
            .map(|(kind, n)| {
                let y = 2_000 + 3_000 * n;
                fixture_block(
                    records,
                    10 + u128::try_from(n).expect("a small index"),
                    ReportSource::Kind(kind.clone()),
                    page,
                    printed_rect(1_631, y, 27_727, y + 2_800),
                )
            })
            .collect();
        records.extend(blocks.into_iter().map(Record::ReportBlock));
    });
    let q = s.query();
    for (id, kind) in ids.iter().zip(&kinds) {
        let set = q.get::<BlockRows>(*id);
        assert!(
            set.rows.iter().any(|r| !r.links.is_empty()),
            "{kind:?}'s rows link"
        );
    }
    let entry = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "101")
        .expect("folio 101")
        .clone();
    let view = page_view(&q, &entry);
    let tables: Vec<&EmbeddedTable> = view
        .embedded
        .iter()
        .filter_map(|e| match &e.content {
            EmbeddedContent::Table(t) => Some(t),
            EmbeddedContent::Cover(_) => None,
        })
        .collect();
    let titles: Vec<&str> = tables.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    let links: Vec<(&str, &[TableLink])> = tables
        .iter()
        .flat_map(|t| t.rows.iter().map(|r| (t.title.as_str(), r.links.as_slice())))
        .filter(|(_, links)| !links.is_empty())
        .collect();
    assert_eq!(links, []);
}

/// The cover tables (`profile_tables`) embedded on the title page: the block's rows go to their tables by the block's
/// `table` column, the colour table under its four column labels with the profile's basis as its caption, the control
/// and the mains sizes as colour and size, and the note. The sample's title page has no such block; the test adds one.
#[test]
fn the_cover_tables_print_the_profiles_rows_in_their_tables() {
    let id = Id::from_uuid(Uuid::from_u128(0x4b42_0000 + 20));
    let s = sample_with(|records| {
        let page = page_id(records, 1);
        let block = fixture_block(
            records,
            20,
            ReportSource::Kind(ReportKind::ProfileTables),
            page,
            printed_rect(1_631, 2_000, 27_727, 18_000),
        );
        records.push(Record::ReportBlock(block));
    });
    let q = s.query();
    let set = q.get::<BlockRows>(id);
    assert!(set.is_derived());
    let opts = RenderOptions::default();
    let cell = |row: &ew_reports::Row, key: &str| {
        set.column(key)
            .and_then(|i| row.cells.get(i))
            .map(|c| render(&q, c, &opts))
            .unwrap_or_default()
    };
    let rows_of = |table: &str, keys: &[&str]| -> Vec<Vec<String>> {
        set.rows
            .iter()
            .filter(|r| r.kind == RowKind::Data && cell(r, "table") == table)
            .map(|r| keys.iter().map(|k| cell(r, k)).collect())
            .collect()
    };
    let colours = rows_of(
        "colours",
        &["voltage_class", "function", "potential_type", "colour"],
    );
    let control = rows_of("control", &["colour", "size"]);
    let mains = rows_of("mains", &["colour", "size"]);
    assert!(
        !colours.is_empty() && !control.is_empty() && !mains.is_empty(),
        "the sample has a colour and a size profile"
    );
    let entry = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "1")
        .expect("folio 1")
        .clone();
    let view = page_view(&q, &entry);
    let covers: Vec<_> = view
        .embedded
        .iter()
        .filter_map(|e| match &e.content {
            EmbeddedContent::Cover(c) => Some(c),
            EmbeddedContent::Table(_) => None,
        })
        .collect();
    let [cover] = covers.as_slice() else {
        panic!("one cover on folio 1: {}", covers.len())
    };
    assert_eq!(
        cover.colours.header,
        ["Voltage class", "Function", "Potential type", "Colour"]
    );
    assert_eq!(cover.colours.rows, colours);
    assert_eq!(cover.control.rows, control);
    assert_eq!(cover.mains.rows, mains);
    for title in [&cover.colours.title, &cover.control.title, &cover.mains.title] {
        assert!(!title.is_empty(), "every table has its title");
    }
}

/// PART DATA of an assembly with configurations (doc 11 §5.5 step 6, D-36), embedded on the pneumatics page 201. The
/// set-up gives the valve terminal -201K1 two configurations: the first without a label, on the terminal's own part
/// EX-VTM-8 and covering its four valves; the second labelled "Valve block", with an order code and no part. The
/// box lists the terminal's two configurations (its label, else "Order Code n"; the configured part's maker, part
/// number and description, else the order code alone) and no row of a valve: the valves drawn on 201 stand for their
/// root, the terminal. The parts list in assembly mode prints the configured row as "A<pos>" with the four valves in
/// its Covers.
#[test]
fn part_data_lists_an_assemblys_configurations_and_the_parts_list_its_configured_row() {
    let (project, records, lib) = common::sample_records_with_legend_box();
    let mut values: Vec<serde_json::Value> = records
        .iter()
        .map(|r| serde_json::to_value(r).expect("a record serialises"))
        .collect();
    let terminal = values
        .iter()
        .position(|v| v["$k"] == "device" && v["plc_station"]["role"] == "valve_terminal")
        .expect("the sample's valve terminal");
    let terminal_id = values[terminal]["id"].as_str().unwrap().to_owned();
    let mut valves: Vec<String> = values
        .iter()
        // Its valves, not its input module.
        .filter(|v| {
            v["$k"] == "device" && v["parent"] == terminal_id.as_str() && v.get("plc_module").is_none()
        })
        .map(|v| v["id"].as_str().unwrap().to_owned())
        .collect();
    valves.sort();
    assert_eq!(valves.len(), 4, "the terminal's four valves");
    let copy = values[terminal]["parts"][0]["part"]["copy"].clone();
    values[terminal]["assembly"] = json!({"configs": [
        {"order_code": "VT-1", "part": {"copy": copy}, "covers": valves},
        {"label": {"en-GB": "Valve block"}, "order_code": "VT-BLOCK-2"},
    ]});
    let mut records: Vec<Record> = values
        .into_iter()
        .map(|v| Record::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}")))
        .collect();
    let block = fixture_block(
        &records,
        21,
        ReportSource::Kind(ReportKind::PartData),
        page_id(&records, 201),
        printed_rect(1_631, 2_000, 27_727, 6_000),
    );
    let block_id = block.id;
    records.push(Record::ReportBlock(block));
    let s = common::session_of(project, records, lib);
    let q = s.query();
    let opts = RenderOptions::default();
    let printed =
        |row: &ew_reports::Row| -> Vec<String> { row.cells.iter().map(|c| render(&q, c, &opts)).collect() };
    let source = |row: &ew_reports::Row| -> Vec<String> {
        row.sources.iter().map(|s| s.as_uuid().to_string()).collect()
    };

    let set = q.get::<BlockRows>(block_id);
    assert!(set.is_derived());
    let of_terminal: Vec<Vec<String>> = set
        .rows
        .iter()
        .filter(|r| source(r) == [terminal_id.clone()])
        .map(printed)
        .collect();
    assert_eq!(
        of_terminal,
        [
            [
                "Order Code 1",
                "Example",
                "EX-VTM-8",
                "Valve terminal with PROFIBUS DP bus node, 4 to 8 valve positions, 2 outputs each"
            ],
            ["Valve block", "", "VT-BLOCK-2", ""],
        ]
    );
    assert!(
        set.rows
            .iter()
            .all(|r| !source(r).iter().any(|s| valves.contains(s))),
        "no row of a valve: they stand for their root"
    );

    let parts = ew_reports::kinds::PartsSummary.rows_in_mode(&q, ew_derive::BomMode::Assembly);
    let covers = parts.column("covers").expect("assembly mode's Covers column");
    let configured: Vec<&ew_reports::Row> = parts
        .rows
        .iter()
        .filter(|r| printed(r)[0].starts_with('A'))
        .collect();
    let [row] = configured.as_slice() else {
        panic!("one configured row: {configured:#?}")
    };
    assert!(
        printed(row).contains(&"EX-VTM-8".to_owned()),
        "{:?}",
        printed(row)
    );
    let ew_reports::Cell::Range(covered) = &row.cells[covers] else {
        panic!("the Covers cell is a range: {:?}", row.cells[covers])
    };
    let mut covered: Vec<String> = covered.iter().map(|d| d.as_uuid().to_string()).collect();
    covered.sort();
    assert_eq!(covered, valves);
}

#[test]
fn profile_tables_also_renders_as_a_standalone_page_oriented_block() {
    use ew_api::AnyCommand;
    use serde_json::Value;

    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    let repo = common::repo();
    let parse = |rel: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(repo.join(rel)).unwrap()).unwrap()
    };
    let nogrid = parse("content/forms/ew.frame.qet-a4-landscape-nogrid.json");
    let title_block = parse("content/forms/ew.titleblock.qet-a4.json");
    let receipt = s
        .execute(&AnyCommand {
            name: "report_block.create".into(),
            params: json!({
                "source": {"kind": "profile_tables"},
                "form": nogrid["id"],
                "form_copies": [nogrid, title_block],
                "first_folio": 920,
                "title": "Wire Colour & Size Standards {n}",
            }),
        })
        .expect("report_block.create for profile_tables");
    let block_id: Id<ReportBlock> = receipt.outcome.primary.expect("block").1.cast();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let entries: Vec<_> = order
        .entries
        .iter()
        .filter(|e| matches!(e.page, PageRef::Generated { block, .. } if block == block_id))
        .cloned()
        .collect();
    assert_eq!(
        entries.len(),
        1,
        "profile_tables fits on one page on A4 landscape"
    );
    assert_eq!(entries[0].folio, "920");
    let view = page_view(&q, &entries[0]);
    assert!(
        view.table.is_none(),
        "compact cover layout renders instead of TableView"
    );
    let [embed] = view.embedded.as_slice() else {
        panic!(
            "expected single embedded view on generated page: {:?}",
            view.embedded
        );
    };
    let EmbeddedContent::Cover(cover) = &embed.content else {
        panic!("expected Cover embedded content: {:?}", embed.content);
    };
    assert!(
        cover.show_note,
        "standalone cover layout places the note inside ListArea"
    );
    assert_eq!(cover.colours.title, "WIRE COLOURS");
    assert_eq!(cover.control.title, "WIRE SIZES: CONTROL CIRCUITS");
    assert_eq!(cover.mains.title, "WIRE SIZES: MAINS CIRCUITS");
    assert!(cover.note.is_some());
    assert!(
        cover
            .control
            .rows
            .iter()
            .any(|r| r.len() >= 2 && r[0] == "Dark Blue" && r[1] == "0.75 mm²"),
        "control size row rendered cleanly: {:?}",
        cover.control.rows
    );
}

/// A content file of the repository as JSON.
fn content(rel: &str) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(common::repo().join(rel)).unwrap()).unwrap()
}

/// A `profile_tables` block on pages of its own from folio 920, on the no-grid frame (the grid frame held as well).
fn wire_table_page(s: &mut Session) -> Id<ReportBlock> {
    let nogrid = content("content/forms/ew.frame.qet-a4-landscape-nogrid.json");
    let grid = content("content/forms/ew.frame.qet-a4-landscape-grid.json");
    let title_block = content("content/forms/ew.titleblock.qet-a4.json");
    let receipt = common::run_cmd(
        s,
        "report_block.create",
        json!({
            "source": {"kind": "profile_tables"},
            "form": nogrid["id"],
            "form_copies": [nogrid, grid, title_block],
            "first_folio": 920,
            "title": "Wire colours and sizes",
        }),
    );
    receipt.outcome.primary.expect("block").1.cast()
}

/// Where a project holds two wire colour and size tables, its table is the first in page order, whichever was made
/// first: Wire colours and sizes… goes to that page.
#[test]
fn the_wire_tables_place_is_the_first_in_page_order() {
    // The sample with its profiles and without its own table, which the two made here take the place of.
    let (project, mut records, lib) = common::sample_records();
    records.retain(
        |r| !matches!(r, Record::ReportBlock(b) if b.source == ReportSource::Kind(ReportKind::ProfileTables)),
    );
    let mut s = common::session_of(project, records, lib);
    let nogrid = content("content/forms/ew.frame.qet-a4-landscape-nogrid.json");
    let title_block = content("content/forms/ew.titleblock.qet-a4.json");
    let copies = json!([nogrid, title_block]);
    for (folio, copies) in [(920, copies), (3, json!([]))] {
        common::run_cmd(
            &mut s,
            "report_block.create",
            json!({
                "source": {"kind": "profile_tables"},
                "form": nogrid["id"],
                "form_copies": copies,
                "first_folio": folio,
                "title": "Wire colours and sizes",
            }),
        );
    }
    assert_eq!(
        ew_api::output::profile_table_place(&s.query()),
        Some(("3".to_owned(), false))
    );
}

/// The first page of `block` in the cover's arrangement: its one embedded view.
fn generated_cover(s: &Session, block: Id<ReportBlock>) -> ew_scene::embedded::EmbeddedView {
    let page = PageRef::Generated { block, index: 0 };
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let entry = order
        .entries
        .iter()
        .find(|e| e.page == page)
        .expect("the block's page");
    let view = page_view(&q, entry);
    let [embed] = view.embedded.as_slice() else {
        panic!(
            "the block prints as one page in the cover's arrangement: {:?}",
            view.embedded
        );
    };
    embed.clone()
}

/// The generated cover of a `profile_tables` page is a memo (`GeneratedCoverOf`): a change of the colour profile (its
/// rows), of the block's form (the list area it fills) and of the page's content (a legend under the table) each give
/// a new view.
#[test]
fn the_generated_cover_follows_its_profile_its_form_and_its_content() {
    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    let block = wire_table_page(&mut s);
    let first = generated_cover(&s, block);

    let iec = content("content/profiles/colour/ew.colour.iec60445-installation.json");
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({"member": "colour_profile", "value": iec}),
    );
    let after_profile = generated_cover(&s, block);
    assert_ne!(after_profile, first, "a new colour profile gives new rows");
    let EmbeddedContent::Cover(rows) = &after_profile.content else {
        panic!("a cover: {:?}", after_profile.content);
    };
    assert!(
        rows.colours.rows.iter().flatten().any(|c| c == "Brown"),
        "the IEC 60445 rows: {:?}",
        rows.colours.rows
    );

    let target = [block.as_uuid().to_string()];
    let grid = content("content/forms/ew.frame.qet-a4-landscape-grid.json");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "report_block", "targets": target, "path": "form", "value": grid["id"]}),
    );
    let after_form = generated_cover(&s, block);
    assert_ne!(
        after_form.rect, after_profile.rect,
        "another form gives another list area"
    );

    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "report_block", "targets": target, "path": "legend", "value": "Our wires"}),
    );
    let after_legend = generated_cover(&s, block);
    assert_ne!(
        after_legend.rect, after_form.rect,
        "a legend under the table takes room from it"
    );
}

/// A project that prints in Dutch prints the company colour profile's groups, functions and colour names in Dutch:
/// the profile carries them, and the wizard's example reads the same words from it.
#[test]
fn a_dutch_project_prints_the_company_profiles_rows_in_dutch() {
    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({"member": "languages", "value": {"source": "nl-NL", "date": "iso8601"}}),
    );
    let block = wire_table_page(&mut s);
    let view = generated_cover(&s, block);
    let EmbeddedContent::Cover(rows) = &view.content else {
        panic!("a cover: {:?}", view.content);
    };
    let cells: Vec<&str> = rows.colours.rows.iter().flatten().map(String::as_str).collect();
    for dutch in [
        "Analoge signalen",
        "Positief",
        "Neutraal",
        "Donkerblauw",
        "Geel / Groen",
    ] {
        assert!(cells.contains(&dutch), "{dutch} in {cells:?}");
    }
    for english in [
        "Analogue Signals",
        "Positive",
        "Neutral",
        "Dark Blue",
        "Yellow / Green",
    ] {
        assert!(!cells.contains(&english), "{english} in {cells:?}");
    }
}

/// The wire colour and size table goes on the cover page clear of every cell of the cover's form (the sample's cover);
/// a cover whose form fills its drawing area, as a person's own form may, leaves no room, so the cover is not offered
/// and the table goes on a page of its own.
#[test]
fn the_cover_table_stands_clear_of_the_covers_cells_and_a_full_cover_has_no_room() {
    let (project, records, mut lib) = common::sample_records();
    let cover_of = |s: &Session| {
        let q = s.query();
        let (cover, _) = ew_api::output::cover_page_info(&q).expect("the sample's cover page");
        let cover = Id::from_uuid(cover);
        let form = ew_derive::page_frame_form(&q, &PageRef::Drawn(cover)).expect("the cover's form");
        let cells: Vec<Rect> = q
            .forms()
            .get(form)
            .expect("the cover's form copy")
            .item
            .cells
            .iter()
            .map(|c| c.rect.0)
            .collect();
        (form, ew_api::output::cover_table_rect(&q, cover), cells)
    };
    let (form, rect, cells) = cover_of(&common::session_of(project.clone(), records.clone(), lib.clone()));
    let [[x0, y0], [x1, y1]] = rect.expect("room on the sample's cover");
    assert!(!cells.is_empty(), "the sample's cover form has cells");
    for cell in &cells {
        let apart =
            x1 <= cell.min().x.0 || cell.max().x.0 <= x0 || y1 <= cell.min().y.0 || cell.max().y.0 <= y0;
        assert!(apart, "the table {rect:?} stands clear of the cell {cell:?}");
    }

    for doc in &mut lib {
        if let ew_schema::LibDocument::Form(copy) = doc
            && copy.id == form
        {
            let mut full = copy.item.cells[0].clone();
            full.rect.0 = Rect::from_points(
                Pt2::new(Nm(0), Nm(0)),
                Pt2::new(Nm(1_000_000_000), Nm(1_000_000_000)),
            );
            copy.item.cells.push(full);
        }
    }
    let (_, rect, _) = cover_of(&common::session_of(project, records, lib));
    assert_eq!(
        rect, None,
        "a cover form that fills its drawing area leaves no room"
    );
}
