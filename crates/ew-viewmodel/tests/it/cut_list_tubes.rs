// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cut list names every cabinet piece whole (doc 13 §9.3): the sample's page 201 copied to 211 and 221 by Copy
//! pages…, and every tube of all three pages given 500 mm at once in Properties, so that more than twenty cabinet
//! tubes share a part and a length (site tubes to another location are left out of cut lists); each stands on a row of
//! its own, named as its markers name it, one piece.

use crate::common::{Tmp, done};
use ew_api::Session;
use ew_api::output::{RowExport, row_export};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

/// The saved project's session.
fn saved(tmp: &Tmp, s: &mut ShellModel) -> Session {
    done(s, "file.save", json!({}));
    Session::open_read_only(&tmp.sample_copy(), "test").unwrap().0
}

#[test]
fn twenty_tubes_of_one_length_are_each_named_on_a_row_of_their_own() {
    let tmp = Tmp::new("cut-list-tubes");
    let mut s = tmp.sample_in(Mode::Headless, true, "201");
    for (offset, to) in [(10, "-211"), (20, "-221")] {
        done(
            &mut s,
            "pages.copy",
            json!({"pages": ["201"], "offset": offset, "rename": {"-201": to}}),
        );
        done(&mut s, "preview.apply", json!({}));
    }
    // Every fluid line of the project: the tubes of 201 and of its copies.
    let tubes: Vec<String> = {
        let session = saved(&tmp, &mut s);
        let q = session.query();
        q.connections()
            .iter()
            .filter(|(_, c)| {
                serde_json::to_value(&***c).unwrap()["kind"]
                    .get("fluid")
                    .is_some()
            })
            .map(|(id, _)| id.as_uuid().to_string())
            .collect()
    };
    assert!(tubes.len() >= 20, "{} tubes", tubes.len());
    done(&mut s, "select.set", json!({ "ids": tubes }));
    done(
        &mut s,
        "props.set",
        json!({"row": "connection/tube_length", "value": "500"}),
    );
    let session = saved(&tmp, &mut s);
    let cabinet_tubes = row_export(
        &session.query(),
        &RowExport::Kind("tube_cut_list".to_owned()),
        None,
    )
    .unwrap()
    .csv
    .lines()
    .filter(|l| l.starts_with("data,") && !l.contains("Order length"))
    .count();
    assert!(
        cabinet_tubes >= 20 && cabinet_tubes < tubes.len(),
        "{cabinet_tubes} cabinet tubes of {} fluid lines",
        tubes.len()
    );
    let csv = row_export(&session.query(), &RowExport::Kind("cut_list".to_owned()), None)
        .unwrap()
        .csv;
    // The Tubes group's rows: each one cabinet tube by its name in For (its tag), one piece of 530 mm (the sample's 15 mm
    // at each end); each part's pieces end with its Order length row.
    let (rows, order): (Vec<Vec<String>>, Vec<Vec<String>>) = csv
        .lines()
        .skip_while(|l| !l.starts_with("heading,Tubes,"))
        .skip(1)
        .take_while(|l| l.starts_with("data,"))
        .map(fields)
        .partition(|r| !r[3].starts_with("Order length"));
    assert!(!order.is_empty(), "{csv}");
    assert_eq!(rows.len(), cabinet_tubes, "{csv}");
    let mut names: Vec<&str> = rows.iter().map(|r| r[3].as_str()).collect();
    for row in &rows {
        assert!(
            !row[3].is_empty() && !row[3].contains(", "),
            "one tube by its tag: {row:?}"
        );
        assert_eq!((row[4].as_str(), row[5].as_str()), ("1", "530"), "{row:?}");
    }
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), cabinet_tubes, "every cabinet tube named once: {csv}");
}

/// The fields of a CSV line, a quoted field unquoted.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                out.last_mut().unwrap().push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}
