// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The device box of a PLC card (doc 07 §2.5): its pins come from its channels, so their names and what they
//! carry are the part's; where each pin stands on the box, and the box's size, are the box's, edited there as on any
//! box and drawn that way when the card is placed.

use crate::common::{Tmp, actual_size, cursor, done, failed, grid_point, new_project, tables};
use ew_api::geometry::Dir;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::symbol_document::side_word;
use serde_json::json;

/// The pin table of the open device box as (index, name, edge).
fn pins(s: &ShellModel) -> Vec<(u16, String, &'static str)> {
    s.symbol_editor()
        .and_then(|e| e.device_box())
        .expect("the device box")
        .pin_table()
        .into_iter()
        .map(|l| (l.idx, l.name, side_word(&l.side)))
        .collect()
}

/// A card of four digital inputs made in the test, its pins 1 to 4 by the pattern `{n+1}`, its box arranged (Arrange…):
/// a pin keeps its name, which its channel gives, and goes to the left edge; the box is made larger; Done gives the
/// sheet the layout, the part saved keeps it, and one click of the Device tool places the card with that pin on its
/// left edge.
#[test]
fn a_card_s_pins_take_their_places_on_its_box_and_keep_their_names() {
    let tmp = Tmp::new("device-box-card");
    let mut s = new_project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DI-4"),
        ("plc.kind", "di"),
        ("plc.count", "4"),
        ("plc.pin_of", "{n+1}"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let first = pins(&s)
        .into_iter()
        .find(|p| p.1 == "1")
        .expect("pin 1, the first channel's");
    assert_ne!(first.2, "left", "no pin stands on the left edge yet");
    // Its name is its channel's (a pin of the card's own beside them is the person's, added as a box's).
    let why = s
        .symbol_editor()
        .and_then(|e| e.device_box())
        .and_then(|b| b.pins_from())
        .expect("the sentence");
    assert_eq!(
        failed(&mut s, "part.pin", json!({"pin": first.0, "name": "X1"})),
        why
    );
    // Its place is the box's.
    done(
        &mut s,
        "part.pin",
        json!({"pin": first.0, "side": "left", "at": 8}),
    );
    done(&mut s, "part.box_size", json!({"width": 24, "height": 16}));
    assert!(pins(&s).contains(&(first.0, "1".to_owned(), "left")));
    // Done: the sheet takes the box; the part saved, the project's copy with it, in one step.
    done(&mut s, "parts.save", json!({}));
    assert!(s.symbol_editor().is_none(), "the box gave way to the part");
    done(&mut s, "parts.save", json!({}));
    let saved = &s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the part")
        .sheet;
    let layout = saved.box_.clone().expect("the part lays its box out");
    assert!(
        layout
            .pins
            .iter()
            .any(|p| p.idx == first.0 && side_word(&p.side) == "left"),
        "{layout:?}"
    );
    let (copy, template) = (saved.copy, saved.main_entry());
    done(&mut s, "parts.back", json!({}));
    done(
        &mut s,
        "tool.black_box",
        json!({"part": copy.to_string(), "template": template}),
    );
    let at = grid_point(&s, (20, 20));
    cursor(&mut s, at);
    done(&mut s, "canvas.activate", json!({}));
    let t = tables(&s);
    let b = t
        .reps
        .iter()
        .find_map(|r| r.black_box.clone())
        .expect("the card's box");
    let left: Vec<u16> = b.cps.iter().filter(|c| c.2 == Dir::Left).map(|c| c.0).collect();
    assert_eq!(left, [first.0], "pin 1 on the left edge: {b:?}");
    assert_eq!(b.cps.len(), 4, "every channel's pin");
}

/// A starter card's box nobody changed gives the part nothing: Done leaves the part unchanged and without a layout
/// (Draw on a page still draws it as a card, doc 06a §7.5), and the project makes no step. One pin put on the left
/// edge, and Done gives the part the layout, which Save writes.
#[test]
fn an_untouched_card_s_box_saves_nothing_and_a_placed_pin_lays_it_out() {
    let tmp = Tmp::new("device-box-card-untouched");
    let mut s = actual_size(&tmp, "102");
    crate::common::own_open(&mut s, "EW-GEN-DI-1", "DI-OWN");
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let open = |s: &ShellModel| {
        let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("the part");
        (open.changed, open.sheet.box_.is_some())
    };
    let laid_out = |s: &ShellModel| {
        s.symbol_editor()
            .and_then(|e| e.device_box())
            .expect("the device box")
            .draft
            .box_
            .is_some()
    };
    assert!(!laid_out(&s), "the starter card lays out no box");
    let rev = s.revision();
    done(&mut s, "parts.save", json!({}));
    assert_eq!(open(&s), (false, false), "Done gave the part nothing");
    assert_eq!(s.revision(), rev, "Done made no step");
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let first = pins(&s).into_iter().next().expect("a channel's pin");
    done(
        &mut s,
        "part.pin",
        json!({"pin": first.0, "side": "left", "at": 8}),
    );
    done(&mut s, "parts.save", json!({}));
    assert_eq!(open(&s), (true, true), "the placed pin is the card's layout");
    done(&mut s, "parts.save", json!({}));
    assert_ne!(s.revision(), rev, "the project's copy takes the layout");
}

/// A card of 32 inputs whose own box is arranged in one row, wider than a page's drawing area (doc 10 §3.6): placed,
/// it is drawn in shares of eight as a card, the first here and each further share on a page of its own after this
/// one, and the hint says so before the click.
#[test]
fn a_card_whose_own_box_is_wider_than_the_page_is_drawn_in_shares() {
    let tmp = Tmp::new("device-box-card-wide");
    let mut s = new_project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DI-32"),
        ("plc.kind", "di"),
        ("plc.count", "32"),
        ("plc.pin_of", "{n+1}"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let first = pins(&s).into_iter().next().expect("a channel's pin");
    done(
        &mut s,
        "part.pin",
        json!({"pin": first.0, "side": "left", "at": 8}),
    );
    // Arrange says under the box how a page draws it, and the width it needs.
    let wide = s
        .symbol_editor()
        .and_then(|e| e.device_box())
        .and_then(|b| b.too_wide())
        .unwrap_or_default();
    assert!(
        wide.contains("drawn as 4 boxes of 8") && wide.contains("it is drawn as arranged"),
        "{wide}"
    );
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    let saved = &s
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .expect("the part")
        .sheet;
    assert!(saved.box_.is_some(), "the part lays its box out");
    let (copy, template) = (saved.copy, saved.main_entry());
    done(&mut s, "parts.back", json!({}));
    let folios = |s: &ShellModel| -> Vec<String> { s.page_rows().iter().map(|r| r.folio.clone()).collect() };
    let pages = folios(&s);
    done(
        &mut s,
        "tool.black_box",
        json!({"part": copy.to_string(), "template": template}),
    );
    let at = grid_point(&s, (20, 20));
    cursor(&mut s, at);
    let hint = ew_viewmodel::command_bar::hud(&s).prompt;
    assert!(
        hint.contains(
            "The box of the part is wider than the drawing area of this page. It is drawn as 4 boxes of 8."
        ) && hint.contains("on 3 new pages after"),
        "{hint}"
    );
    done(&mut s, "canvas.activate", json!({}));
    let made = folios(&s).into_iter().filter(|f| !pages.contains(f)).count();
    assert_eq!(made, 3, "a page for each further share");
    let t = tables(&s);
    let b = t
        .reps
        .iter()
        .find_map(|r| r.black_box.clone())
        .expect("the card's box");
    let up = b.cps.iter().filter(|c| c.2 == Dir::Up).count();
    assert_eq!(up, 8, "the first share of eight here: {b:?}");
}

/// Many pins at once in Arrange (doc 07 §5.6): sixteen marked pins of a card given the bottom edge on one marked row
/// move together, in the pin table's order, packed at the card's pitch from the edge's first corner, in one step, and
/// the box grows high enough for the two rows; Undo puts them back.
#[test]
fn marked_pins_move_to_an_edge_together_in_one_step() {
    let tmp = Tmp::new("device-box-card-many");
    let mut s = new_project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DI-32"),
        ("plc.kind", "di"),
        ("plc.count", "32"),
        ("plc.pin_of", "{n+1}"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let before = pins(&s);
    let one_row = (s.symbol_editor().and_then(|e| e.device_box()))
        .expect("the device box")
        .steps()
        .h;
    let marked: Vec<u16> = before.iter().take(16).map(|p| p.0).collect();
    done(&mut s, "part.box_select", json!({"pins": marked}));
    done(&mut s, "part.pin", json!({"pin": marked[3], "side": "bottom"}));
    let table = s
        .symbol_editor()
        .and_then(|e| e.device_box())
        .expect("the device box")
        .pin_table();
    let bottom: Vec<(u16, i64)> = (table.iter())
        .filter(|l| side_word(&l.side) == "bottom")
        .map(|l| (l.idx, l.at))
        .collect();
    let order: Vec<u16> = bottom.iter().map(|(i, _)| *i).collect();
    assert_eq!(
        order, marked,
        "every marked pin on the bottom edge, in the table's order"
    );
    let gaps: Vec<i64> = bottom.windows(2).map(|w| w[1].1 - w[0].1).collect();
    assert!(
        gaps.iter().all(|g| *g == gaps[0]) && bottom[0].1 < gaps[0],
        "packed at one pitch from the corner: {bottom:?}"
    );
    // The other sixteen stay on the top edge: the box grows to twice the height of a card's one row, so that the texts
    // hanging from each edge stay apart.
    let height = |s: &ShellModel| {
        s.symbol_editor()
            .and_then(|e| e.device_box())
            .expect("the device box")
            .steps()
            .h
    };
    assert!(
        height(&s) >= 2 * one_row,
        "{} steps high, one row {one_row}",
        height(&s)
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(pins(&s), before, "one undo puts them back");
}

/// Digital output pins of a PLC card open Carries and Gives in Arrange… too (matching Parts' Pins table), while their
/// names and the card's supply pins stay locked; several output pins selected together take Gives in one step.
#[test]
fn output_pins_carries_and_gives_open_in_arrange() {
    let tmp = Tmp::new("device-box-card-outputs");
    let mut s = new_project(&tmp);
    done(&mut s, "parts.new", json!({"start": "module"}));
    for (field, value) in [
        ("manufacturer", "Example"),
        ("part_number", "DO-4"),
        ("plc.kind", "do"),
        ("plc.count", "4"),
        ("plc.pin_of", "{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.draw", json!({"what": "box"}));

    let row_locked = |s: &ShellModel, key: &str| {
        s.symbol_editor()
            .and_then(|e| e.device_box())
            .expect("the device box")
            .sheet()
            .rows
            .into_iter()
            .find(|r| r.key == key)
            .expect("the row")
            .locked
            .is_some()
    };
    let table = pins(&s);
    let supply = table.iter().find(|p| p.1 == "L+").expect("L+").0;
    let outputs: Vec<u16> = (table.iter())
        .filter(|p| matches!(p.1.as_str(), "1" | "2" | "3" | "4"))
        .map(|p| p.0)
        .collect();
    assert_eq!(outputs.len(), 4);

    done(&mut s, "part.box_select", json!({"pins": [supply]}));
    assert!(row_locked(&s, "name"));
    assert!(row_locked(&s, "role"));
    assert!(row_locked(&s, "gives"));

    done(&mut s, "part.box_select", json!({"pins": outputs}));
    assert!(row_locked(&s, "name"));
    assert!(!row_locked(&s, "role"), "Carries open on DO pins");
    assert!(!row_locked(&s, "gives"), "Gives open on DO pins");

    done(&mut s, "symbol.prop", json!({"key": "gives", "value": "24 V DC"}));
    let given: Vec<String> = s
        .symbol_editor()
        .and_then(|e| e.device_box())
        .expect("the device box")
        .pin_table()
        .into_iter()
        .filter(|l| outputs.contains(&l.idx))
        .map(|l| l.gives)
        .collect();
    assert_eq!(given, ["24 V DC"; 4]);
    done(&mut s, "edit.undo", json!({}));
    let undone: Vec<String> = s
        .symbol_editor()
        .and_then(|e| e.device_box())
        .expect("the device box")
        .pin_table()
        .into_iter()
        .filter(|l| outputs.contains(&l.idx))
        .map(|l| l.gives)
        .collect();
    assert_eq!(undone, [""; 4]);
}
