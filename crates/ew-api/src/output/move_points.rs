// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points and the cable marks of a move to another page, chosen on the pages as they will print
//! (docs/design/06a-texts-window.md §6.1): the engine's hook ([`DrawnPages`]) that draws each page of the move as the
//! canvas, the PDF and the checks read it and judges it by the one measure ([`ew_drafting::choose_places`]). Every
//! session gives it; one that holds its texts draws a page as it will hold them.

use std::collections::{BTreeMap, BTreeSet};

use ew_commands::{DrawnPages, Made, MarkPlaces, PointPlaces, Worse};
use ew_derive::{PageOrder, PageRef, Q};
use ew_drafting::{DraftPage, Mark, MarkAt, MarkId, Moved, MovedPoint, PartId, Stood, WireId};
use ew_ids::Id;
use ew_model::{AnyRow, Model, Op};
use ew_schema::{Connection, ConnectionKind, Page, PageItem, PageItemKind, Representation};
use ew_units::Angle2;

use super::WindowTexts;
use super::route_measures::{drawn_draft, page_faults};
use crate::routing::Ticks;

/// The hook of a session.
pub(crate) struct MovedPages {
    /// Reads the project before a move and after it.
    pub(crate) pages: WindowTexts,
    /// Whether the session holds its pages' texts ([`crate::SessionOptions::hold_texts`]).
    pub(crate) holds: bool,
}

impl DrawnPages for MovedPages {
    fn choose(
        &self,
        base: &Model,
        now: &Model,
        ops: &[Op],
        anew: &BTreeSet<Id<Representation>>,
        made: &[Made],
    ) -> Vec<usize> {
        let (before, after) = self.pages.both(base, now, ops);
        let mut chosen = vec![0; made.len()];
        let pages: BTreeSet<Id<Page>> = made.iter().map(Made::page).collect();
        // The marks as they are drawn the other way: across their wires' other stretches.
        let mut turned: BTreeMap<Id<Page>, Vec<Mark>> = BTreeMap::new();
        if let Some(model) = with_marks_turned(now, made) {
            let (_, other) = self.pages.both(base, &model, ops);
            for page in &pages {
                turned.extend(drawn_draft(&other, *page).map(|p| (*page, p.marks.clone())));
            }
        }
        for page in pages {
            let (Some(drawn), Some(row)) = (drawn_draft(&after, page), after.pages().get(page)) else {
                continue;
            };
            // A page the move makes had no fault and no text that stood.
            let was = before.pages().get(page).and_then(|_| drawn_draft(&before, page));
            let mut drawn = (*drawn).clone();
            if let Some(was) = was.as_ref().filter(|_| self.holds) {
                drawn.stood = Some(Stood::on(was).anew(anew.iter().map(|r| PartId(r.as_uuid()))));
            }
            let goal = was.map_or(0, |was| ew_drafting::move_faults(&was));
            let ticks = Ticks::of(row.grid);
            let marks = |m: &MarkPlaces| {
                let of = |marks: &[Mark]| marks.iter().find(|x| x.id == MarkId(m.mark.as_uuid())).cloned();
                let ways = [Some(&drawn.marks), turned.get(&page)].map(|p| p.and_then(|p| of(p)));
                marked(ticks, m, ways)
            };
            let (at, here): (Vec<usize>, Vec<Moved>) = (made.iter().enumerate())
                .filter(|(_, m)| m.page() == page)
                .map(|(i, m)| match m {
                    Made::Point(p) => (i, Moved::Point(moved_point(ticks, p))),
                    Made::Mark(m) => (i, Moved::Mark(marks(m))),
                })
                .unzip();
            for (i, k) in at
                .into_iter()
                .zip(ew_drafting::choose_places(&drawn, goal, &here))
            {
                chosen[i] = k;
            }
        }
        chosen
    }

    fn worse(&self, base: &Model, candidate: &Model, ops: &[Op], pages: &BTreeSet<Id<Page>>) -> Vec<Worse> {
        let (before, after) = self.pages.both(base, candidate, ops);
        let was = |page: Id<Page>| before.pages().get(page).and_then(|_| drawn_draft(&before, page));
        let named: BTreeSet<WireId> = (pages.iter())
            .filter_map(|p| was(*p))
            .flat_map(|p| crossed(&p).into_iter().map(|(_, w)| w).collect::<Vec<_>>())
            .collect();
        (after.get::<PageOrder>(()).entries.iter())
            .filter_map(|e| match e.page {
                PageRef::Drawn(page) if pages.contains(&page) => Some(page),
                _ => None,
            })
            .filter_map(|page| {
                let now = drawn_draft(&after, page)?;
                let worse = Worse {
                    page,
                    faults: page_faults(&after, page).saturating_sub(page_faults(&before, page)),
                    unmarked: unmarked(&before, &after, &named, &was(page).unwrap_or_default(), &now),
                };
                (worse.faults > 0 || worse.unmarked > 0).then_some(worse)
            })
            .collect()
    }
}

/// `point` in the layout's ticks.
fn moved_point(ticks: Ticks, point: &PointPlaces) -> MovedPoint {
    let place = |(at, route): &(ew_units::Pt2, Vec<ew_units::Pt2>)| {
        (
            ticks.point(*at).0,
            route.iter().map(|p| ticks.point(*p).0).collect(),
        )
    };
    MovedPoint {
        part: PartId(point.rep.as_uuid()),
        wire: WireId(point.wire.as_uuid()),
        places: point.places.iter().map(place).collect(),
    }
}

/// The mark `m` as it is drawn at each of its places, from `ways`, its drawing at its first place and across the other
/// stretches of its wires. A place whose drawing is not known stands as the first.
fn marked(ticks: Ticks, m: &MarkPlaces, ways: [Option<Mark>; 2]) -> Vec<Mark> {
    let [Some(first), other] = ways else {
        return Vec::new();
    };
    (m.places.iter())
        .map(|(at, angle, _)| {
            let level = *angle != Angle2(90_000);
            let way = (other.as_ref()).filter(|o| o.horizontal == level && first.horizontal != level);
            let mut mark = way.unwrap_or(&first).clone();
            if let Some(follow) = mark.follow.as_mut().filter(|_| mark.horizontal == level) {
                follow.at = MarkAt::Point(ticks.point(*at).0);
            }
            mark
        })
        .collect()
}

/// `now` with each mark of `made` at its first place that lies the other way than where it stands; `None` where no mark
/// has one.
fn with_marks_turned(now: &Model, made: &[Made]) -> Option<Model> {
    let turned = made.iter().filter_map(|m| {
        let Made::Mark(m) = m else { return None };
        let (_, stands, _) = m.places.first()?;
        let (at, angle, _) = m.places.iter().find(|p| p.1 != *stands)?;
        let row = now.table::<PageItem>().get(&m.mark)?;
        let mut item = (**row).clone();
        if let PageItemKind::WireMarker(marker) = &mut item.kind {
            (marker.at, marker.angle) = (*at, *angle);
        }
        Some(Op::Put {
            key: (ew_schema::Kind::PageItem, m.mark.cast()),
            before: Some(AnyRow::PageItem(std::sync::Arc::clone(row))),
            after: Some(AnyRow::PageItem(std::sync::Arc::new(item))),
        })
    });
    let ops: Vec<Op> = turned.collect();
    (!ops.is_empty()).then(|| now.apply_unchecked(&ops, now.rev().next()).ok())?
}

/// Each mark of `page` with each wire that crosses it.
fn crossed(page: &DraftPage) -> BTreeSet<(MarkId, WireId)> {
    (page.marks.iter())
        .filter_map(|m| Some((m.id, ew_drafting::marks::anchors(page, m)?)))
        .flat_map(|(m, a)| a.crossings.into_keys().map(move |w| (m, w)))
        .collect()
}

/// How many wires of the page `now` no longer cross a mark that names them: those that a mark still lists and that
/// crossed it on the page before (`was`), and the cores no mark names, where one did before the move (`named`) or the
/// move made them.
fn unmarked(before: &Q, after: &Q, named: &BTreeSet<WireId>, was: &DraftPage, now: &DraftPage) -> usize {
    let (then, still) = (crossed(was), crossed(now));
    let left = (now.marks.iter())
        .flat_map(|m| m.wires.iter().map(|w| (m.id, *w)))
        .filter(|x| then.contains(x) && !still.contains(x))
        .map(|(_, w)| w);
    let names: BTreeSet<WireId> = still.iter().map(|(_, w)| *w).collect();
    let bare = (now.wires.iter().map(|w| w.id)).filter(|w| {
        let id = Id::<Connection>::from_uuid(w.0);
        let core = (after.connections().get(id)).is_some_and(|c| match &c.kind {
            ConnectionKind::Core(_) => true,
            ConnectionKind::Bus(line) => line.cable.is_some(),
            _ => false,
        });
        core && !names.contains(w) && (named.contains(w) || before.connections().get(id).is_none())
    });
    left.chain(bare).collect::<BTreeSet<WireId>>().len()
}
