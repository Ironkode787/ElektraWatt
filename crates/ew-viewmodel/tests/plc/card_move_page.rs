// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A drawn card is put on another page from its station's view (Move to page, `plc.module_move`): its box
//! moves, and the card stays the same module in its slot with its channels and their symbol names; a wire to what
//! stays behind is kept as a pair of interruption points, which a preview lists before anything moves (doc 10 §6,
//! doc 06 §3.4), and the selected symbols of a page move the same way (Page ▸ Move to page…).

use crate::common::{Tmp, done, new_project, refused};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::json;

/// The card in slot 1 of the station on show: its module, the folio it is drawn on and its channels' symbol names.
fn slot_one(s: &ShellModel) -> (Option<String>, Option<String>, Vec<String>) {
    let view = s.shown_rack().expect("the rack");
    let row = view.rows.iter().find(|r| r.slot == 1).expect("slot 1");
    let symbols = s
        .station_shown()
        .expect("the view")
        .channels
        .iter()
        .map(|c| c.symbol.clone())
        .collect();
    (row.module.map(|m| m.to_string()), row.page.clone(), symbols)
}

/// A station of a CPU and an input card in a new project of pages 120 and 121, the card drawn on 120 and the station's
/// view open on it; the station.
fn card_on_120(s: &mut ShellModel) -> String {
    for folio in ["120", "121"] {
        let page = json!({"folio": folio, "type": "multi_line", "title": "Control"});
        done(s, "page.new", page);
    }
    done(s, "plc.new_station", json!({}));
    done(s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
    done(s, "plc.rack_add", json!({"part": "EW-GEN-DI-1"}));
    done(s, "plc.rack_create", json!({}));
    done(s, "plc.rack_select", json!({"slot": 1}));
    done(s, "plc.module_draw", json!({"folio": "120"}));
    let station = s.last_station().expect("the station").to_string();
    done(s, "plc.rack_editor", json!({"station": station}));
    done(s, "plc.rack_select", json!({"slot": 1}));
    station
}

/// The entries of the card's Move to page: its pages and the new page, by their words.
fn move_entries(s: &ShellModel) -> Vec<String> {
    ew_viewmodel::actions::station_tools(s)
        .into_iter()
        .find_map(|(_, e)| match e {
            ew_viewmodel::actions::MenuEntry::Submenu { items, .. }
                if items.iter().any(|i| i.id == "plc.module_move") =>
            {
                Some(items.into_iter().map(|i| i.label).collect())
            }
            _ => None,
        })
        .expect("Move to page's entries")
}

/// The card moved to a new page stands there selected, and the pane shows it as the count does: Properties showed the
/// new page while the HUD counted the card (the selection holds the card's device, which the page tables do not list).
#[test]
fn a_card_moved_to_a_new_page_shows_in_properties_where_it_is_counted() {
    let tmp = Tmp::new("card-move-new-props");
    let mut s = new_project(&tmp);
    card_on_120(&mut s);
    done(&mut s, "plc.module_move", json!({"folio": "new"}));
    let folio = s.canvas().expect("the new page").page().folio.clone();
    assert!(folio != "120" && folio != "121", "the new page shows: {folio}");
    assert!(s.canvas_selected() > 0, "the card is counted on {folio}");
    let sheet = s.property_grid().sheet().expect("a sheet");
    assert_ne!(sheet.sections[0].kind, "page", "the card's sheet on {folio}");
    s.shutdown();
}

/// Move to page's entries read as moves, not as Draw on page's, leave out the card's own page, and
/// "To a new page" makes the page after the card's, in its section, and moves the card there in one undo step.
#[test]
fn move_to_a_new_page_makes_the_page_and_moves_the_card_in_one_step() {
    let tmp = Tmp::new("card-move-new-page");
    let mut s = new_project(&tmp);
    let station = card_on_120(&mut s);
    let entries = move_entries(&s);
    assert!(
        entries.iter().all(|e| e.starts_with("To ")),
        "the entries read as moves: {entries:?}"
    );
    assert!(
        entries.iter().any(|e| e.starts_with("To page 121")),
        "{entries:?}"
    );
    assert!(
        !entries.iter().any(|e| e.starts_with("To page 120")),
        "not the card's own page: {entries:?}"
    );
    let pages = s.page_rows().len();
    let module = slot_one(&s).0;
    done(&mut s, "plc.module_move", json!({"folio": "new"}));
    let toast = s.toast().map(|t| t.text.clone()).unwrap_or_default();
    assert!(toast.contains("stands on the new page"), "{toast}");
    assert_eq!(s.page_rows().len(), pages + 1, "a page is made");
    done(&mut s, "plc.rack_editor", json!({"station": station}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    let (after_module, page, _) = slot_one(&s);
    assert_eq!(after_module, module, "the same card");
    let page = page.expect("drawn on a page");
    assert!(
        toast.contains(&format!("page {page}")),
        "the toast names {page}: {toast}"
    );
    assert!(page != "120" && page != "121", "a new page: {page}");
    // One undo step takes both back.
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.page_rows().len(), pages, "the page goes with one undo");
    s.shutdown();
}

#[test]
fn move_to_page_puts_a_drawn_card_on_another_page_as_the_same_card() {
    let tmp = Tmp::new("card-move-page");
    let mut s = new_project(&tmp);
    let station = card_on_120(&mut s);
    let channel = s.station_shown().expect("the view").channels[0]
        .channel
        .to_string();
    done(
        &mut s,
        "plc.rack_channel",
        json!({"channel": channel, "column": "symbol"}),
    );
    done(&mut s, "plc.rack_channel", json!({"text": "Door_closed"}));
    let before = slot_one(&s);
    assert_eq!(before.1.as_deref(), Some("120"), "drawn on 120 first");
    done(&mut s, "plc.module_move", json!({"folio": "121"}));
    done(&mut s, "plc.rack_editor", json!({"station": station}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    let after = slot_one(&s);
    assert_eq!(after.1.as_deref(), Some("121"), "drawn on 121 now");
    assert_eq!(
        (&after.0, &after.2),
        (&before.0, &before.2),
        "the same card, its symbol names kept"
    );
    s.shutdown();
}

/// The pairs the preview lists, one line each.
fn pairs(s: &ShellModel) -> Vec<String> {
    s.preview_pane()
        .notice_words()
        .into_iter()
        .filter(|n| n.contains("is kept as the pair of interruption points"))
        .collect()
}

/// The interruption points the page `folio` draws.
fn points_on(s: &mut ShellModel, folio: &str) -> usize {
    done(s, "page.goto", json!({"folio": folio}));
    let page = s.canvas().expect("the page").page();
    page.tables.reps.iter().filter(|r| r.ip.is_some()).count()
}

/// The junctions the page `folio` draws.
fn junctions_on(s: &mut ShellModel, folio: &str) -> usize {
    done(s, "page.goto", json!({"folio": folio}));
    s.canvas().expect("the page").page().tables.junctions.len()
}

/// A wired card's Move to page takes the move of the selected symbols: on the sample's PLC page its wires run to lines
/// of several junctions, which stay whole; the preview lists a pair for each wire, and Apply puts the same card there.
#[test]
fn a_card_whose_wire_runs_through_two_junctions_moves_with_a_pair_for_it() {
    let tmp = Tmp::new("card-move-page-wired");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "plc.rack_editor", json!({"station": "tag:-104A1"}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    let before = slot_one(&s);
    let lines = junctions_on(&mut s, "104");
    assert!(lines > 1, "lines of several junctions");
    done(&mut s, "plc.rack_editor", json!({"station": "tag:-104A1"}));
    done(&mut s, "plc.module_move", json!({"folio": "103"}));
    let kept = pairs(&s);
    assert!(!kept.is_empty(), "its wires are kept as pairs");
    assert!(
        kept.iter().all(|p| !p.contains("points IP")),
        "each named after its potential: {kept:?}"
    );
    assert_eq!(slot_one(&s), before, "nothing moves before Apply");
    done(&mut s, "preview.apply", json!({}));
    done(&mut s, "plc.rack_editor", json!({"station": "tag:-104A1"}));
    done(&mut s, "plc.rack_select", json!({"slot": 1}));
    let after = slot_one(&s);
    assert_eq!((&after.0, &after.2), (&before.0, &before.2), "the same card");
    assert_eq!(after.1.as_deref(), Some("103"));
    assert_eq!(junctions_on(&mut s, "104"), lines, "the lines stay whole");
    s.shutdown();
}

/// Move to page… offers the pages of the kind of the page shown: from a fluid page the other fluid pages, from a bus
/// page the other bus pages, never a schematic, and the symbols go there. It offered the schematics from every page.
#[test]
fn move_to_page_offers_the_pages_of_the_same_kind() {
    let tmp = Tmp::new("selection-move-page-kind");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    for (from, kind, to) in [("201", "fluid", "202"), ("105", "bus_topology", "106")] {
        done(
            &mut s,
            "page.new",
            json!({"folio": to, "type": kind, "title": "Extra"}),
        );
        done(&mut s, "page.goto", json!({"folio": from}));
        let symbols = |s: &ShellModel| -> Vec<String> {
            let reps = &s.canvas().expect("a page").page().tables.reps;
            reps.iter().map(|r| r.id.to_string()).collect()
        };
        let moving = symbols(&s);
        done(&mut s, "select.set", json!({ "ids": moving }));
        done(&mut s, "edit.move_to_page", json!({}));
        let form = s.palette().and_then(|p| p.form.clone()).expect("the question");
        let page = &form.fields[0];
        let words: Vec<String> = page.choices().iter().map(|c| page.choice_words(c)).collect();
        assert_eq!(words, [format!("To page {to} Extra"), "To a new page".to_owned()]);
        s.set_palette_field(0, to);
        assert_eq!(s.run_palette_selection(), Outcome::Done);
        done(&mut s, "preview.apply", json!({}));
        done(&mut s, "page.goto", json!({"folio": to}));
        let there = symbols(&s);
        assert!(moving.iter().all(|m| there.contains(m)), "{from} to {to}");
        done(&mut s, "edit.undo", json!({}));
    }
    s.shutdown();
}

/// Move to page… started without its page (its button, the right-click menu, the command search) asks for it: the
/// palette's form offers the other schematic pages, not the page shown, and a new page. It moves the selected symbols:
/// the first symbol of the sample's page 102 with a wire to what stays behind shows the preview of its pairs first,
/// nothing moved; Apply moves it and makes the pairs, one point of each on each page; one Undo takes them back.
#[test]
fn the_selected_symbols_move_to_another_page_after_the_preview_of_their_pairs() {
    let tmp = Tmp::new("selection-move-page");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let (on_102, on_103) = (points_on(&mut s, "102"), points_on(&mut s, "103"));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let devices: Vec<_> = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .reps
        .iter()
        .filter_map(|r| r.device)
        .collect();
    done(&mut s, "nav.show", json!({"record": devices[0].to_string()}));
    done(&mut s, "edit.move_to_page", json!({}));
    let form = s.palette().and_then(|p| p.form.clone()).expect("the question");
    assert_eq!(form.action, "edit.move_to_page");
    let page = &form.fields[0];
    let words: Vec<String> = page.choices().iter().map(|c| page.choice_words(c)).collect();
    assert_eq!(page.label(), "Page");
    assert!(words.iter().any(|e| e.starts_with("To page 103")), "{words:?}");
    assert!(!words.iter().any(|e| e.starts_with("To page 102")), "{words:?}");
    assert_eq!(words.last().map(String::as_str), Some("To a new page"));
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "ui.dismiss", json!({}));
    assert!(s.palette().is_none());
    let mut listed = 0;
    for d in devices {
        done(&mut s, "nav.show", json!({"record": d.to_string()}));
        // The question answered: page 103, then Enter; its foot said that a preview follows, and every move shows it.
        done(&mut s, "edit.move_to_page", json!({}));
        s.set_palette_field(0, "103");
        assert_eq!(s.run_palette_selection(), Outcome::Done);
        assert!(s.palette().is_none(), "the question closes");
        assert!(s.preview_summary().is_some(), "the preview comes first");
        listed = pairs(&s).len();
        if listed > 0 {
            break;
        }
        // A move without a pair: cancelled, the next symbol is tried.
        done(&mut s, "preview.cancel", json!({}));
    }
    assert!(
        listed > 0,
        "a symbol of page 102 with a wire to what stays behind"
    );
    assert_eq!(points_on(&mut s, "103"), on_103, "nothing moves before Apply");
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(
        points_on(&mut s, "102"),
        on_102 + listed,
        "a source point of each pair"
    );
    assert_eq!(
        points_on(&mut s, "103"),
        on_103 + listed,
        "a target point of each pair"
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        (points_on(&mut s, "102"), points_on(&mut s, "103")),
        (on_102, on_103),
        "one undo step"
    );
    s.shutdown();
}

/// Move to page's "To a new page" with a wire to what stays behind: the preview's summary says what moves where and
/// what its count of items is made of, and every cross-reference row names its page before its colon (the points the
/// move makes and the new page are the card's own, and a row read from the project as it stands had none); Apply
/// makes the page titled as the page moved from and shows it.
#[test]
fn to_a_new_page_previews_what_moves_and_takes_the_title_of_its_page() {
    let tmp = Tmp::new("move-new-page-preview");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(&mut s, "page.goto", json!({"folio": "102"}));
    let title = s.page_rows()[s.page_index()].title.clone();
    let devices: Vec<_> = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .reps
        .iter()
        .filter_map(|r| r.device)
        .collect();
    let mut cut = false;
    for d in devices {
        done(&mut s, "nav.show", json!({"record": d.to_string()}));
        done(&mut s, "edit.move_to_page", json!({"page": "new"}));
        if !pairs(&s).is_empty() {
            cut = true;
            break;
        }
        done(&mut s, "preview.cancel", json!({}));
    }
    assert!(cut, "a symbol of page 102 with a wire to what stays behind");
    let summary = s.preview_summary().expect("the card");
    let (lead, made_of) = summary.split_once(" \u{b7} ").expect("lead and count");
    assert!(
        lead.starts_with("Moves ") && lead.contains(" to the new page "),
        "{summary}"
    );
    let (count, kinds) = made_of.split_once(" items: ").expect("the count and its kinds");
    let sum: usize = kinds
        .split(", ")
        .map(|k| {
            k.split(' ')
                .next()
                .and_then(|n| n.parse::<usize>().ok())
                .unwrap_or(0)
        })
        .sum();
    assert_eq!(count.parse::<usize>().ok(), Some(sum), "{summary}");
    let xrefs = s.preview_pane().xrefs();
    assert!(!xrefs.is_empty(), "the points' references");
    assert!(xrefs.iter().all(|x| !x.folio.is_empty()), "{xrefs:?}");
    done(&mut s, "preview.apply", json!({}));
    let shown = &s.page_rows()[s.page_index()];
    assert!(shown.folio != "102", "the new page is shown");
    assert_eq!(shown.title, title, "titled as the page moved from");
    s.shutdown();
}

/// Move to page… is where a person looks for it: on the Page tab beside Copy pages…, and in the right-click menu of
/// selected symbols (a persona run found it only in the command search).
#[test]
fn move_to_page_is_on_the_page_tab_and_in_the_right_click_menu_of_symbols() {
    use ew_viewmodel::command_bar::{Group, MenuSpot, Tab, canvas_menu, command_bar_of};
    let tmp = Tmp::new("move-page-entry");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let rep = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device.is_some())
        .expect("a symbol")
        .id;
    done(&mut s, "select.set", json!({"ids": [rep.to_string()]}));
    let menu = canvas_menu(&s, MenuSpot::Object, None);
    let entry = menu
        .iter()
        .find(|i| i.id == "edit.move_to_page")
        .expect("in the right-click menu");
    assert_eq!((entry.label.as_str(), entry.enabled), ("Move to page…", true));
    let order = command_bar_of(&s, Tab::Page)
        .groups
        .into_iter()
        .find(|g| g.group == Group::Order)
        .expect("the Order group");
    assert!(
        order
            .buttons
            .iter()
            .any(|b| b.id == "edit.move_to_page" && b.enabled),
        "on the Page tab"
    );
    s.shutdown();
}

/// Move to page… is greyed until symbols are selected: with nothing selected and with only a wire selected, it
/// says to select the symbols to move, in the menu and on a call (it said "Nothing is selected" with a wire selected).
#[test]
fn move_to_page_asks_for_the_symbols_to_move() {
    let tmp = Tmp::new("move-page-symbols");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let gate = |s: &ShellModel| {
        ew_viewmodel::actions::find("edit.move_to_page")
            .expect("the action")
            .enabled_now(s)
            .err()
            .map(|t| t.key())
    };
    done(&mut s, "select.set", json!({"ids": []}));
    assert_eq!(gate(&s), Some("reason-move-select-symbols"), "nothing selected");
    let wire = s.canvas().expect("page 102").page().tables.connections[0]
        .id
        .to_string();
    done(&mut s, "select.set", json!({"ids": [wire]}));
    assert_eq!(gate(&s), Some("reason-move-select-symbols"), "a wire alone");
    assert_eq!(
        refused(&mut s, "edit.move_to_page", json!({"page": "103"})),
        "reason-move-select-symbols"
    );
    s.shutdown();
}

/// A symbol moved onto a page that draws something where it stood lands beside that, with the points that keep its
/// wires: a lamp of page 102 stood on page 104's 24 V line, and a lamp of page 104, on a line of several junctions,
/// goes to page 102. No page gets a fault it had not.
#[test]
fn a_moved_symbol_lands_clear_of_what_stands_on_the_page() {
    let tmp = Tmp::new("move-page-lands-clear");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    // The saved project: the faults of both pages, and a tag's symbol with where it stands on a page.
    let saved = || {
        let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the copy");
        session
    };
    let faults = || {
        let session = saved();
        ["102", "104"].map(|folio| session.layout_report(Some(folio)).expect("the page")[0].faults)
    };
    let before = faults();
    for (tag, from, to) in [("-102E1", "102", "104"), ("-104E2", "104", "102")] {
        let device = saved()
            .resolve_reference(&format!("tag:{tag}"))
            .expect("the lamp");
        let drawn = |s: &mut ShellModel, folio: &str| {
            done(s, "page.goto", json!({ "folio": folio }));
            (s.canvas().expect("the page").page().tables.reps.iter())
                .find(|r| r.device == Some(device))
                .map(|r| (r.id, r.pos))
        };
        let (rep, at) = drawn(&mut s, from).expect("the lamp's symbol");
        done(&mut s, "select.set", json!({"ids": [rep.to_string()]}));
        done(&mut s, "edit.move_to_page", json!({ "page": to }));
        done(&mut s, "preview.apply", json!({}));
        let (_, now) = drawn(&mut s, to).expect("the lamp on its new page");
        assert_ne!(now, at, "{tag}: where it stood something is drawn");
        done(&mut s, "file.save", json!({}));
        assert_eq!(faults(), before, "{tag}: the faults of pages 102 and 104");
    }
    s.shutdown();
}

/// A move that gives a device another location says so before Apply, and a page all of whose room another location's box
/// takes refuses it: a lamp a box puts in +FLD goes to page 104, which stands in +CAB.
#[test]
fn a_move_says_which_device_changes_location() {
    let tmp = Tmp::new("move-page-location");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let (session, _) = ew_api::Session::open_read_only(&tmp.sample_copy(), "test").expect("the copy");
    let lamp = session.resolve_reference("tag:-102E1").expect("the lamp");
    let node = |code: &str| {
        let all = session.layout_locations();
        all.into_iter().find(|(_, c)| c == code).expect("the location").0
    };
    let fence = |s: &mut ShellModel, location: &str, [x0, y0, x1, y1]: [i64; 4]| {
        let page = s.canvas().expect("a page").page().tables.page.to_string();
        let params = json!({"page": page, "style": "dotted", "assigns": {"location": node(location).to_string()},
            "outline": [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]});
        done(
            s,
            "command.run",
            json!({"cmd": "box.structure", "params": params}),
        );
    };
    let (rep, (x, y)) = (s.canvas().expect("page 102").page().tables.reps.iter())
        .find(|r| r.device == Some(lamp))
        .map(|r| (r.id, r.pos))
        .expect("the lamp's symbol");
    let by = 15_000_000;
    fence(&mut s, "+FLD", [x - by, y - by, x + by, y + by]);
    done(&mut s, "select.set", json!({"ids": [rep.to_string()]}));
    done(&mut s, "edit.move_to_page", json!({"page": "104"}));
    let words = s.preview_pane().notice_words();
    let line = "-102E1: location changes from +FLD to +CAB";
    assert!(words.iter().any(|n| n == line), "{words:?}");
    done(&mut s, "preview.cancel", json!({}));
    // Its own location again, and page 104 all in a box of the field.
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "page.goto", json!({"folio": "104"}));
    fence(&mut s, "+FLD", [0, 0, 420_000_000, 297_000_000]);
    done(&mut s, "page.goto", json!({"folio": "102"}));
    done(&mut s, "select.set", json!({"ids": [rep.to_string()]}));
    assert_eq!(
        refused(&mut s, "edit.move_to_page", json!({"page": "104"})),
        "reason-move-other-location"
    );
    s.shutdown();
}

/// A selected text moved with a symbol stays on its page: the preview says so first, one line counted, even where the
/// move keeps no wire as a pair; Apply moves the symbol and leaves the text, and one Undo takes the move back.
#[test]
fn a_text_selected_with_a_symbol_stays_and_the_preview_says_so() {
    let tmp = Tmp::new("move-page-text-stays");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let page = s.canvas().expect("page 102").page().tables.page.to_string();
    done(
        &mut s,
        "command.run",
        json!({"cmd": "item.place", "params": {
            "page": page, "kind": {"free_text": {"text": "stays here", "at": [100_000_000, 100_000_000]}}
        }}),
    );
    let text_on_102 = |s: &mut ShellModel| {
        done(s, "page.goto", json!({"folio": "102"}));
        let tables = &s.canvas().expect("page 102").page().tables;
        tables
            .items
            .iter()
            .find(|i| i.text.as_deref() == Some("stays here"))
            .map(|i| i.id)
    };
    let text = text_on_102(&mut s).expect("the text").to_string();
    let reps: Vec<String> = s
        .canvas()
        .expect("page 102")
        .page()
        .tables
        .reps
        .iter()
        .filter(|r| r.device.is_some())
        .map(|r| r.id.to_string())
        .collect();
    let line = "1 selected text or box stays on page 102";
    let mut moved = None;
    for rep in reps {
        done(&mut s, "select.set", json!({"ids": [rep, text]}));
        let out = s.dispatch("edit.move_to_page", &json!({"page": "103"}));
        if out == Outcome::Done && s.property_grid().card().is_some() {
            moved = Some(rep);
            break;
        }
        // A symbol whose wires the move cannot keep: the next.
        let _ = s.dispatch("preview.cancel", &json!({}));
    }
    let rep = moved.expect("a symbol of page 102 that moves");
    assert!(
        s.preview_pane().notice_words().iter().any(|n| n == line),
        "{:?}",
        s.preview_pane().notice_words()
    );
    let steps = s.revision();
    done(&mut s, "preview.apply", json!({}));
    assert_ne!(s.revision(), steps, "Apply moves");
    assert!(text_on_102(&mut s).is_some(), "the text stays");
    let on_102 = |s: &ShellModel| {
        s.canvas()
            .expect("page 102")
            .page()
            .tables
            .reps
            .iter()
            .any(|r| r.id.to_string() == rep)
    };
    assert!(!on_102(&s), "the symbol moved");
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "page.goto", json!({"folio": "102"}));
    assert!(on_102(&s), "one undo step");
    s.shutdown();
}
