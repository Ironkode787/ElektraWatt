// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workshop stock in Parts (doc 07 §5.10, picture v11): the Workshop stock tab shows the stock as it is and is
//! where it is changed: its parts in its order under a heading per kind that says the rule, each numbered with Up,
//! Down and Take out at its right and dragged to another place among its kind, and under each kind Add…, a picker of
//! his parts and the libraries' of that kind; beside the list the card with Add the generic stock and Use this stock
//! for new projects; on a stock part's sheet the line that says where it stands, or where Add to the stock puts it.

use egui::{RichText, ScrollArea, Ui, UiBuilder, pos2, vec2};
use ew_viewmodel::ew_api::parts::{PartFound, PartScope};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::parts::stock::{StockPlace, generic_stock_words, stock_rule};
use ew_viewmodel::shell::parts_place_state::PartsPlace;
use ew_viewmodel::{count_key, key, strings};
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::{self, Tip as _};
use crate::icons::IconId;
use crate::theme::{self, Tokens};

/// A stock row being dragged: its part, as `parts.open` names it, and its kind.
#[derive(Clone)]
struct StockDrag {
    part: String,
    kind: String,
}

/// The chip Workshop stock of the filter row: the stock, where it is changed, and back to In this project.
pub(super) fn chip(ui: &mut Ui, place: &PartsPlace, events: &mut Vec<Event>) {
    let on = place.scope == PartScope::Stock;
    if super::head_chip(ui, on, strings::text(key!("parts-stock-chip")))
        .on_hover_text(strings::text(key!("parts-stock-chip-hint")))
        .clicked()
    {
        let scope = if on { PartScope::Project } else { PartScope::Stock };
        events.push(Event::Action("parts.find", json!({ "scope": scope.word() })));
    }
}

/// The width a stock row keeps at the right of its second line for Up, Down and Take out.
pub(super) fn buttons_width(t: &Tokens) -> f32 {
    3.0 * t.size_control_inline + 2.0 * t.space_1 + t.space_2
}

/// The list of the stock: the count line, then a group per kind the stock holds with its rule, each row numbered in
/// the stock's order with Up, Down and Take out (`parts.stock {op, part}`) and dragged to another place among its kind,
/// and under each kind Add….
pub(super) fn list(ui: &mut Ui, shell: &ShellModel, place: &PartsPlace, events: &mut Vec<Event>) {
    let t = theme::current(ui.ctx());
    let all = strings::format_count(count_key!("parts-count"), place.found.len());
    ui.label(components::small_secondary(
        &t,
        strings::format(key!("parts-stock-count"), &[&all]),
    ));
    ui.add_space(t.space_2);
    let refusal = (!shell.is_writable()).then(|| strings::text(key!("reason-read-only")));
    let open = place.sheet.as_ref().map(|o| o.sheet.copy);
    // A project whose stock holds nothing: what the generic stock would add, and the command, where he looks for it.
    if shell.stock_is_empty() {
        ui.add(
            egui::Label::new(components::body_secondary(
                &t,
                strings::format(key!("parts-stock-empty"), &[&generic_stock_words()]),
            ))
            .wrap(),
        );
        ui.add_space(t.space_1);
        add_generic(ui, refusal, events);
        ui.add_space(t.space_3);
    }
    ScrollArea::vertical()
        .id_salt("parts-stock-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for kind in ew_viewmodel::ew_api::stock::stock_kind_words() {
                let kind = kind.as_str();
                let rows: Vec<&PartFound> = place.found.iter().filter(|f| f.offer.kind == kind).collect();
                let word = strings::format(
                    key!("parts-stock-group"),
                    &[
                        &ew_viewmodel::shell::parts::part_dialog::part_kind_plural(kind),
                        stock_rule(kind).unwrap_or_default(),
                    ],
                );
                let _ = super::list_group(ui, &word, rows.len(), false);
                for row in rows {
                    // Its place and its kind's count from the stock itself, never from the rows on show.
                    let Some(at) = shell.stock_place_of(row.copy) else {
                        continue;
                    };
                    let param = row.param();
                    // The row is dragged to another place and clicked to open its part: the row itself senses both,
                    // named (a widget laid over it for the drag took the row's click, and had no name).
                    let (r, _) = super::list_row(ui, row, open == Some(row.copy), Some(at.0), None);
                    if r.clicked() {
                        events.push(Event::Action("parts.open", json!({ "part": param })));
                    }
                    r.dnd_set_drag_payload(StockDrag {
                        part: param.clone(),
                        kind: kind.to_owned(),
                    });
                    // Where a dragged row of the same kind would go: a line over this one.
                    if r.dnd_hover_payload::<StockDrag>()
                        .is_some_and(|d| d.kind == kind && d.part != param)
                    {
                        ui.painter()
                            .hline(r.rect.x_range(), r.rect.top(), theme::stroke(2.0, t.accent));
                    }
                    if let Some(d) = r.dnd_release_payload::<StockDrag>()
                        && d.kind == kind
                        && d.part != param
                    {
                        events.push(Event::Action(
                            "parts.stock",
                            json!({ "op": "move", "part": d.part, "to": at.0 }),
                        ));
                    }
                    row_buttons(ui, &t, r.rect, at, &param, refusal, events);
                }
                add_picker(ui, shell, kind, &word, refusal, events);
                ui.add_space(t.space_2);
            }
        });
}

/// The button Add the generic stock, its tooltip what that adds.
fn add_generic(ui: &mut Ui, refusal: Option<&str>, events: &mut Vec<Event>) {
    let words = strings::text(key!("action-workshop-add-generic"));
    if components::button(ui, components::Kind::Secondary, words, refusal, 0.0)
        .tip(generic_stock_words())
        .clicked()
    {
        events.push(Event::Action("parts.stock", json!({ "op": "generic" })));
    }
}

/// Up, Down and Take out at the right of the second line of the stock row at `rect`, the part `param` at `place` of
/// the `of` parts of its kind; each greyed with why where it cannot go.
fn row_buttons(
    ui: &mut Ui,
    t: &Tokens,
    rect: egui::Rect,
    (place, of): (usize, usize),
    param: &str,
    refusal: Option<&str>,
    events: &mut Vec<Event>,
) {
    let size = t.size_control_inline;
    let y = rect.top() + t.size_row + (t.size_row - size) / 2.0;
    let mut x = rect.right() - t.space_2 - size;
    // Right to left: Take out at the right edge.
    let buttons = [
        (
            IconId::x,
            key!("parts-stock-take-out"),
            refusal,
            json!({ "op": "remove", "part": param }),
        ),
        (
            IconId::arrow_down,
            key!("parts-stock-down"),
            refusal.or((place >= of).then(|| strings::text(key!("parts-stock-last")))),
            json!({ "op": "move", "part": param, "to": place + 1 }),
        ),
        (
            IconId::arrow_up,
            key!("parts-stock-up"),
            refusal.or((place <= 1).then(|| strings::text(key!("parts-stock-first")))),
            json!({ "op": "move", "part": param, "to": place.saturating_sub(1).max(1) }),
        ),
    ];
    for (icon, words, off, params) in buttons {
        let at = egui::Rect::from_min_size(pos2(x, y), vec2(size, size));
        let clicked = ui
            .scope_builder(UiBuilder::new().max_rect(at), |ui| {
                components::icon_toggle(ui, icon, strings::text(words), off, None).clicked()
            })
            .inner;
        if clicked {
            events.push(Event::Action("parts.stock", params));
        }
        x -= size + t.space_1;
    }
}

/// Add… under the stock's kind `kind` (its group named `word`): a picker of his parts and the libraries' of that kind
/// that the stock does not hold, his own first; a part chosen stands first of its kind (`parts.stock {op: add}`).
fn add_picker(
    ui: &mut Ui,
    shell: &ShellModel,
    kind: &str,
    word: &str,
    refusal: Option<&str>,
    events: &mut Vec<Event>,
) {
    let mut picked: Option<String> = None;
    let name = strings::format(key!("parts-stock-add-name"), &[word]);
    ui.add_enabled_ui(refusal.is_none(), |ui| {
        let combo = egui::ComboBox::from_id_salt(("parts-stock-add", kind))
            .selected_text(strings::text(key!("parts-stock-add-one")))
            .width(ui.available_width());
        let r = components::choice(ui, combo, |ui| offers(ui, shell, kind, &mut picked));
        r.response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
        let _ = r.response.disabled_tip(refusal);
    });
    if let Some(part) = picked {
        events.push(Event::Action("parts.stock", json!({ "op": "add", "part": part })));
    }
}

/// The rows of Add… under kind `kind`, read when the picker opens and not every frame; the one clicked into `picked`.
fn offers(ui: &mut Ui, shell: &ShellModel, kind: &str, picked: &mut Option<String>) {
    let offers = shell.stock_offers(kind);
    if offers.is_empty() {
        ui.label(strings::text(key!("parts-stock-add-none")));
    }
    for o in &offers {
        let words = format!(
            "{} {} \u{b7} {}",
            o.offer.part_number,
            o.offer.manufacturer,
            ew_viewmodel::shell::parts_place_state::lives_word(&o.lives)
        );
        if crate::components::choice_row(ui, false, words).clicked() {
            *picked = Some(o.param());
        }
    }
}

/// The line under the heading of a stock part's sheet: where it stands in the stock, with Up, Down and Take out; or
/// that it is not in it and where Add to the stock puts it, with Add to the stock. Nothing for a part the stock does
/// not hold.
pub(super) fn strip(ui: &mut Ui, shell: &ShellModel, read_only: bool, events: &mut Vec<Event>) {
    let Some(at) = shell.open_stock_place() else {
        return;
    };
    let t = theme::current(ui.ctx());
    let refusal = read_only.then(|| strings::text(key!("reason-read-only")));
    ui.add_space(t.space_2);
    egui::Frame::NONE
        .fill(t.accent_subtle.color32())
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::symmetric(t.space_3 as i8, t.space_2 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let line = match at {
                StockPlace::In { place, of } => {
                    strings::format(key!("parts-stock-in"), &[&place.to_string(), &of.to_string()])
                }
                StockPlace::Out { of } => strings::format_count(count_key!("parts-stock-out"), of),
            };
            // The buttons at the right, the line in the room they leave, wrapped.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut button = |ui: &mut Ui, words: &str, off: Option<&str>, params: Value| {
                        if components::button(ui, components::Kind::Secondary, words, off, 0.0).clicked() {
                            events.push(Event::Action("parts.stock", params));
                        }
                    };
                    match at {
                        StockPlace::In { place, of } => {
                            // Right to left: Take out at the right edge.
                            button(
                                ui,
                                strings::text(key!("parts-stock-take-out")),
                                refusal,
                                json!({ "op": "remove" }),
                            );
                            button(
                                ui,
                                strings::text(key!("parts-stock-down")),
                                refusal.or((place >= of).then(|| strings::text(key!("parts-stock-last")))),
                                json!({ "op": "move", "to": place + 1 }),
                            );
                            button(
                                ui,
                                strings::text(key!("parts-stock-up")),
                                refusal.or((place <= 1).then(|| strings::text(key!("parts-stock-first")))),
                                json!({ "op": "move", "to": place.saturating_sub(1).max(1) }),
                            );
                        }
                        StockPlace::Out { .. } => button(
                            ui,
                            strings::text(key!("parts-stock-add")),
                            refusal,
                            json!({ "op": "add" }),
                        ),
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(line).wrap());
                    });
                });
            });
        });
}

/// The card beside the sheet in the Workshop stock view: what the stock is and how it is changed in the list, Add the
/// generic stock, Use this stock for new projects, and where Cut to is set.
pub(super) fn card(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let t = theme::current(ui.ctx());
    let read_only = (!shell.is_writable()).then(|| strings::text(key!("reason-read-only")));
    egui::Frame::NONE
        .fill(t.surface_panel.color32())
        .stroke(theme::stroke(t.border_width, t.border_subtle))
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::same(t.space_3 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(strings::text(key!("parts-stock-title"))).font(theme::font(&t.type_label)),
            );
            ui.add_space(t.space_1);
            ui.add(
                egui::Label::new(components::body_secondary(
                    &t,
                    strings::text(key!("parts-stock-text")),
                ))
                .wrap(),
            );
            ui.add_space(t.space_2);
            add_generic(ui, read_only, events);
            ui.add_space(t.space_1);
            let words = strings::text(key!("parts-stock-default"));
            if components::button(ui, components::Kind::Secondary, words, None, 0.0).clicked() {
                events.push(Event::Action("parts.stock", json!({ "op": "default" })));
            }
            ui.add_space(t.space_1);
            ui.add_space(t.space_1);
            ui.add(
                egui::Label::new(components::small_secondary(
                    &t,
                    strings::text(key!("parts-stock-cut")),
                ))
                .wrap(),
            );
        });
}
