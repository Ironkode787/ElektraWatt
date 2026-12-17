// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one click places stands inside the page's drawing area (FT-2509), by the rule a box placed by one click follows
//! (`tools::area::fit_on_page`): a row of terminals of Terminal… and a device by its part clicked past the frame's edge are
//! moved inside by whole grid steps; an interruption point, which may join a pin where it is clicked, is refused in
//! words and the tool stays armed.

use crate::common;

use common::{Tmp, cursor, done, tables};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// The drawing area of the page on show (page nm) and a point 3 mm right of it, halfway down.
fn past_the_right_edge(s: &ShellModel) -> ([i64; 4], (i64, i64)) {
    let area =
        ew_viewmodel::tools::area::drawing_area(s.canvas().expect("a page").page()).expect("a frame grid");
    (area, (area[2] + 3_000_000, (area[1] + area[3]) / 2))
}

/// The representations placed since `before` (their IDs), with every point each stands on: its insertion point and its
/// connection points.
fn placed_points(s: &ShellModel, before: &[ew_viewmodel::ew_api::output::Uuid]) -> Vec<(i64, i64)> {
    let t = tables(s);
    let new: Vec<_> = t.reps.iter().filter(|r| !before.contains(&r.id)).collect();
    assert!(!new.is_empty(), "something placed");
    new.iter()
        .map(|r| r.pos)
        .chain(
            t.cps
                .iter()
                .filter(|c| new.iter().any(|r| r.id == c.rep))
                .map(|c| c.at),
        )
        .collect()
}

fn inside(area: [i64; 4], p: (i64, i64)) -> bool {
    (area[0]..=area[2]).contains(&p.0) && (area[1]..=area[3]).contains(&p.1)
}

/// Terminal… clicked 3 mm past the right edge of the drawing area puts its row of three terminals inside it, every
/// connection point too; so does a device placed by its part.
#[test]
fn a_terminal_and_a_device_clicked_past_the_frame_stand_inside_it() {
    let tmp = Tmp::new("place-inside-area");
    let mut s = common::new_project(&tmp);
    let (area, out) = past_the_right_edge(&s);
    let before: Vec<_> = tables(&s).reps.iter().map(|r| r.id).collect();
    done(&mut s, "tool.place_terminal", json!({"strip": "new", "count": 3}));
    cursor(&mut s, out);
    done(&mut s, "canvas.activate", json!({"alt": true}));
    let terminals = tables(&s)
        .reps
        .iter()
        .filter(|r| !before.contains(&r.id) && r.terminal)
        .count();
    assert_eq!(terminals, 3, "the whole row");
    let points = placed_points(&s, &before);
    assert!(
        points.iter().all(|&p| inside(area, p)),
        "{points:?} inside {area:?}"
    );
    done(&mut s, "tool.select", json!({}));

    let before: Vec<_> = tables(&s).reps.iter().map(|r| r.id).collect();
    cursor(&mut s, (out.0, area[1] + 20_000_000));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "EW-GEN-MCB-1"}));
    done(&mut s, "canvas.activate", json!({"alt": true}));
    let points = placed_points(&s, &before);
    assert!(
        points.iter().all(|&p| inside(area, p)),
        "{points:?} inside {area:?}"
    );
    s.shutdown();
}

/// The IP tool clicked past the right edge of the drawing area places nothing and says why; the tool stays armed, and a
/// click inside places the point.
#[test]
fn an_interruption_point_past_the_frame_is_refused_in_words() {
    let tmp = Tmp::new("place-inside-area-ip");
    let mut s = common::new_project(&tmp);
    let (area, out) = past_the_right_edge(&s);
    let rev = s.revision();
    done(&mut s, "tool.ip", json!({}));
    cursor(&mut s, out);
    let _ = s.dispatch("canvas.activate", &json!({}));
    assert_eq!(s.revision(), rev, "nothing placed");
    assert_eq!(
        s.tool_notice().as_deref(),
        Some("It would stand past the edge of the page's drawing area there; place it further in")
    );
    cursor(&mut s, (area[2] - 20_000_000, out.1));
    done(&mut s, "canvas.activate", json!({}));
    assert_ne!(s.revision(), rev, "the tool stayed armed and places inside");
    s.shutdown();
}

/// A row of Terminal… longer than the drawing area is wide, clicked inside the area near its left edge, places nothing
/// and says both sizes: every terminal of the row counts, not the first alone.
#[test]
fn a_row_of_terminals_wider_than_the_area_is_refused_with_its_size() {
    let tmp = Tmp::new("place-inside-area-row");
    let mut s = common::new_project(&tmp);
    let (area, out) = past_the_right_edge(&s);
    done(
        &mut s,
        "tool.place_terminal",
        json!({"strip": "new", "count": 60}),
    );
    cursor(&mut s, (area[0] + 20_000_000, out.1));
    let before = tables(&s).reps.len();
    let _ = s.dispatch("canvas.activate", &json!({"alt": true}));
    assert_eq!(tables(&s).reps.len(), before, "no terminal placed");
    let notice = s.tool_notice().expect("the refusal");
    assert!(
        notice.contains("does not fit in this page's drawing area"),
        "{notice}"
    );
    // Its own words stand in the status bar as a plain refusal's do: the pause after it keeps them.
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    assert_eq!(s.tool_notice(), Some(notice));
    s.shutdown();
}
