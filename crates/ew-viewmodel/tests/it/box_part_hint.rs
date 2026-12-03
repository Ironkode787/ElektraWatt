// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part without a symbol of its own, placed with the Place tool, is drawn as a box its pins size, placed by one click,
//! and a toast says so; the Black box tool, where a person chose to draw the box, keeps its two corners and says
//! nothing more.

use crate::common::{Tmp, done};
use ew_viewmodel::shell::Mode;
use serde_json::json;

#[test]
fn placing_a_part_without_a_symbol_says_it_is_drawn_as_a_box() {
    let tmp = Tmp::new("box-part-hint");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(
        &mut s,
        "place.pick",
        json!({"part": "EW-GEN-DI-1", "template": 0}),
    );
    assert_eq!(s.tool().name(), "black_box");
    assert_eq!(s.tool_hint(), "Click to place; Esc ends");
    // A toast says so as the tool changes: the hint went unread, the first click came before it.
    const SAID: &str = "EW-GEN-DI-1 has no symbol of its own and is drawn as a box its pins size: click where it goes; \
                        drag its edges afterwards to resize it.";
    let said =
        |s: &ew_viewmodel::shell::ShellModel| s.notifications().entries().filter(|n| n.text == SAID).count();
    assert_eq!(said(&s), 1);
    // One click places it, the card's box as its pins lay it, and the tool gives way.
    let boxes = |s: &ew_viewmodel::shell::ShellModel| {
        s.canvas()
            .map(|c| {
                c.page()
                    .tables
                    .reps
                    .iter()
                    .filter(|r| r.black_box.is_some())
                    .count()
            })
            .unwrap_or(0)
    };
    let before = boxes(&s);
    done(&mut s, "nav.goto", json!({"text": "102-H1"}));
    done(&mut s, "canvas.activate", json!({}));
    assert_eq!(boxes(&s), before + 1, "one box, by one click");
    assert_eq!(s.tool().name(), "select");
    done(&mut s, "ui.dismiss", json!({}));
    done(
        &mut s,
        "tool.black_box",
        json!({"part": "EW-GEN-DI-1", "template": 0}),
    );
    assert!(
        s.tool_hint().starts_with("Click the box's first corner"),
        "{}",
        s.tool_hint()
    );
    assert_eq!(
        said(&s),
        1,
        "the Black box tool, where the box was chosen, says nothing"
    );
}
