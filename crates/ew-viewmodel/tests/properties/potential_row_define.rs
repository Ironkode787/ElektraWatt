// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire's Potential row types the potential's name on the potential's own row of the same sheet: Enter, F2 or a
//! click is `props.edit`, defined or not; the topic Potential stands open while the potential has no type, or no voltage
//! where its conductor needs one (doc 08 §14.4 rule 8).

use crate::common::{Tmp, done, undefined};
use ew_viewmodel::properties::{Block, RowValue, face_of, find_row, lay_out};
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

/// Whether the topic Potential of the sheet on show stands open.
fn open(shell: &ShellModel) -> bool {
    let sheet = shell.property_grid().sheet().expect("the wire's sheet");
    lay_out(sheet, face_of(sheet), &shell.properties_toggled(), false, "")
        .into_iter()
        .any(|b| matches!(b, Block::Topic(t) if t.id == "potential" && t.open))
}

#[test]
fn a_wires_potential_row_types_the_potentials_name() {
    let tmp = Tmp::new("potential-row-define");
    let mut shell = undefined(&tmp);
    done(&mut shell, "page.goto", json!({"folio": "101"}));
    // A wire of a potential with neither a type nor a voltage.
    let wires: Vec<_> = {
        let tables = &shell.canvas().unwrap().page().tables;
        tables.connections.iter().map(|c| c.id).collect()
    };
    done(&mut shell, "props.show", json!({"on": true}));
    let untyped = wires.into_iter().find(|w| {
        done(&mut shell, "select.set", json!({"ids": [w.to_string()]}));
        let sheet = shell.property_grid().sheet().expect("the wire's sheet");
        ["ptype", "voltage"].into_iter().all(|row| {
            find_row(sheet, &format!("potential_def/{row}")).is_some_and(|(_, r)| r.value == RowValue::Absent)
        })
    });
    assert!(untyped.is_some(), "a wire without a type");
    let key = "connection/derived.potential";
    assert!(open(&shell), "no type yet");
    done(&mut shell, "props.edit", json!({ "row": key }));
    assert!(shell.palette().is_none(), "no form");
    let edit = shell.property_grid().edit().expect("the field").row.clone();
    assert_eq!(edit, "potential_def/name");
    done(&mut shell, "props.input", json!({"text": "24V-1"}));
    done(&mut shell, "props.commit", json!({}));
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "potential.define", "{}", last.params);
    assert_eq!(last.params["name"], "24V-1");
    for (row, text, still) in [("ptype", "L+", true), ("voltage", "24 V DC", false)] {
        done(
            &mut shell,
            "props.set",
            json!({"row": format!("potential_def/{row}"), "value": text}),
        );
        assert_eq!(open(&shell), still, "after its {row}");
    }
}
