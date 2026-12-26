// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of the lists by key (architecture §18): a column's heading, a word in a cell, the title of a box and the
//! note of a list that is not derived stand in `texts/<language>/lists.ftl` and are made with `text!`.
//!
//! A heading or a word reaches a row set as the multi-language text of its renderings in every language of those files
//! ([`in_languages`]), so that a list page and its XLSX print it in the project's language, the CSV in English, and
//! the sorting and grouping read it in the project's source language, each by the rule it has for every other text. A
//! word that [`crate::render::render`] adds at the edge (yes and no, the text of a value to be decided, a missing value,
//! the piece) is rendered there in the output language ([`text`]).

use ew_l10n::Text;
use ew_mltext::{LangTag, MlText};

/// `t` in the language a list prints for `lang` (`Catalogue::text_for`: the tag, else its primary language, else
/// en-GB; en-GB without a language).
pub fn text(t: &Text, lang: Option<&LangTag>) -> String {
    crate::catalogue().text_for(t, lang)
}

/// A finding's severity in words ("error", Dutch "fout"): the open-items list's Severity cell and the lines of the
/// package's Contents.txt (render it with [`text`]).
pub fn severity(s: ew_checks::Severity) -> Text {
    match s {
        ew_checks::Severity::Info => text!("cell-severity-info"),
        ew_checks::Severity::Warning => text!("cell-severity-warning"),
        ew_checks::Severity::Error => text!("cell-severity-error"),
    }
}

/// The name of the list kind `kind` (its word, `terminal_diagram`) by its key `report-kind-<kind>`, and with `-words`
/// the words it is also searched for by ("cable list" for the cable overview); `None` for a kind without them.
fn kind_text(kind: &str, words: bool) -> Option<Text> {
    let key = format!(
        "report-kind-{}{}",
        kind.replace('_', "-"),
        if words { "-words" } else { "" }
    );
    let (key, english) = crate::TEXTS.iter().find(|(k, _)| *k == key)?;
    Some(Text::checked_by_macro(
        key,
        english,
        Some(crate::catalogue),
        Vec::new(),
    ))
}

/// The name of the list kind `kind` (its word) by key, which a reader words in his language; `None` for a kind without
/// a name.
pub fn kind_word(kind: &str) -> Option<Text> {
    kind_text(kind, false)
}

/// The name of the list kind `kind` (its word) in the shipped language `tag` (`nl-NL`; en-GB where it has none), as
/// the window offers it; `None` for a kind without a name.
pub fn kind_name(kind: &str, tag: &str) -> Option<String> {
    kind_text(kind, false).map(|t| crate::catalogue().text_or_english(&t, tag))
}

/// The words the list kind `kind` is also searched for by, comma-separated, in the shipped language `tag`; `None` for
/// a kind without them.
pub fn kind_search_words(kind: &str, tag: &str) -> Option<String> {
    kind_text(kind, true).map(|t| crate::catalogue().text_or_english(&t, tag))
}

/// The heading the window offers the list kind `kind` under ([`crate::ReportKindDef::group`]) with its words in the
/// shipped language `tag` (en-GB where it has none); `None` for a kind this build does not register.
pub fn kind_group(kind: &str, tag: &str) -> Option<(crate::KindGroup, String)> {
    let group = crate::Registry::builtin().by_name(kind)?.group();
    Some((group, crate::catalogue().text_or_english(&group.heading(), tag)))
}

/// The name of the list kind `kind` in every language of this crate's text files, by tag (en-GB first); empty for a
/// kind without a name.
pub fn kind_names(kind: &str) -> Vec<(&'static str, String)> {
    kind_text(kind, false).map_or_else(Vec::new, |t| {
        let catalogue = crate::catalogue();
        catalogue
            .tags()
            .into_iter()
            .map(|tag| (tag, catalogue.text_or_english(&t, tag)))
            .collect()
    })
}

/// The sentence of what gives a list of kind `kind` (its word, `wire_list`; `sql` for an SQL block) its rows, by its key
/// `list-fills-<kind>` ("This list is filled from the wires."), true whether the list has rows or not; `None` for a kind
/// without one.
fn fills_text(kind: &str) -> Option<Text> {
    let key = format!("list-fills-{}", kind.replace('_', "-"));
    let (key, english) = crate::TEXTS.iter().find(|(k, _)| *k == key)?;
    Some(Text::checked_by_macro(
        key,
        english,
        Some(crate::catalogue),
        Vec::new(),
    ))
}

/// The note of the page of an empty list of kind `kind`, a report block's place (doc 09 §3.1), in every language of
/// this crate's text files, as the page prints it in the project's language: "No rows yet." before the sentence of what
/// gives the list its rows ([`fills_in`]); "No rows to list" for a kind without one.
pub fn no_rows_note(kind: &str) -> MlText {
    in_languages(&fills_text(kind).map_or_else(|| text!("list-empty"), |t| text!("list-no-rows-yet", t)))
}

/// The sentence of what gives a list of kind `kind` its rows in the shipped language `tag` (en-GB where it has none),
/// as the window says it: the kind's hint in Report block… and the toast of a block added without rows; "No rows to
/// list" for a kind without one.
pub fn fills_in(kind: &str, tag: &str) -> String {
    crate::catalogue().text_or_english(&fills_text(kind).unwrap_or_else(|| text!("list-empty")), tag)
}

/// The words of a tube end's Fitting cell at a port that takes the tube itself, a barb or a push-in: no fitting is
/// needed there.
pub(crate) fn tube_port(barb: bool) -> Text {
    if barb {
        text!("cell-barb")
    } else {
        text!("cell-push-in-port")
    }
}

/// Whether `typed` is the words of such a cell in one of the languages of this crate's text files, in any case: a
/// table read back holds them where the window shows them, and they name no part.
pub fn says_tube_port(typed: &str) -> bool {
    let catalogue = crate::catalogue();
    let typed = typed.trim().to_lowercase();
    [false, true].map(tube_port).iter().any(|words| {
        (catalogue.tags().iter()).any(|tag| catalogue.text_or_english(words, tag).to_lowercase() == typed)
    })
}

/// The text of the key `key` whose pattern selects on its arguments (a message of several lines, which `text!` does
/// not build), its arguments to be given by name ([`Text::with`]).
pub(crate) fn selecting(key: &'static str) -> Text {
    Text::checked_by_macro(key, "?", Some(crate::catalogue), Vec::new())
}

/// `t` in every language of this crate's text files, each decimal point between two digits written as the list prints a
/// quantity in that language ([`ew_derive::text::writes_comma`]: the project's separator in its own language, else the
/// language's): the words of a row that hold a measured value ("0.75 mm² BK", "from 0 to 48.2 mm").
pub(crate) fn in_languages_measured(q: &ew_derive::Q, t: &Text) -> MlText {
    MlText::from_langs(sized(q, t).map(|(lang, text, comma)| {
        let text = if comma {
            ew_l10n::render::decimal_with_comma(&text)
        } else {
            text
        };
        (lang, text)
    }))
}

/// `t` in every language of this crate's text files, its measured values ([`ew_l10n::TextArg::Measured`]) written as the
/// list prints a quantity in that language ([`ew_derive::text::writes_comma`]): a text whose other numbers keep their
/// point ("twin 2,5, blue collar · 102.8", the partner's wire number).
pub(crate) fn in_languages_sized(q: &ew_derive::Q, t: &Text) -> MlText {
    MlText::from_langs(sized(q, t).map(|(lang, text, _)| (lang, text)))
}

/// `t` in each language of this crate's text files, its measured values as the list prints a quantity in that language,
/// and whether that is with a decimal comma.
fn sized(q: &ew_derive::Q, t: &Text) -> impl Iterator<Item = (LangTag, String, bool)> {
    let catalogue = crate::catalogue();
    catalogue.tags().into_iter().filter_map(move |tag| {
        let lang: LangTag = tag.parse().ok()?;
        let comma = ew_derive::text::writes_comma(q, Some(&lang));
        let text = t.with_measured(&|s| {
            if comma {
                ew_l10n::render::decimal_with_comma(s)
            } else {
                s.to_owned()
            }
        });
        Some((lang, catalogue.text_or_english(&text, tag), comma))
    })
}

/// `t` in every language of this crate's text files, as a row set carries a word of the program.
pub fn in_languages(t: &Text) -> MlText {
    crate::catalogue().in_languages(t)
}

#[cfg(test)]
mod tests {
    /// The entries are NFC, as a word of a row set is (`MlText` normalises it): a word rendered at the edge prints
    /// the bytes of its entry.
    #[test]
    fn every_entry_is_nfc() {
        for (tag, source) in crate::SOURCES {
            assert!(ew_mltext::is_nfc(source), "{tag}");
        }
    }

    /// No list heads two of its columns alike (the roles and the CPs of a tube's and a wire's two ends): List columns…,
    /// the table's columns menu and a file name a column by its heading alone.
    #[test]
    fn no_list_heads_two_columns_alike() {
        for name in crate::Registry::builtin().names() {
            let columns = crate::Registry::builtin().by_name(name).unwrap().columns();
            for tag in crate::catalogue().tags() {
                let lang: super::LangTag = tag.parse().unwrap();
                let mut heads = std::collections::BTreeSet::new();
                for c in &columns {
                    let head = c.label.text_in(Some(&lang));
                    assert!(heads.insert(head), "{name}, {tag}: two columns {head}");
                }
            }
        }
    }

    /// The page of an empty Air consumption names the air supply, as its table in the window does: without one drawn,
    /// cylinders alone give it no rows.
    #[test]
    fn the_empty_air_consumption_names_the_air_supply() {
        for (tag, supply) in [("en-GB", "air supplies"), ("nl-NL", "persluchtaansluiting")] {
            let says = super::fills_in("air_consumption", tag);
            assert!(says.contains(supply), "{tag}: {says}");
        }
    }
}
