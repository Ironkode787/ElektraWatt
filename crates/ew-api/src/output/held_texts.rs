// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts an edit in the window leaves where they stood (docs/design/06a-texts-window.md §5.5): the engine's hook
//! ([`HoldTexts`]) that compares each page the edit changed as it printed before and as it would print after
//! ([`ew_drafting::hold`]) and says which places the program keeps for that. The pages are the labels layer's, as the
//! canvas, the PDF and the checks read them. It says as well which pins the edit set on one point ([`met`]).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use ew_commands::{HeldTexts, HoldTexts};
use ew_derive::{MemoStore, PageOrder, PageRef, Q, ReportPagesProvider};
use ew_drafting::{DraftPage, LiesOn, PartId, PinId, Stood};
use ew_ids::Id;
use ew_model::{AnyRow, Model, Op};
use ew_schema::{Device, Endpoint, Function, Page, Representation};

use super::route_measures::{drawn_draft, pins_words, symbol_words};
use super::view::PageSlotsOf;
use crate::Text;
use crate::routing::Ticks;

/// The hook of a session that holds its pages' texts ([`crate::SessionOptions::hold_texts`]).
#[derive(Clone)]
pub(crate) struct WindowTexts {
    /// The session's memo store, which knows the pages as they print; `None` for a session without one.
    pub(crate) memo: Option<Rc<MemoStore>>,
    pub(crate) reports: Arc<dyn ReportPagesProvider>,
}

impl WindowTexts {
    /// The project before the edit and after it.
    pub(super) fn both(&self, base: &Model, candidate: &Model, ops: &[Op]) -> (Q, Q) {
        if let Some(memo) = self.memo.as_ref().filter(|m| m.rev() == base.rev()) {
            let fork = memo.fork();
            fork.advance(candidate, &ops.iter().map(Op::key).collect::<Vec<_>>());
            return (memo.query(), fork.query());
        }
        let cold = |m: &Model| Q::new(m).with_report_pages(Arc::clone(&self.reports));
        (cold(base), cold(candidate))
    }
}

impl HoldTexts for WindowTexts {
    fn hold(
        &self,
        base: &Model,
        candidate: &Model,
        ops: &[Op],
        anew: &BTreeSet<Id<Representation>>,
    ) -> HeldTexts {
        let (before, after) = self.both(base, candidate, ops);
        let changed = ew_commands::affected_pages(base, candidate, ops);
        let mut out = HeldTexts::default();
        let mut stepped: Vec<(Id<Page>, Id<Representation>)> = Vec::new();
        for page in after.pages().ids() {
            let (Some(was), Some(now)) = (before.pages().get(page), after.pages().get(page)) else {
                continue;
            };
            // Another grid places every text of the page anew. A page no record of which changed can still print
            // another tag or cross-reference, or its texts in another size.
            let prints_alike = || {
                ew_derive::text_styles(&before) == ew_derive::text_styles(&after)
                    && before.get::<PageSlotsOf>(page) == after.get::<PageSlotsOf>(page)
            };
            if was.grid != now.grid || (changed.binary_search(&page).is_err() && prints_alike()) {
                continue;
            }
            let (Some(was), Some(drawn)) = (drawn_draft(&before, page), drawn_draft(&after, page)) else {
                continue;
            };
            if was == drawn {
                continue;
            }
            let stood_so = met(&was);
            let pins: Vec<[PinId; 2]> = (met(&drawn).into_iter())
                .filter(|(parts, _)| !stood_so.contains_key(parts))
                .map(|(_, pins)| pins)
                .collect();
            if !pins.is_empty() {
                out.notices.extend(pins_words(&after, page, &pins));
            }
            let stood = Stood::on(&was).anew(anew.iter().map(|r| PartId(r.as_uuid())));
            let held = ew_drafting::hold(&drawn, &stood);
            let ticks = Ticks::of(now.grid);
            for (label, rect) in held.kept {
                let rep: Id<Representation> = Id::from_uuid(label.owner);
                let pos = after.reps().get(rep).map(|r| r.pos);
                let (Some(pos), Ok(slot)) = (pos, u16::try_from(label.n)) else {
                    continue;
                };
                (out.kept).push((rep, slot, rect.and_then(|r| ticks.keep(r, pos)).map(Into::into)));
            }
            stepped.extend(held.stepped.iter().map(|p| (page, Id::from_uuid(p.0))));
        }
        if !stepped.is_empty() {
            let own = own_symbols(&before, &after, ops);
            stepped.retain(|(_, rep)| !own.contains(rep));
            out.notices.extend(said(&after, stepped));
        }
        out
    }
}

/// Each two parts of `page` with a pin of each on one point, and the two pins ([`LiesOn::Pin`]).
fn met(page: &DraftPage) -> BTreeMap<(PartId, PartId), [PinId; 2]> {
    (ew_drafting::parts_on_parts(page).into_iter())
        .filter_map(|(p, on)| match on {
            LiesOn::Pin(o, pins) => Some(((p, o), pins)),
            LiesOn::Outside | LiesOn::Body(_) => None,
        })
        .collect()
}

/// Whether `notice` is one a front end says after any edit, whatever else it says of that edit: that texts of a symbol
/// the edit did not touch stepped aside (§5.5 rule 9), that it set two pins on one point ([`pins_on_one_point`]), or
/// that a cable took the cores of its part ([`takes_cores`]).
pub fn said_after_any_edit(notice: &Text) -> bool {
    notice.key().starts_with("texts-stepped-aside")
        || pins_on_one_point(notice)
        || takes_cores(notice)
        || notice.key() == "notice-titleblock-notice-cut"
}

/// Whether `notice` says that a cable took the cores of its part (doc 08 §7.1), a notice for each cable.
pub fn takes_cores(notice: &Text) -> bool {
    notice.key() == "notice-part-cores"
}

/// Whether `notice` says that the edit set two pins on one point (docs/design/06a-measure-model.md §1.2, F7), a notice
/// for each two symbols.
pub fn pins_on_one_point(notice: &Text) -> bool {
    notice.key().starts_with("pins-on-one-point")
}

/// The symbols the edit itself is about: those it changes, those of the functions and the devices it changes, and those
/// at the ends of its wires.
fn own_symbols(before: &Q, after: &Q, ops: &[Op]) -> BTreeSet<Id<Representation>> {
    let mut own = BTreeSet::new();
    for q in [before, after] {
        let mut function = |f: Id<Function>| own.extend(q.idx().reps_of_function(f));
        let device = |d: Id<Device>| q.idx().functions_of_device(d).collect::<Vec<_>>();
        for row in ops.iter().flat_map(|op| [op.before(), op.after()]).flatten() {
            match row {
                AnyRow::Function(f) => function(f.id),
                AnyRow::Device(d) => device(d.id).into_iter().for_each(&mut function),
                AnyRow::Connection(c) => {
                    for end in [&c.a, &c.b] {
                        if let Endpoint::Cp(f, _) = end {
                            function(*f);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    own.extend(
        ops.iter()
            .filter(|op| op.key().0 == ew_schema::Kind::Representation)
            .map(|op| op.key().1.cast()),
    );
    own
}

/// What the person is told of the symbols `stepped`, whose texts stepped aside (§5.5 rule 9): the first of them by its
/// page and its place on it, and how many more.
fn said(q: &Q, mut stepped: Vec<(Id<Page>, Id<Representation>)>) -> Option<Text> {
    let order = q.get::<PageOrder>(());
    stepped.sort_by_key(|(page, rep)| {
        let at = q.reps().get(*rep).map(|r| (r.pos.y, r.pos.x));
        let place = (order.entries.iter()).position(|e| e.page == PageRef::Drawn(*page));
        (place, at, *rep)
    });
    let (page, rep) = *stepped.first()?;
    let symbol = symbol_words(q, page, rep)?;
    Some(match stepped.len() - 1 {
        0 => text!("texts-stepped-aside", symbol),
        1 => text!("texts-stepped-aside-one-more", symbol),
        more => text!("texts-stepped-aside-more", symbol, more.to_string()),
    })
}
