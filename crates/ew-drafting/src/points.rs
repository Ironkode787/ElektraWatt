// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The points and the cable marks of a move, chosen on the drawn page (docs/design/06a-texts-window.md §6.1):
//! [`choose_places`].

use std::collections::BTreeSet;

use crate::measure::measure;
use crate::model::{DraftPage, Mark, PartId, Pt, WireId};

/// How many rounds over the points and the marks of a page look for better places.
const ROUNDS: usize = 2;
/// How many places of one page are read at most.
const READINGS: usize = 300;

/// An interruption point a move made, with the places it may take.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MovedPoint {
    /// Its arrow.
    pub part: PartId,
    /// The wire that ends at it.
    pub wire: WireId,
    /// Its places, the best first: the arrow's connection point and the wire's route to it. It stands at the first one.
    pub places: Vec<(Pt, Vec<Pt>)>,
}

/// What a move made, with the places it may take, the best first. It stands at the first one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Moved {
    /// An interruption point.
    Point(MovedPoint),
    /// A cable's mark, as it is drawn at each of its places.
    Mark(Vec<Mark>),
}

impl Moved {
    fn places(&self) -> usize {
        match self {
            Moved::Point(p) => p.places.len(),
            Moved::Mark(places) => places.len(),
        }
    }

    /// `page`, on which it stands at place `from`, with it at place `to`.
    fn set(&self, page: &DraftPage, from: usize, to: usize) -> DraftPage {
        match self {
            Moved::Point(p) => p.set(page, from, to),
            Moved::Mark(places) => {
                let mut page = page.clone();
                for m in page.marks.iter_mut().filter(|m| m.id == places[to].id) {
                    m.clone_from(&places[to]);
                }
                page
            }
        }
    }
}

/// How many wires no longer cross a mark that lists them.
fn unmarked(page: &DraftPage) -> usize {
    (page.marks.iter())
        .filter_map(|m| Some(m.wires.len() - crate::marks::anchors(page, m)?.crossings.len()))
        .sum()
}

impl MovedPoint {
    /// `page`, on which the point stands at place `from`, with the point at place `to`: its arrow with the texts fixed
    /// to it, and its wire.
    fn set(&self, page: &DraftPage, from: usize, to: usize) -> DraftPage {
        let mut page = page.clone();
        let (at, route) = &self.places[to];
        let by = at.minus(self.places[from].0);
        for p in page.parts.iter_mut().filter(|p| p.id == self.part) {
            p.at = p.at.plus(by);
        }
        for t in page.fixed_texts.iter_mut().filter(|t| t.owner == self.part.0) {
            t.rect = t.rect.moved(by);
        }
        for w in page.wires.iter_mut().filter(|w| w.id == self.wire) {
            w.route.clone_from(route);
        }
        page
    }
}

/// The faults of `page` a move's points and marks are chosen by: those of the measure
/// ([`Quality::faults_with_texts`](crate::Quality::faults_with_texts)), and each part that lies on a text a mark prints
/// at its wires (a core's name), which the measure does not count: an arrow there hides the name.
pub fn move_faults(page: &DraftPage) -> usize {
    let page = crate::marks::with_marks(page);
    let marks: BTreeSet<_> = page.marks.iter().map(|m| m.id.0).collect();
    let names = page.fixed_texts.iter().filter(|t| marks.contains(&t.owner));
    let hidden = |t: &crate::model::FixedText| {
        (page.parts.iter())
            .filter(|p| !p.frame_only && crate::geom::texts_meet(t.rect, p.bounds()))
            .count()
    };
    measure(&page).faults_with_texts() + names.map(hidden).sum::<usize>()
}

/// The place each of `made` takes on `page`, by its number among its places (rule 5): where the page has more faults
/// than `goal` ([`move_faults`]), one by one, the others standing, the place that leaves the fewest, where that is fewer than the page has; of equals the first. No place
/// takes a wire off a mark that names it. It ends when the page has no more than `goal`, when a round betters nothing,
/// after [`ROUNDS`] rounds, or after [`READINGS`] places read. The page is never worse than with all at their first
/// places.
pub fn choose_places(page: &DraftPage, goal: usize, made: &[Moved]) -> Vec<usize> {
    let mut chosen = vec![0; made.len()];
    let faults = |page: &DraftPage| (unmarked(page), move_faults(page));
    let mut has = faults(page);
    let goal = (has.0, goal);
    let mut page = page.clone();
    let mut read = 0;
    for _ in 0..ROUNDS {
        let before = has;
        for (made, chosen) in made.iter().zip(&mut chosen) {
            let mut better = None;
            for to in (0..made.places()).filter(|to| to != chosen) {
                if has <= goal || read == READINGS {
                    break;
                }
                read += 1;
                let tried = made.set(&page, *chosen, to);
                let left = faults(&tried);
                if left < has {
                    has = left;
                    better = Some((to, tried));
                }
            }
            if let Some((to, tried)) = better {
                *chosen = to;
                page = tried;
            }
        }
        if has == before {
            break;
        }
    }
    chosen
}
