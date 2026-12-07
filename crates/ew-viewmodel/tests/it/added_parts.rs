// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Added parts of a device at the window (doc 07 §5.11, doc 06 §3.3): an auxiliary block of one's own joined to the
//! sample's main switch by J, said beforehand and named after; Add part… with its right side and Place contact, which
//! arms a contact of the added part; Replace part…'s "Add it to … instead"; Remove part; and a piece's pin named in its
//! drawing. Every part here is made in Parts by the test, on a writable copy of the sample, folio 101.

use crate::common;

use common::{Tmp, at, done, state, tables};
use ew_api::output::TableRep;
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

/// The sample's main switch on folio 101 (its part EW-GEN-SW-3, pins 1 to 6).
const SWITCH: &str = "-101Q1";

fn shell(tmp: &Tmp) -> ShellModel {
    tmp.sample_in(Mode::Headless, true, "101")
}

/// A part of one's own made in Parts: its number and its pieces, each what it is and its pins.
fn own_part(s: &mut ShellModel, number: &str, pieces: &[(&str, &str)]) {
    done(s, "parts.open", json!({}));
    done(s, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", number)] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    for (i, (what, pins)) in pieces.iter().enumerate() {
        done(s, "parts.row", json!({"table": "pieces"}));
        done(
            s,
            "parts.field",
            json!({"field": format!("pieces[{i}].what"), "value": what}),
        );
        done(
            s,
            "parts.field",
            json!({"field": format!("pieces[{i}].pins"), "value": pins}),
        );
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
}

/// The sheet point of grid index `k` of folio 101 (its lower right area is empty).
fn grid(s: &ShellModel, k: (i64, i64)) -> (i64, i64) {
    let sn = &s.canvas().unwrap().page().snapper;
    sn.page_to_sheet((sn.page_of_index(k.0), sn.page_of_index(k.1)))
}

fn rep_at(s: &ShellModel, k: (i64, i64)) -> Option<TableRep> {
    let sn = &s.canvas().unwrap().page().snapper;
    let p = (sn.page_of_index(k.0), sn.page_of_index(k.1));
    tables(s).reps.iter().find(|r| r.pos == p).cloned()
}

fn place_at(s: &mut ShellModel, k: (i64, i64)) {
    let p = grid(s, k);
    done(s, "canvas.press", at(p, json!({"alt": true})));
    done(s, "canvas.release", at(p, json!({"alt": true})));
}

/// Places part `number` by its first piece at grid index `k`.
fn place_part(s: &mut ShellModel, number: &str, k: (i64, i64)) -> TableRep {
    done(s, "place.pick", json!({"part": number}));
    place_at(s, k);
    done(s, "ui.dismiss", json!({}));
    rep_at(s, k).unwrap_or_else(|| panic!("{number} placed"))
}

/// The labels of a representation's connection points (`-101Q1:1.1`).
fn labels(s: &ShellModel, rep: &TableRep) -> Vec<String> {
    tables(s)
        .cps
        .iter()
        .filter(|c| c.rep == rep.id)
        .map(|c| c.label.clone())
        .collect()
}

fn tag_of(s: &ShellModel, rep: &TableRep) -> String {
    labels(s, rep)[0].rsplit_once(':').unwrap().0.to_owned()
}

/// The part uses of the device `rep` draws, as Properties shows them: (its Part row's text, its added-part number).
fn uses_of(s: &mut ShellModel, rep: &TableRep) -> Vec<(String, Option<u64>)> {
    use ew_api::output::RowValue;
    done(s, "select.set", json!({"ids": [rep.id.to_string()]}));
    let sheet = s.properties().sheet().expect("a sheet");
    let find = |key: &str| ew_viewmodel::properties::find_row(sheet, key).map(|(_, r)| r.value.clone());
    let Some(RowValue::One { json, .. }) = find("device/parts") else {
        panic!("the Parts row")
    };
    (0..json.as_array().map_or(0, Vec::len))
        .map(|i| {
            let text = match find(&format!("device/parts[{i}].part")) {
                Some(RowValue::One { text, .. }) => text,
                other => panic!("part use {i}: {other:?}"),
            };
            (text, json[i]["added"].as_u64())
        })
        .collect()
}

/// Whether `uses` hold part `number` as the device's own (`own`) or as an added part.
fn holds(uses: &[(String, Option<u64>)], number: &str, own: bool) -> bool {
    uses.iter().any(|(t, a)| t.contains(number) && a.is_none() == own)
}

/// His case, from the page: a contact placed from his own block (pins 1 and 2) and joined by J to the main switch.
/// The chooser's note says beforehand that the block goes along; afterwards the contact prints the switch's tag and
/// pins 1.1 and 1.2, the switch keeps its own part and the block is its added part, and the toast says so.
#[test]
fn a_block_of_ones_own_joined_to_the_main_switch_is_said_before_and_after() {
    let tmp = Tmp::new("added-join");
    let mut s = shell(&tmp);
    own_part(&mut s, "AUX-N", &[("ew.fn.contact-no", "1, 2")]);
    let contact = place_part(&mut s, "AUX-N", (60, 30));
    let own = tag_of(&s, &contact);
    done(&mut s, "select.set", json!({"ids": [contact.id.to_string()]}));
    done(&mut s, "place.join", json!({}));
    let ch = s.chooser().expect("the Join chooser").clone();
    assert_eq!(
        ch.note.as_deref(),
        Some(format!("{own} and its part AUX-N become part of the device you choose.").as_str())
    );
    let row = ch
        .rows
        .iter()
        .position(|r| r.name == SWITCH)
        .expect("the switch is listed");
    done(&mut s, "chooser.choose", json!({"row": row}));
    let after = rep_at(&s, (60, 30)).expect("the contact stays where it was");
    assert_eq!(
        labels(&s, &after),
        [format!("{SWITCH}:1.1"), format!("{SWITCH}:1.2")]
    );
    let toast = state(&s)["toast"]["text"].as_str().unwrap_or_default().to_owned();
    assert!(
        toast.contains(&format!("AUX-N is now a part of {SWITCH}")),
        "{toast}"
    );
    assert!(toast.contains("are named 1.1 and 1.2"), "{toast}");
    let uses = uses_of(&mut s, &after);
    assert!(
        holds(&uses, "EW-GEN-SW-3", true),
        "the switch keeps its own part: {uses:?}"
    );
    assert!(
        holds(&uses, "AUX-N", false),
        "the block is an added part: {uses:?}"
    );
    s.shutdown();
}

/// From the device: Add part… on a contactor of one's own whose own part has a free contact. The dialog is headed
/// "Add a part to …" and its right side says what the device keeps and what the block brings; the toast's Place contact
/// arms a contact of the added block, never the contactor's own free contact. Replace part… offers the block, a part of
/// another kind, as "Add it to … instead" and shows no banner.
#[test]
fn add_part_says_what_follows_and_place_contact_arms_the_added_blocks_contact() {
    let tmp = Tmp::new("added-add");
    let mut s = shell(&tmp);
    own_part(
        &mut s,
        "MY-K",
        &[("ew.fn.coil", "A1, A2"), ("ew.fn.contact-no", "13, 14")],
    );
    own_part(
        &mut s,
        "MY-AUX",
        &[("ew.fn.contact-no", "53, 54"), ("ew.fn.contact-nc", "61, 62")],
    );
    let coil = place_part(&mut s, "MY-K", (60, 30));
    let tag = tag_of(&s, &coil);
    done(&mut s, "select.set", json!({"ids": [coil.id.to_string()]}));
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    assert!(menu.iter().any(|i| i.label == "Add part…"), "{menu:?}");
    // Replace part…: the block is of another kind; its row offers to add it instead, and no banner stands.
    done(&mut s, "part.choose", json!({"use": 0}));
    done(&mut s, "part.search", json!({"text": "MY-AUX", "fits": false}));
    let idx = offer(&s, "MY-AUX");
    let words = s.part_replace_words(idx).expect("what follows");
    assert_eq!(words.add_instead, Some(format!("Add it to {tag} instead")));
    done(&mut s, "ui.dismiss", json!({}));
    // Add part…
    done(&mut s, "part.choose", json!({"add": true}));
    match s.dialog() {
        Some(Dialog::PartChoose(c)) => assert_eq!(c.title(), format!("Add a part to {tag}")),
        other => panic!("the part dialog: {other:?}"),
    }
    done(&mut s, "part.search", json!({"text": "MY-AUX", "fits": false}));
    let idx = offer(&s, "MY-AUX");
    let adds = s.part_replace_words(idx).expect("what adding does").stands.1;
    assert!(
        adds.starts_with(&format!("{tag} keeps MY-K. MY-AUX is added;")),
        "{adds}"
    );
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    assert!(s.describe().contains("place_contact"), "{}", s.describe());
    done(&mut s, "notifications.run", json!({"action": "place_contact"}));
    place_at(&mut s, (66, 30));
    done(&mut s, "ui.dismiss", json!({}));
    let placed = rep_at(&s, (66, 30)).expect("the placed contact");
    let pins = labels(&s, &placed);
    assert!(
        pins == [format!("{tag}:53"), format!("{tag}:54")]
            || pins == [format!("{tag}:61"), format!("{tag}:62")],
        "a contact of the block, not 13-14: {pins:?}"
    );
    let uses = uses_of(&mut s, &coil);
    assert!(
        holds(&uses, "MY-K", true) && holds(&uses, "MY-AUX", false),
        "{uses:?}"
    );
    assert_eq!(uses.len(), 2, "{uses:?}");
    s.shutdown();
}

/// The offer of part `number` in the open part dialog.
fn offer(s: &ShellModel, number: &str) -> usize {
    match s.dialog() {
        Some(Dialog::PartChoose(c)) => c
            .offers
            .iter()
            .position(|o| o.part_number == number)
            .unwrap_or_else(|| panic!("{number} offered")),
        other => panic!("the part dialog: {other:?}"),
    }
}

/// Remove part on an added part's row: refused in words while one of its contacts is drawn; with it deleted, the block
/// goes with its free contacts.
#[test]
fn remove_part_takes_a_block_off_and_refuses_while_its_contact_is_drawn() {
    let tmp = Tmp::new("added-remove");
    let mut s = shell(&tmp);
    own_part(
        &mut s,
        "MY-K",
        &[("ew.fn.coil", "A1, A2"), ("ew.fn.contact-no", "13, 14")],
    );
    own_part(
        &mut s,
        "MY-AUX",
        &[("ew.fn.contact-no", "53, 54"), ("ew.fn.contact-nc", "61, 62")],
    );
    let coil = place_part(&mut s, "MY-K", (60, 30));
    done(&mut s, "select.set", json!({"ids": [coil.id.to_string()]}));
    done(&mut s, "part.choose", json!({"add": true}));
    done(&mut s, "part.search", json!({"text": "MY-AUX", "fits": false}));
    let idx = offer(&s, "MY-AUX");
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    done(&mut s, "notifications.run", json!({"action": "place_contact"}));
    place_at(&mut s, (66, 30));
    done(&mut s, "ui.dismiss", json!({}));
    let contact = rep_at(&s, (66, 30)).expect("the block's contact");
    let remove = |s: &mut ShellModel| -> Outcome {
        done(s, "select.set", json!({"ids": [coil.id.to_string()]}));
        let key = {
            let sheet = s.properties().sheet().expect("a sheet");
            let (_, row) =
                ew_viewmodel::properties::find_row(sheet, "device/parts[1].part").expect("the block's row");
            row.key.clone()
        };
        let items = s.row_menu(&key);
        let index = items
            .iter()
            .position(|i| ew_viewmodel::properties::menu_label(*i) == "Remove part")
            .expect("Remove part on the block's row");
        done(s, "props.row", json!({"to": key}));
        done(s, "props.row_menu", json!({}));
        s.dispatch("props.choose", &json!({"index": index}))
    };
    match remove(&mut s) {
        Outcome::Failed { message } => assert!(message.contains("are drawn at"), "{message}"),
        other => panic!("refused while drawn: {other:?}"),
    }
    done(&mut s, "select.set", json!({"ids": [contact.id.to_string()]}));
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(remove(&mut s), Outcome::Done);
    let uses = uses_of(&mut s, &coil);
    assert_eq!(uses.len(), 1, "{uses:?}");
    assert!(holds(&uses, "MY-K", true), "{uses:?}");
    s.shutdown();
}

/// A piece's drawing: a connection point's Name is the part's pin (Pins on the Part tab); the drawing's function stays
/// the starter's.
#[test]
fn a_pieces_pin_named_in_its_drawing_names_the_parts_pin() {
    let tmp = Tmp::new("added-piece-pin");
    let mut s = shell(&tmp);
    done(&mut s, "parts.open", json!({}));
    done(&mut s, "parts.new", json!({"start": "device"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "MY-AUX")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for (i, what, pins) in [
        (0, "ew.fn.contact-no", "53, 54"),
        (1, "ew.fn.contact-nc", "61, 62"),
    ] {
        done(&mut s, "parts.row", json!({"table": "pieces"}));
        done(
            &mut s,
            "parts.field",
            json!({"field": format!("pieces[{i}].what"), "value": what}),
        );
        done(
            &mut s,
            "parts.field",
            json!({"field": format!("pieces[{i}].pins"), "value": pins}),
        );
    }
    done(&mut s, "parts.draw", json!({"piece": 1, "from": "new"}));
    let function = s.symbol_editor().expect("the drawing").draft.function.clone();
    done(&mut s, "symbol.select", json!({"items": ["cp:0"]}));
    done(&mut s, "symbol.prop", json!({"key": "name", "value": "71"}));
    let editor = s.symbol_editor().expect("the drawing");
    assert_eq!(
        editor.draft.function, function,
        "the function stays the starter's"
    );
    assert!(editor.draft.function_ref.is_some());
    let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
    assert_eq!(open.sheet.pieces[1].pins, ["71", "62"]);
    s.shutdown();
}
