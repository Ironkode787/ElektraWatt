// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sample's control page 102 draws the bridges of -X1021 (doc 08 §6.5): terminals 1 to 4 and 5 to 8 are
//! two bridges, each four terminals in one row, and each is drawn as a line across its terminals' bridged leads with a
//! dot on each, in the wires layer that every writer draws.

use crate::common;

use ew_api::output::{TableCp, page_layer};
use ew_derive::PageOrder;
use ew_dl::{ItemKind, Layer, PathEl};
use ew_units::{Nm, Pt2};

#[test]
fn page_102_draws_the_bridges_of_x1021_across_its_terminals() {
    let s = common::sample();
    let t = s.page_tables("102").expect("folio 102");
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let entry = order
        .entries
        .iter()
        .find(|e| e.folio == "102")
        .expect("folio 102");
    let wires = page_layer(&q, entry.page, Layer::Wires);
    // Each bridge joins clamp a (CP 0) of its terminals: the point half way between the terminal's centre and that
    // clamp.
    let mid = |designation: &str| {
        let label = format!("-X1021:{designation}/a");
        let cp: &TableCp = t
            .cps
            .iter()
            .find(|c| c.label == label && c.idx == 0)
            .unwrap_or_else(|| panic!("{label}"));
        let rep = t.reps.iter().find(|r| r.id == cp.rep).expect("its terminal");
        let (c, at) = (rep.pos, cp.at);
        Pt2::new(
            Nm(c.0 + (at.0 - c.0).div_euclid(2)),
            Nm(c.1 + (at.1 - c.1).div_euclid(2)),
        )
    };
    let unowned: Vec<_> = wires
        .list
        .items
        .iter()
        .filter(|i| i.entity.is_none())
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) => Some(p),
            _ => None,
        })
        .collect();
    for group in [["1", "2", "3", "4"], ["5", "6", "7", "8"]] {
        let points = group.map(mid);
        assert!(
            points.iter().all(|p| p.y == points[0].y),
            "the four stand in one row: {points:?}"
        );
        let line = [PathEl::MoveTo(points[0]), PathEl::LineTo(points[3])];
        assert!(
            unowned.iter().any(|p| p.path.els == line && p.stroke.is_some()),
            "the bridge of {group:?} as one line"
        );
        for p in points {
            assert!(
                unowned.iter().any(|d| d.fill.is_some()
                    && d.path.bounds().is_some_and(|b| {
                        let half = |a: Nm, z: Nm| Nm((a.0 + z.0) / 2);
                        Pt2::new(half(b.min().x, b.max().x), half(b.min().y, b.max().y)) == p
                    })),
                "a dot at {p:?}"
            );
        }
    }
}

/// Terminals 2 and 3 taken out of BR1 (doc 08 §6.5): the bridge joins 1 and 4 and passes 2 and 3, and the page shows it:
/// dots on 1 and 4 only, and the line hops over the leads of 2 and 3 (decision 40), no straight line through them.
#[test]
fn a_bridge_that_passes_two_terminals_hops_over_them_on_page_102() {
    let mut s = common::sample();
    let q = s.query();
    let strip =
        ew_ids::Id::<ew_schema::Device>::from_uuid(s.resolve_reference("tag:-X1021").expect("-X1021"));
    let br1 = q
        .get::<ew_derive::StripBridges>(strip)
        .iter()
        .find(|g| g.passed.is_empty() && g.terminals.len() == 4)
        .cloned()
        .expect("BR1 over 1 to 4");
    let kind =
        serde_json::to_value(&q.connections().get(br1.connections[0]).expect("a bridge").kind).unwrap();
    let ends: Vec<serde_json::Value> = [br1.terminals[0], br1.terminals[3]]
        .iter()
        .map(|t| {
            let f = q.idx().functions_of_device(*t).next().expect("its function");
            let c = q.connections().get(br1.connections[0]).unwrap();
            let idx = [&c.a, &c.b]
                .into_iter()
                .find_map(|e| match e {
                    ew_schema::Endpoint::Cp(_, i) => Some(*i),
                    _ => None,
                })
                .unwrap();
            serde_json::json!({"cp": {"function": f.as_uuid().to_string(), "idx": idx}})
        })
        .collect();
    drop(q);
    let targets: Vec<serde_json::Value> = br1
        .connections
        .iter()
        .map(|c| serde_json::json!({"kind": "connection", "id": c.as_uuid().to_string()}))
        .collect();
    common::run_cmd(&mut s, "edit.delete", serde_json::json!({ "targets": targets }));
    common::run_cmd(
        &mut s,
        "connection.draw",
        serde_json::json!({"a": ends[0], "b": ends[1], "kind": kind}),
    );
    let t = s.page_tables("102").expect("folio 102");
    let q = s.query();
    let entry = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "102")
        .cloned()
        .expect("102");
    let wires = page_layer(&q, entry.page, Layer::Wires);
    let mid = |designation: &str| {
        let cp: &TableCp = t
            .cps
            .iter()
            .find(|c| c.label == format!("-X1021:{designation}/a") && c.idx == 0)
            .expect("clamp a");
        let rep = t.reps.iter().find(|r| r.id == cp.rep).expect("its terminal");
        let (c, at) = (rep.pos, cp.at);
        Pt2::new(
            Nm(c.0 + (at.0 - c.0).div_euclid(2)),
            Nm(c.1 + (at.1 - c.1).div_euclid(2)),
        )
    };
    let unowned: Vec<_> = wires
        .list
        .items
        .iter()
        .filter(|i| i.entity.is_none())
        .filter_map(|i| match &i.kind {
            ItemKind::Path(p) => Some(p),
            _ => None,
        })
        .collect();
    let dot = |p: Pt2| {
        unowned.iter().any(|d| {
            d.fill.is_some()
                && d.path.bounds().is_some_and(|b| {
                    let half = |a: Nm, z: Nm| Nm((a.0 + z.0) / 2);
                    Pt2::new(half(b.min().x, b.max().x), half(b.min().y, b.max().y)) == p
                })
        })
    };
    let [p1, p2, p3, p4] = ["1", "2", "3", "4"].map(mid);
    assert!(dot(p1) && dot(p4), "dots on the terminals it joins");
    assert!(!dot(p2) && !dot(p3), "none on those it passes");
    let straight = [PathEl::MoveTo(p1), PathEl::LineTo(p4)];
    assert!(
        !unowned.iter().any(|p| p.path.els == straight),
        "no straight line through 2 and 3"
    );
    assert!(
        unowned.iter().any(|p| p.stroke.is_some()
            && p.path.els.len() > 2
            && p.path.els.first() == Some(&PathEl::MoveTo(p1))),
        "the bridge's line from 1, with its hops"
    );
}
