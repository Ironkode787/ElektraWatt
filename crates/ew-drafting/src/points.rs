// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The points of a move, chosen on the drawn page (docs/design/06a-texts-window.md §6.1): [`choose_places`].

use crate::measure::measure;
use crate::model::{DraftPage, PartId, Pt, WireId};

/// How many rounds over the points of a page look for better places.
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

/// The place each of `points` takes on `page`, by its number among its places (rule 5): where the page has more faults
/// than `goal` ([`Quality::faults_with_texts`](crate::Quality::faults_with_texts)), point by point, the others
/// standing, the place that leaves the fewest, where that is fewer than the page has; of equals the first. It ends when
/// the page has no more than `goal`, when a round betters nothing, after [`ROUNDS`] rounds, or after [`READINGS`] places
/// read. The page is never worse than with every point at its first place.
pub fn choose_places(page: &DraftPage, goal: usize, points: &[MovedPoint]) -> Vec<usize> {
    let mut chosen = vec![0; points.len()];
    let faults = |page: &DraftPage| measure(page).faults_with_texts();
    let mut has = faults(page);
    let mut page = page.clone();
    let mut read = 0;
    for _ in 0..ROUNDS {
        let before = has;
        for (point, chosen) in points.iter().zip(&mut chosen) {
            let mut better = None;
            for to in (0..point.places.len()).filter(|to| to != chosen) {
                if has <= goal || read == READINGS {
                    break;
                }
                read += 1;
                let tried = point.set(&page, *chosen, to);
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
