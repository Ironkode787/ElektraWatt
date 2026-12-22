// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A click does what the same key does, and nothing moves under the pointer that is about to press it: the page list, the
//! Join list, the tube list, a form's and a card's text fields, a row's menu, a property row's chevron.

use crate::pneumatics_from_nothing::{fluid_page, right_click};
use crate::relays_paste_and_ip_wires::{click, key, new_project, place_relay, starting_with};
use crate::support::{Tmp, dispatch, driver_on_sample, on_sample, settle, texts};

use egui::{Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_ui::visual::{Driver, Input};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Dialog, Outcome};
use serde_json::{Value, json};

fn act(d: &mut Driver, action: &str, params: Value) {
    assert_eq!(d.shell_mut().dispatch(action, &params), Outcome::Done, "{action}");
    press(d, &Input::Wait { ms: 50 });
}

fn press(d: &mut Driver, input: &Input) {
    d.input(input);
    d.settle();
}

/// The page list's rows on show, by their names, each with its middle in the window.
fn page_rows(d: &mut Driver) -> Vec<(String, (i64, i64))> {
    let names: Vec<String> = (d.shell_mut().shown_rows(NavKind::Pages).into_iter())
        .map(|r| r.name)
        .collect();
    let mut rows: Vec<(String, (i64, i64))> = (d.labels().into_iter())
        .filter(|(l, _)| names.contains(l))
        .map(|(l, at)| (l.trim_end_matches(", current").to_owned(), at))
        .collect();
    rows.sort_by_key(|(_, at)| at.1);
    rows.dedup_by(|a, b| a.0 == b.0);
    rows
}

/// A click on a row at the bottom or the top of the page list selected it and scrolled the list, so that the second
/// click of a double click opened another page.
#[test]
fn a_click_on_the_page_lists_first_or_last_row_leaves_the_list_where_it_is() {
    let tmp = Tmp::new();
    let mut d = driver_on_sample(&tmp, "101");
    d.enable_accesskit();
    press(&mut d, &Input::Wait { ms: 50 });
    let rows = page_rows(&mut d);
    let middle = rows[rows.len() / 2].1;
    press(
        &mut d,
        &Input::Scroll {
            at: middle,
            dx: 0,
            dy: 8,
            mods: Modifiers::NONE,
        },
    );
    for last in [true, false] {
        let rows = page_rows(&mut d);
        let (name, at) = if last { rows.last() } else { rows.first() }.unwrap().clone();
        press(&mut d, &click(at));
        assert_eq!(page_rows(&mut d), rows, "the list stays when {name} is clicked");
    }
    d.shell_mut().shutdown();
}

/// Opening or closing a dock (Messages) rebuilt the panes and put each list back where it stood before: the page list
/// jumped between a look at it and the click.
#[test]
fn closing_messages_leaves_the_page_list_where_it_is() {
    let tmp = Tmp::new();
    let mut d = driver_on_sample(&tmp, "101");
    d.enable_accesskit();
    act(&mut d, "messages.show", json!({"on": true}));
    act(&mut d, "navigator.show", json!({"kind": "pages"}));
    let middle = page_rows(&mut d)[2].1;
    press(
        &mut d,
        &Input::Scroll {
            at: middle,
            dx: 0,
            dy: 8,
            mods: Modifiers::NONE,
        },
    );
    let before = page_rows(&mut d);
    act(&mut d, "messages.show", json!({"on": false}));
    let after = page_rows(&mut d);
    assert_eq!(after[0], before[0], "the first row stands where it stood");
    d.shell_mut().shutdown();
}

/// The Join list followed the pointer, so a click on its row landed beside it, closed the list and left the ghost a new
/// device; the keys joined.
#[test]
fn a_click_on_the_join_lists_row_joins_as_enter_does() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.enable_accesskit();
    press(&mut d, &Input::Wait { ms: 50 });
    place_relay(&mut d, (900, 450));
    act(
        &mut d,
        "place.pick",
        json!({"symbol": "ew.iec.contact-co@qet10", "letter": "K"}),
    );
    press(&mut d, &Input::Hover { at: (1100, 450) });
    press(&mut d, &key("j"));
    let row = {
        let rows = &d.shell_mut().chooser().expect("the Join list").rows;
        rows.iter()
            .find(|r| r.name == "-1K1")
            .expect("the relay's row")
            .name
            .clone()
    };
    let at = starting_with(&d, &row);
    press(&mut d, &click(at));
    assert!(d.shell_mut().chooser().is_none(), "the click chose");
    let ghost = d.shell_mut().tool().ghost();
    assert!(
        matches!(&ghost, Some(ew_viewmodel::tools::Ghost::Place { target: "join", tag: Some(t), .. }) if t == "-1K1"),
        "{ghost:?}"
    );
    d.shell_mut().shutdown();
}

/// Unticking "Make this the project's default" closed the tube list and chose No size; the tube picked next went to the
/// page under it.
#[test]
fn a_tube_is_picked_after_its_default_tick_is_cleared() {
    let tmp = Tmp::new();
    let mut d = fluid_page(&tmp);
    d.enable_accesskit();
    act(&mut d, "tool.fluid_line", json!({}));
    let tick = d
        .find("Make this the project's default")
        .expect("the list is open");
    press(&mut d, &click(tick));
    let row = starting_with(&d, "6/4 mm PU");
    press(&mut d, &click(row));
    let card = d.shell_mut().tube_card().expect("the tube card");
    assert!(card.tube.starts_with("6/4 mm PU"), "{}", card.tube);
    assert_eq!(card.default, None, "not the project's default");
    assert!(
        d.find("Make this the project's default").is_none(),
        "the pick closes the list"
    );
    d.shell_mut().shutdown();
}

/// A click in the field labelled `label`, then `text` typed in it.
fn fill(h: &mut Harness<'_, App>, label: &str, text: &str) {
    let at = h.get_by_role_and_label(Role::TextInput, label).rect().center();
    h.hover_at(at);
    settle(h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(h);
    for c in text.chars() {
        h.event(egui::Event::Text(c.to_string()));
        settle(h);
    }
}

fn holds(h: &Harness<'_, App>, label: &str) -> String {
    (h.get_by_role_and_label(Role::TextInput, label).accesskit_node())
        .value()
        .unwrap_or_default()
}

/// Terminal…: the line that says the part was replaced went at the first letter typed in the next field, and the letters
/// after it were lost.
#[test]
fn a_forms_field_keeps_the_keys_when_the_line_above_it_changes() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "tool.place_terminal", json!({}));
    settle(&mut h);
    let form = |h: &Harness<'_, App>| match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => f.clone(),
        other => panic!("Terminal…'s form: {other:?}"),
    };
    let kind = (form(&h).fields.into_iter())
        .find(|f| f.name == "kind")
        .expect("Kind");
    let other = (kind.options.iter())
        .find(|(v, _)| *v != kind.value && v.contains("terminal"))
        .expect("another kind");
    h.state_mut().shell_mut().set_form_field("kind", &other.0);
    settle(&mut h);
    let note =
        |h: &Harness<'_, App>| (texts(h).iter()).any(|t| t.galley.text().contains("Part now proposes"));
    assert!(
        note(&h),
        "the part was replaced, which its line says: {:?}",
        form(&h)
    );
    fill(&mut h, "From number", "12");
    assert_eq!(holds(&h, "From number"), "12");
    assert!(note(&h), "a number is no other part: the line stays");
    h.state_mut().shell_mut().shutdown();
}

/// The Drive card emptied a value when its field was left by a click; Tab kept it.
#[test]
fn a_cards_field_left_by_a_click_keeps_what_was_typed() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "201");
    let spare = json!({"terminal": "tag:-201K1", "position": 3});
    dispatch(&mut h, "fluid.drive", spare);
    settle(&mut h);
    fill(&mut h, "Load", "120");
    fill(&mut h, "Cycles per minute", "30");
    assert_eq!(holds(&h, "Load"), "120");
    h.state_mut().shell_mut().shutdown();
}

/// A row's menu opened at the row's left end, 470 px from the pointer on a wide row.
#[test]
fn a_rows_menu_opens_at_the_pointer() {
    let tmp = Tmp::new();
    let mut d = driver_on_sample(&tmp, "101");
    d.enable_accesskit();
    act(&mut d, "navigator.show", json!({"kind": "strips"}));
    let row = d.find("-X1011, strip").expect("the strip's row");
    // Right of the name's middle, as a person hits a row.
    let at = (row.0 + 150, row.1);
    press(&mut d, &right_click(at));
    let entry = starting_with(&d, "Place terminals on a page…");
    assert!(entry.0 > at.0, "{entry:?} is right of the pointer at {at:?}");
    d.shell_mut().shutdown();
}

/// A property row's chevron and chip moved aside when the row was hovered, and "…" took their place under the pointer.
#[test]
fn a_property_row_keeps_its_place_when_it_is_hovered() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    let strip = json!({ "refs": ["tag:-X1011"] });
    dispatch(&mut h, "select.set", strip);
    settle(&mut h);
    let label = "Effective location";
    let row = h.get_by_role_and_label(Role::Group, label).rect();
    // The texts of the row: its label, its value and its chip.
    let of_row = |h: &Harness<'_, App>| -> Vec<(String, egui::Pos2)> {
        (texts(h).iter())
            .filter(|t| row.y_range().contains(t.pos.y + t.galley.size().y / 2.0) && t.pos.x >= row.left())
            .filter(|t| t.pos.x < row.left() + 500.0)
            .map(|t| (t.galley.text().to_owned(), t.pos))
            .collect()
    };
    let before = of_row(&h);
    assert!(before.len() > 2, "label, value and chip: {before:?}");
    h.hover_at(row.center());
    settle(&mut h);
    assert_eq!(of_row(&h), before);
    // The "…" button leaves the cell's end to the list's chevron.
    let more = h.get_by_label(&format!("Actions of {label}")).rect();
    let cell = (h.get_all_by_role(Role::ComboBox))
        .map(|n| n.rect())
        .find(|r| row.y_range().contains(r.center().y))
        .expect("the row's list");
    assert!(more.right() + 16.0 <= cell.right(), "{more:?} in {cell:?}");
    h.state_mut().shell_mut().shutdown();
}
