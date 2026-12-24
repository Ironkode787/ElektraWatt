// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal… asks the tag of a new strip for a new strip only.

use crate::common;

use common::{Tmp, click, done, grid_point};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The page point of the grid index `k`, on the sheet.
fn k(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    common::sheet(s, grid_point(s, k))
}

#[test]
fn terminal_asks_a_new_strips_tag_for_a_new_strip_only() {
    let tmp = Tmp::new("terminal-tag-field");
    // The window's dialog: headless the action takes the form's defaults.
    let mut s = tmp.new_project_in(Mode::Gui, &[("101", "multi_line", "Power")]);
    done(&mut s, "view.zoom_actual", json!({}));
    done(&mut s, "tool.place_terminal", json!({"strip": "new"}));
    let p = k(&s, (30, 30));
    click(&mut s, p, json!({"alt": true}));
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "tool.place_terminal", json!({}));
    let strips = common::form(&s);
    let field = strips
        .fields
        .iter()
        .find(|f| f.name == "strip")
        .expect("Strip")
        .value
        .clone();
    assert_ne!(field, "new", "the page's strip");
    assert!(!strips.shows("tag"), "an existing strip has its tag");
    s.set_form_field("strip", "new");
    assert!(common::form(&s).shows("tag"), "a new strip takes one");
}
