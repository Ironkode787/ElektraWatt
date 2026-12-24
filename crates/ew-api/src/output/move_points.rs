// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points and the cable marks of a move to another page, chosen on the pages as they will print
//! (docs/design/06a-by-hand.md §6.1): the engine's hook ([`DrawnPages`]) that draws each page of the move as the
//! canvas, the PDF and the checks read it and judges it by the one measure ([`ew_drafting::choose_places`]). Every
//! session gives it; one that holds its texts draws a page as it will hold them.

use std::collections::{BTreeMap, BTreeSet};

use ew_commands::{DrawnPages, Made, MarkPlaces, PointPlaces, Worse, with_marks_turned};
use ew_derive::{PageOrder, PageRef};
use ew_drafting::{Mark, MarkAt, MarkId, Moved, MovedPoint, PartId, Stood, WireId};
use ew_ids::Id;
use ew_model::{Model, Op};
use ew_schema::{Page, Representation};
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
        (after.get::<PageOrder>(()).entries.iter())
            .filter_map(|e| match e.page {
                PageRef::Drawn(page) if pages.contains(&page) => Some(page),
                _ => None,
            })
            .filter_map(|page| {
                let faults = page_faults(&after, page).saturating_sub(page_faults(&before, page));
                (faults > 0).then_some(Worse { page, faults })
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
