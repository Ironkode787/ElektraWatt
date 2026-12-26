// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbol on the pointer shows the number of each pin where the click sets it, turned or not.

use crate::common;

use common::{Tmp, at, done, grid_point, new_project, tables};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::tools::{Anchor, OverlayItem};
use serde_json::json;

/// The page point of the grid index `k`, on the sheet.
fn k(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    common::sheet(s, grid_point(s, k))
}

/// The pin numbers the overlay shows beyond their ends, with the end each stands at.
fn pin_numbers(s: &ShellModel) -> Vec<((i64, i64), String)> {
    (s.tool_overlay().items.iter())
        .filter_map(|i| match i {
            OverlayItem::Label {
                at,
                text,
                anchor: Anchor::Beyond { .. },
            } => Some((*at, text.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_symbol_on_the_pointer_names_its_pins_where_they_land() {
    let tmp = Tmp::new("ghost-pins");
    let mut s = new_project(&tmp);
    done(&mut s, "view.zoom_actual", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-LMP-1", "template": 0}),
    );
    let p = k(&s, (30, 30));
    done(&mut s, "canvas.pointer", at(p, json!({"alt": true})));
    for turn in [None, Some("tool.rotate_cw"), Some("tool.rotate_cw")] {
        if let Some(turn) = turn {
            done(&mut s, turn, json!({}));
        }
        let mut shown = pin_numbers(&s);
        shown.sort();
        assert_eq!(shown.len(), 2, "{shown:?}");
        done(&mut s, "canvas.press", at(p, json!({"alt": true})));
        done(&mut s, "canvas.release", at(p, json!({"alt": true})));
        let t = tables(&s);
        let rep = t.reps.last().expect("the lamp").id;
        let mut drawn: Vec<((i64, i64), String)> = (t.cps.iter())
            .filter(|c| c.rep == rep)
            .map(|c| {
                let name = c.label.rsplit(':').next().unwrap_or_default().to_owned();
                (common::sheet(&s, c.at), name)
            })
            .collect();
        drawn.sort();
        assert_eq!(shown, drawn, "{turn:?}");
        done(&mut s, "edit.undo", json!({}));
        done(&mut s, "canvas.pointer", at(p, json!({"alt": true})));
    }
}
