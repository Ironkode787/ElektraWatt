// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Drive card's fields in the Preview tab (doc 11 §7.1 rule 15; doc 16a-layout, "A card with fields"): the Position
//! list and the lead, the Valve list of an empty position, then two columns of rows, each at most 480 px wide with
//! `space.6` between them (one under the other where the pane is narrower): Actuator, Extends with, Function, Location,
//! Cycles per minute and Load at the left; Speed's three picture tiles, its part, Sensors and Sensor part at the right.
//! Each choice sends `fluid.drive_set`, which previews the column again and redraws its ghost; a text field sends what
//! was typed when it loses the focus. Its keys are [`keys`]: Ctrl+Enter is Next position, Enter Apply.
//!
//! Not here: the header's buttons are [`header_buttons`], drawn by `preview.rs` in its header row; the ghost is
//! `tool_view.rs`'s and `canvas_chips.rs`'s.

use egui::{Align, Key, Layout, Modifiers, Sense, Ui, Vec2};
use ew_viewmodel::ew_api::commands::{ExtendsParam, SpeedParam};
use ew_viewmodel::ew_api::output::{DriveOffer, Uuid};
use ew_viewmodel::key;
use ew_viewmodel::shell::fluid::dialogs::FluidCardOrigin;
use ew_viewmodel::shell::fluid::{DriveCard, SENSOR_CHOICES};
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::shell::{CardOrigin, Focus, ShellModel, Stop};
use ew_viewmodel::strings;
use serde_json::{Map, Value, json};

use crate::app::Event;
use crate::components::{self, Kind, Tip};
use crate::fields::{TypedField, field_id};
use crate::theme::{self, Rgba, Tokens};

/// The widest a column of the card's rows is below [`crate::parts_place::WIDE`], in points (doc 16a-layout).
const COLUMN_MAX: f32 = 480.0;

/// Each column's width: capped at [`COLUMN_MAX`] below [`crate::parts_place::WIDE`], using the room at 2560 × 1440.
fn column_width(room: f32, gap: f32, window_width: f32) -> f32 {
    let half = (room - gap) / 2.0;
    if window_width >= crate::parts_place::WIDE {
        half
    } else {
        half.min(COLUMN_MAX)
    }
}

/// A picture tile of Speed, in points (doc 16a-layout).
const TILE: Vec2 = Vec2::new(112.0, 56.0);

/// The card's text fields, by the member of `fluid.drive_set` each sets.
const FIELDS: [&str; 3] = ["function", "cycles", "load"];

/// The open Drive card of `shell`.
pub(crate) fn card(shell: &ShellModel) -> Option<&DriveCard> {
    match &shell.property_grid().card()?.origin {
        CardOrigin::Fluid(FluidCardOrigin::Drive(d)) => Some(d),
        _ => None,
    }
}

/// The text field that sets `name`.
fn text_of(name: &str) -> Field {
    Field::DriveText {
        name: name.to_owned(),
    }
}

/// `fluid.drive_set` with `name` set to `value`.
fn set(name: &str, value: Value) -> Event {
    let mut p = Map::new();
    p.insert(name.to_owned(), value);
    Event::Action("fluid.drive_set", Value::Object(p))
}

/// The Drive card's keys (rule 15), taken before the keymap, whose Ctrl+Enter is `preview.apply` and the canvas's
/// `canvas.activate_alt`: Ctrl+Enter is Next position from any focus; Enter is Apply from one of the card's fields, the
/// page, the Preview tab or no focus, while no choice list is open.
pub(crate) fn keys(ctx: &egui::Context, shell: &ShellModel, events: &mut Vec<Event>) {
    if card(shell).is_none() {
        return;
    }
    let field = FIELDS
        .iter()
        .any(|n| ctx.memory(|m| m.has_focus(field_id(&text_of(n)))));
    let next = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
    let here = matches!(
        shell.key_focus(),
        None | Some(Focus::Canvas(_) | Focus::Stop(Stop::Preview))
    );
    let apply = !next
        && (field || (here && !ctx.text_edit_focused()))
        && crate::dialog::enter_may_submit(ctx)
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    if !next && !apply {
        return;
    }
    let action = if next { "fluid.drive_next" } else { "preview.apply" };
    events.push(Event::Action(action, json!({})));
}

/// The header's buttons, right-aligned in the reading order of the platform's footer with Next position after Apply
/// (Apply, Next position, Cancel on Windows and Linux): Apply greyed with `blocked`, Next position with it or with why
/// there is no next position.
pub(crate) fn header_buttons(ui: &mut Ui, d: &DriveCard, blocked: Option<&str>, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let size = Vec2::new(ui.available_width(), t.size_control);
    let next_blocked = blocked
        .map(str::to_owned)
        .or_else(|| d.next.as_ref().err().map(strings::render));
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        // Right to left: the last button of the reading order is added first.
        let order = crate::dialog::footer_order(crate::dialog::FooterPlatform::of(ui.ctx()), 1);
        for slot in order.into_iter().rev() {
            if slot == crate::dialog::Slot::Primary {
                let next = strings::text(key!("drive-next"));
                if components::button(ui, Kind::Secondary, next, next_blocked.as_deref(), 0.0).clicked() {
                    events.push(Event::Action("fluid.drive_next", json!({})));
                }
                let apply = strings::text(key!("card-apply"));
                if components::button(ui, Kind::Primary, apply, blocked, 0.0).clicked() {
                    events.push(Event::Action("preview.apply", json!({})));
                }
            } else if components::button(ui, Kind::Secondary, strings::text(key!("card-cancel")), None, 0.0)
                .clicked()
            {
                events.push(Event::Action("preview.cancel", json!({})));
            }
        }
    });
}

/// The card's fields under its lead (see the module documentation).
pub(crate) fn block(ui: &mut Ui, shell: &ShellModel, d: &DriveCard, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let labels = [
        key!("drive-position"),
        key!("drive-valve"),
        key!("drive-actuator"),
        key!("drive-extends"),
        key!("drive-function"),
        key!("drive-location"),
        key!("drive-cycles"),
        key!("drive-speed"),
        key!("drive-flow-control"),
        key!("drive-throttle"),
        key!("drive-sensors"),
        key!("drive-sensor-part"),
    ];
    let font = theme::font(&t.type_small);
    let widest = labels
        .iter()
        .map(|k| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(strings::text(*k).to_owned(), font.clone(), theme::NONE)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max)
        .ceil()
        .min(t.size_dialog_label);
    let rows = Rows { t: &t, label: widest };
    // `preview.rs`'s inset pads the left edge only; reserve matching room (and any scroll bar) on the right.
    let room = (ui.available_width() - t.space_4 - ui.spacing().scroll.bar_width).max(0.0);
    let window_w = ui.ctx().content_rect().width();
    let column = column_width(room, t.space_6, window_w);
    let tiles = 3.0 * TILE.x + 2.0 * t.space_2;
    let two = column >= rows.label + t.space_3 + tiles;
    // The left column's width: the Valve list lines up with the Actuator list under it.
    let first = if two {
        column
    } else if window_w >= crate::parts_place::WIDE {
        room
    } else {
        room.min(COLUMN_MAX)
    };
    // Position (a terminal's list) with the lead, or the stand-alone valve's tag.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        match &d.terminal {
            Some(_) => {
                let name = rows.label(ui, strings::text(key!("drive-position")));
                position_list(ui, d, name, events);
                ui.label(components::small_secondary(&t, d.lead()));
            }
            None => {
                rows.label(ui, strings::text(key!("drive-valve")));
                ui.label(components::small_secondary(&t, d.lead()));
            }
        }
    });
    // An empty position: the valve it is filled with.
    if !d.valves.is_empty() {
        ui.vertical(|ui| {
            ui.set_width(first);
            rows.row(ui, strings::text(key!("drive-valve")), |ui, name| {
                let now = d.cmd.fill.map(|f| f.as_uuid());
                let shown = d
                    .valves
                    .iter()
                    .find(|(id, _)| Some(*id) == now)
                    .map_or("", |(_, w)| w.as_str());
                list(ui, "drive-fill", name, shown, |ui| {
                    for (id, words) in &d.valves {
                        if components::choice_row(ui, Some(*id) == now, words).clicked() && Some(*id) != now {
                            events.push(set("fill", json!(id.to_string())));
                        }
                    }
                });
            });
        });
    }
    ui.add_space(t.space_3);
    if two {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(Vec2::new(column, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(column);
                left(ui, shell, &rows, d, events);
            });
            ui.add_space(t.space_6);
            ui.allocate_ui_with_layout(Vec2::new(column, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(column);
                right(ui, &rows, d, events);
            });
        });
    } else {
        ui.vertical(|ui| {
            ui.set_width(first);
            left(ui, shell, &rows, d, events);
            right(ui, &rows, d, events);
        });
    }
}

/// The label column of the card's rows.
struct Rows<'a> {
    t: &'a Tokens,
    /// Its width: the widest label, at most `size.dialog.label`.
    label: f32,
}

impl Rows<'_> {
    /// `text` in the label column, `size.control` high; its response names the control beside it.
    fn label(&self, ui: &mut Ui, text: &str) -> egui::Id {
        let t = self.t;
        ui.allocate_ui_with_layout(
            Vec2::new(self.label, t.size_control),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(self.label, t.size_control));
                ui.add(egui::Label::new(components::styled(text, &t.type_small, t.text_secondary)).truncate())
            },
        )
        .inner
        .id
    }

    /// A row: `label`, then `control` given the label's ID.
    fn row(&self, ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui, egui::Id)) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = self.t.space_3;
            let name = self.label(ui, label);
            control(ui, name);
        });
        ui.add_space(self.t.space_2);
    }
}

/// A choice list named by the label `name`, as wide as the row's room: `shown` whole where it fits, else cut after a
/// whole word with "…" and whole in its tooltip (doc 16a §6.27), so that a long description never widens the column.
fn list(ui: &mut Ui, salt: &str, name: egui::Id, shown: &str, rows: impl FnOnce(&mut Ui)) {
    let t = components::tokens(ui);
    let s = ui.spacing();
    let pad = 2.0 * s.button_padding.x;
    let width = (ui.available_width()
        - if ui.ctx().content_rect().width() >= crate::parts_place::WIDE {
            pad
        } else {
            0.0
        })
    .max(0.0);
    let icon = s.icon_width.max(t.icon_sm);
    let room = (width - icon - s.icon_spacing - pad).max(0.0);
    let cut = components::cut_after_word(ui, shown, &theme::font(&t.type_body), room);
    let combo = egui::ComboBox::from_id_salt(salt)
        .selected_text(cut.as_str())
        .width(width)
        .truncate();
    let r = components::choice(ui, combo, rows).response;
    let r = if cut == shown { r } else { r.tip(shown) };
    let _ = r.labelled_by(name);
}

/// The Position list: the terminal's positions (or the selected ones), each with what it holds, one that cannot drive
/// greyed with its reason beside it.
fn position_list(ui: &mut Ui, d: &DriveCard, name: egui::Id, events: &mut Vec<Event>) {
    let now = d.position();
    let shown = now.map(DriveCard::position_words).unwrap_or_default();
    let combo = egui::ComboBox::from_id_salt("drive-position").selected_text(shown);
    let r = components::choice(ui, combo, |ui| {
        for p in &d.positions {
            let on = now == Some(p);
            let words = DriveCard::position_words(p);
            match &p.reason {
                Some(reason) if !on => {
                    let r = ui
                        .add_enabled_ui(false, |ui| components::choice_row(ui, false, words))
                        .inner;
                    r.disabled_tip_beside(Some(strings::render(reason)));
                }
                _ => {
                    if components::choice_row(ui, on, words).clicked() && !on {
                        events.push(Event::Action(
                            "fluid.drive_set",
                            json!({ "position": p.position, "module": p.module.to_string() }),
                        ));
                    }
                }
            }
        }
    });
    let _ = r.response.labelled_by(name);
}

/// The rows of a part list `offers` choosing `now` for `field`, with New part… last.
fn part_rows(ui: &mut Ui, offers: &[(&str, Uuid)], now: Option<Uuid>, field: &str, events: &mut Vec<Event>) {
    for (words, id) in offers {
        if components::choice_row(ui, Some(*id) == now, *words).clicked() && Some(*id) != now {
            events.push(set(field, json!(id.to_string())));
        }
    }
    new_part(ui, field, events);
}

/// New part…, last in the part list that sets `field`: Parts on the cards that make such a part, its Save back here with
/// it chosen.
fn new_part(ui: &mut Ui, field: &str, events: &mut Vec<Event>) {
    ui.separator();
    if components::choice_row(ui, false, strings::text(key!("drive-new-part"))).clicked() {
        events.push(Event::Action("fluid.drive_part_new", json!({ "list": field })));
    }
}

/// The left column: Actuator, Extends with, Function, Location (in a project with one), Cycles per minute and Load.
fn left(ui: &mut Ui, shell: &ShellModel, rows: &Rows<'_>, d: &DriveCard, events: &mut Vec<Event>) {
    let t = rows.t;
    rows.row(ui, strings::text(key!("drive-actuator")), |ui, name| {
        let now = d.cmd.actuator.map(|a| a.as_uuid());
        let shown = d.actuator().map_or("", |a| a.words.as_str());
        list(ui, "drive-actuator", name, shown, |ui| {
            for (heading, offers) in d.actuators() {
                ui.label(components::small_tertiary(t, heading));
                let offers: Vec<(&str, Uuid)> = offers.iter().map(|o| (o.words.as_str(), o.part)).collect();
                for (words, id) in offers {
                    if components::choice_row(ui, Some(id) == now, words).clicked() && Some(id) != now {
                        events.push(set("actuator", json!(id.to_string())));
                    }
                }
            }
            new_part(ui, "actuator", events);
        });
    });
    if d.extends_shown() {
        rows.row(ui, strings::text(key!("drive-extends")), |ui, _| {
            let chosen = usize::from(d.cmd.extends == ExtendsParam::With12);
            let (track, _) =
                ui.allocate_exact_size(Vec2::new(t.size_dialog_label, t.size_control), Sense::hover());
            let name = strings::text(key!("drive-extends"));
            if let Some(i) = components::segmented(
                ui,
                track,
                egui::Id::unique("drive-extends"),
                name,
                &["14", "12"],
                chosen,
            ) {
                events.push(set("extends", json!(["14", "12"][i])));
            }
        });
    }
    rows.row(ui, strings::text(key!("drive-function")), |ui, name| {
        let value = d.cmd.function.as_deref().unwrap_or("");
        let label = (name, strings::text(key!("drive-function")));
        let width = ui.available_width();
        text_field(ui, shell, ("function", value), width, label, events);
    });
    if !d.locations.is_empty() {
        rows.row(ui, strings::text(key!("drive-location")), |ui, name| {
            let now = d.cmd.location.map(|l| l.as_uuid());
            let shown = (d.locations.iter())
                .find(|(id, _)| Some(*id) == now)
                .map_or("", |(_, code)| code.as_str());
            list(ui, "drive-location", name, shown, |ui| {
                for (id, code) in &d.locations {
                    if components::choice_row(ui, Some(*id) == now, code).clicked() && Some(*id) != now {
                        events.push(set("location", json!(code)));
                    }
                }
            });
        });
    }
    let duty = |v: &Option<Value>| match v {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    rows.row(ui, strings::text(key!("drive-cycles")), |ui, name| {
        let width = (ui.available_width() - t.space_3) / 2.0 - t.space_6;
        let label = (name, strings::text(key!("drive-cycles")));
        let cycles = duty(&d.cmd.cycles);
        let width = width.max(t.size_control * 2.0);
        text_field(ui, shell, ("cycles", &cycles), width, label, events);
        let load = ui.label(components::styled(
            strings::text(key!("drive-load")),
            &t.type_small,
            t.text_secondary,
        ));
        let label = (load.id, strings::text(key!("drive-load")));
        let width = ui.available_width() - t.space_6;
        text_field(ui, shell, ("load", &duty(&d.cmd.load)), width, label, events);
        ui.label(components::small_tertiary(
            t,
            strings::text(key!("drive-load-unit")),
        ));
    });
}

/// The right column: Speed's tiles and its part, Sensors and Sensor part.
fn right(ui: &mut Ui, rows: &Rows<'_>, d: &DriveCard, events: &mut Vec<Event>) {
    let t = rows.t;
    rows.row(ui, strings::text(key!("drive-speed")), |ui, _| {
        ui.spacing_mut().item_spacing.x = t.space_2;
        let tiles = [
            (SpeedParam::None, key!("drive-speed-none"), None),
            (SpeedParam::FlowControls, key!("drive-speed-flow"), None),
            (
                SpeedParam::ExhaustThrottles,
                key!("drive-speed-throttles"),
                d.throttles.as_ref().map(strings::render),
            ),
        ];
        for (speed, word, blocked) in tiles {
            if tile(
                ui,
                t,
                speed,
                strings::text(word),
                d.cmd.speed == speed,
                blocked.as_deref(),
            ) {
                let word = serde_json::to_value(speed).unwrap_or(Value::Null);
                events.push(set("speed", word));
            }
        }
    });
    let speed_parts = d.speed_parts();
    let label = match d.cmd.speed {
        SpeedParam::None => None,
        SpeedParam::FlowControls => Some(key!("drive-flow-control")),
        SpeedParam::ExhaustThrottles => Some(key!("drive-throttle")),
    };
    if let Some(label) = label {
        rows.row(ui, strings::text(label), |ui, name| {
            let now = d.cmd.speed_part.map(|p| p.as_uuid());
            let shown = speed_parts
                .iter()
                .find(|o| Some(o.part) == now)
                .map_or("", |o| o.words.as_str());
            let offers: Vec<(&str, Uuid)> = speed_parts
                .iter()
                .map(|o: &&DriveOffer| (o.words.as_str(), o.part))
                .collect();
            list(ui, "drive-speed-part", name, shown, |ui| {
                part_rows(ui, &offers, now, "speed_part", events);
            });
        });
    }
    rows.row(ui, strings::text(key!("drive-sensors")), |ui, _| {
        let words = [
            strings::text(key!("drive-sensors-none")),
            strings::text(key!("drive-sensors-retracted")),
            strings::text(key!("drive-sensors-extended")),
            strings::text(key!("drive-sensors-both")),
        ];
        let width = ui.available_width();
        let (track, _) = ui.allocate_exact_size(Vec2::new(width, t.size_control), Sense::hover());
        let name = strings::text(key!("drive-sensors"));
        if let Some(i) = components::segmented(
            ui,
            track,
            egui::Id::unique("drive-sensors"),
            name,
            &words,
            d.sensors(),
        ) {
            events.push(set("sensors", json!(SENSOR_CHOICES[i])));
        }
    });
    if d.sensors() != 0 {
        rows.row(ui, strings::text(key!("drive-sensor-part")), |ui, name| {
            let now = d.cmd.sensor_part.map(|p| p.as_uuid());
            let shown = d
                .sensor_parts
                .iter()
                .find(|(id, _)| Some(*id) == now)
                .map_or("", |(_, w)| w.as_str());
            let offers: Vec<(&str, Uuid)> = d.sensor_parts.iter().map(|(id, w)| (w.as_str(), *id)).collect();
            list(ui, "drive-sensor-part", name, shown, |ui| {
                part_rows(ui, &offers, now, "sensor_part", events);
            });
        });
    }
}

/// The typed field of the card setting `name`, on `value`, `width` wide, with its label's ID and text.
fn text_field(
    ui: &mut Ui,
    shell: &ShellModel,
    (name, value): (&str, &str),
    width: f32,
    (label, words): (egui::Id, &str),
    events: &mut Vec<Event>,
) {
    let height = components::tokens(ui).size_control;
    TypedField::new(text_of(name), words, value).show(ui, shell, events, |ui, e| {
        ui.add(e.desired_width(width.max(0.0)).min_size(Vec2::new(0.0, height)))
            .labelled_by(label)
    });
}

/// A picture tile of Speed, [`TILE`] with `word` under it: the chosen one with a 2-px `color.accent` border, one with a
/// reason (`blocked`) at 40 % with the reason as its tooltip. Whether it was clicked to be chosen.
fn tile(ui: &mut Ui, t: &Tokens, speed: SpeedParam, word: &str, chosen: bool, blocked: Option<&str>) -> bool {
    let word_height = t.type_small.line + t.space_1;
    let sense = if blocked.is_some() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(TILE.x, TILE.y + word_height), sense);
    let label = word.to_owned();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, blocked.is_none(), chosen, &label)
    });
    let painter = ui.painter_at(rect.expand(t.focus_width));
    let opacity = if blocked.is_some() { 0.4 } else { 1.0 };
    let c = |r: Rgba| r.color32().gamma_multiply(opacity);
    let frame = egui::Rect::from_min_size(rect.min, TILE);
    painter.rect_filled(frame, theme::radius(t.radius_md), c(t.surface_panel));
    if response.hovered() && blocked.is_none() && !chosen {
        painter.rect_filled(frame, theme::radius(t.radius_md), t.state_hover.color32());
    }
    let (width, colour) = if chosen {
        (2.0, t.accent)
    } else {
        (t.border_width, t.border_default)
    };
    painter.rect_stroke(
        frame,
        theme::radius(t.radius_md),
        egui::Stroke::new(width, c(colour)),
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        crate::focus::note_ring(ui.ctx(), response.id);
        painter.rect_stroke(
            frame.expand(t.focus_width),
            theme::radius(t.radius_md),
            theme::stroke(t.focus_width, t.focus),
            egui::StrokeKind::Inside,
        );
    }
    picture(
        &painter,
        frame,
        speed,
        egui::Stroke::new(1.5, c(t.text_secondary)),
    );
    let text_colour = if chosen { t.text_primary } else { t.text_secondary };
    painter.text(
        egui::pos2(frame.center().x, frame.bottom() + word_height / 2.0),
        egui::Align2::CENTER_CENTER,
        word,
        theme::font(&t.type_small),
        c(text_colour),
    );
    response.disabled_tip(blocked).clicked() && !chosen
}

/// Speed's picture in `frame`: a cylinder lying above, a valve below and its two working lines between them, plain
/// (None), each through a one-way flow control (Flow controls), or with a throttle under each exhaust (Exhaust
/// throttles).
fn picture(painter: &egui::Painter, frame: egui::Rect, speed: SpeedParam, stroke: egui::Stroke) {
    let at = |x: f32, y: f32| egui::pos2(frame.center().x + x, frame.top() + y);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let r = egui::Rect::from_min_max(at(x0, y0), at(x1, y1));
        painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
    };
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    };
    rect(-20.0, 4.0, 20.0, 12.0);
    line((0.0, 8.0), (30.0, 8.0));
    rect(-16.0, 32.0, 16.0, 40.0);
    for x in [-10.0, 10.0] {
        line((x, 12.0), (x, 32.0));
    }
    // A throttle on a line at (x, y): the line pinched between two arcs, an arrow across them.
    let throttle = |x: f32, y: f32| {
        for side in [-1.0, 1.0] {
            let arc: Vec<egui::Pos2> = (0..=6)
                .map(|k| {
                    let a = std::f32::consts::PI * (k as f32 / 6.0 - 0.5);
                    at(x + side * (3.0 - 2.0 * a.cos()), y + 4.0 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
        }
        line((x - 4.0, y + 4.0), (x + 4.0, y - 4.0));
    };
    match speed {
        SpeedParam::None => {}
        SpeedParam::FlowControls => {
            for x in [-10.0, 10.0] {
                rect(x - 5.0, 16.0, x + 5.0, 28.0);
                throttle(x, 22.0);
            }
        }
        SpeedParam::ExhaustThrottles => {
            for x in [-8.0, 8.0] {
                line((x, 40.0), (x, 44.0));
                throttle(x, 49.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{COLUMN_MAX, column_width};

    #[test]
    fn drive_card_columns_grow_at_2560() {
        assert_eq!(column_width(1400.0, 24.0, 1920.0), COLUMN_MAX);
        assert_eq!(column_width(1400.0, 24.0, 2560.0), 688.0);
    }
}
