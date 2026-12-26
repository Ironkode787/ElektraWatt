// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A card wider than a page goes on over pages of its own (doc 10 §3.6): a share of each row a page, the inputs' at
//! the foot and the outputs' at the head; Draw on a page puts the other cards and the first share on its page and the
//! rest after it; a card drawn in part is finished by "Draw the rest on pages of their own" after its last page.

use crate::common::{Tmp, done, page_id, save_asked, tables};
use ew_viewmodel::area::StationTab;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// Makes the card of one's own `number` in Parts with the PLC fields `fields`.
fn own_card(s: &mut ShellModel, number: &str, fields: &[(&str, &str)]) {
    done(s, "parts.open", json!({}));
    done(s, "parts.new", json!({"start": "module"}));
    let named = [
        ("manufacturer", "Walk"),
        ("part_number", number),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
    ];
    for (f, v) in named.iter().chain(fields) {
        done(s, "parts.field", json!({"field": f, "value": v}));
    }
    done(s, "parts.save", json!({}));
    done(s, "parts.back", json!({}));
}

/// A station of the starter CPU with the cards `cards` in its slots, made in the sample opened on 104: the station.
fn station(s: &mut ShellModel, cards: &[&str]) -> Uuid {
    done(s, "plc.new_station", json!({}));
    done(s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(s, "plc.rack_create", json!({}));
    for part in cards {
        done(s, "plc.rack_add", json!({"part": part}));
    }
    s.station_tab().and_then(|t| t.station).expect("the station")
}

/// The schematic pages: folio and title.
fn schematic(s: &ShellModel) -> Vec<(String, String)> {
    (s.page_rows().iter())
        .filter(|r| r.kind.is_schematic())
        .map(|r| (r.folio.clone(), r.title.clone()))
        .collect()
}

/// The card of part `number` in `station`.
fn card_of(s: &ShellModel, station: Uuid, number: &str) -> Uuid {
    let view = s.rack_view(station).expect("the rack");
    (view.rows.iter())
        .find(|r| r.part_number == number)
        .and_then(|r| r.module)
        .expect("the card")
}

/// The boxes of `card` on page `folio`: each its top edge and the directions of its pins (`Up`, `Down`, `Left`).
fn boxes_on(s: &mut ShellModel, folio: &str, card: Uuid) -> Vec<(i64, Vec<String>)> {
    done(s, "page.goto", json!({"folio": folio}));
    let t = tables(s);
    let mut out: Vec<(i64, Vec<String>)> = (t.reps.iter())
        .filter(|r| r.device == Some(card) && r.black_box.is_some())
        .map(|r| {
            let dirs = (t.cps.iter())
                .filter(|c| c.rep == r.id)
                .map(|c| format!("{:?}", c.dir.expect("a pin's direction")))
                .collect();
            (r.pos.1, dirs)
        })
        .collect();
    out.sort();
    out
}

/// A card of one's own of 32 inputs, WIDE-32, drawn on pages of its own: the card and its pages in order.
fn wide_on_its_pages(s: &mut ShellModel) -> (Uuid, Uuid, Vec<String>) {
    own_card(s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    let before = schematic(s);
    let station = station(s, &["WIDE-32"]);
    let card = card_of(s, station, "WIDE-32");
    done(s, "plc.rack_next", json!({"step": "draw"}));
    let new = (schematic(s).into_iter())
        .filter(|p| !before.contains(p))
        .map(|(f, _)| f)
        .collect();
    (station, card, new)
}

/// The pins of `card` each of the pages `pages` draws.
fn pins_on(s: &mut ShellModel, pages: &[String], card: Uuid) -> Vec<usize> {
    (pages.iter())
        .map(|f| boxes_on(s, f, card).iter().map(|b| b.1.len()).sum())
        .collect()
}

/// WIDE-32 over four pages, its description changed in Parts and saved: every share keeps its own pins, none takes
/// another's, and Save does not ask, as no page changes.
#[test]
fn a_saved_card_part_keeps_each_share_its_own_pins() {
    let tmp = Tmp::new("card-over-pages-save-same");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (_, card, pages) = wide_on_its_pages(&mut s);
    let before = pins_on(&mut s, &pages, card);
    assert_eq!(
        before,
        [10, 8, 8, 8],
        "eight channels a page, L+ and M on the first"
    );
    done(&mut s, "parts.open", json!({"part": "WIDE-32"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "description", "value": "Thirty-two inputs"}),
    );
    done(&mut s, "parts.save", json!({}));
    assert_eq!(pins_on(&mut s, &pages, card), before);
}

/// WIDE-32 over four pages corrected to 40 inputs: its boxes stay as they are, the eight new pins are on no page, and
/// Save's question says so; Draw the rest on pages of their own then draws them on a page after the card's last.
#[test]
fn the_pins_a_card_part_gains_wait_for_draw_the_rest() {
    let tmp = Tmp::new("card-over-pages-save-more");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (station, card, pages) = wide_on_its_pages(&mut s);
    let before = pins_on(&mut s, &pages, card);
    done(&mut s, "parts.open", json!({"part": "WIDE-32"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.count", "value": "40"}),
    );
    let said = save_asked(&mut s);
    assert!(
        said.iter()
            .any(|l| l.contains("the 8 new pins of the part are not on a page yet")),
        "{said:?}"
    );
    done(&mut s, "parts.back", json!({}));
    assert_eq!(pins_on(&mut s, &pages, card), before, "no share takes them");
    let tab = StationTab {
        station: Some(station),
        ..StationTab::default()
    };
    let todo = format!("{:?}", s.station_shown_of(&tab).expect("the view").todo);
    assert!(todo.contains("plc.card_rest"), "{todo}");
    let all = schematic(&s);
    done(&mut s, "plc.card_rest", json!({"card": card.to_string()}));
    let made: Vec<String> = (schematic(&s).into_iter())
        .filter(|p| !all.contains(p))
        .map(|(f, _)| f)
        .collect();
    assert_eq!(
        pins_on(&mut s, &made, card),
        [8],
        "the eight on a page of their own"
    );
}

/// WIDE-32 over four pages, its supply pins taken away: the first share's box loses them, the other shares keep their
/// own pins and take none of another's. Fewer channels go to My parts alone while the project's channels stand on
/// their pins: its box keeps every pin, and the Save says so.
#[test]
fn a_pin_a_card_part_loses_leaves_its_share_only() {
    let tmp = Tmp::new("card-over-pages-save-fewer");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (_, card, pages) = wide_on_its_pages(&mut s);
    done(&mut s, "parts.open", json!({"part": "WIDE-32"}));
    for supply in ["plc.l_plus", "plc.m"] {
        done(&mut s, "parts.field", json!({"field": supply, "value": ""}));
    }
    save_asked(&mut s);
    done(&mut s, "parts.back", json!({}));
    assert_eq!(pins_on(&mut s, &pages, card), [8, 8, 8, 8]);
    done(&mut s, "parts.open", json!({"part": "WIDE-32"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "plc.count", "value": "24"}),
    );
    let out = s.dispatch("parts.save", &json!({"confirm": true}));
    assert_eq!(out, Outcome::Done);
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(
        toast.contains("(1, 2, 3 \u{2026} 32) stays as it is in this project")
            && toast.contains("channel 24"),
        "{toast}"
    );
    done(&mut s, "parts.back", json!({"discard": true}));
    assert_eq!(pins_on(&mut s, &pages, card), [8, 8, 8, 8]);
}

/// A card drawn on page 104 of a section numbered 95 to 107, which has two free numbers after 104 and one before it:
/// a further share never takes a number before its page, so the card is refused whole, in words, and nothing is made
/// or left to redo.
#[test]
fn a_card_never_goes_on_before_its_page() {
    let tmp = Tmp::new("card-over-pages-before");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    done(
        &mut s,
        "section.edit",
        json!({"number": 1, "first": 95, "last": 107}),
    );
    done(&mut s, "page.goto", json!({"folio": "104"}));
    let station = station(&mut s, &["WIDE-32"]);
    let card = card_of(&s, station, "WIDE-32");
    let before = schematic(&s);
    let why = crate::common::failed(&mut s, "plc.module_draw", json!({"folio": "104"}));
    assert!(why.contains("cannot be created"), "said in words: {why}");
    assert_eq!(schematic(&s), before, "no page made, none before 104");
    assert!(
        boxes_on(&mut s, "104", card).is_empty(),
        "nothing of the card drawn"
    );
    assert!(!s.can_redo(), "nothing to redo");
}

/// The Place tool over a new page 106 of a section numbered 100 to 107 with a card that needs three new pages after
/// it: the hint says before the click that the section has no room; the click draws nothing, leaves nothing to undo
/// or redo, and the page and the tool stay as they were.
#[test]
fn a_card_the_section_has_no_room_for_is_refused_before_anything_is_made() {
    let tmp = Tmp::new("card-over-pages-no-room");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    done(
        &mut s,
        "section.edit",
        json!({"number": 1, "first": 100, "last": 107}),
    );
    let page = json!({"folio": "106", "type": "multi_line", "title": "Control", "at": format!("p:{}", page_id(&s, "104"))});
    done(&mut s, "page.new", page);
    done(&mut s, "page.goto", json!({"folio": "106"}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "WIDE-32"}));
    let p = crate::common::grid_point(&s, (10, 8));
    crate::common::cursor(&mut s, p);
    let hint = ew_viewmodel::command_bar::hud(&s).prompt;
    assert!(
        hint.contains("no room for 3 new pages after 106 in section 1"),
        "{hint}"
    );
    let (before, undo) = (schematic(&s), s.can_undo());
    let out = s.dispatch("canvas.activate", &json!({}));
    assert!(
        format!("{out:?}").contains("no room for 3 new pages"),
        "refused in words: {out:?}"
    );
    assert_eq!(schematic(&s), before, "no page made");
    assert_eq!(s.can_undo(), undo, "no step made");
    assert!(!s.can_redo(), "nothing to redo");
    let shown = s.page_rows().get(s.page_index()).map(|r| r.folio.clone());
    assert_eq!(shown.as_deref(), Some("106"), "the page stays");
    let hint = ew_viewmodel::command_bar::hud(&s).prompt;
    assert!(hint.contains("no room for"), "the tool stays: {hint}");
}

/// The Place tool with WIDE-32 from its part, on a page of one's own: the click gives the card its addresses, and the
/// pages it makes are titled by them; the hint before the click names its channels by no other words (it counts them).
#[test]
fn a_card_placed_from_its_part_is_planned_in_no_words_its_pages_do_not_use() {
    let tmp = Tmp::new("card-over-pages-hint-words");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    let page = json!({"folio": "110", "type": "multi_line", "title": "Control", "at": format!("p:{}", page_id(&s, "104"))});
    done(&mut s, "page.new", page);
    done(&mut s, "page.goto", json!({"folio": "110"}));
    done(&mut s, "tool.place", json!({}));
    done(&mut s, "place.pick", json!({"part": "WIDE-32"}));
    let p = crate::common::grid_point(&s, (10, 8));
    crate::common::cursor(&mut s, p);
    let hint = ew_viewmodel::command_bar::hud(&s).prompt;
    let before = schematic(&s);
    done(&mut s, "canvas.activate", json!({}));
    let made: Vec<String> = (schematic(&s).into_iter())
        .filter(|p| !before.contains(p))
        .map(|(_, t)| t)
        .collect();
    assert!(!made.is_empty(), "the further shares' pages");
    let plan = hint.split_once("WIDE-32: ").map(|(_, p)| p).expect("the plan");
    assert!(
        !plan.contains('\u{2013}'),
        "no range of channel numbers in the plan {plan:?}, the pages titled {made:?}"
    );
}

/// A card of 16 inputs and 16 outputs drawn on pages of its own: two pages, each with an input share of eight at the
/// foot and an output share of eight at the head, titled by both shares' channels.
#[test]
fn a_card_of_inputs_and_outputs_holds_a_share_of_each_on_every_page() {
    let tmp = Tmp::new("card-over-pages-two-kinds");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(
        &mut s,
        "DIO-32",
        &[
            ("plc.kind", "di"),
            ("plc.count", "16"),
            ("plc.kind2", "do"),
            ("plc.count2", "16"),
            ("plc.pin_of", "{n+1}"),
        ],
    );
    let before = schematic(&s);
    let station = station(&mut s, &["DIO-32"]);
    let card = card_of(&s, station, "DIO-32");
    done(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let new: Vec<(String, String)> = schematic(&s)
        .into_iter()
        .filter(|p| !before.contains(p))
        .collect();
    assert_eq!(new.len(), 2, "a page for each pair of shares: {new:?}");
    for (folio, title) in &new {
        assert_eq!(
            title.matches('\u{2013}').count(),
            2,
            "both shares' channels: {title}"
        );
        let boxes = boxes_on(&mut s, folio, card);
        let count = |b: &(i64, Vec<String>), d: &str| b.1.iter().filter(|x| *x == d).count();
        assert!(
            matches!(boxes.as_slice(), [head, foot] if count(head, "Down") == 8 && count(foot, "Up") == 8
                && count(head, "Up") == 0 && count(foot, "Down") == 0),
            "{folio}: the outputs' share at the head, the inputs' at the foot: {boxes:?}"
        );
    }
}

/// Draw on a page… on a new page with a small card and a card of 32 inputs: the small card and the first share of
/// eight on that page, the three further shares each on a page of its own after it.
#[test]
fn draw_on_a_page_puts_the_rest_of_a_wide_card_on_pages_after_it() {
    let tmp = Tmp::new("card-over-pages-draw-on-page");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    let before = schematic(&s);
    let station = station(&mut s, &["EW-GEN-DI-1", "WIDE-32"]);
    let (small, wide) = (
        card_of(&s, station, "EW-GEN-DI-1"),
        card_of(&s, station, "WIDE-32"),
    );
    done(&mut s, "plc.rack_next", json!({"step": "draw", "folio": "new"}));
    let new: Vec<String> = (schematic(&s).into_iter())
        .filter(|p| !before.contains(p))
        .map(|(f, _)| f)
        .collect();
    assert_eq!(new.len(), 4, "the page and three after it: {new:?}");
    assert_eq!(
        boxes_on(&mut s, &new[0], small).len(),
        1,
        "the small card on the page"
    );
    for folio in &new {
        let boxes = boxes_on(&mut s, folio, wide);
        let pins = boxes.iter().flat_map(|b| &b.1).filter(|d| *d == "Up").count();
        assert_eq!((boxes.len(), pins), (1, 8), "{folio}: one share of eight");
    }
}

/// A card whose share's page was deleted is drawn in part: its line under To do and its PLC tree row offer "Draw the
/// rest on pages of their own", which draws the channels no page draws on a new page after the card's last page, in
/// one undo step.
#[test]
fn the_rest_of_a_card_drawn_in_part_goes_after_its_last_page() {
    let tmp = Tmp::new("card-over-pages-rest");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    let before = schematic(&s);
    let station = station(&mut s, &["WIDE-32"]);
    let card = card_of(&s, station, "WIDE-32");
    done(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let new: Vec<String> = (schematic(&s).into_iter())
        .filter(|p| !before.contains(p))
        .map(|(f, _)| f)
        .collect();
    let page = page_id(&s, &new[1]);
    done(
        &mut s,
        "command.run",
        json!({"cmd": "page.delete", "params": {"pages": [page]}}),
    );
    let tab = StationTab {
        station: Some(station),
        ..StationTab::default()
    };
    let todo = format!("{:?}", s.station_shown_of(&tab).expect("the view").todo);
    assert!(
        todo.contains("Some channels of ") && todo.contains("plc.card_rest"),
        "its line under To do offers the rest: {todo}"
    );
    let pages = schematic(&s);
    done(&mut s, "plc.card_rest", json!({"card": card.to_string()}));
    let made: Vec<(String, String)> = schematic(&s).into_iter().filter(|p| !pages.contains(p)).collect();
    assert_eq!(made.len(), 1, "one page for the one share: {made:?}");
    let last = &new[3];
    let order: Vec<String> = schematic(&s).into_iter().map(|(f, _)| f).collect();
    let at = |f: &str| order.iter().position(|x| x == f);
    assert!(at(&made[0].0) > at(last), "after the card's last page: {order:?}");
    assert!(made[0].1.starts_with("PLC 32 DI "), "{made:?}");
    let todo = format!("{:?}", s.station_shown_of(&tab).expect("the view").todo);
    assert!(!todo.contains("Some channels of "), "nothing waits: {todo}");
    done(&mut s, "edit.undo", Value::Null);
    assert_eq!(schematic(&s), pages, "one undo takes the page back");
}

/// Draw the rest without a card, where no station view's cursor names one: refused with the sentence that says where a
/// card offers it, not with the rack's "Select a module".
#[test]
fn draw_the_rest_without_a_card_says_where_a_card_offers_it() {
    let tmp = Tmp::new("card-over-pages-rest-which");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    assert_eq!(
        crate::common::refused(&mut s, "plc.card_rest", json!({})),
        "reason-card-rest-no-card"
    );
}

/// The schematic pages that draw `card`, with their titles, in page order, and the pins each draws.
fn card_pages(s: &mut ShellModel, card: Uuid) -> (Vec<(String, String)>, Vec<usize>) {
    let mut pages = Vec::new();
    let mut pins = Vec::new();
    for (folio, title) in schematic(s) {
        let n: usize = boxes_on(s, &folio, card).iter().map(|b| b.1.len()).sum();
        if n > 0 {
            pages.push((folio, title));
            pins.push(n);
        }
    }
    (pages, pins)
}

/// A card whose further share finds no page number left in its section is refused whole, in words: no page is made
/// and nothing of the card is drawn.
#[test]
fn a_full_section_refuses_the_card_whole() {
    let tmp = Tmp::new("card-over-pages-full");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    // Every number of page 104's section taken.
    for n in 100..200 {
        let page = json!({"folio": n.to_string(), "type": "multi_line", "title": "Control", "at": "p:".to_owned()
            + &page_id(&s, "104")});
        let _ = s.dispatch("page.new", &page);
    }
    done(&mut s, "page.goto", json!({"folio": "104"}));
    let station = station(&mut s, &["WIDE-32"]);
    let card = card_of(&s, station, "WIDE-32");
    let before = schematic(&s);
    let why = crate::common::failed(&mut s, "plc.module_draw", json!({"folio": "104"}));
    assert!(why.contains("cannot be created"), "said in words: {why}");
    assert_eq!(schematic(&s), before, "no page made");
    assert!(
        boxes_on(&mut s, "104", card).is_empty(),
        "nothing of the card drawn"
    );
}

/// A station of WIDE-32 in a section numbered 100 to 107: each card on a page of its own and Draw on a page… of 104 are
/// both refused for want of page numbers, and both name the same thing they could not draw.
#[test]
fn a_full_section_names_the_same_thing_on_every_path() {
    let tmp = Tmp::new("card-over-pages-full-names");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    done(
        &mut s,
        "section.edit",
        json!({"number": 1, "first": 100, "last": 107}),
    );
    done(&mut s, "page.goto", json!({"folio": "104"}));
    station(&mut s, &["WIDE-32"]);
    let named = |why: String| {
        let (_, rest) = why.split_once(" for ").expect("names what it draws");
        let (what, _) = rest.split_once(" cannot be created").expect("said in words");
        what.to_owned()
    };
    let own = crate::common::failed(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let on_page = crate::common::failed(&mut s, "plc.rack_next", json!({"step": "draw", "folio": "104"}));
    assert_eq!(named(own), named(on_page));
}

/// The lines of the preview card that name a page going with a move.
fn pages_going(s: &ShellModel) -> Vec<String> {
    (s.preview_pane().notice_words().into_iter())
        .filter(|n| n.contains("holds nothing after the move and goes with it"))
        .collect()
}

/// WIDE-32 over four pages of its own, moved to a new page from its station's view: the preview card comes first and
/// names the three pages left holding nothing, nothing moved; Apply moves the whole card, each share in order on a new
/// page of its own titled by its channels; the first page keeps the station's head under the station's title and the
/// three named pages go; the toast names the new pages, and one undo takes it all back.
#[test]
fn move_to_a_new_page_moves_a_card_over_pages_whole() {
    let tmp = Tmp::new("card-over-pages-move-new");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (station, card, _) = wide_on_its_pages(&mut s);
    let all = schematic(&s);
    let (old, pins) = card_pages(&mut s, card);
    done(&mut s, "plc.rack_editor", json!({"station": station.to_string()}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    done(&mut s, "plc.module_move", json!({"folio": "new"}));
    assert_eq!(schematic(&s), all, "nothing moves before Apply");
    let going = pages_going(&s);
    for (folio, _) in &old[1..] {
        assert!(
            going.iter().any(|n| n.starts_with(&format!("Page {folio} "))),
            "{folio}: {going:?}"
        );
    }
    assert_eq!(going.len(), old.len() - 1, "the card counts what goes: {going:?}");
    done(&mut s, "preview.apply", json!({}));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    let (new, moved) = card_pages(&mut s, card);
    assert_eq!(moved, pins, "every share whole, in order");
    let titles = |p: &[(String, String)]| p.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>();
    assert_eq!(
        titles(&new),
        titles(&old),
        "each page titled by its share's channels"
    );
    let pages = schematic(&s);
    for (folio, _) in &old {
        assert!(!new.iter().any(|(f, _)| f == folio), "{folio} is no new page");
    }
    // The first page keeps the station's head, under the station's title; the others, left empty, go.
    let first = pages.iter().find(|(f, _)| *f == old[0].0);
    assert_eq!(first.map(|(_, t)| t.as_str()), Some("PLC"), "{pages:?}");
    for (folio, _) in &old[1..] {
        assert!(
            !pages.iter().any(|(f, _)| f == folio),
            "{folio}, left empty, goes"
        );
    }
    assert!(toast.contains(" is drawn on "), "{toast}");
    for (folio, _) in &new {
        assert!(
            toast.contains(folio.as_str()) || toast.contains('\u{2013}'),
            "{toast} names {folio}"
        );
    }
    done(&mut s, "edit.undo", Value::Null);
    assert_eq!(schematic(&s), all, "one undo takes it all back");
}

/// WIDE-32 over four pages of its own, moved to page 104 of the sample: its first share stands on 104, the others each
/// on a new page after it; the pages it left go, and 104 keeps its own title.
#[test]
fn move_to_page_puts_the_first_share_there_and_the_rest_after_it() {
    let tmp = Tmp::new("card-over-pages-move");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (station, card, _) = wide_on_its_pages(&mut s);
    let title =
        |s: &ShellModel, folio: &str| schematic(s).into_iter().find(|(f, _)| f == folio).map(|(_, t)| t);
    let on_104 = title(&s, "104");
    let (old, pins) = card_pages(&mut s, card);
    done(&mut s, "plc.rack_editor", json!({"station": station.to_string()}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    done(&mut s, "plc.module_move", json!({"folio": "104"}));
    done(&mut s, "preview.apply", json!({}));
    let (new, moved) = card_pages(&mut s, card);
    assert_eq!(moved, pins, "every share whole, in order");
    assert_eq!(new[0].0, "104", "the first share on 104: {new:?}");
    assert_eq!(title(&s, "104"), on_104, "104 keeps its title");
    let after: Vec<u32> = new.iter().filter_map(|(f, _)| f.parse().ok()).collect();
    assert!(
        after.windows(2).all(|w| w[0] < w[1]),
        "each after the one before: {new:?}"
    );
    for (folio, _) in &old {
        assert!(!new.iter().any(|(f, _)| f == folio), "{folio} is left: {new:?}");
    }
}

/// WIDE-32 over four pages with a push button wired to a pin of each further share: Move to a new page shows first, in
/// its card, one pair of interruption points for each wire; Apply makes exactly those pairs, one point of each on the
/// page left and one on the card's new page, and the pages that keep their button stay.
#[test]
fn a_card_over_pages_moved_lists_each_wire_it_cuts_before_apply() {
    use crate::common::place_free_button;
    let tmp = Tmp::new("card-over-pages-move-wires");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (station, card, _) = wide_on_its_pages(&mut s);
    let (old, _) = card_pages(&mut s, card);
    for (folio, _) in &old[1..] {
        done(&mut s, "page.goto", json!({"folio": folio}));
        place_free_button(&mut s);
        let t = tables(&s);
        let button = (t.reps.iter())
            .find(|r| r.device.is_some() && r.device != Some(card))
            .expect("the button")
            .id;
        let pin = |rep| {
            t.cps
                .iter()
                .filter(move |c| c.rep == rep)
                .min_by_key(|c| c.idx)
                .cloned()
        };
        let box_ = (t.reps.iter())
            .find(|r| r.device == Some(card))
            .expect("the share")
            .id;
        let cp = |c: ew_viewmodel::ew_api::output::TableCp| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
        let (a, b) = (pin(button).expect("a pin"), pin(box_).expect("a pin"));
        done(
            &mut s,
            "command.run",
            json!({"cmd": "connection.draw", "params": {"page": t.page.to_string(), "a": cp(a), "b": cp(b)}}),
        );
    }
    let points = |s: &mut ShellModel| -> usize {
        (schematic(s).into_iter())
            .map(|(folio, _)| {
                done(s, "page.goto", json!({"folio": folio}));
                tables(s).reps.iter().filter(|r| r.ip.is_some()).count()
            })
            .sum()
    };
    let before = points(&mut s);
    done(&mut s, "plc.rack_editor", json!({"station": station.to_string()}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    done(&mut s, "plc.module_move", json!({"folio": "new"}));
    let pairs: Vec<String> = (s.preview_pane().notice_words().into_iter())
        .filter(|n| n.contains("is kept as the pair of interruption points"))
        .collect();
    assert_eq!(pairs.len(), old.len() - 1, "one pair for each wire: {pairs:?}");
    assert!(pages_going(&s).is_empty(), "every page left keeps its button");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        points(&mut s) - before,
        2 * pairs.len(),
        "the pairs the card listed"
    );
    for (folio, _) in &old {
        assert!(schematic(&s).iter().any(|(f, _)| f == folio), "{folio} stays");
    }
}

/// WIDE-32 over four pages of its own, deleted on its row in the PLC panel while its second page is shown; its third
/// page also holds a text, its fourth a text and a title of one's own. The delete's card counts the one page that goes
/// with it; Apply takes the card and that page, the third page stays under the station's title, the fourth keeps the
/// title it was given, the page before the gone one is shown, and one undo takes it all back.
#[test]
fn a_card_over_pages_deleted_in_the_navigator_takes_the_pages_it_empties() {
    use ew_viewmodel::navigators::{NavKind, NavRole};
    let tmp = Tmp::new("card-over-pages-delete");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (_, card, _) = wide_on_its_pages(&mut s);
    let (old, _) = card_pages(&mut s, card);
    for (folio, _) in &old[2..] {
        let page = page_id(&s, folio);
        done(
            &mut s,
            "command.run",
            json!({"cmd": "item.place", "params": {"page": page,
                "kind": {"free_text": {"text": "Note", "at": [20_000_000, 20_000_000]}}}}),
        );
    }
    let own = page_id(&s, &old[3].0);
    done(
        &mut s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [own],
            "path": "title", "value": "Inputs of the feeder"}}),
    );
    let all = schematic(&s);
    done(&mut s, "page.goto", json!({"folio": old[1].0}));
    done(&mut s, "rail.show", json!({"pane": "plc"}));
    let _ = s.shown_rows(NavKind::Plc);
    let key = (s.nav(NavKind::Plc).and_then(|n| n.table()))
        .and_then(|t| (t.nodes.iter()).find(|n| n.role == NavRole::Module && n.records.contains(&card)))
        .map(|n| n.key.clone())
        .expect("the card's row");
    let kind = NavKind::Plc.word();
    done(&mut s, "navigator.row", json!({"kind": kind, "key": key}));
    let _ = s.dispatch("navigator.delete", &json!({"kind": kind}));
    let said = s.preview_pane().notice_words();
    let going: Vec<&String> = said.iter().filter(|n| n.ends_with("is moved with it")).collect();
    assert_eq!(going.len(), 1, "{said:?}");
    assert!(
        going[0].starts_with(&format!("Page {}, created for ", old[1].0)),
        "{said:?}"
    );
    done(&mut s, "preview.apply", json!({}));
    let pages = schematic(&s);
    let title = |folio: &str| pages.iter().find(|(f, _)| f == folio).map(|(_, t)| t.as_str());
    assert_eq!(title(&old[0].0), Some("PLC"), "the station's page stays");
    assert_eq!(title(&old[1].0), None, "{}, left holding nothing, goes", old[1].0);
    assert_eq!(
        title(&old[2].0),
        Some("PLC"),
        "a page with a text stays, its card title back to the station's"
    );
    assert_eq!(
        title(&old[3].0),
        Some("Inputs of the feeder"),
        "a title of one's own stays"
    );
    assert_eq!(
        s.canvas().map(|c| c.page().folio.clone()),
        Some(old[0].0.clone()),
        "the page before is shown"
    );
    done(&mut s, "edit.undo", Value::Null);
    assert_eq!(schematic(&s), all, "one undo takes it all back");
}

/// The box of one share of WIDE-32 deleted on its page (select all, Delete): what was selected goes and nothing else.
/// Its eight channels are drawn nowhere and wait for Draw the rest; the page stays, shown, with its title; the other
/// shares stay; one undo takes it back.
#[test]
fn a_share_deleted_on_its_page_leaves_the_page() {
    let tmp = Tmp::new("card-over-pages-delete-share");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (station, card, _) = wide_on_its_pages(&mut s);
    let all = schematic(&s);
    let (old, pins) = card_pages(&mut s, card);
    done(&mut s, "page.goto", json!({"folio": old[2].0}));
    done(&mut s, "edit.select_all", json!({}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(schematic(&s), all, "every page stays, with its title");
    assert_eq!(
        s.canvas().map(|c| c.page().folio.clone()),
        Some(old[2].0.clone()),
        "still shown"
    );
    let (now, left) = card_pages(&mut s, card);
    let mut kept = old.clone();
    kept.remove(2);
    assert_eq!(now, kept, "the other shares stay on their pages as they were");
    let mut drawn = pins.clone();
    drawn.remove(2);
    assert_eq!(left, drawn);
    let tab = StationTab {
        station: Some(station),
        ..StationTab::default()
    };
    let todo = format!("{:?}", s.station_shown_of(&tab).expect("the view").todo);
    assert!(
        todo.contains("plc.card_rest"),
        "its channels wait for Draw the rest: {todo}"
    );
    done(&mut s, "edit.undo", Value::Null);
    assert_eq!(card_pages(&mut s, card), (old, pins), "one undo takes it back");
}

/// A share of WIDE-32 moved onto a page of one's own titled as the card would title it, and its box deleted there: the
/// page stays, shown, with its title; the program never takes a page a person made by its title.
#[test]
fn a_page_of_ones_own_titled_for_the_card_stays_when_its_share_is_deleted() {
    let tmp = Tmp::new("card-over-pages-own-page");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (_, card, _) = wide_on_its_pages(&mut s);
    let (old, _) = card_pages(&mut s, card);
    let at = format!("p:{}", page_id(&s, &old[3].0));
    done(
        &mut s,
        "page.new",
        json!({"folio": "150", "type": "multi_line", "title": old[3].1, "at": at}),
    );
    done(&mut s, "page.goto", json!({"folio": old[3].0}));
    done(&mut s, "edit.select_all", json!({}));
    done(&mut s, "edit.move_to_page", json!({"page": "150"}));
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "page.goto", json!({"folio": "150"}));
    assert_eq!(boxes_on(&mut s, "150", card).len(), 1, "the share stands on 150");
    let all = schematic(&s);
    done(&mut s, "edit.select_all", json!({}));
    done(&mut s, "edit.delete_selection", json!({}));
    assert_eq!(schematic(&s), all, "150 stays, with its title");
    assert_eq!(
        s.canvas().map(|c| c.page().folio.clone()),
        Some("150".to_owned()),
        "still shown"
    );
}

/// The page cell of every row that names `tag` (the card's part) in the whole-project rows of report kind `kind` of the project saved
/// in `tmp`: the folio of `106-H3`, empty where the row names none.
fn page_cells(tmp: &Tmp, s: &mut ShellModel, kind: &str, tag: &str) -> Vec<String> {
    use ew_viewmodel::ew_api::Session;
    use ew_viewmodel::ew_api::output::{RowExport, row_export};
    done(s, "file.save", json!({}));
    let session = Session::open_read_only(&tmp.sample_copy(), "test")
        .expect("the saved project")
        .0;
    let csv = row_export(&session.query(), &RowExport::Kind(kind.to_owned()), None)
        .expect("the rows")
        .csv;
    let cell = |f: &str| {
        let (folio, at) = f.split_once('-')?;
        let letters = at.trim_end_matches(|c: char| c.is_ascii_digit());
        (!folio.is_empty()
            && folio.chars().all(|c| c.is_ascii_digit() || c == '.')
            && !letters.is_empty()
            && letters.len() < at.len()
            && letters.chars().all(|c| c.is_ascii_uppercase()))
        .then(|| folio.to_owned())
    };
    (csv.lines())
        .filter(|l| l.starts_with("data,") && l.split(',').any(|f| f == tag))
        .map(|l| l.split(',').find_map(cell).unwrap_or_default())
        .collect()
}

/// The I/O list and the PLC overview name, for each channel of WIDE-32 over four pages, the page of the share that
/// draws it, not the card's first page; once a share's box is deleted, its channels name no page.
#[test]
fn the_plc_lists_name_the_page_of_the_share_that_draws_each_channel() {
    let tmp = Tmp::new("card-over-pages-lists");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (_, card, _) = wide_on_its_pages(&mut s);
    let (old, _) = card_pages(&mut s, card);
    let folios: Vec<String> = old.iter().map(|(f, _)| f.clone()).collect();
    // The card's rows, by its part.
    let tag = "WIDE-32";
    let each = |folio: &str| vec![folio.to_owned(); 8];
    let expected: Vec<String> = folios.iter().flat_map(|f| each(f)).collect();
    for kind in ["io_list", "plc_overview"] {
        assert_eq!(page_cells(&tmp, &mut s, kind, tag), expected, "{kind}");
    }
    // The PLC panel's channel rows open the page of their share.
    {
        use ew_viewmodel::navigators::{NavKind, NavRole};
        done(&mut s, "rail.show", json!({"pane": "plc"}));
        let _ = s.shown_rows(NavKind::Plc);
        let rows = s.page_rows().to_vec();
        let opened: Vec<String> = (s.nav(NavKind::Plc).and_then(|n| n.table()))
            .map(|t| {
                (t.nodes.iter())
                    .filter(|n| n.role == NavRole::Channel && n.records.get(1) == Some(&card))
                    .map(|n| {
                        let page = n.open.as_ref().map(|o| o.page);
                        (rows.iter().find(|r| Some(r.id) == page))
                            .map_or_else(String::new, |r| r.folio.clone())
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(opened, expected, "the PLC panel");
    }
    // The third share's box deleted: its eight channels are drawn nowhere.
    done(&mut s, "page.goto", json!({"folio": folios[2]}));
    let ids: Vec<String> = (tables(&s).reps.iter())
        .filter(|r| r.device == Some(card) && r.black_box.is_some())
        .map(|r| r.id.to_string())
        .collect();
    done(&mut s, "select.set", json!({"ids": ids}));
    done(&mut s, "edit.delete_selection", json!({}));
    let mut expected = expected;
    expected[16..24].iter_mut().for_each(String::clear);
    for kind in ["io_list", "plc_overview"] {
        assert_eq!(page_cells(&tmp, &mut s, kind, tag), expected, "{kind}");
    }
}

/// Two channel pins of WIDE-32's third share wired together on its page and given two potential types: EW-POT-001's
/// sentence names the page of that share, where the pins are drawn, not the card's first page.
#[test]
fn a_potential_conflict_on_a_card_channel_names_the_page_of_its_share() {
    use ew_viewmodel::ew_api::output::TableCp;
    use ew_viewmodel::navigators::{NavKind, NavRole};
    let tmp = Tmp::new("card-over-pages-potential");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let (_, card, _) = wide_on_its_pages(&mut s);
    let (old, _) = card_pages(&mut s, card);
    done(&mut s, "page.goto", json!({"folio": old[2].0}));
    let t = tables(&s);
    let mut pins: Vec<TableCp> = (t.cps.iter())
        .filter(|c| (t.reps.iter()).any(|r| r.id == c.rep && r.device == Some(card)))
        .cloned()
        .collect();
    pins.sort_by_key(|c| c.idx);
    let cp = |c: &TableCp| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
    done(
        &mut s,
        "command.run",
        json!({"cmd": "connection.draw", "params": {"page": t.page.to_string(), "a": cp(&pins[0]), "b": cp(&pins[1])}}),
    );
    for (pin, ptype) in [(&pins[0], "l"), (&pins[1], "n")] {
        done(
            &mut s,
            "command.run",
            json!({"cmd": "potential.define", "params": {"at": cp(pin), "name": "X9", "ptype": ptype}}),
        );
    }
    done(&mut s, "messages.show", json!({"on": true}));
    done(&mut s, "messages.check", json!({}));
    let said: Vec<String> = (s.nav(NavKind::Messages).and_then(|n| n.table()))
        .map(|t| {
            (t.nodes.iter())
                .filter(|n| n.role == NavRole::Finding && n.cells[1] == "EW-POT-001")
                .map(|n| n.cells.join(" | "))
                .collect()
        })
        .unwrap_or_default();
    assert!(!said.is_empty(), "the conflict reports");
    for f in &said {
        assert!(f.contains(&format!("on page {}", old[2].0)), "{f}");
    }
}

/// Where a card stands across the page shown, in page nm.
struct Across {
    /// The leftmost and the rightmost thing it draws, read from the page's scene.
    drawn: (i64, i64),
    /// The drawing area's left and right edges.
    area: (i64, i64),
    /// The left edge of its first box.
    first: i64,
}

/// Where card `card` stands across the page shown; `None` where it is not drawn there.
fn card_across(s: &ShellModel, card: Uuid) -> Option<Across> {
    let canvas = s.canvas()?;
    let page = canvas.page();
    let area = ew_viewmodel::tools::area::drawing_area(page)?;
    let reps: Vec<_> = (page.tables.reps.iter())
        .filter(|r| r.device == Some(card))
        .collect();
    let xs: Vec<i64> = (page.entities.iter())
        .filter(|(e, _)| reps.iter().any(|r| r.id == e.0))
        .flat_map(|(_, r)| {
            let (a, b) = (r.min(), r.max());
            [
                page.snapper.sheet_to_page((a.x.0, a.y.0)).0,
                page.snapper.sheet_to_page((b.x.0, b.y.0)).0,
            ]
        })
        .collect();
    let first = reps.iter().find(|r| r.black_box.is_some())?.pos.0;
    Some(Across {
        drawn: (*xs.iter().min()?, *xs.iter().max()?),
        area: (area[0], area[2]),
        first,
    })
}

/// A card of inputs and outputs drawn after a wider card and before a starter card, each on pages of its own: its two
/// boxes on a page carry a cross-reference to each other left of them, and on every page made for it nothing it draws
/// (its boxes, their pins, the texts left of them) crosses the drawing area's edges, and it stands a card gap clear of
/// the left one (it ran over the frame's row column before); the starter card, with nothing drawn left of its box,
/// stands where a card stood before, a card gap from the edge.
#[test]
fn a_card_with_a_wide_text_on_its_left_stands_clear_of_the_frame_on_its_own_pages() {
    let tmp = Tmp::new("card-over-pages-wide-text");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    own_card(&mut s, "WIDE-32", &[("plc.kind", "di"), ("plc.count", "32")]);
    own_card(
        &mut s,
        "DIO-32",
        &[
            ("plc.kind", "di"),
            ("plc.count", "16"),
            ("plc.kind2", "do"),
            ("plc.count2", "16"),
            ("plc.pin_of", "{n+1}"),
        ],
    );
    let before = schematic(&s);
    let station = station(&mut s, &["WIDE-32", "DIO-32", "EW-GEN-DI-1"]);
    let (dio, starter) = (
        card_of(&s, station, "DIO-32"),
        card_of(&s, station, "EW-GEN-DI-1"),
    );
    done(&mut s, "plc.rack_next", json!({"step": "draw"}));
    let gap = ew_viewmodel::tools::black_box::CARD_GAP;
    let (mut dio_pages, mut starter_pages) = (0, 0);
    for (folio, _) in schematic(&s).into_iter().filter(|p| !before.contains(p)) {
        done(&mut s, "page.goto", json!({"folio": folio}));
        if let Some(Across {
            drawn: (left, right),
            area: (area_left, area_right),
            ..
        }) = card_across(&s, dio)
        {
            dio_pages += 1;
            assert!(left >= area_left + gap, "{folio}: {left} clear of {area_left}");
            assert!(right <= area_right, "{folio}: {right} inside {area_right}");
        }
        if let Some(Across {
            area: (area_left, _),
            first,
            ..
        }) = card_across(&s, starter)
        {
            starter_pages += 1;
            assert_eq!(first, area_left + gap, "{folio}: the starter card where it stood");
        }
    }
    assert!(
        dio_pages >= 2 && starter_pages >= 1,
        "{dio_pages} {starter_pages}"
    );
}
