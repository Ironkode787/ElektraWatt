// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `section.reorder` (doc 03 §6): the sections' places in the page list keep their numbers and ranges, and a section
//! moved takes the place it comes to, as a page moved by `page.reorder` takes the folio of the place it comes to.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::Text;
use ew_schema::{Folio, Page, ReportBlock, Section};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::page::{labels_following, printed_folio, section_pages};
use crate::command::{Command, Outcome};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// `section.reorder`: moves sections in the page list (doc 03 §6).
///
/// A section's place is the pair (number, folio range); the places stay where they are, in number order. The named
/// sections, taken in page order, are put as one block directly before `before`, or after the last section when
/// `before` is absent; the section that comes to a place takes its number and range, so the sections it passes shift
/// by one place. Its title, divider, structure, pages and report blocks go with it: every page of a section whose
/// range changes keeps its distance from the range's first folio (`new first + (old number − old first)`), a label
/// that carries a moved printed folio follows as `page.renumber` relabels it (`101.1` → `301.1`), and every
/// page-oriented report block of the section moves its first folio by the same distance (a legend list follows its
/// layout page). A transaction notice names each section that changes place, then each page whose folio changes. One
/// undo step. Rejected: no section named, a section named twice or unknown, an unknown `before`, a `before` that is
/// one of the moved sections, an order that does not change, and a page or a list's first folio that would fall past
/// the end of its section's new range. Bulk.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReorderSections {
    /// The sections to move, in any order (they are taken in page order).
    #[schemars(with = "Vec<UuidS>")]
    pub sections: Vec<Id<Section>>,
    /// The section they are put before; absent or null: after the last section.
    #[serde(default)]
    #[schemars(with = "Option<UuidS>")]
    pub before: Option<Id<Section>>,
}

impl ReorderSections {
    /// A rejection of the parameters at the JSON Pointer `path`.
    fn bad<T>(path: impl Into<String>, message: Text) -> Result<T, CmdError> {
        Err(CmdError::invalid_params(Self::NAME, path, message))
    }
}

/// What holds a folio of a section that moves with it: a page (with its folio), or a list's first folio.
enum Held {
    Page(Id<Page>, Folio),
    List(Id<ReportBlock>),
}

/// A section by its number and title ("Section 4 “Control”"), or its number alone.
fn numbered(s: &Section) -> Text {
    match s.title.neutral_or_first().filter(|t| !t.trim().is_empty()) {
        Some(title) => text!("refusal-words-section-numbered", s.number.to_string(), title),
        None => text!("refusal-words-section-number", s.number.to_string()),
    }
}

/// A section by its title ("Section “Control”"), or its number when it has none.
fn titled(s: &Section) -> Text {
    match s.title.neutral_or_first().filter(|t| !t.trim().is_empty()) {
        Some(title) => text!("refusal-words-section-titled", title),
        None => text!("refusal-words-section-number", s.number.to_string()),
    }
}

impl Command for ReorderSections {
    const NAME: &'static str = "section.reorder";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME).bulk()
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.sections.is_empty() {
            return Self::bad("/sections", text!("refusal-section-reorder-none"));
        }
        let mut seen = BTreeSet::new();
        for (i, id) in self.sections.iter().enumerate() {
            let Some(s) = tx.get::<Section>(*id) else {
                return Self::bad(format!("/sections/{i}"), text!("refusal-section-reorder-gone"));
            };
            if !seen.insert(*id) {
                return Self::bad(
                    format!("/sections/{i}"),
                    text!("refusal-section-reorder-twice", s.number.to_string()),
                );
            }
        }
        if let Some(b) = self.before {
            if tx.get::<Section>(b).is_none() {
                return Self::bad("/before", text!("refusal-section-reorder-gone"));
            }
            if seen.contains(&b) {
                return Self::bad("/before", text!("refusal-section-reorder-before-moved"));
            }
        }
        // The places in page order, and the sections in their new order.
        let mut all = tx.iter::<Section>();
        all.sort_by_key(|s| (s.number, s.id));
        let places: Vec<(u16, (u32, u32))> = all.iter().map(|s| (s.number, s.folio_range)).collect();
        let mut order: Vec<Arc<Section>> = all.iter().filter(|s| !seen.contains(&s.id)).cloned().collect();
        let at = match self.before {
            Some(b) => order
                .iter()
                .position(|s| s.id == b)
                .ok_or_else(|| CmdError::internal("the section to put the sections before is not listed"))?,
            None => order.len(),
        };
        order.splice(at..at, all.iter().filter(|s| seen.contains(&s.id)).cloned());
        let changes: Vec<(Arc<Section>, u16, (u32, u32))> = order
            .into_iter()
            .zip(places)
            .filter(|(s, (number, range))| s.number != *number || s.folio_range != *range)
            .map(|(s, (number, range))| (s, number, range))
            .collect();
        if changes.is_empty() {
            return Self::bad("/sections", text!("refusal-section-reorder-unchanged"));
        }
        // Every page and every list's first folio keeps its distance from the first folio: refused whole when one falls
        // outside the new range.
        let mut moves: BTreeMap<(Option<Id<Section>>, String), u32> = BTreeMap::new();
        let mut pages: Vec<(Id<Page>, Folio, u32)> = Vec::new();
        let mut blocks: Vec<(Id<ReportBlock>, u32)> = Vec::new();
        for (s, _, (first, last)) in &changes {
            let lists: Vec<(Id<ReportBlock>, u32)> = tx
                .iter::<ReportBlock>()
                .iter()
                .filter(|b| b.section == Some(s.id) && b.embedded.is_none() && b.layout_page.is_none())
                .filter_map(|b| b.first_folio.map(|n| (b.id, n)))
                .collect();
            let held = section_pages(tx, Some(s.id))
                .into_iter()
                .map(|(id, f)| {
                    (
                        Held::Page(id, f.clone()),
                        f.number,
                        printed_folio(f.number, f.label.as_ref()),
                    )
                })
                .chain(
                    lists
                        .into_iter()
                        .map(|(id, n)| (Held::List(id), n, n.to_string())),
                );
            for (what, number, printed) in held {
                // A folio below the first (a project of an earlier build) has no distance to keep: renumber first.
                let Some(offset) = number.checked_sub(s.folio_range.0) else {
                    return tx.reject(text!(
                        "refusal-section-reorder-below",
                        titled(s),
                        first.to_string(),
                        last.to_string(),
                        printed,
                        s.folio_range.0.to_string()
                    ));
                };
                let Some(new) = first.checked_add(offset).filter(|n| n <= last) else {
                    return tx.reject(text!(
                        "refusal-section-reorder-range",
                        titled(s),
                        first.to_string(),
                        last.to_string(),
                        printed,
                        offset.to_string(),
                        (last - first + 1).to_string()
                    ));
                };
                match what {
                    Held::Page(id, folio) => {
                        moves.insert((Some(s.id), number.to_string()), new);
                        pages.push((id, folio, new));
                    }
                    Held::List(id) => blocks.push((id, new)),
                }
            }
        }
        let relabel: BTreeMap<Id<Page>, _> = labels_following(tx, &moves)?.into_iter().collect();
        for (s, number, range) in &changes {
            tx.notice(text!(
                "notice-section-moved",
                text!(
                    "notice-change",
                    numbered(s),
                    text!(
                        "notice-section-place",
                        number.to_string(),
                        range.0.to_string(),
                        range.1.to_string()
                    )
                )
            ));
            tx.update::<Section>(s.id, |x| {
                x.number = *number;
                x.folio_range = *range;
            })?;
        }
        for (id, folio, number) in pages {
            let label = relabel.get(&id).cloned().or(folio.label.clone());
            let (was, now) = (
                printed_folio(folio.number, folio.label.as_ref()),
                printed_folio(number, label.as_ref()),
            );
            tx.update::<Page>(id, |p| {
                p.folio.number = number;
                p.folio.label = label;
            })?;
            tx.notice(text!("notice-page-moved", text!("notice-change", was, now)));
        }
        for (id, first) in blocks {
            tx.update::<ReportBlock>(id, |b| b.first_folio = Some(first))?;
        }
        Ok(Outcome::default())
    }
}
