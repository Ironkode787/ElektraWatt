// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text popup: the Text tool's and text edit's single-line field. While the Text
//! tool types or Text edit is open, a window at the top holds one field; edits send `text.input` for the preview,
//! and Enter sends the latest `text.input` and `tool.finish`
//! (so the tool places or changes the text); for a box's pin, Tab sends it and `tool.next_proposal` (the next pin of
//! the side); Escape, the close button and a click beside the popup are the window's
//! popup dismissal (`ui.dismiss`, which reaches the tool). The buffer starts as the ghost's text and is dropped when
//! the popup closes.

use egui::{Align2, Id, Window};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::leave::Holder;
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::fields::kept_field;

/// Paints the popup when the active tool has one (either the single-line text popup or the structured title-block
/// cell editor of doc 09 §3.9).
pub fn show(ctx: &egui::Context, shell: &ShellModel, buffer: &mut Option<String>, events: &mut Vec<Event>) {
    if let Some(cell) = shell.frame_cell_editor() {
        show_frame_cell(ctx, shell, &cell, buffer, events);
        return;
    }
    let Some(popup) = shell.text_popup() else {
        *buffer = None;
        return;
    };
    let first = buffer.is_none();
    if first {
        *buffer = Some(popup.text.clone());
    }
    let Some(text) = buffer.as_mut() else {
        return;
    };
    let id = Id::unique("text-popup");
    // A click beside it or its close button closes it, as Escape does.
    crate::components::overlay_backdrop(ctx, id, false, events);
    let title = strings::text(popup.title_key);
    let mut next = false;
    let t = crate::theme::current(ctx);
    // Centred over the page, as wide as a small dialog (doc 16a §6.12), as the title block cell editor is.
    Window::new(title)
        .id(id)
        .order(egui::Order::Foreground)
        .title_bar(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_width(t.size_dialog_small);
            crate::components::overlay_title(ui, title, shell, events);
            ui.label(strings::text(key!("action-text-input")));
            let field = id.with("field");
            let opening = take_keyboard(ui, field, first);
            let edit = kept_field(ui, Some(Holder::Tool), text, |ui, e| {
                ui.add(e.id(field).desired_width(ui.available_width()))
            });
            // Named for assistive technology (and the tests), as the tool strip's fields are.
            let label = strings::text(key!("action-text-input")).to_owned();
            edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &label));
            // A name the tool could not take keeps the field focused, to type on at once.
            if opening || (popup.error.is_some() && !edit.has_focus()) {
                edit.request_focus();
            }
            // Why the text cannot be taken, whole, under the field, which stays open to type on.
            if let Some(why) = &popup.error {
                ui.add(egui::Label::new(egui::RichText::new(why).color(ui.visuals().error_fg_color)).wrap());
            }
            let finish = edit.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && crate::dialog::enter_may_submit(ui.ctx());
            if edit.changed() || finish {
                events.push(Event::Action("text.input", json!({ "text": text.clone() })));
            }
            if finish {
                events.push(Event::Action("tool.finish", json!({})));
            }
            // A box's pins: Tab takes the name and asks for the next pin of the side.
            if popup.tab_next && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Tab)) {
                events.push(Event::Action("text.input", json!({ "text": text.clone() })));
                events.push(Event::Action("tool.next_proposal", json!({})));
                next = true;
            }
        });
    // The next pin starts with an empty field, focused.
    if next {
        *buffer = None;
    }
}

/// The structured title-block cell editor popover (doc 09 §3.9): Field (`Shows` choice list) + Caption (`Text` input,
/// pre-selected on open) with explicit Apply (Enter when no choice popup is open / Ctrl+Enter) and Cancel (Escape).
fn show_frame_cell(
    ctx: &egui::Context,
    shell: &ShellModel,
    cell: &ew_viewmodel::shell::pages::frame_edit::FrameCellEditor,
    buffer: &mut Option<String>,
    events: &mut Vec<Event>,
) {
    let first = buffer.is_none();
    if first {
        *buffer = Some(cell.caption.clone());
    }
    let Some(caption) = buffer.as_mut() else {
        return;
    };
    let id = Id::unique("frame-cell-editor");
    crate::components::overlay_backdrop(ctx, id, false, events);
    let t = crate::theme::current(ctx);
    let title = strings::text(key!("tool-frame"));
    let ctrl_enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
    let mut apply = ctrl_enter;
    // Centred over the page (doc 09 §3.9), as wide as a small dialog (doc 16a §6.12).
    Window::new(title)
        .id(id)
        .order(egui::Order::Foreground)
        .title_bar(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_width(t.size_dialog_small);
            ui.spacing_mut().item_spacing.y = t.space_3;
            crate::components::overlay_title(ui, title, shell, events);
            // Field (`Shows`) selector.
            let field_label = strings::text(key!("frame-row-shows"));
            let named = ui.label(crate::components::body_secondary(&t, field_label));
            let current_shows = cell.shows.as_deref().unwrap_or("");
            let selected_label = cell
                .choices
                .iter()
                .find(|(_, v)| v == current_shows)
                .map_or(current_shows, |(l, _)| l.as_str());
            // Named by the label above it, as a choice list's caller names it.
            crate::components::choice(
                ui,
                egui::ComboBox::from_id_salt("frame-cell-shows")
                    .selected_text(selected_label)
                    .width(ui.available_width()),
                |ui| {
                    for (label, value) in &cell.choices {
                        if crate::components::choice_row(ui, value == current_shows, label).clicked() {
                            events.push(Event::Action("frame.cell_shows", json!({ "shows": value })));
                        }
                    }
                },
            )
            .response
            .labelled_by(named.id);
            // Caption (`Text`) input, pre-selected on open.
            let caption_label = strings::text(key!("frame-row-text"));
            ui.label(crate::components::body_secondary(&t, caption_label));
            let field = id.with("caption");
            let opening = take_keyboard(ui, field, first);
            // Selected whole while it opens, so that what is typed first replaces it.
            if opening {
                let mut state = egui::TextEdit::load_state(ui.ctx(), field).unwrap_or_default();
                let chars = caption.chars().count();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(chars),
                )));
                egui::TextEdit::store_state(ui.ctx(), field, state);
            }
            let edit = kept_field(ui, Some(Holder::Tool), caption, |ui, e| {
                ui.add(
                    e.id(field)
                        .desired_width(ui.available_width())
                        .min_size(egui::vec2(0.0, t.size_control)),
                )
            });
            edit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, caption_label));
            if opening {
                edit.request_focus();
            }
            if edit.changed() {
                events.push(Event::Action("text.input", json!({ "text": caption.clone() })));
            }
            if edit.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                && crate::dialog::enter_may_submit(ui.ctx())
            {
                apply = true;
            }
            // Explicit Apply / Cancel footer.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = t.space_3;
                    if crate::components::button(
                        ui,
                        crate::components::Kind::Primary,
                        strings::text(key!("preview-apply")),
                        None,
                        t.size_button_min_width,
                    )
                    .clicked()
                    {
                        apply = true;
                    }
                    if crate::components::button(
                        ui,
                        crate::components::Kind::Secondary,
                        strings::text(key!("dialog-cancel")),
                        None,
                        t.size_button_min_width,
                    )
                    .clicked()
                    {
                        events.push(Event::Action("ui.dismiss", serde_json::Value::Null));
                    }
                });
            });
        });
    if apply {
        events.push(Event::Action("text.input", json!({ "text": caption.clone() })));
        events.push(Event::Action("tool.finish", json!({})));
    }
}

/// Whether the field `id` that opens with its popup is still opening, its focus asked for here, before it reads the
/// frame's keys; the caller asks again after adding it, which a click beside it or its window's first (sizing) pass
/// has given up in the adding. It is opening in its first frame and in each frame after until the frame after the
/// release of the pointer that may have opened it: a popup opened on a press (the Text tool's, a box pin's, a double
/// click's second press on a title-block cell) took that release beside its field (the popup stands centred, not
/// under the pointer) as a click elsewhere, which gave the focus up, and the keys typed then went to the page.
fn take_keyboard(ui: &egui::Ui, id: Id, first: bool) -> bool {
    let key = id.with("opening-gesture");
    let opening = first || ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    if opening {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let gesture = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    ui.ctx().data_mut(|d| {
        if opening && gesture {
            d.insert_temp(key, true);
        } else {
            d.remove::<bool>(key);
        }
    });
    opening
}
