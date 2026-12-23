// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points of a move take their places on the drawn page (docs/design/06a-by-hand.md §6.1 rules 4
//! and 5).

use crate::kit::{Page, TAG, find, fixed, id, p};
use ew_drafting::{
    Anchor, DraftPage, Follow, LabelKind, MarkAt, Moved, MovedPoint, Owner, Piece, Places, Pt, Rect, Side,
    TextRef, choose_places, measure, move_faults, settle_labels,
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
    assert_eq!(choose_places(&page, 0, &[Moved::Point(point)]), [2]);
}

/// A page with no more faults than before the move is changed nowhere.
#[test]
fn a_page_as_good_as_before_keeps_the_first_places() {
    let (page, point) = strip(&[on_the_designation(), clear()]);
    let has = measure(&page).faults_with_texts();
    assert!(has > 0);
    assert_eq!(choose_places(&page, has, &[Moved::Point(point)]), [0]);
}

/// Without a clear place the search ends at the place with the fewest faults, and never at one with more.
#[test]
fn without_a_clear_place_the_page_is_no_worse() {
    let (few, more) = (faults(through_a_text()), faults(on_the_designation()));
    assert!(0 < few && few < more, "{few} and {more}");
    let (page, point) = strip(&[on_the_designation(), through_a_text()]);
    assert_eq!(choose_places(&page, 0, &[Moved::Point(point)]), [1]);
    let (page, point) = strip(&[through_a_text(), on_the_designation()]);
    assert_eq!(choose_places(&page, 0, &[Moved::Point(point)]), [0]);
}

/// A point that lies on a symbol at its first place and on another point at its second goes there once that point has
/// gone: a second round over the points finds it.
#[test]
fn a_point_takes_the_place_another_leaves_in_the_second_round() {
    let mut b = Page::new(60, 40);
    for (name, x, y0, y1) in [("Y1", 40, 160, 200), ("Y2", 44, 188, 260)] {
        b.part(
            name,
            p(x, 0),
            (Pt::new(-8, y0), Pt::new(8, y1)),
            &[("1", Pt::new(0, y1), Side::Down)],
        );
    }
    let mut points = Vec::new();
    for (name, down, places) in [
        ("P", 176, [Pt::new(656, 176), Pt::new(720, 176)]),
        ("R", 320, [Pt::new(720, 184), Pt::new(720, 480)]),
    ] {
        let to = format!("{name}-end");
        let end = Pt::new(800, down);
        b.part(&to, end, (p(0, -1), p(2, 1)), &[("1", p(0, 0), Side::Left)]);
        let part = b.mark_in(name, places[0]);
        let places = places.map(|at| {
            (
                at,
                vec![at, Pt::new(at.x + 40, at.y), Pt::new(at.x + 40, end.y), end],
            )
        });
        let wire = b.wire(name, b.pin(name, "1"), b.pin(&to, "1"), &places[0].1);
        points.push(Moved::Point(MovedPoint {
            part,
            wire,
            places: places.to_vec(),
        }));
    }
    assert_eq!(measure(&b.page).findings.parts_on_parts.len(), 2);
    assert_eq!(choose_places(&b.page, 0, &points), [1, 1]);
}

/// An arrow on the name a mark prints at a core hides it, which the page's measure does not count: the point goes to the
/// place that leaves the name free.
#[test]
fn a_point_leaves_the_name_of_a_core_free() {
    let mut b = Page::new(60, 40);
    b.terminal("X1", p(20, 20));
    b.terminal("X2", p(20, 30));
    let core = b.wire(
        "core",
        b.pin("X1", "2"),
        b.pin("X2", "1"),
        &[p(20, 21), p(20, 29)],
    );
    let mark = b.mark("W", Rect::new(p(19, 25), p(21, 25)), true, &[core]);
    let name = Piece {
        anchor: Anchor::Crossing(core),
        rect: Rect::new(Pt::new(10, -18), Pt::new(34, -4)),
        text: Some(fixed(mark.0, Rect::new(Pt::new(0, 0), Pt::new(24, 14))).letters),
    };
    b.page.marks[0].follow = Some(Follow {
        at: MarkAt::Point(p(20, 25)),
        pieces: vec![name],
    });
    b.terminal("X3", p(40, 25));
    let places = [p(23, 24), p(27, 24)].map(|at| (at, vec![at, p(40, 24)]));
    let part = b.mark_in("P", places[0].0);
    let wire = b.wire("w", b.pin("P", "1"), b.pin("X3", "1"), &places[0].1);
    let point = Moved::Point(MovedPoint {
        part,
        wire,
        places: places.to_vec(),
    });
    assert_eq!(measure(&b.page).faults_with_texts(), 0);
    assert_eq!(move_faults(&b.page), 1);
    assert_eq!(choose_places(&b.page, 0, &[point]), [1]);
}
