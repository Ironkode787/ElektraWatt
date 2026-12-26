// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text placer (docs/design/06a-drafting.md §5) on small pages.

use crate::kit::{Page, SHORT, TAG, find, fixed, id, p, s, tag_of};
use ew_drafting::consts::LABEL_CLEAR;
use ew_drafting::{
    DraftPage, FixedText, LabelId, LabelKind, Owner, PartId, Places, Pt, Rect, Settled, Side, TextRef,
    settle_labels,
};

/// Whether no two settled labels come nearer than [`LABEL_CLEAR`].
fn apart(settled: &[Settled]) -> bool {
    settled.iter().enumerate().all(|(i, a)| {
        settled[i + 1..]
            .iter()
            .all(|b| !a.rect.grown(LABEL_CLEAR).overlaps(b.rect))
    })
}

/// Two like parts side by side, the second's tag's first place on the first's body: both tags stand clear, at one
/// place for the row (the row rule).
#[test]
fn two_tags_whose_first_places_overlap_both_stand_clear() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(10, 10));
    b.device("K2", p(13, 10));
    // K2's tag at the upper left of K2 would stand on K1's body.
    let settled = settle_labels(&b.page);
    let (k1, k2) = (find(&settled, tag_of("K1")), find(&settled, tag_of("K2")));
    assert!(apart(&settled), "{settled:?}");
    let bodies: Vec<Rect> = b.page.parts.iter().map(|x| x.bounds()).collect();
    for t in [k1, k2] {
        assert!(!bodies.iter().any(|r| r.overlaps(t.rect)), "{t:?} on a body");
    }
    assert_eq!(k1.rank, k2.rank, "one place for the row");
    assert!(k2.rank > 0, "not the place the second's tag cannot take");
}

/// A wire across a tag's first place: the tag stands at its second.
#[test]
fn a_wire_across_a_tags_first_place_sends_it_to_its_second() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(10, 10));
    let alone = find(&settle_labels(&b.page), tag_of("K1"));
    assert_eq!(alone.rank, 0);
    // A wire from elsewhere runs through the upper left corner's place.
    let (a, c) = (b.junction("a", p(2, 10)), b.junction("c", p(2, 20)));
    let y = alone.rect.centre().y;
    b.wire(
        "w",
        a,
        c,
        &[
            p(2, 10),
            Pt::new(s(8), s(10)),
            Pt::new(s(8), y),
            Pt::new(s(8), s(20)),
            p(2, 20),
        ],
    );
    let moved = find(&settle_labels(&b.page), tag_of("K1"));
    assert_eq!(moved.rank, 1, "the upper right: {moved:?}");
    assert!(moved.rect.x0 > s(11), "right of the body: {moved:?}");
}

/// A label leaves its first place only when something stands there: a wire moved elsewhere moves no label.
#[test]
fn moving_an_unrelated_wire_moves_no_label() {
    let mut b = Page::new(60, 40);
    b.device("K1", p(10, 10));
    b.device("K2", p(30, 10));
    let (a, c) = (b.junction("a", p(40, 30)), b.junction("c", p(50, 30)));
    b.wire("w", a, c, &[p(40, 30), p(50, 30)]);
    let before = settle_labels(&b.page);
    for w in &mut b.page.wires {
        w.route = vec![p(40, 30), p(40, 34), p(50, 34), p(50, 30)];
    }
    assert_eq!(settle_labels(&b.page), before);
}

/// The result is the same whatever the order of the page's lists.
#[test]
fn the_result_does_not_depend_on_the_order_of_the_lists() {
    let mut b = Page::new(40, 30);
    for (i, x) in [10, 13, 16, 19].into_iter().enumerate() {
        b.device(&format!("K{i}"), p(x, 10));
    }
    let (a, c) = (b.junction("a", p(2, 12)), b.junction("c", p(30, 12)));
    b.wire("w", a, c, &[p(2, 12), p(30, 12)]);
    let forward = settle_labels(&b.page);
    let mut reversed: DraftPage = b.page.clone();
    reversed.labels.reverse();
    reversed.parts.reverse();
    reversed.wires.reverse();
    reversed.junctions.reverse();
    assert_eq!(settle_labels(&reversed), forward);
}

/// A text never stands on a pin text of a drawn box, even where its first place lies on one.
#[test]
fn a_text_never_stands_on_a_pin_text_of_a_box() {
    let mut b = Page::new(60, 40);
    let card = b.card("A1", p(10, 20), (20, 6), &[2, 7, 12, 17], true);
    let pin_texts: Vec<Rect> = b.page.fixed_texts.iter().map(|t| t.rect).collect();
    // A data text whose own place is inside the box, over the first pin text.
    let data = b.label(
        Owner::Part(card),
        3,
        LabelKind::BoxData,
        (40, 10),
        Places::At(vec![Pt::new(s(2) - 10, 4)]),
    );
    let settled = settle_labels(&b.page);
    let d = find(&settled, data);
    assert!(d.rank > 0);
    for t in &settled {
        assert!(
            !pin_texts.iter().any(|r| r.overlaps(t.rect)),
            "{t:?} on a pin text"
        );
    }
}

/// The block rule: a symbol's tag and the data under it move together, line under line.
#[test]
fn the_texts_of_one_side_move_as_a_block() {
    let mut b = Page::new(40, 30);
    let k = b.part(
        "K1",
        p(10, 10),
        (p(-1, 0), p(1, 4)),
        &[
            ("1", p(0, 0), ew_drafting::Side::Up),
            ("2", p(0, 4), ew_drafting::Side::Down),
        ],
    );
    let left = -s(1) - LABEL_CLEAR - TAG.0;
    let tag = b.label(
        Owner::Part(k),
        0,
        LabelKind::Tag,
        TAG,
        Places::At(vec![Pt::new(left, 0)]),
    );
    let data = b.label(
        Owner::Part(k),
        1,
        LabelKind::Data,
        TAG,
        Places::At(vec![Pt::new(left, 12)]),
    );
    let before = settle_labels(&b.page);
    let offset = |set: &[Settled]| {
        find(set, data)
            .rect
            .top_left()
            .minus(find(set, tag).rect.top_left())
    };
    // Something on the left of the symbol sends the whole block away.
    b.page
        .fixed_texts
        .push(fixed(id("note"), Rect::new(p(6, 9), p(8, 11))));
    let after = settle_labels(&b.page);
    assert_ne!(find(&after, tag).rect, find(&before, tag).rect);
    assert_eq!(offset(&after), offset(&before), "line under line: {after:?}");
    assert_eq!(find(&after, tag).rank, find(&after, data).rank);
}

/// A block of two lines (a tag and its data) whose places beside the symbol are all taken stays by its symbol: its
/// place "one line lower" is one line past the place under the body, not the block's height, so the block never stands
/// further from its part than one line and the gaps.
#[test]
fn a_block_of_two_lines_stays_within_one_line_of_its_part() {
    let mut b = Page::new(40, 30);
    let k = b.part(
        "K1",
        p(10, 10),
        (p(-1, 0), p(1, 4)),
        &[
            ("1", p(0, 0), ew_drafting::Side::Up),
            ("2", p(0, 4), ew_drafting::Side::Down),
        ],
    );
    let left = -s(1) - LABEL_CLEAR - TAG.0;
    let tag = b.label(
        Owner::Part(k),
        0,
        LabelKind::Tag,
        TAG,
        Places::At(vec![Pt::new(left, 0)]),
    );
    b.label(
        Owner::Part(k),
        1,
        LabelKind::Data,
        TAG,
        Places::At(vec![Pt::new(left, 12)]),
    );
    // Everything round the symbol down to a step under it is taken.
    b.page
        .fixed_texts
        .push(fixed(id("note"), Rect::new(p(4, 4), p(16, 15))));
    let r = find(&settle_labels(&b.page), tag).rect;
    let body = Rect::new(p(9, 10), p(11, 14));
    let gap = (body.x0 - r.x1)
        .max(r.x0 - body.x1)
        .max(body.y0 - r.y1)
        .max(r.y0 - body.y1);
    assert!(
        gap <= 2 * LABEL_CLEAR + TAG.1,
        "{r:?} is {gap} ticks from its part"
    );
}

/// The two-rows rule: tags of a row wider than its pitch stand in two rows, every second one a line lower.
#[test]
fn tags_wider_than_their_rows_pitch_stand_in_two_rows() {
    let mut b = Page::new(60, 30);
    let xs = [10, 12, 14, 16, 18];
    for (i, x) in xs.into_iter().enumerate() {
        // Lamps of a row two steps apart, their pins sideways, each with a tag wider than the pitch under it.
        let t = b.part(
            &format!("X{i}"),
            p(x, 10),
            (Pt::new(-6, -6), Pt::new(6, 6)),
            &[
                ("1", Pt::new(-6, 0), ew_drafting::Side::Left),
                ("2", Pt::new(6, 0), ew_drafting::Side::Right),
            ],
        );
        b.label(
            Owner::Part(t),
            0,
            LabelKind::Tag,
            (40, 10),
            Places::At(vec![Pt::new(-20, 6 + LABEL_CLEAR)]),
        );
    }
    let settled = settle_labels(&b.page);
    assert!(apart(&settled), "{settled:?}");
    let ys: Vec<i32> = (0..xs.len())
        .map(|i| {
            find(
                &settled,
                LabelId {
                    owner: id(&format!("X{i}")),
                    n: 0,
                },
            )
            .rect
            .y0
        })
        .collect();
    assert_eq!(ys[0], ys[2]);
    assert_eq!(ys[2], ys[4]);
    assert_eq!(ys[1], ys[3]);
    assert!(ys[1] > ys[0], "{ys:?}");
}

/// A wire's number stands along its wire: above a horizontal stretch, right of a vertical one and turned.
#[test]
fn a_wire_number_stands_along_its_wire() {
    let mut b = Page::new(60, 40);
    let (a, c, d) = (
        b.junction("a", p(5, 5)),
        b.junction("c", p(40, 5)),
        b.junction("d", p(40, 35)),
    );
    let flat = b.wire("flat", a, c, &[p(5, 5), p(40, 5)]);
    let tall = b.wire("tall", c, d, &[p(40, 5), p(40, 35)]);
    for w in [flat, tall] {
        b.label(
            Owner::Wire(w),
            0,
            LabelKind::WireNumber,
            (30, 10),
            Places::AlongWire,
        );
    }
    let settled = settle_labels(&b.page);
    let f = find(&settled, LabelId { owner: flat.0, n: 0 });
    let t = find(&settled, LabelId { owner: tall.0, n: 0 });
    assert!(
        !f.turned && f.rect.y1 < s(5) && f.rect.x0 > s(5) && f.rect.x1 < s(40),
        "{f:?}"
    );
    assert!(
        t.turned && t.rect.x0 > s(40) && t.rect.size() == (10, 30),
        "{t:?}"
    );
}

/// A label of a part that is no longer on the page is left out, and nothing panics.
#[test]
fn a_label_without_its_owner_is_left_out() {
    let mut b = Page::new(20, 20);
    let ghost = PartId(id("gone"));
    b.label(
        Owner::Part(ghost),
        0,
        LabelKind::Tag,
        TAG,
        Places::At(vec![Pt::new(0, 0)]),
    );
    assert!(settle_labels(&b.page).is_empty());
}

/// A cable mark across vertical wires: its type before the line, its tag after it.
#[test]
fn a_cable_marks_type_stands_before_its_line_and_its_tag_after_it() {
    let mut b = Page::new(60, 40);
    let (a, c, d, e) = (
        b.junction("a", p(20, 5)),
        b.junction("c", p(20, 35)),
        b.junction("d", p(22, 5)),
        b.junction("e", p(22, 35)),
    );
    let w1 = b.wire("w1", a, c, &[p(20, 5), p(20, 35)]);
    let w2 = b.wire("w2", d, e, &[p(22, 5), p(22, 35)]);
    let m = b.mark(
        "W1",
        Rect::new(Pt::new(s(19), s(20)), Pt::new(s(23), s(20))),
        true,
        &[w1, w2],
    );
    let tag = b.label(
        Owner::Mark(m),
        0,
        LabelKind::CableTag,
        TAG,
        Places::At(Vec::new()),
    );
    let kind = b.label(
        Owner::Mark(m),
        1,
        LabelKind::CableType,
        (40, 8),
        Places::At(Vec::new()),
    );
    let settled = settle_labels(&b.page);
    let (t, k) = (find(&settled, tag), find(&settled, kind));
    assert!(k.rect.x1 < s(19) && t.rect.x0 > s(23), "{k:?} {t:?}");
    assert_eq!((t.rank, k.rank), (0, 0));
}

/// A short run between a sensor and its terminal, marked again: a pin's text and a caption stand over the bar on both
/// sides, and under the bar's ends runs the wire. A tag whose mark prints no type stands beside the wire under the bar,
/// right of it, else left; where a type stands there, the tag does not take its place.
#[test]
fn a_marks_tag_without_a_type_stands_under_the_bar_too() {
    let run = |right: bool, typed: bool| {
        let mut b = Page::new(60, 40);
        let (a, c) = (b.junction("a", p(20, 5)), b.junction("c", p(20, 35)));
        let w = b.wire("w", a, c, &[p(20, 5), p(20, 35)]);
        let bar = Rect::new(Pt::new(s(20) - 8, s(20)), Pt::new(s(20) + 8, s(20)));
        let m = b.mark("W1", bar, true, &[w]);
        let over = |x0, x1| Rect::new(Pt::new(x0, s(20) - 20), Pt::new(x1, s(20) - 1));
        let mut taken = vec![over(s(10), bar.x0 - 2), over(bar.x1 + 2, s(30))];
        if !right {
            taken.push(Rect::new(Pt::new(bar.x1 + 2, s(20) + 2), p(30, 22)));
        }
        for (i, rect) in taken.into_iter().enumerate() {
            b.page.fixed_texts.push(fixed(id(&format!("t{i}")), rect));
        }
        let mut label = |n, kind| b.label(Owner::Mark(m), n, kind, TAG, Places::At(Vec::new()));
        let tag = label(0, LabelKind::CableTag);
        let kind = typed.then(|| label(1, LabelKind::CableType));
        let settled = settle_labels(&b.page);
        assert!(apart(&settled), "{settled:?}");
        (
            find(&settled, tag).rect,
            kind.map(|k| find(&settled, k).rect),
            bar,
        )
    };
    let (tag, _, bar) = run(true, false);
    assert!(tag.x0 > bar.x1 && tag.y0 > bar.y1, "{tag:?}");
    let (tag, _, bar) = run(false, false);
    assert!(tag.x1 < bar.x0 && tag.y0 > bar.y1, "{tag:?}");
    let (tag, kind, bar) = run(true, true);
    let kind = kind.expect("the type");
    assert!(kind.x0 > bar.x1 && kind.y0 > bar.y1, "{kind:?}");
    assert!(
        tag.x0 < bar.x1 && tag.x1 > bar.x0,
        "over or under the bar as before: {tag:?}"
    );
}

/// The first mark of a sensor's lead: its tag and the symbol's tag stand left of the bar, the next sensor's tag under it
/// on the right, and the last core's name over its end. The type stands over the bar past that name, a step further out
/// for a longer one.
#[test]
fn a_marks_type_stands_past_the_last_cores_name() {
    let past = |name: i32| {
        let mut b = Page::new(60, 40);
        let wires = [("w1", 20), ("w2", 24)].map(|(n, x)| {
            let a = b.junction(&format!("{n}a"), p(x, 5));
            let c = b.junction(&format!("{n}c"), p(x, 35));
            b.wire(n, a, c, &[p(x, 5), p(x, 35)])
        });
        let bar = Rect::new(Pt::new(s(20) - 8, s(20)), Pt::new(s(24) + 8, s(20)));
        let m = b.mark("W1", bar, true, &wires);
        let core = Rect::new(Pt::new(bar.x1 + 1, s(20) - 12), Pt::new(bar.x1 + name, s(20) - 2));
        let taken = [
            core,
            Rect::new(p(10, 18), Pt::new(bar.x0 - 2, s(22))),
            Rect::new(Pt::new(bar.x1 + 30, s(20) + 2), p(40, 22)),
            Rect::new(Pt::new(s(20) + 2, s(20) + 2), Pt::new(s(24) - 2, s(22))),
        ];
        for (i, rect) in taken.into_iter().enumerate() {
            b.page.fixed_texts.push(fixed(id(&format!("t{i}")), rect));
        }
        let kind = b.label(
            Owner::Mark(m),
            1,
            LabelKind::CableType,
            (40, 10),
            Places::At(Vec::new()),
        );
        let r = find(&settle_labels(&b.page), kind).rect;
        assert!(r.y1 < bar.y0 && r.x0 >= core.x1 + LABEL_CLEAR, "{name}: {r:?}");
        r.x0 - bar.x1
    };
    let (short, long) = (past(16), past(30));
    assert_eq!(long - short, s(1));
}

/// A tag whose author's place leaves the drawing area is moved in to stand clear of the frame's line, as a text beside
/// a line does, not flush against it.
#[test]
fn a_tag_moved_into_the_drawing_area_keeps_clear_of_its_line() {
    let mut b = Page::new(40, 30);
    let k1 = b.device("K1", p(4, 10));
    let tag = b.label(
        Owner::Part(k1),
        0,
        LabelKind::Tag,
        TAG,
        Places::At(vec![Pt::new(s(-6), 0)]),
    );
    let t = find(&settle_labels(&b.page), tag);
    assert_eq!((t.rank, t.rect.x0), (1, LABEL_CLEAR), "{t:?}");
}

/// The stacked-marks rule (§5.3): of marks set two steps apart, the name its author put above the arrow would stand
/// on the mark above it; it stands in line with its wire beyond its arrow, and nothing clashes. A mark that stands
/// alone keeps its name where its author put it.
#[test]
fn the_name_of_a_mark_stacked_under_another_stands_in_line_beyond_its_arrow() {
    let mut b = Page::new(40, 30);
    let size = (30, 24);
    let above = Pt::new(-s(2), -s(1) / 2 - LABEL_CLEAR - size.1);
    let mut named = |mark: &str, at: Pt| {
        let part = b.mark_in(mark, at);
        b.label(
            Owner::Part(part),
            0,
            LabelKind::MarkName,
            size,
            Places::At(vec![above]),
        )
    };
    let (_, under, alone) = (
        named("m0", p(10, 10)),
        named("m1", p(10, 12)),
        named("m2", p(10, 22)),
    );
    let settled = settle_labels(&b.page);
    assert!(apart(&settled), "{settled:?}");
    let bodies: Vec<Rect> = b.page.parts.iter().map(|x| x.bounds()).collect();
    for t in &settled {
        assert!(!bodies.iter().any(|r| r.overlaps(t.rect)), "{t:?} on an arrow");
    }
    // In line: beyond the arrow's tail (the arrow lies from 8 to 10 steps), the wire's line through its height.
    let r = find(&settled, under).rect;
    assert!(r.x1 <= s(8) && r.y0 < s(12) && s(12) < r.y1, "{r:?}");
    assert_eq!(find(&settled, alone).rect.top_left(), p(10, 22).plus(above));
}

/// A chain drawn as one line: the long wire runs from 4 to 40 steps, the short one along it from 4 to 22, where it
/// leaves down to a pin two steps below. The long wire's number stands on the part only it runs along, the short
/// one's on the stretch it shares (its own leg is too short for it), and a third wire that rises from that pin
/// through the line (an edit beside the long wire's own part) moves neither.
#[test]
fn a_wire_number_stands_where_no_other_wire_runs_along_it() {
    let settle = |riser: bool| {
        let mut b = Page::new(60, 40);
        b.device("K1", p(22, 9));
        let pin = b.pin("K1", "1");
        let (a, c) = (b.junction("a", p(4, 7)), b.junction("c", p(40, 7)));
        let long = b.wire("long", a, c, &[p(4, 7), p(40, 7)]);
        let short = b.wire("short", a, pin, &[p(4, 7), p(22, 7), p(22, 9)]);
        if riser {
            let top = b.junction("top", p(22, 2));
            b.wire("riser", pin, top, &[p(22, 9), p(22, 2)]);
        }
        let labels = [long, short].map(|w| {
            b.label(
                Owner::Wire(w),
                0,
                LabelKind::WireNumber,
                (32, 10),
                Places::AlongWire,
            )
        });
        let settled = settle_labels(&b.page);
        labels.map(|l| find(&settled, l).rect)
    };
    let [long, short] = settle(false);
    assert!(
        long.x0 > s(22) && long.y1 < s(7),
        "the long wire's own part: {long:?}"
    );
    assert!(
        short.x1 < s(22) && short.y1 < s(7),
        "the short wire's stretch: {short:?}"
    );
    assert_eq!(
        settle(true),
        [long, short],
        "a riser beside them moves neither number"
    );
}

/// Wire labels along short segments slide to clear obstacles and fall back to secondary straight stretches
/// when the longest stretch is blocked.
#[test]
fn wire_label_slides_on_short_segment_and_tries_secondary_stretch() {
    let mut b = Page::new(60, 40);
    let (a, c) = (b.junction("a", p(10, 10)), b.junction("c", p(16, 14)));
    // L-shaped wire: horizontal stretch 6 steps (96 ticks), vertical stretch 4 steps (64 ticks < 36 + NUMBER_ROOM).
    let w = b.wire("w", a, c, &[p(10, 10), p(16, 10), p(16, 14)]);
    let lbl = b.label(
        Owner::Wire(w),
        0,
        LabelKind::WireNumber,
        (36, 10),
        Places::AlongWire,
    );
    // Block the entire horizontal stretch (both above and below) while leaving the shorter vertical stretch clear.
    b.page
        .fixed_texts
        .push(fixed(id("blk"), Rect::new(p(9, 8), p(15, 12))));
    let settled = settle_labels(&b.page);
    let placed = find(&settled, lbl);
    // Must have moved onto the shorter vertical stretch, clear of the blocker.
    assert!(
        !b.page.fixed_texts[0].rect.overlaps(placed.rect),
        "label fell back to secondary stretch: {placed:?}"
    );
    assert!(
        placed.turned,
        "placed vertically on secondary stretch: {placed:?}"
    );
}

/// The number of a wire too short to hold it along the line stands level beside the line's middle, past the numbers of
/// the two pins it joins, and on none of them: a contact one step under a contact.
#[test]
fn the_number_of_a_short_wire_stands_level_past_its_pins_numbers() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(10, 6));
    b.device("K2", p(10, 11));
    for (k, pin) in [("K1", "2"), ("K2", "1")] {
        let part = PartId(id(k));
        let at = b.at(b.pin(k, pin));
        // Right of the pin's line at the pin's outer end.
        let up = if pin == "1" {
            -10 - LABEL_CLEAR
        } else {
            LABEL_CLEAR
        };
        let rel = at.minus(b.page.parts.iter().find(|q| q.id == part).expect("the part").at);
        b.label(
            Owner::Part(part),
            1,
            LabelKind::PinNumber(b.pin_id(k, pin)),
            SHORT,
            Places::At(vec![rel.plus(Pt::new(LABEL_CLEAR, up))]),
        );
    }
    let w = b.run("w", b.pin("K1", "2"), b.pin("K2", "1"), &[]);
    let number = b.label(
        Owner::Wire(w),
        0,
        LabelKind::WireNumber,
        (46, 10),
        Places::AlongWire,
    );
    let settled = settle_labels(&b.page);
    let placed = find(&settled, number);
    assert!(!placed.turned, "level: {placed:?}");
    assert_eq!(
        placed.rect.centre().y,
        s(10) + 8,
        "at the line's middle: {placed:?}"
    );
    assert!(
        settled
            .iter()
            .all(|o| o.id == number || !o.rect.overlaps(placed.rect)),
        "on no other text: {settled:?}"
    );
}

/// With no clear place left, a text goes across a wire rather than onto another text (06a-measure-model §1.2: two texts
/// on each other cannot be read), though that place stands further down its list and however many wires cross it: the
/// two of the last row cost more together than a text does.
#[test]
fn a_tag_without_a_clear_place_crosses_wires_rather_than_a_text() {
    for wires in [1, 2] {
        let mut b = Page::new(40, 30);
        b.device("K1", p(10, 10));
        let first = find(&settle_labels(&b.page), tag_of("K1"));
        // The second place, the upper right: where the tag goes when the first is taken.
        let second = {
            let mut probe = Page::new(40, 30);
            probe.device("K1", p(10, 10));
            probe.page.fixed_texts.push(fixed(id("blk"), first.rect));
            find(&settle_labels(&probe.page), tag_of("K1"))
        };
        assert_eq!(second.rank, 1, "{second:?}");
        // Wires run down through it, each from the pin of a part below.
        for n in 0..wires {
            let x = second.rect.x0 + (n + 1) * second.rect.size().0 / (wires + 1);
            let (part, end) = (format!("K{}", n + 2), format!("j{n}"));
            b.part(
                &part,
                Pt::new(x, s(14)),
                (p(-1, 0), p(1, 4)),
                &[("1", p(0, 0), Side::Up)],
            );
            let (a, c) = (b.pin(&part, "1"), b.junction(&end, Pt::new(x, s(4))));
            b.wire(&format!("w{n}"), a, c, &[Pt::new(x, s(14)), Pt::new(x, s(4))]);
        }
        // Texts on every other place: all around but the second.
        let around = |x0: i32, y0: i32, x1: i32, y1: i32| Rect::new(Pt::new(x0, y0), Pt::new(x1, y1));
        let far = s(30);
        let r = second.rect.grown(LABEL_CLEAR + 1);
        b.page.fixed_texts.extend(
            [
                around(0, 0, far, r.y0),
                around(0, r.y1, far, far),
                around(0, r.y0, r.x0, r.y1),
                around(r.x1, r.y0, far, r.y1),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, rect)| fixed(id(&format!("blk{i}")), rect)),
        );
        let placed = find(&settle_labels(&b.page), tag_of("K1"));
        assert_eq!(placed.rank, 1, "across {wires} wire(s), on no text: {placed:?}");
    }
}

/// A text flush against another, without a gap, stands on it: the label moves to its next place.
#[test]
fn a_text_flush_against_another_moves() {
    let mut b = Page::new(60, 40);
    let k1 = b.part("K1", p(10, 10), (p(-1, 0), p(1, 2)), &[]);
    let places = Places::At(vec![Pt::new(-60, 0)]);
    let label = b.label(Owner::Part(k1), 0, LabelKind::Data, (40, 12), places);
    let first = find(&settle_labels(&b.page), label);
    assert_eq!(first.rank, 0);
    let Rect { x1, y0, y1, .. } = first.rect;
    b.page.fixed_texts.push(fixed(
        id("flush"),
        Rect {
            x0: x1,
            y0,
            x1: x1 + 40,
            y1,
        },
    ));
    assert!(find(&settle_labels(&b.page), label).rank > 0);
}

/// A wire label whose preferred place crosses a pin-incident wire moves to a clear higher-rank slid place
/// rather than sitting across the pin wire.
#[test]
fn wire_label_avoids_pin_incident_wire_crossing() {
    let mut b = Page::new(60, 40);
    // Horizontal wire whose midpoint sits right where a pin-incident vertical wire leaves K1's pin.
    b.device("K1", p(20, 10));
    let k1_pin = b.pin("K1", "1"); // at (20, 10)
    let j_top = b.junction("jt", p(20, 4));
    b.wire("pinw", k1_pin, j_top, &[p(20, 10), p(20, 4)]);

    let (jl, jr) = (b.junction("jl", p(14, 7)), b.junction("jr", p(26, 7)));
    let hw = b.wire("hw", jl, jr, &[p(14, 7), p(26, 7)]);
    let lbl = b.label(
        Owner::Wire(hw),
        0,
        LabelKind::WireNumber,
        (32, 10),
        Places::AlongWire,
    );
    let settled = settle_labels(&b.page);
    let placed = find(&settled, lbl);
    // The pin wire runs along x = s(20) for y in [s(4), s(10)]: the settled label must not straddle x = s(20).
    assert!(
        placed.rect.x1 < s(20) || placed.rect.x0 > s(20),
        "wire label slid clear of pin-incident wire at x={}: {placed:?}",
        s(20)
    );
}

/// `draw_marks` keeps `piece.text` out of `Mark.line` (putting it in `fixed_texts`), and `mark_places`
/// offers above/below fallback places when both ends of a horizontal mark bar are blocked.
#[test]
fn draw_marks_excludes_text_pieces_from_line_and_mark_places_has_fallbacks() {
    let mut b = Page::new(60, 40);
    let (a1, c1) = (b.junction("a1", p(18, 10)), b.junction("c1", p(18, 30)));
    let (a2, c2) = (b.junction("a2", p(24, 10)), b.junction("c2", p(24, 30)));
    let w1 = b.wire("w1", a1, c1, &[p(18, 10), p(18, 30)]);
    let w2 = b.wire("w2", a2, c2, &[p(24, 10), p(24, 30)]);
    let m = ew_drafting::MarkId(id("m1"));
    b.page.marks.push(ew_drafting::Mark {
        id: m,
        line: Rect::new(p(17, 20), p(25, 20)),
        wires: vec![w1, w2],
        horizontal: true,
        follow: Some(ew_drafting::Follow {
            at: ew_drafting::MarkAt::Point(p(21, 20)),
            pieces: vec![
                ew_drafting::Piece {
                    anchor: ew_drafting::Anchor::First,
                    rect: Rect::new(Pt::new(-16, 0), Pt::new(0, 0)),
                    text: None,
                },
                ew_drafting::Piece {
                    anchor: ew_drafting::Anchor::Last,
                    rect: Rect::new(Pt::new(0, 0), Pt::new(16, 0)),
                    text: None,
                },
                // Tall rotated core text piece: must go into fixed_texts, NOT bloat Mark.line!
                ew_drafting::Piece {
                    anchor: ew_drafting::Anchor::Crossing(w1),
                    rect: Rect::new(Pt::new(2, -40), Pt::new(12, -4)),
                    text: Some(ew_drafting::Letters([Pt::default(); 4])),
                },
            ],
        }),
    });
    let tag = b.label(
        Owner::Mark(m),
        0,
        LabelKind::CableTag,
        (36, 10),
        Places::At(Vec::new()),
    );
    ew_drafting::marks::draw_marks(&mut b.page);
    // Mark.line must stay at y = s(20) (bar only), not expand up to y = s(20) - 40.
    assert_eq!(b.page.marks[0].line.y0, s(20));
    assert_eq!(b.page.marks[0].line.y1, s(20));
    assert!(
        b.page
            .fixed_texts
            .iter()
            .any(|t| t.owner == m.0 && t.rect.y0 == s(20) - 40),
        "text piece registered as fixed_text: {:?}",
        b.page.fixed_texts
    );
    // Block left and right ends of the bar (clear of the bar itself): mark_places must fall back above or below!
    b.page.fixed_texts.push(fixed(
        id("blk_l"),
        Rect::new(Pt::new(s(12), s(19)), Pt::new(s(17) - 1, s(21))),
    ));
    b.page.fixed_texts.push(fixed(
        id("blk_r"),
        Rect::new(Pt::new(s(25) + 1, s(19)), Pt::new(s(30), s(21))),
    ));
    let settled = settle_labels(&b.page);
    let placed = find(&settled, tag);
    assert!(
        placed.rect.y1 < s(20) || placed.rect.y0 > s(20),
        "tag used above/below fallback place: {placed:?}"
    );
}

/// The last core's upright name stands over the right end of its mark's bar: where the place left of the bar is taken, a
/// tag stands past that name, and its type under it, clear of the symbol's designation on the bar's left.
#[test]
fn a_mark_s_tag_stands_past_the_last_core_s_name() {
    let mut b = Page::new(60, 40);
    let (a1, c1) = (b.junction("a1", p(18, 10)), b.junction("c1", p(18, 30)));
    let (a2, c2) = (b.junction("a2", p(26, 10)), b.junction("c2", p(26, 30)));
    let w1 = b.wire("w1", a1, c1, &[p(18, 10), p(18, 30)]);
    let w2 = b.wire("w2", a2, c2, &[p(26, 10), p(26, 30)]);
    let m = ew_drafting::MarkId(id("m1"));
    let line = Rect::new(p(17, 20), p(27, 20));
    b.page.marks.push(ew_drafting::Mark {
        id: m,
        line,
        wires: vec![w1, w2],
        horizontal: true,
        follow: None,
    });
    let tag = b.label(
        Owner::Mark(m),
        0,
        LabelKind::CableTag,
        (74, 29),
        Places::At(Vec::new()),
    );
    let kind = b.label(
        Owner::Mark(m),
        1,
        LabelKind::CableType,
        (47, 20),
        Places::At(Vec::new()),
    );
    // Each core's name above the bar, right of its wire: the last one reaches past the bar's end.
    let name = |x: i32| Rect::new(Pt::new(x + 10, line.y0 - 18), Pt::new(x + 26, line.y0 - 2));
    let last = name(s(26));
    assert!(last.x1 > line.x1);
    // What stands left of the bar: a strip's designation above it, the symbol's own under it.
    let (over, under) = (
        Rect::new(
            Pt::new(line.x0 - 70, line.y0 - 50),
            Pt::new(line.x0 - 40, line.y0 - 28),
        ),
        Rect::new(
            Pt::new(line.x0 - 90, line.y0 + 9),
            Pt::new(line.x0 - 14, line.y0 + 38),
        ),
    );
    for (owner, rect) in [
        (m.0, name(s(18))),
        (m.0, last),
        (id("strip"), over),
        (id("symbol"), under),
    ] {
        b.page.fixed_texts.push(fixed(owner, rect));
    }
    let settled = settle_labels(&b.page);
    let (tag, kind) = (find(&settled, tag).rect, find(&settled, kind).rect);
    for r in [tag, kind] {
        for t in &b.page.fixed_texts {
            assert!(!t.rect.overlaps(r), "{r:?} lies on {:?}", t.rect);
        }
        assert!(!r.overlaps(line), "{r:?} lies on the bar");
    }
    assert!(tag.x0 >= last.x1, "{tag:?} past {last:?}");
    assert!(kind.y0 >= tag.y1, "{kind:?} under {tag:?}");
}

/// The data of a drawn box with pins on its left edge (a card's supply pins) stand left of it line under line, each on
/// a line of its own that no pin's way out crosses: before, the second line stood on the first supply pin.
#[test]
fn a_box_s_data_stand_clear_of_the_pins_on_its_left_edge() {
    let mut b = Page::new(60, 40);
    let at = p(20, 10);
    let card = b.part(
        "A1",
        at,
        (p(0, 0), p(20, 6)),
        &[
            ("1", p(2, 0), ew_drafting::Side::Up),
            ("L+", p(0, 1), ew_drafting::Side::Left),
            ("M", p(0, 2), ew_drafting::Side::Left),
        ],
    );
    b.label(
        Owner::Part(card),
        0,
        LabelKind::BoxTag,
        TAG,
        Places::At(Vec::new()),
    );
    let data: Vec<LabelId> = (2..5)
        .map(|n| {
            b.label(
                Owner::Part(card),
                n,
                LabelKind::BoxData,
                TAG,
                Places::At(Vec::new()),
            )
        })
        .collect();
    let settled = settle_labels(&b.page);
    let g = LABEL_CLEAR;
    for d in &data {
        let r = find(&settled, *d).rect;
        for y in [at.y + s(1), at.y + s(2)] {
            assert!(
                !(r.x0 < at.x && r.y0 - g < y && y < r.y1 + g),
                "{d:?} at {r:?} in the way of the pin at {y}"
            );
        }
    }
    assert!(apart(&settled), "{settled:?}");
}

/// A text that prints more lines than its author's place holds and lies there on its own part's tag stands on the line
/// next to the tag, on the side of the tag it was set on.
#[test]
fn a_text_of_more_lines_than_its_place_holds_leaves_the_tag() {
    let block = (TAG.0, 2 * TAG.1);
    for (from, over) in [(4 - 2 * TAG.1, true), (TAG.1 - 4, false)] {
        let mut b = Page::new(40, 30);
        let k = b.part("K1", p(20, 15), (p(-1, 0), p(1, 4)), &[]);
        let left = -s(1) - LABEL_CLEAR - TAG.0;
        let place = |y| Places::At(vec![Pt::new(left, y)]);
        let tag = b.label(Owner::Part(k), 0, LabelKind::Tag, TAG, place(0));
        let data = b.label(Owner::Part(k), 1, LabelKind::Data, block, place(from));
        for l in &mut b.page.labels {
            l.overfull = l.id == data;
        }
        let settled = settle_labels(&b.page);
        let (tag, data) = (find(&settled, tag).rect, find(&settled, data).rect);
        assert_eq!(data.x0, tag.x0);
        if over {
            assert_eq!(data.y1 + LABEL_CLEAR, tag.y0);
        } else {
            assert_eq!(data.y0, tag.y1 + LABEL_CLEAR);
        }
    }
}

/// A valve between two others of its terminal, the terminal's edges over and under it: its long function text on its own
/// pin's number stays there, where the check names it, and does not go onto a neighbour. Beside the last valve is room.
#[test]
fn a_text_stays_on_its_own_symbol_rather_than_go_onto_another() {
    for (last, on_texts) in [(false, 1), (true, 0)] {
        let mut b = Page::new(40, 30);
        let body = (p(0, 0), p(8, 4));
        b.part("Q2", p(6, 12), body, &[]);
        let valve = b.part("Q3", p(14, 12), body, &[("4", p(4, 4), Side::Down)]);
        if !last {
            b.part("Q4", p(22, 12), body, &[]);
        }
        b.page.keep_out = vec![
            Rect::new(p(0, 0), Pt::new(s(40), s(12) - 1)),
            Rect::new(Pt::new(0, s(16) + 1), p(40, 30)),
        ];
        let home = Places::At(vec![Pt::new(s(1), s(3))]);
        let owner = Owner::Part(valve);
        b.label(
            owner,
            0,
            LabelKind::PinNumber(b.page.parts[1].pins[0].id),
            (6, 8),
            home.clone(),
        );
        let text = b.label(owner, 1, LabelKind::PathFunction, (s(6), 12), home);
        let at = find(&settle_labels(&b.page), text);
        assert_eq!(at.rank == 0, !last, "{at:?}");
        for other in b.page.parts.iter().filter(|x| x.id != valve) {
            assert!(!other.bounds().overlaps(at.rect), "{at:?} on {:?}", other.id);
        }
        let found = ew_drafting::measure(&b.page).findings.texts_on_texts;
        assert_eq!(found.len(), on_texts, "{found:?}");
    }
}

/// Two texts a person set, one on the other, are his own affair until the program adds a line to one: then they are a
/// finding, as is a label no place frees.
#[test]
fn a_set_text_with_a_line_more_that_lies_on_its_tag_is_a_finding() {
    let mut b = Page::new(40, 30);
    let k = b.part("K1", p(20, 15), (p(-1, 0), p(1, 4)), &[]);
    for y in [s(5), s(5) + TAG.1 / 2] {
        b.page.fixed_texts.push(FixedText {
            set: true,
            ..fixed(k.0, Rect::sized(Pt::new(s(5), y), TAG))
        });
    }
    let on = |b: &Page| ew_drafting::measure(&b.page).findings.texts_on_texts.len();
    assert_eq!(on(&b), 0);
    b.page.fixed_texts[1].overfull = true;
    assert_eq!(on(&b), 1);
}

/// A text the program prints where no placer reaches it (a card's, a core's name, a caption) that lies on another such
/// text or on one a person set is a finding, whoever prints the other; line under line, sharing the fonts' line gap, it
/// is none.
#[test]
fn a_fixed_text_of_the_program_on_another_fixed_text_is_a_finding() {
    let found = |other: &str, set: bool, down: ew_drafting::Tick| {
        let mut b = Page::new(40, 30);
        for (owner, set, y) in [("card", false, s(5)), (other, set, s(5) + down)] {
            b.page.fixed_texts.push(FixedText {
                set,
                ..fixed(id(owner), Rect::sized(Pt::new(s(5), y), TAG))
            });
        }
        ew_drafting::measure(&b.page).findings.texts_on_texts.len()
    };
    for other in ["card", "caption"] {
        for set in [false, true] {
            assert_eq!(found(other, set, TAG.1 / 2), 1, "{other}, set {set}");
            assert_eq!(
                found(other, set, TAG.1 * 7 / 8),
                0,
                "{other}, set {set}: line under line"
            );
        }
    }
}

/// Two texts the program prints that read the same way, whatever way that is, are clear of each other line by line where
/// they share the fonts' line gap, and on each other where they share more of a line or any of their length; two that
/// read different ways are on each other where their letters are, and clear in the gap beside a line.
#[test]
fn the_gap_between_two_lines_is_judged_across_the_way_they_read() {
    // `t` with the page turned `k` quarters about its corner.
    let turned = |t: FixedText, k: u8| {
        (0..k).fold(t, |t, _| {
            let turn = |p: Pt| Pt::new(p.y, -p.x);
            let corners = t.letters.0.map(|c| turn(c.plus(t.rect.top_left())));
            let rect = Rect::new(
                turn(Pt::new(t.rect.x1, t.rect.y0)),
                turn(Pt::new(t.rect.x0, t.rect.y1)),
            );
            let letters = ew_drafting::Letters(corners.map(|c| c.minus(rect.top_left())));
            FixedText { rect, letters, ..t }
        })
    };
    let line = |x, y| fixed(id("card"), Rect::sized(Pt::new(x, y), (40, 16)));
    let met = |a: FixedText, b: FixedText| {
        let mut b2 = Page::new(40, 30);
        b2.page.fixed_texts = vec![a, b];
        ew_drafting::measure(&b2.page).findings.texts_on_texts.len()
    };
    for k in 0..4 {
        for (dx, dy, on) in [(0, 12, 0), (0, 8, 1), (30, 0, 1), (40, 0, 1), (42, 0, 0)] {
            assert_eq!(
                met(turned(line(100, 100), k), turned(line(100 + dx, 100 + dy), k)),
                on,
                "{k} quarters, {dx} along the line and {dy} across it"
            );
        }
        // One that reads across it: its end in the gap under the line, then in the letters.
        for (into, on) in [(2, 0), (6, 1)] {
            let across = turned(line(-116 + into - 40, 110), 1);
            assert_eq!(across.rect.y0, 116 - into);
            assert_eq!(
                met(turned(line(100, 100), k), turned(across, k)),
                on,
                "{k} quarters, {into} into it"
            );
        }
    }
}

/// The name of a mark whose pin leaves up, with a wire over it and something under it, stands beside its body.
#[test]
fn a_marks_name_with_no_place_over_or_under_it_stands_beside_its_body() {
    let mut b = Page::new(40, 30);
    let k = b.part("X1", p(20, 15), (p(-1, 0), p(1, 2)), &[("1", p(0, 0), Side::Up)]);
    let name = b.label(
        Owner::Part(k),
        0,
        LabelKind::MarkName,
        TAG,
        Places::At(vec![Pt::new(s(2), s(3))]),
    );
    // Texts of others over and under the body, past the author's place too.
    for y in [s(9), s(17) + 1] {
        b.page.fixed_texts.push(fixed(
            id("note"),
            Rect::new(Pt::new(s(10), y), Pt::new(s(30), y + s(6))),
        ));
    }
    let settled = settle_labels(&b.page);
    let (name, body) = (find(&settled, name).rect, b.page.parts[0].bounds());
    assert!(
        name.y0 >= body.y0 - LABEL_CLEAR && name.y1 <= body.y1 + LABEL_CLEAR,
        "{name:?} at {body:?}"
    );
    assert!(
        name.x0 >= body.x1 || name.x1 <= body.x0,
        "{name:?} beside {body:?}"
    );
}

/// Three upright wires `length` steps long, `pitch` steps apart, between a part of three poles and the one under it, as
/// a breaker prints: each pin's number right of its lead, inside the part's height; a number `width` ticks wide on each.
fn pole_row(pitch: i32, length: i32, width: i32) -> (Page, Vec<LabelId>) {
    let mut b = Page::new(60, 60);
    let pins = [
        ("1", p(0, 0), Side::Up),
        ("3", p(pitch, 0), Side::Up),
        ("5", p(2 * pitch, 0), Side::Up),
        ("2", p(0, 4), Side::Down),
        ("4", p(pitch, 4), Side::Down),
        ("6", p(2 * pitch, 4), Side::Down),
    ];
    for (name, y) in [("F1", 10), ("F2", 14 + length)] {
        let part = b.part(name, p(20, y), (p(0, 0), p(2 * pitch, 4)), &pins);
        let set = b.page.parts.last_mut().expect("the part");
        set.body = Rect::new(Pt::new(-8, 0), Pt::new(s(2 * pitch) + 4, s(4)));
        for (n, (pin, at, side)) in pins.iter().enumerate() {
            let up = if *side == Side::Up { 0 } else { -16 };
            b.label(
                Owner::Part(part),
                n as u32 + 1,
                LabelKind::PinNumber(b.pin_id(name, pin)),
                (7, 16),
                Places::At(vec![at.plus(Pt::new(4, up))]),
            );
        }
    }
    let numbers = [("2", "1"), ("4", "3"), ("6", "5")]
        .map(|(up, down)| {
            let w = b.run(&format!("w{up}"), b.pin("F1", up), b.pin("F2", down), &[]);
            b.label(
                Owner::Wire(w),
                0,
                LabelKind::WireNumber,
                (width, 16),
                Places::AlongWire,
            )
        })
        .to_vec();
    (b, numbers)
}

/// Where each number of [`pole_row`] stands, wire by wire: turned along its line (`T`), level against it (`L`), or level
/// off it (`O`). A number that is clear reads as its own wire's: every other wire stands at least twice as far from it.
/// In the rows marked `false` the middle one has no such place and is reported, never set where it reads as a
/// neighbour's.
#[test]
fn the_numbers_of_a_three_pole_row_read_as_their_own_wires() {
    for (pitch, length, width, stands, clear) in [
        // The outer two may stand off their line: outside the row no other wire is near them.
        (3, 1, 30, "OTO", false),
        (3, 1, 36, "OTO", false),
        (3, 2, 30, "LLL", true),
        (3, 2, 36, "LLL", true),
        (2, 3, 30, "TTT", true),
        (2, 3, 36, "TTT", true),
        (3, 2, 48, "LTL", false),
        (3, 5, 66, "TTT", true),
    ] {
        let case = format!("{pitch} steps apart, {length} long, {width} wide");
        let (b, numbers) = pole_row(pitch, length, width);
        let settled = settle_labels(&b.page);
        let found = ew_drafting::measure(&b.page).findings;
        let mut seen = String::new();
        for (k, number) in (0..3).zip(&numbers) {
            let at = find(&settled, *number);
            let from = |wire: i32| {
                let x = s(20 + pitch * wire);
                (at.rect.x0 - x).max(x - at.rect.x1).max(0)
            };
            let own = from(k);
            seen.push(match (at.turned, own == LABEL_CLEAR) {
                (true, _) => 'T',
                (false, true) => 'L',
                (false, false) => 'O',
            });
            let reported = found.texts_on_parts.iter().any(|(l, _)| l == number)
                || (found.texts_on_texts.iter()).any(|(a, b)| [a, b].contains(&&TextRef::Label(*number)));
            assert_eq!(reported, !clear && k == 1, "{case}, wire {k}: {at:?}");
            assert!(
                (0..3).filter(|j| *j != k).all(|j| from(j) >= 2 * own),
                "{case}, wire {k}: nearer to another wire: {at:?}"
            );
        }
        assert_eq!(seen, stands, "{case}");
    }
}
