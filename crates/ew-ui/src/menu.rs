// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app menu (doc 16a §9.2; built the menu bar it replaces), drawn with egui on
//! every operating system (not native menus): one button of the command bar opens the full tree, File, Edit,
//! the tabs' menus with their groups, Window and Help, generated from the action registry by
//! `ew_viewmodel::actions::menu_model`. Each entry shows its accelerator, is greyed when disabled and gives its
//! reason as the tooltip; a click is an [`Event::Action`]. Rows follow doc 16a §6.13. An enabled entry with a documentation topic ends its
//! tooltip with "F1: help", and F1 while the pointer is on it opens that topic (FR-UI-031; `crate::help`).

use egui::{Button, Ui};
use ew_viewmodel::actions::{ActionItem, MenuEntry, menu_model};
use ew_viewmodel::command_bar::Group;
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;

use crate::app::Event;
use crate::components::Tip as _;
use crate::icons::IconId;

/// The style of the app menu and its submenus (doc 16a §6.13): egui's menu style with a visible 1-px
/// `color.border.default` container border on `elevation.1`, and `space.3` side padding in the rows, so with the
/// menu's `space.2` margin a label, a key or a long disabled item ends `space.4` from the menu's edge, the row padding
/// of doc 16a §4.9 (`space.2` alone left the longest item 8 px from the edge).
pub(crate) fn menu_style(t: &crate::theme::Tokens) -> egui::style::StyleModifier {
    let (border, side) = (crate::theme::stroke(t.border_width, t.border_default), t.space_3);
    egui::style::StyleModifier::new(move |style: &mut egui::Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_stroke = border;
        style.spacing.button_padding.x = side;
    })
}

/// The menu configuration of the app menu: [`menu_style`], and a `space.1` gap between a menu and the submenu it
/// opens, so a submenu never covers its parent column.
pub(crate) fn menu_config(t: &crate::theme::Tokens) -> egui::containers::menu::MenuConfig {
    egui::containers::menu::MenuConfig::new()
        .style(menu_style(t))
        .submenu_gap(t.space_1)
}

/// A row's right-click menu (egui opens one at the pointer, so it covered the row it acts on): under the
/// row, at the pointer's place along it when the menu opened, or over the row where there is no room under it. It
/// opens and closes as egui's context menu does.
pub(crate) fn row_context_menu(response: &egui::Response, add: impl FnOnce(&mut Ui)) {
    let popup = egui::Popup::context_menu(response);
    let row = response.interact_rect;
    // The menu's own anchor hides the pointer's place from egui, so it is kept here from the click that opens it.
    let place = popup.get_id().with("opened-at");
    if response.secondary_clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        response.ctx.data_mut(|d| d.insert_temp(place, p.x));
    }
    let x = response
        .ctx
        .data(|d| d.get_temp::<f32>(place))
        .unwrap_or(row.left());
    let anchor = egui::Rect::from_x_y_ranges(x..=x, row.y_range());
    popup
        .anchor(anchor)
        .align(egui::RectAlign::BOTTOM_START)
        .align_alternatives(&[egui::RectAlign::TOP_START])
        .show(add);
}

/// [`item_in`] in a right-click menu or a button's menu (a row's, the canvas's, a command bar button's, a panel's More;
/// outside the navigators' row menus a greyed entry said why only on hover): a greyed entry shows its reason
/// on a line under it, not only on hover (a panel's Place here must not say why only to a pointer that rested on it).
/// The app menu keeps its reasons in the tooltips, a tree of greyed commands with a line each would bury it.
pub(crate) fn row_item(ui: &mut Ui, item: &ActionItem, events: &mut Vec<Event>) {
    item_in(ui, item, true, events);
    if let (false, Some(reason)) = (item.enabled, &item.reason) {
        let t = crate::theme::current(ui.ctx());
        ui.horizontal(|ui| {
            ui.add_space(t.icon_sm + ui.spacing().button_padding.x + ui.spacing().icon_spacing);
            ui.add(
                egui::Label::new(crate::components::styled(
                    reason,
                    &t.type_caption,
                    t.text_tertiary,
                ))
                .wrap(),
            );
        });
    }
}

/// The entries of a right-click menu or a button's menu: as wide as the widest ([`fit_width`]), each greyed one with
/// its reason on a line under it ([`row_item`]); every such menu of the window is drawn by this, its submenus
/// ([`entries_fitted`]) and its plain choices ([`choices`]) by the same rows.
pub(crate) fn items(ui: &mut Ui, items: &[ActionItem], events: &mut Vec<Event>) {
    fit_width(ui, items.iter().map(|i| (i.label.as_str(), i.shortcut.as_str())));
    for item in items {
        row_item(ui, item, events);
    }
}

/// The entries of a right-click menu or a button's menu that holds submenus (a station's card, a collapsed group of
/// the command bar): as wide as its widest entry or submenu label; an item as in [`items`], a submenu's list drawn by
/// [`items`] beside it.
pub(crate) fn entries_fitted(ui: &mut Ui, list: &[MenuEntry], events: &mut Vec<Event>) {
    fit_width(
        ui,
        list.iter().filter_map(|e| match e {
            MenuEntry::Item(i) => Some((i.label.as_str(), i.shortcut.as_str())),
            // A submenu's arrow takes the room of a key.
            MenuEntry::Submenu { label, .. } | MenuEntry::Group { label, .. } => Some((label.as_str(), "›")),
            MenuEntry::Separator => None,
        }),
    );
    for entry in list {
        match entry {
            MenuEntry::Separator => {
                ui.separator();
            }
            MenuEntry::Item(i) => row_item(ui, i, events),
            MenuEntry::Submenu {
                submenu,
                label,
                items: list,
            } => {
                let icon = icon_column(ui, ew_viewmodel::actions::submenu_icon(*submenu));
                crate::components::submenu(ui, (icon, label.as_str()), |ui| items(ui, list, events));
            }
            MenuEntry::Group {
                group,
                label,
                entries: inner,
            } => {
                let icon = icon_column(ui, ew_viewmodel::actions::group_icon(*group));
                crate::components::submenu(ui, (icon, label.as_str()), |ui| {
                    entries_fitted(ui, inner, events)
                });
            }
        }
    }
}

/// A button's menu of plain choices that are no actions of the registry (the bottom dock's All tabs): the rows of
/// [`items`], fitted, the one `checked` marked; the choice clicked, which closes the menu.
pub(crate) fn choices(ui: &mut Ui, rows: &[(&str, bool)]) -> Option<usize> {
    fit_width(ui, rows.iter().map(|(label, _)| (*label, "")));
    let t = crate::theme::current(ui.ctx());
    let mut chosen = None;
    for (i, (label, checked)) in rows.iter().enumerate() {
        let column = match checked {
            true => crate::components::icon_atom(IconId::check, t.icon_sm, Some(t.accent), t.icon_stroke),
            false => egui::Atom::paint(egui::Vec2::splat(t.icon_sm), |_, _| {}),
        };
        let response = ui.scope(|ui| {
            ui.visuals_mut().selection.bg_fill = crate::theme::NONE;
            ui.add(
                Button::new((column, *label))
                    .selected(*checked)
                    .frame_when_inactive(false)
                    .min_size(egui::vec2(0.0, t.size_row)),
            )
        });
        if response.inner.clicked() {
            chosen = Some(i);
            ui.close();
        }
    }
    chosen
}

/// A row's menu of choices (a company standard's More, a recent project's menu): the rows of [`choices`], each
/// `(icon, label, tip)` with its icon in the icon column (blank without one) and its tooltip where it has one (Remove
/// from the list: the folder stays on the disk); the choice clicked, which closes the menu.
pub(crate) fn row_choices(ui: &mut Ui, rows: &[(Option<IconId>, &str, Option<&str>)]) -> Option<usize> {
    use crate::components::Tip as _;
    fit_width(ui, rows.iter().map(|(_, label, _)| (*label, "")));
    let t = crate::theme::current(ui.ctx());
    let mut chosen = None;
    for (i, (icon, label, tip)) in rows.iter().enumerate() {
        let column = match icon {
            Some(id) => crate::components::icon_atom(*id, t.icon_sm, Some(t.text_secondary), t.icon_stroke),
            None => egui::Atom::paint(egui::Vec2::splat(t.icon_sm), |_, _| {}),
        };
        let response = ui.add(
            Button::new((column, *label))
                .frame_when_inactive(false)
                .min_size(egui::vec2(0.0, t.size_row)),
        );
        let response = match tip {
            Some(tip) => response.tip(*tip),
            None => response,
        };
        if response.clicked() {
            chosen = Some(i);
            ui.close();
        }
    }
    chosen
}

/// Sets a right-click menu of entries `(label, shortcut)` as wide as its widest: the icon column, the label, a gap
/// and the shortcut, so that no label wraps and no entry or reason line stretches the menu. A greyed entry's reason
/// wraps within that width.
fn fit_width<'a>(ui: &mut Ui, entries: impl IntoIterator<Item = (&'a str, &'a str)>) {
    let t = crate::theme::current(ui.ctx());
    let width = |text: egui::WidgetText, style: egui::TextStyle| {
        text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, style)
            .size()
            .x
    };
    let widest = entries
        .into_iter()
        .map(|(label, shortcut)| {
            let label = width(label.into(), egui::TextStyle::Button);
            let shortcut = if shortcut.is_empty() {
                0.0
            } else {
                let keys = egui::RichText::new(ew_viewmodel::keymap::short_display(shortcut))
                    .font(crate::theme::font(&t.type_small));
                t.space_6 + width(keys.into(), egui::TextStyle::Button)
            };
            label + shortcut
        })
        .fold(0.0_f32, f32::max);
    let spacing = ui.spacing();
    ui.set_width(t.icon_sm + spacing.icon_spacing + widest + 2.0 * spacing.button_padding.x);
}

/// One menu item (doc 16a §6.13): a row of `size.row` with a 16-px icon column (the action's icon when `icons`, a
/// check icon when checked, else empty so the labels align; without `icons` the column holds the check alone, blank
/// when the item is off, View ▸ Show's switches), the label, and the key in `color.text.secondary` right-aligned;
/// hover uses the hover overlay, never the accent. Disabled with its reason as the tooltip.
fn item_in(ui: &mut Ui, item: &ActionItem, icons: bool, events: &mut Vec<Event>) {
    let t = crate::theme::current(ui.ctx());
    let icon = if item.checked {
        Some(IconId::check)
    } else if icons {
        item.icon
            .or_else(|| ew_viewmodel::actions::find(item.id).and_then(|m| m.icon))
            .and_then(IconId::from_key)
    } else {
        None
    };
    let colour = if !item.enabled {
        t.text_disabled
    } else if item.checked {
        t.accent
    } else {
        t.text_secondary
    };
    let column = match icon {
        Some(id) => crate::components::icon_atom(id, t.icon_sm, Some(colour), t.icon_stroke),
        None => egui::Atom::paint(egui::Vec2::splat(t.icon_sm), |_, _| {}),
    };
    let mut button = Button::new((column, item.label.as_str()))
        .selected(item.checked)
        .frame_when_inactive(false)
        .min_size(egui::vec2(0.0, t.size_row));
    if !item.shortcut.is_empty() {
        button = button.shortcut_text(crate::components::small_secondary(
            &t,
            ew_viewmodel::keymap::short_display(&item.shortcut),
        ));
    }
    // A checked item shows its check icon; the selection fill stays off (the hover overlay is the only highlight).
    let response = ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = crate::theme::NONE;
        ui.visuals_mut().selection.stroke = crate::theme::stroke(t.border_width, t.text_primary);
        ui.add_enabled(item.enabled, button)
    });
    let mut response = response.inner;
    if let Some(reason) = &item.reason {
        // Beside the entry, so that the reason never covers the next entry.
        response = response.disabled_tip_beside(Some(reason.as_str()));
    } else if item.topic.is_some() {
        response = response.tip(strings::text(key!("tooltip-learn-more")));
    }
    if !item.enabled {
        // A greyed entry still takes a click (doc 16a §6.29 item 3): it says why on the status line and in a toast
        // (`explain_disabled`) and closes the menu, without adding a second unnamed AccessKit node.
        if ui.rect_contains_pointer(response.rect) && ui.input(|i| i.pointer.primary_clicked()) {
            events.push(Event::DisabledClick(item.id, item.params.clone()));
            ui.close();
        }
        return;
    }
    if let Some(topic) = item.topic {
        crate::help::offer_for(&response, || (topic.to_owned(), item.label.clone()));
    }
    if response.clicked() {
        events.push(Event::Action(item.id, item.params.clone()));
        ui.close();
    }
}

/// The icon column of a submenu row (`key` in the icon table, else empty so its label aligns with the items').
fn icon_column(ui: &Ui, key: &str) -> egui::Atom<'static> {
    let t = crate::theme::current(ui.ctx());
    match IconId::from_key(key) {
        Some(id) => crate::components::icon_atom(id, t.icon_sm, Some(t.text_secondary), t.icon_stroke),
        None => egui::Atom::paint(egui::Vec2::splat(t.icon_sm), |_, _| {}),
    }
}

/// The entries of a menu: items, separators, submenus and the command-bar groups shown as submenus. The items show
/// their actions' icons when `icons` (all but View ▸ Show's switches); submenu rows always show theirs.
pub(crate) fn entries(ui: &mut Ui, list: &[MenuEntry], icons: bool, events: &mut Vec<Event>) {
    for entry in list {
        match entry {
            MenuEntry::Separator => {
                ui.separator();
            }
            MenuEntry::Item(i) => item_in(ui, i, icons, events),
            MenuEntry::Submenu {
                submenu,
                label,
                items,
            } => {
                let icon = icon_column(ui, ew_viewmodel::actions::submenu_icon(*submenu));
                crate::components::submenu(ui, (icon, label.as_str()), |ui| {
                    for i in items {
                        item_in(ui, i, icons, events);
                    }
                });
            }
            MenuEntry::Group {
                group,
                label,
                entries: inner,
            } => {
                let icon = icon_column(ui, ew_viewmodel::actions::group_icon(*group));
                let icons = icons && *group != Group::Show;
                crate::components::submenu(ui, (icon, label.as_str()), |ui| {
                    entries(ui, inner, icons, events)
                });
            }
        }
    }
}

/// The Help menu's submenus `lists` of `shell` (the start page's Tutorials and guides, Tutorials and Guides; its All
/// guides, Guides).
pub(crate) fn help_lists(
    ui: &mut Ui,
    shell: &ShellModel,
    lists: &[ew_viewmodel::actions::Submenu],
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::actions::Menu;
    let lists: Vec<MenuEntry> = menu_model(shell)
        .into_iter()
        .filter(|m| m.menu == Menu::Help)
        .flat_map(|m| m.entries)
        .filter(|e| matches!(e, MenuEntry::Submenu { submenu, .. } if lists.contains(submenu)))
        .collect();
    entries(ui, &lists, true, events);
}

/// The app menu's content (the popup of the command bar's app button): one submenu per menu of `shell`.
pub(crate) fn app_menu(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    for menu in menu_model(shell) {
        let icon = icon_column(ui, ew_viewmodel::actions::menu_icon(menu.menu));
        crate::components::submenu(ui, (icon, menu.label.as_str()), |ui| {
            entries(ui, &menu.entries, true, events)
        });
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;
    use ew_viewmodel::actions::ActionItem;
    use serde_json::Value;

    fn entry(label: &str, reason: Option<&str>) -> ActionItem {
        ActionItem {
            id: "edit.paste",
            params: Value::Null,
            label: label.to_owned(),
            shortcut: String::new(),
            enabled: reason.is_none(),
            reason: reason.map(str::to_owned),
            checked: false,
            icon: None,
            topic: None,
        }
    }

    /// A disabled entry's reason stands beside the entry, never over the entry below it.
    #[test]
    fn a_disabled_entry_s_reason_does_not_cover_the_next_entry() {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let mut ready = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 300.0))
            .build_ui(move |ui| {
                // The fonts apply from the next pass: the first draws nothing.
                if !ready {
                    crate::fonts::install(ui.ctx());
                    crate::theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                ui.set_width(160.0);
                let mut events = Vec::new();
                super::item_in(
                    ui,
                    &entry("Rotate clockwise", Some("Nothing is selected")),
                    true,
                    &mut events,
                );
                super::item_in(ui, &entry("Delete", None), true, &mut events);
            });
        h.run();
        let first = h.get_by_label_contains("Rotate clockwise").rect();
        h.hover_at(first.center());
        for _ in 0..90 {
            h.step();
        }
        let tip = h.get_by_label_contains("Nothing is selected").rect();
        let next = h.get_by_label_contains("Delete").rect();
        assert!(!tip.intersects(next), "{tip:?} covers {next:?}");
        assert!(
            tip.min.x >= first.max.x - 1.0,
            "beside the entry: {tip:?} {first:?}"
        );
    }

    /// A click on a greyed entry says why (`Event::DisabledClick`) rather than doing nothing; an enabled one runs.
    #[test]
    fn a_click_on_a_greyed_entry_says_why() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let mut ready = false;
        let seen: Rc<RefCell<Vec<crate::app::Event>>> = Rc::default();
        let sink = Rc::clone(&seen);
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 300.0))
            .build_ui(move |ui| {
                if !ready {
                    crate::fonts::install(ui.ctx());
                    crate::theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                let mut events = Vec::new();
                super::item_in(
                    ui,
                    &entry("Rotate clockwise", Some("Nothing is selected")),
                    true,
                    &mut events,
                );
                sink.borrow_mut().extend(events);
            });
        h.run();
        let at = h.get_by_label_contains("Rotate clockwise").rect().center();
        h.hover_at(at);
        h.run();
        h.get_by_label_contains("Rotate clockwise").click();
        h.run();
        let seen = seen.borrow();
        assert!(
            seen.iter()
                .any(|e| matches!(e, crate::app::Event::DisabledClick("edit.paste", _))),
            "the greyed entry said nothing"
        );
        assert!(
            !seen.iter().any(|e| matches!(e, crate::app::Event::Action(..))),
            "the greyed entry ran"
        );
    }

    /// In a row's menu a greyed entry shows its reason under it with no pointer resting on it.
    #[test]
    fn a_row_menus_greyed_entry_shows_its_reason_unhovered() {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let mut ready = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(600.0, 300.0))
            .build_ui(move |ui| {
                if !ready {
                    crate::fonts::install(ui.ctx());
                    crate::theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                let mut events = Vec::new();
                super::row_item(ui, &entry("Place here", Some("Open a bus page")), &mut events);
            });
        h.run();
        let item = h.get_by_label_contains("Place here").rect();
        let reason = h.get_by_label("Open a bus page").rect();
        assert!(
            reason.min.y >= item.max.y - 1.0,
            "under the entry: {reason:?} {item:?}"
        );
    }

    /// Every entry of the app menu that runs an action and is no switch has a known icon, and every row that opens a
    /// submenu has one too.
    #[test]
    fn every_app_menu_action_and_submenu_has_an_icon() {
        use ew_viewmodel::actions::{MenuEntry, group_icon, is_switch, menu_icon, menu_model, submenu_icon};
        use ew_viewmodel::shell::ShellModel;

        fn check_entries(
            model: &ShellModel,
            menu_name: &str,
            entries: &[MenuEntry],
            missing: &mut Vec<String>,
        ) {
            for entry in entries {
                match entry {
                    MenuEntry::Separator => {}
                    MenuEntry::Item(item) => {
                        let is_heading = item.params.is_null() && !item.enabled && item.reason.is_none();
                        if is_heading || is_switch(model, item.id) {
                            continue;
                        }
                        let key = item
                            .icon
                            .or_else(|| ew_viewmodel::actions::find(item.id).and_then(|m| m.icon));
                        match key {
                            Some(k) if crate::icons::IconId::from_key(k).is_some() => {}
                            Some(k) => missing.push(format!("{menu_name} :: {} unknown icon {k:?}", item.id)),
                            None => missing.push(format!("{menu_name} :: {} has no icon", item.id)),
                        }
                    }
                    MenuEntry::Submenu {
                        submenu,
                        label,
                        items,
                    } => {
                        let k = submenu_icon(*submenu);
                        if crate::icons::IconId::from_key(k).is_none() {
                            missing.push(format!("{menu_name} :: submenu {label} unknown icon {k:?}"));
                        }
                        for item in items {
                            let is_heading = item.params.is_null() && !item.enabled && item.reason.is_none();
                            if is_heading || is_switch(model, item.id) {
                                continue;
                            }
                            let key = item
                                .icon
                                .or_else(|| ew_viewmodel::actions::find(item.id).and_then(|m| m.icon));
                            match key {
                                Some(k) if crate::icons::IconId::from_key(k).is_some() => {}
                                Some(k) => missing.push(format!(
                                    "{menu_name} :: {label} :: {} unknown icon {k:?}",
                                    item.id
                                )),
                                None => {
                                    missing.push(format!("{menu_name} :: {label} :: {} has no icon", item.id))
                                }
                            }
                        }
                    }
                    MenuEntry::Group {
                        group,
                        label,
                        entries: inner,
                    } => {
                        let k = group_icon(*group);
                        if crate::icons::IconId::from_key(k).is_none() {
                            missing.push(format!("{menu_name} :: group {label} unknown icon {k:?}"));
                        }
                        check_entries(model, menu_name, inner, missing);
                    }
                }
            }
        }

        let tmp = ew_testdir::Tmp::new("ew-menu-icons");
        let model = ShellModel::new_scripted(ew_viewmodel::shell::ShellConfig::in_dir(
            &tmp.path("config"),
            "0.0.0-test",
        ));
        let mut missing = Vec::new();
        for menu in menu_model(&model) {
            let k = menu_icon(menu.menu);
            if crate::icons::IconId::from_key(k).is_none() {
                missing.push(format!("menu {} unknown icon {k:?}", menu.label));
            }
            check_entries(&model, &menu.label, &menu.entries, &mut missing);
        }
        assert!(
            missing.is_empty(),
            "missing or unknown menu icons:\n{}",
            missing.join("\n")
        );
    }
}
