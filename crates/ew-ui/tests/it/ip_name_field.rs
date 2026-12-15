// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the window without rendering: the IP tool's name field in the tool strip keeps the canvas keys
//! (P, D, B) while it has the focus (the `text_edit_focused` gate of the key routing in `app.rs`), and Enter sends the
//! name to the tool.

use crate::support;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use ew_ui::app::App;
use serde_json::json;
use support::{Tmp, dispatch, on_sample, settle};

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    settle(h);
}

fn ghost(h: &Harness<'_, App>) -> Option<ew_viewmodel::tools::Ghost> {
    h.state().shell().tool_ghost()
}

fn direction(h: &Harness<'_, App>) -> &'static str {
    match ghost(h) {
        Some(ew_viewmodel::tools::Ghost::Ip { direction, .. }) => direction,
        other => panic!("not the IP tool's ghost: {other:?}"),
    }
}

#[test]
fn p_d_and_b_stay_with_the_ip_name_field_while_it_has_the_focus() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    // P on the canvas arms the IP tool; D turns its direction.
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    let first = direction(&h);
    press(&mut h, Key::D);
    let second = direction(&h);
    assert_ne!(first, second, "D reaches the tool from the canvas");
    // The name field in the tool strip takes the focus and the text.
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field");
    field.click();
    settle(&mut h);
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field");
    field.type_text("X1");
    settle(&mut h);
    // While it has the focus, P, D and B are the field's: the tool, its direction and the active tool stay.
    let rev = h.state().shell().revision();
    for k in [Key::P, Key::D, Key::B] {
        press(&mut h, k);
    }
    assert_eq!(h.state().shell().tool().name(), "ip", "B arms no black box tool");
    assert_eq!(direction(&h), second, "D does not reach the tool");
    assert_eq!(h.state().shell().revision(), rev);
    // "Enter or Tab ends the name and gives the keys back to the tool." Enter sends the name, the
    // field gives up the focus, and D turns the tool again.
    press(&mut h, Key::Enter);
    assert_eq!(ghost_name(&h), "X1");
    assert!(!h.ctx.text_edit_focused(), "Enter ends the field's focus");
    press(&mut h, Key::D);
    assert_ne!(direction(&h), second, "D reaches the tool again");
    assert_eq!(ghost_name(&h), "X1", "the tool keeps the name");
}

/// The name the IP tool's ghost carries.
fn ghost_name(h: &Harness<'_, App>) -> String {
    match ghost(h) {
        Some(ew_viewmodel::tools::Ghost::Ip { name, .. }) => name,
        other => panic!("not the IP tool's ghost: {other:?}"),
    }
}

/// "Enter or Tab ends the name and gives the keys back to the tool." Tab does what Enter does: the
/// focus goes to no other widget, Tab does not reach the canvas, and D turns the tool again.
#[test]
fn tab_ends_the_ip_name_and_gives_the_keys_back_to_the_tool() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    let first = direction(&h);
    type_in_name_field(&mut h, "X1");
    press(&mut h, Key::D);
    assert_eq!(direction(&h), first, "D is the field's");
    press(&mut h, Key::Tab);
    assert!(!h.ctx.text_edit_focused(), "Tab ends the field's focus");
    let focused: Vec<egui::Role> = h
        .query_all(egui_kittest::kittest::by().predicate(|n| n.is_focused()))
        .map(|n| n.accesskit_node().role())
        .collect();
    assert_eq!(focused, [egui::Role::Canvas], "the keys go back to the canvas");
    assert_eq!(ghost_name(&h), "X1");
    press(&mut h, Key::D);
    assert_ne!(direction(&h), first, "D reaches the tool again");
    assert_eq!(ghost_name(&h), "X1", "the tool keeps the name");
}

/// The field's tooltip names the keys that end it (doc 16a P8).
#[test]
fn the_ip_name_tooltip_names_the_keys_that_end_it() {
    const TIP: &str = "Enter or Tab ends the name and gives the keys back to the tool";
    assert_eq!(
        ew_viewmodel::strings::text(ew_viewmodel::key!("action-ip-name-hint")),
        TIP
    );
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    assert!(h.query_by_label(TIP).is_none(), "no tooltip before the hover");
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .hover();
    settle(&mut h);
    settle(&mut h);
    assert!(h.query_by_label(TIP).is_some(), "the field's tooltip");
}

/// The IP points of the page on show: (representation, name).
fn ips(h: &Harness<'_, App>) -> Vec<(String, String)> {
    h.state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .filter_map(|r| r.ip.as_ref().map(|ip| (r.id.to_string(), ip.name.clone())))
        .collect()
}

/// The text of the IP name field.
fn name_field_text(h: &Harness<'_, App>) -> Option<String> {
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .accesskit_node()
        .value()
        .map(|v| v.to_string())
}

/// Clicks the IP name field (it takes the focus) and types `text` into it.
fn type_in_name_field(h: &mut Harness<'_, App>, text: &str) {
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .click();
    settle(h);
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .type_text(text);
    settle(h);
}

/// A name typed in Tool options and left by a click on the canvas, without
/// Enter, names the point that click places; the field keeps the name for the point's partner.
#[test]
fn a_typed_name_left_by_a_click_on_the_canvas_names_the_placed_point() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    type_in_name_field(&mut h, "0V");
    assert_eq!(click_canvas_centre(&mut h), vec!["0V".to_owned()]);
    assert_eq!(name_field_text(&h).as_deref(), Some("0V"));
}

/// "after one placement the tool renames itself L1-1", and D typed into the
/// name. A name typed once names a pair: the first point is the source, and the tool then floats the same name as
/// a target, which the second click places. With the name typed and the pointer moved back to the sheet, D turns
/// the direction and is not typed into the name.
#[test]
fn a_name_typed_once_names_the_source_and_its_target_and_d_on_the_sheet_turns_the_direction() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    press(&mut h, Key::D);
    while direction(&h) != "source" {
        press(&mut h, Key::D);
    }
    type_in_name_field(&mut h, "FT1657");
    assert!(h.ctx.text_edit_focused());
    // The pointer back on the sheet: the keys are the tool's again.
    let bounds = h
        .get_all_by_role(egui::Role::Canvas)
        .next()
        .expect("the canvas node")
        .accesskit_node()
        .raw_bounds()
        .expect("bounds");
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    h.event(egui::Event::PointerMoved(centre));
    settle(&mut h);
    assert!(!h.ctx.text_edit_focused(), "the sheet takes the keys back");
    press(&mut h, Key::D);
    assert_eq!(ghost_name(&h), "FT1657", "D is not typed into the name");
    assert_eq!(direction(&h), "target", "D turns the direction");
    press(&mut h, Key::D);
    assert_eq!(direction(&h), "source", "and back");
    // The source, then its partner: the same name, a target, without typing again.
    assert_eq!(click_canvas_centre(&mut h), vec!["FT1657".to_owned()]);
    assert_eq!(ghost_name(&h), "FT1657", "the tool keeps the name");
    assert_eq!(
        direction(&h),
        "target",
        "the name has its source: the next point is a target"
    );
    assert_eq!(name_field_text(&h).as_deref(), Some("FT1657"));
    assert_eq!(h.state().shell().ip_typed_name(), Some("FT1657"));
    h.event(egui::Event::PointerMoved(centre + egui::vec2(0.0, 80.0)));
    settle(&mut h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: centre + egui::vec2(0.0, 80.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(&mut h);
    let mut pair: Vec<(String, String)> = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .filter_map(|r| r.ip.as_ref())
        .filter(|ip| ip.name == "FT1657")
        .map(|ip| {
            (
                ip.name.clone(),
                ew_viewmodel::ew_api::output::ip_direction_word(&ip.direction),
            )
        })
        .collect();
    pair.sort();
    assert_eq!(
        pair,
        [
            ("FT1657".to_owned(), "source".to_owned()),
            ("FT1657".to_owned(), "target".to_owned())
        ]
    );
    // The pair stands and the name stays in the field: the next click is one more place its source feeds.
    assert_eq!(h.state().shell().ip_typed_name(), Some("FT1657"));
    assert_eq!(name_field_text(&h).as_deref(), Some("FT1657"));
    assert_eq!(ghost_name(&h), "FT1657");
}

/// "while an interruption point is placed and its name is typed, the
/// small name window turns grey as if disabled". The tool's ghost follows the pointer, and the card fades while
/// the ghost is under it; with the pointer on the name field, and while the name is typed, the card is whole.
#[test]
fn the_tool_options_card_is_whole_while_its_name_field_is_used() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    settle(&mut h);
    let t = ew_ui::theme::current(&h.ctx);
    let fill = t.surface_panel.color32();
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .rect();
    h.event(egui::Event::PointerMoved(field.center()));
    settle(&mut h);
    settle(&mut h);
    assert!(card_painted(&h, fill), "whole with the pointer on the field");
    assert!(!card_painted(&h, fill.gamma_multiply(0.4)));
    type_in_name_field(&mut h, "X1");
    settle(&mut h);
    assert!(card_painted(&h, fill), "whole while the name is typed");
    assert!(!card_painted(&h, fill.gamma_multiply(0.4)));
}

/// Whether the frame paints the tool options card in `fill`: a filled rectangle of the card's width in that colour
/// (the card's fill whole, or at 40 %).
fn card_painted(h: &Harness<'_, App>, fill: egui::Color32) -> bool {
    support::shapes(h).iter().any(|(s, _)| {
        matches!(s, egui::Shape::Rect(r) if r.fill == fill && r.rect.width() > 100.0 && r.rect.width() < 600.0)
    })
}

/// The field shows the typed name after the focus leaves it and after a point takes it; empty, it shows
/// the HUD's proposal as its hint.
#[test]
fn the_ip_name_field_keeps_the_typed_name_for_the_partner_point() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    let proposal = ghost_name(&h);
    assert!(!proposal.is_empty());
    assert_eq!(name_field_text(&h).unwrap_or_default(), "");
    assert_eq!(name_field_placeholder(&h).as_deref(), Some(proposal.as_str()));
    type_in_name_field(&mut h, "X1");
    press(&mut h, Key::Tab);
    assert!(!h.ctx.text_edit_focused(), "Tab ends the field's focus");
    assert_eq!(
        name_field_text(&h).as_deref(),
        Some("X1"),
        "the field keeps the typed name"
    );
    assert_eq!(h.state().shell().ip_typed_name(), Some("X1"));
    assert_eq!(click_canvas_centre(&mut h), vec!["X1".to_owned()]);
    assert_eq!(h.state().shell().ip_typed_name(), Some("X1"));
    assert_eq!(
        name_field_text(&h).as_deref(),
        Some("X1"),
        "the name stays for the partner"
    );
}

/// The hint text of the IP name field.
fn name_field_placeholder(h: &Harness<'_, App>) -> Option<String> {
    h.get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .accesskit_node()
        .placeholder()
        .map(|v| v.to_string())
}

/// A name typed and then erased is cancelled, so the point the next click places
/// takes its automatic name, not the last text the field sent ("0").
#[test]
fn a_typed_name_erased_from_the_field_is_cancelled() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    type_in_name_field(&mut h, "0V");
    press(&mut h, Key::Backspace);
    press(&mut h, Key::Backspace);
    assert_eq!(name_field_text(&h).unwrap_or_default(), "");
    match ghost(&h) {
        Some(ew_viewmodel::tools::Ghost::Ip { name, .. }) => assert_eq!(name, "IP"),
        other => panic!("not the IP tool's ghost: {other:?}"),
    }
    assert_eq!(click_canvas_centre(&mut h), vec!["IP".to_owned()]);
}

/// A click in the middle of the canvas (no Enter before it); returns the names of the interruption points it placed.
fn click_canvas_centre(h: &mut Harness<'_, App>) -> Vec<String> {
    let bounds = h
        .get_all_by_role(egui::Role::Canvas)
        .next()
        .expect("the canvas node")
        .accesskit_node()
        .raw_bounds()
        .expect("bounds");
    let at = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    let before = ips(h);
    h.event(egui::Event::PointerMoved(at));
    settle(h);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(h);
    ips(h)
        .into_iter()
        .filter(|ip| !before.contains(ip))
        .map(|(_, name)| name)
        .collect()
}

/// At 1920 × 1080 the IP tool's Tool options card takes the pointer, as everything drawn over the sheet does. A
/// click on its frame (its free area, left of its first control, and its top edge above the name field, where a run's
/// clicks placed points on the sheet's border) places nothing on the sheet and gives the keys to the name field; with
/// the pointer on the card the card is whole. Away from it the card is a chip obstacle.
#[test]
fn a_click_on_the_tool_options_card_beside_its_controls_gives_the_name_the_keys_and_places_nothing() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    settle(&mut h);
    let t = ew_ui::theme::current(&h.ctx);
    let label = h
        .get_all_by_role(egui::Role::Label)
        .find(|n| n.accesskit_node().value().as_deref() == Some("Interruption point name"))
        .expect("the IP name's label")
        .rect();
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .rect();
    // The frame's padding left of the first control, and a point inside the card's top edge above the field.
    let padding = egui::pos2(label.left() - t.space_2 / 2.0, label.center().y);
    let card_fill = t.surface_panel.color32();
    let faded_fill = card_fill.gamma_multiply(0.4);
    let painted = card_painted;
    // The pointer away from the card: the card is whole and a chip obstacle (the HUD, the zoom control, the card).
    let away = egui::pos2(padding.x + 300.0, padding.y + 200.0);
    h.event(egui::Event::PointerMoved(away));
    settle(&mut h);
    settle(&mut h);
    // The three by membership, no total (a set that grows). The zoom control by its bottom-right corner.
    let (_, hud, pane) = h.state().command_surface_rects();
    let (hud, pane) = (hud.unwrap(), pane.unwrap());
    let zoom_corner = egui::pos2(pane.right() - t.space_4 - 1.0, pane.bottom() - t.space_5 - 1.0);
    let obstacles = h.state_mut().canvas_host().chrome_obstacles(0).to_vec();
    assert!(obstacles.contains(&hud), "the HUD: {obstacles:?}");
    assert!(
        obstacles.iter().any(|r| r.contains(zoom_corner)),
        "the zoom control: {obstacles:?}"
    );
    let card = *obstacles
        .iter()
        .find(|r| r.contains(padding))
        .unwrap_or_else(|| panic!("the card: {obstacles:?}"));
    assert!(painted(&h, card_fill), "the card whole");
    assert!(!painted(&h, faded_fill));
    let edge = egui::pos2(field.center().x, card.top() + 1.0);
    assert!(
        edge.y < field.top(),
        "the edge {edge:?} above the field {field:?}"
    );
    for at in [padding, edge] {
        // The pointer on the card: the ghost stays on the sheet, the card whole.
        h.event(egui::Event::PointerMoved(at));
        settle(&mut h);
        settle(&mut h);
        assert!(painted(&h, card_fill), "the card whole with the pointer on it");
        assert!(!painted(&h, faded_fill));
        // A click there places no point, and the name field takes the keys.
        let before = ips(&h);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        settle(&mut h);
        settle(&mut h);
        assert_eq!(ips(&h), before, "the click at {at:?} reached the sheet");
        assert!(
            h.ctx.text_edit_focused(),
            "the name field has the keys after a click at {at:?}"
        );
        press(&mut h, Key::Tab);
        assert!(!h.ctx.text_edit_focused());
    }
    h.state_mut().shell_mut().shutdown();
}

/// At 1920 × 1080 a click in the gap between the IP name's label and its field places no point on the sheet beneath;
/// the field takes its own click. Folio 3, whose sheet is free beneath the card (103's routed wires run there, and a
/// point is not placed on a wire).
#[test]
fn a_click_in_a_gap_between_the_tool_options_controls_places_nothing() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "105");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    settle(&mut h);
    let field = h
        .get_all_by_role(egui::Role::TextInput)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Interruption point name"))
        .expect("the IP name field")
        .rect();
    let label = h
        .get_all_by_role(egui::Role::Label)
        .find(|n| n.accesskit_node().value().as_deref() == Some("Interruption point name"))
        .expect("the IP name's label")
        .rect();
    assert!(
        label.right() < field.left(),
        "a gap between {label:?} and {field:?}"
    );
    let click = |h: &mut Harness<'_, App>, at: egui::Pos2| {
        h.event(egui::Event::PointerMoved(at));
        settle(h);
        settle(h);
        let before = ips(h).len();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        settle(h);
        ips(h).len() - before
    };
    let gap = egui::pos2((label.right() + field.left()) / 2.0, field.center().y);
    assert_eq!(click(&mut h, gap), 0, "the click in the gap reached the sheet");
    assert_eq!(click(&mut h, field.center()), 0, "the field takes its click");
    assert!(h.ctx.text_edit_focused());
    h.state_mut().shell_mut().shutdown();
}

/// At 1920 × 1080 the Interruption point row of a placed point's function has no value, so its label
/// runs across the value column and is whole; a row with a value keeps the label column.
#[test]
fn a_row_with_no_value_lets_its_label_run_across_the_value_column() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    h.set_size(egui::Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    press(&mut h, Key::P);
    click_canvas_centre(&mut h);
    let id = ips(&h)[0].0.clone();
    press(&mut h, Key::Escape);
    dispatch(&mut h, "select.set", json!({"ids": [id]}));
    settle(&mut h);
    settle(&mut h);
    let t = ew_ui::theme::current(&h.ctx);
    let label_rect = |h: &Harness<'_, App>, label: &str| {
        let row = h
            .get_all_by_role(egui::Role::Group)
            .find(|n| n.accesskit_node().label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("the row {label}"))
            .rect();
        h.get_all_by_role(egui::Role::Button)
            .find(|n| n.accesskit_node().label().as_deref() == Some(label) && row.contains_rect(n.rect()))
            .unwrap_or_else(|| panic!("the label {label}"))
            .rect()
    };
    let whole = h.ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            "Interruption point".to_owned(),
            ew_ui::theme::font(&t.type_small),
            egui::Color32::WHITE,
        )
        .size()
        .x
    });
    let empty = label_rect(&h, "Interruption point");
    assert!(
        empty.width() >= whole,
        "the label needs {whole} and has {}",
        empty.width()
    );
    // A row with a value keeps the column the labels share.
    let with_value = label_rect(&h, "Direction");
    let name = label_rect(&h, "Name");
    assert_eq!(with_value.width(), name.width());
    assert!(
        with_value.width() <= empty.width(),
        "the column {} is wider than the run-on label {} (the column may take its labels' width)",
        with_value.width(),
        empty.width()
    );
}

/// Source and Target stand beside the name field as two choices, the direction the next click places selected (Source,
/// as the tool starts), and a click on the other chooses it and turns the ghost, as D does.
#[test]
fn source_and_target_are_two_choices_beside_the_name() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    let chosen = |h: &Harness<'_, App>, label: &str| {
        h.get_all_by_role(egui::Role::Tab)
            .find(|n| n.accesskit_node().label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("the choice {label}"))
            .accesskit_node()
            .is_selected()
    };
    let (now, other) = ("Source", "Target");
    assert_eq!(direction(&h), "source", "the tool starts at Source");
    assert_eq!(chosen(&h, now), Some(true), "the direction the next click places");
    assert_eq!(chosen(&h, other), Some(false));
    h.get_all_by_role(egui::Role::Tab)
        .find(|n| n.accesskit_node().label().as_deref() == Some(other))
        .expect("the other choice")
        .click();
    settle(&mut h);
    assert_eq!(direction(&h), other.to_lowercase());
    assert_eq!(chosen(&h, other), Some(true));
}

/// The pointer at `fraction` of the canvas's width, at its middle height.
fn pointer_at(h: &mut Harness<'_, App>, fraction: f64) -> egui::Pos2 {
    let b = h
        .get_all_by_role(egui::Role::Canvas)
        .next()
        .expect("the canvas node")
        .accesskit_node()
        .raw_bounds()
        .expect("bounds");
    let at = egui::pos2(
        (b.x0 + (b.x1 - b.x0) * fraction) as f32,
        ((b.y0 + b.y1) / 2.0) as f32,
    );
    h.event(egui::Event::PointerMoved(at));
    settle(h);
    at
}

/// With 24 V carried to the PLC page: the tool proposed Target at the page's left side, the person
/// clicked Target, and the point he placed further right turned source. The direction is the tool's, wherever the
/// pointer stands: the card's Target holds, and the point placed anywhere is a target, as the button said.
#[test]
fn a_direction_clicked_where_the_tool_proposed_it_holds() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    type_in_name_field(&mut h, "T5");
    press(&mut h, Key::Enter);
    let _ = pointer_at(&mut h, 0.12);
    assert_eq!(
        direction(&h),
        "source",
        "a new name starts with its source, at the left side too"
    );
    h.get_all_by_role(egui::Role::Tab)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Target"))
        .expect("the Target choice")
        .click();
    settle(&mut h);
    let centre = pointer_at(&mut h, 0.5);
    assert_eq!(
        direction(&h),
        "target",
        "the chosen direction holds in the middle of the page"
    );
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: centre,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(&mut h);
    let placed: Vec<String> = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .filter_map(|r| r.ip.as_ref())
        .filter(|ip| ip.name == "T5")
        .map(|ip| ew_viewmodel::ew_api::output::ip_direction_word(&ip.direction))
        .collect();
    assert_eq!(placed, ["target"]);
}

/// Interruption chosen on the bar while the page list had the focus; D then jumped in the page list and Ctrl+Z
/// said "No navigator row", leaving the point. A tool chosen takes the keys to the canvas: D turns its direction, and
/// one Ctrl+Z takes back the point just placed.
#[test]
fn a_tool_chosen_while_a_navigator_has_the_focus_takes_the_keys() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    dispatch(&mut h, "ui.focus", json!({"area": "navigator"}));
    dispatch(&mut h, "tool.ip", json!({}));
    assert!(
        matches!(
            h.state().shell().focus(),
            Some(ew_viewmodel::shell::Focus::Canvas(_))
        ),
        "{:?}",
        h.state().shell().focus()
    );
    let first = direction(&h);
    press(&mut h, Key::D);
    assert_ne!(direction(&h), first, "D reaches the tool");
    let before = ips(&h);
    assert_eq!(click_canvas_centre(&mut h).len(), 1, "the click places a point");
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(ips(&h), before, "one Ctrl+Z takes the point back");
}

/// The IP tool chosen by its key keeps the keys on the page (D turns it), and Ctrl+A there is the card's: the name
/// field takes the keys and the page selects nothing.
#[test]
fn ctrl_a_with_the_ip_tool_chosen_by_key_goes_to_the_name() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    dispatch(&mut h, "select.set", json!({"ids": []}));
    press(&mut h, Key::P);
    assert!(
        !h.ctx.text_edit_focused(),
        "chosen by key, the keys stay with the tool"
    );
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    settle(&mut h);
    assert!(
        h.state().shell().selection().items.is_empty(),
        "the page selected"
    );
    let focused: Vec<Option<String>> = h
        .get_all_by_role(egui::Role::TextInput)
        .filter(|n| n.is_focused())
        .map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(focused, [Some("Interruption point name".to_owned())]);
}

/// The name field commits as every field of the tool options card does: not while it is typed, on Enter or on
/// leaving, and Escape leaves it without the name.
#[test]
fn the_ip_name_commits_on_enter_and_escape_leaves_it_without_the_name() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    press(&mut h, Key::P);
    let proposed = ghost_name(&h);
    type_in_name_field(&mut h, "X9");
    assert_eq!(ghost_name(&h), proposed, "not while it is typed");
    press(&mut h, Key::Escape);
    assert_eq!(h.state().shell().tool().name(), "ip", "Escape is the field's");
    assert_eq!(ghost_name(&h), proposed, "Escape does not commit");
    assert_eq!(h.state().shell().ip_typed_name(), None);
    type_in_name_field(&mut h, "X9");
    press(&mut h, Key::Enter);
    assert_eq!(ghost_name(&h), "X9", "Enter commits");
}

/// Persona runs: points placed on the supply page while the tool options card showed Source came out as targets (a
/// click in the page's left quarter placed a target), and then a card that selected neither read as no clear state.
/// The direction is one state of the tool: the card always selects the one the next click places, Source as the tool
/// starts, and the click places it wherever it lands, in the left quarter too.
#[test]
fn the_card_shows_the_direction_the_next_click_places() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    support::bar_button(&h, "Interruption").click();
    settle(&mut h);
    let selected = |h: &Harness<'_, App>| -> Vec<String> {
        h.get_all_by_role(egui::Role::Tab)
            .filter(|n| n.accesskit_node().is_selected() == Some(true))
            .filter_map(|n| n.accesskit_node().label())
            .filter(|l| l == "Source" || l == "Target")
            .collect()
    };
    assert_eq!(selected(&h), ["Source"], "the tool starts at Source");
    let canvas = h
        .get_all_by_role(egui::Role::Canvas)
        .next()
        .expect("the canvas")
        .rect();
    let left = |height: f32| {
        egui::pos2(
            canvas.left() + canvas.width() * 0.15,
            canvas.top() + canvas.height() * height,
        )
    };
    let placed = |h: &mut Harness<'_, App>, left: egui::Pos2| {
        let before = ips(h);
        h.event(egui::Event::PointerMoved(left));
        settle(h);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: left,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        settle(h);
        let new: Vec<String> = h
            .state()
            .shell()
            .canvas()
            .unwrap()
            .page()
            .tables
            .reps
            .iter()
            .filter(|r| !before.iter().any(|(id, _)| *id == r.id.to_string()))
            .filter_map(|r| {
                r.ip.as_ref()
                    .map(|ip| ew_viewmodel::ew_api::output::ip_direction_word(&ip.direction).to_owned())
            })
            .collect();
        new
    };
    assert_eq!(
        placed(&mut h, left(0.4)),
        ["source"],
        "the card's direction, in the left quarter too"
    );
    assert_eq!(selected(&h), ["Source"], "it holds after the click");
    // Target chosen on the card: selected there, and placed where the click lands.
    h.get_all_by_role(egui::Role::Tab)
        .find(|n| n.accesskit_node().label().as_deref() == Some("Target"))
        .expect("the card's Target")
        .click();
    settle(&mut h);
    assert_eq!(selected(&h), ["Target"]);
    assert_eq!(placed(&mut h, left(0.6)), ["target"], "the chosen direction");
}

/// With the IP tool's card on show and the keys on the page, a paste (Ctrl+V) is the page's, never the card's: it ends
/// the tool and floats what was copied, as it does from Select (doc 12-3d §12.7 item 5).
#[test]
fn a_paste_with_the_ip_tool_chosen_by_key_is_the_pages() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "103");
    let rep = h
        .state()
        .shell()
        .canvas()
        .unwrap()
        .page()
        .tables
        .reps
        .iter()
        .find(|r| r.device.is_some())
        .unwrap()
        .id;
    dispatch(&mut h, "select.set", json!({"ids": [rep.to_string()]}));
    h.event(egui::Event::Copy);
    h.step();
    let copied = h.state().shell().clipboard().text().expect("the copy").to_owned();
    settle(&mut h);
    press(&mut h, Key::P);
    assert_eq!(h.state().shell().tool().name(), "ip");
    assert!(
        !h.ctx.text_edit_focused(),
        "chosen by key, the keys stay with the page"
    );
    h.event(egui::Event::Paste(copied));
    settle(&mut h);
    assert_eq!(h.state().shell().tool().name(), "paste");
}
