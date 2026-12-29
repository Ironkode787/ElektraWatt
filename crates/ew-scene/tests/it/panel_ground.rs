// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ground of a panel page's texts: every text (a tag, a duct's size) is drawn after the lines and holes, on a
//! ground of the paper's colour a little larger than the text, and the lines under it are drawn whole.
//!
//! - `every_text_stands_on_a_paper_ground_over_the_lines_and_holes`: a rail with a horizontal and a turned label, a
//!   fixing hole under the turned one, a duct with its size and a hole under it, a note of the page beside a tag:
//!   the carriers are whole, each text comes after the ground that holds it, every ground before every text, the
//!   note's too, so that no ground covers it.
//! - `end_brackets_draw_after_the_footprints_in_their_pen`: the brackets are rectangles in the footprints'
//!   pen after the footprints, each with its strip's placement as its entity.

use ew_dl::{Brush, DisplayList, EntityRef, ItemKind, Layer, Path, PathEl, Pen, Stroke};
use ew_ids::{Id, Uuid};
use ew_scene::page::{PageKind, PageView, page_display_list};
use ew_scene::panel::{
    BracketDraw, CarrierDraw, FeatureDraw, LAYOUT_LABEL_STYLE, LabelFit, PanelLabel, PanelView, PlacedLabel,
    PlacementDraw, Projection, place_label,
};
use ew_schema::Scale;
use ew_text::{builtin, bundled};
use ew_units::{Nm, Pt2, Rect};

use crate::common::blank_page;

/// A surface point in millimetres.
fn mm(x: f64, y: f64) -> Pt2 {
    Pt2::new(Nm((x * 1e6).round() as i64), Nm((y * 1e6).round() as i64))
}

const RAIL: u128 = 0x51;
const WIDE: u128 = 0x61;
const NARROW: u128 = 0x62;
const DUCT: u128 = 0x52;

/// The projection: 1:10 from the datum (10, 50) mm on a frame without a sheet map.
fn projection() -> Projection {
    Projection::of(mm(10.0, 50.0), &Scale::OneTo(10))
}

/// A rail 200 × 10 mm (2 × 1 mm on the page) with two placements on it: a 50 × 80 mm footprint whose label "-X1"
/// fits horizontally and an 18 × 90 mm one whose label "-101F1" fits only turned, a fixing hole under it; both labels
/// are taller (across the text) than the rail is on the page, so each crosses both of its long edges and its axis.
/// Above it a duct 200 × 40 mm with its size, a fixing hole on its middle, where the size stands.
fn view(labels: bool) -> PageView {
    let id = |n: u128| Uuid::from_u128(n);
    let wide = Rect::from_points(mm(20.0, -40.0), mm(70.0, 40.0));
    let narrow = Rect::from_points(mm(120.0, -45.0), mm(138.0, 45.0));
    let label = |n: u128, text: &str, footprint: Rect| PanelLabel {
        placement: Id::from_uuid(id(n)),
        text: text.to_owned(),
        footprint,
        shaped: None,
        item: None,
        moved: None,
        outside: false,
    };
    PageView {
        kind: PageKind::Panel,
        grid: ew_units::Grid::MM4,
        panel: Some(PanelView {
            item: Id::from_uuid(id(0x02)),
            projection: projection(),
            surface: None,
            bounds: None,
            carriers: vec![
                CarrierDraw {
                    carrier: Id::from_uuid(id(RAIL)),
                    axis: Some((mm(0.0, 0.0), mm(200.0, 0.0))),
                    outline: vec![Rect::from_points(mm(0.0, -5.0), mm(200.0, 5.0))],
                    duct: None,
                    name: String::new(),
                },
                CarrierDraw {
                    carrier: Id::from_uuid(id(DUCT)),
                    axis: None,
                    outline: vec![Rect::from_points(mm(0.0, 100.0), mm(200.0, 140.0))],
                    duct: Some("40\u{d7}60".to_owned()),
                    name: String::new(),
                },
            ],
            placements: [(WIDE, wide), (NARROW, narrow)]
                .into_iter()
                .map(|(n, footprint)| PlacementDraw {
                    placement: Id::from_uuid(id(n)),
                    footprint,
                    unknown: false,
                    outline: Vec::new(),
                    round: false,
                    not_fitted: false,
                })
                .collect(),
            brackets: Vec::new(),
            labels: if labels {
                vec![label(WIDE, "-X1", wide), label(NARROW, "-101F1", narrow)]
            } else {
                Vec::new()
            },
            show: ew_scene::panel::LabelShow::Tags,
            linked: false,
            behind: Vec::new(),
            features: [mm(129.0, 0.0), mm(100.0, 120.0)]
                .into_iter()
                .map(|at| FeatureDraw {
                    at,
                    size: (Nm(5_000_000), Nm(5_000_000)),
                    round: true,
                    hidden: false,
                    entity: None,
                    gland: None,
                })
                .collect(),
        }),
        ..blank_page(0x01)
    }
}

fn layer(v: &PageView, l: Layer) -> DisplayList {
    page_display_list(v, l, bundled(), builtin()).list
}

/// The placed label of `text` on the footprint `fp` (surface frame), as the scene places it.
fn placed(text: &str, fp: Rect) -> PlacedLabel {
    let style = builtin().resolve(LAYOUT_LABEL_STYLE).expect("the label style");
    let shaped = bundled().shape(text, &style, None);
    place_label(
        bundled(),
        &style,
        text,
        &shaped,
        projection().rect(fp).expect("in range"),
        None,
    )
}

/// Every text of the page stands on a ground of the paper's colour drawn after the lines and holes under it: the
/// carriers are drawn whole (a rail's outline one closed rectangle, its axis one line), the labels layer, painted after
/// the holes, draws every ground first and each text over a ground that holds it whole, the duct's size among them. The
/// duct's size stands beside the hole in the duct's middle, never over it; the turned tag fills its narrow footprint
/// and has no place clear of the hole there, so it keeps its own.
#[test]
fn every_text_stands_on_a_paper_ground_over_the_lines_and_holes() {
    let mut v = view(true);
    // A note of the page whose start stands in the ground of -X1 (its ink about 13 to 16 mm across, at 50 mm down).
    let note: ew_schema::PageItem = serde_json::from_value(serde_json::json!({
        "id": Uuid::from_u128(0x71).hyphenated().to_string(),
        "page": Uuid::from_u128(0x01).hyphenated().to_string(),
        "kind": {"free_text": {"text": "spare", "at": [15_800_000, 50_600_000], "align": "left"}},
    }))
    .expect("a free text");
    v.items = vec![ew_scene::items::ItemView {
        item: std::sync::Arc::new(note),
        text: "spare".to_owned(),
        shown: true,
        asset: None,
        cable: None,
    }];
    let wide = placed("-X1", Rect::from_points(mm(20.0, -40.0), mm(70.0, 40.0)));
    let narrow = placed("-101F1", Rect::from_points(mm(120.0, -45.0), mm(138.0, 45.0)));
    assert_eq!((wide.fit, narrow.fit), (LabelFit::Horizontal, LabelFit::Turned));

    let p = projection();
    let whole: Vec<Vec<PathEl>> = vec![
        Path::rect(
            p.rect(Rect::from_points(mm(0.0, -5.0), mm(200.0, 5.0)))
                .expect("in range"),
        )
        .els,
        Path::line(
            p.point(mm(0.0, 0.0)).expect("in range"),
            p.point(mm(200.0, 0.0)).expect("in range"),
        )
        .els,
        Path::rect(
            p.rect(Rect::from_points(mm(0.0, 100.0), mm(200.0, 140.0)))
                .expect("in range"),
        )
        .els,
    ];
    let carriers: Vec<Vec<PathEl>> = layer(&v, Layer::Carriers)
        .items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Path(p) => p.path.els.clone(),
            other => panic!("a carrier draws paths, no text: {other:?}"),
        })
        .collect();
    assert_eq!(carriers, whole, "the carriers are whole");

    // The labels come after the holes.
    let at = |l: Layer| Layer::PANEL.iter().position(|x| *x == l);
    assert!(at(Layer::Features) < at(Layer::Labels));
    let labels = layer(&v, Layer::Labels);
    let grounds: Vec<(usize, Rect)> = labels
        .items
        .iter()
        .enumerate()
        .filter_map(|(k, i)| match &i.kind {
            ItemKind::Path(p) if p.fill == Some(Brush::Paper) && p.stroke.is_none() => {
                Some((k, p.path.bounds()?))
            }
            _ => None,
        })
        .collect();
    let texts: Vec<(usize, String, Rect)> = labels
        .items
        .iter()
        .enumerate()
        .filter_map(|(k, i)| match &i.kind {
            ItemKind::Glyphs(r) => Some((
                k,
                r.text.clone(),
                Rect::from_points(r.to_parent(r.layout_box.min()), r.to_parent(r.layout_box.max())),
            )),
            _ => None,
        })
        .collect();
    let names: Vec<&str> = texts.iter().map(|(_, s, _)| s.as_str()).collect();
    assert_eq!(names, ["spare", "40\u{d7}60", "-X1", "-101F1"]);
    let first_text = texts.iter().map(|(k, _, _)| *k).min().expect("texts");
    assert!(
        grounds.iter().all(|(k, _)| *k < first_text),
        "every ground before every text"
    );
    let holds = |r: Rect, inner: Rect| {
        r.min().x <= inner.min().x
            && r.min().y <= inner.min().y
            && r.max().x >= inner.max().x
            && r.max().y >= inner.max().y
    };
    // The note has no ground of its own; no ground covers it, as every ground comes before it.
    for (_, text, ink) in texts.iter().filter(|(_, t, _)| t != "spare") {
        // The glyphs' box spans the ascent to the descent; the ground holds the text's advance at its middle.
        let mid = Pt2::new(
            Nm((ink.min().x.0 + ink.max().x.0) / 2),
            Nm((ink.min().y.0 + ink.max().y.0) / 2),
        );
        let dot = Rect::from_points(mid, mid);
        assert!(grounds.iter().any(|(_, g)| holds(*g, dot)), "{text} on a ground");
    }
    let ground_rects: Vec<Rect> = grounds.iter().map(|(_, g)| *g).collect();
    for k in [wide.knockout, narrow.knockout] {
        assert!(
            ground_rects.iter().any(|g| holds(*g, k)),
            "a ground holds the knockout box {k:?}"
        );
    }
    let hole = |x: f64, y: f64| {
        let c = p.point(mm(x, y)).expect("in range");
        Rect::from_points(c, c)
    };
    assert!(
        holds(narrow.knockout, hole(129.0, 0.0)),
        "a hole in the middle of -101F1"
    );
    assert!(
        !ground_rects.iter().any(|g| holds(*g, hole(100.0, 120.0))),
        "the duct's size over the hole"
    );
    // A ground names no entity: a click and a band select by the texts and lines, as without it.
    assert!(grounds.iter().all(|(k, _)| labels.items[*k].entity.is_none()));
}

/// A ground stays inside the frame's drawing area (on a page without a frame, the page), so that it never covers a text
/// of the frame: a tag that crosses the page's top edge has its ground cut there.
#[test]
fn a_ground_stays_inside_the_drawing_area() {
    let mut v = view(true);
    // 50 × 60 mm, 5 × 6 mm on the page, its middle on the page's top edge.
    let top = Rect::from_points(mm(20.0, 470.0), mm(70.0, 530.0));
    let panel = v.panel.as_mut().expect("a surface view");
    panel.placements.push(PlacementDraw {
        placement: Id::from_uuid(Uuid::from_u128(0x63)),
        footprint: top,
        unknown: false,
        outline: Vec::new(),
        round: false,
        not_fitted: false,
    });
    panel.labels.push(PanelLabel {
        placement: Id::from_uuid(Uuid::from_u128(0x63)),
        text: "-X9".to_owned(),
        footprint: top,
        shaped: None,
        item: None,
        moved: None,
        outside: false,
    });
    let grounds: Vec<Rect> = layer(&v, Layer::Labels)
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) if p.fill == Some(Brush::Paper) => p.path.bounds(),
            _ => None,
        })
        .collect();
    assert!(grounds.iter().all(|g| g.min().y >= Nm::ZERO), "{grounds:?}");
    assert!(
        grounds.iter().any(|g| g.min().y == Nm::ZERO),
        "the tag's ground cut at the edge: {grounds:?}"
    );
}

#[test]
fn end_brackets_draw_after_the_footprints_in_their_pen() {
    let mut v = view(false);
    let brackets = [
        Rect::from_points(mm(70.0, -40.0), mm(80.0, 40.0)),
        Rect::from_points(mm(10.0, -40.0), mm(20.0, 40.0)),
    ];
    if let Some(panel) = v.panel.as_mut() {
        panel.brackets = brackets
            .iter()
            .map(|r| BracketDraw {
                placement: Id::from_uuid(Uuid::from_u128(WIDE)),
                rect: *r,
            })
            .collect();
    }
    let p = projection();
    let list = layer(&v, Layer::Placements);
    let drawn: Vec<(Vec<PathEl>, Option<Stroke>, Option<EntityRef>)> = list
        .items
        .iter()
        .map(|i| match &i.kind {
            ItemKind::Path(path) => (path.path.els.clone(), path.stroke.clone(), i.entity),
            other => panic!("the placements layer draws paths: {other:?}"),
        })
        .collect();
    let rect = |r: Rect| Path::rect(p.rect(r).expect("in range")).els;
    let wide = Some(EntityRef(Uuid::from_u128(WIDE)));
    let narrow = Some(EntityRef(Uuid::from_u128(NARROW)));
    let pen = Some(Stroke::pen(Pen::P026));
    assert_eq!(
        drawn,
        vec![
            (
                rect(Rect::from_points(mm(20.0, -40.0), mm(70.0, 40.0))),
                pen.clone(),
                wide
            ),
            (
                rect(Rect::from_points(mm(120.0, -45.0), mm(138.0, 45.0))),
                pen.clone(),
                narrow
            ),
            // the brackets after the footprints, by placement then position
            (rect(brackets[1]), pen.clone(), wide),
            (rect(brackets[0]), pen, wide),
        ]
    );
}

/// A rail and a duct print their name, the one of the lists: the duct before its size, or alone where its length does not
/// hold both; the rail in the middle of its longest stretch free of devices and holes, across the rail where that
/// stretch is shorter than the name.
#[test]
fn rails_and_ducts_print_their_name() {
    // The texts of the layer that name a carrier: its bounds and what it prints.
    let names = |v: &PageView| -> Vec<(u128, String, Rect)> {
        layer(v, Layer::Labels)
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                ItemKind::Glyphs(t) => {
                    let quad = t.layout_quad();
                    let (a, b) = (quad.first()?, quad.get(2)?);
                    let corner = |f: fn(i64, i64) -> i64| Pt2::new(Nm(f(a.x.0, b.x.0)), Nm(f(a.y.0, b.y.0)));
                    let bounds = Rect::from_points(corner(i64::min), corner(i64::max));
                    Some((i.entity?.0.as_u128(), t.text.to_string(), bounds))
                }
                _ => None,
            })
            .filter(|(e, ..)| [RAIL, DUCT].contains(e))
            .collect()
    };
    let mut v = view(true);
    let panel = v.panel.as_mut().expect("a surface view");
    panel.carriers[0].name = "Rail 1".to_owned();
    panel.carriers[1].name = "Duct 5".to_owned();
    let p = panel.projection;
    let on_page = |r: Rect| p.rect(r).expect("on the page");
    let rail = on_page(panel.carriers[0].outline[0]);
    let devices: Vec<Rect> = panel.labels.iter().map(|l| on_page(l.footprint)).collect();
    let found = names(&v);
    let [(RAIL, one, at), (DUCT, five, _)] = &found[..] else {
        panic!("a name each: {found:?}");
    };
    assert_eq!((one.as_str(), five.as_str()), ("Rail 1", "Duct 5 40×60"));
    let middle = |r: Rect| (r.min().y.0 + r.max().y.0) / 2;
    assert!((middle(*at) - middle(rail)).abs() < 500_000, "on the rail");
    for d in &devices {
        assert!(
            at.max().x <= d.min().x || at.min().x >= d.max().x,
            "Rail 1 at {at:?} on the device at {d:?}"
        );
    }
    let panel = v.panel.as_mut().expect("a surface view");
    panel.carriers[1].outline = vec![Rect::from_points(mm(0.0, 100.0), mm(100.0, 140.0))];
    assert_eq!(names(&v)[1].1, "Duct 5", "no room for the size");
}
