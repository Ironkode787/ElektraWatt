// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How what a person types finds a text: the one rule of every search of parts.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Where the words typed stand in the texts they are found in ([`found`]); the better one is the lesser.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Found {
    /// Each at the start of a word.
    Start,
    /// One of them inside a word at best: `button` in `Pushbutton`.
    Inside,
}

/// A text without case and accents, the signs inside a word of it one hyphen, those round a word gone and a blank before
/// it: ` ew-gen-mcb-1`, ` contact normally open`.
fn folded(text: &str) -> String {
    let bare: String = text.nfd().filter(|c| !is_combining_mark(*c)).collect();
    let bare = bare.to_lowercase();
    let mut out = String::new();
    for word in bare.split_whitespace() {
        let parts = word.split(|c: char| !c.is_alphanumeric());
        for (i, part) in parts.filter(|w| !w.is_empty()).enumerate() {
            out.push(if i == 0 { ' ' } else { '-' });
            out.push_str(part);
        }
    }
    out
}

/// How the texts `texts` are found by `typed`: every word typed stands in one of them, at the start of a word before
/// inside one, without regard to case, accents and which sign it is (`2,5` finds `2.5 mm²`, `ew-gen-mcb-1` that number
/// alone, `contact-no` that key and not `Contact, normally closed`).
/// `None` when a word is in none of them, or when signs alone are typed; nothing typed finds everything.
///
/// ```
/// use ew_mltext::{Found, found};
///
/// assert_eq!(found("motor 400", ["Three-phase motor", "400 V"]), Some(Found::Start));
/// assert_eq!(found("button", ["Pushbutton"]), Some(Found::Inside));
/// assert_eq!(found("contact-no", ["Contact, normally closed"]), None);
/// assert_eq!(found("2,5", ["0.75 to 2.5 mm²"]), Some(Found::Start));
/// assert_eq!(found("motor 230", ["Three-phase motor", "400 V"]), None);
/// ```
pub fn found<'a>(typed: &str, texts: impl IntoIterator<Item = &'a str>) -> Option<Found> {
    if typed.trim().is_empty() {
        return Some(Found::Start);
    }
    let typed = typed.split_whitespace().map(folded).filter(|w| !w.is_empty());
    let texts: Vec<String> = texts.into_iter().map(folded).collect();
    let mut stands = None;
    for word in typed {
        let word = &word[1..];
        let starts = |t: &String| t.match_indices(word).any(|(i, _)| t[..i].ends_with([' ', '-']));
        let one = if texts.iter().any(starts) {
            Found::Start
        } else if texts.iter().any(|t| t.contains(word)) {
            Found::Inside
        } else {
            return None;
        };
        stands = stands.max(Some(one));
    }
    stands
}
