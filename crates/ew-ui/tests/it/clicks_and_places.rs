// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A click does what the same key does, and nothing moves under the pointer that is about to press it: the page list, the
//! Join list, the tube list, a form's and a card's text fields, a row's menu, a property row's chevron.

use crate::cell_editor_text::channel;
use crate::grid_typing::{row_key, row_text};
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

/// The page gone to from the page itself came into view as the last row of the list, with nothing to see of what follows.
#[test]
fn a_page_gone_to_shows_the_row_after_it_in_the_list() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    let all = h.state().shell().shown_rows(NavKind::Pages);
    let mut lowest = f32::NEG_INFINITY;
    for (i, row) in all.iter().enumerate() {
        // A folio's row starts with its number; a heading's leads nowhere.
        let folio = (row.name.split_whitespace().next().unwrap_or_default()).trim_end_matches(',');
        let params = json!({ "folio": folio });
        if h.state_mut().shell_mut().dispatch("page.goto", &params) != Outcome::Done {
            continue;
        }
        settle(&mut h);
        let at = (h.get_all_by_role(Role::TreeItem))
            .find(|n| (n.accesskit_node().label()).is_some_and(|l| l.contains(", current")))
            .expect("the page's row")
            .rect();
        let list = (h.get_all_by_role(Role::Tree))
            .map(|n| n.rect())
            .find(|r| r.contains(at.center()))
            .expect("in its list");
        if i + 1 < all.len() {
            assert!(
                at.bottom() + at.height() <= list.bottom() + 1.0,
                "{folio} is the last row on show"
            );
            lowest = lowest.max(at.bottom() + 2.0 * at.height() - list.bottom());
        }
    }
    assert!(lowest > 0.0, "the list scrolled for one of them");
    h.state_mut().shell_mut().shutdown();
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

/// A click in the middle of the control `role` labelled `label`.
pub(crate) fn click_on(h: &mut Harness<'_, App>, role: Role, label: &str) {
    let at = h.get_by_role_and_label(role, label).rect().center();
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
}

/// A click in the field labelled `label`, then `text` typed in it.
pub(crate) fn fill(h: &mut Harness<'_, App>, label: &str, text: &str) {
    click_on(h, Role::TextInput, label);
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
    let note = |h: &Harness<'_, App>| {
        (texts(h).iter()).any(|t| t.galley.text().contains("is now proposed under Part"))
    };
    assert!(
        note(&h),
        "the part was replaced, which its line says: {:?}",
        form(&h)
    );
    fill(&mut h, "First name, or all names", "12");
    assert_eq!(holds(&h, "First name, or all names"), "12");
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

/// The Drive card's header stands above its fields, so its Apply and its Next position ran before the field their click
/// left had sent its text: the cylinder was drawn without its function, and the text landed on the next position.
#[test]
fn a_cards_button_acts_on_the_field_its_click_left() {
    for button in ["Apply", "Next position"] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "201");
        let spare = json!({"terminal": "tag:-201K1", "position": 3});
        dispatch(&mut h, "fluid.drive", spare);
        settle(&mut h);
        fill(&mut h, "Function", "Press the lid");
        click_on(&mut h, Role::Button, button);
        dispatch(&mut h, "find.open", json!({}));
        dispatch(&mut h, "find.text", json!({"text": "Press the lid"}));
        dispatch(&mut h, "find.run", json!({}));
        settle(&mut h);
        let hits = h
            .state()
            .shell()
            .find_state()
            .results()
            .map_or(0, |r| r.hits.len());
        assert!(hits > 0, "{button}: the cylinder has the function typed");
        h.state_mut().shell_mut().shutdown();
    }
}

/// Save in the bar wrote the file before the Properties field its click left had sent its text: the project was saved
/// without the title typed, and had unsaved changes at once.
#[test]
fn save_takes_the_property_its_click_left() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "props.project", json!({}));
    settle(&mut h);
    settle(&mut h);
    let row = row_key(&h, "Document title");
    dispatch(&mut h, "props.edit", json!({ "row": row }));
    settle(&mut h);
    for c in "Clamp station".chars() {
        h.event(egui::Event::Text(c.to_string()));
        settle(&mut h);
    }
    click_on(&mut h, Role::Button, "Save");
    settle(&mut h);
    assert!(!h.state().shell().is_dirty(), "saved with what was typed");
    assert_eq!(row_text(&h, &row), "Clamp station");
    h.state_mut().shell_mut().shutdown();
}

/// The Join list put its first row back into view in every frame, so the wheel moved nothing and only the rows on show
/// could be clicked; so did the results of Find, the glossary and every list of a property's values.
#[test]
fn the_wheel_scrolls_the_join_list_and_a_click_takes_the_row_under_it() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    d.enable_accesskit();
    press(&mut d, &Input::Wait { ms: 50 });
    for i in 0..14 {
        place_relay(&mut d, (700 + 60 * (i % 7), 350 + 150 * (i / 7)));
    }
    act(
        &mut d,
        "place.pick",
        json!({"symbol": "ew.iec.contact-co@qet10", "letter": "K"}),
    );
    press(&mut d, &Input::Hover { at: (1100, 650) });
    press(&mut d, &key("j"));
    let rows = d.shell_mut().chooser().expect("the Join list").rows.clone();
    let (first, last) = (rows[0].name.clone(), rows.last().unwrap().name.clone());
    let at = starting_with(&d, &first);
    let top = |d: &Driver| starting_with(d, &first).1;
    press(
        &mut d,
        &Input::Scroll {
            at,
            dx: 0,
            dy: 40,
            mods: Modifiers::NONE,
        },
    );
    press(&mut d, &Input::Wait { ms: 300 });
    assert!(top(&d) < at.1, "the list moved up under the wheel");
    let to = starting_with(&d, &last);
    press(&mut d, &click(to));
    assert!(d.shell_mut().chooser().is_none(), "the click chose");
    let ghost = d.shell_mut().tool().ghost();
    assert!(
        matches!(&ghost, Some(ew_viewmodel::tools::Ghost::Place { target: "join", tag: Some(t), .. }) if *t == last),
        "{ghost:?} for {last}"
    );
    d.shell_mut().shutdown();
}

/// The results of Find stay where the wheel put them, and the next result a key goes to comes into view again.
#[test]
fn the_wheel_scrolls_the_results_of_find() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "find.open", json!({}));
    dispatch(&mut h, "find.text", json!({"text": "10"}));
    dispatch(&mut h, "find.run", json!({}));
    settle(&mut h);
    let shown = |h: &Harness<'_, App>| -> Vec<String> {
        (h.get_all_by_role(Role::ListBoxOption))
            .filter_map(|n| n.accesskit_node().label())
            .collect()
    };
    let list = h.get_all_by_role(Role::ListBoxOption).next().unwrap().rect();
    let before = shown(&h);
    h.hover_at(list.center());
    settle(&mut h);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -300.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    for _ in 0..10 {
        settle(&mut h);
    }
    assert_ne!(shown(&h)[0], before[0], "the wheel moved the results");
    dispatch(&mut h, "find.row", json!({"to": 2}));
    settle(&mut h);
    assert!(
        shown(&h).contains(&before[1]),
        "the row the keys go to comes into view"
    );
    h.state_mut().shell_mut().shutdown();
}

/// One rule for every field: a click elsewhere takes what was typed, Escape cancels. A name in a list dropped it at a
/// click.
#[test]
fn a_click_elsewhere_takes_a_name_typed_in_a_list() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    for (keep, name) in [(true, "-101K77"), (false, "-101K78")] {
        dispatch(&mut h, "navigator.show", json!({"kind": "devices"}));
        settle(&mut h);
        let row = h.state_mut().shell_mut().shown_rows(NavKind::Devices);
        let row = row
            .iter()
            .find(|r| r.name.starts_with("-101"))
            .expect("a device")
            .key
            .clone();
        dispatch(&mut h, "navigator.row", json!({"kind": "devices", "key": row}));
        dispatch(&mut h, "navigator.rename", json!({"kind": "devices"}));
        settle(&mut h);
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
        for c in name.chars() {
            h.event(egui::Event::Text(c.to_string()));
            settle(&mut h);
        }
        if keep {
            click_on(&mut h, Role::Button, "Save");
        } else {
            h.key_press(egui::Key::Escape);
        }
        settle(&mut h);
        let rows = h.state_mut().shell_mut().shown_rows(NavKind::Devices);
        assert_eq!(rows.iter().any(|r| r.name.starts_with(name)), keep, "{name}");
    }
    h.state_mut().shell_mut().shutdown();
}

/// The rack's cells and tags dropped what was typed at a click elsewhere.
#[test]
fn a_click_elsewhere_takes_a_text_typed_in_the_rack() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "navigator.show", json!({"kind": "plc"}));
    settle(&mut h);
    let (_, channel, module, station, _) = channel(&h);
    dispatch(&mut h, "plc.rack_editor", json!({"station": station}));
    dispatch(&mut h, "plc.rack_select", json!({"card": module}));
    settle(&mut h);
    let shown = |h: &Harness<'_, App>, text: &str| texts(h).iter().any(|t| t.galley.text() == text);
    for (open, params, text) in [
        (
            "plc.rack_channel",
            json!({"channel": channel, "column": "function_text"}),
            "Start left",
        ),
        ("plc.rack_rename", json!({"device": station}), "-102K9"),
    ] {
        for keep in [false, true] {
            dispatch(&mut h, open, params.clone());
            settle(&mut h);
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
            for c in text.chars() {
                h.event(egui::Event::Text(c.to_string()));
                settle(&mut h);
            }
            if keep {
                click_on(&mut h, Role::Button, "Save");
            } else {
                h.key_press(egui::Key::Escape);
            }
            settle(&mut h);
            let tab = h.state().shell().station_tab().expect("the rack stays");
            assert!(
                tab.channel.is_none() && tab.rename.is_none(),
                "{open}: the field closes"
            );
            assert_eq!(shown(&h, text), keep, "{open}: {text}");
            assert!(!h.state().shell().is_dirty(), "{open}: Save wrote it");
        }
    }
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
