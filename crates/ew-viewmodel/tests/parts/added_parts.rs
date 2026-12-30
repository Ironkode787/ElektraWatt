// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Added parts of a device at the window (doc 07 §5.11, doc 06 §3.3): an auxiliary block of one's own joined to the
//! sample's main switch by J, said beforehand and named after; Add part… with its right side and Place contact, which
//! arms a contact of the added part; Replace part…'s "Add it to … instead"; Remove part; and a piece's pin named in its
//! drawing. Every part here is made in Parts by the test, on a writable copy of the sample, folio 101.

use crate::common;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use common::{Tmp, at, done, state, tables};
use ew_api::output::TableRep;
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu, navigator_row_menu};
use ew_viewmodel::navigators::{NavKind, NavRole};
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
    let sheet = s.property_grid().sheet().expect("a sheet");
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
        ch.note
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .as_deref(),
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
    assert!(
        toast.contains("(NO contact 1.1-1.2)"),
        "the pins as the page prints them: {toast}"
    );
    // On the block's contact, Replace part… and the way to Parts act on the block, never the switch's part.
    done(&mut s, "select.set", json!({"ids": [after.id.to_string()]}));
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let replace = menu
        .iter()
        .find(|i| i.label == "Replace part…")
        .expect("Replace part… on the contact");
    assert_eq!(replace.params, json!({"use": 2}), "the block's use");
    done(&mut s, "parts.open", json!({}));
    let opened = (s.parts_place().and_then(|p| p.sheet.as_ref())).and_then(|o| {
        o.sheet
            .fields
            .iter()
            .find(|(k, _)| *k == "part_number")
            .map(|(_, v)| v.clone())
    });
    assert_eq!(opened.as_deref(), Some("AUX-N"));
    done(&mut s, "parts.back", json!({}));
    let uses = uses_of(&mut s, &after);
    assert!(
        holds(&uses, "EW-GEN-SW-3", true),
        "the switch keeps its own part: {uses:?}"
    );
    assert!(
        holds(&uses, "AUX-N", false),
        "the block is an added part: {uses:?}"
    );
    // The added part's number is shown, never typed.
    let sheet = s.property_grid().sheet().expect("a sheet");
    let (_, number) =
        ew_viewmodel::properties::find_row(sheet, "device/parts[2].added").expect("the block's number");
    assert!(number.actions.is_empty(), "{:?}", number.actions);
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
    done(&mut s, "part.search", json!({"row": idx + 1}));
    let words = s.part_replace_words(idx).expect("preview the changes");
    assert_eq!(words.add_instead, Some(format!("Add it to {tag} instead")));
    done(&mut s, "ui.dismiss", json!({}));
    // Add part…: a part made from there is added too, and its button says so.
    done(&mut s, "part.choose", json!({"add": true}));
    done(&mut s, "parts.new", json!({"start": "device"}));
    assert_eq!(
        s.parts_place().expect("Parts").save_label(),
        format!("Save and add to {tag}")
    );
    done(&mut s, "parts.back", json!({}));
    match s.dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => {
            assert_eq!(c.title(), format!("Add a part to {tag}"))
        }
        other => panic!("the part dialog: {other:?}"),
    }
    done(&mut s, "part.search", json!({"text": "MY-AUX", "fits": false}));
    let idx = offer(&s, "MY-AUX");
    done(&mut s, "part.search", json!({"row": idx + 1}));
    let adds = s.part_replace_words(idx).expect("what adding does").stands.1;
    assert!(
        adds.starts_with(&format!("{tag} keeps MY-K. MY-AUX is added.")),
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

/// Why the open part dialog greys part `number`, where it does.
fn greyed(s: &ShellModel, number: &str) -> Option<String> {
    let at = offer(s, number);
    match s.dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => (!c.offers[at].stands)
            .then(|| c.misfits[at].as_ref().map(ew_api::Text::english))
            .flatten(),
        other => panic!("the part dialog: {other:?}"),
    }
}

/// Replace part… on an added block, and Replace in this project… on its part, grey a block that has no pin for what is
/// wired on it, with the pin, as for a device's own part.
#[test]
fn a_block_without_the_pin_of_a_wired_contact_is_greyed_with_the_pin() {
    let tmp = Tmp::new("added-fit");
    let mut s = shell(&tmp);
    own_part(
        &mut s,
        "MY-K",
        &[("ew.fn.coil", "A1, A2"), ("ew.fn.contact-no", "13, 14")],
    );
    let contacts = |a, b| [("ew.fn.contact-no", a), ("ew.fn.contact-no", b)];
    own_part(&mut s, "MY-AUX", &contacts("53, 54", "83, 84"));
    own_part(&mut s, "MY-AUX2", &contacts("63, 64", "73, 74"));
    let coil = place_part(&mut s, "MY-K", (60, 30));
    add_block(&mut s, &coil);
    done(&mut s, "notifications.run", json!({"action": "place_contact"}));
    place_at(&mut s, (66, 30));
    done(&mut s, "ui.dismiss", json!({}));
    let contact = rep_at(&s, (66, 30)).expect("the placed contact");
    let end = |rep: &TableRep| {
        let cps = tables(&s).cps.clone();
        let c = cps.iter().rfind(|c| c.rep == rep.id).expect("its pins");
        (
            c.label.clone(),
            json!({"cp": {"function": c.function.to_string(), "idx": c.idx}}),
        )
    };
    let ((pin, a), (_, b)) = (end(&contact), end(&coil));
    let page = common::page_id(&s, "101");
    let draw = json!({"cmd": "connection.draw",
        "params": {"a": a, "b": b, "page": page, "kind": "wire"}});
    done(&mut s, "command.run", draw);
    let wired = pin.rsplit_once(':').expect("a pin").1;
    let why = format!("It has no pin {wired}");

    done(&mut s, "select.set", json!({"ids": [coil.id.to_string()]}));
    done(&mut s, "part.choose", json!({"use": 1}));
    done(&mut s, "part.search", json!({"text": "MY-AUX2", "fits": false}));
    let said = greyed(&s, "MY-AUX2").expect("Replace part… greys it");
    assert!(said.contains(&why), "{said}");
    done(&mut s, "ui.dismiss", json!({}));

    done(&mut s, "parts.open", json!({"part": "MY-AUX"}));
    done(&mut s, "part.replace", json!({}));
    done(&mut s, "part.search", json!({"text": "MY-AUX2", "fits": false}));
    let said = greyed(&s, "MY-AUX2").expect("Replace in this project… greys it");
    assert!(said.contains(&why), "{said}");
    s.shutdown();
}

/// The offer of part `number` in the open part dialog.
fn offer(s: &ShellModel, number: &str) -> usize {
    match s.dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => c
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
            let sheet = s.property_grid().sheet().expect("a sheet");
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

/// His contactor MY-K placed on folio 101, whose part names his block MY-AUX under Related parts, as a person enters it
/// on its sheet, with the block added by Add part…; his contactor MY-K2 names nothing. The coil's representation.
fn contactor_with_its_block(s: &mut ShellModel) -> TableRep {
    own_part(s, "MY-AUX", &[("ew.fn.contact-no", "53, 54")]);
    let contactor = [("ew.fn.coil", "A1, A2"), ("ew.fn.contact-no", "13, 14")];
    own_part(s, "MY-K", &contactor);
    own_part(s, "MY-K2", &contactor);
    done(s, "parts.open", json!({"part": "MY-K"}));
    done(s, "parts.row", json!({"table": "accessories"}));
    for (field, value) in [
        ("accessories[0].part", "MY-AUX"),
        ("accessories[0].qty", "1"),
        ("accessories[0].per", "unit"),
    ] {
        done(s, "parts.field", json!({"field": field, "value": value}));
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
    let coil = place_part(s, "MY-K", (60, 30));
    add_block(s, &coil);
    coil
}

/// Add part… of MY-AUX on the device `rep` draws.
fn add_block(s: &mut ShellModel, rep: &TableRep) {
    done(s, "select.set", json!({"ids": [rep.id.to_string()]}));
    done(s, "part.choose", json!({"add": true}));
    done(s, "part.search", json!({"text": "MY-AUX", "fits": false}));
    let idx = offer(s, "MY-AUX");
    done(s, "part.pick", json!({"index": idx + 1}));
}

/// Replace part… on his contactor, whose part names his block under Related parts, by a contactor of his own that does
/// not: the right side lists the block with Take off ticked and says why; cleared by its box, it says the block stays;
/// ticked again, Apply takes the block off with its contact in the same step, the toast says both, and one Undo brings
/// back the part and the block.
#[test]
fn replace_part_asks_about_the_block_and_takes_it_off_in_one_step() {
    let tmp = Tmp::new("added-replace");
    let mut s = shell(&tmp);
    let coil = contactor_with_its_block(&mut s);
    let tag = tag_of(&s, &coil);
    let before = uses_of(&mut s, &coil);
    assert!(holds(&before, "MY-AUX", false), "{before:?}");

    done(&mut s, "select.set", json!({"ids": [coil.id.to_string()]}));
    done(&mut s, "part.choose", json!({"use": 0}));
    done(&mut s, "part.search", json!({"text": "MY-K2", "fits": false}));
    let idx = offer(&s, "MY-K2");
    done(&mut s, "part.search", json!({"row": idx + 1}));
    let words = s.part_replace_words(idx).expect("preview the changes");
    let [row] = words.added.as_slice() else {
        panic!("the block's row: {:?}", words.added)
    };
    assert!(row.off && row.can, "{row:?}");
    assert!(
        row.line.starts_with("MY-AUX is removed with its ")
            && row.line.ends_with(
                "which is not drawn. It is listed under Related parts for MY-K, but not for MY-K2."
            ),
        "{}",
        row.line
    );
    done(
        &mut s,
        "part.search",
        json!({"take_off": "MY-AUX/MY-K", "off": false}),
    );
    let words = s.part_replace_words(idx).expect("preview the changes");
    assert!(!words.added[0].off, "cleared");
    assert!(
        words.added[0]
            .line
            .starts_with(&format!("MY-AUX stays on {tag}.")),
        "{}",
        words.added[0].line
    );
    // The device's own part has no row, so no box: refused in words, not ticked unseen.
    let refused = s.dispatch("part.search", &json!({"take_off": "MY-K", "off": true}));
    let Outcome::Refused { reason } = &refused else {
        panic!("refused: {refused:?}")
    };
    let said = ew_viewmodel::strings::render(reason);
    assert!(said.contains("“MY-K” is not listed under Added parts"), "{said}");
    let part = words.added[0].part.to_string();
    done(&mut s, "part.search", json!({"take_off": part, "off": true}));
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    let said = s.describe();
    assert!(
        said.contains(&format!("{tag} now has MY-K2.")) && said.contains("Removed MY-AUX."),
        "{said}"
    );
    let after = uses_of(&mut s, &coil);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(holds(&after, "MY-K2", true), "{after:?}");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(uses_of(&mut s, &coil), before, "one Undo brings back both");
    s.shutdown();
}

/// What follows is the dialog's plan, made anew where anything it reads has changed, and Apply commits that plan: Replace
/// part… on his contactor with one block, cancelled, a second block added, then the language set to Dutch, and Replace
/// part… again: the card counts both blocks in Dutch, and Apply takes off both. The window kept the first card (one
/// block, in English) and Apply took off what it did not name.
#[test]
fn the_replace_card_is_planned_anew_and_applies_what_it_says() {
    let tmp = Tmp::new("added-replace-anew");
    let mut s = shell(&tmp);
    let coil = contactor_with_its_block(&mut s);
    let open = |s: &mut ShellModel| -> Option<String> {
        done(s, "select.set", json!({"ids": [coil.id.to_string()]}));
        done(s, "part.choose", json!({"use": 0}));
        done(s, "part.search", json!({"text": "MY-K2", "fits": false}));
        let idx = offer(s, "MY-K2");
        done(s, "part.search", json!({"row": idx + 1}));
        let lead = s.part_replace_words(idx).expect("preview the changes").lead;
        lead.map(|l| {
            let lines: Vec<String> = l.lines.into_iter().map(|(words, _)| words).collect();
            lines.join("\n")
        })
    };
    let lead = open(&mut s).unwrap_or_default();
    assert!(lead.contains("1 added part is removed"), "{lead}");
    // A script reads the same list in the dialog's description: the change, then a line each.
    let said = s.describe();
    assert!(
        said.contains(" gets MY-K2\"\n  lead-line \"")
            && said.contains("  lead-line \"1 added part is removed\"\n"),
        "{said}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    add_block(&mut s, &coil);
    done(&mut s, "settings.set", json!({"key": "language", "value": "nl"}));
    let lead = open(&mut s).unwrap_or_default();
    assert!(
        lead.contains("2 toegevoegde artikelen worden verwijderd"),
        "{lead}"
    );
    let n = offer(&s, "MY-K2");
    done(&mut s, "part.pick", json!({"index": n + 1}));
    done(&mut s, "settings.set", json!({"key": "language", "value": "en"}));
    let after = uses_of(&mut s, &coil);
    assert_eq!(
        after.len(),
        1,
        "both blocks taken off, as the card said: {after:?}"
    );
    assert!(holds(&after, "MY-K2", true), "{after:?}");
    s.shutdown();
}

/// The lead's lines past its room fold into a last line that counts them, the unmarked ones only: every marked line shows
/// whatever the room. Its lines were one bold paragraph joined by semicolons.
#[test]
fn the_lead_folds_its_unmarked_lines_and_shows_every_marked_one() {
    use ew_viewmodel::shell::parts::part_dialog::Lead;
    let lead = Lead {
        change: "-102F1 gets EW-GEN-MCB-2".to_owned(),
        lines: [
            ("a", false),
            ("b", true),
            ("c", false),
            ("d", false),
            ("e", true),
            ("f", false),
        ]
        .map(|(w, m)| (w.to_owned(), m))
        .to_vec(),
    };
    let words =
        |shown: Vec<&(String, bool)>| -> Vec<String> { shown.into_iter().map(|(w, _)| w.clone()).collect() };
    let (all, folded) = lead.shown(6);
    assert_eq!(
        (words(all), folded),
        (["a", "b", "c", "d", "e", "f"].map(String::from).to_vec(), None)
    );
    let (shown, folded) = lead.shown(4);
    assert_eq!(words(shown), ["a", "b", "e"]);
    assert_eq!(folded.as_deref(), Some("and 3 more changes below"));
    let (shown, folded) = lead.shown(1);
    assert_eq!(words(shown), ["b", "e"]);
    assert_eq!(folded.as_deref(), Some("and 4 more changes below"));
}

/// Save of his contactor without the block under Related parts: the block already on the device stays, and the toast says
/// so with how many devices carry it and the way to take one off.
#[test]
fn save_of_a_part_that_no_longer_names_a_block_says_the_blocks_stay() {
    let tmp = Tmp::new("added-save-stays");
    let mut s = shell(&tmp);
    let coil = contactor_with_its_block(&mut s);
    done(&mut s, "parts.open", json!({"part": "MY-K"}));
    done(&mut s, "parts.row", json!({"table": "accessories", "remove": 1}));
    done(&mut s, "parts.save", json!({}));
    let said = s.describe();
    assert!(
        said.contains(
            "Added parts already on devices are not changed. 1 device has MY-AUX, which is no longer listed for MY-K. \
             Use Replace part… on a device to remove it."
        ),
        "{said}"
    );
    assert!(holds(&uses_of(&mut s, &coil), "MY-AUX", false), "the block stays");
    s.shutdown();
}

/// The part uses of the device `reference` names, as its Parts row holds them.
fn parts_json(s: &mut ShellModel, reference: &str) -> serde_json::Value {
    use ew_api::output::RowValue;
    done(s, "select.set", json!({"refs": [reference]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    match ew_viewmodel::properties::find_row(sheet, "device/parts").map(|(_, r)| &r.value) {
        Some(RowValue::One { json, .. }) => json.clone(),
        other => panic!("the Parts row of {reference}: {other:?}"),
    }
}

/// A selection of two devices whose uses differ names each device's uses as that device alone reads them, in the
/// window's language: the switch given its own part again as an added part reads "(toegevoegd artikel …)" in Dutch.
#[test]
fn a_selection_whose_uses_differ_names_each_device_in_the_windows_language() {
    use ew_api::output::RowValue;
    let tmp = Tmp::new("added-parts-varies");
    let mut s = shell(&tmp);
    let mut uses = parts_json(&mut s, &format!("tag:{SWITCH}"));
    let next = (uses.as_array().expect("its uses").iter())
        .filter_map(|u| u["added"].as_u64())
        .max()
        .unwrap_or(0)
        + 1;
    let mut added = uses[0].clone();
    added["added"] = json!(next);
    uses.as_array_mut().expect("its uses").push(added);
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": format!("tag:{SWITCH}")}],
            "path": "parts", "value": uses}}),
    );
    done(&mut s, "view.language", json!({"value": "nl"}));
    let parts_text = |s: &mut ShellModel, refs: &[&str]| -> RowValue {
        done(s, "select.set", json!({ "refs": refs }));
        let sheet = s.property_grid().sheet().expect("a sheet");
        let (_, row) = ew_viewmodel::properties::find_row(sheet, "device/parts").expect("the Parts row");
        row.value.clone()
    };
    let switch = format!("tag:{SWITCH}");
    let RowValue::One { text: alone, .. } = parts_text(&mut s, &[&switch]) else {
        panic!("one device reads one value")
    };
    assert!(
        alone.contains(&format!(" (toegevoegd artikel {next}) × 1")),
        "{alone}"
    );
    let RowValue::Varies { texts, .. } = parts_text(&mut s, &[&switch, "tag:-101F1"]) else {
        panic!("the two devices hold different uses")
    };
    assert!(texts.contains(&alone), "{texts:?}");
    done(&mut s, "view.language", json!({"value": "en"}));
    s.shutdown();
}

/// Replace part… on the Part row of use `index` of the device `reference`, picking part `number`.
fn replace_on_row(s: &mut ShellModel, reference: &str, index: usize, number: &str) -> Outcome {
    let idx = offer_on_row(s, reference, index, number);
    s.dispatch("part.pick", &json!({"index": idx + 1}))
}

/// Replace part… on the Part row of use `index` of the device `reference`, the dialog searching for part `number`: its
/// offer's index (0-based).
fn offer_on_row(s: &mut ShellModel, reference: &str, index: usize, number: &str) -> usize {
    done(s, "select.set", json!({"refs": [reference]}));
    let key = {
        let sheet = s.property_grid().sheet().expect("a sheet");
        let (_, row) = ew_viewmodel::properties::find_row(sheet, &format!("device/parts[{index}].part"))
            .expect("the use's Part row");
        row.key.clone()
    };
    let menu = s.row_menu(&key);
    let item = (menu.iter())
        .position(|i| ew_viewmodel::properties::menu_label(*i) == "Replace part…")
        .expect("Replace part… on the row");
    done(s, "props.row", json!({"to": key}));
    done(s, "props.row_menu", json!({}));
    done(s, "props.choose", json!({"index": item}));
    done(s, "part.search", json!({"text": number, "fits": false}));
    offer(s, number)
}

/// Replace part… on a row names its use by part and number (FT-2540): a device, a terminal and a cable, each given its
/// own part P, a block of one's own A as its own part too and A again as added part 1. Replace part… on the added row
/// with P changes that use alone, which keeps its number; on A's own row the dialog shows P as one that cannot stand
/// there, the device holding P as its own already, and picked it is refused in words, nothing changed.
#[test]
fn replace_part_on_a_row_changes_that_use_alone_on_every_kind_of_device() {
    let tmp = Tmp::new("added-replace-row");
    let mut s = shell(&tmp);
    own_part(&mut s, "AUX-N", &[("ew.fn.contact-no", "1, 2")]);
    // AUX-N added to the switch brings its copy into the project.
    done(&mut s, "select.set", json!({"refs": [format!("tag:{SWITCH}")]}));
    done(&mut s, "part.choose", json!({"add": true}));
    done(&mut s, "part.search", json!({"text": "AUX-N", "fits": false}));
    let idx = offer(&s, "AUX-N");
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    let block = parts_json(&mut s, &format!("tag:{SWITCH}"))[1].clone();
    assert_eq!(block["added"], json!(1), "{block}");
    let mut own_a = block.clone();
    own_a.as_object_mut().expect("a use").remove("added");
    let copy = |u: &serde_json::Value| u["part"]["copy"].clone();
    for (reference, p) in [
        (format!("tag:{SWITCH}"), "EW-GEN-SW-3"),
        ("tag:-X1011:L1".to_owned(), "EW-GEN-TRM-1"),
        ("tag:-101W1".to_owned(), "EW-GEN-CBL-17"),
    ] {
        let own = parts_json(&mut s, &reference)[0].clone();
        done(
            &mut s,
            "command.run",
            json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": reference}],
                "path": "parts", "value": [own, own_a, block]}}),
        );
        assert_eq!(
            replace_on_row(&mut s, &reference, 2, p),
            Outcome::Done,
            "{reference}"
        );
        let after = parts_json(&mut s, &reference);
        let uses: Vec<_> = (after.as_array().expect("a list").iter())
            .map(|u| (copy(u), u["added"].clone()))
            .collect();
        assert_eq!(
            uses,
            [
                (copy(&own), json!(null)),
                (copy(&own_a), json!(null)),
                (copy(&own), json!(1))
            ],
            "{reference}"
        );
        // On A's own row the dialog offers P as one that cannot stand there, with the reason; picked all the same, it
        // is refused naming the device and the part, never a parameter's item.
        let idx = offer_on_row(&mut s, &reference, 1, p);
        done(&mut s, "part.search", json!({"row": idx + 1}));
        let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = s.dialog() else {
            panic!("{reference}: the part dialog");
        };
        let why = c.misfit(idx).unwrap_or_default();
        assert!(
            !c.offers[idx].stands && why.contains("has it as its own part"),
            "{reference}: {why}"
        );
        let (stands, said) = s
            .part_replace_words(idx)
            .expect("why it cannot stand there")
            .stands;
        assert!(!stands && said.contains(&why), "{reference}: {said}");
        // Replace is greyed on that row with the same words, and not on a row that can stand there.
        let mut on_it = (**c).clone();
        on_it.cursor = Some(idx);
        let grey = |chooser| {
            let dialog = Dialog::Parts(PartsDialog::PartChoose(Box::new(chooser)));
            ew_viewmodel::dialogs::spec(&dialog, &s).primary
        };
        let button = grey(on_it.clone());
        assert_eq!(button.label, "Replace");
        assert_eq!(button.disabled.as_deref(), Some(said.as_str()), "{reference}");
        if let Some(fits) = (0..on_it.offers.len()).find(|i| on_it.offers[*i].stands) {
            on_it.cursor = Some(fits);
            assert_eq!(
                grey(on_it).disabled,
                None,
                "{reference}: a part that can stand there"
            );
        }
        // Enter or a double click on that row says the same; a script that names the part is refused by the command.
        match s.dispatch("part.pick", &json!({"index": idx + 1})) {
            Outcome::Refused { reason } => assert_eq!(reason.english(), said, "{reference}"),
            other => panic!("{reference}: a greyed row picked: {other:?}"),
        }
        match s.dispatch("part.pick", &json!({"part": copy(&own)})) {
            Outcome::Failed { message } => assert!(
                message.contains("as its own part") && !message.contains("item"),
                "{reference}: {message}"
            ),
            other => panic!("{reference}: P twice as its own: {other:?}"),
        }
        done(&mut s, "ui.dismiss", json!({}));
        assert_eq!(parts_json(&mut s, &reference), after, "{reference}");
    }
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

/// The Join chooser names the slot the join fills: a contactor of one's own with a free contact of its own (13-14, its
/// part's second entry) and one of an added block (53-54, the block's first): a contact without a part joined to it
/// takes 13-14, the slot its row names. A device's row says what the device is.
#[test]
fn the_join_chooser_names_the_slot_the_join_fills_and_what_a_device_is() {
    let tmp = Tmp::new("added-slot");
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
    done(&mut s, "part.choose", json!({"add": true}));
    done(&mut s, "part.search", json!({"text": "MY-AUX", "fits": false}));
    let idx = offer(&s, "MY-AUX");
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    done(&mut s, "select.set", json!({"ids": []}));
    done(&mut s, "place.pick", json!({"symbol": "ew.iec.contact-no@qet10"}));
    place_at(&mut s, (66, 30));
    done(&mut s, "ui.dismiss", json!({}));
    let contact = rep_at(&s, (66, 30)).expect("the contact");
    done(&mut s, "select.set", json!({"ids": [contact.id.to_string()]}));
    done(&mut s, "place.join", json!({}));
    let ch = s.chooser().expect("the Join chooser").clone();
    let row = ch.rows.iter().position(|r| r.name == tag).expect("the contactor");
    assert_eq!(ch.rows[row].kind, "slot 13-14");
    let switch = ch.rows.iter().find(|r| r.name == SWITCH).expect("the switch");
    assert_eq!(switch.kind, "Switch, 3 poles, manual actuator");
    done(&mut s, "chooser.choose", json!({"row": row}));
    let joined = rep_at(&s, (66, 30)).expect("the contact");
    assert_eq!(labels(&s, &joined), [format!("{tag}:13"), format!("{tag}:14")]);
    s.shutdown();
}

/// Choose part… on a switch drawn from its symbol and given a block (as an imported drawing has it) is the switch's own
/// part: the dialog is no "Add a part to …", and the switch takes its part beside the block.
#[test]
fn choose_part_on_a_device_with_only_an_added_part_gives_it_its_own() {
    let tmp = Tmp::new("added-own");
    let mut s = shell(&tmp);
    own_part(&mut s, "AUX-N", &[("ew.fn.contact-no", "1, 2")]);
    done(&mut s, "select.set", json!({"ids": []}));
    done(
        &mut s,
        "place.pick",
        json!({"symbol": "ew.iec.switch-3p-manual@qet10"}),
    );
    place_at(&mut s, (60, 30));
    done(&mut s, "ui.dismiss", json!({}));
    let switch = rep_at(&s, (60, 30)).expect("the switch");
    let tag = tag_of(&s, &switch);
    done(&mut s, "select.set", json!({"ids": [switch.id.to_string()]}));
    done(&mut s, "part.choose", json!({"add": true}));
    done(&mut s, "part.search", json!({"text": "AUX-N", "fits": false}));
    let idx = offer(&s, "AUX-N");
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    done(&mut s, "select.set", json!({"ids": [switch.id.to_string()]}));
    done(&mut s, "part.choose", json!({}));
    match s.dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => {
            assert!(!c.adds(), "Choose part… gives the device its own part");
            assert_eq!(c.title(), format!("A part for {tag}"));
        }
        other => panic!("the part dialog: {other:?}"),
    }
    done(
        &mut s,
        "part.search",
        json!({"text": "EW-GEN-SW-3", "fits": false}),
    );
    let idx = offer(&s, "EW-GEN-SW-3");
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    let uses = uses_of(&mut s, &switch);
    assert!(
        holds(&uses, "EW-GEN-SW-3", true) && holds(&uses, "AUX-N", false) && uses.len() == 2,
        "{uses:?}"
    );
    s.shutdown();
}

/// Add part… stands in the Devices navigator's row menu of a device, as on the page, and on no cable's row; Add to a
/// device… lists the devices that take a part, never a cable, a strip or a terminal, each with what it is.
#[test]
fn add_part_is_offered_where_a_device_takes_one() {
    let tmp = Tmp::new("added-where");
    let mut s = shell(&tmp);
    own_part(&mut s, "AUX-N", &[("ew.fn.contact-no", "1, 2")]);
    done(&mut s, "navigator.show", json!({"kind": "devices"}));
    let menu_of = |s: &ShellModel, label: &str| {
        let table = s
            .nav(NavKind::Devices)
            .and_then(|n| n.table())
            .expect("the Devices table")
            .clone();
        let node = (table.nodes.iter())
            .find(|n| n.role == NavRole::Device && n.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
            .clone();
        navigator_row_menu(s, NavKind::Devices, &node)
    };
    let add = |items: &[ew_viewmodel::actions::ActionItem]| items.iter().any(|i| i.label == "Add part…");
    assert!(add(&menu_of(&s, SWITCH)), "on the switch's row");
    assert!(!add(&menu_of(&s, "-101W1")), "never on a cable's row");
    done(&mut s, "parts.open", json!({"part": "AUX-N"}));
    done(&mut s, "part.add_to", json!({}));
    let rows = s.chooser().expect("the devices").rows.clone();
    let switch = rows
        .iter()
        .find(|r| r.name == SWITCH)
        .expect("the switch is listed");
    assert_eq!(switch.kind, "Switch, 3 poles, manual actuator");
    assert!(
        rows.iter()
            .all(|r| r.name != "-101W1" && !r.name.starts_with("-X")),
        "no cable, strip or terminal: {:?}",
        rows.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    s.shutdown();
}

/// A rename belongs to its pin through Save in Parts: the block's contact joined to the switch, its pins named 1.1 and
/// 1.2 and the second renamed X2; the block saved as a normally closed contact draws the contact anew, both names on
/// the same pins. The Add dialog's button reads Add.
#[test]
fn save_in_parts_keeps_a_rename_on_its_pin() {
    let tmp = Tmp::new("added-save");
    let mut s = shell(&tmp);
    own_part(&mut s, "AUX-N", &[("ew.fn.contact-no", "1, 2")]);
    // A part of a normally closed contact brings that function into the project, which the block's next version names.
    own_part(&mut s, "MY-NC", &[("ew.fn.contact-nc", "1, 2")]);
    done(&mut s, "select.set", json!({"refs": ["tag:-101Q1"]}));
    done(&mut s, "part.choose", json!({"add": true}));
    done(&mut s, "part.search", json!({"text": "AUX-N", "fits": false}));
    let idx = offer(&s, "AUX-N");
    match s.dialog() {
        Some(d) => {
            let spec = ew_viewmodel::dialogs::spec(d, &s);
            assert!(
                spec.buttons().iter().any(|b| b.label == "Add"),
                "the button reads Add"
            );
        }
        None => panic!("the Add dialog"),
    }
    done(&mut s, "part.pick", json!({"index": idx + 1}));
    done(&mut s, "notifications.run", json!({"action": "place_contact"}));
    place_at(&mut s, (66, 30));
    done(&mut s, "ui.dismiss", json!({}));
    let contact = rep_at(&s, (66, 30)).expect("the block's contact");
    done(&mut s, "select.set", json!({"ids": [contact.id.to_string()]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "function/derived.cp[1]", "value": "X2"}),
    );
    assert_eq!(
        labels(&s, &contact),
        [format!("{SWITCH}:1.1"), format!("{SWITCH}:X2")]
    );
    done(&mut s, "parts.open", json!({"part": "AUX-N"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "pieces[0].what", "value": "ew.fn.contact-nc"}),
    );
    done(&mut s, "parts.save", json!({"confirm": true}));
    done(&mut s, "parts.back", json!({}));
    assert_eq!(
        labels(&s, &contact),
        [format!("{SWITCH}:1.1"), format!("{SWITCH}:X2")]
    );
    // The contact follows its part's entry, now a normally closed contact.
    done(&mut s, "select.set", json!({"ids": [contact.id.to_string()]}));
    let sheet = s.property_grid().sheet().expect("a sheet");
    let follows =
        match ew_viewmodel::properties::find_row(sheet, "function/template_entry").map(|(_, r)| &r.value) {
            Some(ew_api::output::RowValue::One { text, .. }) => text.clone(),
            other => panic!("the Part function row: {other:?}"),
        };
    assert!(follows.starts_with("NC contact"), "{follows}");
    s.shutdown();
}
