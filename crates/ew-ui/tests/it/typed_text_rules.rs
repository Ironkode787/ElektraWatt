// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a text being typed (doc 16 §4.9.1), each in its own case in the window: a field scrolled away and back
//! (T1), what gives its text (T2), a text that is refused (T5), a field behind a tab (T7), and work in hand beside it
//! (§4.9.4).

use crate::field_gives_text::{close, in_page_table, page_101, save};
use crate::support::{Tmp, dispatch, off_chrome, on_sample, settle, view_tabs};
use crate::typed_text_walk::{a_box, click, focused, retype, row_key, wheel};

use egui::{Key, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT as _;
use ew_ui::app::App;
use ew_viewmodel::ew_api::part_box::gives_field;
use ew_viewmodel::navigators::NavKind;
use serde_json::json;

type Window = Harness<'static, App>;

/// The sample in a window so low that its lists scroll.
fn low(tmp: &Tmp) -> Window {
    let mut h = on_sample(tmp, "102");
    h.set_size(Vec2::new(1920.0, 640.0));
    settle(&mut h);
    h
}

/// Turns the wheel over the field with the keyboard until its list no longer draws it; where the pointer was.
fn scroll_away(h: &mut Window) -> Pos2 {
    let at = focused(h).expect("a field").1.center();
    wheel(h, at, -4000.0);
    assert!(focused(h).is_none(), "its row is not drawn");
    at
}

/// Turns the wheel at `at` back until the field is drawn again.
fn scroll_back(h: &mut Window, at: Pos2) {
    for _ in 0..400 {
        if focused(h).is_some() {
            return;
        }
        wheel(h, at, 20.0);
    }
    panic!(
        "its row comes back and takes the keyboard: {:?}",
        h.state().shell().typed()
    );
}

/// The text held and whether it was refused.
fn held(h: &Window) -> Option<(String, bool)> {
    let typed = h.state().shell().typed();
    typed.map(|t| (t.text.clone(), t.refused.is_some()))
}

fn toast(h: &Window) -> String {
    h.state()
        .shell()
        .toast()
        .map(|t| t.text.clone())
        .unwrap_or_default()
}

/// A title typed and its row scrolled out of the list: the shell has the text, and back on screen the field has it and
/// takes what is typed next (T1, T2: the wheel gives nothing).
#[test]
fn a_text_typed_and_scrolled_away_is_there_when_its_row_comes_back() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    in_page_table(&mut h, "Hall 2");
    let before = page_101(&h).1;
    let at = scroll_away(&mut h);
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(at + Vec2::splat(20.0)));
    h.run_ok();
    assert_eq!(held(&h), Some(("Hall 2".to_owned(), false)));
    assert_eq!(page_101(&h).1, before, "nothing gave it");
    scroll_back(&mut h, at);
    settle(&mut h);
    assert_eq!(focused(&h).expect("the field").0, "Hall 2");
    h.event(egui::Event::Text("6".to_owned()));
    settle(&mut h);
    assert_eq!(held(&h), Some(("Hall 26".to_owned(), false)), "typed on");
    h.state_mut().shell_mut().shutdown();
}

/// What gives a text whose field is not on screen (T2): Ctrl+S, which saves it with the project, and F2 in another list.
#[test]
fn the_next_command_gives_a_text_whose_field_is_not_on_screen() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    in_page_table(&mut h, "Hall 2");
    scroll_away(&mut h);
    save(&mut h);
    assert_eq!(page_101(&h).1, "Hall 2");
    assert!(!h.state().shell().is_dirty(), "and saved");
    assert_eq!(held(&h), None);

    in_page_table(&mut h, "Hall 3");
    scroll_away(&mut h);
    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    settle(&mut h);
    h.key_press(Key::F2);
    settle(&mut h);
    assert_eq!(page_101(&h).1, "Hall 3");
    h.state_mut().shell_mut().shutdown();
}

/// Typing on a cell whose row was scrolled away, and F2 there, bring its field on screen: every character typed is in it.
#[test]
fn a_cell_scrolled_away_comes_back_when_it_is_typed_in() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    in_page_table(&mut h, "Hall 2");
    scroll_away(&mut h);
    save(&mut h);
    assert!(focused(&h).is_none());
    for c in ["L", "i", "f", "t"] {
        h.event(egui::Event::Text(c.to_owned()));
        h.run_ok();
    }
    assert_eq!(focused(&h).expect("the field").0, "Lift");
    save(&mut h);
    let at = Pos2::new(300.0, 290.0);
    wheel(&mut h, at, -4000.0);
    h.key_press(Key::F2);
    settle(&mut h);
    assert_eq!(focused(&h).expect("the field").0, "Lift", "F2 on the same cell");
    h.state_mut().shell_mut().shutdown();
}

/// A click on another cell of the table that was scrolled gives the text, and the cell clicked has the cursor (T2).
#[test]
fn a_click_on_another_cell_gives_a_text_whose_field_is_not_on_screen() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    in_page_table(&mut h, "Hall 2");
    let row = page_101(&h).0;
    let at = scroll_away(&mut h);
    click(&mut h, at);
    settle(&mut h);
    assert_eq!(page_101(&h).1, "Hall 2");
    let pages = h.state().shell().nav(NavKind::Pages).expect("the pages");
    assert_ne!(pages.cursor_key().expect("a cursor"), row, "the clicked row");
    h.state_mut().shell_mut().shutdown();
}

/// A device renamed to a tag another has, its field scrolled away, then Ctrl+S: a toast names the field and quotes the
/// text, the project is saved without it, and the field has the text and its reason when its row comes back (T5). The window's
/// close button stops at it once and goes on at the second go (W4).
#[test]
fn a_refused_name_is_said_once_and_stops_quit_once() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    let row = row_key(&h, NavKind::Devices, "-102S1");
    dispatch(&mut h, "navigator.row", json!({"kind": "devices", "key": row}));
    dispatch(&mut h, "navigator.rename", json!({"kind": "devices"}));
    settle(&mut h);
    retype(&mut h, "-102S2");
    let at = scroll_away(&mut h);
    save(&mut h);
    assert_eq!(held(&h), Some(("-102S2".to_owned(), true)), "still held");
    assert!(toast(&h).contains("“-102S2” was not accepted."), "{}", toast(&h));
    assert_eq!(h.state().shell().banner(), None, "said once");
    assert!(!h.state().shell().is_dirty());
    scroll_back(&mut h, at);
    assert_eq!(focused(&h).expect("the field").0, "-102S2");

    close(&mut h);
    assert!(!h.state().shell().should_quit(), "it stops");
    assert!(toast(&h).contains("Choose Quit again"), "{}", toast(&h));
    close(&mut h);
    assert!(h.state().shell().should_quit(), "it goes on");
    h.state_mut().shell_mut().shutdown();
}

/// A title typed in Properties, its pane behind another tab, then F2 in the page list: the list's field opens and the
/// title is in the project (T7).
#[test]
fn a_field_behind_a_tab_gives_its_text() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    let title = "Pumps of hall 2";
    let row = {
        dispatch(&mut h, "props.project", json!({}));
        settle(&mut h);
        settle(&mut h);
        crate::grid_typing::row_key(&h, "Document title")
    };
    dispatch(&mut h, "props.edit", json!({ "row": row }));
    settle(&mut h);
    retype(&mut h, title);
    let behind: Vec<Pos2> = view_tabs(&h)
        .iter()
        .filter(|n| {
            use egui_kittest::kittest::NodeT as _;
            n.accesskit_node().is_selected() == Some(false)
        })
        .map(|n| n.rect().center())
        .collect();
    if let Some(at) = behind.last() {
        click(&mut h, *at);
        settle(&mut h);
    }
    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    settle(&mut h);
    h.key_press(Key::F2);
    settle(&mut h);
    assert_eq!(held(&h), None);
    dispatch(&mut h, "props.project", json!({}));
    settle(&mut h);
    settle(&mut h);
    assert_eq!(crate::grid_typing::row_text(&h, &row), title);
    h.state_mut().shell_mut().shutdown();
}

/// A title typed while a wire is half drawn, then Ctrl+S: the title is in the saved project and the wire is still in
/// hand (§4.9.4).
#[test]
fn a_wire_half_drawn_stays_in_hand_when_a_text_is_given() {
    let tmp = Tmp::new();
    let mut h = low(&tmp);
    dispatch(&mut h, "tool.wire", json!({}));
    dispatch(&mut h, "cursor.set", json!({"pin": "-102F1:1"}));
    dispatch(&mut h, "canvas.activate", json!({}));
    settle(&mut h);
    let tool = |h: &Window| {
        let tool = h.state().shell().tool();
        (tool.name(), tool.state())
    };
    let drawn = tool(&h);
    assert_eq!(drawn, ("wire", "routing"));
    in_page_table(&mut h, "Hall 2");
    save(&mut h);
    assert_eq!(page_101(&h).1, "Hall 2");
    assert!(!h.state().shell().is_dirty());
    assert_eq!(tool(&h), drawn, "its first end stands");
    h.state_mut().shell_mut().shutdown();
}

/// A voltage a pin cannot give stays on the sheet with its reason, and the shell does not hold it beside that (§4.9.4):
/// what the pin carries mends it, and nothing says that it was not taken.
#[test]
fn a_voltage_the_sheet_keeps_is_mended_by_what_the_pin_carries() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    a_box(&mut h);
    dispatch(&mut h, "part.pin", json!({"pin": 1, "role": "m"}));
    settle(&mut h);
    let gives = "Output voltage of pin M";
    let shown = |h: &Window| {
        let field = off_chrome(h, gives).expect("the field");
        field.accesskit_node().value().unwrap_or_default()
    };
    let reason = |h: &Window| {
        let place = h.state().shell().parts_place().expect("Parts");
        let open = place.sheet.as_ref().expect("the sheet");
        open.sheet.message(&gives_field(1)).is_some()
    };
    off_chrome(&h, gives).expect("the field").focus();
    settle(&mut h);
    retype(&mut h, "5 V DC");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!((shown(&h), reason(&h)), ("5 V DC".to_owned(), true), "as typed");
    assert_eq!(held(&h), None, "the sheet has it");
    dispatch(&mut h, "part.pin", json!({"pin": 1, "role": "l_plus"}));
    settle(&mut h);
    assert_eq!((shown(&h), reason(&h)), ("5 V DC".to_owned(), false), "mended");
    assert_eq!(h.state().shell().refused_words(), None);
    h.state_mut().shell_mut().shutdown();
}
