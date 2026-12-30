// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Documents of a part's sheet (doc 07 §5.15): a line per document (its icon, title, kind, where it is, Open and the
//! remove cross), then Add files… and Add web address. A part that is not the person's shows its lines alone.

use egui::{Align, Layout, Sense, Ui, vec2};
use ew_viewmodel::ew_api::{DocumentRow, document_kinds, web_address_refusal};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::parts::documents::{kind_word, source_words};
use ew_viewmodel::shell::parts_place_state::{OpenSheet, field_label};
use ew_viewmodel::{key, strings};
use serde_json::json;

use crate::app::Event;
use crate::components::{self, Kind, Tip as _};
use crate::icons::IconId;
use crate::theme::{self, Tokens};

/// The width of a line's Kind choice.
const KIND: f32 = 140.0;
/// The width of the column of a line's Open button.
const OPEN: f32 = 72.0;

/// The lines of the open sheet's documents, and under them what adds one. `true` when Enter was pressed in a field.
pub(super) fn documents_section(
    ui: &mut Ui,
    shell: &ShellModel,
    open: &OpenSheet,
    editable: bool,
    events: &mut Vec<Event>,
) -> bool {
    let t = theme::current(ui.ctx());
    let mut enter = false;
    for (i, row) in open.sheet.documents.iter().enumerate() {
        enter |= line(ui, &t, (i, row), editable, events);
        ui.add_space(t.space_1);
    }
    if editable {
        adding(ui, &t, shell, open, events);
    }
    enter
}

/// A column of a line, `width` wide and a control high.
fn column<R>(ui: &mut Ui, t: &Tokens, width: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        vec2(width, t.size_control),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(vec2(width, t.size_control));
            ui.set_max_width(width);
            body(ui)
        },
    )
    .inner
}

/// What `parts.field` takes for `field` of a line.
fn typed(field: &str, value: &str) -> Event {
    Event::Action("parts.field", json!({ "field": field, "value": value }))
}

/// A field of a line: `value` under the name `field`, `hint` greyed while it is empty. `true` when Enter was pressed.
fn field(
    ui: &mut Ui,
    (name, value): (&str, &str),
    hint: &str,
    width: f32,
    events: &mut Vec<Event>,
) -> (egui::Response, bool) {
    let mut text = value.to_owned();
    let edit = crate::parts_sheet::field_edit(ui, (name, &mut text), hint, width, None);
    let label = field_label(name);
    edit.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(true, value, &text, "");
        info.label = Some(label.clone());
        info
    });
    crate::parts_sheet::cell(ui, name, &edit);
    if text != value {
        events.push(typed(name, &text));
    }
    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    (edit, enter)
}

/// The line of document `i` (0-based): one row, or where the sheet is narrow (beside an open document) two, the title
/// over the rest.
fn line(
    ui: &mut Ui,
    t: &Tokens,
    (i, row): (usize, &DocumentRow),
    editable: bool,
    events: &mut Vec<Event>,
) -> bool {
    let gap = t.space_2;
    let remove = if editable {
        t.size_control_inline + gap
    } else {
        0.0
    };
    let width = ui.available_width();
    let lead = t.icon_sm + gap;
    let one = width - (lead + KIND + OPEN + remove + 3.0 * gap);
    let two = one < 12.0 * t.size_control;
    // The room the title and the source share on one line; on two each has a line's.
    let (title, source) = if two {
        let least = 4.0 * t.size_control;
        (
            (width - lead - remove).max(least),
            (width - lead - KIND - OPEN - 2.0 * gap).max(least),
        )
    } else {
        let source = (one * 0.4).min(360.0);
        (one - source, source)
    };
    let mut enter = false;
    let icon = |ui: &mut Ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(t.icon_sm, t.size_control), Sense::hover());
        crate::icons::paint(
            ui.painter(),
            crate::part_card::document_icon(row.file.as_ref().map(|f| f.asset.format)),
            egui::Rect::from_center_size(rect.center(), vec2(t.icon_sm, t.icon_sm)),
            t.text_secondary.color32(),
            t.icon_stroke,
        );
    };
    let title_column = |ui: &mut Ui, enter: &mut bool, events: &mut Vec<Event>| {
        column(ui, t, title, |ui| {
            if editable {
                let hint = (row.title_hint())
                    .unwrap_or_else(|| strings::text(key!("parts-document-title-hint")).to_owned());
                let name = format!("documents[{i}].title");
                *enter |= field(ui, (&name, &row.title), &hint, title, events).1;
            } else {
                ui.add(egui::Label::new(&row.title).truncate()).tip(&row.title);
            }
        });
    };
    let rest = |ui: &mut Ui, enter: &mut bool, events: &mut Vec<Event>| {
        column(ui, t, KIND, |ui| kind(ui, t, i, row, editable, events));
        column(ui, t, source, |ui| match &row.url {
            Some(url) if editable => {
                let name = format!("documents[{i}].url");
                let hint = strings::text(key!("parts-document-address-hint"));
                let (edit, entered) = field(ui, (&name, url), hint, source, events);
                *enter |= entered;
                super::focus_added_row(&edit, "documents", i);
                if !url.is_empty() {
                    edit.tip(url);
                }
            }
            _ => {
                let words = source_words(row);
                ui.add(egui::Label::new(components::small_secondary(t, &words)).truncate())
                    .tip(&words);
            }
        });
        column(ui, t, OPEN, |ui| open_button(ui, i, row, events));
    };
    let cross = |ui: &mut Ui, events: &mut Vec<Event>| {
        if !editable {
            return;
        }
        let name = strings::format(key!("parts-documents-remove"), &[&(i + 1).to_string()]);
        if components::icon_button(ui, IconId::x, &name).clicked() {
            events.push(Event::Action(
                "parts.row",
                json!({ "table": "documents", "remove": i + 1 }),
            ));
        }
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        icon(ui);
        title_column(ui, &mut enter, events);
        if !two {
            rest(ui, &mut enter, events);
        }
        cross(ui, events);
    });
    if two {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.add_space(lead);
            rest(ui, &mut enter, events);
        });
        ui.add_space(t.space_1);
    }
    enter
}

/// The Kind of a line: a choice, or its word on a part that is not the person's.
fn kind(ui: &mut Ui, t: &Tokens, i: usize, row: &DocumentRow, editable: bool, events: &mut Vec<Event>) {
    let chosen = row.kind_word();
    if !editable {
        ui.add(egui::Label::new(components::small_secondary(t, kind_word(&chosen))).truncate());
        return;
    }
    let name = format!("documents[{i}].kind");
    let combo = components::choice(
        ui,
        egui::ComboBox::from_id_salt(&name)
            .selected_text(kind_word(&chosen))
            .width(KIND),
        |ui| {
            for kind in document_kinds() {
                if components::choice_row(ui, kind == chosen, kind_word(&kind)).clicked() && kind != chosen {
                    events.push(typed(&name, &kind));
                }
            }
        },
    )
    .response;
    let label = field_label(&name);
    combo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
}

/// Open of a line: greyed with why where its address is not one that opens, or its file is on no library here.
fn open_button(ui: &mut Ui, i: usize, row: &DocumentRow, events: &mut Vec<Event>) {
    let refusal = match (&row.url, &row.file) {
        (Some(url), _) => web_address_refusal(url.trim()).map(|why| strings::render(&why)),
        (None, Some(file)) => {
            (file.len.is_none()).then(|| strings::text(key!("reason-document-missing")).to_owned())
        }
        (None, None) => None,
    };
    let words = strings::text(key!("parts-documents-open"));
    let button = components::button(ui, Kind::Subtle, words, refusal.as_deref(), 0.0);
    let button = if refusal.is_none() {
        let tip = row
            .url
            .as_deref()
            .map_or_else(|| strings::text(key!("parts-documents-open-hint")), str::trim);
        button.tip(tip)
    } else {
        button
    };
    if button.clicked() {
        events.push(Event::Action("part.document_open", json!({ "document": i + 1 })));
    }
}

/// Add files… and Add web address; where the part keeps no file, why, with Keep in my parts where that can be done.
fn adding(ui: &mut Ui, t: &Tokens, shell: &ShellModel, open: &OpenSheet, events: &mut Vec<Event>) {
    let keeps = open.sheet.keeps_files(&open.lives);
    if !keeps {
        let why = strings::text(key!("parts-documents-only-here"));
        ui.add(egui::Label::new(components::small_secondary(t, why)).wrap());
    }
    ui.horizontal_wrapped(|ui| {
        let link = |ui: &mut Ui, words: &str| {
            let clicked = components::link(ui, egui::Link::new(words)).clicked();
            ui.label("\u{b7}");
            clicked
        };
        if keeps {
            if link(ui, strings::text(key!("parts-documents-add-files"))) {
                events.push(Event::Action("parts.document_add", json!({})));
            }
        } else if !open.sheet.new
            && super::refusal(shell, "parts.keep").is_none()
            && link(ui, strings::text(key!("parts-keep")))
        {
            events.push(Event::Action("parts.keep", json!({})));
        }
        let address = strings::text(key!("parts-documents-add-address"));
        if components::link(ui, egui::Link::new(address)).clicked() {
            super::ask_added_row(ui.ctx(), "documents", open.sheet.documents.len());
            events.push(Event::Action("parts.row", json!({ "table": "documents" })));
        }
    });
}
