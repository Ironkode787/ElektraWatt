// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screens that take the whole window are left and worked by the keyboard (doc 16a §6.8): Escape is the
//! company-standard wizard's Close, asking as Close asks, and Parts' Back when Parts was opened from the start page;
//! Tab and Shift+Tab move a focus that shows its ring over the wizard's controls, and Enter presses the focused one,
//! also while a project lies behind the wizard (its keys stay the wizard's).

use crate::support::{self, Scripted, Tmp, dispatch, harness_with, on_sample, settle, shapes};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_viewmodel::layout::PaneKind;
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::{Focus, Mode, Screen, ShellModel};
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

/// The invariant of the one focus (doc 16 §10.2, architecture §9.6), asked after every key: the shell has a focus, it is
/// a pane on show, egui's keyboard focus lies in that pane, and, once a key has moved the focus (`rings`), the 2 px ring
/// stands round what holds it: the control, or the pane's own node. Returns the shell's focus.
#[track_caller]
fn one_focus(h: &Harness<'_, App>, after: &str, rings: bool) -> Focus {
    let focus = h
        .state()
        .shell()
        .focus()
        .unwrap_or_else(|| panic!("{after}: the shell has a focus"));
    let panes = ew_ui::focus::panes_seen(&h.ctx);
    let of_focus: Vec<egui::Rect> = panes
        .iter()
        .filter(|(f, _)| *f == focus)
        .map(|(_, rect)| *rect)
        .collect();
    assert!(
        !of_focus.is_empty(),
        "{after}: {focus:?} is no pane on show: {panes:?}"
    );
    let (label, rect) =
        focused(h).unwrap_or_else(|| panic!("{after}: egui holds no focus while the shell's is {focus:?}"));
    assert!(
        of_focus.iter().any(|pane| pane.intersects(rect)),
        "{after}: the shell's focus is {focus:?} at {of_focus:?}, egui's is `{label}` at {rect:?}"
    );
    // A text field shows the keyboard in its own border and its caret (doc 16a §6.1), not in the 2 px ring.
    if rings && !h.ctx.text_edit_focused() {
        assert!(
            ringed(h, rect) || ringed_near(h, rect),
            "{after}: no ring round `{label}` at {rect:?}, where {focus:?} holds the keyboard"
        );
    }
    focus
}

/// The action ids sent to the shell since the last call.
fn sent_now(h: &mut Harness<'_, App>) -> Vec<String> {
    crate::support::sent_ids(h)
}

/// Tab on the canvas steps what the canvas has to step, and past the last (here: with nothing) the shell moves its
/// focus to the next pane, as F6 does: egui's follows, the ring shows it, and a letter or Delete that the canvas takes
/// does not reach the page any more (doc 16 §10.2: nothing traps the focus).
#[test]
fn tab_on_the_canvas_leaves_it_with_the_shell_s_focus_and_the_page_hears_nothing_after() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "select.set", json!({"refs": ["tag:-101Q1"]}));
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    assert_eq!(one_focus(&h, "the canvas at the start", false), Focus::Canvas(0));
    let selected = h.state().shell().selection().items.len();
    assert!(selected > 0, "a device is selected");
    sent_now(&mut h);
    press(&mut h, Modifiers::NONE, Key::Tab);
    let sent = sent_now(&mut h);
    assert!(
        sent.iter().any(|a| a == "ui.focus_next") && !sent.iter().any(|a| a == "tool.next_proposal"),
        "Tab handed the keyboard on, no tool took it: {sent:?}"
    );
    assert_eq!(one_focus(&h, "Tab out of the canvas", true), Focus::Properties);
    // The keys of the page are not heard now: R turns, Delete deletes only where the canvas holds the keyboard.
    for (name, key) in [("R", Key::R), ("Delete", Key::Delete)] {
        press(&mut h, Modifiers::NONE, key);
        let sent = sent_now(&mut h);
        assert!(
            !sent.iter().any(|a| matches!(
                a.as_str(),
                "tool.rotate_cw" | "layout.rotate" | "edit.delete_selection" | "edit.delete"
            )),
            "{name} reached the page after Tab left it: {sent:?}"
        );
    }
    assert_eq!(
        h.state().shell().selection().items.len(),
        selected,
        "the page's selection is as it was"
    );
    assert_eq!(one_focus(&h, "after R and Delete", true), Focus::Properties);
    h.state_mut().shell_mut().shutdown();
}

/// A cabinet page's things are stepped by Tab from the first to the last, and Tab after the last, as Shift+Tab before
/// the first, leaves the canvas: nothing wraps (doc 16 §10.2), and every stop is one focus.
#[test]
fn a_cabinet_page_s_things_are_stepped_from_the_first_to_the_last_and_the_walk_ends() {
    use ew_viewmodel::ew_api::output::ThingKind;
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "902");
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    let things = h
        .state()
        .shell()
        .panel_tables()
        .expect("a cabinet page")
        .things
        .iter()
        .filter(|t| matches!(t.kind, ThingKind::Device | ThingKind::Gland | ThingKind::Hole))
        .count();
    assert!(things > 1, "the page holds things to walk ({things})");
    sent_now(&mut h);
    for n in 1..=things {
        press(&mut h, Modifiers::NONE, Key::Tab);
        let sent = sent_now(&mut h);
        assert!(
            sent.iter().any(|a| a == "layout.next") && !sent.iter().any(|a| a == "ui.focus_next"),
            "Tab {n} of {things} steps a thing: {sent:?}"
        );
        assert_eq!(one_focus(&h, &format!("Tab {n}"), true), Focus::Canvas(0));
    }
    press(&mut h, Modifiers::NONE, Key::Tab);
    let sent = sent_now(&mut h);
    assert!(
        sent.iter().any(|a| a == "ui.focus_next") && !sent.iter().any(|a| a == "layout.next"),
        "Tab after the last thing leaves, it does not wrap: {sent:?}"
    );
    assert_eq!(one_focus(&h, "Tab after the last", true), Focus::Properties);
    // Back on the canvas at the last thing, Shift+Tab walks to the first and the next one leaves backwards.
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    for n in 1..things {
        press(&mut h, Modifiers::SHIFT, Key::Tab);
        let sent = sent_now(&mut h);
        assert!(
            sent.iter().any(|a| a == "layout.previous" || a == "layout.next"),
            "Shift+Tab {n} steps back: {sent:?}"
        );
        assert_eq!(one_focus(&h, &format!("Shift+Tab {n}"), true), Focus::Canvas(0));
    }
    press(&mut h, Modifiers::SHIFT, Key::Tab);
    let sent = sent_now(&mut h);
    assert!(
        sent.iter().any(|a| a == "ui.focus_previous"),
        "Shift+Tab before the first thing leaves: {sent:?}"
    );
    assert_eq!(
        one_focus(&h, "Shift+Tab before the first", true),
        Focus::StatusBar
    );
    h.state_mut().shell_mut().shutdown();
}

/// F6 and Shift+F6 go round every stop of the window, each showing where the keyboard is: the bar, the navigator, the
/// rail, the status bar, the canvas and Properties (16-interaction: one focused pane, shown by a 2 px ring).
#[test]
fn every_stop_of_f6_shows_where_the_keyboard_is() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    let mut stops = Vec::new();
    for n in 1..=9 {
        press(&mut h, Modifiers::NONE, Key::F6);
        stops.push(one_focus(&h, &format!("F6 {n}"), true));
    }
    for want in [
        Focus::CommandBar,
        Focus::Navigator(ew_viewmodel::navigators::NavKind::Pages),
        Focus::Rail,
        Focus::StatusBar,
        Focus::Canvas(0),
        Focus::Properties,
    ] {
        assert!(stops.contains(&want), "F6 reaches {want:?}: {stops:?}");
    }
    for n in 1..=9 {
        press(&mut h, Modifiers::SHIFT, Key::F6);
        one_focus(&h, &format!("Shift+F6 {n}"), true);
    }
    h.state_mut().shell_mut().shutdown();
}

/// Tab over the controls of a pane and past its last control moves egui's focus into another pane, never back into the
/// pane's own (doc 16 §4: nothing wraps); the shell's focus follows in the same frame, so the two are never apart: walked
/// from the navigator, Properties, History, Find, the rail and the status bar, with every stop one focus and its ring.
#[test]
fn tab_over_the_panes_keeps_the_shell_s_focus_where_egui_s_is() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    // The pane to start in, after what shows it.
    let from = [
        (None, json!({"area": "navigator"})),
        (None, json!({"area": "properties"})),
        (
            Some(("history.show", json!({"on": true}))),
            json!({"area": "history"}),
        ),
        (Some(("find.open", json!({}))), json!({"area": "find"})),
        (None, json!({"area": "rail"})),
        (None, json!({"area": "statusbar"})),
    ];
    for (show, start) in from {
        if let Some((action, params)) = show {
            dispatch(&mut h, action, params);
            settle(&mut h);
        }
        dispatch(&mut h, "ui.focus", start.clone());
        settle(&mut h);
        press(&mut h, Modifiers::NONE, Key::F6);
        press(&mut h, Modifiers::SHIFT, Key::F6);
        dispatch(&mut h, "ui.focus", start.clone());
        settle(&mut h);
        let mut seen = Vec::new();
        for n in 1..=150 {
            press(&mut h, Modifiers::NONE, Key::Tab);
            let focus = one_focus(&h, &format!("Tab {n} from {start}"), true);
            if !seen.contains(&focus) {
                seen.push(focus);
            }
            if seen.len() >= 2 {
                break;
            }
        }
        assert!(
            seen.len() >= 2,
            "Tab from {start} goes on to another pane: {seen:?}"
        );
    }
    h.state_mut().shell_mut().shutdown();
}

/// A dialog that closes and a screen that covers the window and goes leave the keyboard in one place: the shell's focus
/// is the pane it was, egui's is in it, and the ring is back.
#[test]
fn a_dialog_closing_and_a_covering_screen_going_leave_one_focus() {
    let tmp = Tmp::new();
    let mut h = on_sample(&tmp, "101");
    dispatch(&mut h, "ui.focus", json!({"area": "canvas"}));
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::F6);
    press(&mut h, Modifiers::SHIFT, Key::F6);
    let before = one_focus(&h, "before the dialog", true);
    dispatch(&mut h, "help.about", json!({}));
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().shell().dialog().is_none(), "Escape closed About");
    assert_eq!(one_focus(&h, "About closed", true), before);
    dispatch(&mut h, "parts.open", json!({}));
    settle(&mut h);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert_eq!(h.state().shell().screen(), Screen::Project, "Escape left Parts");
    assert_eq!(one_focus(&h, "Parts left", true), before);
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
    assert_eq!(h.state().shell().focus(), Some(Focus::Rail));
    let (rail, rect) = focused(&h).expect("the rail's entry has the keyboard focus");
    assert!(
        rect.right() < 140.0,
        "{rail} stands in the rail at the left: {rect:?}"
    );
    assert!(ringed(&h, rect), "{rail} shows its ring");
    press(&mut h, Modifiers::NONE, Key::F6);
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(Focus::StatusBar));
    let (field, rect) = focused(&h).expect("a field of the status bar has the keyboard focus");
    assert!(
        rect.top() > h.ctx.content_rect().bottom() - 40.0,
        "{field} stands in the status bar: {rect:?}"
    );
    assert!(ringed(&h, rect), "{field} shows its ring");
    press(&mut h, Modifiers::SHIFT, Key::F6);
    settle(&mut h);
    assert_eq!(h.state().shell().focus(), Some(Focus::Rail));
    h.state_mut().shell_mut().shutdown();
}

/// The harness of `screen`, one arm for each of the shell's own screens ([`Screen::ALL`]: the `match` is exhaustive).
fn on_screen(tmp: &Tmp, screen: Screen) -> Harness<'static, App> {
    match screen {
        Screen::Start => start_page(tmp),
        Screen::FirstRun => {
            let mut shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
            shell.start_first_run_if_needed();
            let mut h = harness_with(shell, Scripted::default(), None);
            settle(&mut h);
            h
        }
        Screen::Wizard => {
            let mut h = start_page(tmp);
            dispatch(&mut h, "tools.company_standard", json!({}));
            settle(&mut h);
            h
        }
        Screen::Project => on_sample(tmp, "101"),
        Screen::Parts => {
            let mut h = on_sample(tmp, "101");
            dispatch(&mut h, "parts.open", json!({}));
            settle(&mut h);
            h
        }
    }
}

/// F6 walks the screen on show (doc 16 §10.2): its stops are panes the frame drew and every pane it drew with a focus is
/// a stop; one round of F6, and one back with Shift+F6, visits each stop once and shows its ring; the layout is the one it
/// was (the same docks and tabs on show); and a typed key after each F6 reaches that pane or nothing.
#[track_caller]
fn f6_walks_the_screen(h: &mut Harness<'_, App>, label: &str) {
    let stops = h.state().shell().stops();
    let drawn = ew_ui::focus::panes_seen(&h.ctx);
    for stop in &stops {
        assert!(
            drawn.iter().any(|(f, _)| f == stop),
            "{label}: {stop:?} is a stop of F6 and no pane on show: stops {stops:?}, drawn {drawn:?}"
        );
    }
    for (pane, _) in &drawn {
        assert!(
            stops.contains(pane),
            "{label}: {pane:?} is on show and F6 skips it: stops {stops:?}, drawn {drawn:?}, layout {}",
            h.state().shell().layout().describe()
        );
    }
    let layout = h.state().shell().layout().clone();
    dispatch(h, "ui.focus", json!({"area": "commandbar"}));
    settle(h);
    // The keys of the page, which only the pane that is the page may hear.
    let page = [
        "tool.rotate_cw",
        "layout.rotate",
        "edit.delete_selection",
        "edit.delete",
        "symbol.tool",
    ];
    for (name, shift) in [("F6", Modifiers::NONE), ("Shift+F6", Modifiers::SHIFT)] {
        let mut visited: Vec<Focus> = Vec::new();
        for n in 1..=stops.len() {
            press(h, shift, Key::F6);
            let focus = one_focus(h, &format!("{label}: {name} {n}"), true);
            assert!(
                stops.contains(&focus),
                "{label}: {name} {n} reached {focus:?}, no stop of {stops:?}"
            );
            assert!(
                !visited.contains(&focus),
                "{label}: {name} reached {focus:?} twice: {visited:?}"
            );
            visited.push(focus);
            sent_now(h);
            press(h, Modifiers::NONE, Key::R);
            let sent = sent_now(h);
            let page_pane = matches!(
                focus,
                Focus::Canvas(_) | Focus::Stop(ew_viewmodel::shell::Stop::EditorDrawing)
            );
            assert!(
                page_pane || !sent.iter().any(|a| page.contains(&a.as_str())),
                "{label}: R after {name} {n}, the keyboard on {focus:?}, reached the page: {sent:?}"
            );
        }
        assert_eq!(
            visited.len(),
            stops.len(),
            "{label}: a round of {name} visits every stop"
        );
    }
    assert_eq!(
        *h.state().shell().layout(),
        layout,
        "{label}: F6 changed the layout"
    );
}

/// A screen the shell can show: the list is the shell's ([`Screen::ALL`]), and F6 walks each one, on show.
#[test]
fn f6_walks_every_screen_the_shell_can_show() {
    let tmp = Tmp::new();
    for screen in Screen::ALL {
        let mut h = on_screen(&tmp, screen);
        assert_eq!(h.state().shell().screen(), screen, "the harness shows {screen:?}");
        f6_walks_the_screen(&mut h, &format!("{screen:?}"));
        h.state_mut().shell_mut().shutdown();
    }
}

/// The same walk where a screen shows more or less than its first sight: the symbol editor over Parts, the project with
/// its left column collapsed to the rail, and with every pane of the bottom dock.
#[test]
fn f6_walks_the_symbol_editor_and_the_project_as_the_layout_shows_it() {
    let tmp = Tmp::new();
    let mut h = on_screen(&tmp, Screen::Parts);
    dispatch(&mut h, "parts.new_symbol", json!({}));
    settle(&mut h);
    assert!(h.state().shell().symbol_editor().is_some());
    f6_walks_the_screen(&mut h, "the symbol editor");
    h.state_mut().shell_mut().shutdown();
    // The left column collapsed to its rail.
    let mut h = on_screen(&tmp, Screen::Project);
    dispatch(&mut h, "rail.show", json!({"pane": "project"}));
    settle(&mut h);
    assert!(h.state().shell().rail_collapsed());
    f6_walks_the_screen(&mut h, "the project with the left column collapsed");
    h.state_mut().shell_mut().shutdown();
}

/// The project with each pane of the layout opened as the census opens it (Properties, Find, Jobs, Preview with a card,
/// History, Glossary: every [`PaneKind`] but the navigators) and with each navigator: the bottom dock shows one tab of
/// its group, the left column one of its, and F6 goes to those on show. Shard `k` of `of` (`support::shard`: each walk
/// is a window of its own; walked in one test, they passed a test's time limit in a whole run).
fn f6_walks_the_project_with_each_pane_and_navigator_opened(k: usize, of: usize) {
    let panes = PaneKind::ALL
        .into_iter()
        .chain(NavKind::ALL.into_iter().map(PaneKind::Navigator));
    for pane in support::shard(panes, k, of) {
        let tmp = Tmp::new();
        let mut h = on_screen(&tmp, Screen::Project);
        crate::census::open_pane(&mut h, pane);
        settle(&mut h);
        f6_walks_the_screen(&mut h, &format!("the project with {pane:?} opened"));
        h.state_mut().shell_mut().shutdown();
    }
}

support::shard_tests!(
    f6_walks_the_project_with_each_pane_and_navigator_opened, 7:
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_1_of_7 = 0,
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_2_of_7 = 1,
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_3_of_7 = 2,
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_4_of_7 = 3,
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_5_of_7 = 4,
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_6_of_7 = 5,
    f6_walks_the_project_with_each_pane_and_navigator_opened_shard_7_of_7 = 6,
);

/// Tab over the controls of every screen of the shell ([`Screen::ALL`]) but the project (walked above), and of the symbol
/// editor: after each Tab the shell's focus is the pane that egui's focus lies in (Parts' list and sheet, the start page's
/// list, the editor's panels, the bars), and the ring stands round what holds it; the walk comes to every stop of F6 on
/// the screen, no pane keeping Tab inside it. The shell's focus follows the landing, never the other way. Shard `k` of
/// `of`, one walk each.
fn tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is(k: usize, of: usize) {
    let mut walks: Vec<(String, Screen, bool)> = Screen::ALL
        .into_iter()
        .filter(|s| *s != Screen::Project)
        .map(|s| (format!("{s:?}"), s, false))
        .collect();
    walks.push(("the symbol editor".to_owned(), Screen::Parts, true));
    for (label, screen, editor) in support::shard(walks, k, of) {
        let tmp = Tmp::new();
        let mut h = on_screen(&tmp, screen);
        if editor {
            dispatch(&mut h, "parts.new_symbol", json!({}));
            settle(&mut h);
        }
        let stops = h.state().shell().stops();
        let mut seen: Vec<Focus> = Vec::new();
        // Every row of a list is a control of its own (Parts' list holds every part).
        for n in 1..=2000 {
            press(&mut h, Modifiers::NONE, Key::Tab);
            let focus = one_focus(&h, &format!("{label}: Tab {n}"), true);
            if !seen.contains(&focus) {
                seen.push(focus);
            }
            if stops.iter().all(|s| seen.contains(s)) {
                break;
            }
        }
        let missed: Vec<_> = stops.iter().filter(|s| !seen.contains(s)).collect();
        assert!(
            missed.is_empty(),
            "{label}: Tab never comes to {missed:?}; it came to {seen:?}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

support::shard_tests!(
    tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is, 5:
    tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is_shard_1_of_5 = 0,
    tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is_shard_2_of_5 = 1,
    tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is_shard_3_of_5 = 2,
    tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is_shard_4_of_5 = 3,
    tab_over_every_screen_keeps_the_shell_s_focus_where_egui_s_is_shard_5_of_5 = 4,
);
