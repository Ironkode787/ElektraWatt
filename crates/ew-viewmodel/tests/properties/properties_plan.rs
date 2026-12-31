// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Properties faces (doc 16 §6.1): every row of a sheet has one place in its face, no plan line names a field the
//! program does not have, a row no line names stands under More, a part of one's own shows its technical values, the
//! project's face, a closed topic's summary, what a person toggled is remembered, the filter, no page on show, and
//! several things picked.

use ew_viewmodel::shell::pages::dialogs::PagesDialog;
use std::collections::BTreeSet;

use crate::common;

use common::{Tmp, done, topic_keys};
use ew_viewmodel::properties::plan::{At, FACES, Tier, generic_key, under};
use ew_viewmodel::properties::{
    Block, face_of, is_header, lay_out, lay_out_open, row_label, rows_on_show, value_text,
};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The mark of the cable -101W1 on folio 101, a page item.
const MARK_101W1: &str = "019b76da-a86a-7000-8000-00000000006a";

/// The bus symbol of the PLC station -104A1 on folio 105.
const BUS_SYMBOL_105: &str = "019b76da-a93d-7000-8000-00000000013d";

/// The topic `id`'s line of the sheet on show, open or closed.
fn topic_line(s: &ShellModel, id: &str) -> Option<ew_viewmodel::properties::TopicLine> {
    let sheet = s.property_grid().sheet()?;
    lay_out(sheet, face_of(sheet), &s.properties_toggled(), false, "")
        .into_iter()
        .find_map(|b| match b {
            Block::Topic(t) if t.id == id => Some(t),
            _ => None,
        })
}

/// Every row of every kind of sheet stands in its face exactly once (every topic open, Advanced on): a symbol with a
/// starter part, a device with a part of one's own, a terminal, a cable, a bus symbol of two ports, an interruption
/// point, a wire, a tube, every page item (a cable's mark, which is laid out as its cable, a free text, a panel page's
/// view), a page, a panel page, a generated page, a section, the project, a rail, a duct, a placement, a channel, a
/// junction, two devices, a device with a wire and a report block picked; no row of them prints a stored value as its
/// JSON. And no line of a face names a field the program does not have: a stored path is one of its kind's field
/// catalogue, or a row the sheets above show.
#[test]
fn every_row_has_one_place_and_every_line_names_a_real_field() {
    let tmp = Tmp::new("plan-places");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    // A part of one's own, on -101F1.
    common::own_of(&mut s, "EW-GEN-MCB-4", "MY-MCB-1");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    common::give_part(&mut s, "MY-MCB-1");
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut raw: BTreeSet<String> = BTreeSet::new();
    let mut check = |s: &ShellModel, what: &str| {
        let sheet = s
            .property_grid()
            .sheet()
            .unwrap_or_else(|| panic!("{what}: a sheet"));
        // A stored value reads in words, never as its JSON.
        raw.extend(
            sheet
                .sections
                .iter()
                .flat_map(|x| &x.rows)
                .map(|r| (r, value_text(r)))
                .filter(|(_, t)| t.starts_with(['{', '[', '"']))
                .map(|(r, t)| format!("{what}: {} = {t}", r.key)),
        );
        let blocks = lay_out_open(sheet, true);
        let mut laid: Vec<&str> = rows_on_show(&blocks).iter().map(|v| v.row.key.as_str()).collect();
        // A group whose heading repeats its topic's title is not drawn; its members are.
        let titles: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Topic(t) => Some(t.title.to_lowercase()),
                _ => None,
            })
            .collect();
        let rows = || {
            sheet
                .sections
                .iter()
                .flat_map(|x| x.rows.iter().map(move |r| (x, r)))
        };
        let mut all: Vec<&str> = rows()
            .filter(|(x, r)| !(is_header(x, r) && titles.contains(&row_label(x, r).to_lowercase())))
            .map(|(_, r)| r.key.as_str())
            .collect();
        laid.sort_unstable();
        all.sort_unstable();
        assert_eq!(laid, all, "{what}: each row laid out once");
        seen.extend(rows().map(|(_, r)| generic_key(&r.key)));
    };
    let select = |s: &mut ShellModel, refs: &[&str]| done(s, "select.set", json!({ "refs": refs }));
    let rep = |s: &ShellModel, key: &str| {
        s.canvas()
            .unwrap()
            .page()
            .tables
            .reps
            .iter()
            .find(|r| r.symbol_key.contains(key))
            .map(|r| r.id.to_string())
            .unwrap_or_else(|| panic!("a symbol {key}"))
    };
    for (folio, symbol) in [
        ("101", "switch-3p"),
        ("101", "ip-target"),
        ("105", "bus"),
        ("104", "blackbox"),
    ] {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        let id = rep(&s, symbol);
        done(&mut s, "select.set", json!({ "ids": [id] }));
        check(&s, symbol);
    }
    done(&mut s, "page.goto", json!({"folio": "101"}));
    for refs in [
        &["tag:-101F1"][..],
        &["tag:-X1021:1"],
        &["tag:-X1021"],
        &["tag:-103W1"],
        &["wire:-X1011:L1/a -> -101Q1:1"],
        &["tag:-101F1", "tag:-102F1"],
        &["tag:-101F1", "wire:-X1011:L1/a -> -101Q1:1"],
    ] {
        select(&mut s, refs);
        check(&s, &refs.join(", "));
    }
    // Every page item of the sample, each on its page: a cable's mark stands for its cable, so it is laid out as that
    // device with what it is in its fact line, alone and beside a bus symbol; a free text and a panel page's view stand
    // for themselves.
    for (folio, items, mark) in [
        ("101", &[MARK_101W1][..], true),
        ("103", &["019b76da-a8f5-7000-8000-0000000000f5"], true),
        ("105", &["019b76da-a975-7000-8000-000000000175"], true),
        (
            "105",
            &["019b76da-a975-7000-8000-000000000175", BUS_SYMBOL_105],
            false,
        ),
        ("201", &["019b76da-a984-7000-8000-000000000184"], true),
        ("102", &["019b76da-a9fb-7000-8000-0000000001fb"], false),
        ("902", &["019b76da-a991-7000-8000-000000000191"], false),
    ] {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        done(&mut s, "select.set", json!({ "ids": items }));
        check(&s, &items.join(", "));
        let sheet = s.property_grid().sheet().expect("a sheet");
        let stands_for_a_device = sheet.sections.iter().all(|x| x.kind == "device");
        assert_eq!(
            face_of(sheet).id == "device",
            stands_for_a_device,
            "{items:?}: the device face exactly where its rows are a device's"
        );
        if mark {
            let facts = ew_viewmodel::properties::fact_line(sheet, face_of(sheet));
            assert!(
                facts.iter().any(|f| f.text.starts_with("Cable mark")),
                "{items:?}: what it is in its fact line: {facts:?}"
            );
        }
    }
    done(&mut s, "page.goto", json!({"folio": "101"}));
    for id in [
        "257e10d9-1804-56bd-8fef-c7e27c426295",
        "019b76da-a993-7000-8000-000000000193",
        "019b76da-a995-7000-8000-000000000195",
        "019b76da-a998-7000-8000-000000000198",
        "019b76da-a990-7000-8000-000000000190",
        // A channel, and a junction of the generic face.
        "7ee10969-dc73-5e5d-8590-fb7b74e91479",
        "019b76da-a84c-7000-8000-00000000004c",
    ] {
        done(&mut s, "select.set", json!({ "ids": [id] }));
        check(&s, id);
    }
    done(&mut s, "page.goto", json!({"folio": "201"}));
    select(&mut s, &["wire:-201K1-Q1:4 -> -201X4:1"]);
    check(&s, "a tube");
    for folio in ["101", "902", "907"] {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        done(&mut s, "select.set", json!({"ids": []}));
        check(&s, folio);
    }
    // The report block itself, picked as its list picks it.
    let block = (s.property_grid().sheet().expect("907").sections.iter())
        .find(|x| x.kind == "report_block")
        .map(|x| x.targets[0].to_string())
        .expect("907's block");
    done(&mut s, "select.set", json!({ "ids": [block] }));
    check(&s, "a report block");
    done(&mut s, "props.project", json!({}));
    check(&s, "the project");
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "frame.edit", json!({}));
    check(&s, "the frame");
    done(&mut s, "frame.choose", json!({"rulers": true}));
    check(&s, "the frame's rulers");
    let first = s.frame_facts().expect("the frame").cells[0].index;
    done(&mut s, "frame.choose", json!({ "cells": [first] }));
    check(&s, "a cell of the frame");
    assert!(
        raw.is_empty(),
        "rows that print their JSON:\n{}",
        Vec::from_iter(raw).join("\n")
    );
    // A row the program makes (`derived.`) is in no catalogue: it is a row a sheet above shows, or one the program
    // explains by its own text (a fluid source's Medium, a bus line's Cable), as it explains every row it shows
    // (`props_explain`); a list's items by their item's text.
    let mut unnamed: BTreeSet<String> = BTreeSet::new();
    let explained = |kind: &str, path: &str| {
        [path.to_owned(), format!("{path}[0]")].iter().any(|p| {
            ew_viewmodel::strings::field_help_key(kind, p).is_some_and(|k| !k.starts_with("field-help-word-"))
        })
    };
    for face in FACES {
        for line in face.lines {
            let (At::Row(key) | At::Only(key)) = line.at else {
                continue;
            };
            // A line over a whole section (`potential_def`) names its kind.
            let Some((kind, path)) = key.split_once('/') else {
                continue;
            };
            let shown = seen.iter().any(|k| under(k, key));
            if path.starts_with("derived.") {
                assert!(
                    shown || explained(kind, path),
                    "{}: {key} is no row the program makes",
                    face.id
                );
                // Its label is a text of both languages, as a field's is (a row of no sheet above is named too).
                if !path.starts_with("derived.tech.")
                    && !path.starts_with("derived.accessory.")
                    && ew_viewmodel::strings::field_label_texts(kind, path).len() != 2
                {
                    unnamed.insert(key.to_string());
                }
                continue;
            }
            let catalogue = ew_api::output::field_catalogue(kind).is_some_and(|c| {
                c.iter()
                    .any(|spec| under(&spec.path, path) || under(path, &spec.path))
            });
            assert!(catalogue || shown, "{}: {key} names no field", face.id);
            // A heading over one member has no value of its own among the first rows: the face names the member (a
            // line's Width, not its Stroke), its heading waiting in More.
            let one_member = ew_api::output::field_catalogue(kind).is_some_and(|c| {
                c.iter().any(|spec| {
                    spec.path == path
                        && matches!(spec.ty.inner(), ew_api::output::FieldType::Group(m) if m.len() == 1)
                })
            });
            assert!(
                !(line.tier != Tier::More && one_member),
                "{}: {key} is a heading over one member; the face names the member",
                face.id
            );
        }
    }
    assert_eq!(
        unnamed,
        BTreeSet::new(),
        "rows the program makes whose label is no text"
    );
    s.shutdown();
}

/// A thing that stands for itself shows what a person edits first, first: a free text its Text and how it is set, a
/// graphic its shape (its other shapes and a text's other variants are no rows), a channel its address and its symbol;
/// a kind of no face of its own (a junction) has its Identity and Texts rows as Key rows, nothing else.
#[test]
fn a_thing_of_its_own_shows_what_is_edited_first() {
    use ew_viewmodel::properties::Category;
    let tmp = Tmp::new("plan-things");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let key_rows = |s: &ShellModel| -> Vec<(String, Category)> {
        let sheet = s.property_grid().sheet().expect("a sheet");
        lay_out(sheet, face_of(sheet), &BTreeSet::new(), false, "")
            .into_iter()
            .find_map(|b| match b {
                Block::Rows {
                    rows, topic: None, ..
                } => Some(rows.iter().map(|v| (v.row.key.clone(), v.row.category)).collect()),
                _ => None,
            })
            .unwrap_or_default()
    };
    let keys = |s: &ShellModel| -> Vec<String> { key_rows(s).into_iter().map(|(k, _)| k).collect() };
    done(
        &mut s,
        "select.set",
        json!({"ids": ["019b76da-a9fb-7000-8000-0000000001fb"]}),
    );
    let text = keys(&s);
    assert_eq!(
        text.first().map(String::as_str),
        Some("page_item/kind.free_text.text")
    );
    assert!(
        text.iter().all(|k| k.starts_with("page_item/kind.free_text.")),
        "{text:?}"
    );
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert!(
        ew_viewmodel::properties::find_row(sheet, "page_item/kind.graphic").is_none(),
        "a free text is no graphic"
    );
    // Titled as the other kinds are, by its kind's one name, as the status bar announces it.
    assert_eq!(
        sheet.header.title,
        ew_viewmodel::strings::page_item_name("free_text")
    );
    let page = s.canvas().expect("page 102").page().tables.page.to_string();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "item.place", "params": {"page": page, "kind": {"graphic": {"shape": {"rect": {
            "min": [10_000_000, 10_000_000], "max": [50_000_000, 30_000_000]
        }}}}}}),
    );
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let graphic = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .items
        .iter()
        .find(|i| i.text.is_none())
        .map(|i| i.id.to_string())
        .expect("the graphic");
    done(&mut s, "select.set", json!({ "ids": [graphic] }));
    let shape = keys(&s);
    assert_eq!(
        shape.first().map(String::as_str),
        Some("page_item/kind.graphic.shape")
    );
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert!(
        ew_viewmodel::properties::find_row(sheet, "page_item/kind.graphic.shape.line").is_none(),
        "a rectangle is no line"
    );
    done(
        &mut s,
        "select.set",
        json!({"ids": ["7ee10969-dc73-5e5d-8590-fb7b74e91479"]}),
    );
    assert_eq!(keys(&s)[..2], ["channel/address", "channel/symbol"]);
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(
        &mut s,
        "select.set",
        json!({"ids": ["019b76da-a84c-7000-8000-00000000004c"]}),
    );
    let junction = key_rows(&s);
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert!(
        matches!(
            ew_viewmodel::properties::place_of(sheet, "junction/at"),
            Some(ew_viewmodel::properties::Place::Topic(_))
        ),
        "a row of another category stands in its topic"
    );
    assert!(
        ew_viewmodel::properties::find_row(sheet, "junction/fitting").is_none(),
        "wires meet at it: it is no tee"
    );
    assert!(
        junction
            .iter()
            .all(|(_, c)| matches!(c, Category::Identity | Category::Texts)),
        "{junction:?}"
    );
    s.shutdown();
}

/// A drawn line's width stands among its first rows with its value (the face named its Stroke heading there, which read
/// "—" beside a width that was set, the Width itself under More).
#[test]
fn a_drawn_lines_width_stands_among_its_first_rows() {
    let tmp = Tmp::new("plan-stroke");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let before: BTreeSet<String> = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .items
        .iter()
        .map(|i| i.id.to_string())
        .collect();
    let page = s.canvas().expect("page 102").page().tables.page.to_string();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "item.place", "params": {"page": page, "kind": {"graphic": {
            "shape": {"line": {"a": [10_000_000, 10_000_000], "b": [50_000_000, 10_000_000]}},
            "stroke": {"width": 500_000}
        }}}}),
    );
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let line = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .items
        .iter()
        .map(|i| i.id.to_string())
        .find(|id| !before.contains(id))
        .expect("the line");
    done(&mut s, "select.set", json!({ "ids": [line] }));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let first: Vec<(String, String)> = lay_out(sheet, face_of(sheet), &BTreeSet::new(), false, "")
        .into_iter()
        .find_map(|b| match b {
            Block::Rows {
                rows, topic: None, ..
            } => Some(
                rows.iter()
                    .map(|v| (v.row.key.clone(), value_text(v.row)))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();
    assert!(
        first.contains(&(
            "page_item/kind.graphic.stroke.width".to_owned(),
            "0.5 mm".to_owned()
        )),
        "{first:?}"
    );
    assert!(
        !first.iter().any(|(k, _)| k == "page_item/kind.graphic.stroke"),
        "{first:?}"
    );
    s.shutdown();
}

/// A row no line of its face names (a member a later format adds) stands under More, and the filter finds it.
#[test]
fn a_row_no_line_names_stands_under_more() {
    let tmp = Tmp::new("plan-unplaced");
    let mut s = tmp.sample_shell("101");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let mut sheet = s.property_grid().sheet().expect("a sheet").clone();
    let mut row = sheet.sections[0].rows[0].clone();
    row.key = "device/brand_new".to_owned();
    row.path = "brand_new".to_owned();
    row.label = ew_viewmodel::properties::RowLabel::stored("Brand new");
    sheet.sections[0].rows.push(row);
    let face = face_of(&sheet);
    let more: BTreeSet<String> = ["device/more".to_owned()].into();
    let in_more = lay_out(&sheet, face, &more, false, "").into_iter().any(|b| {
        matches!(b, Block::Rows { rows, topic: Some(t), .. }
            if t == "device/more" && rows.iter().any(|v| v.row.key == "device/brand_new"))
    });
    assert!(in_more, "the new row under More");
    let found = lay_out(&sheet, face, &BTreeSet::new(), false, "brand");
    assert!(
        matches!(found.as_slice(), [Block::Caption(c), Block::Rows { rows, .. }]
            if c == "More" && rows.iter().any(|v| v.row.key == "device/brand_new")),
        "the filter finds it in the closed More, under its caption: {found:?}"
    );
    s.shutdown();
}

/// A symbol's sheet lists its points once, its function's: the device's are not repeated under More.
#[test]
fn a_symbols_points_stand_once() {
    let tmp = Tmp::new("plan-points-once");
    let mut s = tmp.sample_shell("101");
    done(
        &mut s,
        "select.set",
        json!({"ids": ["019b76da-a82a-7000-8000-00000000002a"]}),
    );
    let sheet = s.property_grid().sheet().expect("a sheet");
    let points = |base: &str| {
        sheet
            .sections
            .iter()
            .flat_map(|x| &x.rows)
            .filter(|r| under(&generic_key(&r.key), base))
            .count()
    };
    assert!(points("function/derived.cp") > 0, "the function's points");
    assert_eq!(points("device/derived.cp"), 0, "the device's not again");
    s.shutdown();
}

/// A line whose topic its face does not have puts its rows under More, never out of the sheet.
#[test]
fn a_row_of_a_topic_its_face_lacks_stands_under_more() {
    use ew_viewmodel::properties::plan::{Face, Line, PAGE, Tier};
    static LINES: [Line; 1] = [Line {
        at: At::Row("page/title"),
        tier: Tier::Topic("nowhere"),
        summary: false,
        first_phrase: false,
        labelled: false,
        empty: None,
        unless: None,
    }];
    let face = Face {
        lines: &LINES,
        ..PAGE
    };
    let tmp = Tmp::new("plan-no-topic");
    let mut s = tmp.sample_shell("101");
    let sheet = s.property_grid().sheet().expect("page 101's sheet");
    let more: BTreeSet<String> = ["page/more".to_owned()].into();
    let in_more = lay_out(sheet, &face, &more, false, "").into_iter().any(|b| {
        matches!(b, Block::Rows { rows, topic: Some(t), .. }
            if t == "page/more" && rows.iter().any(|v| v.row.key == "page/title"))
    });
    assert!(in_more, "the title under More");
    s.shutdown();
}

/// A part of one's own with a technical value of a key no starter part has: the device's row of it, named by its key as
/// it was written, stands under Technical data, and the closed topic's line shows its value.
#[test]
fn a_part_of_ones_own_shows_its_new_technical_value() {
    let tmp = Tmp::new("plan-own-tech");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    common::own_open(&mut s, "EW-GEN-MCB-4", "MY-MCB-2");
    done(
        &mut s,
        "parts.field",
        json!({ "field": "tech:trip_class", "value": "Class 7" }),
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    common::give_part(&mut s, "MY-MCB-2");
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (section, row) = ew_viewmodel::properties::find_row(sheet, "device/derived.tech.trip_class")
        .expect("the new key's row");
    assert_eq!(value_text(row), "Class 7");
    // A key of one's own reads as words.
    assert_eq!(ew_viewmodel::properties::row_label(section, row), "Trip class");
    assert_eq!(
        ew_viewmodel::properties::place_of(sheet, &row.key),
        Some(ew_viewmodel::properties::Place::Topic(
            "device/technical".to_owned()
        ))
    );
    let technical = topic_line(&s, "technical").expect("Technical data");
    assert!(!technical.open, "closed at first");
    assert!(technical.summary.contains("Class 7"), "{}", technical.summary);
    s.shutdown();
}

/// The project: its notice is a Key row; its people and Created stand under People and dates, closed with the author
/// and the date in its line; Drawing holds the design's four rows, Show wire numbers first, its line naming the frame
/// of the lists, and the formatting and the frames wait under More; the workshop stock is one row whose link opens it
/// in Parts, and none of its parts is a row.
#[test]
fn the_project_shows_its_people_and_its_stock_as_one_link_row() {
    let tmp = Tmp::new("plan-project");
    let mut s = tmp.sample_shell("101");
    done(&mut s, "props.project", json!({}));
    // A row key with a bracketed name, not a list index.
    assert!(
        topic_keys(&s, None)
            .iter()
            .any(|k| k == "project/[ew.company].notice")
    );
    let people = topic_line(&s, "people").expect("People and dates");
    assert!(!people.open);
    assert!(
        people.summary.starts_with("Sample Designer"),
        "{}",
        people.summary
    );
    let drawing = topic_line(&s, "drawing").expect("Drawing");
    // The frame's name says what it is by its row's label.
    assert!(
        drawing.summary.contains("Frame of the lists: Frame QET A4"),
        "{}",
        drawing.summary
    );
    for topic in ["people", "drawing"] {
        done(
            &mut s,
            "props.category",
            json!({"category": topic, "expanded": true}),
        );
    }
    let people = topic_keys(&s, Some("project/people"));
    for key in ["project/people.author", "project/master.created"] {
        assert!(
            people.iter().any(|k| k == key),
            "{key} under People and dates: {people:?}"
        );
    }
    // The design's four rows (the languages with their members), Show wire numbers first.
    let drawing: Vec<String> = topic_keys(&s, Some("project/drawing"))
        .into_iter()
        .filter(|k| !k.starts_with("project/languages."))
        .collect();
    assert_eq!(
        drawing,
        [
            "project/settings.drawing.wire_numbers",
            "project/lists.form",
            "project/languages",
            "project/settings.text_styles",
        ]
    );
    let sheet = s.property_grid().sheet().expect("a sheet");
    for key in ["project/settings.formatting", "project/settings.frames"] {
        assert_eq!(
            ew_viewmodel::properties::place_of(sheet, key),
            Some(ew_viewmodel::properties::Place::Topic("project/more".to_owned())),
            "{key}"
        );
    }
    let sheet = s.property_grid().sheet().expect("a sheet");
    let rows: Vec<&ew_viewmodel::properties::PropRow> = sheet.sections.iter().flat_map(|x| &x.rows).collect();
    assert!(
        !rows
            .iter()
            .any(|r| r.path.starts_with("settings.workshop.stock[")),
        "no stock part is a row"
    );
    let stock = rows
        .iter()
        .find(|r| r.path == "settings.workshop.stock")
        .expect("the stock's row");
    let link = stock.link.as_ref().expect("its link");
    assert_eq!(link.actions[0].0, "parts.stock");
    assert!(value_text(stock).ends_with(" parts"), "{}", value_text(stock));
    // The Workshop line's summary starts with the stock.
    let workshop = topic_line(&s, "workshop").expect("Workshop");
    assert!(
        workshop.summary.starts_with(&value_text(stock)),
        "{}",
        workshop.summary
    );
    s.shutdown();
}

/// The workshop stock and the text styles are edited in places of their own: each row is read-only, its refusal names
/// that place, and its link is in its menu and followed by F (`props.follow`) as by a click.
#[test]
fn the_sets_edited_elsewhere_say_where_and_their_links_answer_the_keyboard() {
    use ew_viewmodel::properties::{RowAction, RowMenuItem, find_row, menu_label, refusal_text};
    let tmp = Tmp::new("plan-elsewhere");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    for (key, place, menu) in [
        ("project/settings.text_styles", "Text styles…", "Text styles…"),
        ("project/settings.workshop.stock", "in Parts", "Edit stock…"),
    ] {
        done(&mut s, "props.project", json!({}));
        let sheet = s.property_grid().sheet().expect("a sheet");
        let (section, row) = find_row(sheet, key).expect("the row");
        assert!(
            !row.actions
                .iter()
                .any(|a| matches!(a, RowAction::Edit | RowAction::Clear)),
            "{key}: {:?}",
            row.actions
        );
        let refusal = refusal_text(sheet, section, row).expect("read-only");
        assert!(refusal.contains(place), "{key}: {refusal}");
        let entries = s.row_menu(key);
        let link = entries
            .iter()
            .copied()
            .find(|m| matches!(m, RowMenuItem::Link { .. }))
            .expect("the link in the row's menu");
        assert_eq!(menu_label(link), menu, "{key}");
        // What the row cannot be set to here, no macro variable sets either.
        assert!(
            !entries.iter().any(|m| matches!(m, RowMenuItem::MakeVariable)),
            "{key}: {entries:?}"
        );
        done(&mut s, "props.follow", json!({"row": key}));
        if key.ends_with("text_styles") {
            assert!(
                matches!(
                    s.dialog(),
                    Some(ew_viewmodel::shell::Dialog::Pages(PagesDialog::TextStyles(_)))
                ),
                "{key}: {:?}",
                s.dialog().is_some()
            );
            done(&mut s, "ui.dismiss", json!({}));
        } else {
            let place = s.parts_place().expect("Parts");
            assert_eq!(place.scope, ew_viewmodel::ew_api::parts::PartScope::Stock);
        }
    }
    s.shutdown();
}

/// Q2-5: Project properties ▸ Revision label is the format (not settable yet), not the open revision's label; its
/// reason names Title block fields… (Page) instead of claiming the value is set automatically, and following its link
/// opens Title block fields….
#[test]
fn project_revision_label_row_points_to_title_block_fields() {
    use ew_viewmodel::properties::{RowAction, RowMenuItem, find_row, menu_label, refusal_text};
    let tmp = Tmp::new("plan-revision-label");
    let mut s = tmp.sample_in(Mode::Gui, true, "911");
    done(&mut s, "props.project", json!({}));
    let key = "project/settings.revision_label";
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (section, row) = find_row(sheet, key).expect("the row");
    assert!(
        !row.actions
            .iter()
            .any(|a| matches!(a, RowAction::Edit | RowAction::Clear)),
        "{key}: {:?}",
        row.actions
    );
    let refusal = refusal_text(sheet, section, row).expect("read-only");
    assert!(refusal.contains("Title block fields…"), "{refusal}");
    assert!(!refusal.contains("set automatically"), "{refusal}");
    assert!(!refusal.contains("yet"), "{refusal}");
    let entries = s.row_menu(key);
    let link = entries
        .iter()
        .copied()
        .find(|m| matches!(m, RowMenuItem::Link { .. }))
        .expect("the link in the row's menu");
    assert_eq!(menu_label(link), "Title block fields…");
    done(&mut s, "props.follow", json!({"row": key}));
    let Some(ew_viewmodel::shell::Dialog::Form(form)) = s.dialog().cloned() else {
        panic!("expected Title block fields form, got {:?}", s.dialog().is_some());
    };
    assert_eq!(form.action, "page.title_block");
    let note = s.form_note(&form, "revision.current.label").unwrap_or_default();
    assert!(!note.contains("Project properties"), "{note}");
    s.shutdown();
}

/// A closed topic says what it shows: On page a symbol's own cell (-102Q1's contact on 102-D5, though the device's main
/// location is its coil's 102-E4) and a device's main location where no symbol is picked; Connection points the pins
/// by the names they print, not their function's kind; a topic whose summary rows are all empty (the sample's Supply)
/// "not set".
#[test]
fn a_closed_topic_says_what_it_shows() {
    use ew_viewmodel::properties::find_row;
    let tmp = Tmp::new("plan-summaries");
    let mut s = tmp.sample_in(ew_viewmodel::shell::Mode::Headless, true, "102");
    let text_of = |s: &ShellModel, key: &str| {
        let sheet = s.property_grid().sheet().expect("a sheet");
        find_row(sheet, key)
            .map(|(_, r)| value_text(r))
            .unwrap_or_default()
    };
    let reps: Vec<String> = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .reps
        .iter()
        .map(|r| r.id.to_string())
        .collect();
    let mut elsewhere = 0;
    for id in reps {
        done(&mut s, "select.set", json!({ "ids": [id] }));
        let pos = text_of(&s, "representation/pos");
        let (cell, _) = pos.split_once(" · ").unwrap_or((&pos, ""));
        let main = text_of(&s, "device/derived.main_location");
        if !main.is_empty() && cell != main {
            elsewhere += 1;
            assert_eq!(topic_line(&s, "on_page").expect("On page").summary, cell);
        }
    }
    assert!(elsewhere > 0, "a symbol away from its device's main location");
    // A device drawn once stands where its symbol does: the panel's head and the row On page name one cell, also for a
    // symbol whose anchor lies in another cell than its origin.
    let drawn_once: Vec<String> = {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the sample");
        let q = session.query();
        (q.devices().iter())
            .filter_map(|(d, _)| {
                let reps: Vec<_> = (q.idx().functions_of_device(d))
                    .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                    .collect();
                let [one] = reps.as_slice() else { return None };
                Some(one.to_string())
            })
            .collect()
    };
    assert!(!drawn_once.is_empty());
    for id in drawn_once {
        done(&mut s, "select.set", json!({ "ids": [id] }));
        let main = text_of(&s, "device/derived.main_location");
        assert!(
            text_of(&s, "representation/pos").starts_with(&format!("{main} · ")),
            "{main}"
        );
    }
    done(&mut s, "select.set", json!({"refs": ["tag:-102Q1"]}));
    assert_eq!(
        topic_line(&s, "on_page").expect("On page").summary,
        text_of(&s, "device/derived.main_location")
    );
    let points = topic_line(&s, "connection_points")
        .expect("Connection points")
        .summary;
    assert!(
        points.contains("A1") && !points.contains("contact"),
        "the pins by their names: {points}"
    );
    assert_eq!(
        text_of(&s, "device/derived.cp[0]"),
        points.split(" · ").next().unwrap_or_default()
    );
    done(&mut s, "props.project", json!({}));
    assert_eq!(
        topic_line(&s, "supply").expect("Supply").summary,
        text_of(&s, "project/supply.u_nom")
    );
    s.shutdown();
}

/// A device's stored structure (the assignment of its own, which its derived Location and Function show as they apply)
/// waits under More, as the design lists it.
#[test]
fn a_devices_stored_structure_waits_under_more() {
    use ew_viewmodel::properties::{Place, place_of};
    let tmp = Tmp::new("plan-structure");
    let mut s = tmp.sample_shell("101");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let stored: Vec<&str> = sheet
        .sections
        .iter()
        .flat_map(|x| &x.rows)
        .map(|r| r.key.as_str())
        .filter(|k| under(k, "device/structure"))
        .collect();
    assert!(!stored.is_empty(), "the stored structure's rows");
    for key in stored {
        assert_eq!(
            place_of(sheet, key),
            Some(Place::Topic("device/more".to_owned())),
            "{key}"
        );
    }
    s.shutdown();
}

/// A closed Structure topic of a page shows its location; after the location is set it shows the new one.
#[test]
fn a_closed_topic_shows_its_values() {
    let tmp = Tmp::new("plan-summary");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    let structure = topic_line(&s, "structure").expect("Structure");
    assert!(!structure.open);
    assert!(structure.summary.contains("+CAB"), "{}", structure.summary);
    done(
        &mut s,
        "props.set",
        json!({"row": "page/structure.location", "value": "+FLD"}),
    );
    let structure = topic_line(&s, "structure").expect("Structure");
    assert!(structure.summary.contains("+FLD"), "{}", structure.summary);
    s.shutdown();
}

/// What a person toggled is remembered in the window's settings: a topic closed that is open by default (a terminal's
/// Terminal) and one opened that is closed by default (its On page) stay so in a new window; a settings file of 0.4.0
/// with its closed groups opens every topic at its default.
#[test]
fn toggled_topics_survive_a_new_window_and_old_groups_change_nothing() {
    let tmp = Tmp::new("plan-memory");
    let terminal = |tmp: &Tmp| {
        let mut s = tmp.sample_in(Mode::Headless, true, "102");
        done(&mut s, "select.set", json!({"refs": ["tag:-X1021:1"]}));
        s
    };
    let mut s = terminal(&tmp);
    assert!(topic_line(&s, "terminal").unwrap().open && !topic_line(&s, "on_page").unwrap().open);
    done(&mut s, "props.category", json!({"category": "terminal"}));
    done(
        &mut s,
        "props.category",
        json!({"category": "on_page", "expanded": true}),
    );
    s.shutdown();
    drop(s);
    let mut s = terminal(&tmp);
    assert!(!topic_line(&s, "terminal").unwrap().open, "Terminal stays closed");
    assert!(topic_line(&s, "on_page").unwrap().open, "On page stays open");
    s.shutdown();
    drop(s);
    let file = tmp.0.join("config").join(ew_viewmodel::settings::FILE_NAME);
    std::fs::write(
        &file,
        "version = 1\n[properties]\ncollapsed = [\"device/terminal\", \"device/main\"]\n",
    )
    .unwrap();
    let mut s = terminal(&tmp);
    assert!(s.properties_toggled().is_empty());
    assert!(topic_line(&s, "terminal").unwrap().open && !topic_line(&s, "on_page").unwrap().open);
    s.shutdown();
}

/// `props.category` folds a topic of the face on show, of a section the sheet has; a topic or a kind it has not is
/// refused, never taken for another.
#[test]
fn props_category_refuses_a_topic_or_a_kind_the_sheet_has_not() {
    let tmp = Tmp::new("plan-category");
    let mut s = tmp.sample_shell("101");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let message = common::failed(&mut s, "props.category", json!({"category": "nowhere"}));
    assert!(message.contains("category"), "{message}");
    let message = common::failed(
        &mut s,
        "props.category",
        json!({"category": "more", "kind": "nowhere"}),
    );
    assert!(message.contains("kind"), "{message}");
    assert!(!topic_line(&s, "more").expect("More").open, "More stays closed");
    done(
        &mut s,
        "props.category",
        json!({"category": "more", "kind": "device"}),
    );
    assert!(topic_line(&s, "more").expect("More").open);
    s.shutdown();
}

/// The filter: with every topic closed, a More row's label typed into it shows that row under More's caption; an
/// empty filter gives the topics back; another face clears its text.
#[test]
fn the_filter_finds_a_row_in_a_closed_topic_and_another_face_clears_it() {
    let tmp = Tmp::new("plan-filter");
    let mut s = tmp.sample_shell("101");
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let before = s.properties_layout().len();
    assert!(
        s.properties_layout()
            .iter()
            .all(|b| !matches!(b, Block::Topic(t) if t.open)),
        "every topic of -101F1 closed"
    );
    done(&mut s, "props.filter", json!({"text": "Process tag"}));
    let layout = s.properties_layout();
    let caption = layout
        .iter()
        .position(|b| matches!(b, Block::Caption(c) if c == "More"))
        .expect("More's caption");
    assert!(
        matches!(&layout[caption + 1], Block::Rows { rows, .. }
            if rows.iter().any(|v| v.row.key == "device/process_tag")),
        "{layout:?}"
    );
    drop(layout);
    done(&mut s, "props.filter", json!({"text": ""}));
    assert_eq!(s.properties_layout().len(), before);
    done(&mut s, "props.filter", json!({"text": "Process tag"}));
    done(
        &mut s,
        "select.set",
        json!({"refs": ["wire:-X1011:L1/a -> -101Q1:1"]}),
    );
    assert_eq!(s.property_grid().filter(), "", "a wire after a device clears it");
    s.shutdown();
}

/// With no page on show the pane shows the project's face, not an empty sheet.
#[test]
fn no_page_on_show_shows_the_project() {
    let tmp = Tmp::new("plan-no-page");
    let mut s = tmp.empty_shell(Mode::Headless);
    common::make_project(&mut s, &tmp.0.join("p.ew"), &[]);
    done(&mut s, "props.show", json!({"on": true}));
    // The template's one page deleted: no page is left to show.
    let page = common::page_id(&s, "1");
    done(
        &mut s,
        "command.run",
        json!({"cmd": "page.delete", "params": {"pages": [page]}}),
    );
    assert!(s.current_page().is_none(), "no page on show");
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert_eq!(face_of(sheet).id, "project", "{:?}", sheet.header);
    s.shutdown();
}

/// Two devices picked give the device face, and one Key edit sets both in one undo step.
#[test]
fn two_devices_share_the_device_face_and_one_edit() {
    let tmp = Tmp::new("plan-several");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(
        &mut s,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    assert_eq!(face_of(s.property_grid().sheet().unwrap()).id, "device");
    assert!(topic_keys(&s, None).iter().any(|k| k == "device/function_text"));
    let text = |s: &mut ShellModel, tag: &str| {
        done(s, "select.set", json!({ "refs": [tag] }));
        let sheet = s.property_grid().sheet().unwrap();
        value_text(
            ew_viewmodel::properties::find_row(sheet, "device/function_text")
                .unwrap()
                .1,
        )
    };
    done(
        &mut s,
        "props.set",
        json!({"row": "device/function_text", "value": "Feed"}),
    );
    assert_eq!(
        (text(&mut s, "tag:-101F1"), text(&mut s, "tag:-102F1")),
        ("Feed".to_owned(), "Feed".to_owned())
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        (text(&mut s, "tag:-101F1"), text(&mut s, "tag:-102F1")),
        (String::new(), String::new()),
        "one step"
    );
    s.shutdown();
}

/// A report with nothing to list yet says so in its fact line, its place picked or the block itself: "not printed" and
/// what gives it rows; a block that prints says neither. The block is named as the Report blocks list names it, without
/// the placeholders of its title, and its Title row keeps the title with them.
#[test]
fn an_empty_report_says_it_is_not_printed() {
    use ew_viewmodel::properties::{fact_line, find_row};
    let tmp = Tmp::new("plan-unprinted");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let facts = |s: &ShellModel| -> Vec<String> {
        let sheet = s.property_grid().sheet().expect("a sheet");
        fact_line(sheet, face_of(sheet))
            .into_iter()
            .map(|f| f.text)
            .collect()
    };
    done(&mut s, "report_block.new", json!({}));
    s.set_form_field("kind", "numbering_report");
    s.set_form_field("folio", "960");
    s.set_form_field("title", "Frozen {n}");
    assert_eq!(s.submit_form(), ew_viewmodel::shell::Outcome::Done);
    let unprinted = [
        "not printed".to_owned(),
        ew_api::report_fills("numbering_report", "en-GB"),
    ];
    done(&mut s, "page.goto", json!({"folio": "960"}));
    done(&mut s, "select.set", json!({"ids": []}));
    assert_eq!(facts(&s), unprinted, "its place");
    let sheet = s.property_grid().sheet().expect("a sheet");
    let block = sheet
        .sections
        .iter()
        .find(|x| x.kind == "report_block")
        .map(|x| x.targets[0].to_string())
        .expect("its block");
    done(&mut s, "select.set", json!({ "ids": [block] }));
    assert_eq!(facts(&s), unprinted, "the block");
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert_eq!(sheet.header.title, "Frozen");
    let title = find_row(sheet, "report_block/title").map(|(_, r)| value_text(r));
    assert_eq!(title.as_deref(), Some("Frozen {n}"));
    // A list that prints: the sample's on 907.
    done(&mut s, "page.goto", json!({"folio": "907"}));
    done(&mut s, "select.set", json!({"ids": []}));
    assert_eq!(
        face_of(s.property_grid().sheet().expect("a sheet")).id,
        "report_block"
    );
    assert_eq!(facts(&s), Vec::<String>::new(), "a list that prints");
    s.shutdown();
}

/// A device shows where it stands in the structure whether a node is set on it or not: a device with no function node
/// (the sample's) still has its Structure topic, its function row in it.
#[test]
fn a_device_with_no_function_node_keeps_its_structure_topic() {
    let tmp = Tmp::new("plan-device-structure");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    for device in ["tag:-101F1", "tag:-101W1"] {
        done(&mut s, "select.set", json!({ "refs": [device] }));
        let structure = topic_line(&s, "structure").unwrap_or_else(|| panic!("{device}: Structure"));
        assert!(!structure.summary.is_empty(), "{device}");
        let sheet = s.property_grid().sheet().expect("a sheet");
        assert!(
            ew_viewmodel::properties::find_row(sheet, "device/derived.structure.function").is_some(),
            "{device}: its function row"
        );
    }
    s.shutdown();
}

/// A device's closed Structure topic sums up where it stands, the location its page gives it included, though that row
/// stands in the Key rows above: -102Q1's reads "+CAB", not "not set".
#[test]
fn a_devices_structure_topic_sums_up_its_inherited_location() {
    let tmp = Tmp::new("plan-structure-summary");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut s, "select.set", json!({ "refs": ["tag:-102Q1"] }));
    let structure = topic_line(&s, "structure").expect("Structure").summary;
    assert_eq!(structure, "+CAB");
    s.shutdown();
}

/// A cable's mark picked says where it stands, as a symbol does: On page and the fact line name its folio and cell.
/// Its Cable topic holds the cable's rows directly, with no "Cable" heading over them.
#[test]
fn a_cable_mark_says_where_it_stands_and_its_cable_topic_has_no_second_heading() {
    use ew_viewmodel::properties::fact_line;
    let tmp = Tmp::new("plan-mark");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "select.set", json!({ "ids": [MARK_101W1] }));
    let on_page = topic_line(&s, "on_page").expect("On page").summary;
    assert!(on_page.starts_with("101-"), "{on_page}");
    let sheet = s.property_grid().sheet().expect("a sheet");
    let facts: Vec<String> = fact_line(sheet, face_of(sheet))
        .into_iter()
        .map(|f| f.text)
        .collect();
    assert!(facts.contains(&on_page), "{facts:?}");
    let cable: Vec<&str> = lay_out_open(sheet, false)
        .iter()
        .find_map(|b| match b {
            Block::Rows {
                rows, topic: Some(t), ..
            } if t == "device/cable" => Some(rows.iter().map(|v| v.row.key.as_str()).collect()),
            _ => None,
        })
        .expect("the Cable topic's rows");
    assert!(
        !cable.contains(&"device/cable") && cable.contains(&"device/cable.length"),
        "{cable:?}"
    );
    s.shutdown();
}
