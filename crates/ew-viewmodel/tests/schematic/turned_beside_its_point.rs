// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A symbol drawn beside its insertion point (a silencer) turns about its own middle while it floats: mirrored or turned
//! about the point it swung away from the pointer.

use crate::common;

use common::{Tmp, at, done};
use ew_viewmodel::shell::{Mode, ShellModel};
use ew_viewmodel::tools::OverlayItem;
use serde_json::json;

/// The middle of the floating symbol as its ghost draws it, page nm.
fn middle(s: &ShellModel) -> (i64, i64) {
    let points: Vec<(i64, i64)> = (s.tool_overlay().items.iter())
        .filter_map(|i| match i {
            OverlayItem::Paths { paths, transform } => Some((paths.clone(), *transform)),
            _ => None,
        })
        .flat_map(|(paths, (o, pos))| {
            (paths.iter().flatten())
                .map(|p| ew_api::geometry::orient_point(o, *p))
                .map(|p| (p.0 + pos.0, p.1 + pos.1))
                .collect::<Vec<_>>()
        })
        .collect();
    let mid = |f: fn(&(i64, i64)) -> i64| {
        let (lo, hi) = (
            points.iter().map(f).min().unwrap(),
            points.iter().map(f).max().unwrap(),
        );
        lo.midpoint(hi)
    };
    (mid(|p| p.0), mid(|p| p.1))
}

#[test]
fn a_symbol_drawn_beside_its_point_stays_where_it_floats_when_it_is_turned() {
    let tmp = Tmp::new("turned-beside");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "view.zoom_actual", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-SIL-1"}));
    let (p, step) = {
        let sn = &s.canvas().unwrap().page().snapper;
        (
            sn.page_to_sheet((sn.page_of_index(40), sn.page_of_index(20))),
            sn.page_of_index(1),
        )
    };
    done(&mut s, "canvas.pointer", at(p, json!({"alt": true})));
    let before = middle(&s);
    for turn in [
        "tool.mirror_y",
        "tool.rotate_cw",
        "tool.mirror_x",
        "tool.rotate_cw",
    ] {
        done(&mut s, turn, json!({}));
        let now = middle(&s);
        assert!(
            (now.0 - before.0).abs() <= step && (now.1 - before.1).abs() <= step,
            "{turn}: {before:?} -> {now:?}, a step is {step}"
        );
    }
    s.shutdown();
}
