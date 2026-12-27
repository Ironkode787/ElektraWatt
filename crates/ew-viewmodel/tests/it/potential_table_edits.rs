// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An edit of a potential changes every definition it has, in the Potentials list as in Properties; an emptied Voltage
//! takes its AC or DC with it, however the cell was emptied.

use crate::common::{Tmp, cursor, done, grid_point, select_ids, tables};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// Draws a wire from pin `a` to pin `b`.
fn wire(s: &mut ShellModel, a: &str, b: &str) {
    done(s, "tool.wire", json!({}));
    for pin in [a, b] {
        done(s, "cursor.set", json!({"pin": pin}));
        done(s, "canvas.activate", json!({}));
    }
    done(s, "tool.select", json!({}));
}

/// A new project with one potential the person named `CTRL`, its Potentials list shown as a table. With `places` 2 it
/// was named in two places that a wire then joined, so that it has two definitions.
fn named(tmp: &Tmp, places: usize) -> ShellModel {
    let mut s = tmp.new_project_in(Mode::Gui, &[("101", "multi_line", "Power")]);
    for at in [(20, 20), (40, 20)] {
        let p = grid_point(&s, at);
        cursor(&mut s, p);
        done(&mut s, "tool.place", json!({}));
        done(&mut s, "place.pick", json!({"part": "EW-GEN-MCB-3"}));
        done(&mut s, "canvas.activate", json!({"alt": true}));
        done(&mut s, "tool.select", json!({}));
    }
    for pin in [2, 4].into_iter().take(places) {
        let (a, b) = (format!("-101F1:{pin}"), format!("-101F2:{pin}"));
        wire(&mut s, &a, &b);
        done(&mut s, "potential.show", json!({"at": a}));
        done(
            &mut s,
            "props.set",
            json!({"row": "potential_def/name", "value": "CTRL"}),
        );
    }
    if places == 2 {
        wire(&mut s, "-101F2:2", "-101F2:4");
    }
    done(&mut s, "navigator.show", json!({"kind": "potentials"}));
    done(&mut s, "navigator.table", json!({"kind": "potentials"}));
    s
}

/// Each definition of the saved project: its name, voltage, AC or DC and colour.
fn definitions(tmp: &Tmp, s: &mut ShellModel) -> Vec<Value> {
    done(s, "file.save", json!({}));
    let (session, _) =
        ew_api::Session::open_read_only(&tmp.0.join("new.ew"), "test").expect("the saved project");
    let q = session.query();
    q.potential_defs()
        .iter()
        .map(|(_, d)| {
            let d = json!(d);
            json!([d["name"], d["voltage"], d["env"]["ac_dc"], d["props"]["colour"]])
        })
        .collect()
}

/// The key of the potential's row and of the column labelled `column`.
fn cell(s: &ShellModel, name: &str, column: &str) -> (String, String) {
    let n = s.nav(NavKind::Potentials).expect("the Potentials list");
    let t = n.table().expect("its table");
    let row = (t.nodes.iter())
        .find(|n| n.parent.is_none() && n.label == name)
        .expect("the potential's row");
    let col = (t.columns.iter())
        .find(|c| c.label == column)
        .unwrap_or_else(|| panic!("no column {column}"));
    (row.key.clone(), col.key.clone())
}

/// Types `text` into the potential's cell and commits it.
fn type_into(s: &mut ShellModel, name: &str, column: &str, text: &str) {
    let (row, col) = cell(s, name, column);
    done(
        s,
        "table.edit",
        json!({"kind": "potentials", "row": row, "column": col}),
    );
    done(s, "table.input", json!({"kind": "potentials", "text": text}));
    done(s, "table.commit", json!({"kind": "potentials"}));
}

/// Every definition is `expected`, and there are two.
#[track_caller]
fn both(tmp: &Tmp, s: &mut ShellModel, expected: Value) {
    assert_eq!(definitions(tmp, s), [expected.clone(), expected]);
}

#[test]
fn the_table_and_the_list_change_every_definition_of_a_potential() {
    let tmp = Tmp::new("potential-two-defs");
    let mut s = named(&tmp, 2);
    both(&tmp, &mut s, json!(["CTRL", null, null, null]));
    type_into(&mut s, "CTRL", "Potential", "CTRL-2");
    both(&tmp, &mut s, json!(["CTRL-2", null, null, null]));
    type_into(&mut s, "CTRL-2", "Voltage", "24 V DC");
    both(&tmp, &mut s, json!(["CTRL-2", "24", "dc", null]));
    let (row, _) = cell(&s, "CTRL-2", "Potential");
    done(
        &mut s,
        "navigator.rename",
        json!({"kind": "potentials", "row": row, "text": "CTRL-3"}),
    );
    both(&tmp, &mut s, json!(["CTRL-3", "24", "dc", null]));
    // The colour, typed in Properties with the potential's row picked.
    let (row, _) = cell(&s, "CTRL-3", "Potential");
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "potentials", "keys": [row]}),
    );
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/props.colour", "value": "BU"}),
    );
    both(&tmp, &mut s, json!(["CTRL-3", "24", "dc", ["BU"]]));
    // One potential renamed is one name, however many definitions it has: with a wire of it selected, no card.
    let wire = tables(&s).connections.first().expect("a wire").id.to_string();
    select_ids(&mut s, &[wire]);
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/name", "value": "CTRL-4"}),
    );
    assert!(s.property_grid().card().is_none(), "no card");
    both(&tmp, &mut s, json!(["CTRL-4", "24", "dc", ["BU"]]));
    s.shutdown();
}

#[test]
fn an_emptied_voltage_takes_ac_or_dc_with_it_however_the_cell_was_emptied() {
    let tmp = Tmp::new("potential-emptied-voltage");
    let mut s = named(&tmp, 1);
    let empty = [json!(["CTRL", null, null, null])];
    type_into(&mut s, "CTRL", "Voltage", "230 V AC");
    type_into(&mut s, "CTRL", "Voltage", "");
    assert_eq!(definitions(&tmp, &mut s), empty, "typed");
    type_into(&mut s, "CTRL", "Voltage", "230 V AC");
    let (row, col) = cell(&s, "CTRL", "Voltage");
    done(
        &mut s,
        "table.cell",
        json!({"kind": "potentials", "row": row, "column": col}),
    );
    done(&mut s, "table.clear", json!({}));
    assert_eq!(definitions(&tmp, &mut s), empty, "Delete");
    // A name is not emptied, and Delete says that in the table's words.
    let (row, col) = cell(&s, "CTRL", "Potential");
    done(
        &mut s,
        "table.cell",
        json!({"kind": "potentials", "row": row, "column": col}),
    );
    done(&mut s, "table.clear", json!({}));
    let said = s.describe();
    assert!(said.contains("cannot be cleared"), "{said}");
    assert_eq!(definitions(&tmp, &mut s), empty, "the name stays");
    s.shutdown();
}

#[test]
fn deleting_a_potential_row_removes_every_definition_in_one_undo_step() {
    let tmp = Tmp::new("potential-delete-all-defs");
    let mut s = named(&tmp, 2);
    both(&tmp, &mut s, json!(["CTRL", null, null, null]));
    let (row, _) = cell(&s, "CTRL", "Potential");
    done(
        &mut s,
        "navigator.select",
        json!({"kind": "potentials", "keys": [row]}),
    );
    done(&mut s, "navigator.delete", json!({"kind": "potentials"}));
    assert!(s.property_grid().card().is_some(), "preview card opens");
    done(&mut s, "preview.apply", json!({}));
    assert!(
        definitions(&tmp, &mut s).is_empty(),
        "every definition of CTRL is gone"
    );
    let n = s.nav(NavKind::Potentials).expect("the Potentials list");
    let t = n.table().expect("its table");
    assert!(
        !t.nodes.iter().any(|n| n.parent.is_none() && n.label == "CTRL"),
        "the CTRL row is gone"
    );
    // One Undo step brings every definition back.
    done(&mut s, "edit.undo", json!({}));
    both(&tmp, &mut s, json!(["CTRL", null, null, null]));
    s.shutdown();
}

/// Opens the cell and leaves it with Enter as the window does: it gives the cell's text, typed in or not.
fn enter(s: &mut ShellModel, kind: NavKind, row: &str, column: &str, typed: Option<&str>) -> Outcome {
    let kind = kind.word();
    done(
        s,
        "table.edit",
        json!({"kind": kind, "row": row, "column": column}),
    );
    if let Some(text) = typed {
        done(s, "table.input", json!({"kind": kind, "text": text}));
    }
    let shown = (NavKind::ALL.into_iter())
        .find_map(|k| {
            s.nav(k)
                .filter(|_| k.word() == kind)?
                .table_mode()?
                .edit()
                .cloned()
        })
        .expect("the cell is open");
    s.dispatch(
        "table.commit",
        &json!({"kind": kind, "row": row, "column": column, "text": shown.buffer, "down": true}),
    )
}

/// What an edit leaves behind: the committed steps, the revision, what Undo takes back and what was said.
fn traces(s: &ShellModel) -> (usize, Option<u64>, usize) {
    (
        s.recorded_commands().len(),
        s.revision(),
        s.notifications().entries().count(),
    )
}

/// Enter on a cell nobody typed in writes nothing and says nothing, also where the cell shows what flows to a potential
/// without a definition; the text on show, typed, is written (doc 08 §14.4 rule 5).
#[test]
fn enter_writes_a_cell_only_where_something_was_typed() {
    let tmp = Tmp::new("potential-enter");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    for kind in ["connections", "potentials"] {
        done(&mut s, "navigator.show", json!({ "kind": kind }));
        done(&mut s, "navigator.table", json!({"kind": kind, "on": true}));
    }
    let name = "24V/102F1:2";
    let before = traces(&s);
    for column in ["Potential", "Type", "Voltage", "Colour"] {
        let (row, col) = cell(&s, name, column);
        let out = enter(&mut s, NavKind::Potentials, &row, &col, None);
        assert_eq!(out, Outcome::Done, "{column}");
        assert_eq!(traces(&s), before, "{column}: nothing written, nothing said");
        let mode = s.nav(NavKind::Potentials).and_then(|n| n.table_mode()).unwrap();
        assert!(mode.edit().is_none(), "{column}: the cell is closed");
    }
    // The type on show, typed.
    let (row, col) = cell(&s, name, "Type");
    assert_eq!(
        enter(&mut s, NavKind::Potentials, &row, &col, Some("L+")),
        Outcome::Done
    );
    let last = s.recorded_commands().last().expect("a step");
    assert_eq!(
        (last.cmd.as_str(), &last.params["ptype"]),
        ("potential.define", &json!("l_plus"))
    );
    done(&mut s, "edit.undo", json!({}));

    // An ordinary cell of another table: left alone, changed, emptied.
    let (row, col) = {
        let t = s.nav(NavKind::Connections).and_then(|n| n.table()).unwrap();
        let col = t.columns.iter().find(|c| c.label == "Colour").expect("Colour");
        let at = t.columns.iter().position(|c| c.key == col.key).unwrap();
        let row = (t.nodes.iter()).find(|n| n.table_row && n.cells[at] == "DBU");
        (row.expect("a dark blue wire").key.clone(), col.key.clone())
    };
    let before = traces(&s);
    assert_eq!(
        enter(&mut s, NavKind::Connections, &row, &col, None),
        Outcome::Done
    );
    assert_eq!(traces(&s), before, "a wire's colour: nothing written");
    for text in ["RD", ""] {
        let steps = s.recorded_commands().len();
        assert_eq!(
            enter(&mut s, NavKind::Connections, &row, &col, Some(text)),
            Outcome::Done
        );
        assert_eq!(s.recorded_commands().len(), steps + 1, "“{text}” is written");
    }
    s.shutdown();
}

/// Delete on a value that only flows to a defined potential changes nothing, and does not say that it set it.
#[test]
fn a_cell_that_changed_nothing_is_not_said_to_be_set() {
    let tmp = Tmp::new("potential-nothing-set");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(&mut s, "navigator.show", json!({"kind": "potentials"}));
    done(
        &mut s,
        "navigator.table",
        json!({"kind": "potentials", "on": true}),
    );
    let (row, col) = cell(&s, "1L1", "Voltage");
    let at = json!({"kind": "potentials", "row": row, "column": col});
    done(&mut s, "table.cell", at);
    let before = traces(&s);
    done(&mut s, "table.clear", json!({}));
    assert_eq!(traces(&s), before);
    s.shutdown();
}
