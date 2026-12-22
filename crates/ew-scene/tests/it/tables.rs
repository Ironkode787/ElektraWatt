// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `tables` layer of a generated report page: the house table drawn from a
//! [`TableView`], its findings and its place on the sheet.

use std::sync::Arc;

use ew_dl::{Brush, ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_scene::forms::PageBindings;
use ew_scene::page::{FrameView, LayerList, PageFinding, PageKind, PageView, page_display_list, page_scene};
use ew_scene::table::{HEADER_FILL, TableColumn, TableFinding, TableLink, TableRow, TableRowKind, TableView};
use ew_schema::{FormDef, LibCopy, LibDocument};
use ew_text::{builtin, bundled};
use ew_units::Nm;

const FRAME: &str = include_str!("../../../../content/forms/ew.frame.qet-a4-landscape-nogrid.json");
const TITLE_BLOCK: &str = include_str!("../../../../content/forms/ew.titleblock.qet-a4.json");

fn form(text: &str) -> Arc<FormDef> {
    match LibDocument::from_json(text).unwrap() {
        LibDocument::Form(LibCopy { item, .. }) => Arc::new(item),
        _ => panic!("not a form"),
    }
}

/// A generated page with the no-grid frame and the given table.
fn view(table: Option<TableView>) -> PageView {
    PageView {
        page: Id::from_uuid(Uuid::from_u128(0x100)),
        kind: PageKind::Schematic,
        grid: ew_units::Grid::MM4,
        language: None,
        frame: Some(FrameView {
            form: form(FRAME),
            title_block: Some(form(TITLE_BLOCK)),
            bindings: PageBindings::new(),
        }),
        reps: Vec::new(),
        connections: Vec::new(),
        junctions: Vec::new(),
        table,
        embedded: Vec::new(),
        break_marks: Vec::new(),
        valve_glyphs: Vec::new(),
        valve_cells: Vec::new(),
        plug_notes: Vec::new(),
        closed_ports: Vec::new(),
        cp_targets: Vec::new(),
        crossings: Default::default(),
        items: Vec::new(),
        structure_boxes: Vec::new(),
        panel: None,
        strip_tags: Vec::new(),
        knockouts: Vec::new(),
        bridges: Vec::new(),
        draft: Default::default(),
        draft_mark: None,
    }
}

fn table(rows: &[&[&str]]) -> TableView {
    TableView {
        columns: ["Folio", "Title", "Location"]
            .iter()
            .zip([6_342, 13_517, 6_237])
            .map(|(h, weight)| TableColumn {
                header: (*h).to_owned(),
                weight,
            })
            .collect(),
        rows: rows
            .iter()
            .map(|r| TableRow {
                kind: TableRowKind::Data,
                cells: r.iter().map(|c| (*c).to_owned()).collect(),
                links: Vec::new(),
            })
            .collect(),
        ..TableView::default()
    }
}

/// The `tables` layer of a page that carries `t`.
fn drawn(t: TableView) -> LayerList {
    page_display_list(&view(Some(t)), Layer::Tables, bundled(), builtin())
}

fn glyph_texts(list: &ew_dl::DisplayList) -> Vec<String> {
    list.items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(run) => Some(run.text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_layer_is_empty_without_a_table() {
    let l = page_display_list(&view(None), Layer::Tables, bundled(), builtin());
    assert!(l.list.is_empty() && l.findings.is_empty());
}

#[test]
fn the_house_table_has_a_grey_header_a_grid_and_the_texts_in_row_order() {
    let l = drawn(table(&[
        &["1", "Title Page", ""],
        &["2", "Table of Contents 1", "+J-E-2416"],
    ]));
    // Header texts, then the row texts in row order (an empty cell prints nothing).
    assert_eq!(
        glyph_texts(&l.list),
        [
            "Folio",
            "Title",
            "Location",
            "1",
            "Title Page",
            "2",
            "Table of Contents 1",
            "+J-E-2416"
        ]
    );
    assert!(l.findings.is_empty(), "{:?}", l.findings);
    // The header fill comes first, #C0C0C0 and unstroked.
    let ItemKind::Path(fill) = &l.list.items[0].kind else {
        panic!("the header fill comes first")
    };
    assert_eq!(fill.fill, Some(Brush::Solid(HEADER_FILL)));
    assert!(fill.stroke.is_none());
    // The grid: the outline, the 2 separators below the header and the 2 column separators.
    let strokes = l
        .list
        .items
        .iter()
        .filter(|i| matches!(&i.kind, ItemKind::Path(p) if p.stroke.is_some()))
        .count();
    assert_eq!(strokes, 1 + 2 + 2);
}

#[test]
fn the_table_prints_at_the_house_position_on_the_sheet() {
    let v = view(Some(table(&[&["1", "Title Page", ""], &["2", "Contents", ""]])));
    let scene = page_scene(&v, bundled(), builtin());
    let layer = scene.layer(Layer::Tables).expect("the layer");
    let outline = layer
        .items
        .iter()
        .find_map(|i| match &i.kind {
            ItemKind::Path(p) if p.stroke.is_some() => p.path.bounds(),
            _ => None,
        })
        .expect("the outline");
    // The house table: x 16.31 to 277.27 mm, from y 15.01 mm, a header and two rows of 6.52 mm; the frame's
    // page-to-sheet map is inverted, so the printed figures hold to a nanometre or two of rounding.
    let printed = scene.map.apply_rect(outline);
    let close = |a: Nm, nm: i64| (a.0 - nm).abs() <= 3;
    assert!(close(printed.min().x, 16_310_000), "{printed:?}");
    assert!(close(printed.max().x, 277_270_000), "{printed:?}");
    assert!(close(printed.min().y, 15_010_000), "{printed:?}");
    assert!(close(printed.max().y, 15_010_000 + 3 * 6_520_000), "{printed:?}");
}

/// Doc 09 §7 item 5: a text too long for its cell at the smallest size is cut with an ellipsis and reported, so it
/// never prints over the next cell.
#[test]
fn text_that_does_not_fit_is_shrunk_then_cut_and_reported() {
    // Too long for the whole table's width: the room the other columns give is not enough.
    let long = "A description far too long for the narrow location column of the house form, and then some, \
                and then some more, as long as the whole table and longer, so that no room given to it is enough, \
                not even the room of every other column put together";
    let l = drawn(table(&[&["1", "Title", long]]));
    assert!(
        l.findings.iter().any(|f| matches!(
            f,
            PageFinding::Table(TableFinding::Overflow {
                row: Some(0),
                column: 2,
                ..
            })
        )),
        "{:?}",
        l.findings
    );
    let texts = glyph_texts(&l.list);
    assert!(
        texts
            .iter()
            .any(|s| s.starts_with("A description") && s.ends_with('…')),
        "{texts:?}"
    );
}

/// The parts list must not cut a description ("PLC CPU with PROFINET and …") beside columns with room to spare. A text that its column would cut takes the room the others spare: it prints
/// whole, at the full size, and nothing is reported.
#[test]
fn a_text_its_column_would_cut_takes_the_room_the_other_columns_spare() {
    let long = "A description too long for the narrow location column of the house form";
    let l = drawn(table(&[&["1", "Title", long]]));
    assert!(l.findings.is_empty(), "{:?}", l.findings);
    assert!(glyph_texts(&l.list).iter().any(|s| s == long));
}

/// A column takes the width its texts need before any of them shrinks (the terminal diagram shrank its heading
/// "Function text" and a part number beside columns with room to give): a heading and a part number of one's own that
/// would shrink in their narrow columns print at the full size, as every other text of the page does.
#[test]
fn a_text_or_a_heading_its_column_would_shrink_takes_the_room_the_other_columns_spare() {
    let t = TableView {
        columns: [("Strip", 9), ("Function text", 9), ("Part", 9), ("Side 2", 100)]
            .into_iter()
            .map(|(h, weight)| TableColumn {
                header: h.to_owned(),
                weight,
            })
            .collect(),
        rows: vec![TableRow {
            kind: TableRowKind::Data,
            cells: ["-X1", "", "OWN-TRM-6-BU-PE", ""].map(str::to_owned).to_vec(),
            links: Vec::new(),
        }],
        ..TableView::default()
    };
    let l = drawn(t);
    assert!(l.findings.is_empty(), "{:?}", l.findings);
    let sizes: Vec<(String, Nm)> = l
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(run) => Some((run.text.clone(), run.size)),
            _ => None,
        })
        .collect();
    let full = sizes[0].1;
    assert!(sizes.iter().all(|(_, s)| *s == full), "{sizes:?}");
    // The widened column holds the cell's margin on both sides of its text, as a column that was never short does:
    // from the end of "Function text" and of the part number to the start of the next column's heading lie the two
    // margins of the line between them.
    let span = |text: &str| {
        l.list
            .items
            .iter()
            .find_map(|i| match &i.kind {
                ItemKind::Glyphs(r) if r.text == text => Some((
                    r.to_parent(r.layout_box.min()).x.0,
                    r.to_parent(r.layout_box.max()).x.0,
                )),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{text}"))
    };
    let margins = 2 * ew_scene::forms::CELL_PADDING.0;
    for (text, next) in [("Function text", "Part"), ("OWN-TRM-6-BU-PE", "Side 2")] {
        let gap = span(next).0 - span(text).1;
        assert!(
            gap >= margins,
            "{text}: {gap} nm to {next}, the margins {margins} nm"
        );
    }
}

#[test]
fn rows_beyond_the_page_capacity_are_not_drawn_and_are_reported() {
    let rows: Vec<Vec<String>> = (0..26)
        .map(|i| vec![i.to_string(), String::new(), String::new()])
        .collect();
    let refs: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let slices: Vec<&[&str]> = refs.iter().map(Vec::as_slice).collect();
    let l = drawn(table(&slices));
    assert!(
        l.findings.iter().any(|f| matches!(
            f,
            PageFinding::Table(TableFinding::TooManyRows { given: 26, drawn: 23 })
        )),
        "{:?}",
        l.findings
    );
    // The header's three texts and the first column of the 23 rows drawn.
    assert_eq!(glyph_texts(&l.list).len(), 3 + 23);
    // 23 rows fit without a finding.
    let l = drawn(table(&slices[..23]));
    assert!(l.findings.is_empty(), "{:?}", l.findings);
}

#[test]
fn a_note_takes_one_row_and_a_heading_spans_the_columns() {
    let mut t = table(&[]);
    t.note = Some("Not derived yet".to_owned());
    let l = drawn(t);
    assert_eq!(
        glyph_texts(&l.list),
        ["Folio", "Title", "Location", "Not derived yet"]
    );

    let mut t = table(&[&["1", "Title", "+J"]]);
    t.rows.insert(
        0,
        TableRow {
            kind: TableRowKind::Heading,
            cells: vec!["Bridges".to_owned()],
            links: Vec::new(),
        },
    );
    let l = drawn(t);
    assert_eq!(
        glyph_texts(&l.list),
        ["Folio", "Title", "Location", "Bridges", "1", "Title", "+J"]
    );
    // No column separator through the heading row: the outline, 2 row separators and the two column
    // separators in two runs (the header and the data row) each.
    let strokes = l
        .list
        .items
        .iter()
        .filter(|i| matches!(&i.kind, ItemKind::Path(p) if p.stroke.is_some()))
        .count();
    assert_eq!(strokes, 1 + 2 + 2 * 2);
}

#[test]
fn a_linked_cell_carries_a_link_source() {
    let mut t = table(&[&["1", "Title", "+J"]]);
    let d = ew_dl::Destination::Cp(Uuid::from_u128(0x77));
    t.rows[0].links = vec![TableLink::whole(1, d)];
    let l = drawn(t);
    let linked: Vec<&ew_dl::Item> = l
        .list
        .items
        .iter()
        .filter(|i| i.link == Some(ew_dl::Link::Source(d)))
        .collect();
    assert!(!linked.is_empty());
    assert!(linked.iter().all(|i| matches!(i.kind, ItemKind::Glyphs(_))));
}

/// A link with a span is drawn over that span's glyphs only, as an invisible path after the
/// cell's text (the cross-reference item rule); the text itself carries no link. "101, 103" with a link per folio: the
/// first box starts where the text starts, the second ends where it ends, and the two do not overlap.
#[test]
fn a_span_link_covers_its_item_only() {
    let mut t = table(&[&["1", "101, 103", "+J"]]);
    let (d1, d2) = (
        ew_dl::Destination::Representation(Uuid::from_u128(0x101)),
        ew_dl::Destination::Page(Uuid::from_u128(0x103)),
    );
    t.rows[0].links = vec![
        TableLink {
            column: 1,
            span: Some(0..3),
            dest: d1,
            target: false,
        },
        TableLink {
            column: 1,
            span: Some(5..8),
            dest: d2,
            target: false,
        },
    ];
    let l = drawn(t);
    let items = &l.list.items;
    let run = items
        .iter()
        .find(|i| matches!(&i.kind, ItemKind::Glyphs(r) if r.text == "101, 103"))
        .expect("the cell's text");
    assert_eq!(run.link, None);
    let carrier = |d| {
        let found: Vec<&ew_dl::Item> = items
            .iter()
            .filter(|i| i.link == Some(ew_dl::Link::Source(d)))
            .collect();
        assert_eq!(found.len(), 1);
        match &found[0].kind {
            ItemKind::Path(p) if p.stroke.is_none() && p.fill.is_none() => p.path.bounds().unwrap(),
            _ => panic!("not an invisible path"),
        }
    };
    let ItemKind::Glyphs(glyphs) = &run.kind else {
        unreachable!()
    };
    let text = ew_units::Rect::from_points(
        glyphs.to_parent(glyphs.layout_box.min()),
        glyphs.to_parent(glyphs.layout_box.max()),
    );
    let (b1, b2) = (carrier(d1), carrier(d2));
    assert_eq!(b1.min().x, text.min().x);
    assert_eq!(b2.max().x, text.max().x);
    assert!(b1.max().x < b2.min().x);
    // The carriers come after the text items.
    let pos = |pred: &dyn Fn(&ew_dl::Item) -> bool| items.iter().position(pred).unwrap();
    assert!(pos(&|i| i.link == Some(ew_dl::Link::Source(d1))) > pos(&|i| std::ptr::eq(i, run)));
}

/// A cell that shrinks to fit draws its span boxes at the size the text was laid out
/// in. In a table of one column, which no other column gives room to, a folio list wider than the table shrinks; the
/// first span's box starts where the text starts, the last one's ends where it ends, and both run from the shrunk
/// text's ascent to its descent.
#[test]
fn the_span_boxes_of_a_shrunk_cell_follow_the_shrunk_text() {
    let folios = (0..40)
        .map(|i| (101 + 2 * i).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let folios = folios.as_str();
    let mut t = table(&[&[folios]]);
    t.columns.truncate(1);
    let (d1, d2) = (
        ew_dl::Destination::Page(Uuid::from_u128(0x101)),
        ew_dl::Destination::Page(Uuid::from_u128(0x179)),
    );
    let last = folios.len() - 3..folios.len();
    t.rows[0].links = vec![
        TableLink {
            column: 0,
            span: Some(0..3),
            dest: d1,
            target: false,
        },
        TableLink {
            column: 0,
            span: Some(last),
            dest: d2,
            target: false,
        },
    ];
    let l = drawn(t);
    assert!(
        l.findings
            .iter()
            .all(|f| !matches!(f, PageFinding::Table(TableFinding::Overflow { row: Some(0), .. }))),
        "the list fits once shrunk: {:?}",
        l.findings
    );
    let items = &l.list.items;
    let ItemKind::Glyphs(glyphs) = &items
        .iter()
        .find(|i| matches!(&i.kind, ItemKind::Glyphs(r) if r.text == folios))
        .expect("the cell's text")
        .kind
    else {
        unreachable!()
    };
    let header = items
        .iter()
        .find_map(|i| match &i.kind {
            ItemKind::Glyphs(r) if r.text == "Folio" => Some(r.size),
            _ => None,
        })
        .expect("a header in the default size");
    assert!(
        glyphs.size < header,
        "the list shrank: {} < {}",
        glyphs.size.0,
        header.0
    );
    let text = ew_units::Rect::from_points(
        glyphs.to_parent(glyphs.layout_box.min()),
        glyphs.to_parent(glyphs.layout_box.max()),
    );
    let carrier = |d| {
        let found: Vec<ew_units::Rect> = items
            .iter()
            .filter(|i| i.link == Some(ew_dl::Link::Source(d)))
            .map(|i| match &i.kind {
                ItemKind::Path(p) if p.stroke.is_none() && p.fill.is_none() => p.path.bounds().unwrap(),
                _ => panic!("not an invisible path"),
            })
            .collect();
        assert_eq!(found.len(), 1);
        found[0]
    };
    let (b1, b2) = (carrier(d1), carrier(d2));
    assert_eq!(
        (b1.min().x, b1.min().y, b1.max().y),
        (text.min().x, text.min().y, text.max().y)
    );
    assert_eq!(
        (b2.max().x, b2.min().y, b2.max().y),
        (text.max().x, text.min().y, text.max().y)
    );
}
