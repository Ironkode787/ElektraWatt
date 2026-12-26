// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared searchable "What it is" picker model used by both the Part tab (`parts_place`) and the Drawing tab
//! (`symbol_editor`) so both pickers filter starter function kinds identically in one place.

use crate::key;
use crate::strings;

/// One choice of a piece or symbol's "What it is" selector.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WhatChoice {
    /// The starter function's key (or [`super::symbol_document::BOX`] for a symbol device box).
    pub key: String,
    /// What it is, in the window's language.
    pub words: String,
    /// The word it was found by where that is not in its name (a keyword, `make`).
    pub found_by: Option<String>,
}

/// Filters the starter "What it is" choices by `filter` (case-insensitive substring over localized names, starter
/// keywords, or [`purposes`]). When `for_symbol` is true, includes all symbol kinds plus the device box
/// option sorted alphabetically; otherwise returns piece kinds in starter order.
pub fn filter_choices(filter: &str, for_symbol: bool) -> Vec<WhatChoice> {
    let typed = filter.trim().to_owned();
    let needle = typed.to_lowercase();
    let (categories, mut kinds) = if needle.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        purposes(&typed)
    };
    // Every function that is no contact is of the kind pole, a cylinder too: it names nothing a person looks for.
    kinds.retain(|k| k != "pole");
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
                    None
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
                    key: super::symbol_document::BOX.to_owned(),
                    words: box_words,
                    found_by: None,
                },
            );
        }
    }
    entries
}

/// What a typed text names a part as being for (doc 07 §4.3): the function categories and the contact kinds
/// whose words take every word of the text, each word the start of one of theirs (or, from four letters, inside one:
/// a Dutch compound). A category's words are its `function-category-<key>` text in each shipped language and its key
/// split at its capitals ("Fluid Sensor"); a contact kind's are its `symbol-kind-<kind>` text in each. Nothing for a
/// text without words.
pub(in crate::shell) fn purposes(text: &str) -> (Vec<String>, Vec<String>) {
    let words = |t: &str| -> Vec<String> {
        t.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let typed = words(text);
    if typed.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let names = |texts: Vec<String>| {
        let theirs: Vec<String> = texts.iter().flat_map(|t| words(t)).collect();
        typed.iter().all(|w| {
            theirs
                .iter()
                .any(|t| t.starts_with(w.as_str()) || (w.chars().count() >= 4 && t.contains(w.as_str())))
        })
    };
    let shipped = |key: &str| -> Vec<String> {
        strings::shipped_texts(key)
            .into_iter()
            .map(|(_, t)| t.to_owned())
            .collect()
    };
    let categories = strings::source_keys("function-category-")
        .into_iter()
        .filter(|k| {
            let mut texts = shipped(&format!("function-category-{k}"));
            let mut split = String::new();
            for c in k.chars() {
                if c.is_uppercase() && !split.is_empty() {
                    split.push(' ');
                }
                split.push(c);
            }
            texts.push(split);
            names(texts)
        })
        .map(str::to_owned)
        .collect();
    let kinds = strings::source_keys("symbol-kind-")
        .into_iter()
        .filter(|k| !k.ends_with("-help") && names(shipped(&format!("symbol-kind-{k}"))))
        .map(str::to_owned)
        .collect();
    (categories, kinds)
}
