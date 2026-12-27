// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet's tables of a part's pins (doc 07 §5.4): a terminal's levels with their clamps (picture v4), and
//! Connections, the pins' clamps with the pins of the same clamp on one row.

use egui::{RichText, Sense, Ui, vec2};
use ew_viewmodel::{count_key, key, strings};
use serde_json::json;

use crate::app::Event;
use crate::components;
use crate::components::Tip as _;
use crate::icons::IconId;
use crate::theme;

/// On the schematic of a terminal (doc 07 §5.4, picture v4): how many levels, then a row per level from the top, its
/// left and right clamp and that the two are joined inside. The levels make the terminal's pins, each at its level.
pub(super) fn levels_section(
    ui: &mut Ui,
    d: &ew_viewmodel::ew_api::PartSheet,
    editable: bool,
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::ew_api::part_pieces::MOST_LEVELS;
    let t = theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        crate::parts_sheet::label(ui, strings::text(key!("parts-levels")), None);
        ui.add_space(t.space_3);
        ui.spacing_mut().item_spacing.x = t.space_1;
        for n in 1..=MOST_LEVELS {
            let r = ui
                .add_enabled(
                    editable,
                    egui::Button::selectable(d.levels.len() == n, n.to_string()),
                )
                .disabled_tip((!editable).then(|| strings::text(key!("reason-part-not-yours"))));
            let name = strings::format(key!("parts-levels-n"), &[&n.to_string()]);
            r.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, editable, d.levels.len() == n, &name)
            });
            if r.clicked() {
                events.push(Event::Action(
                    "parts.field",
                    json!({ "field": "levels", "value": n.to_string() }),
                ));
            }
        }
    });
    ui.add_space(t.space_2);
    egui::Grid::new("part-levels")
        .num_columns(5)
        .spacing(vec2(t.space_3, t.space_2))
        .show(ui, |ui| {
            super::table_header(ui, strings::text(key!("parts-level")));
            ui.label("");
            super::table_header(ui, strings::text(key!("parts-level-side-1")));
            ui.label("");
            super::table_header(ui, strings::text(key!("parts-level-side-2")));
            ui.end_row();
            // Level 1 (the upper deck) first, then Level 2 and Level 3 below it, as the terminal stands and as the
            // wire list's and terminal diagram's deck note reads them; a level's clamps by their side's letter (doc 08
            // §6.3), text and not cells: there is nothing to name. The line joins the two clamps, which it passes
            // through.
            let decks = [
                key!("parts-level-deck-upper"),
                key!("parts-level-deck-lower"),
                key!("parts-level-deck-bottom"),
            ];
            for (i, row) in d.levels.iter().enumerate() {
                ui.label((i + 1).to_string());
                let deck = decks.get(i).map_or("", |k| strings::text(*k));
                ui.label(components::small_secondary(&t, deck));
                ui.label(row.letters(false));
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, t.size_control), Sense::hover());
                ui.painter().hline(
                    rect.x_range(),
                    rect.center().y,
                    theme::stroke(t.border_width, t.text_secondary),
                );
                ui.label(row.letters(true));
                ui.end_row();
            }
        });
    ui.add_space(t.space_1);
    ui.add(
        egui::Label::new(components::small_secondary(
            &t,
            strings::text(key!("parts-levels-note")),
        ))
        .wrap(),
    );
}

/// The widths of Connection points' cells at this share of a sheet table's: seven columns beside the pins end inside the
/// sheet at 1920 × 1080 in every language (doc 16a §6.27), its numbers a count of wires or a cross-section ("2", "2.5").
const CELLS: f32 = 0.8;

/// The text a Connection points cell displays for width checking, including a drawn face when its own text is empty.
fn cell_display_text(
    field: &str,
    member: &str,
    ty: &ew_viewmodel::ew_api::output::FieldType,
    raw: &str,
    drawn: Option<&str>,
) -> String {
    match ty.inner() {
        ew_viewmodel::ew_api::output::FieldType::Enum { .. } => {
            if !raw.is_empty() {
                strings::field_choice_text("part", field, raw)
            } else if member == "face"
                && let Some(face) = drawn.filter(|f| !f.is_empty())
            {
                let words = strings::field_choice_text("part", field, face);
                strings::format(key!("part-face-drawn"), &[&words])
            } else {
                String::new()
            }
        }
        _ => raw.to_owned(),
    }
}

/// The cell width scale for Connection points: `CELLS` below [`super::WIDE`] or when every cell fits; full at 2560 × 1440 when a cell would be cut.
fn cells_scale(window_width: f32, cut: bool) -> f32 {
    if window_width >= super::WIDE && cut {
        1.0
    } else {
        CELLS
    }
}

/// Connection points (doc 07 §5.4, picture P1): the All row, whose value typed is every pin's, then a row per piece, per
/// level, per pin of a box or per kind of a PLC card's pins, in On the schematic's order (`1/L1 – 2/T1 Contact, normally
/// open`); a value typed on a row is every one of its pins', a cell whose pins differ reads "mixed", and a row opened
/// shows its pins one by one, each changed on its own. The rows are the pieces', not the values': nothing typed moves
/// a pin to another row.
pub(super) fn connections_table(
    ui: &mut Ui,
    d: &ew_viewmodel::ew_api::PartSheet,
    table: &ew_viewmodel::ew_api::DraftTable,
    editable: bool,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    let header = |c: &str| super::tables::column_head(table.path, c);
    if table.rows.is_empty() {
        // No pin yet: where pins come from, and the way there for a part drawn as pieces.
        let none = if d.drawn_as_pieces() {
            key!("parts-connections-none")
        } else {
            key!("parts-connections-none-box")
        };
        ui.add(egui::Label::new(RichText::new(strings::text(none)).color(t.text_secondary.color32())).wrap());
        if editable
            && d.drawn_as_pieces()
            && crate::components::link(
                ui,
                egui::Link::new(strings::text(key!("parts-connections-name-pins"))),
            )
            .clicked()
        {
            super::symbols::ask_first_empty_pin(ui.ctx());
        }
        return;
    }
    let groups = d.connection_groups();
    if groups.is_empty() {
        // Every pin a port (a cylinder's A and B): nothing here takes a value.
        ui.add(
            egui::Label::new(
                RichText::new(strings::text(key!("parts-connections-ports-only")))
                    .color(t.text_secondary.color32()),
            )
            .wrap(),
        );
        return;
    }
    let mixed = strings::text(key!("parts-many-mixed"));
    // The text of column `c` over `rows`: theirs where they agree, else none (the cell reads mixed).
    let shared = |rows: &[usize], c: usize| -> Option<&str> {
        let mut texts = rows
            .iter()
            .filter_map(|i| table.rows.get(*i).and_then(|r| r.get(c)));
        let first = texts.next()?;
        texts.all(|x| x == first).then_some(first.as_str())
    };
    let key_text = |i: usize| table.keys.get(i).map_or("", String::as_str);
    // The pins' column is as wide as its head and the All row need on one line, no wider: a row's long list of pins
    // ("A1, A2, 1/L1, …") elides in it, whole in its tooltip, and what the row is stands on a line of its own under it.
    // A column is as wide as its cells, or its head's longest word: a head wraps ("Takes from / (mm²)"), as a line
    // breaks, at a space or after a dash ("Twin- / adereindhuls").
    let small = theme::font(&t.type_small);
    let strong = theme::font(&t.type_body_strong);
    let body = theme::font(&t.type_body);
    let window_w = ui.ctx().content_rect().width();
    let spacing = ui.spacing();
    let col_scales: Vec<f32> = table
        .columns
        .iter()
        .enumerate()
        .map(|(c, (member, ty))| {
            let base = super::tables::cell_width(&t, ty, CELLS);
            let pad = match ty.inner() {
                ew_viewmodel::ew_api::output::FieldType::Enum { .. } => {
                    spacing.icon_width + spacing.icon_spacing + 2.0 * spacing.button_padding.x
                }
                _ => 2.0 * spacing.button_padding.x,
            };
            let cut = (0..table.rows.len()).any(|r| {
                let raw = table.rows[r].get(c).map_or("", String::as_str);
                let field = format!("{}[{r}].{member}", table.path);
                let drawn = (*member == "face")
                    .then(|| d.drawn_faces.get(r).map(String::as_str))
                    .flatten();
                let text = cell_display_text(&field, member, ty, raw, drawn);
                !text.is_empty() && components::text_width(ui, &text, body.clone()) > base - pad
            });
            cells_scale(window_w, cut)
        })
        .collect();
    let head_widths: Vec<f32> = (table.columns.iter())
        .zip(&col_scales)
        .map(|((c, ty), &scale)| {
            let head = header(c);
            let word = (head.split_whitespace())
                .flat_map(|w| w.split_inclusive('-'))
                .map(|w| components::text_width(ui, w, small.clone()))
                .fold(0.0, f32::max);
            super::tables::cell_width(&t, ty, scale).max(word)
        })
        .collect();
    let all: Vec<usize> = groups.iter().flat_map(|g| g.rows.iter().copied()).collect();
    let every = strings::format_count(count_key!("parts-connections-all"), all.len());
    let pins_head = strings::text(key!("parts-connections-pins"));
    let base_pins = components::text_width(ui, pins_head, small.clone()).max(components::text_width(
        ui,
        &every,
        strong.clone(),
    ));
    let widest_pins = groups
        .iter()
        .map(|g| components::text_width(ui, &g.pins, body.clone()) + t.space_2)
        .fold(base_pins, f32::max);
    let avail = ui.available_width();
    let others = t.icon_sm + head_widths.iter().sum::<f32>() + (table.columns.len() + 1) as f32 * t.space_3;
    let spare = (avail - others).min(avail * 0.35).max(base_pins);
    let pins_width = widest_pins.min(spare).max(base_pins);
    // A row's words stand under its pins' line: a cell of a row with words keeps their room under it, so that it stands
    // on that line.
    let words_height = t.type_small.line;
    let under = |ui: &mut Ui, below: bool, cell: &mut dyn FnMut(&mut Ui)| {
        if below {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = t.space_1;
                cell(ui);
                ui.add_space(words_height);
            });
        } else {
            cell(ui);
        }
    };
    let cells_of =
        |ui: &mut Ui, rows: &[usize], (salt, below): ((u8, usize), bool), events: &mut Vec<Event>| {
            for (c, (member, ty)) in table.columns.iter().enumerate() {
                let same = shared(rows, c);
                let first = rows[0];
                let shown = same.map(|_| d.shown_cell(table, first, c, super::window_comma()));
                let text = shown.as_deref().unwrap_or_default();
                let field = format!("{}[{first}].{member}", table.path);
                let pins: Vec<&str> = rows.iter().map(|i| key_text(*i)).collect();
                let name = format!("{} {}", header(member), pins.join(", "));
                if !editable {
                    let words = match ty.inner() {
                        ew_viewmodel::ew_api::output::FieldType::Enum { .. } if !text.is_empty() => {
                            strings::field_choice_text("part", &field, text)
                        }
                        ew_viewmodel::ew_api::output::FieldType::Bool if !text.is_empty() => {
                            super::bool_words(text).unwrap_or(text).to_owned()
                        }
                        _ if same.is_none() => mixed.to_owned(),
                        _ => text.to_owned(),
                    };
                    under(ui, below, &mut |ui| {
                        ui.label(RichText::new(&words).color(t.text_secondary.color32()));
                    });
                    continue;
                }
                // A value typed on the row is every one of its pins'.
                let mut typed = Vec::new();
                let drawn = (*member == "face")
                    .then(|| d.drawn_faces.get(first).map(String::as_str))
                    .flatten();
                // The All row, a group's row and a pin's row name the same first cell: each row a place of its own.
                ui.push_id(("connections-cell", salt, c), |ui| {
                    under(ui, below, &mut |ui| {
                        super::tables::table_cell_scaled(
                            ui,
                            &field,
                            &name,
                            ty,
                            (text, drawn),
                            (col_scales[c], same.is_none().then_some(mixed)),
                            &mut typed,
                        );
                    });
                });
                for e in typed {
                    if let Event::Action(_, v) = &e {
                        let value = v["value"].clone();
                        for i in rows {
                            events.push(Event::Action(
                                "parts.field",
                                json!({ "field": format!("{}[{i}].{member}", table.path), "value": value }),
                            ));
                        }
                    }
                }
            }
        };
    // The chevrons' column is an icon wide.
    egui::Grid::new(("part-connections", table.path))
        .num_columns(table.columns.len() + 2)
        .spacing(vec2(t.space_3, t.space_2))
        .min_col_width(t.icon_sm)
        .show(ui, |ui| {
            // The heads stand at the top of their row, each wrapped to its column.
            ui.label("");
            ui.vertical(|ui| {
                ui.set_width(pins_width);
                super::table_header(ui, pins_head);
            });
            for ((c, _), width) in table.columns.iter().zip(&head_widths) {
                ui.vertical(|ui| {
                    ui.set_width(*width);
                    super::table_header(ui, &header(c));
                });
            }
            ui.end_row();
            // The All row: a value typed is every pin's of the rows under it, never a port's, which takes a tube and no
            // clamp (doc 07 §5.14.2) and has no row; its words on one line, as wide as the pins' column.
            ui.label("");
            ui.add(egui::Label::new(RichText::new(&every).font(strong.clone())).extend());
            cells_of(ui, &all, ((0, 0), false), events);
            ui.end_row();
            for (gi, g) in groups.iter().enumerate() {
                let rows = &g.rows;
                let id = ui.scope_id().with(("connections-open", rows[0]));
                let open = ui.data(|m| m.get_temp::<bool>(id)).unwrap_or(false);
                let pins: Vec<&str> = rows.iter().map(|i| key_text(*i)).collect();
                let what = group_words(&g.of);
                if rows.len() > 1 {
                    let words = strings::format(
                        if open {
                            key!("parts-connections-close")
                        } else {
                            key!("parts-connections-open")
                        },
                        &[&pins.join(", ")],
                    );
                    let icon = if open {
                        IconId::chevron_down
                    } else {
                        IconId::chevron_right
                    };
                    // The chevron on the pins' line.
                    under(ui, what.is_some(), &mut |ui| {
                        let (line, r) =
                            ui.allocate_exact_size(vec2(t.icon_sm, t.size_control), Sense::click());
                        crate::icons::paint(
                            ui.painter(),
                            icon,
                            egui::Rect::from_center_size(line.center(), vec2(t.icon_sm, t.icon_sm)),
                            t.text_secondary.color32(),
                            t.icon_stroke,
                        );
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
                        if r.clicked() {
                            ui.data_mut(|m| m.insert_temp(id, !open));
                        }
                    });
                } else {
                    ui.label("");
                }
                // The row's pins, its fields on their line; under them what the row is, across the row, written once
                // the row's end is known.
                let (pins_line, words_line) = ui
                    .vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = t.space_1;
                        let pins = ui.allocate_exact_size(vec2(pins_width, t.size_control), Sense::hover());
                        let words = what.is_some().then(|| {
                            ui.allocate_exact_size(vec2(pins_width, words_height), Sense::hover())
                                .0
                        });
                        (pins.0, words)
                    })
                    .inner;
                cells_of(ui, rows, ((1, gi), what.is_some()), events);
                let body = (theme::font(&t.type_body), ui.visuals().text_color());
                let scope = ui.scope_id();
                let salt = |s: &str| scope.with(("connections-line", s, gi));
                line(ui, &g.pins, body, (pins_line, pins_line.right()), salt("pins"));
                if let (Some(what), Some(place)) = (what, words_line) {
                    let muted = (small.clone(), t.text_secondary.color32());
                    line(ui, &what, muted, (place, ui.min_rect().right()), salt("words"));
                }
                ui.end_row();
                if open {
                    for (i, name) in rows.iter().zip(&g.names) {
                        ui.label("");
                        ui.label(name);
                        cells_of(ui, &[*i], ((2, *i), false), events);
                        ui.end_row();
                    }
                }
            }
        });
    // New pins that took the values the pins like them agree on: said, so that they are checked.
    // A level's clamp is named as a wire end prints it (2/a), as its row reads its letter.
    use ew_viewmodel::ew_api::part_pieces::{ConnGroup, ConnOf};
    let taken: Vec<String> = (d.taken_over.iter())
        .filter_map(|n| {
            let row = table.keys.iter().position(|k| k == n)?;
            let read = |g: &ConnGroup| {
                Some((
                    g.of.clone(),
                    g.names.get(g.rows.iter().position(|r| *r == row)?)?.clone(),
                ))
            };
            Some(match groups.iter().find_map(read) {
                Some((ConnOf::Level(level), letter)) => format!("{level}/{letter}"),
                _ => n.clone(),
            })
        })
        .collect();
    if !taken.is_empty() {
        ui.add(
            egui::Label::new(crate::components::small_secondary(
                &t,
                strings::format(key!("parts-connections-taken"), &[&taken.join(", ")]),
            ))
            .wrap(),
        );
    }
}

/// One line of a row of Connection points (doc 07 §5.4): `text` in `font` and `colour` on the middle of `place`, from its
/// left to `right`: whole where it fits, else cut after a whole word with "…", whole in its tooltip; a label for
/// AccessKit, `id` telling it from the other lines. Painted into its place, so that the row stands alike in every pass
/// of a frame and its line of words runs under the fields, never widening the pins' column.
fn line(
    ui: &mut Ui,
    text: &str,
    (font, colour): (egui::FontId, egui::Color32),
    (place, right): (egui::Rect, f32),
    id: egui::Id,
) {
    let shown = components::cut_after_word(ui, text, &font, right - place.left());
    let galley = ui.painter().layout_no_wrap(shown.clone(), font, colour);
    let at = egui::pos2(place.left(), place.center().y - galley.size().y / 2.0);
    let rect = egui::Rect::from_min_size(at, galley.size());
    ui.painter().galley(at, galley, colour);
    let r = ui.interact(rect, id, Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    if shown != text {
        r.tip(text);
    }
}

/// What a row of Connection points belongs to, in words: a piece's what it is, a level, a PLC card's channels or its
/// supply; `None` for a pin of a box.
fn group_words(of: &ew_viewmodel::ew_api::part_pieces::ConnOf) -> Option<String> {
    use ew_viewmodel::ew_api::part_pieces::{ConnOf, piece_kinds_ref, symbol_kinds_ref};
    match of {
        ConnOf::Piece(key) => piece_kinds_ref()
            .iter()
            .chain(symbol_kinds_ref())
            .find(|k| k.key == key)
            .map(|k| strings::render(&k.words)),
        ConnOf::Level(n) => Some(strings::format(
            key!("parts-connections-level"),
            &[&n.to_string()],
        )),
        ConnOf::Channels => Some(strings::text(key!("parts-connections-channels")).to_owned()),
        ConnOf::Supply => Some(strings::text(key!("parts-connections-supply")).to_owned()),
        ConnOf::Pin => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{CELLS, cells_scale};

    #[test]
    fn connection_points_use_full_width_at_2560() {
        assert_eq!(cells_scale(1920.0, true), CELLS);
        assert_eq!(cells_scale(2560.0, false), CELLS);
        assert_eq!(cells_scale(2560.0, true), 1.0);
    }

    #[test]
    fn drawn_face_uses_formatted_text_when_raw_is_empty() {
        let ty = ew_viewmodel::ew_api::output::FieldType::Enum {
            options: vec!["left".to_owned(), "right".to_owned()],
        };
        let shown = super::cell_display_text("cp_pattern[0].face", "face", &ty, "", Some("left"));
        assert!(!shown.is_empty(), "expected formatted drawn face text");
        let face_word = ew_viewmodel::strings::field_choice_text("part", "cp_pattern[0].face", "left");
        assert!(
            shown.contains(&face_word),
            "{shown:?} should contain {face_word:?}"
        );
        assert_eq!(
            super::cell_display_text("cp_pattern[0].face", "face", &ty, "", None),
            ""
        );
    }
}
