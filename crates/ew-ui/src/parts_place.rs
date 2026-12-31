// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts, the one place for parts (doc 07 §5, doc 16a §6.27): its command row (the Part tab), the list with its scopes
//! and filters, the open part's sheet (the strip of where the person came from, the heading, the lock line of a part
//! that is not his, the contents list and the groups one under another, in two columns at 2560 × 1440), and the pictures
//! beside it (the schematic, the front in the cabinet) with Ready for, or the card of what Save changes. A field sends
//! `parts.field`, a table's row `parts.row`, Enter in a field Save (`parts.save`).

use egui::{Key, RichText, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use ew_viewmodel::command_bar::{ButtonKind, CommandButton, CommandSize};
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::ew_api::part_fields::Group;
use ew_viewmodel::ew_api::parts::{Lives, PartFound, PartScope};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::parts::parts_place::{group_hint, group_line, lives_words, table_hint, table_title};
use ew_viewmodel::shell::parts_place_state::{Asking, OpenSheet, PartsPlace};
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::{count_key, key, strings};
use serde_json::json;

use crate::app::Event;
use crate::components;
use crate::components::Tip as _;
use crate::fields::{TypedField, kept_field, view_field};
use crate::icons::IconId;
use crate::part_dialog::elide_to;
use crate::theme;

mod documents;
mod kinds;
mod many;
mod pictures;
mod pins;
mod set;
mod stock;
mod strip;
mod symbols;
mod tables;

pub(crate) use kinds::{add_pin, enter_next};
use kinds::{bus_section, cable_section, pins_section, plc_section, plug_section};
use pictures::pictures_column;
pub(crate) use strip::drawing_strip;
use strip::strip;
use symbols::{pieces_section, symbol_shelf};
use tables::declared_table;

// --- the place's screen (composition) ---

/// The width of the list at 1920 × 1080, and at 2560 × 1440 (doc 07 §5.1).
const LIST_WIDTH: [f32; 2] = [360.0, 420.0];
/// The width of the drawing's left pane, which takes the list's place while a drawing shows (doc 07 §5.6): its short
/// sheet and its tables read whole; it grows to 2560 × 1440 as the list does.
pub(crate) const DRAWING_PANE_WIDTH: [f32; 2] = [416.0, 476.0];
/// The width of the pictures.
const PICTURES_WIDTH: [f32; 2] = [500.0, 560.0];
/// The width of the sheet while a document is read beside it (doc 07 §5.15).
const BESIDE_READER: [f32; 2] = [808.0, 1000.0];
/// What a narrow window leaves the document first, the width of its strip's controls, and the sheet at the least.
const READER_LEAST: f32 = 800.0;
const SHEET_LEAST: f32 = 400.0;
/// The width of the sheet's contents list (doc 16a §6.27).
const CONTENTS_WIDTH: f32 = 168.0;
/// The widest sheet, in one column and in two.
const SHEET_WIDTH: [f32; 2] = [1000.0, 1380.0];
/// The window width from which the place is laid out for 2560 × 1440.
pub(crate) const WIDE: f32 = 2200.0;
/// The narrowest the value of a sheet field is where the contents list stands beside the fields: narrower, the list
/// stacks above them and the fields take the card's width.
const FIELD_MIN: f32 = 200.0;

/// The place's view state: the group the sheet scrolls to on the next frame.
#[derive(Default)]
pub(crate) struct PlaceView {
    scroll_to: Option<Group>,
    anchored_group: Option<Group>,
    /// The open part the view last showed, so that a part opened at a group scrolls there once.
    seen: Option<(Uuid, u64, Option<Group>)>,
    /// The opening and how many of its refused Saves the view has brought the cell of into view.
    refusals_shown: (u64, u64),
}

/// A command's name and, on the next line of its tooltip, what it does that the command beside it does not.
fn with_hint(name: strings::Key<'_>, hint: strings::Key<'_>) -> String {
    format!("{}\n{}", strings::text(name), strings::text(hint))
}

/// One command of the place's bar: a large or small button by its action and label; greyed with `reason`.
fn place_command(
    ui: &mut Ui,
    id: &'static str,
    label: &str,
    icon: &'static str,
    size: CommandSize,
    reason: Option<String>,
) -> egui::Response {
    crate::command_bar::inline_command(
        ui,
        &CommandButton {
            id,
            label: label.to_owned(),
            bar_label: label.split('\n').next().unwrap_or(label).to_owned(),
            icon,
            size,
            shortcut: String::new(),
            enabled: reason.is_none(),
            reason,
            checked: false,
            topic: Some("parts"),
            kind: ButtonKind::Plain,
        },
    )
}

/// The shell's reason why action `id` cannot run now, in words (Parts' bars, its Part tab's and its drawing's).
pub(crate) fn refusal(shell: &ShellModel, id: &str) -> Option<String> {
    ew_viewmodel::actions::find(id)
        .and_then(|m| m.enabled_now(shell).err())
        .map(|t| strings::render(&t))
}

/// The place's command row (the Part tab, doc 07 §5.1): Back; New part, Another like it; Make my own, Keep in my parts;
/// Remove; at the right end Discard and the next step, Save.
pub(crate) fn toolbar(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
    let Some(place) = shell.parts_place() else {
        return;
    };
    let t = theme::current(ui.ctx());
    ui.spacing_mut().item_spacing = vec2(t.space_1, t.space_1);
    let open = place.sheet.as_ref();
    let push = |events: &mut Vec<Event>, id: &'static str| events.push(Event::Action(id, json!({})));
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        if place_command(
            ui,
            "parts.back",
            place.back_label(),
            "arrow-left",
            CommandSize::Large,
            None,
        )
        .clicked()
        {
            push(events, "parts.back");
        }
        bar_divider(ui);
        if place_command(
            ui,
            "parts.new",
            strings::text(key!("parts-new")),
            "plus",
            CommandSize::Large,
            None,
        )
        .clicked()
        {
            push(events, "parts.new");
        }
        let like_reason = open
            .is_none()
            .then(|| strings::text(key!("reason-no-part-open")).to_owned());
        if place_command(
            ui,
            "parts.like",
            &with_hint(key!("parts-like-this"), key!("parts-like-this-hint")),
            "copy",
            CommandSize::Large,
            like_reason,
        )
        .clicked()
        {
            events.push(Event::Action("parts.new", json!({ "like": true })));
        }
        // A symbol of his own, drawn at once (doc 07 §5.6).
        if place_command(
            ui,
            "parts.new_symbol",
            strings::text(key!("parts-new-symbol")),
            "pencil",
            CommandSize::Large,
            refusal(shell, "parts.new_symbol"),
        )
        .clicked()
        {
            push(events, "parts.new_symbol");
        }
        bar_divider(ui);
        // The doors (doc 07 §3.6): a table, an EPLAN parts file, an outline drawing, a symbol file.
        if place_command(
            ui,
            "parts.import",
            strings::text(key!("parts-import")),
            "database-import",
            CommandSize::Large,
            refusal(shell, "parts.import"),
        )
        .clicked()
        {
            push(events, "parts.import");
        }
        if place_command(
            ui,
            "parts.export",
            strings::text(key!("parts-export")),
            "table",
            CommandSize::Large,
            refusal(shell, "parts.export"),
        )
        .clicked()
        {
            push(events, "parts.export");
        }
        bar_divider(ui);
        let own = with_hint(key!("parts-own-from"), key!("parts-own-hint"));
        for (id, words, icon) in [
            ("parts.own", own.as_str(), "file-plus"),
            ("parts.keep", strings::text(key!("parts-keep")), "folder-plus"),
            // Another part for every device of this project that uses it (doc 07 §5.11).
            ("part.replace", strings::text(key!("parts-replace")), "refresh"),
            ("parts.remove", strings::text(key!("parts-remove")), "trash-x"),
        ] {
            // With no project nothing is kept from one.
            if id == "parts.keep" && shell.parts_without_project() {
                continue;
            }
            if place_command(ui, id, words, icon, CommandSize::Large, refusal(shell, id)).clicked() {
                push(events, id);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let save = place.save_label();
            if components::button(
                ui,
                components::Kind::Primary,
                &save,
                refusal(shell, "parts.save").as_deref(),
                0.0,
            )
            .clicked()
            {
                events.push(save_event(open));
            }
            // His own of a part devices use: the other of Save, which leaves those devices on the part they have, and
            // Save and use for.
            if let Some((o, label)) = open.and_then(|o| Some((o, o.use_label()?))) {
                ui.add_space(t.space_2);
                if components::button(
                    ui,
                    components::Kind::Secondary,
                    if o.use_first {
                        strings::text(key!("parts-save"))
                    } else {
                        &label
                    },
                    refusal(shell, "parts.save").as_deref(),
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("parts.save", json!({ "use": !o.use_first })));
                }
            }
            // A new cable type's next size of the series beside Save: everything kept but the number and the
            // cross-section.
            if open.is_some_and(|o| o.sheet.new && o.bus_part.is_none() && o.sheet.text("kind") == "cable") {
                ui.add_space(t.space_2);
                if components::button(
                    ui,
                    components::Kind::Secondary,
                    strings::text(key!("part-save-another")),
                    refusal(shell, "parts.save").as_deref(),
                    0.0,
                )
                .clicked()
                {
                    events.push(Event::Action("parts.save", json!({ "another": true })));
                }
            }
            ui.add_space(t.space_2);
            if components::button(
                ui,
                components::Kind::Secondary,
                strings::text(key!("parts-discard")),
                refusal(shell, "parts.discard").as_deref(),
                0.0,
            )
            .clicked()
            {
                push(events, "parts.discard");
            }
        });
    });
}

/// The sheet's next step, as its main button says it: Save, or Save and use for the devices of the part it was made
/// from.
fn save_event(open: Option<&OpenSheet>) -> Event {
    match open.is_some_and(|o| o.use_first && o.use_label().is_some()) {
        true => Event::Action("parts.save", json!({ "use": true })),
        false => Event::Action("parts.save", json!({})),
    }
}

/// The divider between two groups of the place's bar.
fn bar_divider(ui: &mut Ui) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(
        vec2(2.0 * t.space_2 + t.border_width, t.size_command_large_height),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        theme::stroke(t.border_width, t.border_subtle),
    );
}

impl PlaceView {
    /// The place (doc 07 §5.1): the list on the left, the open part's sheet in the middle, its pictures and Ready for
    /// on the right. While a document is read, the sheet stands on the left and the reader takes the rest.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        reader: &mut crate::reader::ReaderView,
        events: &mut Vec<Event>,
    ) {
        let Some(place) = shell.parts_place() else {
            return;
        };
        let t = theme::current(ui.ctx());
        let wide = usize::from(ui.ctx().content_rect().width() >= WIDE);
        let full = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(full, theme::SQUARE, t.canvas_surround.color32());
        if shell.reader().is_some() {
            let width = BESIDE_READER[wide].min((full.width() - READER_LEAST).max(SHEET_LEAST));
            let left = egui::Rect::from_min_size(full.min, vec2(width, full.height()));
            self.sheet_pane(ui, shell, place, (left, false), events);
            let right = egui::Rect::from_min_max(pos2(left.right(), full.top()), full.max);
            ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
                reader.show(ui, shell, events)
            });
            ui.allocate_rect(full, Sense::hover());
            return;
        }
        let list = egui::Rect::from_min_size(full.min, vec2(LIST_WIDTH[wide], full.height()));
        let pictures =
            egui::Rect::from_min_max(pos2(full.right() - PICTURES_WIDTH[wide], full.top()), full.max);
        let middle = egui::Rect::from_min_max(
            pos2(list.right(), full.top()),
            pos2(pictures.left(), full.bottom()),
        );
        use ew_viewmodel::shell::{Focus, Stop};
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            crate::focus::node_in(
                ui,
                shell,
                Focus::Stop(Stop::PartsList),
                list,
                strings::text(key!("pane-parts-list")),
            );
            list_column(ui, shell, place, events)
        });
        self.sheet_pane(ui, shell, place, (middle, wide == 1), events);
        ui.scope_builder(
            UiBuilder::new().max_rect(pictures.shrink2(vec2(t.space_3, t.space_3))),
            |ui| {
                pictures_column(ui, shell, place, events);
            },
        );
        ui.allocate_rect(full, Sense::hover());
    }

    /// The sheet's pane in `rect`, in two columns where `two`.
    fn sheet_pane(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        place: &PartsPlace,
        (rect, two): (egui::Rect, bool),
        events: &mut Vec<Event>,
    ) {
        use ew_viewmodel::shell::{Focus, Stop};
        let t = theme::current(ui.ctx());
        ui.scope_builder(
            UiBuilder::new().max_rect(rect.shrink2(vec2(t.space_4, t.space_3))),
            |ui| {
                ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                crate::focus::node_in(
                    ui,
                    shell,
                    Focus::Stop(Stop::PartsSheet),
                    rect,
                    strings::text(key!("pane-parts-sheet")),
                );
                self.sheet_column(ui, shell, place, two, events);
            },
        );
    }

    /// The middle column: the strip, the heading, the lock line, the contents list and the groups of the sheet.
    fn sheet_column(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        place: &PartsPlace,
        two: bool,
        events: &mut Vec<Event>,
    ) {
        let t = theme::current(ui.ctx());
        if let Some(sentence) = place.strip() {
            strip(ui, &sentence, place.back_label(), events);
            ui.add_space(t.space_3);
        }
        // The set an import brought, with its first step (doc 07 §5.9).
        if let (true, Some(shown)) = (place.set_shown(), place.set.as_deref()) {
            let width = ui
                .available_width()
                .min(SHEET_WIDTH[usize::from(two)] + CONTENTS_WIDTH);
            set::middle(ui, shell, shown, width, events);
            return;
        }
        // Several parts selected: the fields they share (doc 07 §5.9).
        if let Some(many) = place.many.as_deref() {
            let width = ui
                .available_width()
                .min(SHEET_WIDTH[usize::from(two)] + CONTENTS_WIDTH);
            many::middle(ui, many, width, events);
            return;
        }
        let Some(open) = &place.sheet else {
            if let Some(asking) = place.asking {
                question(ui, asking, place.asked_at, two, events);
                return;
            }
            // In the Workshop stock, where the stock is changed: in the list.
            let none = if place.shelf_symbols {
                key!("parts-symbols-none-open")
            } else if place.scope == PartScope::Stock {
                key!("parts-stock-none-open")
            } else {
                key!("parts-none-open")
            };
            ui.add_space(t.space_6);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(strings::text(none)).color(t.text_secondary.color32()));
            });
            return;
        };
        // Over the sheet, not in it: a part opened at a field far down says there too why it cannot be changed.
        if let (false, Some(line)) = (open.read_only, lock_line(open)) {
            let own = strings::text(key!("parts-own-from"));
            strip::strip_with(ui, line, own, ("parts.own", json!({})), events);
            ui.add_space(t.space_3);
        }
        let key = (open.sheet.copy, open.opened, open.group);
        // A part opened anew shows from its top, or at the group it was opened at.
        let anew = self.seen != Some(key);
        if anew {
            self.seen = Some(key);
            self.scroll_to = open.group;
            self.anchored_group = open.group;
        }
        let width = ui
            .available_width()
            .min(SHEET_WIDTH[usize::from(two)] + CONTENTS_WIDTH);
        let rect = egui::Rect::from_min_size(
            pos2(ui.max_rect().center().x - width / 2.0, ui.cursor().top()),
            vec2(width, ui.available_height()),
        );
        ui.painter()
            .rect_filled(rect, theme::radius(t.radius_lg), t.surface_panel.color32());
        let groups = sheet_groups(open);
        // Where the card is too narrow for the contents list beside the sheet's fields (or, beside a document, would
        // leave its schematic table narrower than 700 px), the list stands above them as a wrapped row: a column of the
        // sheet never wraps by the character (doc 16a §6.27).
        let gutter = ui.spacing().scroll.bar_width + t.space_2;
        let beside = CONTENTS_WIDTH + t.space_4 + crate::parts_sheet::LABEL + t.space_3 + FIELD_MIN + gutter;
        let inner_w = rect.width() - 2.0 * t.space_4;
        let stacked = inner_w < beside
            || (shell.reader().is_some() && inner_w - CONTENTS_WIDTH - t.space_4 - gutter < 700.0);
        ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(t.space_4)), |ui| {
            ui.with_layout(
                if stacked {
                    egui::Layout::top_down(egui::Align::Min)
                } else {
                    egui::Layout::left_to_right(egui::Align::TOP)
                },
                |ui| {
                    if stacked {
                        ui.horizontal_wrapped(|ui| self.contents(ui, open, &groups, true, events));
                        ui.add_space(t.space_3);
                    } else {
                        ui.allocate_ui_with_layout(
                            vec2(CONTENTS_WIDTH, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(CONTENTS_WIDTH);
                                ui.add_space(t.space_7);
                                self.contents(ui, open, &groups, false, events);
                            },
                        );
                        ui.add_space(t.space_4);
                    }
                    // Scroll once to the group chosen in the contents list (or opened at), then clear so a group near the
                    // bottom that cannot reach the top edge does not keep requesting repaints every frame.
                    let scroll_to = self.scroll_to.take();
                    // The field that has the focus names itself again as it is drawn (Ready for lights its features).
                    crate::parts_sheet::forget_focus(ui.ctx());
                    let sent = events.len();
                    // Each opening has a scroll of its own: a part opened anew starts at its top.
                    let min_pad = 2.0 * t.size_row;
                    let gutter = ui.spacing().scroll.bar_width + t.space_2;
                    // A Save that was refused brings the cell it names into view, once for each refusal.
                    if (open.opened, open.refused.0) != self.refusals_shown {
                        self.refusals_shown = (open.opened, open.refused.0);
                        if let Some(field) = &open.refused.1 {
                            crate::parts_sheet::bring(ui.ctx(), field);
                        }
                    }
                    // The message line stands under the scrolling sheet, always in view (doc 16a §6.5): what the last
                    // Save refused, else the newest message of a field.
                    let foot = open
                        .foot_message()
                        .map(|m| ew_viewmodel::shell::parts_place_state::Says {
                            kind: ew_viewmodel::shell::parts_place_state::SaysKind::Error,
                            line: m.clone(),
                            whole: m,
                        });
                    let line_h =
                        crate::parts_sheet::pinned_line_height(ui, foot.as_ref(), ui.available_width());
                    let shown = ui
                        .vertical(|ui| {
                            let room = (ui.available_height() - line_h - t.space_3).max(t.size_row);
                            // Beside a document the sheet is narrow: a table wider than it scrolls sideways, not cut off.
                            let shown = ScrollArea::new([shell.reader().is_some(), true])
                                .id_salt(("parts-sheet", open.opened))
                                .auto_shrink([false, false])
                                .max_height(room)
                                .show(ui, |ui| {
                                    egui::Frame::new()
                                        .inner_margin(egui::Margin {
                                            right: crate::theme::margin_px(gutter),
                                            ..egui::Margin::ZERO
                                        })
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                heading(ui, shell, place, open, events);
                                                let mut anchored_top = None;
                                                let body =
                                        |ui: &mut Ui,
                                         groups: &[Group],
                                         anchored_top: &mut Option<f32>,
                                         events: &mut Vec<Event>| {
                                            // Each group wraps its texts at the card's width, even where a row of a group above
                                            // ran wider (a helper text ran past the card's edge, cut); its buttons keep their own
                                            // width, as in one column.
                                            let width = ui.available_width();
                                            for g in groups {
                                                let r = ui
                                                    .vertical(|ui| {
                                                        ui.set_max_width(width);
                                                        group_body(ui, shell, open, *g, anew, events);
                                                    })
                                                    .response;
                                                if self.anchored_group == Some(*g) {
                                                    *anchored_top = Some(r.rect.top());
                                                }
                                                if scroll_to == Some(*g) {
                                                    r.scroll_to_me(Some(egui::Align::TOP));
                                                }
                                                // The group is a region named by its heading, as wide as the room it was given.
                                                let room = egui::Rect::from_min_max(
                                                    r.rect.min,
                                                    pos2(r.rect.left() + width, r.rect.bottom()),
                                                );
                                                let name = strings::text(strings::Key::run_time(g.word()));
                                                ui.interact(
                                                    room,
                                                    ui.scope_id().with(("parts-group", g.name())),
                                                    Sense::hover(),
                                                )
                                                .widget_info(|| {
                                                    egui::WidgetInfo::labeled(egui::Role::Group, true, name)
                                                });
                                            }
                                        };
                                                // In two columns the groups between two that span both stand side by side, the first
                                                // half on the left; a group of its own spans both.
                                                let mut rest = &groups[..];
                                                while !rest.is_empty() {
                                                    let side = if two {
                                                        rest.iter()
                                                            .take_while(|g| !spans_both_columns(open, **g))
                                                            .count()
                                                    } else {
                                                        rest.len()
                                                    };
                                                    let (run, after) = rest.split_at(side.max(1));
                                                    if two && run.len() > 1 {
                                                        let half = run.len().div_ceil(2);
                                                        ui.columns(2, |cols| {
                                                            body(
                                                                &mut cols[0],
                                                                &run[..half],
                                                                &mut anchored_top,
                                                                events,
                                                            );
                                                            body(
                                                                &mut cols[1],
                                                                &run[half..],
                                                                &mut anchored_top,
                                                                events,
                                                            );
                                                        });
                                                    } else {
                                                        body(ui, run, &mut anchored_top, events);
                                                    }
                                                    rest = after;
                                                }
                                                // Breathing room past the last group, or runway so a late Contents link can align to the top.
                                                let pad = anchored_top.map_or(min_pad, |top| {
                                                    (ui.clip_rect().height() - (ui.cursor().top() - top))
                                                        .max(min_pad)
                                                });
                                                ui.add_space(pad);
                                                keep_in_place(ui, sent, events);
                                                pad
                                            })
                                            .inner
                                        })
                                        .inner
                                });
                            // The sheet's one rule for its cells: each whose text the sheet refuses carries the mark.
                            crate::parts_sheet::mark_cells(ui, &open.sheet, shown.inner_rect);
                            ui.add_space(t.space_3);
                            crate::parts_sheet::pinned_line(ui, foot.as_ref());
                            shown
                        })
                        .inner;
                    let pad = shown.inner;
                    if scroll_to.is_none()
                        && pad > min_pad
                        && shown.state.clamped_offset().y + shown.inner_rect.height()
                            <= shown.content_size.y - (pad - min_pad)
                    {
                        self.anchored_group = None;
                    }
                },
            );
        });
    }

    /// The sheet's contents list: a link to each group, with the dot of what it lacks, then the groups a part of its
    /// kind may have and does not show yet; one to a line, or, `inline`, one after the other in the row `ui` wraps.
    fn contents(
        &mut self,
        ui: &mut Ui,
        open: &OpenSheet,
        groups: &[Group],
        inline: bool,
        events: &mut Vec<Event>,
    ) {
        let t = theme::current(ui.ctx());
        for g in groups {
            let lacks = open
                .lacks
                .iter()
                .any(|l| l.is_warning() && l.fields.iter().any(|f| f.group == *g));
            let name = strings::text(strings::Key::run_time(g.word()));
            let spoken = strings::format(key!("part-section-name"), &[name]);
            let chip = |ui: &mut Ui| {
                let r = head_chip(ui, false, name);
                if lacks {
                    dot(ui, t.warning.color32());
                }
                r
            };
            let r = if inline {
                chip(ui)
            } else {
                ui.horizontal(chip).inner
            };
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &spoken));
            if r.clicked() {
                self.scroll_to = Some(*g);
                self.anchored_group = Some(*g);
            }
        }
        // The groups a part of its kind may have and does not show yet (network ports, a PLC section).
        if open.editable() {
            for g in open.sheet.groups_to_add() {
                let name = strings::text(strings::Key::run_time(g.word()));
                let words = strings::format(key!("parts-add-group"), &[name]);
                if ui
                    .add(
                        egui::Button::new(RichText::new(words).color(t.text_secondary.color32()))
                            .frame(false),
                    )
                    .clicked()
                {
                    events.push(Event::Action("parts.row", json!({ "group": g.name() })));
                }
            }
        }
    }
}

/// The control a person used keeps its place on the screen (doc 07 §5.4, rule 4): where the sheet sent a change in
/// this frame (`events` from `sent` on), the widget that sent it (the field with the focus, else the one clicked) and
/// its top are kept; in the frame after, the sheet built anew, the scroll takes back what that widget moved. A row
/// added is not: the rows above it stand, and the new row comes into view itself ([`focus_added_row`]). Called last in
/// the sheet's scroll area.
fn keep_in_place(ui: &mut Ui, sent: usize, events: &[Event]) {
    let key = egui::Id::unique("parts-sheet-kept-control");
    if let Some((id, top)) = ui.data(|d| d.get_temp::<(egui::Id, f32)>(key)) {
        ui.data_mut(|d| d.remove::<(egui::Id, f32)>(key));
        if let Some(now) = ui.ctx().read_response(id) {
            let moved = now.rect.top() - top;
            if moved.abs() > 0.5 {
                ui.scroll_with_delta(vec2(0.0, -moved));
            }
        }
    }
    let new = events.get(sent..).unwrap_or_default();
    let changed = new
        .iter()
        .any(|e| matches!(e, Event::Action(a, _) if matches!(*a, "parts.field" | "parts.row")));
    let added = new.iter().any(|e| {
        matches!(e, Event::Action("parts.row", p) if p.get("table").is_some() && p.get("remove").is_none())
    });
    if !changed || added {
        return;
    }
    let ctx = ui.ctx().clone();
    let used = ctx
        .memory(|m| m.focused())
        .or_else(|| ctx.interaction_snapshot(|i| i.clicked));
    if let Some((id, r)) = used.and_then(|id| ctx.read_response(id).map(|r| (id, r))) {
        ui.data_mut(|d| d.insert_temp(key, (id, r.rect.top())));
    }
}

/// The memory key of the row an Add asked for: its table and its index.
fn added_row() -> egui::Id {
    egui::Id::unique("parts-sheet-added-row")
}

/// Add under `table` of `rows` rows was pressed: the row it adds takes the keys as it is drawn ([`focus_added_row`]).
pub(crate) fn ask_added_row(ctx: &egui::Context, table: &str, rows: usize) {
    ctx.data_mut(|d| d.insert_temp(added_row(), (table.to_owned(), rows)));
}

/// `r` is the first control of row `i` of `table`: the row an Add asked for takes the keys and is scrolled into view
/// no further than it must (doc 07 §5.4, rule 4); the ask is spent by it.
pub(crate) fn focus_added_row(r: &egui::Response, table: &str, i: usize) {
    let asked = r.ctx.data(|d| d.get_temp::<(String, usize)>(added_row()));
    if asked.is_some_and(|(t, n)| t == table && n == i) {
        r.ctx.data_mut(|d| d.remove::<(String, usize)>(added_row()));
        r.request_focus();
        r.scroll_to_me(None);
    }
}

/// Whether `group` holds a table whose least width is more than one of the two columns of 2560 × 1440 holds, the
/// pieces of On the schematic and Connection points (doc 16a §6.27): it spans both columns.
fn spans_both_columns(open: &OpenSheet, group: Group) -> bool {
    let d = &open.sheet;
    (group == Group::Schematic && d.drawn_as_pieces() && !d.drawn_as_levels())
        || (d.tables.iter())
            .any(|x| x.group == group && (x.key.is_some() || x.path == "accessories") && d.shows(x.path))
}

/// The groups of the open part's sheet, in its order, About last when it holds something ([`about_facts`]).
fn sheet_groups(open: &OpenSheet) -> Vec<Group> {
    let mut groups = open.sheet.sections();
    if !about_facts(&open.sheet).is_empty() {
        groups.push(Group::About);
    }
    groups
}

/// A 16-px icon in `colour` (Ready for's check and warning, a lacking field's warning): never colour alone.
pub(crate) fn mark(ui: &mut Ui, id: IconId, colour: egui::Color32) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(t.icon_sm, t.icon_sm), Sense::hover());
    crate::icons::paint(ui.painter(), id, rect, colour, t.icon_stroke);
}

/// The 16-px dash of what reads nothing of the part, or of a line that says no more than what is (Ready for, What was
/// read).
fn dash(ui: &mut Ui) {
    let t = theme::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(t.icon_sm, t.icon_sm), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(rect.width() / 4.0),
        rect.center().y,
        theme::stroke(t.icon_stroke, t.text_tertiary),
    );
}

/// The 7-px dot of a group that lacks something (doc 16a §6.27).
fn dot(ui: &mut Ui, colour: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, colour);
}

/// The heading of the sheet: the part number over its description and maker, with where it lives, whether it is
/// saved and which devices use it at its right.
fn heading(ui: &mut Ui, shell: &ShellModel, place: &PartsPlace, open: &OpenSheet, events: &mut Vec<Event>) {
    let _ = place;
    let t = theme::current(ui.ctx());
    let title = open.title();
    let chips = heading_chips(open);
    // The chips stand at the title's right where title and chips fit on one line, else under the title as a wrapped
    // row: never over it.
    let chips_width: f32 = chips
        .iter()
        .map(|(words, _)| components::caption_chip_layout(ui, &t, words).1.x)
        .sum::<f32>()
        + chips.len().saturating_sub(1) as f32 * ui.spacing().item_spacing.x;
    let title_width = ui.fonts_mut(|f| {
        f.layout_no_wrap(title.clone(), theme::font(&t.type_title), theme::NONE)
            .size()
            .x
    });
    let beside = title_width + t.space_4 + chips_width <= ui.available_width();
    let title_lines = |ui: &mut Ui| {
        ui.label(RichText::new(title.clone()).font(theme::font(&t.type_title)));
        let sub = [open.sheet.text("description"), open.sheet.text("manufacturer")]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
        // The subtitle keeps one line's height, empty or not, so the sheet under it does not jump when the
        // description or the maker is typed or emptied; a long one is cut to the line, leaving the chips room.
        let row = ui.text_style_height(&egui::TextStyle::Body);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width() * 0.6, row),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_height(row);
                ui.add(egui::Label::new(RichText::new(sub).color(t.text_secondary.color32())).truncate());
            },
        );
    };
    let draw_chip =
        |ui: &mut Ui, (words, device): &(String, Option<Uuid>), events: &mut Vec<Event>| match device {
            Some(device) => {
                if link_chip(ui, words).clicked() {
                    events.push(Event::Action("parts.back", json!({ "show": device.to_string() })));
                }
            }
            None => {
                components::caption_chip(ui, words);
            }
        };
    if beside {
        ui.horizontal(|ui| {
            ui.vertical(title_lines);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                for chip in chips.iter().rev() {
                    draw_chip(ui, chip, events);
                }
            });
        });
    } else {
        ui.vertical(title_lines);
        ui.horizontal_wrapped(|ui| {
            for chip in &chips {
                draw_chip(ui, chip, events);
            }
        });
    }
    if open.read_only {
        ui.add_space(t.space_2);
        egui::Frame::NONE
            .fill(t.surface_sunken.color32())
            .corner_radius(theme::radius(t.radius_md))
            .inner_margin(egui::Margin::symmetric(t.space_3 as i8, t.space_2 as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(strings::text(key!("parts-lock-read-only"))).wrap());
            });
    }
    // A wire, a ferrule, a marker or a gland: where it stands in the project's workshop stock.
    stock::strip(ui, shell, open.read_only, events);
    ui.add_space(t.space_4);
}

/// The most devices the heading names by their tags; the others are counted.
const USERS_SHOWN: usize = 2;

/// The chips of the heading, left to right: where the part lives, whether it is saved, the devices that use it (the
/// first [`USERS_SHOWN`], each a link to its device, with the device's ID) and how many more.
fn heading_chips(open: &OpenSheet) -> Vec<(String, Option<Uuid>)> {
    let mut out = vec![(lives_words(&open.lives, open.mine_too), None)];
    if open.changed {
        out.push((strings::text(key!("parts-changed")).to_owned(), None));
    } else if open.saved {
        out.push((strings::text(key!("parts-saved")).to_owned(), None));
    }
    let shown = open.used_by.len().min(USERS_SHOWN);
    for (device, tag) in open.used_by.iter().take(shown) {
        out.push((strings::format(key!("parts-uses-it"), &[tag]), Some(*device)));
    }
    if open.used_by.len() > shown {
        let more = strings::format_count(count_key!("parts-used-by"), open.used_by.len() - shown);
        out.push((more, None));
    }
    out
}

/// A chip that leads somewhere (doc 16a §6.16): the accent's subtle fill, its words in the accent, a link for a screen
/// reader.
fn link_chip(ui: &mut Ui, text: &str) -> egui::Response {
    let t = theme::current(ui.ctx());
    let (galley, size) = components::caption_chip_layout(ui, &t, text);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = text.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &name));
    ui.painter()
        .rect_filled(rect, theme::radius(t.radius_sm), t.accent_subtle.color32());
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, t.accent.color32());
    components::focus_ring(ui, &response, t.radius_sm);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One group of the sheet (doc 16a §6.27): its heading with its one line, its fields (each with the mark of what it
/// says), and where the group holds a form, the form's one message line at its foot (doc 07 §5.4).
fn group_body(
    ui: &mut Ui,
    shell: &ShellModel,
    open: &OpenSheet,
    group: Group,
    anew: bool,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    let (line, tip) = (group_line(group), group_hint(group));
    crate::parts_sheet::group_heading(ui, strings::text(strings::Key::run_time(group.word())), line, tip);
    if let Some(note) = ew_viewmodel::shell::parts::parts_place::group_note(group, &open.sheet) {
        ui.add(egui::Label::new(components::small_secondary(&t, note)).wrap());
    }
    let editable = open.editable() && open.sheet.section_editable(group);
    let save = group_fields(ui, shell, open, group, editable, anew, events);
    if save {
        events.push(save_event(Some(open)));
    }
    if open.has_form(group) {
        crate::parts_sheet::form_message_line(ui, open.form_says(group).as_ref());
    }
}

/// Why the open part cannot be changed: a project open read-only, a starter part, a part of a library one cannot write;
/// `None` for a part of the person's own.
fn lock_line(open: &OpenSheet) -> Option<&'static str> {
    let line = match &open.lives {
        _ if open.read_only => key!("parts-lock-read-only"),
        Lives::NotMine { starter: true, .. } => key!("parts-lock-starter"),
        Lives::NotMine { .. } => key!("parts-lock-library"),
        _ => return None,
    };
    Some(strings::text(line))
}

/// A group's form as it can be used: greyed and closed to the pointer and the keys, with why, on a part that is not the
/// person's.
fn form<R>(ui: &mut Ui, open: &OpenSheet, body: impl FnOnce(&mut Ui) -> R) -> R {
    let greyed = ui.add_enabled_ui(open.editable(), body);
    greyed.response.disabled_tip(lock_line(open));
    greyed.inner
}

/// The fields of `group` of the open sheet: the identity's, the technical data, the pins, the cabinet's rows with the
/// front, the network ports, the PLC's form above its rows, the cable, else the group's declared rows and tables; About
/// shows where the part came from and what is stored that nothing asks for. `true` when Enter was pressed in a field.
fn group_fields(
    ui: &mut Ui,
    shell: &ShellModel,
    open: &OpenSheet,
    group: Group,
    editable: bool,
    anew: bool,
    events: &mut Vec<Event>,
) -> bool {
    let t = theme::current(ui.ctx());
    let d = &open.sheet;
    let mut save = false;
    match group {
        Group::Identity => save |= identity_rows(ui, open, anew && open.editable(), events),
        Group::Technical => save |= tech_rows(ui, open, events),
        Group::Schematic if d.drawn_as_levels() => pins::levels_section(ui, d, editable, events),
        Group::Schematic if d.drawn_as_pieces() => pieces_section(ui, shell, open, editable, events),
        Group::Schematic => {
            form(ui, open, |ui| pins_section(ui, shell, d, events));
        }
        Group::Cabinet => save |= cabinet_rows(ui, open, editable, events),
        Group::Documents => save |= documents::documents_section(ui, shell, open, editable, events),
        Group::Ports => {
            form(ui, open, |ui| bus_section(ui, d, anew, events));
        }
        Group::Cable => {
            save |= form(ui, open, |ui| cable_section(ui, open, events));
            // What the form does not ask for, as rows (whether its maker made its ends).
            let rows = (d.rows.iter())
                .filter(|r| r.group == group && d.shows(r.path))
                .map(|row| row_cell(Some(open), (row, None), editable, None))
                .collect();
            save |= crate::parts_sheet::grid(ui, rows, events);
            if let Some(says) = ew_viewmodel::shell::parts_place_state::tick_and_unit_says(d) {
                crate::parts_sheet::message_line(ui, Some(&says));
            }
            if let Some(plug) = open.bus_part.filter(|b| b.plug) {
                form(ui, open, |ui| plug_section(ui, d, plug, events));
            }
        }
        Group::About => read_only_facts(ui, open),
        _ => {
            // The PLC's form, then what it does not ask for as rows (a station's I/O lengths, the outputs' ratings).
            if group == Group::Plc {
                save |= form(ui, open, |ui| plc_section(ui, d, events));
            }
            // A cylinder's Mode of operation, while empty, shows greyed what its piece draws (doc 07 §5.14 rule 5).
            let acting = d.acting_drawn().map(|a| choice_words(ACTING, a));
            let (before, after) = if group == Group::Valve {
                pneumatic_cells(open, editable)
            } else {
                (Vec::new(), Vec::new())
            };
            let rows = d
                .rows
                .iter()
                .filter(|r| r.group == group && d.shows(r.path))
                .map(|row| {
                    let hint = (row.path == ACTING).then_some(acting.as_deref()).flatten();
                    let cell = row_cell(Some(open), (row, hint), editable, None);
                    if row.path == PLATE && editable {
                        let cell: crate::parts_sheet::Cell<'_> = Box::new(move |ui, ev| {
                            let enter = cell(ui, ev);
                            plate_buttons(ui, open, ev);
                            enter
                        });
                        cell
                    } else {
                        cell
                    }
                });
            let cells = before.into_iter().chain(rows).chain(after).collect();
            save |= crate::parts_sheet::grid(ui, cells, events);
            for table in d.tables.iter().filter(|x| x.group == group && d.shows(x.path)) {
                if let Some(title) = table_title(table.path) {
                    ui.add_space(t.space_2);
                    ui.label(RichText::new(title).font(theme::font(&t.type_label)));
                }
                if let Some(text) = table_hint(table.path) {
                    ui.add(egui::Label::new(components::small_secondary(&t, text)).wrap());
                }
                if table.key.is_some() {
                    pins::connections_table(ui, d, table, editable, events);
                    crate::parts_sheet::message_line(ui, open.table_says(table.path).as_ref());
                } else {
                    crate::parts_sheet::ringed(ui, ringed_at(open, table.path), |ui| {
                        declared_table(ui, open, table, editable, events);
                    });
                }
                ui.add_space(t.space_3);
            }
        }
    }
    save
}

/// A cabinet's mounting plate, the field that names it.
const PLATE: &str = "sections.enclosure.plate";

/// A cylinder's mode of operation, which shows greyed what its piece draws while it is empty.
const ACTING: &str = "sections.fluid.cylinder.acting";

/// The cells Pneumatics shows besides its declared rows, those before them and those after them (doc 07 §5.14, doc 11
/// valve terminals, "What Parts shows"): a valve terminal's Kind before its Positions and its Solenoids per position
/// after them, each writing its station's outputs or its plug pins; a valve's Solenoids, which its coil pieces give and
/// which is not typed, after its coil's fields.
fn pneumatic_cells(
    open: &OpenSheet,
    editable: bool,
) -> (
    Vec<crate::parts_sheet::Cell<'_>>,
    Vec<crate::parts_sheet::Cell<'_>>,
) {
    let d = &open.sheet;
    let choice_cell = |field: &'static str, label: strings::Key<'static>, value: &'static [&'static str]| {
        let cell: crate::parts_sheet::Cell<'_> = Box::new(move |ui, ev| {
            let text = match field {
                "terminal.kind" => d.terminal.kind.as_str(),
                _ => d.terminal.solenoids.as_str(),
            };
            let v = crate::parts_sheet::Value {
                field,
                label: strings::text(label),
                text,
                unit: None,
                help: None,
                says: open.field_says(field),
                hint: None,
                editable,
                focus: false,
            };
            let choices: Vec<String> = value.iter().map(|c| (*c).to_owned()).collect();
            let words = |w: &str| match w {
                "node" => strings::text(key!("part-terminal-kind-node")).to_owned(),
                "multipin" => strings::text(key!("part-terminal-kind-multipin")).to_owned(),
                "" => strings::text(key!("part-size-mount-none")).to_owned(),
                n => n.to_owned(),
            };
            if let Some(c) = crate::parts_sheet::choice(ui, &v, &choices, words) {
                ev.push(Event::Action(
                    "parts.field",
                    json!({ "field": field, "value": c }),
                ));
            }
            false
        });
        cell
    };
    let terminal = !d.terminal.kind.is_empty()
        || d.pneumatic_kind() == Some(ew_viewmodel::ew_api::part_fields::PneuKind::ValveTerminal);
    if terminal {
        return (
            vec![choice_cell(
                "terminal.kind",
                key!("part-terminal-kind"),
                &["node", "multipin"],
            )],
            vec![choice_cell(
                "terminal.solenoids",
                key!("part-terminal-solenoids"),
                &["1", "2"],
            )],
        );
    }
    let Some(solenoids) = d.solenoids_shown() else {
        return (Vec::new(), Vec::new());
    };
    let cell: crate::parts_sheet::Cell<'_> = Box::new(move |ui, _| {
        let label = strings::text(key!("part-field-fluid-solenoids"));
        let none = strings::text(key!("part-solenoids-none"));
        let _ = crate::parts_sheet::line(
            ui,
            ("fluid.solenoids", label),
            (&solenoids, Some(none)),
            None,
            None,
            (false, false),
            None,
        );
        false
    });
    (Vec::new(), vec![cell])
}

/// Under the value of a cabinet's mounting plate, in its cell: Choose a plate… among the plates there are, and New
/// plate…, made in passing (doc 07 §5.5), whose Save returns here with it chosen.
fn plate_buttons(ui: &mut Ui, open: &OpenSheet, events: &mut Vec<Event>) {
    let t = theme::current(ui.ctx());
    // Wrapped, as the front's outline line: New plate… goes under Choose a plate… rather than past the card's edge.
    ui.horizontal_wrapped(|ui| {
        ui.add_space(crate::parts_sheet::LABEL + t.space_3);
        let word = ew_viewmodel::shell::parts_place_state::field_label(PLATE);
        part_picker(
            ui,
            open,
            (PLATE, &word),
            strings::text(key!("parts-choose-plate")),
            events,
        );
        if ui.button(strings::text(key!("parts-new-plate"))).clicked() {
            events.push(Event::Action(
                "parts.new",
                json!({ "start": "plate", "for_field": PLATE }),
            ));
        }
    });
}

/// Choose… beside a field of the open part that names another part (`field`, named `word`): the parts it can name
/// ([`OpenSheet::offers`]), his own first; the one chosen goes into the field by its number, as typing it does.
pub(super) fn part_picker(
    ui: &mut Ui,
    open: &OpenSheet,
    (field, word): (&str, &str),
    label: &str,
    events: &mut Vec<Event>,
) {
    let mut picked = None;
    let name = strings::format(key!("parts-choose-name"), &[word]);
    let r = components::choice(
        ui,
        egui::ComboBox::from_id_salt(("parts-choose", field)).selected_text(label),
        |ui| {
            for (number, words) in open.offers(field) {
                if crate::components::choice_row(ui, false, words).clicked() {
                    picked = Some(number.clone());
                }
            }
        },
    );
    r.response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    if let Some(number) = picked {
        events.push(Event::Action(
            "parts.field",
            json!({ "field": field, "value": number }),
        ));
    }
}

/// A part's right-click menu (doc 07 §5.3): `Whole::part_menu` of the open part, once the row's part `copy` is
/// the open one (the right-click opened it); Show where it is used a submenu of the devices, greyed with why where none
/// uses it.
fn part_menu(
    ui: &mut Ui,
    shell: &ShellModel,
    copy: ew_viewmodel::ew_api::output::Uuid,
    events: &mut Vec<Event>,
) {
    let opened = shell
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .is_some_and(|o| o.sheet.copy == copy);
    let Some(menu) = shell.part_menu().filter(|_| opened) else {
        return;
    };
    crate::menu::items(ui, &menu.items, events);
    ui.separator();
    let label = strings::text(key!("parts-menu-where-used"));
    match &menu.unused {
        Some(why) => {
            ui.add_enabled(false, egui::Button::new(label))
                .disabled_tip(Some(why.as_str()));
            ui.add(egui::Label::new(components::small_secondary(&theme::current(ui.ctx()), why)).wrap());
        }
        None => {
            components::submenu(ui, label, |ui| crate::menu::items(ui, &menu.used_by, events));
        }
    }
}

/// The list (doc 07 §5.3): the search, the scopes, the filters and the rows; with no project (`alone`) no scope or
/// count of a project.
fn list_column(ui: &mut Ui, shell: &ShellModel, place: &PartsPlace, events: &mut Vec<Event>) {
    let alone = shell.parts_without_project();
    let t = theme::current(ui.ctx());
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, theme::SQUARE, t.surface_panel.color32());
    ui.painter().vline(
        rect.right(),
        rect.y_range(),
        theme::stroke(t.border_width, t.border_subtle),
    );
    ui.scope_builder(
        UiBuilder::new().max_rect(rect.shrink2(vec2(t.space_3, t.space_3))),
        |ui| {
            // The list's head: Parts | Symbols (doc 07 §5.3).
            ui.horizontal(|ui| {
                ui.label(RichText::new(strings::text(key!("parts-title"))).font(theme::font(&t.type_label)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (symbols, key) in [
                        (true, key!("parts-shelf-symbols")),
                        (false, key!("parts-shelf-parts")),
                    ] {
                        if head_chip(ui, place.shelf_symbols == symbols, strings::text(key)).clicked()
                            && place.shelf_symbols != symbols
                        {
                            let shelf = if symbols { "symbols" } else { "parts" };
                            events.push(Event::Action("parts.find", json!({ "shelf": shelf })));
                        }
                    }
                });
            });
            ui.add_space(t.space_2);
            // The Workshop stock shows the stock as it is: no search and no filter narrows it, so none is shown there.
            let stock = place.scope == PartScope::Stock && !place.shelf_symbols;
            if !stock {
                let mut query = place.query.clone();
                let r = view_field(ui, &mut query, |ui, e| {
                    ui.add(
                        e.hint_text(strings::text(key!("parts-search-hint")))
                            .desired_width(f32::INFINITY),
                    )
                });
                let search_name = strings::text(key!("parts-search-name"));
                r.widget_info(|| named_edit(&place.query, &query, search_name));
                if r.changed() {
                    events.push(Event::Action("parts.find", json!({ "text": query })));
                }
                ui.add_space(t.space_2);
            }
            ui.horizontal_wrapped(|ui| {
                for (scope, key) in [
                    (PartScope::All, key!("parts-scope-all")),
                    (PartScope::Project, key!("parts-scope-project")),
                    (
                        PartScope::Mine,
                        if place.shelf_symbols {
                            key!("parts-scope-my-symbols")
                        } else {
                            key!("parts-scope-mine")
                        },
                    ),
                ] {
                    if alone && scope == PartScope::Project {
                        continue;
                    }
                    // The Workshop stock is In this project narrowed to the stock.
                    let on = place.scope == scope
                        || (scope == PartScope::Project && place.scope == PartScope::Stock);
                    if head_chip(ui, on, strings::text(key)).clicked() {
                        events.push(Event::Action("parts.find", json!({ "scope": scope.word() })));
                    }
                }
                // The set an import brought, while it applies (doc 07 §5.3).
                if place.set.is_some()
                    && !place.shelf_symbols
                    && head_chip(
                        ui,
                        place.scope == PartScope::Import,
                        strings::text(key!("parts-scope-import")),
                    )
                    .clicked()
                {
                    events.push(Event::Action("parts.find", json!({ "scope": "import" })));
                }
                // The project's workshop stock (doc 07 §5.10).
                if !alone && !place.shelf_symbols {
                    stock::chip(ui, place, events);
                }
            });
            if place.shelf_symbols {
                symbol_shelf(ui, place, events);
                return;
            }
            if stock {
                stock::list(ui, shell, place, events);
                return;
            }
            // The filters, wrapped where a language's words take more room than the list has.
            ui.horizontal_wrapped(|ui| {
                let kind = place.kind.as_deref().map_or_else(
                    || strings::text(key!("parts-filter-kind")).to_owned(),
                    ew_viewmodel::shell::parts::part_dialog::part_kind_word,
                );
                let mut picked = None;
                let name = strings::text(key!("parts-filter-kind"));
                let r = components::choice(
                    ui,
                    egui::ComboBox::from_id_salt("parts-kind").selected_text(kind),
                    |ui| {
                        if crate::components::choice_row(
                            ui,
                            place.kind.is_none(),
                            strings::text(key!("parts-filter-kind-all")),
                        )
                        .clicked()
                        {
                            picked = Some("all".to_owned());
                        }
                        for k in ew_viewmodel::shell::parts::part_dialog::part_kinds() {
                            let word = ew_viewmodel::shell::parts::part_dialog::part_kind_word(&k);
                            if crate::components::choice_row(
                                ui,
                                place.kind.as_deref() == Some(k.as_str()),
                                word,
                            )
                            .clicked()
                            {
                                picked = Some(k);
                            }
                        }
                    },
                );
                r.response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
                if let Some(k) = picked {
                    events.push(Event::Action("parts.find", json!({ "kind": k })));
                }
                // The Maker filter beside Kind: the makers of the parts the list finds.
                let maker = place
                    .maker
                    .clone()
                    .unwrap_or_else(|| strings::text(key!("parts-filter-maker")).to_owned());
                let mut picked = None;
                let name = strings::text(key!("parts-filter-maker-name"));
                let r = components::choice(
                    ui,
                    egui::ComboBox::from_id_salt("parts-maker").selected_text(maker),
                    |ui| {
                        if crate::components::choice_row(
                            ui,
                            place.maker.is_none(),
                            strings::text(key!("parts-filter-maker-all")),
                        )
                        .clicked()
                        {
                            picked = Some("all".to_owned());
                        }
                        for m in &place.makers {
                            if crate::components::choice_row(ui, place.maker.as_ref() == Some(m), m).clicked()
                            {
                                picked = Some(m.clone());
                            }
                        }
                    },
                );
                r.response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
                if let Some(m) = picked {
                    events.push(Event::Action("parts.find", json!({ "maker": m })));
                }
                // Incomplete, or the one thing it was narrowed to ("Missing order number"); a click takes it off.
                let on = place.lacking != ew_viewmodel::ew_api::parts::Lacking::Off;
                let label = match place.lacking {
                    ew_viewmodel::ew_api::parts::Lacking::Field(f) => strings::format(
                        key!("parts-filter-lacking-field"),
                        &[&strings::render(&ew_viewmodel::ew_api::part_fields::word_in(
                            f.word,
                        ))],
                    ),
                    _ => strings::text(key!("parts-filter-lacking")).to_owned(),
                };
                if head_chip(ui, on, label).clicked() {
                    events.push(Event::Action("parts.find", json!({ "lacking": !on })));
                }
            });
            if let (PartScope::Import, Some(shown)) = (place.scope, place.set.as_deref()) {
                set::list(ui, place, shown, events);
                return;
            }
            let all = strings::format_count(count_key!("parts-count"), place.counts.all);
            let mine = place.counts.mine.to_string();
            ui.label(components::small_secondary(
                &t,
                if alone {
                    strings::format(key!("parts-count-line-alone"), &[&all, &mine])
                } else {
                    strings::format(
                        key!("parts-count-line"),
                        &[&all, &mine, &place.counts.project.to_string()],
                    )
                },
            ));
            ui.add_space(t.space_2);
            let open = place.sheet.as_ref().map(|o| o.sheet.copy);
            // Recently opened, then the parts by what they are, each group with its count and folding (the view model's
            // one order of the shown rows).
            ScrollArea::vertical()
                .id_salt("parts-list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Rows edge to edge, as the navigators' (doc 16a §6.6): a press between two rows reaches one.
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (group, rows, shut) in place.list_groups() {
                        let word = match &group {
                            ew_viewmodel::shell::parts_place_state::ListGroup::Recent => {
                                strings::text(key!("parts-group-recent")).to_owned()
                            }
                            ew_viewmodel::shell::parts_place_state::ListGroup::Kind(k) => {
                                ew_viewmodel::shell::parts::part_dialog::part_kind_plural(k)
                            }
                        };
                        let count = place.group_count(&group, rows.len());
                        let head = list_group(ui, &word, count, shut);
                        crate::focus::in_view(&head);
                        if head.clicked() {
                            events.push(Event::Action("parts.find", json!({ "fold": group.id() })));
                        }
                        if shut {
                            continue;
                        }
                        for row in rows.into_iter().map(|i| &place.found[i]) {
                            let lines = if place.says_lack(row) { 3.0 } else { 2.0 };
                            if off_screen(ui, lines * t.size_row) {
                                continue;
                            }
                            let param = row.param();
                            let chosen = open == Some(row.copy)
                                || place.many.as_ref().is_some_and(|m| m.parts.contains(&param));
                            // Under Incomplete a row says what it lacks; a click on that line opens the sheet at
                            // the first field it names (doc 07 §5.7).
                            let lack = place.lack_line(row);
                            let (r, line) = list_row(ui, row, chosen, None, lack.as_ref());
                            if let (Some(line), Some(lack)) = (line, &lack)
                                && line.clicked()
                            {
                                let mut open = json!({ "part": param });
                                if let Some(field) = lack.field {
                                    open["field"] = json!(field);
                                }
                                events.push(Event::Action("parts.open", open));
                            }
                            crate::focus::in_view(&r);
                            // A right-click opens the row's part, as a click does, and its menu offers for it what
                            // the toolbar offers, and the devices that use it (doc 07 §5.3).
                            if r.secondary_clicked() && !chosen {
                                events.push(Event::Action("parts.open", json!({ "part": param })));
                            }
                            crate::menu::row_context_menu(&r, |ui| part_menu(ui, shell, row.copy, events));
                            if r.clicked() {
                                // Ctrl takes a row into or out of a selection of several, Shift the rows up to it.
                                let mods = ui.input(|i| i.modifiers);
                                events.push(Event::Action(
                                    "parts.open",
                                    json!({ "part": param, "add": mods.command, "range": mods.shift }),
                                ));
                            }
                        }
                    }
                });
        },
    );
}

/// Takes the room of a row of `height` of a list of rows that is not on screen, and says that it did: the list lays
/// out the rows a person sees, however long it is. A row within its own height of what shows is laid out as well, so
/// that Tab goes on past the edge.
fn off_screen(ui: &mut Ui, height: f32) -> bool {
    let top = ui.cursor().top();
    let clip = ui.clip_rect();
    let off = top + 2.0 * height < clip.top() || top - height > clip.bottom();
    if off {
        ui.allocate_space(vec2(ui.available_width(), height));
    }
    off
}

/// A group's row of the list (doc 16a §6.6): its chevron, its word and its count at the right; a click folds it.
fn list_group(ui: &mut Ui, word: &str, count: usize, shut: bool) -> egui::Response {
    let t = theme::current(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), t.size_row), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, theme::SQUARE, t.surface_sunken.color32());
    if r.hovered() {
        painter.rect_filled(rect, theme::SQUARE, t.state_hover.color32());
    }
    let icon = if shut {
        IconId::chevron_right
    } else {
        IconId::chevron_down
    };
    let at = egui::Rect::from_center_size(
        pos2(rect.left() + t.space_2 + t.icon_sm / 2.0, rect.center().y),
        vec2(t.icon_sm, t.icon_sm),
    );
    crate::icons::paint(&painter, icon, at, t.text_secondary.color32(), t.icon_stroke);
    let counted = painter.text(
        pos2(rect.right() - t.space_2, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        count.to_string(),
        theme::font(&t.type_small),
        t.text_secondary.color32(),
    );
    // The word in the room the count leaves, elided past it.
    let strong = theme::font(&t.type_body_strong);
    let room = counted.left() - t.space_2 - (at.right() + t.space_2);
    let shown = elide_to(word, room, |s| components::text_width(ui, s, strong.clone()));
    painter.text(
        pos2(at.right() + t.space_2, rect.center().y),
        egui::Align2::LEFT_CENTER,
        shown,
        strong,
        t.text_primary.color32(),
    );
    let name = format!("{word} {count}");
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::TreeItem, true, !shut, &name));
    components::focus_ring(ui, &r, 0.0);
    r
}

/// The short word of a row's chip: mine, starter, only this project, or the library's name.
fn chip_word(lives: &Lives) -> String {
    match lives {
        Lives::Mine => strings::text(key!("parts-chip-mine")).to_owned(),
        Lives::NotMine { starter: true, .. } => strings::text(key!("parts-chip-starter")).to_owned(),
        Lives::NotMine { library, .. } => library.clone(),
        Lives::OnlyHere => strings::text(key!("parts-chip-here")).to_owned(),
        Lives::New => strings::text(key!("parts-lives-new")).to_owned(),
    }
}

/// A chip of the list's head (a shelf, a scope, the import's set, the Workshop stock): egui's selectable label with
/// the focus ring Tab gives it (doc 16a §6.1).
fn head_chip(ui: &mut Ui, on: bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    let r = ui.selectable_label(on, text);
    crate::components::focus_ring(ui, &r, theme::current(ui.ctx()).radius_sm);
    r
}

/// One row of the list: the part number and the maker, the description under them, where it lives as a chip at the
/// right and a dot before it where it lacks something; `place` before the number in the Workshop stock, whose row is
/// dragged to another place as well as clicked: one named widget senses both. With `lack` (Incomplete, doc 07
/// §5.7) a third line says what the part lacks, a widget of its own over the row: its response is the second.
fn list_row(
    ui: &mut Ui,
    row: &PartFound,
    open: bool,
    place: Option<usize>,
    lack: Option<&ew_viewmodel::shell::parts_place_state::LackLine>,
) -> (egui::Response, Option<egui::Response>) {
    let t = theme::current(ui.ctx());
    let width = ui.available_width();
    let sense = if place.is_some() {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let lines = if lack.is_some() { 3.0 } else { 2.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(width, lines * t.size_row), sense);
    let painter = ui.painter_at(rect);
    if open {
        painter.rect_filled(rect, theme::SQUARE, t.accent_subtle.color32());
    } else if r.hovered() {
        painter.rect_filled(rect, theme::SQUARE, t.state_hover.color32());
    }
    // Tab reaches the row (it opens its part, a stock row is dragged as well): it shows the focus ring.
    crate::components::focus_ring(ui, &r, 0.0);
    painter.hline(
        rect.x_range(),
        rect.bottom(),
        theme::stroke(t.border_width, t.border_subtle),
    );
    let body = theme::font(&t.type_body);
    let strong = theme::font(&t.type_body_strong);
    let small = theme::font(&t.type_small);
    let mut x = rect.left() + t.space_2;
    let top = rect.top() + t.space_1;
    if let Some(n) = place {
        let at = painter.text(
            pos2(x, top),
            egui::Align2::LEFT_TOP,
            n.to_string(),
            body.clone(),
            t.text_secondary.color32(),
        );
        x = at.right() + t.space_2;
    }
    let number = painter.text(
        pos2(x, top),
        egui::Align2::LEFT_TOP,
        &row.offer.part_number,
        strong,
        t.text_primary.color32(),
    );
    painter.text(
        pos2(number.right() + t.space_2, top),
        egui::Align2::LEFT_TOP,
        &row.offer.manufacturer,
        body.clone(),
        t.text_secondary.color32(),
    );
    let chip = if row.mine_too {
        format!(
            "{} \u{b7} {}",
            chip_word(&row.lives),
            strings::text(key!("parts-chip-mine"))
        )
    } else {
        chip_word(&row.lives)
    };
    let (galley, size) = components::caption_chip_layout(ui, &t, &chip);
    let chip_rect = egui::Rect::from_min_size(pos2(rect.right() - t.space_2 - size.x, top), size);
    components::paint_caption_chip(&painter, &t, chip_rect, galley);
    let mut r = r;
    if row.lacks_something() {
        let dot = pos2(chip_rect.left() - t.space_2 - 3.5, chip_rect.center().y);
        painter.circle_filled(dot, 3.5, t.warning.color32());
        // The dot says what the part lacks, in Ready for's sentences, under the pointer.
        let over = egui::Rect::from_center_size(dot, vec2(t.size_row, t.size_row));
        if r.hover_pos().is_some_and(|p| over.contains(p)) {
            let mut said: Vec<String> = row.lacks.iter().map(|l| strings::render(&l.text())).collect();
            said.extend(ew_viewmodel::shell::parts::parts_place::missing_words(
                &row.missing,
            ));
            r = r.on_hover_text(said.join(
                "
",
            ));
        }
    }
    // From where the description starts (after a stock row's place) to the row's right edge, less the room of a stock
    // row's Up, Down and Take out at the right of its second line.
    let room = rect.right() - t.space_2 - x - place.map_or(0.0, |_| stock::buttons_width(&t));
    let description = elide_to(&row.offer.description, room, |s| {
        components::text_width(ui, s, small.clone())
    });
    painter.text(
        pos2(x, top + t.size_row),
        egui::Align2::LEFT_TOP,
        description,
        small.clone(),
        t.text_secondary.color32(),
    );
    let name = format!(
        "{} {} \u{b7} {}",
        row.offer.part_number,
        row.offer.manufacturer,
        lives_words(&row.lives, row.mine_too)
    );
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, open, &name));
    // What it lacks, in the secondary text, a link to the sheet's field: its items elided, how many more always shown,
    // its whole under the pointer.
    let line = lack.map(|lack| {
        let said = lack.said();
        let said = said.as_str();
        let at = egui::Rect::from_min_max(
            pos2(x, top + 2.0 * t.size_row),
            pos2(rect.right() - t.space_2, rect.bottom()),
        );
        let shown = lack_shown(lack, at.width(), |s| components::text_width(ui, s, small.clone()));
        let galley = painter.layout_no_wrap(shown, small.clone(), t.text_secondary.color32());
        let hit = egui::Rect::from_min_size(at.min, galley.size());
        let line = ui.interact(hit, r.id.with("lack"), Sense::click());
        let colour = if line.hovered() {
            t.text_primary.color32()
        } else {
            t.text_secondary.color32()
        };
        painter.galley(hit.min, galley, colour);
        if line.hovered() {
            painter.hline(
                hit.x_range(),
                hit.bottom(),
                theme::stroke(t.border_width, t.text_primary),
            );
        }
        line.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, said));
        components::focus_ring(ui, &line, t.radius_sm);
        line.on_hover_text(said)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    });
    (r, line)
}

/// A row's lack line as it fits `room` by `measure`: its items elided, then how many more features, which always
/// shows (doc 07 §5.7).
fn lack_shown(
    lack: &ew_viewmodel::shell::parts_place_state::LackLine,
    room: f32,
    measure: impl Fn(&str) -> f32,
) -> String {
    let tail = (lack.more.as_ref())
        .map(|more| format!("{}{more}", ew_viewmodel::shell::parts_place_state::LACK_BETWEEN))
        .unwrap_or_default();
    elide_to(&lack.items, room - measure(&tail), &measure) + &tail
}

/// The sheet's Kind: a choice that shows the kind's word ("Device") and offers every part kind by its word; picking one
/// sends its value (`parts.field {field: "kind", value: "end_bracket"}`).
fn kind_field(ui: &mut Ui, label_text: &str, value: &str, editable: bool, events: &mut Vec<Event>) {
    use ew_viewmodel::shell::parts::part_dialog::{part_kind_word, part_kinds};
    let v = crate::parts_sheet::Value {
        field: "part-edit-kind",
        label: label_text,
        text: value,
        unit: None,
        help: None,
        says: None,
        hint: None,
        editable,
        focus: false,
    };
    if let Some(k) = crate::parts_sheet::choice(ui, &v, &part_kinds(), part_kind_word) {
        events.push(Event::Action(
            "parts.field",
            json!({ "field": "kind", "value": k }),
        ));
    }
}

/// A text field's accessible information with `name` as its name (egui's `text_edit` takes a hint, not a name), so
/// that a screen reader and a visual run find it by the words beside it.
fn named_edit(before: &str, now: &str, name: &str) -> egui::WidgetInfo {
    let mut info = egui::WidgetInfo::text_edit(true, before, now, "");
    info.label = Some(name.to_owned());
    info
}

/// A text field of the sheet's forms (the PLC, the cable, the ports) in the sheet field's style
/// ([`crate::parts_sheet::line`]), with what the sheet `says` of its text as the field's own mark (doc 16a §6.5: a
/// refusal stands in the field that was typed in, in view where the person is, never at the foot of the form);
/// `on_change` takes the text typed. `true` when Enter was pressed in it.
fn labelled_field(
    ui: &mut Ui,
    label_text: &str,
    value: &str,
    focus: bool,
    says: Option<&ew_viewmodel::shell::parts_place_state::Says>,
    on_change: impl FnOnce(String),
) -> bool {
    let (changed, enter) = crate::parts_sheet::line(
        ui,
        (label_text, label_text),
        (value, None),
        None,
        None,
        (true, focus),
        says,
    );
    if let Some(text) = changed {
        on_change(text);
    }
    enter
}

/// Whether the field at `path` (a table's item member `mech.holes[].hole` for the table `mech.holes`) is ringed: an
/// outcome's Edit part… opened the sheet at it, and the part still lacks it (doc 07 §5.7).
fn ringed_at(e: &OpenSheet, path: &str) -> bool {
    let at = |f: &str| f == path || f.strip_prefix(path).is_some_and(|rest| rest.starts_with('['));
    e.field.is_some_and(at) && e.lacks.iter().any(|l| l.fields.iter().any(|f| at(f.path)))
}

/// The identity fields of the sheet in its grid, the drawing symbol of a part made for one first; the Maker offered
/// from the makers known. `true` when Enter was pressed in a field.
fn identity_rows(ui: &mut Ui, e: &OpenSheet, just_opened: bool, events: &mut Vec<Event>) -> bool {
    use crate::parts_sheet::{Cell, grid, line};
    let d = &e.sheet;
    let editable = e.editable();
    let listed = e.listed_words();
    let mut cells: Vec<Cell<'_>> = Vec::new();
    if let Some(symbol) = &d.drawn_with {
        cells.push(Box::new(move |ui, _| {
            let label = strings::text(key!("part-drawn-with"));
            line(
                ui,
                (label, label),
                (symbol, None),
                None,
                None,
                (false, false),
                None,
            );
            false
        }));
    }
    // A new part's first text field takes the focus when its sheet opens; a saved part's none.
    let mut first = just_opened && editable && d.new;
    for f in ew_viewmodel::ew_api::identity_fields() {
        if f == ACCESSORY_KIND && !d.shows(f) {
            continue;
        }
        let label = identity_label(e, f);
        if f == "kind" {
            cells.push(Box::new(move |ui, ev| {
                kind_field(ui, &label, d.text("kind"), editable, ev);
                false
            }));
            continue;
        }
        let focus = std::mem::take(&mut first);
        // Listed under shows where the part is listed in words: greyed while it names nothing, a proposal, his to type;
        // as the value of a sheet that only shows. In a field to type in, the category typed stands as the field takes it.
        let shown = match (d.text(f), listed.as_deref()) {
            ("", words) if f == "category" => ("", words),
            (_, Some(words)) if f == "category" && !editable => (words, None),
            (text, _) => (text, None),
        };
        cells.push(identity_cell(shown, Some(e), f, label, editable, focus));
    }
    grid(ui, cells, events)
}

/// One identity field of a sheet as a cell of its grid (the one renderer of the sheet of one part and of several): its
/// text, or the greyed `hint` of several parts that differ; Sold by a choice of its words; the mark of what the part
/// lacks in it, ringed where an outcome opened the sheet at it (`e`, a single part's sheet).
fn identity_cell<'a>(
    (text, hint): (&'a str, Option<&'a str>),
    e: Option<&'a OpenSheet>,
    f: &'static str,
    label: String,
    editable: bool,
    focus: bool,
) -> crate::parts_sheet::Cell<'a> {
    use crate::parts_sheet::{Value, text_value};
    let says = e.and_then(|e| e.field_says(f));
    let ring = e.is_some_and(|e| ringed_at(e, f));
    Box::new(move |ui, ev| {
        crate::parts_sheet::ringed(ui, ring, |ui| {
            let v = Value {
                field: f,
                label: &label,
                text,
                unit: None,
                help: None,
                says,
                hint,
                editable,
                focus,
            };
            if f == ACCESSORY_KIND {
                // Not said, then the four kinds of a piece a person adds to a strip; its line of help under it.
                let choices: Vec<String> = std::iter::once(String::new())
                    .chain(
                        ew_viewmodel::ew_api::output::ACCESSORY_KINDS
                            .iter()
                            .map(|k| (*k).to_owned()),
                    )
                    .collect();
                let words = |w: &str| {
                    if w.is_empty() {
                        strings::text(key!("part-accessory-kind-none")).to_owned()
                    } else {
                        choice_words(f, w)
                    }
                };
                if let Some(c) = crate::parts_sheet::choice(ui, &v, &choices, words) {
                    ev.push(Event::Action("parts.field", json!({ "field": f, "value": c })));
                }
                ui.horizontal(|ui| {
                    // Under the field: an empty label column, as a field's line has.
                    crate::parts_sheet::label(ui, "", None);
                    let t = theme::current(ui.ctx());
                    ui.add(
                        egui::Label::new(crate::components::small_secondary(
                            &t,
                            strings::text(key!("part-says-accessory-kind")),
                        ))
                        .wrap(),
                    );
                });
                return false;
            }
            if f == ORDER_UNIT {
                let choices: Vec<String> = ORDER_UNITS.iter().map(|u| (*u).to_owned()).collect();
                if let Some(c) = crate::parts_sheet::choice(ui, &v, &choices, |w| choice_words(f, w)) {
                    ev.push(Event::Action("parts.field", json!({ "field": f, "value": c })));
                }
                return false;
            }
            text_value(ui, v, ev)
        })
    })
}

/// The order unit, Sold by: a choice of [`ORDER_UNITS`].
const ORDER_UNIT: &str = "unit";

/// What strip accessory an accessory part is (doc 07 §2.5): a row of an accessory part only.
const ACCESSORY_KIND: &str = "accessory_kind";

/// The order units a part is sold by, as the file spells them.
const ORDER_UNITS: [&str; 3] = ["piece", "m", "set"];

/// The label of the identity field `field`: a bus part's type designation is its part name.
fn identity_label(e: &OpenSheet, field: &str) -> String {
    if e.bus_part.is_some() && field == "type_designation" {
        strings::text(key!("part-bus-part-name")).to_owned()
    } else {
        ew_viewmodel::shell::parts::part_dialog::draft_label(field)
    }
}

/// The technical data of a draft in the sheet's grid, each a `tech:<key>` field.
fn tech_rows(ui: &mut Ui, e: &OpenSheet, events: &mut Vec<Event>) -> bool {
    use crate::parts_sheet::{Cell, grid};
    let d = &e.sheet;
    let editable = e.editable();
    let rows: Vec<(String, String)> = (d.tech_rows().into_iter())
        .map(|(k, v)| {
            let v = d.shown_tech(&k, &v, window_comma()).into_owned();
            (k, v)
        })
        .collect();
    let cells: Vec<Cell<'_>> = rows
        .iter()
        .map(|(k, v)| {
            let says = e.field_says(&format!("tech:{k}"));
            tech_cell(k, (v, None), editable, says)
        })
        .collect();
    grid(ui, cells, events)
}

/// Whether the window writes a decimal comma: a part is no project's, so its sheet's numbers go by the window's.
fn window_comma() -> bool {
    strings::LengthOf::Library.comma()
}

/// One technical value of a sheet as a cell of its grid (`tech:<key>`), its text or the greyed `hint` of several parts
/// that differ.
fn tech_cell<'a>(
    k: &str,
    (v, hint): (&'a str, Option<&'a str>),
    editable: bool,
    says: Option<ew_viewmodel::shell::parts_place_state::Says>,
) -> crate::parts_sheet::Cell<'a> {
    use crate::parts_sheet::{Value, text_value};
    {
        let field = format!("tech:{k}");
        // The key in words ("rated_current" reads "Rated current"); the field keeps the raw key.
        let label = ew_viewmodel::shell::parts_place_state::field_label(&field);
        // The unit the field writes after it stands there once: a value in that unit (16 A) shows its number before
        // it, a bare number or an empty value the unit after it, and one in another unit (500 mA) its own words with
        // none after them.
        let own_unit = |t: &str| t.chars().any(|c| !(c.is_ascii_digit() || " .,+-".contains(c)));
        let (v, unit) = match ew_viewmodel::ew_api::unit_of(&field) {
            Some(u) => match v.strip_suffix(u).and_then(|n| n.strip_suffix(' ')) {
                Some(number) => (number, Some(u)),
                None if own_unit(v) => (v, None),
                None => (v, Some(u)),
            },
            None => (v, None),
        };
        Box::new(move |ui, ev| {
            text_value(
                ui,
                Value {
                    field: &field,
                    label: &label,
                    text: v,
                    unit,
                    help: None,
                    says,
                    hint,
                    editable,
                    focus: false,
                },
                ev,
            )
        })
    }
}

/// What the cabinet's field at `path` is for: its tooltip.
fn cabinet_help(path: &str) -> Option<&'static str> {
    match path {
        "mech.width" | "mech.height" | "mech.depth" => Some(strings::text(key!("part-size-hint-dimensions"))),
        "mech.mount_kind" => Some(strings::text(key!("part-size-hint-mount"))),
        "mech.mass" => Some(strings::text(key!("part-size-hint-mass"))),
        _ => None,
    }
}

/// In the cabinet in the sheet's grid: its declared rows, the room kept free round it as one line, and the
/// front's shape, its outline and its holes after them (the pictures column draws the front). `true` when Enter was
/// pressed in a field.
fn cabinet_rows(ui: &mut Ui, e: &OpenSheet, editable: bool, events: &mut Vec<Event>) -> bool {
    use ew_viewmodel::ew_api::part_fields::Group;
    let t = theme::current(ui.ctx());
    let d = &e.sheet;
    let cells = d
        .rows
        .iter()
        .filter(|r| {
            r.group == Group::Cabinet
                && d.shows(r.path)
                && r.path != "mech.front_shape"
                && !KEEP_FREE.iter().any(|(path, _)| *path == r.path)
        })
        .map(|row| row_cell(Some(e), (row, None), editable, cabinet_help(row.path)))
        .collect();
    let mut save = crate::parts_sheet::grid(ui, cells, events);
    save |= keep_free(ui, e, editable, events);
    ui.add_space(t.space_3);
    save | front_section(ui, e, editable, events)
}

/// The sides of the room kept free round a part, in their order on its line, each with its word; a clearance the part
/// declares besides these stands in the grid as any other field.
const KEEP_FREE: [(&str, strings::Key<'static>); 5] = [
    ("mech.clearance.top", key!("parts-free-top")),
    ("mech.clearance.bottom", key!("parts-free-bottom")),
    ("mech.clearance.left", key!("parts-free-left")),
    ("mech.clearance.right", key!("parts-free-right")),
    ("mech.clearance.front", key!("parts-free-front")),
];

/// The room kept free round the part (doc 16a §6.27): one line, above, below, left, right and, for a part behind the
/// door, in front, in millimetres; a side the part does not have as its texts read now ([`ew_viewmodel::ew_api::PartSheet::shows`]) is left
/// out.
fn keep_free(ui: &mut Ui, e: &OpenSheet, editable: bool, events: &mut Vec<Event>) -> bool {
    let t = theme::current(ui.ctx());
    let d = &e.sheet;
    let sides = KEEP_FREE;
    let rows: Vec<_> = sides
        .iter()
        .filter(|(path, _)| d.shows(path))
        .filter_map(|(path, word)| d.rows.iter().find(|r| r.path == *path).map(|r| (r, *word)))
        .collect();
    if rows.is_empty() {
        return false;
    }
    let mut enter = false;
    // Wrapped: in a narrow column (two columns at 2560 × 1440) the sides that have no room go under the others rather
    // than past the column's edge.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        crate::parts_sheet::label(
            ui,
            strings::text(key!("parts-free")),
            Some(strings::text(key!("part-size-hint-clearance"))),
        );
        ui.add_space(t.space_3);
        let each = (ui.available_width() / rows.len() as f32).max(t.size_control * 3.0);
        for (row, word) in rows {
            ui.allocate_ui_with_layout(
                vec2(each, t.size_control),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(RichText::new(strings::text(word)).color(t.text_tertiary.color32()));
                    ui.add_space(t.space_2);
                    let name = ew_viewmodel::shell::parts_place_state::field_label(row.path);
                    let shown = d.shown_row(row, window_comma());
                    let mut text = shown.to_string();
                    if !editable {
                        let shown = if text.is_empty() {
                            "\u{2014}".to_owned()
                        } else {
                            size_said(&text)
                        };
                        ui.label(shown);
                        // The sides stand apart as the fields do ("above —  below —").
                        ui.add_space(t.space_4);
                        return;
                    }
                    // The sheet's one field, as every other value of the form.
                    let says = e.field_says(row.path);
                    let width = t.size_control * 1.5 + says.as_ref().map_or(0.0, |_| t.icon_sm + t.space_1);
                    let edit =
                        crate::parts_sheet::field_edit(ui, (row.path, &mut text), "", width, says.as_ref());
                    edit.widget_info(|| named_edit(&shown, &text, &name));
                    ui.add_space(t.space_1);
                    ui.label(
                        RichText::new(ew_viewmodel::ew_api::unit_of(row.path).unwrap_or_default())
                            .color(t.text_secondary.color32()),
                    );
                    ui.add_space(t.space_4);
                    enter |= edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if text != shown {
                        events.push(Event::Action(
                            "parts.field",
                            json!({ "field": row.path, "value": text }),
                        ));
                    }
                },
            );
        }
    });
    enter
}

/// The words of a choice value of the part member `path`; an empty value is "Not given".
fn choice_words(path: &str, value: &str) -> String {
    if value.is_empty() {
        strings::text(key!("part-size-mount-none")).to_owned()
    } else {
        strings::field_choice_text("part", path, value)
    }
}

/// Whether a check box's text says yes (the grid's display of a true value, in either language).
fn says_yes(text: &str) -> bool {
    matches!(text, "true" | "yes" | "Yes" | "ja" | "Ja")
}

/// One declared row of the part as a cell of the sheet's grid (doc 07 §5.4, the declaration of a part's fields): its
/// label is its declared word, a length's unit after its value; its editor follows its value type (a choice for a
/// closed list of words, a check box for a yes or no, else a text); plain text where the group is not the person's to
/// change; `help` its tooltip.
fn row_cell<'a>(
    e: Option<&'a OpenSheet>,
    (row, hint): (&'a ew_viewmodel::ew_api::DraftRow, Option<&'a str>),
    editable: bool,
    help: Option<&'static str>,
) -> crate::parts_sheet::Cell<'a> {
    use ew_viewmodel::ew_api::output::FieldType;
    let label = ew_viewmodel::shell::parts_place_state::field_label(row.path);
    let field = row.path;
    let cell: crate::parts_sheet::Cell<'a> = match row.ty.inner() {
        FieldType::Enum { options } => {
            let choices: Vec<String> = row
                .ty
                .is_optional()
                .then(String::new)
                .into_iter()
                .chain(options.iter().cloned())
                .collect();
            Box::new(move |ui, ev| {
                let v = crate::parts_sheet::Value {
                    field,
                    label: &label,
                    text: &row.text,
                    unit: None,
                    help,
                    says: e.and_then(|e| e.field_says(field)),
                    hint,
                    editable,
                    focus: false,
                };
                if let Some(c) = crate::parts_sheet::choice(ui, &v, &choices, |w| choice_words(field, w)) {
                    ev.push(Event::Action(
                        "parts.field",
                        json!({ "field": field, "value": c }),
                    ));
                }
                false
            })
        }
        FieldType::Bool => Box::new(move |ui, ev| {
            let t = theme::current(ui.ctx());
            // A tick's word says what it is for: what reads it, by its declaration.
            let help = help.or_else(|| {
                let declared = ew_viewmodel::ew_api::part_fields::field(field)?;
                strings::lookup(declared.readers.first()?.says)
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                crate::parts_sheet::label(ui, &label, help);
                ui.add_space(t.space_3);
                let mut on = says_yes(&row.text);
                let mut r = ui.add_enabled(
                    editable,
                    egui::Checkbox::without_text(&mut on).indeterminate(hint.is_some()),
                );
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, editable, on, &label));
                // The tick says what its word says; one that is locked says why.
                match help {
                    _ if !editable => r = r.disabled_tip(Some(strings::text(key!("reason-part-not-yours")))),
                    Some(help) => r = r.tip(help),
                    None => {}
                }
                if r.changed() {
                    ev.push(Event::Action(
                        "parts.field",
                        json!({ "field": field, "value": on.to_string() }),
                    ));
                }
            });
            false
        }),
        _ => {
            // The unit its number is given in, after the value.
            let unit = ew_viewmodel::ew_api::unit_of(field);
            let says = e.and_then(|e| e.field_says(field));
            // Several parts' rows come in the sheet's mark already.
            let shown = e.map_or_else(
                || row.text.as_str().into(),
                |e| e.sheet.shown_row(row, window_comma()),
            );
            Box::new(move |ui, ev| {
                crate::parts_sheet::text_value(
                    ui,
                    crate::parts_sheet::Value {
                        field,
                        label: &label,
                        text: &shown,
                        unit,
                        help,
                        says,
                        hint,
                        editable,
                        focus: false,
                    },
                    ev,
                )
            })
        }
    };
    if e.is_some_and(|e| ringed_at(e, field)) {
        Box::new(move |ui, ev| crate::parts_sheet::ringed(ui, true, |ui| cell(ui, ev)))
    } else {
        cell
    }
}

/// The front (doc 07 §5.4): the Shape and the outline line with Import outline… and Remove side by side in the grid,
/// then the Holes table with its Kind and Size cells (the pictures column draws the front). `true` when Enter was
/// pressed in a field.
fn front_section(ui: &mut Ui, e: &OpenSheet, editable: bool, events: &mut Vec<Event>) -> bool {
    let t = theme::current(ui.ctx());
    let d = &e.sheet;
    let mut cells: Vec<crate::parts_sheet::Cell<'_>> = Vec::new();
    if let Some(row) = d.row("mech.front_shape") {
        cells.push(row_cell(Some(e), (row, None), editable, None));
    }
    cells.push(Box::new(move |ui, ev| {
        let t = theme::current(ui.ctx());
        // Wrapped: a button that has no room left on the line goes under it, never past the card's edge.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            crate::parts_sheet::label(ui, strings::text(key!("part-front-outline")), None);
            ui.add_space(t.space_3);
            ui.spacing_mut().item_spacing.x = t.space_2;
            let words = if d.outline.is_empty() {
                strings::text(key!("part-front-outline-none")).to_owned()
            } else {
                strings::format_count(count_key!("part-front-outline-lines"), d.outline.len())
            };
            ui.label(RichText::new(words).color(t.text_secondary.color32()));
            if editable {
                if ui.button(strings::text(key!("part-front-import"))).clicked() {
                    ev.push(Event::Action("parts.outline", json!({})));
                }
                if !d.outline.is_empty() && ui.button(strings::text(key!("part-front-remove"))).clicked() {
                    ev.push(Event::Action(
                        "parts.field",
                        json!({ "field": "mech.front_2d", "value": "" }),
                    ));
                }
            }
        });
        false
    }));
    let save = crate::parts_sheet::grid(ui, cells, events);
    let id = ui.make_persistent_id("part-outline-import");
    components::import_report(ui, id, &e.outline_report());
    ui.add_space(t.space_3);
    if let Some(table) = d.table("mech.holes") {
        if let Some(text) = table_hint(table.path) {
            ui.add(egui::Label::new(components::small_secondary(&t, text)).wrap());
        }
        crate::parts_sheet::ringed(ui, ringed_at(e, table.path), |ui| {
            declared_table(ui, e, table, editable, events);
        });
    }
    save
}

/// A picture of the place: `list`, of `(w, h)`, rendered by the CPU renderer at the resolution that fits the width
/// given, centred on the sheet's colour with a 1-px border; the texture kept while the picture and the resolution stay.
fn rendered(
    ui: &mut Ui,
    salt: &'static str,
    name: strings::Key<'static>,
    list: &ew_dl::DisplayList,
    (w, h): (ew_units::Nm, ew_units::Nm),
    margin: f32,
) -> Option<egui::Rect> {
    let list = list.clone();
    let t = theme::current(ui.ctx());
    // The picture fills its box: as wide as it, as high as what the box has left.
    let width = ui.available_width().max(1.0);
    let height = ui.available_height().max(1.0);
    let (whole, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // The room round the drawing for what is written at it (a size).
    let rect = whole.shrink(margin);
    let name = strings::text(name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, name));
    let ppp = f64::from(ui.ctx().pixels_per_point());
    let (sw, sh) = (w.0.max(1) as f64, h.0.max(1) as f64);
    let inner = |l: f32| (f64::from(l) - 8.0).max(1.0) * ppp;
    // pixels per nm at 1 dpi: 1 / 25.4e6
    let dpi = (inner(width) / sw).min(inner(height) / sh) * 25_400_000.0;
    let dpi = (dpi.floor() as u32).clamp(12, 600);
    let slot = egui::Id::unique(salt);
    let list = std::sync::Arc::new(list);
    let kept = ui
        .ctx()
        .data(|m| m.get_temp::<(std::sync::Arc<ew_dl::DisplayList>, u32, egui::TextureHandle)>(slot))
        .filter(|(l, k, _)| **l == *list && *k == dpi)
        .map(|(_, _, texture)| texture);
    let texture = match kept {
        Some(texture) => Some(texture),
        None => {
            let px = |nm: i64| u32::try_from(i128::from(nm) * i128::from(dpi) / 25_400_000).ok();
            let options = px(w.0).zip(px(h.0)).map(|(pw, ph)| ew_render_cpu::RegionOptions {
                dpi,
                x: 0,
                y: 0,
                width: pw.clamp(1, 4096),
                height: ph.clamp(1, 4096),
                background: ew_dl::Color::WHITE,
                surround: ew_dl::Color::WHITE,
            });
            let sheet = ew_render_cpu::SheetSize { width: w, height: h };
            let bounds = ew_render_cpu::ItemBounds::of(&list, None);
            let image = options.and_then(|o| {
                ew_render_cpu::render_region(
                    &list,
                    Some(&bounds),
                    sheet,
                    &o,
                    ew_viewmodel::ew_api::output::font_bytes(),
                    None,
                )
                .ok()
            });
            let made = image.map(|(image, _)| {
                let colour = egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.pixels,
                );
                ui.ctx().load_texture(salt, colour, egui::TextureOptions::LINEAR)
            });
            if let Some(texture) = &made {
                ui.ctx()
                    .data_mut(|m| m.insert_temp(slot, (list.clone(), dpi, texture.clone())));
            }
            made
        }
    };
    let painter = ui.painter();
    painter.rect_filled(whole, theme::radius(t.radius_sm), t.canvas_sheet.color32());
    let shown = texture.map(|texture| {
        let size = texture.size_vec2() / ui.ctx().pixels_per_point();
        let scale = (rect.width() / size.x).min(rect.height() / size.y).min(1.0);
        let shown = egui::Rect::from_center_size(rect.center(), size * scale);
        painter.image(
            texture.id(),
            shown,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            theme::NO_TINT,
        );
        shown
    });
    painter.rect_stroke(
        whole,
        theme::radius(t.radius_sm),
        theme::stroke(t.border_width, t.border_default),
        egui::StrokeKind::Inside,
    );
    shown
}

/// A size of a part as typed (`35`, `35 mm`, `3,5 cm`) as its number of millimetres in the window's mark; `None` where
/// it does not read as a length.
fn size_number(text: &str) -> Option<String> {
    let read = ew_viewmodel::ew_api::output::read_mm(text, None);
    read.ok().map(|nm| strings::mm(nm, strings::LengthOf::Library))
}

/// A size of a part with its unit, said once: [`size_number`] in millimetres; a text that does not read stands as typed.
fn size_said(text: &str) -> String {
    size_number(text).map_or_else(
        || text.to_owned(),
        |n| strings::format(key!("parts-size-mm"), &[&n]),
    )
}

/// The sizes written at the front's drawing `shown` (doc 07 §5.6, picture A): the width under it, the height at its
/// right, and under the picture how it mounts and how deep it is, each as typed with its unit.
fn size_marks(ui: &mut Ui, shown: egui::Rect, d: &ew_viewmodel::ew_api::PartSheet) {
    let t = theme::current(ui.ctx());
    let cabinet = d.text("kind") == "enclosure";
    let text = |path: &str| {
        d.row(path)
            .map(|r| r.text.trim().to_owned())
            .filter(|x| !x.is_empty())
    };
    let (w, h, depth) = if cabinet {
        (
            text("sections.enclosure.width"),
            text("sections.enclosure.height"),
            text("sections.enclosure.depth"),
        )
    } else {
        (text("mech.width"), text("mech.height"), text("mech.depth"))
    };
    let depth = depth.and_then(|d| size_number(&d));
    let font = theme::font(&t.type_small);
    let colour = t.text_secondary.color32();
    let painter = ui.painter();
    if let Some(w) = w {
        painter.text(
            pos2(shown.center().x, shown.bottom() + t.space_1),
            egui::Align2::CENTER_TOP,
            size_said(&w),
            font.clone(),
            colour,
        );
    }
    if let Some(h) = h {
        painter.text(
            pos2(shown.right() + t.space_2, shown.center().y),
            egui::Align2::LEFT_CENTER,
            size_said(&h),
            font,
            colour,
        );
    }
    let mount = d
        .row("mech.mount_kind")
        .map(|r| r.text.as_str())
        .filter(|m| !m.is_empty() && !cabinet)
        .map(|m| choice_words("mech.mount_kind", m));
    let line = match (mount, depth) {
        (Some(m), Some(d)) => strings::format(key!("parts-size-mount-depth"), &[&m, &d]),
        (Some(m), None) => m,
        (None, Some(d)) => strings::format(key!("parts-size-depth"), &[&d]),
        (None, None) => return,
    };
    ui.add(egui::Label::new(components::small_secondary(&t, line)).wrap());
}

/// What About shows of the open part, each a label and its value: its functions (as the sheet reads now, saved or not)
/// and where it comes from, then what it holds that nothing asks for (a GTIN), shown and written back as it is. A new
/// part comes from nowhere yet and has no About until it holds functions or another fact ([`sheet_groups`]).
fn about_facts(d: &ew_viewmodel::ew_api::PartSheet) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if !d.new || !d.functions.is_empty() {
        let functions = if d.functions.is_empty() {
            strings::text(key!("part-none")).to_owned()
        } else {
            d.functions
                .iter()
                .map(strings::render)
                .collect::<Vec<_>>()
                .join(", ")
        };
        out.push((strings::text(key!("part-field-functions")), functions));
    }
    if !d.new {
        let source = match &d.library {
            Some(name) => format!("{} \u{b7} {}", strings::render(name), d.version),
            None => format!(
                "{} \u{b7} {}",
                strings::text(key!("part-choose-view-project")),
                d.version
            ),
        };
        out.push((strings::text(key!("part-field-source")), source));
    }
    for (path, word, ty, value) in d.also_stored_typed() {
        let shown = match ty.inner() {
            ew_viewmodel::ew_api::output::FieldType::Bool => bool_words(&value).map_or(value, str::to_owned),
            ew_viewmodel::ew_api::output::FieldType::Enum { .. } if !value.is_empty() => {
                strings::field_choice_text("part", path, &value)
            }
            _ => value,
        };
        out.push((strings::text(strings::Key::run_time(word)), shown));
    }
    out
}

/// Formats a read-only `FieldType::Bool` text (`"yes"` / `"no"`) in the window's language.
pub(super) fn bool_words(text: &str) -> Option<&'static str> {
    match text {
        "yes" | "true" => Some(strings::text(key!("props-yes"))),
        "no" | "false" => Some(strings::text(key!("props-no"))),
        _ => None,
    }
}

/// The read-only facts of About ([`about_facts`]), a long value (every function of a contactor) wrapped inside the
/// card.
fn read_only_facts(ui: &mut Ui, e: &OpenSheet) {
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_3);
    for (label, value) in about_facts(&e.sheet) {
        crate::components::form_row(ui, label, |ui, _| {
            ui.add(egui::Label::new(RichText::new(value).color(t.text_secondary.color32())).wrap());
        });
    }
}

/// The card width of What is it? at 1920 × 1080, and at 2560 × 1440, where the cards grow with the width (doc 07
/// §5.14 rule 1).
const CARD_WIDTH: [f32; 2] = [300.0, 400.0];

/// New part…'s first question (doc 07 §5.5, picture v10): the starts' cards in their groups, three to a row, and A
/// part like it…; or, after that card, the line that asks for the part to start from. Asked at a group of its cards
/// (`asked`, [`PartsPlace::asked_at`]), Pneumatics, it opens scrolled to its end once, so that the pneumatic cards are
/// in view (doc 07 §5.14 rule 1); asked anew it opens at its top.
fn question(
    ui: &mut Ui,
    asking: Asking,
    asked: (Option<ew_viewmodel::ew_api::parts::StartGroup>, u64),
    two: bool,
    events: &mut Vec<Event>,
) {
    use ew_viewmodel::ew_api::parts::{STARTS, StartGroup};
    let t = theme::current(ui.ctx());
    let card = CARD_WIDTH[usize::from(two)];
    let width = ui
        .available_width()
        .min(3.0 * card + 2.0 * t.space_3 + 2.0 * t.space_5);
    // The asking it last opened scrolled for: each asking scrolls once, so the person scrolls freely after it.
    let scrolled = egui::Id::unique("parts-question-scrolled");
    let to_end =
        asked.0 == Some(StartGroup::Fluid) && ui.ctx().data(|d| d.get_temp::<u64>(scrolled)) != Some(asked.1);
    let rect = egui::Rect::from_min_size(
        pos2(ui.max_rect().center().x - width / 2.0, ui.cursor().top()),
        vec2(width, ui.available_height()),
    );
    ui.painter()
        .rect_filled(rect, theme::radius(t.radius_lg), t.surface_panel.color32());
    ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(t.space_5)), |ui| {
        ScrollArea::vertical()
            .id_salt(("parts-question", asked.1))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(strings::text(key!("parts-new-title"))).font(theme::font(&t.type_title)),
                );
                ui.add_space(t.space_1);
                if asking == Asking::LikeWhich {
                    ui.label(
                        RichText::new(strings::text(key!("parts-like-which")))
                            .color(t.text_secondary.color32()),
                    );
                    return;
                }
                ui.label(
                    RichText::new(strings::text(key!("parts-what-is-it"))).color(t.text_secondary.color32()),
                );
                let cols = ((ui.available_width() + t.space_3) / (card + t.space_3))
                    .floor()
                    .max(1.0);
                let card_w = (ui.available_width() - (cols - 1.0) * t.space_3) / cols;
                let mut cards = |ui: &mut Ui,
                                 list: Vec<(
                    &'static str,
                    strings::Key<'static>,
                    strings::Key<'static>,
                    serde_json::Value,
                )>| {
                    for row in list.chunks(cols as usize) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = t.space_3;
                            for (icon, word, line, params) in row {
                                if start_card(ui, card_w, icon, *word, *line) {
                                    events.push(Event::Action("parts.new", params.clone()));
                                }
                            }
                        });
                        ui.add_space(t.space_3);
                    }
                };
                for group in StartGroup::ALL {
                    ui.add_space(t.space_4);
                    let heading = strings::text(strings::Key::run_time(group.word())).to_uppercase();
                    ui.label(RichText::new(heading).font(theme::font(&t.type_label)));
                    ui.add_space(t.space_2);
                    let list = STARTS
                        .iter()
                        .filter_map(|s| s.card.filter(|c| c.group == group).map(|c| (s, c)))
                        .map(|(s, c)| {
                            (
                                c.icon,
                                strings::Key::run_time(c.word),
                                strings::Key::run_time(c.line),
                                json!({ "start": s.name }),
                            )
                        })
                        .collect();
                    cards(ui, list);
                }
                ui.add_space(t.space_4);
                let heading = strings::text(key!("parts-start-from")).to_uppercase();
                ui.label(RichText::new(heading).font(theme::font(&t.type_label)));
                ui.add_space(t.space_2);
                cards(
                    ui,
                    vec![(
                        "copy",
                        key!("parts-like-card"),
                        key!("parts-like-card-line"),
                        json!({ "like": true }),
                    )],
                );
                if to_end {
                    ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                    ui.ctx().data_mut(|d| d.insert_temp(scrolled, asked.1));
                }
            });
    });
}

/// One card of What is it?: its icon, its title and its line; `true` when clicked. Its accessible name is its title.
fn start_card(
    ui: &mut Ui,
    width: f32,
    icon: &str,
    word: strings::Key<'static>,
    line: strings::Key<'static>,
) -> bool {
    let t = theme::current(ui.ctx());
    let title = strings::text(word);
    let inner = egui::Frame::NONE
        .fill(t.surface_panel.color32())
        .stroke(theme::stroke(t.border_width, t.border_subtle))
        .corner_radius(theme::radius(t.radius_md))
        .inner_margin(egui::Margin::same(t.space_3 as i8))
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * t.space_3);
            ui.horizontal_top(|ui| {
                if let Some(id) = IconId::from_key(icon) {
                    mark(ui, id, t.text_secondary.color32());
                }
                ui.add_space(t.space_2);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).font(theme::font(&t.type_body_strong)));
                    ui.add(egui::Label::new(components::small_secondary(&t, strings::text(line))).wrap());
                });
            });
        });
    let r = ui.interact(
        inner.response.rect,
        inner.response.id.with("start-card"),
        Sense::click(),
    );
    if r.hovered() {
        ui.painter().rect_stroke(
            inner.response.rect,
            theme::radius(t.radius_md),
            theme::stroke(t.border_width, t.accent),
            egui::StrokeKind::Inside,
        );
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    r.clicked()
}

/// A sheet table's header cell (doc 16a §6.27): `type.small` in the secondary text colour.
fn table_header(ui: &mut Ui, text: &str) {
    let t = theme::current(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(theme::font(&t.type_small))
            .color(t.text_secondary.color32()),
    );
}

/// The width of a pin cell (doc 16a §6.27).
const PIN_CELL: f32 = 64.0;

/// A pin cell (doc 16a §6.27): 64 px wide, its text centred, a hairline round it; an empty one has a dashed frame and
/// the standard's number `standard` greyed in it; it takes the keys where `focus` asks. Named `name`, `field` to Ready
/// for and the picture while it has the focus; the text typed when it changed.
pub(crate) fn pin_cell(
    ui: &mut Ui,
    (field, value): (&str, &str),
    (standard, focus): (&str, bool),
    name: &str,
) -> Option<String> {
    let t = theme::current(ui.ctx());
    let mut text = value.to_owned();
    let edit = kept_field(ui, &mut text, |ui, e| {
        ui.add(
            e.hint_text(RichText::new(standard).color(t.text_disabled.color32()))
                .align(egui::Align2::CENTER_CENTER)
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(2, 3)))
                .desired_width(PIN_CELL - 4.0)
                .min_size(vec2(PIN_CELL, t.size_control)),
        )
    });
    edit.widget_info(|| named_edit(value, &text, name));
    if focus {
        edit.request_focus();
        edit.scroll_to_me(Some(egui::Align::Center));
    }
    crate::parts_sheet::note_focus(ui, &edit, field);
    crate::parts_sheet::cell(ui, field, &edit);
    let r = edit.rect;
    let radius = theme::radius(t.radius_sm);
    if edit.has_focus() {
        ui.painter().rect_stroke(
            r,
            radius,
            theme::stroke(t.focus_width, t.focus),
            egui::StrokeKind::Inside,
        );
    } else if value.is_empty() {
        let stroke = theme::stroke(t.border_width, t.border_control);
        let corners = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ];
        for w in corners.windows(2) {
            ui.painter()
                .extend(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 3.0, 2.0));
        }
    } else {
        ui.painter().rect_stroke(
            r,
            radius,
            theme::stroke(t.border_width, t.border_default),
            egui::StrokeKind::Inside,
        );
    }
    (text != value).then_some(text)
}

/// A typed field in a cell of the box's pin table, `field` on `value`, named `name`: no frame, a hairline under it.
pub(crate) fn table_text(
    ui: &mut Ui,
    shell: &ShellModel,
    (field, value, name): (Field, &str, &str),
    width: f32,
    events: &mut Vec<Event>,
) -> egui::Response {
    let t = theme::current(ui.ctx());
    let edit = TypedField::new(field, name, value).show(ui, shell, events, |ui, e| {
        ui.add(e.frame(egui::Frame::NONE).desired_width(width))
    });
    // A text longer than the cell shows is whole in its tooltip.
    let edit = if components::text_width(ui, value, theme::font(&t.type_body)) > width {
        edit.on_hover_text(value)
    } else {
        edit
    };
    let colour = if edit.has_focus() {
        t.focus
    } else {
        t.border_subtle
    };
    ui.painter().hline(
        edit.rect.x_range(),
        edit.rect.bottom(),
        theme::stroke(t.border_width, colour),
    );
    edit
}

#[cfg(test)]
mod lack_tests {
    use super::lack_shown;
    use ew_viewmodel::shell::parts_place_state::LackLine;

    /// One unit per char: a line that fits stays whole; a longer one elides its items and keeps how many more, which the
    /// window cut off at the column at 1920 and 2560 alike.
    #[test]
    fn a_lack_line_keeps_how_many_more() {
        let m = |s: &str| s.chars().count() as f32;
        let lack = LackLine {
            items: "Hole table: holes \u{b7} Footprint: width, height".to_owned(),
            more: Some("and 2 more".to_owned()),
            field: None,
        };
        assert_eq!(lack_shown(&lack, 200.0, m), lack.said());
        let shown = lack_shown(&lack, 30.0, m);
        assert!(shown.ends_with("\u{2026} \u{b7} and 2 more"), "{shown}");
        assert!(m(&shown) <= 30.0, "{shown}");
    }

    #[test]
    fn parts_search_hint_fits_at_1920() {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let list_inner = super::LIST_WIDTH[0] - 2.0 * t.space_3;
        let mut results = Vec::new();
        for locale in ["en-GB", "nl-NL"] {
            let t = t.clone();
            assert!(ew_viewmodel::strings::set_locale(locale));
            let hint = ew_viewmodel::strings::text(ew_viewmodel::key!("parts-search-hint")).to_owned();
            let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let measured = std::sync::Arc::new(std::sync::Mutex::new((egui::Rect::NOTHING, 0.0_f32)));
            let ready_w = ready.clone();
            let measured_w = measured.clone();
            let mut query = String::new();
            let h_hint = hint.clone();
            let mut h = egui_kittest::Harness::builder()
                .with_size(egui::vec2(list_inner + 40.0, 100.0))
                .build_ui(move |ui| {
                    if !ready_w.swap(true, std::sync::atomic::Ordering::Relaxed) {
                        crate::fonts::install(ui.ctx());
                        crate::theme::install(ui.ctx(), &t);
                        return;
                    }
                    let box_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(list_inner, 60.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(box_rect), |ui| {
                        let r = super::view_field(ui, &mut query, |ui, e| {
                            ui.add(e.hint_text(&h_hint).desired_width(f32::INFINITY))
                        });
                        let font = crate::theme::font(&t.type_body);
                        let tw = crate::components::text_width(ui, &h_hint, font);
                        *measured_w.lock().unwrap() = (r.rect, tw);
                    });
                });
            h.run();
            let (field_rect, text_w) = *measured.lock().unwrap();
            let inner_w = field_rect.width() - 2.0 * h.ctx.global_style().spacing.button_padding.x;
            if text_w > inner_w {
                results.push(format!(
                    "{locale}: hint {hint:?} needs {text_w:.1}px, field has {inner_w:.1}px (outer {:.1}px)",
                    field_rect.width()
                ));
            }
        }
        assert!(results.is_empty(), "{}", results.join("\n"));
    }
}
