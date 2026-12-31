// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The symbols in the place (doc 07 §5.3, §5.6): the Symbols shelf of the list, and the pieces table of On the
//! schematic with each piece's Symbol cell.

use super::*;

/// The Symbols shelf (doc 07 §5.3): the symbols by name, those he drew lately first under Recently drawn, each with
/// what it is and where it lives; a click opens it in the drawing.
pub(super) fn symbol_shelf(ui: &mut Ui, place: &PartsPlace, events: &mut Vec<Event>) {
    let t = theme::current(ui.ctx());
    ui.label(components::small_secondary(
        &t,
        strings::format_count(count_key!("parts-symbols-count"), place.symbols.len()),
    ));
    ui.add_space(t.space_2);
    ScrollArea::vertical()
        .id_salt("parts-symbols")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (recent, rest): (Vec<_>, Vec<_>) = place.symbols.iter().partition(|s| s.recent);
            for (word, rows) in [
                (strings::text(key!("parts-group-drawn-lately")), recent),
                (strings::text(key!("parts-group-symbols")), rest),
            ] {
                if rows.is_empty() {
                    continue;
                }
                let _ = list_group(ui, word, rows.len(), false);
                for s in rows {
                    if off_screen(ui, 2.0 * t.size_row) {
                        continue;
                    }
                    let r = symbol_row(ui, s);
                    crate::focus::in_view(&r);
                    if r.clicked() {
                        events.push(Event::Action("parts.open", json!({ "symbol": s.address })));
                    }
                }
            }
        });
}

/// A row of the Symbols shelf: the symbol's name and what it is, where it lives at the right.
pub(super) fn symbol_row(
    ui: &mut Ui,
    s: &ew_viewmodel::shell::parts_place_state::SymbolFound,
) -> egui::Response {
    let t = theme::current(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0 * t.size_row), Sense::click());
    let painter = ui.painter_at(rect);
    if r.hovered() {
        painter.rect_filled(rect, theme::SQUARE, t.state_hover.color32());
    }
    let left = rect.left() + t.space_3;
    let right = rect.right() - t.space_3;
    let lives_font = theme::font(&t.type_small);
    let lives_w = components::text_width(ui, &s.lives, lives_font.clone());
    painter.text(
        pos2(right, rect.top() + t.space_2),
        egui::Align2::RIGHT_TOP,
        &s.lives,
        lives_font,
        t.text_secondary.color32(),
    );
    let elide_row = |text: &str, font: egui::FontId, colour: egui::Color32, max_w: f32| {
        let mut job =
            egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, colour));
        job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(0.0));
        painter.layout_job(job)
    };
    let name_galley = elide_row(
        &s.name,
        theme::font(&t.type_body_strong),
        t.text_primary.color32(),
        right - lives_w - t.space_2 - left,
    );
    let name_elided = name_galley.elided;
    painter.galley(
        pos2(left, rect.top() + t.space_2),
        name_galley,
        t.text_primary.color32(),
    );
    let what_galley = elide_row(
        &s.what,
        theme::font(&t.type_small),
        t.text_secondary.color32(),
        right - left,
    );
    let what_elided = what_galley.elided;
    painter.galley(
        pos2(left, rect.center().y + t.space_1),
        what_galley,
        t.text_secondary.color32(),
    );
    let name = format!("{}, {}", s.name, s.what);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let tip = match (name_elided, what_elided) {
        (true, true) => Some(format!("{}\n{}", s.name, s.what)),
        (true, false) => Some(s.name.clone()),
        (false, true) => Some(s.what.clone()),
        (false, false) => None,
    };
    let r = match tip {
        Some(text) => r.on_hover_text(text),
        None => r,
    };
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// On the schematic of a part drawn with symbols (doc 07 §5.4, picture A): its pieces as a table that reads, What it is,
/// Pins and the Symbol that draws it (the starter's for that function), and Add a piece. The pieces make the part's
/// pins and, on Save, its template.
pub(super) fn pieces_section(
    ui: &mut Ui,
    shell: &ShellModel,
    open: &OpenSheet,
    editable: bool,
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::ew_api::part_pieces::{piece_kinds_ref, symbol_kinds_ref};
    let d = &open.sheet;
    let t = theme::current(ui.ctx());
    let find_kind = |key: &str| {
        piece_kinds_ref()
            .iter()
            .chain(symbol_kinds_ref())
            .find(|k| k.key == key)
    };
    let words = |key: &str| {
        find_kind(key).map_or_else(
            || strings::text(key!("parts-piece-choose")).to_owned(),
            |k| strings::render(&k.words),
        )
    };
    // Where the Pins column ends: the card's right edge less the Symbol cell (seven controls), the remove button (its
    // padding round a glyph narrower than a control) and the two gaps after Pins, so that both stay inside the
    // sheet however many pins a piece has and whatever the language; the pin cells and the column's header wrap within.
    let right = ui.max_rect().right();
    let col_gap = if ui.available_width() >= 600.0 {
        t.space_5
    } else {
        t.space_4
    };
    let pins_end = right - (t.size_control * 8.0 + 2.0 * col_gap + t.space_2);
    if d.pieces.is_empty() {
        ui.label(RichText::new(strings::text(key!("parts-pieces-none"))).color(t.text_secondary.color32()));
    } else {
        egui::Grid::new("part-pieces")
            .num_columns(4)
            .spacing(vec2(col_gap, t.space_2))
            .striped(false)
            .show(ui, |ui| {
                table_header(ui, strings::text(key!("parts-piece-what")));
                ui.scope(|ui| {
                    // Two cells' width at the least, where a narrow window leaves less: no word of it is broken.
                    ui.set_max_width((pins_end - ui.cursor().left()).max(2.0 * PIN_CELL));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    table_header(ui, strings::text(key!("parts-piece-pins")));
                });
                table_header(ui, strings::text(key!("parts-piece-symbol")));
                ui.label("");
                ui.end_row();
                for (i, row) in d.pieces.iter().enumerate() {
                    let n = (i + 1).to_string();
                    if editable {
                        let name = strings::format(key!("parts-piece-what-of"), &[&n]);
                        let filtered = (open.piece_filter.as_ref())
                            .filter(|(p, _)| *p == i)
                            .map_or("", |(_, t)| t.as_str());
                        let selected = words(&row.what);
                        let (response, picked, active) = crate::what_selector::what_selector(
                            ui,
                            ("part-piece-what", i),
                            crate::what_selector::WhatSelector {
                                width: t.size_control * 7.0,
                                selected_text: &selected,
                                current_key: &row.what,
                                accessible_name: &name,
                                filter_text: filtered,
                            },
                            || open.piece_choices(i),
                            |text| {
                                Event::Action("parts.piece_filter", json!({ "piece": i + 1, "text": text }))
                            },
                            events,
                        );
                        super::focus_added_row(&response, "pieces", i);
                        // The row Electrical piece: choose… added opens its list at once (doc 07 §5.14.5 rule 1).
                        if ui.ctx().data(|m| m.get_temp::<usize>(open_piece())) == Some(i) {
                            ui.ctx().data_mut(|m| m.remove::<usize>(open_piece()));
                            egui::Popup::open_id(ui.ctx(), response.id.with("popup"));
                        }
                        // The picture beside the sheet shows the piece as the list's active row draws it.
                        if let Some(key) = active {
                            ui.ctx().data_mut(|m| m.insert_temp(active_piece(), (i, key)));
                        }
                        if let Some(k) = picked {
                            events.push(Event::Action(
                                "parts.field",
                                json!({ "field": format!("pieces[{i}].what"), "value": k }),
                            ));
                        }
                        pin_cells(ui, open, (i, pins_end), events);
                    } else {
                        match find_kind(&row.what) {
                            Some(k) => {
                                ui.label(strings::render(&k.words));
                            }
                            None => dash(ui),
                        }
                        ui.label(row.pins_text());
                    }
                    piece_symbol_cell(ui, open, i, (editable, right), events);
                    if editable {
                        let remove = strings::format(key!("part-table-remove"), &[&n]);
                        if ui.small_button("\u{d7}").on_hover_text(&remove).clicked() {
                            events.push(Event::Action(
                                "parts.row",
                                json!({ "table": "pieces", "remove": i + 1 }),
                            ));
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
                // A sensor's wires that wait for its electrical piece (doc 07 §5.14.5 rule 1): the row that chooses it,
                // under the mark, its Pins cell naming them, while no row is being chosen; one click adds the piece and
                // opens its What it is on the functions with electrical pins, which takes them by their names.
                if d.asks_electrical_piece() {
                    let waiting = d.waiting_pins();
                    // Beside an electrical piece they are pins of no piece, to give to one or to take away.
                    let of_none = d.has_electrical_piece();
                    let pins = waiting.join(", ");
                    let choose = if of_none {
                        strings::format(key!("parts-piece-pins-of-none"), &[&pins])
                    } else {
                        strings::text(key!("parts-piece-electrical-choose")).to_owned()
                    };
                    if editable {
                        if ui.link(choose).clicked() {
                            events.push(Event::Action("parts.row", json!({ "table": "pieces" })));
                            super::ask_added_row(ui.ctx(), "pieces", d.pieces.len());
                            ui.ctx().data_mut(|m| m.insert_temp(open_piece(), d.pieces.len()));
                        }
                    } else {
                        ui.label(RichText::new(choose).color(t.text_secondary.color32()));
                    }
                    if !of_none {
                        let wait = strings::format(key!("parts-piece-wires-wait"), &[&pins]);
                        ui.label(components::small_secondary(&t, wait));
                    } else if editable {
                        let remove = strings::format(key!("parts-piece-pins-remove"), &[&pins]);
                        if ui.small_button("\u{d7}").on_hover_text(&remove).clicked() {
                            for pin in d.pins.iter().filter(|p| waiting.contains(&p.name)) {
                                events.push(Event::Action("part.pin", json!({ "remove": pin.idx })));
                            }
                        }
                    }
                    ui.end_row();
                }
            });
    }
    if !d.pieces.is_empty() {
        let mut note = strings::text(key!("parts-pieces-note")).to_owned();
        // The line between pin cells only appears on editable parts with a piece whose pins join inside (a contact).
        let has_contact_line = editable
            && d.pieces.iter().any(|p| {
                ew_viewmodel::ew_api::part_pieces::piece_pins(&p.what)
                    .iter()
                    .any(|s| s.joined_with.is_some())
            });
        if has_contact_line {
            note = format!("{note} {}", strings::text(key!("parts-pieces-note-contact")));
        }
        // Of a part with pins a wire is landed on: only its sheet has Connection points.
        if d.shows("cp_pattern[].clamp_type") {
            note = format!("{note} {}", strings::text(key!("parts-pieces-note-clamps")));
        }
        let greyed = |i: usize, pins: &[String]| {
            (d.piece_standards(i).iter().enumerate())
                .any(|(k, s)| !s.is_empty() && pins.get(k).is_none_or(String::is_empty))
        };
        if editable && d.pieces.iter().enumerate().any(|(i, p)| greyed(i, &p.pins)) {
            note = format!("{note} {}", strings::text(key!("parts-pieces-note-greyed")));
        }
        ui.add(egui::Label::new(components::small_secondary(&t, note)).wrap());
    }
    if editable {
        ui.add_space(t.space_2);
        if ui
            .button(format!("+ {}", strings::text(key!("parts-piece-add"))))
            .clicked()
        {
            events.push(Event::Action("parts.row", json!({ "table": "pieces" })));
            super::ask_added_row(ui.ctx(), "pieces", d.pieces.len());
        }
    }
    super::kinds::pins_say_section(ui, shell, d, editable, events);
}

/// The memory key of the piece Electrical piece: choose… added, whose What it is list opens as it is drawn.
fn open_piece() -> egui::Id {
    egui::Id::unique("parts-piece-open")
}

/// The memory key of the piece whose What it is list has a pneumatic piece's row active, with that piece's key: the
/// schematic picture beside the sheet draws the piece so once (doc 07 §5.14 rule 6).
pub(super) fn active_piece() -> egui::Id {
    egui::Id::unique("parts-piece-active")
}

/// The memory key of Name the pins: the first empty pin cell takes the keys when it is drawn next.
fn first_empty_pin() -> egui::Id {
    egui::Id::unique("parts-name-the-pins")
}

/// Name the pins of an empty Connection points (doc 07 §5.4): the first empty pin cell of On the schematic takes the
/// keys, scrolled into sight.
pub(super) fn ask_first_empty_pin(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(first_empty_pin(), true));
}

/// Whether the cell drawn now is to take the keys for Name the pins; the ask is spent by the first that is.
fn take_first_empty_pin(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(first_empty_pin()))
        .unwrap_or(false)
}

/// The Pins of piece `i` (doc 07 §5.4): one cell per pin of what it is, in the symbol's order, each waiting greyed with
/// the name the sheet gives it (the standard's number, a valve's second coil's B1, a solenoid's 14), a line between the
/// cells of pins the piece joins inside; a pin typed in its cell is sent as `pieces[i].pins[k]`. A piece not chosen yet
/// has no cells. The cells take as many lines as they need to end before `end`, the x where the row's Symbol cell must
/// still find room (at least one cell a line).
fn pin_cells(ui: &mut Ui, open: &OpenSheet, (i, end): (usize, f32), events: &mut Vec<Event>) {
    /// The room between two cells, where a line joins two pins the piece joins inside.
    const JOIN: f32 = 14.0;
    let t = theme::current(ui.ctx());
    let Some(row) = open.sheet.pieces.get(i) else {
        return;
    };
    let slots = ew_viewmodel::ew_api::part_pieces::piece_pins(&row.what);
    let standards = open.sheet.piece_standards(i);
    let cells = slots.len().max(row.pins.len());
    if cells == 0 {
        ui.label(components::small_secondary(&t, "\u{2014}"));
        return;
    }
    // As many cells a line as end before `end`.
    let step = PIN_CELL + JOIN + 2.0 * t.space_1;
    let (mut per_line, mut right) = (1, ui.cursor().left() + PIN_CELL);
    while per_line < cells && right + step <= end {
        right += step;
        per_line += 1;
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = t.space_1;
        for line in (0..cells).collect::<Vec<_>>().chunks(per_line) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t.space_1;
                for &k in line {
                    let slot = slots.get(k);
                    if k > line[0] {
                        let (rect, _) = ui.allocate_exact_size(vec2(JOIN, t.size_control), Sense::hover());
                        if slot.is_some_and(|s| s.joined_with.is_some()) {
                            ui.painter().hline(
                                rect.x_range(),
                                rect.center().y,
                                theme::stroke(t.border_width, t.text_secondary),
                            );
                        }
                    }
                    let value = row.pins.get(k).map_or("", String::as_str);
                    let standard = standards.get(k).map_or("", String::as_str);
                    let name = strings::format(
                        key!("parts-piece-pin-of"),
                        &[&(k + 1).to_string(), &(i + 1).to_string()],
                    );
                    let field = format!("pieces[{i}].pins[{k}]");
                    // Name the pins of Connection points: the first empty cell takes the keys.
                    let focus = value.is_empty() && take_first_empty_pin(ui.ctx());
                    if let Some(text) = pin_cell(ui, (&field, value), (standard, focus), &name) {
                        events.push(Event::Action(
                            "parts.field",
                            json!({ "field": field, "value": text }),
                        ));
                    }
                }
            });
        }
    });
}

/// The Symbol cell of piece `i` (doc 07 §5.6): the symbol that draws it, the starter's marked as such; on a part of
/// his own a choice of the symbols of what the piece is, and Change it for this part… and Draw a new symbol…, which
/// open the drawing for this piece.
pub(super) fn piece_symbol_cell(
    ui: &mut Ui,
    open: &OpenSheet,
    i: usize,
    (editable, right): (bool, f32),
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    let choices = open.piece_symbols.get(i).map(Vec::as_slice).unwrap_or_default();
    let chosen = open.sheet.pieces.get(i).map_or("", |p| p.symbol.as_str());
    let words = |address: &str| {
        choices
            .iter()
            .find(|(a, _)| a == address)
            .map(|(a, name)| {
                if a.is_empty() {
                    strings::format(key!("parts-piece-starter"), &[name])
                } else {
                    name.clone()
                }
            })
            .unwrap_or_else(|| "\u{2014}".to_owned())
    };
    if !editable {
        // A name longer than its row goes on under itself, inside the card.
        ui.scope(|ui| {
            ui.set_max_width((right - ui.cursor().left()).max(t.size_control * 4.0));
            ui.add(egui::Label::new(RichText::new(words(chosen)).color(t.text_secondary.color32())).wrap());
        });
        return;
    }
    let mut picked: Option<Event> = None;
    let name = strings::format(key!("parts-piece-symbol-of"), &[&(i + 1).to_string()]);
    components::choice(
        ui,
        egui::ComboBox::from_id_salt(("part-piece-symbol", i))
            .selected_text(words(chosen))
            .truncate()
            .width(t.size_control * 7.0),
        |ui| {
            for (a, _) in choices {
                if crate::components::choice_row(ui, a == chosen, words(a)).clicked() {
                    picked = Some(Event::Action(
                        "parts.field",
                        json!({ "field": format!("pieces[{i}].symbol"), "value": a }),
                    ));
                }
            }
            ui.separator();
            for (from, key) in [
                ("change", key!("parts-piece-change")),
                ("new", key!("parts-piece-draw-new")),
            ] {
                if ui.button(strings::text(key)).clicked() {
                    picked = Some(Event::Action("parts.draw", json!({ "piece": i, "from": from })));
                }
            }
        },
    )
    .response
    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    events.extend(picked);
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use ew_viewmodel::shell::parts_place_state::SymbolFound;

    use super::*;

    /// Runs `symbol_row` in a column `width` wide and returns the painted text shapes as (text, rect, elided).
    fn symbol_row_texts(s: &SymbolFound, width: f32) -> Vec<(String, egui::Rect, bool)> {
        let t = theme::tokens(theme::Theme::Light, theme::Density::Comfortable);
        let mut ready = false;
        let row = s.clone();
        let mut h = Harness::builder()
            .with_size(vec2(width + 40.0, 120.0))
            .build_ui(move |ui| {
                if !ready {
                    crate::fonts::install(ui.ctx());
                    theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                ui.allocate_ui(vec2(width, 100.0), |ui| {
                    let _ = symbol_row(ui, &row);
                });
            });
        h.run();
        h.output()
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::epaint::Shape::Text(ts) => {
                    let rect = egui::Rect::from_min_size(ts.pos, ts.galley.size());
                    Some((ts.galley.text().to_owned(), rect, ts.galley.elided))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn long_symbol_name_does_not_overlap_lives_mark() {
        let t = theme::tokens(theme::Theme::Light, theme::Density::Comfortable);
        // The list column's inner width at 1920x1080: LIST_WIDTH[0] (360) minus space_3 on each side.
        let width = 360.0 - 2.0 * t.space_3;
        let s = SymbolFound {
            address: "library:starter:long".to_owned(),
            name: "Dubbelpolige lastscheider met hulpcontacten en aardlekbeveiliging".to_owned(),
            what: "Lastscheider met hulpcontacten voor motorschakeling in de kast".to_owned(),
            lives: "Startartikel".to_owned(),
            mine: false,
            recent: false,
        };
        let texts = symbol_row_texts(&s, width);
        let (_, lives_rect, _) = texts
            .iter()
            .find(|(text, _, _)| text == "Startartikel")
            .expect("lives mark painted");
        let (name_text, name_rect, name_elided) = texts
            .iter()
            .find(|(text, _, _)| text.starts_with("Dubbelpolige"))
            .expect("symbol name painted");
        assert!(
            name_rect.right() <= lives_rect.left() - t.space_2 + 0.5,
            "name {name_text:?} ({name_rect:?}) overlaps lives mark ({lives_rect:?})"
        );
        assert!(*name_elided, "expected long symbol name to elide: {name_text:?}");
        let (what_text, what_rect, what_elided) = texts
            .iter()
            .find(|(text, _, _)| text.starts_with("Lastscheider"))
            .expect("symbol description painted");
        assert!(
            what_rect.right() <= lives_rect.right() + 0.5,
            "what {what_text:?} ({what_rect:?}) overflows row right ({lives_rect:?})"
        );
        assert!(
            *what_elided,
            "expected long symbol description to elide: {what_text:?}"
        );
    }
}
