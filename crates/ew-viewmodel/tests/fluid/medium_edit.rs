// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A medium that is made is changed in the window (doc 11 §7), on a copy of the sample whose air supply -201X1 gives
//! "Compressed air" at 6 bar: its pressure in the supply's Properties, its name, pressure and kind in the Medium table,
//! each kept with the medium's other values; and None in the supply's Medium row takes it off.

use crate::common::{Tmp, done, failed};

use ew_viewmodel::ew_api::output::TableEnd;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::properties::RowValue;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

fn sample(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    s
}

/// The text of the Properties row `key`; `None` where the sheet has no such row, empty where it has no value.
fn row(s: &ShellModel, key: &str) -> Option<String> {
    let sheet = s.property_grid().sheet().expect("a sheet");
    let mut rows = sheet.sections.iter().flat_map(|x| &x.rows);
    rows.find(|r| r.key == key).map(|r| match &r.value {
        RowValue::One { text, .. } => text.clone(),
        RowValue::Varies { .. } => "varies".to_owned(),
        RowValue::Absent => String::new(),
    })
}

/// The cells of column `column` of a table's rows.
fn cells(s: &mut ShellModel, kind: NavKind, column: &str) -> Vec<String> {
    done(s, "navigator.show", json!({"kind": kind.word(), "on": true}));
    let table = s.nav(kind).and_then(|n| n.table()).expect("the table");
    let at = table.columns.iter().position(|c| c.key == column).expect(column);
    let rows = table.nodes.iter().filter(|n| n.table_row);
    rows.map(|n| n.cells[at].clone()).collect()
}

/// Types `text` in the cell `column` of the first row of the Medium table.
fn type_in_table(s: &mut ShellModel, column: &str, text: &str) {
    done(s, "navigator.show", json!({"kind": "media", "on": true}));
    let table = s.nav(NavKind::Media).and_then(|n| n.table());
    let row = table.expect("the table").nodes[0].key.clone();
    done(
        s,
        "table.set",
        json!({"kind": "media", "rows": [row], "column": column, "value": text}),
    );
}

#[test]
fn the_pressure_of_a_supplys_medium_is_typed_in_its_properties() {
    let tmp = Tmp::new("medium-pressure");
    let mut s = sample(&tmp);
    assert_eq!(
        row(&s, "device/derived.medium").as_deref(),
        Some("Compressed air, 6 bar")
    );
    assert_eq!(row(&s, "medium/p_nom").as_deref(), Some("6"));
    assert!(
        crate::common::topic_keys(&s, None).contains(&"medium/p_nom".to_owned()),
        "beside its Medium row"
    );
    assert_eq!(
        row(&s, "medium/discipline").as_deref(),
        Some("Pneumatic"),
        "no dash"
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "medium/p_nom", "value": "5,5 bar"}),
    );
    assert_eq!(
        row(&s, "device/derived.medium").as_deref(),
        Some("Compressed air, 5.5 bar")
    );
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["5.5", "5.5"]);
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["6", "6"]);
}

#[test]
fn the_medium_table_changes_a_mediums_name_pressure_and_kind() {
    let tmp = Tmp::new("medium-table");
    let mut s = sample(&tmp);
    type_in_table(&mut s, "p_nom", "7");
    type_in_table(&mut s, "medium", "Machine air");
    assert_eq!(cells(&mut s, NavKind::Media, "medium"), ["Machine air"]);
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["7", "7"]);
    assert!(cells(&mut s, NavKind::Air, "consumer").contains(&"Machine air".to_owned()));
    // The kind is offered under Columns; a medium that is a liquid is no air supply.
    done(
        &mut s,
        "table.columns",
        json!({"kind": "media", "show": ["kind"]}),
    );
    type_in_table(&mut s, "kind", "Hydraulic");
    assert_eq!(cells(&mut s, NavKind::Media, "kind"), ["Hydraulic"]);
    assert_eq!(
        cells(&mut s, NavKind::Media, "p_nom"),
        ["7 bar"],
        "its other values stay"
    );
    // The cell takes what it prints, and refuses what is no pressure in words.
    type_in_table(&mut s, "p_nom", "6,5 bar");
    assert_eq!(cells(&mut s, NavKind::Media, "p_nom"), ["6.5 bar"]);
    done(&mut s, "select.set", json!({"refs": ["tag:-201X1"]}));
    let refused = failed(
        &mut s,
        "props.set",
        json!({"row": "medium/p_nom", "value": "high"}),
    );
    assert!(refused.contains("“high” is no pressure"), "{refused}");
    assert!(!cells(&mut s, NavKind::Air, "consumer").contains(&"Machine air".to_owned()));
}

#[test]
fn none_in_the_medium_row_takes_the_medium_off_the_supply() {
    let tmp = Tmp::new("medium-off");
    let mut s = sample(&tmp);
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    let choices = s.property_grid().choices().expect("the media").items.clone();
    let none = choices.iter().position(|(w, _)| w == "None").expect("None");
    done(&mut s, "props.choose", json!({ "index": none }));
    assert_eq!(row(&s, "device/derived.medium").as_deref(), Some(""));
    assert_eq!(row(&s, "medium/p_nom"), None);
    assert_eq!(cells(&mut s, NavKind::Actuators, "pressure"), ["—", "—"]);
    // The medium itself stays in the project, for the supply it belongs to.
    assert_eq!(cells(&mut s, NavKind::Media, "medium"), ["Compressed air"]);
    done(&mut s, "props.edit", json!({"row": "device/derived.medium"}));
    let choices = &s.property_grid().choices().expect("the media").items;
    assert!(!choices.iter().any(|(w, _)| w == "None"), "{choices:?}");

    // A tube whose medium comes through the valves has none of its own to take off.
    done(&mut s, "edit.undo", json!({}));
    let tube = {
        let tables = crate::common::tables(&s);
        let cylinder = (tables.reps.iter())
            .find(|r| r.symbol_key.contains("cylinder") && !r.symbol_key.contains("sensor"));
        let functions = cylinder.expect("a cylinder").functions.clone();
        let at = |e: &TableEnd| matches!(e, TableEnd::Cp { function, .. } if functions.contains(function));
        let line = tables.connections.iter().find(|c| at(&c.a) || at(&c.b));
        line.expect("its tube").id.to_string()
    };
    done(&mut s, "select.set", json!({ "ids": [tube] }));
    assert_eq!(
        row(&s, "connection/derived.medium").as_deref(),
        Some("Compressed air, 6 bar")
    );
    let off = json!({"row": "connection/derived.medium", "value": ""});
    let refused = failed(&mut s, "props.set", off);
    assert!(refused.starts_with("No medium is defined here"), "{refused}");
}
