// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! While a rubber band is drawn the hint line says what its way takes: to the right what lies wholly inside, to the left
//! all it touches.

use crate::common;

use common::{Tmp, at, done, grid_point, new_project};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// The page point of the grid index `k`, on the sheet.
fn k(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    common::sheet(s, grid_point(s, k))
}

#[test]
fn a_band_says_what_its_way_takes_while_it_is_drawn() {
    let tmp = Tmp::new("band-says");
    let mut s = new_project(&tmp);
    done(&mut s, "view.zoom_actual", json!({}));
    let (from, right, left) = (k(&s, (30, 30)), k(&s, (40, 40)), k(&s, (20, 40)));
    done(&mut s, "canvas.press", at(from, json!({})));
    done(&mut s, "canvas.pointer", at(right, json!({})));
    let hint = s.tool_hint();
    assert!(hint.starts_with("Dragged to the right: selects only"), "{hint}");
    done(&mut s, "canvas.pointer", at(left, json!({})));
    let hint = s.tool_hint();
    assert!(
        hint.starts_with("Dragged to the left: selects everything"),
        "{hint}"
    );
    done(&mut s, "canvas.release", at(left, json!({})));
    assert!(!s.tool_hint().starts_with("Drawn"), "{}", s.tool_hint());
}
