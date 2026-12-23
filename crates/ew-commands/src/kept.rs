// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The step that keeps a page's texts where they stood (doc 06a §5.5 rule 8): after a command and its normalisers the
//! engine asks its [`HoldTexts`] hook which places the edit makes the program keep, and writes them into the same
//! transaction. An engine without a hook (`ew`, a script, an import) keeps none and obeys those it finds.
//!
//! Beside it [`DrawnPages`], the hook that reads the pages of a move to another page as they print (doc 06a §6.1).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::Text;
use ew_model::{AnyRow, Model, Op};
use ew_schema::{Bounds, Connection, Extra, KeptText, Kind, Page, PageItem, PageItemKind, Representation};
use ew_units::{Angle2, Pt2};

/// Says which text places an edit makes the program keep: it draws the pages the edit changed as they printed before
/// and as they would print after it (the hook of `ew-api`), which this crate cannot.
pub trait HoldTexts {
    /// The kept places `ops` changes from `base` to `candidate`, the model they make, normalised and valid. The texts of
    /// `anew` are placed anew (doc 06a §5.5 rule 4).
    fn hold(
        &self,
        base: &Model,
        candidate: &Model,
        ops: &[Op],
        anew: &BTreeSet<Id<Representation>>,
    ) -> HeldTexts;
}

/// What a [`HoldTexts`] hook answers.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct HeldTexts {
    /// Each kept place that changes: the representation, the slot, and its box or none where the text is free again.
    pub kept: Vec<(Id<Representation>, u16, Option<Bounds>)>,
    /// What the person is told of the texts that stepped aside.
    pub notice: Option<Text>,
}

/// Reads the pages of a move to another page as they print (doc 06a §6.1), which this crate cannot. An engine without
/// it leaves each interruption point and each cable's mark where the planner set it, and counts nothing.
pub trait DrawnPages {
    /// The place each of `made` takes, by its number among its places (rule 5), on the pages of `now`, the model `ops`
    /// make of `base` before the normalisers. The texts of `anew` are placed anew.
    fn choose(
        &self,
        base: &Model,
        now: &Model,
        ops: &[Op],
        anew: &BTreeSet<Id<Representation>>,
        made: &[Made],
    ) -> Vec<usize>;

    /// Those of `pages`, in page order, that `candidate` draws worse than `base` did.
    fn worse(&self, base: &Model, candidate: &Model, ops: &[Op], pages: &BTreeSet<Id<Page>>) -> Vec<Worse>;
}

/// What a move made with places to choose from ([`DrawnPages::choose`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Made {
    /// An interruption point of a wire it cut.
    Point(PointPlaces),
    /// A mark of a cable whose cores it moved or cut.
    Mark(MarkPlaces),
}

impl Made {
    /// The page it stands on.
    pub fn page(&self) -> Id<Page> {
        match self {
            Made::Point(p) => p.page,
            Made::Mark(m) => m.page,
        }
    }

    /// How many places it may take.
    pub fn places(&self) -> usize {
        match self {
            Made::Point(p) => p.places.len(),
            Made::Mark(m) => m.places.len(),
        }
    }
}

/// A place of a cable's mark: its point, its angle and the connections it crosses in the line's order.
pub type MarkPlace = (Pt2, Angle2, Vec<Id<Connection>>);

/// A mark of a cable, with the places it may take.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MarkPlaces {
    /// The page it stands on.
    pub page: Id<Page>,
    /// The mark.
    pub mark: Id<PageItem>,
    /// Its places, the best first. It stands at the first one.
    pub places: Vec<MarkPlace>,
}

/// An interruption point a move made, with the places it may take ([`DrawnPages::choose`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PointPlaces {
    /// The page it stands on.
    pub page: Id<Page>,
    /// Its symbol.
    pub rep: Id<Representation>,
    /// The wire that ends at it.
    pub wire: Id<Connection>,
    /// Its places, the best first: its connection point and the wire's route. It stands at the first one.
    pub places: Vec<(Pt2, Vec<Pt2>)>,
}

/// A page a move left worse than it was ([`DrawnPages::worse`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Worse {
    /// The page.
    pub page: Id<Page>,
    /// How many more faults it has than before.
    pub faults: usize,
    /// How many of its wires no longer cross a mark that names them, or came there without one.
    pub unmarked: usize,
}

/// Writes the places `kept` into the batch `ops`, which makes the model `candidate`; whether that changed it.
pub(crate) fn store(
    candidate: &Model,
    ops: &mut Vec<Op>,
    kept: Vec<(Id<Representation>, u16, Option<Bounds>)>,
) -> bool {
    let mut of: BTreeMap<Id<Representation>, Vec<(u16, Option<Bounds>)>> = BTreeMap::new();
    for (rep, slot, rect) in kept {
        of.entry(rep).or_default().push((slot, rect));
    }
    let mut changed = false;
    for (id, places) in of {
        let Some(now) = candidate.table::<Representation>().get(&id) else {
            continue;
        };
        let mut rep = (**now).clone();
        for (slot, rect) in places {
            match rect {
                Some(rect) => {
                    rep.kept_texts.insert(KeptText {
                        slot,
                        rect,
                        extra: Extra::new(),
                    });
                }
                None => _ = rep.kept_texts.remove(&slot),
            }
        }
        if rep == **now {
            continue;
        }
        changed = true;
        let key = (Kind::Representation, id.cast());
        let after = Some(AnyRow::Representation(Arc::new(rep)));
        match ops.iter_mut().find(|op| op.key() == key) {
            Some(Op::Put { after: old, .. }) => *old = after,
            None => ops.push(Op::Put {
                key,
                before: candidate.row(&key),
                after,
            }),
        }
    }
    ops.sort_by_key(Op::key);
    changed
}

/// `now` with each mark of `made` at its first place that lies the other way than where it stands; `None` where no mark
/// has one.
pub fn with_marks_turned(now: &Model, made: &[Made]) -> Option<Model> {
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
            key: (Kind::PageItem, m.mark.cast()),
            before: Some(AnyRow::PageItem(Arc::clone(row))),
            after: Some(AnyRow::PageItem(Arc::new(item))),
        })
    });
    let ops: Vec<Op> = turned.collect();
    (!ops.is_empty()).then(|| now.apply_unchecked(&ops, now.rev().next()).ok())?
}
