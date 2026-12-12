// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A value that a type of ours refuses inside its own `Deserialize` is worded from the type's own error, never framed as
//! the words of the reader that read it ("the reader says: text is not in Unicode Normalization Form C"), on every route
//! a person reaches it by: a command's parameters (the strict reader), a value a command re-reads untracked
//! (`fields.set` from Properties, a setting, a revision's note, a supply), a field of a part, and the one place that makes
//! words of a serde error (`serde_error_text`).

use crate::common;

use ew_api::{AnyCommand, CmdError, CommandRegistry, Session};
use serde_json::{Value, json};

/// What the refusal says of `text` in the words of `lang`.
fn said(text: &ew_api::Text, lang: &str) -> String {
    ew_api::catalogue().text_or_english(text, lang)
}

/// The refusal of the command `name` with `params` on `s`: its place (the pointer of the parameter) and its words in
/// `lang`.
fn refusal(s: &mut Session, name: &str, params: Value, lang: &str) -> (String, String) {
    let cmd = AnyCommand {
        name: name.into(),
        params: params.clone(),
    };
    // A bulk command is asked to preview first: its refusal is the preview's.
    let err = match s.execute(&cmd) {
        Err(CmdError::NeedsPreview { .. }) => s.preview(&cmd).err(),
        other => other.err(),
    };
    match err {
        Some(CmdError::InvalidParams { path, text, .. }) => (path, said(&text, lang)),
        other => panic!("{name} {params}: {other:?}"),
    }
}

/// `words` are what a refusal must say in Dutch and in English, and neither language may frame it as the reader's.
fn assert_in_words(s: &mut Session, name: &str, params: Value, nl: &str, en: &str) {
    let (_, dutch) = refusal(s, name, params.clone(), "nl-NL");
    assert!(
        dutch.contains(nl) && !dutch.contains("lezer"),
        "{name} {params}: {dutch}"
    );
    let (_, english) = refusal(s, name, params.clone(), "en-GB");
    assert!(
        english.contains(en) && !english.contains("the reader says"),
        "{name} {params}: {english}"
    );
}

const NOT_CANONICAL: (&str, &str) = ("de taalcode is niet canoniek", "language tag is not canonical");
const CONTROL: (&str, &str) = (
    "de identificatie bevat een stuurteken",
    "identifier contains a control character",
);

/// The refusal of `page.create` for a parameter document, in the words of `lang`, with the place it names.
fn page_create_refusal(title: Value, lang: &str) -> (String, String) {
    let cmd = AnyCommand {
        name: "page.create".into(),
        params: json!({"section": "00000000-0000-7000-8000-000000000001", "number": 1, "title": title}),
    };
    match CommandRegistry::builtin().resolve(&cmd) {
        Err(CmdError::InvalidParams { path, text, .. }) => (path, said(&text, lang)),
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("{title} was taken"),
    }
}

/// A page title a type of ours refuses is refused at the title in the words of the text's own error, in either
/// language, not in the reader's English; one in a decomposed Unicode form is taken composed (FT-2543).
#[test]
fn a_page_title_refused_by_its_type_is_refused_in_the_words_of_its_error() {
    let decomposed = AnyCommand {
        name: "page.create".into(),
        params: json!({"section": "00000000-0000-7000-8000-000000000001", "number": 1, "title": "e\u{301}"}),
    };
    assert!(CommandRegistry::builtin().resolve(&decomposed).is_ok());
    let (path, en) = page_create_refusal(json!({"nl_NL": "x"}), "en-GB");
    assert_eq!(path, "/title");
    assert!(
        en.contains(NOT_CANONICAL.1) && !en.contains("the reader says"),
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
        Err(CmdError::InvalidParams { path, text, .. }) => (path, said(&text, lang)),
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

/// Properties: a text typed into a row is set by `fields.set`, which reads the whole record again untracked. A function
/// text and an identifier that a type of ours refuses are worded by their errors, the one with a language that is no
/// canonical tag and the other with a control character, in either language.
#[test]
fn a_properties_row_refused_by_its_type_is_worded_by_its_error() {
    let mut s = common::sample_without_ways();
    let device = s
        .query()
        .devices()
        .iter()
        .next()
        .map(|(id, _)| id.as_uuid().to_string())
        .expect("a device");
    let set = |path: &str, value: Value| json!({"kind": "device", "targets": [device.clone()], "path": path, "value": value});
    let foreign = || json!({"nl_NL": "Cafe"});
    assert_in_words(
        &mut s,
        "fields.set",
        set("function_text", foreign()),
        NOT_CANONICAL.0,
        NOT_CANONICAL.1,
    );
    // The row is the place: the refusal names no other ("op "De parameters"" was the empty place of the value read).
    for (lang, at) in [("nl-NL", " op \""), ("en-GB", " at \"")] {
        let (_, words) = refusal(&mut s, "fields.set", set("function_text", foreign()), lang);
        assert!(!words.contains(at), "{words}");
    }
    assert_in_words(
        &mut s,
        "fields.set",
        set("process_tag", json!("a\tb")),
        CONTROL.0,
        CONTROL.1,
    );
}

/// A project setting: its value is read into the setting's type untracked.
#[test]
fn a_setting_refused_by_its_type_is_worded_by_its_error() {
    let mut s = common::sample_without_ways();
    let set = |source: &str| json!({"member": "languages", "value": {"source": source}});
    assert_in_words(
        &mut s,
        "project.settings.set",
        set("nl_NL"),
        "de taalcode is niet canoniek",
        "language tag is not canonical",
    );
    assert_in_words(
        &mut s,
        "project.settings.set",
        set("nl\tNL"),
        "geen goed gevormde BCP 47-taalcode",
        "not a well-formed BCP 47 language tag",
    );
}

/// The supply has numbers, an earthing system and an external reference, no text: a decimal and an ID are refused by
/// their types' errors.
#[test]
fn a_supply_refused_by_its_type_is_worded_by_its_error() {
    let mut s = common::sample_without_ways();
    assert_in_words(
        &mut s,
        "project.settings.set",
        json!({"member": "supply.u_nom", "value": "1.2.3"}),
        "geen decimaal getal",
        "not a decimal number",
    );
    assert_in_words(
        &mut s,
        "project.settings.set",
        json!({"member": "supply.origin.source", "value": "not-an-id"}),
        "geen UUID in de vaste vorm",
        "not a canonical lower-case hyphenated UUID",
    );
}

/// A revision's note: the pages it declares changed carry a description that `fields.set` reads untracked.
#[test]
fn a_revision_note_refused_by_its_type_is_worded_by_its_error() {
    let mut s = common::sample_without_ways();
    let revision = s
        .query()
        .table::<ew_schema::Revision>()
        .iter()
        .next()
        .map(|(id, _)| id.as_uuid().to_string())
        .expect("the revision");
    let page = s
        .query()
        .pages()
        .iter()
        .next()
        .map(|(id, _)| id.as_uuid().to_string())
        .expect("a page");
    let note = |description: Value| {
        json!({"kind": "revision", "targets": [revision.clone()], "path": "page_notes",
            "value": [{"page": page.clone(), "description": description}]})
    };
    assert_in_words(
        &mut s,
        "fields.set",
        note(json!({"nl_NL": "Cafe"})),
        NOT_CANONICAL.0,
        NOT_CANONICAL.1,
    );
}

/// A part's field is typed into its sheet, which normalises a text on input (a decomposed form is taken as its
/// composed one) and refuses what no text can become: a control character in an identifier is worded by its own error.
#[test]
fn a_part_field_refused_by_its_type_is_worded_by_its_error() {
    let tmp = ew_testdir::Tmp::new("typed-cause-part-field");
    let s = Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        ew_api::SessionOptions {
            libraries: Some(common::tiers(&tmp.0)),
            ..ew_api::SessionOptions::default()
        },
    )
    .expect("a new project");
    let mut sheet = s.new_part_draft().expect("a new part");
    let refused = |s: &Session, sheet: &mut ew_api::PartSheet, text: &str, lang: &str| match s
        .set_draft_field(sheet, "type_designation", text)
    {
        Err(ew_api::PartDraftError::Field(m)) => said(&m.text, lang),
        other => panic!("{text:?}: {other:?}"),
    };
    assert_eq!(refused(&s, &mut sheet, "a\tb", "nl-NL"), CONTROL.0);
    assert_eq!(refused(&s, &mut sheet, "a\tb", "en-GB"), CONTROL.1);
    assert!(
        s.set_draft_field(&mut sheet, "type_designation", "e\u{301}")
            .is_ok()
    );
}

/// The one function that makes words of a serde error asks for the type's error first, and answers with the reader's own
/// message, framed as the reader's, where the failed read is not a type of ours: an error a read that recovered left
/// behind is never the answer of a later one.
#[test]
fn serde_error_text_names_the_type_and_frames_a_foreign_message() {
    let text_of = |e: serde_json::Error| ew_api::serde_error_text(&e);
    let own = text_of(serde_json::from_value::<ew_mltext::Ident>(json!("a\tb")).unwrap_err());
    assert_eq!(said(&own, "nl-NL"), CONTROL.0);
    assert_eq!(said(&own, "en-GB"), CONTROL.1);
    // A read that recovers leaves its cause behind; the next failure is a foreign reader's own, framed so.
    assert!(
        serde_json::from_value::<ew_mltext::Ident>(json!("a\tb"))
            .ok()
            .is_none()
    );
    let foreign = text_of(serde_json::from_value::<u8>(json!(300)).unwrap_err());
    assert_eq!(foreign.key(), "refusal-serde-invalid-value");
    assert_eq!(
        said(&foreign, "nl-NL"),
        "het gehele getal “300” kan hier niet staan: hier hoort een geheel getal van 0 tot en met 255"
    );
    // A type's own message that no type of ours owns falls to the one honest sentence, never the reader's words.
    let custom = <serde_json::Error as serde::de::Error>::custom(CONTROL.1);
    assert_eq!(text_of(custom).key(), "refusal-serde-unreadable");
}
