// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures beside the sheet of Parts (doc 07 §5.6, §5.7, doc 16a §6.27): the schematic picture, the front in the
//! cabinet and the card on a bus page, each in a picture box that keeps its height, and Ready for, one row per feature
//! with what it reads of the part.

use egui::{RichText, ScrollArea, Sense, Ui, UiBuilder, vec2};
use ew_viewmodel::ew_api::part_fields::Group;
use ew_viewmodel::ew_api::parts::PartScope;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::parts_place_state::{OpenSheet, PartsPlace};
use ew_viewmodel::{key, strings};

use crate::app::Event;
use crate::components;
use crate::icons::IconId;
use crate::theme;

use super::{WIDE, dash, many, mark, rendered, set, size_marks, stock};

// The right column: the schematic picture, the front in the cabinet, and Ready for (doc 07 §5.6, §5.7); the card of
/// what Save changes for the project while one is open.
pub(super) fn pictures_column(ui: &mut Ui, shell: &ShellModel, place: &PartsPlace, events: &mut Vec<Event>) {
    let t = theme::current(ui.ctx());
    if let (true, Some(shown)) = (place.set_shown(), place.set.as_deref()) {
        ScrollArea::vertical()
            .id_salt("parts-pictures")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // The update of the project's copies of an EPLAN set's parts, while its card shows.
                if shell.property_grid().card().is_some() {
                    crate::preview::show(ui, shell, events);
                    ui.add_space(t.space_4);
                }
                set::as_it_will_be(ui, shown);
            });
        return;
    }
    // The Workshop stock: its card heads the column, the pictures give way (a stock part has neither),
    // except while browsing the Symbols shelf, answering New part / Another like it, or editing a new part.
    let stock_view = !place.shelf_symbols
        && place.scope == PartScope::Stock
        && place.asking.is_none()
        && place.sheet.as_ref().is_none_or(|o| !o.sheet.new);
    if let Some(many) = place.many.as_deref() {
        ScrollArea::vertical()
            .id_salt("parts-pictures")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if stock_view {
                    stock::card(ui, shell, events);
                    ui.add_space(t.space_4);
                }
                many::parts(ui, many);
            });
        return;
    }
    let Some(open) = &place.sheet else {
        if stock_view {
            stock::card(ui, shell, events);
        }
        return;
    };
    ScrollArea::vertical()
        .id_salt("parts-pictures")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Nothing is put above the pictures while a part is open: what Save asks is a dialog (doc 07 §5.4).
            if stock_view {
                stock::card(ui, shell, events);
                ui.add_space(t.space_4);
            }
            if !stock_view {
                // A kind that is never drawn (an end plate, a cabinet, a wire) says so, not that no symbol draws it yet.
                let drawn = open.sheet.sections().contains(&Group::Schematic);
                picture_card(ui, key!("part-group-schematic"), |ui| {
                    if !drawn {
                        box_sentence(ui, strings::text(key!("parts-not-drawn")));
                        return;
                    }
                    // The piece whose What it is list has a pneumatic piece's row active, drawn as that row's piece
                    // (doc 07 §5.14 rule 6); the memory is spent by this picture, so it holds while the row does.
                    let active = (ui.ctx())
                        .data_mut(|m| m.remove_temp::<(usize, String)>(super::symbols::active_piece()))
                        .filter(|(i, key)| open.sheet.pieces.get(*i).is_some_and(|p| p.what != *key));
                    let trying = active.as_ref().map(|(i, key)| {
                        let mut sheet = open.sheet.clone();
                        sheet.pieces[*i].what.clone_from(key);
                        sheet.pieces[*i].symbol.clear();
                        sheet
                    });
                    // The piece whose row has the focus, in the accent colour.
                    let mark = (active.as_ref().map(|(i, _)| *i))
                        .or_else(|| {
                            crate::parts_sheet::focused_field(ui.ctx())
                                .and_then(|f| f.strip_prefix("pieces[")?.split(']').next()?.parse().ok())
                        })
                        .map(|i: usize| {
                            let [r, g, b, _] = t.accent.color32().to_array();
                            (i, ew_dl::Color::from_rgb8(r, g, b))
                        });
                    match shell.part_schematic(trying.as_ref().unwrap_or(&open.sheet), mark) {
                        Some((list, size)) => {
                            rendered(
                                ui,
                                "parts-schematic",
                                key!("parts-schematic-picture"),
                                &list,
                                size,
                                // Room at the sides: the last piece's line at the frame reads as a piece cut off.
                                t.space_5,
                            );
                        }
                        None => box_sentence(ui, strings::text(key!("parts-no-schematic"))),
                    }
                });
                ui.add_space(t.space_3);
                if let Some(bus) = shell.part_bus_symbol(&open.sheet) {
                    on_a_bus_page(ui, open, &bus, events);
                    ui.add_space(t.space_3);
                }
                // A part whose kind leaves In the cabinet out has no front to picture (doc 07 §5.14 rule 8).
                let in_cabinet = open.sheet.sections().contains(&Group::Cabinet);
                if in_cabinet {
                    picture_card(ui, key!("part-group-cabinet"), |ui| {
                        match open.sheet.front_preview() {
                            Some((list, size)) => {
                                let margin = t.size_row * 2.0;
                                if let Some(shown) = rendered(
                                    ui,
                                    "parts-front",
                                    key!("part-front-preview"),
                                    &list,
                                    size,
                                    margin,
                                ) {
                                    size_marks(ui, shown, &open.sheet);
                                }
                            }
                            None => box_sentence(ui, strings::text(key!("parts-no-front"))),
                        }
                    });
                    ui.add_space(t.space_4);
                }
            }
            // A part it names that no one holds: said over Ready for, with the way, on a line that is always there.
            let missing = open
                .missing
                .as_ref()
                .map(|m| ew_viewmodel::shell::parts_place_state::Says {
                    kind: ew_viewmodel::shell::parts_place_state::SaysKind::Warning,
                    line: m.clone(),
                    whole: m.clone(),
                });
            crate::parts_sheet::message_line(ui, missing.as_ref());
            ui.add_space(t.space_3);
            ready_for(ui, strings::text(key!("parts-ready-for")), &open.ready, |r| {
                open.ready_note(r)
            });
        });
}

/// The card "On a bus page" (doc 10 §2.7, doc 07 §5.4): the bus symbol a bus page draws the part's devices with, what
/// his own lacks of the network ports, and the ways to his own (Make my own from it…) and back (Use the program's
/// symbol again), on a part that is his to change.
fn on_a_bus_page(
    ui: &mut Ui,
    open: &OpenSheet,
    bus: &ew_viewmodel::ew_api::output::PartBusSymbol,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    picture_card(ui, key!("parts-on-a-bus-page"), |ui| {
        rendered(
            ui,
            "parts-bus-symbol",
            key!("parts-bus-symbol-picture"),
            &bus.list,
            bus.size,
            t.space_5,
        );
    });
    let lines: Vec<String> = [
        (key!("parts-bus-symbol-lacks"), &bus.missing),
        (key!("parts-bus-symbol-extra"), &bus.extra),
    ]
    .into_iter()
    .filter(|(_, s)| !s.is_empty())
    .map(|(key, sockets)| strings::format(key, &[&sockets.join(", ")]))
    .collect();
    let can_edit = open.editable() && (open.sheet.new || open.sheet.own);
    if lines.is_empty() && !can_edit {
        return;
    }
    // What his own symbol lacks of the ports, on a line of its own that is always there, then the ways.
    egui::Frame::NONE
        .fill(t.surface_panel.color32())
        .stroke(theme::stroke(t.border_width, t.border_subtle))
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::same(t.space_3 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let says = (!lines.is_empty()).then(|| ew_viewmodel::shell::parts_place_state::Says {
                kind: ew_viewmodel::shell::parts_place_state::SaysKind::Warning,
                line: lines.join(" "),
                whole: lines.join("\n"),
            });
            crate::parts_sheet::message_line(ui, says.as_ref());
            if !can_edit {
                return;
            }
            ui.add_space(t.space_2);
            ui.horizontal_wrapped(|ui| {
                let make = strings::text(key!("parts-make-own-bus-symbol"));
                if components::button(ui, components::Kind::Subtle, make, None, 0.0).clicked() {
                    events.push(Event::Action(
                        "parts.draw",
                        serde_json::json!({"what": "bus_symbol"}),
                    ));
                }
                if bus.own
                    && crate::components::link(
                        ui,
                        egui::Link::new(strings::text(key!("parts-use-program-bus-symbol"))),
                    )
                    .clicked()
                {
                    events.push(Event::Action(
                        "parts.field",
                        serde_json::json!({"field": "bus_symbol", "value": ""}),
                    ));
                }
            });
        });
}

/// The height of a picture box's body at 1920 × 1080, and from the width [`WIDE`] (doc 16a §6.27).
const PICTURE_BOX: [f32; 2] = [222.0, 300.0];

/// A card of the pictures column, under its heading: a picture box (doc 16a §6.27), its body as high as
/// [`PICTURE_BOX`] whatever it shows, so that nothing under it moves when a picture comes in a sentence's place.
fn picture_card(ui: &mut Ui, title: strings::Key<'static>, body: impl FnOnce(&mut Ui)) {
    let t = theme::current(ui.ctx());
    let height = PICTURE_BOX[usize::from(ui.ctx().content_rect().width() >= WIDE)];
    egui::Frame::NONE
        .fill(t.surface_panel.color32())
        .stroke(theme::stroke(t.border_width, t.border_subtle))
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::same(t.space_3 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(strings::text(title)).font(theme::font(&t.type_label)));
            ui.add_space(t.space_2);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                    body(ui);
                },
            );
        });
}

/// The one sentence a picture box shows in its picture's place, centred in it.
fn box_sentence(ui: &mut Ui, text: &str) {
    let t = theme::current(ui.ctx());
    ui.centered_and_justified(|ui| {
        ui.add(egui::Label::new(components::small_secondary(&t, text)).wrap());
    });
}

/// Ready for (doc 07 §5.7, doc 16a §6.27): one row per feature that reads the part, a check when nothing it reads is
/// missing, a warning with each lack's sentence (the information icon where its features only take defaults), a dash
/// when it reads nothing of this part; a hairline between rows, under a row's sentences what `note` says of it. While
/// a field of the sheet has the focus, the rows of the features that read it are lit, so that the eye finds the
/// sentence of the field in hand.
pub(super) fn ready_for(
    ui: &mut Ui,
    title: &str,
    ready: &[ew_viewmodel::ew_api::part_fields::Ready],
    note: impl Fn(&ew_viewmodel::ew_api::part_fields::Ready) -> Option<String>,
) {
    use ew_viewmodel::ew_api::part_fields::Readiness;
    let t = theme::current(ui.ctx());
    let focused = crate::parts_sheet::focused_field(ui.ctx())
        .map(|f| ew_viewmodel::shell::parts_place_state::declared_path(&f));
    // A heading a screen reader names: where Ready for starts.
    ui.label(RichText::new(title).font(theme::font(&t.type_label)))
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    ui.add_space(t.space_2);
    for r in ready {
        let reads = |path: &str| match &r.state {
            Readiness::Ready(given) => given.iter().any(|f| f.path == path),
            Readiness::Lacks(lacks) => lacks.iter().any(|l| l.fields.iter().any(|f| f.path == path)),
            Readiness::NotHere(_) => false,
        };
        let warning = matches!(&r.state, Readiness::Lacks(l) if l.iter().any(|l| l.is_warning()));
        let lit = focused.as_deref().is_some_and(reads);
        let fill = match (lit, warning) {
            (false, _) => egui::Color32::TRANSPARENT,
            (true, true) => t.warning_subtle.color32(),
            (true, false) => t.accent_subtle.color32(),
        };
        egui::Frame::NONE.fill(fill).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                match &r.state {
                    Readiness::Ready(_) => mark(ui, IconId::check, t.success.color32()),
                    Readiness::Lacks(_) if warning => mark(ui, IconId::alert_triangle, t.warning.color32()),
                    Readiness::Lacks(_) => mark(ui, IconId::info_circle, t.text_tertiary.color32()),
                    Readiness::NotHere(_) => dash(ui),
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(strings::text(strings::Key::run_time(r.feature.word())))
                            .font(theme::font(&t.type_body_strong)),
                    );
                    for line in (r.lines().iter()).map(strings::render).chain(note(r)) {
                        ui.add(egui::Label::new(components::small_secondary(&t, line)).wrap());
                    }
                });
            });
        });
        let line = ui.available_rect_before_wrap();
        ui.painter().hline(
            line.x_range(),
            line.top(),
            theme::stroke(t.border_width, t.border_subtle),
        );
        ui.add_space(t.space_1);
    }
}
