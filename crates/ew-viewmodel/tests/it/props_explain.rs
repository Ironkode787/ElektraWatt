// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties explains itself: every row the grid shows for the sample's records has its explanation in
//! both shipped languages, and its label is a text of the program, not its path made into words.

use std::collections::BTreeSet;

use crate::common::{Tmp, done};
use ew_viewmodel::ew_api::output::json_words;
use ew_viewmodel::properties::{FieldType, LabelPath as _, PropRow, RowValue, SheetSection, row_label};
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
}

/// Whether the label of `row` is a text of the program, not its path made into words: a technical value's by its name
/// (never the stored key, which only a key of one's own reads as), a strip's accessory by the accessory's word, a row
/// that names itself (a pin, a solenoid, a person, a field of one's own) by its own words, any other by the text
/// `field_label` reads.
fn worded(section: &SheetSection, row: &PropRow) -> bool {
    if let Some(key) = row.key.strip_prefix("device/derived.tech.") {
        return row_label(section, row) != key;
    }
    let path = row.path_for_label();
    path.starts_with("derived.accessory.")
        || row_label(section, row) != strings::field_label(&section.kind, &path)
        || strings::field_label_texts(&section.kind, &path).len() == 2
}

/// The rows of the sheet on show into `out`; `explained` says whether each must have its explanation too (the rows of a
/// panel page's own records have labels, not yet explanations).
fn rows_on_show(s: &ShellModel, out: &mut Rows, explained: bool) {
    let Some(sheet) = s.properties().sheet() else {
        return;
    };
    for section in &sheet.sections {
        for row in &section.rows {
            let generic: String = {
                // One entry per list item kind, not per index.
                let mut g = String::new();
                let mut skip = false;
                for c in row.path_for_label().chars() {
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
            };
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
            if explained {
                out.all.insert((section.kind.clone(), generic, label));
            }
        }
    }
}

/// The project's sheet, every page's, and the sheet of everything a person can select on the sample's
/// drawn pages (its symbols, wires, junctions, texts and boxes) have an explanation for every row, in en-GB and in
/// nl-NL, and every row's label is a text of the program (its Dutch is checked with the texts: every key has one).
#[test]
fn every_row_of_the_sample_explains_itself_in_both_languages() {
    let tmp = Tmp::new("props-explain");
    let mut s = tmp.open_sample(false);
    done(&mut s, "props.show", json!({"on": true}));
    done(&mut s, "props.show_advanced", json!({"on": true}));
    let mut rows = Rows::default();
    done(&mut s, "props.project", json!({}));
    rows_on_show(&s, &mut rows, true);
    let folios: Vec<(String, bool)> = s
        .page_rows()
        .iter()
        .map(|r| (r.folio.clone(), r.generated))
        .collect();
    for (folio, generated) in folios {
        done(&mut s, "page.goto", json!({ "folio": folio }));
        done(&mut s, "select.set", json!({"ids": []}));
        rows_on_show(&s, &mut rows, true);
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
                rows_on_show(&s, &mut rows, false);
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
            rows_on_show(&s, &mut rows, true);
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
}
