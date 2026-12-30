// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's data at a glance: the card under the device browser's picture, on a device's row in the Devices
//! list (its tooltip) and behind Part details in Properties. Read only: the identity and technical data as rows, the
//! size with the part's outline drawn to scale beside a 35 mm rail, what it gives and where it comes from; under it its
//! documents, and under Part details Edit part… for a part the project holds.

use egui::{Align, Color32, Layout, RichText, Sense, Stroke, Ui, Vec2};
use ew_viewmodel::ew_api::AssetFormat;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::ew_api::part_fields::Group;
use ew_viewmodel::ew_api::window::CardDocument;
use ew_viewmodel::part_card::PartCardView;
use ew_viewmodel::shell::parts::documents::kind_word;
use ew_viewmodel::{count_key, key, strings};
use serde_json::json;

use crate::app::Event;
use crate::components::Tip as _;
use crate::components::{self, Kind};
use crate::icons::IconId;
use crate::theme::{self, Tokens};

/// The height of the outline's drawing, in points.
const OUTLINE_H: f32 = 72.0;
/// The comparison rail's height, 35 mm, in nanometres.
const RAIL_NM: f32 = 35_000_000.0;

/// One line of `text` in `font` and `colour`, wrapped; nothing for an empty text.
fn line(ui: &mut Ui, text: &str, font: &theme::TypeToken, colour: theme::Rgba) {
    if !text.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .font(theme::font(font))
                    .color(colour.color32()),
            )
            .wrap(),
        );
    }
}

/// The card's body: everything but the name, which the caller shows (`title` adds the manufacturer and number line).
pub fn body(ui: &mut Ui, t: &Tokens, view: &PartCardView, title: bool) {
    let words = &view.words;
    if title {
        line(ui, &words.title, &t.type_body_strong, t.text_primary);
        line(ui, &words.description, &t.type_small, t.text_secondary);
    }
    // The rows: the label in a column of 45 % of the card, the value beside it.
    let label_w = ui.available_width() * crate::theme::shares::PART_CARD_LABEL_SHARE;
    for (label, value) in &words.rows {
        ui.horizontal_top(|ui| {
            ui.allocate_ui(Vec2::new(label_w, 0.0), |ui| {
                ui.set_width(label_w);
                line(ui, label, &t.type_small, t.text_tertiary);
            });
            line(ui, value, &t.type_small, t.text_secondary);
        });
    }
    line(
        ui,
        strings::text(key!("card-size")),
        &t.type_small,
        t.text_tertiary,
    );
    match &view.card.size {
        Some(size) if size.width.is_some() && size.height.is_some() => {
            line(ui, &words.size, &t.type_small, t.text_secondary);
            outline(ui, t, size.width.unwrap_or(0), size.height.unwrap_or(0));
        }
        _ => line(
            ui,
            strings::text(key!("card-no-size")),
            &t.type_small,
            t.text_secondary,
        ),
    }
    if !words.gives.is_empty() {
        line(
            ui,
            strings::text(key!("card-gives")),
            &t.type_small,
            t.text_tertiary,
        );
        line(ui, &words.gives.join(" \u{b7} "), &t.type_small, t.text_secondary);
    }
    line(
        ui,
        strings::text(key!("card-from")),
        &t.type_small,
        t.text_tertiary,
    );
    line(ui, &words.source, &t.type_small, t.text_secondary);
}

/// The most documents a card lists; the others are counted.
const DOCUMENTS_SHOWN: usize = 5;

/// The icon of a document: a web address, a PDF or a picture.
pub(crate) fn document_icon(format: Option<AssetFormat>) -> IconId {
    match format {
        None => IconId::world,
        Some(AssetFormat::Pdf) => IconId::file_type_pdf,
        Some(_) => IconId::photo,
    }
}

/// The documents of part `part` as its card and the part dialog list them, read only (doc 07 §5.15): the heading, a line
/// per document (its icon, its title, which opens it, its kind at the right), at most [`DOCUMENTS_SHOWN`], then how many
/// more there are, on a card (`opens`) a link to the part in Parts. Nothing for a part without documents.
pub(crate) fn documents(
    ui: &mut Ui,
    t: &Tokens,
    (part, documents): (Uuid, &[CardDocument]),
    opens: bool,
    events: &mut Vec<Event>,
) {
    if documents.is_empty() {
        return;
    }
    let part = format!("id:{part}");
    ui.add_space(t.space_2);
    let heading = strings::text(strings::Key::run_time(Group::Documents.word()));
    line(ui, heading, &t.type_small, t.text_tertiary);
    for d in documents.iter().take(DOCUMENTS_SHOWN) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
            crate::icons::paint(
                ui.painter(),
                document_icon(d.format),
                rect,
                t.text_secondary.color32(),
                t.icon_stroke,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                line(ui, &kind_word(&d.kind), &t.type_small, t.text_secondary);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let title = RichText::new(&d.title)
                        .font(theme::font(&t.type_small))
                        .color(t.accent.color32());
                    let r = ui.add(egui::Label::new(title).truncate().sense(Sense::click()));
                    let name = d.title.clone();
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &name));
                    components::focus_ring(ui, &r, t.radius_sm);
                    let r = (r.on_hover_cursor(egui::CursorIcon::PointingHand))
                        .tip(d.url.as_deref().unwrap_or(&d.title));
                    if r.clicked() {
                        let open = json!({ "part": part, "document": d.number });
                        events.push(Event::Action("part.document_open", open));
                    }
                });
            });
        });
    }
    let more = documents.len().saturating_sub(DOCUMENTS_SHOWN);
    if more > 0 {
        let words = strings::format(key!("part-documents-more"), &[&more.to_string()]);
        if !opens {
            line(ui, &words, &t.type_small, t.text_secondary);
        } else if components::link(ui, egui::Link::new(words)).clicked() {
            events.push(Event::Action("parts.open", json!({ "part": part })));
        }
    }
}

/// Edit part… under the card of a part the project holds: opens it in Parts.
pub fn edit_button(ui: &mut Ui, view: &PartCardView, events: &mut Vec<Event>) {
    let edit = strings::text(key!("action-part-edit-card"));
    if view.card.held && components::button(ui, Kind::Secondary, edit, None, 0.0).clicked() {
        let part = format!("id:{}", view.card.part);
        events.push(Event::Action("parts.open", json!({ "part": part })));
    }
}

/// The part's front, `width` × `height` nanometres, drawn to scale over a 35 mm rail band, as it sits on a rail; the
/// scale fits the taller of the two into the drawing's height.
pub(crate) fn outline(ui: &mut Ui, t: &Tokens, width: i64, height: i64) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let avail = ui.available_width();
    let scale = (OUTLINE_H / h.max(RAIL_NM)).min(avail * 0.8 / w);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(avail, OUTLINE_H), egui::Sense::hover());
    let label = strings::text(key!("card-size-beside-rail"));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label));
    let painter = ui.painter_at(rect);
    let centre = rect.center();
    let rail = egui::Rect::from_center_size(centre, Vec2::new(avail, RAIL_NM * scale));
    painter.rect_filled(rail, 0.0, t.surface_sunken.color32());
    let part = egui::Rect::from_center_size(centre, Vec2::new(w * scale, h * scale));
    painter.rect_filled(part, 0.0, Color32::WHITE);
    painter.rect_stroke(
        part,
        0.0,
        Stroke::new(1.0, t.text_secondary.color32()),
        egui::StrokeKind::Inside,
    );
    response.tip(label);
}

/// A part's card as the hover card of `response` (a device's row, Part details): `card` gives a line of words over it
/// and the card, made only while the pointer is on the response. None stands over a dialog's backdrop, as no tooltip
/// of words does ([`components::under_backdrop`]).
pub(crate) fn hover(
    response: egui::Response,
    card: impl FnOnce() -> (Option<String>, Option<PartCardView>),
) -> egui::Response {
    if components::under_backdrop(&response) {
        return response;
    }
    response.on_hover_ui(|ui| {
        let (lead, view) = card();
        if let Some(words) = lead {
            ui.strong(words);
        }
        if let Some(view) = view {
            let t = theme::current(ui.ctx());
            body(ui, &t, &view, true);
            // A hover card takes no click: its documents are counted.
            let n = view.card.documents.len();
            if n > 0 {
                let words = strings::format_count(count_key!("part-documents-count"), n);
                line(ui, &words, &t.type_small, t.text_secondary);
            }
        }
    })
}
