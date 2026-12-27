// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A function or location is renamed as its designation shows it: the sign before the name (`+FLE`), and the levels
//! above it (`+FLD+BOY`), are not part of the name, wherever it is typed.

use crate::common::{SAMPLE, Tmp, done, failed};
use ew_api::{AnyCommand, Session, StoreOptions};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The sample with a location `BOX` below `+FLD`, its Project structure shown as a table.
fn structure(tmp: &Tmp) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(
        &mut s,
        "structure.new",
        json!({"kind": "location", "designation": "BOX", "parent": "+FLD"}),
    );
    done(&mut s, "navigator.show", json!({"kind": "structure"}));
    done(
        &mut s,
        "navigator.table",
        json!({"kind": "structure", "on": true}),
    );
    s
}

/// The designations of the functions and locations, each with the key of its row.
fn nodes(s: &ShellModel) -> Vec<(String, String)> {
    let t = s.nav(NavKind::Structure).and_then(|n| n.table()).unwrap();
    (t.nodes.iter())
        .filter(|n| n.kinds == ["structure_node"])
        .map(|n| (n.cells[0].clone(), n.key.clone()))
        .collect()
}

fn row(s: &ShellModel, designation: &str) -> String {
    let rows = nodes(s);
    let found = rows.iter().find(|(d, _)| d == designation);
    found
        .unwrap_or_else(|| panic!("no {designation} in {rows:?}"))
        .1
        .clone()
}

/// Opens the designation's cell and types `text` in it.
fn type_in(s: &mut ShellModel, designation: &str, text: &str) {
    let row = row(s, designation);
    done(
        s,
        "table.edit",
        json!({"kind": "structure", "row": row, "column": "designation"}),
    );
    done(s, "table.input", json!({"kind": "structure", "text": text}));
}

#[test]
fn a_name_typed_in_the_table_is_what_stands_behind_the_sign() {
    let tmp = Tmp::new("structure-names-table");
    let mut s = structure(&tmp);
    for (from, typed, to) in [
        ("+FLD", "+FLE", "+FLE"),
        ("+FLD", "FLE", "+FLE"),
        ("+FLD", "+FLD.1", "+FLD.1"),
        ("=P01", "=A2", "=A2"),
        ("+FLD+BOX", "+FLD+BOY", "+FLD+BOY"),
        ("+FLD+BOX", "+BOY", "+FLD+BOY"),
        ("+FLD+BOX", "BOY", "+FLD+BOY"),
    ] {
        type_in(&mut s, from, typed);
        done(&mut s, "table.commit", json!({"kind": "structure"}));
        row(&s, to);
        done(&mut s, "edit.undo", json!({}));
    }
    // Another kind's sign, and a sign in the name, are refused as where a location is made.
    for (typed, why) in [
        (
            "++FLE",
            "“++FLE” starts with ++, the sign of Installation site. Location starts with +.",
        ),
        (
            "=FLE",
            "“=FLE” starts with =, the sign of Function. Location starts with +.",
        ),
        (
            "+A+B",
            "“+A+B” contains a second aspect sign +. Enter one designation.",
        ),
        ("+", "identifier is empty"),
    ] {
        type_in(&mut s, "+FLD", typed);
        assert_eq!(failed(&mut s, "table.commit", json!({"kind": "structure"})), why);
        done(&mut s, "ui.dismiss", json!({}));
        row(&s, "+FLD");
    }
    s.shutdown();
}

#[test]
fn a_name_is_read_alike_in_the_tree_in_properties_and_pasted() {
    let tmp = Tmp::new("structure-names-ways");
    let mut s = structure(&tmp);
    let key = row(&s, "+FLD");
    let column = json!({"kind": "structure", "row": key, "column": "designation"});
    for (way, before, params) in [
        (
            "navigator.rename",
            None,
            json!({"kind": "structure", "row": key, "text": "+FLE"}),
        ),
        (
            "props.set",
            Some(("navigator.select", json!({"kind": "structure", "keys": [key]}))),
            json!({"row": "structure_node/code", "value": "+FLE"}),
        ),
        (
            "table.paste",
            Some(("table.cell", column)),
            json!({"kind": "structure", "text": "+FLE\n"}),
        ),
    ] {
        done(&mut s, "props.show", json!({"on": true}));
        if let Some((action, params)) = before {
            done(&mut s, action, params);
        }
        done(&mut s, way, params);
        let now = nodes(&s);
        assert!(now.iter().any(|(d, _)| d == "+FLE"), "{way}: {now:?}");
        done(&mut s, "edit.undo", json!({}));
    }
    s.shutdown();
}

/// A name an import gave with a sign in it stays as it is, and one whose sign was doubled is put right by typing it.
#[test]
fn a_stored_name_that_holds_a_sign_is_kept_or_put_right() {
    for (stored, typed, shown) in [
        ("MA+UP", "MA+UP", "+MA+UP"),
        ("MA+UP", "+MA+UP", "+MA+UP"),
        ("+FLE", "+FLE", "+FLE"),
        ("+FLE", "FLE", "+FLE"),
    ] {
        let tmp = Tmp::new("structure-names-stored");
        let mut s = with_stored(&tmp, stored);
        let row = row(&s, &format!("+{stored}"));
        done(
            &mut s,
            "navigator.rename",
            json!({"kind": "structure", "row": row, "text": typed}),
        );
        let now = nodes(&s);
        assert!(now.iter().any(|(d, _)| d == shown), "{stored}, {typed}: {now:?}");
        s.shutdown();
    }
}

/// A project of the sample's records whose location `+FLD` is stored under the code `code`.
fn with_stored(tmp: &Tmp, code: &str) -> ShellModel {
    let (mut session, _) = Session::open_read_only(std::path::Path::new(SAMPLE), "test").unwrap();
    let nodes = session.structure_nodes(ew_api::Aspect::Location);
    let node = nodes.iter().find(|n| n.designation == "+FLD").unwrap().id;
    session
        .execute(&AnyCommand {
            name: "fields.set".into(),
            params: json!({"kind": "structure_node", "targets": [node], "path": "code", "value": code}),
        })
        .unwrap();
    let dir = tmp.0.join("stored.ew");
    let mut fresh = Session::new(session.world().model.clone(), Default::default());
    fresh.create(&dir, StoreOptions::new("test")).unwrap();
    fresh.close();
    let mut s = tmp.empty_shell(Mode::Headless);
    done(&mut s, "file.open", json!({ "dir": dir.to_string_lossy() }));
    done(&mut s, "navigator.show", json!({"kind": "structure"}));
    done(
        &mut s,
        "navigator.table",
        json!({"kind": "structure", "on": true}),
    );
    s
}
