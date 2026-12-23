// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts a symbol does not print, for the window: Properties lists each with why and the way to show it, and Hide
//! text hides a line at every symbol of a row (docs/design/06a-texts-window.md §5.6 rules 2 and 7).
//!
//! Not here: which texts those are (`ew_derive::QuietSlotsOf`) and the commands that show and hide them (`rep.text_set`).

use ew_ids::{Id, Uuid};
use ew_schema::Representation;
use serde_json::json;

use super::fields::{Category, FieldType};
use super::properties::{DerivedRow, PropRow, Provenance, RowLink, RowValue};
use crate::{Q, Session};

impl Session {
    /// The symbols Hide text hides slot `slot` at, for the symbol `rep`: itself, and the others of the row of its device
    /// it stands in that show the slot where the program sets it. A text a person or an import set there stays.
    pub fn row_symbols_with_text(&self, rep: Uuid, slot: u16) -> Vec<Uuid> {
        let q = self.query();
        let id = Id::<Representation>::from_uuid(rep);
        let Some(page) = q.reps().get(id).map(|r| r.page) else {
            return vec![rep];
        };
        let rows = q.get::<ew_derive::RepRowsOf>(page);
        let follows = |r: &Id<Representation>| {
            q.reps().get(*r).is_some_and(|rep| {
                !ew_derive::text_is_set(rep, slot)
                    && (q.symbols().get(rep.symbol))
                        .is_some_and(|s| ew_derive::slot_shown(rep, &s.item, slot))
            })
        };
        let others = (rows.row_of(id).iter()).filter(|r| **r != id && follows(r));
        std::iter::once(rep).chain(others.map(|r| r.as_uuid())).collect()
    }
}

/// A row for each text of symbol `rep` that has words and does not print there: hidden by a person, or printed at another
/// symbol. One the symbol's author hid is no text of the page and has none. Its link shows it.
pub(in crate::output) fn rows(q: &Q, rep: Uuid) -> Vec<PropRow> {
    let Some(stored) = q.reps().get(Id::<Representation>::from_uuid(rep)) else {
        return Vec::new();
    };
    let Some((symbol, _)) = ew_derive::drawn(q, stored) else {
        return Vec::new();
    };
    let quiet = q.get::<ew_derive::QuietSlotsOf>(stored.page);
    (0u16..)
        .zip(symbol.text_slots.iter())
        .filter_map(|(slot, _)| {
            let hidden = (stored.text_slots.iter()).any(|o| o.slot == slot && o.visible == Some(false));
            let why = match quiet.get(&(stored.id, slot)) {
                Some(ew_derive::Quiet::InRow(_)) => text!("note-text-once-in-row"),
                Some(ew_derive::Quiet::AtMain(main)) => {
                    let page = q.reps().get(*main).map(|r| r.page)?;
                    let folio = super::properties::folio_of(q, page).unwrap_or_default();
                    text!("note-text-at-main", folio)
                }
                None if hidden => text!("note-text-hidden"),
                None => return None,
            };
            let words = ew_derive::slot_words(q, stored.page, stored, &symbol, usize::from(slot))?.text;
            let mut row = DerivedRow {
                kind: "representation",
                name: &format!("quiet_text[{slot}]"),
                label: text!("field-representation-derived-quiet-text").into(),
                partner: None,
                category: Category::Texts,
                ty: FieldType::Text,
                value: RowValue::One {
                    json: json!(words),
                    text: words,
                },
                provenance: Provenance::Derived {
                    via: text!("via-text-not-printed"),
                },
                actions: Vec::new(),
            }
            .row();
            row.note = Some(why);
            row.link = Some(RowLink {
                label: text!("text-show-here"),
                actions: vec![("rep.show_text", json!({"slot": slot}))],
            });
            Some(row)
        })
        .collect()
}
