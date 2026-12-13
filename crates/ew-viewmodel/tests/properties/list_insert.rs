// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Insert on a list of Properties (FT-2569): on every list the sample shows, it adds an item, opens the choice a new
//! item needs, or says in words why the list takes none; a person never reads a deserialiser's error.

use std::collections::BTreeMap;

use crate::common;

use common::{Tmp, done};
use ew_api::output::FieldNode;
use ew_viewmodel::properties::{FieldType, RowValue, item_default, item_needs_choice};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use ew_viewmodel::{key, strings};
use serde_json::{Value, json};

/// The records whose Properties the walk opens: the first of every kind, and of the devices one of each sort (a
/// terminal, a cable, a strip, a PLC card, a station, an assembly), as JSON lines of the sample's model.
fn walked(s: &ShellModel) -> Vec<(String, String)> {
    let world = s.world_for_tests().expect("a project");
    let lines = ew_commands::rows::model_lines(&world.model).expect("every record has a JSON form");
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    let mut out = Vec::new();
    for ((kind, _), line) in lines {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = v.get("id").and_then(Value::as_str) else {
            continue;
        };
        let kind = kind.to_string();
        let sort = match kind.as_str() {
            "device" => [
                "terminal",
                "cable",
                "strip",
                "plc_module",
                "plc_station",
                "assembly",
            ]
            .into_iter()
            .find(|a| v.get(*a).is_some())
            .unwrap_or("plain"),
            _ => "",
        };
        if first.insert(format!("{kind}/{sort}"), id.to_owned()).is_none() {
            out.push((kind, id.to_owned()));
        }
    }
    out
}

/// The editable list rows of the sheet on show and the number of items each holds.
fn lists(s: &ShellModel) -> Vec<(String, usize)> {
    let sheet = s.property_grid().sheet().expect("a sheet");
    sheet
        .sections
        .iter()
        .flat_map(|x| x.rows.iter())
        .filter(|r| matches!(r.ty.inner(), FieldType::List(_)) && !r.key.contains('['))
        .map(|r| {
            let n = match &r.value {
                RowValue::One { json, .. } => json.as_array().map_or(0, Vec::len),
                _ => 0,
            };
            (r.key.clone(), n)
        })
        .collect()
}

#[test]
fn insert_on_every_list_of_the_sample_adds_an_item_or_says_why() {
    let tmp = Tmp::new("props-list-insert-walk");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let mut added = Vec::new();
    let mut chose = Vec::new();
    for (kind, id) in walked(&s) {
        if s.dispatch("select.set", &json!({ "ids": [id] })) != Outcome::Done {
            continue;
        }
        let Some(sheet) = s.property_grid().sheet() else {
            continue;
        };
        if sheet.sections.is_empty() {
            continue;
        }
        for (row, before) in lists(&s) {
            let revision = s.revision();
            let add = json!({"row": row, "op": "add"});
            let out = s.dispatch("props.list", &add);
            match &out {
                Outcome::Done if s.revision() != revision => {
                    let after = lists(&s)
                        .into_iter()
                        .find(|(k, _)| *k == row)
                        .map_or(0, |(_, n)| n);
                    assert_eq!(after, before + 1, "{kind} {row}: one item more");
                    added.push(row.clone());
                    done(&mut s, "edit.undo", json!({}));
                }
                Outcome::Done => {
                    assert!(
                        s.dialog().is_some() || s.chooser().is_some(),
                        "{kind} {row}: a choice opens"
                    );
                    chose.push(row.clone());
                    done(&mut s, "ui.dismiss", json!({}));
                }
                Outcome::Failed { message } => {
                    // The row's own refusal: where it is changed, or that the program sets it, in either language.
                    assert!(names_its_place(message), "{kind} {row}: {message}");
                    assert!(strings::set_locale("nl"));
                    let nl = s.dispatch("props.list", &add);
                    let dutch =
                        matches!(&nl, Outcome::Failed { message: m } if m != message && names_its_place(m));
                    assert!(strings::set_locale("en"));
                    assert!(dutch, "{kind} {row}: in Dutch: {nl:?}");
                }
                other => assert!(
                    [
                        key!("reason-list-part-no-further"),
                        key!("reason-list-item-needs-choice")
                    ]
                    .into_iter()
                    .any(|k| *other == Outcome::refused(k)),
                    "{kind} {row}: {other:?}"
                ),
            }
        }
    }
    // The row's case: a device's parts list opens the part chooser its Add part… opens. (No other list of the sample
    // takes Insert: each is set in a place of its own, which its refusal names; what a new item needs is
    // `a_new_item_needs_a_choice_only_where_it_has_no_default`.)
    assert!(
        chose.iter().any(|r| r == "device/parts"),
        "added {added:?}, chose {chose:?}"
    );
}

/// A refusal of Properties that names where its row is changed (`This row is changed with …`) or that the program sets
/// it, in the window's language.
fn names_its_place(message: &str) -> bool {
    let action = strings::format(key!("props-refused-action"), &["\u{1}"]);
    let (head, tail) = action.split_once('\u{1}').expect("the place");
    message == strings::text(key!("props-refused-no-command"))
        || (message.len() > head.len() + tail.len() && message.starts_with(head) && message.ends_with(tail))
}

/// What a new item needs (FT-2569): a text, or a group of members with a default, takes its default; a link, or a group
/// with a link it must have, needs a choice Insert cannot make; a link it may leave out is left out.
#[test]
fn a_new_item_needs_a_choice_only_where_it_has_no_default() {
    let link = || FieldType::Link { kind: "part".into() };
    let group = |part: FieldType| {
        FieldType::Group(vec![
            FieldNode {
                name: "note".into(),
                ty: FieldType::Text,
            },
            FieldNode {
                name: "part".into(),
                ty: part,
            },
        ])
    };
    assert!(!item_needs_choice(&FieldType::Text));
    assert!(item_needs_choice(&link()));
    assert!(item_needs_choice(&group(link())));
    let optional = group(FieldType::Optional(Box::new(link())));
    assert!(!item_needs_choice(&optional));
    assert_eq!(item_default(&optional), json!({"note": ""}));
}
