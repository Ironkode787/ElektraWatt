// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editable table of a form ([`FormTable`]), Save as macro…'s value sets, in doc 16a §6.21's look without
//! the navigator grid's machinery: a sticky-free header (`size.table_header`, `color.surface.sunken`, the labels in
//! `type.small` SemiBold `color.text.secondary`), the named first column closed by the one vertical line
//! (`color.table.frozen_edge`), body rows `size.row` high with a 1-px `color.border.subtle` line under each, every cell
//! an inline field drawn in its editing look while it has the focus (`color.surface.panel`, a 1-px accent border,
//! `radius.sm`, inset 2 px), a remove button (`x`) at each row's end, and the table's add button under it ("Add value
//! set", [`FormTable::add_key`]). Columns
//! share the width the first column and the remove button leave, never under `size.table_column.min` or what their own
//! header needs; a table wider than the dialog scrolls sideways. Each edit is a view event; the shell keeps the table
//! (no preview, no command).
//!
//! **Accessibility.** A row is named by the table's own row word, its `form-table-row-<name>` text ("value set 2",
//! Copy pages…'s "text to change 2"), as its add button is: a cell field "`<column>`, `<row>`", the first
//! column's "`<first column>`, `<row>`", the remove button "Remove `<row>`".
//!
//! **Given rows** ([`FormTable::fixed`], the Cable form's wires): the first column is text, not a field, as wide as
//! its longest row (at most half the table, or all a table of ticks leaves), no row is added or removed, a column's
//! header is its name, and a cell field is named "`<column>`, `<first column>`". A row's text that is still wider is
//! cut at its column's end with "…", never painted under the next column.
//! A column of ticks ([`TICK`], Give location's devices) is a tick box per row, named as a cell field is, as wide as
//! its header's name or its tick. A column with a list ([`FormTable::lists`], Fluid settings…' locations) is a choice
//! list per row, its value shown by its words.

use egui::{RichText, Ui};
use ew_viewmodel::key;
use ew_viewmodel::shell::parts::var_type_word;
use ew_viewmodel::shell::{FormTable, NO_TICK, TICK, TICKED};
use ew_viewmodel::strings;

use crate::app::Event;
use crate::components::{self, Tip as _};
use crate::fields::kept_field;
use crate::icons::IconId;
use crate::theme::{self, Tokens, TypeToken};

/// The SemiBold cut of `type.small` (a header label, doc 16a §6.21).
fn small_strong(t: &Tokens) -> egui::FontId {
    theme::font(&TypeToken {
        semibold: true,
        ..t.type_small
    })
}

/// The width of each variable column: an equal share of `rest` (the width the first column and the remove button
/// leave), never under `min` or what its header needs (`needs`). What a wide header takes over the share comes off the
/// others. Where the headers need more than `rest` the table scrolls, and no column is narrower than the equal share.
fn column_widths(rest: f32, needs: &[f32], min: f32) -> Vec<f32> {
    let floors: Vec<f32> = needs.iter().map(|need| need.max(min)).collect();
    if floors.iter().sum::<f32>() > rest {
        let equal = (rest / floors.len().max(1) as f32).max(min);
        return floors.into_iter().map(|floor| floor.max(equal)).collect();
    }
    // From the widest down: a column that needs more than an equal share of what is left takes its need.
    let mut widest = floors.clone();
    widest.sort_by(|a, b| b.total_cmp(a));
    let (mut left, mut share) = (rest, min);
    for (i, floor) in widest.iter().enumerate() {
        let equal = left / (widest.len() - i) as f32;
        if *floor <= equal {
            share = equal;
            break;
        }
        left -= floor;
    }
    floors.into_iter().map(|floor| floor.max(share)).collect()
}

/// One cell field: frameless, `size.row` high, its editing look while focused. `true` when its text changed (`text`
/// then holds it).
fn cell(ui: &mut Ui, t: &Tokens, width: f32, text: &mut String, name: &str, hint: &str) -> bool {
    let (cell, _) = ui.allocate_exact_size(egui::vec2(width, t.size_row), egui::Sense::hover());
    // The editing fill goes under the text: its slot is taken before the field paints.
    let fill = ui.painter().add(egui::Shape::Noop);
    // The field is the cell less `space.4` at each side, exactly the row high, its text centred on the row (egui would
    // grow it to `interact_size.y` downwards), as the navigator grid's editor (doc 16a §6.21).
    let field = cell.shrink2(egui::vec2(t.space_4, 0.0));
    ui.spacing_mut().interact_size.y = field.height();
    let edit = kept_field(ui, text, |ui, e| {
        ui.place(
            field,
            e.frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(theme::font(&t.type_small))
                .text_color(t.text_primary.color32())
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(f32::INFINITY)
                .hint_text(RichText::new(hint).color(t.text_tertiary.color32())),
        )
    });
    if edit.has_focus() {
        let rect = cell.shrink(2.0);
        ui.painter().set(
            fill,
            egui::Shape::rect_filled(rect, theme::radius(t.radius_sm), t.surface_panel.color32()),
        );
        ui.painter().rect_stroke(
            rect,
            theme::radius(t.radius_sm),
            theme::stroke(t.border_width, t.accent),
            egui::StrokeKind::Inside,
        );
    }
    edit.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::TextInput, true, name);
        info.current_text_value = Some(text.clone());
        info
    });
    edit.changed()
}

/// One cell chosen from `list` (`(value, words)`): a choice list in the cell, its value shown by its words (the value
/// itself where the list lacks it), cut at the cell's end so that the columns after it keep their place, named as a
/// cell field is. The value picked, if one was.
fn list_cell(
    ui: &mut Ui,
    t: &Tokens,
    width: f32,
    (value, list): (&str, &[(String, String)]),
    id: (usize, usize),
    name: &str,
) -> Option<String> {
    let (cell, _) = ui.allocate_exact_size(egui::vec2(width, t.size_row), egui::Sense::hover());
    let field = cell.shrink2(egui::vec2(t.space_2, 0.0));
    let shown = list
        .iter()
        .find(|(v, _)| v == value)
        .map_or(value, |(_, words)| words.as_str());
    let mut picked = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
        ui.spacing_mut().interact_size.y = field.height();
        let combo = components::choice(
            ui,
            egui::ComboBox::from_id_salt(("form-table-list", id))
                .selected_text(RichText::new(shown).font(theme::font(&t.type_small)))
                .width(field.width())
                .truncate(),
            |ui| {
                for (v, words) in list {
                    if components::choice_row(ui, v == value, words).clicked() && v != value {
                        picked = Some(v.clone());
                    }
                }
            },
        );
        combo
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
    });
    picked
}

/// Paints `table` under a form's fields and pushes its edits; the row under the pointer, if any.
pub(crate) fn show(ui: &mut Ui, table: &FormTable, events: &mut Vec<Event>) -> Option<usize> {
    let t = components::tokens(ui);
    ui.add_space(t.space_4);
    ui.label(crate::components::body_strong(
        &t,
        strings::text(table.heading_key),
    ));
    if table.columns.is_empty() {
        ui.label(crate::components::small_secondary(
            &t,
            strings::text(key!("form-value-sets-none")),
        ));
        return None;
    }
    let mut hovered = None;
    let labels: Vec<String> = (table.columns.iter())
        .map(|(name, ty)| {
            if ty.is_empty() || ty == TICK {
                name.clone()
            } else {
                strings::format(key!("macro-value-label"), &[name, &var_type_word(ty)])
            }
        })
        .collect();
    // What a column needs for its header, with the cells' `space.4` at each side: no column is narrower, so that no
    // header runs into the next. A column of ticks holds its tick box too.
    let header_width = |label: &str, least: f32| {
        let width = ui
            .painter()
            .layout_no_wrap(label.to_owned(), small_strong(&t), t.text_secondary.color32())
            .size()
            .x;
        (width.max(least) + 2.0 * t.space_4).ceil()
    };
    let needs: Vec<f32> = (labels.iter().zip(&table.columns))
        .map(|(label, (_, ty))| header_width(label, if ty == TICK { t.size_row } else { 0.0 }))
        .collect();
    let key_need = header_width(strings::text(table.key_label), 0.0);
    // A table of ticks only (Drilling…'s surfaces) gives its tick columns their header's width and the first column the
    // rest, so that a row's long words do not run under a tick.
    let ticks_only = table.columns.iter().all(|(_, ty)| ty == TICK);
    let ticks: f32 = if ticks_only { needs.iter().sum() } else { 0.0 };
    // Given rows are text: the first column is as wide as its longest row, so that a long wire name does not run
    // into the next column (the Cable form's "J-E-206-N → -1X1:2/b"), up to half the table, or all the ticks leave.
    let typed = table.keys_typed();
    let key_width = if !typed {
        let font = theme::font(&t.type_small);
        let widest = table
            .rows
            .iter()
            .map(|row| {
                ui.painter()
                    .layout_no_wrap(row.key.clone(), font.clone(), t.text_primary.color32())
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let room = if ticks_only {
            ui.available_width() - ticks
        } else {
            ui.available_width() / 2.0
        };
        (widest + 2.0 * t.space_4).max(t.size_table_column).min(room)
    } else {
        // A first column chosen from a list is as wide as its longest words (Fluid settings…' "(location removed)"),
        // with the list's padding and arrow as egui lays them out, up to a third of the table.
        let font = theme::font(&t.type_small);
        let s = ui.spacing();
        let list_room = 2.0 * (t.space_2 + s.button_padding.x) + s.icon_spacing + s.icon_width;
        let widest = (table.lists.first().into_iter().flatten())
            .map(|(_, words)| {
                ui.painter()
                    .layout_no_wrap(words.clone(), font.clone(), t.text_primary.color32())
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        (widest + list_room)
            .max(t.size_table_column)
            .min(ui.available_width() / 3.0)
    };
    let key_width = key_width.max(key_need);
    let remove_width = if table.fixed {
        0.0
    } else {
        t.size_control_inline + t.space_2
    };
    let rest = if ticks_only && table.fixed {
        ticks
    } else {
        ui.available_width() - key_width - remove_width
    };
    // The one width of column `i`, its header's and its cells'.
    let widths = column_widths(rest, &needs, t.size_table_column_min);
    let total = key_width + widths.iter().sum::<f32>() + remove_width;
    egui::ScrollArea::horizontal()
        .id_salt("form-value-table")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            // The header.
            let (header, _) =
                ui.allocate_exact_size(egui::vec2(total, t.size_table_header), egui::Sense::hover());
            let painter = ui.painter_at(header);
            painter.rect_filled(header, egui::CornerRadius::ZERO, t.surface_sunken.color32());
            let font = small_strong(&t);
            let mut x = header.left();
            let headers = std::iter::once((strings::text(table.key_label), key_width))
                .chain(labels.iter().map(String::as_str).zip(widths.iter().copied()));
            for (label, w) in headers {
                painter.text(
                    egui::pos2(x + t.space_4, header.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    t.text_secondary.color32(),
                );
                x += w;
            }
            ui.painter().hline(
                header.x_range(),
                header.bottom() - 0.5,
                theme::stroke(1.0, t.border_subtle),
            );
            // The rows.
            let top = header.bottom();
            // A row of a table that adds rows by the table's own word and its number ("text to change 2").
            let row_key = format!("form-table-row-{}", table.name.replace('_', "-"));
            // The first column's hint while a cell is empty, where the table has one (Copy pages…'s old text).
            let key_hint = strings::lookup(&format!("form-table-hint-{}", table.name.replace('_', "-")))
                .unwrap_or_default();
            for (i, row) in table.rows.iter().enumerate() {
                let index = (i + 1).to_string();
                let row_words = strings::format(strings::Key::run_time(&row_key), &[&index]);
                let size = egui::vec2(total, t.size_row);
                let r = ui.allocate_ui_with_layout(
                    size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(size);
                        if !typed {
                            let (rect, response) = ui
                                .allocate_exact_size(egui::vec2(key_width, t.size_row), egui::Sense::hover());
                            // Greyed where it cannot be ticked.
                            let colour = if row.cells.iter().any(|c| c == NO_TICK) {
                                t.text_disabled.color32()
                            } else {
                                t.text_primary.color32()
                            };
                            // Cut at the column's end with "…", the whole text in the tooltip.
                            let mut job = egui::text::LayoutJob::single_section(
                                row.key.clone(),
                                egui::TextFormat::simple(theme::font(&t.type_small), colour),
                            );
                            job.wrap = egui::text::TextWrapping::truncate_at_width(
                                (key_width - 2.0 * t.space_4).max(0.0),
                            );
                            let galley = ui.painter().layout_job(job);
                            let cut = galley.elided;
                            ui.painter().galley(
                                egui::pos2(rect.left() + t.space_4, rect.center().y - galley.size().y / 2.0),
                                galley,
                                colour,
                            );
                            if cut {
                                response.on_hover_text(&row.key);
                            }
                        } else {
                            let mut key = row.key.clone();
                            // A row that is given is named by what stands in it; one added by the table's word.
                            let of_row = if table.fixed { &row.key } else { &row_words };
                            let name = strings::format(
                                key!("form-table-cell"),
                                &[strings::text(table.key_label), of_row],
                            );
                            if let Some(list) = table.lists.first().filter(|l| !l.is_empty()) {
                                if let Some(v) = list_cell(ui, &t, key_width, (&row.key, list), (i, 0), &name)
                                {
                                    events.push(Event::FormTableCell(i, None, v));
                                }
                            } else if cell(ui, &t, key_width, &mut key, &name, key_hint) {
                                events.push(Event::FormTableCell(i, None, key));
                            }
                        }
                        for (c, (((col, ty), value), width)) in table
                            .columns
                            .iter()
                            .zip(&row.cells)
                            .zip(widths.iter().copied())
                            .enumerate()
                        {
                            // A column of ticks (Give location's devices): a tick box named by its column and row.
                            if ty == TICK {
                                let (rect, _) = ui
                                    .allocate_exact_size(egui::vec2(width, t.size_row), egui::Sense::hover());
                                let mut on = value == TICKED;
                                let name = strings::format(key!("form-table-cell"), &[col, &row.key]);
                                // At the column's start, beside the row's name.
                                let field = egui::Rect::from_min_size(
                                    egui::pos2(rect.left() + t.space_4, rect.top()),
                                    egui::vec2(t.size_row, t.size_row),
                                );
                                // Placed, not put: the columns after it keep their place.
                                let can = value != NO_TICK;
                                let check = ui
                                    .add_enabled_ui(can, |ui| {
                                        ui.place(field, egui::Checkbox::without_text(&mut on))
                                    })
                                    .inner
                                    .disabled_tip((!can).then_some(row.key.as_str()));
                                check.widget_info(|| {
                                    egui::WidgetInfo::selected(egui::Role::CheckBox, can, on, &name)
                                });
                                if check.changed() {
                                    let text = if on { TICKED } else { "" };
                                    events.push(Event::FormTableCell(i, Some(c), text.to_owned()));
                                }
                                continue;
                            }
                            let mut text = value.clone();
                            let (name, hint) = if table.fixed {
                                (
                                    strings::format(key!("form-table-cell"), &[col, &row.key]),
                                    String::new(),
                                )
                            } else {
                                (
                                    strings::format(key!("form-table-cell"), &[col, &row_words]),
                                    var_type_word(ty),
                                )
                            };
                            if let Some(list) = table.lists.get(c + 1).filter(|l| !l.is_empty()) {
                                if let Some(v) = list_cell(ui, &t, width, (value, list), (i, c + 1), &name) {
                                    events.push(Event::FormTableCell(i, Some(c), v));
                                }
                            } else if cell(ui, &t, width, &mut text, &name, &hint) {
                                events.push(Event::FormTableCell(i, Some(c), text));
                            }
                        }
                        if !table.fixed {
                            ui.add_space(t.space_2);
                            let remove = strings::format(key!("form-table-row-remove"), &[&row_words]);
                            if components::icon_button(ui, IconId::x, &remove).clicked() {
                                events.push(Event::FormTableRemove(i));
                            }
                        }
                    },
                );
                let rect = r.response.rect;
                if ui.rect_contains_pointer(rect) {
                    hovered = Some(i);
                }
                ui.painter().hline(
                    egui::Rangef::new(rect.left(), rect.left() + total),
                    rect.bottom() - 0.5,
                    theme::stroke(1.0, t.border_subtle),
                );
            }
            // The first column's edge, the grid's one vertical line, from the header to the last row.
            let bottom = ui.min_rect().bottom();
            let edge = header.left() + key_width;
            ui.painter().vline(
                edge,
                egui::Rangef::new(header.top(), bottom.max(top)),
                theme::stroke(1.0, t.table_frozen_edge),
            );
        });
    if table.fixed {
        return hovered;
    }
    ui.add_space(t.space_2);
    if components::button_with_icon(
        ui,
        components::Kind::Subtle,
        Some(IconId::plus),
        strings::text(table.add_key),
        None,
        0.0,
    )
    .clicked()
    {
        events.push(Event::FormTableAdd);
    }
    hovered
}

#[cfg(test)]
mod tests {
    use super::column_widths;

    #[test]
    fn columns_share_the_rest_and_keep_their_minimum_and_their_headers_width() {
        assert_eq!(column_widths(300.0, &[0.0; 3], 80.0), [100.0; 3]);
        assert_eq!(column_widths(100.0, &[0.0; 3], 80.0), [80.0; 3]);
        assert_eq!(column_widths(100.0, &[], 80.0), [0.0; 0]);
        // A wide header takes its width off the others, and the table stays as wide as it was.
        assert_eq!(
            column_widths(300.0, &[50.0, 150.0, 50.0], 40.0),
            [75.0, 150.0, 75.0]
        );
        // Headers that need more than there is: each as wide as its own, and none under the equal share.
        assert_eq!(
            column_widths(180.0, &[150.0, 90.0, 30.0], 40.0),
            [150.0, 90.0, 60.0]
        );
    }
}
