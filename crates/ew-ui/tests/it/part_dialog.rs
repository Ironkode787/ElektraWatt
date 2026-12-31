// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window without rendering (NFR-A11Y-01): the part dialog by keyboard alone (typing
//! searches, no row is active until Down takes one, Enter chooses it) and its AccessKit tree (the result list a
//! `ListBox` named "Parts" with `ListBoxOption` rows carrying position and set size, the star a button named "Favourite"); the part
//! editor by keyboard alone (its fields named by their labels, Enter saves into the `part` card). The accessible-name
//! walker runs after every step.

use crate::support;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::shell::Dialog;
use serde_json::json;
use support::{Tmp, dispatch, settle};

fn on_sample(tmp: &Tmp) -> Harness<'static, App> {
    support::on_sample_first_page(tmp)
}

/// A tick of the form says what it is for, on the tick itself; that the part is not the person's it says only where it
/// is locked, on a starter part.
#[test]
fn a_ticks_tip_says_what_it_is_for() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    // High enough for the whole form.
    h.set_size(egui::vec2(1920.0, 2400.0));
    dispatch(&mut h, "parts.open", json!({"part": "EW-GEN-CYS-1"}));
    settle(&mut h);
    let locked = "The part is not yours. Use Make my own from it first.";
    fn tick<'h>(h: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
        h.get_all_by_role(egui::Role::CheckBox)
            .find(|n| n.accesskit_node().label().as_deref() == Some("Cable moulded on"))
            .expect("the tick")
    }
    let tips = |h: &mut Harness<'static, App>| -> Vec<String> {
        let tick = tick(h).rect();
        h.hover_at(tick.center());
        let mut tips = Vec::new();
        let start = h.ctx.input(|i| i.time);
        for i in 0..40 {
            h.input_mut().time = Some(start + f64::from(i) * 0.05);
            h.step();
            let labels = h.get_all_by_role(egui::Role::Label);
            tips.extend(labels.filter_map(|n| n.accesskit_node().value()));
        }
        tips
    };
    let starter = tips(&mut h);
    assert!(starter.iter().any(|t| t == locked), "{starter:?}");
    dispatch(&mut h, "parts.own", json!({}));
    settle(&mut h);
    let own = tips(&mut h);
    assert!(own.iter().all(|t| t != locked), "{own:?}");
    let declared = ew_viewmodel::ew_api::part_fields::field("sections.lead.moulded").expect("declared");
    let says = ew_viewmodel::strings::lookup(declared.readers[0].says).expect("its words");
    assert_eq!(tick(&h).accesskit_node().description().as_deref(), Some(says));
}

/// Change its cabinet… greys the part in use only where choosing it again changes nothing: a cabinet as its part gives
/// it, not one that stands apart from its part, whose sizes that row gives it.
#[test]
fn the_cabinets_own_part_is_greyed_only_where_it_changes_nothing() {
    for (width, grey) in [("600000000", true), ("700000000", false)] {
        let tmp = Tmp::new();
        let dir = tmp.sample("s.ew");
        // The cabinet's own size on disk, its part's or 100 mm wider.
        for file in std::fs::read_dir(dir.join("layout")).expect("the layout") {
            let file = file.expect("a file").path();
            let text = std::fs::read_to_string(&file).expect("its text");
            let own = "\"section\":{\"width\":";
            let text = text.replace(&format!("{own}600000000"), &format!("{own}{width}"));
            std::fs::write(&file, text).expect("written");
        }
        let mut h = support::harness(&tmp, support::Scripted::default(), Some(dir));
        settle(&mut h);
        support::wait_for_page(&mut h);
        dispatch(&mut h, "select.set", json!({"refs": ["tag:-UC1"]}));
        dispatch(&mut h, "part.choose", json!({"use": 0}));
        settle(&mut h);
        let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = h.state().shell().dialog() else {
            panic!("the part dialog")
        };
        assert_eq!(c.in_use_changes, !grey, "{width}");
        let row = h
            .get_all_by_role(egui::Role::ListBoxOption)
            .next()
            .expect("the part in use")
            .rect();
        let number = (support::texts(&h).into_iter())
            .find(|t| row.contains(t.pos) && t.galley.text() == "EW-GEN-ENC-1")
            .expect("its number");
        let t = ew_ui::theme::current(&h.ctx);
        let colour = if grey { t.text_tertiary } else { t.text_primary };
        assert_eq!(number.fallback_color, colour.color32(), "{width}");
        h.state_mut().shell_mut().shutdown();
    }
}

/// Why a part cannot stand there is read whole on its row: a reason too long for one line takes more, and the rows
/// under it make room.
#[test]
fn a_reason_too_long_for_its_row_wraps() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    h.set_size(egui::vec2(1024.0, 900.0));
    dispatch(
        &mut h,
        "select.set",
        json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
    );
    dispatch(&mut h, "part.choose", json!({"use": 0}));
    dispatch(&mut h, "part.search", json!({"text": "", "fits": false}));
    settle(&mut h);
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = h.state().shell().dialog() else {
        panic!("the part dialog")
    };
    let reasons: Vec<String> = (0..c.offers.len()).filter_map(|i| c.misfit(i)).collect();
    let rows: Vec<egui::Rect> = (h.get_all_by_role(egui::Role::ListBoxOption))
        .map(|r| r.rect())
        .collect();
    let mut wrapped = 0;
    for t in support::texts(&h) {
        let text = t.galley.text();
        if t.galley.rows.len() > 1 && reasons.iter().any(|r| r == text) {
            wrapped += 1;
            let at = egui::Rect::from_min_size(t.pos, t.galley.size());
            assert!(
                rows.iter().any(|r| r.contains_rect(at)),
                "{text}: outside its row"
            );
        }
    }
    assert!(wrapped > 0, "no reason takes two lines");
}

fn field<'a, 'h>(h: &'h Harness<'a, App>, name: &str) -> egui_kittest::Node<'h> {
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no field {name}"))
}

#[test]
fn the_part_dialog_by_keyboard_and_its_accessibility_tree() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    dispatch(&mut h, "part.choose", json!({"use": 0}));
    settle(&mut h);
    settle(&mut h);
    assert!(matches!(
        h.state().shell().dialog(),
        Some(Dialog::Parts(PartsDialog::PartChoose(_)))
    ));
    // The list and its rows.
    let list = h.get_by_role_and_label(egui::Role::ListBox, "Parts");
    let _ = list;
    let rows: Vec<_> = h.get_all_by_role(egui::Role::ListBoxOption).collect();
    assert!(rows.len() >= 2, "rows: {}", rows.len());
    let first = rows[0].accesskit_node();
    assert_eq!(first.data().position_in_set(), Some(1));
    assert_eq!(first.data().size_of_set(), Some(rows.len()));
    assert!(
        first.is_selected() != Some(true),
        "no row is chosen for the person"
    );
    assert!(
        first
            .label()
            .is_some_and(|l| l.starts_with("EW-GEN-MCB-4 (Generic)")),
        "{:?}",
        first.label()
    );
    assert!(
        h.get_all_by_role_and_label(egui::Role::Button, "Favourite")
            .next()
            .is_some()
    );
    // Typing searches (the search field has the focus); Down moves the active row; Enter chooses it.
    let search = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().data().placeholder() == Some("Search parts"))
        .expect("the search field");
    assert!(
        search.accesskit_node().is_focused(),
        "the search field has the first focus"
    );
    h.event(egui::Event::Text("MCB".to_owned()));
    settle(&mut h);
    let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = h.state().shell().dialog() else {
        panic!("the part dialog")
    };
    assert_eq!(c.query.text, "MCB");
    let second = c.offers[1].part_number.clone();
    let n = h.state().shell().recorded_commands().len();
    // Down from no row takes the first, a second Down the second.
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none(), "Enter chose");
    let shell = h.state().shell();
    assert_eq!(shell.recorded_commands().len(), n + 1);
    let last = shell.recorded_commands().last().unwrap();
    assert_eq!(last.cmd, "part.assign", "{}", last.params);
    let sheet = shell.property_grid().sheet().unwrap();
    let (_, row) = ew_viewmodel::properties::find_row(sheet, "device/parts").unwrap();
    assert!(
        ew_viewmodel::properties::value_text(row).contains(&second),
        "the second row was chosen: {second}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// An empty search says it once, in the list, and Replace (the device has a part) is disabled with its reason.
#[test]
fn the_empty_search_says_it_once_and_chooses_nothing() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    dispatch(&mut h, "part.choose", json!({"use": 0}));
    dispatch(&mut h, "part.search", json!({"text": "zz-no-such-part"}));
    settle(&mut h);
    settle(&mut h);
    let said = "No part matches \u{201c}zz-no-such-part\u{201d}";
    assert_eq!(h.query_all_by_label(said).count(), 1, "said once");
    assert!(
        h.get_by_label("Replace").accesskit_node().is_disabled(),
        "Replace is disabled"
    );
    h.state_mut().shell_mut().shutdown();
}

#[test]
fn the_part_editor_by_keyboard() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.state()
            .shell()
            .parts_place()
            .and_then(|p| p.sheet.as_ref())
            .is_some()
    );
    let functions = h
        .state()
        .shell()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .map(|o| {
            o.sheet
                .functions
                .iter()
                .map(ew_viewmodel::strings::render)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .expect("the part");
    assert!(!functions.is_empty(), "the breaker's functions");
    // The starter part is made the person's own, where its fields are typed into; its functions come with it.
    dispatch(&mut h, "parts.own", json!({}));
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_by_label(&functions).is_some(),
        "the copy's functions: {functions}"
    );
    // Every field is named by its label.
    for label in ["Manufacturer", "Part number", "Description"] {
        let _ = field(&h, label);
    }
    // Sold by is a choice of its words.
    assert!(
        h.get_all_by_role_and_label(egui::Role::ComboBox, "Sales unit")
            .next()
            .is_some()
    );
    // The first text field has the focus; Tab moves to Description (after Part number, Type, Order number and GTIN),
    // End to its end, where " C4" is typed.
    assert!(
        field(&h, "Manufacturer").accesskit_node().is_focused(),
        "the first field has the focus"
    );
    for _ in 0..5 {
        h.key_press(Key::Tab);
        settle(&mut h);
    }
    assert!(field(&h, "Description").accesskit_node().is_focused());
    h.key_press(Key::End);
    h.event(egui::Event::Text(" C4".to_owned()));
    settle(&mut h);
    let Some(e) = h.state().shell().parts_place().and_then(|p| p.sheet.as_ref()) else {
        panic!("the part in Parts")
    };
    assert_eq!(
        e.sheet.text("description"),
        "Miniature circuit breaker, 2 poles C4"
    );
    h.key_press(Key::Enter);
    settle(&mut h);
    settle(&mut h);
    let message = h
        .state()
        .shell()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .and_then(|o| o.foot_message());
    assert!(message.is_some(), "Enter saves: a part needs its number first");
    // The technical data stand in a section of their own (picture A), each value named in words.
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    settle(&mut h);
    // The starter part's values read as text: its rows are named in words, never typed into.
    assert!(
        h.get_all_by_label("Rated current").next().is_some(),
        "the technical value named in words"
    );
    assert!(
        h.get_all_by_role(egui::Role::TextInput)
            .all(|n| n.accesskit_node().label().as_deref() != Some("rated_current")),
        "a raw technical-data key"
    );
    h.state_mut().shell_mut().shutdown();
}

/// A technical value held in the unit its field writes after it shows that unit once: the starter part's rated
/// current reads as the part holds it, and the field of the person's own copy holds the number with the unit after it.
#[test]
fn a_technical_value_shows_its_unit_once() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101F1"]}));
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    settle(&mut h);
    let held = h
        .state()
        .shell()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .and_then(|o| {
            o.sheet
                .tech_rows()
                .into_iter()
                .find(|(k, _)| k == "rated_current")
        })
        .map(|(_, v)| v)
        .expect("the device's starter part has a rated current");
    let unit = ew_viewmodel::ew_api::unit_of("tech:rated_current").expect("a current has a unit");
    let number = held
        .strip_suffix(&format!(" {unit}"))
        .unwrap_or_else(|| panic!("{held} is held in {unit}"))
        .to_owned();
    assert_eq!(h.query_all_by_label(&held).count(), 1, "the value with its unit");
    assert_eq!(
        h.query_all_by_label(&format!("{held} {unit}")).count(),
        0,
        "the unit twice"
    );
    dispatch(&mut h, "parts.own", json!({}));
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        field(&h, "Rated current").accesskit_node().value().as_deref(),
        Some(number.as_str()),
        "the number in the field, its unit after it"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Make my own from it on a starter relay, then change its contacts on the sheet: About ▸ Functions follows the sheet
/// as it stands, saved or not, instead of keeping the starter part's contacts.
#[test]
fn about_functions_follows_the_sheet_saved_or_not() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp);
    h.set_size(egui::vec2(1920.0, 2600.0));
    dispatch(&mut h, "parts.open", json!({"part": "EW-GEN-RLY-1"}));
    settle(&mut h);
    dispatch(&mut h, "parts.own", json!({}));
    settle(&mut h);
    for (i, (what, pins)) in [
        ("ew.fn.contact-no", "13, 14"),
        ("ew.fn.contact-no", "23, 24"),
        ("ew.fn.contact-nc", "31, 32"),
        ("ew.fn.contact-nc", "41, 42"),
    ]
    .into_iter()
    .enumerate()
    {
        let piece = i + 1;
        dispatch(
            &mut h,
            "parts.field",
            json!({"field": format!("pieces[{piece}].what"), "value": what}),
        );
        dispatch(
            &mut h,
            "parts.field",
            json!({"field": format!("pieces[{piece}].pins"), "value": pins}),
        );
    }
    settle(&mut h);
    let expected = "Coil A1-A2, NO contact 13-14, NO contact 23-24, NC contact 31-32, NC contact 41-42";
    assert!(
        h.query_by_label(expected).is_some(),
        "unsaved sheet About ▸ Functions should list edited contacts ({expected})"
    );
    assert!(
        h.query_all_by_label_contains("Changeover contact")
            .next()
            .is_none(),
        "starter changeover contacts must no longer appear in About ▸ Functions"
    );
    // Save the part, then change a contact again without saving: About ▸ Functions updates again.
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example Relays"}),
    );
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "part_number", "value": "RX-22"}),
    );
    dispatch(&mut h, "parts.save", json!({}));
    settle(&mut h);
    assert!(
        h.query_by_label(expected).is_some(),
        "saved sheet About ▸ Functions should list {expected}"
    );
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "pieces[4].what", "value": "ew.fn.contact-co"}),
    );
    dispatch(
        &mut h,
        "parts.field",
        json!({"field": "pieces[4].pins", "value": "41, 42, 44"}),
    );
    settle(&mut h);
    let updated =
        "Coil A1-A2, NO contact 13-14, NO contact 23-24, NC contact 31-32, Changeover contact 41-42-44";
    assert!(
        h.query_by_label(updated).is_some(),
        "About ▸ Functions should follow edits on a saved part before Save ({updated})"
    );
    h.state_mut().shell_mut().shutdown();
}
