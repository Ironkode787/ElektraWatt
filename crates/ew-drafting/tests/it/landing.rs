// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where parts from another page land (docs/design/06a-drafting.md §6): where they stood when that is free, else the
//! nearest place clear of what the page draws, along the row first; nowhere on a page without room.

use crate::kit::{Page, p};
use ew_drafting::landing;

/// A page with a line along row 10 and a device `name` standing at `at`.
fn page(name: &str, at: (i32, i32)) -> Page {
    let mut b = Page::new(40, 30);
    b.device(name, p(at.0, at.1));
    b
}

#[test]
fn parts_from_another_page_land_clear_of_what_stands_there() {
    let group = page("lamp", (10, 10));
    assert_eq!(
        landing(&page("k", (30, 10)).page, &group.page, |_| true),
        Some((p(0, 0), true))
    );
    // A device on the same spot: beside it, on the same row.
    let on = page("k", (10, 10));
    let (by, clear) = landing(&on.page, &group.page, |_| true).expect("a place");
    assert!(clear);
    assert_eq!(by.y, 0, "along the row: {by:?}");
    assert!(by.x >= p(3, 0).x, "clear of the device, to the right: {by:?}");
    // A line through the row: off it, up or down.
    let mut on = page("k", (30, 20));
    on.mark_in("in", p(2, 12));
    on.mark_out("out", p(38, 12));
    on.wire(
        "rail",
        on.pin("in", "1"),
        on.pin("out", "1"),
        &[p(2, 12), p(38, 12)],
    );
    let (by, clear) = landing(&on.page, &group.page, |_| true).expect("a place");
    assert!(clear);
    assert!(by.x == 0 && by.y != 0, "off the line: {by:?}");
}

#[test]
fn a_page_without_room_has_no_clear_landing() {
    let mut on = Page::new(40, 30);
    on.part("panel", p(1, 1), (p(0, 0), p(38, 28)), &[]);
    let group = page("lamp", (10, 10));
    assert_eq!(
        landing(&on.page, &group.page, |_| true),
        Some((p(0, 0), false)),
        "where it stood"
    );
    // The nearest place that fits, clear or not; none where none does.
    let right = |d: ew_drafting::Pt| d.x >= p(2, 0).x;
    assert_eq!(landing(&on.page, &group.page, right), Some((p(2, 0), false)));
    let empty = Page::new(40, 30);
    assert_eq!(landing(&empty.page, &group.page, right), Some((p(2, 0), true)));
    assert_eq!(landing(&empty.page, &group.page, |_| false), None);
}
