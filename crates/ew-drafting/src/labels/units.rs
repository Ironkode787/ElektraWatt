// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The units of the text placer (docs/design/06a-drafting.md §5.2): the blocks of the block rule and every other
//! label alone, and the rules that change their places before the choice: the stacked marks and the two rows.

use std::collections::BTreeMap;

use crate::consts::{LABEL_CLEAR, LINE_GAP};
use crate::model::{LabelId, LabelKind, Owner, PartId, Places, Pt, Rect, Side, TextAlign, Tick};

use super::places::mark_name_beyond;
use super::{Ground, Unit};

/// The units of the page: the blocks of the block rule and every other label alone (§5.2).
///
/// **The block rule.** The texts of one part that join a block ([`LabelKind::blocks`]: every one but a pin's number)
/// and stand on one side of its body (left of its middle, right of it, or across it) and one under the other are one block: it is placed as one
/// label of their joined box, with the places of its first member's kind, and its members keep their places in it. A
/// member that overlaps another at its first place, or stands beside the block, is placed on its own.
///
/// The texts of a cylinder sensor's mark ([`LabelKind::SensorMark`]) are one block whatever their gaps: the place of
/// each rank in its list is its members' places of that rank joined, so that no text of the block moves alone.
///
/// With `kept`, a text the program keeps (§5.5) is a unit alone, in its box; else it joins its block as a free one.
pub(super) fn units(ground: &Ground<'_>, kept: bool) -> Vec<Unit> {
    let page = ground.page;
    let mut order: Vec<usize> = (0..page.labels.len()).collect();
    order.sort_by_key(|&i| page.labels[i].id);
    let origin = |owner: Owner| match owner {
        Owner::Part(p) => ground.parts.get(&p).map(|p| p.at),
        Owner::Mark(m) => page.marks.iter().find(|x| x.id == m).map(|x| x.line.top_left()),
        Owner::Wire(_) => Some(Pt::default()),
    };
    let alone = |i: usize| {
        let l = &page.labels[i];
        let (given, along) = match &l.places {
            Places::At(at) => (
                origin(l.owner).map_or_else(Vec::new, |o| {
                    at.iter().map(|p| Rect::sized(o.plus(*p), l.size)).collect()
                }),
                false,
            ),
            Places::AlongWire => (Vec::new(), true),
        };
        Unit {
            members: vec![(i, Pt::default())],
            size: l.size,
            kind: l.kind,
            owner: l.owner,
            given,
            along,
            stagger: false,
            kept: None,
            overfull: l.overfull,
        }
    };
    // The block candidates by part and side: their first places on the page.
    // Per part and side: (priority, top, ID, index, first place) of each text there.
    type Side = (u8, Tick, LabelId, usize, Rect);
    let mut sides: BTreeMap<(PartId, i8), Vec<Side>> = BTreeMap::new();
    let mut sensor_marks: BTreeMap<PartId, Vec<usize>> = BTreeMap::new();
    let mut out: Vec<Unit> = Vec::new();
    let boxes = if kept { kept_boxes(ground) } else { BTreeMap::new() };
    for &i in &order {
        let l = &page.labels[i];
        if let Some(r) = boxes.get(&i) {
            out.push(Unit {
                kept: Some(*r),
                ..alone(i)
            });
            continue;
        }
        if let (LabelKind::SensorMark, Owner::Part(p)) = (l.kind, l.owner) {
            sensor_marks.entry(p).or_default().push(i);
            continue;
        }
        let first = match (&l.places, l.owner) {
            (Places::At(at), Owner::Part(p)) if l.kind.blocks() => at.first().and_then(|a| {
                let part = ground.parts.get(&p)?;
                Some((p, Rect::sized(part.at.plus(*a), l.size), part.bounds()))
            }),
            _ => None,
        };
        match first {
            Some((p, r, body)) => {
                let cx = body.centre().x;
                let side = if r.x1 <= cx {
                    -1
                } else if r.x0 >= cx {
                    1
                } else {
                    0
                };
                sides
                    .entry((p, side))
                    .or_default()
                    .push((l.kind.priority(), r.y0, l.id, i, r));
            }
            None => out.push(alone(i)),
        }
    }
    for (_, mut members) in sides {
        members.sort();
        let mut block: Vec<(usize, Rect)> = Vec::new();
        let mut rest: Vec<(usize, Rect)> = members.into_iter().map(|m| (m.3, m.4)).collect();
        // Line under line: on none of the block, under or over it with at most a quarter step between. A line joins
        // through the one between it and the first, which may come after it in the order.
        while let Some(k) = rest.iter().position(|(_, r)| {
            block.iter().map(|(_, b)| *b).reduce(Rect::union).is_none_or(|u| {
                !block.iter().any(|(_, b)| b.overlaps(*r))
                    && r.x0 < u.x1
                    && u.x0 < r.x1
                    && r.y0 <= u.y1 + LINE_GAP
                    && u.y0 <= r.y1 + LINE_GAP
            })
        }) {
            block.push(rest.remove(k));
        }
        if block.len() == 1 {
            out.push(alone(block[0].0));
        } else if let Some(union) = block.iter().map(|(_, b)| *b).reduce(Rect::union) {
            let lead = &page.labels[block[0].0];
            out.push(Unit {
                members: block
                    .iter()
                    .map(|(i, b)| (*i, b.top_left().minus(union.top_left())))
                    .collect(),
                size: union.size(),
                kind: lead.kind,
                owner: lead.owner,
                given: vec![union],
                along: false,
                stagger: false,
                kept: None,
                overfull: block.iter().any(|(i, _)| page.labels[*i].overfull),
            });
        }
        out.extend(rest.into_iter().map(|(i, _)| alone(i)));
    }
    for (p, members) in sensor_marks {
        let places: Vec<Vec<Rect>> = members
            .iter()
            .map(|&i| match (&page.labels[i].places, ground.parts.get(&p)) {
                (Places::At(at), Some(part)) => at
                    .iter()
                    .map(|a| Rect::sized(part.at.plus(*a), page.labels[i].size))
                    .collect(),
                _ => Vec::new(),
            })
            .collect();
        let ranks = places.iter().map(Vec::len).min().unwrap_or(0);
        let given: Vec<Rect> = (0..ranks)
            .filter_map(|k| places.iter().map(|v| v[k]).reduce(Rect::union))
            .collect();
        let Some(first) = given.first().copied() else {
            out.extend(members.into_iter().map(alone));
            continue;
        };
        out.push(Unit {
            members: members
                .iter()
                .zip(&places)
                .map(|(&i, v)| (i, v[0].top_left().minus(first.top_left())))
                .collect(),
            size: first.size(),
            kind: LabelKind::SensorMark,
            owner: Owner::Part(p),
            given,
            along: false,
            stagger: false,
            kept: None,
            overfull: false,
        });
    }
    out
}

/// The boxes of the kept texts on the page (§5.5), by index into the page's labels: each one's stored box on its part,
/// fitted with its block to the words it prints now ([`refit`]).
pub(super) fn kept_boxes(ground: &Ground<'_>) -> BTreeMap<usize, Rect> {
    let page = ground.page;
    let mut of: BTreeMap<PartId, Vec<(usize, Rect)>> = BTreeMap::new();
    for (i, l) in page.labels.iter().enumerate() {
        if let (Some(kept), Owner::Part(p)) = (l.kept, l.owner)
            && let Some(part) = ground.parts.get(&p)
        {
            of.entry(p).or_default().push((i, kept.moved(part.at)));
        }
    }
    let mut out = BTreeMap::new();
    for (p, mut lines) in of {
        lines.sort_by_key(|(i, _)| page.labels[*i].id);
        let body = ground.parts[&p].bounds();
        let boxes: Vec<(LabelKind, Rect)> = lines.iter().map(|(i, r)| (page.labels[*i].kind, *r)).collect();
        for block in blocks(&boxes) {
            let fitted = refit(
                body,
                &(block.iter())
                    .map(|&k| {
                        let l = &page.labels[lines[k].0];
                        (lines[k].1, l.size, l.align)
                    })
                    .collect::<Vec<_>>(),
            );
            out.extend(block.iter().zip(fitted).map(|(&k, r)| (lines[k].0, r)));
        }
    }
    out
}

/// The blocks of one part's texts as they stand (§5.5): the lines in their order down the page, each at most a quarter
/// step under the one before it; a pin's number alone; a sensor mark's texts always one. Lines an older version kept on
/// each other join too: [`refit`] opens them.
pub(super) fn blocks(lines: &[(LabelKind, Rect)]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|&i| (lines[i].1.y0, lines[i].1.x0, i));
    let mut out: Vec<Vec<usize>> = Vec::new();
    for i in order {
        let (kind, r) = lines[i];
        let home = out.iter_mut().find(|block| {
            let (above, a) = block.last().map_or((kind, r), |&k| lines[k]);
            if kind == LabelKind::SensorMark || above == LabelKind::SensorMark {
                return kind == above;
            }
            kind.blocks() && above.blocks() && a.x0 < r.x1 && r.x0 < a.x1 && r.y0 <= a.y1 + LINE_GAP
        });
        match home {
            Some(block) => block.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

/// The lines of a block beside `body`, top to bottom, each with the box it stands in, its size now and its alignment,
/// fitted to their sizes now (§5.5 rule 3): the block keeps the edge that faces the body (left of its middle its right
/// edge, right of it its left edge, else each line its alignment) and its top, over the body its bottom; the gaps
/// between its lines stay, and a line on the one before it opens to where that ends, away from the body.
pub(super) fn refit(body: Rect, lines: &[(Rect, (Tick, Tick), TextAlign)]) -> Vec<Rect> {
    let Some(was) = lines.iter().map(|l| l.0).reduce(Rect::union) else {
        return Vec::new();
    };
    let taller: Tick = lines.iter().map(|(r, size, _)| size.1 - r.h()).sum();
    let over = was.y1 <= body.y0;
    let mut dy = if over { -taller } else { 0 };
    let mut out: Vec<Rect> = Vec::new();
    for &(r, (w, h), align) in lines {
        let x = match align {
            TextAlign::Left => r.x0,
            TextAlign::Middle => r.x0 + (r.w() - w) / 2,
            TextAlign::Right => r.x1 - w,
        };
        out.push(Rect::sized(Pt::new(x, r.y0 + dy), (w, h)));
        dy += h - r.h();
    }
    for k in 1..out.len() {
        // From the line that stays: the last one over the body, else the first.
        let (stays, gives) = if over {
            (out.len() - k, out.len() - k - 1)
        } else {
            (k - 1, k)
        };
        let (a, b) = (out[stays], out[gives]);
        if a.x0 < b.x1 && b.x0 < a.x1 {
            let by = if over {
                (a.y0 - b.y1).min(0)
            } else {
                (a.y1 - b.y0).max(0)
            };
            out[gives] = b.moved(Pt::new(0, by));
        }
    }
    let now = out.iter().copied().reduce(Rect::union).unwrap_or(was);
    let middle = body.centre().x;
    let dx = if was.x1 <= middle {
        was.x1 - now.x1
    } else if was.x0 >= middle {
        was.x0 - now.x0
    } else {
        0
    };
    for r in &mut out {
        *r = r.moved(Pt::new(dx, 0));
    }
    out
}

/// **The stacked-marks rule.** The name of a mark (a part of one pin that leaves sideways) whose texts, where their
/// author put them, reach another mark or its texts, or leave the drawing area, has "in line with the wire beyond the
/// arrow" as its first place: marks stacked two steps apart read as a list, each name beside its arrow. A mark that
/// stands alone, and a name its author set in line already, keep the author's place. `first_places` gives the placer these first places, so that
/// it sets a stack by the texts as they will stand.
/// A name set in line already is one the wire's line runs through.
pub(super) fn stacked_marks(ground: &Ground<'_>, units: &mut [Unit]) {
    // Each mark with a name: its part, the texts' first places and its body.
    let mut marks: BTreeMap<PartId, (Vec<Rect>, Rect)> = BTreeMap::new();
    for u in units.iter() {
        let Owner::Part(p) = u.owner else { continue };
        let Some(part) = ground.parts.get(&p) else {
            continue;
        };
        let level = matches!(
            part.pins.as_slice(),
            [pin] if matches!(pin.side, Some(Side::Left | Side::Right))
        );
        if level
            && matches!(u.kind, LabelKind::MarkName | LabelKind::MarkXref)
            && let Some(first) = u.given.first()
        {
            marks
                .entry(p)
                .or_insert_with(|| (Vec::new(), part.bounds()))
                .0
                .push(*first);
        }
    }
    let crowded = |p: PartId| {
        let Some((mine, _)) = marks.get(&p) else {
            return false;
        };
        mine.iter().any(|r| {
            let g = r.grown(LABEL_CLEAR);
            !ground.inside(*r)
                || marks.iter().any(|(o, (texts, body))| {
                    *o != p && (body.overlaps(g) || texts.iter().any(|t| t.overlaps(g)))
                })
        })
    };
    for u in units.iter_mut() {
        let Owner::Part(p) = u.owner else { continue };
        if u.kind != LabelKind::MarkName || u.given.is_empty() || !crowded(p) {
            continue;
        }
        let Some(part) = ground.parts.get(&p) else {
            continue;
        };
        let b = part.bounds();
        let Some((q, side)) = part.pins.first().map(|pin| (part.at.plus(pin.at), pin.side)) else {
            continue;
        };
        if u.given.first().is_some_and(|r| r.y0 < q.y && q.y < r.y1) {
            continue;
        }
        let in_line = match side {
            Some(Side::Right | Side::Left) => mark_name_beyond(b, (q, side), u.size),
            _ => None,
        };
        let Some(in_line) = in_line else {
            continue;
        };
        u.given.retain(|r| *r != in_line);
        u.given.insert(0, in_line);
    }
}

/// **The two-rows rule.** A tag (of a symbol, a drawn box or a terminal) or a contact list whose first place reaches
/// within [`LABEL_CLEAR`] of the first place of a label of its kind level with it, on another part, has "one line
/// lower" (its height and [`LABEL_CLEAR`] down) as its second place: the first of a row keeps its place, the second
/// steps down, the third finds its place free again: two rows.
pub(super) fn stagger(units: &mut [Unit]) {
    let firsts: Vec<Option<(LabelKind, Owner, Rect)>> = units
        .iter()
        .map(|u| {
            u.given
                .first()
                .filter(|_| u.kind.two_rows())
                .map(|r| (u.kind, u.owner, *r))
        })
        .collect();
    for (i, unit) in units.iter_mut().enumerate() {
        let Some((kind, owner, r)) = firsts[i] else {
            continue;
        };
        let reach = r.grown(LABEL_CLEAR);
        unit.stagger = firsts.iter().enumerate().any(|(j, o)| {
            j != i
                && o.is_some_and(|(k, w, s)| {
                    k == kind && w != owner && s.y0 == r.y0 && s.h() == r.h() && s.overlaps(reach)
                })
        });
    }
}
