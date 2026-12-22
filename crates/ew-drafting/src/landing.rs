// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where parts that come from another page stand on a page (docs/design/06a-drafting.md §6): [`landing`].

use crate::consts::TICKS_PER_STEP;
use crate::labels::settle_labels;
use crate::model::{DraftPage, Pt, Rect, Tick};

/// What `page` draws but for its texts, as boxes: its bodies, marks, junctions and wires.
fn bodies(page: &DraftPage) -> Vec<Rect> {
    let segments = (page.wires.iter()).flat_map(|w| w.route.windows(2).map(|s| Rect::new(s[0], s[1])));
    (page.parts.iter().map(|p| p.bounds()))
        .chain(page.marks.iter().map(|m| m.line))
        .chain(page.junctions.iter().map(|j| Rect::new(j.at, j.at)))
        .chain(segments)
        .collect()
}

/// What `page` draws, as boxes: its [`bodies`] and its texts where the text placer sets them.
fn drawn(page: &DraftPage) -> Vec<Rect> {
    let mut out = bodies(page);
    out.extend(settle_labels(page).into_iter().map(|s| s.rect));
    out.extend(page.fixed_texts.iter().map(|t| t.rect));
    out
}

/// The offset by which `group`, the parts, wires and texts that come onto the page `on` as they stood on the page they
/// come from, stands clear there: inside the drawing area, a grid step from everything the page draws and off its
/// frame and title block. The least offset in whole grid steps, along the row before out of it, to the right before to
/// the left; only a place `fits` allows (what the page says of a place beyond what it draws there: whose location it is),
/// and whether the group stands clear at it. Where the page has no clear one, the nearest place that is clear of its
/// bodies and wires, whose texts then find their own places, else the nearest that fits; `None` without one.
pub fn landing(on: &DraftPage, group: &DraftPage, fits: impl Fn(Pt) -> bool) -> Option<(Pt, bool)> {
    let moving = drawn(group);
    let bounds = moving.iter().copied().reduce(Rect::union)?;
    let mut there = drawn(on);
    there.extend(&on.keep_out);
    let span = |lo: Tick, hi: Tick, a: Tick, b: Tick| {
        let least = (lo - a).div_euclid(TICKS_PER_STEP) + i32::from((lo - a).rem_euclid(TICKS_PER_STEP) != 0);
        least..=(hi - b).div_euclid(TICKS_PER_STEP)
    };
    let mut steps: Vec<(Tick, Tick)> = span(on.area.y0, on.area.y1, bounds.y0, bounds.y1)
        .flat_map(|y| span(on.area.x0, on.area.x1, bounds.x0, bounds.x1).map(move |x| (x, y)))
        .collect();
    steps.sort_by_key(|(x, y)| (x.abs() + y.abs(), y.abs(), *x < 0, *y < 0));
    let places: Vec<Pt> = (steps.into_iter())
        .map(|(x, y)| Pt::new(x * TICKS_PER_STEP, y * TICKS_PER_STEP))
        .filter(|d| fits(*d))
        .collect();
    let clear = |group: &[Rect]| {
        places.iter().copied().find(|d| {
            group.iter().all(|m| {
                let m = m.moved(*d).grown(TICKS_PER_STEP);
                !there.iter().any(|t| m.overlaps(*t))
            })
        })
    };
    let stood = Pt::new(0, 0);
    (clear(&moving).map(|d| (d, true)))
        .or_else(|| clear(&bodies(group)).map(|d| (d, false)))
        .or_else(|| places.first().map(|d| (*d, false)))
        // A group larger than the page's drawing area.
        .or_else(|| fits(stood).then_some((stood, false)))
}
