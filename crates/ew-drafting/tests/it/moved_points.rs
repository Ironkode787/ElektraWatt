// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points of a move take their places on the drawn page (docs/design/06a-texts-window.md §6.1 rules 4
//! and 5).

use crate::kit::{Page, TAG, find, fixed, id, p};
use ew_drafting::{
    DraftPage, LabelKind, MovedPoint, Owner, Places, Pt, Rect, TextRef, choose_places, measure, settle_labels,
};

/// On the strip's designation, beside its terminal.
fn on_the_designation() -> Vec<Pt> {
    vec![p(19, 20), p(19, 17), p(20, 17), p(20, 19)]
}

/// Beside the terminal's line, its wire through a text.
fn through_a_text() -> Vec<Pt> {
    vec![p(16, 18), p(20, 18), p(20, 19)]
}

/// Above the texts, on the terminal's line.
fn clear() -> Vec<Pt> {
    vec![p(20, 10), p(20, 19)]
}

/// A strip's first terminal with texts all round it but for the room its designation takes, and the interruption point
/// of its wire at the first of `routes`, each led from the point to the terminal.
fn strip(routes: &[Vec<Pt>]) -> (DraftPage, MovedPoint) {
    let mut b = Page::new(60, 40);
    let x = b.terminal("X1", p(20, 20));
    b.label(
        Owner::Part(x),
        1,
        LabelKind::StripTag,
        TAG,
        Places::At(Vec::new()),
    );
    for (x0, y0, x1, y1) in [(230, 270, 312, 312), (230, 328, 312, 370), (345, 270, 420, 370)] {
        let wall = Rect::new(Pt::new(x0, y0), Pt::new(x1, y1));
        b.page.fixed_texts.push(fixed(id("wall"), wall));
    }
    let part = b.mark_in("P", routes[0][0]);
    let wire = b.wire("w", b.pin("P", "1"), b.pin("X1", "1"), &routes[0]);
    let places = routes.iter().map(|r| (r[0], r.clone())).collect();
    (b.page, MovedPoint { part, wire, places })
}

/// The faults of the page with the point at the end of `route`.
fn faults(route: Vec<Pt>) -> usize {
    measure(&strip(&[route]).0).faults_with_texts()
}

/// A point whose first place takes the room of a strip's designation goes to the first place that leaves none of the
/// page's texts on anything, past one that clears the designation alone and before another clear one.
#[test]
fn a_point_on_a_designation_takes_the_first_place_where_both_read() {
    let routes = [
        on_the_designation(),
        through_a_text(),
        clear(),
        vec![p(20, 9), p(20, 19)],
    ];
    let (page, point) = strip(&routes);
    let designation = page.labels.iter().find(|l| l.kind == LabelKind::StripTag);
    let designation = designation.expect("the strip's").id;
    let on = measure(&page).findings;
    assert!(
        (on.texts_on_parts.iter().any(|(l, _)| *l == designation))
            || on.across_texts.iter().any(|x| x.1 == TextRef::Label(designation)),
        "at first it lies on the arrow or its wire: {:?}",
        find(&settle_labels(&page), designation)
    );
    assert_eq!(faults(clear()), 0);
    assert_eq!(choose_places(&page, 0, &[point]), [2]);
}

/// A page with no more faults than before the move is changed nowhere.
#[test]
fn a_page_as_good_as_before_keeps_the_first_places() {
    let (page, point) = strip(&[on_the_designation(), clear()]);
    let has = measure(&page).faults_with_texts();
    assert!(has > 0);
    assert_eq!(choose_places(&page, has, &[point]), [0]);
}

/// Without a clear place the search ends at the place with the fewest faults, and never at one with more.
#[test]
fn without_a_clear_place_the_page_is_no_worse() {
    let (few, more) = (faults(through_a_text()), faults(on_the_designation()));
    assert!(0 < few && few < more, "{few} and {more}");
    let (page, point) = strip(&[on_the_designation(), through_a_text()]);
    assert_eq!(choose_places(&page, 0, &[point]), [1]);
    let (page, point) = strip(&[through_a_text(), on_the_designation()]);
    assert_eq!(choose_places(&page, 0, &[point]), [0]);
}
