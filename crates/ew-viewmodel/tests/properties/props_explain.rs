// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties explains itself: every row the grid shows for the sample's records has its explanation in
//! both shipped languages, and its label is a text of the program, not its path made into words.

use std::collections::BTreeSet;

use crate::common::{Tmp, done};
use ew_viewmodel::ew_api::output::{Provenance, field_catalogue, json_words};
use ew_viewmodel::ew_api::{Text, TextArg};
use ew_viewmodel::properties::{
    FieldType, LabelPath as _, PropRow, RowValue, SheetSection, is_derived, row_label,
};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use serde_json::json;

/// What the walk gathers: every row's `(kind, label path, label)`, the rows whose label is made from their path and the
/// rows of a tagged value, a tuple, a map or a technical value that show the stored value's raw words.
#[derive(Default)]
pub(crate) struct Rows {
    pub(crate) all: BTreeSet<(String, String, String)>,
    pub(crate) unworded: BTreeSet<String>,
    pub(crate) raw: BTreeSet<String>,
    pub(crate) keys: BTreeSet<String>,
    /// Every row's `(kind, path)`, to say that a walk reached what it is for.
    pub(crate) seen: BTreeSet<(String, String)>,
}

/// Whether `s` is a stored key or an identifier by what it is, not by its spelling: an identifier (a UUID), or a word
/// the program has a text for as a value of a closed set (`choice-<word>`: a circuit class, a scheme), which a person
/// reads in that text, never as it is stored; or a lower-case word joined by `-` or `_`, which no language writes.
fn stored_key(s: &str) -> bool {
    // An identifier, alone or inside a text ("<library>/<item> v1").
    let uuid = s.char_indices().any(|(at, _)| {
        s.get(at..at + 36).is_some_and(|w| {
            w.chars().enumerate().all(|(i, c)| match i {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
        })
    });
    let word = !s.is_empty()
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    let has_text = word && strings::lookup(&format!("choice-{}", s.replace('_', "-"))).is_some();
    uuid || has_text || (word && s.contains(['-', '_']))
}

/// The stored keys and identifiers among the arguments of `text` and of the texts inside it, which a text of the program
/// must have worded ([`stored_key`]).
fn stored_keys(text: &Text, out: &mut Vec<String>) {
    for arg in text.args() {
        match arg {
            TextArg::Plain(s) if stored_key(s) => out.push(s.clone()),
            TextArg::Text(inner) => stored_keys(inner, out),
            _ => {}
        }
    }
}

/// The text a provenance chip says its source by, if it has one.
fn said(p: &Provenance) -> Option<&Text> {
    match p {
        Provenance::Inherited { from: t }
        | Provenance::Derived { via: t }
        | Provenance::Overridden { note: t }
        | Provenance::Frozen { note: t }
        | Provenance::Library { item: t }
        | Provenance::Generated { block: t } => Some(t),
        _ => None,
    }
}

/// The path with its list indices as `[]`, as the catalogue and the texts name a field; a member name in brackets
/// (`[qet.titleblock]`) stays as it is.
fn generic(path: &str) -> String {
    let mut g = String::with_capacity(path.len());
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' && chars.peek().is_some_and(char::is_ascii_digit) {
            for d in chars.by_ref() {
                if d == ']' {
                    break;
                }
            }
            g.push_str("[]");
        } else {
            g.push(c);
        }
    }
    g
}

/// Whether the path `path` runs through a member under one of the program's own prefixes (`ew.`, `qet.`, `eplan.`: the
/// company's, an importer's), at any depth (`[qet.titleblock]`, `terminal.[qet.designation]`): a member name with a dot
/// is written in brackets.
fn program_member(path: &str) -> bool {
    path.split('[')
        .skip(1)
        .filter_map(|rest| rest.split_once(']').map(|(name, _)| name))
        .any(|name| ["ew.", "qet.", "eplan."].iter().any(|p| name.starts_with(p)))
}

/// Whether a row may be named by a name that data holds ([`RowLabel::stored`]), by what it is: a field of the project's
/// own, a technical value, a list item named by what it holds, or a member of free data that nobody in the program names.
/// A member the program names is no open set: one under its own prefixes (`ew.`, `qet.`, `eplan.`: the company's, an
/// importer's), one the schema does not list but the catalogue does, one a text of the program words. Every other row is a
/// field or a row the program names, whose label is a keyed text.
pub(crate) fn open_set(section: &SheetSection, row: &PropRow) -> bool {
    if program_member(&row.path) {
        return false;
    }
    if row.path.ends_with(']') || row.path.starts_with("own.") {
        return true;
    }
    if is_derived(row) {
        return row.path.starts_with("derived.tech.");
    }
    let listed =
        field_catalogue(&section.kind).is_some_and(|c| c.iter().any(|s| s.path == generic(&row.path)));
    !listed && strings::field_words(&section.kind, &generic(&row.path)).is_none()
}

/// Whether the label of `row` is a text of the program, in both languages, or a name of an open set made by the one
/// door for it: a field of the catalogue by the text its kind and path name, a derived or layout row by its own keyed
/// text, a name that data holds only in a row of an open set.
pub(crate) fn worded(section: &SheetSection, row: &PropRow) -> bool {
    let label = &row.label;
    match label.text() {
        None => strings::field_label_texts(&section.kind, &row.path_for_label()).len() == 2,
        Some(words) if label.is_words() => !words.is_bare() && strings::shipped_renders(words).len() == 2,
        Some(name) => name.is_bare() && open_set(section, row),
    }
}

/// The rows of the sheet on show into `out`.
fn rows_on_show(s: &ShellModel, out: &mut Rows) {
    if let Some(sheet) = s.property_grid().sheet() {
        rows_of_sheet(sheet, out);
    }
}

/// The rows of `sheet` into `out`: each row's label by its type, its explanation, its value and its chip's arguments.
pub(crate) fn rows_of_sheet(sheet: &ew_viewmodel::properties::PropertySheet, out: &mut Rows) {
    for section in &sheet.sections {
        for row in &section.rows {
            let generic = generic(&row.path_for_label());
            out.seen.insert((section.kind.clone(), row.path.clone()));
            let label = row_label(section, row);
            if !worded(section, row) {
                out.unworded
                    .insert(format!("{} {generic} ({label})", section.kind));
            }
            if let (
                FieldType::Variant(_)
                | FieldType::Tuple(_)
                | FieldType::Map(_)
                | FieldType::Either(_)
                | FieldType::Endpoint,
                RowValue::One { json, text },
            ) = (row.ty.inner(), &row.value)
                && (json.is_object() || json.is_string())
                && *text == json_words(json)
            {
                out.raw.insert(format!("{} {generic} = {text}", section.kind));
            }
            let mut keys = Vec::new();
            if let Some(t) = said(&row.provenance) {
                stored_keys(t, &mut keys);
            }
            for key in keys {
                out.keys.insert(format!("{} {generic}: {key}", section.kind));
            }
            out.all.insert((section.kind.clone(), generic, label));
        }
    }
}

/// The rows a walk reached that have no explanation in both shipped languages, as `<kind> <path> (<label>)`.
pub(crate) fn unexplained(rows: &Rows) -> Vec<String> {
    rows.all
        .iter()
        .filter(|(kind, path, _)| strings::field_helps(kind, path).len() != 2)
        .map(|(kind, path, label)| format!("{kind} {path} ({label})"))
        .collect()
}

/// The project's sheet, every page's, and the sheet of everything a person can select on the sample's
/// drawn pages (its symbols, wires, junctions, texts and boxes) and of its panel pages' records (surface, rails and
/// ducts, placements, holes) have an explanation for every row, in en-GB and in nl-NL, and every row's label is a
/// text of the program (its Dutch is checked with the texts: every key has one), and none says where its value comes from
/// by a stored key.
#[test]
fn every_row_of_the_sample_explains_itself_in_both_languages() {
    let tmp = Tmp::new("props-explain");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    let mut rows = Rows::default();
    done(&mut s, "props.project", json!({}));
    rows_on_show(&s, &mut rows);
    let folios: Vec<(String, bool)> = s
        .page_rows()
        .iter()
        .map(|r| (r.folio.clone(), r.generated))
        .collect();
    for (folio, generated) in folios {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        done(&mut s, "select.set", json!({"ids": []}));
        rows_on_show(&s, &mut rows);
        // A panel page's own records (its surface, rails and ducts, placements, holes) have rows the program makes; so
        // have several things of its face picked together (their Place: the centre they share, or what holds one).
        if let Some(panel) = s.panel_tables() {
            let carriers: Vec<String> = panel.carriers.iter().map(|c| c.id.to_string()).collect();
            let placements: Vec<String> = panel.placements.iter().map(|p| p.id.to_string()).collect();
            let features: Vec<String> = panel.features.iter().map(|f| f.id.to_string()).collect();
            let ones = std::iter::once(panel.surface.to_string())
                .chain(carriers.iter().cloned())
                .chain(placements.iter().cloned())
                .chain(features.iter().cloned())
                .map(|id| vec![id]);
            let several = [
                carriers.clone(),
                placements.clone(),
                features.clone(),
                [features.clone(), placements.clone()].concat(),
                [carriers.clone(), placements.clone()].concat(),
            ]
            .into_iter()
            .filter(|ids| ids.len() > 1);
            for ids in ones.chain(several).collect::<Vec<_>>() {
                done(&mut s, "select.set", json!({ "ids": ids }));
                rows_on_show(&s, &mut rows);
            }
        }
        if generated {
            continue;
        }
        let Some(tables) = s.canvas().map(|c| std::sync::Arc::clone(&c.page().tables)) else {
            continue;
        };
        let ids = tables
            .reps
            .iter()
            .map(|r| r.id)
            .chain(tables.connections.iter().map(|c| c.id))
            .chain(tables.junctions.iter().map(|j| j.id))
            .chain(tables.items.iter().map(|i| i.id))
            .chain(tables.structure_boxes.iter().map(|b| b.id));
        for id in ids {
            done(&mut s, "select.set", json!({"ids": [id.to_string()]}));
            rows_on_show(&s, &mut rows);
        }
    }
    // The cabinets and the spaces they stand in, which the Structure navigator picks: from the sample's layout files.
    let layout = std::path::Path::new(crate::common::SAMPLE).join("layout");
    let spaces: Vec<String> = std::fs::read_dir(&layout)
        .expect("the sample's layout files")
        .flatten()
        .filter_map(|file| std::fs::read_to_string(file.path()).ok())
        .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(&line).ok())
        .filter(|v| v["$k"] == "enclosure" || v["$k"] == "layout_space")
        .filter_map(|v| v["id"].as_str().map(str::to_owned))
        .collect();
    assert!(!spaces.is_empty(), "the sample has a cabinet");
    for id in spaces {
        done(&mut s, "select.set", json!({ "ids": [id] }));
        rows_on_show(&s, &mut rows);
    }
    for (kind, path) in [
        ("enclosure", "derived.position"),
        ("layout_space", "derived.name"),
        ("placement", "derived.place"),
    ] {
        assert!(
            rows.all.iter().any(|(k, p, _)| k == kind && p == path),
            "the walk reaches {kind} {path}"
        );
    }
    assert_eq!(
        unexplained(&rows),
        Vec::<String>::new(),
        "every row has an explanation in both languages"
    );
    assert_eq!(
        rows.unworded,
        BTreeSet::<String>::new(),
        "every row's label is a text"
    );
    assert_eq!(
        rows.raw,
        BTreeSet::<String>::new(),
        "no row shows a stored value as the words of its keys"
    );
    assert_eq!(
        rows.keys,
        BTreeSet::<String>::new(),
        "no row says where its value comes from by a stored key"
    );
}

/// A stored key or an identifier is one by what it is: a UUID, a word the program has a closed-set text for (a circuit
/// class, a scheme), a lower-case word joined by `-` or `_`; a tag, a folio, a number and a word of the program are not.
#[test]
fn a_stored_key_or_an_identifier_is_seen_by_what_it_is() {
    for key in [
        "page-based",
        "control",
        "rated_current",
        "019b76da-a801-7000-8000-000000000001",
        "019b76da-a801-7000-8000-000000000001/019b76da-a801-7000-8000-000000000002 v1",
    ] {
        assert!(stored_key(key), "{key}");
    }
    for word in [
        "Page-based",
        "-101F1",
        "102",
        "6 bar",
        "Compressed air",
        "V1.0",
        "",
    ] {
        assert!(!stored_key(word), "{word}");
    }
}

/// A member under the program's own prefixes is one at any depth of a row's path, so a stored name there is never an open
/// set; a list's index and a member of free data are not.
#[test]
fn a_program_member_is_one_at_any_depth() {
    for path in [
        "[qet.titleblock]",
        "terminal.[qet.designation]",
        "[eplan.part]",
        "[ew.company].notice",
    ] {
        assert!(program_member(path), "{path}");
    }
    for path in [
        "parties[3]",
        "own.[my.field]",
        "settings.size_profile",
        "[plugin.note]",
    ] {
        assert!(!program_member(path), "{path}");
    }
}

/// A sheet is made once and worded where it is drawn: its labels, a catalogue field's, a derived row's and a layout
/// row's, read in the other language after a switch, with no row made again.
#[test]
fn a_language_switch_words_the_labels_of_the_rows_again() {
    let tmp = Tmp::new("props-labels-switch");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let mut sheets = vec![s.property_grid().sheet().expect("a device's sheet").clone()];
    let folios: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    for folio in folios {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        let Some(panel) = s.panel_tables() else {
            continue;
        };
        let Some(placement) = panel.placements.first().map(|p| p.id) else {
            continue;
        };
        done(&mut s, "select.set", json!({"ids": [placement.to_string()]}));
        sheets.push(s.property_grid().sheet().expect("a placement's sheet").clone());
        break;
    }
    let row = |key: &str| {
        sheets
            .iter()
            .find_map(|sheet| {
                sheet
                    .sections
                    .iter()
                    .find_map(|sec| sec.rows.iter().find(|r| r.key == key).map(|r| (sec, r)))
            })
            .unwrap_or_else(|| panic!("a row {key}"))
    };
    // A catalogue row, a derived row and a layout row.
    let keys = [
        "device/function_text",
        "device/derived.tag",
        "placement/derived.footprint",
    ];
    let rows = keys.map(row);
    assert!(rows[0].1.label.is_field(), "a catalogue row");
    assert!(rows[1].1.label.is_words(), "a derived row");
    assert!(rows[2].1.label.is_words(), "a layout row");
    let english = rows.map(|(sec, r)| row_label(sec, r));
    assert_eq!(english, ["Function text", "Tag", "Footprint"]);
    assert!(strings::set_locale("nl"));
    let dutch = rows.map(|(sec, r)| row_label(sec, r));
    assert!(strings::set_locale("en"));
    assert_eq!(dutch, ["Functietekst", "Kenmerk", "Voetafdruk"]);
}

/// The heading over one item of a list is the name a person gave the item (a party's); a name two items of the list
/// hold is followed by the list's singular with the item's number, so that they read apart; an item without a name is
/// headed by that singular and number alone. Never the list's plural: in both languages, with no row made again.
#[test]
fn a_list_item_is_headed_by_its_name_or_the_singular_of_its_list() {
    let tmp = Tmp::new("props-item-headings");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "props.project", json!({}));
    let sheet = s.property_grid().sheet().expect("the project's sheet").clone();
    let section = sheet
        .sections
        .iter()
        .find(|sec| sec.kind == "project")
        .expect("a project section");
    // The sample's parties, each by the English of the name a person gave it.
    let parties: Vec<(&PropRow, String)> = section
        .rows
        .iter()
        .filter(|r| r.path.starts_with("parties[") && r.path.ends_with(']'))
        .map(|r| {
            let name = match &r.value {
                RowValue::One { json, .. } => match &json["name"] {
                    serde_json::Value::String(only) => only.clone(),
                    serde_json::Value::Object(texts) => texts
                        .get("en-GB")
                        .or_else(|| texts.values().next())
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_owned(),
                    _ => String::new(),
                },
                other => panic!("a party's value: {other:?}"),
            };
            (r, name)
        })
        .collect();
    let holders = |name: &str| parties.iter().filter(|(_, n)| n == name).count();
    let (unique, unique_name) = parties
        .iter()
        .find(|(_, n)| holders(n) == 1)
        .expect("a party of its own name");
    assert!(unique.label.is_stored() && !unique.label.is_shared());
    assert_eq!(
        row_label(section, unique),
        *unique_name,
        "a unique name stands alone"
    );
    let shared: Vec<&PropRow> = parties
        .iter()
        .filter(|(_, n)| holders(n) == 2)
        .map(|(r, _)| *r)
        .collect();
    let name = &parties
        .iter()
        .find(|(_, n)| holders(n) == 2)
        .expect("two parties of one name")
        .1;
    assert!(
        shared.iter().all(|r| r.label.is_shared()),
        "a shared name is marked so"
    );
    for (language, singular) in [("en", "Party"), ("nl", "Partij")] {
        assert!(strings::set_locale(language));
        let labels: Vec<String> = shared.iter().map(|r| row_label(section, r)).collect();
        assert!(
            labels
                .iter()
                .all(|l| l.starts_with(&format!("{name} ({singular} ")) && l.ends_with(')')),
            "{language}: {labels:?}"
        );
        assert_ne!(labels[0], labels[1], "{language}: the two read apart");
    }
    assert!(strings::set_locale("en"));
    // An item without a name, as the session emits it: a wire's route point, headed by its list's singular.
    let folios: Vec<String> = s
        .page_rows()
        .iter()
        .filter(|r| !r.generated)
        .map(|r| r.folio.clone())
        .collect();
    let mut point = None;
    'pages: for folio in folios {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        let Some(tables) = s.canvas().map(|c| std::sync::Arc::clone(&c.page().tables)) else {
            continue;
        };
        for c in &tables.connections {
            done(&mut s, "select.set", json!({"ids": [c.id.to_string()]}));
            let sheet = s.property_grid().sheet().expect("a wire's sheet");
            point = sheet.sections.iter().find_map(|sec| {
                sec.rows
                    .iter()
                    .find(|r| r.path == "route[0]")
                    .map(|r| (sec.clone(), r.clone()))
            });
            if point.is_some() {
                break 'pages;
            }
        }
    }
    let (sec, row) = point.expect("a wire with a route");
    assert!(
        row.label.is_field(),
        "an item without a name is headed by its field"
    );
    let english = row_label(&sec, &row);
    assert!(strings::set_locale("nl"));
    let dutch = row_label(&sec, &row);
    assert!(strings::set_locale("en"));
    assert_eq!([english, dutch], ["Point 1", "Punt 1"]);
}

/// The connection points of a bus symbol of two port functions, one section each, read as their field is named,
/// "Connection point 1" ("Aansluitpunt 1"); those of a symbol of one function read as its pins, "Pin 1".
#[test]
fn a_functions_connection_points_read_as_their_field_in_both_languages() {
    let tmp = Tmp::new("props-function-cps");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    let folios: Vec<String> = s.page_rows().iter().map(|r| r.folio.clone()).collect();
    // The connection point rows of each function section of a sheet.
    let cps = |sheet: &ew_viewmodel::properties::PropertySheet| -> Vec<Vec<(SheetSection, PropRow)>> {
        sheet
            .sections
            .iter()
            .filter(|sec| sec.kind == "function")
            .map(|sec| {
                sec.rows
                    .iter()
                    .filter(|r| r.path_for_label().starts_with("derived.cp["))
                    .map(|r| (sec.clone(), r.clone()))
                    .collect::<Vec<_>>()
            })
            .filter(|rows| !rows.is_empty())
            .collect()
    };
    let (mut ports, mut one) = (Vec::new(), Vec::new());
    'pages: for folio in folios {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        let Some(tables) = s.canvas().map(|c| std::sync::Arc::clone(&c.page().tables)) else {
            continue;
        };
        for rep in &tables.reps {
            done(&mut s, "select.set", json!({"ids": [rep.id.to_string()]}));
            let sections = s.property_grid().sheet().map(cps).unwrap_or_default();
            match sections.len() {
                0 => {}
                1 if one.is_empty() => one = sections.concat(),
                1 => {}
                _ if ports.is_empty() => ports = sections.concat(),
                _ => {}
            }
            if !ports.is_empty() && !one.is_empty() {
                break 'pages;
            }
        }
    }
    assert!(!ports.is_empty(), "the sample has a bus symbol of two ports");
    assert!(!one.is_empty(), "the sample has a symbol of one function");
    for (language, port, pin) in [
        ("en", "Connection point ", "Pin "),
        ("nl", "Aansluitpunt ", "Aansluitpunt "),
    ] {
        assert!(strings::set_locale(language));
        let labels = |rows: &[(SheetSection, PropRow)]| -> Vec<String> {
            rows.iter().map(|(sec, r)| row_label(sec, r)).collect()
        };
        let (ports, one) = (labels(&ports), labels(&one));
        assert!(ports.iter().all(|l| l.starts_with(port)), "{language}: {ports:?}");
        assert!(one.iter().all(|l| l.starts_with(pin)), "{language}: {one:?}");
    }
    assert!(strings::set_locale("en"));
}

/// A tag's chip names its numbering scheme in words: the profile's by its key's text, a scheme of the project's own
/// (the new-project wizard writes one, `page-based` too) by the name a person gave it, in the reader's language.
#[test]
fn a_tags_chip_names_its_numbering_scheme_by_its_words() {
    let tmp = Tmp::new("props-scheme-words");
    let mut s = tmp.open_sample(true);
    done(&mut s, "props.show", json!({"on": true}));
    let chip = |s: &mut ShellModel| -> Text {
        done(s, "select.set", json!({"refs": ["tag:-101F1"]}));
        let sheet = s.property_grid().sheet().expect("a device's sheet");
        let row = sheet
            .sections
            .iter()
            .flat_map(|sec| &sec.rows)
            .find(|r| r.key == "device/derived.tag")
            .expect("a tag row");
        said(&row.provenance).expect("a chip").clone()
    };
    let profile = chip(&mut s);
    let numbering = json!({"default": "page-based", "schemes": [{
        "key": "page-based",
        "format": "{page}{letter}{counter}",
        "name": {"en-GB": "By sheet", "nl-NL": "Per blad"},
    }]});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "project.settings.set", "params": {"member": "numbering", "value": numbering}}),
    );
    let own = chip(&mut s);
    for (language, words) in [
        (
            "en",
            ["numbering scheme “Page-based”", "numbering scheme “By sheet”"],
        ),
        (
            "nl",
            ["nummeringsschema “Per pagina”", "nummeringsschema “Per blad”"],
        ),
    ] {
        assert!(strings::set_locale(language));
        let got = [strings::render(&profile), strings::render(&own)];
        assert_eq!(got, words, "{language}");
    }
    assert!(strings::set_locale("en"));
}

/// A member of the project's settings that the program writes itself (the drawing settings, the frame defaults) is a field
/// with its words, in both languages, not the name it is stored by.
#[test]
fn the_settings_the_program_writes_read_in_words_in_both_languages() {
    let tmp = Tmp::new("props-settings-words");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "props.project", json!({}));
    let sheet = s.property_grid().sheet().expect("the project's sheet").clone();
    let section = sheet
        .sections
        .iter()
        .find(|sec| sec.kind == "project")
        .expect("a project section");
    let rows: Vec<&PropRow> = ["settings.drawing", "settings.frames"]
        .iter()
        .map(|path| {
            section
                .rows
                .iter()
                .find(|r| r.path == *path)
                .unwrap_or_else(|| panic!("the sample's {path}"))
        })
        .collect();
    for (language, words) in [("en", ["Drawing", "Frames"]), ("nl", ["Tekening", "Kaders"])] {
        assert!(strings::set_locale(language));
        let got: Vec<String> = rows.iter().map(|r| row_label(section, r)).collect();
        assert_eq!(got, words, "{language}");
    }
    assert!(strings::set_locale("en"));
}
