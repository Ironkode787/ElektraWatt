// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbol editor's side panels in the main window's look: on the left the outline of what is edited (its lists,
//! each row a click to the thing, and what is left to do), on the right Properties (the rows of the selection, or of
//! the thing itself with nothing selected). Both paint what the view-model gives; a row's edit is one action.

use super::label;
use crate::app::Event;
use crate::components::{self, Kind, Tip as _};
use crate::fields::{NumberLook, TypedField, number_field};
use crate::icons::IconId;
use crate::theme;
use egui::{Align, Layout, Rect, Sense, Ui, Vec2};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::symbol_document::{RowValue, SheetRow};
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::strings;
use serde_json::{Value, json};

/// A panel's header as the main window's panes have it (doc 16a §5.4): `size.panel_header` high, the title in
/// `type.label`.
pub(super) fn panel_header(ui: &mut Ui, title: &str) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), t.size_panel_header),
        Sense::hover(),
    );
    let text = if t.type_label.upper {
        title.to_uppercase()
    } else {
        title.to_owned()
    };
    ui.painter().text(
        egui::pos2(rect.left() + t.space_4, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        theme::font(&t.type_label),
        t.text_secondary.color32(),
    );
}

/// The name of what a panel shows and what that is, under the panel's header (doc 16a §6.8).
pub(super) fn title_lines(ui: &mut Ui, title: &str, line: &str) {
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_1);
    ui.add(egui::Label::new(crate::components::title(&t, title)).wrap());
    if !line.is_empty() {
        ui.add(egui::Label::new(crate::components::small_secondary(&t, line)).wrap());
    }
    ui.add_space(t.space_3);
}

/// One row of a list of the outline: `name`, and `detail` in the secondary text at its right end; `selected` paints
/// it as the tree's selected row. Named `name` for AccessKit, with its selected state.
pub(super) fn list_row(ui: &mut Ui, name: &str, detail: &str, selected: bool) -> egui::Response {
    list_row_sensing(ui, name, detail, selected, Sense::click())
}

/// [`list_row`] with what the row senses: a row of a list that is reordered by dragging senses drags too.
pub(super) fn list_row_sensing(
    ui: &mut Ui,
    name: &str,
    detail: &str,
    selected: bool,
    sense: Sense,
) -> egui::Response {
    let t = theme::current(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row), sense);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, name));
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, theme::radius(t.radius_sm), t.accent_subtle.color32());
    }
    crate::command_bar::state_overlay(ui, &t, &response, true, t.radius_sm);
    let left = rect.left() + t.size_tree_indent + t.space_2;
    // The name is what the row is: it takes its width first (up to most of the row), the detail gives way to it
    // (a part's number was cut for its description).
    let width = rect.right() - t.space_3 - left;
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_owned(),
        theme::font(&t.type_body),
        if selected {
            t.accent.color32()
        } else {
            t.text_primary.color32()
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((width * 0.6).max(t.size_row));
    let galley = painter.layout_job(job);
    let mut detail_job = egui::text::LayoutJob::simple_singleline(
        detail.to_owned(),
        theme::font(&t.type_small),
        t.text_secondary.color32(),
    );
    detail_job.wrap =
        egui::text::TextWrapping::truncate_at_width((width - galley.size().x - t.space_3).max(t.size_row));
    let detail_galley = painter.layout_job(detail_job);
    let cut = galley.elided || detail_galley.elided;
    painter.galley(
        egui::pos2(left, rect.center().y - galley.size().y / 2.0),
        galley,
        t.text_primary.color32(),
    );
    painter.galley(
        egui::pos2(
            rect.right() - t.space_3 - detail_galley.size().x,
            rect.center().y - detail_galley.size().y / 2.0,
        ),
        detail_galley,
        t.text_secondary.color32(),
    );
    if cut {
        response.tip(format!("{name} \u{b7} {detail}"))
    } else {
        response
    }
}

/// A sentence of the To do list: a warning mark and the text, wrapped; a click goes to the thing it is about.
pub(super) fn todo_row(ui: &mut Ui, text: &str) -> egui::Response {
    let t = theme::current(ui.ctx());
    let width = ui.available_width();
    let left = t.size_tree_indent + t.space_2;
    let galley = ui.painter().layout(
        text.to_owned(),
        theme::font(&t.type_small),
        t.text_primary.color32(),
        width - left - t.space_3,
    );
    let height = (galley.size().y + 2.0 * t.space_2).max(t.size_row);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    crate::command_bar::state_overlay(ui, &t, &response, true, t.radius_sm);
    let icon = Rect::from_min_size(
        egui::pos2(rect.left() + t.space_2, rect.top() + t.space_2 + 1.0),
        Vec2::splat(t.icon_sm),
    );
    crate::icons::paint(
        ui.painter(),
        IconId::alert_triangle,
        icon,
        t.warning_icon.color32(),
        t.icon_stroke,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + left, rect.top() + t.space_2),
        galley,
        t.text_primary.color32(),
    );
    response
}

/// The line that says nothing is left to do: a green check and `text`.
pub(super) fn ready_line(ui: &mut Ui, text: &str) {
    let t = theme::current(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let icon = Rect::from_min_size(
        egui::pos2(rect.left() + t.space_2, rect.center().y - t.icon_sm / 2.0),
        Vec2::splat(t.icon_sm),
    );
    crate::icons::paint(
        ui.painter(),
        IconId::circle_check,
        icon,
        t.success.color32(),
        t.icon_stroke,
    );
    ui.painter().text(
        egui::pos2(rect.left() + t.size_tree_indent + t.space_2, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        theme::font(&t.type_body),
        t.text_primary.color32(),
    );
}

/// The width of the label column of `rows` in a panel `width` wide: the widest label, from half of
/// `size.property_label` up to 45 % of the panel (doc 16a §6.8).
fn label_width(ui: &Ui, rows: &[&SheetRow], width: f32) -> f32 {
    let t = theme::current(ui.ctx());
    let widest = rows
        .iter()
        .map(|r| {
            ui.painter()
                .layout_no_wrap(
                    r.label.clone(),
                    theme::font(&t.type_small),
                    t.text_secondary.color32(),
                )
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    (widest + t.space_3).clamp(t.size_property_label / 2.0, width * 0.45)
}

/// The words of a value that differs among the selected things.
fn varies() -> &'static str {
    label(key!("symbol-varies"))
}

/// Optional state for rendering a searchable "Function" selector on `r.key == "what"`.
pub(super) struct SymbolWhatField<'a> {
    pub filter: &'a str,
    pub choices: &'a dyn Fn() -> Vec<ew_viewmodel::shell::what_picker::WhatChoice>,
}

/// What the rows of a sheet belong to.
#[derive(Clone, Copy)]
pub(super) struct Owner<'a> {
    /// Its name, for a field's accessible name ("x (mm) of Line 1").
    pub name: &'a str,
    /// What is selected on the drawing: another selection's fields are others.
    pub of: &'a str,
    /// Whether the rows are the symbol's own (`parts.field symbol.<key>`), not a selected thing's (`symbol.prop`).
    pub own: bool,
}

impl Owner<'_> {
    /// Sets the row `key` to `value`.
    fn set(&self, key: &str, value: Value) -> Event {
        if !self.own {
            return Event::Action("symbol.prop", json!({ "key": key, "value": value }));
        }
        let value = match value {
            Value::String(s) => s,
            other => other.to_string(),
        };
        Event::Action(
            "parts.field",
            json!({ "field": format!("symbol.{key}"), "value": value }),
        )
    }
}

/// One row of Properties: its label in the label column and its value's editor; returns the value a choice gave (a text
/// and a number are typed fields).
fn sheet_row(
    ui: &mut Ui,
    shell: &ShellModel,
    r: &SheetRow,
    label_w: f32,
    owner: Owner<'_>,
    what: Option<&SymbolWhatField<'_>>,
    events: &mut Vec<Event>,
) -> Option<Value> {
    let t = theme::current(ui.ctx());
    let name = strings::format(key!("symbol-owned"), &[&r.label, owner.name]);
    let (row, of, own) = (r.key.to_owned(), owner.of.to_owned(), owner.own);
    let mut out = None;
    ui.horizontal(|ui| {
        ui.set_min_height(t.size_row);
        let (label_rect, label_response) =
            ui.allocate_exact_size(Vec2::new(label_w, t.size_row), Sense::hover());
        let mut job = egui::text::LayoutJob::simple_singleline(
            r.label.clone(),
            theme::font(&t.type_small),
            t.text_secondary.color32(),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(label_w - t.space_2);
        let galley = ui.painter().layout_job(job);
        let cut = galley.elided;
        ui.painter().galley(
            egui::pos2(label_rect.left(), label_rect.center().y - galley.size().y / 2.0),
            galley,
            t.text_secondary.color32(),
        );
        // What the row is for, where the pointer reads the label; a cut label says itself first.
        match (&r.help, cut) {
            (Some(help), true) => drop(label_response.tip(format!("{}\n{help}", r.label))),
            (Some(help), false) => drop(label_response.tip(help.clone())),
            (None, true) => drop(label_response.tip(r.label.clone())),
            (None, false) => {}
        }
        let width = ui.available_width() - t.space_3;
        let editor = |ui: &mut Ui| match &r.value {
            RowValue::Text(v) => {
                let field = Field::DrawingText { row, of, own };
                TypedField::new(field, &name, v.as_deref().unwrap_or_default()).show(
                    ui,
                    shell,
                    events,
                    |ui, e| ui.add(e.desired_width(width)),
                );
            }
            RowValue::Lines(v) => {
                let field = Field::DrawingLines { row, of, own };
                TypedField::new(field, &name, v.as_deref().unwrap_or_default()).show(
                    ui,
                    shell,
                    events,
                    |ui, e| ui.add(e.desired_width(width)),
                );
            }
            RowValue::Mm(v) | RowValue::Degrees(v) => {
                let (speed, most, read): (f64, f64, fn(&str, Option<bool>) -> _) = match r.value {
                    RowValue::Degrees(_) => (1.0, 360.0, ew_viewmodel::ew_api::output::read_degrees),
                    _ => (0.5, 1_000_000.0, ew_viewmodel::ew_api::output::read_mm),
                };
                let look = NumberLook {
                    speed,
                    range: -most..=most,
                    varies: varies(),
                    read,
                };
                let field = Field::DrawingNumber { row, of, own };
                number_field(ui, shell, events, (field, &name), *v, look);
            }
            RowValue::Choice { value, options } => {
                let shown = match value {
                    Some(word) => options
                        .iter()
                        .find(|(w, _)| w == word)
                        .map_or(word.as_str(), |(_, text)| text.as_str()),
                    None => varies(),
                };
                if r.key == "what"
                    && let (Some(w), Some(current)) = (what, value.as_deref())
                {
                    let (_, picked, _) = crate::what_selector::what_selector(
                        ui,
                        ("sheet", r.key),
                        crate::what_selector::WhatSelector {
                            width,
                            selected_text: shown,
                            current_key: current,
                            accessible_name: &name,
                            filter_text: w.filter,
                        },
                        w.choices,
                        |text| Event::Action("symbol.what_filter", json!({ "text": text })),
                        events,
                    );
                    if let Some(word) = picked
                        && word != current
                    {
                        out = Some(json!(word));
                    }
                } else {
                    let mut chosen = value.clone();
                    crate::components::choice(
                        ui,
                        // A long choice is cut at the field's width rather than widening the pane under every row.
                        egui::ComboBox::from_id_salt(("sheet", r.key))
                            .selected_text(shown)
                            .truncate()
                            .width(width)
                            .height(t.size_chooser_rows as f32 * 1.5 * t.size_row),
                        |ui| {
                            for (word, text) in options {
                                if crate::components::choice_row(ui, chosen == Some(word.clone()), text)
                                    .clicked()
                                {
                                    chosen = Some(word.clone());
                                }
                            }
                        },
                    )
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), &name));
                    if chosen != *value
                        && let Some(word) = chosen
                    {
                        out = Some(json!(word));
                    }
                }
            }
            RowValue::Flag(v) => {
                let mut on = v.unwrap_or(false);
                let words = if v.is_none() { varies() } else { "" };
                let response = ui.checkbox(&mut on, words);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), on, &name)
                });
                if response.changed() {
                    out = Some(json!(on));
                }
            }
        };
        let edited = ui.add_enabled_ui(r.locked.is_none(), editor);
        // A locked row says why where the pointer reads its value.
        drop(edited.response.disabled_tip(r.locked.clone()));
    });
    out
}

/// The rows of a sheet: the main ones, then the rare ones under More (closed until opened); `what`: the searchable
/// "Function" selector's state.
pub(super) fn sheet_rows(
    ui: &mut Ui,
    shell: &ShellModel,
    rows: &[SheetRow],
    owner: Owner<'_>,
    what: Option<SymbolWhatField<'_>>,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    let width = ui.available_width();
    let show = |ui: &mut Ui, rows: Vec<&SheetRow>, events: &mut Vec<Event>| {
        let label_w = label_width(ui, &rows, width);
        for r in rows {
            ui.push_id(r.key, |ui| {
                if let Some(value) = sheet_row(ui, shell, r, label_w, owner, what.as_ref(), events) {
                    events.push(owner.set(r.key, value));
                }
            });
        }
    };
    show(ui, rows.iter().filter(|r| !r.more).collect(), events);
    let more: Vec<&SheetRow> = rows.iter().filter(|r| r.more).collect();
    if !more.is_empty() {
        ui.add_space(t.space_2);
        let id = ui.make_persistent_id("symbol-sheet-more");
        if components::section_header(ui, id, label(key!("category-more")), None, false) {
            show(ui, more, events);
        }
    }
}

/// A panel's body: `add` in a scroll area with the panel's side padding.
pub(super) fn body(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Ui)) {
    let t = theme::current(ui.ctx());
    ui.spacing_mut().scroll.floating = false;
    egui::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin {
                    left: theme::margin_px(t.space_4),
                    right: theme::margin_px(t.space_3),
                    top: 0,
                    bottom: theme::margin_px(t.space_4),
                })
                .show(ui, |ui| {
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(t.space_2, t.space_1);
                        add(ui);
                    });
                });
        });
}

/// A secondary button of the house.
pub(super) fn button(ui: &mut Ui, key: strings::Key<'_>) -> bool {
    components::button(ui, Kind::Secondary, label(key), None, 0.0).clicked()
}
