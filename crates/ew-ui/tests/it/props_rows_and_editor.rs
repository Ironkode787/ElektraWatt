// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows and the editor of Properties in the window (kittest, no rendering), on a writable copy of the sample: the
//! Device row's link with its tooltip, its click and F; the editor's text centred; no popup for a
//! choice list with no match; the list under the value cell; Home and End scrolling the cursor row
//! into view; a pre-filled form field replaced by what is typed.

use crate::support;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::shell::{Dialog, Focus};
use serde_json::json;
use support::{Scripted, Tmp, dispatch, harness, settle};

/// F as a keyboard gives it: the key and the typed letter, in one frame.
fn type_f(h: &mut Harness<'_, App>) {
    h.key_press(Key::F);
    h.event(egui::Event::Text("f".to_owned()));
    settle(h);
}

/// Selects the placement of device `tag` on 902.
fn select_placement(h: &mut Harness<'_, App>, tag: &str) {
    let id = h
        .state()
        .shell()
        .panel_tables()
        .unwrap()
        .placements
        .iter()
        .find(|p| p.tag == tag)
        .unwrap_or_else(|| panic!("no placement {tag}"))
        .id
        .to_string();
    dispatch(h, "select.set", json!({ "ids": [id] }));
    settle(h);
}

/// The focused text field's rectangle.
fn focused_field(h: &Harness<'_, App>) -> egui::Rect {
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.is_focused())
        .expect("a focused field")
        .rect()
}

/// The texts the last frame painted, each with its galley's rectangle.
fn painted_texts(h: &Harness<'_, App>) -> Vec<(String, egui::Rect)> {
    support::texts(h)
        .iter()
        .map(|t| {
            (
                t.galley.text().to_owned(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )
        })
        .collect()
}

/// The rectangle of the painted text `text` inside `inside`.
fn text_in(h: &Harness<'_, App>, text: &str, inside: egui::Rect) -> egui::Rect {
    painted_texts(h)
        .into_iter()
        .find(|(t, r)| t == text && inside.expand(1.0).contains_rect(*r))
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("no text {text} in {inside:?}"))
}

/// "Properties' Device row is a link in the accent colour that a click or F ... follows to the
/// device on its main page, its tooltip the canvas link's hint". The row is a link node; hovered, its tooltip is
/// "Click or press F to go to -102F1"; a click shows 102 with -102F1 selected.
#[test]
fn the_device_row_is_a_link_that_a_click_follows() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    select_placement(&mut h, "-102F1");
    let link = h.get_by_role_and_label(egui::Role::Link, "-102F1");
    link.hover();
    h.run_steps(40);
    assert!(
        h.query_by_label("Click or press F to go to -102F1").is_some(),
        "the link's tooltip"
    );
    h.get_by_role_and_label(egui::Role::Link, "-102F1").click();
    settle(&mut h);
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.current_folio(), Some("102"));
    assert_eq!(shell.property_grid().sheet().unwrap().header.title, "-102F1");
}

/// A valve's solenoid that no page draws yet reads "not drawn: draw it…" in its Properties: a click and F ask on which
/// electrical page it goes, as Draw solenoid in the valve's menu does, and its tooltip says so.
#[test]
fn a_solenoid_not_drawn_yet_is_a_link_that_draws_it() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "201");
    let reps = |h: &Harness<'_, App>| h.state().shell().canvas().unwrap().page().tables.reps.clone();
    let before = reps(&h);
    dispatch(
        &mut h,
        "place.pick",
        json!({"part": "EW-GEN-VLV-1", "template": 0}),
    );
    let (x, y) = {
        let sn = &h.state().shell().canvas().unwrap().page().snapper;
        sn.page_to_sheet((sn.page_of_index(60), sn.page_of_index(50)))
    };
    let at = json!({"x_mm": x as f64 / 1e6, "y_mm": y as f64 / 1e6, "alt": true});
    dispatch(&mut h, "canvas.press", at.clone());
    dispatch(&mut h, "canvas.release", at);
    dispatch(&mut h, "tool.select", json!({}));
    let valve = reps(&h)
        .into_iter()
        .find(|r| before.iter().all(|b| b.id != r.id))
        .expect("the valve");
    dispatch(&mut h, "select.set", json!({"ids": [valve.id.to_string()]}));
    dispatch(&mut h, "props.focus", json!({}));
    dispatch(&mut h, "props.row", json!({"to": "device/derived.solenoid[0]"}));
    settle(&mut h);
    let asks = |h: &Harness<'_, App>| h.state().shell().dialog().is_some();
    type_f(&mut h);
    assert!(asks(&h), "F asks for the page");
    dispatch(&mut h, "ui.dismiss", json!({}));
    settle(&mut h);
    let link = |h: &Harness<'_, App>| {
        h.get_by_role_and_label(egui::Role::Link, "not drawn: draw it\u{2026}")
            .rect()
            .center()
    };
    let over = link(&h);
    h.hover_at(over);
    h.run_steps(40);
    assert!(
        h.query_by_label("Click or F: draw it").is_some(),
        "the link's tooltip"
    );
    h.get_by_role_and_label(egui::Role::Link, "not drawn: draw it\u{2026}")
        .click();
    settle(&mut h);
    assert!(asks(&h), "a click asks for the page");
}

/// "... a click or F (`props.follow`, in the properties context of every keymap ...; typed, not
/// followed, while an editor field has the focus)". F on another row starts its edit with the letter; F in an open
/// field is typed; F on the Device row follows it and types nothing.
#[test]
fn f_follows_the_device_row_and_is_typed_elsewhere() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    select_placement(&mut h, "-102F1");
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(Focus::Properties));
    // On the Position row (no link) F starts the row's edit with the letter.
    dispatch(&mut h, "props.row", json!({"to": "placement/derived.position"}));
    settle(&mut h);
    type_f(&mut h);
    let edit = h
        .state()
        .shell()
        .property_grid()
        .edit()
        .cloned()
        .expect("an edit");
    assert_eq!(
        (edit.row.as_str(), edit.buffer.as_str()),
        ("placement/derived.position", "f")
    );
    assert_eq!(h.state().shell().current_folio(), Some("902"));
    h.key_press(Key::Escape);
    settle(&mut h);
    // In the open field F is typed, not followed.
    dispatch(&mut h, "props.edit", json!({"row": "placement/derived.position"}));
    settle(&mut h);
    settle(&mut h);
    type_f(&mut h);
    let edit = h
        .state()
        .shell()
        .property_grid()
        .edit()
        .cloned()
        .expect("an edit");
    assert_eq!(edit.buffer, "f");
    assert_eq!(h.state().shell().current_folio(), Some("902"));
    h.key_press(Key::Escape);
    settle(&mut h);
    // On the Device row F follows the link and types nothing.
    dispatch(&mut h, "props.focus", json!({}));
    dispatch(&mut h, "props.row", json!({"to": "placement/derived.device"}));
    settle(&mut h);
    type_f(&mut h);
    settle(&mut h);
    let shell = h.state().shell();
    assert_eq!(shell.current_folio(), Some("102"));
    assert_eq!(shell.property_grid().sheet().unwrap().header.title, "-102F1");
    assert!(
        shell.property_grid().edit().is_none(),
        "no edit started: {:?}",
        shell.property_grid().edit()
    );
}

/// F on a row that offers a link beside its value follows it as a click does: the project's workshop stock opens Parts
/// on the stock, and nothing is typed.
#[test]
fn f_follows_the_link_beside_a_rows_value() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "props.project", json!({}));
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "workshop", "expanded": true}),
    );
    dispatch(&mut h, "props.focus", json!({}));
    dispatch(
        &mut h,
        "props.row",
        json!({"to": "project/settings.workshop.stock"}),
    );
    settle(&mut h);
    // F as `type_f` gives it, the frames after it run without the window's checks: Parts' stock view is not this test's.
    h.key_press(Key::F);
    h.event(egui::Event::Text("f".to_owned()));
    h.run_steps(4);
    let shell = h.state().shell();
    assert_eq!(
        shell.parts_place().map(|p| p.scope),
        Some(ew_viewmodel::ew_api::parts::PartScope::Stock)
    );
    assert!(
        shell.property_grid().edit().is_none(),
        "{:?}",
        shell.property_grid().edit()
    );
}

/// "the Properties editor's text is centred in its field as the value's is". The Scale row's text
/// centre, as a value and in its editor, within 1 px.
#[test]
fn the_editors_text_is_centred_as_the_values() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    dispatch(&mut h, "select.set", json!({"ids": []}));
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "sheet", "kind": "page", "expanded": true}),
    );
    settle(&mut h);
    let cell = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("1:5"))
        .expect("the Scale value")
        .rect();
    let value = text_in(&h, "1:5", cell);
    dispatch(&mut h, "props.edit", json!({"row": "page/scale"}));
    settle(&mut h);
    let field = focused_field(&h);
    let edited = text_in(&h, "1:5", field);
    assert!(
        (edited.center().y - field.center().y - (value.center().y - cell.center().y)).abs() <= 1.0,
        "the editor's {edited:?} in {field:?}, the value's {value:?} in {cell:?}"
    );
}

/// The options list box of the open choice editor, if any.
fn options(h: &Harness<'_, App>) -> Option<egui::Rect> {
    h.query_all_by_role(egui::Role::ListBox).next().map(|n| n.rect())
}

/// "a choice list with no match opens no popup". Label mode's list shows for "Ab" and is gone for
/// "zzz".
#[test]
fn a_choice_list_with_no_match_opens_no_popup() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    dispatch(&mut h, "select.set", json!({"ids": []}));
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "sheet", "kind": "page", "expanded": true}),
    );
    settle(&mut h);
    dispatch(&mut h, "props.edit", json!({"row": "page/derived.label_mode"}));
    settle(&mut h);
    assert!(options(&h).is_some(), "the list on opening");
    dispatch(&mut h, "props.input", json!({"text": "Ab"}));
    settle(&mut h);
    assert!(
        options(&h).is_some(),
        "the list for a match: {:?} {:?}",
        h.state().shell().property_grid().choices(),
        h.state().shell().property_grid().edit()
    );
    dispatch(&mut h, "props.input", json!({"text": "zzz"}));
    settle(&mut h);
    assert_eq!(options(&h), None, "no popup for no match");
}

/// "the list starts under the value cell". At 1920 × 1080 and at 2560 × 1440 the list's frame starts at the value cell's
/// left edge, `space.icon` left of the editor's text (the list box inside the frame by its padding), and stays inside the
/// window.
#[test]
fn the_choice_list_starts_under_the_value_cell() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    for size in [(1920.0, 1080.0), (2560.0, 1440.0)] {
        h.set_size(egui::Vec2::new(size.0, size.1));
        settle(&mut h);
        dispatch(&mut h, "select.set", json!({"ids": []}));
        settle(&mut h);
        dispatch(&mut h, "props.edit", json!({"row": "page/derived.label_mode"}));
        settle(&mut h);
        settle(&mut h);
        let field = focused_field(&h);
        let list = options(&h).expect("the options");
        let tokens = ew_ui::theme::current(&h.ctx);
        let pad = tokens.space_2 + tokens.border_width;
        assert!(
            (list.left() - pad - (field.left() - tokens.space_icon)).abs() <= 0.5,
            "{list:?} under {field:?}"
        );
        assert!(h.ctx.content_rect().contains_rect(list), "{list:?} at {size:?}");
        dispatch(&mut h, "props.cancel", json!({}));
        settle(&mut h);
    }
}

/// "Home and End scroll the cursor row into view". At 1920 × 1080 -102F1's rows run past the
/// pane's fold: End shows the last row, Home the first.
#[test]
fn home_and_end_scroll_the_cursor_row_into_view() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102F1"]}));
    settle(&mut h);
    dispatch(&mut h, "props.focus", json!({}));
    settle(&mut h);
    let pane_name = ew_viewmodel::strings::text(ew_viewmodel::key!("pane-properties"));
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(pane_name))
        .expect("the Properties pane")
        .rect();
    let cursor_row = |h: &Harness<'_, App>| {
        let shell = h.state().shell();
        let key = shell.properties_row().expect("a cursor row");
        let sheet = shell.property_grid().sheet().unwrap();
        let (section, row) = ew_viewmodel::properties::find_row(sheet, &key).unwrap();
        let name = ew_viewmodel::properties::row_label(section, row);
        h.get_all_by_role(egui::Role::Group)
            .find(|n| n.accesskit_node().label().as_deref() == Some(name.as_str()))
            .map(|n| n.rect())
            .unwrap_or_else(|| panic!("the row {name}"))
    };
    h.key_press(Key::End);
    settle(&mut h);
    settle(&mut h);
    let last = cursor_row(&h);
    assert!(
        last.top() >= pane.top() && last.bottom() <= pane.bottom(),
        "End: {last:?} in {pane:?}"
    );
    h.key_press(Key::Home);
    settle(&mut h);
    settle(&mut h);
    let first = cursor_row(&h);
    assert!(
        first.top() >= pane.top() && first.bottom() <= pane.bottom(),
        "Home: {first:?} in {pane:?}"
    );
}

/// "a pre-filled form field selects its text when it takes the focus, as the Properties editor
/// does". Page ▸ New page's folio holds the proposal 106 (the sample's section 1 holds 101 to 105); typing 999 over
/// it, without clearing it, gives 999.
#[test]
fn typing_over_a_pre_filled_field_replaces_it() {
    let tmp = Tmp::new();
    let dir = tmp.sample("s.ew");
    let mut h = harness(&tmp, Scripted::default(), Some(dir));
    settle(&mut h);
    support::open_menu(&mut h, &["Page"]);
    settle(&mut h);
    support::menu_node(&h, "New page…").click();
    settle(&mut h);
    let folio = || match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => f.fields[0].value.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(folio(), "106");
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Page number"))
        .expect("the Page number field")
        .type_text("999");
    settle(&mut h);
    let folio = match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => f.fields[0].value.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(folio, "999");
}

/// A read-only value cut in its cell shows whole in its tooltip, its reason under it.
#[test]
fn a_cut_read_only_value_shows_whole_in_its_tooltip() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    dispatch(&mut h, "props.show", json!({"on": true}));
    dispatch(&mut h, "props.project", json!({}));
    dispatch(&mut h, "props.show_advanced", json!({"on": true}));
    dispatch(&mut h, "props.filter", json!({"text": "frame"}));
    settle(&mut h);
    // A label's text is its node's value.
    let cell = h
        .get_all_by_role(egui::Role::Label)
        .find(|n| {
            n.accesskit_node()
                .value()
                .is_some_and(|l| l.starts_with("Default: "))
        })
        .expect("the Frames row's value");
    let value = cell.accesskit_node().value().unwrap_or_default();
    cell.hover();
    h.run_steps(40);
    let whole = format!("{value}\n\n");
    assert!(
        h.query_all_by(move |n| n.value().is_some_and(|l| l.starts_with(&whole)))
            .next()
            .is_some(),
        "the whole value, the reason under it, in the tooltip"
    );
}

/// A configuration project's Address profile row reads the chosen profile's name, never its
/// reference; hovered, its tooltip is the reference, the chooser's secondary line.
#[test]
fn the_address_profile_row_shows_the_name_its_reference_in_the_tooltip() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "902");
    dispatch(&mut h, "navigator.show", json!({"kind": "plc"}));
    // The sample's configuration project PLC1.
    let plc1 = h
        .state()
        .shell()
        .shown_rows(ew_viewmodel::navigators::NavKind::Plc)
        .into_iter()
        .find(|r| r.role == ew_viewmodel::navigators::NavRole::ConfigProject.word())
        .expect("the configuration project's row")
        .key;
    dispatch(&mut h, "navigator.select", json!({"kind": "plc", "keys": [plc1]}));
    settle(&mut h);
    settle(&mut h);
    assert!(h.query_by_label("siemens-tia-intl@2027.1").is_none());
    let value = h.get_by_role_and_label(egui::Role::ComboBox, "Siemens TIA (international)");
    value.hover();
    h.run_steps(40);
    assert!(
        h.query_by_label("siemens-tia-intl@2027.1").is_some(),
        "the row's tooltip"
    );
}
