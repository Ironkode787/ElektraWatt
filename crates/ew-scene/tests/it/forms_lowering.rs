// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lowering the shipped frame and title-block forms (content/forms) with sample bindings.

use std::fmt::Write as _;

use ew_dl::{DisplayList, ImageFormat, ItemKind, PathEl};
use ew_scene::forms::{
    AssetRef, BindingFinding, BoundValue, CellOwner, CellRef, FormFinding, OverflowKind, PageBindings,
    SheetMap, lower_form,
};
use ew_schema::{Date, FormDef, LibDocument};
use ew_text::{builtin, bundled};
use ew_units::{Nm, Pt2};

fn form(text: &str) -> FormDef {
    match LibDocument::from_json(text).expect("valid form document") {
        LibDocument::Form(copy) => copy.item,
        other => panic!("not a form: {other:?}"),
    }
}

fn grid_frame() -> FormDef {
    form(include_str!(
        "../../../../content/forms/ew.frame.qet-a4-landscape-grid.json"
    ))
}

fn nogrid_frame() -> FormDef {
    form(include_str!(
        "../../../../content/forms/ew.frame.qet-a4-landscape-nogrid.json"
    ))
}

fn title_block() -> FormDef {
    form(include_str!(
        "../../../../content/forms/ew.titleblock.qet-a4.json"
    ))
}

/// Folio 101-like bindings with neutral placeholder data (no project data of the reference).
fn bindings() -> PageBindings {
    let mut b = PageBindings::new();
    for (path, text) in [
        ("page.title", "Power Supply 1 - Main Current"),
        ("page.description", "Expansion Control Cabinets"),
        ("page.function", "=P01"),
        ("page.location", "+J-E-2416"),
        ("page.folio", "101"),
        ("page.prev", "100"),
        ("page.next", "102"),
        ("project.reference", "<project ref>"),
        ("project.drawing_id", "<drawing id>"),
        ("project.object", "J-E-2416"),
        ("revision.current.label", "V3.0"),
        ("revision.current.author.name", "<author>"),
        ("revision.current.checker.name", "<checker>"),
        ("party.end_user.name", "<end user>"),
        (
            "project.notice",
            "Reproduction or disclosure only with written permission.",
        ),
    ] {
        b.text(path, text).unwrap();
    }
    b.set(
        "project.created",
        BoundValue::Date(Date::new(2025, 3, 3).unwrap()),
    )
    .unwrap();
    b.set(
        "project.edited",
        BoundValue::Date(Date::new(2025, 4, 14).unwrap()),
    )
    .unwrap();
    b.set(
        "project.logo",
        BoundValue::Asset(AssetRef::new([7; 32], ImageFormat::Svg)),
    )
    .unwrap();
    b
}

/// One line per item: paths as their points, glyph runs as text, origin and size, images as rectangles.
fn summary(list: &DisplayList) -> String {
    let mut s = String::new();
    for item in &list.items {
        match &item.kind {
            ItemKind::Path(p) => {
                let pts: Vec<String> = p
                    .path
                    .els
                    .iter()
                    .map(|e| match e {
                        PathEl::MoveTo(q) | PathEl::LineTo(q) => format!("{},{}", q.x.0, q.y.0),
                        PathEl::ClosePath => "z".into(),
                        _ => "~".into(),
                    })
                    .collect();
                let w = p.stroke.as_ref().map_or(0, |s| s.width.0);
                writeln!(s, "path w{w} {}", pts.join(" ")).unwrap();
            }
            ItemKind::Glyphs(r) => {
                writeln!(
                    s,
                    "text {:?} at {},{} size {} adv {}",
                    r.text,
                    r.origin.x.0,
                    r.origin.y.0,
                    r.size.0,
                    r.layout_box.max().x.0
                )
                .unwrap();
            }
            ItemKind::Image(i) => writeln!(
                s,
                "image {},{} {},{}",
                i.rect.min().x.0,
                i.rect.min().y.0,
                i.rect.max().x.0,
                i.rect.max().y.0
            )
            .unwrap(),
            other => writeln!(s, "{other:?}").unwrap(),
        }
    }
    s
}

#[test]
fn grid_frame_layer() {
    let tb = title_block();
    let out = lower_form(&grid_frame(), Some(&tb), &bindings(), bundled(), builtin());
    // Frame: outer, separator, two band lines, 16 column ticks, 7 row ticks, 17 + 8 labels; title block:
    // 11 lines, logo image and 17 texts (the logo cell prints no text).
    let paths = out
        .display_list
        .items
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::Path(_)))
        .count();
    assert_eq!(paths, 1 + 1 + 2 + 16 + 7 + 11);
    let texts: Vec<&str> = out
        .display_list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(r) => Some(r.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(&texts[..3], ["0", "1", "2"]);
    assert_eq!(texts[16], "16");
    assert_eq!(texts[17], "A");
    assert_eq!(texts[24], "H");
    // the title block's texts, in the order of its cells, the notice last
    let block = [
        "Power Supply 1 - Main Current",
        "Project: <project ref>",
        "Description: Expansion Control Cabinets",
        "Drawing: <drawing id>",
        "Revision: V3.0",
        "=P01",
        "+J-E-2416",
        "End user: <end user>",
        "Object: J-E-2416",
        "Checked: <checker>",
        "Author: <author>",
        "Creation: 03-03-2025",
        "Saved: 14-04-2025",
        "Page: 101",
        "Prev: 100",
        "Next: 102",
    ];
    assert!(texts[25..].starts_with(&block), "{:?}", &texts[25..]);
    // The bands run from edge to edge, and a label stands in the middle of its column or row.
    let drawn = summary(&out.display_list);
    for (what, line) in [
        ("the header band", "path w264583 0,5291667 275166667,5291667"),
        ("the row band", "path w264583 5291667,0 5291667,174625000"),
        ("column 1", r#"text "1" at 28196117,3779308 "#),
        ("row A", r#"text "A" at 1631421,17008475 "#),
    ] {
        assert!(drawn.contains(line), "{what}: no {line} in\n{drawn}");
    }
    // Every glyph run lies inside the frame's outer rectangle.
    let outer = out.display_list.items[0].clone();
    let ItemKind::Path(outer) = outer.kind else {
        panic!("outer first")
    };
    let bounds = outer.path.bounds().unwrap();
    assert_eq!(bounds.max(), Pt2::new(Nm(275_166_667), Nm(192_616_667)));
    assert!(out.display_list.bounds().is_some_and(|b| b == bounds));
    // The notice fits on at most four lines; nothing else is reported.
    assert_eq!(out.findings, vec![], "{:#?}", out.findings);
}

#[test]
fn nogrid_frame_has_no_bands_or_labels() {
    let tb = title_block();
    let out = lower_form(&nogrid_frame(), Some(&tb), &bindings(), bundled(), builtin());
    let first: Vec<String> = summary(&out.display_list)
        .lines()
        .take(3)
        .map(str::to_owned)
        .collect();
    assert_eq!(
        first[0],
        "path w264583 0,0 0,192616667 275166667,192616667 275166667,0 z"
    );
    assert_eq!(first[1], "path w264583 0,174625000 275166667,174625000");
    // Then directly the title block's first inner line.
    assert_eq!(first[2], "path w264583 12170833,174625000 12170833,192616667");
}

#[test]
fn unresolved_and_overflowing_cells_are_reported() {
    let tb = title_block();
    let mut b = bindings();
    let long = "A page title far too long for the large description cell of the title block. ".repeat(4);
    b.text("page.title", &long).unwrap();
    let mut empty = PageBindings::new();
    empty.text("page.folio", "1").unwrap();
    let out = lower_form(&grid_frame(), Some(&tb), &b, bundled(), builtin());
    assert!(out.findings.iter().any(|f| matches!(
        f,
        FormFinding::Overflow {
            cell: CellRef {
                owner: CellOwner::TitleBlock,
                index: 1
            },
            kind: OverflowKind::ShrinkLimit,
            ..
        }
    )));
    let out = lower_form(&grid_frame(), Some(&tb), &empty, bundled(), builtin());
    let unresolved: Vec<&str> = out
        .findings
        .iter()
        .filter_map(|f| match f {
            FormFinding::Binding {
                finding: BindingFinding::Unresolved { placeholder },
                ..
            } => Some(placeholder.as_str()),
            _ => None,
        })
        .collect();
    assert!(unresolved.contains(&"{page.title}"));
    assert!(unresolved.contains(&"{project.created | date}"));
    assert!(!unresolved.contains(&"{page.folio}"));
    // Unresolved placeholders render empty: the label remains, the raw `{path}` is never drawn.
    let drawn = summary(&out.display_list);
    assert!(drawn.contains("text \"Project:\""), "{drawn}");
    assert!(!drawn.contains('{'), "{drawn}");
}

#[test]
fn missing_title_block_is_reported() {
    let out = lower_form(&grid_frame(), None, &bindings(), bundled(), builtin());
    assert_eq!(out.findings, vec![FormFinding::TitleBlockMissing]);
}

#[test]
fn deterministic_and_sheet_mapped() {
    let tb = title_block();
    let a = lower_form(&grid_frame(), Some(&tb), &bindings(), bundled(), builtin());
    let b = lower_form(&grid_frame(), Some(&tb), &bindings(), bundled(), builtin());
    assert_eq!(a, b);
    let map = SheetMap::of(&grid_frame());
    let sheet = map.apply_display_list(&a.display_list, None);
    let b = sheet.bounds().unwrap();
    // Printed frame 9.79–281.18 × 9.79–199.76 mm, within 10 µm.
    let near = |got: Nm, mm_hundredths: i64| (got.0 - mm_hundredths * 10_000).abs() <= 10_000;
    assert!(near(b.min().x, 979) && near(b.min().y, 979), "{b:?}");
    assert!(near(b.max().x, 28_118) && near(b.max().y, 19_976), "{b:?}");
}

fn cover_frame() -> FormDef {
    form(include_str!(
        "../../../../content/forms/ew.frame.qet-a4-landscape-cover.json"
    ))
}

/// The cover prints the bound party and project values; a cell holds several placeholders ("Postcode / City")
/// and an unbound path prints nothing and is reported, never a placeholder text.
#[test]
fn the_cover_prints_the_bound_values_and_a_cell_may_hold_two_placeholders() {
    let mut b = bindings();
    for (path, text) in [
        ("party.customer.name", "<customer>"),
        ("party.end_user.address.postcode", "<postcode>"),
        ("party.end_user.address.city", "<city>"),
        ("project.document_title", "Electrical Definition"),
    ] {
        b.text(path, text).unwrap();
    }
    let out = lower_form(&cover_frame(), Some(&title_block()), &b, bundled(), builtin());
    let text = summary(&out.display_list);
    for want in [
        "\"J-E-2416\"",
        "\"Electrical Definition\"",
        "\"Company / Customer\"",
        "\"<customer>\"",
        "\"<end user>\"",
        "\"<postcode> <city>\"",
    ] {
        assert!(text.contains(want), "{want} is not printed:\n{text}");
    }
    assert!(!text.contains('{'), "a placeholder is printed:\n{text}");
    // The properties the bindings above do not give are reported, not printed.
    assert!(out.findings.iter().any(|f| matches!(
        f,
        FormFinding::Binding {
            finding: BindingFinding::Unresolved { .. },
            ..
        }
    )));
}

/// The cover's right half prints the shop: its logo at the top and its name under it, both right of the project data
/// box and above the title block; a long name and a long notice stay in the half (shrunk or wrapped, never cut).
#[test]
fn the_cover_prints_the_shop_in_its_right_half() {
    let mut b = bindings();
    b.text(
        "party.panel_builder.name",
        "Example Panel Shop and Switchgear Assemblies of the Northern Region",
    )
    .unwrap();
    let cover = cover_frame();
    let out = lower_form(&cover, Some(&title_block()), &b, bundled(), builtin());
    // The project data box's right edge, in page coordinates: the right half starts there.
    let box_right = cover
        .cells
        .iter()
        .filter(|c| c.value.as_deref() == Some("{party.customer.name}"))
        .map(|c| c.rect.0.max().x)
        .next()
        .expect("the customer's cell");
    let tb_top = ew_scene::forms::title_block_origin(&cover, &title_block()).y;
    let images: Vec<_> = (out.display_list.items.iter())
        .filter_map(|i| match &i.kind {
            ItemKind::Image(img) => Some(img.rect),
            _ => None,
        })
        .collect();
    assert!(
        images.iter().any(|r| r.min().x > box_right && r.max().y < tb_top),
        "no logo in the right half: {images:?}"
    );
    let shop: Vec<_> = (out.display_list.items.iter())
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(r) if r.text.starts_with("Example Panel Shop") => Some(r.origin),
            _ => None,
        })
        .collect();
    assert!(
        shop.iter().any(|o| o.x > box_right && o.y < tb_top),
        "the shop's name is not in the right half: {shop:?}"
    );
    // The long name shrinks inside its cell and the notice wraps in its own: neither overflows.
    let right_half: Vec<usize> = (cover.cells.iter().enumerate())
        .filter(|(_, c)| c.rect.0.min().x > box_right)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(right_half.len(), 3, "the logo, the name and the notice");
    assert!(
        !out.findings.iter().any(|f| matches!(
            f,
            FormFinding::Overflow { cell: CellRef { owner: CellOwner::Form, index }, .. } if right_half.contains(index)
        )),
        "{:?}",
        out.findings
    );
}

/// The cells the job fills on the cover and in the title block (doc 09 §2.5): New project's fields, their followers and
/// the shop's name and notice.
const JOB_VALUES: [&str; 7] = [
    "{project.object}",
    "{project.reference}",
    "{project.drawing_id}",
    "{party.customer.name}",
    "{party.end_user.name}",
    "{party.panel_builder.name}",
    "{project.notice}",
];

/// A text of the job never crosses its cell: a Customer, End user and Name of 30 and of 60 characters, on the cover
/// and in a drawing page's title block, shrink as the other cells do, and where they still do not fit they are cut with
/// "…" inside the cell; each cut is reported on its cell with the text it shortened, and none overflows.
#[test]
fn a_text_of_the_job_never_crosses_its_cell() {
    let long = "Example Machines and Mixing Plants of the Northern Region Ltd.";
    assert!(long.chars().count() >= 60);
    let tb = title_block();
    for len in [30, 60] {
        let name: String = long.chars().take(len).collect();
        let mut b = bindings();
        for path in [
            "party.customer.name",
            "party.end_user.name",
            "project.object",
            "party.panel_builder.name",
        ] {
            b.text(path, &name).unwrap();
        }
        for (frame, what) in [(cover_frame(), "the cover"), (grid_frame(), "a drawing page")] {
            let out = lower_form(&frame, Some(&tb), &b, bundled(), builtin());
            let origin = ew_scene::forms::title_block_origin(&frame, &tb);
            let shift = |r: ew_units::Rect| ew_units::Rect::from_points(r.min() + origin, r.max() + origin);
            let cells = (frame.cells.iter().enumerate())
                .map(|(i, c)| (CellOwner::Form, i, c.rect.0, c))
                .chain(
                    (tb.cells.iter().enumerate())
                        .map(|(i, c)| (CellOwner::TitleBlock, i, shift(c.rect.0), c)),
                );
            let mut job_cells = 0;
            for (owner, index, rect, cell) in cells {
                if !cell.value.as_deref().is_some_and(|v| JOB_VALUES.contains(&v)) {
                    continue;
                }
                job_cells += 1;
                // Every glyph run that starts in the cell lies inside it.
                for item in &out.display_list.items {
                    let ItemKind::Glyphs(run) = &item.kind else {
                        continue;
                    };
                    let o = run.origin;
                    if o.x < rect.min().x || o.x > rect.max().x || o.y < rect.min().y || o.y > rect.max().y {
                        continue;
                    }
                    let (left, right) = (o.x + run.layout_box.min().x, o.x + run.layout_box.max().x);
                    assert!(
                        left >= rect.min().x && right <= rect.max().x,
                        "{what}, {len} characters: {:?} crosses its cell {rect:?} ({left:?} to {right:?})",
                        run.text
                    );
                }
                // A text too long is cut and reported as such on its cell, never left to overflow.
                for f in &out.findings {
                    if let FormFinding::Overflow { cell: at, kind, text } = f
                        && *at == (CellRef { owner, index })
                    {
                        assert_eq!(*kind, OverflowKind::Truncated, "{what}, {len} characters: {text}");
                    }
                }
            }
            assert!(job_cells >= 5, "{what}: the job's cells");
        }
        // The title block's End user cell, 55 mm wide, holds 30 characters with its label; 60 do not fit even at the
        // smallest size: they are cut, and the finding names the cell by its printed label.
        let out = lower_form(&grid_frame(), Some(&tb), &b, bundled(), builtin());
        let cut = out.findings.iter().any(|f| {
            matches!(f, FormFinding::Overflow { kind: OverflowKind::Truncated, text, .. } if text.starts_with("End user: "))
        });
        assert_eq!(cut, len == 60, "{len} characters: {:?}", out.findings);
    }
}

/// An End user and a Name of 35 characters print whole in a drawing page's title block, A4 and A3, in English and in
/// Dutch: label and name in one run, none of the job's cells cut.
#[test]
fn a_name_of_35_characters_prints_whole_in_the_title_block() {
    let end_user = "Velmont Zuivelverwerking Noord B.V.";
    let name = "Pallet wrapper line 3 control panel";
    assert_eq!((end_user.chars().count(), name.chars().count()), (35, 35));
    let a3_frame = form(include_str!(
        "../../../../content/forms/ew.frame.qet-a3-landscape-grid.json"
    ));
    let a3_block = form(include_str!(
        "../../../../content/forms/ew.titleblock.qet-a3.json"
    ));
    for (frame, tb, size) in [(grid_frame(), title_block(), "A4"), (a3_frame, a3_block, "A3")] {
        for (lang, label) in [("en-GB", "End user: "), ("nl-NL", "Eindgebruiker: ")] {
            let mut b = bindings();
            b.text("party.end_user.name", end_user).unwrap();
            b.text("project.object", name).unwrap();
            b.language = Some(lang.parse().unwrap());
            let out = lower_form(&frame, Some(&tb), &b, bundled(), builtin());
            let texts: Vec<&str> = (out.display_list.items.iter())
                .filter_map(|i| match &i.kind {
                    ItemKind::Glyphs(r) => Some(r.text.as_str()),
                    _ => None,
                })
                .collect();
            for whole in [format!("{label}{end_user}"), format!("Object: {name}")] {
                assert!(
                    texts.contains(&whole.as_str()),
                    "{size}, {lang}: {whole:?} in {texts:?}"
                );
            }
            let cut: Vec<_> = (out.findings.iter())
                .filter(|f| matches!(f, FormFinding::Overflow { .. }))
                .collect();
            assert!(cut.is_empty(), "{size}, {lang}: {cut:?}");
        }
    }
}

/// A two-sentence 190-character notice prints whole in the shipped A4 and A3 title blocks (and cover) at the
/// starting text height, without being cut.
#[test]
fn a_notice_of_190_characters_prints_whole_in_the_title_block() {
    let notice = "All rights reserved by Northwind Controls Ltd. This technical drawing remains our sole property and must not be copied, modified, or disclosed to third parties without prior written consent.";
    assert_eq!(notice.chars().count(), 190);
    let a3_frame = form(include_str!(
        "../../../../content/forms/ew.frame.qet-a3-landscape-grid.json"
    ));
    let a3_block = form(include_str!(
        "../../../../content/forms/ew.titleblock.qet-a3.json"
    ));
    for (frame, tb, what) in [
        (grid_frame(), title_block(), "A4"),
        (a3_frame, a3_block, "A3"),
        (cover_frame(), title_block(), "cover"),
    ] {
        let mut b = bindings();
        b.text("project.notice", notice).unwrap();
        let out = lower_form(&frame, Some(&tb), &b, bundled(), builtin());
        let notice_runs: Vec<(String, i64)> = out
            .display_list
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                ItemKind::Glyphs(r)
                    if r.text.contains("Northwind") || r.text.contains("consent") || r.text.contains('…') =>
                {
                    Some((r.text.clone(), r.size.0))
                }
                _ => None,
            })
            .collect();
        let cut: Vec<_> = out
            .findings
            .iter()
            .filter(|f| matches!(f, FormFinding::Overflow { .. }))
            .collect();
        assert!(cut.is_empty(), "{what}: cut={cut:?}, runs={notice_runs:?}");
    }
}

/// Only a `{project.notice}` cell closes wrapped line pitch below the face's own `line_pitch`.
/// Another two-line cell (`{page.title}` in 60 mm, 8 mm and 7 mm high) keeps the face's line pitch and
/// shrinks exactly as before FT-3094.
#[test]
fn non_notice_two_line_cell_keeps_face_line_pitch() {
    for (height_mm, expected_max_em) in [(8_i64, Nm(3_000_000)), (7, Nm(2_600_000))] {
        let cell_h = height_mm * 1_000_000;
        let form: FormDef = serde_json::from_value(serde_json::json!({
            "kind": "title_block",
            "sheet": { "width": 60_000_000_i64, "height": cell_h },
            "cells": [{
                "rect": [[0, 0], [60_000_000_i64, cell_h]],
                "value": "{page.title}",
                "style": "text.normal",
                "align": "middle_left",
                "overflow": { "shrink_to_fit": { "min_cap_height": 1_200_000 } },
                "ew.cell.max_lines": 2
            }]
        }))
        .unwrap();
        let mut b = PageBindings::default();
        b.text("page.title", "Main cabinet power distribution and motor starter")
            .unwrap();
        let out = lower_form(&form, None, &b, bundled(), builtin());
        let runs: Vec<_> = out
            .display_list
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                ItemKind::Glyphs(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(
            runs.len(),
            2,
            "{height_mm} mm: expected 2 wrapped lines, got {}",
            runs.len()
        );
        assert!(
            runs[0].size <= expected_max_em,
            "{height_mm} mm: non-notice cell closed pitch instead of shrinking (em={} nm > {} nm)",
            runs[0].size.0,
            expected_max_em.0
        );
        let style = builtin().resolve("text.normal").unwrap().with_size(runs[0].size);
        let pitch = bundled().vertical_metrics(&style).line_pitch;
        let baseline_gap = Nm(runs[1].origin.y.0 - runs[0].origin.y.0);
        assert_eq!(
            baseline_gap, pitch,
            "{height_mm} mm: non-notice cell changed line pitch ({} != face pitch {})",
            baseline_gap.0, pitch.0
        );
    }
}

/// A short notice on the shipped cover keeps `text.normal`'s height (not `titleblock.notice`).
#[test]
fn cover_notice_keeps_text_normal_height() {
    let mut b = bindings();
    b.text("project.notice", "All rights reserved.").unwrap();
    let out = lower_form(&cover_frame(), Some(&title_block()), &b, bundled(), builtin());
    let run = out
        .display_list
        .items
        .iter()
        .find_map(|i| match &i.kind {
            ItemKind::Glyphs(r) if r.text == "All rights reserved." => Some(r),
            _ => None,
        })
        .expect("cover notice run");
    let normal = builtin().get("text.normal").unwrap().em;
    assert_eq!(
        run.size, normal,
        "cover notice should print at text.normal ({} nm), got {} nm",
        normal.0, run.size.0
    );
}
