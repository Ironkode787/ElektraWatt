// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command surface in the window without rendering: the tabs and the Draw row's buttons,
//! each dispatching its action; the keyboard (Alt, F10, Ctrl+F1, F6, Left and Right); the geometry at
//! 1920 by 1080 in both densities, where no group folds in English, Dutch or the pseudo-locale; a smaller window
//! that stays usable; one HUD with the selection's prompt, no tool strip; the app button; a repaint when the window
//! gets the focus back; and every icon key of the registry resolves.

use crate::support;

use egui::{Key, Modifiers, Rect, Vec2, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use ew_ui::app::App;
use ew_ui::icons::IconId;
use ew_viewmodel::actions::ACTIONS;
use ew_viewmodel::command_bar::{ButtonKind, CommandSize, Tab, command_bar, command_bar_of};
use ew_viewmodel::shell::{Focus, Mode, Outcome, ShellModel};
use serde_json::json;
use support::{Scripted, Tmp, harness_with, settle, wait_for_page};

/// The main window on a copy of the sample at 1920 by 1080 in `density`, folio 101 on show.
fn window(tmp: &Tmp, density: &str) -> Harness<'static, App> {
    let dir = tmp.sample("s.ew");
    let mut shell = ShellModel::new(Mode::Gui, tmp.config());
    assert_eq!(
        shell.dispatch("settings.set", &json!({"key": "density", "value": density})),
        Outcome::Done
    );
    let mut h = harness_with(shell, Scripted::default(), Some(dir));
    h.set_size(Vec2::new(1920.0, 1080.0));
    settle(&mut h);
    wait_for_page(&mut h);
    assert_eq!(
        h.state_mut()
            .shell_mut()
            .dispatch("page.goto", &json!({"folio": "101"})),
        Outcome::Done
    );
    settle(&mut h);
    wait_for_page(&mut h);
    settle(&mut h);
    h
}

/// The rectangle of the only node with `role` and `label`.
fn rect_of(h: &Harness<'_, App>, role: egui::Role, label: &str) -> Rect {
    h.get_by_role_and_label(role, label).rect()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

/// CB2: the tab list holds the tabs Project to View in order, Draw selected; every shown button of the Draw row
/// is named by its short label and carries its shortcut; a click on each enabled plain or split button dispatches its
/// action.
#[test]
fn the_tabs_and_the_draw_row_dispatch_their_actions() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    let list = h.get_by_role_and_label(egui::Role::TabList, "Command tabs");
    let tabs: Vec<(String, bool)> = list
        .get_all_by_role(egui::Role::Tab)
        .map(|n| {
            let n = n.accesskit_node();
            (n.label().unwrap_or_default(), n.is_selected().unwrap_or(false))
        })
        .collect();
    let names: Vec<&str> = tabs.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "Project", "Page", "Draw", "PLC", "Fluid", "Check", "Output", "View"
        ]
    );
    assert_eq!(
        tabs.iter()
            .filter(|(_, on)| *on)
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        ["Draw"],
        "Draw is the tab on show"
    );
    let model = command_bar_of(h.state().shell(), Tab::Draw);
    let _ = support::sent(&mut h);
    let mut clicked = 0;
    for group in &model.groups {
        for b in &group.buttons {
            let Some(node) = h.query_all_by_label(&b.bar_label).find(|n| {
                n.accesskit_node().role() == egui::Role::Button
                    && support::bar_button(&h, &b.bar_label).accesskit_node().id() == n.accesskit_node().id()
            }) else {
                // A group folded into More at this width.
                continue;
            };
            if !b.shortcut.is_empty() {
                assert!(
                    node.accesskit_node().data().keyboard_shortcut().is_some(),
                    "{} carries its shortcut",
                    b.id
                );
            }
            if !b.enabled || matches!(b.kind, ButtonKind::Menu(_)) {
                continue;
            }
            node.click();
            // New symbol opens Parts on a drawing in place of the page and its docks; Back without it returns to them.
            if b.id == "parts.new_symbol" {
                h.run_ok();
                assert_eq!(support::sent_ids(&mut h).last().map(String::as_str), Some(b.id));
                let _ = h.state_mut().shell_mut().dispatch("parts.back", &json!({}));
                settle(&mut h);
                clicked += 1;
                continue;
            }
            settle(&mut h);
            // A card the action opens (Arrange and route's preview) takes room from the canvas, which is resized after it.
            let dispatched = support::sent_ids(&mut h);
            assert_eq!(
                dispatched
                    .iter()
                    .rev()
                    .find(|a| *a != "view.canvas_resize")
                    .map(String::as_str),
                Some(b.id),
                "the button {:?} dispatches its action",
                b.bar_label
            );
            clicked += 1;
            // Back to rest: a dialog or a running tool would change the row's state for the next button.
            h.key_press(Key::Escape);
            settle(&mut h);
            let _ = h.state_mut().shell_mut().dispatch("tool.select", &json!({}));
            settle(&mut h);
        }
    }
    assert!(clicked >= 8, "most of the Draw row was clicked: {clicked}");
    h.state_mut().shell_mut().shutdown();
}

/// CB3: Alt pressed and released alone opens the app menu, Escape closes it, F10 opens it; Ctrl+F1 collapses the bar
/// to its tab row and restores it; F6 reaches the command bar, and there Right and Left step through the tabs.
#[test]
fn the_command_surface_from_the_keyboard() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    assert!(
        support::off_chrome(&h, "File").is_none(),
        "the app menu is closed"
    );
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(Modifiers::ALT));
    h.run_ok();
    h.input_mut()
        .events
        .push(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_ok();
    settle(&mut h);
    assert!(
        support::off_chrome(&h, "File").is_some(),
        "Alt alone opens the app menu"
    );
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(support::off_chrome(&h, "File").is_none(), "Escape closes it");
    h.key_press(Key::F10);
    settle(&mut h);
    assert!(support::off_chrome(&h, "File").is_some(), "F10 opens it");
    h.key_press(Key::Escape);
    settle(&mut h);
    // Ctrl+F1.
    let full = h.state().command_surface_rects().0.unwrap().height();
    h.key_press_modifiers(Modifiers::COMMAND, Key::F1);
    settle(&mut h);
    assert!(h.state().shell().command_bar_collapsed());
    let collapsed = h.state().command_surface_rects().0.unwrap().height();
    assert!(close(collapsed, 33.0), "the tab row and its line: {collapsed}");
    h.key_press_modifiers(Modifiers::COMMAND, Key::F1);
    settle(&mut h);
    assert!(!h.state().shell().command_bar_collapsed());
    assert!(close(h.state().command_surface_rects().0.unwrap().height(), full));
    // F6 round the areas to the command bar.
    for _ in 0..6 {
        if h.state().shell().focus() == Some(Focus::CommandBar) {
            break;
        }
        h.key_press(Key::F6);
        settle(&mut h);
    }
    assert_eq!(h.state().shell().focus(), Some(Focus::CommandBar));
    assert_eq!(h.state().shell().command_tab(), Tab::Draw);
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert_eq!(h.state().shell().command_tab(), Tab::Plc);
    h.key_press(Key::ArrowLeft);
    h.key_press(Key::ArrowLeft);
    settle(&mut h);
    assert_eq!(h.state().shell().command_tab(), Tab::Page);
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §5.5: the HUD floats over the canvas, nothing but its own pill behind it, so the drawing
/// shows up to its edge: on the sample's 101 at 1920 by 1080 the canvas runs under the HUD to the page view's foot; after a
/// fit the sheet lies whole in the canvas.
#[test]
fn the_hud_floats_over_the_canvas() {
    for density in ["comfortable", "compact"] {
        let tmp = Tmp::new();
        let mut h = window(&tmp, density);
        assert!(h.state_mut().shell_mut().dispatch("view.fit_page", &json!({})) == Outcome::Done);
        settle(&mut h);
        wait_for_page(&mut h);
        settle(&mut h);
        let (_, hud, pane) = h.state().command_surface_rects();
        let (hud, pane) = (hud.unwrap(), pane.unwrap());
        let canvas = h.state().shell().canvas_of(0).unwrap();
        assert!(canvas.is_fitted(), "{density}");
        assert!(
            pane.contains_rect(hud),
            "{density}: the canvas {pane:?} runs under the HUD {hud:?}"
        );
        let (w, ht) = canvas.sheet();
        let host = h.state_mut().canvas_host();
        let (a, b) = (
            host.drawn_screen_of(0, (0, 0)).unwrap(),
            host.drawn_screen_of(0, (w, ht)).unwrap(),
        );
        let sheet = Rect::from_two_pos(a, b);
        assert!(pane.contains_rect(sheet), "{density}: {sheet:?} in {pane:?}");
    }
}

/// CB4: the geometry of doc 16a §5 at 1920 by 1080, Comfortable and Compact: the bar, its tab row and command row,
/// the large and small buttons, the search field (0.2 of the tab row), the quick-access buttons, the HUD (36 high,
/// 16 above the page view's bottom, centred on it) and a page view of at least 65 % of the width.
#[test]
fn the_geometry_at_1920_by_1080_in_both_densities() {
    for (density, bar, large_h, large_w, row) in [
        ("comfortable", 85.0, 46.0, 52.0, 52.0),
        ("compact", 69.0, 28.0, 0.0, 36.0),
    ] {
        let tmp = Tmp::new();
        let mut h = window(&tmp, density);
        let (bar_rect, hud, pane) = h.state().command_surface_rects();
        let (bar_rect, hud, pane) = (bar_rect.unwrap(), hud.unwrap(), pane.unwrap());
        assert!(close(bar_rect.height(), bar), "{density}: the bar {bar_rect:?}");
        // The harness puts its 8-px outer margin round the frame (egui_kittest's `Frame::central_panel`): the bar
        // spans the frame's full width at its top.
        let frame = h.ctx.content_rect().shrink(8.0);
        assert!(
            close(bar_rect.top(), frame.top()) && close(bar_rect.width(), frame.width()),
            "{density}: {bar_rect:?} in {frame:?}"
        );
        let tabs = rect_of(&h, egui::Role::TabList, "Command tabs");
        assert!(
            tabs.bottom() <= bar_rect.top() + 32.0 + 0.5,
            "{density}: the tab row {tabs:?}"
        );
        let model = command_bar(h.state().shell());
        let mut seen = (0, 0);
        for g in &model.groups {
            let mut i = 0;
            while i < g.buttons.len() {
                let b = &g.buttons[i];
                let paired = density != "compact"
                    && b.size == CommandSize::Small
                    && g.buttons.get(i + 1).is_some_and(|n| n.size == CommandSize::Small);
                let slice = if paired {
                    &g.buttons[i..i + 2]
                } else {
                    &g.buttons[i..i + 1]
                };
                i += slice.len();
                for b in slice {
                    // The bar's own button (the HUD's Text is no button of the bar).
                    let Some(r) = h
                        .query_all_by_label(&b.bar_label)
                        .find(|n| {
                            n.accesskit_node().role() == egui::Role::Button
                                && bar_rect.contains_rect(n.rect())
                        })
                        .map(|n| n.rect())
                    else {
                        continue;
                    };
                    assert!(
                        r.top() >= bar_rect.top() + 32.0 - 0.5
                            && r.bottom() <= bar_rect.top() + 32.0 + row + 0.5,
                        "{density}: {} sits in the command row: {r:?}",
                        b.id
                    );
                    match b.size {
                        CommandSize::Large => {
                            assert!(close(r.height(), large_h), "{density}: {} {r:?}", b.id);
                            assert!(r.width() >= large_w - 0.5, "{density}: {} {r:?}", b.id);
                            seen.0 += 1;
                        }
                        CommandSize::Small => {
                            let expected_h = if paired { 24.0 } else { large_h };
                            assert!(close(r.height(), expected_h), "{density}: {} {r:?}", b.id);
                            seen.1 += 1;
                        }
                    }
                }
            }
        }
        assert!(
            seen.0 > 0 && seen.1 > 0,
            "{density}: large and small buttons {seen:?}"
        );
        let search = h
            .get_all_by_role(egui::Role::SearchInput)
            .next()
            .expect("the search field")
            .rect();
        assert!(
            (search.width() - 0.2 * bar_rect.width()).abs() < 2.0 && close(search.height(), 24.0),
            "{density}: {search:?}"
        );
        for q in &model.quick {
            let r = support::bar_button(&h, &q.label).rect();
            assert!(
                close(r.width(), 28.0) && close(r.height(), 24.0),
                "{density}: {} {r:?}",
                q.id
            );
        }
        assert!(close(hud.height(), 36.0), "{density}: the HUD {hud:?}");
        // Over the canvas's foot, 4 points above it.
        assert!(
            close(pane.bottom() - hud.bottom(), 4.0),
            "{density}: {hud:?} over {pane:?}"
        );
        assert!(
            close(hud.center().x, pane.center().x),
            "{density}: {hud:?} in {pane:?}"
        );
        // The default workspace: the page view takes at least 65 % of the width.
        assert!(
            pane.width() >= 0.65 * frame.width(),
            "{density}: the page view {pane:?}"
        );
        h.state_mut().shell_mut().shutdown();
    }
}

/// CB5: one HUD, a `Status` node named "Tool" whose value names the tool and the selection's keys; the tool strip
/// is gone.
#[test]
fn one_hud_with_the_prompt_of_the_selection() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    assert_eq!(
        h.get_all_by_role(egui::Role::Status)
            .filter(|n| n.accesskit_node().label().as_deref() == Some("Tool"))
            .count(),
        1
    );
    // An item drawn on the page (a selection that draws nothing there is not counted).
    let drawn = h.state().shell().canvas().unwrap().page().entities[0].0;
    assert_eq!(
        h.state_mut()
            .shell_mut()
            .dispatch("select.set", &json!({"ids": [drawn.0.to_string()]})),
        Outcome::Done
    );
    settle(&mut h);
    let value = support::hud_value(&h);
    assert!(value.starts_with("Select"), "{value}");
    assert!(
        value.ends_with("1 selected \u{b7} Del deletes \u{b7} R rotates \u{b7} M moves"),
        "{value}"
    );
    assert!(
        h.query_all_by_label_contains("Select: ").next().is_none(),
        "no tool strip"
    );
    // Arming Place on folio 101: the HUD names the tool, the target (the strip until the pointer predicts the
    // terminal) and the keys; still one Status node.
    assert_eq!(
        h.state_mut().shell_mut().dispatch(
            "place.pick",
            &json!({"symbol": "ew.iec.terminal@qet10", "strip": "-X1031", "designation": "30"}),
        ),
        Outcome::Done
    );
    settle(&mut h);
    let value = support::hud_value(&h);
    assert!(value.starts_with("Place"), "{value}");
    assert!(value.contains("-X1031"), "{value}");
    assert!(
        value.ends_with("R rotates \u{b7} V rotates or mirrors \u{b7} Esc done"),
        "{value}"
    );
    assert_eq!(
        h.get_all_by_role(egui::Role::Status)
            .filter(|n| n.accesskit_node().label().as_deref() == Some("Tool"))
            .count(),
        1
    );
    h.state_mut().shell_mut().shutdown();
}

/// CB8: the app button is named "Menu", described "ElektraWatt", carries F10 and opens the ten menus.
#[test]
fn the_app_button() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    let app = support::bar_button(&h, "Menu");
    assert_eq!(app.accesskit_node().data().description(), Some("ElektraWatt"));
    assert!(app.accesskit_node().data().keyboard_shortcut().is_some());
    app.click();
    settle(&mut h);
    for label in [
        "File", "Edit", "Project", "Page", "Draw", "Check", "Output", "View", "Window", "Help",
    ] {
        assert!(
            support::off_chrome(&h, label).is_some(),
            "the app menu holds {label}"
        );
    }
    h.state_mut().shell_mut().shutdown();
}

/// The window repaints when it gets the focus back (a native file dialog closed), so the status hint is
/// never stale.
#[test]
fn a_repaint_when_the_window_gets_the_focus_back() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    let before = h.state().focus_repaints();
    let focused = |h: &mut Harness<'_, App>, on: bool| {
        h.input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .focused = Some(on);
    };
    focused(&mut h, false);
    h.run_ok();
    assert_eq!(
        h.state().focus_repaints(),
        before,
        "losing the focus repaints nothing"
    );
    focused(&mut h, true);
    h.run_ok();
    assert_eq!(h.state().focus_repaints(), before + 1);
    h.run_ok();
    assert_eq!(h.state().focus_repaints(), before + 1, "once per focus change");
    h.state_mut().shell_mut().shutdown();
}

/// IC2: every icon key of the registry names an icon of the set, and every action placed on the bar has one.
#[test]
fn every_icon_key_resolves() {
    for a in ACTIONS {
        if let Some(key) = a.icon {
            assert!(IconId::from_key(key).is_some(), "{}: {key}", a.id);
        }
        if a.placement.is_some() {
            assert!(a.icon.is_some(), "{} is on the bar without an icon", a.id);
        }
    }
}

/// The banner takes a band of its own under the command bar and above the page view (doc 16a §6.11): the command bar
/// stays, the page view starts under the banner and ends where it ended, nothing lies under the banner, and
/// dismissing it gives the room back.
#[test]
fn the_banner_takes_its_own_room_above_the_page_view() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    let (bar, _, pane) = h.state().command_surface_rects();
    let (bar, pane) = (bar.expect("the command bar"), pane.expect("the page view"));
    let read = ew_viewmodel::strings::text(ew_viewmodel::key!("banner-settings-write"));
    h.state_mut()
        .shell_mut()
        .show_banner(ew_viewmodel::key!("banner-settings-write"), &[]);
    settle(&mut h);
    let (bar2, _, pane2) = h.state().command_surface_rects();
    let pane2 = pane2.expect("the page view");
    assert_eq!(bar2, Some(bar), "the command bar stays");
    let text = h.get_by_label(read).rect();
    assert!(
        text.top() >= bar.bottom() && text.bottom() <= pane2.top() + 0.5,
        "the banner lies between the command bar and the page view: {text:?}, bar {bar:?}, view {pane2:?}"
    );
    assert!(
        pane2.top() > pane.top() && (pane2.bottom() - pane.bottom()).abs() < 0.5,
        "the page view starts under the banner and ends where it did: {pane:?} then {pane2:?}"
    );
    h.get_by_label("Dismiss").click();
    settle(&mut h);
    assert!(h.state().shell().banner().is_none());
    assert_eq!(
        h.state().command_surface_rects().2,
        Some(pane),
        "dismissing gives the room back"
    );
    h.state_mut().shell_mut().shutdown();
}

/// In a 1000 × 700 window the View menu's every entry, the Show group's Grid, Frame statistics and the CPU
/// canvas among them, lies inside the window, and Grid is reached and runs from it.
#[test]
fn the_view_menu_fits_a_1000_by_700_window() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    h.set_size(Vec2::new(1000.0, 700.0));
    settle(&mut h);
    support::open_menu(&mut h, &["View"]);
    settle(&mut h);
    let screen = h.ctx.content_rect();
    let view = support::menu_node(&h, "View").rect();
    let mut outside = Vec::new();
    let mut seen = Vec::new();
    for n in h.root().children_recursive() {
        let node = n.accesskit_node();
        let role = node.role();
        if !matches!(
            role,
            egui::Role::MenuItem | egui::Role::MenuItemCheckBox | egui::Role::Button
        ) {
            continue;
        }
        let r = n.rect();
        // The View menu's column: in a menu, right of the app menu's column that holds "View".
        let mut in_menu = false;
        let mut at = node.parent();
        while let Some(a) = at {
            in_menu |= a.role() == egui::Role::Menu;
            at = a.parent();
        }
        if !in_menu || r.left() < view.right() - 1.0 {
            continue;
        }
        let label = node.label().unwrap_or_default();
        seen.push(label.clone());
        if r.bottom() > screen.bottom() + 0.5 || r.top() < screen.top() - 0.5 {
            outside.push(format!("{label} at {r:?}"));
        }
    }
    // Show tips joined the Show group, which has four entries now and so is a submenu (doc 16a
    // §9.2): Grid, Frame statistics and the CPU canvas are reached through it.
    for show in ["Show", "Wire colours"] {
        assert!(seen.iter().any(|s| s == show), "{show} in {seen:?}");
    }
    assert_eq!(outside, Vec::<String>::new());
    support::menu_node(&h, "Show").click();
    settle(&mut h);
    support::menu_node(&h, "Grid").click();
    settle(&mut h);
    assert!(!h.state().shell().grid_on());
    h.state_mut().shell_mut().shutdown();
}

/// Doc 16a §6.13: View ▸ Show's switches draw only their check in the menu's check column, blank
/// when off, never their icons: Grid (on) shows its check, Frame statistics (off) nothing.
#[test]
fn view_show_switches_show_only_their_check() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    assert!(h.state().shell().grid_on());
    assert!(!h.state().shell().frame_stats_shown());
    support::open_menu(&mut h, &["View", "Show"]);
    settle(&mut h);
    // The shapes other than text, painted in a row's check column (its left 32 px), smaller than the row's fill.
    let painted: Vec<Rect> = support::shapes(&h)
        .into_iter()
        .filter(|(s, _)| !matches!(s, egui::Shape::Text(_) | egui::Shape::Noop))
        .map(|(s, _)| s.visual_bounding_rect())
        .collect();
    let in_column = |label: &str| {
        let row = support::menu_node(&h, label).rect();
        let column = Rect::from_min_max(row.left_top(), egui::pos2(row.left() + 32.0, row.bottom()));
        painted
            .iter()
            .filter(|r| r.is_positive() && r.width() < 24.0 && column.contains_rect(**r))
            .count()
    };
    assert!(in_column("Grid") > 0, "Grid's check");
    assert_eq!(
        in_column("Frame statistics"),
        0,
        "no icon beside Frame statistics"
    );
    h.state_mut().shell_mut().shutdown();
}

/// "the bar on the page shows buttons beside the active tool that
/// cannot be reached, since the bar moves away as the pointer comes near". The HUD stays where it is while the
/// pointer comes to it, and a click on its Wire button arms the Wire tool.
#[test]
fn the_hud_stays_put_and_its_buttons_can_be_clicked() {
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    let (_, hud, _) = h.state().command_surface_rects();
    let low = hud.unwrap();
    for d in [150.0, 40.0, 10.0, 0.0] {
        h.hover_at(egui::pos2(low.center().x, low.top() - d));
        settle(&mut h);
        assert_eq!(
            h.state().command_surface_rects().1.unwrap(),
            low,
            "the pointer {d} points above it"
        );
    }
    assert_eq!(h.state().shell().tool().name(), "select");
    // The HUD's Wire button: the one of that name inside the HUD's frame.
    let wire = h
        .query_all_by_label("Wire")
        .map(|n| n.rect())
        .find(|r| low.contains_rect(*r))
        .expect("the HUD's Wire button");
    h.hover_at(wire.center());
    settle(&mut h);
    assert_eq!(
        h.state().command_surface_rects().1.unwrap(),
        low,
        "the pointer on its button"
    );
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: wire.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(&mut h);
    assert_eq!(
        h.state().shell().tool().name(),
        "wire",
        "the click reached the button"
    );
    h.state_mut().shell_mut().shutdown();
}

/// The command bar's button labelled `label`, if it shows one (the HUD and the menus hold buttons of some of its names,
/// and a group's node bears its group's name).
fn bar_node<'t>(h: &'t Harness<'_, App>, label: &'t str) -> Option<egui_kittest::Node<'t>> {
    let bar = h.state().command_surface_rects().0.expect("the bar");
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == egui::Role::Button && bar.contains_rect(n.rect()))
}

/// Whether the command bar shows a button labelled `label`.
fn in_bar(h: &Harness<'_, App>, label: &str) -> bool {
    bar_node(h, label).is_some()
}

/// Shows command tab `tab` by a click on it.
fn show_tab(h: &mut Harness<'_, App>, tab: Tab) {
    let label = ew_viewmodel::strings::text(tab.label_key()).to_owned();
    h.get_by_role_and_label(egui::Role::Tab, &label).click();
    settle(h);
    assert_eq!(h.state().shell().command_tab(), tab);
}

/// At 1920 × 1080 no group folds, in English, in Dutch and in the pseudo-locale: every
/// command of every tab stands in the bar as a button of its own, and no More button shows.
#[test]
fn nothing_folds_at_1920_in_english_dutch_and_the_pseudo_locale() {
    use ew_viewmodel::{key, strings};
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    let mut folded = Vec::new();
    for locale in ["en-GB", "nl-NL", strings::PSEUDO] {
        assert!(strings::set_locale(locale), "{locale}");
        settle(&mut h);
        for tab in Tab::ALL {
            show_tab(&mut h, tab);
            let model = command_bar_of(h.state().shell(), tab);
            for b in model.groups.iter().flat_map(|g| &g.buttons) {
                if !in_bar(&h, &b.bar_label) {
                    folded.push(format!("{locale} {tab:?}: {}", b.bar_label));
                }
            }
            if in_bar(&h, strings::text(key!("commandbar-more"))) {
                folded.push(format!("{locale} {tab:?}: a More button"));
            }
        }
    }
    h.state_mut().shell_mut().shutdown();
    assert!(folded.is_empty(), "folded at 1920: {folded:#?}");
}

/// A window smaller than the main resolution stays usable, which is all 1280 × 800 asks
/// (the sizes the design is judged at are 1920 × 1080 and 2560 × 1440). At 1280 × 800 nothing panics, every command of
/// every tab is reached, in the bar or as an entry of the open menu of its folded group (in the More menu when the
/// group went there) that lies whole inside the window, and the page view keeps at least half the window's width and
/// height.
#[test]
fn at_1280_by_800_every_command_is_reached_and_the_page_keeps_half_the_window() {
    use ew_viewmodel::{key, strings};
    let tmp = Tmp::new();
    let mut h = window(&tmp, "comfortable");
    h.set_size(Vec2::new(1280.0, 800.0));
    settle(&mut h);
    wait_for_page(&mut h);
    settle(&mut h);
    let screen = h.ctx.content_rect();
    // The buttons named by the command's full label, alone or with its key after it ("Rotate clockwise R"): where
    // they stand. A text that only holds the label (a page's text, a pane's row, a tooltip) is none of them.
    let entries = |h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str| -> Vec<egui::Rect> {
        h.query_all_by_label_contains(label)
            .filter(|n| {
                n.accesskit_node().role() == egui::Role::Button
                    && n.accesskit_node()
                        .label()
                        .is_some_and(|l| l == label || l.starts_with(&format!("{label} ")))
            })
            .filter_map(|n| n.accesskit_node().raw_bounds())
            .map(|b| {
                egui::Rect::from_min_max(
                    egui::pos2(b.x0 as f32, b.y0 as f32),
                    egui::pos2(b.x1 as f32, b.y1 as f32),
                )
            })
            .collect()
    };
    let more = strings::text(key!("commandbar-more")).to_owned();
    let mut folded = 0;
    for tab in Tab::ALL {
        show_tab(&mut h, tab);
        let model = command_bar_of(h.state().shell(), tab);
        for g in &model.groups {
            for b in &g.buttons {
                if in_bar(&h, &b.bar_label) {
                    continue;
                }
                folded += 1;
                let before = entries(&h, b.name());
                // The group's own button, else the More menu's submenu of the group.
                // Either stands alone in its place and answers over the height of a large button.
                if let Some(group) = bar_node(&h, &g.label) {
                    assert!(close(group.rect().height(), 46.0), "{tab:?}: {}", g.label);
                    group.click();
                } else {
                    let button = bar_node(&h, &more).expect("the More button");
                    assert!(close(button.rect().height(), 46.0), "{tab:?}: {more}");
                    button.click();
                    settle(&mut h);
                    support::menu_node(&h, &g.label).click();
                }
                settle(&mut h);
                // The open menu holds the command as a button of its full label, its key after it (the bar shows it
                // nowhere): one the click brought on show, whole inside the window.
                let opened: Vec<egui::Rect> = entries(&h, b.name())
                    .into_iter()
                    .filter(|r| !before.contains(r))
                    .collect();
                assert!(
                    !opened.is_empty(),
                    "{tab:?}: {} in the menu of {}",
                    b.label,
                    g.label
                );
                for r in &opened {
                    assert!(
                        screen.contains_rect(*r),
                        "{tab:?}: {} at {r:?}, outside the window {screen:?}",
                        b.label
                    );
                }
                h.key_press(Key::Escape);
                settle(&mut h);
            }
        }
    }
    assert!(folded > 0, "groups fold at 1280 × 800");
    let pane = h.state().command_surface_rects().2.expect("the page view");
    assert!(
        pane.width() >= 640.0 && pane.height() >= 400.0,
        "the page view {pane:?} in 1280 × 800"
    );
    h.state_mut().shell_mut().shutdown();
}
