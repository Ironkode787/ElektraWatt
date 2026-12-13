// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page (UX/UI doc 16 section 3.7): the recent projects are the page. One block centred in the window: the
//! list column, "Recent projects" with Open… and New project… beside it over the recent projects as entry rows (or the
//! three first steps on a first start), the Not found line under them; the side column, the card "New projects start
//! from", Learn and More; from 2400 points a third column with the tutorials by name and the guides; the foot with the
//! language, the keymap and the privacy line. Nothing on the page opens a connection (NFR-PRIV-01) or a project: its
//! first frame comes from the settings (the shell's `start_page`).
//!
//! The list's cursor is the view's ([`StartView`]): the first row when the page shows, and the list takes the keyboard
//! then, so Enter alone opens the project of the day before; Up, Down, Home and End move the cursor, Del removes the
//! project at it from the list, Shift+F10 opens its menu ([`keys`]).

use egui::{Align, Layout, Rect, Ui, Vec2, pos2, vec2};
use ew_viewmodel::actions::Submenu;
use ew_viewmodel::key;
use ew_viewmodel::settings::{KEYMAPS, LANGUAGES, choice_word};
use ew_viewmodel::shell::{RecentRow, ShellModel, StartPage, StartsFrom};
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::{self, EntryLead, EntryRow, Kind, Tip as _};
use crate::icons::IconId;
use crate::theme::{self, Tokens};

/// The start page's view state, the window's and not the model's; it starts afresh each time the page shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StartView {
    /// The row of the list at the cursor.
    cursor: usize,
    /// Whether the list still has to take the keyboard (when the page shows and no dialog is open).
    take_focus: bool,
    /// Whether the cursor's row menu was asked for by a key (Shift+F10).
    menu: bool,
    /// The way the keyboard enters the open row menu from its row in the next frame, as egui's menus take an arrow
    /// there: down to the first entry (Shift+F10, Home), up to the last (End).
    enter: Option<egui::FocusDirection>,
    /// Whether a row's menu was open in the last frame: when it closes the list takes the keyboard back.
    menu_open: bool,
}

impl Default for StartView {
    fn default() -> StartView {
        StartView {
            cursor: 0,
            take_focus: true,
            menu: false,
            enter: None,
            menu_open: false,
        }
    }
}

/// The list's id: its focus is the keyboard in the list.
fn list_id() -> egui::Id {
    egui::Id::unique("start-list")
}

/// The width from which the page shows a third column with the tutorials by name (doc 16a §2).
const THIRD_COLUMN_FROM: f32 = 2400.0;

/// The width under which the side column stands under the list (doc 16a §2).
const STACKED_UNDER: f32 = 1100.0;

/// The list column's width at the main resolution and its gain per point beyond it, the side column's width and the
/// gap between the columns (doc 16a §2, the start page's block).
const LIST_AT_MAIN: f32 = 848.0;
const LIST_GROW: f32 = 0.3;
const SIDE: f32 = 392.0;
const GAP: f32 = 56.0;

/// The first steps of a first start: the icon, the name, the sentence, the action and its parameters.
fn first_steps() -> [(IconId, &'static str, &'static str, &'static str, Value); 3] {
    [
        (
            IconId::eye,
            strings::text(key!("start-sample")),
            strings::text(key!("start-first-sample-what")),
            "file.open_sample",
            Value::Null,
        ),
        (
            IconId::book,
            strings::text(key!("start-first-tutorial")),
            strings::text(key!("start-first-tutorial-what")),
            "help.tutorials",
            json!({ "tutorial": "first-page" }),
        ),
        (
            IconId::file_plus,
            strings::text(key!("start-first-new")),
            strings::text(key!("start-first-new-what")),
            "file.new",
            Value::Null,
        ),
    ]
}

/// Why `id` cannot run now, in words; `None` when it can.
fn refusal(shell: &ShellModel, id: &str) -> Option<String> {
    ew_viewmodel::actions::find(id)
        .and_then(|m| m.enabled_now(shell).err())
        .map(|why| strings::render(&why))
}

/// The action label of `id` (the registry's, as the menus and the palette name it).
fn label(id: &str) -> &'static str {
    ew_viewmodel::actions::find(id).map_or("", |m| m.label())
}

/// The list's keys while it has the keyboard (the window routes them before the shortcuts): Up, Down, Home and End
/// move the cursor, Enter opens the row at it, Del takes a recent project out of the list, Shift+F10 opens the row's
/// menu. While a row's menu is open the keys are the menu's, as in every menu of the window (egui's: Up, Down, Enter;
/// Escape closes it, `App::popup_keys`), and the list takes none; Home and End go to its first and last entry. `true`
/// when one was taken.
pub(crate) fn keys(
    ctx: &egui::Context,
    shell: &ShellModel,
    view: &mut StartView,
    events: &mut Vec<Event>,
) -> bool {
    if egui::Popup::is_any_open(ctx) {
        let key = |k: egui::Key| view.menu_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if key(egui::Key::Home) {
            view.enter = Some(egui::FocusDirection::Down);
        } else if key(egui::Key::End) {
            view.enter = Some(egui::FocusDirection::Up);
        } else {
            return false;
        }
        return true;
    }
    if !ctx.memory(|m| m.has_focus(list_id())) {
        return false;
    }
    let page = shell.start_page();
    let n = if page.recent.is_empty() {
        3
    } else {
        page.recent.len()
    };
    let last = n.saturating_sub(1);
    // The list may have shrunk since the last frame (a row removed by its button, its menu, or Del).
    view.cursor = view.cursor.min(last);
    let key = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
    if key(egui::Key::ArrowUp) {
        view.cursor = view.cursor.saturating_sub(1);
    } else if key(egui::Key::ArrowDown) {
        view.cursor = (view.cursor + 1).min(last);
    } else if key(egui::Key::Home) {
        view.cursor = 0;
    } else if key(egui::Key::End) {
        view.cursor = last;
    } else if key(egui::Key::Enter) {
        open(shell, &page, view.cursor.min(last), events);
    } else if key(egui::Key::Delete) {
        if let Some(row) = page.recent.get(view.cursor) {
            events.push(Event::Action("file.recent_remove", json!({ "index": row.index })));
            view.cursor = after_remove(view.cursor, page.recent.len());
        }
    } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10)) {
        view.menu = !page.recent.is_empty();
        view.enter = Some(egui::FocusDirection::Down);
    } else {
        return false;
    }
    true
}

/// The cursor once the row at `cursor` of a list of `len` rows is removed: the row that takes its place, or the new
/// last row when it was the last; the first step's row when the list empties.
fn after_remove(cursor: usize, len: usize) -> usize {
    cursor.min(len.saturating_sub(2))
}

/// Opens the list's row `i`: a recent project, or a first step.
fn open(shell: &ShellModel, page: &StartPage, i: usize, events: &mut Vec<Event>) {
    if let Some(row) = page.recent.get(i) {
        events.push(Event::Action("file.open_recent", json!({ "index": row.index })));
    } else if page.recent.is_empty()
        && let Some((_, _, _, action, params)) = first_steps().into_iter().nth(i)
        && refusal(shell, action).is_none()
    {
        events.push(Event::Action(action, params));
    }
}

/// A quiet row of the side column (doc 16 §3.7): `size.row` high, a 16-px icon in `color.text.secondary`, the label in
/// `type.body`, the hover overlay, a chevron at the right for a row that opens a menu; greyed with its `refusal`.
fn quiet_row(ui: &mut Ui, icon: IconId, text: &str, refusal: Option<&str>, chevron: bool) -> egui::Response {
    let t = components::tokens(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), t.size_row), egui::Sense::hover());
    let enabled = refusal.is_none();
    let response = ui.interact(
        rect,
        egui::Id::unique(("start-row", text)),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let name = text.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &name));
    crate::command_bar::state_overlay(ui, &t, &response, enabled, t.radius_md);
    let colour = if enabled {
        t.text_secondary
    } else {
        t.text_disabled
    };
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + t.icon_sm / 2.0, rect.center().y),
        Vec2::splat(t.icon_sm),
    );
    crate::icons::paint(ui.painter(), icon, icon_rect, colour.color32(), t.icon_stroke);
    let right = if chevron {
        let at = Rect::from_center_size(
            pos2(rect.right() - t.space_2 - t.icon_sm / 2.0, rect.center().y),
            Vec2::splat(t.icon_sm),
        );
        crate::icons::paint(
            ui.painter(),
            IconId::chevron_right,
            at,
            t.text_tertiary.color32(),
            t.icon_stroke,
        );
        at.left() - t.space_3
    } else {
        rect.right()
    };
    components::paint_text(
        ui,
        Rect::from_min_max(
            pos2(icon_rect.right() + t.space_3, rect.top()),
            pos2(right, rect.bottom()),
        ),
        text,
        theme::font(&t.type_body),
        if enabled { t.text_primary } else { t.text_disabled },
    );
    match refusal {
        Some(why) => response.disabled_tip(why),
        None => response,
    }
}

/// A group of the side column: its `type.label` heading over its rows.
fn group(ui: &mut Ui, t: &Tokens, heading: &str, rows: impl FnOnce(&mut Ui)) {
    ui.add_space(t.space_6);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), t.size_row),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(components::group_label(t, heading));
        },
    );
    rows(ui);
}

/// A link: `text` in `color.accent`, the hover overlay of a link.
fn link(ui: &mut Ui, t: &Tokens, text: &str) -> bool {
    components::link(
        ui,
        egui::Link::new(components::styled(text, &t.type_body, t.accent)),
    )
    .clicked()
}

/// The heading row over the list: the heading in `type.display`, Open… and New project… at its right.
fn heading(ui: &mut Ui, t: &Tokens, text: &str, width: f32, events: &mut Vec<Event>) {
    ui.allocate_ui_with_layout(
        vec2(width, t.size_control),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(components::styled(text, &t.type_display, t.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = t.space_3;
                if components::button_with_icon(
                    ui,
                    Kind::Primary,
                    Some(IconId::plus),
                    label("file.new"),
                    None,
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("file.new", Value::Null));
                }
                if components::button_with_icon(
                    ui,
                    Kind::Secondary,
                    Some(IconId::folder),
                    label("file.open"),
                    None,
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("file.open", Value::Null));
                }
            });
        },
    );
    ui.add_space(t.space_5);
}

/// The tooltip of a recent project: its name, its whole path, and when it was last opened.
fn row_tip(row: &RecentRow) -> String {
    let mut tip = format!("{}\n{}", row.name, row.path);
    if let Some(day) = row.opened.words() {
        tip.push('\n');
        tip.push_str(&strings::format(key!("start-opened-tip"), &[&day]));
    }
    tip
}

/// The list column: the heading row, the card of entry rows (the recent projects or the first steps) with its line
/// of key chips, and the Not found line.
fn list_column(
    ui: &mut Ui,
    shell: &ShellModel,
    page: &StartPage,
    view: &mut StartView,
    width: f32,
    events: &mut Vec<Event>,
) {
    let t = components::tokens(ui);
    let first = page.recent.is_empty();
    let title = strings::text(if first {
        key!("start-first-title")
    } else {
        key!("start-recent")
    });
    heading(ui, &t, title, width, events);
    let n = if first { 3 } else { page.recent.len() };
    view.cursor = view.cursor.min(n.saturating_sub(1));
    // A greyed first step (the sample project where none is installed) is never the row marked as the one Enter opens.
    if first {
        let steps = first_steps();
        let refused = |i: usize| refusal(shell, steps[i].3).is_some();
        if refused(view.cursor)
            && let Some(i) = (0..n).find(|i| !refused(*i))
        {
            view.cursor = i;
        }
    }
    let focused = ui.memory(|m| m.has_focus(list_id()));
    let actions_width = 2.0 * t.size_control_inline + t.space_1;
    ui.scope(|ui| {
        ui.set_width(width);
        let (_, list) = components::entry_list(ui, list_id(), title, false, true, |ui| {
            if first {
                for (i, (icon, name, what, action, params)) in first_steps().into_iter().enumerate() {
                    let why = refusal(shell, action);
                    let row = EntryRow {
                        id: list_id().with(("first", i)),
                        lead: EntryLead::Icon(icon),
                        name,
                        line: what,
                        path: false,
                        meta: None,
                        meta_width: 0.0,
                        cursor: view.cursor == i,
                        focus: focused,
                        place: (i + 1, n),
                        tip: String::new(),
                        refusal: why.as_deref(),
                        actions_width: 0.0,
                        actions_always: false,
                    };
                    if components::entry_row(ui, &row, |_| {}).clicked() {
                        view.cursor = i;
                        events.push(Event::Action(action, params));
                    }
                }
                components::entry_keys(
                    ui,
                    &[(
                        &["\u{2191}\u{2193}", "Enter"],
                        strings::text(key!("start-keys-open")),
                    )],
                );
                return;
            }
            let open = strings::text(key!("toast-open"));
            let show = strings::text(key!("toast-show-folder"));
            let remove = strings::text(key!("start-recent-remove"));
            let mut any_open = false;
            // The days stand in one column of the widest day's width, so the row buttons beside them stand in one
            // column too.
            let small = theme::font(&t.type_small);
            let days: Vec<Option<String>> = page.recent.iter().map(|r| r.opened.words()).collect();
            let meta_width = days
                .iter()
                .flatten()
                .map(|d| components::text_width(ui, d, small.clone()))
                .fold(0.0_f32, f32::max);
            for (i, recent) in page.recent.iter().enumerate() {
                let day = days[i].clone();
                let row = EntryRow {
                    id: list_id().with(("recent", recent.index)),
                    lead: EntryLead::Icon(IconId::file),
                    name: &recent.name,
                    line: &recent.folder,
                    path: true,
                    meta: day.as_deref(),
                    meta_width,
                    cursor: view.cursor == i,
                    focus: focused,
                    place: (i + 1, n),
                    tip: row_tip(recent),
                    refusal: None,
                    actions_width,
                    actions_always: false,
                };
                let mut removed = false;
                let response = components::entry_row(ui, &row, |ui| {
                    ui.spacing_mut().item_spacing.x = t.space_1;
                    if components::icon_button(ui, IconId::x, &format!("{remove} (Del)")).clicked() {
                        removed = true;
                        events.push(Event::Action(
                            "file.recent_remove",
                            json!({ "index": recent.index }),
                        ));
                    }
                    if components::icon_button(ui, IconId::folder, show).clicked() {
                        events.push(Event::Action(
                            "file.recent_show",
                            json!({ "index": recent.index }),
                        ));
                    }
                });
                if response.clicked() {
                    view.cursor = i;
                    events.push(Event::Action(
                        "file.open_recent",
                        json!({ "index": recent.index }),
                    ));
                }
                // × takes the row out, as Del does: the keyboard goes to the list, on the row that takes its place
                // (the button that had it goes with the row, and the keys went nowhere).
                if removed {
                    view.cursor = after_remove(i, page.recent.len());
                    ui.memory_mut(|m| m.request_focus(list_id()));
                }
                // The row's menu, under the row as every row's menu: Open, Show in folder, Remove from the list;
                // Shift+F10 opens the cursor's.
                let menu_id = egui::Popup::default_response_id(&response);
                if view.menu && view.cursor == i {
                    view.menu = false;
                    egui::Popup::open_id(ui.ctx(), menu_id);
                } else if egui::Popup::is_id_open(ui.ctx(), menu_id)
                    && let Some(way) = view.enter.take()
                {
                    // From the row, as an arrow enters egui's menu from the widget that opened it.
                    ui.memory_mut(|m| {
                        m.request_focus(response.id);
                        m.move_focus(way);
                    });
                }
                // Open opens at once: no ellipsis (the heading's Open… asks for a folder).
                // Each with the icon of its row button, as a company standard's menu has them.
                let rows = [
                    (Some(IconId::file), open, None),
                    (Some(IconId::folder), show, None),
                    (Some(IconId::x), remove, None),
                ];
                crate::menu::row_context_menu(&response, |ui| match crate::menu::row_choices(ui, &rows) {
                    Some(0) => events.push(Event::Action(
                        "file.open_recent",
                        json!({ "index": recent.index }),
                    )),
                    Some(1) => events.push(Event::Action(
                        "file.recent_show",
                        json!({ "index": recent.index }),
                    )),
                    Some(_) => events.push(Event::Action(
                        "file.recent_remove",
                        json!({ "index": recent.index }),
                    )),
                    None => {}
                });
                any_open |= egui::Popup::is_id_open(ui.ctx(), menu_id);
            }
            // A row's menu that closed gives the list the keyboard back, and its row its mark.
            if view.menu_open && !any_open {
                ui.memory_mut(|m| m.request_focus(list_id()));
            }
            view.menu_open = any_open;
            components::entry_keys(
                ui,
                &[
                    (
                        &["\u{2191}\u{2193}", "Enter"],
                        strings::text(key!("start-keys-open")),
                    ),
                    (&["Del"], strings::text(key!("start-keys-remove"))),
                ],
            );
        });
        // The list is a stop of F6: its own node holds the keyboard while the shell's focus is the list.
        crate::focus::keep(
            ui,
            shell,
            ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::StartList),
            &list,
        );
        // The projects whose folder was not found, in one line, with the way to take them out of the list.
        if let Some(line) = page.missing_line() {
            ui.add_space(t.space_4);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_icon;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), egui::Sense::hover());
                crate::icons::paint(
                    ui.painter(),
                    IconId::info_circle,
                    r,
                    t.text_secondary.color32(),
                    t.icon_stroke,
                );
                let named = ui.label(components::small_secondary(&t, line));
                // The whole path of each, as a recent row's tooltip has it.
                if let Some(paths) = page.missing_tip() {
                    let _ = named.tip(&paths);
                }
                ui.label(components::small_tertiary(&t, "\u{b7}"));
                if components::link(
                    ui,
                    egui::Link::new(components::styled(
                        strings::text(key!("start-recent-remove")),
                        &t.type_small,
                        t.accent,
                    )),
                )
                .clicked()
                {
                    events.push(Event::Action("file.recent_forget", Value::Null));
                }
            });
        }
    });
    // The list takes the keyboard when the page shows and no dialog is open.
    if view.take_focus && shell.dialog().is_none() {
        ui.memory_mut(|m| m.request_focus(list_id()));
        view.take_focus = false;
    }
}

/// The card "New projects start from": the template new projects start from, with Edit; or that there is none, with
/// the way to make one; then Templates… under a hairline.
fn starts_from(ui: &mut Ui, page: &StartPage, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    components::card_frame(&t).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = t.space_2;
        ui.label(components::group_label(
            &t,
            strings::text(key!("start-starts-from")),
        ));
        let sentence = |ui: &mut Ui| {
            ui.add(
                egui::Label::new(components::small_secondary(
                    &t,
                    strings::text(key!("start-template-none-what")),
                ))
                .wrap(),
            );
        };
        match &page.starts_from {
            StartsFrom::Template { index, name } => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = t.space_4;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_md), egui::Sense::hover());
                    crate::icons::paint(
                        ui.painter(),
                        IconId::template,
                        r,
                        t.text_secondary.color32(),
                        t.icon_stroke,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(components::body_strong(&t, name));
                        ui.label(components::small_secondary(
                            &t,
                            strings::text(key!("start-template-kind")),
                        ));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if components::button_with_icon(
                            ui,
                            Kind::Secondary,
                            Some(IconId::pencil),
                            strings::text(key!("templates-edit")),
                            None,
                            0.0,
                        )
                        .clicked()
                        {
                            events.push(Event::Action("templates.edit", json!({ "index": index })));
                        }
                    });
                });
            }
            StartsFrom::Missing { name } => {
                ui.label(components::body_strong(
                    &t,
                    strings::format(key!("start-template-missing"), &[name]),
                ));
                sentence(ui);
            }
            StartsFrom::NoneChosen => {
                ui.label(components::body_strong(
                    &t,
                    strings::text(key!("start-template-unchosen")),
                ));
                sentence(ui);
            }
            StartsFrom::NoneYet => {
                ui.label(components::body_strong(&t, strings::text(key!("templates-none"))));
                sentence(ui);
                if components::button_with_icon(
                    ui,
                    Kind::Secondary,
                    Some(IconId::template),
                    strings::text(key!("start-template-make")),
                    None,
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("tools.company_standard", Value::Null));
                }
            }
        }
        let rule = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [
                pos2(rule.left() - t.space_4, rule.top()),
                pos2(rule.right() + t.space_4, rule.top()),
            ],
            theme::stroke(t.border_width, t.border_subtle),
        );
        ui.add_space(t.space_2);
        if link(ui, &t, label("templates.open")) {
            events.push(Event::Action("templates.open", Value::Null));
        }
    });
}

/// The side column: the card, Learn (the sample project, and the tutorials and guides as a menu where there is no
/// third column) and More (the import and Parts).
fn side_column(ui: &mut Ui, shell: &ShellModel, page: &StartPage, third: bool, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    starts_from(ui, page, events);
    group(ui, &t, strings::text(key!("start-learn")), |ui| {
        let why = refusal(shell, "file.open_sample");
        if quiet_row(
            ui,
            IconId::eye,
            strings::text(key!("start-sample")),
            why.as_deref(),
            false,
        )
        .clicked()
        {
            events.push(Event::Action("file.open_sample", Value::Null));
        }
        if !third {
            let row = quiet_row(
                ui,
                IconId::book,
                strings::text(key!("start-tutorials")),
                None,
                true,
            );
            egui::Popup::menu(&row).show(|ui| {
                crate::menu::help_lists(ui, shell, &[Submenu::Tutorials, Submenu::Guides], events);
            });
        }
    });
    group(ui, &t, strings::text(key!("start-more")), |ui| {
        if quiet_row(
            ui,
            IconId::file_import,
            strings::text(key!("start-import-qet")),
            None,
            false,
        )
        .clicked()
        {
            events.push(Event::Action("file.import_qet", Value::Null));
        }
        // Parts with no project: the libraries alone, a new part saved into My parts.
        if quiet_row(ui, IconId::packages, label("parts.open"), None, false).clicked() {
            events.push(Event::Action("parts.open", Value::Null));
        }
    });
}

/// The third column of a wide window: the tutorials by name, each a row that starts it, over a Guides group whose All
/// guides opens the Guides list as a menu.
fn third_column(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), t.size_row),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(components::group_label(
                &t,
                strings::text(key!("start-tutorials-label")),
            ));
        },
    );
    for (name, _) in ew_viewmodel::actions::tutorials() {
        let text = strings::text(strings::Key::run_time(&format!("tutorial-{name}")));
        if quiet_row(ui, IconId::book, text, None, false).clicked() {
            events.push(Event::Action("help.tutorials", json!({ "tutorial": name })));
        }
    }
    group(ui, &t, strings::text(key!("start-guides-label")), |ui| {
        let row = quiet_row(
            ui,
            IconId::books,
            strings::text(key!("start-guides-all")),
            None,
            true,
        );
        egui::Popup::menu(&row).show(|ui| crate::menu::help_lists(ui, shell, &[Submenu::Guides], events));
    });
}

/// The foot: Language and Keymap, each a label and a drop-down of its choices, at the block's left; the privacy line at
/// its right (this version has no update check, so nothing to change).
fn foot(ui: &mut Ui, shell: &ShellModel, width: f32, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let settings = shell.settings();
    ui.allocate_ui_with_layout(
        vec2(width, t.size_control),
        Layout::left_to_right(Align::Center),
        |ui| {
            for (label_key, setting, current, options) in [
                (
                    key!("start-quick-language"),
                    "language",
                    settings.language.as_str(),
                    &LANGUAGES[..],
                ),
                (
                    key!("start-quick-keymap"),
                    "keymap",
                    settings.keymap.as_str(),
                    &KEYMAPS[..],
                ),
            ] {
                let caption = ui.label(components::small_secondary(&t, strings::text(label_key)));
                let shown = choice_word(setting, current);
                // A quiet drop-down: its word and its chevron, the hover overlay, no box.
                let quiet = ui.visuals().widgets.inactive;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                let width =
                    components::text_width(ui, shown, theme::font(&t.type_body)) + t.icon_sm + t.space_4;
                let combo = egui::ComboBox::from_id_salt(("start-foot", setting))
                    .selected_text(shown)
                    .width(width);
                let _ = components::choice(ui, combo, |ui| {
                    for option in options {
                        if ui
                            .selectable_label(*option == current, choice_word(setting, option))
                            .clicked()
                            && *option != current
                        {
                            events.push(Event::Action(
                                "settings.set",
                                json!({ "key": setting, "value": option }),
                            ));
                        }
                    }
                })
                .response
                .labelled_by(caption.id);
                ui.visuals_mut().widgets.inactive = quiet;
                ui.add_space(t.space_6);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(components::small_tertiary(
                    &t,
                    strings::text(key!("start-update-check")),
                ));
            });
        },
    );
}

/// Paints the start page into `ui`: the block of its columns centred in the window, its foot at the bottom; under
/// 1100 points of width the side column stands under the list and the page scrolls.
pub fn show(ui: &mut Ui, shell: &ShellModel, view: &mut StartView, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let page = shell.start_page();
    let window = ui.available_width();
    let third = window >= THIRD_COLUMN_FROM;
    let stacked = window < STACKED_UNDER;
    let margin = t.space_7;
    let room = (window - 2.0 * margin).max(0.0);
    let (list, block) = if stacked {
        (room, room)
    } else {
        let columns = if third { 2.0 * (GAP + SIDE) } else { GAP + SIDE };
        let list = (LIST_AT_MAIN + LIST_GROW * (window - crate::dialog::MAIN_WIDTH)).min(room - columns);
        (list.max(0.0), list.max(0.0) + columns)
    };
    let left = ui.max_rect().left() + ((window - block) / 2.0).max(margin);
    let full = ui.max_rect();
    // The page and its block stand on `color.surface.chrome`, to the panel's edges (its margin too); the list's card
    // is the brightest thing on it.
    ui.painter()
        .rect_filled(ui.clip_rect(), theme::SQUARE, t.surface_chrome.color32());
    let foot_height = t.size_control + t.space_5;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // The spaces of the page are its own: the block's top `space.7` + `space.6` under the bar, the side column's
            // card level with the list's.
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(t.space_7 + t.space_6);
            ui.horizontal_top(|ui| {
                ui.add_space(left - full.left());
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(list);
                    let top = ui.cursor().min;
                    list_column(ui, shell, &page, view, list, events);
                    // The list's pane is its column down to its last line: the heading's buttons, the card, the line
                    // of projects not found.
                    crate::focus::note_pane(
                        ui.ctx(),
                        ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::StartList),
                        Rect::from_min_max(top, pos2(top.x + list, ui.cursor().top())),
                        Some(list_id()),
                    );
                    if stacked {
                        ui.add_space(t.space_6);
                        crate::focus::node(
                            ui,
                            shell,
                            ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::StartSide),
                            strings::text(key!("pane-start-side")),
                        );
                        side_column(ui, shell, &page, false, events);
                    }
                });
                if !stacked {
                    ui.vertical(|ui| {
                        ui.set_width(SIDE);
                        // The side column's card stands level with the list's card.
                        ui.add_space(t.size_control + t.space_5);
                        crate::focus::node(
                            ui,
                            shell,
                            ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::StartSide),
                            strings::text(key!("pane-start-side")),
                        );
                        side_column(ui, shell, &page, third, events);
                    });
                }
                if third {
                    ui.vertical(|ui| {
                        ui.set_width(SIDE);
                        ui.add_space(t.size_control + t.space_5);
                        third_column(ui, shell, events);
                    });
                }
            });
            ui.add_space(foot_height);
        });
    // The foot at the bottom of the page, under the block.
    let at = Rect::from_min_size(
        pos2(left, full.bottom() - t.space_5 - t.size_control),
        vec2(block, t.size_control),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(at)
            .layout(Layout::left_to_right(Align::Center)),
    );
    foot(&mut child, shell, block, events);
}
