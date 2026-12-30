// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built-in frames and title blocks under `content/forms`: strict parse, canonical text, identities, and one walk
//! over the cells of every one of them. That the lines of the A4 title block are its cells' edges is `ew-schema`'s test
//! (`title_block_lines`); what a form prints is in `forms_lowering`.

use std::path::Path;

use ew_ids::Uuid;
use ew_scene::forms::{BindingFinding, FormFinding, PageBindings, lower_form};
use ew_schema::{FormDef, FormKind, LibCopy, LibDocument, Overflow, Primitive, Sha256, parse_value, starter};
use ew_units::{Grid, Nm, Rect};
use serde_json::{Value, json};
use sha2::Digest;

/// The key and the text of every document of `content/forms`.
fn documents() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/forms");
    let mut out: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|x| x == "json"))
        .map(|path| {
            let key = path.file_stem().unwrap().to_str().unwrap().to_owned();
            (key, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no form is shipped");
    out
}

fn form(text: &str) -> LibCopy<FormDef> {
    match LibDocument::from_json(text).unwrap() {
        LibDocument::Form(copy) => copy,
        other => panic!("not a form: {other:?}"),
    }
}

#[test]
fn parse_strictly_validate_and_round_trip_to_canonical_text() {
    for (key, text) in documents() {
        let doc = LibDocument::from_json(&text).unwrap();
        assert!(matches!(doc, LibDocument::Form(_)), "{key}");
        let (loaded, malformed) = LibDocument::load(parse_value(&text).unwrap()).unwrap();
        assert!(malformed.is_empty(), "{key}: {malformed:?}");
        assert_eq!(loaded, doc, "{key}");
        doc.validate().unwrap();
        assert_eq!(
            text,
            serde_json::to_string_pretty(&doc).unwrap() + "\n",
            "{key}: not canonical"
        );
    }
}

#[test]
fn identities_hash_and_meta() {
    for (key, text) in documents() {
        let copy = form(&text);
        let item = Uuid::new_v5(&starter::LIBRARY, key.as_bytes());
        assert_eq!(copy.library_id.as_uuid(), starter::LIBRARY, "{key}");
        assert_eq!(copy.item_id.as_uuid(), item, "{key}");
        assert_eq!(copy.id, ew_ids::v5::lib_copy_id(starter::LIBRARY, item), "{key}");
        let digest = sha2::Sha256::digest(serde_json::to_string(&copy.item).unwrap().as_bytes());
        assert_eq!(copy.sha256, Sha256(digest.into()), "{key}: stale sha256");
        let kind = if key.starts_with("ew.titleblock.") {
            FormKind::TitleBlock
        } else {
            FormKind::Frame
        };
        assert_eq!(copy.item.kind, kind, "{key}");
        let meta = &copy.item.meta;
        assert_eq!(meta.key.as_ref().map(|k| k.as_str()), Some(key.as_str()));
        assert_eq!(meta.licence.as_deref(), Some("CC-BY-SA-4.0"), "{key}");
        assert!(!meta.sources.is_empty(), "{key}");
    }
}

#[test]
fn frames_share_geometry_and_name_the_title_block() {
    let documents = documents();
    let shipped = |key: &str| {
        form(
            &documents
                .iter()
                .find(|(k, _)| k == key)
                .expect("a shipped form")
                .1,
        )
    };
    let title_block = shipped("ew.titleblock.qet-a4").id;
    for (key, show_grid, estimated) in [
        ("ew.frame.qet-a4-landscape-grid", None, None),
        ("ew.frame.qet-a4-landscape-nogrid", Some(false), Some(true)),
    ] {
        let item = shipped(key).item;
        assert_eq!(item.title_block, Some(title_block));
        assert_eq!(
            (item.sheet.width, item.sheet.height),
            (Nm(297_000_000), Nm(210_000_000))
        );
        let transform = item.page_to_sheet.as_ref().unwrap();
        assert_eq!(transform.scale_ppb, 986_282_578);
        assert_eq!(
            (transform.offset.x, transform.offset.y),
            (Nm(9_790_000), Nm(9_790_000))
        );
        let grid = item.grid.as_ref().unwrap();
        assert_eq!(grid.header_band, Some(Grid::new(15_875_000, 3).unwrap()));
        assert_eq!(grid.columns.count, 17);
        assert_eq!(grid.columns.width, Grid::new(15_875_000, 1).unwrap());
        assert_eq!(grid.columns.width.at(1), Grid::QET_1PX.at(60));
        assert_eq!(grid.rows.count, 8);
        assert_eq!(grid.rows.height, Grid::new(63_500_000, 3).unwrap());
        assert_eq!(grid.rows.height.at(3), Some(Nm(63_500_000)));
        assert_eq!(grid.header_band.unwrap().at(3), Some(Nm(15_875_000)));
        assert_eq!(grid.extra.get("ew.frame.line_width"), Some(&json!(264_583)));
        assert_eq!(
            grid.extra.get("ew.frame.show_grid"),
            show_grid.map(Value::from).as_ref()
        );
        assert_eq!(
            item.extra.get("ew.layout.estimated"),
            estimated.map(Value::from).as_ref()
        );
        assert!(item.graphics.is_empty() && item.cells.is_empty() && item.data.is_none());
    }
}

/// Every row of the cover's data box prints its own value beside its label.
#[test]
fn a_row_of_the_cover_prints_its_value_beside_its_label() {
    let documents = documents();
    let (_, text) = (documents.iter())
        .find(|(key, _)| key == "ew.frame.qet-a4-landscape-cover")
        .expect("the cover");
    let cells = form(text).item.cells;
    let labelled = cells.iter().filter(|c| c.value.is_none());
    let rows: Vec<(String, &str)> = labelled
        .map(|label| {
            let corner = |c: &ew_units::Rect| (c.max().x, c.min().y, c.max().y);
            let (right, top, bottom) = corner(&label.rect.0);
            let beside = cells.iter().find(|c| {
                let (_, t, b) = corner(&c.rect.0);
                (c.rect.0.min().x, t, b) == (right, top, bottom)
            });
            let english = serde_json::to_value(&label.label).unwrap()["en-GB"]
                .as_str()
                .unwrap()
                .to_owned();
            (
                english,
                beside.and_then(|c| c.value.as_deref()).unwrap_or("nothing"),
            )
        })
        .collect();
    let rows: Vec<(&str, &str)> = rows
        .iter()
        .map(|(label, value)| (label.as_str(), *value))
        .collect();
    assert_eq!(
        rows,
        [
            ("Company / Customer", "{party.customer.name}"),
            ("Project Description", "{project.long_description}"),
            ("Drawing Identification", "{project.drawing_id}"),
            ("Project Reference", "{project.reference}"),
            ("End User", "{party.end_user.name}"),
            ("Address", "{party.end_user.address.street}"),
            (
                "Postcode / City",
                "{party.end_user.address.postcode} {party.end_user.address.city}"
            ),
            ("Country", "{party.end_user.address.country}"),
            ("Supply", "{project.supply}"),
            ("Created On", "{project.created | date}"),
            ("Edited On", "{project.edited | date}"),
            ("Engineer", "{party.engineer.name}"),
        ]
    );
}

/// What the job fills in, New project's fields, their followers and the shop's name and notice: a text too long shrinks
/// as the other cells do and what still does not fit is cut with an ellipsis inside the cell, never printed over the
/// cell next to it (doc 09 §2.5).
const JOB_VALUES: [&str; 7] = [
    "{project.object}",
    "{project.reference}",
    "{project.drawing_id}",
    "{party.customer.name}",
    "{party.end_user.name}",
    "{party.panel_builder.name}",
    "{project.notice}",
];

/// The edges a form draws: its lines, and the four sides of its rectangles.
fn drawn_edges(item: &FormDef) -> Vec<Rect> {
    let mut out = Vec::new();
    for prim in &item.graphics {
        match prim {
            Primitive::Line(l) => out.push(Rect::from_points(l.from, l.to)),
            Primitive::Rect(r) => {
                let (min, max) = (r.rect.0.min(), r.rect.0.max());
                let corner = |x, y| ew_units::Pt2::new(x, y);
                let (left, right) = (corner(min.x, max.y), corner(max.x, min.y));
                out.extend(
                    [(min, left), (min, right), (left, max), (right, max)]
                        .map(|(a, b)| Rect::from_points(a, b)),
                );
            }
            other => panic!("a form's graphics are lines and rectangles: {other:?}"),
        }
    }
    out
}

/// In every form: a cell stands inside the sheet, on no other cell, and no line runs through it; its style is one the
/// program has; its label reads in English and in Dutch; its placeholders are ones the program fills; what the job
/// fills in is cut inside the cell; and the shop's notice runs over several lines.
#[test]
fn the_cells_of_every_form_stand_apart_and_read_in_both_languages() {
    let crosses = |a: &Rect, b: &Rect| {
        a.min().x < b.max().x && b.min().x < a.max().x && a.min().y < b.max().y && b.min().y < a.max().y
    };
    let filled = &ew_derive::shipped_profiles()
        .last()
        .expect("a profile")
        .title_block
        .paths;
    for (key, text) in documents() {
        let item = form(&text).item;
        // on an empty page every placeholder asks for its value: one the program fills
        let empty = lower_form(
            &item,
            None,
            &PageBindings::new(),
            ew_text::bundled(),
            ew_text::builtin(),
        );
        for finding in empty.findings {
            let asked = match &finding {
                FormFinding::TitleBlockMissing => continue,
                FormFinding::Binding {
                    finding: BindingFinding::Unresolved { placeholder },
                    ..
                } => placeholder
                    .trim_matches(['{', '}'])
                    .split('|')
                    .next()
                    .unwrap()
                    .trim(),
                _ => panic!("{key}: {finding:?}"),
            };
            assert!(filled.iter().any(|p| p == asked), "{key}: nothing fills {asked}");
        }
        let edges = drawn_edges(&item);
        for (n, cell) in item.cells.iter().enumerate() {
            let value = cell.value.as_deref().unwrap_or_default();
            let who = format!("{key}, cell {n} ({value})");
            let rect = cell.rect.0;
            assert!(
                rect.min().x >= Nm::ZERO && rect.min().y >= Nm::ZERO,
                "{who}: off the sheet"
            );
            assert!(
                rect.max().x <= item.sheet.width && rect.max().y <= item.sheet.height,
                "{who}: off the sheet"
            );
            for (m, other) in item.cells.iter().enumerate().skip(n + 1) {
                assert!(!crosses(&rect, &other.rect.0), "{who}: on cell {m}");
            }
            for edge in &edges {
                assert!(!crosses(&rect, edge), "{who}: a line runs through it, {edge:?}");
            }
            assert!(
                ew_text::builtin().get(cell.style.as_str()).is_some(),
                "{who}: no style {}",
                cell.style
            );
            let label = serde_json::to_value(&cell.label).unwrap();
            if !label.is_null() {
                for lang in ["en-GB", "nl-NL"] {
                    assert!(label[lang].is_string(), "{who}: its label {label} has no {lang}");
                }
            }
            if JOB_VALUES.contains(&value) {
                assert_eq!(
                    cell.overflow,
                    Overflow::Ellipsis,
                    "{who}: runs over the next cell"
                );
            }
            if value == "{project.notice}" {
                if item.kind == FormKind::TitleBlock {
                    assert_eq!(
                        cell.style.as_str(),
                        ew_schema::NOTICE_STYLE,
                        "{who}: title block notice cell uses its own text style"
                    );
                    assert!(
                        !cell.extra.contains_key("ew.cell.max_lines"),
                        "{who}: title block notice cell takes as many lines as its height holds"
                    );
                } else {
                    assert_eq!(
                        cell.style.as_str(),
                        "text.normal",
                        "{who}: cover notice cell keeps text.normal"
                    );
                }
            }
        }
    }
}
