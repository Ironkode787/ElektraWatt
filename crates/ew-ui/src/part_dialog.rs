// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The body of the part selection dialog inside the 640-px form dialog frame (`crate::dialog`).
//!
//! **Choose a part** (doc 07 §5.11). The search field (first focus), a filter row (the four views, Show deprecated and
//! withdrawn), the list of the parts that can stand there as a table, the line under it that counts and shows the
//! others, and at the right what follows for the row under the cursor. Typing edits the search (`part.search`), Up and
//! Down move the active row, Enter chooses it (`part.pick` with its 1-based `index`), Escape cancels. No row is active
//! until the person chooses one (a click, or Down from the field). A row: the favourite star (a button named
//! "Favourite", `part.favourite`), then Part number, Maker, Description, Data, Width and where it lives, the part in use
//! first and greyed, a line under a row that cannot stand there or lacks a value. AccessKit: the list is a `ListBox`
//! named "Parts" whose rows are `ListBoxOption`s with position and set size.

use egui::{Key, RichText, ScrollArea, Sense, Ui, vec2};
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::ew_api::window::CardDocument;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::part_chooser::{PART_ROWS, PartChooser};
use ew_viewmodel::shell::parts::offer_view_words;
use ew_viewmodel::shell::parts::part_dialog::Under;
use ew_viewmodel::strings;
use ew_viewmodel::{count_key, key};
use serde_json::json;

use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::view_field;
use crate::icons::IconId;
use crate::theme;
use crate::theme::shares::PART_LIST_SHARE;

/// The width of the right side, what follows for the row under the cursor (doc 16a §6.27).
const PANE_WIDTH: f32 = 430.0;

fn active_id() -> egui::Id {
    egui::Id::unique("part-choose-active")
}

/// The part dialog's active row (0-based), kept in the window's memory; `None` until the person chooses one.
pub(crate) fn active(ctx: &egui::Context) -> Option<usize> {
    ctx.data(|d| d.get_temp(active_id()).flatten())
}

fn set_active(ctx: &egui::Context, i: Option<usize>) {
    ctx.data_mut(|d| d.insert_temp(active_id(), i));
}

/// The part selection dialog's body.
pub(crate) fn chooser(
    ui: &mut Ui,
    shell: &ShellModel,
    c: &PartChooser,
    just_opened: bool,
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    let ctx = ui.ctx().clone();
    if just_opened {
        set_active(&ctx, None);
    }
    let mut text = c.query.text.clone();
    let search = view_field(ui, &mut text, |ui, e| {
        ui.add(
            e.hint_text(strings::text(key!("part-choose-search")))
                .desired_width(ui.available_width())
                .min_size(vec2(0.0, t.size_control)),
        )
    });
    search.widget_info(|| {
        egui::WidgetInfo::text_edit(
            true,
            c.query.text.as_str(),
            text.as_str(),
            strings::text(key!("part-choose-search")),
        )
    });
    if just_opened {
        search.request_focus();
    }
    if text != c.query.text {
        set_active(&ctx, None);
        events.push(Event::Action("part.search", json!({ "text": text })));
    }
    ui.add_space(t.space_2);
    ui.horizontal_wrapped(|ui| {
        for v in ew_viewmodel::ew_api::OfferView::ALL {
            if ui
                .selectable_label(c.query.view == v, offer_view_words(v))
                .clicked()
            {
                set_active(&ctx, None);
                events.push(Event::Action("part.search", json!({ "view": v.word() })));
            }
        }
        ui.add_space(t.space_3);
        let mut inactive = c.query.include_inactive;
        if ui
            .checkbox(&mut inactive, strings::text(key!("part-choose-inactive")))
            .changed()
        {
            events.push(Event::Action("part.search", json!({ "inactive": inactive })));
        }
    });
    ui.add_space(t.space_2);
    let n = c.shown().min(PART_ROWS);
    let mut act = active(&ctx).filter(|i| *i < n);
    let (up, down, enter) = ui.input(|i| {
        (
            i.key_pressed(Key::ArrowUp),
            i.key_pressed(Key::ArrowDown),
            i.key_pressed(Key::Enter),
        )
    });
    // Down from no row takes the first; Up from the first stays on it.
    match act {
        None if down && n > 0 => act = Some(0),
        Some(i) if down && i + 1 < n => act = Some(i + 1),
        Some(i) if up && i > 0 => act = Some(i - 1),
        _ => {}
    }
    // The list at the left, what follows for the row under the cursor at the right (doc 16a §6.27).
    let pane = PANE_WIDTH.min(ui.available_width() * 0.4);
    let list_width = ui.available_width() - pane - t.space_4;
    let height = crate::dialog::grown(t.size_row * 10.0, PART_LIST_SHARE, ctx.content_rect().height());
    let columns = Columns::for_rows(ui, list_width, &t, c, n);
    let mut picked: Option<usize> = None;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(list_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(list_width);
                columns.heading(ui, &t);
                let list_name = strings::text(key!("part-choose-list"));
                // Doc 16a §2: the list takes the window's height as it grows, ten rows at the floor.
                let list_id = ui.scope_id().with("part-choose-list");
                let list_rect =
                    egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
                let list = ui.interact(list_rect, list_id, Sense::hover());
                list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBox, true, list_name));
                ui.scope_builder(egui::UiBuilder::new().accessibility_parent(list_id), |ui| {
                    // Its bar shows as the pane's beside it does; the rows keep the widget colours (the star).
                    let widgets = ui.visuals().widgets.clone();
                    crate::components::visible_scroll_bars(ui, &t, 0.0);
                    ScrollArea::vertical()
                        .id_salt("part-choose-scroll")
                        .max_height(height)
                        .min_scrolled_height(height)
                        .show(ui, |ui| {
                            ui.visuals_mut().widgets = widgets;
                            ui.set_min_width(ui.available_width());
                            // Rows edge to edge, as the navigators' (doc 16a §6.6): a press between two rows
                            // reaches one.
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (i, o) in c.offers.iter().take(n).enumerate() {
                                // A strip accessory's parts that say no kind, under their heading (doc 08 §4).
                                if o.unsaid && (i == 0 || c.offers.get(i - 1).is_some_and(|b| !b.unsaid)) {
                                    ui.add_space(t.space_2);
                                    ui.label(crate::components::small_secondary(
                                        &t,
                                        strings::text(key!("form-accessory-kind-not-said")),
                                    ));
                                }
                                let selected = act == Some(i);
                                let row = offer_row(ui, (c, i, o), selected, &columns, events);
                                ui.ctx().accesskit_node_builder(row.id, |node| {
                                    node.set_selected(selected);
                                    node.set_position_in_set(i + 1);
                                    node.set_size_of_set(n);
                                });
                                if row.clicked() {
                                    act = Some(i);
                                }
                                if row.double_clicked() {
                                    picked = Some(i);
                                }
                                if selected && (up || down) {
                                    row.scroll_to_me(None);
                                }
                            }
                        });
                });
                if n == 0 {
                    ui.label(
                        RichText::new(strings::format(key!("part-choose-empty"), &[&c.query.text]))
                            .color(t.text_secondary.color32()),
                    );
                }
                // The parts that can stand there are listed; the line under the list counts them and shows the others,
                // each with why, on request (doc 07 §5.11).
                let cannot = c.offers.len() - c.standing;
                if cannot > 0 {
                    ui.add_space(t.space_2);
                    ui.horizontal(|ui| {
                        let (said, fits) = if c.query.fits_only {
                            ui.label(crate::components::small_secondary(
                                &t,
                                strings::format_count(count_key!("part-choose-can-stand"), c.standing),
                            ));
                            (
                                strings::format_count(count_key!("part-choose-show-cannot"), cannot),
                                false,
                            )
                        } else {
                            (strings::text(key!("part-choose-only-fits")).to_owned(), true)
                        };
                        if crate::components::link(ui, egui::Link::new(said)).clicked() {
                            set_active(&ctx, None);
                            events.push(Event::Action("part.search", json!({ "fits": fits })));
                        }
                    });
                }
            },
        );
        ui.add_space(t.space_4);
        ui.allocate_ui_with_layout(
            vec2(pane, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(pane);
                // What follows is often longer than the list is high (a parts list row is four lines): its bar shows, so
                // that a line cut at the foot says there is more under it.
                crate::components::visible_scroll_bars(ui, &t, 0.0);
                // The dialog's plan of the active row; until the shell has it for the row just taken, nothing is said.
                let words = act.and_then(|i| shell.part_replace_words(i));
                // The lead, every kind of thing Apply changes with its count, never scrolls: it stays in view with Apply
                // however long the rest is (doc 07 §5.11). The change in the weight of the card's titles, then a line
                // each, the warning mark before one whose section's lines carry it, a bullet before the others; where
                // they are more than a third of the card holds, the unmarked ones fold into a last line.
                let top = ui.cursor().min.y;
                if let Some(lead) = words.as_ref().filter(|w| w.follows).and_then(|w| w.lead.as_ref()) {
                    ui.add(
                        egui::Label::new(RichText::new(&lead.change).font(theme::font(&t.type_label))).wrap(),
                    );
                    // A line is its mark's height or its text's, whichever is the higher; the change takes one.
                    let row =
                        t.icon_sm.max(theme::font(&t.type_body).size * 1.25) + ui.spacing().item_spacing.y;
                    let room = ((height / 3.0 / row).floor() as usize).saturating_sub(1);
                    let (shown, folded) = lead.shown(room);
                    for (line, marked) in shown {
                        lead_line(ui, line, Some(*marked));
                    }
                    if let Some(folded) = folded {
                        lead_line(ui, &folded, None);
                    }
                    ui.add_space(t.space_2);
                }
                // As high as the list whatever the row says, so that the dialog holds still as the cursor moves.
                let rest = (height - (ui.cursor().min.y - top)).max(t.size_row);
                ScrollArea::vertical()
                    .id_salt("part-replace-scroll")
                    .max_height(rest)
                    .min_scrolled_height(rest)
                    .show(ui, |ui| {
                        let documents = act.and_then(|i| shell.part_dialog_documents(i));
                        what_follows(ui, (c, words.as_ref()), documents.as_ref(), (act, rest), events)
                    });
            },
        );
    });
    // A part the lists do not have is made here, and the dialog comes back on it. for devices, a part
    // whose type is not known yet is named in a few words and given as a placeholder; while its field is open, Enter
    // gives it rather than choosing the active row.
    ui.add_space(t.space_2);
    let id = egui::Id::unique("part-placeholder-words");
    let devices = matches!(c.target, ew_viewmodel::ew_api::PartTarget::Devices { .. });
    let mut words: Option<String> = if just_opened || !devices {
        None
    } else {
        ctx.data(|d| d.get_temp(id))
    };
    // Type not known yet… from the command search or the Parts row's menu: its field opens with the dialog.
    let preset = devices && just_opened && c.naming;
    let mut opened = false;
    ui.horizontal(|ui| {
        if crate::components::button(
            ui,
            crate::components::Kind::Secondary,
            strings::text(key!("action-parts-new")),
            None,
            0.0,
        )
        .clicked()
        {
            events.push(Event::Action("parts.new", serde_json::Value::Null));
        }
        opened = devices
            && words.is_none()
            && !preset
            && crate::components::button(
                ui,
                crate::components::Kind::Secondary,
                strings::text(key!("action-part-placeholder")),
                None,
                0.0,
            )
            .clicked();
        // An imported element no part of its kind can stand for: another kind may be what it is.
        if let Some(what) = shell.part_element_link()
            && crate::components::link(ui, egui::Link::new(&what.label)).clicked()
        {
            events.push(Event::Action(what.id, what.params));
        }
    });
    let naming = words.is_some();
    let opened = opened || preset;
    if opened {
        words = Some(String::new());
    }
    if let Some(text) = &mut words
        && placeholder(ui, text, opened, naming && enter, events)
    {
        words = None;
    }
    ctx.data_mut(|d| match &words {
        Some(text) => {
            d.insert_temp(id, text.clone());
        }
        None => d.remove::<String>(id),
    });
    set_active(&ctx, act);
    // The shell plans what follows for the active row: it is told the row the person moved to.
    if let Some(i) = act
        && c.cursor != Some(i)
    {
        events.push(Event::Action("part.search", json!({ "row": i + 1 })));
    }
    if enter && !naming {
        picked = act;
    }
    if let Some(i) = picked {
        events.push(Event::Action("part.pick", json!({ "index": i + 1 })));
    }
}

/// The field of Type not known yet… (doc 07 §3.3): what the part is, a note, and Use as placeholder, which (or `enter`)
/// gives it (`part.placeholder {description}`); `true` when it is given. `opened`: the field opened in this frame and
/// takes the focus.
fn placeholder(ui: &mut Ui, text: &mut String, opened: bool, enter: bool, events: &mut Vec<Event>) -> bool {
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_2);
    let label = strings::text(key!("part-placeholder-description"));
    ui.label(label);
    let before = text.clone();
    let field = view_field(ui, text, |ui, e| {
        ui.add(
            e.desired_width(ui.available_width())
                .min_size(vec2(0.0, t.size_control)),
        )
    });
    field.widget_info(|| egui::WidgetInfo::text_edit(true, before.as_str(), text.as_str(), label));
    if opened {
        field.request_focus();
    }
    // In the style of the active row's detail line above.
    ui.label(crate::components::small_secondary(
        &t,
        strings::text(key!("part-placeholder-note")),
    ));
    let words = text.trim();
    let used = crate::components::button(
        ui,
        crate::components::Kind::Secondary,
        strings::text(key!("part-placeholder-use")),
        words
            .is_empty()
            .then(|| strings::text(key!("part-placeholder-empty"))),
        0.0,
    )
    .clicked();
    let given = (used || enter) && !words.is_empty();
    if given {
        events.push(Event::Action("part.placeholder", json!({ "description": words })));
    }
    given
}

/// One labelled row of the editor: the label column, then the field; `true` when Enter was pressed in it.
/// `text` whole when `measure` finds it no wider than `room`, else its longest prefix that fits with "…" after it
/// (just "…" when nothing does).
pub(crate) fn elide_to(text: &str, room: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(text) <= room {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = chars[..mid].iter().collect::<String>() + "\u{2026}";
        if measure(&candidate) <= room {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_owned() + "\u{2026}"
}

/// The columns of the part dialog's list (doc 07 §5.11, doc 16a §6.27): the favourite star, Part number, Maker,
/// Description, Data, Width (right-aligned) and Lives, their left edges from the list's; the description takes what the
/// others leave.
struct Columns {
    /// The left edge of each column: number, maker, description, data, width's right edge, lives.
    x: [f32; 6],
    /// The left edge of the Width column, where Data ends.
    width_left: f32,
    /// The list's width.
    width: f32,
}

impl Columns {
    #[cfg(test)]
    fn of(width: f32, t: &theme::Tokens) -> Columns {
        let star = t.space_5;
        let (number, maker, data, wide, lives) = (150.0, 90.0, 80.0, 70.0, 120.0);
        let description = (width - star - number - maker - data - wide - lives).max(80.0);
        let n = star;
        let m = n + number;
        let d = m + maker;
        let a = d + description;
        let wl = a + data;
        let w = wl + wide - t.space_3;
        let l = wl + wide;
        Columns {
            x: [n, m, d, a, w, l],
            width_left: wl,
            width,
        }
    }

    /// Columns that would cut their cells take spare room from Description.
    fn fitted(width: f32, t: &theme::Tokens, want: [f32; 6]) -> Columns {
        let star = t.space_5;
        let mut w = [150.0_f32, 90.0, 0.0, 80.0, 70.0, 120.0];
        let fixed: f32 = w[0] + w[1] + w[3] + w[4] + w[5];
        w[2] = (width - star - fixed).max(80.0);
        let lack: [f32; 6] = std::array::from_fn(|k| if k == 2 { 0.0 } else { (want[k] - w[k]).max(0.0) });
        let total_lack: f32 = lack.iter().sum();
        let spare = (w[2] - want[2].max(80.0)).max(0.0);
        let moved = spare.min(total_lack);
        if moved > 0.0 {
            w[2] -= moved;
            for k in [0, 1, 3, 4, 5] {
                if lack[k] > 0.0 {
                    w[k] += moved * (lack[k] / total_lack);
                }
            }
        }
        let n = star;
        let m = n + w[0];
        let d = m + w[1];
        let a = d + w[2];
        let wl = a + w[3];
        let wr = wl + w[4] - t.space_3;
        let l = wl + w[4];
        Columns {
            x: [n, m, d, a, wr, l],
            width_left: wl,
            width,
        }
    }

    fn for_rows(ui: &Ui, width: f32, t: &theme::Tokens, c: &PartChooser, n: usize) -> Columns {
        let measure = |text: &str, font: &egui::FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), theme::NONE)
                .size()
                .x
                + t.space_2
        };
        let strong = theme::font(&t.type_body_strong);
        let body = theme::font(&t.type_body);
        let small = theme::font(&t.type_small);
        let mut want = [
            measure(strings::text(key!("part-choose-column-number")), &small),
            measure(strings::text(key!("part-choose-column-maker")), &small),
            measure(strings::text(key!("part-choose-column-description")), &small),
            measure(strings::text(key!("part-choose-column-data")), &small),
            measure(strings::text(key!("part-choose-column-width")), &small) + t.space_3,
            measure(strings::text(key!("part-choose-column-lives")), &small),
        ];
        for o in c.offers.iter().take(n) {
            let lives = if c.is_in_use(o) {
                strings::text(key!("part-choose-in-use")).to_owned()
            } else {
                PartChooser::source(o)
            };
            want[0] = want[0].max(measure(&o.part_number, &strong));
            want[1] = want[1].max(measure(&o.manufacturer, &body));
            want[2] = want[2].max(measure(&o.description, &body));
            if !o.data.is_empty() {
                want[3] = want[3].max(measure(&o.data, &body));
            }
            if !o.width.is_empty() {
                want[4] = want[4].max(measure(&o.width, &body) + t.space_3);
            }
            want[5] = want[5].max(measure(&lives, &small));
        }
        Self::fitted(width, t, want)
    }

    /// The headings over the list.
    fn heading(&self, ui: &mut Ui, t: &theme::Tokens) {
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, t.size_row), Sense::hover());
        let font = theme::font(&t.type_small);
        let colour = t.text_tertiary.color32();
        let words = [
            key!("part-choose-column-number"),
            key!("part-choose-column-maker"),
            key!("part-choose-column-description"),
            key!("part-choose-column-data"),
            key!("part-choose-column-width"),
            key!("part-choose-column-lives"),
        ];
        for (k, word) in words.into_iter().enumerate() {
            let align = if k == 4 {
                egui::Align2::RIGHT_CENTER
            } else {
                egui::Align2::LEFT_CENTER
            };
            ui.painter().text(
                egui::pos2(rect.left() + self.x[k], rect.center().y),
                align,
                strings::text(word),
                font.clone(),
                colour,
            );
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            theme::stroke(t.border_width, t.border_subtle),
        );
    }
}

/// One offer of the list: the star, then its part number, maker, description, Data, Width and where it lives in their
/// columns, each cut to its column with its whole text in the row's tooltip; the part in use greyed, "in use now"; a
/// part that cannot stand there or fits only some of the devices greyed, its reason whole under it, on as many lines as
/// it takes, as that of a part that lacks a value the part in use gives.
fn offer_row(
    ui: &mut Ui,
    (c, i, o): (&PartChooser, usize, &ew_viewmodel::ew_api::PartOffer),
    selected: bool,
    columns: &Columns,
    events: &mut Vec<Event>,
) -> egui::Response {
    let t = theme::current(ui.ctx());
    let in_use = c.is_in_use(o);
    let why = c.misfit(i);
    let note = c.note(i);
    let under = why.or(note).or_else(|| {
        o.clamps_unsized
            .then(|| strings::text(key!("badge-clamps-unsized")).to_owned())
    });
    let line = t.size_row;
    let under = under.map(|text| {
        let room = columns.width - columns.x[1] - t.space_2;
        ui.painter()
            .layout(text, theme::font(&t.type_small), t.text_secondary.color32(), room)
    });
    // The height of one of its lines; each past the first makes the row that much higher.
    let step = under
        .as_ref()
        .map_or(0.0, |g| g.size().y / g.rows.len().max(1) as f32);
    let tall = line
        + under
            .as_ref()
            .map_or(0.0, |g| t.size_row * 0.7 + g.size().y - step);
    let top = ui.cursor().min;
    let star_rect = egui::Rect::from_min_size(top, vec2(columns.x[0], line));
    let star = ui.put(
        star_rect,
        egui::Button::new(if o.favourite { "\u{2605}" } else { "\u{2606}" }).frame(false),
    );
    star.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            strings::text(key!("part-choose-favourite")),
        )
    });
    if star.clicked() {
        events.push(Event::Action("part.favourite", json!({ "index": i + 1 })));
    }
    let rect = egui::Rect::from_min_size(
        top + vec2(columns.x[0], 0.0),
        vec2(columns.width - columns.x[0], tall),
    );
    let row = ui.interact(rect, ui.scope_id().with(("part-offer", i)), Sense::click());
    ui.advance_cursor_after_rect(egui::Rect::from_min_size(top, vec2(columns.width, tall)));
    let fill = if selected {
        Some(t.accent_subtle.color32())
    } else if row.hovered() {
        Some(ui.visuals().widgets.hovered.weak_bg_fill)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, t.radius_sm, fill);
    }
    // The part in use is greyed only where choosing it again changes nothing.
    let grey = c.already_has(i).is_some() || c.misfits.get(i).is_some_and(Option::is_some);
    let (primary, secondary) = if grey {
        (t.text_tertiary, t.text_tertiary)
    } else {
        (t.text_primary, t.text_secondary)
    };
    let lives = if in_use {
        strings::text(key!("part-choose-in-use")).to_owned()
    } else {
        PartChooser::source(o)
    };
    let dash = "\u{2014}".to_owned();
    let cells: [(String, &egui::FontId, egui::Color32); 6] = [
        (
            o.part_number.clone(),
            &theme::font(&t.type_body_strong),
            primary.color32(),
        ),
        (
            o.manufacturer.clone(),
            &theme::font(&t.type_body),
            secondary.color32(),
        ),
        (
            o.description.clone(),
            &theme::font(&t.type_body),
            secondary.color32(),
        ),
        (
            if o.data.is_empty() {
                dash.clone()
            } else {
                o.data.clone()
            },
            &theme::font(&t.type_body),
            primary.color32(),
        ),
        (
            if o.width.is_empty() { dash } else { o.width.clone() },
            &theme::font(&t.type_body),
            secondary.color32(),
        ),
        (lives, &theme::font(&t.type_small), t.text_tertiary.color32()),
    ];
    let left = rect.left() - columns.x[0];
    let y = rect.top() + line / 2.0;
    let mut cut = false;
    for (k, (text, font, colour)) in cells.iter().enumerate() {
        let (start, right) = match k {
            3 => (columns.x[3], columns.width_left - t.space_2),
            4 => (columns.width_left, columns.x[4]),
            5 => (columns.x[5], columns.width - t.space_2),
            _ => (columns.x[k], columns.x[k + 1] - t.space_2),
        };
        let measure = |s: &str| {
            ui.painter()
                .layout_no_wrap(s.to_owned(), (*font).clone(), theme::NONE)
                .size()
                .x
        };
        let shown = elide_to(text, (right - start).max(0.0), measure);
        cut |= shown != *text;
        let (x, align) = if k == 4 {
            (left + columns.x[4], egui::Align2::RIGHT_CENTER)
        } else {
            (left + columns.x[k], egui::Align2::LEFT_CENTER)
        };
        ui.painter()
            .text(egui::pos2(x, y), align, shown, (*font).clone(), *colour);
    }
    if let Some(under) = under {
        let first = rect.top() + line + t.size_row * 0.25;
        let at = egui::pos2(left + columns.x[1], first - step / 2.0);
        ui.painter().galley(at, under, t.text_secondary.color32());
    }
    let name = format!("{} ({}) \u{b7} {}", o.part_number, o.manufacturer, o.description);
    let row = if cut {
        let whole = [Some(name.clone()), (!o.data.is_empty()).then(|| o.data.clone())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n");
        row.tip(&whole)
    } else {
        row
    };
    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &name));
    row
}

/// The right side of the dialog (doc 07 §5.11, doc 16a §6.27): for the row under the cursor, what follows before
/// anything is chosen: the values now and then, what moves on the layout or leaves it (with the choice to take the
/// device off its rail instead), the wires whose size or colour follows another value, the parts list's lines, and the
/// devices' added parts with their Take off boxes, under the part's own change. `words` is the shell's plan of the row
/// (`Whole::part_replace_words`), which Apply commits.
fn what_follows(
    ui: &mut Ui,
    (c, words): (
        &PartChooser,
        Option<&ew_viewmodel::shell::parts::part_dialog::ReplaceWords>,
    ),
    documents: Option<&(Uuid, Vec<CardDocument>)>,
    (act, height): (Option<usize>, f32),
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    egui::Frame::NONE
        .fill(t.surface_sunken.color32())
        .inner_margin(egui::Margin::same(t.space_3 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 2.0 * t.space_3);
            let Some(i) = act else {
                ui.add(
                    egui::Label::new(crate::components::small_secondary(
                        &t,
                        strings::text(key!("part-replace-none")),
                    ))
                    .wrap(),
                );
                return;
            };
            let Some(w) = words else {
                return;
            };
            if let Some(o) = c.offers.get(i) {
                ui.label(RichText::new(&o.part_number).font(theme::font(&t.type_body_strong)));
                ui.add(
                    egui::Label::new(crate::components::small_secondary(
                        &t,
                        format!("{} · {}", o.manufacturer, o.description),
                    ))
                    .wrap(),
                );
            }
            // Whether it can stand there, in a sentence with its mark (doc 07 §5.11, part 1).
            ui.add_space(t.space_2);
            ui.horizontal_top(|ui| {
                let (stands, said) = &w.stands;
                if *stands {
                    crate::parts_place::mark(ui, IconId::check, t.success.color32());
                } else {
                    crate::parts_place::mark(ui, IconId::alert_triangle, t.warning.color32());
                }
                ui.add(egui::Label::new(RichText::new(said).font(theme::font(&t.type_small))).wrap());
            });
            // A part of another kind for the device's own part: added to the device instead, one link.
            if let Some(instead) = &w.add_instead {
                ui.add_space(t.space_1);
                let link = egui::Link::new(crate::components::styled(instead, &t.type_small, t.accent));
                if crate::components::link(ui, link).clicked() {
                    events.push(Event::Action("part.pick", json!({ "index": i + 1, "add": true })));
                }
            }
            // The part's documents, read only, over what follows: a datasheet helps to choose, and stays in sight.
            if let Some((part, documents)) = documents
                && !documents.is_empty()
            {
                crate::part_card::documents(ui, &t, (*part, documents), false, events);
                ui.add_space(t.space_2);
            }
            // A choice the command refuses says only why.
            if !w.follows {
                return;
            }
            if !w.values.is_empty() {
                egui::Grid::new("part-replace-values")
                    .num_columns(4)
                    .spacing(vec2(t.space_3, t.space_1))
                    .show(ui, |ui| {
                        ui.label("");
                        ui.label(crate::components::small_tertiary(
                            &t,
                            strings::text(key!("part-replace-now")),
                        ));
                        ui.label("");
                        ui.label(crate::components::small_tertiary(
                            &t,
                            strings::text(key!("part-replace-then")),
                        ));
                        ui.end_row();
                        for (field, now, then) in &w.values {
                            ui.label(crate::components::small_secondary(&t, field));
                            ui.label(RichText::new(now).font(theme::font(&t.type_small)));
                            ui.label(crate::components::small_tertiary(&t, "\u{2192}"));
                            ui.label(RichText::new(then).font(theme::font(&t.type_small)));
                            ui.end_row();
                        }
                    });
            }
            // A new part drawn otherwise: the device drawn anew, or kept with why and the way on; a change to the
            // drawing, marked as a wire that changes is.
            if let Some(d) = &w.drawing {
                ui.add_space(t.space_2);
                follows_line(ui, d, true);
            }
            // The sections the plan gives, none with nothing under it: each its heading, its lines, and what stands under
            // them.
            for s in &w.sections {
                follows_heading(ui, &s.heading);
                if s.under == Under::Added {
                    added_rows(ui, &w.added, events);
                }
                for l in &s.lines {
                    follows_line(ui, &l.text, l.marked);
                }
                if s.under == Under::RailChoice {
                    for (unplace, key) in [
                        (false, key!("part-replace-push")),
                        (true, key!("part-replace-unplace")),
                    ] {
                        if ui.radio(c.unplace == unplace, strings::text(key)).clicked()
                            && c.unplace != unplace
                        {
                            let on_rail = if unplace { "unplace" } else { "push" };
                            events.push(Event::Action("part.search", json!({ "on_rail": on_rail })));
                        }
                    }
                }
            }
        });
}

/// The devices' added parts, each with what Apply does with it and its Take off box; a device that keeps it because a
/// function of it is drawn or wired says why, marked (doc 07 §5.11).
fn added_rows(
    ui: &mut Ui,
    added: &[ew_viewmodel::shell::parts::part_dialog::AddedWords],
    events: &mut Vec<Event>,
) {
    let t = theme::current(ui.ctx());
    for a in added {
        follows_line(ui, &a.line, false);
        let mut off = a.off;
        let label = strings::text(key!("part-replace-take-off"));
        // Greyed where every device keeps it: the reason is what holds it there, as the lines under it say.
        let r = ui
            .add_enabled(a.can, egui::Checkbox::new(&mut off, label))
            .disabled_tip((!a.can).then(|| a.held.join(" ")));
        r.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::CheckBox,
                a.can,
                a.off,
                format!("{label} {}", a.number),
            )
        });
        if r.changed() {
            events.push(Event::Action(
                "part.search",
                json!({ "take_off": a.part, "off": off }),
            ));
        }
        for h in &a.held {
            follows_line(ui, h, true);
        }
        ui.add_space(t.space_1);
    }
}

/// A line of the part dialog's lead (doc 07 §5.11): the warning mark before a marked one (`Some(true)`), a bullet before
/// the others, nothing before the line that counts the folded ones (`None`), which is in the secondary text.
fn lead_line(ui: &mut Ui, text: &str, mark: Option<bool>) {
    let t = theme::current(ui.ctx());
    // The gap after the mark is the one the card's own marked lines have ([`follows_line`]).
    ui.horizontal_top(|ui| {
        if mark == Some(true) {
            crate::parts_place::mark(ui, IconId::alert_triangle, t.warning.color32());
        } else {
            let (rect, _) = ui.allocate_exact_size(vec2(t.icon_sm, t.icon_sm), Sense::hover());
            if mark.is_some() {
                ui.painter()
                    .circle_filled(rect.center(), 2.0, t.text_secondary.color32());
            }
        }
        let colour = if mark.is_some() {
            t.text_primary
        } else {
            t.text_secondary
        };
        ui.add(
            egui::Label::new(
                RichText::new(text)
                    .font(theme::font(&t.type_body))
                    .color(colour.color32()),
            )
            .wrap(),
        );
    });
}

/// A heading of what follows a change (the part dialog's right side, Save's question; doc 07 §5.4, §5.11).
pub(crate) fn follows_heading(ui: &mut Ui, text: &str) {
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_3);
    ui.label(RichText::new(text).font(theme::font(&t.type_label)));
}

/// A line of what follows a change, with the warning mark where it is `marked` (a drawing or a wire that changes, a
/// fault a check then reports).
pub(crate) fn follows_line(ui: &mut Ui, text: &str, marked: bool) {
    let t = theme::current(ui.ctx());
    let words = |ui: &mut Ui| {
        ui.add(egui::Label::new(RichText::new(text).font(theme::font(&t.type_small))).wrap());
    };
    if marked {
        ui.horizontal_top(|ui| {
            crate::parts_place::mark(ui, IconId::alert_triangle, t.warning.color32());
            words(ui);
        });
    } else {
        words(ui);
    }
}

/// What follows a change in its sections, each its heading and its lines ([`follows_heading`], [`follows_line`]):
/// Save's question, as the part dialog draws its own.
pub(crate) fn follows(
    ui: &mut Ui,
    sections: &[(String, Vec<ew_viewmodel::shell::parts::dialogs::FollowLine>)],
) {
    for (heading, lines) in sections {
        follows_heading(ui, heading);
        for l in lines {
            follows_line(ui, &l.text, l.marked);
        }
    }
}

#[cfg(test)]
mod elide_tests {
    use super::elide_to;

    /// One unit per char: a text that fits stays whole; a longer one keeps the longest prefix that fits with "…".
    #[test]
    fn elides_to_the_room() {
        let m = |s: &str| s.chars().count() as f32;
        assert_eq!(elide_to("Contactor", 20.0, m), "Contactor");
        assert_eq!(elide_to("Contactor with coil", 8.0, m), "Contact\u{2026}");
        assert_eq!(elide_to("Contactor", 0.0, m), "\u{2026}");
    }

    #[test]
    fn wide_part_dialog_gives_lives_room_from_description() {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let list_w = 1000.0_f32;
        let lives_need = 165.0_f32;
        let cols_1920 = super::Columns::of(list_w, &t);
        assert_eq!(list_w - cols_1920.x[5], 120.0);
        let cols_wide = super::Columns::fitted(list_w, &t, [150.0, 90.0, 220.0, 80.0, 70.0, lives_need]);
        let lives_w = cols_wide.width - cols_wide.x[5];
        assert!(
            lives_w >= lives_need,
            "expected lives column >= {lives_need}, got {lives_w}"
        );
    }

    #[test]
    fn data_and_width_columns_do_not_overlap() {
        use ew_viewmodel::ew_api::{Fit, OfferView, PartOffer, PartOfferQuery, PartPick, PartTarget};
        use ew_viewmodel::shell::part_chooser::PartChooser;
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let offer = PartOffer {
            pick: PartPick::Held(ew_viewmodel::ew_api::output::Uuid::nil()),
            part_number: "RX-22".to_owned(),
            manufacturer: "Example Relays".to_owned(),
            description: "Relay 24 V DC, 2 NO + 2 NC".to_owned(),
            kind: "device".to_owned(),
            data: "24 V, 1.2 W, 6 A, 24 V".to_owned(),
            width: "22.5 mm".to_owned(),
            fit: Fit::SameFnDef,
            held: true,
            library: None,
            item: None,
            version: "0.1.0".to_owned(),
            status: "released".to_owned(),
            successor: None,
            favourite: false,
            recent: false,
            stands: true,
            misfit: None,
            clamps_unsized: false,
            unsaid: false,
        };
        let chooser = PartChooser {
            target: PartTarget::Devices {
                devices: Vec::new(),
                mode: ew_viewmodel::ew_api::AssignMode::Own,
            },
            target_text: "-101K1".to_owned(),
            tag: Some("-101K1".to_owned()),
            query: PartOfferQuery {
                view: OfferView::All,
                ..PartOfferQuery::default()
            },
            offers: vec![offer],
            misfits: vec![None],
            cursor: None,
            naming: false,
            unplace: false,
            take_off: std::collections::BTreeMap::new(),
            replacing: None,
            another: true,
            standing: 1,
            in_use: None,
            in_use_changes: false,
            in_use_asked: None,
            notes: vec![None],
        };
        // Both narrow fixed columns (Columns::of) and row-fitted columns (Columns::for_rows) keep Data and Width apart.
        for fitted in [false, true] {
            let space_2 = t.space_2;
            let t = t.clone();
            let chooser = chooser.clone();
            let list_w = 820.0_f32;
            let mut ready = false;
            let mut h = egui_kittest::Harness::builder()
                .with_size(egui::vec2(list_w + 40.0, 120.0))
                .build_ui(move |ui| {
                    if !ready {
                        crate::fonts::install(ui.ctx());
                        crate::theme::install(ui.ctx(), &t);
                        ready = true;
                        return;
                    }
                    let cols = if fitted {
                        super::Columns::for_rows(ui, list_w, &t, &chooser, 1)
                    } else {
                        super::Columns::of(list_w, &t)
                    };
                    let mut events = Vec::new();
                    let _ =
                        super::offer_row(ui, (&chooser, 0, &chooser.offers[0]), false, &cols, &mut events);
                });
            h.run();
            let texts: Vec<(String, egui::Rect)> = h
                .output()
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::epaint::Shape::Text(ts) => Some((
                        ts.galley.text().to_owned(),
                        egui::Rect::from_min_size(ts.pos, ts.galley.size()),
                    )),
                    _ => None,
                })
                .collect();
            let (_, data_rect) = texts
                .iter()
                .find(|(s, _)| s.starts_with("24 V"))
                .unwrap_or_else(|| panic!("Data cell painted (fitted={fitted}): {texts:?}"));
            let (_, width_rect) = texts
                .iter()
                .find(|(s, _)| s == "22.5 mm")
                .unwrap_or_else(|| panic!("Width cell painted (fitted={fitted}): {texts:?}"));
            assert!(
                data_rect.right() <= width_rect.left() - space_2 + 0.5,
                "Data ({data_rect:?}) overlaps Width ({width_rect:?}) when fitted={fitted}"
            );
        }
    }
}
