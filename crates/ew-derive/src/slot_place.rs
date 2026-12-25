// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the texts of a symbol stand in an orientation of it: the angle and the alignment a text prints with, and the
//! place of each text slot ([`slot_places`]). `ew-scene` draws by it, and what measures a page's texts reads it.

use std::collections::BTreeMap;

use ew_dl::Path;
use ew_schema::{Align, Dir4, Primitive, SlotKind, SymbolDef, TextSlot, Typeface};
use ew_units::{Angle2, Nm, Orient2, Pt2, Rect};

/// Ticks to a grid step of a symbol, for the distances of [`columns`] and [`open`].
const TICKS: u32 = 16;
/// The furthest a slot of a column stands under the one before it: a step and a half
/// (docs/design/06a-texts-window.md §5.6 rule 5).
const COLUMN_PITCH: i64 = 24;

/// What a text slot prints at the place its symbol gives it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotLine {
    /// A text.
    Prints,
    /// A text whose box the program keeps (docs/design/06a-texts-window.md §5.5), from the symbol's origin.
    Kept(Rect),
    /// Nothing: it is hidden, has no words, or the page says them elsewhere.
    Quiet,
    /// Its text stands where a person or an import set it.
    Set,
}

/// The height of one line of text of em height `em` in `face`: the ascent and descent the scene's text box measures,
/// rounded up to a hundredth of the em (the Noto faces 1.362 em, Routed Gothic 1.618).
pub fn line_height(em: Nm, face: &Typeface) -> Nm {
    let share = match face {
        Typeface::TechnicalDrawing => 162,
        Typeface::Standard | Typeface::Narrow | Typeface::Mono | Typeface::Unknown(_) => 137,
    };
    Nm(em.0.saturating_mul(share) / 100)
}

/// `d` turned by `variant` as a direction; an unknown direction is kept.
pub fn transform_dir(d: &Dir4, variant: Orient2) -> Dir4 {
    let v = match d {
        Dir4::Up => (0, -1),
        Dir4::Right => (1, 0),
        Dir4::Down => (0, 1),
        Dir4::Left => (-1, 0),
        Dir4::Unknown(_) => return d.clone(),
    };
    let p = variant.apply(Pt2::new(Nm(v.0), Nm(v.1)));
    match (p.x.0, p.y.0) {
        (0, -1) => Dir4::Up,
        (1, 0) => Dir4::Right,
        (0, 1) => Dir4::Down,
        _ => Dir4::Left,
    }
}

/// The angle a text drawn at `angle` in the symbol frame prints at, on any placement of its symbol: turning or
/// mirroring a placement never turns a text (owner, 2026-11-15), so it is `angle` itself, made readable (a direction
/// in `(90°, 270°]`, which would read upside down or top to bottom, is turned by 180°). The result is normalised to
/// `[0°, 360°)` and lies in `[0°, 90°] ∪ (270°, 360°)`.
///
/// ```
/// use ew_derive::upright_angle;
/// use ew_units::Angle2;
///
/// assert_eq!(upright_angle(Angle2(0)), Angle2(0));
/// assert_eq!(upright_angle(Angle2(90_000)), Angle2(90_000));
/// assert_eq!(upright_angle(Angle2(180_000)), Angle2(0));
/// assert_eq!(upright_angle(Angle2(-30_000)), Angle2(330_000));
/// ```
pub fn upright_angle(angle: Angle2) -> Angle2 {
    readable(angle).0
}

/// The angle a slot of `def` drawn at `angle` in the symbol frame prints at on a symbol in `variant`: [`upright_angle`],
/// except on a bus symbol, whose texts turn with its body ([`turned_with_body`]).
pub fn slot_angle(def: &SymbolDef, angle: Angle2, variant: Orient2) -> Angle2 {
    if crate::is_bus_symbol(def) {
        turned_with_body(&Align::TopLeft, angle, variant).0
    } else {
        upright_angle(angle)
    }
}

/// Where a text of a bus symbol (doc 10 §2.7), drawn at `angle` and aligned `align` in the symbol frame, prints on the
/// symbol in `variant`: its texts stand inside its body, so they turn with it, still reading from the bottom or the
/// right. Its angle is its line's once the variant has turned it, made readable ([`upright_angle`]); its alignment keeps
/// its box on the side of its anchor that the variant maps it to, read in the printed text's frame. An alignment of a
/// newer format is kept, the text then printed as [`placed_align`] prints it.
pub fn turned_with_body(align: &Align, angle: Angle2, variant: Orient2) -> (Angle2, Align) {
    let Some((h, v)) = align_parts(align) else {
        return (upright_angle(angle), align.clone());
    };
    const R: i64 = 1_000_000;
    let base = |a: Angle2| ew_dl::num::arc_point(Pt2::ORIGIN, Nm(R), Nm(R), a);
    let down = |b: Pt2| Pt2::new(Nm(-b.y.0), b.x);
    let (upright, turned) = readable(angle);
    let (b0, d0) = (base(upright), down(base(upright)));
    // Into the box, in the symbol frame, then on the sheet.
    let (dx, dy) = if turned { (h, v) } else { (-h, -v) };
    // Every value is at most 2·R, so the sheet vector fits `i64`.
    let into = |a: Nm, b: Nm| Nm((dx * i128::from(a.0) + dy * i128::from(b.0)) as i64);
    let moved = variant.apply(Pt2::new(into(b0.x, d0.x), into(b0.y, d0.y)));
    // The printed line: of the quarter turns of the text's angle and their mirror images, the one along the turned line.
    let line = variant.apply(b0);
    let near = |p: Pt2| (p.x.0 - line.x.0).abs() <= 2 && (p.y.0 - line.y.0).abs() <= 2;
    let Some(printed) = (0..4)
        .flat_map(|k| [upright.0 + k * 90_000, 180_000 - upright.0 + k * 90_000])
        .map(|a| upright_angle(Angle2(a)))
        .find(|a| near(base(*a)) || near(Pt2::new(Nm(-base(*a).x.0), Nm(-base(*a).y.0))))
    else {
        return (upright_angle(angle), placed_align(align, angle, variant));
    };
    let (bp, dp) = (base(printed), down(base(printed)));
    let dot = |a: Pt2| i128::from(moved.x.0) * i128::from(a.x.0) + i128::from(moved.y.0) * i128::from(a.y.0);
    let side = |c: i128| {
        if 2 * c.abs() < i128::from(R) * i128::from(R) {
            0
        } else {
            c.signum()
        }
    };
    (printed, align_of(-side(dot(bp)), -side(dot(dp))))
}

/// The readable angle of `angle` and whether the readability turn of 180° was applied to reach it.
fn readable(angle: Angle2) -> (Angle2, bool) {
    let a = i64::from(angle.normalized().0);
    let turned = a > 90_000 && a <= 270_000;
    let a = if turned { a - 180_000 } else { a };
    (Angle2(a.rem_euclid(360_000) as i32), turned)
}

/// The alignment of a text drawn at `angle` and aligned `align` in the symbol frame, on a symbol in `variant`. The
/// text prints at [`upright_angle`]; its alignment is chosen so that the text lies on the side of its anchor that the
/// variant maps its side in the symbol to: the direction from the anchor into the text's box (the opposite of the
/// alignment: a text aligned middle right lies left of its anchor) is mapped by the variant and read back in the
/// text's own frame, and a component of at least half its length keeps its sign. So a tag left of its body (middle
/// right) on a symbol turned a quarter clockwise stands centred above it (bottom centre), and a designation beside a
/// connection point stays beside it, on the side away from the line. A baseline alignment is read as a bottom one (the
/// text lies above its anchor) and stays on the baseline while the text still lies above it; brought below it (a text
/// at 180°, a symbol turned half round) it is a top alignment, beside it a middle one (doc 09 §4.8). An alignment of a
/// newer format is kept.
pub fn placed_align(align: &Align, angle: Angle2, variant: Orient2) -> Align {
    keep_baseline(align, side_align(align, angle, variant))
}

/// [`placed_align`] with a baseline alignment read as a bottom one.
fn side_align(align: &Align, angle: Angle2, variant: Orient2) -> Align {
    let Some((h, v)) = align_parts(align) else {
        return align.clone();
    };
    let (upright, turned) = readable(angle);
    // Into the box, in the printed text's frame (x along the baseline, y down the glyphs); the readability turn
    // reverses both.
    let (dx, dy) = if turned { (h, v) } else { (-h, -v) };
    const R: i64 = 1_000_000;
    let base = ew_dl::num::arc_point(Pt2::ORIGIN, Nm(R), Nm(R), upright);
    let down = Pt2::new(Nm(-base.y.0), base.x);
    let (bx, by, wx, wy) = (
        i128::from(base.x.0),
        i128::from(base.y.0),
        i128::from(down.x.0),
        i128::from(down.y.0),
    );
    // Every value is at most 2·R, so the sheet vector fits `i64`.
    let sheet = Pt2::new(Nm((dx * bx + dy * wx) as i64), Nm((dx * by + dy * wy) as i64));
    let moved = variant.apply(sheet);
    let (mx, my) = (i128::from(moved.x.0), i128::from(moved.y.0));
    let side = |c: i128| {
        if 2 * c.abs() < i128::from(R) * i128::from(R) {
            0
        } else {
            c.signum()
        }
    };
    align_of(-side(mx * bx + my * by), -side(mx * wx + my * wy))
}

/// The alignment of slot `slot` of `def`, drawn at `angle`, on a symbol in `variant`: [`placed_align`], except for a
/// connection point's designation printing horizontally that the variant brought centred above or below its anchor
/// (it stood beside it in the symbol) while its point's line leaves sideways: it runs along the line, away from the
/// body (left-aligned on a line leaving right), so that it does not run into the body.
pub fn slot_align(def: &SymbolDef, slot: &TextSlot, angle: Angle2, variant: Orient2) -> Align {
    let placed = side_align(&slot.align, angle, variant);
    let SlotKind::CpDesignation(idx) = &slot.kind else {
        return keep_baseline(&slot.align, placed);
    };
    let (Some((h0, _)), Some((0, v))) = (align_parts(&slot.align), align_parts(&placed)) else {
        return keep_baseline(&slot.align, placed);
    };
    if h0 == 0 || upright_angle(angle) != Angle2::ZERO {
        return keep_baseline(&slot.align, placed);
    }
    let along = match def
        .cps
        .iter()
        .find(|cp| cp.idx == *idx)
        .map(|cp| transform_dir(&cp.dir, variant))
    {
        Some(Dir4::Right) => align_of(-1, v),
        Some(Dir4::Left) => align_of(1, v),
        _ => placed,
    };
    keep_baseline(&slot.align, along)
}

/// Where each slot of `def` prints on a symbol in `variant` where no override moves or turns it, by slot index: its
/// anchor in the symbol's frame after the variant and its alignment. A slot that prints nothing here (`line`) keeps both
/// as its slot gives them, so a text an override moves keeps the alignment it was stored with and prints where it did.
/// A slot stands at its point turned by the variant, aligned by [`slot_align`], but for three rules. `high` is the height
/// of one line of a slot's style ([`line_height`]).
///
/// **The lines of a column close up** (docs/design/06a-texts-window.md §5.6 rule 5): the n-th line of a column
/// ([`columns`]) that prints stands at its n-th slot, counted from the last where the texts stand over their points. A
/// column with a set line, or with one the program keeps elsewhere, stands as its author drew it.
///
/// **No line begins before the one before it ends** (§5.6.1): a symbol's slots are drawn in grid steps and its texts in
/// millimetres, so the lines that stand nearer than they are high are opened ([`open`]).
///
/// **On a symbol with connection points turned a quarter** (B, D, F, H) its texts that print level are placed anew
/// round its body so that none stands on another or on the symbol (owner, 2026-11-22). The body is the bounds of its
/// graphics and its static texts' anchors in `variant`, and a step above or below the point of each pin's designation
/// that prints there. Lying flat (no pin leaves up or down), its tags stand centred above the body and its other texts
/// centred below it; standing up (a symbol drawn lying), all stand right-aligned left of the body from its top, the tags
/// first. Each stands a quarter step clear of the body and a line from the one before it, in the order they stand down
/// the unturned symbol; a line is a step and a half, or the height of the line before where that is more, and only the
/// slots that print take one. A pin's designation keeps its place at its pin.
pub fn slot_places(
    def: &SymbolDef,
    variant: Orient2,
    high: impl Fn(&TextSlot) -> Nm,
    line: impl Fn(usize) -> SlotLine,
) -> Vec<(Pt2, Align)> {
    // A bus symbol's texts stand inside its body and turn with it (doc 10 §2.7).
    if crate::is_bus_symbol(def) {
        return def
            .text_slots
            .iter()
            .map(|s| (variant.apply(s.pos), turned_with_body(&s.align, s.rot, variant).1))
            .collect();
    }
    let shown = |i: usize| matches!(line(i), SlotLine::Prints | SlotLine::Kept(_));
    let near = def.grid.nm_of_tick(1, 4).map_or(0, |d| d.0);
    let drawn: Vec<(Pt2, Align)> = def
        .text_slots
        .iter()
        .map(|s| (variant.apply(s.pos), slot_align(def, s, s.rot, variant)))
        .collect();
    let elsewhere = |i: usize, at: Pt2| match line(i) {
        SlotLine::Kept(r) => {
            !(r.min().x.0 - near..=r.max().x.0 + near).contains(&at.x.0)
                || !(r.min().y.0 - near..=r.max().y.0 + near).contains(&at.y.0)
        }
        _ => false,
    };
    // The columns closed up: each its printing lines and their places.
    let mut closed: Vec<Vec<(usize, Pt2)>> = (columns(def).into_iter())
        .filter(|column| column.iter().all(|&i| line(i) != SlotLine::Set))
        .map(|column| {
            // Lines that stand over their points close up downward, to the slot nearest the body under them.
            let over = align_parts(&def.text_slots[column[0]].align).is_some_and(|(_, v)| v > 0);
            let printing: Vec<usize> = column.iter().copied().filter(|&i| shown(i)).collect();
            let from = if over { column.len() - printing.len() } else { 0 };
            (printing.iter().zip(&column[from..]))
                .map(|(&i, &at)| (i, variant.apply(def.text_slots[at].pos)))
                .collect()
        })
        .collect();
    let mut places = loop {
        let mut places = drawn.clone();
        for &(i, at) in closed.iter().flatten() {
            places[i].0 = at;
        }
        open(def, variant, &high, shown, &mut places);
        let columns = closed.len();
        closed.retain(|c| !c.iter().any(|&(i, _)| elsewhere(i, places[i].0)));
        if closed.len() == columns {
            break places;
        }
    };
    let Some((body, flat)) = turned_body(def, variant) else {
        return places;
    };
    let quarters = |n: i64| def.grid.nm_of_tick(n, 4).map_or(0, |d| d.0);
    let (clear, step, pitch) = (quarters(1), quarters(4), quarters(6));
    let (mut top, mut bottom) = (body.min().y.0, body.max().y.0);
    for (i, (at, align)) in places.iter().enumerate() {
        let s = &def.text_slots[i];
        if !matches!(s.kind, SlotKind::CpDesignation(_)) || !shown(i) {
            continue;
        }
        let (up, down) = match align_parts(align).map_or(0, |(_, v)| v) {
            1 => (step, 0),
            -1 => (0, step),
            _ => (step / 2, step / 2),
        };
        top = top.min(at.y.0.saturating_sub(up));
        bottom = bottom.max(at.y.0.saturating_add(down));
    }
    let tag = |i: usize| matches!(def.text_slots[i].kind, SlotKind::Tag);
    let mut anew: Vec<usize> = (0..def.text_slots.len())
        .filter(|&i| {
            let s = &def.text_slots[i];
            !matches!(s.kind, SlotKind::CpDesignation(_)) && upright_angle(s.rot) == Angle2::ZERO
        })
        .collect();
    anew.sort_by_key(|&i| (!tag(i), def.text_slots[i].pos.y, def.text_slots[i].pos.x, i));
    let left = body.min().x.0.saturating_sub(clear);
    let centre = body.min().x.0.saturating_add(body.width().0 / 2);
    let mut above = top.saturating_sub(clear);
    let mut below = if flat {
        bottom.saturating_add(clear)
    } else {
        body.min().y.0
    };
    for i in anew.into_iter().filter(|&i| shown(i)) {
        let line = high(&def.text_slots[i]).0;
        if flat && tag(i) {
            places[i] = (Pt2::new(Nm(centre), Nm(above)), Align::BottomCentre);
            let (end, _) = def
                .grid
                .tick_span(Nm(above.saturating_sub(line)), Nm(above), TICKS);
            above = above.saturating_sub(pitch).min(ticks(def, end).0);
        } else {
            places[i] = if flat {
                (Pt2::new(Nm(centre), Nm(below)), Align::TopCentre)
            } else {
                (Pt2::new(Nm(left), Nm(below)), Align::TopRight)
            };
            let (_, end) = def
                .grid
                .tick_span(Nm(below), Nm(below.saturating_add(line)), TICKS);
            below = below.saturating_add(pitch).max(ticks(def, end).0);
        }
    }
    places
}

/// `n` ticks of `def`'s grid ([`TICKS`]).
fn ticks(def: &SymbolDef, n: i64) -> Nm {
    def.grid.nm_of_tick(n, TICKS).unwrap_or(Nm::ZERO)
}

/// **No line begins before the one before it ends** (docs/design/06a-texts-window.md §5.6.1): of the slots of `def` that
/// print (`shown`) on one edge of the symbol in `variant`, on one side of it and one way of reading, the tag among them,
/// each line of `places` that would begin before the one before it ends moves to where that ends, in whole ticks of the
/// symbol's grid, by which the page rounds its texts' boxes. The tag stands still and the lines give way from it; without
/// one the end a column closes towards stands still. A pin's designation is no line.
fn open(
    def: &SymbolDef,
    variant: Orient2,
    high: impl Fn(&TextSlot) -> Nm,
    shown: impl Fn(usize) -> bool,
    places: &mut [(Pt2, Align)],
) {
    /// A line down its text: where it begins and ends, in ticks, and its slot.
    type Line = (i64, i64, usize);
    let mut edges: BTreeMap<(bool, i64, i128), Vec<Line>> = BTreeMap::new();
    for (i, (at, align)) in places.iter().enumerate() {
        let slot = &def.text_slots[i];
        let upward = match upright_angle(slot.rot).0 {
            0 => false,
            90_000 => true,
            _ => continue,
        };
        let Some((side, v)) = align_parts(align) else {
            continue;
        };
        if !shown(i) || matches!(slot.kind, SlotKind::CpDesignation(_)) {
            continue;
        }
        let (edge, down) = if upward { (at.y, at.x) } else { (at.x, at.y) };
        let line = high(slot).0;
        // How far the line stands over its point and under it; of a baseline's, a little more than any face's shares.
        let (over, under) = match align {
            Align::BaselineLeft | Align::BaselineCentre | Align::BaselineRight => {
                (line.saturating_mul(79) / 100, line.saturating_mul(23) / 100)
            }
            _ if v > 0 => (line, 0),
            _ if v < 0 => (0, line),
            _ => (line - line / 2, line - line / 2),
        };
        let (begin, end) = (def.grid).tick_span(
            Nm(down.0.saturating_sub(over)),
            Nm(down.0.saturating_add(under)),
            TICKS,
        );
        let edge = def.grid.tick_of(edge, TICKS).0;
        edges
            .entry((upward, edge, side))
            .or_default()
            .push((begin, end, i));
    }
    for ((upward, ..), mut lines) in edges {
        let tag = |i: usize| matches!(def.text_slots[i].kind, SlotKind::Tag);
        lines.sort_by_key(|&(begin, _, i)| (begin, !tag(i), i));
        let still = lines.iter().position(|l| tag(l.2)).unwrap_or_else(|| {
            // Its lines stand over their points, in the symbol as drawn, and the variant may turn it upside down.
            let over = align_parts(&def.text_slots[lines[0].2].align).is_some_and(|(_, v)| v > 0);
            let down = if upward { (1, 0) } else { (0, 1) };
            let turned = variant.apply(Pt2::new(Nm(down.0), Nm(down.1)));
            if over == (turned.x.0 + turned.y.0 < 0) {
                0
            } else {
                lines.len() - 1
            }
        });
        let mut give_way = |i: usize, by: i64| {
            let at = &mut places[i].0;
            let down = if upward { &mut at.x } else { &mut at.y };
            down.0 = down.0.saturating_add(ticks(def, by).0);
        };
        let mut last = lines[still].1;
        for &(begin, end, i) in &lines[still + 1..] {
            let by = (last - begin).max(0);
            give_way(i, by);
            last = end + by;
        }
        let mut next = lines[still].0;
        for &(begin, end, i) in lines[..still].iter().rev() {
            let by = (end - next).max(0);
            give_way(i, -by);
            next = begin - by;
        }
    }
}

/// The columns of `def`'s text slots (docs/design/06a-texts-window.md §5.6 rule 5), each two slots or more from its
/// first line down: slots of one edge and one alignment that read the same way, level or upward, each at most
/// [`COLUMN_PITCH`] under the one before it, "under" read along the text. The tag and a pin's designation are no line of
/// a column.
fn columns(def: &SymbolDef) -> Vec<Vec<usize>> {
    let tick = |x: Nm| def.grid.tick_of(x, TICKS).0;
    // Each slot's way of reading, its edge and its place down the text.
    let mut lines: Vec<(i64, i64, bool, usize)> = (def.text_slots.iter().enumerate())
        .filter(|(_, s)| !matches!(s.kind, SlotKind::Tag | SlotKind::CpDesignation(_)))
        .filter_map(|(i, s)| match upright_angle(s.rot).0 {
            0 => Some((tick(s.pos.y), tick(s.pos.x), false, i)),
            90_000 => Some((tick(s.pos.x), tick(s.pos.y), true, i)),
            _ => None,
        })
        .collect();
    lines.sort_unstable();
    let mut open: Vec<Vec<(i64, i64, bool, usize)>> = Vec::new();
    for line in lines {
        let slot = &def.text_slots[line.3];
        let under = |c: &&mut Vec<(i64, i64, bool, usize)>| {
            c.last().is_some_and(|l| {
                let last = &def.text_slots[l.3];
                (l.1, l.2) == (line.1, line.2)
                    && (&last.align, last.rot) == (&slot.align, slot.rot)
                    && line.0 > l.0
                    && line.0 - l.0 <= COLUMN_PITCH
            })
        };
        match open.iter_mut().find(under) {
            Some(column) => column.push(line),
            None => open.push(vec![line]),
        }
    }
    open.into_iter()
        .filter(|c| c.len() > 1)
        .map(|c| c.into_iter().map(|l| l.3).collect())
        .collect()
}

/// The body a symbol turned a quarter places its texts round ([`slot_places`]): the bounds of its graphics in
/// `variant`, its own texts' anchors included, and whether it lies flat (none of its pins leaves up or down). `None`
/// for a variant that is no quarter turn and for a symbol without connection points or graphics.
fn turned_body(def: &SymbolDef, variant: Orient2) -> Option<(Rect, bool)> {
    if variant.quarter_turns() % 2 == 0 || def.cps.is_empty() {
        return None;
    }
    // An arc reaches as far as it is drawn, not as its whole ellipse would, and a box's shadow falls past it.
    let (mut drawn, mut rest) = (Vec::new(), def.clone());
    for prim in &def.graphics {
        match prim {
            Primitive::Arc(a) => {
                let (c, rx, ry) = centre_radii(a.rect.0);
                drawn.extend(Path::arc(c, rx, ry, a.start, a.sweep).points());
            }
            Primitive::Rect(r) => {
                let far = r.shadow.filter(|s| s.0 > 0);
                drawn.extend(far.map(|s| r.rect.0.max() + Pt2::new(s, s)));
            }
            _ => {}
        }
    }
    rest.graphics.retain(|prim| !matches!(prim, Primitive::Arc(_)));
    let body = (rest.graphic_bounds().into_iter())
        .flat_map(|(lo, hi)| [lo, hi])
        .chain(drawn)
        .map(|p| Rect::from_point(variant.apply(p)))
        .reduce(Rect::union)?;
    let flat = !def
        .cps
        .iter()
        .any(|cp| matches!(transform_dir(&cp.dir, variant), Dir4::Up | Dir4::Down));
    Some((body, flat))
}

/// The centre and radii of an axis-aligned box: centre `min + size / 2`, radii `size / 2`, halving toward
/// zero.
pub fn centre_radii(r: Rect) -> (Pt2, Nm, Nm) {
    let (rx, ry) = (Nm(r.width().0 / 2), Nm(r.height().0 / 2));
    (Pt2::new(r.min().x + rx, r.min().y + ry), rx, ry)
}

/// The horizontal and vertical parts of `align`, each −1 (left, top), 0 (centre, middle) or 1 (right, bottom), a
/// baseline alignment's vertical part read as bottom; `None` for an alignment of a newer format.
pub fn align_parts(align: &Align) -> Option<(i128, i128)> {
    Some(match align {
        Align::TopLeft => (-1, -1),
        Align::TopCentre => (0, -1),
        Align::TopRight => (1, -1),
        Align::MiddleLeft => (-1, 0),
        Align::Centre => (0, 0),
        Align::MiddleRight => (1, 0),
        Align::BottomLeft | Align::BaselineLeft => (-1, 1),
        Align::BottomCentre | Align::BaselineCentre => (0, 1),
        Align::BottomRight | Align::BaselineRight => (1, 1),
        Align::Unknown(_) => return None,
    })
}

/// `placed` (a nine-way alignment from `align` read as [`align_parts`] reads it) on the baseline again when `align` is
/// a baseline alignment and the text still lies above its anchor (`placed` is a bottom one).
fn keep_baseline(align: &Align, placed: Align) -> Align {
    let baseline = matches!(
        align,
        Align::BaselineLeft | Align::BaselineCentre | Align::BaselineRight
    );
    match placed {
        Align::BottomLeft if baseline => Align::BaselineLeft,
        Align::BottomCentre if baseline => Align::BaselineCentre,
        Align::BottomRight if baseline => Align::BaselineRight,
        other => other,
    }
}

/// The alignment of the parts `h` and `v` ([`align_parts`]; any value above 0 counts as 1).
fn align_of(h: i128, v: i128) -> Align {
    match (h.signum(), v.signum()) {
        (-1, -1) => Align::TopLeft,
        (0, -1) => Align::TopCentre,
        (1, -1) => Align::TopRight,
        (-1, 0) => Align::MiddleLeft,
        (0, 0) => Align::Centre,
        (1, 0) => Align::MiddleRight,
        (-1, 1) => Align::BottomLeft,
        (0, 1) => Align::BottomCentre,
        _ => Align::BottomRight,
    }
}
