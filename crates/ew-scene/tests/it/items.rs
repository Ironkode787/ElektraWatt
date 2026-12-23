// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page items and structure boxes drawn: graphics and box outlines in the symbols layer,
//! free texts, wire-marker groups and captions in the labels layer, each tagged with its entity, in ID order, and a
//! page without items unchanged; the image item in the symbols layer.

use std::sync::Arc;

use ew_dl::{Brush, EntityRef, ItemKind, Layer};
use ew_ids::Uuid;
use ew_scene::items::{DASH_DOT, DOTTED, ItemView, StructureBoxView};
use ew_scene::page::{PageView, page_display_list, page_scene, wire_stroke};
use ew_schema::{PageItem, StructureBox};
use ew_text::{builtin, bundled};
use ew_units::{Grid, Nm};
use serde_json::{Value, json};

use crate::common::blank_page;

const PAGE: u128 = 0x100;

fn uuid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

fn item(n: u128, kind: Value, text: &str, shown: bool) -> ItemView {
    let item: PageItem =
        serde_json::from_value(json!({"id": uuid(n), "page": uuid(PAGE), "kind": kind})).unwrap();
    ItemView {
        item: Arc::new(item),
        text: text.to_owned(),
        shown,
        asset: None,
        cable: None,
    }
}

/// An image page item over `[[0, 0], [40 mm, 10 mm]]` of the asset with the hash byte `sha`, its asset reference
/// as the page query would find it.
fn image_item(n: u128, sha: u8, held: Option<ew_schema::AssetFormat>) -> ItemView {
    let hash = ew_schema::Sha256([sha; 32]);
    let mut v = item(
        n,
        json!({"image": {"asset": hash.to_string(), "rect": [[0, 0], [40_000_000, 10_000_000]]}}),
        "",
        false,
    );
    v.asset = held.map(|format| ew_schema::AssetRef {
        sha256: hash,
        format,
        size: Some((40, 10)),
    });
    v
}

fn sbox(n: u128, style: &str, caption: &str) -> StructureBoxView {
    let b: StructureBox = serde_json::from_value(json!({
        "id": uuid(n), "page": uuid(PAGE), "style": style, "assigns": {},
        "outline": [[20_000_000, 40_000_000], [80_000_000, 40_000_000], [80_000_000, 60_000_000], [20_000_000, 60_000_000]],
    }))
    .unwrap();
    StructureBoxView {
        sbox: Arc::new(b),
        caption: caption.to_owned(),
    }
}

fn view(items: Vec<ItemView>, structure_boxes: Vec<StructureBoxView>) -> PageView {
    PageView {
        items,
        structure_boxes,
        ..blank_page(PAGE)
    }
}

fn entity(n: u128) -> Option<EntityRef> {
    Some(EntityRef(Uuid::from_u128(n)))
}

fn sample() -> PageView {
    view(
        vec![
            item(
                0x12,
                json!({"graphic": {"shape": {"rect": {"min": [0, 0], "max": [10_000_000, 5_000_000]}}, "fill": true}}),
                "",
                false,
            ),
            item(
                0x11,
                json!({"graphic": {"shape": {"line": {"a": [0, 0], "b": [10_000_000, 0]}}, "stroke": {"width": 500_000}, "dash": "dashed"}}),
                "",
                false,
            ),
            item(
                0x13,
                json!({"free_text": {"text": "40x60", "at": [50_800_000, 30_480_000], "angle": 180_000, "align": "right"}}),
                "40x60",
                true,
            ),
            item(
                0x14,
                json!({"wire_marker": {"connections": [uuid(0x99)], "at": [90_000_000, 24_000_000], "angle": 90_000, "fields": ["csa", "colour"]}}),
                "2.5 BK BU",
                true,
            ),
            item(
                0x15,
                json!({"wire_marker": {"connections": [uuid(0x98)], "at": [90_000_000, 34_000_000], "fields": ["csa", "colour"]}}),
                "1.5 DBU",
                false,
            ),
            item(0x16, json!({"macro_box": {"key": "m"}}), "", false),
        ],
        vec![
            sbox(0x21, "dash_dot", "External Connection (+J-E-206 / JE-N1000-03)"),
            sbox(0x20, "dotted", ""),
        ],
    )
}

/// Graphics in ID order with their stroke, dash and fill, then the box outlines with their dash patterns; each tagged
/// with its record.
#[test]
fn graphics_and_box_outlines_are_drawn_in_the_symbols_layer() {
    let l = page_display_list(&sample(), Layer::Symbols, bundled(), builtin());
    let paths: Vec<_> = l
        .list
        .items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Path(p) => (i.entity, p.stroke.clone(), p.fill),
            other => panic!("a path, not {other:?}"),
        })
        .collect();
    assert_eq!(
        paths.len(),
        4,
        "two graphics and two boxes; the unknown variant draws nothing"
    );
    // The line: its own width, dashed 4:2.
    assert_eq!(paths[0].0, entity(0x11));
    let line = paths[0].1.as_ref().unwrap();
    assert_eq!(line.width, Nm(500_000));
    assert_eq!(
        line.dash.as_ref().map(|d| d.segments.clone()),
        Some(vec![Nm(2_000_000), Nm(1_000_000)])
    );
    // The filled rectangle in the page's wire stroke.
    assert_eq!(paths[1].0, entity(0x12));
    assert_eq!(
        paths[1].1.as_ref().unwrap().width,
        wire_stroke(Grid::QET_10PX).width
    );
    assert_eq!(paths[1].2, Some(Brush::BLACK));
    // The boxes by ID: dotted, then dash-dot, in the wire stroke width.
    assert_eq!(paths[2].0, entity(0x20));
    assert_eq!(
        paths[2].1.as_ref().unwrap().dash.as_ref().unwrap().segments,
        DOTTED.to_vec()
    );
    assert_eq!(paths[3].0, entity(0x21));
    assert_eq!(
        paths[3].1.as_ref().unwrap().dash.as_ref().unwrap().segments,
        DASH_DOT.to_vec()
    );
    assert_eq!(
        paths[3].1.as_ref().unwrap().width,
        wire_stroke(Grid::QET_10PX).width
    );
}

/// The free text, the shown marker group (its line and text) and the caption are drawn in the labels layer; the hidden
/// group and the empty caption draw nothing.
#[test]
fn texts_markers_and_captions_are_drawn_in_the_labels_layer() {
    let l = page_display_list(&sample(), Layer::Labels, bundled(), builtin());
    assert!(l.findings.is_empty(), "{:?}", l.findings);
    let entities: Vec<Option<EntityRef>> = l.list.items.iter().map(|i| i.entity).collect();
    assert!(entities.contains(&entity(0x13)), "the free text");
    assert!(entities.contains(&entity(0x14)), "the shown marker group");
    assert!(
        !entities.contains(&entity(0x15)),
        "a group none of whose wires shows a marker"
    );
    assert!(entities.contains(&entity(0x21)), "the caption");
    assert!(
        !entities.contains(&entity(0x20)),
        "an empty caption prints nothing"
    );
    let marker = l
        .list
        .items
        .iter()
        .find(|i| i.entity == entity(0x14) && matches!(i.kind, ItemKind::Path(_)));
    assert!(marker.is_some(), "the marker's line across its wires");
    // Text items carry the texts.
    let texts: Vec<String> = l
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(run) => Some(run.text.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "40x60"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "2.5 BK BU"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.starts_with("External Connection")),
        "{texts:?}"
    );
}

/// A cable mark's tag stands after its line (docs/design/06a-drafting.md §5.2: the type before the row of
/// ticks, the tag after it) unless it would lie on another text there; then before the line, whatever order the items
/// come in.
#[test]
fn a_cable_marks_tag_keeps_clear_of_a_text_after_its_line() {
    let mark = |n: u128| {
        let mut iv = item(
            n,
            json!({"wire_marker": {"connections": [], "at": [100_000_000, 60_000_000], "fields": ["csa"]}}),
            "",
            true,
        );
        iv.cable = Some(ew_derive::CableMark {
            tag: "-1W1".to_owned(),
            kind: "3G1.5".to_owned(),
            cores: Vec::new(),
        });
        iv
    };
    // The leftmost point of the tag's text.
    let tag_left = |v: &PageView| {
        let l = page_display_list(v, Layer::Labels, bundled(), builtin());
        l.list
            .items
            .iter()
            .find_map(|i| match &i.kind {
                ItemKind::Glyphs(run) if run.text == "-1W1" => run.bound_points().map(|p| p.x).min(),
                _ => None,
            })
            .expect("the tag")
    };
    assert!(
        tag_left(&view(vec![mark(0x31)], Vec::new())) > Nm(100_000_000),
        "after the line"
    );
    // A text that starts where the tag would stand.
    let text = item(
        0x32,
        json!({"free_text": {"text": "CONTROL CIRCUIT", "at": [102_000_000, 60_000_000], "align": "left"}}),
        "CONTROL CIRCUIT",
        true,
    );
    let moved = tag_left(&view(vec![mark(0x31), text.clone()], Vec::new()));
    assert!(moved < Nm(100_000_000), "before the line: {moved:?}");
    assert_eq!(tag_left(&view(vec![text, mark(0x31)], Vec::new())), moved);
}

/// The order of the view's items does not change a display list, and a page without items draws what it drew
/// before (no item in either layer).
#[test]
fn items_are_drawn_in_id_order_and_an_empty_page_is_unchanged() {
    let a = sample();
    let mut b = sample();
    b.items.reverse();
    b.structure_boxes.reverse();
    for layer in [Layer::Symbols, Layer::Labels] {
        assert_eq!(
            page_display_list(&a, layer, bundled(), builtin()),
            page_display_list(&b, layer, bundled(), builtin())
        );
    }
    let empty = view(Vec::new(), Vec::new());
    let scene = page_scene(&empty, bundled(), builtin());
    assert!(scene.layers.iter().all(|(_, l)| l.is_empty()));
}

/// An image item is drawn in the symbols layer as an image item without bytes, tagged with its record, in ID order
/// with the graphics: an SVG asset as an SVG image (the export job turns it into vector paths), a PNG as a PNG, and
/// an asset the project does not hold as a PNG (the export reports its missing bytes).
#[test]
fn an_image_item_is_drawn_in_the_symbols_layer_without_bytes() {
    use ew_schema::AssetFormat;
    let v = view(
        vec![
            image_item(0x32, 3, None),
            image_item(0x30, 1, Some(AssetFormat::Svg)),
            image_item(0x31, 2, Some(AssetFormat::Png)),
            image_item(0x33, 4, Some(AssetFormat::Jpeg)),
        ],
        Vec::new(),
    );
    let l = page_display_list(&v, Layer::Symbols, bundled(), builtin());
    let images: Vec<_> = l
        .list
        .items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Image(img) => (
                i.entity,
                img.image.sha256[0],
                img.image.format,
                img.image.bytes.len(),
                img.rect,
            ),
            other => panic!("an image, not {other:?}"),
        })
        .collect();
    let rect = ew_units::Rect::from_points(
        ew_units::Pt2::new(Nm(0), Nm(0)),
        ew_units::Pt2::new(Nm(40_000_000), Nm(10_000_000)),
    );
    assert_eq!(
        images,
        vec![
            (entity(0x30), 1, ew_dl::ImageFormat::Svg, 0, rect),
            (entity(0x31), 2, ew_dl::ImageFormat::Png, 0, rect),
            (entity(0x32), 3, ew_dl::ImageFormat::Png, 0, rect),
            (entity(0x33), 4, ew_dl::ImageFormat::Jpeg, 0, rect),
        ]
    );
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());
    assert!(labels.list.items.is_empty(), "an image has no label");
}

/// Tight-pitch horizontal cable mark rotates core names 90°, staggers them above/below the bar with no overlap,
/// emits wire knockouts for the core labels, and keeps core text boxes out of the draft `Mark.line`.
#[test]
fn tight_pitch_cable_mark_rotates_core_names_emits_knockouts_and_excludes_from_mark_line() {
    use ew_scene::page::{ConnectionView, JunctionView};
    use ew_schema::{Connection, Junction};
    use ew_units::{Angle2, Pt2, Rect};

    let step = Grid::QET_10PX.at(1).expect("step").0; // 2_645_833 nm (tight 1-step pitch)
    let x0 = Grid::QET_10PX.at(30).unwrap().0;
    let y_bar = Grid::QET_10PX.at(20).unwrap().0;
    let y_top = Grid::QET_10PX.at(10).unwrap().0;
    let y_bot = Grid::QET_10PX.at(30).unwrap().0;

    let mut conns = Vec::new();
    let mut junctions = Vec::new();
    let mut cores = Vec::new();
    for (i, name) in ["BK", "BU", "GNYE"].into_iter().enumerate() {
        let cid = 0x51 + i as u128;
        let ja = 0x60 + i as u128;
        let jb = 0x70 + i as u128;
        let x = x0 + (i as i64) * step;
        for (jid, y) in [(ja, y_top), (jb, y_bot)] {
            let j: Junction = serde_json::from_value(json!({
                "id": uuid(jid), "page": uuid(PAGE), "at": [x, y], "style": "dot", "sequence": [uuid(cid)],
            }))
            .unwrap();
            junctions.push(JunctionView {
                junction: Arc::new(j),
                symbol: None,
            });
        }
        let c: Connection = serde_json::from_value(json!({
            "id": uuid(cid),
            "page": uuid(PAGE),
            "a": {"junction": uuid(ja)},
            "b": {"junction": uuid(jb)},
            "route": [[x, y_top], [x, y_bot]],
        }))
        .unwrap();
        conns.push(ConnectionView {
            connection: Arc::new(c),
            marker: None,
            number: None,
            joint: false,
        });
        cores.push((ew_ids::Id::from_uuid(Uuid::from_u128(cid)), name.to_owned()));
    }

    let mut iv = item(
        0x41,
        json!({"wire_marker": {"connections": [uuid(0x51), uuid(0x52), uuid(0x53)], "at": [x0 + step, y_bar], "fields": []}}),
        "",
        true,
    );
    iv.cable = Some(ew_derive::CableMark {
        tag: "-1W1".to_owned(),
        kind: "3G1.5".to_owned(),
        cores,
    });
    let v = PageView {
        connections: conns,
        junctions,
        items: vec![iv],
        ..blank_page(PAGE)
    };
    let labels = page_display_list(&v, Layer::Labels, bundled(), builtin());

    let core_runs: Vec<_> = labels
        .list
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Glyphs(run) if ["BK", "BU", "GNYE"].contains(&run.text.as_str()) => Some(run),
            _ => None,
        })
        .collect();
    assert_eq!(core_runs.len(), 3, "all three core names drawn");
    for run in &core_runs {
        assert_eq!(
            run.transform.angle,
            Angle2(90_000),
            "tight-pitch core {} rotated 90°",
            run.text
        );
    }
    // Staggered above/below bar: BK and GNYE above (max.y < y_bar), BU below (min.y > y_bar), and pairwise disjoint.
    let boxes: Vec<(&str, Rect)> = core_runs
        .iter()
        .map(|run| {
            let b = run
                .layout_quad()
                .into_iter()
                .map(Rect::from_point)
                .reduce(Rect::union)
                .unwrap();
            (run.text.as_str(), b)
        })
        .collect();
    let box_of = |name: &str| boxes.iter().find(|(n, _)| *n == name).unwrap().1;
    assert!(box_of("BK").max().y < Nm(y_bar), "BK above bar");
    assert!(box_of("BU").min().y > Nm(y_bar), "BU below bar");
    assert!(box_of("GNYE").max().y < Nm(y_bar), "GNYE above bar");
    for (i, (na, a)) in boxes.iter().enumerate() {
        for (nb, b) in &boxes[i + 1..] {
            let disjoint = a.max().x <= b.min().x
                || b.max().x <= a.min().x
                || a.max().y <= b.min().y
                || b.max().y <= a.min().y;
            assert!(disjoint, "core texts {na} and {nb} overlap: {a:?} vs {b:?}");
        }
    }
    // Add a horizontal wire behind BK's rotated label to confirm tight-pitch core labels emit wire knockouts.
    let cross_y = (box_of("BK").min().y.0 + box_of("BK").max().y.0) / 2;
    let mut v_cross = v.clone();
    for (jid, x) in [(0x81u128, x0 - step), (0x82u128, x0 + 4 * step)] {
        let j: Junction = serde_json::from_value(json!({
            "id": uuid(jid), "page": uuid(PAGE), "at": [x, cross_y], "style": "dot", "sequence": [uuid(0x80)],
        }))
        .unwrap();
        v_cross.junctions.push(JunctionView {
            junction: Arc::new(j),
            symbol: None,
        });
    }
    let cross_c: Connection = serde_json::from_value(json!({
        "id": uuid(0x80),
        "page": uuid(PAGE),
        "a": {"junction": uuid(0x81)},
        "b": {"junction": uuid(0x82)},
        "route": [[x0 - step, cross_y], [x0 + 4 * step, cross_y]],
    }))
    .unwrap();
    v_cross.connections.push(ConnectionView {
        connection: Arc::new(cross_c),
        marker: None,
        number: None,
        joint: false,
    });
    let labels_cross = page_display_list(&v_cross, Layer::Labels, bundled(), builtin());
    assert!(
        !labels_cross.knockouts.is_empty(),
        "tight-pitch core names should emit wire knockouts when a wire passes behind them"
    );
    // Draft Mark.line must stay at bar+tick height (±CABLE_TICK ≈ 8 ticks), not inflated by tall rotated core labels.
    let draft = labels.draft.as_ref().expect("draft page");
    assert_eq!(draft.marks.len(), 1);
    let ticks = ew_scene::ticks::Ticks::of(v.grid);
    let bar_y = ticks.point(Pt2::new(Nm(x0), Nm(y_bar))).0.y;
    assert!(
        (draft.marks[0].line.y0 - bar_y).abs() <= 10 && (draft.marks[0].line.y1 - bar_y).abs() <= 10,
        "Mark.line inflated by core texts: {:?} vs bar_y={bar_y}",
        draft.marks[0].line
    );
}
