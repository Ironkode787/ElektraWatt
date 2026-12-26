// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One drawn path: the path the page scene draws a wire
//! along is the path `ew_derive::drawn_path` gives, which EW-TERM-006 and normaliser 7 read: the stored route. Over
//! the sample project's connections (the wire layer as drawn: every page connection has the router's route, so none is
//! unrouted), and over random ends (a proptest): a connection without a route is unrouted, has no drawn path and is
//! drawn as the straight line between its ends.
//!
//! EW-TERM-006's Messages row and its detail card (which shows the message cell) name the terminal once.

use crate::common;

use ew_api::output::{
    NavKind, NavRole, PageLayer, TableConnection, TableCp, TableEnd, TableJunction, page_layer,
};
use ew_api::{AnyCommand, Session};
use ew_derive::{PageOrder, drawn_path};
use ew_dl::{ItemKind, Layer, PathEl};
use ew_ids::{Id, Uuid};
use ew_scene::route::{RouteEnd, connection_polyline};
use ew_schema::{Connection, Dir4, Page};
use ew_units::{Nm, Pt2, Rect};
use proptest::prelude::*;
use serde_json::json;

fn pts(path: &[Pt2]) -> Vec<(i64, i64)> {
    path.iter().map(|p| (p.x.0, p.y.0)).collect()
}

fn pt(p: (i64, i64)) -> Pt2 {
    Pt2::new(Nm(p.0), Nm(p.1))
}

/// Which ends of `row` land on a `bevel` junction.
pub(crate) fn bevel_ends(row: &TableConnection, junctions: &[TableJunction]) -> (bool, bool) {
    let is_bevel = |end: TableEnd| match end {
        TableEnd::Junction { id } => junctions.iter().any(|j| j.id == id && j.style == "bevel"),
        TableEnd::Cp { .. } => false,
    };
    (is_bevel(row.a), is_bevel(row.b))
}

/// Whether the scene's line `scene` is the path `path` as the scene draws it: the same, or with trimmed bevel
/// junction endpoints (`bevel_ends`), or with one corner cut by the bevel where two wires of one pin part
/// (docs/design/06a-drafting.md §3.4): the corner replaced by a point on the stretch before it and one on the stretch
/// after it, as far from it each (the first left out where it is the point before the corner).
pub(crate) fn drawn_as(path: &[(i64, i64)], scene: &[(i64, i64)], bevel_ends: (bool, bool)) -> bool {
    let on = |p: (i64, i64), a: (i64, i64), b: (i64, i64)| {
        (p.0 == a.0 && a.0 == b.0 && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1))
            || (p.1 == a.1 && a.1 == b.1 && (a.0.min(b.0)..=a.0.max(b.0)).contains(&p.0))
    };
    let far = |a: (i64, i64), b: (i64, i64)| (a.0 - b.0).abs() + (a.1 - b.1).abs();
    let mut norm = scene.to_vec();
    if bevel_ends.0
        && path.len() >= 2
        && !norm.is_empty()
        && norm[0] != path[0]
        && on(norm[0], path[0], path[1])
        && far(norm[0], path[0]) <= 1_322_917
    {
        if norm[0] == path[1] {
            norm.insert(0, path[0]);
        } else {
            norm[0] = path[0];
        }
    }
    if bevel_ends.1 && path.len() >= 2 && !norm.is_empty() {
        let last_p = path.len() - 1;
        let last_n = norm.len() - 1;
        if norm[last_n] != path[last_p]
            && on(norm[last_n], path[last_p], path[last_p - 1])
            && far(norm[last_n], path[last_p]) <= 1_322_917
        {
            if norm[last_n] == path[last_p - 1] {
                norm.push(path[last_p]);
            } else {
                norm[last_n] = path[last_p];
            }
        }
    }
    let scene = norm.as_slice();
    if path == scene {
        return true;
    }
    (1..path.len().saturating_sub(1)).any(|k| {
        let (head, x, rest) = (&path[..k], path[k], &path[k + 1..]);
        if scene.len() < head.len() + rest.len() + 1
            || scene[..head.len()] != *head
            || scene[scene.len() - rest.len()..] != *rest
        {
            return false;
        }
        match &scene[head.len()..scene.len() - rest.len()] {
            [b] => {
                (on(*b, x, path[k + 1]) && far(path[k - 1], x) == far(*b, x))
                    || (on(*b, path[k - 1], x) && far(path[k + 1], x) == far(*b, x))
            }
            [a, b] => on(*a, path[k - 1], x) && on(*b, x, path[k + 1]) && far(*a, x) == far(*b, x),
            _ => false,
        }
    })
}

/// The polyline the wire layer draws for connection `id`.
fn wire_of(wires: &PageLayer, id: Uuid) -> Vec<(i64, i64)> {
    wires
        .list
        .items
        .iter()
        .find(|i| i.entity.map(|e| e.0) == Some(id))
        .and_then(|i| match &i.kind {
            ItemKind::Path(p) => Some(
                p.path
                    .els
                    .iter()
                    .filter_map(|el| match el {
                        PathEl::MoveTo(p) | PathEl::LineTo(p) => Some((p.x.0, p.y.0)),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no wire for {id}"))
}

/// The sample: every connection the wire layer draws is drawn along `drawn_path`, its stored route; no page connection
/// is unrouted (RG1).
#[test]
fn the_sample_s_wires_are_drawn_along_the_one_path() {
    let s = common::sample();
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let mut drawn = 0;
    for entry in &order.entries {
        let Some(t) = s.page_tables(&entry.folio) else {
            continue;
        };
        let page = Id::<Page>::from_uuid(t.page);
        let wires = page_layer(&q, entry.page, Layer::Wires);
        for row in &t.connections {
            let c = q
                .connections()
                .get(Id::from_uuid(row.id))
                .map(|c| Connection::clone(c))
                .expect("the connection");
            assert!(!c.route.is_empty(), "{} {}: unrouted", entry.folio, row.id);
            let path = drawn_path(&q, &c, page).expect("a routed wire is drawn");
            let scene = wire_of(&wires, row.id);
            let bevel = bevel_ends(row, &t.junctions);
            assert!(
                drawn_as(&pts(&path), &scene, bevel),
                "{} {}: {:?} {scene:?}",
                entry.folio,
                row.id,
                pts(&path)
            );
            assert!(
                drawn_as(&row.polyline, &scene, bevel),
                "{} {}",
                entry.folio,
                row.id
            );
            drawn += 1;
        }
    }
    assert!(drawn > 0);
}

const STEP: i64 = 4_000_000;

fn leaving(k: usize) -> Option<Dir4> {
    [
        None,
        Some(Dir4::Up),
        Some(Dir4::Down),
        Some(Dir4::Left),
        Some(Dir4::Right),
    ][k]
        .clone()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Any two ends on a page (equal, on one line or apart; each with any leaving direction or none): without a stored
    /// route the scene draws a right-angled line between them (straight on one line, else one corner; never a
    /// diagonal), nothing where they meet.
    #[test]
    fn the_scene_draws_an_unrouted_connection_right_angled_between_any_two_ends(
        a in (-3i64..=3, -3i64..=3),
        b in (-3i64..=3, -3i64..=3),
        da in 0usize..5,
        db in 0usize..5,
    ) {
        let (a, b) = (pt((a.0 * STEP, a.1 * STEP)), pt((b.0 * STEP, b.1 * STEP)));
        let sheet = Rect::from_points(pt((-3 * STEP, -3 * STEP)), pt((3 * STEP, 3 * STEP)));
        let scene = connection_polyline(
            &RouteEnd { pos: a, dir: leaving(da) },
            &RouteEnd { pos: b, dir: leaving(db) },
            &[],
            sheet,
        );
        if a == b {
            prop_assert_eq!(scene, vec![a]);
        } else {
            let corners = if a.x == b.x || a.y == b.y { 2 } else { 3 };
            prop_assert_eq!((scene.first(), scene.last(), scene.len()), (Some(&a), Some(&b), corners));
            for w in scene.windows(2) {
                prop_assert!(w[0].x == w[1].x || w[0].y == w[1].y, "a diagonal: {:?}", scene);
            }
        }
    }
}

/// Runs `name` with `params` on `s`; the functions it created.
fn run(s: &mut Session, name: &str, params: serde_json::Value) -> Vec<Uuid> {
    let before: Vec<Uuid> = s.query().functions().iter().map(|(id, _)| id.as_uuid()).collect();
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    s.query()
        .functions()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .filter(|f| !before.contains(f))
        .collect()
}

/// On an empty stretch of the sample's folio 103, terminal -X1031 71 and two coils
/// above and below it, then a wire drawn from the upper coil to the lower one across the terminal (drawing a wire does
/// not split it at a symbol it crosses): EW-TERM-006, whose Messages row names the terminal once. Its message leads with
/// the subject, so the row shows the message alone; the detail card shows the message cell, which names it once too.
/// The new wire is 103.8, after the seven the sample's motor page numbers.
#[test]
fn ew_term_006_s_row_names_the_terminal_once() {
    let mut s = common::sample();
    let page = s.page_tables("103").expect("folio 103").page.to_string();
    for key in ["ew.iec.terminal@qet10", "ew.iec.coil@qet10"] {
        if let Some(embed) = s.starter_embed(key) {
            run(&mut s, "library.embed", json!(embed));
        }
    }
    let symbol = |key: &str| s.starter_symbol_copy(key).expect("a starter symbol").to_string();
    let (terminal, coil) = (symbol("ew.iec.terminal@qet10"), symbol("ew.iec.coil@qet10"));
    let strip = s.resolve_reference("tag:-X1031").expect("strip -X1031");
    // Grid indexes (60, 20), (60, 30) and (60, 40) on the QET grid (7 937 500 / 3 nm, a point rounded to the nm).
    let at = |row: i64| json!([158_750_000, (row * 7_937_500 + 1) / 3]);
    run(
        &mut s,
        "device.place",
        json!({"page": page, "symbol": terminal, "pos": at(30),
            "target": {"new_terminal": {"strip": strip.to_string(), "designation": "71"}}}),
    );
    let mut coils = Vec::new();
    for row in [20, 40] {
        let f = run(
            &mut s,
            "device.place",
            json!({"page": page, "symbol": coil, "pos": at(row), "target": {"new_device": {"letter": "K"}}}),
        );
        coils.push(f[0]);
    }
    // The upper coil's lower CP and the lower coil's upper CP.
    let t = s.page_tables("103").expect("folio 103");
    let end = |f: Uuid, lower: bool| {
        let mut cps: Vec<&TableCp> = t.cps.iter().filter(|c| c.function == f).collect();
        cps.sort_by_key(|c| c.at.1);
        let c = if lower { cps[cps.len() - 1] } else { cps[0] };
        (json!({"cp": {"function": f.to_string(), "idx": c.idx}}), c.at)
    };
    let ((a, pa), (b, pb)) = (end(coils[0], true), end(coils[1], false));
    // A straight stored route (an unrouted wire has no wire geometry).
    run(
        &mut s,
        "connection.draw",
        json!({"a": a, "b": b, "page": page, "route": [[pa.0, pa.1], [pb.0, pb.1]]}),
    );
    let messages = s.navigator_table(NavKind::Messages);
    let rows: Vec<(&str, &str, &str)> = messages
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::Finding && n.cells[1] == "EW-TERM-006")
        .map(|n| (n.label.as_str(), n.cells[2].as_str(), n.cells[3].as_str()))
        .collect();
    let message =
        "+CAB-X1031:71 is on wire 103.9 but is not connected to it. Connect it to the wire or move it.";
    // The row's text, the message cell (the detail card's text) and the subject cell.
    assert_eq!(rows, [(message, message, "+CAB-X1031:71")]);
}
