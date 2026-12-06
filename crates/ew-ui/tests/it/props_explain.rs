// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties explains itself, through the window: a
//! category folded by a click on its header and by Enter on it; a row's explanation in the tooltip of its label; a
//! connection point marked not used from its row and from the page's right-click menu; a wire's potential, its
//! voltage set from the wire, and the source of a derived colour.

use crate::support;

use egui::{Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use ew_viewmodel::properties::{RowValue, find_row};
use ew_viewmodel::shell::Focus;
use serde_json::json;
use support::{Tmp, dispatch, settle};

/// The representation of folio 101 that draws the symbol `symbol` (-101F1's is `ew.iec.mcb-2p@qet10`).
fn symbol_on_101(h: &Harness<'_, App>, symbol: &str) -> String {
    h.state()
        .shell()
        .canvas()
        .expect("folio 101")
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.symbol_key == symbol)
        .unwrap_or_else(|| panic!("no {symbol} on 101"))
        .id
        .to_string()
}

/// A selected symbol shows its device's, its function's and its representation's sections. A click on the
/// representation's Placement header folds that category (its rows go, its chevron turns), a second click unfolds it,
/// and Enter on the focused header folds it again; the fold is kept when the selection changes and comes back.
#[test]
fn a_click_on_a_category_header_folds_it() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "props.show", json!({"on": true}));
    let f1 = symbol_on_101(&h, "ew.iec.mcb-2p@qet10");
    dispatch(&mut h, "select.set", json!({"ids": [f1]}));
    settle(&mut h);
    let collapsed = |h: &Harness<'_, App>| {
        h.state()
            .shell()
            .properties_collapsed()
            .into_iter()
            // Tier-2 categories start collapsed by default; track Placement explicitly.
            .filter(|k| k == "representation/placement")
            .collect::<Vec<_>>()
    };
    let expand_placement = json!({"category": "placement", "kind": "representation", "expanded": true});
    dispatch(&mut h, "props.category", expand_placement);
    dispatch(
        &mut h,
        "props.category",
        json!({"category": "placement", "kind": "device", "expanded": true}),
    );
    settle(&mut h);
    let headers = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::Role::Button)
            .filter(|n| n.accesskit_node().label().as_deref() == Some("Placement"))
            .count()
    };
    // The device's section has a Placement category too, above the representation's.
    assert_eq!(headers(&h), 2);
    assert!(collapsed(&h).is_empty());
    last_placement(&h).scroll_to_me();
    settle(&mut h);
    last_placement(&h).click();
    settle(&mut h);
    assert_eq!(collapsed(&h), ["representation/placement"]);
    assert!(!drawn(&h, "Orientation"), "the folded rows go");
    last_placement(&h).click();
    settle(&mut h);
    assert!(collapsed(&h).is_empty());
    assert!(drawn(&h, "Orientation"));
    // From the keyboard: Enter and Space on the focused header.
    last_placement(&h).focus();
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(collapsed(&h), ["representation/placement"]);
    h.key_press(Key::Space);
    settle(&mut h);
    assert!(collapsed(&h).is_empty());
    h.key_press(Key::Space);
    settle(&mut h);
    // Another selection and back: the fold stays.
    dispatch(&mut h, "select.set", json!({"ids": []}));
    dispatch(&mut h, "select.set", json!({"ids": [f1]}));
    settle(&mut h);
    assert_eq!(collapsed(&h), ["representation/placement"]);
    assert!(!drawn(&h, "Orientation"));
    h.state_mut().shell_mut().shutdown();
}

/// The pointer resting on a row's label shows what the row is in its tooltip: the Tag row of -101F1 says how
/// the tag is made.
#[test]
fn a_rows_tooltip_explains_it() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "view.reduce_motion", json!({"on": false}));
    dispatch(&mut h, "props.show", json!({"on": true}));
    let f1 = symbol_on_101(&h, "ew.iec.mcb-2p@qet10");
    dispatch(&mut h, "select.set", json!({"ids": [f1]}));
    settle(&mut h);
    let help = ew_viewmodel::strings::field_help("device", "derived.tag").expect("the Tag row's explanation");
    let label = h
        .get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Tag"))
        .expect("the Tag row's label")
        .rect();
    h.hover_at(label.center());
    let start = h.ctx.input(|i| i.time);
    let mut shown = false;
    for i in 0..40 {
        h.input_mut().time = Some(start + f64::from(i) * 0.05);
        h.step();
        shown |= h
            .get_all_by_role(egui::Role::Label)
            .any(|n| n.accesskit_node().value().is_some_and(|v| v.starts_with(help)));
    }
    assert!(shown, "the tooltip: {help}");
    h.state_mut().shell_mut().shutdown();
}

/// From Properties: a right-click on -101F1's first connection point row offers Mark not used; its click marks
/// the point not used in one undo step, and the row says so; the menu then offers Mark used.
#[test]
fn a_connection_point_is_marked_not_used_from_its_row() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "props.show", json!({"on": true}));
    let f1 = symbol_on_101(&h, "ew.iec.mcb-2p@qet10");
    dispatch(&mut h, "select.set", json!({"ids": [f1]}));
    settle(&mut h);
    let key = "function/derived.cp[0]";
    let point = |h: &Harness<'_, App>| match find_row(h.state().shell().properties().sheet().unwrap(), key)
        .map(|(_, r)| r.value.clone())
    {
        Some(RowValue::One { json, text }) => (json, text),
        other => panic!("{other:?}"),
    };
    let (json, label) = point(&h);
    let (function, idx) = (
        json["function"].as_str().unwrap().parse().unwrap(),
        json["idx"].as_u64().unwrap() as u16,
    );
    assert!(!h.state().shell().cp_unused(function, idx));
    let rev = h.state().shell().revision();
    choose_from_row_menu(&mut h, "Pin 1", "Mark not used");
    assert!(h.state().shell().cp_unused(function, idx), "marked not used");
    assert_eq!(h.state().shell().revision(), rev.map(|r| r + 1), "one step");
    assert_eq!(point(&h).1, format!("{label} · not used"));
    choose_from_row_menu(&mut h, "Pin 1", "Mark used");
    assert!(!h.state().shell().cp_unused(function, idx), "used again");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert!(h.state().shell().cp_unused(function, idx), "the undo");
    h.state_mut().shell_mut().shutdown();
}

/// On the page: a right-click on the unconnected connection point X1 of a second lamp -102E2, placed right of
/// the drawing without joining anything (the sample wires every pin it draws), offers to mark that point not used;
/// its click marks it, and its unconnected-point finding drops to an info.
#[test]
fn a_connection_point_is_marked_not_used_from_the_page() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "102");
    for (action, params) in [
        ("cursor.set", json!({"x_mm": 200.0, "y_mm": 100.0})),
        ("tool.place", json!({})),
        ("place.pick", json!({"part": "EW-GEN-LMP-1"})),
        ("canvas.activate", json!({"alt": true})),
        ("ui.dismiss", json!({})),
    ] {
        dispatch(&mut h, action, params);
    }
    settle(&mut h);
    let cp = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .cps
        .iter()
        .find(|c| c.label == "-102E2:X1")
        .cloned()
        .expect("-102E2:X1 on folio 102");
    let sheet = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .snapper
        .page_to_sheet(cp.at);
    let at = support::screen(&h, sheet);
    h.hover_at(at);
    settle(&mut h);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    settle(&mut h);
    h.get_all_by_role(egui::Role::Button)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Mark -102E2:X1 not used"))
        .expect("Mark -102E2:X1 not used in the page's menu")
        .click();
    settle(&mut h);
    assert!(h.state().shell().cp_unused(cp.function, cp.idx));
    // Its finding of an unconnected connection point is an info now.
    let findings: Vec<(&str, String)> = h
        .state()
        .shell()
        .properties()
        .sheet()
        .map(|s| {
            s.header
                .findings
                .iter()
                .map(|f| (f.severity.name(), f.message.clone()))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        findings
            .iter()
            .any(|(severity, message)| *severity == "info" && message.contains("marked not used")),
        "{findings:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The sheet of the wire 101.1 (from the incoming terminal -X1011:L1 to the main switch, on L1) shows its
/// potential's definition, with its type and voltage; the voltage is typed from the
/// wire's sheet and set in one undo step. Its colour's chip names the colour profile, and Go to source shows the
/// project's colour profile row.
#[test]
fn a_wire_shows_and_sets_its_potential_and_the_source_of_its_colour() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "props.show", json!({"on": true}));
    let wire = support::wire_between(&h, "-X1011:L1/a", "-101Q1:1");
    dispatch(&mut h, "select.set", json!({"ids": [wire]}));
    settle(&mut h);
    let sheet = h.state().shell().properties().sheet().unwrap().clone();
    assert!(
        sheet.sections.iter().any(|s| s.kind == "potential_def"),
        "the potential's definition"
    );
    assert!(find_row(&sheet, "potential_def/ptype").is_some());
    // Its point by its printed label, never its JSON.
    let at = find_row(&sheet, "potential_def/at").map(|(_, r)| r.value.clone());
    assert!(
        matches!(&at, Some(RowValue::One { text, .. }) if !text.starts_with('{') && text.contains(':')),
        "{at:?}"
    );
    let voltage = |h: &Harness<'_, App>| match find_row(
        h.state().shell().properties().sheet().unwrap(),
        "potential_def/voltage",
    )
    .map(|(_, r)| r.value.clone())
    {
        Some(RowValue::One { text, .. }) => Some(text),
        _ => None,
    };
    let before = voltage(&h);
    assert_ne!(before.as_deref(), Some("230 V"));
    // The keyboard: E focuses the grid, the cursor to the Voltage row, Enter opens it, 230, Enter.
    h.key_press(Key::E);
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(Focus::Properties));
    row_to(&mut h, "potential_def/voltage");
    h.key_press(Key::Enter);
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    settle(&mut h);
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Voltage"))
        .expect("the Voltage field")
        .type_text("230");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(
        voltage(&h).is_some_and(|v| v.starts_with("230")),
        "{:?}",
        voltage(&h)
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(voltage(&h), before);
    // The colour comes from the colour profile: its chip says so, and Go to source shows that row.
    let colour = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Colour"))
        .expect("the Colour row");
    assert!(
        colour
            .accesskit_node()
            .description()
            .is_some_and(|d| d.contains("colour profile")),
        "{:?}",
        colour.accesskit_node().description()
    );
    choose_from_row_menu(&mut h, "Colour", "Go to source");
    assert_eq!(
        h.state().shell().properties_row().as_deref(),
        Some("project/settings.colour_profile")
    );
    h.state_mut().shell_mut().shutdown();
}

/// The owner's case: an interruption point whose potential no definition names shows its Potential row, and
/// that row's menu offers Define potential…, which opens its form at the point; the potential defined there shows its
/// voltage under the point's sheet.
#[test]
fn an_interruption_point_without_a_definition_offers_define_potential() {
    let tmp = Tmp::new();
    let mut h = support::on_sample(&tmp, "101");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    dispatch(&mut h, "props.show", json!({"on": true}));
    // The interruption point 24V on folio 101; its potential is defined at the power supply's +, which goes.
    let ip = h
        .state()
        .shell()
        .canvas()
        .expect("folio 101")
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.ip.as_ref().is_some_and(|ip| ip.name == "24V"))
        .expect("the interruption point 24V")
        .id
        .to_string();
    dispatch(&mut h, "select.set", json!({ "ids": [ip] }));
    settle(&mut h);
    let def = h
        .state()
        .shell()
        .properties()
        .sheet()
        .and_then(|s| s.sections.iter().find(|s| s.kind == "potential_def"))
        .expect("the potential's definition")
        .targets[0];
    dispatch(
        &mut h,
        "command.run",
        json!({"cmd": "edit.delete", "params": {"targets": [{"kind": "potential_def", "id": def.to_string()}]}}),
    );
    dispatch(&mut h, "select.set", json!({ "ids": [ip] }));
    settle(&mut h);
    let sheet = h.state().shell().properties().sheet().unwrap().clone();
    assert!(sheet.sections.iter().all(|s| s.kind != "potential_def"));
    assert!(find_row(&sheet, "function/derived.potential").is_some());
    choose_from_row_menu(&mut h, "Potential", "Define potential…");
    assert_eq!(
        h.state()
            .shell()
            .palette()
            .and_then(|p| p.form.as_ref())
            .map(|f| f.action),
        Some("potential.draw")
    );
    // The form's submission.
    dispatch(
        &mut h,
        "potential.draw",
        json!({"name": "L", "type": "L", "voltage": "230"}),
    );
    dispatch(&mut h, "select.set", json!({ "ids": [ip] }));
    settle(&mut h);
    let sheet = h.state().shell().properties().sheet().unwrap().clone();
    let voltage = find_row(&sheet, "potential_def/voltage").map(|(_, r)| r.value.clone());
    assert!(
        matches!(&voltage, Some(RowValue::One { text, .. }) if text.starts_with("230")),
        "{voltage:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Opens the actions menu of the row labelled `row` with a right-click and chooses `item`.
fn choose_from_row_menu(h: &mut Harness<'_, App>, row: &str, item: &str) {
    let node = h
        .get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(row))
        .unwrap_or_else(|| panic!("the row {row}"));
    node.scroll_to_me();
    settle(h);
    h.get_all_by_role(egui::Role::Group)
        .find(|n| n.accesskit_node().label().as_deref() == Some(row))
        .unwrap()
        .click_secondary();
    settle(h);
    let items: Vec<String> = h
        .get_all_by_role(egui::Role::MenuItem)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    h.get_all_by_role(egui::Role::MenuItem)
        .find(|n| n.accesskit_node().label().as_deref() == Some(item))
        .unwrap_or_else(|| panic!("{item} in {items:?}"))
        .click();
    settle(h);
}

/// Moves the grid's row cursor with the arrow keys until it is on `key` (bounded).
fn row_to(h: &mut Harness<'_, App>, key: &str) {
    h.key_press(Key::Home);
    settle(h);
    for _ in 0..300 {
        if h.state().shell().properties_row().as_deref() == Some(key) {
            return;
        }
        h.key_press(Key::ArrowDown);
        settle(h);
    }
    panic!("the row cursor did not reach {key}");
}

/// Whether the grid drew the row labelled `label` (its named `Group` node).
fn drawn(h: &Harness<'_, App>, label: &str) -> bool {
    h.get_all_by_role(egui::Role::Group)
        .any(|n| n.accesskit_node().label().as_deref() == Some(label))
}

/// The last Placement header of the grid in layout order: the representation's.
fn last_placement<'h>(h: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
    let mut all: Vec<_> = h
        .get_all_by_role(egui::Role::Button)
        .filter(|n| n.accesskit_node().label().as_deref() == Some("Placement"))
        .collect();
    all.sort_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    all.pop().expect("a Placement header")
}
