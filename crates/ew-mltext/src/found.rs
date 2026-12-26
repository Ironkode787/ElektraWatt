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

/// A text without case, accents and raised digits (`mm2` for `mm²`), the signs inside a word of it one hyphen, those
/// round a word gone and a blank before it: ` ew-gen-mcb-1`, ` contact normally open`.
fn folded(text: &str) -> String {
    let bare: String = text.nfkd().filter(|c| !is_combining_mark(*c)).collect();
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

/// The number and the unit of a word that holds both, a blank between them: `400 v` of `400v`.
fn unit_apart(word: &str) -> Option<String> {
    let at = word.find(|c: char| !c.is_ascii_digit() && c != '-')?;
    let (number, unit) = word.split_at(at);
    (!number.is_empty()).then(|| format!("{number} {unit}"))
}

/// Where `word` stands in `texts`, both [`folded`]; `None` where it is in none of them.
fn place(word: &str, texts: &[String]) -> Option<Found> {
    let starts = |t: &String| t.match_indices(word).any(|(i, _)| t[..i].ends_with([' ', '-']));
    if texts.iter().any(starts) {
        Some(Found::Start)
    } else {
        texts.iter().any(|t| t.contains(word)).then_some(Found::Inside)
    }
}

/// How the texts `texts` are found by `typed`: every word typed stands in one of them, at the start of a word before
/// inside one, without regard to case, accents and which sign it is (`2,5` finds `2.5 mm²`, `ew-gen-mcb-1` that number
/// alone, `contact-no` that key and not `Contact, normally closed`), nor whether a number and its unit are typed apart
/// (`400V` finds `400 V`).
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
/// assert_eq!(found("motor 400V", ["Three-phase motor", "400 V"]), Some(Found::Start));
/// assert_eq!(found("motor 400A", ["Three-phase motor", "400 V"]), None);
/// assert_eq!(found("2.5mm2", ["0.75 to 2.5 mm²"]), Some(Found::Start));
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
        let one = place(word, &texts).or_else(|| place(&unit_apart(word)?, &texts))?;
        stands = stands.max(Some(one));
    }
    stands
}
