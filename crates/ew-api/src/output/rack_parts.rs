// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's parts in its station view (doc 11 §3.2, *A terminal over several pages*, rule 12): the parts line
//! ([`RackPart`]) and what each entry that changes the parts draws ([`PartsChange`]): one `valve_terminal.draw_parts`,
//! laid out by the one layout rule (`ew_derive::PartFlow`), or the sentence of rule 8 that refuses it.
//!
//! Not here: the command (`ew-commands`, `terminal_parts.rs`); the new pages' numbers, which the window finds by a
//! card's rule.

use std::ops::Range;

use ew_derive::{PartFlow, Q, TerminalPart};
use ew_ids::Id;
use ew_schema::{Device, Page, PageType};

use super::Uuid;
use crate::Session;
use crate::commands::{DrawParts, PartAt};

/// One part of a valve terminal drawn over several pages, as its station view's parts line names it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RackPart {
    /// The page it stands on.
    pub page: Uuid,
    /// That page's folio.
    pub folio: String,
    /// The cells it holds, 0-based, of the view's positions (`RackView::cells`).
    pub cells: Range<usize>,
}

/// A change of the parts a valve terminal is drawn in, by an entry of its station view (rule 12).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PartsChange {
    /// Start a part here: a part begins at the cell (0-based), and the parts flow on from it (rule 6) over the pages
    /// of the parts after it, then new pages.
    Start(usize),
    /// Move to the next part: the cells, which end a part, go to the part after it.
    ToNext(Range<usize>),
    /// Move to the previous part: the cells, which begin a part, go to the part before it.
    ToBefore(Range<usize>),
    /// Move part to page: the part that holds the cell stands on the page, else (`None`) on a new page made after
    /// the page of the part before (the first part's: after its own page).
    ToPage(usize, Option<Uuid>),
    /// Join the drawing: one part, on the first part's page.
    Join,
}

/// The parts of terminal `terminal` (`ew_derive::drawn_parts`): each with its page; one for a terminal drawn as its
/// positions in one box, none for one not so drawn.
pub(crate) fn rack_parts(q: &Q, terminal: Id<Device>) -> Vec<RackPart> {
    ew_derive::drawn_parts(q, terminal)
        .into_iter()
        .map(|p| RackPart {
            page: p.page.as_uuid(),
            folio: super::properties::folio_of(q, p.page).unwrap_or_default(),
            cells: p.cells,
        })
        .collect()
}

/// The part of `parts` that holds cell `cell`.
fn holding(parts: &[TerminalPart], cell: usize) -> Option<usize> {
    parts.iter().position(|p| p.cells.contains(&cell))
}

impl Session {
    /// What `change` draws on valve terminal `terminal` (rule 12): one `valve_terminal.draw_parts`, each part's page
    /// named, a new page's left to the command and the window (its number by a card's rule, its title the page
    /// before's); else why it cannot, in rule 8's words: a part that would not fit where it stands
    /// (`ew_derive::PartFlow::unfit`). `None` where the change does not apply (a terminal drawn as its positions on no
    /// page, a cell no part holds, a cut that is no part's edge).
    pub fn parts_change(
        &self,
        terminal: Uuid,
        change: &PartsChange,
    ) -> Option<Result<DrawParts, ew_l10n::Text>> {
        let q = self.query();
        let t = Id::<Device>::from_uuid(terminal);
        let now = ew_derive::drawn_parts(&q, t);
        let flow = PartFlow::of(&q, t)?;
        let first = now.first()?;
        let like = first.page;
        let mut parts: Vec<(usize, Option<Id<Page>>)> =
            now.iter().map(|p| (p.cells.start, Some(p.page))).collect();
        match change {
            PartsChange::Start(cell) => {
                let k = holding(&now, *cell)?;
                if now[k].cells.start == *cell {
                    return None;
                }
                let places: Vec<(Id<Page>, ew_units::Pt2)> = now[k + 1..]
                    .iter()
                    .filter_map(|p| Some((p.page, q.reps().get(p.rep)?.pos)))
                    .collect();
                parts.truncate(k + 1);
                let flowed = flow.flow(&q, *cell, &places, now[k].page);
                parts.extend(
                    flowed
                        .into_iter()
                        .map(|(first, place)| (first, place.map(|(p, _)| p))),
                );
            }
            PartsChange::ToNext(cells) => {
                let k = now
                    .iter()
                    .position(|p| p.cells.end == cells.end && p.cells.start <= cells.start)?;
                parts.get_mut(k + 1)?.0 = cells.start;
                if cells.start == now[k].cells.start {
                    parts.remove(k);
                }
            }
            PartsChange::ToBefore(cells) => {
                let k = now
                    .iter()
                    .position(|p| p.cells.start == cells.start && cells.end <= p.cells.end)?;
                if k == 0 {
                    return None;
                }
                parts[k].0 = cells.end;
                if cells.end == now[k].cells.end {
                    parts.remove(k);
                }
            }
            PartsChange::ToPage(cell, page) => {
                let k = holding(&now, *cell)?;
                parts[k].1 = page.map(Id::from_uuid);
            }
            PartsChange::Join => parts.truncate(1),
        }
        if parts.len() == 1 {
            parts[0].0 = 0;
        }
        if let Some((cells, Some(page), fit)) = flow.unfit(&q, &parts, like) {
            let folio = super::properties::folio_of(&q, page).unwrap_or_default();
            let name = super::properties::device_tag_text(&q, t);
            return Some(Err(crate::parts_no_room(&cells, name, folio, fit)));
        }
        Some(Ok(DrawParts {
            terminal: t,
            parts: parts
                .into_iter()
                .map(|(first, page)| PartAt {
                    first: u32::try_from(first + 1).unwrap_or(u32::MAX),
                    page,
                    number: None,
                    title: Default::default(),
                })
                .collect(),
            keep: None,
        }))
    }

    /// How many new pages a count of `count` positions of valve terminal `terminal` flows onto (rule 11): the positions
    /// it adds, empty, laid out from its last part on (`ew_derive::PartFlow`) as `valve_terminal.set_count` lays them
    /// out; 0 where they fit where the last part stands, for a lower count and for a terminal not drawn as its positions.
    pub fn count_new_pages(&self, terminal: Uuid, count: u16) -> usize {
        let q = self.query();
        let t = Id::<Device>::from_uuid(terminal);
        let (Some(mut flow), Some(last)) = (PartFlow::of(&q, t), ew_derive::drawn_parts(&q, t).pop()) else {
            return 0;
        };
        let own = ew_derive::valve_count(&q, t).map_or(0, |c| usize::from(c.own));
        let Some(added) = usize::from(count).checked_sub(own).filter(|a| *a > 0) else {
            return 0;
        };
        // The terminal's own positions come first among its cells; the added ones follow them.
        let end = ew_derive::terminal_cells(&q, t)
            .iter()
            .take_while(|c| c.module == t)
            .count();
        flow.extents.splice(end..end, std::iter::repeat_n(None, added));
        let at = q.reps().get(last.rep).map_or(flow.anchor, |r| r.pos);
        let laid = flow.flow(&q, last.cells.start, &[(last.page, at)], last.page);
        laid.iter().filter(|(_, place)| place.is_none()).count()
    }

    /// The pages Move part to page offers the part of valve terminal `terminal` that holds cell `cell` (rule 12): the
    /// project's fluid pages that hold no part of it (its own page is where it stands already), in page order, each
    /// with its folio.
    pub fn part_pages(&self, terminal: Uuid, cell: usize) -> Vec<(Uuid, String)> {
        let q = self.query();
        let parts = ew_derive::drawn_parts(&q, Id::from_uuid(terminal));
        if holding(&parts, cell).is_none() {
            return Vec::new();
        }
        let order = q.get::<ew_derive::PageOrder>(());
        order
            .entries
            .iter()
            .filter_map(|e| match e.page {
                ew_derive::PageRef::Drawn(p) => Some((p, e.folio.clone())),
                _ => None,
            })
            .filter(|(p, _)| q.pages().get(*p).is_some_and(|p| p.kind == PageType::Fluid))
            .filter(|(p, _)| !parts.iter().any(|x| x.page == *p))
            .map(|(p, folio)| (p.as_uuid(), folio))
            .collect()
    }
}
