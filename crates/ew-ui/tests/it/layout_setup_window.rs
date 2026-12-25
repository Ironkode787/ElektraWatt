// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window, on a writable copy of the sample, folio 902: Draw ▸ Layout's
//! Duct button arming Draw duct with its options card; the Create enclosure dialog with its two choice lists, what
//! the page draws already and a refusal under the fields, and its Create disabled without a part; the Auto-fill rail
//! dialog's line and its Fill button; Rail 1's Properties with its free length. The drawing, the commits and the poses
//! are the viewmodel's `tests/cabinet/layout_setup.rs`.

use crate::support;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::shell::{Dialog, Mode, ShellModel};
use serde_json::json;
use support::{Tmp, dispatch, on_sample, settle};

/// The sample on 902 with a duct part that gives no size, first among the duct parts by its number: the sample's own
/// duct part gives one (40 × 60 mm), and Draw duct takes the first part when none was chosen.
pub(crate) fn with_a_duct_without_a_size(tmp: &Tmp) -> Harness<'static, App> {
    let mut h = on_sample(tmp, "902");
    let duct = "D-1,Sample Maker,D-1,duct,,Wiring duct,m,,,,,,,,,,,".to_owned();
    support::import_parts(&mut h, tmp, &[duct]);
    h
}

/// At 1440 × 900, where the Draw row shows the Layout group whole (in a smaller window the group folds
/// into its menu since Cable joined Connect.
#[test]
fn the_duct_button_arms_draw_duct_with_its_options_card() {
    let tmp = Tmp::new();
    let mut h = with_a_duct_without_a_size(&tmp);
    h.set_size(egui::Vec2::new(1440.0, 900.0));
    dispatch(&mut h, "view.command_tab", json!({ "tab": "draw" }));
    settle(&mut h);
    assert!(
        h.query_all_by_label("Grid step").next().is_none(),
        "no card before the tool runs"
    );
    h.get_by_role_and_label(egui::Role::Button, "Duct").click();
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "duct_draw");
    assert!(
        h.query_all_by_label("Grid step").next().is_some(),
        "the grid's tab list"
    );
    assert!(h.query_all_by_label("Part").next().is_some(), "the part's label");
    // The duct part gives no size, so the card asks for it.
    assert!(
        h.query_all_by_label("Width (mm)").next().is_some(),
        "the width's label"
    );
    assert!(
        h.query_all_by_label("Height (mm)").next().is_some(),
        "the height's label"
    );
    h.get_by_role_and_label(egui::Role::Tab, "1 mm").click();
    settle(&mut h);
    assert_eq!(h.state().shell().layout_options().grid_mm, 1);
    dispatch(&mut h, "ui.dismiss", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "select");
    assert!(
        h.query_all_by_label("Grid step").next().is_none(),
        "the card goes with the tool"
    );
}

/// Draw duct armed after Draw rail sizes its own card: its duct part gives no size, so the
/// card shows Width and Height, each at least its desired width (48 px), and Height reads its value whole (60).
#[test]
fn the_duct_card_after_the_rail_card_keeps_its_fields_width() {
    let tmp = Tmp::new();
    let mut h = with_a_duct_without_a_size(&tmp);
    dispatch(&mut h, "tool.rail_draw", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "rail_draw");
    dispatch(&mut h, "tool.duct_draw", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "duct_draw");
    let fields: Vec<(String, String, f32)> = ["Width (mm)", "Height (mm)"]
        .into_iter()
        .map(|label| {
            let field = h
                .get_all_by_role(egui::Role::TextInput)
                .find(|n| n.accesskit_node().label().as_deref() == Some(label))
                .unwrap_or_else(|| panic!("the field {label}"));
            (
                label.to_owned(),
                field.accesskit_node().value().unwrap_or_default().to_owned(),
                field.rect().width(),
            )
        })
        .collect();
    for (label, _, width) in &fields {
        assert!(*width >= 48.0, "{label} is {width} px wide");
    }
    assert_eq!(fields[1].1, "60");
}

/// A panel layout page from nothing, through the window. On a new project's schematic page the Draw tab's
/// Rail says how to make a panel page; New page… with the type Panel layout makes one, where Rail says how to show an
/// enclosure; Project ▸ Enclosure…'s Create then shows the new enclosure's plate on the page and Rail is enabled.
#[test]
fn a_panel_layout_page_from_new_page_to_an_enabled_rail() {
    let tmp = Tmp::new();
    let shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
    let mut h = support::harness_with(shell, support::Scripted::default(), None);
    // At 1440 points, where the Draw row shows the Layout group whole (in a smaller window it folds).
    h.set_size(egui::Vec2::new(1440.0, 900.0));
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(&mut h, "view.command_tab", json!({ "tab": "draw" }));
    settle(&mut h);
    let rail_reason = |h: &Harness<'_, App>| -> String {
        let view = h.state().shell().describe();
        view.lines()
            .find(|l| l.trim_start().starts_with("item tool.rail_draw "))
            .unwrap_or_else(|| panic!("the Rail item in {view}"))
            .to_owned()
    };
    assert!(
        rail_reason(&h).ends_with(
            "disabled: Open a panel layout page; make one with New page… and the type Panel layout"
        ),
        "{}",
        rail_reason(&h)
    );
    // Page ▸ New page…, the type Panel layout, Create.
    support::open_menu(&mut h, &["Page"]);
    support::menu_node(&h, "New page…").click();
    settle(&mut h);
    h.state_mut().shell_mut().set_form_field("type", "panel_layout");
    settle(&mut h);
    h.get_by_label("Create").click();
    settle(&mut h);
    assert!(
        h.state().shell().dialog().is_none(),
        "{:?}",
        h.state().shell().dialog()
    );
    assert!(
        rail_reason(&h).ends_with("disabled: Start with an enclosure: Enclosure in this group puts it on the page with its mounting plate; its Mounting plate… shows one the project has"),
        "{}",
        rail_reason(&h)
    );
    // A location for the enclosure, then Project ▸ Enclosure… and its Create with that location and the proposed part.
    dispatch(
        &mut h,
        "structure.new",
        json!({"kind": "location", "designation": "K1"}),
    );
    support::open_menu(&mut h, &["Project", "Setup"]);
    support::menu_node(&h, "Enclosure…").click();
    settle(&mut h);
    choose_location(&mut h, "+K1");
    h.get_by_label("Create").click();
    settle(&mut h);
    assert!(
        h.state().shell().dialog().is_none(),
        "{:?}",
        h.state().shell().dialog()
    );
    assert!(
        h.state().shell().panel_tables().is_some(),
        "the page shows the enclosure's plate"
    );
    // One toast, the enclosure's; the location node's toast before it is gone from the screen.
    assert!(
        h.query_all_by_label_contains("Created the enclosure")
            .next()
            .is_some_and(|n| n
                .accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("at +K1; the page shows its mounting plate."))),
        "the enclosure's toast"
    );
    assert!(
        h.query_all_by_label_contains("Created location +")
            .next()
            .is_none(),
        "the location node's toast is replaced"
    );
    assert!(
        rail_reason(&h).ends_with("\"Rail\" enabled"),
        "{}",
        rail_reason(&h)
    );
    assert!(
        !support::bar_button(&h, "Rail").accesskit_node().is_disabled(),
        "the Rail button"
    );
}

/// Enclosure… on a schematic page toasts the new enclosure with its Undo, which takes the enclosure back: a
/// second Create at the same location is not refused ("already has enclosure"). Off a panel layout page the dialog's
/// Create only makes the enclosure without drawing it.
#[test]
fn enclosure_toasts_the_new_enclosure_and_its_undo_takes_it_back() {
    let tmp = Tmp::new();
    let shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
    let mut h = support::harness_with(shell, support::Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(
        &mut h,
        "structure.new",
        json!({"kind": "location", "designation": "K1"}),
    );
    let create = |h: &mut Harness<'_, App>| {
        support::open_menu(h, &["Project", "Setup"]);
        support::menu_node(h, "Enclosure…").click();
        settle(h);
        choose_location(h, "+K1");
        h.get_by_label("Create only").click();
        settle(h);
        assert!(
            h.state().shell().dialog().is_none(),
            "{:?}",
            h.state().shell().dialog()
        );
    };
    create(&mut h);
    let toast = h
        .query_all_by_label_contains("Created the enclosure")
        .next()
        .and_then(|n| n.accesskit_node().label())
        .expect("the enclosure's toast");
    assert!(toast.ends_with(" at +K1."), "{toast}");
    assert!(
        h.query_all_by_label_contains("Created location +")
            .next()
            .is_none(),
        "the location node's toast is replaced"
    );
    // The toast's own Undo, not the command bar's.
    let toast_rect = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Notification"))
        .expect("the toast's node")
        .rect();
    h.get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Undo") && toast_rect.contains_rect(n.rect()))
        .expect("the toast's Undo")
        .click();
    settle(&mut h);
    create(&mut h);
}

/// Chooses the location `code` in Create enclosure, which proposes none while no device has one; its value.
fn choose_location(h: &mut Harness<'_, App>, code: &str) -> String {
    let Some(Dialog::Form(form)) = h.state().shell().dialog().cloned() else {
        panic!("Create enclosure")
    };
    let options = &form
        .fields
        .iter()
        .find(|f| f.name == "location")
        .expect("Location")
        .options;
    let value = options.iter().find(|(_, w)| w == code).expect(code).0.clone();
    h.state_mut().shell_mut().set_form_field("location", &value);
    settle(h);
    value
}

/// The enclosure made from a schematic page could not be drawn on the
/// layout page made afterwards. There the dialog's Primary draws the location's enclosure on the page, and Enter
/// in the dialog off a layout page presses its Primary, which makes the layout page.
#[test]
fn the_create_enclosure_dialog_draws_the_locations_enclosure_on_the_layout_page() {
    let tmp = Tmp::new();
    let shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
    let mut h = support::harness_with(shell, support::Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(
        &mut h,
        "layout.enclosure_new",
        json!({"location": "new", "new_location": "CAB1", "part": "EW-GEN-ENC-1"}),
    );
    dispatch(
        &mut h,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Cabinet layout"}),
    );
    dispatch(&mut h, "layout.enclosure_new", json!({}));
    settle(&mut h);
    let location = choose_location(&mut h, "+CAB1");
    h.get_by_label("Draw -UC1 of +CAB1 on this page").click();
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    assert_eq!(
        h.state().shell().panel_tables().map(|t| t.location.clone()),
        Some("+CAB1".to_owned())
    );
    // On page 1, with its location named, Enter presses "Draw -UC1 of +CAB1 on a new panel layout page".
    dispatch(&mut h, "page.goto", json!({"folio": "1"}));
    dispatch(&mut h, "layout.enclosure_new", json!({"location": location}));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().shell().dialog().is_none());
    let shell = h.state().shell();
    assert_eq!(
        ew_viewmodel::ew_api::output::page_kind_name(&shell.page_rows()[shell.page_index()].kind),
        "panel_layout"
    );
    assert_eq!(
        shell.panel_tables().map(|t| t.location.clone()),
        Some("+CAB1".to_owned())
    );
}

/// On a layout page with an enclosure and its mounting plate, the Duct
/// tool's two clicks and Enter drew no duct and only named the grid cursor. Enter now finishes the duct the clicks drew;
/// one click and Enter says in words why there is none.
#[test]
fn two_clicks_and_enter_with_the_duct_tool_draw_a_duct() {
    let tmp = Tmp::new();
    let shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
    let mut h = support::harness_with(shell, support::Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(
        &mut h,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Cabinet layout"}),
    );
    dispatch(
        &mut h,
        "layout.enclosure_new",
        json!({"location": "new", "new_location": "CAB1", "part": "EW-GEN-ENC-1"}),
    );
    settle(&mut h);
    let ducts = |h: &Harness<'_, App>| {
        let t = h.state().shell().panel_tables().expect("the plate on the page");
        t.carriers.iter().filter(|c| c.kind == "duct").count()
    };
    assert_eq!(ducts(&h), 0);
    // Two points across the middle of the plate's usable area, in the window.
    let points: Vec<egui::Pos2> = {
        let shell = h.state().shell();
        let t = shell.panel_tables().expect("the plate on the page");
        let (us, vs): (Vec<i64>, Vec<i64>) = t.usable.iter().copied().unzip();
        let (u0, u1) = (us.iter().min().unwrap(), us.iter().max().unwrap());
        let (v0, v1) = (vs.iter().min().unwrap(), vs.iter().max().unwrap());
        let v = i128::from((v0 + v1) / 2);
        [3, 7]
            .into_iter()
            .map(|k| {
                let u = i128::from(u0 + (u1 - u0) * k / 10);
                let sheet = shell
                    .canvas()
                    .unwrap()
                    .page()
                    .snapper
                    .page_to_sheet(t.to_page((u, v)));
                support::screen(&h, sheet)
            })
            .collect()
    };
    dispatch(&mut h, "tool.duct_draw", json!({}));
    settle(&mut h);
    let click = |h: &mut Harness<'_, App>, pos: egui::Pos2| {
        h.event(egui::Event::PointerMoved(pos));
        settle(h);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        settle(h);
    };
    click(&mut h, points[0]);
    click(&mut h, points[1]);
    assert!(
        h.state().shell().canvas().unwrap().cursor().is_none(),
        "no grid cursor"
    );
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(ducts(&h), 1, "{:?}", h.state().shell().tool_notice());
    // One point is no duct, and Enter says so.
    click(&mut h, points[0]);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(ducts(&h), 1);
    assert_eq!(
        h.state().shell().tool_notice().as_deref(),
        Some("A duct needs two points")
    );
}

#[test]
fn the_create_enclosure_dialog_says_under_the_fields_why_it_makes_nothing() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "layout.enclosure_new", json!({}));
    settle(&mut h);
    assert!(
        h.query_all_by_label("Create enclosure").next().is_some(),
        "the title"
    );
    assert!(h.query_all_by_label("Location").next().is_some());
    assert!(h.query_all_by_label("Enclosure part").next().is_some());
    assert!(
        h.query_all_by_label_contains("+CAB").next().is_some(),
        "the page's location chosen"
    );
    // The page draws the enclosure of +CAB: said before the click, and a click on Create sends nothing.
    let rev = h.state().shell().revision();
    let drawn =
        (h.query_all_by_label_contains("-UC1")).any(|n| n.accesskit_node().role() == egui::Role::Label);
    assert!(drawn, "what the page draws already, under the fields");
    h.get_by_label("Create").click();
    settle(&mut h);
    match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => assert_eq!(f.error, None, "nothing sent"),
        other => panic!("{other:?}"),
    }
    assert_eq!(h.state().shell().revision(), rev);
    // A refusal of the command stands there too: a new location with the code of one the project has.
    h.state_mut().shell_mut().set_form_field("location", "new");
    h.state_mut().shell_mut().set_form_field("new_location", "CAB");
    settle(&mut h);
    let _ = h.state_mut().shell_mut().submit_form();
    settle(&mut h);
    let message = match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => f
            .error
            .as_ref()
            .and_then(ew_viewmodel::strings::Kept::words)
            .expect("the refusal"),
        other => panic!("{other:?}"),
    };
    assert!(
        h.query_all_by_label(&message).next().is_some(),
        "under the fields: {message}"
    );
}

/// With its part emptied, the dialog's Create is disabled; a click on it sends nothing and leaves no
/// refusal under the fields.
#[test]
fn create_is_disabled_without_a_part() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "layout.enclosure_new", json!({}));
    settle(&mut h);
    h.state_mut().shell_mut().set_form_field("part", "");
    settle(&mut h);
    let rev = h.state().shell().revision();
    h.get_by_label("Create").click();
    settle(&mut h);
    match h.state().shell().dialog() {
        Some(Dialog::Form(f)) => assert_eq!(f.error, None, "nothing sent"),
        other => panic!("{other:?}"),
    }
    assert_eq!(h.state().shell().revision(), rev);
}

/// On the sample every device of the cabinet is placed: the dialog says so, without the line on the ticks, and its Fill
/// cannot be pressed.
#[test]
fn the_auto_fill_dialog_with_nothing_to_offer_says_so() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "layout.auto_fill_rail", json!({}));
    settle(&mut h);
    assert!(
        h.query_all_by_label("Auto-fill rail").next().is_some(),
        "the title"
    );
    assert!(
        h.query_all_by_label("Every device of +CAB is placed already.")
            .next()
            .is_some(),
        "the reason"
    );
    assert!(h.get_by_label("Fill").accesskit_node().is_disabled());
    assert!(h.query_all_by_label("Order").next().is_some());
}

#[test]
fn rail_1s_properties_show_its_free_length() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    let (r1, free) = h
        .state()
        .shell()
        .panel_tables()
        .unwrap()
        .carriers
        .iter()
        .find(|c| c.label.english() == "Rail 1")
        .map(|c| (c.id, c.free_length.expect("a rail's free length")))
        .unwrap();
    dispatch(&mut h, "select.set", json!({ "ids": [r1.to_string()] }));
    settle(&mut h);
    assert!(h.query_all_by_label("Free length").next().is_some());
    // The rail's length less what Auto-fill rail placed on it and its end brackets, in millimetres.
    let text = format!("{} mm", free as f64 / 1e6);
    assert!(h.query_all_by_label(&text).next().is_some(), "{text}");
}

/// The placement of device `tag` on 902.
fn placement_of(h: &Harness<'_, App>, tag: &str) -> String {
    h.state()
        .shell()
        .panel_tables()
        .unwrap()
        .placements
        .iter()
        .find(|p| p.tag == tag)
        .unwrap_or_else(|| panic!("no placement {tag}"))
        .id
        .to_string()
}

/// The text of the focused text field.
fn focused_field(h: &Harness<'_, App>) -> (String, egui::Rect) {
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.is_focused())
        .unwrap_or_else(|| {
            panic!(
                "the focused field: {:?}",
                h.get_all_by_role(egui::Role::TextInput)
                    .map(|n| (
                        n.accesskit_node().label(),
                        n.accesskit_node().value(),
                        n.is_focused()
                    ))
                    .collect::<Vec<_>>()
            )
        });
    (
        field.accesskit_node().value().unwrap_or_default().to_owned(),
        field.rect(),
    )
}

/// -102F1's Realised part edited, then the same row of -101G1's placement edited: the editor shows
/// -101G1's own part, not -102F1's. Once with the first editor cancelled and frames between, once with `select.set` on -101G1's placement and `props.edit` on the same row with no frame between, the
/// first editor's field still focused: the field keeps its focus across the change and still shows -101G1's own part.
#[test]
fn the_editor_of_another_selection_shows_its_own_value() {
    for frames_between in [true, false] {
        let tmp = Tmp::new();
        let mut h = on_sample(&tmp, "902");
        let row = json!({"row": "placement/derived.realised_part"});
        let f1 = placement_of(&h, "-102F1");
        let g1 = placement_of(&h, "-101G1");
        dispatch(&mut h, "select.set", json!({"ids": [f1]}));
        settle(&mut h);
        dispatch(&mut h, "props.edit", row.clone());
        settle(&mut h);
        assert_eq!(
            focused_field(&h).0,
            "EW-GEN-MCB-1",
            "frames between: {frames_between}"
        );
        if frames_between {
            dispatch(&mut h, "props.cancel", json!({}));
            settle(&mut h);
            dispatch(&mut h, "select.set", json!({"ids": [g1]}));
            settle(&mut h);
            dispatch(&mut h, "props.edit", row);
            settle(&mut h);
        } else {
            dispatch(&mut h, "select.set", json!({"ids": [g1]}));
            dispatch(&mut h, "props.edit", row);
            settle(&mut h);
        }
        let buffer = h
            .state()
            .shell()
            .property_grid()
            .edit()
            .expect("an editor")
            .buffer
            .clone();
        assert_eq!(
            (focused_field(&h).0, buffer.as_str()),
            ("EW-GEN-PSU-1".to_owned(), "EW-GEN-PSU-1"),
            "frames between: {frames_between}"
        );
    }
}

/// Doc 16a §6.8, §6.21: the editor's text starts at the left of the room the cell editor gives it.
#[test]
fn the_editors_text_is_padded_from_the_fields_edge() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "select.set", json!({"ids": []}));
    settle(&mut h);
    dispatch(&mut h, "props.edit", json!({"row": "page/derived.surface"}));
    settle(&mut h);
    let (text, rect) = focused_field(&h);
    assert_eq!(text, "-UC1 mounting plate");
    let at = painted_texts(&h)
        .into_iter()
        .find(|(t, p)| t == "-UC1 mounting plate" && rect.expand(1.0).contains(*p))
        .map(|(_, p)| p)
        .unwrap_or_else(|| {
            panic!(
                "the field's text in {rect:?}: {:?}",
                painted_texts(&h)
                    .into_iter()
                    .filter(|(t, _)| t.contains("UC1"))
                    .collect::<Vec<_>>()
            )
        });
    // The field is the text's room of the one cell editor, where the value's text stood at rest.
    assert!((at.x - rect.left()).abs() < 1.0, "{at:?} in {rect:?}");
}

/// A panel page's Surface, Label mode and Datum rows stand among its Key rows, on show above its topics (the Sheet
/// topic keeps the page's scale and its grid).
#[test]
fn the_surface_view_rows_stand_among_the_key_rows() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "select.set", json!({"ids": []}));
    settle(&mut h);
    let row = |label: &str| {
        h.get_all_by_role(egui::Role::Group)
            .find(|n| n.accesskit_node().label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("the row {label}"))
            .rect()
    };
    let sheet = h.get_by_role_and_label(egui::Role::Button, "Sheet").rect();
    for label in ["Surface", "Label mode", "Measured from"] {
        assert!(
            row(label).bottom() <= sheet.top() + 0.5,
            "{label} above the topics"
        );
    }
}

/// F2 (`props.edit`) on a row below the pane's fold scrolls the row into view, so its editor shows inside
/// the pane.
#[test]
fn an_editor_opened_out_of_view_scrolls_into_view() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-102F1"]}));
    // More open: its rows run below the fold.
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "more", "expanded": true}),
    );
    settle(&mut h);
    let pane_name = ew_viewmodel::strings::text(ew_viewmodel::key!("pane-properties"));
    let pane = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(pane_name))
        .expect("the Properties pane")
        .rect();
    // The last editable row on show, in the order the pane draws them (Key rows first, More last).
    let shell = h.state().shell();
    let last = shell
        .properties_rows()
        .into_iter()
        .map(|v| v.row)
        .rev()
        .find(|r| {
            r.actions.contains(&ew_viewmodel::ew_api::output::RowAction::Edit)
                && !matches!(r.ty.inner(), ew_viewmodel::properties::FieldType::Bool)
        })
        .map(|r| r.key.clone())
        .expect("an editable row");
    let row_name = {
        let sheet = h.state().shell().property_grid().sheet().unwrap();
        let (section, row) = ew_viewmodel::properties::find_row(sheet, &last).unwrap();
        ew_viewmodel::properties::row_label(section, row)
    };
    let before = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(row_name.as_str()))
        .map(|n| n.rect())
        .expect("the row");
    assert!(
        before.top() >= pane.bottom(),
        "{last} starts below the fold: {before:?} {pane:?}"
    );
    dispatch(&mut h, "props.edit", json!({ "row": last }));
    settle(&mut h);
    let (_, field) = focused_field(&h);
    assert!(
        pane.contains_rect(field),
        "{last}: the editor {field:?} inside the pane {pane:?}"
    );
}

/// The texts the last frame painted, with where each starts.
fn painted_texts(h: &Harness<'_, App>) -> Vec<(String, egui::Pos2)> {
    support::texts(h)
        .iter()
        .map(|t| (t.galley.text().to_owned(), t.pos))
        .collect()
}

/// Doc 16a §6.12: Create enclosure with its Create disabled at open (its part emptied
/// before the first frame) and no text field gives its first focus to its first enabled control, the location list.
#[test]
fn create_enclosure_disabled_at_open_focuses_its_first_control() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "layout.enclosure_new", json!({}));
    h.state_mut().shell_mut().set_form_field("part", "");
    settle(&mut h);
    let Some(Dialog::Form(form)) = h.state().shell().dialog().cloned() else {
        panic!("{:?}", h.state().shell().dialog());
    };
    assert!(
        form.fields.iter().all(|f| !f.is_text()),
        "two lists, no text field"
    );
    let spec = ew_viewmodel::dialogs::spec(&Dialog::Form(form), h.state().shell());
    assert_eq!(spec.primary.disabled.as_deref(), Some("Choose an enclosure part"));
    let focused: Vec<(egui::Role, Option<String>)> = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().is_focused())
        .map(|n| (n.accesskit_node().role(), n.accesskit_node().label()))
        .collect();
    assert_eq!(focused, [(egui::Role::ComboBox, Some("Location".to_owned()))]);
}

/// Ctrl+A on the page while a card shows the measures of what floats is the card's: its first field takes the keys,
/// and the page selects nothing (Select all ran under Place glands, and a Delete next would have taken six glands).
/// Draw rail's card on 902, then a device floated to its door by Place on 904.
#[test]
fn ctrl_a_on_the_page_goes_to_the_first_field_of_a_floating_things_card() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "904");
    h.set_size(egui::Vec2::new(1440.0, 900.0));
    let p = placement_of(&h, "-102S1");
    dispatch(
        &mut h,
        "command.run",
        json!({"cmd": "layout.remove", "params": {"placement": p}}),
    );
    // Draw rail; Place as its key runs it on a layout page, which floats the device that waits for the door.
    for (folio, arm, first) in [
        ("902", "tool.rail_draw", "Start X"),
        ("904", "tool.place", "Centre X"),
    ] {
        dispatch(&mut h, "page.goto", json!({ "folio": folio }));
        dispatch(&mut h, "select.set", json!({"ids": []}));
        let (action, params) = h.state().shell().shortcut_action(arm);
        let params = if params.is_null() { json!({}) } else { params };
        dispatch(&mut h, action, params);
        settle(&mut h);
        assert!(h.state().shell().tool().name() != "select", "{arm} arms a tool");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        settle(&mut h);
        assert!(
            h.state().shell().selection().items.is_empty(),
            "{arm}: the page selected"
        );
        let focused: Vec<Option<String>> = h
            .get_all_by_role(egui::Role::TextInput)
            .filter(|n| n.is_focused())
            .map(|n| n.accesskit_node().label())
            .collect();
        assert_eq!(focused, [Some(first.to_owned())], "{arm}");
        dispatch(&mut h, "ui.dismiss", json!({}));
    }
}

#[test]
fn draw_card_exposes_precision_fields_and_digit_to_type_focus() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1440.0, 900.0));
    dispatch(&mut h, "tool.rail_draw", json!({}));
    settle(&mut h);
    for label in ["Start X", "Start Y", "Length"] {
        assert!(
            h.get_all_by_role(egui::Role::TextInput)
                .any(|n| n.accesskit_node().label().as_deref() == Some(label)),
            "armed card has {label}"
        );
    }
    assert!(
        h.query_all_by_label("Direction").next().is_some(),
        "armed card has Direction"
    );
    assert!(
        h.get_all_by_role(egui::Role::Button)
            .any(|n| n.accesskit_node().label().as_deref() == Some("Place")),
        "armed card has Place button"
    );
    // Digit-to-type focuses Start X when armed.
    h.input_mut().events.push(egui::Event::Text("2".into()));
    settle(&mut h);
    let focused_armed: Vec<Option<String>> = h
        .root()
        .children_recursive()
        .filter(|n| n.accesskit_node().is_focused())
        .map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(focused_armed, [Some("Start X".to_owned())]);

    // Anchor start point -> Drawing state shows Length, End X, End Y.
    dispatch(
        &mut h,
        "layout.draw_measure",
        json!({"field": "start_y", "text": "200", "commit": true}),
    );
    settle(&mut h);
    for label in ["Length", "End X", "End Y"] {
        assert!(
            h.get_all_by_role(egui::Role::TextInput)
                .any(|n| n.accesskit_node().label().as_deref() == Some(label)),
            "drawing card has {label}"
        );
    }
}

/// Select dragging a placement keeps its selection, and the place card shows where it would stand: Delete there is the
/// card's field's, never the selection's (doc 12-3d §12.7 item 5). -101F1 on 902, selected, then pressed off its
/// label and moved by 2 mm: the card holds Centre X and Y.
#[test]
fn delete_while_select_drags_a_placement_goes_to_the_card() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    h.set_size(egui::Vec2::new(1440.0, 900.0));
    settle(&mut h);
    let (centre, from) = {
        let s = h.state().shell();
        let t = s.panel_tables().unwrap();
        let p = t.placements.iter().find(|p| p.tag == "-101F1").unwrap();
        let (fp, sn) = (p.footprint, &s.canvas().unwrap().page().snapper);
        let at = |x: i128, y: i128| sn.page_to_sheet(t.to_page((x, y)));
        let (x0, y0) = (i128::from(fp.min().x.0), i128::from(fp.min().y.0));
        let (w, hh) = (i128::from(fp.width().0), i128::from(fp.height().0));
        // A tenth of the way in from a corner the label does not cover: a drag there moves the device.
        let corner = [(0, 0), (9, 0), (0, 9), (9, 9)]
            .map(|(i, j)| (x0 + w * (2 * i + 1) / 20, y0 + hh * (2 * j + 1) / 20))
            .into_iter()
            .find(|c| {
                let q = t.to_page(*c);
                p.label_box.is_none_or(|b| {
                    !((b.min().x.0..=b.max().x.0).contains(&q.0)
                        && (b.min().y.0..=b.max().y.0).contains(&q.1))
                })
            })
            .expect("a corner off the label");
        (at(x0 + w / 2, y0 + hh / 2), at(corner.0, corner.1))
    };
    let mm = |p: (i64, i64)| json!({"x_mm": p.0 as f64 / 1e6, "y_mm": p.1 as f64 / 1e6});
    dispatch(&mut h, "canvas.press", mm(centre));
    dispatch(&mut h, "canvas.release", mm(centre));
    let revision = h.state().shell().revision();
    dispatch(&mut h, "canvas.press", mm(from));
    dispatch(&mut h, "canvas.pointer", mm((from.0 + 2_000_000, from.1)));
    assert!(
        h.state().shell().layout_place_card().is_some(),
        "the place card shows"
    );
    // The card drawn once (its first frame sizes it, and a field there takes no focus).
    settle(&mut h);
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert_eq!(
        h.state().shell().selection().items.len(),
        1,
        "the selection stays"
    );
    assert_eq!(h.state().shell().revision(), revision, "nothing deleted");
    let focused: Vec<Option<String>> = h
        .get_all_by_role(egui::Role::TextInput)
        .filter(|n| n.is_focused())
        .map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(focused, [Some("Centre X".to_owned())]);
}
