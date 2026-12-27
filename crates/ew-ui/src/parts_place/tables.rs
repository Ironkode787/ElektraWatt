// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A declared table of the sheet of Parts (doc 07 §5.4): Comes with, Also sold as, the doors, the holes; its rows as
//! cells by their value types, a row made in passing where the table names parts (New part… of Comes with).

use egui::{RichText, Ui, vec2};
use ew_viewmodel::shell::parts::parts_place::table_add_word;
use ew_viewmodel::shell::parts_place_state::sheet_words;
use ew_viewmodel::{key, strings};
use serde_json::json;

use super::{named_edit, says_yes};
use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::kept_field;
use crate::theme;

/// The table Ports, whose cells depend on what each port is (doc 11 §2.8 rule 25).
const PORTS: &str = "sections.fluid.ports";

/// The widths of a compact table's cells (Comes with): its part numbers, choices and counts at this share of a sheet
/// table's, so its columns, its Choose… and New part… and its remove button fit the middle column.
pub(super) const COMPACT_CELLS: f32 = 0.65;

/// The cell width scale for Comes with: compact below [`super::WIDE`], full at 2560 × 1440.
fn accessories_scale(window_width: f32) -> f32 {
    if window_width >= super::WIDE {
        1.0
    } else {
        COMPACT_CELLS
    }
}

/// The scale for an enum cell in Comes with: keeps `base` below [`super::WIDE`], grows at 2560 × 1440 when a choice text exceeds `base`.
fn enum_scale(window_width: f32, base: f32, full_cell: f32, text_need: f32) -> f32 {
    if window_width >= super::WIDE && full_cell > 0.0 {
        (text_need / full_cell).max(base)
    } else {
        base
    }
}

/// The controls a free-text cell is wide in a sheet table, where its table has the room.
const TEXT_CONTROLS: f32 = 7.0;

/// The controls a table cell of value type `ty` is wide: a choice five, a check box one, a number three; `None` for
/// free text, which gives way where its table has not the room.
fn controls(ty: &ew_viewmodel::ew_api::output::FieldType) -> Option<f32> {
    use ew_viewmodel::ew_api::output::FieldType;
    match ty.inner() {
        FieldType::Enum { .. } => Some(5.0),
        FieldType::Bool => Some(1.0),
        FieldType::Dec3 | FieldType::Int { .. } | FieldType::Nm => Some(3.0),
        _ => None,
    }
}

/// The shares a free-text cell of column `member` takes of the room its table's texts divide: a description, a sentence
/// among names and numbers, two.
fn text_shares(member: &str) -> f32 {
    if member == "description" { 2.0 } else { 1.0 }
}

/// The width of a table cell of value type `ty` at `scale` of a sheet table's: [`controls`], a text seven.
pub(super) fn cell_width(
    t: &crate::theme::Tokens,
    ty: &ew_viewmodel::ew_api::output::FieldType,
    scale: f32,
) -> f32 {
    t.size_control * controls(ty).unwrap_or(TEXT_CONTROLS) * scale
}

/// One cell of a declared table, by its value type: a choice, a check box or a text field, named `name` for AccessKit,
/// its width at `scale` of a sheet table's; `mixed` the greyed word of a cell whose pins differ,
/// which typing replaces. The cell's response.
pub(super) fn table_cell_scaled(
    ui: &mut Ui,
    field: &str,
    name: &str,
    ty: &ew_viewmodel::ew_api::output::FieldType,
    (text, drawn): (&str, Option<&str>),
    (scale, mixed): (f32, Option<&str>),
    events: &mut Vec<Event>,
) -> egui::Response {
    use ew_viewmodel::ew_api::output::FieldType;
    let t = theme::current(ui.ctx());
    match ty.inner() {
        FieldType::Enum { options } => {
            let mut picked = None;
            let choices: Vec<String> = ty
                .is_optional()
                .then(String::new)
                .into_iter()
                .chain(options.iter().cloned())
                .collect();
            let face = field.ends_with(".face");
            let words = |w: &str| {
                if w.is_empty() && face {
                    strings::text(key!("part-face-drawing")).to_owned()
                } else if w.is_empty() {
                    "\u{2014}".to_owned()
                } else {
                    strings::field_choice_text("part", field, w)
                }
            };
            let selected = match (mixed, drawn.filter(|d| text.is_empty() && !d.is_empty())) {
                (Some(m), _) => RichText::new(m).italics().color(t.text_disabled.color32()),
                (None, Some(d)) if !face => RichText::new(words(d)).color(t.text_disabled.color32()),
                (None, Some(d)) => RichText::new(strings::format(key!("part-face-drawn"), &[&words(d)]))
                    .color(t.text_secondary.color32()),
                (None, None) => RichText::new(words(text)),
            };
            // The choice keeps its column's width (the last column's, what the table leaves): a longer text is cut
            // with "…" and whole in its tooltip (doc 16a §6.27).
            let shown = selected.text().to_owned();
            let r = crate::components::choice(
                ui,
                egui::ComboBox::from_id_salt(field)
                    .selected_text(selected)
                    .width(cell_width(&t, ty, scale))
                    .truncate(),
                |ui| {
                    for c in &choices {
                        if crate::components::choice_row(ui, c == text, words(c)).clicked() {
                            picked = Some(c.clone());
                        }
                    }
                },
            )
            .response;
            let s = ui.spacing();
            let room = r.rect.width() - s.icon_width - s.icon_spacing - 2.0 * s.button_padding.x;
            let r = if crate::components::text_width(ui, &shown, theme::font(&t.type_body)) > room {
                r.tip(shown)
            } else {
                r
            };
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
            if let Some(c) = picked.filter(|c| c != text) {
                events.push(Event::Action(
                    "parts.field",
                    json!({ "field": field, "value": c }),
                ));
            }
            crate::parts_sheet::cell(ui, field, &r);
            r
        }
        FieldType::Bool => {
            let mut on = says_yes(text);
            let r = ui.checkbox(&mut on, "").on_hover_text(name);
            if r.changed() {
                events.push(Event::Action(
                    "parts.field",
                    json!({ "field": field, "value": on.to_string() }),
                ));
            }
            crate::parts_sheet::cell(ui, field, &r);
            r
        }
        _ => {
            let width = cell_width(&t, ty, scale);
            let mut value = text.to_owned();
            let hint = RichText::new(mixed.unwrap_or_default())
                .italics()
                .color(t.text_disabled.color32());
            let r = kept_field(ui, &mut value, |ui, e| {
                ui.add_sized(vec2(width, t.size_row), e.hint_text(hint))
            });
            r.widget_info(|| named_edit(text, &value, name));
            if r.changed() {
                events.push(Event::Action(
                    "parts.field",
                    json!({ "field": field, "value": value }),
                ));
            }
            // A text longer than its field shows is whole in its tooltip (doc 16a §6.27).
            let room = r.rect.width() - 2.0 * ui.spacing().button_padding.x;
            let r = if crate::components::text_width(ui, &value, theme::font(&t.type_body)) > room {
                r.tip(value)
            } else {
                r
            };
            crate::parts_sheet::cell(ui, field, &r);
            r
        }
    }
}

/// The head of column `member` of table `path`: its word, with the unit its numbers are given in (`Takes from (mm²)`).
pub(super) fn column_head(path: &str, member: &str) -> String {
    let field = format!("{path}[].{member}");
    let word = ew_viewmodel::shell::parts_place_state::field_label(&field);
    match ew_viewmodel::ew_api::unit_of(&field) {
        Some(unit) => strings::format(key!("parts-column-unit"), &[&word, unit]),
        None => word,
    }
}

/// One declared table of the open part: the item's members as columns (the key column first, read-only), a cell per
/// member by its value type, beside a cell that names another part the parts it can name to choose from, a remove
/// button per row and the Add button where rows are added here, and the table's first message under it.
pub(super) fn declared_table(
    ui: &mut Ui,
    open: &ew_viewmodel::shell::parts_place_state::OpenSheet,
    table: &ew_viewmodel::ew_api::DraftTable,
    editable: bool,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    let header = |c: &str| column_head(table.path, c);
    // The columns the part's kind shows, by their index among the table's.
    let shown: Vec<bool> = (table.columns.iter())
        .map(|(member, _)| open.sheet.shows_column(table.path, member))
        .collect();
    let small_secondary = |text: String| {
        RichText::new(text)
            .font(theme::font(&t.type_small))
            .color(t.text_secondary.color32())
    };
    if table.rows.is_empty() {
        ui.label(RichText::new(strings::text(key!("part-table-empty"))).color(t.text_secondary.color32()));
    } else {
        let scale = if table.path == "accessories" {
            accessories_scale(ui.ctx().content_rect().width())
        } else {
            1.0
        };
        let spacing = if table.path == "accessories" {
            vec2(t.space_2, t.space_2)
        } else {
            vec2(t.space_3, t.space_2)
        };
        // Compute text column width deterministically in a single pass so the layout converges in 1 frame
        // without temp-data feedback oscillation or extra repaints.
        let full = t.size_control * TEXT_CONTROLS * scale;
        let room = ui.available_width();
        let measure = |text: &str, font: egui::FontId| -> f32 {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, theme::NONE)
                .size()
                .x
        };
        let key_w = table.key.map_or(0.0, |k| {
            let hw = measure(&header(k), theme::font(&t.type_small));
            table
                .keys
                .iter()
                .map(|s| measure(s, theme::font(&t.type_body_strong)))
                .fold(hw, f32::max)
        });
        let picker_w = measure(strings::text(key!("parts-choose")), theme::font(&t.type_body))
            + 2.0 * t.space_2
            + t.icon_sm
            + ui.spacing().item_spacing.x;
        let mut fixed = key_w;
        let window_w = ui.ctx().content_rect().width();
        let enum_pad = {
            let s = ui.spacing();
            s.icon_width.max(t.icon_sm) + s.icon_spacing + 2.0 * s.button_padding.x
        };
        let body_font = theme::font(&t.type_body);
        // The texts' columns: the shares of each and how wide its head is.
        let mut texts: Vec<(f32, f32)> = Vec::new();
        let mut col_enum_scale: Vec<f32> = vec![scale; table.columns.len()];
        for ((c, (member, ty)), _) in table.columns.iter().enumerate().zip(&shown).filter(|(_, s)| **s) {
            let hw = measure(&header(member), theme::font(&t.type_small));
            if controls(ty).is_some() {
                if table.path == "accessories"
                    && matches!(ty.inner(), ew_viewmodel::ew_api::output::FieldType::Enum { .. })
                {
                    let need = table
                        .rows
                        .iter()
                        .filter_map(|r| r.get(c))
                        .filter(|raw| !raw.is_empty())
                        .map(|raw| {
                            let field = format!("{}[0].{member}", table.path);
                            let words = strings::field_choice_text("part", &field, raw);
                            measure(&words, body_font.clone()) + enum_pad
                        })
                        .fold(0.0_f32, f32::max);
                    col_enum_scale[c] = enum_scale(window_w, scale, cell_width(&t, ty, 1.0), need);
                }
                fixed += cell_width(&t, ty, col_enum_scale[c]).max(hw);
            } else {
                texts.push((text_shares(member), hw));
                if editable
                    && !table.rows.is_empty()
                    && !open.offers(&format!("{}[].{member}", table.path)).is_empty()
                {
                    fixed += picker_w;
                }
            }
        }
        if editable && table.path == "accessories" {
            fixed += measure(
                strings::text(key!("parts-new-accessory")),
                theme::font(&t.type_body),
            ) + 2.0 * ui.spacing().button_padding.x;
        }
        if editable && table.key.is_none() {
            fixed += measure("\u{d7}", theme::font(&t.type_body)) + 2.0 * ui.spacing().button_padding.x;
        }
        let grid_cols = usize::from(table.key.is_some())
            + shown.iter().filter(|s| **s).count()
            + usize::from(editable && table.path == "accessories")
            + usize::from(editable && table.key.is_none());
        fixed += spacing.x * grid_cols.saturating_sub(1) as f32;
        let share = |fixed: f32, texts: &[(f32, f32)]| {
            let shares: f32 = texts.iter().map(|(n, _)| n).sum();
            ((room - fixed) / shares.max(1.0)).clamp((t.size_control * 2.0).min(full), full)
        };
        // A column is as wide as its head at least; the others divide what is left.
        let first = share(fixed, &texts);
        let (wide, rest): (Vec<_>, Vec<_>) = texts.into_iter().partition(|(n, head)| *head > first * n);
        let text_width = share(fixed + wide.iter().map(|(_, head)| head).sum::<f32>(), &rest);
        let scales: Vec<f32> = (table.columns.iter())
            .enumerate()
            .map(|(c, (member, ty))| match controls(ty) {
                Some(_) => col_enum_scale[c],
                None => {
                    let head = measure(&header(member), theme::font(&t.type_small));
                    (text_shares(member) * text_width).max(head) / (t.size_control * TEXT_CONTROLS)
                }
            })
            .collect();
        let ports = table.path == PORTS;
        egui::Grid::new(("part-table", table.path))
            .num_columns(table.columns.len() + 3)
            .spacing(spacing)
            .striped(true)
            .show(ui, |ui| {
                if let Some(k) = table.key {
                    ui.label(small_secondary(header(k)));
                }
                for ((c, _), _) in table.columns.iter().zip(&shown).filter(|(_, s)| **s) {
                    let head = ui.label(small_secondary(header(c)));
                    if ports && *c == "connection" {
                        head.tip(strings::text(key!("part-help-connection")));
                    } else if let Some(said) = sheet_words(&format!("{}[].{c}", table.path)) {
                        head.on_hover_text(said);
                    }
                }
                ui.end_row();
                for (i, cells) in table.rows.iter().enumerate() {
                    if table.key.is_some() {
                        let key_text = table.keys.get(i).map_or("", String::as_str);
                        ui.label(RichText::new(key_text).font(theme::font(&t.type_body_strong)));
                    }
                    for (c, ((member, ty), _)) in table.columns.iter().zip(cells).enumerate() {
                        if !shown[c] {
                            continue;
                        }
                        let text = &*open.sheet.shown_cell(table, i, c, super::window_comma());
                        let field = format!("{}[{i}].{member}", table.path);
                        let name = format!("{} {}", header(member), i + 1);
                        if editable && !open.offers(&field).is_empty() {
                            // A cell that names another part: typed by its number, or chosen among those it names.
                            ui.horizontal(|ui| {
                                let r =
                                    table_cell_scaled(ui, &field, &name, ty, (text, None), (scales[c], None), events);
                                if c == 0 {
                                    super::focus_added_row(&r, table.path, i);
                                }
                                super::part_picker(
                                    ui,
                                    open,
                                    (&field, &name),
                                    strings::text(key!("parts-choose")),
                                    events,
                                );
                            });
                        } else if editable && (!ports || open.sheet.port_cell_applies(i, member)) {
                            // What a port is, while its part does not say it, reads greyed from its sizes.
                            let read = (ports && *member == "connection")
                                .then(|| open.sheet.port_read_as(i))
                                .flatten();
                            let read = read.as_deref();
                            let r =
                                table_cell_scaled(ui, &field, &name, ty, (text, read), (scales[c], None), events);
                            if c == 0 {
                                super::focus_added_row(&r, table.path, i);
                            }
                        } else {
                            // A choice reads in its words.
                            let words = match ty.inner() {
                                ew_viewmodel::ew_api::output::FieldType::Enum { .. } if !text.is_empty() => {
                                    strings::field_choice_text("part", &field, text)
                                }
                                ew_viewmodel::ew_api::output::FieldType::Bool if !text.is_empty() => {
                                    super::bool_words(text).unwrap_or(text).to_owned()
                                }
                                // A size that does not apply to what the port is: a dash, or what it holds.
                                _ if ports && editable && text.is_empty() => "\u{2014}".to_owned(),
                                _ => text.to_owned(),
                            };
                            let colour = if editable {
                                t.text_disabled
                            } else {
                                t.text_secondary
                            };
                            ui.label(RichText::new(words).color(colour.color32()));
                        }
                    }
                    // A part it comes with made in passing (doc 07 §5.5), as a cabinet's plate is: Save returns to
                    // this row with it named.
                    if editable && table.path == "accessories" {
                        let new = strings::text(key!("parts-new-accessory"));
                        if ui.small_button(new).clicked() {
                            events.push(Event::Action(
                                "parts.new",
                                json!({ "start": "accessory", "for_field": format!("accessories[{i}].part") }),
                            ));
                        }
                    }
                    if editable && table.key.is_none() {
                        let remove = strings::format(key!("part-table-remove"), &[&(i + 1).to_string()]);
                        if ui.small_button("\u{d7}").on_hover_text(&remove).clicked() {
                            events.push(Event::Action(
                                "parts.row",
                                json!({ "table": table.path, "remove": i + 1 }),
                            ));
                        }
                    }
                    ui.end_row();
                }
            });
    }
    if table.path == PORTS {
        for line in open.sheet.ports_that_go_in() {
            ui.add(egui::Label::new(small_secondary(strings::render(&line))).wrap());
        }
    }
    crate::parts_sheet::message_line(ui, open.table_says(table.path).as_ref());
    if editable
        && table.key.is_none()
        && let Some(add) = table_add_word(table.path)
    {
        ui.add_space(t.space_2);
        if ui.button(format!("+ {add}")).clicked() {
            events.push(Event::Action("parts.row", json!({ "table": table.path })));
            super::ask_added_row(ui.ctx(), table.path, table.rows.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{COMPACT_CELLS, accessories_scale};

    #[test]
    fn accessories_use_full_width_at_2560() {
        assert_eq!(accessories_scale(1920.0), COMPACT_CELLS);
        assert_eq!(accessories_scale(2560.0), 1.0);
    }

    #[test]
    fn accessories_enum_grows_for_long_dutch_choice_at_2560() {
        assert_eq!(
            super::enum_scale(1920.0, COMPACT_CELLS, 140.0, 170.0),
            COMPACT_CELLS
        );
        assert_eq!(super::enum_scale(2560.0, 1.0, 140.0, 120.0), 1.0);
        assert!(super::enum_scale(2560.0, 1.0, 140.0, 170.0) * 140.0 >= 170.0);
    }
}
