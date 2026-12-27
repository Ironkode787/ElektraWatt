// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Text styles dialog's own content (doc 16 §3.7, doc 16a §6.12): one table of the project's text styles under the
//! headings of what they print, a row per style with its name and where it prints, its typeface, its height (typed, or
//! one of the standard heights), bold, a sample in the drawing's own face at twice its size on paper, and Reset; the quiet
//! note of a height under the readable minimum under the row's name. Every control dispatches a `text_styles.*`
//! action: one undo step each, shown on the open page at once.

use egui::{RichText, Ui};
use ew_viewmodel::ew_api::Typeface;
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::pages::text_styles::{
    GROUPS, STANDARD_HEIGHTS, TextStyleRow, TextStylesDialog, TypefaceLine, faces, group_words,
};
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::components::{self, Kind, Tip as _};
use crate::fields::TypedField;
use crate::theme;

/// Points per millimetre of em height of a sample: twice the size on paper on a 96-dpi screen, so that the smallest
/// styles stay readable on the page; every row keeps the proportion of its height to the others.
const PX_PER_MM: f32 = 2.0 * 96.0 / 25.4;

/// The largest sample, in points: a cover title keeps the row readable.
const MAX_SAMPLE: f32 = 44.0;

/// A text a style prints, as its sample: what a person sees in that style on a drawing, the words in the window's
/// language.
fn sample(key: &str) -> &'static str {
    match key {
        "tag.main" => "-1Q1",
        "data.small" => strings::text(key!("text-styles-sample-data")),
        "cp.small" => "13 14 A1",
        "pin" => "1 2 3",
        "xref.device" => "102.3 ∞",
        "marker" => "101 102",
        "terminal" => "1 2 3",
        "cover.title" | "cover.subtitle" | "section.subtitle" => {
            strings::text(key!("text-styles-sample-title"))
        }
        "section.id" => "A1",
        _ => strings::text(key!("text-styles-sample-text")),
    }
}

/// A line in `type.small`, `colour`, wrapped.
fn small(ui: &mut Ui, t: &theme::Tokens, text: &str, colour: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(text).font(theme::font(&t.type_small)).color(colour)).wrap());
}

/// The Text styles dialog's content.
pub(crate) fn text_styles(
    ui: &mut Ui,
    shell: &ShellModel,
    d: &TextStylesDialog,
    just_opened: bool,
    events: &mut Vec<Event>,
) {
    let t = components::tokens(ui);
    let rows = shell.text_style_rows();
    let writable = shell.is_writable();
    let mark = shell.height_mark();
    let line = shell.typeface_line();
    if let Some(line) = &line {
        typeface_line(ui, &t, line, writable, events);
    }
    // The samples of the Standard styles in the project's typeface, once egui has it.
    let typeface = line
        .and_then(|l| l.face)
        .and_then(|face| crate::fonts::typeface_family(ui.ctx(), face));
    // The table takes the room the window has: at 2560 × 1440 every style fits without scrolling, while smaller
    // windows keep the table inside the dialog frame without an outer scrollbar.
    let content_h = ui.ctx().content_rect().height();
    let room = (content_h * crate::theme::shares::TEXT_STYLES_HEIGHT_SHARE)
        .min((content_h - t.size_row * 12.5).max(t.size_row * 6.0));
    egui::ScrollArea::vertical()
        .max_height(room)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Compute the row's column widths once across every group so all controls and Reset align vertically
            // regardless of the language's Reset label width.
            let frame_pad = 2.0 * theme::margin_px(t.space_2) as f32;
            let row_w = (ui.available_width() - frame_pad).max(t.size_dialog_label * 2.0);
            let name_w = (row_w * crate::theme::shares::TEXT_STYLE_NAME_SHARE).max(t.size_dialog_label);
            let reset_text = strings::text(key!("text-styles-reset"));
            let reset_w = (components::text_width(ui, reset_text, theme::font(&t.type_body))
                + 2.0 * ui.spacing().button_padding.x
                + t.space_2)
                .ceil();
            for group in GROUPS {
                let in_group: Vec<&TextStyleRow> = rows.iter().filter(|r| r.group == group).collect();
                if in_group.is_empty() {
                    continue;
                }
                ui.add_space(t.space_3);
                ui.label(crate::components::body_strong(&t, group_words(group)));
                ui.separator();
                for row in in_group {
                    let focused = d.focus.as_deref() == Some(row.key.as_str());
                    let frame = egui::Frame::new()
                        .fill(if focused {
                            t.accent_subtle.color32()
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .corner_radius(theme::radius(t.radius_md))
                        .inner_margin(egui::Margin::symmetric(
                            theme::margin_px(t.space_2),
                            theme::margin_px(t.space_1),
                        ));
                    let shown = frame.show(ui, |ui| {
                        style_row(
                            ui,
                            shell,
                            &t,
                            row,
                            (row_w, name_w, reset_w),
                            (writable, typeface.as_ref(), mark),
                            events,
                        )
                    });
                    if focused && just_opened {
                        shown.response.scroll_to_me(Some(egui::Align::Center));
                    }
                }
            }
        });
    ui.add_space(t.space_2);
    small(
        ui,
        &t,
        strings::text(key!("text-styles-faces-note")),
        t.text_secondary.color32(),
    );
    small(
        ui,
        &t,
        &note_words(shell, d.note.as_ref()),
        t.text_primary.color32(),
    );
}

/// The line of a dialog's last change, `note`. It keeps its room while there is none, so that Close stands still, and is
/// empty beside a stop at a refused text, which says the reason with it.
pub(crate) fn note_words(shell: &ShellModel, note: Option<&strings::Kept>) -> String {
    note.filter(|_| shell.dialog_refusal().is_none())
        .and_then(strings::Kept::words)
        .unwrap_or_else(|| " ".to_owned())
}

/// The *Standard typeface* line (doc 09 §4.8): what prints the Standard typeface, Choose a font file… and Use Noto Sans,
/// and the note that the project carries the file.
fn typeface_line(
    ui: &mut Ui,
    t: &theme::Tokens,
    line: &TypefaceLine,
    writable: bool,
    events: &mut Vec<Event>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        ui.label(crate::components::body_strong(
            t,
            strings::text(key!("text-styles-typeface-title")),
        ));
        ui.label(RichText::new(&line.words).color(t.text_primary.color32()));
        let read_only = (!writable).then(|| strings::text(key!("reason-read-only")));
        let choose = components::button(
            ui,
            Kind::Secondary,
            strings::text(key!("text-styles-typeface-choose")),
            read_only,
            0.0,
        );
        if choose.clicked() {
            events.push(Event::Action("text_styles.typeface", json!({})));
        }
        let clear = components::button(
            ui,
            Kind::Subtle,
            strings::text(key!("text-styles-typeface-clear")),
            read_only.or_else(|| (!line.own).then(|| strings::text(key!("text-styles-typeface-standard")))),
            0.0,
        );
        if clear.clicked() {
            events.push(Event::Action("text_styles.typeface_clear", json!({})));
        }
    });
    small(
        ui,
        t,
        strings::text(key!("text-styles-typeface-note")),
        t.text_secondary.color32(),
    );
}

/// One style: its name and where it prints, its typeface, height, bold, sample and Reset; `typeface` is the egui family of the project's typeface, which the samples of the Standard styles are drawn in.
fn style_row(
    ui: &mut Ui,
    shell: &ShellModel,
    t: &theme::Tokens,
    row: &TextStyleRow,
    (row_w, name_width, reset_width): (f32, f32, f32),
    (writable, typeface, mark): (bool, Option<&egui::FontFamily>, strings::LengthOf),
    events: &mut Vec<Event>,
) {
    ui.set_width(row_w);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        let row_right = ui.cursor().left() + row_w;
        ui.allocate_ui_with_layout(
            egui::vec2(name_width, t.size_control),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(name_width);
                ui.set_max_width(name_width);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(&row.name).color(t.text_primary.color32()));
                small(ui, t, &row.prints, t.text_secondary.color32());
                if let Some(note) = &row.small {
                    small(ui, t, note, t.warning.color32());
                }
            },
        );
        // A read-only project greys the row's controls and says why.
        let controls = ui.add_enabled_ui(writable, |ui| {
            face_combo(ui, t, row, events);
            height_field(ui, shell, t, row, mark, events);
            bold_toggle(ui, row, events);
        });
        controls
            .response
            .disabled_tip((!writable).then(|| strings::text(key!("reason-read-only"))));
        // The sample in proportion to its size on paper, capped for the largest styles.
        let em_mm = row.em.0 as f32 / 1_000_000.0;
        let size = (em_mm * PX_PER_MM).clamp(4.0, MAX_SAMPLE);
        let sample_width = (row_right - ui.cursor().left() - reset_width - t.space_3).max(60.0);
        ui.allocate_ui_with_layout(
            egui::vec2(sample_width, t.size_control),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(sample_width);
                ui.set_max_width(sample_width);
                ui.add(
                    egui::Label::new(
                        RichText::new(sample(&row.key))
                            .font(egui::FontId::new(
                                size,
                                match (typeface, &row.face) {
                                    (Some(family), Typeface::Standard | Typeface::Unknown(_)) => {
                                        family.clone()
                                    }
                                    _ => crate::fonts::drawing_family(&row.face, row.bold),
                                },
                            ))
                            .color(t.text_primary.color32()),
                    )
                    .truncate(),
                );
            },
        );
        let reset = components::button(
            ui,
            Kind::Subtle,
            strings::text(key!("text-styles-reset")),
            (!writable)
                .then(|| strings::text(key!("reason-read-only")))
                .or_else(|| (!row.changed).then(|| strings::text(key!("text-styles-reset-new")))),
            reset_width,
        )
        .tip(strings::text(key!("text-styles-reset-tip")));
        if reset.clicked() {
            events.push(Event::Action("text_styles.reset", json!({ "style": row.key })));
        }
    });
}

/// The typeface list of a row.
/// A row's Bold toggle: a face without a bold cut greys it and says why.
fn bold_toggle(ui: &mut Ui, row: &TextStyleRow, events: &mut Vec<Event>) {
    let bold_reason = row.bold_reason();
    let bold = ui
        .add_enabled(
            bold_reason.is_none(),
            egui::Button::selectable(
                row.bold,
                RichText::new(strings::text(key!("text-styles-bold-letter"))).strong(),
            ),
        )
        .tip(strings::text(key!("text-styles-bold")))
        .disabled_tip(bold_reason.map(strings::text));
    if bold.clicked() {
        events.push(Event::Action(
            "text_styles.set",
            json!({ "style": row.key, "bold": !row.bold }),
        ));
    }
}

fn face_combo(ui: &mut Ui, t: &theme::Tokens, row: &TextStyleRow, events: &mut Vec<Event>) {
    let list = faces();
    let shown = list
        .iter()
        .find(|(f, _)| *f == row.face)
        .map_or("", |(_, w)| w.as_str());
    let combo = crate::components::choice(
        ui,
        egui::ComboBox::from_id_salt(("text-style-face", &row.key))
            .selected_text(shown)
            .width(t.size_dialog_label * 0.9),
        |ui| {
            for (face, words) in &list {
                if crate::components::choice_row(ui, *face == row.face, words.as_str()).clicked()
                    && *face != row.face
                {
                    events.push(Event::Action(
                        "text_styles.set",
                        json!({ "style": row.key, "face": face.word() }),
                    ));
                }
            }
        },
    );
    combo.response.tip(strings::text(key!("text-styles-typeface")));
}

/// The height of a row: a typed field, and the standard heights beside it,
/// in the project's mark `mark` as the row's height.
fn height_field(
    ui: &mut Ui,
    shell: &ShellModel,
    t: &theme::Tokens,
    row: &TextStyleRow,
    mark: strings::LengthOf,
    events: &mut Vec<Event>,
) {
    let field = Field::StyleHeight {
        style: row.key.clone(),
    };
    let label = strings::text(key!("text-styles-height"));
    let name = format!("{}: {}", strings::text(key!("field-word-h")), row.name);
    TypedField::new(field, &name, &row.height)
        .said(true)
        .show(ui, shell, events, |ui, e| {
            ui.add(
                e.desired_width(t.size_control * 2.2)
                    .min_size(egui::vec2(0.0, t.size_control)),
            )
        })
        .tip(label);
    ui.label(RichText::new(strings::text(key!("choice-mm"))).color(t.text_secondary.color32()));
    let menu = crate::components::choice(
        ui,
        egui::ComboBox::from_id_salt(("text-style-heights", &row.key))
            .selected_text("")
            .width(t.size_control),
        |ui| {
            for h in STANDARD_HEIGHTS {
                let words = format!("{} mm", strings::mm_number(h, mark));
                let on = row.height == strings::mm_number(h, mark);
                if crate::components::choice_row(ui, on, words).clicked() && !on {
                    events.push(Event::Action(
                        "text_styles.set",
                        json!({ "style": row.key, "height": h }),
                    ));
                }
            }
        },
    );
    menu.response
        .tip(strings::text(key!("text-styles-standard-heights")));
}
