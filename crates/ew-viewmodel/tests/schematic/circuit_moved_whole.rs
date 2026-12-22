// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A circuit selected whole and dragged keeps its shape: its junctions go with it. They stayed, and every wire at one
//! ran in a loop back to it.

use crate::common;

use common::{Tmp, at, done, tables};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn step(s: &ShellModel) -> i64 {
    let sn = &s.canvas().unwrap().page().snapper;
    sn.page_of_index(1)
}

/// The sheet point of the middle of a symbol of the page, and `k` steps down from it.
fn drag(s: &mut ShellModel, k: i64) {
    let t = tables(s);
    let rep = (t.reps.iter())
        .find(|r| r.device.is_some() && !r.terminal && r.ip.is_none())
        .expect("a symbol");
    let b = rep.body;
    let (x, y) = ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2);
    let (from, to) = {
        let sn = &s.canvas().unwrap().page().snapper;
        (sn.page_to_sheet((x, y)), sn.page_to_sheet((x, y + k * step(s))))
    };
    done(s, "canvas.press", at(from, json!({})));
    done(s, "canvas.pointer", at(to, json!({})));
    done(s, "canvas.release", at(to, json!({})));
}

#[test]
fn a_circuit_moved_whole_takes_its_junctions_along() {
    let tmp = Tmp::new("circuit-moved-whole");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "view.zoom_actual", json!({}));
    let before = tables(&s);
    assert!(!before.junctions.is_empty(), "the page has junctions");
    done(&mut s, "edit.select_all", json!({}));
    drag(&mut s, 3);
    let after = tables(&s);
    let d = 3 * step(&s);
    let near = |a: i64, b: i64| (a - b).abs() <= 2;
    for j in &before.junctions {
        let now = after.junctions.iter().find(|n| n.id == j.id).expect("kept");
        assert!(
            near(now.at.0, j.at.0) && near(now.at.1, j.at.1 + d),
            "{:?} -> {:?}",
            j.at,
            now.at
        );
    }
    for c in &before.connections {
        let now = after.connections.iter().find(|n| n.id == c.id).expect("kept");
        assert_eq!(now.polyline.len(), c.polyline.len(), "no new bend");
        for (p, q) in c.polyline.iter().zip(&now.polyline) {
            assert!(
                near(q.0, p.0) && near(q.1, p.1 + d),
                "{:?} -> {:?}",
                c.polyline,
                now.polyline
            );
        }
    }
    s.shutdown();
}

/// One symbol moved out of its circuit leaves every junction that something else still holds.
#[test]
fn a_junction_with_a_wire_to_what_stays_stays() {
    let tmp = Tmp::new("circuit-moved-part");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "view.zoom_actual", json!({}));
    let before = tables(&s);
    done(&mut s, "select.set", json!({"ids": []}));
    drag(&mut s, 1);
    let after = tables(&s);
    assert_ne!(before.reps, after.reps, "a symbol moved");
    for j in &before.junctions {
        if let Some(now) = after.junctions.iter().find(|n| n.id == j.id) {
            assert_eq!(now.at, j.at);
        }
    }
    s.shutdown();
}
