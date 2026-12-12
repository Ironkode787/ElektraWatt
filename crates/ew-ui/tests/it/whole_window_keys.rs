// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screens that take the whole window are left and worked by the keyboard (doc 16a §6.8): Escape is the
//! company-standard wizard's Close, asking as Close asks, and Parts' Back when Parts was opened from the start page;
//! Tab and Shift+Tab move a focus that shows its ring over the wizard's controls, and Enter presses the focused one,
//! also while a project lies behind the wizard (its keys stay the wizard's).

use crate::support::{Scripted, Tmp, dispatch, harness_with, on_sample, settle, shapes};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_viewmodel::shell::{Mode, Screen, ShellModel};
use ew_viewmodel::{key, strings};
use serde_json::json;

fn start_page(tmp: &Tmp) -> Harness<'static, App> {
    let mut h = harness_with(
        ShellModel::new(Mode::Gui, tmp.config_with_resources()),
        Scripted::default(),
        None,
    );
    settle(&mut h);
    h
}

fn press(h: &mut Harness<'_, App>, mods: Modifiers, key: Key) {
    h.key_press_modifiers(mods, key);
    settle(h);
}

/// The label and the place of the node that has the keyboard focus, if one has it.
fn focused(h: &Harness<'_, App>) -> Option<(String, egui::Rect)> {
    h.root()
        .children_recursive()
        .find(|n| n.is_focused())
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
}

/// The wizard's Close in the bar at the foot of its step (a banner's Close stands at the top).
fn wizard_close(h: &Harness<'_, App>) -> egui::Rect {
    let close = strings::text(key!("wizard-cancel"));
    h.get_all_by_label(close)
        .map(|n| n.rect())
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the wizard's Close")
}

/// Tabs until the control at `rect` has the focus (at most once round every control of the step).
fn tab_to(h: &mut Harness<'_, App>, rect: egui::Rect) {
    for _ in 0..80 {
        if focused(h).is_some_and(|(_, at)| at == rect) {
            return;
        }
        press(h, Modifiers::NONE, Key::Tab);
    }
    panic!("Tab never reached {rect:?}: the focus is on {:?}", focused(h));
}

/// Whether the focus ring of doc 16a §6.1 (2-px `color.focus`) stands round `rect` whole: 1 px outside the element, or
/// inside it where the element fills its clip, never cut by the clip to two lines (a step row, a tab of the bar).
fn ringed(h: &Harness<'_, App>, rect: egui::Rect) -> bool {
    let t = ew_ui::theme::current(&h.ctx);
    shapes(h).iter().any(|(s, clip)| {
        let egui::Shape::Rect(r) = s else {
            return false;
        };
        let (want, outer) = match r.stroke_kind {
            egui::StrokeKind::Outside => (rect.expand(1.0), r.rect.expand(r.stroke.width)),
            egui::StrokeKind::Inside => (rect, r.rect),
            egui::StrokeKind::Middle => return false,
        };
        r.stroke.width == t.focus_width
            && r.stroke.color == t.focus.color32()
            && (r.rect.min - want.min).length() < 0.5
            && (r.rect.max - want.max).length() < 0.5
            && clip.expand(0.5).contains_rect(outer)
    })
}

/// Escape on the wizard is its Close: without answers it closes; with answers it asks as Close does, Escape on that
/// question goes back to the wizard (Stay), and the answers are kept or dropped only by the question's own buttons.
#[test]
fn escape_is_the_wizard_s_close_and_asks_as_close_does() {
    let tmp = Tmp::new();
    let mut h = start_page(&tmp);
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().shell().wizard().is_none(), "Escape closed the wizard");
    assert_eq!(h.state().shell().screen(), Screen::Start);
    dispatch(&mut h, "tools.company_standard", json!({}));
    dispatch(
        &mut h,
        "wizard.set",
        json!({"field": "company_name", "value": "Example Panels"}),
    );
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(
        h.state().shell().wizard().is_some_and(|w| w.closing()),
        "with answers Escape asks, as Close does"
    );
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(
        h.state().shell().wizard().is_some_and(|w| !w.closing()),
        "Escape on the question stays in the wizard"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Tab moves the keyboard's focus over the wizard's controls with its ring on show, Shift+Tab moves it back, and Enter
/// presses the focused button: Close closes the wizard.
#[test]
fn tab_shows_its_focus_on_the_wizard_and_enter_presses_the_focused_button() {
    let tmp = Tmp::new();
    let mut h = start_page(&tmp);
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    let rect = wizard_close(&h);
    tab_to(&mut h, rect);
    assert!(
        h.state().shell().palette().is_none(),
        "Tab passed the command search"
    );
    assert!(ringed(&h, rect), "the focused Close shows its focus ring");
    press(&mut h, Modifiers::SHIFT, Key::Tab);
    assert!(
        focused(&h).is_some_and(|(_, at)| at != rect),
        "Shift+Tab moves the focus back"
    );
    assert!(!ringed(&h, rect), "the ring went with the focus");
    tab_to(&mut h, rect);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state().shell().wizard().is_none(), "Enter pressed Close");
    h.state_mut().shell_mut().shutdown();
}

/// Over an open project the wizard's keys are its own: Enter on its focused Close presses Close and reaches no
/// shortcut of the page behind it (the canvas's Enter), and Escape closes the wizard, not the page's tool.
#[test]
fn over_a_project_the_wizard_keeps_its_keys() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "tool.wire", json!({}));
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    let rect = wizard_close(&h);
    tab_to(&mut h, rect);
    crate::support::sent(&mut h);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state().shell().wizard().is_none(), "Enter pressed Close");
    let sent = crate::support::sent_ids(&mut h);
    assert!(
        !sent.iter().any(|a| a.starts_with("canvas.")),
        "no key of the page: {sent:?}"
    );
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().shell().wizard().is_none(), "Escape closed the wizard");
    assert_eq!(
        h.state().shell().tool().name(),
        "wire",
        "the page's tool was not escaped"
    );
    h.state_mut().shell_mut().shutdown();
}

/// Parts opened from the start page (no project) is left by Escape, as over a project: Escape reached nothing there.
#[test]
fn escape_leaves_parts_opened_from_the_start_page() {
    let tmp = Tmp::new();
    let mut h = start_page(&tmp);
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().screen(), Screen::Parts);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(h.state().shell().screen(), Screen::Start, "Escape is Parts' Back");
    h.state_mut().shell_mut().shutdown();
}

/// Tab passes the window's bar (the app menu, quick access, the tabs, the command search) on its way to the wizard:
/// each control it stops on shows its focus ring, enabled or not, where the first dozen presses showed nothing.
#[test]
fn every_stop_of_tab_on_the_way_to_the_wizard_shows_its_ring() {
    let tmp = Tmp::new();
    let mut h = start_page(&tmp);
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    // The bar's foot: the first stop below it is the wizard's.
    let bar = h
        .get_by_label(strings::text(key!("commandbar-search")))
        .rect()
        .bottom();
    for _ in 0..40 {
        press(&mut h, Modifiers::NONE, Key::Tab);
        let (label, rect) = focused(&h).expect("Tab gave the focus to a control");
        assert!(ringed(&h, rect), "{label} has the focus and shows no ring");
        if rect.top() > bar {
            h.state_mut().shell_mut().shutdown();
            return;
        }
    }
    panic!("Tab never reached the wizard's first step");
}

/// Clicks the text field named `name` and types `text` into it, a frame per key.
fn type_into(h: &mut Harness<'_, App>, name: &str, text: &str) {
    h.get_by_label(name).click();
    settle(h);
    for c in text.chars() {
        h.event(egui::Event::Text(c.to_string()));
        h.run_ok();
    }
    settle(h);
}

/// The value of the text field named `name`.
fn value_of(h: &Harness<'_, App>, name: &str) -> Option<String> {
    h.get_by_label(name).accesskit_node().value()
}

/// Escape in a text field of a whole-window screen leaves the field and nothing more (egui drops the field's focus on
/// it before the frame, so the window's routing took it): typed "Ab" in the wizard's Company name, Escape keeps the
/// wizard open with "Ab"; the next Escape is its Close, which asks because something was typed.
#[test]
fn escape_in_a_wizard_field_leaves_the_field_and_keeps_what_was_typed() {
    let tmp = Tmp::new();
    let mut h = start_page(&tmp);
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    let field = strings::text(key!("wizard-field-company-name"));
    type_into(&mut h, field, "Ab");
    press(&mut h, Modifiers::NONE, Key::Escape);
    let wizard = h.state().shell().wizard().expect("the wizard stays open");
    assert!(!wizard.closing(), "Escape left the field, not the wizard");
    assert_eq!(value_of(&h, field).as_deref(), Some("Ab"));
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(
        h.state().shell().wizard().is_some_and(|w| w.closing()),
        "the next Escape is Close, which asks"
    );
    h.state_mut().shell_mut().shutdown();
}

/// So in Parts' search: typed "re" and Escape, Parts stays with "re"; the next Escape is its Back.
#[test]
fn escape_in_parts_search_leaves_the_field_and_keeps_what_was_typed() {
    let tmp = Tmp::new();
    let mut h = start_page(&tmp);
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    let field = strings::text(key!("parts-search-name"));
    type_into(&mut h, field, "re");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(
        h.state().shell().screen(),
        Screen::Parts,
        "Escape left the field, not Parts"
    );
    assert_eq!(value_of(&h, field).as_deref(), Some("re"));
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(
        h.state().shell().screen(),
        Screen::Start,
        "the next Escape is Back"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The page's keys that a covering screen must not pass on: a letter (Rotate), Delete, Tab (the next proposal) and
/// Shift+Tab (the layout step back).
const PAGE_KEYS: [(Modifiers, Key); 4] = [
    (Modifiers::NONE, Key::R),
    (Modifiers::NONE, Key::Delete),
    (Modifiers::NONE, Key::Tab),
    (Modifiers::SHIFT, Key::Tab),
];

/// A screen that covers the window keeps the keys from the page behind it: with a symbol selected on page 104, on
/// Parts and on the wizard R, Delete, Tab and Shift+Tab rotate, delete and step nothing (the project stays clean, the
/// symbol selected, no message comes); the screens' own keys still work (Tab moves the wizard's focus, Escape is
/// Parts' Back).
#[test]
fn a_covering_screen_keeps_the_page_s_keys_from_the_page() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "104");
    let rep = (h
        .state()
        .shell()
        .canvas()
        .expect("page 104")
        .page()
        .tables
        .reps
        .iter())
    .find(|r| r.device.is_some())
    .map(|r| r.id.to_string())
    .expect("a symbol");
    dispatch(&mut h, "select.set", json!({ "ids": [rep] }));
    settle(&mut h);
    let before = h.state().shell().notifications().len();
    let untouched = |h: &Harness<'_, App>, on: &str| {
        let shell = h.state().shell();
        assert!(!shell.is_dirty(), "{on}: the project is not changed");
        assert_eq!(shell.notifications().len(), before, "{on}: no message");
        let selected: Vec<String> = shell.selection().items.iter().map(|e| e.0.to_string()).collect();
        assert_eq!(
            selected,
            std::slice::from_ref(&rep),
            "{on}: the symbol stays selected"
        );
    };
    dispatch(&mut h, "parts.stock", json!({}));
    settle(&mut h);
    assert_eq!(h.state().shell().screen(), Screen::Parts);
    for (mods, key) in PAGE_KEYS {
        press(&mut h, mods, key);
    }
    untouched(&h, "Parts");
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(
        h.state().shell().screen(),
        Screen::Project,
        "Escape is Parts' Back"
    );
    dispatch(&mut h, "tools.company_standard", json!({}));
    settle(&mut h);
    for (mods, key) in PAGE_KEYS {
        press(&mut h, mods, key);
    }
    untouched(&h, "the wizard");
    assert!(focused(&h).is_some(), "Tab moved the wizard's focus");
    h.state_mut().shell_mut().shutdown();
}

/// On Parts every control Tab stops on shows its focus ring on its way to the Workshop stock's first row, the row
/// included: the chips of the list's head and the rows showed none (a text field shows its own focus).
#[test]
fn every_stop_of_tab_on_parts_shows_its_ring() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "104");
    dispatch(&mut h, "parts.stock", json!({}));
    settle(&mut h);
    let first = (h.state().shell().parts_place().expect("Parts").found.first())
        .map(|f| f.offer.part_number.clone())
        .expect("a part in the sample's stock");
    for _ in 0..80 {
        press(&mut h, Modifiers::NONE, Key::Tab);
        let Some(node) = h.root().children_recursive().find(|n| n.is_focused()) else {
            continue;
        };
        let (role, label, rect) = (
            node.accesskit_node().role(),
            node.accesskit_node().label().unwrap_or_default(),
            node.rect(),
        );
        if matches!(
            role,
            egui::accesskit::Role::TextInput
                | egui::accesskit::Role::MultilineTextInput
                | egui::accesskit::Role::SearchInput
        ) {
            continue;
        }
        assert!(
            ringed(&h, rect),
            "{label} ({role:?}) has the focus and shows no ring"
        );
        if label.contains(&first) {
            h.state_mut().shell_mut().shutdown();
            return;
        }
    }
    panic!("Tab never reached the stock's first row {first}");
}

/// Whether a focus ring (2-px `color.focus`) stands round `rect` or a little way off it: a field draws its own, a
/// control with a frame of its own draws it on that frame.
fn ringed_near(h: &Harness<'_, App>, rect: egui::Rect) -> bool {
    let t = ew_ui::theme::current(&h.ctx);
    shapes(h).iter().any(|(s, _)| {
        let egui::Shape::Rect(r) = s else {
            return false;
        };
        r.stroke.width == t.focus_width
            && r.stroke.color == t.focus.color32()
            && r.rect.expand(r.stroke.width).contains_rect(rect.shrink(1.0))
            && r.rect.area() < 2.0 * rect.area() + 400.0
    })
}

/// A stop of Tab: the role and the label of the node that took the keyboard, its place, and whether the focus ring of
/// doc 16a §6.1 stands round it.
struct Stop {
    role: egui::accesskit::Role,
    label: String,
    rect: egui::Rect,
    ring: bool,
}

/// Every stop Tab makes on `h`'s surface, once round (until it comes back to the first stop, at most `limit` presses).
fn tab_round(h: &mut Harness<'_, App>, limit: usize) -> Vec<Stop> {
    let mut stops: Vec<Stop> = Vec::new();
    for _ in 0..limit {
        press(h, Modifiers::NONE, Key::Tab);
        let Some((role, label, rect)) = h.root().children_recursive().find(|n| n.is_focused()).map(|n| {
            (
                n.accesskit_node().role(),
                n.accesskit_node().label().unwrap_or_default(),
                n.rect(),
            )
        }) else {
            continue;
        };
        if stops.first().is_some_and(|s| s.label == label && s.rect == rect) {
            break;
        }
        let ring = ringed(h, rect) || ringed_near(h, rect);
        stops.push(Stop {
            role,
            label,
            rect,
            ring,
        });
    }
    stops
}

/// Every link and every choice list that takes the keyboard on the start page, the project screen, Parts, a dialog and
/// About shows the focus ring a button shows (doc 16a §6.1). A stop without one is named by its surface, its label and
/// its place. The other stops (a button of its own frame, a field, a radio button, a row of a list or a tree with its
/// cursor, a splitter) are not asserted here.
#[test]
fn every_link_and_choice_list_that_takes_tab_shows_its_ring() {
    use egui::accesskit::Role;
    let tmp = Tmp::new();
    let mut unringed: Vec<String> = Vec::new();
    let mut stopped = 0;
    let mut visit = |h: &mut Harness<'_, App>, surface: &str| {
        let stops = tab_round(h, 120);
        assert!(
            stops.len() > 3,
            "{surface}: Tab stops somewhere ({} stops)",
            stops.len()
        );
        for s in stops
            .into_iter()
            .filter(|s| matches!(s.role, Role::Link | Role::ComboBox))
        {
            stopped += 1;
            if !s.ring {
                unringed.push(format!("{surface}: {:?} `{}` at {:?}", s.role, s.label, s.rect));
            }
        }
    };
    let mut h = start_page(&tmp);
    visit(&mut h, "the start page");
    dispatch(&mut h, "help.about", json!({}));
    settle(&mut h);
    visit(&mut h, "About");
    dispatch(&mut h, "ui.dismiss", json!({}));
    settle(&mut h);
    dispatch(&mut h, "file.new", json!({}));
    settle(&mut h);
    visit(&mut h, "the New project dialog");
    h.state_mut().shell_mut().shutdown();
    let mut h = on_sample(&tmp, "101");
    visit(&mut h, "the project screen");
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    visit(&mut h, "Parts");
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    settle(&mut h);
    visit(&mut h, "Parts' sheet");
    h.state_mut().shell_mut().shutdown();
    assert!(stopped > 5, "Tab stopped at {stopped} links and choice lists");
    assert!(
        unringed.is_empty(),
        "links and choice lists that take Tab without a ring:\n{}",
        unringed.join("\n")
    );
}

/// Tab on the canvas steps what the canvas has to step and leaves the rest to the window (doc 16 §10.2: nothing traps
/// the focus): with Select idle and nothing selected it moves the keyboard focus on and no tool hears it; on a cabinet
/// page, whose things Tab steps through, it is still `layout.next`.
#[test]
fn tab_on_the_canvas_leaves_it_where_it_has_nothing_to_step() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "102");
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    let canvas = focused(&h).map(|(_, rect)| rect);
    crate::support::sent(&mut h);
    press(&mut h, Modifiers::NONE, Key::Tab);
    let sent = crate::support::sent_ids(&mut h);
    assert!(
        !sent
            .iter()
            .any(|a| a == "tool.next_proposal" || a == "route.handle"),
        "no tool took Tab: {sent:?}"
    );
    assert!(
        focused(&h).map(|(_, rect)| rect) != canvas,
        "Tab moved the focus off the canvas"
    );
    h.state_mut().shell_mut().shutdown();
    // A cabinet page has things to step to: Tab is the canvas's.
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    crate::support::sent(&mut h);
    press(&mut h, Modifiers::NONE, Key::Tab);
    let sent = crate::support::sent_ids(&mut h);
    assert!(
        sent.iter().any(|a| a == "layout.next"),
        "Tab stepped the page's things: {sent:?}"
    );
    h.state_mut().shell_mut().shutdown();
}

/// F6 takes the rail and the status bar into its cycle (doc 16 §10.2): after the navigator come the rail and then the
/// status bar, each giving the keyboard focus to a control that shows its ring, and Shift+F6 goes back.
#[test]
fn f6_reaches_the_rail_and_the_status_bar() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "ui.focus", json!({"area": "navigator"}));
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::F6);
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(ew_viewmodel::shell::Focus::Rail));
    let (rail, rect) = focused(&h).expect("the rail's entry has the keyboard focus");
    assert!(
        rect.right() < 140.0,
        "{rail} stands in the rail at the left: {rect:?}"
    );
    assert!(ringed(&h, rect), "{rail} shows its ring");
    press(&mut h, Modifiers::NONE, Key::F6);
    settle(&mut h);
    assert_eq!(
        h.state().shell().focus(),
        Some(ew_viewmodel::shell::Focus::StatusBar)
    );
    let (field, rect) = focused(&h).expect("a field of the status bar has the keyboard focus");
    assert!(
        rect.top() > h.ctx.content_rect().bottom() - 40.0,
        "{field} stands in the status bar: {rect:?}"
    );
    assert!(ringed(&h, rect), "{field} shows its ring");
    press(&mut h, Modifiers::SHIFT, Key::F6);
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(ew_viewmodel::shell::Focus::Rail));
    h.state_mut().shell_mut().shutdown();
}
