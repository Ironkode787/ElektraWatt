// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A list's pages print what its block chooses (doc 09 §3.8): the columns with their headings and widths, the
//! caption, the legend and the rows the model does not hold, in the project's language; the list pages on the
//! set's paper; the terminal diagram that names each terminal's strip. Over copies of the sample.

use crate::common;

use std::collections::BTreeMap;

use ew_api::Session;
use ew_api::output::{PageFrameOf, PageTableOf, RowExport, page_layer, row_export};
use ew_derive::{PageOrder, PageRef, text_in};
use ew_dl::{Item, ItemKind, Layer};
use ew_mltext::LangTag;
use ew_reports::{BlockRows, Registry};
use ew_scene::table::TableView;
use serde_json::{Value, json};

/// The ID of the sample's page-oriented block whose first folio is `folio`.
fn block_at(s: &Session, folio: u32) -> String {
    let q = s.query();
    q.report_blocks()
        .iter()
        .find(|(_, b)| b.first_folio == Some(folio) && b.embedded.is_none())
        .map(|(id, _)| id.as_uuid().to_string())
        .unwrap_or_else(|| panic!("a block at {folio}"))
}

fn set(s: &mut Session, block: &str, path: &str, value: Value) {
    common::run_cmd(
        s,
        "fields.set",
        json!({"kind": "report_block", "targets": [block], "path": path, "value": value}),
    );
}

/// The generated pages of the block at `folio`, in page order.
fn pages_of(s: &Session, folio: u32) -> Vec<PageRef> {
    let block = block_at(s, folio);
    s.query()
        .get::<PageOrder>(())
        .entries
        .iter()
        .filter(|e| matches!(e.page, PageRef::Generated { block: b, .. } if b.as_uuid().to_string() == block))
        .map(|e| e.page)
        .collect()
}

/// The printed table of `page`.
fn table(s: &Session, page: PageRef) -> TableView {
    s.query()
        .get::<PageTableOf>(page)
        .as_ref()
        .clone()
        .expect("a list page")
}

/// The texts of the glyph runs of `page`'s frame layer, groups included.
fn frame_texts(s: &Session, page: PageRef) -> Vec<String> {
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            match &item.kind {
                ItemKind::Glyphs(run) => out.push(run.text.clone()),
                ItemKind::Group(g) => walk(&g.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&page_layer(&s.query(), page, Layer::Frame).list.items, &mut out);
    out
}

/// Every page after the first of a list's folio run says "(continued)" in its title (doc 09 §3.2), which its tab and the
/// contents read, whatever its list kind and whatever row it starts with: the sample's generated pages walked, a title
/// that numbers its pages ({n}) aside.
#[test]
fn every_continuation_page_of_every_list_says_so_in_its_title() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let blocks = q.report_blocks();
    let mut walked = 0;
    for g in order.entries.iter().filter_map(|e| order.generated(e.page)) {
        let Some(before) = g.index.checked_sub(1).and_then(|index| {
            order.generated(PageRef::Generated {
                block: g.block,
                index,
            })
        }) else {
            continue;
        };
        let numbered = blocks.get(g.block).is_some_and(|b| {
            let raw = text_in(&b.title, None);
            raw.contains("{n}") || raw.contains("{count}")
        });
        if before.number != g.number || numbered {
            continue;
        }
        walked += 1;
        let title = text_in(&g.title, None);
        assert!(title.ends_with(" (continued)"), "{}: {title}", g.label);
    }
    assert!(walked > 0, "the sample's lists run onto further pages");
}

/// A list's page prints a tag without the structure its pages print (doc 13 §3.2): on a page of the sample's parts
/// list, whose pages are +CAB's, a device of +FLD carries its location (`+FLD-103M1`), as it sorts among +FLD's at the
/// foot of the parts list, and a device of +CAB prints without it; a CSV, which has no heading, prints both locations.
#[test]
fn a_list_page_prints_a_device_of_another_location_with_its_location() {
    use ew_reports::render::{RenderOptions, render};
    let s = common::sample();
    let page = pages_of(&s, 901)[0];
    let q = s.query();
    let device = |tag: &str| {
        ew_ids::Id::<ew_schema::Device>::from_uuid(
            s.resolve_reference(&format!("tag:{tag}")).expect("the device"),
        )
    };
    let on = |page: Option<PageRef>, tag: &str| {
        let opts = RenderOptions {
            page,
            ..RenderOptions::default()
        };
        render(&q, &ew_reports::Cell::Tag(device(tag)), &opts)
    };
    assert_eq!(on(Some(page), "-103M1"), "+FLD-103M1");
    assert_eq!(on(Some(page), "-101Q1"), "-101Q1");
    assert_eq!(on(None, "-103M1"), "+FLD-103M1");
    assert_eq!(on(None, "-101Q1"), "+CAB-101Q1");
}

/// A block's own columns print in its order, each with its width and its heading (or the kind's), and its
/// caption and legend print on every page; the CSV keeps every column of the kind.
#[test]
fn a_list_prints_the_columns_headings_widths_caption_and_legend_its_block_chooses() {
    let mut s = common::sample();
    let first = pages_of(&s, 903)[0];
    let before = table(&s, first);
    let at = |key: &str| {
        before
            .columns
            .iter()
            .position(|c| c.header == english("terminal_diagram", key))
    };
    let (side1, terminal) = (at("side1").expect("side 1"), at("terminal").expect("terminal"));
    let block = block_at(&s, 903);
    set(
        &mut s,
        &block,
        "columns",
        json!([
            {"key": "side1", "weight": 30},
            {"key": "terminal", "weight": 10, "heading": "Klem"},
        ]),
    );
    set(&mut s, &block, "caption", json!("Terminals of the sample"));
    set(&mut s, &block, "legend", json!("PE: protective earth"));
    let after = table(&s, first);
    let heads: Vec<(&str, u32)> = after
        .columns
        .iter()
        .map(|c| (c.header.as_str(), c.weight))
        .collect();
    assert_eq!(
        heads,
        [(english("terminal_diagram", "side1").as_str(), 30), ("Klem", 10)]
    );
    assert_eq!(after.caption.as_deref(), Some("Terminals of the sample"));
    assert_eq!(after.legend.as_deref(), Some("PE: protective earth"));
    // The same rows, their cells those of the two columns; the caption and the legend take a row each. What the list
    // says above its own columns goes with them.
    let listed = before.rows.iter().filter(|r| r.cells.len() > 1);
    for (row, was) in after.rows.iter().zip(listed) {
        assert_eq!(row.cells, [was.cells[side1].clone(), was.cells[terminal].clone()]);
    }
    let q = s.query();
    let rows = q.get::<BlockRows>(ew_ids::Id::from_uuid(block.parse().expect("a UUID")));
    let lists = pages_of(&s, 903);
    let listed: usize = lists.iter().map(|p| table(&s, *p).rows.len()).sum();
    assert_eq!(listed, rows.rows.len(), "every row is on a page");
    // The CSV keeps every column of the kind.
    let csv = row_export(&q, &RowExport::Report, Some("903"))
        .expect("903's rows")
        .csv;
    let header = csv.lines().next().expect("a header");
    for c in Registry::builtin()
        .by_name("terminal_diagram")
        .expect("the kind")
        .columns()
    {
        assert!(header.contains(c.english()), "{} in {header}", c.key);
    }
}

/// The English heading of the column `key` of report kind `kind`.
fn english(kind: &str, key: &str) -> String {
    Registry::builtin()
        .by_name(kind)
        .and_then(|k| k.columns().into_iter().find(|c| c.key == key))
        .map(|c| c.english().to_owned())
        .unwrap_or_else(|| panic!("{kind} has {key}"))
}

/// In a project whose language is Dutch a list prints its headings and its title block's labels in Dutch;
/// before, every heading and label printed its English. The wire list's block chooses no columns, so it prints the
/// columns its kind prints (`ReportKindDef::printed`, doc 13 §3.1), not every column of the list.
#[test]
fn a_dutch_project_prints_its_list_heads_and_title_block_labels_in_dutch() {
    let mut s = common::sample();
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({ "member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"} }),
    );
    let nl: LangTag = "nl-NL".parse().expect("a tag");
    let page = pages_of(&s, 907)[0];
    let heads: Vec<String> = table(&s, page).columns.into_iter().map(|c| c.header).collect();
    // The page prints each end of a wire on a line of its own (doc 13 §3.1): its heads are that form's.
    let def = Registry::builtin().by_name("wire_list").expect("the kind");
    let form = ew_reports::per_end::per_end_of(
        &def.columns(),
        def.printed().expect("the wire list names its printed columns"),
    )
    .expect("the wire list pairs its ends");
    let dutch: Vec<String> = form
        .iter()
        .map(|c| text_in(&c.heading, Some(&nl)).to_owned())
        .collect();
    let english: Vec<String> = form
        .iter()
        .map(|c| text_in(&c.heading, None).to_owned())
        .collect();
    assert_eq!(heads, dutch);
    assert_ne!(heads, english);
    let texts = frame_texts(&s, page);
    assert!(texts.iter().any(|t| t.starts_with("Omschrijving:")), "{texts:?}");
    assert!(!texts.iter().any(|t| t.starts_with("Description:")), "{texts:?}");
}

/// The State column of a Dutch terminal diagram holds its longest everyday word on one line, also where the block prints
/// every column the kind has.
#[test]
fn a_dutch_terminal_diagram_with_every_column_keeps_its_state_on_one_line() {
    let mut s = common::sample();
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({ "member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"} }),
    );
    let columns: Vec<Value> = (Registry::builtin().by_name("terminal_diagram").expect("the kind"))
        .columns()
        .iter()
        .map(|c| json!({"key": c.key, "weight": c.weight}))
        .collect();
    let block = block_at(&s, 903);
    set(&mut s, &block, "columns", json!(columns));
    fn texts(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            match &item.kind {
                ItemKind::Glyphs(run) => out.push(run.text.clone()),
                ItemKind::Group(g) => texts(&g.items, out),
                _ => {}
            }
        }
    }
    let mut seen = Vec::new();
    texts(
        &page_layer(&s.query(), pages_of(&s, 903)[0], Layer::Tables)
            .list
            .items,
        &mut seen,
    );
    assert!(seen.iter().any(|t| t == "gebruikt"), "{seen:?}");
}

/// A row of the block's own is listed with the kind's rows, by the block's sorting among them, in the CSV
/// too, and stays when the model changes: the list is made anew from the model and the block.
#[test]
fn rows_of_your_own_are_listed_sorted_and_kept_when_the_model_changes() {
    let mut s = common::sample();
    let block = block_at(&s, 903);
    set(
        &mut s,
        &block,
        "added_rows",
        json!([{"cells": {"terminal": "1a", "label": "spare"}}]),
    );
    let id = ew_ids::Id::from_uuid(block.parse().expect("a UUID"));
    let terminal = |s: &Session| {
        let rows = s.query().get::<BlockRows>(id);
        let at = rows.column("terminal").expect("a terminal column");
        rows.rows
            .iter()
            .position(|r| r.id.to_string().starts_with("n:added"))
            .map(|i| (i, rows.rows.len(), rows.rows[i].cells[at].clone()))
    };
    let (i, n, cell) = terminal(&s).expect("the added row");
    assert_eq!(
        (i, cell),
        (n - 1, ew_reports::Cell::Ident("1a".to_owned())),
        "unsorted: after the kind's rows"
    );
    // Sorted by terminal, it stands among the model's rows ("1a" before "2").
    set(&mut s, &block, "sort", json!([{"key": "terminal"}]));
    let (i, n, _) = terminal(&s).expect("the added row");
    assert!(i < n - 1, "{i} of {n}");
    let csv = row_export(&s.query(), &RowExport::Report, Some("903"))
        .expect("903's rows")
        .csv;
    assert!(
        csv.lines().any(|l| l.contains(",1a,") && l.contains("spare")),
        "{csv}"
    );
    // A change of the model leaves it where it is.
    let page = common::first_page(&s);
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "page", "targets": [page.to_string()], "path": "title", "value": "Supply"}),
    );
    assert_eq!(terminal(&s).map(|(i, _, _)| i), Some(i));
}

/// The terminal diagram names each terminal's strip, so two strips' terminals of one designation read apart.
#[test]
fn two_strips_terminals_of_one_designation_read_apart_in_the_terminal_diagram() {
    let s = common::sample();
    let mut pe = Vec::new();
    for page in pages_of(&s, 903) {
        let t = table(&s, page);
        let col = |key: &str| {
            t.columns
                .iter()
                .position(|c| c.header == english("terminal_diagram", key))
                .unwrap_or_else(|| panic!("a {key} column"))
        };
        let (strip, terminal) = (col("strip"), col("terminal"));
        pe.extend(
            t.rows
                .iter()
                .filter(|r| r.cells.get(terminal).is_some_and(|c| c == "PE"))
                .map(|r| r.cells[strip].clone()),
        );
    }
    assert!(pe.len() > 1, "the sample has more than one terminal PE: {pe:?}");
    assert!(pe.iter().all(|s| !s.is_empty()), "{pe:?}");
    let strips: std::collections::BTreeSet<&String> = pe.iter().collect();
    assert_eq!(
        strips.len(),
        pe.len(),
        "every terminal PE names another strip: {pe:?}"
    );
}

/// The starter A4 frame with the grid made a frame of the sample's own (its library ID the project's, no key, as an
/// import makes one): its copy ID and its `lib/` JSON form.
fn own_frame(s: &Session) -> (String, Value) {
    let text = ew_api::output::SHIPPED_FORMS
        .iter()
        .find(|t| t.contains("\"ew.frame.qet-a4-landscape-grid\""))
        .expect("the starter frame with the grid");
    let ew_schema::LibDocument::Form(mut copy) = ew_schema::LibDocument::from_json(text).expect("a form")
    else {
        panic!("not a form");
    };
    let project = s.query().project().id.as_uuid();
    let item = ew_ids::Uuid::from_u128(0x7e01);
    copy.library_id = ew_ids::Id::from_uuid(project);
    copy.item_id = ew_ids::Id::from_uuid(item);
    copy.id = ew_ids::v5::lib_copy_id(project, item);
    copy.item.meta.key = None;
    let doc = ew_schema::LibDocument::Form(copy.clone());
    copy.sha256 = ew_schema::Sha256(ew_format::library_copy_hash(&doc).expect("a hash"));
    let id = copy.id.as_uuid().to_string();
    (
        id,
        serde_json::to_value(ew_schema::LibDocument::Form(copy)).expect("its JSON"),
    )
}

/// A new list starts on the set's own frame (doc 09 §3.8): without frame defaults the frame most drawn pages print
/// on, which a project of its own frames has, and the Form row names that frame by its paper and its pages, never by
/// an ID; frame defaults on the starter forms start it on the starter frame.
#[test]
fn a_new_list_starts_on_the_frame_most_pages_print_on() {
    let mut s = common::sample();
    assert_eq!(s.new_list_form(), None, "the sample is on the starter forms");
    let (own, json) = own_frame(&s);
    common::run_cmd(&mut s, "library.embed", json!({ "copies": [json] }));
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({ "member": "frames", "value": {} }),
    );
    let q = s.query();
    let pages: Vec<String> = q
        .pages()
        .iter()
        .filter(|(_, p)| p.kind != ew_schema::PageType::TitlePage)
        .map(|(id, _)| id.as_uuid().to_string())
        .collect();
    drop(q);
    let (most, rest) = pages.split_at(pages.len() / 2 + 1);
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "page", "targets": most, "path": "form", "value": own}),
    );
    assert_eq!(s.new_list_form().map(|u| u.to_string()), Some(own.clone()));
    // The Form row offers the project's forms by name: the own frame by its paper and the pages it is on.
    let choices = s.field_choices("page", "form", "");
    let named = choices
        .iter()
        .find(|c| c.value == json!(own))
        .expect("the own frame is offered");
    assert!(
        named.text.english().starts_with("Frame A4 landscape, on "),
        "{}",
        named.text.english()
    );
    assert!(
        !choices.iter().any(|c| c.text.english().contains(&own)),
        "no ID is a name"
    );
    let texts: std::collections::BTreeSet<String> = choices.iter().map(|c| c.text.english()).collect();
    assert_eq!(texts.len(), choices.len(), "every form reads apart");
    // Typed by its name, the row takes it.
    let parsed = s
        .parse_field_input("page", "form", &named.text.english())
        .expect("its name");
    assert_eq!(parsed.value, json!(own));
    assert!(!rest.is_empty());
    // Frame defaults on a starter frame: a new list starts on the starter frame.
    let starter = ew_api::shipped_frames(ew_api::output::GRID_FRAME).expect("the shipped frames");
    common::run_cmd(&mut s, "project.settings.set", json!(starter));
    assert_eq!(s.new_list_form(), None);
}

/// The journey's first change of the title block makes the starter forms the project's own (doc 09 §3.9): a copy made
/// from a starter stands for it, so a new list still starts on the frame without rulers, the project's copy of it,
/// which prints the changed block, not on the drawn pages' frame with rulers.
#[test]
fn after_the_first_change_of_the_title_block_a_new_list_starts_on_the_frame_without_rulers() {
    let mut s = common::sample();
    let facts = s.frame_facts("101").expect("page 101's frame");
    let block = facts.block.expect("the title block").to_string();
    let mut item = facts.block_item.clone().expect("its item");
    item["cells"][1]["label"] = json!("Drawing no.:");
    common::run_cmd(
        &mut s,
        "form.edit",
        json!({"copy": block, "form": item,
            "forks": facts.block_forks.iter().map(|u| u.to_string()).collect::<Vec<_>>()}),
    );
    let after = s.frame_facts("101").expect("page 101's frame");
    let list = s
        .new_list_form()
        .expect("the project's copy of the frame without rulers");
    let q = s.query();
    let form = q
        .forms()
        .get(ew_ids::Id::from_uuid(list))
        .expect("a form the project holds");
    assert_eq!(
        form.item.meta.key.as_ref().map(|k| k.as_str()),
        Some(ew_api::output::NOGRID_FRAME),
        "the frame without rulers"
    );
    assert_eq!(
        form.library_id.as_uuid(),
        q.project().id.as_uuid(),
        "the project's copy"
    );
    assert_eq!(
        form.item.title_block.map(|b| b.as_uuid()),
        after.block,
        "it prints the changed block"
    );
}

/// A set whose frame is the starter A3 frame prints its lists on it, as many rows to a page as its list area
/// holds, more than the A4 one.
#[test]
fn a_set_on_a3_prints_its_lists_on_a3() {
    let mut s = common::sample();
    let a3 = ew_api::shipped_frames(ew_api::output::A3_GRID_FRAME).expect("the shipped frames");
    common::run_cmd(&mut s, "project.settings.set", json!(a3));
    let q = s.query();
    let page = pages_of(&s, 907)[0];
    let frame = q.get::<PageFrameOf>(page).as_ref().clone().expect("a frame");
    assert_eq!(
        (frame.form.sheet.width.0, frame.form.sheet.height.0),
        (420_000_000, 297_000_000)
    );
    let a3_rows = frame
        .form
        .list_area(frame.title_block.as_deref(), false, false)
        .rows;
    assert!(a3_rows > ew_schema::HOUSE_ROWS_PER_PAGE, "{a3_rows}");
    // The first page is full: its head and each wire's two lines, short by less than a wire.
    let first = i64::try_from(table(&s, page).rows.len()).expect("rows");
    assert!(first <= a3_rows && a3_rows - first < 2, "{first} of {a3_rows}");
}

/// The wire list's first page says how to read the papers (doc 13 §3.1), from the project's settings: the reserve and
/// the door loop a length holds, the marking; then each wire on two lines, the From end above the To end. Its second
/// page says nothing of it. Which side of a strip is the field is said from where its wires go, not from the strip's
/// setting: a strip set to have its field on side 1 whose field wires land on side 2 is said as it is wired.
#[test]
fn the_wire_lists_first_page_says_how_to_read_it_from_the_settings() {
    let (mut project, mut records, lib) = common::sample_records();
    let ws = &mut project.settings.workshop;
    ws.reserve = Some(ew_units::Nm::from_mm(80));
    ws.door_loop = Some(ew_units::Nm::from_mm(250));
    ws.marking = ew_schema::Marking::WireNumber;
    // Every strip of the sample set to have its field on side 1; their wires stay where they are.
    for r in &mut records {
        if let ew_schema::Record::Device(d) = r
            && let Some(strip) = d.aspects.strip.as_mut()
        {
            strip.field_side = ew_schema::Side::Side1;
        }
    }
    let s = common::session_of(project, records, lib);
    let turned = "On -X1011, -X1031 and -X1041 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field.";
    let pages = pages_of(&s, 907);
    let first: Vec<String> = table(&s, pages[0])
        .rows
        .iter()
        .map(|r| r.cells.join("|"))
        .collect();
    assert_eq!(first[0], "How to read these documents", "{first:#?}");
    for words in [
        "50 mm at each end",
        "80 mm at each end and 250 mm across a door hinge",
        "The marker of a wire shows the wire number.",
        turned,
    ] {
        assert_eq!(
            first.iter().any(|l| l.contains(words)),
            words != "50 mm at each end",
            "{words}: {first:#?}"
        );
    }
    // The first wire: its From end, then its To end under it.
    let at = first.iter().position(|l| l.contains("|From|")).expect("a wire");
    assert!(first[at + 1].starts_with("|To|"), "{first:#?}");
    let second = table(&s, pages[1]);
    assert!(
        !second
            .rows
            .iter()
            .any(|r| r.cells[0] == "How to read these documents"),
        "the head is the first page's"
    );
}

/// How to read the papers, as `reading_notes` says it for the project of `s` in its source language; `markers`: on a
/// paper that prints markers.
fn reading(s: &Session, markers: bool) -> Vec<String> {
    let q = s.query();
    ew_reports::kinds::reading_notes(&q, markers, &ew_derive::short_names(&q))
        .iter()
        .map(|t| text_in(&ew_reports::words::in_languages(t), None).to_owned())
        .collect()
}

/// Whether a line of `notes` holds `words`.
fn says(notes: &[String], words: &str) -> bool {
    notes.iter().any(|l| l.contains(words))
}

/// Each line of how to read the papers stands only where it is true of the project (doc 13 §3.1): the sample's routed
/// lengths with the door loop (a way crosses the door's hinge), its typed one as typed, its site wire, its markers
/// written with / on the wire list but not in Contents, which prints none; the colour codes its wires print, each with
/// its words, the company's DBU by its declared shade; the sides of a terminal from where its strip's wires go, -X1021's
/// both in the cabinet (its side 2 feeds the door and the contactor), so that no sentence says side 2 is the field of
/// every strip; no line on where labels go, which the label files say.
#[test]
fn how_to_read_the_papers_says_what_holds_for_the_sample() {
    let s = common::sample();
    let notes = reading(&s, true);
    for words in [
        "Routed wires follow the ducts, plus 50 mm at each end and 300 mm across a door hinge.",
        "Manually entered lengths are used as entered.",
        "separated here by /",
        "is cut, laid and connected on site, also at the cabinet end. It is not in",
        "Work in this order",
        "Colours: ",
        "BU blue",
        "DBU dark blue",
        "GNYE green-yellow",
        "On -X1011, -X1031 and -X1041 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field.",
        "On -X1021 both sides are the cabinet's wiring.",
    ] {
        assert!(says(&notes, words), "{words}: {notes:#?}");
    }
    assert!(
        !says(&notes, "On a terminal"),
        "no sentence for every strip: {notes:#?}"
    );
    assert!(!says(&notes, "Labels:"), "{notes:#?}");
    let contents = reading(&s, false);
    assert!(!says(&contents, " / "), "{contents:#?}");
}

/// The sample's records with the strip tagged `tag` changed by `edit` (given the sample's node +FLD), and a session over
/// them.
fn sample_with_strip(
    tag: &str,
    edit: impl Fn(&mut ew_schema::Device, ew_ids::Id<ew_schema::StructureNode>),
) -> Session {
    let probe = common::sample();
    let q = probe.query();
    let strip = q
        .devices()
        .iter()
        .find(|(d, _)| ew_derive::short_tag(&q, *d) == tag)
        .map(|(d, _)| d)
        .expect("the strip");
    let field = q
        .structure_nodes()
        .iter()
        .find(|(_, n)| n.code.as_str() == "FLD")
        .map(|(id, _)| id)
        .expect("+FLD");
    drop(q);
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let ew_schema::Record::Device(d) = r
            && d.id == strip
        {
            edit(d, field);
        }
    }
    common::session_of(project, records, lib)
}

/// The connections that end on a side of the terminals of the strip tagged `tag` (`side`: that side, else either).
fn wires_on(s: &Session, tag: &str, side: Option<ew_schema::Side>) -> Vec<ew_ids::Id<ew_schema::Connection>> {
    let q = s.query();
    let strip = ew_ids::Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).unwrap());
    let devices = q.devices();
    q.connections()
        .iter()
        .filter(|(_, c)| {
            [&c.a, &c.b].iter().any(|e| {
                let ew_schema::Endpoint::Cp(f, idx) = e else {
                    return false;
                };
                let on_strip = (q.functions().get(*f))
                    .and_then(|f| f.device)
                    .and_then(|d| devices.get(d))
                    .and_then(|d| d.aspects.terminal.as_ref())
                    .is_some_and(|t| t.strip == strip);
                on_strip
                    && q.get::<ew_derive::FunctionCps>(*f)
                        .iter()
                        .any(|c| c.idx == *idx && side.as_ref().is_none_or(|s| c.side.as_ref() == Some(s)))
            })
        })
        .map(|(id, _)| id)
        .collect()
}

/// Deletes the connections on a side of the strip tagged `tag` (`side`: that side, else both).
fn unwire(s: &mut Session, tag: &str, side: Option<ew_schema::Side>) {
    let gone: Vec<String> = wires_on(s, tag, side)
        .into_iter()
        .map(|c| c.as_uuid().to_string())
        .collect();
    assert!(!gone.is_empty(), "{tag} has wires there");
    common::run_cmd(s, "connection.delete", json!({ "connections": gone }));
}

/// A side of a strip without a wire is said so (the field cable not drawn yet): -X1011 with its field cable deleted is
/// the cabinet's wiring on Side 1 and has no wire on Side 2, never "both sides the cabinet's wiring", and so it is when
/// set to have its field on Side 1, which its cabinet wires contradict: the wires decide.
#[test]
fn a_strip_side_without_a_wire_is_said_by_the_strip_s_setting() {
    let mut s = common::sample();
    unwire(&mut s, "-X1011", Some(ew_schema::Side::Side2));
    let notes = reading(&s, true);
    assert!(
        says(
            &notes,
            "On -X1011 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) has no wire."
        ),
        "{notes:#?}"
    );
    assert!(
        says(&notes, "On -X1021 both sides are the cabinet's wiring."),
        "{notes:#?}"
    );
    let mut s = sample_with_strip("-X1011", |d, _| {
        d.aspects.strip.as_mut().expect("a strip").field_side = ew_schema::Side::Side1;
    });
    unwire(&mut s, "-X1011", Some(ew_schema::Side::Side2));
    let notes = reading(&s, true);
    assert!(
        says(
            &notes,
            "On -X1011 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) has no wire."
        ),
        "{notes:#?}"
    );
    assert!(
        says(&notes, "On -X1021 both sides are the cabinet's wiring."),
        "{notes:#?}"
    );
}

/// A strip without any wire is said by its setting alone: -X1011 unwired and set to have its field on Side 2 is the
/// cabinet's wiring on Side 1.
#[test]
fn a_strip_without_a_wire_is_said_by_its_setting() {
    let mut s = sample_with_strip("-X1011", |d, _| {
        d.aspects.strip.as_mut().expect("a strip").field_side = ew_schema::Side::Side2;
    });
    unwire(&mut s, "-X1011", None);
    let notes = reading(&s, true);
    let words = "On -X1011, -X1031 and -X1041 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field.";
    assert!(says(&notes, words), "{words}: {notes:#?}");
}

/// A strip whose field lies on Side 1 of one terminal and on Side 2 of another says that its field side differs per
/// terminal and where the wire list says each wire's side: -X1011:N's field core moved to its Side 1.
#[test]
fn a_strip_whose_field_side_differs_per_terminal_says_so() {
    let probe = common::sample();
    let (core, f, side1) = {
        let q = probe.query();
        let strip = ew_ids::Id::from_uuid(probe.resolve_reference("tag:-X1011").unwrap());
        let n = (q.devices().iter())
            .find(|(_, d)| {
                (d.aspects.terminal.as_ref())
                    .is_some_and(|t| t.strip == strip && t.designation.as_str() == "N")
            })
            .map(|(id, _)| id)
            .expect("-X1011:N");
        let f = (q.functions().iter())
            .find(|(_, f)| f.device == Some(n))
            .map(|(id, _)| id)
            .expect("-X1011:N's function");
        let cps = q.get::<ew_derive::FunctionCps>(f);
        let at = |side: ew_schema::Side| {
            cps.iter()
                .find(|c| c.side == Some(side.clone()))
                .map(|c| c.idx)
                .unwrap()
        };
        let side2 = at(ew_schema::Side::Side2);
        let core = wires_on(&probe, "-X1011", Some(ew_schema::Side::Side2))
            .into_iter()
            .find(|c| {
                let c = q.connections().get(*c).unwrap();
                [&c.a, &c.b]
                    .iter()
                    .any(|e| **e == ew_schema::Endpoint::Cp(f, side2))
            })
            .expect("the field core at -X1011:N");
        (core, f, at(ew_schema::Side::Side1))
    };
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let ew_schema::Record::Connection(c) = r
            && c.id == core
        {
            for e in [&mut c.a, &mut c.b] {
                if matches!(e, ew_schema::Endpoint::Cp(g, _) if *g == f) {
                    *e = ew_schema::Endpoint::Cp(f, side1);
                }
            }
        }
    }
    let notes = reading(&common::session_of(project, records, lib), true);
    let words = "On -X1011 the field side differs per terminal. The CP column shows the clamp of each wire.";
    assert!(says(&notes, words), "{notes:#?}");
    // Once, beside the sides, what the wire list's clamps a and b are.
    let clamps = "In the terminal diagram, clamp a of a terminal is Side 1 and clamp b is Side 2. The wire list shows the clamp after the terminal, as in -X1:3/a.";
    assert!(says(&notes, clamps), "{notes:#?}");
}

/// A strip of a location the package does not build is named in no sentence of the sides: -X1021 moved to +FLD with
/// its terminals leaves the sample's other strips, which agree, said in one sentence for every terminal.
#[test]
fn a_strip_fitted_elsewhere_is_not_named() {
    let s = sample_with_strip("-X1021", |d, field| {
        d.structure.location = Some(ew_schema::Slot::Node(field));
    });
    let notes = reading(&s, true);
    assert!(!says(&notes, "-X1021"), "{notes:#?}");
    assert!(
        says(
            &notes,
            "On a terminal Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field."
        ),
        "{notes:#?}"
    );
}

/// A colour code without words (one a lenient import kept, outside IEC 60757 and the colour profile) stands once in
/// the key of the colours (doc 13 §3.1), where it printed as "XYZ XYZ".
#[test]
fn a_colour_without_words_stands_once_in_the_key() {
    let (project, mut records, lib) = common::sample_records();
    let foreign = ew_schema::ColourSpec::one(ew_schema::ColourCode::Foreign("XYZ".parse().unwrap()));
    for r in &mut records {
        if let ew_schema::Record::Connection(c) = r {
            c.overrides.colour = Some(foreign.clone());
        }
    }
    let notes = reading(&common::session_of(project, records, lib), true);
    let key = notes
        .iter()
        .find(|l| l.starts_with("Colours: "))
        .unwrap_or_else(|| panic!("{notes:#?}"));
    assert!(key.contains("XYZ") && !key.contains("XYZ XYZ"), "{key}");
    assert!(key.contains("BN brown"), "{key}");
}

/// A project without a layout has no routed length: no reserve, no door loop and no ≈; its wires without a length
/// print —, which it says.
#[test]
fn how_to_read_the_papers_of_a_project_without_a_layout() {
    let (project, mut records, lib) = common::sample_records();
    records.retain(|r| {
        r.kind()
            .is_none_or(|k| ew_schema::Kind::file_rule(k) != ew_schema::FileRule::LayoutFile)
            && !matches!(r, ew_schema::Record::PageItem(i) if format!("{:?}", i.kind).starts_with("SurfaceView"))
            && !matches!(r, ew_schema::Record::ReportBlock(b) if b.layout_page.is_some())
    });
    let notes = reading(&common::session_of(project, records, lib), true);
    for gone in ["routed,", "door hinge", "≈"] {
        assert!(!says(&notes, gone), "{gone}: {notes:#?}");
    }
    assert!(says(&notes, "If the length is —"), "{notes:#?}");
}

/// Where no way crosses a door's hinge (the wires into the door typed), the routed length holds no door loop; where no
/// wire is made on site (those of the sample deleted), no line says what is made there; a project whose markers name
/// the end they sit on says so.
#[test]
fn how_to_read_the_papers_follows_the_door_the_site_and_the_marking() {
    let (mut project, records, lib) = common::sample_records();
    project.settings.workshop.marking = ew_schema::Marking::BothEnds;
    let mut sample = common::session_of(project.clone(), records.clone(), lib.clone());
    let notes = reading(&sample, true);
    assert!(
        says(&notes, "wire shows the end it is on, then the far end"),
        "{notes:#?}"
    );
    let wires = sample.query().get::<ew_derive::WireRecordSet>(());
    let door: Vec<ew_ids::Id<ew_schema::Connection>> = wires
        .iter()
        .filter(|r| {
            matches!(
                r.length,
                ew_derive::WireLength::Routed { door: true, .. }
                    | ew_derive::WireLength::Stale { door: true, .. }
            )
        })
        .map(|r| r.wire.id)
        .collect();
    let site: Vec<ew_ids::Id<ew_schema::Connection>> = wires
        .iter()
        .filter(|r| r.flags.field)
        .flat_map(|r| r.wire.constituents.clone())
        .collect();
    assert!(!door.is_empty() && !site.is_empty(), "the sample has both");
    let mut typed = records;
    for r in &mut typed {
        if let ew_schema::Record::Connection(c) = r
            && door.contains(&c.id)
        {
            c.overrides.length = Some(ew_units::Nm::from_mm(900));
        }
    }
    let no_door = reading(&common::session_of(project, typed, lib), true);
    assert!(!says(&no_door, "door hinge"), "{no_door:#?}");
    assert!(says(&no_door, "50 mm at each end"), "{no_door:#?}");
    let targets: Vec<serde_json::Value> = site
        .into_iter()
        .chain(
            sample
                .query()
                .get::<ew_derive::TubeRows>(())
                .iter()
                .filter(|t| t.site)
                .flat_map(|t| t.constituents.iter().copied()),
        )
        .map(|c| json!({"kind": "connection", "id": c.to_string()}))
        .collect();
    common::run_cmd(&mut sample, "edit.delete", json!({"targets": targets}));
    let no_site = reading(&sample, true);
    assert!(
        !sample
            .query()
            .get::<ew_derive::WireRecordSet>(())
            .iter()
            .any(|r| r.flags.field),
        "no wire is made on site"
    );
    assert!(!says(&no_site, "on site"), "{no_site:#?}");
}

/// The site note of "How to read these documents" names wires and/or tubes only when the project has single site wires
/// and/or site tubes (not cable cores alone), in both English and Dutch (doc 13 §3.1, §9.3).
#[test]
fn how_to_read_the_papers_site_line_tracks_wires_and_tubes() {
    let delete_site_tubes = |s: &mut Session| {
        let targets: Vec<serde_json::Value> = s
            .query()
            .get::<ew_derive::TubeRows>(())
            .iter()
            .filter(|t| t.from.location != t.to.location)
            .flat_map(|t| t.constituents.iter().copied())
            .map(|c| json!({"kind": "connection", "id": c.to_string()}))
            .collect();
        assert!(!targets.is_empty(), "the sample has tubes to +FLD");
        common::run_cmd(s, "edit.delete", json!({"targets": targets}));
    };
    let nl_tag: ew_mltext::LangTag = "nl-NL".parse().expect("a tag");
    let notes_nl = |s: &Session| -> Vec<String> {
        let q = s.query();
        ew_reports::kinds::reading_notes(&q, true, &ew_derive::short_names(&q))
            .iter()
            .map(|t| text_in(&ew_reports::words::in_languages(t), Some(&nl_tag)).to_owned())
            .collect()
    };

    // 1. Sample (4 site tubes; the cores of its cables to the field alone do not trigger "wire"): tubes only.
    let sample = common::sample();
    let en = reading(&sample, true);
    let nl = notes_nl(&sample);
    assert!(
        says(
            &en,
            "A tube with an end outside the cabinet, at an external point (ext.) or in another location, is cut, laid and connected on site, also at the cabinet end. It is not in the cut list."
        ),
        "{en:#?}"
    );
    assert!(!says(&en, "A wire "), "{en:#?}");
    assert!(
        says(
            &nl,
            "Een slang met een eind buiten de kast, op een extern punt (ext.) of in een andere locatie, wordt ter plaatse geknipt, gelegd en aangesloten, ook in de kast. Dit staat niet in de afkortlijst."
        ),
        "{nl:#?}"
    );

    // 2. Sample + single field wires (102.8, 102.9): both.
    let both = common::sample_with_field_wires(true);
    let en = reading(&both, true);
    let nl = notes_nl(&both);
    assert!(
        says(
            &en,
            "A wire or a tube with an end outside the cabinet, at an external point (ext.) or in another location, is cut, laid and connected on site, also at the cabinet end. It is not in the cut list."
        ),
        "{en:#?}"
    );
    assert!(
        says(
            &nl,
            "Een draad of een slang met een eind buiten de kast, op een extern punt (ext.) of in een andere locatie, wordt ter plaatse geknipt, gelegd en aangesloten, ook in de kast. Dit staat niet in de afkortlijst."
        ),
        "{nl:#?}"
    );

    // 3. Single field wires, site tubes deleted: wires only.
    let mut wires_only = common::sample_with_field_wires(true);
    delete_site_tubes(&mut wires_only);
    let en = reading(&wires_only, true);
    let nl = notes_nl(&wires_only);
    assert!(
        says(
            &en,
            "A wire with an end outside the cabinet, at an external point (ext.) or in another location, is cut, laid and connected on site, also at the cabinet end. It is not in the cut list."
        ),
        "{en:#?}"
    );
    assert!(
        says(
            &nl,
            "Een draad met een eind buiten de kast, op een extern punt (ext.) of in een andere locatie, wordt ter plaatse geknipt, gelegd en aangesloten, ook in de kast. Dit staat niet in de afkortlijst."
        ),
        "{nl:#?}"
    );

    // 4. Sample with its site tubes deleted (cable cores still present): no site line.
    let mut neither = common::sample();
    delete_site_tubes(&mut neither);
    assert!(!says(&reading(&neither, true), "on site"));
    assert!(!says(&notes_nl(&neither), "ter plaatse"));
}

/// The sample with V1.0 released, its notes naming every other page, and two devices changed in the open V2.0 since: the
/// revision overview then prints changed pages that its pagination could not count.
fn revised() -> Session {
    use ew_schema::Record;
    let notes: Vec<Value> = (common::sample().query().get::<PageOrder>(()).entries.iter())
        .step_by(2)
        .map(|e| json!({"page": ew_api::output::page_uuid(e.page)}))
        .collect();
    let session = |digests: Value| {
        let (project, mut records, lib) = common::sample_records();
        for r in &mut records {
            if let Record::Revision(rev) = r {
                let mut v = serde_json::to_value(&*rev).expect("a revision");
                v["state"] = json!("released");
                v["page_notes"] = json!(notes);
                v["release"] = json!({"page_digests": digests, "page_digest_recipe": ew_api::output::PAGE_DIGEST_RECIPE});
                *rev = serde_json::from_value(v).expect("the released V1.0");
            }
        }
        let open = json!({"id": ew_ids::Uuid::from_u128(0xB000), "label": "V2.0", "state": "open"});
        records.push(Record::Revision(serde_json::from_value(open).expect("V2.0")));
        common::session_of(project, records, lib)
    };
    let digests =
        ew_api::output::page_digests(&session(json!({})).query(), ew_api::output::Parallelism::Serial);
    let mut s = session(serde_json::to_value(digests).expect("the digests"));
    for tag in ["-104B1", "-102F1"] {
        let device = (s.query().devices().iter())
            .find(|(id, _)| ew_derive::short_tag(&s.query(), *id) == tag)
            .map(|(id, _)| id.to_string())
            .expect("the device");
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [device], "path": "function_text", "value": {"en": "Changed"}}),
        );
    }
    s
}

/// Every generated list page of the sample prints every cell whole without an ellipsis or overflowing the page's list
/// area (doc 09 §3.8), and a list prints all its texts at one size on all its pages (doc 09 §7 item 5): as it stands,
/// and once revised, since the unrevised sample's overview has no changed pages to print.
#[test]
fn every_sample_list_page_fits_and_wraps_without_ellipsis() {
    for s in [common::sample(), revised()] {
        fits_and_wraps(&s);
    }
}

/// The cut list with its From and To stands on one line per piece at the list's one size, in English and in Dutch.
#[test]
fn the_cut_list_prints_each_piece_on_one_line_in_both_languages() {
    let mut s = common::sample();
    for dutch in [false, true] {
        if dutch {
            common::run_cmd(
                &mut s,
                "project.settings.set",
                json!({"member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy",
                    "translations": ["en-GB"]}}),
            );
        }
        for page in pages_of(&s, 913) {
            let table = table(&s, page);
            assert!(
                table
                    .columns
                    .iter()
                    .any(|c| c.header == if dutch { "Van" } else { "From" })
            );
            let broken: Vec<_> = table.rows.iter().filter(|r| r.kind.is_continuation()).collect();
            assert!(broken.is_empty(), "{broken:?}");
        }
    }
}

fn fits_and_wraps(s: &Session) {
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let mut glyphs = Vec::new();
    let mut sizes: BTreeMap<_, BTreeMap<i64, String>> = BTreeMap::new();
    fn collect_glyphs(items: &[Item], out: &mut Vec<(i64, String)>) {
        for item in items {
            match &item.kind {
                ItemKind::Glyphs(run) => out.push((run.size.0, run.text.clone())),
                ItemKind::Group(g) => collect_glyphs(&g.items, out),
                _ => {}
            }
        }
    }
    for entry in &order.entries {
        let PageRef::Generated { block, .. } = entry.page else {
            continue;
        };
        let layer = page_layer(&q, entry.page, Layer::Tables);
        let bad: Vec<_> = layer
            .findings
            .iter()
            .filter(|f| {
                matches!(
                    f,
                    ew_scene::page::PageFinding::Table(
                        ew_scene::table::TableFinding::Overflow { .. }
                            | ew_scene::table::TableFinding::TooManyRows { .. }
                    )
                )
            })
            .collect();
        assert!(bad.is_empty(), "folio {} findings: {bad:#?}", entry.folio);
        glyphs.clear();
        collect_glyphs(&layer.list.items, &mut glyphs);
        let cut: Vec<_> = glyphs.iter().filter(|(_, g)| g.ends_with('…')).collect();
        assert!(cut.is_empty(), "folio {} truncated glyphs: {cut:#?}", entry.folio);
        // The wire colours and sizes print in the cover's arrangement, no list's table.
        if q.get::<PageTableOf>(entry.page).is_some() {
            sizes.entry(block).or_default().extend(glyphs.drain(..));
        }
    }
    for (block, sizes) in sizes {
        assert_eq!(
            sizes.len(),
            1,
            "{:?}: {sizes:?}",
            q.report_blocks().get(block).map(|b| b.source.clone())
        );
    }
}

/// A parts list row whose description and device list are too long for one line wraps onto continuation lines without
/// truncation, draws no horizontal separator between lines of one row, preserves links on wrapped cells, and carries the
/// right row count onto further pages.
#[test]
fn long_parts_list_cells_wrap_across_lines_with_links_intact() {
    use ew_schema::{LibDocument, Record, Sha256};
    let (project, mut records, mut lib) = common::sample_records();
    let probe = common::session_of(project.clone(), records.clone(), lib.clone());
    let long_desc = "Contactor with three main contacts, auxiliary normally open and normally closed contacts, \
                     integrated coil suppression and front-mounted auxiliary block for control circuits";
    let target_part_id = {
        let q = probe.query();
        q.parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-CON-1")
            .expect("EW-GEN-CON-1")
            .0
    };
    for doc in &mut lib {
        if let LibDocument::Part(c) = doc
            && c.id == target_part_id
        {
            c.item.description = ew_mltext::MlText::from_langs([("en-GB".parse().unwrap(), long_desc)]);
            c.sha256 = Sha256(ew_format::library_copy_hash(&LibDocument::Part(c.clone())).unwrap());
        }
    }
    // Give 24 devices on page 101 the same part so its Devices cell is also long and linked across many tags.
    let template_dev = records
        .iter()
        .find_map(|r| match r {
            Record::Device(d) if d.parts.iter().any(|u| u.part.copy == target_part_id) => Some(d.clone()),
            _ => None,
        })
        .expect("-102Q1");
    let template_fn = records
        .iter()
        .find_map(|r| match r {
            Record::Function(f) if f.device == Some(template_dev.id) => Some(f.clone()),
            _ => None,
        })
        .expect("-102Q1 function");
    let template_rep = records
        .iter()
        .find_map(|r| match r {
            Record::Representation(rep) if rep.functions.contains(&template_fn.id) => Some(rep.clone()),
            _ => None,
        })
        .expect("-102Q1 rep");
    for k in 0..24u128 {
        let n = 10 + k * 2;
        let dev_id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x9000_0000 + k));
        let mut dev = template_dev.clone();
        dev.id = dev_id;
        dev.tag.frozen =
            Some(serde_json::from_value(json!({"text": format!("901Q{n}")})).expect("frozen tag"));
        records.push(Record::Device(dev));
        let fn_id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x9000_1000 + k));
        let mut func = template_fn.clone();
        func.id = fn_id;
        func.device = Some(dev_id);
        records.push(Record::Function(func));
        let mut rep = template_rep.clone();
        rep.id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x9000_2000 + k));
        rep.functions = vec![fn_id];
        rep.pos = ew_units::Pt2::new(
            ew_units::Nm::from_mm(40 + k as i64 * 5),
            ew_units::Nm::from_mm(40),
        );
        records.push(Record::Representation(rep));
    }
    let s = common::session_of(project, records, lib);
    let pages = pages_of(&s, 901);
    let q = s.query();
    let mut has_continuation = false;
    let mut cont_has_links = false;
    let mut all_cells = Vec::new();
    for p in &pages {
        let layer = page_layer(&q, *p, Layer::Tables);
        assert!(
            !layer.findings.iter().any(|f| matches!(
                f,
                ew_scene::page::PageFinding::Table(
                    ew_scene::table::TableFinding::Overflow { .. }
                        | ew_scene::table::TableFinding::TooManyRows { .. }
                )
            )),
            "{p:?}: {:?}",
            layer.findings
        );
        let t = table(&s, *p);
        let cont_count = t
            .rows
            .iter()
            .filter(|r| matches!(r.kind, ew_scene::table::TableRowKind::Continuation))
            .count();
        if cont_count > 0 {
            has_continuation = true;
            // Expect fewer horizontal rules than rows + 1 (continuations omit horizontal dividers between wrapped lines).
            let h_lines = layer
                .list
                .items
                .iter()
                .filter(|i| matches!(&i.kind, ItemKind::Path(path) if path.stroke.is_some() && path.path.bounds().is_some_and(|b| b.min().y == b.max().y)))
                .count();
            assert!(h_lines < t.rows.len(), "h_lines={h_lines}, rows={}", t.rows.len());
        }
        for row in &t.rows {
            if matches!(row.kind, ew_scene::table::TableRowKind::Continuation) && !row.links.is_empty() {
                cont_has_links = true;
                assert!(
                    row.links.iter().all(|l| !l.target),
                    "continuation lines must not emit duplicate Target anchors: {:?}",
                    row.links
                );
            }
            all_cells.push(row.cells.join(" "));
        }
    }
    assert!(has_continuation, "long cells produce Continuation visual rows");
    assert!(
        cont_has_links,
        "wrapped tag/page links survive on continuation lines"
    );
    let joined = all_cells.join(" ");
    assert!(joined.contains("integrated coil suppression"), "{joined}");
    assert!(joined.contains("-901Q56"), "{joined}");
}

/// Whether `page` drew fewer rows than its table holds: a row past its list area, on no page.
fn loses_rows(s: &Session, page: PageRef) -> bool {
    page_layer(&s.query(), page, Layer::Tables)
        .findings
        .iter()
        .any(|f| {
            matches!(
                f,
                ew_scene::page::PageFinding::Table(ew_scene::table::TableFinding::TooManyRows { .. })
            )
        })
}

/// The data rows (each a row's first line) of `pages`' tables.
fn data_rows(s: &Session, pages: &[PageRef]) -> usize {
    pages
        .iter()
        .map(|p| {
            table(s, *p)
                .rows
                .iter()
                .filter(|r| r.kind == ew_scene::table::TableRowKind::Data)
                .count()
        })
        .sum()
}

/// A page title too long for one line of the contents wraps there, and the pagination of the contents counts its
/// lines: every page of the order is listed on a contents page, none past a page's list area.
#[test]
fn a_long_page_title_leaves_no_page_off_the_contents() {
    use ew_schema::Record;
    let (project, mut records, lib) = common::sample_records();
    let long = "Motor starter for the extraction fan of the smoke cabinet with its thermal overload, its isolator \
                and the field cable to the motor";
    for r in &mut records {
        if let Record::Page(p) = r
            && p.folio.number == 103
        {
            p.title =
                ew_mltext::MlText::from_langs([("en-GB".parse().unwrap(), format!("{long} {long} {long}"))]);
        }
    }
    let s = common::session_of(project, records, lib);
    let toc = pages_of(&s, 2);
    for p in &toc {
        assert!(!loses_rows(&s, *p), "{p:?} has rows past its list area");
    }
    assert_eq!(
        data_rows(&s, &toc),
        s.query().get::<PageOrder>(()).len(),
        "one contents row per page"
    );
}

/// A revision whose changed pages fill more than its Pages cell holds loses no row of the revision overview: the
/// cell the pagination cannot measure (it reads the page order) never takes a line the pagination did not count.
#[test]
fn a_long_list_of_changed_pages_leaves_no_revision_off_the_overview() {
    use ew_schema::Record;
    let (project, mut records, lib) = common::sample_records();
    // Every other page of the order, list pages too (the cell prints them as the page is drawn), so that no three
    // stand in a row and the cell lists each.
    let notes: Vec<Value> = common::sample()
        .query()
        .get::<PageOrder>(())
        .entries
        .iter()
        .step_by(2)
        .map(|e| json!({"page": ew_api::output::page_uuid(e.page)}))
        .collect();
    // Long labels take room the Pages cells would otherwise take from the overview's empty columns.
    for k in 0..24u128 {
        let rev: ew_schema::Revision = serde_json::from_value(json!({
            "id": ew_ids::Uuid::from_u128(0xA000 + k),
            "label": format!("V0.{k}-{}", "x".repeat(40)),
            "state": "released",
            "page_notes": notes,
        }))
        .expect("a revision");
        records.push(Record::Revision(rev));
    }
    let s = common::session_of(project, records, lib);
    let pages = pages_of(&s, 911);
    for p in &pages {
        assert!(!loses_rows(&s, *p), "{p:?} has rows past its list area");
    }
    let id = ew_ids::Id::from_uuid(block_at(&s, 911).parse().expect("a UUID"));
    assert_eq!(
        data_rows(&s, &pages),
        s.query().get::<BlockRows>(id).data_rows(),
        "one row per revision"
    );
}

/// A block that runs onto the next page repeats its heading at the top of it, said as continued: the rows there are
/// read against what it names (the positions of the assembly list are measured from the corner its heading names).
#[test]
fn a_block_that_runs_onto_the_next_page_repeats_its_heading() {
    let mut s = common::sample();
    let block = block_at(&s, 912);
    // Rows of the block's own stand after the last block's rows, so that its block runs onto a page of its own.
    let own: Vec<Value> = (0..30)
        .map(|k| json!({"cells": {"item": format!("Spare {k}")}}))
        .collect();
    set(&mut s, &block, "added_rows", Value::Array(own));
    let id = ew_ids::Id::from_uuid(block.parse().expect("a UUID"));
    let rows = s.query().get::<BlockRows>(id);
    let last = rows
        .rows
        .iter()
        .rposition(|r| r.kind == ew_reports::RowKind::Heading)
        .expect("a heading");
    let heading = table_heading_text(&s, &rows.rows[last]);
    let pages = pages_of(&s, 912);
    let printed: Vec<(PageRef, ew_scene::table::TableRow)> = pages
        .iter()
        .flat_map(|p| table(&s, *p).rows.into_iter().map(move |r| (*p, r)))
        .filter(|(_, r)| r.kind == ew_scene::table::TableRowKind::Heading)
        .filter(|(_, r)| r.cells.first().is_some_and(|c| c.starts_with(&heading)))
        .collect();
    assert!(
        printed.len() >= 2 && !printed[0].1.cells[0].contains("continued"),
        "{heading:?} once, then continued: {printed:#?}"
    );
    for pair in printed.windows(2) {
        let (page, continued) = &pair[1];
        assert_ne!(*page, pair[0].0, "on the next page");
        assert_eq!(table(&s, *page).rows.first(), Some(continued), "at the top of it");
        assert!(continued.cells[0].contains("continued"), "{continued:?}");
    }
}

/// The text a heading row prints: its first cell, as the sample's English list page prints it.
fn table_heading_text(s: &Session, row: &ew_reports::Row) -> String {
    let opts = ew_reports::render::RenderOptions {
        lang: ew_derive::print_language(&s.query()),
        ..Default::default()
    };
    ew_reports::render::render(&s.query(), &row.cells[0], &opts)
}

/// A list is measured once for a state of what it reads, and its pagination and every page of it read that measure
/// (`list_measure`): each of the sample's lists is measured once however many of its pages are drawn, and a free text
/// placed on a schematic page, which no list reads, measures none again.
#[test]
fn each_list_is_measured_once_for_all_its_pages() {
    let mut s = common::sample();
    let draw_every_page = |s: &Session| {
        let q = s.query();
        let mut lists = std::collections::BTreeSet::new();
        // The wire colour and size table draws its profiles' own tables, which no list measure counts.
        let profile = ew_schema::ReportSource::Kind(ew_schema::ReportKind::ProfileTables);
        for e in &q.get::<PageOrder>(()).entries {
            let _ = q.get::<PageTableOf>(e.page);
            if let PageRef::Generated { block, .. } = e.page
                && q.report_blocks().get(block).is_some_and(|b| b.source != profile)
            {
                lists.insert(block);
            }
        }
        lists.len() as u64
    };
    let measured = |s: &Session| {
        s.memo()
            .expect("a memoising session")
            .total_stats()
            .family("list_measure")
            .re_executions
    };
    let lists = draw_every_page(&s);
    assert!(lists > 1, "the sample has lists");
    assert_eq!(measured(&s), lists, "each list measured once for all its pages");
    draw_every_page(&s);
    assert_eq!(measured(&s), lists, "drawn again: measured again none");
    let page = s
        .query()
        .pages()
        .iter()
        .find(|(_, p)| p.folio.number == 101)
        .map(|(id, _)| id)
        .expect("page 101");
    let at = [
        ew_units::Grid::QET_10PX.at(20).expect("on the grid").0,
        ew_units::Grid::QET_10PX.at(12).expect("on the grid").0,
    ];
    common::run_cmd(
        &mut s,
        "item.place",
        json!({"page": page.to_string(), "kind": {"free_text": {"text": "40x60", "at": at}}}),
    );
    draw_every_page(&s);
    assert_eq!(
        measured(&s),
        lists,
        "a free text on a schematic page measures no list again"
    );
}

/// The location that a list page leaves out of its names stands in its title block, though its section has none.
#[test]
fn a_list_page_prints_the_location_it_leaves_out() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let lists: Vec<PageRef> = (order.entries.iter().map(|e| e.page))
        .filter(|p| matches!(p, PageRef::Generated { .. }))
        .collect();
    assert!(!lists.is_empty());
    for page in lists {
        let block = q.get::<ew_derive::TitleBlockValues>(page);
        let place = block.get("page.location").cloned();
        assert_eq!(
            place,
            Some(ew_derive::TbValue::Text("+CAB".to_owned())),
            "{page:?}"
        );
    }
}
