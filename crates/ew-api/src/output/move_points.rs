// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points of a move to another page, chosen on the pages as they will print
//! (docs/design/06a-texts-window.md §6.1): the engine's hook ([`DrawnPages`]) that draws each page of the move as the
//! canvas, the PDF and the checks read it and judges it by the one measure ([`ew_drafting::choose_places`]). Every
//! session gives it; one that holds its texts draws a page as it will hold them.

use std::collections::BTreeSet;

use ew_commands::{DrawnPages, PointPlaces, Worse};
use ew_derive::{PageOrder, PageRef};
use ew_drafting::{DraftPage, MovedPoint, PartId, Stood, WireId, measure};
use ew_ids::Id;
use ew_model::{Model, Op};
use ew_schema::{Page, Representation};

use super::WindowTexts;
use super::route_measures::drawn_draft;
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
        points: &[PointPlaces],
    ) -> Vec<usize> {
        let (before, after) = self.pages.both(base, now, ops);
        let mut chosen = vec![0; points.len()];
        let pages: BTreeSet<Id<Page>> = points.iter().map(|p| p.page).collect();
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
            let goal = was.map_or(0, |was| measure(&was).faults_with_texts());
            let ticks = Ticks::of(row.grid);
            let (at, here): (Vec<usize>, Vec<MovedPoint>) = (points.iter().enumerate())
                .filter(|(_, p)| p.page == page)
                .map(|(i, p)| (i, moved_point(ticks, p)))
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
                let now = drawn_draft(&after, page)?;
                let was = (before.pages().get(page))
                    .and_then(|_| drawn_draft(&before, page))
                    .unwrap_or_default();
                // Those the page's rules find: no rule names a text outside the drawing area.
                let faults = |page: &DraftPage| {
                    let m = measure(page);
                    m.faults_with_texts() - m.findings.texts_outside.len()
                };
                let worse = Worse {
                    page,
                    faults: faults(&now).saturating_sub(faults(&was)),
                    unmarked: unmarked(&was, &now),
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

/// How many wires of the page `now` no longer cross a mark that they crossed on it before (`was`).
fn unmarked(was: &DraftPage, now: &DraftPage) -> usize {
    let crossed = |page: &DraftPage| -> BTreeSet<(ew_drafting::MarkId, WireId)> {
        (page.marks.iter())
            .filter_map(|m| Some((m.id, ew_drafting::marks::anchors(page, m)?)))
            .flat_map(|(m, a)| a.crossings.into_keys().map(move |w| (m, w)))
            .collect()
    };
    let (still, before) = (crossed(now), crossed(was));
    // A mark that went and a wire that went with the move name nothing here any more.
    let here = |(m, w): &(ew_drafting::MarkId, WireId)| {
        now.marks.iter().any(|x| x.id == *m) && now.wires.iter().any(|x| x.id == *w)
    };
    (before.difference(&still).filter(|x| here(x))).count()
}
