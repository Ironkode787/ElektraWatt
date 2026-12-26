// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sample's control page 102 draws the bridges of -X1021 (doc 08 §6.5): terminals 1 to 4 and 5 to 8 are
//! two bridges, each four terminals in one row, and each is drawn as a line across its terminals' bridged leads with a
//! dot on each, in the wires layer that every writer draws.

use crate::common;

use ew_api::output::{TableCp, page_layer, page_view};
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

/// A bridge on the shaft of a block's second level, which no symbol draws, is drawn on that level's clamp of side 1, not
/// on the first level's (doc 08 §6.3): the sample's terminals with a second level of clamps 2 and 3 and the shaft 4.
#[test]
fn a_bridge_on_the_second_levels_shaft_is_drawn_on_that_levels_clamp() {
    use serde_json::json;
    let (project, records, mut lib) = common::sample_records();
    let part = (lib.iter_mut())
        .find(
            |d| matches!(d, ew_schema::LibDocument::Part(p) if p.item.part_number.as_str() == "EW-GEN-TRM-1"),
        )
        .expect("the terminals' part");
    let mut doc = serde_json::to_value(&*part).expect("JSON");
    let cps = doc["cp_pattern"].as_array_mut().expect("its pins");
    let mut more = cps.clone();
    // A terminal's definition has two pins: those of the second level name their sides.
    more[0]["side"] = json!("side1");
    more[1]["side"] = json!("side2");
    more.push(cps[0].clone());
    for (idx, cp) in (2u16..).zip(&mut more) {
        cp["idx"] = json!(idx);
        cp["level"] = json!(2);
    }
    let shaft = more.last_mut().and_then(|c| c.as_object_mut()).expect("a pin");
    shaft.insert("clamp".to_owned(), json!({"shaft": 2}));
    shaft.remove("side");
    cps.iter_mut().for_each(|c| c["level"] = json!(1));
    cps.append(&mut more);
    doc["function_template"][0]["cps"] = json!([0, 1, 2, 3, 4]);
    *part = serde_json::from_value(doc).expect("the part of two levels");
    let mut s = common::session_of(project, records, lib);
    let t = s.page_tables("102").expect("folio 102");
    let functions = ["1", "2"].map(|n| {
        let label = format!("-X1021:{n}/a");
        let cp = t.cps.iter().find(|c| c.label == label);
        cp.unwrap_or_else(|| panic!("{label}")).function
    });
    let end = |n: usize| json!({"cp": {"function": functions[n].to_string(), "idx": 4}});
    let kind = json!({"bridge": {"kind": "plug_in", "group": 9, "shaft": 2}});
    common::run_cmd(
        &mut s,
        "connection.draw",
        json!({"a": end(0), "b": end(1), "kind": kind}),
    );
    let q = s.query();
    let order = q.get::<PageOrder>(());
    let entry = (order.entries.iter()).find(|e| e.folio == "102").expect("102");
    let bridges = page_view(&q, entry).bridges;
    let on = |idx: u16| {
        let clamps = functions.map(|f| (ew_ids::Id::from_uuid(f), idx));
        bridges.iter().any(|b| b.clamps == clamps)
    };
    assert!(on(2), "on the second level's clamp: {bridges:?}");
    assert!(!on(0), "not on the first level's: {bridges:?}");
}
