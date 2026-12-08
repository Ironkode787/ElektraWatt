// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A value that is one of a set of words (a tag scheme's `child`, a cable length's `from part`) is edited in the words
//! the row shows, as an enumeration is: the editor opens on the word, the word is read back in either language, and a
//! word that is none of the choices is refused in words and never stored.

use crate::common::{Tmp, done};
use ew_viewmodel::ew_api::output::{FieldType, catalogue_kinds, field_catalogue};
use ew_viewmodel::properties::{RowValue, bare_words, enum_word_of, find_row, value_text};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::strings;
use serde_json::{Value, json};

/// The words of every field that is one of a set of words, in both languages, read back to the stored word; a word
/// that is none of them is left as it was typed, for the parser to refuse.
#[test]
fn the_words_of_every_such_field_read_back_in_either_language() {
    let mut words = 0;
    for kind in catalogue_kinds().map(|k| k.name()) {
        for f in field_catalogue(kind).iter().flat_map(|c| c.iter()) {
            for stored in bare_words(&f.ty) {
                for language in ["en", "nl"] {
                    assert!(strings::set_locale(language));
                    let shown = strings::field_choice_text(kind, &f.path, stored);
                    for typed in [shown.clone(), shown.to_uppercase()] {
                        // The word of the other language, too.
                        assert_eq!(
                            enum_word_of(kind, &f.path, &f.ty, &typed),
                            stored.as_str(),
                            "{kind} {}: {typed} in {language}",
                            f.path
                        );
                    }
                    words += 1;
                }
            }
            assert_eq!(enum_word_of(kind, &f.path, &f.ty, "zzz"), "zzz");
        }
    }
    assert!(strings::set_locale("en"));
    assert!(words > 0);
}

/// The sample's device with its numbering scheme `child`: its Scheme row opens on the word it shows, in either
/// language, never on JSON; the word typed in the other language is that scheme; a word that is none is refused and
/// the stored value stays.
#[test]
fn a_tag_scheme_is_edited_in_its_words_and_an_unknown_word_is_refused() {
    let tmp = Tmp::new("tagged-words");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    let stored =
        |s: &ShellModel| match find_row(s.properties().sheet().expect("a sheet"), "device/tag.scheme") {
            Some((_, row)) => match &row.value {
                RowValue::One { json, .. } => Some(json.clone()),
                _ => None,
            },
            None => None,
        };
    let folios: Vec<String> = shell.page_rows().iter().map(|r| r.folio.clone()).collect();
    let mut found = false;
    'pages: for folio in folios {
        done(&mut shell, "page.goto", json!({ "folio": folio }));
        let ids: Vec<String> = shell
            .canvas()
            .map(|c| c.page().tables.reps.iter().map(|r| r.id.to_string()).collect())
            .unwrap_or_default();
        for id in ids {
            done(&mut shell, "select.set", json!({"ids": [id]}));
            if stored(&shell) == Some(json!("child")) {
                found = true;
                break 'pages;
            }
        }
    }
    assert!(found, "a device numbered as a child");
    for (language, shown) in [("en", "Child"), ("nl", "Onderliggend")] {
        done(&mut shell, "view.language", json!({ "value": language }));
        let sheet = shell.properties().sheet().expect("a sheet");
        let (_, row) = find_row(sheet, "device/tag.scheme").expect("the row");
        assert_eq!(value_text(row), shown, "{language}");
        done(&mut shell, "props.edit", json!({"row": "device/tag.scheme"}));
        assert_eq!(
            shell.properties().edit().map(|e| e.buffer.as_str()),
            Some(shown),
            "{language}"
        );
        done(&mut shell, "props.cancel", json!({}));
    }
    // The word of the other language is read back, in the window's own too.
    for (language, typed) in [("nl", "Default"), ("en", "Standaard"), ("nl", "Standaard")] {
        done(&mut shell, "view.language", json!({ "value": language }));
        done(
            &mut shell,
            "props.set",
            json!({"row": "device/tag.scheme", "value": typed}),
        );
        // The default scheme is no stored member.
        assert_ne!(stored(&shell), Some(json!("child")), "{typed} in {language}");
        done(
            &mut shell,
            "props.set",
            json!({"row": "device/tag.scheme", "value": "child"}),
        );
        assert_eq!(stored(&shell), Some(json!("child")), "{language}");
    }
    // A word that is none of the choices is refused in words, whichever it looks like, and the value stays.
    for typed in ["zzz", "Defaults"] {
        match shell.dispatch("props.set", &json!({"row": "device/tag.scheme", "value": typed})) {
            Outcome::Failed { message } => assert!(message.contains(typed), "{message}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(stored(&shell), Some(Value::String("child".into())));
    }
    assert!(strings::set_locale("en"));
    shell.shutdown();
}

/// The types that are one of a set of words are the ones the editor offers choices for.
#[test]
fn a_tagged_value_of_words_offers_its_words_as_choices() {
    let words = FieldType::Variant(vec![
        ew_viewmodel::ew_api::output::Form {
            name: "default".into(),
            payload: None,
        },
        ew_viewmodel::ew_api::output::Form {
            name: "named".into(),
            payload: Some(FieldType::Text),
        },
    ]);
    assert_eq!(bare_words(&words), [&"default".to_owned()]);
}

/// A device numbered by the default scheme stores no scheme: its Scheme row opens with the words too, so a person who
/// makes it a child finds the word in the list instead of typing it from memory.
#[test]
fn a_tagged_value_that_holds_none_offers_its_words() {
    let tmp = Tmp::new("tagged-none");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "select.set", json!({"refs": ["tag:-101Q1"]}));
    let sheet = shell.properties().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, "device/tag.scheme").expect("the row");
    assert!(
        matches!(
            row.value,
            RowValue::Absent
                | RowValue::One {
                    json: Value::Null,
                    ..
                }
        ),
        "{:?}",
        row.value
    );
    done(&mut shell, "props.edit", json!({"row": "device/tag.scheme"}));
    let choices = shell.properties().choices().expect("the words");
    assert!(
        choices
            .items
            .iter()
            .any(|(w, v)| w == "Child" && *v == json!("child")),
        "{:?}",
        choices.items
    );
    shell.shutdown();
}

/// The header's fact line says a tagged value's form, not its members: a bus line is "Bus line", not its cable and plugs.
#[test]
fn the_fact_line_says_the_form_of_a_tagged_value_only() {
    use ew_viewmodel::properties::{face_of, fact_line};
    let tmp = Tmp::new("tagged-facts");
    let mut shell = tmp.sample_in(Mode::Headless, true, "105");
    let ids: Vec<String> = shell
        .canvas()
        .map(|c| {
            c.page()
                .tables
                .connections
                .iter()
                .map(|w| w.id.to_string())
                .collect()
        })
        .unwrap_or_default();
    let mut checked = false;
    for id in ids {
        done(&mut shell, "select.set", json!({"ids": [id]}));
        let sheet = shell.properties().sheet().expect("a sheet");
        let is_bus = matches!(
            find_row(sheet, "connection/kind"),
            Some((_, row)) if matches!(&row.value, RowValue::One { json, .. } if json.get("bus").is_some())
        );
        if !is_bus {
            continue;
        }
        let facts = fact_line(sheet, face_of(sheet));
        let text: Vec<&str> = facts.iter().map(|f| f.text.as_str()).collect();
        assert!(text.contains(&"Bus line"), "{text:?}");
        assert!(
            text.iter().all(|t| !t.contains('(') && !t.contains(" · ")),
            "{text:?}"
        );
        checked = true;
    }
    assert!(checked, "a bus line on folio 105");
}
