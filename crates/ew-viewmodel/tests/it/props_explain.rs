// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties explains itself: every row the grid shows for the sample's records has its explanation in
//! both shipped languages, and its label is a text of the program, not its path made into words.

use std::collections::BTreeSet;

use crate::common::{Tmp, done};
use ew_viewmodel::ew_api::output::{Provenance, field_catalogue, json_words};
use ew_viewmodel::ew_api::{Text, TextArg};
use ew_viewmodel::properties::{
    FieldType, LabelPath as _, PropRow, RowLabel, RowValue, SheetSection, is_derived, row_label,
};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use serde_json::json;

/// What the walk gathers: every row's `(kind, label path, label)`, the rows whose label is made from their path and the
/// rows of a tagged value, a tuple, a map or a technical value that show the stored value's raw words.
#[derive(Default)]
struct Rows {
    all: BTreeSet<(String, String, String)>,
    unworded: BTreeSet<String>,
    raw: BTreeSet<String>,
    keys: BTreeSet<String>,
}

/// The raw stored keys among the arguments of `text` and of the texts inside it: a word like `page-based` that no language
/// words (a scheme's name, a profile's key) where a text of the program belongs.
fn stored_keys(text: &Text, out: &mut Vec<String>) {
    let raw = |s: &str| {
        s.contains(['-', '_'])
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
            && s.starts_with(|c: char| c.is_ascii_lowercase())
    };
    for arg in text.args() {
        match arg {
            TextArg::Plain(s) if raw(s) => out.push(s.clone()),
            TextArg::Text(inner) => stored_keys(inner, out),
            _ => {}
        }
    }
}

/// The path with its list indices as `[]`, as the catalogue and the texts name a field.
fn generic(path: &str) -> String {
    let mut g = String::new();
    let mut skip = false;
    for c in path.chars() {
        match c {
            '[' => {
                skip = true;
                g.push_str("[]");
            }
            ']' => skip = false,
            _ if skip => {}
            _ => g.push(c),
        }
    }
    g
}

/// Whether a row may be named by a name that data holds ([`RowLabel::Stored`]): a field of the project's own, a
/// technical value, a member the schema does not list, or a list item named by what it holds. Every other row is a
/// field or a row the program names, whose label is a keyed text: its words are the program's, never its stored name.
fn open_set(section: &SheetSection, row: &PropRow) -> bool {
    if row.path.ends_with(']') || row.path.starts_with("own.") {
        return true;
    }
    if is_derived(row) {
        return row.path.starts_with("derived.tech.");
    }
    !field_catalogue(&section.kind).is_some_and(|c| c.iter().any(|s| s.path == generic(&row.path)))
}

/// Whether the label of `row` is a text of the program, in both languages, or a name of an open set made by the one
/// door for it: a field of the catalogue by the text its kind and path name, a derived or layout row by its own keyed
/// text, a name that data holds only in a row of an open set.
fn worded(section: &SheetSection, row: &PropRow) -> bool {
    match &row.label {
        RowLabel::Field => strings::field_label_texts(&section.kind, &row.path_for_label()).len() == 2,
        RowLabel::Words(words) => !words.is_bare() && strings::shipped_renders(words).len() == 2,
        RowLabel::Stored(name) => name.is_bare() && open_set(section, row),
    }
}

/// The rows of the sheet on show into `out`.
fn rows_on_show(s: &ShellModel, out: &mut Rows) {
    let Some(sheet) = s.properties().sheet() else {
        return;
    };
    for section in &sheet.sections {
        for row in &section.rows {
            let generic = generic(&row.path_for_label());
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
            let said = match &row.provenance {
                Provenance::Inherited { from: t }
                | Provenance::Derived { via: t }
                | Provenance::Overridden { note: t }
                | Provenance::Frozen { note: t } => Some(t),
                _ => None,
            };
            let mut keys = Vec::new();
            if let Some(t) = said {
                stored_keys(t, &mut keys);
            }
            for key in keys {
                out.keys.insert(format!("{} {generic}: {key}", section.kind));
            }
            out.all.insert((section.kind.clone(), generic, label));
        }
    }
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
        // A panel page's own records (its surface, rails and ducts, placements, holes) have rows the program makes.
        if let Some(panel) = s.panel_tables() {
            let ids: Vec<_> = [panel.surface]
                .into_iter()
                .chain(panel.carriers.iter().map(|c| c.id))
                .chain(panel.placements.iter().map(|p| p.id))
                .chain(panel.features.iter().map(|f| f.id))
                .collect();
            for id in ids {
                done(&mut s, "select.set", json!({"ids": [id.to_string()]}));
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
    let missing: Vec<String> = rows
        .all
        .iter()
        .filter(|(kind, path, _)| strings::field_helps(kind, path).len() != 2)
        .map(|(kind, path, label)| format!("{kind} {path} ({label})"))
        .collect();
    assert_eq!(
        missing,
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

/// A sheet is made once and worded where it is drawn: its labels, a catalogue field's, a derived row's and a layout
/// row's, read in the other language after a switch, with no row made again.
#[test]
fn a_language_switch_words_the_labels_of_the_rows_again() {
    let tmp = Tmp::new("props-labels-switch");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "select.set", json!({"refs": ["tag:-101F1"]}));
    let mut sheets = vec![s.properties().sheet().expect("a device's sheet").clone()];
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
        sheets.push(s.properties().sheet().expect("a placement's sheet").clone());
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
    assert!(matches!(rows[0].1.label, RowLabel::Field), "a catalogue row");
    assert!(matches!(rows[1].1.label, RowLabel::Words(_)), "a derived row");
    assert!(matches!(rows[2].1.label, RowLabel::Words(_)), "a layout row");
    let english = rows.map(|(sec, r)| row_label(sec, r));
    assert_eq!(english, ["Function text", "Tag", "Footprint"]);
    assert!(strings::set_locale("nl"));
    let dutch = rows.map(|(sec, r)| row_label(sec, r));
    assert!(strings::set_locale("en"));
    assert_eq!(dutch, ["Functietekst", "Kenmerk", "Voetafdruk"]);
}

/// The heading over one item of a list is the name a person gave the item (a party's), else the list's singular with
/// its number, never the list's plural: in both languages, with no row made again.
#[test]
fn a_list_item_is_headed_by_its_name_or_the_singular_of_its_list() {
    let tmp = Tmp::new("props-item-headings");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    done(&mut s, "props.project", json!({}));
    let sheet = s.properties().sheet().expect("the project's sheet").clone();
    let section = sheet
        .sections
        .iter()
        .find(|sec| sec.kind == "project")
        .expect("a project section");
    let party = section
        .rows
        .iter()
        .find(|r| r.path == "parties[0]")
        .expect("the sample's first party");
    // The sample's party is named: that name heads it, in the reader's language.
    let name = match &party.value {
        RowValue::One { json, .. } => json["name"].clone(),
        other => panic!("a party's value: {other:?}"),
    };
    assert!(
        matches!(&party.label, RowLabel::Stored(_)),
        "a named party is headed by its name"
    );
    let english = row_label(section, party);
    let named = match &name {
        serde_json::Value::String(only) => *only == english,
        serde_json::Value::Object(texts) => texts.values().any(|v| v.as_str() == Some(english.as_str())),
        _ => false,
    };
    assert!(named, "{english} is a name of {name}");
    // The same item without a name: the singular and its number, in each language.
    let mut unnamed = party.clone();
    unnamed.label = RowLabel::Field;
    assert_eq!(row_label(section, &unnamed), "Party 1");
    assert!(strings::set_locale("nl"));
    let dutch = row_label(section, &unnamed);
    assert!(strings::set_locale("en"));
    assert_eq!(dutch, "Partij 1");
}
