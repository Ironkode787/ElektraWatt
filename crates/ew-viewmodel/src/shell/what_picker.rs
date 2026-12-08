// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared searchable "What it is" picker model used by both the Part tab (`parts_place`) and the Drawing tab
//! (`symbol_editor`) so both pickers filter starter function kinds identically in one place.

use crate::key;
use crate::strings;

/// One choice of a piece or symbol's "What it is" selector.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WhatChoice {
    /// The starter function's key (or [`super::parts::symbol_editor::BOX`] for a symbol device box).
    pub key: String,
    /// What it is, in the window's language.
    pub words: String,
    /// The word it was found by where that is not in its name (a keyword `make`, a purpose).
    pub found_by: Option<String>,
}

/// Filters the starter "What it is" choices by `filter` (case-insensitive substring over localized names, starter
/// keywords, or `part_dialog::purposes`). When `for_symbol` is true, includes all symbol kinds plus the device box
/// option sorted alphabetically; otherwise returns piece kinds in starter order.
pub fn filter_choices(filter: &str, for_symbol: bool) -> Vec<WhatChoice> {
    let typed = filter.trim().to_owned();
    let needle = typed.to_lowercase();
    let (categories, kinds) = if needle.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        super::parts::part_dialog::purposes(&typed)
    };
    let raw = if for_symbol {
        ew_api::part_pieces::symbol_kinds_ref()
    } else {
        ew_api::part_pieces::piece_kinds_ref()
    };
    let mut entries: Vec<WhatChoice> = raw
        .iter()
        .filter_map(|k| {
            let words = strings::render(&k.words);
            let by = if needle.is_empty() {
                None
            } else {
                let names_match = match k.words.args() {
                    [ew_api::TextArg::Ml(m)] => m
                        .languages()
                        .filter_map(|l| m.get(l))
                        .any(|n| n.to_lowercase().contains(&needle)),
                    _ => words.to_lowercase().contains(&needle),
                };
                if names_match {
                    None
                } else if let Some(w) = k.keywords.iter().find(|w| w.to_lowercase().starts_with(&needle)) {
                    Some(w.clone())
                } else if categories.contains(&k.category) || kinds.contains(&k.contact_kind) {
                    Some(typed.clone())
                } else {
                    return None;
                }
            };
            Some(WhatChoice {
                key: k.key.to_owned(),
                words,
                found_by: by,
            })
        })
        .collect();
    if for_symbol {
        entries.sort_by(|a, b| a.words.cmp(&b.words));
        let box_words = strings::text(key!("symbol-what-box")).to_owned();
        if needle.is_empty() || box_words.to_lowercase().contains(&needle) {
            entries.insert(
                0,
                WhatChoice {
                    key: super::parts::symbol_editor::BOX.to_owned(),
                    words: box_words,
                    found_by: None,
                },
            );
        }
    }
    entries
}
