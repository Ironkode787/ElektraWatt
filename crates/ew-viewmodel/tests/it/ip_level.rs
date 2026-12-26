// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An interruption point placed level with a free pin joins it, as a symbol does.

use crate::common;

use common::{Tmp, at, click, done, grid_point, new_project, tables};
use ew_viewmodel::ew_api::geometry::Dir;
use ew_viewmodel::ew_api::output::TableEnd;
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// The page point of the grid index `k`, on the sheet.
fn k(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    common::sheet(s, grid_point(s, k))
}

/// A point placed level with a free pin joins it, as a symbol does; Alt places it free, and a far pin is not taken.
#[test]
fn an_interruption_point_level_with_a_pin_joins_it() {
    let tmp = Tmp::new("ip-level");
    let mut s = new_project(&tmp);
    done(&mut s, "view.zoom_actual", json!({}));
    let grid = |s: &ShellModel, p: (i64, i64)| {
        let g = ew_viewmodel::tools::wire::PageGridMap::new(tables(s).grid);
        (g.index(p.0), g.index(p.1))
    };
    let (_, right) = {
        // A lamp lying down: its pins leave left and right.
        done(
            &mut s,
            "place.pick",
            json!({"part": "EW-GEN-LMP-1", "template": 0}),
        );
        done(&mut s, "tool.rotate_cw", json!({}));
        let p = k(&s, (30, 40));
        click(&mut s, p, json!({"alt": true}));
        done(&mut s, "tool.select", json!({}));
        let t = tables(&s);
        let rep = t.reps.last().unwrap().id;
        let pin = |d| {
            t.cps
                .iter()
                .find(|c| c.rep == rep && c.dir == Some(d))
                .cloned()
                .unwrap()
        };
        (pin(Dir::Left), pin(Dir::Right))
    };
    let r = grid(&s, right.at);
    done(&mut s, "tool.ip", json!({}));
    done(&mut s, "tool.ip_direction", json!({"direction": "source"}));
    for (steps, alt, wires) in [(6, false, 1), (6, true, 0), (40, false, 0)] {
        let p = k(&s, (r.0 + steps, r.1));
        done(&mut s, "canvas.pointer", at(p, json!({"alt": alt})));
        let said = ew_viewmodel::command_bar::hud(&s).prompt;
        assert_eq!(
            said.contains("connects to"),
            wires == 1,
            "{steps} steps, Alt {alt}: {said}"
        );
        click(&mut s, p, json!({"alt": alt}));
        let t = tables(&s);
        assert_eq!(t.connections.len(), wires, "{steps} steps, Alt {alt}");
        for c in &t.connections {
            let end = TableEnd::Cp {
                function: right.function,
                idx: right.idx,
            };
            assert!(c.a == end || c.b == end, "it ends on the pin");
        }
        done(&mut s, "edit.undo", json!({}));
    }
    s.shutdown();
}
