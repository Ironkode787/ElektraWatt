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
                .disabled_tip(strings::text(key!("reason-part-not-yours")));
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
            super::table_header(ui, strings::text(key!("parts-level-left")));
            ui.label("");
            super::table_header(ui, strings::text(key!("parts-level-right")));
            ui.label("");
            ui.end_row();
            // Level 1 (the upper deck) first, then Level 2 and Level 3 below it, as the terminal stands and as the
            // wire list's and terminal diagram's deck note reads them; the line joins a level's two clamps, which it
            // passes through.
            let decks = [
                key!("parts-level-deck-upper"),
                key!("parts-level-deck-lower"),
                key!("parts-level-deck-bottom"),
            ];
            for (i, row) in d.levels.iter().enumerate() {
                let n = (i + 1).to_string();
                ui.label(&n);
                for (member, value, key) in [
                    ("left", &row.left, key!("parts-level-left-of")),
                    ("right", &row.right, key!("parts-level-right-of")),
                ] {
                    if member == "right" {
                        let (rect, _) = ui.allocate_exact_size(vec2(14.0, t.size_control), Sense::hover());
                        ui.painter().hline(
                            rect.x_range(),
                            rect.center().y,
                            theme::stroke(t.border_width, t.text_secondary),
                        );
                    }
                    if editable {
                        let name = strings::format(key, &[&n]);
                        let field = format!("levels[{i}].{member}");
                        if let Some(text) = super::pin_cell(ui, (&field, value), ("", false), &name) {
                            events.push(Event::Action(
                                "parts.field",
                                json!({ "field": field, "value": text }),
                            ));
                        }
                    } else {
                        ui.label(value);
                    }
                }
                let deck = decks.get(i).map_or("", |k| strings::text(*k));
                ui.label(components::small_secondary(&t, deck));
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
        ui.add(
            egui::Label::new(
                RichText::new(strings::text(key!("parts-connections-none")))
                    .color(t.text_secondary.color32()),
            )
            .wrap(),
        );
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
    // The pins' column takes what the other columns leave of the card, so the table never runs past it: its long
    // lists ("A1, A2, 1/L1, …") elide, whole in their tooltips.
    let small = theme::font(&t.type_small);
    let others: f32 = table
        .columns
        .iter()
        .map(|(c, ty)| {
            super::tables::cell_width(&t, ty, 1.0).max(crate::components::text_width(
                ui,
                &header(c),
                small.clone(),
            )) + t.space_3
        })
        .sum();
    let room = ui.available_width();
    let (least, most) = (t.size_control * 2.0, t.size_control * 6.0);
    // The columns' own widths are known after a frame: the last frame's overflow past the card is taken off the pins.
    let measured = ui.scope_id().with(("connections-width", table.path));
    let pins_width = match ui.data(|m| m.get_temp::<(f32, f32)>(measured)) {
        Some((pins, width)) => pins - (width - room),
        None => room - others - t.icon_sm - 2.0 * t.space_3,
    }
    .clamp(least, most);
    let cells_of = |ui: &mut Ui, rows: &[usize], salt: (u8, usize), events: &mut Vec<Event>| {
        for (c, (member, ty)) in table.columns.iter().enumerate() {
            let same = shared(rows, c);
            let text = same.unwrap_or_default();
            let first = rows[0];
            let field = format!("{}[{first}].{member}", table.path);
            let pins: Vec<&str> = rows.iter().map(|i| key_text(*i)).collect();
            let name = format!("{} {}", header(member), pins.join(", "));
            if !editable {
                let words = match ty.inner() {
                    ew_viewmodel::ew_api::output::FieldType::Enum { .. } if !text.is_empty() => {
                        strings::field_choice_text("part", &field, text)
                    }
                    _ if same.is_none() => mixed.to_owned(),
                    _ => text.to_owned(),
                };
                ui.label(RichText::new(words).color(t.text_secondary.color32()));
                continue;
            }
            // A value typed on the row is every one of its pins'.
            let mut typed = Vec::new();
            let drawn = (*member == "face")
                .then(|| d.drawn_faces.get(first).map(String::as_str))
                .flatten();
            // The All row, a group's row and a pin's row name the same first cell: each row a place of its own.
            ui.push_id(("connections-cell", salt, c), |ui| {
                super::tables::table_cell_scaled(
                    ui,
                    &field,
                    &name,
                    ty,
                    (text, drawn),
                    (1.0, same.is_none().then_some(mixed)),
                    &mut typed,
                );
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
    let shown = egui::Grid::new(("part-connections", table.path))
        .num_columns(table.columns.len() + 2)
        .spacing(vec2(t.space_3, t.space_2))
        .show(ui, |ui| {
            ui.label("");
            super::table_header(ui, strings::text(key!("parts-connections-pins")));
            for (c, _) in &table.columns {
                super::table_header(ui, &header(c));
            }
            ui.end_row();
            // The All row: a value typed is every pin's.
            let all: Vec<usize> = (0..table.rows.len()).collect();
            ui.label("");
            ui.label(
                RichText::new(strings::format_count(
                    count_key!("parts-connections-all"),
                    all.len(),
                ))
                .font(theme::font(&t.type_body_strong)),
            );
            cells_of(ui, &all, (0, 0), events);
            ui.end_row();
            for (gi, g) in groups.iter().enumerate() {
                let rows = &g.rows;
                let id = ui.scope_id().with(("connections-open", rows[0]));
                let open = ui.data(|m| m.get_temp::<bool>(id)).unwrap_or(false);
                let pins: Vec<&str> = rows.iter().map(|i| key_text(*i)).collect();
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
                    let (rect, r) = ui.allocate_exact_size(vec2(t.icon_sm, t.icon_sm), Sense::click());
                    crate::icons::paint(
                        ui.painter(),
                        icon,
                        rect,
                        t.text_secondary.color32(),
                        t.icon_stroke,
                    );
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
                    if r.clicked() {
                        ui.data_mut(|m| m.insert_temp(id, !open));
                    }
                } else {
                    ui.label("");
                }
                // The row's pins, and under them what it is, whole: wrapped, never cut.
                ui.vertical(|ui| {
                    ui.set_max_width(pins_width);
                    crate::parts_sheet::elided(ui, RichText::new(&g.pins), pins_width);
                    if let Some(w) = group_words(&g.of) {
                        ui.add(egui::Label::new(crate::components::small_secondary(&t, w)).wrap());
                    }
                });
                cells_of(ui, rows, (1, gi), events);
                ui.end_row();
                if open {
                    for i in rows {
                        ui.label("");
                        ui.label(key_text(*i));
                        cells_of(ui, &[*i], (2, *i), events);
                        ui.end_row();
                    }
                }
            }
        });
    // New pins that took the values the pins like them agree on: said, so that they are checked.
    let taken: Vec<&str> = (d.taken_over.iter())
        .filter(|n| table.keys.contains(n))
        .map(String::as_str)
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
    let width = shown.response.rect.width();
    if ui.data(|m| m.get_temp::<(f32, f32)>(measured)) != Some((pins_width, width)) {
        ui.data_mut(|m| m.insert_temp(measured, (pins_width, width)));
        if (width - room).abs() > 0.5 && pins_width > least && pins_width < most {
            ui.ctx().request_repaint();
        }
    }
}

/// What a row of Connection points belongs to, in words: a piece's what it is, a level, a PLC card's channels or its
/// supply; `None` for a pin of a box.
fn group_words(of: &ew_viewmodel::ew_api::part_pieces::ConnOf) -> Option<String> {
    use ew_viewmodel::ew_api::part_pieces::{ConnOf, piece_kinds_ref};
    match of {
        ConnOf::Piece(key) => piece_kinds_ref()
            .iter()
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
