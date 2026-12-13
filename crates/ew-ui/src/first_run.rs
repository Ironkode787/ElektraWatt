// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The first-run screen (UX/UI doc 16 section 9.1, FR-UI-030): language, what the user
//! comes from, the privacy choice and the appearance. Every step can be skipped. It makes no network connection. The
//! answers are dispatched as `first_run.set`; Done on the last step ends the flow (`first_run.finish`) on the start
//! page.

use egui::Ui;
use ew_viewmodel::first_run::{FirstRunStep, footer};
use ew_viewmodel::key;
use ew_viewmodel::settings::{LANGUAGES, ORIGINS, THEMES, UI_SCALES, choice_word, scale_label};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;

fn set(events: &mut Vec<Event>, field: &str, value: Value) {
    events.push(Event::Action(
        "first_run.set",
        json!({ "field": field, "value": value }),
    ));
}

/// One selectable button per option of the setting `field`, each in its word ([`choice_word`]).
fn choices(ui: &mut Ui, events: &mut Vec<Event>, field: &str, options: &[&str], current: &str) {
    for option in options {
        let text = choice_word(field, option);
        if ui.selectable_label(*option == current, text).clicked() && *option != current {
            set(events, field, json!(option));
        }
    }
}

/// Paints the first-run screen into `ui`.
pub(crate) fn show(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some(run) = shell.first_run() else { return };
    // The flow is one stop of F6: its node, then its controls.
    crate::focus::node(
        ui,
        shell,
        ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::Flow),
        strings::text(key!("pane-flow")),
    );
    let settings = shell.settings();
    // The reading measure, kept fixed on purpose (running text gets no easier to read wider). Doc 16a §2:
    // the heading, the texts, the choices and the buttons share that one column, centred in the window.
    let t = crate::theme::current(ui.ctx());
    let width = t.size_text_measure.min(ui.available_width());
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * crate::theme::shares::FIRST_RUN_TOP_SHARE);
        let column = egui::vec2(width, ui.available_height());
        ui.allocate_ui_with_layout(column, egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(width);
            ui.heading(strings::text(key!("firstrun-title")));
            ui.label(strings::format(
                key!("firstrun-step"),
                &[
                    &(run.step.index() + 1).to_string(),
                    &FirstRunStep::ALL.len().to_string(),
                    strings::text(run.step.title_key()),
                ],
            ));
            ui.add_space(t.space_4);
            match run.step {
                FirstRunStep::Language => {
                    ui.label(strings::text(key!("firstrun-text-language")));
                    ui.horizontal(|ui| {
                        choices(ui, events, "language", &LANGUAGES, &settings.language);
                    });
                }
                FirstRunStep::Origin => {
                    ui.label(strings::text(key!("firstrun-text-origin")));
                    ui.horizontal(|ui| {
                        choices(ui, events, "comes_from", &ORIGINS, &settings.comes_from);
                    });
                }
                FirstRunStep::Privacy => {
                    // This version has no update check, so no box for one.
                    ui.label(strings::text(key!("firstrun-text-privacy")));
                    if crate::components::button(
                        ui,
                        crate::components::Kind::Secondary,
                        strings::text(key!("about-privacy-button")),
                        None,
                        0.0,
                    )
                    .clicked()
                    {
                        events.push(Event::OpenPrivacy);
                    }
                }
                FirstRunStep::Appearance => {
                    ui.label(strings::text(key!("firstrun-text-appearance")));
                    ui.horizontal(|ui| {
                        ui.label(strings::text(key!("firstrun-theme")));
                        choices(ui, events, "theme", &THEMES, &settings.theme);
                    });
                    ui.horizontal(|ui| {
                        ui.label(strings::text(key!("firstrun-scale")));
                        for scale in UI_SCALES {
                            let current = (settings.ui_scale - scale).abs() < 1e-3;
                            if ui.selectable_label(current, scale_label(scale)).clicked() && !current {
                                set(events, "ui_scale", json!(scale));
                            }
                        }
                    });
                }
            }
            ui.add_space(t.space_5);
            // Back and Skip at the column's left edge, Next or Done at its right.
            let buttons = footer(run.step);
            let (left, next) = match buttons.split_last() {
                Some((next, left)) => (left, Some(next)),
                None => (buttons.as_slice(), None),
            };
            ui.horizontal(|ui| {
                for (key, action) in left {
                    if crate::components::button(
                        ui,
                        crate::components::Kind::Secondary,
                        strings::text(*key),
                        None,
                        0.0,
                    )
                    .clicked()
                    {
                        events.push(Event::Action(action, Value::Null));
                    }
                }
                if let Some((key, action)) = next {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::components::button(
                            ui,
                            crate::components::Kind::Primary,
                            strings::text(*key),
                            None,
                            0.0,
                        )
                        .clicked()
                        {
                            events.push(Event::Action(action, Value::Null));
                        }
                    });
                }
            });
        });
    });
}
