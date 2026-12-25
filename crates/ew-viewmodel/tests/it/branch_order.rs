// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The wiring order of a line with branches is the order they stand on it, and the junction itself opens the dialog that
//! changes it.

use crate::common;

use common::{Tmp, click, done, grid_point, new_project, tables};
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::ew_api::geometry::Dir;
use ew_viewmodel::ew_api::output::{TableCp, TableEnd};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// The page point of the grid index `k`, on the sheet.
fn k(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    common::sheet(s, grid_point(s, k))
}

/// The starter lamp placed with its upper pin at the grid index `at_k`, joined to nothing; its two pins, the upper first.
fn lamp(s: &mut ShellModel, at_k: (i64, i64)) -> (TableCp, TableCp) {
    let before = tables(s);
    done(s, "place.pick", json!({"part": "EW-GEN-LMP-1", "template": 0}));
    let p = k(s, at_k);
    click(s, p, json!({"alt": true}));
    done(s, "tool.select", json!({}));
    let t = tables(s);
    let new = (t.reps.iter())
        .find(|r| before.reps.iter().all(|b| b.id != r.id))
        .expect("the lamp");
    let pin = |dir| {
        (t.cps.iter())
            .find(|c| c.rep == new.id && c.dir == Some(dir))
            .cloned()
            .expect("its pin")
    };
    (pin(Dir::Up), pin(Dir::Down))
}

/// Two lamps in line and a third joined to the line between them: the branch comes before the rest of the line, as it is
/// drawn, and the junction's menu opens the dialog that changes the order.
#[test]
fn a_branch_is_wired_where_it_is_drawn_and_its_junction_opens_the_order() {
    let tmp = Tmp::new("branch-order");
    let mut s = new_project(&tmp);
    done(&mut s, "view.zoom_actual", json!({}));
    let (_, first) = lamp(&mut s, (20, 14));
    let (last, _) = lamp(&mut s, (20, 40));
    let (branch, _) = lamp(&mut s, (34, 40));
    let on = |s: &ShellModel, p: (i64, i64)| common::sheet(s, p);
    done(&mut s, "tool.wire", json!({}));
    let (a, b) = (on(&s, first.at), on(&s, last.at));
    click(&mut s, a, json!({}));
    click(&mut s, b, json!({}));
    let tap = {
        let g = ew_viewmodel::tools::wire::PageGridMap::new(tables(&s).grid);
        (first.at.0, g.coord(g.index(first.at.1.midpoint(last.at.1))))
    };
    let (c, d, e) = (on(&s, branch.at), on(&s, (branch.at.0, tap.1)), on(&s, tap));
    click(&mut s, c, json!({}));
    click(&mut s, d, json!({}));
    click(&mut s, e, json!({}));
    done(&mut s, "tool.select", json!({}));
    let t = tables(&s);
    let [j] = &t.junctions[..] else {
        panic!("one junction: {:?}", t.junctions)
    };
    let far = |id| {
        let c = t.connections.iter().find(|c| c.id == id).expect("a wire of it");
        let of = |e: &TableEnd| match e {
            TableEnd::Cp { function, .. } => Some(*function),
            _ => None,
        };
        of(&c.a).or(of(&c.b)).expect("a pin")
    };
    let mut rest: Vec<_> = j.sequence.iter().map(|id| far(*id)).collect();
    let feed = rest.remove(0);
    assert_eq!(rest[0], branch.function, "the branch before the rest of the line");
    assert!([first.function, last.function].contains(&feed));
    done(&mut s, "select.set", json!({"ids": [j.id.to_string()]}));
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let open = (menu.iter())
        .find(|i| i.label == "Junction sequence…")
        .expect("its entry");
    assert!(open.enabled);
    let sheet = s.property_grid().sheet().expect("a sheet");
    let link = (sheet.sections.iter().flat_map(|x| &x.rows))
        .find(|r| r.key.ends_with("/sequence"))
        .and_then(|r| r.link.clone())
        .expect("the Sequence row's link");
    let (action, params) = link.actions[0].clone();
    done(&mut s, action, params);
    assert!(s.junction_editor().is_some(), "the dialog");
    // A finding's fix names the junction, from another page too.
    done(
        &mut s,
        "page.new",
        json!({"folio": "102", "type": "multi_line", "title": "Next"}),
    );
    done(&mut s, "page.goto", json!({"folio": "102"}));
    assert!(s.junction_editor().is_none());
    done(&mut s, "junction.open", json!({"junction": j.id.to_string()}));
    assert_eq!(s.current_folio(), Some("101"));
    assert!(s.junction_editor().is_some(), "the dialog on its page");
    s.shutdown();
}
