// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser `kept_texts`: a symbol drawn another way has its texts placed anew (doc 06a §5.5 rule 4).
//!
//! - **Trigger.** A representation the transaction turned or mirrored, gave another variant, symbol or drawn outline,
//!   or set on another page; one that is new on a page that was there before; one whose symbol copy is drawn otherwise
//!   after the transaction, or whose page got another grid; and one the command itself names
//!   ([`TxBuilder::place_texts_anew`]: Arrange and route's moves, Reset text position).
//! - **Effect.** It is named so, and the places the program kept for its texts go, in the same step. What the person set
//!   (`Representation.text_slots`) stays.
//!
//! A representation only moved on its page keeps them, and so does one on a page the transaction makes: a copy of a page
//! looks like its source. Idempotent: after a run the list is empty. It never keeps a place: that is the window's step
//! after the normalisers (`ew_commands::HoldTexts`).

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_schema::{Kind, LibCopy, Page, Representation, SymbolDef};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;

/// Normaliser `kept_texts`.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeptTexts;

/// Whether `rep` is drawn another way than `was`: turned, mirrored, its variant, symbol or outline changed.
fn drawn_anew(was: &Representation, rep: &Representation) -> bool {
    let outline = |r: &Representation| r.box_.as_ref().map(|b| b.outline.clone());
    was.orient != rep.orient
        || was.variant != rep.variant
        || was.symbol != rep.symbol
        || was.arrangement != rep.arrangement
        || outline(was) != outline(rep)
}

/// Whether two symbols are drawn alike: their graphics, their connection points, their texts and their variants.
fn drawn_alike(a: &SymbolDef, b: &SymbolDef) -> bool {
    a.graphics == b.graphics
        && a.cps == b.cps
        && a.text_slots == b.text_slots
        && a.arrangements == b.arrangements
        && a.anchor == b.anchor
        && a.extra_variants == b.extra_variants
        && a.grid == b.grid
}

impl Normaliser for KeptTexts {
    fn id(&self) -> &'static str {
        "kept_texts"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let base = tx.base_model();
        let new_page = |id: &Id<Page>| base.table::<Page>().get(id).is_none();
        for key in tx.changed_of(Kind::Representation) {
            let id: Id<Representation> = key.1.cast();
            let Some(rep) = tx.get::<Representation>(id) else {
                continue;
            };
            let anew = match base.table::<Representation>().get(&id) {
                Some(was) => drawn_anew(was, &rep) || (was.page != rep.page && !new_page(&rep.page)),
                None => !new_page(&rep.page),
            };
            if anew {
                tx.place_texts_anew(id);
            }
        }
        let symbols: BTreeSet<Id<SymbolDef>> = (tx.changed_of(Kind::Symbol).into_iter())
            .map(|k| k.1.cast::<SymbolDef>())
            .filter(|id| {
                let was = base.table::<LibCopy<SymbolDef>>().get(id);
                let now = tx.get::<LibCopy<SymbolDef>>(*id);
                was.zip(now).is_some_and(|(a, b)| !drawn_alike(&a.item, &b.item))
            })
            .collect();
        if !symbols.is_empty() {
            for rep in tx.iter::<Representation>() {
                if symbols.contains(&rep.symbol) && !new_page(&rep.page) {
                    tx.place_texts_anew(rep.id);
                }
            }
        }
        for key in tx.changed_of(Kind::Page) {
            let id: Id<Page> = key.1.cast();
            let was = base.table::<Page>().get(&id).map(|p| p.grid);
            if was.is_some() && was != tx.get::<Page>(id).map(|p| p.grid) {
                for rep in tx.reps_on_page(id) {
                    tx.place_texts_anew(rep);
                }
            }
        }
        let mut changed = false;
        for id in tx.texts_anew().clone() {
            if tx
                .get::<Representation>(id)
                .is_some_and(|r| !r.kept_texts.is_empty())
            {
                tx.update::<Representation>(id, |r| r.kept_texts = Default::default())?;
                changed = true;
            }
        }
        Ok(changed)
    }
}
