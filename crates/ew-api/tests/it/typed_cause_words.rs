// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A value that a type of ours refuses inside its own `Deserialize` is worded from the type's own error, never framed as
//! the words of the reader that read it ("the reader says: text is not in Unicode Normalization Form C").

use ew_api::{AnyCommand, CmdError, CommandRegistry};
use serde_json::json;

/// The refusal of `page.create` for a parameter document, in the words of `lang`, with the place it names.
fn page_create_refusal(title: serde_json::Value, lang: &str) -> (String, String) {
    let cmd = AnyCommand {
        name: "page.create".into(),
        params: json!({"section": "00000000-0000-7000-8000-000000000001", "number": 1, "title": title}),
    };
    match CommandRegistry::builtin().resolve(&cmd) {
        Err(CmdError::InvalidParams { path, text, .. }) => {
            (path, ew_api::catalogue().text_or_english(&text, lang))
        }
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("{title} was taken"),
    }
}

/// A page title that is not in Unicode normalisation form C is refused at the title in the words of the text's own
/// error, in either language, not in the reader's English.
#[test]
fn a_page_title_that_is_not_nfc_is_refused_in_the_words_of_its_error() {
    let (path, nl) = page_create_refusal(json!("e\u{301}"), "nl-NL");
    assert_eq!(path, "/title");
    assert!(
        nl.contains("de tekst is niet in Unicode-normalisatievorm C") && !nl.contains("lezer"),
        "{nl}"
    );
    let (_, en) = page_create_refusal(json!("e\u{301}"), "en-GB");
    assert!(
        en.contains("text is not in Unicode Normalization Form C") && !en.contains("the reader says"),
        "{en}"
    );
    // Each reason of a text is worded alike: a language that is no tag, one that is no canonical tag, a language without
    // text, a text without a language.
    for (title, nl) in [
        (json!({"!": "x"}), "geen goed gevormde BCP 47-taalcode"),
        (json!({"nl_NL": "x"}), "de taalcode is niet canoniek"),
        (json!({"nl": ""}), "de taaltekst is leeg"),
        (json!({}), "de meertalige tekst heeft geen taal"),
    ] {
        let (path, said) = page_create_refusal(title, "nl-NL");
        assert!(
            path == "/title" && said.contains(nl) && !said.contains("lezer"),
            "{path}: {said}"
        );
    }
}

/// The ID of a record that is no ID reads alike: at its member, in the words of its own error.
#[test]
fn an_id_that_is_no_id_is_refused_in_the_words_of_its_error() {
    let refusal = |lang: &str| match CommandRegistry::builtin().resolve(&AnyCommand {
        name: "page.create".into(),
        params: json!({"section": "not-an-id", "number": 1, "title": "x"}),
    }) {
        Err(CmdError::InvalidParams { path, text, .. }) => {
            (path, ew_api::catalogue().text_or_english(&text, lang))
        }
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("taken"),
    };
    let (path, nl) = refusal("nl-NL");
    assert_eq!(path, "/section");
    assert!(
        nl.contains("geen UUID in de vaste vorm") && !nl.contains("lezer"),
        "{nl}"
    );
    let (_, en) = refusal("en-GB");
    assert!(
        en.contains("not a canonical lower-case hyphenated UUID") && !en.contains("the reader says"),
        "{en}"
    );
}
