// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's description in several languages reads in the project's language, else English, else its first language
//! (`MlText::text_in`, doc 09 §4.7), wherever it shows: made-up tubes whose descriptions begin with Danish in tag order.

use crate::common;

use ew_api::Session;
use ew_ids::Uuid;
use serde_json::{Value, json};

/// A made-up tube of the person's own numbered `number`, copied from the starter `EW-GEN-TUB-6`, with `description`;
/// held by the project in the step that makes the project's language `language`. Its copy ID.
fn tube(s: &mut Session, number: &str, item: u128, description: Value, language: &str) -> Uuid {
    let copy = (s.library_parts().into_iter())
        .find(|c| c.item.part_number.as_str() == "EW-GEN-TUB-6")
        .expect("the starter tube");
    let mut doc = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d00);
    let item = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0d00 + item);
    let id: ew_ids::Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(id.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!(number);
    doc["description"] = description;
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    common::run_cmd(
        s,
        "project.settings.set",
        json!({"member": "languages", "value": {"source": language}, "copies": [doc]}),
    );
    id.as_uuid()
}

/// The descriptions of the held parts numbered `number`.
fn held(s: &Session, number: &str) -> Vec<Value> {
    let q = s.query();
    (q.parts().iter())
        .filter(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(_, c)| serde_json::to_value(&c.item.description).expect("JSON"))
        .collect()
}

/// Parts' card: in a Dutch project the Description field reads the Dutch, in a German project (a language the text
/// lacks) the English; a description typed in the Dutch project is written in Dutch, the other languages kept. Before,
/// the field read the first language, Danish, and a text typed replaced the Danish.
#[test]
fn the_parts_card_reads_and_writes_a_description_in_the_projects_language() {
    let mut s = crate::valve_count::project(2320);
    let description = json!({"da-DK": "Slange, dansk", "en-GB": "Tube", "nl-NL": "Slang"});
    let copy = tube(&mut s, "TU-MANY", 1, description, "de-DE");
    let field = |s: &Session| {
        s.part_draft(copy)
            .expect("its sheet")
            .text("description")
            .to_owned()
    };
    assert_eq!(field(&s), "Tube", "a German project: English");
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({"member": "languages", "value": {"source": "nl-NL"}}),
    );
    assert_eq!(field(&s), "Slang", "a Dutch project: Dutch");
    let mut sheet = s.part_draft(copy).expect("its sheet");
    s.set_draft_field(&mut sheet, "description", "Slang, blauw")
        .expect("typed");
    let edit = s.part_edit_plan(&sheet).expect("saved").command;
    let preview = s.preview(&edit).expect("previewed");
    s.commit(preview).expect("committed");
    // A copy of a library not installed is saved in place.
    let saved = json!({"da-DK": "Slange, dansk", "en-GB": "Tube", "nl-NL": "Slang, blauw"});
    assert!(held(&s, "TU-MANY").contains(&saved), "{:?}", held(&s, "TU-MANY"));
}

/// The offers when placing: a cable's or a tube's offer (`layout_part_offers`) reads the description in the project's
/// language, and the part's card of the device browser and of Part details, read in the window's language that the
/// text lacks (Dutch), reads its English. Before, both read the first language, Danish.
#[test]
fn the_offers_and_the_part_card_read_a_description_in_the_language_shown() {
    let mut s = crate::valve_count::project(2321);
    let dutch = json!({"da-DK": "Slange, dansk", "en-GB": "Tube", "nl-NL": "Slang"});
    let _ = tube(&mut s, "TU-MANY", 1, dutch, "nl-NL");
    let offered = (s.layout_part_offers("tube").into_iter())
        .find(|o| o.number == "TU-MANY")
        .expect("offered");
    assert_eq!(offered.description, "Slang");
    let no_dutch = json!({"da-DK": "Slange, dansk", "en-GB": "Tube"});
    let copy = tube(&mut s, "TU-NO-NL", 2, no_dutch, "nl-NL");
    let card = s.part_card(copy).expect("its card");
    assert_eq!(
        ew_api::catalogue().text_or_english(&card.description, "nl-NL"),
        "Tube"
    );
}

/// Where no project is open (Parts from the start page, the My parts set) the window's language stands in for the
/// project's: the session over the libraries alone reads a text of several languages in it.
#[test]
fn without_a_project_the_windows_language_stands_in() {
    let tag = |t: &str| t.parse::<ew_mltext::LangTag>().expect("a tag");
    let s = Session::libraries_only(ew_api::SessionOptions::default(), Some(tag("nl-NL")));
    let text = ew_mltext::MlText::from_langs([
        (tag("da-DK"), "Slange, dansk"),
        (tag("en-GB"), "Tube"),
        (tag("nl-NL"), "Slang"),
    ]);
    assert_eq!(ew_derive::printed_text(&s.query(), &text), "Slang");
}

/// A copy that a part's Save corrects in place keeps every other language, but one that is still a starter part's own
/// words: a copy saved before its description was typed (doc 07 §5.5).
#[test]
fn a_description_typed_takes_a_starters_words_out_of_a_saved_part() {
    let mut s = crate::valve_count::project(2322);
    let starter = (s.library_parts().into_iter())
        .find(|c| c.item.part_number.as_str() == "EW-GEN-TUB-6")
        .expect("the starter tube");
    let mut words = serde_json::to_value(&starter.item.description).expect("JSON");
    words["da"] = json!("Slange, dansk");
    let copy = tube(&mut s, "TU-OLD", 3, words, "nl-NL");
    let mut sheet = s.part_draft(copy).expect("its sheet");
    s.set_draft_field(&mut sheet, "description", "Slang, blauw")
        .expect("typed");
    let edit = s.part_edit_plan(&sheet).expect("saved").command;
    let preview = s.preview(&edit).expect("previewed");
    s.commit(preview).expect("committed");
    let saved = json!({"da": "Slange, dansk", "nl": "Slang, blauw"});
    assert!(held(&s, "TU-OLD").contains(&saved), "{:?}", held(&s, "TU-OLD"));
}
