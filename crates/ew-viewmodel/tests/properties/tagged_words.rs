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
                            stored,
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
        |s: &ShellModel| match find_row(s.property_grid().sheet().expect("a sheet"), "device/tag.scheme") {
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
        let sheet = shell.property_grid().sheet().expect("a sheet");
        let (_, row) = find_row(sheet, "device/tag.scheme").expect("the row");
        assert_eq!(value_text(row), shown, "{language}");
        done(&mut shell, "props.edit", json!({"row": "device/tag.scheme"}));
        assert_eq!(
            shell.property_grid().edit().map(|e| e.buffer.as_str()),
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
    assert_eq!(bare_words(&words), ["default"]);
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
    let sheet = shell.property_grid().sheet().expect("a sheet");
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
    let choices = shell.property_grid().choices().expect("the words");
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
        let sheet = shell.property_grid().sheet().expect("a sheet");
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

/// A value shown in words is read back in them: the sheet's row `key` as (shown text, stored JSON), `None` while it
/// has no value.
fn shown(s: &ShellModel, key: &str) -> Option<(String, Value)> {
    let (_, row) = find_row(s.property_grid().sheet().expect("a sheet"), key)?;
    match &row.value {
        RowValue::One { json, text } => Some((text.clone(), json.clone())),
        _ => None,
    }
}

/// The bus net of the sample (PROFIBUS DP), whose master is a pin.
const NET: &str = "019b76da-a97f-7000-8000-00000000017f";

/// The bus line -105W1 of the sample.
const BUS_LINE: &str = "019b76da-a97d-7000-8000-00000000017d";

/// A net's master is typed as the pages print its pin, resolved by the tag resolver of the command log's references;
/// a tag that names nothing and a pin the device does not have are refused in words, in either language; an empty
/// text clears it.
#[test]
fn a_nets_master_is_typed_as_its_pin_and_refused_in_words() {
    let tmp = Tmp::new("tagged-master");
    let mut shell = tmp.sample_in(Mode::Headless, true, "105");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "select.set", json!({"ids": [NET]}));
    let (text, was) = shown(&shell, "logical_net/master").expect("a master");
    done(&mut shell, "props.edit", json!({"row": "logical_net/master"}));
    assert_eq!(
        shell.property_grid().edit().map(|e| e.buffer.clone()),
        Some(text.clone())
    );
    done(&mut shell, "props.cancel", json!({}));
    done(
        &mut shell,
        "props.set",
        json!({"row": "logical_net/master", "value": "-201K1:A"}),
    );
    let (now, stored) = shown(&shell, "logical_net/master").expect("a master");
    assert_eq!(now, "-201K1:A");
    assert_ne!(stored, was);
    for (language, none, nothing, form) in [
        (
            "en",
            "no device has",
            "has no connection point",
            "is not a connection point",
        ),
        (
            "nl",
            "geen apparaat",
            "heeft geen aansluitpunt",
            "is geen aansluitpunt",
        ),
    ] {
        done(&mut shell, "view.language", json!({ "value": language }));
        // A terminal strip's tag holds no points: its terminal is meant, and the text names no point of one.
        for (typed, said) in [
            ("zzz:A", none),
            ("-104A1:ZZ", nothing),
            ("zzz", form),
            ("-X1011:L1", form),
        ] {
            match shell.dispatch("props.set", &json!({"row": "logical_net/master", "value": typed})) {
                Outcome::Failed { message } => {
                    assert!(message.contains(said), "{language}: {typed}: {message}")
                }
                other => panic!("{other:?}"),
            }
            assert_eq!(
                shown(&shell, "logical_net/master").map(|(t, _)| t).as_deref(),
                Some("-201K1:A")
            );
        }
    }
    done(&mut shell, "view.language", json!({ "value": "en" }));
    // A terminal's point is typed as the row shows it, with its clamp.
    done(
        &mut shell,
        "props.set",
        json!({"row": "logical_net/master", "value": "-X1011:L1/a"}),
    );
    assert_eq!(
        shown(&shell, "logical_net/master").map(|(t, _)| t).as_deref(),
        Some("-X1011:L1/a")
    );
    done(
        &mut shell,
        "props.set",
        json!({"row": "logical_net/master", "value": ""}),
    );
    assert_eq!(shown(&shell, "logical_net/master"), None);
    done(
        &mut shell,
        "props.set",
        json!({"row": "logical_net/master", "value": text.clone()}),
    );
    assert_eq!(shown(&shell, "logical_net/master").map(|(t, _)| t), Some(text));
    shell.shutdown();
}

/// A tagged value that holds more than a word is edited by its parts: a bus line's plug has its termination as a row of
/// its own, and setting it writes the whole kind with that part changed.
#[test]
fn a_part_of_a_tagged_value_is_a_row_that_writes_the_whole_value() {
    let tmp = Tmp::new("tagged-parts");
    let mut shell = tmp.sample_in(Mode::Headless, true, "105");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "select.set", json!({"ids": [BUS_LINE]}));
    let part = "connection/kind.bus.plug_a.termination";
    let (_, before) = shown(&shell, part).expect("the plug's termination as a row");
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, part).expect("the row");
    assert!(row.actions.contains(&ew_viewmodel::properties::RowAction::Edit));
    // The form's member is a heading over its parts, never a second editor of the same value; a plug, which can be
    // taken off, keeps its Clear.
    let (section, row) = find_row(sheet, "connection/kind.bus").expect("the heading");
    assert!(
        ew_viewmodel::properties::is_header(section, row) && row.actions.is_empty(),
        "{:?}",
        row.actions
    );
    let (_, plug) = find_row(sheet, "connection/kind.bus.plug_a").expect("the plug");
    assert!(plug.actions.contains(&ew_viewmodel::properties::RowAction::Clear));
    let other = if before == "on" { "off" } else { "on" };
    done(&mut shell, "props.set", json!({"row": part, "value": other}));
    assert_eq!(shown(&shell, part).map(|(_, j)| j), Some(json!(other)));
    // The whole kind is written: the cable and the other plug stay.
    let kind = shown(&shell, "connection/kind").expect("the kind").1;
    assert_eq!(kind["bus"]["plug_a"]["termination"], json!(other));
    assert!(
        kind["bus"]["cable"].is_string() && kind["bus"]["plug_b"].is_object(),
        "{kind}"
    );
    shell.shutdown();
}

/// A plug taken off keeps its heading on the sheet, read-only: the row a person cleared does not vanish, and Enter on
/// it says where a plug is put on, the Plugs row. Enter on a plug that is there goes to its first member row.
#[test]
fn a_plug_taken_off_keeps_its_heading_naming_the_plugs_row() {
    let tmp = Tmp::new("tagged-plug-off");
    let mut shell = tmp.sample_in(Mode::Headless, true, "105");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "select.set", json!({"ids": [BUS_LINE]}));
    done(
        &mut shell,
        "props.category",
        json!({"category": "more", "expanded": true}),
    );
    let (plug_a, plug_b) = ("connection/kind.bus.plug_a", "connection/kind.bus.plug_b");
    done(&mut shell, "props.row", json!({"to": plug_b}));
    done(&mut shell, "props.edit", json!({}));
    assert_eq!(
        shell.properties_row().as_deref(),
        Some("connection/kind.bus.plug_b.part")
    );
    done(
        &mut shell,
        "props.action",
        json!({"row": plug_a, "action": "clear"}),
    );
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, row) = find_row(sheet, plug_a).expect("the plug's heading stays");
    assert!(row.value == RowValue::Absent && row.actions.is_empty(), "{row:?}");
    assert!(find_row(sheet, &format!("{plug_a}.termination")).is_none());
    for (language, place) in [
        ("en", "the Plugs row, which opens the bus line's cable form"),
        (
            "nl",
            "de rij Stekkers, die het kabelformulier van de busleiding opent",
        ),
    ] {
        done(&mut shell, "view.language", json!({ "value": language }));
        done(&mut shell, "props.row", json!({"to": plug_a}));
        match shell.dispatch("props.edit", &json!({})) {
            Outcome::Failed { message } => assert!(message.contains(place), "{language}: {message}"),
            other => panic!("{language}: {other:?}"),
        }
    }
    assert!(strings::set_locale("en"));
    shell.shutdown();
}

/// A map under free keys is edited by its cells: an added row's cell is a row of its own, the map a heading.
#[test]
fn the_cells_of_a_map_are_rows_of_their_own() {
    let tmp = Tmp::new("tagged-cells");
    let mut shell = tmp.sample_in(Mode::Headless, true, "907");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "select.set", json!({"ids": []}));
    let block = (shell.property_grid().sheet().expect("907").sections.iter())
        .find(|x| x.kind == "report_block")
        .map(|x| x.targets[0].to_string())
        .expect("907's block");
    done(&mut shell, "select.set", json!({"ids": [block]}));
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {
            "kind": "report_block", "targets": [block], "path": "added_rows",
            "value": [{"cells": {"label": "X9"}}]
        }}),
    );
    let cell = "report_block/added_rows[0].cells.label";
    assert_eq!(shown(&shell, cell).map(|(_, j)| j), Some(json!("X9")));
    let sheet = shell.property_grid().sheet().expect("a sheet");
    let (_, map) = find_row(sheet, "report_block/added_rows[0].cells").expect("the map");
    assert!(
        !map.actions.contains(&ew_viewmodel::properties::RowAction::Edit),
        "a heading"
    );
    done(&mut shell, "props.set", json!({"row": cell, "value": "X8"}));
    assert_eq!(shown(&shell, cell).map(|(_, j)| j), Some(json!("X8")));

    shell.shutdown();
}

/// No editor opens on JSON text anywhere, and Edit is offered exactly where the editor opens: every row of every sheet of
/// the sample (the project's, each page's, each thing a person can select on its drawn and panel pages) that offers Edit
/// opens on words, and a row that does not offer it (a heading, a value that only the grid's other places set) opens no
/// editor (it says why, or a heading moves to its first member row), so the menu's entry and the editor are one decision.
#[test]
fn no_editor_opens_on_json_text() {
    use ew_viewmodel::properties::RowAction;
    use std::collections::BTreeSet;
    let tmp = Tmp::new("tagged-json-editors");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    let mut tried: BTreeSet<String> = BTreeSet::new();
    let (mut opened, mut refused) = (0, 0);
    let mut walk = |shell: &mut ShellModel| {
        let rows: Vec<(String, String, bool)> = shell
            .property_grid()
            .sheet()
            .map(|sheet| {
                sheet
                    .sections
                    .iter()
                    .flat_map(|x| x.rows.iter().map(move |r| (x, r)))
                    .map(|(x, r)| {
                        // One try per kind of row: the list items of a path are one.
                        let generic = format!("{}/{}", x.kind, r.path.split('[').next().unwrap_or(&r.path));
                        (
                            r.key.clone(),
                            generic,
                            r.actions.contains(&RowAction::Edit) || r.actions.contains(&RowAction::Override),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (key, generic, offered) in rows {
            if !tried.insert(format!("{generic} {offered}")) {
                continue;
            }
            let outcome = shell.dispatch("props.edit", &json!({ "row": key }));
            if !offered {
                // Enter on a heading moves to its first member row, and on a Potential row opens the potential's
                // Name: no editor opens on the row itself.
                let edit = shell.property_grid().edit().map(|e| e.row.clone());
                assert!(
                    !matches!(outcome, Outcome::Done) || edit.as_ref() != Some(&key),
                    "{key} offers no Edit but opens"
                );
                if edit.is_some() {
                    done(shell, "props.cancel", json!({}));
                }
                refused += 1;
                continue;
            }
            // A row that opens a dialog of its own, or whose record cannot take the edit now, may say so in words; it never
            // says that the action is not offered where the menu offers it.
            if !matches!(outcome, Outcome::Done) {
                assert!(
                    !format!("{outcome:?}").contains("reason-edit-"),
                    "{key} offers Edit and refuses it as not offered"
                );
                continue;
            }
            opened += 1;
            let buffer = shell
                .property_grid()
                .edit()
                .map(|e| e.buffer.clone())
                .unwrap_or_default();
            assert!(
                !buffer.starts_with(['{', '[', '"']),
                "{key} opens on JSON: {buffer}"
            );
            done(shell, "props.cancel", json!({}));
        }
    };
    done(&mut shell, "props.project", json!({}));
    walk(&mut shell);
    let folios: Vec<String> = shell.page_rows().iter().map(|r| r.folio.clone()).collect();
    for folio in folios {
        done(&mut shell, "page.goto", json!({ "folio": folio }));
        done(&mut shell, "select.set", json!({"ids": []}));
        walk(&mut shell);
        let mut ids: Vec<String> = shell
            .canvas()
            .map(|c| {
                let t = &c.page().tables;
                t.reps
                    .iter()
                    .map(|r| r.id.to_string())
                    .chain(t.connections.iter().map(|r| r.id.to_string()))
                    .chain(t.junctions.iter().map(|r| r.id.to_string()))
                    .chain(t.items.iter().map(|r| r.id.to_string()))
                    .chain(t.structure_boxes.iter().map(|r| r.id.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(panel) = shell.panel_tables() {
            ids.push(panel.surface.to_string());
            ids.extend(panel.carriers.iter().map(|c| c.id.to_string()));
            ids.extend(panel.placements.iter().map(|p| p.id.to_string()));
            ids.extend(panel.features.iter().map(|f| f.id.to_string()));
        }
        for id in ids {
            done(&mut shell, "select.set", json!({"ids": [id]}));
            walk(&mut shell);
        }
    }
    assert!(opened > 20 && refused > 5, "{opened} opened, {refused} refused");
    shell.shutdown();
}

/// A form the grid cannot make says where it is made, in either language: a connection's kind changed to Core or Bridge.
#[test]
fn a_form_the_grid_cannot_make_says_where_it_is_made() {
    let tmp = Tmp::new("tagged-elsewhere");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(
        &mut shell,
        "select.set",
        json!({"refs": ["wire:-X1011:L1/a -> -101Q1:1"]}),
    );
    for (language, word, place) in [
        ("en", "Core", "Connect cores… (Draw ▸ Connect)"),
        ("en", "Bridge", "Bridge terminals (Draw ▸ Connect)"),
        ("nl", "Bridge", "Klemmen bruggen (Tekenen ▸ Verbinden)"),
        ("nl", "Brug", "Klemmen bruggen (Tekenen ▸ Verbinden)"),
        ("nl", "Ader", "Aders verbinden… (Tekenen ▸ Verbinden)"),
    ] {
        done(&mut shell, "view.language", json!({ "value": language }));
        let typed = if word == "Ader" { "Kabelader" } else { word };
        match shell.dispatch("props.set", &json!({"row": "connection/kind", "value": typed})) {
            // The sentence is the window's language throughout: never the stored word of the form.
            Outcome::Failed { message } => assert!(
                message.contains(place) && !message.contains("\"bridge\"") && !message.contains("\"core\""),
                "{language}: {message}"
            ),
            other => panic!("{other:?}"),
        }
    }
    assert!(strings::set_locale("en"));
    shell.shutdown();
}

/// A person need not know a form exists: the choices offer every form that can be made. A form with a plain member puts
/// its word and a space in the editor, which stays open for the member; a rack slot is typed after its word.
#[test]
fn the_choices_offer_every_form_that_can_be_made() {
    let tmp = Tmp::new("tagged-offered");
    let mut shell = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut shell, "props.show", json!({"on": true}));
    done(&mut shell, "props.show_advanced", json!({"on": true}));
    done(&mut shell, "select.set", json!({"refs": ["tag:-201K1-Q1"]}));
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/tag.scheme", "value": "default"}),
    );
    done(&mut shell, "props.edit", json!({"row": "device/tag.scheme"}));
    let items: Vec<String> = shell
        .property_grid()
        .choices()
        .expect("choices")
        .items
        .iter()
        .map(|(t, _)| t.clone())
        .collect();
    assert_eq!(items, ["Default", "Named", "Child"]);
    let named = items.iter().position(|t| t == "Named").expect("Named");
    done(&mut shell, "props.choose", json!({"index": named}));
    assert_eq!(
        shell.property_grid().edit().map(|e| e.buffer.clone()),
        Some("Named ".to_owned())
    );
    // Enter on the word alone says that the value is missing, not that the word it offered is none of its choices.
    match shell.dispatch("props.commit", &json!({})) {
        Outcome::Failed { message } => assert!(message.contains("after the word"), "{message}"),
        other => panic!("{other:?}"),
    }
    done(&mut shell, "props.input", json!({"text": "Named page-based"}));
    done(&mut shell, "props.commit", json!({}));
    assert_eq!(
        shown(&shell, "device/tag.scheme").map(|(_, j)| j),
        Some(json!({"named": "page-based"}))
    );
    // The word chosen is held as a typed text: a click elsewhere gives it, and its refusal keeps it.
    done(
        &mut shell,
        "props.set",
        json!({"row": "device/tag.scheme", "value": "default"}),
    );
    done(&mut shell, "props.edit", json!({"row": "device/tag.scheme"}));
    done(&mut shell, "props.choose", json!({"index": named}));
    assert_eq!(shell.being_typed().map(|t| t.text.as_str()), Some("Named "));
    done(&mut shell, "select.set", json!({"refs": ["tag:-201K1"]}));
    assert_eq!(
        shell.texts_refused().map(|t| t.text.as_str()).collect::<Vec<_>>(),
        ["Named "]
    );
    shell.shutdown();
}

/// Every path a place of the grid names (`place_reasons`, in both languages) is one the window has: each step of it, in
/// parentheses or between arrows, and the name before the parentheses, is the text of a menu, a group, a button, a tool or
/// an action of the window. (A place
/// that gives no path, the canvas or a thing to delete, is no path.)
#[test]
fn every_path_a_place_names_is_one_the_window_has() {
    const KINDS: [&str; 6] = ["menu-", "group-", "bar-", "action-", "tool-", "pane-"];
    let mut checked = 0;
    for language in ["en", "nl"] {
        assert!(strings::set_locale(language));
        let names: Vec<&str> = KINDS
            .iter()
            .flat_map(|prefix| {
                strings::source_keys(prefix)
                    .into_iter()
                    .filter_map(move |rest| strings::lookup(&format!("{prefix}{rest}")))
            })
            .collect();
        for place in ew_viewmodel::ew_api::output::place_reasons() {
            let text = strings::render(&place);
            let arrow = " \u{25b8} ";
            // The steps, and whether each is the whole text of a name or only the end or start of a sentence's.
            let steps: Vec<(&str, bool, bool)> = match (text.rfind('('), text.rfind(')')) {
                // The name before the path is the button or the item at its end: a name of the window too.
                (Some(open), Some(close)) if open < close => std::iter::once(text[..open].trim())
                    .chain(text[open + 1..close].split(arrow))
                    .map(|s| (s, true, true))
                    .collect(),
                _ if text.contains(arrow) => {
                    let parts: Vec<&str> = text.split(arrow).collect();
                    let last = parts.len() - 1;
                    parts
                        .into_iter()
                        .enumerate()
                        .map(|(i, s)| (s, i > 0, i < last))
                        .collect()
                }
                _ => continue,
            };
            for (step, starts_whole, ends_whole) in steps {
                let ok = names.iter().any(|n| match (starts_whole, ends_whole) {
                    (true, true) => step == *n,
                    (true, false) => step.starts_with(n),
                    (false, true) => step.ends_with(n),
                    (false, false) => step.contains(n),
                });
                assert!(
                    ok,
                    "{language}: {}: `{step}` of `{text}` is no name in the window",
                    place.key()
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 0);
    assert!(strings::set_locale("en"));
}

/// No read-only reason names a command by its title alone: a title the palette does not list (the model's commands are
/// not actions of the window) tells a person nothing. Every command a reason names comes with the place in the window
/// that runs it (`every_path_a_place_names_is_one_the_window_has` holds that place to the window's names), or says in
/// words that the window has none.
#[test]
fn no_reason_names_a_command_by_its_title_alone() {
    use ew_viewmodel::ew_api::output::{EditRoute, FieldReadOnly};
    let mut checked = 0;
    for kind in catalogue_kinds().map(|k| k.name()) {
        let catalogue = field_catalogue(kind);
        for node in catalogue.iter().flat_map(|c| c.iter()) {
            if let EditRoute::ReadOnly(FieldReadOnly::Command { command, action }) = &node.route {
                assert!(action.is_some(), "{kind} {}: `{command}` has no place", node.path);
                checked += 1;
            }
        }
    }
    assert!(checked > 5, "{checked}");
}
