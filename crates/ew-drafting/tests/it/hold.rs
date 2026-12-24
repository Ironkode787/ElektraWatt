// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A text stands where it stood (docs/design/06a-texts-window.md §5.5), rule by rule on small pages.

use std::collections::{BTreeMap, BTreeSet};

use crate::kit::{Page, SHORT, TAG, find, id, p, s};
use ew_drafting::consts::LABEL_CLEAR;
use ew_drafting::{
    DraftPage, FixedText, Held, Jobs, LabelId, LabelKind, Owner, PartId, Places, Pt, Rect, Scope, Settled,
    Side, Stood, TextAlign, Tick, arrange, hold, resolve_move, route, settle_labels,
};

/// `page` with the kept places `held` changes.
fn stored(page: &DraftPage, held: &Held) -> DraftPage {
    let mut out = page.clone();
    for (label, k) in &held.kept {
        out.labels
            .iter_mut()
            .find(|l| l.id == *label)
            .expect("a label")
            .kept = *k;
    }
    out
}

/// The texts of `after` held to those of `before`, `anew` placed anew. Whatever the case: the placer sets each text of
/// the page as it is stored where the hold says (one reader, rule 10), a second look changes nothing, and the order of
/// the page's lists does not count.
fn held_anew(before: &DraftPage, after: &DraftPage, anew: &[PartId]) -> Held {
    let stood = Stood::on(before).anew(anew.iter().copied());
    let held = hold(after, &stood);
    let kept = stored(after, &held);
    let boxes = |x: &[Settled]| x.iter().map(|s| (s.id, s.rect)).collect::<Vec<_>>();
    assert_eq!(boxes(&settle_labels(&kept)), boxes(&held.settled));
    let again = hold(&kept, &Stood::on(&kept));
    assert_eq!((again.kept, again.stepped.len()), (Vec::new(), 0));
    let mut turned = after.clone();
    turned.parts.reverse();
    turned.labels.reverse();
    turned.wires.reverse();
    turned.fixed_texts.reverse();
    assert_eq!(hold(&turned, &stood), held);
    held
}

fn held(before: &DraftPage, after: &DraftPage) -> Held {
    held_anew(before, after, &[])
}

fn name(owner: &str, n: u32) -> LabelId {
    LabelId { owner: id(owner), n }
}

/// A text of `part` at its author's place `at` (ticks, relative to the part).
fn text(b: &mut Page, part: PartId, n: u32, kind: LabelKind, at: Pt, size: (Tick, Tick)) -> LabelId {
    b.label(Owner::Part(part), n, kind, size, Places::At(vec![at]))
}

/// An upright device whose tag and rating its author set left of it, line under line.
fn relay(b: &mut Page, n: &str, at: Pt) -> PartId {
    let part = b.device(n, at);
    let x = -s(1) - LABEL_CLEAR - 28;
    text(b, part, 0, LabelKind::Tag, Pt::new(x, 0), TAG);
    text(b, part, 1, LabelKind::Data, Pt::new(x, 12), TAG);
    part
}

/// A wire straight down the page at `x` (ticks), from `y0` to `y1` steps, between two junctions of its own.
fn down(b: &mut Page, n: &str, x: Tick, (y0, y1): (Tick, Tick)) {
    let (from, to) = (Pt::new(x, s(y0)), Pt::new(x, s(y1)));
    let (a, c) = (
        b.junction(&format!("{n}a"), from),
        b.junction(&format!("{n}b"), to),
    );
    b.wire(n, a, c, &[from, to]);
}

fn fixed(owner: &str, rect: Rect) -> FixedText {
    crate::kit::fixed(id(owner), rect)
}

/// The tag of a cable whose mark is so small that the tag stands at `at`.
fn cable_tag(b: &mut Page, at: Rect) -> LabelId {
    let end = Pt::new(at.x0 - 2, at.centre().y);
    let m = b.mark("W1", Rect::new(end, end), true, &[]);
    b.label(
        Owner::Mark(m),
        0,
        LabelKind::CableTag,
        TAG,
        Places::At(Vec::new()),
    )
}

/// The boxes of the texts of the parts `of`.
fn texts(settled: &[Settled], of: &[&str]) -> BTreeMap<LabelId, Rect> {
    (settled.iter())
        .filter(|x| of.iter().any(|n| id(n) == x.id.owner))
        .map(|x| (x.id, x.rect))
        .collect()
}

/// A page with little room: relays close together, their texts stepping round each other's bodies.
fn crowded() -> (Page, Vec<&'static str>) {
    let mut b = Page::new(60, 40);
    let names = vec!["K1", "K2", "K3", "K4", "K5", "K6"];
    for (i, n) in names.iter().enumerate() {
        let i = i as Tick;
        relay(&mut b, n, p(8 + 3 * (i % 3), 6 + 7 * (i / 3) + i % 2));
    }
    (b, names)
}

/// Rule 2, the class: after any one of a list of edits elsewhere on a full page, every text of every symbol the edit
/// left alone stands where it stood. Without the hold some of the edits move some of them, or the list proves nothing.
#[test]
fn an_edit_elsewhere_moves_no_text() {
    let (b, names) = crowded();
    let before = b.page.clone();
    let stood = settle_labels(&before);
    let mut ripples = 0;
    let mut edit = |what: &str, make: &dyn Fn(&mut Page), but: &[&str]| {
        let mut after = Page { page: before.clone() };
        make(&mut after);
        let rest: Vec<&str> = names.iter().copied().filter(|n| !but.contains(n)).collect();
        let held = held(&before, &after.page);
        assert_eq!(texts(&held.settled, &rest), texts(&stood, &rest), "{what}");
        assert!(held.stepped.is_empty(), "{what}: {:?}", held.stepped);
        ripples += usize::from(texts(&settle_labels(&after.page), &rest) != texts(&stood, &rest));
    };
    edit("a symbol joins", &|b| _ = relay(b, "K7", p(17, 7)), &[]);
    edit(
        "a symbol joins above the others",
        &|b| _ = relay(b, "A1", p(12, 0)),
        &[],
    );
    for n in &names {
        let n = *n;
        edit(
            "a symbol goes",
            &|b: &mut Page| {
                b.page.parts.retain(|x| x.id.0 != id(n));
                b.page.labels.retain(|x| x.id.owner != id(n));
            },
            // (What stood off for it goes back, rule 6: its neighbours are looked at in a test of their own.)
            &names,
        );
        edit(
            "a tag gets longer words",
            &|b: &mut Page| {
                let l = b
                    .page
                    .labels
                    .iter_mut()
                    .find(|l| l.id == name(n, 0))
                    .expect("the tag");
                l.size = (40, 10);
            },
            &[n],
        );
        edit(
            "a tag is hidden",
            &|b: &mut Page| b.page.labels.retain(|l| l.id != name(n, 0)),
            &names,
        );
    }
    edit("a wire far off", &|b| down(b, "w", s(50), (2, 30)), &[]);
    assert!(ripples > 0, "no edit of the list moves a text without the hold");
}

/// Rule 2: the newcomer gives way. A symbol set down where its tag would take the place another's stands at gets
/// another place for it, and the text that stood is kept only where the placer would move it.
#[test]
fn a_new_symbols_texts_give_way() {
    let mut b = Page::new(40, 30);
    let k = b.device("K1", p(20, 12));
    // K1's tag stands right of it: a caption is at its first place.
    b.page
        .fixed_texts
        .push(fixed("caption", Rect::sized(Pt::new(s(17), s(12)), (20, 10))));
    let before = b.page.clone();
    let tag = find(&settle_labels(&before), name("K1", 0));
    assert!(tag.rect.x0 > s(20), "{tag:?}");
    // The new one's tag, a pin number's rank before it, would stand there.
    let q = b.part("Q1", p(24, 13), (p(0, 0), p(2, 2)), &[("1", p(0, 1), Side::Left)]);
    let there = tag.rect.top_left().minus(p(24, 13));
    text(&mut b, q, 0, LabelKind::TerminalName, there, TAG);
    let alone = find(&settle_labels(&b.page), name("K1", 0));
    assert_ne!(alone.rect, tag.rect, "the placer alone moves it");
    let held = held(&before, &b.page);
    assert_eq!(find(&held.settled, name("K1", 0)).rect, tag.rect);
    assert_eq!(
        held.kept,
        [(
            name("K1", 0),
            Some(tag.rect.moved(Pt::default().minus(p(20, 12))))
        )]
    );
    assert_ne!(find(&held.settled, name("Q1", 0)).rect, tag.rect);
    assert!(held.stepped.is_empty() && k.0 == id("K1"));
}

/// Rule 2, the last sentence: a new symbol in a row takes the place its row's kept texts have.
#[test]
fn a_new_symbol_in_a_row_takes_the_rows_kept_place() {
    let mut b = Page::new(60, 30);
    b.device("K1", p(10, 10));
    b.device("K2", p(20, 10));
    // Both tags kept right of their symbols, as an earlier edit left them.
    let right = Rect::sized(Pt::new(s(1) + LABEL_CLEAR, 0), TAG);
    for l in &mut b.page.labels {
        l.kept = Some(right);
    }
    b.device("K3", p(30, 10));
    let k3 = find(&settle_labels(&b.page), name("K3", 0));
    assert_eq!(k3.rect, right.moved(p(30, 10)), "{k3:?}");
    // Not onto something: there it takes a place of its own.
    b.page.fixed_texts.push(fixed("caption", right.moved(p(30, 10))));
    let k3 = find(&settle_labels(&b.page), name("K3", 0));
    assert_eq!(k3.rank, 0, "{k3:?}");
}

/// Rule 3: longer and shorter words keep the edge that faces the symbol: left of the body the right edge, right of it
/// the left edge, over it the alignment and the bottom; elsewhere the top.
#[test]
fn words_that_change_stay_at_their_symbol() {
    let mut b = Page::new(60, 40);
    let k = b.device("K1", p(20, 20));
    let kept = |b: &mut Page, n: u32, kind, r: Rect, align| {
        b.label(Owner::Part(k), n, kind, r.size(), Places::At(vec![p(0, 12)]));
        let l = b.page.labels.last_mut().expect("the label");
        (l.kept, l.align) = (Some(r), align);
    };
    let left = Rect::sized(Pt::new(-s(4), s(1)), (28, 10));
    let right = Rect::sized(Pt::new(s(2), s(1)), (28, 10));
    let over = Rect::sized(Pt::new(-14, -s(2)), (28, 10));
    let under = Rect::sized(Pt::new(-14, s(6)), (28, 10));
    kept(&mut b, 0, LabelKind::Tag, left, TextAlign::Left);
    kept(&mut b, 1, LabelKind::Data, right, TextAlign::Right);
    kept(&mut b, 2, LabelKind::Xref, over, TextAlign::Middle);
    kept(&mut b, 3, LabelKind::PathFunction, under, TextAlign::Left);
    let before = b.page.clone();
    for size in [(40, 20), (12, 6)] {
        let mut after = before.clone();
        for l in after.labels.iter_mut().filter(|l| l.kept.is_some()) {
            l.size = size;
        }
        let held = held(&before, &after);
        let at = |n: u32| {
            find(&held.settled, name("K1", n))
                .rect
                .moved(Pt::default().minus(p(20, 20)))
        };
        assert_eq!((at(0).x1, at(0).y0), (left.x1, left.y0));
        assert_eq!((at(1).x0, at(1).y0), (right.x0, right.y0));
        assert_eq!((at(2).x0 + at(2).x1, at(2).y1), (over.x0 + over.x1, over.y1));
        assert_eq!((at(3).x0, at(3).y0), (under.x0, under.y0));
        assert_eq!(at(0).size(), size);
        // The page a program prints of the stored places is the same (its sizes were not known when they were kept).
        assert_eq!(
            settle_labels(&after).iter().map(|x| x.rect).collect::<Vec<_>>(),
            held.settled.iter().map(|x| x.rect).collect::<Vec<_>>()
        );
    }
}

/// A block of three lines kept away from its author's place, the page with its middle line hidden or shown.
fn block(shown: bool, room: bool) -> DraftPage {
    let mut b = Page::new(60, 40);
    let k = b.device("K1", p(20, 10));
    let x = -s(1) - LABEL_CLEAR - 28;
    let lower = s(2);
    for (n, kind) in [(0, LabelKind::Tag), (1, LabelKind::Data), (2, LabelKind::Data)] {
        if n == 1 && !shown {
            continue;
        }
        let y = n as Tick * 12;
        text(&mut b, k, n, kind, Pt::new(x, y), TAG);
        // Without room the third line stands right under the first while the second is hidden.
        let y = if n == 2 && !room { 12 } else { y };
        b.page.labels.last_mut().expect("the label").kept = Some(Rect::sized(Pt::new(x, lower + y), TAG));
    }
    b.page
}

/// Rule 3: a line that comes takes its place in the block's order, in its author's distance where that is free, else
/// the lines after it move by a line; one that goes lets them close up again. Where the lines cannot move, the new one
/// takes a place of its own.
#[test]
fn a_line_joins_its_block_and_leaves_it() {
    let y = |h: &Held, n: u32| find(&h.settled, name("K1", n)).rect.y0;
    let free = |mut page: DraftPage| {
        page.labels
            .iter_mut()
            .filter(|l| l.id.n == 1)
            .for_each(|l| l.kept = None);
        page
    };
    // Room for it: nothing moves.
    let (before, after) = (block(false, true), free(block(true, true)));
    let h = held(&before, &after);
    let top = y(&h, 0);
    assert_eq!((y(&h, 1), y(&h, 2)), (top + 12, top + 24));
    // None: the third line goes a line down.
    let before = block(false, false);
    let mut after = free(block(true, false));
    let h = held(&before, &after);
    assert_eq!((y(&h, 0), y(&h, 1), y(&h, 2)), (top, top + 12, top + 24));
    // The line goes again: it closes up to where its author has it, a line under the first being taken by no text.
    let shown = stored(&after, &h);
    let mut hidden = shown.clone();
    hidden.labels.retain(|l| l.id.n != 1);
    let h = held(&shown, &hidden);
    assert_eq!((y(&h, 0), y(&h, 2)), (top, top + 24), "its author's distance");
    // One that was two lines high and pushed the third further down than its author has it lets it up again.
    let mut tall = block(true, true);
    for l in &mut tall.labels {
        let k = l.kept.expect("kept");
        match l.id.n {
            1 => (l.size, l.kept) = ((28, 20), Some(Rect::sized(k.top_left(), (28, 20)))),
            2 => l.kept = Some(k.moved(Pt::new(0, 10))),
            _ => {}
        }
    }
    let mut hidden = tall.clone();
    hidden.labels.retain(|l| l.id.n != 1);
    let h = held(&tall, &hidden);
    assert_eq!((y(&h, 0), y(&h, 2)), (top, top + 24));
    // A caption under the block: the lines stay, the new one stands elsewhere.
    let caption = fixed("caption", Rect::sized(Pt::new(s(16), top + 24), (40, 10)));
    let mut before = before;
    before.fixed_texts.push(caption.clone());
    after.fixed_texts.push(caption);
    let h = held(&before, &after);
    assert_eq!((y(&h, 0), y(&h, 2)), (top, top + 12));
    let new = find(&h.settled, name("K1", 1)).rect;
    assert!(
        !h.settled
            .iter()
            .any(|o| o.id != name("K1", 1) && o.rect.overlaps(new)),
        "{new:?}"
    );
}

/// Rule 4: the texts of a symbol drawn another way are placed anew, its kept places gone; the others are held.
#[test]
fn a_symbol_drawn_another_way_has_its_texts_placed_anew() {
    let mut b = Page::new(40, 30);
    let k = b.device("K1", p(20, 10));
    b.page.labels[0].kept = Some(Rect::sized(Pt::new(s(3), s(1)), TAG));
    let page = b.page;
    let own = held_anew(&page, &page, &[k]);
    assert_eq!(find(&own.settled, name("K1", 0)).rank, 0);
    assert_eq!(own.kept, [(name("K1", 0), None)]);
    assert_eq!(held(&page, &page).kept, []);
}

/// Rule 5: a wire through a text sends it, with its block, to its first clear place, and it is kept there. The other
/// texts stand, and one the wire runs past as well does not move.
#[test]
fn a_covered_text_steps_aside_with_its_block() {
    let mut b = Page::new(60, 30);
    relay(&mut b, "K1", p(20, 10));
    relay(&mut b, "K2", p(32, 13));
    let before = b.page.clone();
    let was = settle_labels(&before);
    let (tag, data) = (find(&was, name("K1", 0)).rect, find(&was, name("K1", 1)).rect);
    // Through the tag alone (it ends above the data line).
    let x = tag.centre().x;
    let (from, to) = (Pt::new(x, s(4)), Pt::new(x, tag.y1 - 4));
    let (a, c) = (b.junction("a", from), b.junction("c", to));
    b.wire("w", a, c, &[from, to]);
    let h = held(&before, &b.page);
    assert_eq!(h.stepped.iter().map(|x| x.0).collect::<Vec<_>>(), [id("K1")]);
    let (t, d) = (
        find(&h.settled, name("K1", 0)).rect,
        find(&h.settled, name("K1", 1)).rect,
    );
    assert!(t.x0 > s(20), "right of its symbol: {t:?}");
    assert_eq!(
        d.top_left().minus(t.top_left()),
        data.top_left().minus(tag.top_left()),
        "as one block"
    );
    assert_eq!(
        h.kept.iter().map(|k| k.0).collect::<Vec<_>>(),
        [name("K1", 0), name("K1", 1)]
    );
    assert_eq!(texts(&h.settled, &["K2"]), texts(&was, &["K2"]));
}

/// Rule 5: with no clear place a covered text takes the place on the fewest texts and of the least cost, here the one it
/// stood at, across the wire: it never goes onto another text for a wire's sake.
#[test]
fn a_text_a_wire_covers_goes_onto_no_other_text() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(20, 10));
    let was = find(&settle_labels(&b.page), name("K1", 0)).rect;
    // Captions on every other place of the list.
    let ring = [
        Rect::new(p(12, 6), Pt::new(s(30), s(10) - 4)),
        Rect::new(Pt::new(s(21), s(9)), p(30, 16)),
        Rect::new(Pt::new(s(12), was.y1 + 4), p(30, 20)),
    ];
    for (i, r) in ring.into_iter().enumerate() {
        b.page.fixed_texts.push(fixed(&format!("c{i}"), r));
    }
    let before = b.page.clone();
    assert_eq!(find(&settle_labels(&before), name("K1", 0)).rect, was);
    down(&mut b, "w", was.centre().x, (2, 28));
    let h = held(&before, &b.page);
    assert_eq!(find(&h.settled, name("K1", 0)).rect, was);
    assert!(h.stepped.is_empty());
}

/// Rule 5, the same where that place is another one: a symbol is set on K1's tag, which has texts on every other place but
/// one a wire runs through, and goes across the wire. A neighbour's text that could make room for it stays where it is.
#[test]
fn a_text_a_symbol_covers_leaves_it_without_a_clear_place() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(20, 10));
    b.device("K2", p(26, 10));
    let was = find(&settle_labels(&b.page), name("K1", 0)).rect;
    let beside = find(&settle_labels(&b.page), name("K2", 0)).rect;
    let next = Rect::sized(Pt::new(s(21) + LABEL_CLEAR, was.y0), was.size());
    // Captions round the two places; the second one lies across a wire.
    let ring = [
        Rect::new(p(12, 6), Pt::new(s(30), next.y0 - LABEL_CLEAR)),
        Rect::new(Pt::new(s(12), next.y1 + LABEL_CLEAR), p(30, 20)),
    ];
    for (i, r) in ring.into_iter().enumerate() {
        b.page.fixed_texts.push(fixed(&format!("c{i}"), r));
    }
    down(&mut b, "w", next.centre().x, (2, 28));
    let before = b.page.clone();
    assert_eq!(find(&settle_labels(&before), name("K1", 0)).rect, was);
    let at = was.centre();
    b.part(
        "Q1",
        at,
        (Pt::new(-4, -4), Pt::new(4, 4)),
        &[("1", Pt::new(0, -4), Side::Up)],
    );
    let h = held(&before, &b.page);
    let now = find(&h.settled, name("K1", 0)).rect;
    assert!(now != was && !now.overlaps(Rect::sized(at, (1, 1))), "{now:?}");
    assert_eq!(find(&h.settled, name("K2", 0)).rect, beside);
    assert_eq!(h.stepped, BTreeSet::from([PartId(id("K1"))]));
}

/// Rule 5, the last sentence: what covered a text before the edit is no cause, also where a node splits that wire in
/// two.
#[test]
fn what_covered_a_text_before_moves_nothing() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(20, 10));
    let was = find(&settle_labels(&b.page), name("K1", 0)).rect;
    b.page.labels[0].kept = Some(was.moved(Pt::default().minus(p(20, 10))));
    let x = was.centre().x;
    down(&mut b, "w", x, (2, 28));
    let before = b.page.clone();
    // Something else changes.
    let mut after = Page { page: before.clone() };
    after.device("Q1", p(32, 10));
    let h = held(&before, &after.page);
    assert_eq!(find(&h.settled, name("K1", 0)).rect, was);
    // The wire is two now, both new, a node in the middle of the text.
    let mut after = Page { page: before.clone() };
    after.page.wires.clear();
    let mid = Pt::new(x, was.centre().y);
    let j = after.junction("node", mid);
    let (a, c) = (
        after.junction("wa", Pt::new(x, s(2))),
        after.junction("wb", Pt::new(x, s(28))),
    );
    after.wire("w1", a, j, &[Pt::new(x, s(2)), mid]);
    after.wire("w2", j, c, &[mid, Pt::new(x, s(28))]);
    let h = held(&before, &after.page);
    assert_eq!(find(&h.settled, name("K1", 0)).rect, was);
    assert!(h.stepped.is_empty());
}

/// Rule 5: a wire over a text that the edit draws over it another way is set on it anew, whatever stood there before.
#[test]
fn a_wire_drawn_over_a_text_another_way_covers_it_anew() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(20, 10));
    let was = find(&settle_labels(&b.page), name("K1", 0)).rect;
    b.page.labels[0].kept = Some(was.moved(Pt::default().minus(p(20, 10))));
    down(&mut b, "w", was.centre().x, (2, 28));
    let before = b.page.clone();
    let y = was.centre().y;
    let mut after = Page { page: before.clone() };
    after.page.wires.clear();
    let (from, to) = (Pt::new(s(4), y), Pt::new(was.x1 + 4, y));
    let (a, c) = (after.junction("left", from), after.junction("right", to));
    after.wire("w", a, c, &[from, to]);
    let h = held(&before, &after.page);
    assert_ne!(find(&h.settled, name("K1", 0)).rect, was);
    assert_eq!(h.stepped.iter().map(|x| x.0).collect::<Vec<_>>(), [id("K1")]);
}

/// Rule 6: when what stood at a symbol's own place goes, its text goes back there and is free again; a text whose own
/// place was clear already is not sent there, and no second text moves.
#[test]
fn a_text_goes_back_when_its_own_place_is_free_again() {
    let mut b = Page::new(60, 30);
    relay(&mut b, "K1", p(20, 10));
    relay(&mut b, "K2", p(34, 13));
    let first = b.page.clone();
    let home = settle_labels(&first);
    let x = find(&home, name("K1", 0)).rect.centre().x;
    down(&mut b, "w", x, (2, 28));
    let covered = stored(&b.page, &held(&first, &b.page));
    // K2's texts were kept elsewhere by some edit before, their own place clear.
    let mut covered = covered;
    for (n, l) in covered
        .labels
        .iter_mut()
        .filter(|l| l.id.owner == id("K2"))
        .enumerate()
    {
        l.kept = Some(Rect::sized(Pt::new(s(2), n as Tick * 12), TAG));
    }
    let stood = settle_labels(&covered);
    // The wire goes.
    let mut after = covered.clone();
    after.wires.clear();
    let h = held(&covered, &after);
    assert_eq!(texts(&h.settled, &["K1"]), texts(&home, &["K1"]));
    assert_eq!(h.kept, [(name("K1", 0), None), (name("K1", 1), None)]);
    assert_eq!(texts(&h.settled, &["K2"]), texts(&stood, &["K2"]));
    assert!(h.stepped.is_empty());
}

/// Rule 7: a hand takes one text of a block, and the others stay; set down on another symbol's text, that one steps
/// aside. A text whose own place the hand cleared is not sent there.
#[test]
fn a_drag_moves_one_text() {
    let mut b = Page::new(60, 30);
    relay(&mut b, "K1", p(20, 10));
    relay(&mut b, "K2", p(34, 13));
    let before = b.page.clone();
    let was = settle_labels(&before);
    let drag = |to: Rect| {
        let mut after = before.clone();
        after.labels.retain(|l| l.id != name("K1", 0));
        after.fixed_texts.push(fixed("K1", to));
        after
    };
    let h = held(&before, &drag(Rect::sized(p(10, 20), TAG)));
    assert_eq!(
        find(&h.settled, name("K1", 1)).rect,
        find(&was, name("K1", 1)).rect
    );
    assert_eq!(texts(&h.settled, &["K2"]), texts(&was, &["K2"]));
    // On K2's tag.
    let on = find(&was, name("K2", 0)).rect;
    let h = held(&before, &drag(on));
    assert_eq!(h.stepped.iter().map(|x| x.0).collect::<Vec<_>>(), [id("K2")]);
    assert!(!find(&h.settled, name("K2", 0)).rect.overlaps(on));
    // K1's rating stands aside because its tag stands on its own place; the hand takes the tag away.
    let mut b = Page::new(60, 30);
    let k = b.device("K1", p(20, 10));
    let at = Pt::new(-s(1) - LABEL_CLEAR - 28, 0);
    text(&mut b, k, 0, LabelKind::Tag, at, TAG);
    text(&mut b, k, 1, LabelKind::Data, at, SHORT);
    let before = b.page.clone();
    let was = find(&settle_labels(&before), name("K1", 1));
    assert!(was.rank > 0, "{was:?}");
    let mut after = before.clone();
    after.labels.retain(|l| l.id != name("K1", 0));
    let gone = held(&before, &after);
    assert_eq!(find(&gone.settled, name("K1", 1)).rank, 0, "hidden: it goes back");
    after.fixed_texts.push(fixed("K1", Rect::sized(p(10, 20), TAG)));
    let h = held(&before, &after);
    assert_eq!(
        find(&h.settled, name("K1", 1)).rect,
        was.rect,
        "dragged: it stays"
    );
}

/// Rule 6: a text goes back only when the edit took away what stood at its symbol's own place. A text a person set there
/// and now takes elsewhere sends none, and neither does another symbol's text that steps aside in the same edit.
#[test]
fn a_text_that_makes_room_sends_no_other_back() {
    let page = |set: bool| {
        let mut b = Page::new(60, 30);
        b.device("K1", p(20, 10));
        let own = find(&settle_labels(&b.page), name("K1", 0)).rect;
        b.page.labels[0].kept = Some(own.moved(Pt::new(0, s(6)).minus(p(20, 10))));
        b.device("K2", p(34, 13));
        if set {
            b.page.fixed_texts.push(fixed("K2", own));
        } else {
            b.page.labels[1].kept = Some(own.moved(Pt::default().minus(p(34, 13))));
        }
        (b, own)
    };
    let (b, own) = page(true);
    let stood = find(&settle_labels(&b.page), name("K1", 0)).rect;
    assert_ne!(stood, own);
    let mut dragged = b.page.clone();
    dragged.fixed_texts[0].rect = own.moved(p(20, 10));
    assert_eq!(find(&held(&b.page, &dragged).settled, name("K1", 0)).rect, stood);
    let mut gone = b.page.clone();
    gone.fixed_texts.clear();
    gone.parts.retain(|x| x.id.0 != id("K2"));
    gone.labels.retain(|l| l.id.owner != id("K2"));
    assert_eq!(find(&held(&b.page, &gone).settled, name("K1", 0)).rect, own);

    let (mut b, _) = page(false);
    let beside = own.moved(Pt::new(-20, 0));
    b.page.labels[1].kept = Some(beside.moved(Pt::default().minus(p(34, 13))));
    let before = b.page.clone();
    assert_eq!(find(&settle_labels(&before), name("K2", 0)).rect, beside);
    // A wire through K2's tag that leaves K1's own place clear.
    down(&mut b, "w", own.x0 - 12, (2, 28));
    let h = held(&before, &b.page);
    assert!(!find(&h.settled, name("K2", 0)).rect.overlaps(own));
    assert_eq!(find(&h.settled, name("K1", 0)).rect, stood);
}

/// Rule 2 and 4: a symbol moved on its page takes its texts along as they stand to it, and they give way to those the
/// edit left alone.
#[test]
fn a_moved_symbol_takes_its_texts_along() {
    let mut b = Page::new(60, 40);
    relay(&mut b, "K1", p(20, 10));
    relay(&mut b, "K2", p(40, 13));
    let off = Rect::sized(Pt::new(s(2), s(1)), TAG);
    b.page
        .labels
        .iter_mut()
        .find(|l| l.id == name("K1", 0))
        .expect("the tag")
        .kept = Some(off);
    let before = b.page.clone();
    let moved = |to: Pt| {
        let mut after = before.clone();
        after
            .parts
            .iter_mut()
            .find(|x| x.id.0 == id("K1"))
            .expect("K1")
            .at = to;
        after
    };
    let h = held(&before, &moved(p(20, 25)));
    assert_eq!(find(&h.settled, name("K1", 0)).rect, off.moved(p(20, 25)));
    assert_eq!(h.kept, [], "relative to the symbol: nothing to write");
    // K2's texts are kept far from it: where K1's tag would lie on them, it gives way.
    // (Another kind of part, or they would read as its.)
    let mut before = before.clone();
    before
        .parts
        .iter_mut()
        .find(|x| x.id.0 == id("K1"))
        .expect("K1")
        .body
        .y1 = s(5);
    for (n, l) in before
        .labels
        .iter_mut()
        .filter(|l| l.id.owner == id("K2"))
        .enumerate()
    {
        l.kept = Some(Rect::sized(Pt::new(-s(10), n as Tick * 12), TAG));
    }
    let was = settle_labels(&before);
    let onto = find(&was, name("K2", 0)).rect.top_left().minus(off.top_left());
    let mut after = before.clone();
    after
        .parts
        .iter_mut()
        .find(|x| x.id.0 == id("K1"))
        .expect("K1")
        .at = onto;
    let h = held(&before, &after);
    assert_eq!(texts(&h.settled, &["K2"]), texts(&was, &["K2"]));
    let t = find(&h.settled, name("K1", 0)).rect;
    assert!(!texts(&was, &["K2"]).values().any(|r| r.overlaps(t)), "{t:?}");
}

/// Rule 5: a covered text never goes onto another text, so no second text moves for it: where another symbol's tag
/// stands on the next place of its list it takes the one after.
#[test]
fn a_covered_text_goes_onto_no_other_text() {
    let mut b = Page::new(60, 30);
    b.device("K1", p(20, 10));
    let alone = b.page.clone();
    let was = find(&settle_labels(&alone), name("K1", 0)).rect;
    down(&mut b, "w", was.centre().x, (2, 28));
    let next = find(&held(&alone, &b.page).settled, name("K1", 0)).rect;
    // The same with the tag of a part of another kind kept there.
    let mut b = Page { page: alone };
    let q = b.part("Q1", p(40, 20), (p(0, 0), p(3, 3)), &[("1", p(0, 1), Side::Left)]);
    b.tag(q, TAG);
    b.page.labels.last_mut().expect("Q1's tag").kept = Some(next.moved(Pt::default().minus(p(40, 20))));
    let before = b.page.clone();
    down(&mut b, "w", was.centre().x, (2, 28));
    let h = held(&before, &b.page);
    let (k1, q1) = (
        find(&h.settled, name("K1", 0)).rect,
        find(&h.settled, name("Q1", 0)).rect,
    );
    assert_eq!(q1, next);
    assert!(k1 != was && !k1.grown(LABEL_CLEAR).overlaps(q1), "{k1:?}");
}

/// Rules 5 and 6: a cable's tag is placed after every symbol's text ("What stays derived"), so it is in no text's way:
/// a covered text steps onto the place it stands at, and a text goes back to its symbol's own place there.
#[test]
fn a_cables_tag_makes_way_for_a_symbols_text() {
    let mut b = Page::new(60, 30);
    b.device("K1", p(20, 10));
    let own = find(&settle_labels(&b.page), name("K1", 0)).rect;
    // Captions on the other places round the symbol but one.
    let ring = [
        Rect::new(p(12, 6), Pt::new(s(30), s(10) - 4)),
        Rect::new(Pt::new(s(21), s(11)), p(30, 20)),
        Rect::new(Pt::new(s(12), own.y1 + 4), p(20, 20)),
    ];
    for (i, r) in ring.into_iter().enumerate() {
        b.page.fixed_texts.push(fixed(&format!("c{i}"), r));
    }
    let alone = b.page.clone();
    down(&mut b, "w", own.centre().x, (2, 28));
    let next = find(&held(&alone, &b.page).settled, name("K1", 0)).rect;
    assert_ne!(next, own);
    for (at, stands, wire) in [(next, own, true), (own, next, false)] {
        let mut b = Page { page: alone.clone() };
        b.page.labels[0].kept = Some(stands.moved(Pt::default().minus(p(20, 10))));
        let tag = cable_tag(&mut b, at);
        let free = b.page.clone();
        down(&mut b, "w", own.centre().x, (2, 28));
        let (before, after) = if wire { (&free, &b.page) } else { (&b.page, &free) };
        assert_eq!(find(&settle_labels(before), tag).rect, at);
        let h = held(before, after);
        assert_eq!(find(&h.settled, name("K1", 0)).rect, at);
    }
}

/// Rule 5: a new cable's tag that has no clear place is set on the text in its way, which has another place; where that
/// text has none, it stands, and so it does where the tag lay on it before the edit.
#[test]
fn a_new_cables_tag_without_a_clear_place_sends_a_text_aside() {
    let mut b = Page::new(60, 30);
    b.device("K1", p(20, 10));
    let own = find(&settle_labels(&b.page), name("K1", 0)).rect;
    // Captions on every place of the cable's tag but the one K1's tag stands at.
    let ring = [
        Rect::new(p(8, 2), Pt::new(s(30), s(10) - 4)),
        Rect::new(p(8, 10), Pt::new(own.x0 - 4, s(20))),
        Rect::new(Pt::new(own.x0 - 4, own.y1 + 4), p(20, 20)),
    ];
    for (i, r) in ring.into_iter().enumerate() {
        b.page.fixed_texts.push(fixed(&format!("c{i}"), r));
    }
    for room in [true, false] {
        let mut b = Page { page: b.page.clone() };
        if !room {
            let beside = Rect::new(Pt::new(s(21) + 4, s(8)), p(30, 20));
            b.page.fixed_texts.push(fixed("c3", beside));
        }
        let before = b.page.clone();
        assert_eq!(find(&settle_labels(&before), name("K1", 0)).rect, own);
        let tag = cable_tag(&mut b, own);
        let h = held(&before, &b.page);
        let (k1, w1) = (find(&h.settled, name("K1", 0)).rect, find(&h.settled, tag).rect);
        assert_eq!(k1 == own, !room, "{k1:?}");
        assert!(!room || (w1 == own && !k1.overlaps(w1)), "{k1:?} {w1:?}");
        assert_eq!(h.stepped.contains(&PartId(id("K1"))), room);
        assert_eq!(settle_labels(&stored(&b.page, &h)), h.settled);
    }
    // A tag that would lie on the symbol all the same sends nobody.
    let mut near = Page { page: b.page.clone() };
    cable_tag(&mut near, own.moved(Pt::new(24, 0)));
    assert_eq!(find(&held(&b.page, &near.page).settled, name("K1", 0)).rect, own);
    // Nor does one that would lie on a text a person set: that text moves for nothing, and the line beside it stays.
    let mut set = Page { page: b.page.clone() };
    set.page.labels.clear();
    let line = Rect::new(Pt::new(own.x1 - 8, own.y0), Pt::new(own.x1, own.y1));
    let at = line.top_left().minus(p(20, 10));
    text(&mut set, PartId(id("K1")), 1, LabelKind::Data, at, line.size());
    let dragged = Rect::new(own.top_left(), Pt::new(line.x0 - 4, own.y1));
    let mut alone = Page {
        page: set.page.clone(),
    };
    set.page.fixed_texts.push(fixed("K1", dragged));
    for (b, stays) in [(&mut alone, false), (&mut set, true)] {
        let before = b.page.clone();
        assert_eq!(find(&settle_labels(&before), name("K1", 1)).rect, line);
        cable_tag(b, own);
        let h = held(&before, &b.page);
        assert_eq!(find(&h.settled, name("K1", 1)).rect == line, stays);
        assert_eq!(h.stepped.is_empty(), stays);
    }
    b.page.labels[0].kept = Some(own.moved(Pt::default().minus(p(20, 10))));
    let tag = cable_tag(&mut b, own);
    let before = b.page.clone();
    assert!(find(&settle_labels(&before), tag).rect.overlaps(own));
    b.device("Q1", p(45, 10));
    let h = held(&before, &b.page);
    assert_eq!(find(&h.settled, name("K1", 0)).rect, own);
}

/// Rule 10: a kept text at its symbol's own place counts as standing there.
#[test]
fn a_kept_text_at_its_own_place_has_rank_0() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(20, 10));
    let own = find(&settle_labels(&b.page), name("K1", 0));
    let rel = own.rect.moved(Pt::default().minus(p(20, 10)));
    b.page.labels[0].kept = Some(rel);
    assert_eq!(find(&settle_labels(&b.page), name("K1", 0)), own);
    b.page.labels[0].kept = Some(rel.moved(Pt::new(-5, 0)));
    assert_eq!(find(&settle_labels(&b.page), name("K1", 0)).rank, 1);
}

/// Rule 10: a plan is judged by the page that will be drawn. The only way of a wire runs through a kept tag: in a
/// session that holds texts the tag will step aside and the wire is offered; in one that does not it stays under it,
/// and the plan's quality says so.
#[test]
fn a_plan_through_a_tag_that_can_step_aside_is_judged_with_it_aside() {
    let mut b = Page::new(40, 30);
    b.device("K1", p(20, 10));
    // Kept far from its symbol, in the one opening of a wall across the page.
    b.page.labels[0].kept = Some(Rect::sized(Pt::new(-s(7) - 14, s(7)), TAG));
    b.part("L", p(0, 16), (p(0, 0), p(12, 4)), &[("1", p(0, 1), Side::Left)]);
    b.part(
        "R",
        p(14, 16),
        (p(0, 0), p(26, 4)),
        &[("1", p(26, 1), Side::Right)],
    );
    let from = b.junction("a", p(13, 2));
    let to = b.junction("c", p(13, 24));
    let before = b.page.clone();
    let w = b.wire("w", from, to, &[]);
    let jobs = Jobs {
        wires: vec![w],
        keep_junctions: true,
        ..Jobs::default()
    };
    let mut held_page = b.page.clone();
    held_page.stood = Some(Stood::on(&before));
    let (as_ew, as_window) = (route(&b.page, &jobs), route(&held_page, &jobs));
    assert_eq!(as_window.routes.len(), 1, "{as_window:?}");
    assert_eq!(
        as_window.after.counts.across_texts, 0,
        "{:?}",
        as_window.after.findings
    );
    assert!(as_ew.routes.is_empty() || as_ew.after.counts.across_texts == 1);
    // The page the plan's edit then leaves is the one it was judged by.
    let mut done = b.page.clone();
    done.wires[0].route.clone_from(&as_window.routes[0].1);
    assert_eq!(held(&before, &done).settled, as_window.after.labels);
    // The move's re-solve and Arrange read the same.
    let mut after = done.clone();
    after.stood = Some(Stood::on(&before));
    assert!(resolve_move(&before, &after, &[w]).is_empty());
    let arranged = arrange(&held_page, Scope::Page, &[]);
    assert!(arranged.plan.after.counts.across_texts == 0);
}

/// The one repair round of the placer (§5.3) moves a free text aside for one that found no clear place, and never a kept
/// one: K1's tag stands where K2's has its only place.
#[test]
fn a_kept_text_makes_no_room_for_another() {
    let mut b = Page::new(40, 30);
    let k1 = b.part("K1", p(10, 10), (p(-1, 0), p(1, 4)), &[("1", p(0, 0), Side::Up)]);
    let k2 = b.part("K2", p(15, 10), (p(-1, 0), p(1, 4)), &[("1", p(0, 0), Side::Up)]);
    let y = s(1);
    let one = text(&mut b, k1, 0, LabelKind::Tag, Pt::new(s(1) + LABEL_CLEAR, y), TAG);
    let two = text(
        &mut b,
        k2,
        1,
        LabelKind::Tag,
        Pt::new(-s(1) - LABEL_CLEAR - TAG.0, y),
        TAG,
    );
    // Texts on every other place of K2's tag.
    let (x0, x1, top) = (s(11), s(14), s(10) + y);
    for (i, (from, to)) in [
        (Pt::new(x0, 0), Pt::new(s(30), top - 1)),
        (Pt::new(x0, top + TAG.1 + 1), Pt::new(x1, s(30))),
        (Pt::new(x0, s(14) + 1), Pt::new(s(30), s(30))),
        (Pt::new(s(16) + 1, 0), Pt::new(s(30), s(30))),
    ]
    .into_iter()
    .enumerate()
    {
        b.page
            .fixed_texts
            .push(fixed(&format!("f{i}"), Rect::new(from, to)));
    }
    let own = Rect::sized(p(10, 10).plus(Pt::new(s(1) + LABEL_CLEAR, y)), TAG);
    let free = settle_labels(&b.page);
    assert_ne!(find(&free, one).rect, own);
    assert!(!find(&free, one).rect.overlaps(find(&free, two).rect));
    let label = b.page.labels.iter_mut().find(|l| l.id == one);
    label.expect("a label").kept = Some(own.moved(Pt::default().minus(p(10, 10))));
    assert_eq!(find(&settle_labels(&b.page), one).rect, own);
}

/// Lines a symbol's author set close, sharing the fonts' line gap, are one block: a wire through them sends them
/// together to the other side, where they stand as their author set them and lie on nothing (the function text followed
/// the rating alone, and the check named the two).
#[test]
fn lines_set_close_step_aside_together() {
    let mut b = Page::new(40, 30);
    let part = b.device("K1", p(20, 10));
    let x = -s(1) - LABEL_CLEAR - TAG.0;
    let close = TAG.1 - TAG.1 / 8;
    let ids = [
        text(&mut b, part, 0, LabelKind::Tag, Pt::new(x, 0), TAG),
        text(&mut b, part, 1, LabelKind::Data, Pt::new(x, close), TAG),
        text(&mut b, part, 2, LabelKind::Data, Pt::new(x, 2 * close), TAG),
    ];
    let before = b.page.clone();
    down(&mut b, "W", s(20) + x + TAG.0 / 2, (2, 26));
    let held = held(&before, &b.page);
    let at = ids.map(|i| find(&held.settled, i).rect);
    assert!(at.iter().all(|r| r.x0 > s(20)), "beside the wire: {at:?}");
    assert_eq!(
        [at[1].y0 - at[0].y0, at[2].y0 - at[1].y0],
        [close, close],
        "{at:?}"
    );
    let after = stored(&b.page, &held);
    let found = ew_drafting::measure(&after).findings.texts_on_texts;
    assert_eq!(found, [], "the block lies on nothing");
}
