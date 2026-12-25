// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The description of a part a person made from another (doc 07 §5.5): the words he typed are the part's one text, so
//! the order list of a project in the other language prints them too, never the words of the starter part it came from.

use crate::common::{Tmp, done};
use crate::parts_placed_as_made::{field, in_my_parts, place, project};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::ew_api::output::{ListFormat, RowExport, RowsOutput, list_output, workbook_dump};
use ew_viewmodel::shell::ShellModel;
use serde_json::{Value, json};

/// The starter contactor, and its description in the language nobody types here.
const STARTER: &str = "EW-GEN-CON-1";
const STARTER_DUTCH: &str = "Magneetschakelaar met drie hoofdcontacten";

/// The ways a part is started from the starter contactor.
const WAYS: [&str; 3] = ["Another like it", "Make my own from it", "New part like"];

/// The sheet of a new part started from the starter contactor by `way`, with its maker, its number and, where one is
/// given, a description; saved.
fn made(s: &mut ShellModel, way: &str, number: &str, description: Option<&str>) {
    if way == "New part like" {
        done(s, "parts.new", json!({"like": true}));
        done(s, "parts.open", json!({"part": STARTER}));
    } else {
        done(s, "parts.open", json!({"part": STARTER}));
        match way {
            "Another like it" => done(s, "parts.new", json!({"like": true})),
            _ => done(s, "parts.own", json!({})),
        }
    }
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    if let Some(d) = description {
        field(s, "description", d);
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
}

/// A description typed over the one of part `number`, and Save.
fn described(s: &mut ShellModel, number: &str, description: &str) {
    done(s, "parts.open", json!({ "part": number }));
    field(s, "description", description);
    done(s, "parts.save", json!({"confirm": true}));
    done(s, "parts.back", json!({}));
}

/// The project's order list as Export list… writes it, in the project's language as its page prints: the project in
/// Dutch; it is in English again after.
fn dutch_order_list(s: &mut ShellModel, tmp: &Tmp) -> String {
    let language = |s: &mut ShellModel, tag: &str| {
        let params = json!({"member": "languages", "value": {"source": tag}});
        done(
            s,
            "command.run",
            json!({"cmd": "project.settings.set", "params": params}),
        );
    };
    language(s, "nl-NL");
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").expect("the project");
    let list = list_output(
        &session.query(),
        &RowExport::Kind("order_list".to_owned()),
        None,
        &ListFormat::Xlsx(session.workbook_meta(None).date),
    );
    language(s, "en-GB");
    let RowsOutput::Xlsx(bytes) = list.expect("the order list").output else {
        panic!("a workbook")
    };
    workbook_dump(&bytes).expect("its sheet")
}

/// The row of `list` that names part `number`.
fn row<'l>(list: &'l str, number: &str) -> &'l str {
    (list.lines())
        .find(|l| l.split('\t').any(|c| c == number))
        .unwrap_or_else(|| panic!("no {number}: {list}"))
}

#[test]
fn a_description_typed_on_a_new_part_prints_in_every_language() {
    let tmp = Tmp::new("own-words-new");
    let mut s = project(&tmp);
    let mut placed = vec![
        STARTER.to_owned(),
        "WALK-PLAIN".to_owned(),
        "WALK-EMPTY".to_owned(),
    ];
    for (n, way) in WAYS.into_iter().enumerate() {
        let number = format!("WALK-{n}");
        made(&mut s, way, &number, Some(&format!("My contactor {n}")));
        placed.push(number);
    }
    // One whose description he leaves as it came, and one from an empty sheet.
    made(&mut s, "Another like it", "WALK-PLAIN", None);
    done(&mut s, "parts.new", json!({"start": "device"}));
    field(&mut s, "manufacturer", "Walk");
    field(&mut s, "part_number", "WALK-EMPTY");
    field(&mut s, "description", "My relay");
    done(&mut s, "parts.row", json!({"table": "pieces"}));
    field(&mut s, "pieces[0].what", "ew.fn.coil");
    field(&mut s, "pieces[0].pins", "A1, A2");
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    for (i, number) in placed.iter().enumerate() {
        let at = (10 + 10 * i as i64, 20);
        place(&mut s, "the Place tool", number, Some(0), at, false).expect("its coil");
    }
    let list = dutch_order_list(&mut s, &tmp);
    let mut wrong = Vec::new();
    for (n, way) in WAYS.into_iter().enumerate() {
        let row = row(&list, &format!("WALK-{n}"));
        if !row.contains(&format!("My contactor {n}")) {
            wrong.push(format!("{way}: {row}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(row(&list, "WALK-EMPTY").contains("My relay"), "{list}");
    for unchanged in [STARTER, "WALK-PLAIN"] {
        assert!(row(&list, unchanged).contains(STARTER_DUTCH), "{list}");
    }
    s.shutdown();
}

/// A part saved while it still held the starter's words, and one as a version before 0.5.0 saved it (his words in
/// English beside the starter's Dutch): opened they are as they were, and the Save at which a description is typed takes
/// the starter's words out, in My parts and in the project.
#[test]
fn a_description_typed_on_a_saved_part_takes_the_starters_words_out() {
    let tmp = Tmp::new("own-words-saved");
    let mut s = project(&tmp);
    made(&mut s, "Another like it", "WALK-SAVED", None);
    let held = in_my_parts(&tmp.0)["WALK-SAVED"]["description"].clone();
    let starter_dutch = held["nl"].as_str().expect("the starter's Dutch").to_owned();
    // The older part: a table with both languages gives it what that version left.
    let table = tmp.0.join("older.csv");
    std::fs::write(
        &table,
        format!(
            "manufacturer;part_number;like;description.en;description.nl\nWalk;WALK-OLD;{STARTER};My old contactor;{starter_dutch}\n"
        ),
    )
    .expect("the table");
    done(&mut s, "parts.import", json!({"path": table.to_string_lossy()}));
    for column in [
        "manufacturer",
        "part_number",
        "like",
        "description.en",
        "description.nl",
    ] {
        done(&mut s, "parts.map", json!({"column": column, "member": column}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    let older = json!({"en": "My old contactor", "nl": starter_dutch});
    assert_eq!(in_my_parts(&tmp.0)["WALK-OLD"]["description"], older);
    for (i, number) in ["WALK-SAVED", "WALK-OLD"].into_iter().enumerate() {
        let at = (10 + 20 * i as i64, 20);
        place(&mut s, "the Place tool", number, Some(0), at, false).expect("its coil");
    }
    // A Save of something else leaves the words alone: the part does not say whether he wants them.
    done(&mut s, "parts.open", json!({"part": "WALK-OLD"}));
    field(&mut s, "order_number", "O-1");
    done(&mut s, "parts.save", json!({"confirm": true}));
    done(&mut s, "parts.back", json!({}));
    let list = dutch_order_list(&mut s, &tmp);
    for number in ["WALK-SAVED", "WALK-OLD"] {
        assert!(row(&list, number).contains(STARTER_DUTCH), "{list}");
        described(&mut s, number, &format!("Mine, {number}"));
        let words: Value = in_my_parts(&tmp.0)[number]["description"].clone();
        assert_eq!(words, json!({"en": format!("Mine, {number}")}));
    }
    let list = dutch_order_list(&mut s, &tmp);
    for number in ["WALK-SAVED", "WALK-OLD"] {
        let row = row(&list, number);
        assert!(row.contains(&format!("Mine, {number}")), "{row}");
    }
    s.shutdown();
}
