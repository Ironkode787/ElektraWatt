// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The description of a part a person made from another (doc 07 §5.5): the words he typed are the part's one text, so
//! the order list of a project in the other language prints them too, never the words of the starter part it came from.

use crate::common::{Tmp, done};
use crate::parts_placed_as_made::{field, in_my_parts, place, project, reps, sheet};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::ew_api::output::{ListFormat, RowExport, RowsOutput, list_output, workbook_dump};
use ew_viewmodel::shell::ShellModel;
use serde_json::{Value, json};

/// The starter contactor, and its description in the language nobody types here.
const STARTER: &str = "EW-GEN-CON-1";
const STARTER_DUTCH: &str = "Magneetschakelaar met drie hoofdcontacten";

/// The ways a part is started from the starter contactor.
const WAYS: [&str; 3] = ["Another like it", "Make my own from it", "New part like"];

/// The sheet of a new part started from the starter part `from` by `way`, with its maker, its number and, where one is
/// given, a description; saved.
fn made(s: &mut ShellModel, way: &str, number: &str, description: Option<&str>) {
    started(s, way, STARTER, number);
    if let Some(d) = description {
        field(s, "description", d);
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
}

/// The open sheet of a new part `number` started from the starter part `from` by `way`.
fn started(s: &mut ShellModel, way: &str, from: &str, number: &str) {
    if way == "New part like" {
        done(s, "parts.new", json!({"like": true}));
        done(s, "parts.open", json!({"part": from}));
    } else {
        done(s, "parts.open", json!({"part": from}));
        match way {
            "Another like it" => done(s, "parts.new", json!({"like": true})),
            _ => done(s, "parts.own", json!({})),
        }
    }
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
}

/// A description typed over the one of part `number`, and Save.
fn described(s: &mut ShellModel, number: &str, description: &str) {
    done(s, "parts.open", json!({ "part": number }));
    field(s, "description", description);
    done(s, "parts.save", json!({"confirm": true}));
    done(s, "parts.back", json!({}));
}

/// The order list of the project in Dutch.
fn dutch_order_list(s: &mut ShellModel, tmp: &Tmp) -> String {
    list_in(s, tmp, "order_list", "nl-NL")
}

/// The project's list `kind` as Export list… writes it, in the project's language as its page prints: the project in
/// `tag`; it is in English again after.
fn list_in(s: &mut ShellModel, tmp: &Tmp, kind: &str, tag: &str) -> String {
    let language = |s: &mut ShellModel, tag: &str| {
        let params = json!({"member": "languages", "value": {"source": tag}});
        done(
            s,
            "command.run",
            json!({"cmd": "project.settings.set", "params": params}),
        );
    };
    language(s, tag);
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.0.join("p.ew"), "test").expect("the project");
    let list = list_output(
        &session.query(),
        &RowExport::Kind(kind.to_owned()),
        None,
        &ListFormat::Xlsx(session.workbook_meta(None).date),
    );
    language(s, "en-GB");
    let RowsOutput::Xlsx(bytes) = list.expect("the list").output else {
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

/// A terminal of part `number` placed at `at`, in its blue form.
fn place_blue(s: &mut ShellModel, number: &str, at: (i64, i64)) {
    let before = reps(s);
    place(s, "Terminal…", number, None, at, true).expect("a terminal");
    let laid: Vec<String> = (reps(s).into_iter()).filter(|r| !before.contains(r)).collect();
    done(s, "select.set", json!({"ids": laid}));
    let blue = json!({"row": "device/derived.variant", "value": "BU"});
    done(s, "props.set", blue);
}

/// The blue form of a terminal of his own prints his words for the terminal and the name its sheet shows for the form, in
/// the document's language. A terminal as version 0.4.5 saved it (`fixtures/my-parts-0.4.5.ewlib`, made there from the
/// starter's) prints what its sheet shows for its blue form: the starter's words it was saved with, also after a Save of
/// something else; the words typed there, in every language; and emptied, his words and the name.
#[test]
fn a_variant_of_an_own_terminal_prints_his_words_and_its_name() {
    let tmp = Tmp::new("own-words-variant");
    let older = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/my-parts-0.4.5.ewlib");
    let mine = tmp.0.join("data/libraries/user-parts.ewlib");
    crate::common::copy_dir(std::path::Path::new(older), &mine);
    let mut s = project(&tmp);
    for (n, way) in WAYS.into_iter().enumerate() {
        started(&mut s, way, "EW-GEN-TRM-1", &format!("WALK-T{n}"));
        field(&mut s, "description", &format!("Terminal {n}, 10 mm²"));
        field(&mut s, "variants[0].part_number", &format!("WALK-T{n}-BU"));
        done(&mut s, "parts.save", json!({}));
        done(&mut s, "parts.back", json!({}));
        // A correction that leaves the description alone changes nothing of it.
        done(&mut s, "parts.open", json!({"part": format!("WALK-T{n}")}));
        field(&mut s, "order_number", &format!("O-{n}"));
        done(&mut s, "parts.save", json!({"confirm": true}));
        done(&mut s, "parts.back", json!({}));
        if n == 0 {
            done(&mut s, "strip.new", json!({"letter": "X"}));
        }
        place_blue(&mut s, &format!("WALK-T{n}"), (10 + 20 * n as i64, 20));
    }
    for kind in ["parts_list", "order_list"] {
        for (tag, name) in [("en-GB", "Blue"), ("nl-NL", "Blauw")] {
            let list = list_in(&mut s, &tmp, kind, tag);
            for (n, way) in WAYS.iter().enumerate() {
                let row = row(&list, &format!("WALK-T{n}-BU"));
                let words = format!("Terminal {n}, 10 mm², {name}");
                assert!(row.contains(&words), "{way} in {kind}, {tag}: {row}");
            }
        }
    }
    let at = (10 + 20 * WAYS.len() as i64, 20);
    place_blue(&mut s, "OLD-T10", at);
    let own = "variants[0].description";
    let starters = "Feed-through terminal, blue";
    let steps = [
        (None, starters, [starters, "Doorgangsklem, blauw"]),
        (
            Some(("order_number", "O-1")),
            starters,
            [starters, "Doorgangsklem, blauw"],
        ),
        (Some((own, "Blue, 10 mm²")), "Blue, 10 mm²", ["Blue, 10 mm²"; 2]),
        (
            Some((own, "")),
            "",
            ["Terminal 10 mm2, grey, Blue", "Doorgangsklem, Blauw"],
        ),
    ];
    for (typed, shown, printed) in steps {
        done(&mut s, "parts.open", json!({"part": "OLD-T10"}));
        if let Some((f, text)) = typed {
            field(&mut s, f, text);
            done(&mut s, "parts.save", json!({"confirm": true}));
        }
        assert_eq!(sheet(&s).text(own), shown, "{typed:?}");
        done(&mut s, "parts.back", json!({}));
        for (tag, words) in ["en-GB", "nl-NL"].into_iter().zip(printed) {
            let list = list_in(&mut s, &tmp, "parts_list", tag);
            let row = row(&list, "OLD-T10-BU");
            assert!(row.contains(words), "{typed:?} in {tag}: {row}");
        }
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
