// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page output of the sample project: page display lists and the PDF of every folio of `page_order`, through the
//! session's export job (`ew_api::output`: the product's page views and one memoised `page_display_list` family per
//! layer; `page_output/view.rs` keeps the test-only loading). The written PDF's frame, structure, text layer and
//! determinism are `pdf_output.rs`'.

// Test target: the bless flag and diagnostic counters (EW_*) only choose whether a committed file is rewritten or a line is printed; the compared result never depends on them.
#![allow(clippy::disallowed_methods)]

use crate::{pdf_read, pdf_support, view};
use std::sync::Arc;

use ew_dl::{DisplayList, ItemKind, Layer};
use ew_export::{Parallelism, PdfDate, PdfOptions, PdfPage, pdf};
use ew_ids::{Id, Uuid};
use ew_scene::page::{
    ConnectionView, PageFinding, PageKind, PageScene, PageView, RepView, page_display_list, page_scene,
};
use serde_json::json;

use pdf_support::{pdf_options, pdf_pages};
use view::{ViewedPage, builtin_symbol, destination, fonts, page_views, sample_session};

/// The export job's page scene, assembled from the memoised layer families, equals `ew-scene`'s page scene over
/// the full view on every page: every layer of the page's kind, the geometry, the findings and the sheet. So the
/// partial view of each layer reads everything its layer draws.
#[test]
fn the_memoised_layers_equal_the_scene_of_the_full_view_on_every_page() {
    let s = sample_session(None);
    let q = s.query();
    let order = q.get::<ew_derive::PageOrder>(());
    assert!(!order.entries.is_empty());
    for entry in &order.entries {
        let job = ew_api::output::page_scene(&q, entry);
        let full = page_scene(
            &ew_api::output::page_view(&q, entry),
            ew_text::bundled(),
            &ew_api::output::text_style_table(&q),
        );
        assert!(job == full, "folio {}: the job's scene differs", entry.folio);
    }
    // A second pass reads the layers from the memo store: the same values.
    let q2 = s.query();
    for entry in &order.entries {
        assert!(
            ew_api::output::page_scene(&q2, entry) == ew_api::output::page_scene(&q, entry),
            "folio {}",
            entry.folio
        );
    }
}

/// `--pages`: folio labels and ranges in page order, each page once; a partial export prints the links to pages
/// it does not hold as plain text (FR-OUT-020).
#[test]
fn a_page_selection_exports_those_folios_in_page_order() {
    use ew_api::output::{ExportOptions, PageSelection};
    let s = sample_session(None);
    let options = |spec: &str| ExportOptions {
        pages: PageSelection::parse(spec).expect("a selection"),
        ..ExportOptions::default()
    };
    let pages = s
        .export_pages(&options("101-105,1,103"))
        .expect("the selection exports");
    let labels: Vec<&str> = pages.pages.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["1", "101", "102", "103", "104", "105"]);
    let all = s
        .export_pages(&ExportOptions::default())
        .expect("everything exports");
    assert_ne!(pages.options.document_id, all.options.document_id);
    let pdf = s.export_pdf(&options("101-103")).expect("a partial PDF");
    assert_eq!(pdf.pages, 3);
    assert!(pdf.report.plain_text_links > 0, "{:?}", pdf.report);
    for bad in ["106", "105-101", "x-y"] {
        assert!(
            matches!(
                s.export_pages(&options(bad)),
                Err(ew_api::output::OutputError::Selection(_))
            ),
            "{bad}"
        );
    }
}

/// The link boxes of a cross-reference list (the contactor -102Q1's coil lists its contacts on 102 and 103) cover
/// their own item's glyph span: each lies inside the text's own box, they are disjoint and ordered in reading order.
#[test]
fn the_items_of_a_cross_reference_list_have_disjoint_ordered_link_boxes() {
    with_pages(|pages| {
        let mut lists = 0;
        for g in pages {
            let scene = page_scene(&g.view, ew_text::bundled(), ew_text::builtin());
            let Some((_, labels)) = scene.layers.iter().find(|(l, _)| *l == Layer::Labels) else {
                continue;
            };
            let sheet: DisplayList = scene.map.apply_display_list(labels, Some(&scene.geometry));
            // Consecutive link carriers of one entity are the items of one text.
            let mut groups: Vec<Vec<ew_units::Rect>> = Vec::new();
            let mut last = None;
            for item in &sheet.items {
                let ItemKind::Path(_) = &item.kind else {
                    last = None;
                    continue;
                };
                if !matches!(item.link, Some(ew_dl::Link::Source(_))) {
                    last = None;
                    continue;
                }
                let bounds = DisplayList {
                    items: vec![item.clone()],
                }
                .bounds()
                .expect("a link box has points");
                if last == Some(item.entity) {
                    groups.last_mut().unwrap().push(bounds);
                } else {
                    groups.push(vec![bounds]);
                    last = Some(item.entity);
                }
            }
            for group in groups.iter().filter(|g| g.len() > 1) {
                lists += 1;
                // Reading order: along one line, or one item under the other.
                for w in group.windows(2) {
                    assert!(
                        w[0].max().x < w[1].min().x || w[0].max().y <= w[1].min().y,
                        "folio {}: boxes overlap or are out of order: {w:?}",
                        g.entry.folio
                    );
                }
            }
        }
        // The main lists with more than one item: the contactor's.
        assert!(lists >= 1, "{lists}");
    });
}

fn with_pages(f: impl FnOnce(&[ViewedPage])) {
    let s = sample_session(None);
    let q = s.query();
    f(&page_views(&q));
}

fn folio<'a>(pages: &'a [ViewedPage], folio: &str) -> &'a ViewedPage {
    pages
        .iter()
        .find(|g| g.entry.folio == folio)
        .expect("the folio exists")
}

/// Paths and glyph runs of a display list, groups included.
fn count(list: &DisplayList) -> (usize, usize) {
    fn go(items: &[ew_dl::Item], paths: &mut usize, runs: &mut usize) {
        for i in items {
            match &i.kind {
                ItemKind::Path(_) => *paths += 1,
                ItemKind::Glyphs(_) => *runs += 1,
                ItemKind::Group(g) => go(&g.items, paths, runs),
                _ => {}
            }
        }
    }
    let (mut paths, mut runs) = (0, 0);
    go(&list.items, &mut paths, &mut runs);
    (paths, runs)
}

/// Observed counts of the frame layer of folio 101, derived in the test below.
const FRAME_PATHS: usize = 38;
const FRAME_RUNS: usize = 40;

#[test]
fn the_frame_layer_of_folio_101_has_the_items_the_frame_rules_give() {
    with_pages(|pages| {
        let v = &folio(pages, "101").view;
        let scene = page_scene(v, ew_text::bundled(), ew_text::builtin());
        let (paths, runs) = count(scene.layer(Layer::Frame).unwrap());
        // Frame rules of `forms/mod.rs`: outer rectangle 1, title-block separator 1, 2 header-band lines,
        // 16 column ticks and 7 row ticks = 27 paths; grid labels 17 columns + 8 rows = 25 runs. Title
        // block (`ew.titleblock.qet-a4`): 11 line graphics = 11 paths, and 18 text cells of which 15 print
        // text (the logo and revision cells are not bound yet, and the sample's open revision names no author:
        // those print nothing) = 15 runs.
        // Total: 27 + 11 = 38 paths and 25 + 15 = 40 runs.

        assert_eq!(
            (paths, runs),
            (FRAME_PATHS, FRAME_RUNS),
            "frame layer of folio 101"
        );
        // The frame reads only the frame: a wire edit never rebuilds the title block.
        let mut bare = v.clone();
        bare.reps.clear();
        bare.connections.clear();
        bare.junctions.clear();
        let bare = page_display_list(&bare, Layer::Frame, ew_text::bundled(), ew_text::builtin());
        assert!(bare.list == **scene.layer(Layer::Frame).unwrap());
    });
}

#[test]
fn the_display_lists_do_not_depend_on_the_order_of_the_view_records() {
    with_pages(|pages| {
        for g in pages {
            let mut r = g.view.clone();
            r.reps.reverse();
            r.connections.reverse();
            r.junctions.reverse();
            for &layer in g.view.kind.layers() {
                let a = page_display_list(&g.view, layer, ew_text::bundled(), ew_text::builtin());
                let b = page_display_list(&r, layer, ew_text::bundled(), ew_text::builtin());
                assert!(a == b, "folio {} layer {}", g.entry.folio, layer.name());
            }
        }
    });
}

fn uuid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// The hyphenated text of [`uuid`], the form of a record's ID member.
fn uid(n: u128) -> String {
    uuid(n).hyphenated().to_string()
}

/// A page of 100 terminals and 10 050 connections between pseudo-random CPs (50 with unknown ends).
fn hostile_view() -> PageView {
    let symbol = builtin_symbol("ew.iec.terminal@qet10").expect("the terminal symbol");
    let page = Id::from_uuid(uuid(0xAA));
    let mut reps = Vec::new();
    for i in 0..100u128 {
        let (col, row) = (i64::try_from(i % 10).unwrap(), i64::try_from(i / 10).unwrap());
        let (x, y) = ((col * 25 + 15) * 1_000_000, (row * 18 + 25) * 1_000_000);
        let rep = serde_json::from_value(json!({
            "id": uid(0x1000 + i),
            "functions": [uid(0x2000 + i)],
            "page": uid(0xAA),
            "symbol": symbol.id.as_uuid().hyphenated().to_string(),
            "pos": [x, y],
        }))
        .expect("a representation record");
        reps.push(RepView {
            rep: Arc::new(rep),
            symbol: Some(symbol.def.clone()),
            terminal: false,
            slots: Vec::new(),
            terminals: Vec::new(),
            pins: Vec::new(),
        });
    }
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move |m: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % m
    };
    let mut connections = Vec::new();
    for i in 0..10_050u128 {
        let mut end = || (0x2000 + u128::from(next(100)), next(2));
        let (mut a, mut b) = (end(), end());
        if i >= 10_000 {
            // Unresolvable: a function no representation draws.
            b.0 = 0x9000 + i;
        }
        if a == b {
            a.1 = 1 - a.1;
        }
        let c = serde_json::from_value(json!({
            "id": uid(0x10_0000 + i),
            "a": {"cp": [uid(a.0), a.1]},
            "b": {"cp": [uid(b.0), b.1]},
            "page": uid(0xAA),
        }))
        .expect("a connection record");
        connections.push(ConnectionView {
            connection: Arc::new(c),
            marker: None,
            number: None,
            joint: false,
        });
    }
    PageView {
        page,
        kind: PageKind::Schematic,
        grid: ew_units::Grid::MM4,
        language: None,
        frame: None,
        reps,
        connections,
        junctions: Vec::new(),
        table: None,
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

#[test]
fn a_hostile_page_renders_and_exports_without_panic() {
    let view = hostile_view();
    let scene: PageScene = page_scene(&view, ew_text::bundled(), ew_text::builtin());
    let unresolved = scene
        .findings
        .iter()
        .filter(|f| matches!(f, PageFinding::UnresolvedEnd { .. }))
        .count();
    assert_eq!(unresolved, 50);
    let wires = count(scene.layer(Layer::Wires).unwrap()).0;
    assert_eq!(
        unresolved + wires,
        10_050,
        "every connection is drawn or reported"
    );
    assert_eq!(wires, 10_000, "{wires} wire paths");
    let list = scene.sheet_list();
    let f = fonts();
    let sheet = ew_render_cpu::SheetSize {
        width: scene.sheet_width,
        height: scene.sheet_height,
    };
    let options = ew_render_cpu::RenderOptions {
        dpi: 72,
        ..Default::default()
    };
    ew_render_cpu::render(&list, sheet, &options, &f, None).expect("the hostile page renders");
    let page = PdfPage {
        destination: ew_dl::Destination::Page(uuid(0xAA)),
        label: "1".to_owned(),
        title: "hostile".to_owned(),
        section: None,
        width: scene.sheet_width,
        height: scene.sheet_height,
        content: list,
        placement: None,
    };
    let options = PdfOptions::new(PdfDate::ymd(2000, 1, 1));
    let out = pdf(&[page], &options, &f, None).expect("the hostile PDF is written");
    assert!(out.bytes.starts_with(b"%PDF-"));
}

/// The operands of every `w` (line width) operator in the content streams of a PDF: each stream is
/// inflated (krilla compresses content and font streams with Flate); streams that do not inflate to ASCII
/// (fonts) are skipped.
fn pdf_line_widths(bytes: &[u8]) -> Vec<f64> {
    use std::io::Read;
    let mut out = Vec::new();
    let mut rest = bytes;
    while let Some(start) = find(rest, b"stream") {
        let body = &rest[start + b"stream".len()..];
        let body = body
            .strip_prefix(b"\r\n")
            .or_else(|| body.strip_prefix(b"\n"))
            .unwrap_or(body);
        let Some(end) = find(body, b"endstream") else {
            break;
        };
        let mut inflated = Vec::new();
        if flate2::read::ZlibDecoder::new(&body[..end])
            .read_to_end(&mut inflated)
            .is_ok()
            && inflated.is_ascii()
        {
            let text = String::from_utf8(inflated).expect("ASCII");
            let tokens: Vec<&str> = text.split_ascii_whitespace().collect();
            for pair in tokens.windows(2) {
                if pair[1] == "w"
                    && let Ok(v) = pair[0].parse::<f64>()
                {
                    out.push(v);
                }
            }
        }
        rest = &body[end + b"endstream".len()..];
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// On folio 101 (a QET-grid page) the frame, the symbols and the wires print in one width
/// class, 0.261 mm = 0.74 pt, and thin symbol lines at 0.130 mm = 0.37 pt: the `@qet10` edition's pens
/// and the wire pen are QET px, mapped by the frame's sheet map like the frame lines.
#[test]
fn the_pdf_of_folio_101_has_one_width_class_for_frame_symbols_and_wires() {
    let s = sample_session(None);
    let q = s.query();
    let pages: Vec<PdfPage> = pdf_pages(&q, Parallelism::Serial)
        .into_iter()
        .filter(|p| p.label == "101")
        .collect();
    assert_eq!(pages.len(), 1);
    let out = pdf(&pages, &pdf_options(&q), &fonts(), None).expect("the PDF of folio 101");
    let widths = pdf_line_widths(&out.bytes);
    assert!(!widths.is_empty(), "no line widths found in the content stream");
    let classes: std::collections::BTreeSet<String> = widths.iter().map(|w| format!("{w:.2}")).collect();
    let want: std::collections::BTreeSet<String> = ["0.37", "0.74"].into_iter().map(str::to_owned).collect();
    assert_eq!(classes, want, "line widths in pt: {widths:?}");
}

/// Prev/Next of every title block follow `page_order` with the generated report pages (
/// FR-PAG-013), and every page has its own PDF destination (generated pages use their v5 IDs).
#[test]
fn prev_and_next_follow_the_page_order_with_the_report_pages() {
    let s = sample_session(None);
    let q = s.query();
    let pages = page_views(&q);
    let text = |page: ew_derive::PageRef, path: &str| -> Option<String> {
        q.get::<ew_derive::TitleBlockValues>(page)
            .values
            .iter()
            .find(|(p, _)| p.as_str() == path)
            .and_then(|(_, v)| match v {
                ew_derive::TbValue::Text(t) => Some(t.clone()),
                _ => None,
            })
    };
    let folios: Vec<&str> = pages.iter().map(|g| g.entry.folio.as_str()).collect();
    for (i, g) in pages.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| folios[j].to_owned());
        let next = folios.get(i + 1).map(|f| (*f).to_owned());
        assert_eq!(text(g.entry.page, "page.prev"), prev, "Prev of {}", folios[i]);
        assert_eq!(text(g.entry.page, "page.next"), next, "Next of {}", folios[i]);
    }
    // The pages the review named: the cover's Next is the table of contents, the wire colour and size table follows
    // its continuation and the divider 100 the table, 902 is followed by its legend pages, then 903.
    let at = |f: &str| folios.iter().position(|x| *x == f).expect("the folio exists");
    assert_eq!(folios[at("1") + 1], "2");
    assert_eq!(folios[at("3") - 1], "2.2");
    assert_eq!(folios[at("100") - 1], "3");
    assert_eq!(folios[at("902") + 1], "902.1");
    assert_eq!(folios[at("902.2") + 1], "903");
    let mut ids: Vec<ew_dl::Destination> = pages.iter().map(|g| destination(g.entry.page)).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), pages.len(), "every page has its own destination");
}

/// Every page connection of the sample is drawn: black-box CPs come from `Representation.box`, strip
/// terminals from their segments (review G1). `EW_WIRE_COUNTS=1` prints the count per folio.
#[test]
fn every_page_wire_of_the_sample_is_drawn() {
    with_pages(|pages| {
        let mut total = 0;
        for g in pages {
            let wires = page_display_list(&g.view, Layer::Wires, ew_text::bundled(), ew_text::builtin());
            let unresolved: Vec<_> = wires
                .findings
                .iter()
                .filter(|f| matches!(f, PageFinding::UnresolvedEnd { .. }))
                .collect();
            assert!(unresolved.is_empty(), "folio {}: {unresolved:?}", g.entry.folio);
            // A strip's bridge is drawn in the layer too, but it is no wire: it carries no entity.
            let drawn = wires
                .list
                .items
                .iter()
                .filter(|i| matches!(i.kind, ItemKind::Path(_)) && i.entity.is_some())
                .count();
            if std::env::var_os("EW_WIRE_COUNTS").is_some() {
                eprintln!(
                    "folio {}: {drawn} of {} connections drawn",
                    g.entry.folio,
                    g.view.connections.len()
                );
            }
            total += drawn;
            assert_eq!(drawn, g.view.connections.len(), "folio {}", g.entry.folio);
        }
        assert!(total > 0, "page connections of the sample");
    });
}

/// On a real page: `render_region` over the full rectangle of folio 103 at 150 dpi gives the bytes of
/// `render`, with and without culling, so the canvas's CPU path is the reference.
#[test]
fn the_full_region_of_folio_103_is_the_render_byte_for_byte() {
    let f = fonts();
    with_pages(|pages| {
        let g = folio(pages, "103");
        let scene = page_scene(&g.view, ew_text::bundled(), ew_text::builtin());
        let list = scene.sheet_list();
        let sheet = ew_render_cpu::SheetSize {
            width: scene.sheet_width,
            height: scene.sheet_height,
        };
        let options = ew_render_cpu::RenderOptions {
            dpi: 150,
            ..Default::default()
        };
        let (whole, _) = ew_render_cpu::render(&list, sheet, &options, &f, None).unwrap();
        let region = ew_render_cpu::RegionOptions {
            dpi: 150,
            x: 0,
            y: 0,
            width: whole.width,
            height: whole.height,
            background: ew_dl::Color::WHITE,
            surround: ew_dl::Color::BLACK,
        };
        let bounds = ew_render_cpu::ItemBounds::of(&list, None);
        let (culled, report) =
            ew_render_cpu::render_region(&list, Some(&bounds), sheet, &region, &f, None).unwrap();
        assert!(report.missing_fonts.is_empty(), "{report:?}");
        assert!(culled == whole, "culled region differs from render");
        let (plain, _) = ew_render_cpu::render_region(&list, None, sheet, &region, &f, None).unwrap();
        assert!(plain == whole, "region differs from render");
    });
}

/// `Session::page_grid`: the drawn pages of the sample have QElectroTech's 10 px grid and the QET frame's
/// page-to-sheet map; an unknown folio has none.
#[test]
fn session_page_grid_gives_the_grid_and_the_sheet_map() {
    let s = sample_session(None);
    let grid = s.page_grid("103").expect("folio 103 has a grid");
    assert_eq!((grid.num_nm, grid.den), (7_937_500, 3));
    assert_eq!(grid.sheet_scale_ppb, 986_282_578);
    assert_eq!(grid.sheet_offset_nm, (9_790_000, 9_790_000));
    assert_eq!(s.page_grid("no such folio"), None);
}

// ---------------------------------------------------------------------------------------------------------
// The print set

/// The print set of the sample's section 1 on A5 with the fit (the command `ew print … --sections 1 --paper A5
/// --fit`).
fn section_1_on_a5(s: &ew_api::Session) -> ew_api::output::print::PrintSet {
    use ew_api::output::PageSelection;
    use ew_api::output::print::{Fit, Paper, PrintOptions};
    s.print_set(&PrintOptions {
        pages: PageSelection::Sections(vec!["1".to_owned()]),
        paper: Paper::A5,
        fit: Fit::ToPaper,
        ..PrintOptions::default()
    })
    .expect("section 1 prints")
}

/// A section selection is the section's pages in page order with its divider; an unknown
/// number is refused naming the sections; `--pages` and `--sections` resolve through the same `resolve`.
#[test]
fn a_section_selection_is_the_sections_pages_with_its_divider() {
    use ew_api::output::{ExportOptions, OutputError, PageSelection};
    let s = sample_session(None);
    let labels = |pages: PageSelection| -> Result<Vec<String>, OutputError> {
        let out = s.export_pages(&ExportOptions {
            pages,
            ..ExportOptions::default()
        })?;
        Ok(out.pages.into_iter().map(|p| p.label).collect())
    };
    let sections = |spec: &str| PageSelection::parse_sections(spec).expect("a section list");
    assert_eq!(
        labels(sections("1")).unwrap(),
        ["100", "101", "102", "103", "104", "105", "105.1"]
    );
    assert_eq!(
        labels(sections("9,1")).unwrap()[..8],
        ["100", "101", "102", "103", "104", "105", "105.1", "900"]
    );
    assert_eq!(
        labels(sections("7")).unwrap_err().to_string(),
        "page selection: no section `7` (the sections are 1, 2, 9)"
    );
    assert_eq!(
        PageSelection::parse_sections("1,").unwrap_err().to_string(),
        "page selection: `1,` has an empty item (section numbers separated by `,`)"
    );
    assert_eq!(
        labels(PageSelection::parse("101-105").unwrap()).unwrap(),
        ["101", "102", "103", "104", "105"]
    );
}

/// Every kind of an export's, an archive's and a workbook's failure has a sentence by key in each language: one sample
/// per kind, walked by matches with no wildcard, so a kind added without a sample does not build. Each sentence is
/// filled (no argument missing), differs between English and Dutch, and is not the command line's English, which
/// `Display` keeps.
#[test]
fn every_kind_of_failure_of_an_export_reads_in_each_language() {
    use ew_api::output::{OutputError as O, SelectionError as S, output_refusal, xlsx_refusal, zip_refusal};
    use ew_export::{PdfError as P, SvgError as V};
    use ew_reports::xlsx::XlsxError as X;
    use ew_zip::{NameWhy, ZipError as Z};
    let outputs = [
        O::Selection(S::EmptyItem("1,".into())),
        O::Selection(S::EmptySection("1,".into())),
        O::Selection(S::NoSection {
            number: "7".into(),
            known: vec!["1".into(), "2".into()],
        }),
        O::Selection(S::NoSection {
            number: "7".into(),
            known: Vec::new(),
        }),
        O::Selection(S::Backwards("105-101".into())),
        O::Selection(S::NoRows("960".into())),
        O::Selection(S::DividerPlace {
            folio: "200".into(),
            section: "2".into(),
        }),
        O::Selection(S::NotAFolio("nope".into())),
        O::Selection(S::Ambiguous("1-2-3".into())),
        O::Selection(S::UnknownFolio("999".into())),
        O::Selection(S::NoPages),
        O::Selection(S::SameFile {
            first: "A1".into(),
            second: "a1".into(),
            file: "A1.dxf".into(),
        }),
        O::Selection(S::Cancelled),
        O::Pdf(P::NoPages),
        O::Pdf(P::PageSize { index: 2 }),
        O::Pdf(P::Date),
        O::Pdf(P::DuplicateDestination { index: 1 }),
        O::Pdf(P::Writer("x".into())),
        O::Svg(V::NoPages),
        O::Svg(V::PageSize { index: 2 }),
        O::Svg(V::DuplicateFile {
            index: 1,
            name: "A1.svg".into(),
        }),
        O::Raster("x".into()),
    ];
    for e in &outputs {
        match e {
            O::Selection(
                S::EmptyItem(_)
                | S::EmptySection(_)
                | S::NoSection { .. }
                | S::Backwards(_)
                | S::NoRows(_)
                | S::DividerPlace { .. }
                | S::NotAFolio(_)
                | S::Ambiguous(_)
                | S::UnknownFolio(_)
                | S::NoPages
                | S::SameFile { .. }
                | S::Cancelled,
            )
            | O::Pdf(
                P::NoPages | P::PageSize { .. } | P::Date | P::DuplicateDestination { .. } | P::Writer(_),
            )
            | O::Svg(V::NoPages | V::PageSize { .. } | V::DuplicateFile { .. })
            | O::Raster(_) => {}
        }
    }
    let zips = [
        Z::Name {
            name: "a\\b".into(),
            why: NameWhy::Backslash,
        },
        Z::Duplicate {
            name: "a.xlsx".into(),
        },
        Z::TooLarge,
        Z::Limit {
            name: None,
            what: "entries",
        },
        Z::Malformed { what: "x".into() },
        Z::Corrupt {
            name: "a".into(),
            what: "x".into(),
        },
    ];
    for e in &zips {
        match e {
            Z::Name { .. }
            | Z::Duplicate { .. }
            | Z::TooLarge
            | Z::Limit { .. }
            | Z::Malformed { .. }
            | Z::Corrupt { .. } => {}
        }
    }
    let workbooks = [
        X::TooManyRows("rework".into(), 2_000_000),
        X::TooManyColumns("rework".into(), 20_000),
        X::Zip(Z::TooLarge),
        X::NoBaseDigest("devices".into()),
    ];
    for e in &workbooks {
        match e {
            X::TooManyRows(..) | X::TooManyColumns(..) | X::Zip(_) | X::NoBaseDigest(_) => {}
        }
    }
    let cat = ew_api::catalogue();
    let said = outputs
        .iter()
        .map(|e| (output_refusal(e), e.to_string()))
        .chain(zips.iter().map(|e| (zip_refusal(e), e.to_string())))
        .chain(workbooks.iter().map(|e| (xlsx_refusal(e), e.to_string())));
    for (text, english) in said {
        let (en, nl) = (
            cat.text_or_english(&text, "en-GB"),
            cat.text_or_english(&text, "nl-NL"),
        );
        assert_ne!(en, nl, "{english}");
        for words in [&en, &nl] {
            assert_ne!(*words, english);
            assert!(!words.contains('{') && !words.contains('?'), "{words}");
        }
    }
    // A limit by the one formatter of counts; a folio as typed.
    let rows = xlsx_refusal(&X::TooManyRows("rework".into(), 2_000_000));
    assert_eq!(
        cat.text_or_english(&rows, "nl-NL"),
        "het blad “rework” zou 2\u{a0}000\u{a0}000 rijen hebben, en een blad bevat er hoogstens 1\u{a0}048\u{a0}576: \
         exporteer minder rijen, of als CSV"
    );
    let same = output_refusal(&O::Selection(S::SameFile {
        first: "A1".into(),
        second: "a1".into(),
        file: "A1.dxf".into(),
    }));
    assert_eq!(
        cat.text_or_english(&same, "en-GB"),
        "the folios “A1” and “a1” would both be written to the file “A1.dxf”"
    );
}

/// Every kind of a list's, a rework list's, an `.ewz` export's and a file's failure has a sentence by key in each
/// language, as [`every_kind_of_failure_of_an_export_reads_in_each_language`] walks an export's: one sample per kind,
/// matches with no wildcard, each sentence filled, English and Dutch apart and neither the `Display` English. No
/// sentence names a folder: an archive and a file by their names alone.
#[test]
fn every_kind_of_failure_of_a_list_a_rework_and_an_ewz_reads_in_each_language() {
    use ew_api::output::{RowsError as R, io_cause, read_cause, rework_refusal, rows_refusal};
    use ew_api::{ArchiveOpenError as A, ExportEwzError as E, ReworkError as W};
    use ew_store::GenerationError as G;
    use ew_store::archive::ArchiveError;
    use ew_store::ewz::{EwzError, PackError as P, PackRefusal as PR};
    use std::io::{Error, ErrorKind as K};
    use std::path::PathBuf;
    let folder = PathBuf::from("the-folder");
    let rows = [
        R::NoBlock("wire_list"),
        R::UnknownBlock("977".into()),
        R::AmbiguousBlock("960".into(), vec!["a".into(), "b".into()]),
        R::WrongKind {
            block: "960".into(),
            kind: "cable_list".into(),
            want: "wire_list",
        },
        R::NotDerived {
            kind: "wire_list".into(),
            why: ew_reports::NotDerived::Unsupported("sql".into()),
        },
        R::NotDerived {
            kind: "wire_list".into(),
            why: ew_reports::NotDerived::Cycle("pages".into()),
        },
        R::NoKindRows("terminal_diagram".into()),
        R::UnknownStrip("-X9".into(), vec!["-X1".into(), "-X2".into()]),
        R::UnknownStrip("-X9".into(), Vec::new()),
        R::AmbiguousStrip("-X1".into(), vec!["=A1-X1".into(), "=A2-X1".into()]),
        R::NoPages("960".into()),
        R::KindAndBlock,
        R::KindPages,
        R::UnknownKind("device_lists".into(), vec!["device_list".into()]),
        R::KindOneStrip,
        R::Xlsx(ew_reports::xlsx::XlsxError::NoBaseDigest("devices".into())),
    ];
    for e in &rows {
        match e {
            R::NoBlock(_)
            | R::UnknownBlock(_)
            | R::AmbiguousBlock(..)
            | R::WrongKind { .. }
            | R::NotDerived { .. }
            | R::NoKindRows(_)
            | R::UnknownStrip(..)
            | R::AmbiguousStrip(..)
            | R::NoPages(_)
            | R::KindAndBlock
            | R::KindPages
            | R::UnknownKind(..)
            | R::KindOneStrip
            | R::Xlsx(_) => {}
        }
    }
    let opens = || {
        [
            A::Io(Error::from(K::PermissionDenied)),
            A::TooLarge { len: 3 << 30 },
            A::Archive(ArchiveError::Layout("x".into())),
            A::Description,
            A::Open(ew_api::OpenError::NotADirectory(folder.join("project"))),
        ]
    };
    for e in &opens() {
        match e {
            A::Io(_) | A::TooLarge { .. } | A::Archive(_) | A::Description | A::Open(_) => {}
        }
    }
    let mut reworks = vec![
        W::NoRelease,
        W::NotAFileName { label: "V1.0".into() },
        W::NoArchive {
            label: "V1.0".into(),
            name: "V1.0.ewa".into(),
            root: folder.clone(),
        },
        W::OtherArchive {
            label: "V1.0".into(),
            path: folder.join("V1.0.ewa"),
        },
    ];
    reworks.extend(opens().into_iter().map(W::Open));
    for e in &reworks {
        match e {
            W::NoRelease
            | W::NotReleased(_)
            | W::NotAFileName { .. }
            | W::NoArchive { .. }
            | W::OtherArchive { .. } => {}
            W::Open(_) => {}
        }
    }
    let unreadable = || Error::from(K::PermissionDenied);
    let ewzs = [
        E::NoProject,
        E::Pack(P::Generation(G::NoManifest)),
        E::Pack(P::Generation(G::Incomplete)),
        E::Pack(P::Generation(G::Changed {
            path: "pages/p1.jsonl".into(),
        })),
        E::Pack(P::Generation(G::Pending {
            path: "pages/p1.jsonl".into(),
        })),
        E::Pack(P::Generation(G::Io {
            path: folder.join("manifest.json"),
            error: unreadable(),
        })),
        E::Pack(P::Io {
            path: folder.join(".gitattributes"),
            error: unreadable(),
        }),
        E::Pack(P::ChangedSinceOpen {
            path: "pages/p1.jsonl".into(),
        }),
        E::Pack(P::Refused(PR::TooManyEntries(70_000))),
        E::Pack(P::Refused(PR::NotAGitFile(".gitmodules".into()))),
        E::Pack(P::Refused(PR::Zip(ew_zip::ZipError::TooLarge))),
        E::Pack(P::Refused(PR::Read(Box::new(EwzError::NoMimetype)))),
    ];
    for e in &ewzs {
        match e {
            E::NoProject
            | E::Pack(
                P::Generation(
                    G::NoManifest | G::Incomplete | G::Changed { .. } | G::Pending { .. } | G::Io { .. },
                )
                | P::Io { .. }
                | P::ChangedSinceOpen { .. }
                | P::Refused(PR::TooManyEntries(_) | PR::NotAGitFile(_) | PR::Zip(_) | PR::Read(_)),
            ) => {}
        }
    }
    let files = [
        K::NotFound,
        K::PermissionDenied,
        K::StorageFull,
        K::InvalidInput,
        K::NotADirectory,
        K::TimedOut,
    ]
    .map(|k| (Error::new(k, folder.join("x.pdf").display().to_string()), k));
    let cat = ew_api::catalogue();
    let said = rows
        .iter()
        .map(|e| (rows_refusal(e), e.to_string()))
        .chain(reworks.iter().map(|e| (rework_refusal(e), e.to_string())))
        .chain(
            ewzs.iter()
                .map(|e| (ew_api::export_ewz_refusal(e), e.to_string())),
        )
        .chain(
            files
                .iter()
                .flat_map(|(e, k)| [(io_cause(e), k.to_string()), (read_cause(e), k.to_string())]),
        );
    for (text, english) in said {
        let (en, nl) = (
            cat.text_or_english(&text, "en-GB"),
            cat.text_or_english(&text, "nl-NL"),
        );
        assert_ne!(en, nl, "{english}");
        for words in [&en, &nl] {
            assert_ne!(*words, english);
            assert!(!words.contains('{') && !words.contains('?'), "{words}");
            assert!(!words.contains("the-folder"), "{words}");
        }
        // Not even a part of it: an I/O kind without words of its own is no English detail in the Dutch.
        assert!(!nl.contains(&english), "{nl}");
    }
    // A list by its kind's name, in the reader's language; a reason of the reports in this sentence's words.
    let cycle = rows_refusal(&R::NotDerived {
        kind: "wire_list".into(),
        why: ew_reports::NotDerived::Cycle("pages".into()),
    });
    assert_eq!(
        cat.text_or_english(&cycle, "nl-NL"),
        "de lijst “Draadlijst” hangt af van haar eigen pagina's, dus haar rijen worden niet gemaakt"
    );
    // The archive the person chose, by its name.
    let other = rework_refusal(&W::OtherArchive {
        label: "V1.0".into(),
        path: folder.join("V1.0.ewa"),
    });
    assert!(
        cat.text_or_english(&other, "en-GB")
            .starts_with("V1.0.ewa is not the archive of V1.0")
    );
}

/// Section 1 on A5 with the fit prints the seven pages on A5 landscape sheets, each stamped
/// "scaled 70 %" (min(210/297, 148/210)); each page's content is the export page's list item for
/// item and its overlay is the stamp alone; read back, every page is 210 × 148 mm and prints its stamp once; the set
/// is the same bytes twice and after a record shuffle.
#[test]
fn the_print_set_of_section_1_on_a5_is_stamped_and_stable() {
    use ew_api::output::{ExportOptions, PageSelection};
    let s = sample_session(None);
    let set = section_1_on_a5(&s);
    let export = s
        .export_pages(&ExportOptions {
            pages: PageSelection::Sections(vec!["1".to_owned()]),
            ..ExportOptions::default()
        })
        .expect("section 1 exports");
    let labels: Vec<String> = set.pages.iter().map(|p| p.label.clone()).collect();
    assert_eq!(labels, ["100", "101", "102", "103", "104", "105", "105.1"]);
    assert_eq!(set.stamps, vec![Some("scaled 70 %".to_owned()); 7]);
    assert!(set.notices.is_empty());
    for (page, exported) in set.pages.iter().zip(&export.pages) {
        assert!(
            page.content == exported.content,
            "folio {}: the content is the export page's",
            page.label
        );
        let placement = page.placement.as_ref().expect("a print page is placed");
        assert_eq!(
            (placement.width, placement.height),
            (ew_units::Nm::from_mm(210), ew_units::Nm::from_mm(148))
        );
        assert_eq!(placement.scale, (74, 105));
        assert_eq!(placement.overlay.items.len(), 1, "the stamp only");
        let ItemKind::Glyphs(run) = &placement.overlay.items[0].kind else {
            panic!("folio {}: the stamp is a glyph run", page.label)
        };
        assert_eq!(run.text, "scaled 70 %");
    }
    let again = section_1_on_a5(&sample_session(Some(0x5eed_1234)));
    assert!(set.pdf == again.pdf, "two runs (and a record shuffle) differ");
    let read = pdf_read::PdfFile::parse(&set.pdf)
        .and_then(|f| f.pages())
        .expect("the print set reads back");
    assert_eq!(read.len(), 7);
    for ((page, stamp), r) in set.pages.iter().zip(&set.stamps).zip(&read) {
        let stamp = stamp.as_deref().unwrap_or_default();
        assert_eq!(
            r.runs.iter().filter(|t| t.text == stamp).count(),
            1,
            "folio {}: the stamp prints once",
            page.label
        );
        assert_eq!(
            (format!("{:.1}", r.width_mm), format!("{:.1}", r.height_mm)),
            ("210.0".to_owned(), "148.0".to_owned()),
            "folio {}: an A5 landscape sheet",
            page.label
        );
    }
}

/// The other cases and the monochrome: A4 with the fit is 100 % with no stamp; the folio range prints its five
/// folios; a set on its own sheets at actual size, in monochrome, is the monochrome export PDF byte for byte.
#[test]
fn a4_with_the_fit_has_no_stamp_and_a_set_on_its_sheets_is_the_export() {
    use ew_api::output::print::{Fit, Paper, PrintOptions};
    use ew_api::output::{ExportOptions, PageSelection};
    let s = sample_session(None);
    let a4 = s
        .print_set(&PrintOptions {
            pages: PageSelection::Sections(vec!["1".to_owned()]),
            paper: Paper::A4,
            fit: Fit::ToPaper,
            ..PrintOptions::default()
        })
        .unwrap();
    assert_eq!(a4.stamps, vec![None; 7]);
    assert_eq!((0..7).map(|i| a4.percent(i)).collect::<Vec<_>>(), [100; 7]);
    let range = s
        .print_set(&PrintOptions {
            pages: PageSelection::parse("101-105").unwrap(),
            ..PrintOptions::default()
        })
        .unwrap();
    let labels: Vec<&str> = range.pages.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["101", "102", "103", "104", "105"]);
    let mono = s
        .print_set(&PrintOptions {
            pages: PageSelection::Sections(vec!["1".to_owned()]),
            monochrome: true,
            ..PrintOptions::default()
        })
        .unwrap();
    let export = s
        .export_pdf(&ExportOptions {
            pages: PageSelection::Sections(vec!["1".to_owned()]),
            monochrome: true,
            ..ExportOptions::default()
        })
        .unwrap();
    assert!(
        mono.pdf == export.bytes,
        "the monochrome set is the monochrome PDF"
    );
}

/// The stop: on every page of section 1 printed on A5 with the fit, the stamp's box, taken back to
/// the sheet, covers no drawn item, tested exactly ([`stamp_clearance`]). The clearance to the nearest drawn item is
/// printed.
#[test]
fn the_stamp_covers_no_drawn_item_of_section_1() {
    let s = sample_session(None);
    let set = section_1_on_a5(&s);
    let mut nearest = f64::MAX;
    for page in &set.pages {
        let placement = page.placement.as_ref().unwrap();
        let ItemKind::Glyphs(run) = &placement.overlay.items[0].kind else {
            panic!("the stamp is a glyph run")
        };
        let (num, den) = (placement.scale.0 as f64, placement.scale.1 as f64);
        let to_sheet = |p: ew_units::Pt2| {
            (
                (p.x.0 - placement.offset.x.0) as f64 * den / num,
                (p.y.0 - placement.offset.y.0) as f64 * den / num,
            )
        };
        let stamp = box_of(&run.layout_quad().map(to_sheet));
        match stamp_clearance(&page.content.items, stamp) {
            Ok(d) => nearest = nearest.min(d),
            Err(item) => panic!("folio {}: the stamp {stamp:?} covers {item}", page.label),
        }
    }
    eprintln!("the stamp's clearance on the sheet: {:.3} mm", nearest / 1e6);
}

/// The check behind the stop on items made to meet a 10 × 10 box between the points a sampling check looks at, or
/// under it: a long thin line touching a corner, a stroke reaching it by its width, a fill holding the box, a fill
/// whose closing edge crosses it, a curve whose control hull meets it; and the exact clearance of items that miss it.
#[test]
fn the_stamp_check_finds_every_item_covering_the_box_exactly() {
    use ew_dl::{Brush, Item, Path, PathEl, Stroke};
    use ew_units::{Nm, Pt2};
    let p = |x: i64, y: i64| Pt2::new(Nm(x), Nm(y));
    let stamp = (0.0, 0.0, 10.0, 10.0);
    let line = |a, b, width| {
        let els = vec![PathEl::MoveTo(a), PathEl::LineTo(b)];
        Item::path(Path { els }, Some(Stroke::solid(Nm(width))), None)
    };
    let fill = |els: Vec<PathEl>| Item::path(Path { els }, None, Some(Brush::BLACK));
    // A 2.8 mm line touching the corner (10, 10) only, far between the points of a dense sampling.
    let corner = line(p(-1_000_000, 1_000_020), p(1_000_020, -1_000_000), 0);
    assert_eq!(
        stamp_clearance(&[corner], stamp),
        Err("the stroked segment (-1000000, 1000020) to (1000020, -1000000)".to_owned())
    );
    // The line 7.07 nm off the corner, stroked 20 nm wide: its half width reaches the box.
    let off = line(p(-1_000_000, 1_000_030), p(1_000_030, -1_000_000), 20);
    assert_eq!(
        stamp_clearance(&[off], stamp),
        Err("the stroked segment (-1000000, 1000030) to (1000030, -1000000)".to_owned())
    );
    // A filled triangle around the box, every edge apart from it: its winding holds the corners.
    let around = vec![
        PathEl::MoveTo(p(-100, -100)),
        PathEl::LineTo(p(200, -100)),
        PathEl::LineTo(p(-100, 200)),
    ];
    assert_eq!(
        stamp_clearance(&[fill(around)], stamp),
        Err("the fill holding the corner (0, 0)".to_owned())
    );
    // An open fill whose closing edge, back to its start, crosses the box.
    let open = vec![
        PathEl::MoveTo(p(5, -50)),
        PathEl::LineTo(p(100, -50)),
        PathEl::LineTo(p(5, 60)),
    ];
    assert_eq!(
        stamp_clearance(&[fill(open)], stamp),
        Err("the fill's edge (5, 60) to (5, -50)".to_owned())
    );
    // A curve passing beside the box with its control point over it: the hull counts as covering.
    let els = vec![PathEl::MoveTo(p(-20, 5)), PathEl::QuadTo(p(5, 5), p(-20, 6))];
    let curve = Item::path(Path { els }, Some(Stroke::solid(Nm(0))), None);
    assert_eq!(
        stamp_clearance(&[curve], stamp),
        Err("the stroked curve (-20, 5) to (-20, 6)".to_owned())
    );
    // Items that miss it: the clearance is the exact distance, less a stroke's half width.
    let beside = line(p(13, -100), p(13, 100), 2);
    assert_eq!(stamp_clearance(&[beside], stamp), Ok(2.0));
    let diagonal = line(p(20, 10), p(10, 20), 0);
    let d = stamp_clearance(&[diagonal], stamp).unwrap();
    assert!((d - 50f64.sqrt()).abs() < 1e-9, "{d}");
    let ring = vec![
        PathEl::MoveTo(p(-100, -100)),
        PathEl::LineTo(p(100, -100)),
        PathEl::LineTo(p(100, 100)),
        PathEl::LineTo(p(-100, 100)),
        PathEl::ClosePath,
        PathEl::MoveTo(p(-50, -50)),
        PathEl::LineTo(p(-50, 50)),
        PathEl::LineTo(p(50, 50)),
        PathEl::LineTo(p(50, -50)),
        PathEl::ClosePath,
    ];
    assert_eq!(stamp_clearance(&[fill(ring)], stamp), Ok(40.0));
}

/// The check reaches a miter join's point and a square cap's corners, beyond the half-width disc of a vertex
/// or an end, 1 nm outside and 1 nm inside the 10 × 10 box; a corner past the miter limit is bevelled and keeps to the
/// disc.
#[test]
fn the_stamp_check_reaches_a_miter_point_and_a_square_cap() {
    use ew_dl::{Cap, Item, Path, PathEl, Stroke};
    use ew_units::{Nm, Pt2};
    let p = |x: i64, y: i64| Pt2::new(Nm(x), Nm(y));
    let stamp = (0.0, 0.0, 10.0, 10.0);
    let path = |pts: &[(i64, i64)], stroke: Stroke| {
        let mut els = vec![PathEl::MoveTo(p(pts[0].0, pts[0].1))];
        els.extend(pts[1..].iter().map(|&(x, y)| PathEl::LineTo(p(x, y))));
        Item::path(Path { els }, Some(stroke), None)
    };
    // A 90° corner stroked 20 nm wide, its vertex (15, y) above and right of the box: the miter point lies at
    // (5, y − 10), 1 nm above the box, while the vertex's disc keeps 2.08 nm off.
    let corner = |y: i64| path(&[(15, 1_000), (15, y), (1_000, y)], Stroke::solid(Nm(20)));
    let d = stamp_clearance(&[corner(21)], stamp).unwrap();
    assert!((d - 1.0).abs() < 1e-9, "{d}");
    assert_eq!(
        stamp_clearance(&[corner(19)], stamp),
        Err("the stroke's miter join at (15, 19)".to_owned())
    );
    // A line ending at (20, y) above the box, square-capped 20 nm wide: the cap's corner lies at (10, y − 10).
    let square = Stroke {
        cap: Cap::Square,
        ..Stroke::solid(Nm(20))
    };
    let capped = |x: i64, y: i64| path(&[(x, 1_000), (x, y)], square.clone());
    assert_eq!(stamp_clearance(&[capped(20, 21)], stamp), Ok(1.0));
    assert_eq!(
        stamp_clearance(&[capped(19, 19)], stamp),
        Err("the stroke's square cap at (19, 19)".to_owned())
    );
    // A corner of about 20°, past the miter limit, its vertex 30 nm right of the box: the miter point would lie inside
    // the box, the bevel keeps to the vertex's disc.
    let sharp = path(&[(1_025, 179), (40, 5), (1_025, -169)], Stroke::solid(Nm(20)));
    assert_eq!(stamp_clearance(&[sharp], stamp), Ok(20.0));
}

/// A point on the sheet in nm.
type Pt = (f64, f64);
/// An axis-aligned box on the sheet in nm: (min x, min y, max x, max y).
type Box2 = (f64, f64, f64, f64);

/// How far the drawn `items` keep from `stamp` (the shortest distance in nm on the sheet, a stroke's less its half
/// width), or the first item covering it, in words. Exact, no sampling:
/// - a stroked line segment covers the box when it meets the box grown by half the stroke width (endpoints inside
///   included); a curve (`QuadTo`, `CubicTo`) by the convex hull of its control points, which holds it, so a hull
///   meeting the grown box covers it (conservative); a miter join or a square cap covers it when it meets the box, by
///   its real reach ([`stroke_reach`]);
/// - a filled path (non-zero winding, each open subpath closed) covers it when a corner of the box lies inside it or
///   one of its edges meets the box (a curved edge by its hull; outside every hull a curve winds as its chord does);
/// - a glyph run or an image covers it when its box meets the box.
fn stamp_clearance(items: &[ew_dl::Item], stamp: Box2) -> Result<f64, String> {
    let mut drawn = Drawn::default();
    drawn_items(items, &[], &mut drawn);
    let mut nearest = f64::MAX;
    for (seg, pad) in &drawn.strokes {
        let d = hull_box_distance(&seg.hull, stamp) - pad;
        if d <= 0.0 {
            return Err(format!("the stroked {}", seg.words()));
        }
        nearest = nearest.min(d);
    }
    let corners = [
        (stamp.0, stamp.1),
        (stamp.2, stamp.1),
        (stamp.2, stamp.3),
        (stamp.0, stamp.3),
    ];
    for fill in &drawn.fills {
        for seg in fill {
            let d = hull_box_distance(&seg.hull, stamp);
            if d <= 0.0 {
                return Err(format!("the fill's edge {} to {}", pt(seg.from), pt(seg.to)));
            }
            nearest = nearest.min(d);
        }
        if let Some(&c) = corners.iter().find(|&&c| winding(c, fill) != 0) {
            return Err(format!("the fill holding the corner {}", pt(c)));
        }
    }
    for (hull, pad, words) in &drawn.reaches {
        let d = hull_box_distance(hull, stamp) - pad;
        if d <= 0.0 {
            return Err(format!("the stroke's {words}"));
        }
        nearest = nearest.min(d);
    }
    for &b in &drawn.boxes {
        let d = box_box_distance(b, stamp);
        if d <= 0.0 {
            return Err(format!("the box {b:?}"));
        }
        nearest = nearest.min(d);
    }
    Ok(nearest)
}

/// A point in words, `(x, y)` in nm.
fn pt(p: Pt) -> String {
    format!("({}, {})", p.0, p.1)
}

/// One segment of a path on the sheet: a line, a curve, or a subpath's lone start point.
struct Seg {
    /// Where it starts.
    from: Pt,
    /// Where it ends.
    to: Pt,
    /// The convex hull of its start, control points and end.
    hull: Vec<Pt>,
    /// Whether it is a curve.
    curve: bool,
}

impl Seg {
    /// The segment from `from` over the control points `ctrl` to `to`.
    fn new(from: Pt, ctrl: &[Pt], to: Pt) -> Seg {
        let mut points = vec![from];
        points.extend(ctrl);
        points.push(to);
        Seg {
            from,
            to,
            hull: convex_hull(&points),
            curve: !ctrl.is_empty(),
        }
    }

    /// The segment in words.
    fn words(&self) -> String {
        let kind = if self.curve { "curve" } else { "segment" };
        format!("{kind} {} to {}", pt(self.from), pt(self.to))
    }
}

/// The drawn items of a list on the sheet.
#[derive(Default)]
struct Drawn {
    /// Each stroked segment, with its half stroke width.
    strokes: Vec<(Seg, f64)>,
    /// Each filled path's edges, each subpath closed.
    fills: Vec<Vec<Seg>>,
    /// The boxes of every glyph run and image.
    boxes: Vec<Box2>,
    /// What strokes cover beyond their grown segments ([`stroke_reach`]): a convex hull, the distance it is grown by,
    /// and the shape in words.
    reaches: Vec<(Vec<Pt>, f64, String)>,
}

/// What a stroked subpath `sub` (closed by `ClosePath` when `closed`, starting at `start`) covers beyond its segments
/// grown by half the stroke width, into `out`:
/// - a miter join's point, while the miter stays within [`ew_dl::MITER_LIMIT`] (past it the join is bevelled, which
///   stays within the half-width disc around the vertex): the kite of the vertex, the two outer corners of the
///   segments and the miter point, a curve by its tangent there;
/// - a square cap's half square beyond each open end, along the segment's direction there;
/// - under a dash, every dash takes the caps: a square cap is put at both ends of every segment, and a curve, whose
///   dashes may end anywhere along it, is grown by its half width times √2 (a bound); a subpath of one point under
///   square caps is grown so too.
///
/// Round joins and caps, bevel joins and butt caps stay within the grown segments.
fn stroke_reach(
    sub: &[(Pt, Vec<Pt>, Pt)],
    closed: bool,
    start: Option<Pt>,
    stroke: &ew_dl::Stroke,
    out: &mut Drawn,
) {
    use ew_dl::{Cap, Join, MITER_LIMIT};
    let h = stroke.width.0 as f64 / 2.0;
    if h <= 0.0 {
        return;
    }
    let along = |p: Pt, d: Pt, k: f64| (p.0 + d.0 * k, p.1 + d.1 * k);
    let unit = |d: Pt| {
        let l = d.0.hypot(d.1);
        (d.0 / l, d.1 / l)
    };
    // Each segment of some length: its start and end, and its unit directions there.
    let segs: Vec<(Pt, Pt, Pt, Pt)> = sub
        .iter()
        .filter_map(|(from, ctrl, to)| {
            let first = *ctrl.iter().chain([to]).find(|&&q| q != *from)?;
            let last = *ctrl.iter().rev().chain([from]).find(|&&q| q != *to)?;
            let d0 = unit((first.0 - from.0, first.1 - from.1));
            let d1 = unit((to.0 - last.0, to.1 - last.1));
            Some((*from, *to, d0, d1))
        })
        .collect();
    if stroke.cap == Cap::Square {
        // The half square beyond `end`, `u` pointing out of the stroke.
        let mut cap = |end: Pt, u: Pt| {
            let n = (-u.1, u.0);
            let beyond = along(end, u, h);
            let corners = [
                along(end, n, h),
                along(beyond, n, h),
                along(beyond, n, -h),
                along(end, n, -h),
            ];
            out.reaches
                .push((convex_hull(&corners), 0.0, format!("square cap at {}", pt(end))));
        };
        let back = |u: Pt| (-u.0, -u.1);
        if segs.is_empty() {
            if let Some(p) = start {
                let words = format!("square cap at {}", pt(p));
                out.reaches.push((vec![p], h * std::f64::consts::SQRT_2, words));
            }
        } else if stroke.dash.is_some() {
            for &(from, to, d0, d1) in &segs {
                cap(from, back(d0));
                cap(to, d1);
            }
            for (from, ctrl, to) in sub.iter().filter(|s| !s.1.is_empty()) {
                let seg = Seg::new(*from, ctrl, *to);
                let words = format!("square-capped dashes along the {}", seg.words());
                out.reaches.push((seg.hull, h * std::f64::consts::SQRT_2, words));
            }
        } else if !closed {
            let (first, last) = (segs[0], segs[segs.len() - 1]);
            cap(first.0, back(first.2));
            cap(last.1, last.3);
        }
    }
    if stroke.join == Join::Miter {
        let n = segs.len();
        let closing = (closed && n >= 1).then(|| (n - 1, 0));
        for (a, b) in (1..n).map(|i| (i - 1, i)).chain(closing) {
            let (v, u1, u2) = (segs[a].1, segs[a].3, segs[b].2);
            // The sine of half the corner's angle: the miter point lies half the width over it from the vertex.
            let sin = ((1.0 + u1.0 * u2.0 + u1.1 * u2.1) / 2.0).max(0.0).sqrt();
            let w = (u1.0 - u2.0, u1.1 - u2.1);
            if w.0.hypot(w.1) < 1e-12 || sin * MITER_LIMIT < 1.0 {
                continue; // straight on, or bevelled
            }
            let w = unit(w);
            let outer = |n: Pt| {
                if n.0 * w.0 + n.1 * w.1 < 0.0 {
                    (-n.0, -n.1)
                } else {
                    n
                }
            };
            let (n1, n2) = (outer((-u1.1, u1.0)), outer((-u2.1, u2.0)));
            let kite = [v, along(v, n1, h), along(v, w, h / sin), along(v, n2, h)];
            out.reaches
                .push((convex_hull(&kite), 0.0, format!("miter join at {}", pt(v))));
        }
    }
}

/// The drawn items of `items` under the transforms `stack`, on the sheet in nm.
fn drawn_items(items: &[ew_dl::Item], stack: &[ew_dl::Transform], out: &mut Drawn) {
    use ew_dl::PathEl;
    let on_sheet = |p: ew_units::Pt2| {
        let q = stack.iter().rev().fold(p, |q, t| t.apply(q));
        (q.x.0 as f64, q.y.0 as f64)
    };
    for item in items {
        match &item.kind {
            ItemKind::Path(p) => {
                let pad = p.stroke.as_ref().map(|s| s.width.0 as f64 / 2.0);
                let mut fill = Vec::new();
                // The stroked subpath so far: where it starts, and each segment's start, control points and end.
                let mut sub_start: Option<Pt> = None;
                let mut sub: Vec<(Pt, Vec<Pt>, Pt)> = Vec::new();
                let mut start: Option<Pt> = None;
                let mut at: Option<Pt> = None;
                let end_sub =
                    |sub: &mut Vec<(Pt, Vec<Pt>, Pt)>, closed: bool, start: Option<Pt>, out: &mut Drawn| {
                        if let Some(stroke) = &p.stroke {
                            stroke_reach(sub, closed, start, stroke, out);
                        }
                        sub.clear();
                    };
                // The fill closes an open subpath: its last point back to its first.
                let close = |fill: &mut Vec<Seg>, start: Option<Pt>, at: Option<Pt>| match (start, at) {
                    (Some(s), Some(a)) if s != a => fill.push(Seg::new(a, &[], s)),
                    _ => {}
                };
                for el in &p.path.els {
                    let (to, ctrl): (Pt, Vec<Pt>) = match *el {
                        PathEl::MoveTo(q) => {
                            close(&mut fill, start, at);
                            end_sub(&mut sub, false, sub_start.take(), out);
                            let q = on_sheet(q);
                            sub_start = Some(q);
                            (start, at) = (Some(q), Some(q));
                            if let Some(pad) = pad {
                                out.strokes.push((Seg::new(q, &[], q), pad));
                            }
                            continue;
                        }
                        PathEl::LineTo(q) => (on_sheet(q), vec![]),
                        PathEl::QuadTo(c, q) => (on_sheet(q), vec![on_sheet(c)]),
                        PathEl::CubicTo(c1, c2, q) => (on_sheet(q), vec![on_sheet(c1), on_sheet(c2)]),
                        PathEl::ClosePath => match start {
                            Some(q) => (q, vec![]),
                            None => continue,
                        },
                    };
                    let from = at.unwrap_or(to);
                    if let Some(pad) = pad {
                        out.strokes.push((Seg::new(from, &ctrl, to), pad));
                    }
                    fill.push(Seg::new(from, &ctrl, to));
                    sub_start.get_or_insert(from);
                    sub.push((from, ctrl, to));
                    if matches!(el, PathEl::ClosePath) {
                        end_sub(&mut sub, true, sub_start.take(), out);
                    }
                    at = Some(to);
                }
                close(&mut fill, start, at);
                end_sub(&mut sub, false, sub_start.take(), out);
                if p.fill.is_some() {
                    out.fills.push(fill);
                }
            }
            ItemKind::Glyphs(run) => out.boxes.push(box_of(&run.layout_quad().map(on_sheet))),
            ItemKind::Image(img) => {
                let (a, b) = (img.rect.min(), img.rect.max());
                let corners = [a, ew_units::Pt2::new(a.x, b.y), b, ew_units::Pt2::new(b.x, a.y)];
                out.boxes.push(box_of(&corners.map(on_sheet)));
            }
            ItemKind::Group(g) => {
                let mut inner = stack.to_vec();
                inner.push(g.transform.unwrap_or(ew_dl::Transform::IDENTITY));
                drawn_items(&g.items, &inner, out);
            }
            ItemKind::Instance(_) => panic!("a sheet list has its instances inlined"),
        }
    }
}

/// `(b − a) × (c − a)`: positive when `c` lies left of `a → b`.
fn cross(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// The convex hull of `points` (Andrew's monotone chain), counter-clockwise; one point, or a segment's two ends, when
/// they lie on a line.
fn convex_hull(points: &[Pt]) -> Vec<Pt> {
    let mut ps = points.to_vec();
    ps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ps.dedup();
    if ps.len() <= 2 {
        return ps;
    }
    let mut hull: Vec<Pt> = Vec::new();
    let chain = |hull: &mut Vec<Pt>, p: Pt, base: usize| {
        while hull.len() >= base + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    };
    for &p in &ps {
        chain(&mut hull, p, 0);
    }
    let base = hull.len() - 1;
    for &p in ps.iter().rev().skip(1) {
        chain(&mut hull, p, base);
    }
    hull.pop();
    hull
}

/// The distance from the convex polygon `hull` (one point, a segment's two ends, or counter-clockwise) to the box `r`,
/// 0 when they meet.
fn hull_box_distance(hull: &[Pt], r: Box2) -> f64 {
    let n = hull.len();
    if n == 1 {
        return point_box_distance(hull[0], r);
    }
    if n == 2 {
        return segment_box_distance(hull[0], hull[1], r);
    }
    let corners = [(r.0, r.1), (r.2, r.1), (r.2, r.3), (r.0, r.3)];
    let holds = |c: Pt| (0..n).all(|i| cross(hull[i], hull[(i + 1) % n], c) >= 0.0);
    if corners.into_iter().any(holds) {
        return 0.0;
    }
    (0..n)
        .map(|i| segment_box_distance(hull[i], hull[(i + 1) % n], r))
        .fold(f64::MAX, f64::min)
}

/// The distance between two boxes, 0 when they meet.
fn box_box_distance(a: Box2, b: Box2) -> f64 {
    let dx = (b.0 - a.2).max(a.0 - b.2).max(0.0);
    let dy = (b.1 - a.3).max(a.1 - b.3).max(0.0);
    dx.hypot(dy)
}

/// The distance from `p` to the box `r`, 0 inside it.
fn point_box_distance(p: Pt, r: Box2) -> f64 {
    box_box_distance((p.0, p.1, p.0, p.1), r)
}

/// The distance from `p` to the segment `a`–`b`.
fn point_segment_distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Whether the segments `a`–`b` and `c`–`d` meet, touching included.
fn segments_meet(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    let within = |p: Pt, q: Pt, r: Pt| {
        r.0 >= p.0.min(q.0) && r.0 <= p.0.max(q.0) && r.1 >= p.1.min(q.1) && r.1 <= p.1.max(q.1)
    };
    (d1 == 0.0 && within(c, d, a))
        || (d2 == 0.0 && within(c, d, b))
        || (d3 == 0.0 && within(a, b, c))
        || (d4 == 0.0 && within(a, b, d))
}

/// The distance from the segment `a`–`b` to the box `r`, 0 when it meets the box (an end inside included). Apart, the
/// nearest pair is an end of the segment and the box, or a corner of the box and the segment.
fn segment_box_distance(a: Pt, b: Pt, r: Box2) -> f64 {
    let corners = [(r.0, r.1), (r.2, r.1), (r.2, r.3), (r.0, r.3)];
    let inside = |p: Pt| p.0 >= r.0 && p.0 <= r.2 && p.1 >= r.1 && p.1 <= r.3;
    if inside(a) || inside(b) || (0..4).any(|i| segments_meet(a, b, corners[i], corners[(i + 1) % 4])) {
        return 0.0;
    }
    corners
        .iter()
        .map(|&c| point_segment_distance(c, a, b))
        .chain([point_box_distance(a, r), point_box_distance(b, r)])
        .fold(f64::MAX, f64::min)
}

/// The winding number of the closed path of `edges` around `p`, each edge by its chord (a point on an edge counts as
/// outside; the caller tests the edges first, and outside every curve's hull a curve winds as its chord does).
fn winding(p: Pt, edges: &[Seg]) -> i32 {
    edges
        .iter()
        .map(|e| {
            let (a, b) = (e.from, e.to);
            if a.1 <= p.1 {
                i32::from(b.1 > p.1 && cross(a, b, p) > 0.0)
            } else {
                -i32::from(b.1 <= p.1 && cross(a, b, p) < 0.0)
            }
        })
        .sum()
}

/// The bounding box of points: (min x, min y, max x, max y).
fn box_of(points: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    points
        .iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        })
}

/// The command line's line about the page findings says what they are: an imported folio's empty
/// title-block fields were summed up as "unresolved wire ends, unknown styles, overflowing table texts".
#[test]
fn the_page_findings_summary_names_their_kinds() {
    use ew_api::output::{PageFindingAt, page_findings_summary};
    use ew_scene::forms::{BindingFinding, CellOwner, CellRef, FormFinding};
    let empty = |index| PageFindingAt {
        folio: "1".into(),
        finding: PageFinding::Form(FormFinding::Binding {
            cell: CellRef {
                owner: CellOwner::TitleBlock,
                index,
            },
            finding: BindingFinding::Unresolved {
                placeholder: "{page.title}".into(),
            },
        }),
    };
    let end = PageFindingAt {
        folio: "1".into(),
        finding: PageFinding::UnresolvedEnd {
            connection: Id::from_uuid(Uuid::from_u128(1)),
        },
    };
    assert_eq!(page_findings_summary(&[]), None);
    assert_eq!(
        page_findings_summary(&[empty(0), end, empty(1)]).as_deref(),
        Some("3 page findings: 2 empty fields in a frame or title block, 1 unresolved wire end")
    );
    // A text a cell cut is still a text too long for its cell, and the line names it with the pages it was cut on.
    let cut = |folio: &str| PageFindingAt {
        folio: folio.into(),
        finding: PageFinding::Form(FormFinding::Overflow {
            cell: CellRef {
                owner: CellOwner::TitleBlock,
                index: 8,
            },
            text: "End user: Example Machines and Mixing Plants".into(),
            kind: ew_scene::forms::OverflowKind::Truncated,
        }),
    };
    assert_eq!(
        page_findings_summary(&[cut("1"), cut("2")]).as_deref(),
        Some(
            "2 page findings: 2 texts too long for their cells; printed shortened with \"…\": \
             \"End user: Example Machines and Mixing Plants\" (2 pages)"
        )
    );
}

/// A symbol's own multi-language text prints in the project's print language, as its title block and its lists do;
/// a project that names no language prints the neutral text.
#[test]
fn a_symbols_own_text_prints_in_the_projects_language() {
    fn glyphs(items: &[ew_dl::Item], out: &mut Vec<String>) {
        for i in items {
            match &i.kind {
                ItemKind::Glyphs(run) => out.push(run.text.clone()),
                ItemKind::Group(g) => glyphs(&g.items, out),
                _ => {}
            }
        }
    }
    let printed = |language: Option<&str>| -> Vec<String> {
        let (mut project, records, mut lib) = crate::common::sample_records();
        project.languages =
            language.map(|l| serde_json::from_value(json!({"source": l})).expect("languages"));
        for doc in &mut lib {
            if let ew_schema::LibDocument::Symbol(s) = doc {
                let mut v = serde_json::to_value(&*s).expect("a symbol");
                for g in v
                    .get_mut("graphics")
                    .and_then(|g| g.as_array_mut())
                    .into_iter()
                    .flatten()
                {
                    if g["text"]["text"] == "3~" {
                        g["text"]["text"] = json!({"en": "3-phase", "nl": "3-fasen"});
                    }
                }
                *s = serde_json::from_value(v).expect("a symbol");
            }
        }
        let s = crate::common::session_of(project, records, lib);
        let q = s.query();
        let mut out = Vec::new();
        for v in page_views(&q) {
            glyphs(
                &ew_api::output::page_layer(&q, v.entry.page, Layer::Symbols)
                    .list
                    .items,
                &mut out,
            );
        }
        out.retain(|t| t.starts_with("3-"));
        out.dedup();
        out
    };
    assert_eq!(printed(Some("nl")), ["3-fasen"]);
    assert_eq!(printed(Some("en")), ["3-phase"]);
}
