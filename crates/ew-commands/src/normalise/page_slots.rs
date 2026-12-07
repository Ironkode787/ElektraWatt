// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `page_slots` (doc 03 §5, "The rule of inheritance", rule 5): a page stores a structure slot only where it
//! differs from what its section gives, whichever command put the page in its section or changed a slot (`fields.set`
//! on the page or its section, `page.create`, `page.copy`, a macro insert, a renumber into another section).
//!
//! - **Trigger.** A page of the transaction, and every page of a section of the transaction.
//! - **Effect.** A page slot that names the node its section gives is dropped; a `none` slot is dropped where the
//!   section gives no node or the page has no section. The page then stands in the same nodes as before
//!   (`ew_derive::PageStructure`): no effective value changes, so it runs first.
//!
//! Idempotent: after a run no page of the trigger holds a slot its section makes redundant.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_schema::{Kind, Page, Section, Slot, StructureAssignment};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `page_slots`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PageSlots;

impl Normaliser for PageSlots {
    fn id(&self) -> &'static str {
        "page_slots"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut pages: BTreeSet<Id<Page>> = tx
            .changed_of(Kind::Page)
            .into_iter()
            .map(|k| k.1.cast())
            .collect();
        let sections: BTreeSet<Id<Section>> = tx
            .changed_of(Kind::Section)
            .into_iter()
            .map(|k| k.1.cast())
            .collect();
        if !sections.is_empty() {
            pages.extend(
                tx.iter::<Page>()
                    .iter()
                    .filter(|p| p.folio.section.is_some_and(|s| sections.contains(&s)))
                    .map(|p| p.id),
            );
        }
        let mut changed = false;
        for id in pages {
            let Some(page) = tx.get::<Page>(id) else {
                continue;
            };
            let section = page.folio.section.and_then(|s| tx.get::<Section>(s));
            let stored = trimmed(&page.structure, section.as_ref().map(|s| &s.structure));
            if stored != page.structure {
                tx.update::<Page>(id, |p| p.structure = stored)?;
                changed = true;
            }
        }
        Ok(changed)
    }
}

/// `page` without the slots that `section` (the page's section's structure, if it has one) makes redundant: a node the
/// section gives, and a `none` where it gives no node.
fn trimmed(page: &StructureAssignment, section: Option<&StructureAssignment>) -> StructureAssignment {
    let mut out = page.clone();
    for aspect in ew_derive::PAGE_ASPECTS {
        let given = match section.and_then(|s| s.slot(aspect)) {
            Some(Slot::Node(n)) => Some(*n),
            _ => None,
        };
        let Some(slot) = out.slot_mut(aspect) else {
            continue;
        };
        let redundant = match slot {
            Some(Slot::Node(n)) => given == Some(*n),
            Some(Slot::None) => given.is_none(),
            Some(Slot::Unknown(_)) | None => false,
        };
        if redundant {
            *slot = None;
        }
    }
    out
}
