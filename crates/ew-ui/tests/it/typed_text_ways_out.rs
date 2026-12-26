// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is typed or chosen in the window and in no project yet, by the steps a person takes (doc 16 §4.9): the window's
//! close button stops at it, a question gives it back, and a refused text stays in its field while others are typed in.
//! Every holder, way out and answer is walked in the view-model's `start/ways_out.rs`.

use crate::field_gives_text::{close, save};
use crate::support::{Tmp, dispatch, on_sample, set_function_text, settle};
use crate::typed_text_walk::{click, focused, retype, row_key};

use egui::{Key, Modifiers, Role, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::leave::Holder;
use ew_viewmodel::shell::{Dialog, ShellModel};
use serde_json::json;

type Window = Harness<'static, App>;
/// What types a text somewhere in the window.
type Types = fn(&mut Window, &str);

fn shell(h: &Window) -> &ShellModel {
    h.state().shell()
}

fn toast(h: &Window) -> String {
    shell(h).toast().map(|t| t.text.clone()).unwrap_or_default()
}

fn in_field(h: &Window) -> Option<String> {
    focused(h).map(|(text, _)| text)
}

/// The Text tool's popup, with `text` typed in it.
fn in_popup(h: &mut Window, text: &str) {
    dispatch(h, "tool.text", json!({}));
    let at = json!({"x_mm": 50.0, "y_mm": 50.0});
    dispatch(h, "canvas.press", at.clone());
    dispatch(h, "canvas.release", at);
    settle(h);
    retype(h, text);
}

/// The title block's form, with `text` typed in its first field.
fn in_form(h: &mut Window, text: &str) {
    dispatch(h, "page.title_block", json!({}));
    settle(h);
    retype(h, text);
}

/// F2 on `device` in the device list, whose name comes selected, and `name` typed over it.
fn rename(h: &mut Window, device: &str, name: &str) {
    dispatch(h, "navigator.show", json!({"kind": "devices"}));
    let row = row_key(h, NavKind::Devices, device);
    dispatch(h, "navigator.row", json!({"kind": "devices", "key": row}));
    let list = json!({"area": "navigator", "kind": "devices"});
    dispatch(h, "ui.focus", list);
    settle(h);
    h.key_press(Key::F2);
    settle(h);
    for c in name.chars() {
        h.event(egui::Event::Text(c.to_string()));
        h.run_ok();
    }
    assert_eq!(in_field(h).as_deref(), Some(name), "typed over the name");
}

/// The window's close button on a project with nothing to save: it closed over a text in the Text tool's popup and over
/// a form filled in, without a word. Ctrl+S says that they are not in what it saved; the second go goes on.
#[test]
fn the_close_button_stops_at_a_popup_and_at_a_form() {
    let kinds: [(&str, Types); 2] = [("a popup", in_popup), ("a form", in_form)];
    for (what, typed) in kinds {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "102");
        typed(&mut h, "Typed and nowhere else");
        save(&mut h);
        assert!(toast(&h).contains("not finished"), "{what}: {}", toast(&h));
        assert!(!shell(&h).is_dirty(), "{what}: nothing to save");
        close(&mut h);
        assert!(!shell(&h).should_quit(), "{what}: it stops");
        assert_eq!(
            in_field(&h).as_deref(),
            Some("Typed and nowhere else"),
            "{what}: with its text and the keyboard"
        );
        close(&mut h);
        assert!(shell(&h).should_quit(), "{what}: it goes on");
        h.state_mut().shell_mut().shutdown();
    }
}

/// A form filled in further after a way out stopped at it: the next way out closed the program over what was typed since.
/// It stops again; Apply takes the toast that says a form is not finished with it.
#[test]
fn typing_on_in_a_form_stops_the_close_button_again() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    in_form(&mut h, "Hall");
    close(&mut h);
    assert!(shell(&h).dialog_refusal().is_some(), "it stops");
    h.event(egui::Event::Text(" 3".to_owned()));
    settle(&mut h);
    assert_eq!(in_field(&h).as_deref(), Some("Hall 3"));
    let said = shell(&h).dialog_refusal();
    close(&mut h);
    assert!(!shell(&h).should_quit(), "it stops again");
    assert_eq!(said, None, "what it said was over at the typing");
    save(&mut h);
    let says = |h: &Window| {
        let shown = shell(h).notifications().visible();
        shown.iter().any(|n| n.text.contains("not finished"))
    };
    assert!(says(&h));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(shell(&h).dialog().is_none(), "applied");
    assert!(!says(&h), "it is finished");
    h.state_mut().shell_mut().shutdown();
}

/// F2 on another row while a name is refused: it opens that row, where the refused row's opened again without the
/// keyboard.
#[test]
fn f2_on_another_row_opens_that_row_while_a_name_is_refused() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    rename(&mut h, "-102S1", "-102S2");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(shell(&h).held(Holder::Text).is_some());
    rename(&mut h, "-102E1", "-102E9");
    h.state_mut().shell_mut().shutdown();
}

/// Stay in the question about the project, asked over a form and over a popup: each is there again with its text and the
/// keyboard. The question took the form's place, and the popup had no keyboard.
#[test]
fn stay_gives_back_what_the_question_stood_over() {
    let kinds: [(Holder, Types); 2] = [(Holder::Form, in_form), (Holder::Tool, in_popup)];
    for (holder, typed) in kinds {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "102");
        set_function_text(&mut h, "Changed");
        typed(&mut h, "Typed and nowhere else");
        close(&mut h);
        close(&mut h);
        let asks = matches!(shell(&h).dialog(), Some(Dialog::ConfirmDiscard { .. }));
        assert!(asks, "{holder:?}: the second go comes to the project");
        h.key_press(Key::Escape);
        settle(&mut h);
        assert!(!shell(&h).should_quit(), "{holder:?}");
        assert!(shell(&h).held(holder).is_some(), "{holder:?} is there again");
        h.event(egui::Event::Text("!".to_owned()));
        settle(&mut h);
        let typed_on = in_field(&h);
        assert_eq!(
            typed_on.as_deref(),
            Some("Typed and nowhere else!"),
            "{holder:?}: typed on"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// A parts table read into Parts, whose columns the person maps, and the window's close button: it closed without a word.
#[test]
fn the_close_button_asks_about_an_imports_set() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    let file = tmp.0.join("own.csv");
    std::fs::write(&file, "Nummer;Omschrijving\nOWN-1;Relay\n").expect("the table");
    let path = file.to_string_lossy();
    dispatch(&mut h, "parts.import", json!({ "path": path }));
    crate::support::finish_jobs(&mut h);
    settle(&mut h);
    close(&mut h);
    assert!(!shell(&h).should_quit());
    let asked = h.query_by_label("Save the parts of own.csv to My parts?");
    assert!(asked.is_some(), "it names the file");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(shell(&h).import_set().is_some(), "Stay leaves the set");
    h.state_mut().shell_mut().shutdown();
}

/// A name another device has, then a text typed in another field: the name's reason went at the first character while its
/// field went on showing the name, and Quit passed. Now the field keeps both, in view, until Escape in that field; Escape
/// in the Text tool's popup leaves it.
#[test]
fn a_refused_name_stays_with_its_reason_while_others_are_typed_in() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    rename(&mut h, "-102S1", "-102S2");
    h.key_press(Key::Enter);
    settle(&mut h);
    let refused = |h: &Window| shell(h).held(Holder::Text).is_some();
    assert!(refused(&h));
    in_popup(&mut h, "Pump");
    h.key_press(Key::Escape);
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(shell(&h).text_popup().is_none(), "Escape closed the popup");
    assert!(refused(&h), "and left the name");
    crate::field_gives_text::in_page_table(&mut h, "Hall 2");
    save(&mut h);
    assert_eq!(crate::field_gives_text::page_101(&h).1, "Hall 2");
    let status = h.query_by_label_contains("1 text not applied");
    assert!(status.is_some(), "the status bar does not say Saved");
    dispatch(&mut h, "navigator.table", json!({"kind": "pages", "on": false}));
    dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
    settle(&mut h);
    let name = |h: &Window| {
        h.query_all_by_role(Role::TextInput)
            .find(|n| n.accesskit_node().value().as_deref() == Some("-102S2"))
            .map(|n| n.rect().center())
    };
    let at = name(&h).expect("its field shows it");
    close(&mut h);
    assert!(!shell(&h).should_quit(), "the close button stops at it");
    click(&mut h, at);
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!refused(&h) && name(&h).is_none(), "Escape in its field drops it");
    h.state_mut().shell_mut().shutdown();
}

/// A refused name on the last row in view: its reason and its button are brought into view.
#[test]
fn a_refusal_on_the_last_row_comes_into_view() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    rename(&mut h, "-102S1", "-102S2");
    // The window so low that its row is the last one over the status bar.
    let row = focused(&h).expect("its field").1.bottom();
    h.set_size(Vec2::new(1920.0, row + 40.0));
    settle(&mut h);
    assert_eq!(in_field(&h).as_deref(), Some("-102S2"), "still in its field");
    h.key_press(Key::Enter);
    settle(&mut h);
    let why = shell(&h).nav_rename_error().map(|(m, _)| m).expect("its reason");
    let lines = crate::support::shapes(&h);
    let shown = lines.iter().any(|(shape, clip)| {
        matches!(shape, egui::Shape::Text(t) if t.galley.text().contains(why.as_str())
            && clip.expand(1.0).contains_rect(t.galley.rect.translate(t.pos.to_vec2())))
    });
    assert!(shown, "{why}");
    h.state_mut().shell_mut().shutdown();
}

/// Close in Text styles is no Escape: a refused height keeps the dialog, whose Escape then drops it (T8).
#[test]
fn close_in_text_styles_stops_at_a_refused_height() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "text_styles.open", json!({"style": "marker"}));
    settle(&mut h);
    let height = h.get_all_by_role(Role::TextInput).find(|n| {
        let height = n.accesskit_node().value().unwrap_or_default();
        height.parse::<f64>().is_ok()
    });
    let at = height.expect("a style's height").rect().center();
    click(&mut h, at);
    settle(&mut h);
    retype(&mut h, "large");
    let button = |h: &Window| h.get_by_role_and_label(Role::Button, "Close").rect().center();
    let at = button(&h);
    click(&mut h, at);
    settle(&mut h);
    assert!(shell(&h).dialog().is_some(), "it stays open");
    assert_eq!(button(&h), at, "Close stands still");
    let reasons = h.query_all_by_label_contains("is not a height").count();
    assert_eq!(reasons, 1, "the reason is said once");
    assert!(shell(&h).held(Holder::Text).is_some());
    h.state_mut().shell_mut().shutdown();
}

/// Ctrl+K and Ctrl+Q reach the window from inside a field.
#[test]
fn the_windows_keys_work_inside_a_field() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    crate::field_gives_text::in_page_table(&mut h, "Hall 2");
    h.key_press_modifiers(Modifiers::COMMAND, Key::K);
    settle(&mut h);
    assert!(shell(&h).palette().is_some(), "the command search");
    h.key_press(Key::Escape);
    settle(&mut h);
    crate::field_gives_text::in_page_table(&mut h, "Hall 3");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Q);
    settle(&mut h);
    let asks = matches!(shell(&h).dialog(), Some(Dialog::ConfirmDiscard { .. }));
    assert!(asks, "Quit asks about the title it gave");
    h.state_mut().shell_mut().shutdown();
}
