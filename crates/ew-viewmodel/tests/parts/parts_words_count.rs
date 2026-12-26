// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Words of Parts that count what they say (doc 07 §5.8): the list's head counts the parts in use as the Parts panel
//! does, not every copy the project holds; a part made in passing for a row of a table says so in a whole sentence.

use crate::common::{Tmp, cursor, done, grid_point};
use ew_viewmodel::ew_api::library::LibraryTiers;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn project(tmp: &Tmp) -> ShellModel {
    let mine = LibraryTiers::under(&tmp.0.join("data"), &tmp.0.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(Mode::Headless, tmp.config().with_libraries(Some(mine)));
    crate::common::make_project(&mut s, &tmp.0.join("p.ew"), &[("101", "multi_line", "Control")]);
    s
}

/// The head's count of the parts in use, after a search of every part.
fn in_use(s: &mut ShellModel) -> usize {
    done(s, "parts.open", json!({}));
    done(s, "parts.find", json!({"text": "", "scope": "all"}));
    let n = s.parts_place().expect("Parts").counts.project;
    done(s, "parts.back", json!({}));
    n
}

/// A new project holds copies of the workshop stock and their accessories, and uses none: the head says none is in
/// use, as the Parts panel says "No parts in use yet"; a push button placed is one in use.
#[test]
fn the_head_counts_the_parts_in_use_as_the_parts_panel_does() {
    let tmp = Tmp::new("parts-count-in-use");
    let mut s = project(&tmp);
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.find", json!({"text": "", "scope": "project"}));
    let held = s.parts_place().expect("Parts").found.len();
    done(&mut s, "parts.back", json!({}));
    assert!(held > 0, "the project holds copies of its stock");
    assert_eq!(in_use(&mut s), 0, "none in use");
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "tool.place", json!({}));
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-PB-1", "letter": "S"}),
    );
    let p = grid_point(&s, (20, 20));
    cursor(&mut s, p);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "tool.select", json!({}));
    assert_eq!(in_use(&mut s), 1, "the push button");
}

/// New part… of a row of Comes with: the strip over the sheet names the part and the row's field in a whole sentence.
#[test]
fn a_part_made_in_passing_says_what_for_in_a_whole_sentence() {
    let tmp = Tmp::new("parts-in-passing");
    let mut s = project(&tmp);
    done(&mut s, "parts.new", json!({"start": "terminal"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "EX-TB-9")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.row", json!({"table": "accessories"}));
    done(
        &mut s,
        "parts.new",
        json!({"start": "accessory", "for_field": "accessories[0].part"}),
    );
    let strip = s.parts_place().and_then(|p| p.strip()).expect("the strip");
    assert_eq!(strip, "A new part for the accessory of EX-TB-9.");
}
