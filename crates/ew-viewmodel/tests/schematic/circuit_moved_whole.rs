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

/// Drags a symbol of the page by `k` grid steps, right and down.
fn drag(s: &mut ShellModel, k: (i64, i64)) {
    let t = tables(s);
    let rep = (t.reps.iter())
        .find(|r| r.device.is_some() && !r.terminal && r.ip.is_none())
        .expect("a symbol");
    let b = rep.body;
    let (x, y) = ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2);
    let (from, to) = {
        let sn = &s.canvas().unwrap().page().snapper;
        (
            sn.page_to_sheet((x, y)),
            sn.page_to_sheet((x + k.0 * step(s), y + k.1 * step(s))),
        )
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
    assert!(!tables(&s).junctions.is_empty(), "the page has junctions");
    moved_whole(&mut s, (0, 3));
    s.shutdown();
}

/// A page whose wires cross a text of their own circuit: such a wire was laid anew by the move, though the text went
/// with it.
#[test]
fn a_wire_that_goes_with_both_its_ends_is_not_laid_anew() {
    let tmp = Tmp::new("circuit-moved-right");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "view.zoom_actual", json!({}));
    for k in [(1, 0), (3, 0), (0, -1)] {
        moved_whole(&mut s, k);
        done(&mut s, "edit.undo", json!({}));
    }
    s.shutdown();
}

/// Drags the whole page by `k` grid steps: every junction and every wire goes along by just that.
fn moved_whole(s: &mut ShellModel, k: (i64, i64)) {
    let before = tables(s);
    done(s, "edit.select_all", json!({}));
    drag(s, k);
    let after = tables(s);
    let d = (k.0 * step(s), k.1 * step(s));
    let near = |a: i64, b: i64| (a - b).abs() <= 2;
    for j in &before.junctions {
        let now = after.junctions.iter().find(|n| n.id == j.id).expect("kept");
        assert!(
            near(now.at.0, j.at.0 + d.0) && near(now.at.1, j.at.1 + d.1),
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
                near(q.0, p.0 + d.0) && near(q.1, p.1 + d.1),
                "{:?} -> {:?}",
                c.polyline,
                now.polyline
            );
        }
    }
}

/// One symbol moved out of its circuit leaves every junction that something else still holds.
#[test]
fn a_junction_with_a_wire_to_what_stays_stays() {
    let tmp = Tmp::new("circuit-moved-part");
    let mut s = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut s, "view.zoom_actual", json!({}));
    let before = tables(&s);
    done(&mut s, "select.set", json!({"ids": []}));
    drag(&mut s, (0, 1));
    let after = tables(&s);
    assert_ne!(before.reps, after.reps, "a symbol moved");
    for j in &before.junctions {
        if let Some(now) = after.junctions.iter().find(|n| n.id == j.id) {
            assert_eq!(now.at, j.at);
        }
    }
    s.shutdown();
}
