// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared searchable "What it is" dropdown selector used by both the Part tab's Pieces table and the Drawing tab's
//! symbol Properties sheet.

use crate::app::Event;
use crate::components;
use crate::theme;
use egui::{Response, RichText, Ui};
use ew_viewmodel::key;
use ew_viewmodel::shell::what_picker::WhatChoice;
use ew_viewmodel::strings;

/// Inputs for rendering a searchable "What it is" combo box ([`what_selector`]).
pub(crate) struct WhatSelector<'a> {
    pub width: f32,
    pub selected_text: &'a str,
    pub current_key: &'a str,
    pub accessible_name: &'a str,
    pub filter_text: &'a str,
}

/// Renders a searchable "What it is" combo box and returns `(combo_response, picked_key)`.
/// `choices` is evaluated lazily only while the combo box popup is open.
pub(crate) fn what_selector(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    spec: WhatSelector<'_>,
    choices: impl FnOnce() -> Vec<WhatChoice>,
    on_filter: impl Fn(&str) -> Event,
    events: &mut Vec<Event>,
) -> (Response, Option<String>) {
    let t = theme::current(ui.ctx());
    let mut picked = None;
    let main_pole_key = ew_viewmodel::ew_api::part_pieces::MAIN_POLE;
    // The list scrolls under the filter, which stays at the top however far down the current choice opens it; the
    // popup's own scroll area is given room for both, so it never scrolls the filter away.
    let list_height = t.size_chooser_rows as f32 * 1.5 * t.size_row;
    let shown = components::choice(
        ui,
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(spec.selected_text)
            .truncate()
            .width(spec.width)
            .height(list_height + 3.0 * t.size_row),
        |ui| {
            let choices = choices();
            let mut typed = spec.filter_text.to_owned();
            let edit = ui.add(
                egui::TextEdit::singleline(&mut typed)
                    .hint_text(strings::text(key!("parts-piece-what-type"))),
            );
            if !edit.has_focus() && typed.is_empty() {
                edit.request_focus();
            }
            if edit.changed() {
                events.push(on_filter(&typed));
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let mut close = false;
            egui::ScrollArea::vertical()
                .id_salt("what-selector-list")
                .max_height(list_height)
                .show(ui, |ui| {
                    for c in &choices {
                        // A choice found by another word than its name says which.
                        let text = match &c.found_by {
                            Some(w) => strings::format(key!("parts-piece-found-by"), &[&c.words, w]),
                            None => c.words.clone(),
                        };
                        if crate::components::choice_row(ui, c.key == spec.current_key, text).clicked() {
                            picked = Some(c.key.clone());
                        }
                    }
                    // Nothing found: how a piece is named, where the list stood empty, with the normally open contact
                    // a main pole is drawn as one click away.
                    if choices.is_empty() {
                        ui.set_max_width(t.size_control * 12.0);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(strings::format(key!("parts-piece-none"), &[&typed]))
                                        .color(t.text_secondary.color32()),
                                )
                                .wrap(),
                            );
                        });
                        let no_words = ew_viewmodel::ew_api::part_pieces::piece_kinds_ref()
                            .iter()
                            .find(|k| k.key == main_pole_key)
                            .map(|k| strings::render(&k.words))
                            .unwrap_or_else(|| main_pole_key.to_owned());
                        if components::link(ui, egui::Link::new(no_words)).clicked() {
                            picked = Some(main_pole_key.to_owned());
                            close = true;
                        }
                    }
                });
            if enter && picked.is_none() {
                picked = choices.first().map(|c| c.key.clone());
                close = true;
            }
            if close {
                ui.close();
            }
        },
    );
    if !spec.filter_text.is_empty() && !egui::ComboBox::is_open(ui.ctx(), shown.response.id) {
        events.push(on_filter(""));
    }
    shown
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, spec.accessible_name));
    (shown.response, picked)
}
