// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The report-pages provider hook: the session installs the report engine, so `page_order`
//! includes the generated report pages of the sample project and settles the TOC page count (doc 09 §3.1); a `Q`
//! without a provider has none; the TOC page count starts from its closed form, so
//! large projects settle and every page is listed once; a provider that breaks the contract is reported and
//! still loses no page; the provider is configuration, and a cycle through the page order is a note.

use crate::common;

use std::rc::Rc;
use std::sync::Arc;

use ew_api::AnyCommand;
use ew_derive::{
    BomMode, BomRows, DrawnPageOrder, GeneratedPage, Origin, PageOrder, PageOrderV, PageRef,
    PageRefStructure, PageTitle, Q, RecordingTracker, ReportPagesProvider, TbValue, TitleBlockValues,
};
use ew_ids::Id;
use ew_ids::v5;
use ew_mltext::MlText;
use ew_schema::Record;
use ew_schema::{ReportBlock, ReportKind, ReportSource};

/// The sample's pages without the report engine: the title page, the ten drawn pages and the three section
/// dividers.
const PAGES_WITHOUT_REPORTS: usize = 14;

/// The ID of the sample's table of contents block (folio 2).
fn toc_block() -> Id<ReportBlock> {
    let (_, records, _) = common::sample_records();
    records
        .iter()
        .find_map(|r| match r {
            Record::ReportBlock(b) if b.first_folio == Some(2) => Some(b.id),
            _ => None,
        })
        .expect("the table of contents")
}

fn title(q: &Q, page: PageRef) -> String {
    // The sample prints English: its titles' English (the standard layout's are in English and Dutch).
    ew_derive::text_in(&q.get::<PageTitle>(page), None).to_owned()
}

#[test]
fn the_sample_page_order_includes_the_generated_pages_with_three_toc_pages() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());

    // Front matter 1, 2, 2.1, 2.2 and the wire colour and size table 3; sections 1, 2 and 9 with their dividers; the
    // generated folios of section 9 around 902.
    let labels = order.labels();
    assert_eq!(&labels[..6], ["1", "2", "2.1", "2.2", "3", "100"]);
    let at = |l: &str| {
        labels
            .iter()
            .position(|x| *x == l)
            .unwrap_or_else(|| panic!("no folio {l}"))
    };
    assert!(at("900") < at("901") && at("901") < at("902") && at("902") < at("903"));
    for f in [
        "903", "904", "905", "906", "907", "908", "909", "910", "911", "912", "913", "914", "925",
    ] {
        assert!(labels.contains(&f), "folio {f} is missing");
    }
    // The hole table of 25 holes runs on to 925.1; the fluid lists stand after it.
    assert_eq!(at("925.1"), at("925") + 1);
    assert!(at("925.1") < at("930"));

    // A list of more than one page continues on the pages right after it (the parts list 901 on 901.1, the wire list
    // 907 on 907.1), and a layout's legend follows its layout (902.1 after 902).
    for (list, next) in [("901", "901.1"), ("907", "907.1"), ("902", "902.1")] {
        assert_eq!(at(next), at(list) + 1, "{next} follows {list}");
    }

    // The TOC fixpoint (doc 09 §3.1): more pages than two TOC pages of 23 rows hold need three; the count is stable.
    assert!(order.len() > 46);
    assert_eq!(order.toc_pages, 3);
    assert!(order.fixpoint_reached);

    // Generated pages are `Report` pages after drawn ones, with titles from their blocks.
    let toc = toc_block();
    let toc1 = PageRef::Generated { block: toc, index: 0 };
    let toc2 = PageRef::Generated { block: toc, index: 1 };
    let toc3 = PageRef::Generated { block: toc, index: 2 };
    assert_eq!(order.entry(toc1).map(|e| e.origin), Some(Origin::Generated));
    assert_eq!(title(&q, toc1), "Table of Contents 1");
    assert_eq!(title(&q, toc2), "Table of Contents 2");
    assert_eq!(title(&q, toc3), "Table of Contents 3");

    // The TOC's row ranges: 23 rows on 2 and on 2.1, the rest on 2.2 (clamped to the page count).
    let n = u32::try_from(order.len()).unwrap();
    assert_eq!(order.generated(toc1).map(|g| g.rows.clone()), Some(0..23));
    assert_eq!(order.generated(toc2).map(|g| g.rows.clone()), Some(23..46));
    assert_eq!(order.generated(toc3).map(|g| g.rows.clone()), Some(46..n));
    let g = order.generated(toc1).unwrap();
    assert_eq!(g.id, v5::report_page_id(toc, 0));
    assert_eq!(g.page_count, 3);

    // Prev/Next run through the generated pages (FR-PAG-013): 1 has no Prev, the valve terminal's configuration 933
    // no Next.
    let first = order.entries[0].page;
    assert!(order.prev(first).is_none());
    assert_eq!(order.next(first).map(|e| e.page), Some(toc1));
    assert_eq!(order.next(toc1).map(|e| e.page), Some(toc2));
    let last = order.entries.last().unwrap().page;
    assert!(order.next(last).is_none());
    assert_eq!(title(&q, last), "Valve-terminal configuration");
}

/// A generated page of a block outside every section (the TOC) takes the structure all drawn pages share: with the
/// title page in +CAB like every other drawn page, its title block prints `+CAB`; in the sample as it is, whose title
/// page has no location, the drawn pages disagree and it has none.
#[test]
fn the_toc_pages_take_the_structure_all_drawn_pages_share() {
    let rds = Default::default();
    let toc = toc_block();
    let toc_pages = [0, 1].map(|index| PageRef::Generated { block: toc, index });
    let s = common::sample();
    let q = s.query();
    for page in toc_pages {
        assert_eq!(q.get::<PageRefStructure>(page).render(&rds), "", "{page:?}");
        let tb = q.get::<TitleBlockValues>(page);
        // The current revision (D-05): the sample's open V1.0, on every page; it names no checker.
        assert_eq!(
            tb.get("revision.current.label"),
            Some(&TbValue::Text("V1.0".to_owned())),
            "{page:?}"
        );
        assert_eq!(tb.get("revision.current.checker.name"), None, "{page:?}");
    }

    // The title page in the structure of folio 101: every drawn page agrees.
    let (project, mut records, lib) = common::sample_records();
    let shared = records
        .iter()
        .find_map(|r| match r {
            Record::Page(p) if p.folio.number == 101 => Some(p.structure.clone()),
            _ => None,
        })
        .expect("folio 101");
    let title = records
        .iter_mut()
        .find_map(|r| match r {
            Record::Page(p) if p.folio.number == 1 => Some(p),
            _ => None,
        })
        .expect("folio 1");
    assert_ne!(title.structure, shared, "the title page has no location");
    title.structure = shared;
    let s = common::session_of(project, records, lib);
    let q = s.query();
    for page in toc_pages {
        assert_eq!(q.get::<PageRefStructure>(page).render(&rds), "+CAB", "{page:?}");
        let tb = q.get::<TitleBlockValues>(page);
        assert_eq!(
            tb.get("page.location"),
            Some(&TbValue::Text("+CAB".to_owned())),
            "{page:?}"
        );
    }
}

#[test]
fn a_q_without_the_report_engine_has_no_generated_pages() {
    let s = common::sample();
    let mut q = Q::new(&s.world().model);
    assert!(!q.has_report_pages());
    let order = q.get::<PageOrder>(());
    assert!(order.entries.iter().all(|e| e.origin != Origin::Generated));
    // One TOC page would suffice.
    assert_eq!(order.len(), PAGES_WITHOUT_REPORTS);
    assert_eq!(order.toc_pages, 1);
}

#[test]
fn the_drawn_page_order_keeps_the_relative_order_of_page_order() {
    let s = common::sample();
    let q = s.query();
    let full = q.get::<PageOrder>(());
    let drawn = q.get::<DrawnPageOrder>(());
    assert_eq!(drawn.len(), PAGES_WITHOUT_REPORTS);
    let projected: Vec<PageRef> = full
        .entries
        .iter()
        .map(|e| e.page)
        .filter(|p| !matches!(p, PageRef::Generated { .. }))
        .collect();
    let own: Vec<PageRef> = drawn.entries.iter().map(|e| e.page).collect();
    assert_eq!(projected, own);
}

#[test]
fn bom_rows_do_not_depend_on_the_report_engine() {
    let s = common::sample();
    let with = s.query();
    let without = Q::new(&s.world().model);
    for mode in [BomMode::Component, BomMode::Assembly] {
        assert_eq!(*with.get::<BomRows>(mode), *without.get::<BomRows>(mode));
    }
    // And the page order evaluates BOM pagination without a query cycle.
    assert!(with.get::<PageOrder>(()).len() > PAGES_WITHOUT_REPORTS);
}

/// A provider with a scripted page count per block: the TOC block gets `toc(toc_pages)` pages (the contract asks for
/// exactly `toc_pages`), which page `toc.rows_per_page` rows each (the trait's `toc_pages`); the block of folio 901
/// gets `extra` pages at folio 902 (colliding with the drawn 902); every other block none.
struct Scripted {
    extra: u32,
    toc: fn(u32) -> u32,
}

impl ReportPagesProvider for Scripted {
    fn pages(&self, q: &Q, id: Id<ReportBlock>, toc_pages: u32) -> Vec<GeneratedPage> {
        let Some(b) = q.report_blocks().get(id) else {
            return Vec::new();
        };
        if b.embedded.is_some() {
            return Vec::new();
        }
        let toc = matches!(b.source, ReportSource::Kind(ReportKind::Toc));
        // Only one non-TOC block (901) gets pages, so the script controls the count exactly.
        if !toc && b.first_folio != Some(901) {
            return Vec::new();
        }
        let (count, folio) = if toc {
            ((self.toc)(toc_pages), 2)
        } else {
            (self.extra, 902)
        };
        (0..count)
            .map(|k| GeneratedPage {
                id: v5::report_page_id(id, k),
                block: id,
                index: k,
                section: b.section,
                number: folio,
                label: if k == 0 {
                    folio.to_string()
                } else {
                    format!("{folio}.{k}")
                },
                title: MlText::neutral(&format!("page {k}")),
                rows: 0..0,
                group: None,
                form: b.form,
                page_count: count,
                note: None,
                printed: true,
            })
            .collect()
    }
}

/// A provider that keeps the contract: `toc_pages` TOC pages.
fn scripted(extra: u32) -> Arc<Scripted> {
    Arc::new(Scripted { extra, toc: |t| t })
}

/// Every page of the order is listed by exactly one TOC row: the TOC pages' row ranges, in page order, run
/// contiguously from 0 to the page count (a range may be empty: a blank TOC page, never a missing row).
fn assert_toc_lists_every_page_once(order: &PageOrderV) {
    let toc = toc_block();
    let mut pages: Vec<&GeneratedPage> = order
        .entries
        .iter()
        .filter(|e| matches!(e.page, PageRef::Generated { block, .. } if block == toc))
        .filter_map(|e| order.generated(e.page))
        .collect();
    pages.sort_by_key(|g| g.index);
    assert!(!pages.is_empty(), "the TOC has no pages");
    let mut next = 0u32;
    for g in &pages {
        assert_eq!(g.rows.start, next, "TOC page {} starts at {:?}", g.index, g.rows);
        assert!(g.rows.end >= g.rows.start);
        next = g.rows.end;
    }
    assert_eq!(next as usize, order.len(), "the TOC rows end at the page count");
    // And each page of the order appears once.
    let mut refs: Vec<PageRef> = order.entries.iter().map(|e| e.page).collect();
    refs.sort();
    refs.dedup();
    assert_eq!(refs.len(), order.len());
}

#[test]
fn large_projects_settle_the_toc_with_every_page_listed_once() {
    let s = common::sample();
    let fixed = PAGES_WITHOUT_REPORTS as u32;
    // D = 13 + extra other pages, 23 rows per TOC page, one TOC block: n = ceil(D / 22). 13 fixed pages + 8 = 21 others
    // settle at 1 TOC page; 548 others need 25 (24 pages hold 552 rows, short of 548 + 24); 10,013 need 456.
    for (extra, toc_pages) in [(8, 1), (535, 25), (600, 28), (2_000, 92), (10_000, 456)] {
        let q = Q::new(&s.world().model).with_report_pages(scripted(extra));
        let order = q.get::<PageOrder>(());
        assert!(order.fixpoint_reached, "{extra} extra pages: not settled");
        assert_eq!(order.toc_pages, toc_pages, "{extra} extra pages");
        assert_eq!(order.len() as u32, fixed + extra + toc_pages);
        assert!(order.toc_pages * 23 >= order.len() as u32);
        assert_toc_lists_every_page_once(&order);
    }
}

#[test]
fn a_provider_that_breaks_the_toc_count_is_reported_and_still_lists_every_page() {
    let s = common::sample();
    // The TOC block answers one page more than asked: the count never settles (EW-CORE-025).
    let q = Q::new(&s.world().model).with_report_pages(Arc::new(Scripted {
        extra: 0,
        toc: |t| t + 1,
    }));
    let order = q.get::<PageOrder>(());
    assert!(!order.fixpoint_reached);
    assert_eq!(order.len(), PAGES_WITHOUT_REPORTS + 2);
    assert_toc_lists_every_page_once(&order);

    // One TOC page whatever is asked, for 613 other pages: the count asked for grows to 27 (613 rows and the one page
    // the provider gives, at 23 a page) and never settles; the one page lists them all (overflowing; the finding
    // reports it) rather than dropping any.
    let q = Q::new(&s.world().model).with_report_pages(Arc::new(Scripted {
        extra: 600,
        toc: |_| 1,
    }));
    let order = q.get::<PageOrder>(());
    assert!(!order.fixpoint_reached);
    assert_eq!(order.toc_pages, 27);
    assert_eq!(order.len(), PAGES_WITHOUT_REPORTS + 600 + 1);
    assert_toc_lists_every_page_once(&order);
}

#[test]
fn installing_the_report_engine_discards_values_cached_without_it() {
    let s = common::sample();
    let q = Q::new(&s.world().model);
    assert_eq!(q.get::<PageOrder>(()).len(), PAGES_WITHOUT_REPORTS);
    // The provider is configuration: installing it late must not leave the provider-less order cached.
    let mut q = q.with_report_pages(ew_reports::engine());
    assert!(q.has_report_pages());
    assert_eq!(q.diagnostics().cached("page_order"), 0);
    assert_eq!(*q.get::<PageOrder>(()), *s.query().get::<PageOrder>(()));
}

#[test]
fn the_page_order_reads_only_through_tracked_queries() {
    let s = common::sample();
    let rec = Rc::new(RecordingTracker::new());
    let q = Q::with_recorder(&s.world().model, Rc::clone(&rec)).with_report_pages(ew_reports::engine());
    let order = q.get::<PageOrder>(());
    assert!(order.len() > PAGES_WITHOUT_REPORTS);
    let reads = rec.reads();
    assert!(!reads.is_empty());
    // Every model read of the evaluation, the provider's included, is attributed to a query, so a memo
    // engine can verify it (ADR-0002 decision 1); whether a provider is installed is configuration that no
    // query body can observe (`Q::has_report_pages` takes `&mut Q`, see its compile_fail doctest).
    assert!(reads.iter().all(|r| r.query.is_some()), "an untracked read");
    let evaluated = rec.evaluated();
    assert_eq!(evaluated.iter().filter(|(f, _)| *f == "page_order").count(), 1);
    assert!(evaluated.iter().any(|(f, _)| *f == "report_block_pages"));
}

/// A provider that reads a TOC's rows (which read the page order) from inside the pagination of block
/// 901, then answers like the report engine: a query cycle.
struct ReadsTheToc;

impl ReportPagesProvider for ReadsTheToc {
    fn pages(&self, q: &Q, id: Id<ReportBlock>, toc_pages: u32) -> Vec<GeneratedPage> {
        if q.report_blocks()
            .get(id)
            .is_some_and(|b| b.first_folio == Some(901))
        {
            let rows = ew_reports::rows_of(q, toc_block());
            assert!(!rows.is_derived());
        }
        ew_reports::engine().pages(q, id, toc_pages)
    }
}

#[test]
fn a_row_source_that_reads_the_page_order_gets_no_panic() {
    let s = common::sample();
    let q = Q::new(&s.world().model).with_report_pages(Arc::new(ReadsTheToc));
    let order = q.get::<PageOrder>(());
    assert!(order.labels().contains(&"901"));
}

#[test]
fn a_generated_page_on_a_drawn_folio_follows_the_drawn_page() {
    let s = common::sample();
    let q = Q::new(&s.world().model).with_report_pages(scripted(2));
    let order = q.get::<PageOrder>(());
    let labels = order.labels();
    let i = labels.iter().position(|l| *l == "902").unwrap();
    // Doc 09 §3.1: origin breaks the tie (drawn < divider < generated), so no page is lost (EW-CORE-022 is
    // the checker's finding).
    assert_eq!(&labels[i..i + 3], ["902", "902", "902.1"]);
    assert_eq!(order.entries[i].origin, Origin::Drawn);
    assert_eq!(order.entries[i + 1].origin, Origin::Generated);
}

/// The sample with an empty safety I/O list at 960 (the default `empty`, omit; the sample has no safety channel): the
/// list is a place, beside the page order. The order, the rows of the sample's contents and the pages an export of the
/// whole project takes are the same as without the block; an export that names 960 is refused, the window draws it.
/// The window shows the place as "960" marked generated and not printed, with "No rows yet." and what gives a safety
/// I/O list its rows, and the Report blocks list shows its folio, no printed page and "no rows yet", and opens the
/// place. The folio stays held: `page.create` at 960 is refused, and succeeds once the block is deleted.
#[test]
fn an_empty_report_block_is_a_place_that_the_window_shows_and_no_output_prints() {
    use ew_api::output::{ExportOptions, NavKind, NavRole, PageSelection, page_uuid, page_view};
    use serde_json::json;

    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    let labels = |s: &ew_api::Session, screen: bool, pages: PageSelection| {
        s.export_pages(&ExportOptions {
            pages,
            screen,
            ..ExportOptions::default()
        })
        .map(|e| e.pages.iter().map(|p| p.label.clone()).collect::<Vec<_>>())
        .map_err(|e| e.to_string())
    };
    // The folios an export of the whole project takes.
    let whole = |s: &ew_api::Session| {
        let q = s.query();
        let order = q.get::<PageOrder>(());
        PageSelection::All
            .resolve(&order, q.sections())
            .expect("the whole project")
            .into_iter()
            .map(|i| order.entries[i].folio.clone())
            .collect::<Vec<_>>()
    };
    let before = s.query().get::<PageOrder>(());
    let whole_before = whole(&s);
    let toc_before = toc_rows(&s);
    assert!(
        toc_before.iter().any(|t| !t.rows.is_empty()),
        "the sample's contents list its pages"
    );

    let block = create_block(&mut s, "safety_io_list", 960);
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let place = PageRef::Generated { block, index: 0 };
    assert_eq!(order.entries, before.entries, "the printed order is the same");
    assert_eq!(order.by_folio("960"), None);
    assert_eq!(
        order
            .places
            .iter()
            .map(|e| (e.page, e.folio.as_str()))
            .collect::<Vec<_>>(),
        [(place, "960")]
    );
    assert_eq!(order.shown(place).map(|e| e.folio.as_str()), Some("960"));
    assert_eq!(whole(&s), whole_before, "an export takes the same pages");
    assert_eq!(toc_rows(&s), toc_before, "the contents list the same rows");
    assert_eq!(
        labels(&s, false, PageSelection::Folios(vec!["960".into()])),
        Err("page selection: 960 is not printed because the report has no rows yet".to_owned()),
    );
    assert_eq!(
        labels(&s, true, PageSelection::Folios(vec!["960".into()])),
        Ok(vec!["960".to_owned()]),
        "the window draws the place"
    );
    let entry = order.shown(place).expect("the place").clone();
    let table = page_view(&q, &entry).table.expect("the place's table");
    assert!(table.rows.is_empty());
    assert_eq!(
        table.note,
        Some(format!(
            "No rows yet. {}",
            ew_reports::words::fills_in("safety_io_list", "en-GB")
        ))
    );

    let pages = s.navigator_table(NavKind::Pages);
    let row = pages
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Page && n.label == "960")
        .expect("960 in Pages");
    assert_eq!(row.badges, ["generated", "not printed"]);
    let blocks = s.navigator_table(NavKind::Blocks);
    let node = blocks
        .nodes
        .iter()
        .find(|n| n.role == NavRole::ReportBlock && n.records == [block.as_uuid()])
        .expect("the block in Report blocks");
    assert_eq!((node.cells[2].as_str(), node.cells[4].as_str()), ("960", "0"));
    assert_eq!(node.badges, ["no rows yet"]);
    assert_eq!(node.open.as_ref().map(|o| o.page), Some(page_uuid(place)));

    let page_at_960 = AnyCommand {
        name: "page.create".into(),
        params: json!({"number": 960}),
    };
    assert!(s.execute(&page_at_960).is_err(), "the place holds its folio");
    common::run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "report_block", "id": block.as_uuid().to_string()}]}),
    );
    s.execute(&page_at_960)
        .expect("960 is free once the block is gone");
}

/// The block fills: a device gives a device list its rows, and its place becomes its first printed page under the same
/// page ID (an open tab stays); with the device gone again the page is a place again.
#[test]
fn a_place_that_fills_is_printed_under_the_same_page_and_returns_when_it_empties() {
    use serde_json::json;

    let mut s = empty_project();
    let block = create_block(&mut s, "device_list", 912);
    let place = PageRef::Generated { block, index: 0 };
    let held = |s: &ew_api::Session| {
        let order = s.query().get::<PageOrder>(());
        (
            order.entry(place).is_some(),
            order.places.iter().any(|e| e.page == place),
        )
    };
    assert_eq!(held(&s), (false, true));
    common::run_cmd(&mut s, "device.create", json!({"letter": "X", "strip": {}}));
    assert_eq!(held(&s), (true, false), "a device gives the list a printed page");
    s.undo(&ew_api::Origin::Gui).expect("undo the device");
    assert_eq!(held(&s), (false, true), "the place returns");
}

/// A project of the format's first version with a safety I/O list it has no safety channel for, stored as an earlier version stores
/// it (no `empty` member: its pages omitted), prints page for page what the project prints without it: the list is a
/// place at its folio, never a page of the order.
#[test]
fn an_earlier_projects_empty_list_stays_out_of_its_print() {
    let tmp = ew_testdir::Tmp::new("empty-lists");
    let open = |name: &str, extra: Option<&str>| {
        let dir = tmp.path(name);
        ew_testdir::copy_dir(&common::repo().join("fixtures/format/0.1/J-E-2416.ew"), &dir);
        if let Some(line) = extra {
            let blocks = dir.join("report-blocks.jsonl");
            let mut text = std::fs::read_to_string(&blocks).expect("the report blocks");
            text.push_str(line);
            text.push('\n');
            std::fs::write(&blocks, text).expect("write the report blocks");
        }
        let mut store = ew_api::StoreOptions::new("0.0.0-test");
        store.state_dir = Some(tmp.path(&format!("{name}-state")));
        ew_api::Session::open(
            &dir,
            store,
            ew_api::SessionOptions::default(),
            ew_api::Recovery::Keep,
        )
        .expect("it opens")
        .0
    };
    let without = open("without.ew", None);
    let with = open(
        "with.ew",
        Some(
            r#"{"$k":"report_block","id":"0e000000-0000-4000-8000-000000000912","source":{"kind":"safety_io_list"},"form":"ec586fad-385b-599d-a76d-59c893506f00","section":"53982f3c-0b34-5e75-bbce-383bde640997","first_folio":912,"title":"Safety I/O list"}"#,
        ),
    );
    assert_eq!(with.page_labels(), without.page_labels(), "the same pages print");
    let order = with.query().get::<PageOrder>(());
    assert_eq!(
        order.places.iter().map(|e| e.folio.as_str()).collect::<Vec<_>>(),
        ["912"]
    );
}

/// A section a person makes in the sample, "Safety", with a divider: the section, and its divider's folio.
fn safety_section(s: &mut ew_api::Session) -> (Id<ew_schema::Section>, String) {
    let receipt = common::run_cmd(
        s,
        "section.create",
        serde_json::json!({"number": 50, "folio_range": [5000, 5099], "title": "Safety", "divider": true}),
    );
    (
        receipt.outcome.primary.expect("the section").1.cast(),
        "5000".to_owned(),
    )
}

/// A divider introduces what its section holds (doc 09 §3.1, "A divider's place"): a section that holds no page that
/// prints has its divider as a place, shown in Pages "not printed" and opened by the window, but not in the order, the
/// contents, an export (one that names its folio is refused in words), Prev/Next or the page digests. A drawn page made
/// in the section makes the divider print, with no command of its own; deleting the page makes it a place again.
#[test]
fn a_divider_of_a_section_that_holds_nothing_is_a_place_until_a_page_prints() {
    use ew_api::output::{ExportOptions, NavKind, NavRole, PageSelection, page_digest};
    use serde_json::json;

    let (project, records, lib) = common::sample_records();
    let mut s = common::session_of(project, records, lib);
    let before = s.query().get::<PageOrder>(());
    let toc_before = toc_rows(&s);
    let (section, folio) = safety_section(&mut s);
    let divider = PageRef::Divider(section);
    let export = |s: &ew_api::Session, screen: bool| {
        s.export_pages(&ExportOptions {
            pages: PageSelection::Folios(vec![folio.clone()]),
            screen,
            ..ExportOptions::default()
        })
        .map(|e| e.pages.iter().map(|p| p.label.clone()).collect::<Vec<_>>())
        .map_err(|e| e.to_string())
    };
    {
        let q = s.query();
        let order = q.get::<PageOrder>(());
        assert_eq!(order.entries, before.entries, "the printed order is the same");
        assert!(order.places.iter().any(|e| e.page == divider && e.folio == folio));
        assert_eq!(toc_rows(&s), toc_before, "the contents list the same rows");
        assert_eq!(page_digest(&q, divider), None, "no digest for a place");
    }
    assert_eq!(
        export(&s, false),
        Err(format!(
            "page selection: {folio} is not printed because section 50 has no printed pages yet"
        ))
    );
    assert_eq!(
        export(&s, true),
        Ok(vec![folio.clone()]),
        "the window draws the place"
    );
    let pages = s.navigator_table(NavKind::Pages);
    let row = pages
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Page && n.label == folio)
        .expect("the divider in Pages");
    assert_eq!(row.badges, ["not printed"]);

    let page = common::run_cmd(
        &mut s,
        "page.create",
        json!({"section": section.as_uuid().to_string(), "number": 5001}),
    )
    .outcome
    .primary
    .expect("the page")
    .1;
    let drawn = PageRef::Drawn(Id::from_uuid(page.as_uuid()));
    {
        let q = s.query();
        let order = q.get::<PageOrder>(());
        assert!(order.entry(divider).is_some(), "the divider prints");
        assert_eq!(order.prev(drawn).map(|e| e.page), Some(divider));
        assert!(page_digest(&q, divider).is_some());
    }
    s.undo(&ew_api::Origin::Gui).expect("undo the page");
    let order = s.query().get::<PageOrder>(());
    assert!(order.entry(divider).is_none(), "a place again");
    assert!(
        order.entries.iter().all(|e| e.folio != folio),
        "Prev/Next never reach it"
    );
}

/// A section that holds only a list without rows prints neither the list nor the divider; once the list has rows both
/// print. A section that holds only a list that prints one page while empty (`empty: one_page`) prints its divider.
#[test]
fn a_divider_prints_once_its_sections_list_prints() {
    use serde_json::json;

    let mut s = empty_project();
    let (section, _) = safety_section(&mut s);
    let divider = PageRef::Divider(section);
    let block = create_block_in(&mut s, "device_list", 5010, Some(section), json!(null));
    let printed = |s: &ew_api::Session| {
        let order = s.query().get::<PageOrder>(());
        let list = PageRef::Generated { block, index: 0 };
        (order.entry(divider).is_some(), order.entry(list).is_some())
    };
    assert_eq!(
        printed(&s),
        (false, false),
        "an empty list and its section's divider are places"
    );
    common::run_cmd(&mut s, "device.create", json!({"letter": "X", "strip": {}}));
    assert_eq!(
        printed(&s),
        (true, true),
        "a device gives the list a page, and the divider prints"
    );
    s.undo(&ew_api::Origin::Gui).expect("undo the device");
    assert_eq!(printed(&s), (false, false));

    let mut s = empty_project();
    let (section, _) = safety_section(&mut s);
    let block = create_block_in(
        &mut s,
        "device_list",
        5010,
        Some(section),
        json!({"one_page": "No devices"}),
    );
    let order = s.query().get::<PageOrder>(());
    assert!(
        order.entry(PageRef::Generated { block, index: 0 }).is_some(),
        "a list that prints one page while empty"
    );
    assert!(
        order.entry(PageRef::Divider(section)).is_some(),
        "and its section's divider"
    );
}

/// A new project from the built-in template.
fn empty_project() -> ew_api::Session {
    ew_api::Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        ew_api::SessionOptions::default(),
    )
    .expect("built-in basic project")
}

/// A report block of `kind` at `folio` on the no-grid frame, as the window makes it: with the frame and its title block
/// where the project does not hold them yet.
fn create_block(s: &mut ew_api::Session, kind: &str, folio: u32) -> Id<ReportBlock> {
    create_block_in(s, kind, folio, None, serde_json::Value::Null)
}

/// [`create_block`] in `section`, with the policy `empty` for a list without rows (`null`: the default).
fn create_block_in(
    s: &mut ew_api::Session,
    kind: &str,
    folio: u32,
    section: Option<Id<ew_schema::Section>>,
    empty: serde_json::Value,
) -> Id<ReportBlock> {
    use serde_json::{Value, json};
    let repo = common::repo();
    let parse = |rel: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(repo.join(rel)).unwrap()).unwrap()
    };
    let nogrid = parse("content/forms/ew.frame.qet-a4-landscape-nogrid.json");
    let title_block = parse("content/forms/ew.titleblock.qet-a4.json");
    let held = nogrid["id"]
        .as_str()
        .and_then(|id| id.parse::<ew_ids::Uuid>().ok())
        .is_some_and(|id| s.query().forms().get(Id::from_uuid(id)).is_some());
    let mut params = json!({
        "source": {"kind": kind},
        "form": nogrid["id"],
        "first_folio": folio,
        "title": "List {n}",
    });
    if !held {
        params["form_copies"] = json!([nogrid, title_block]);
    }
    if let Some(section) = section {
        params["section"] = json!(section.as_uuid().to_string());
    }
    if !empty.is_null() {
        params["empty"] = empty;
    }
    let receipt = s
        .execute(&AnyCommand {
            name: "report_block.create".into(),
            params,
        })
        .expect("report_block.create");
    receipt.outcome.primary.expect("block").1.cast()
}

/// The rows of every table of contents of the project, in block order.
fn toc_rows(s: &ew_api::Session) -> Vec<ew_reports::RowSet> {
    let q = s.query();
    q.report_blocks()
        .iter()
        .filter(|(_, b)| matches!(b.source, ReportSource::Kind(ReportKind::Toc)))
        .map(|(id, _)| (*ew_reports::rows_of(&q, id)).clone())
        .collect()
}
