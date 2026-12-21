// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The step that keeps a page's texts where they stood (doc 06a §5.5 rule 8): after a command and its normalisers the
//! engine asks its [`HoldTexts`] hook which places the edit makes the program keep, and writes them into the same
//! transaction. An engine without a hook (`ew`, a script, an import) keeps none and obeys those it finds.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_l10n::Text;
use ew_model::{AnyRow, Model, Op};
use ew_schema::{Bounds, Extra, KeptText, Kind, Representation};

/// Says which text places an edit makes the program keep: it draws the pages the edit changed as they printed before
/// and as they would print after it (the hook of `ew-api`), which this crate cannot.
pub trait HoldTexts: Send + Sync {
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
