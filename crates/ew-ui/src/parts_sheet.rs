// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The components of the sheet of Parts (doc 16a §6.27), each built once: the fields' grid, a sheet field (a value
//! with its unit and the mark of what it says, read as text until it is changed), the message line of a table or a
//! form, a group's heading with its one line. The sheet in
//! [`crate::parts_place`] is made of them.

use egui::{Align, Layout, RichText, Sense, Ui, vec2};
use ew_viewmodel::shell::parts_place_state::{Says, SaysKind, sheet_words};
use serde_json::json;

use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::kept_field;
use crate::theme;

/// The label's width of a sheet field (doc 16a §6.27).
pub(crate) const LABEL: f32 = 150.0;

/// The narrowest a column of the fields' grid gets before the grid takes one column.
const COLUMN_MIN: f32 = 330.0;

/// One cell of the fields' grid: it draws a field and says whether Enter was pressed in it.
pub(crate) type Cell<'a> = Box<dyn FnOnce(&mut Ui, &mut Vec<Event>) -> bool + 'a>;

/// The fields' grid (doc 16a §6.27): the cells two to a line (one where the sheet is too narrow for two), each line as
/// high as its highest cell. `true` when Enter was pressed in a field.
pub(crate) fn grid(ui: &mut Ui, cells: Vec<Cell<'_>>, events: &mut Vec<Event>) -> bool {
    let t = theme::current(ui.ctx());
    let gap = t.space_5;
    let width = ui.available_width();
    let cols = if width >= 2.0 * COLUMN_MIN + gap { 2 } else { 1 };
    let cell_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut enter = false;
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for _ in 0..cols {
                let Some(cell) = cells.next() else {
                    break;
                };
                ui.allocate_ui_with_layout(vec2(cell_w, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(cell_w);
                    enter |= cell(ui, events);
                });
            }
        });
        ui.add_space(t.space_1);
    }
    enter
}

/// A sheet field's text value.
pub(crate) struct Value<'a> {
    /// The field `parts.field` names.
    pub field: &'a str,
    /// Its label.
    pub label: &'a str,
    /// Its text.
    pub text: &'a str,
    /// The unit written after the value (`mm`), not in the label.
    pub unit: Option<&'a str>,
    /// What the datum is for: the field's tooltip.
    pub help: Option<&'a str>,
    /// What it says: its mark in the field, the sentence in a bubble while it has the focus (doc 07 §5.4).
    pub says: Option<Says>,
    /// The greyed placeholder of an empty value (several parts selected: "mixed", which typing replaces).
    pub hint: Option<&'a str>,
    /// Whether the person may change it; else plain text.
    pub editable: bool,
    /// Whether it takes the keyboard focus.
    pub focus: bool,
}

/// The label of a field, `LABEL` wide, its explanation as its tooltip; the rest of the line is the value's.
pub(crate) fn label(ui: &mut Ui, text: &str, help: Option<&str>) -> egui::Response {
    let t = theme::current(ui.ctx());
    let r = ui
        .allocate_ui_with_layout(
            vec2(LABEL, t.size_control),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(vec2(LABEL, t.size_control));
                ui.add(egui::Label::new(RichText::new(text).color(t.text_secondary.color32())).truncate())
            },
        )
        .inner;
    match help {
        Some(h) => r.tip(h),
        None => r,
    }
}

/// A sheet field (doc 16a §6.27): its label, its value in the sheet's field ([`field_edit`]) with its mark, its unit
/// after it. A part that is not the person's own shows plain text. `true` when Enter was pressed in it.
pub(crate) fn text_value(ui: &mut Ui, v: Value<'_>, events: &mut Vec<Event>) -> bool {
    let field = v.field;
    let (changed, enter) = line(
        ui,
        (v.field, v.label),
        (v.text, v.hint),
        v.unit,
        v.help,
        (v.editable, v.focus),
        v.says.as_ref(),
    );
    if let Some(text) = changed {
        events.push(Event::Action(
            "parts.field",
            json!({ "field": field, "value": text }),
        ));
    }
    enter
}

/// The tooltip of the label of `field`: its own (`help`), and below it what data sheets call the field ([`sheet_words`]).
fn label_tip(field: &str, help: Option<&str>) -> Option<String> {
    let lines: Vec<String> = help
        .map(str::to_owned)
        .into_iter()
        .chain(sheet_words(field))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The line of a sheet field `field` labelled `label_text`: the label, the value (the sheet's field, [`field_edit`],
/// with the mark of what it `says`; plain text where `editable` is off, the mark after it) and the unit after it. The
/// text typed, when it changed, and whether Enter was pressed in it.
pub(crate) fn line(
    ui: &mut Ui,
    (field, label_text): (&str, &str),
    (value, hint): (&str, Option<&str>),
    unit: Option<&str>,
    help: Option<&str>,
    (editable, focus): (bool, bool),
    says: Option<&Says>,
) -> (Option<String>, bool) {
    let t = theme::current(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let tip = label_tip(field, help);
        let label = label(ui, label_text, tip.as_deref());
        ui.add_space(t.space_3);
        if !editable {
            let shown = match (value.trim(), unit) {
                ("", _) => hint.unwrap_or("\u{2014}").to_owned(),
                (x, Some(u)) => format!("{x} {u}"),
                (x, None) => x.to_owned(),
            };
            ui.add(egui::Label::new(shown).wrap());
            if let Some(s) = says {
                ui.add_space(t.space_2);
                let (rect, r) = ui.allocate_exact_size(vec2(t.icon_sm, t.icon_sm), Sense::hover());
                paint_mark(ui, rect, s.kind);
                r.tip(&s.whole);
            }
            return (None, false);
        }
        let unit_w = unit.map_or(0.0, |u| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(
                    u.to_owned(),
                    theme::font(&t.type_body),
                    t.text_secondary.color32(),
                )
                .size()
                .x
            }) + t.space_2
        });
        let mut text = value.to_owned();
        let width = (ui.available_width() - unit_w).max(t.size_control);
        let edit =
            field_edit(ui, (field, &mut text), hint.unwrap_or_default(), width, says).labelled_by(label.id);
        edit.widget_info(|| {
            let mut info = egui::WidgetInfo::text_edit(true, value, &text, "");
            info.label = Some(label_text.to_owned());
            info
        });
        if let Some(u) = unit {
            ui.add_space(t.space_2);
            ui.label(RichText::new(u).color(t.text_secondary.color32()));
        }
        if focus {
            edit.request_focus();
        }
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ((text != value).then_some(text), enter)
    })
    .inner
}

/// The sheet's one field (doc 16a §6.27): an edit `width` wide and a control high on the sunken fill, a hairline round
/// it (stronger under the pointer, the error colour round a text that cannot be read) and the focus ring while it is
/// changed; `hint` greyed while it is empty. What it `says` is its mark at its right end, inside it, and while it has
/// the focus the sentence in a bubble over it: nothing is added under it, so nothing on the sheet moves when a
/// warning comes or goes (doc 07 §5.4). `field` names it to Ready for while it has the focus ([`focused_field`]).
pub(crate) fn field_edit(
    ui: &mut Ui,
    (field, text): (&str, &mut String),
    hint: &str,
    width: f32,
    says: Option<&Says>,
) -> egui::Response {
    let t = theme::current(ui.ctx());
    // Room for the mark at the right end, so that a long value never runs under it.
    let right = if says.is_some() {
        (6.0 + t.icon_sm + t.space_1) as i8
    } else {
        6
    };
    let edit = kept_field(ui, text, |ui, e| {
        ui.add(
            e.hint_text(hint)
                .frame(
                    egui::Frame::NONE
                        .fill(t.surface_sunken.color32())
                        .corner_radius(theme::radius(t.radius_sm))
                        .inner_margin(egui::Margin {
                            left: 6,
                            right,
                            top: 3,
                            bottom: 3,
                        }),
                )
                .desired_width(width)
                .min_size(vec2(0.0, t.size_control)),
        )
    });
    let error = says.is_some_and(|s| s.kind == SaysKind::Error);
    let (line, colour) = if edit.has_focus() {
        (t.focus_width, if error { t.error } else { t.focus })
    } else if error {
        (t.border_width, t.error)
    } else if edit.hovered() {
        (t.border_width, t.border_default)
    } else {
        (t.border_width, t.border_subtle)
    };
    ui.painter().rect_stroke(
        edit.rect,
        theme::radius(t.radius_sm),
        theme::stroke(line, colour),
        egui::StrokeKind::Inside,
    );
    note_focus(ui, &edit, field);
    bring_if_asked(ui.ctx(), field, &edit);
    if let Some(s) = says {
        mark_in(ui, &edit, s);
    }
    edit
}

fn cells_key() -> egui::Id {
    egui::Id::unique("parts-sheet-cells")
}

fn bring_key() -> egui::Id {
    egui::Id::unique("parts-sheet-bring")
}

/// A text cell of one of the sheet's tables (a core's colour, a pin, a variant's number, a hole's size) drawn this
/// frame, by the field `parts.field` names: the cell tells the sheet where it stands and nothing else. The sheet's one
/// rule does the rest ([`mark_cells`]): every cell whose text it refuses carries the mark, whatever table it is of.
pub(crate) fn cell(ui: &Ui, field: &str, response: &egui::Response) {
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(String, egui::Rect)>>(cells_key())
            .push((field.to_owned(), response.rect));
    });
    bring_if_asked(ui.ctx(), field, response);
}

/// Asks the field `field` to bring itself into view when it is drawn next: what a failed Save does for the field it
/// names, so that a cell far down a table is not left out of sight.
pub(crate) fn bring(ctx: &egui::Context, field: &str) {
    ctx.data_mut(|d| d.insert_temp(bring_key(), field.to_owned()));
}

/// Scrolls `response`, the field `field`, into view when [`bring`] asked for it (once).
fn bring_if_asked(ctx: &egui::Context, field: &str, response: &egui::Response) {
    let asked = ctx
        .data(|d| d.get_temp::<String>(bring_key()))
        .is_some_and(|f| f == field);
    if asked {
        ctx.data_mut(|d| d.remove_temp::<String>(bring_key()));
        response.scroll_to_me(Some(Align::Center));
    }
}

/// The sheet's cells, once a frame after the sheet is drawn: every cell [`cell`] noted whose text `sheet` refuses carries
/// the error colour round it and the mark at its right end, inside it, and the sentence as the tooltip of the mark's
/// cell, as a field does ([`field_edit`]). `view` is what the scroll area shows: a cell scrolled out of it is not
/// marked. A request to bring a field into view that no cell answered is dropped.
pub(crate) fn mark_cells(ui: &mut Ui, sheet: &ew_viewmodel::ew_api::PartSheet, view: egui::Rect) {
    let cells: Vec<(String, egui::Rect)> = ui
        .ctx()
        .data_mut(|d| d.remove_temp(cells_key()).unwrap_or_default());
    ui.ctx().data_mut(|d| d.remove_temp::<String>(bring_key()));
    let t = theme::current(ui.ctx());
    for (field, rect) in cells {
        let Some(says) = Says::refused(sheet, &field).filter(|s| s.kind == SaysKind::Error) else {
            continue;
        };
        if !view.contains(rect.center()) {
            continue;
        }
        ui.painter().with_clip_rect(view).rect_stroke(
            rect,
            theme::radius(t.radius_sm),
            theme::stroke(t.border_width, t.error),
            egui::StrokeKind::Inside,
        );
        let mark = egui::Rect::from_center_size(
            egui::pos2(rect.right() - t.space_2 - t.icon_sm / 2.0, rect.center().y),
            vec2(t.icon_sm, t.icon_sm),
        );
        paint_mark(ui, mark, says.kind);
        let r = ui.interact(
            rect,
            egui::Id::unique(("parts-cell-mark", &field)),
            Sense::hover(),
        );
        if r.hovered() {
            crate::components::show_tip(ui.ctx(), egui::containers::Tooltip::for_widget(&r), &says.whole);
        }
    }
}

/// The mark of what a field says, at the right end of its rect, inside it; its sentence in a bubble over the field
/// while it has the focus, and as the mark's tooltip under the pointer.
fn mark_in(ui: &Ui, field: &egui::Response, says: &Says) {
    let t = theme::current(ui.ctx());
    let rect = egui::Rect::from_center_size(
        egui::pos2(
            field.rect.right() - t.space_2 - t.icon_sm / 2.0,
            field.rect.center().y,
        ),
        vec2(t.icon_sm, t.icon_sm),
    );
    paint_mark(ui, rect, says.kind);
    tell(ui, field, rect, says);
}

/// The sentence of what a field says: in a bubble over the field while it has the focus (reached by the keyboard as
/// well), else as the tooltip of its mark at `mark` under the pointer.
fn tell(ui: &Ui, field: &egui::Response, mark: egui::Rect, says: &Says) {
    let t = theme::current(ui.ctx());
    if field.has_focus() {
        let mut bubble = egui::containers::Tooltip::for_widget(field);
        bubble.popup = bubble
            .popup
            .align(egui::RectAlign::TOP_START)
            .align_alternatives(&[egui::RectAlign::BOTTOM_START]);
        crate::components::show_tip(ui.ctx(), bubble, &says.whole);
    } else if field
        .hover_pos()
        .is_some_and(|p| mark.expand(t.space_1).contains(p))
    {
        crate::components::show_tip(
            ui.ctx(),
            egui::containers::Tooltip::for_widget(field),
            &says.whole,
        );
    }
}

/// The 16-px icon of what a field says in `rect`: the triangle in the warning colour, the circle in the error colour,
/// the information icon in the tertiary colour for a note (doc 16a §6.5).
pub(crate) fn paint_mark(ui: &Ui, rect: egui::Rect, kind: SaysKind) {
    let t = theme::current(ui.ctx());
    let (icon, colour) = match kind {
        SaysKind::Error => (crate::icons::IconId::alert_circle, t.error),
        SaysKind::Warning => (crate::icons::IconId::alert_triangle, t.warning),
        SaysKind::Note => (crate::icons::IconId::info_circle, t.text_tertiary),
    };
    crate::icons::paint(ui.painter(), icon, rect, colour.color32(), t.icon_stroke);
}

/// The memory key of the field of the sheet that has the focus, by its path ([`focused_field`]).
fn focus_id() -> egui::Id {
    egui::Id::unique("parts-sheet-focused-field")
}

/// The path of the sheet's field that has the focus in this frame (Ready for marks the features that read it); the
/// sheet forgets the last one before it draws its fields ([`forget_focus`]).
pub(crate) fn focused_field(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(focus_id()))
}

/// Names `field` as the sheet's field that has the focus while `edit` has it ([`focused_field`]).
pub(crate) fn note_focus(ui: &Ui, edit: &egui::Response, field: &str) {
    if edit.has_focus() {
        ui.data_mut(|d| d.insert_temp(focus_id(), field.to_owned()));
    }
}

/// Forgets the focused field before the sheet's fields are drawn: the one that has the focus says so again.
pub(crate) fn forget_focus(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<String>(focus_id()));
}

/// A sheet field that is a choice: `v`'s label and a combo box of `choices` by their words, `v.field` its ID; plain
/// words where `v.editable` is off. The value picked, when it changed.
pub(crate) fn choice(
    ui: &mut Ui,
    v: &Value<'_>,
    choices: &[String],
    word: impl Fn(&str) -> String,
) -> Option<String> {
    let t = theme::current(ui.ctx());
    let (id, label_text, value, help, editable) = (v.field, v.label, v.text, v.help, v.editable);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let tip = label_tip(id, help);
        label(ui, label_text, tip.as_deref());
        ui.add_space(t.space_3);
        if !editable {
            ui.add(egui::Label::new(word(value)).wrap());
            return None;
        }
        let mut picked = None;
        // An empty value of several parts that differ reads as its greyed placeholder.
        let shown = match v.hint.filter(|_| value.is_empty()) {
            Some(h) => RichText::new(h).color(t.text_tertiary.color32()),
            None => RichText::new(word(value)),
        };
        let combo = crate::components::choice(
            ui,
            egui::ComboBox::from_id_salt(id)
                .selected_text(shown)
                .width(ui.available_width()),
            |ui| {
                for c in choices {
                    if crate::components::choice_row(ui, c == value, word(c)).clicked() {
                        picked = Some(c.clone());
                    }
                }
            },
        )
        .response;
        combo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, label_text));
        note_focus(ui, &combo, id);
        // The mark stands inside the choice, before its chevron; its sentence as a text field's says it.
        if let Some(s) = &v.says {
            let rect = egui::Rect::from_center_size(
                egui::pos2(
                    combo.rect.right() - 2.0 * t.space_2 - t.space_3 - 1.5 * t.icon_sm,
                    combo.rect.center().y,
                ),
                vec2(t.icon_sm, t.icon_sm),
            );
            paint_mark(ui, rect, s.kind);
            tell(ui, &combo, rect, s);
        }
        picked.filter(|c| c != value)
    })
    .inner
}

/// A field or a table ringed in the warning colour (doc 07 §5.7): the one an outcome's Edit part… opened the sheet at,
/// while the part lacks it; `body` drawn plainly where `on` is off.
pub(crate) fn ringed<R>(ui: &mut Ui, on: bool, body: impl FnOnce(&mut Ui) -> R) -> R {
    if !on {
        return body(ui);
    }
    let t = theme::current(ui.ctx());
    let inner = egui::Frame::NONE
        .inner_margin(egui::Margin::same(t.space_1 as i8))
        .show(ui, body);
    ui.painter().rect_stroke(
        inner.response.rect,
        theme::radius(t.radius_md),
        theme::stroke(t.focus_width, t.warning),
        egui::StrokeKind::Outside,
    );
    inner.inner
}

/// The height of a message line: a line of `type.small`, at least the icon.
pub(crate) fn message_line_height(ui: &Ui) -> f32 {
    let t = theme::current(ui.ctx());
    ui.fonts_mut(|f| f.row_height(&theme::font(&t.type_small)))
        .max(t.icon_sm)
}

/// What a message line says, laid out in `rows` rows at most (the last cut with an ellipsis) in a line `width` wide,
/// beside its icon.
fn message_galley(ui: &Ui, s: &Says, width: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let t = theme::current(ui.ctx());
    let colour = match s.kind {
        SaysKind::Error => t.error,
        SaysKind::Warning => t.warning,
        SaysKind::Note => t.text_tertiary,
    };
    let mut job = egui::text::LayoutJob::simple_singleline(
        s.line.clone(),
        theme::font(&t.type_small),
        colour.color32(),
    );
    job.wrap.max_width = (width - t.icon_sm - t.space_2).max(0.0);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('\u{2026}');
    ui.fonts_mut(|f| f.layout_job(job))
}

/// The one message line at the foot of a table (doc 16a §6.5): as high as a line of `type.small`, there whether or not
/// it speaks, so that nothing under it moves when a message comes or goes; the icon of what it says and its words in
/// the icon's colour, cut with an ellipsis, the whole in its tooltip.
pub(crate) fn message_line(ui: &mut Ui, says: Option<&Says>) {
    message_rows(ui, says, 1);
}

/// The message line at the foot of a form ([`message_line`]'s words, never cut): as many rows as its words need at
/// the form's width, at least the one line, so that a multi-sentence note (pins of one name, a coil moved to its valve)
/// reads whole.
pub(crate) fn form_message_line(ui: &mut Ui, says: Option<&Says>) {
    message_rows(ui, says, usize::MAX);
}

/// The message line that stands under the scrolling sheet ([`message_line`]'s words, never cut): as many rows as its
/// words need at the sheet's width, at least the one line. The sheet leaves it [`pinned_line_height`] and draws it here.
pub(crate) fn pinned_line(ui: &mut Ui, says: Option<&Says>) {
    message_rows(ui, says, usize::MAX);
}

/// The height [`pinned_line`] takes in a room `width` wide.
pub(crate) fn pinned_line_height(ui: &Ui, says: Option<&Says>, width: f32) -> f32 {
    let line = message_line_height(ui);
    says.map_or(line, |s| {
        message_galley(ui, s, width, usize::MAX).size().y.max(line)
    })
}

/// A message line of at most `rows` rows: its rectangle is the line's height, or its rows' where it has more than one.
fn message_rows(ui: &mut Ui, says: Option<&Says>, rows: usize) {
    let t = theme::current(ui.ctx());
    let width = ui.available_width();
    let galley = says.map(|s| (s, message_galley(ui, s, width, rows)));
    let h = galley
        .as_ref()
        .map_or(0.0, |(_, g)| g.size().y)
        .max(message_line_height(ui));
    let (rect, r) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
    let Some((s, galley)) = galley else {
        return;
    };
    let colour = match s.kind {
        SaysKind::Error => t.error,
        SaysKind::Warning => t.warning,
        SaysKind::Note => t.text_tertiary,
    };
    // The icon stands level with the first row.
    let first = message_line_height(ui);
    let row = ui.fonts_mut(|f| f.row_height(&theme::font(&t.type_small)));
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.top() + (first - t.icon_sm) / 2.0),
        vec2(t.icon_sm, t.icon_sm),
    );
    paint_mark(ui, icon, s.kind);
    ui.painter().galley(
        egui::pos2(icon.right() + t.space_2, rect.top() + (first - row) / 2.0),
        galley,
        colour.color32(),
    );
    let whole = format!("{}\n{}", s.line, s.whole);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &s.line));
    r.tip(if s.line == s.whole { s.line.clone() } else { whole });
}

/// A group's heading (doc 16a §6.27): a hairline and `space.4` above it, the group's word in `type.body.strong` with
/// its one line of explanation beside it, the longer explanation `tip` as that line's tooltip.
pub(crate) fn group_heading(ui: &mut Ui, word: &str, line: Option<&str>, tip: Option<&str>) {
    let t = theme::current(ui.ctx());
    ui.add_space(t.space_4);
    let at = ui.available_rect_before_wrap();
    ui.painter().hline(
        at.x_range(),
        at.top(),
        theme::stroke(t.border_width, t.border_subtle),
    );
    ui.add_space(t.space_3);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(word).font(theme::font(&t.type_body_strong)));
        if let Some(line) = line {
            ui.add_space(t.space_3);
            let r = ui.label(
                RichText::new(line)
                    .font(theme::font(&t.type_small))
                    .color(t.text_secondary.color32()),
            );
            if let Some(tip) = tip {
                r.tip(tip);
            }
        }
    });
    ui.add_space(t.space_2);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A choice list reached by the keyboard says what a text field says: Ready for learns which field has the focus,
    /// and the warning's sentence stands in a bubble. It showed only under the pointer, so a person who tabbed through
    /// the sheet never read it.
    #[test]
    fn a_choice_reached_by_tab_names_its_field_and_says_its_warning() {
        let ctx = egui::Context::default();
        let whole = "Without how it mounts, Panel layout cannot place it.";
        let pass = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                forget_focus(ui.ctx());
                let v = Value {
                    field: "mech.mount_kind",
                    label: "Mounts on",
                    text: "",
                    unit: None,
                    help: None,
                    says: Some(Says {
                        kind: SaysKind::Warning,
                        line: whole.to_owned(),
                        whole: whole.to_owned(),
                    }),
                    hint: None,
                    editable: true,
                    focus: false,
                };
                let _ = choice(ui, &v, &[String::new(), "ts35".to_owned()], str::to_owned);
            });
            out.textures_delta.clear();
            let said = out.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) => t.galley.job.text.contains("Panel layout"),
                _ => false,
            });
            (focused_field(&ctx), said)
        };
        assert_eq!(pass(Vec::new()), (None, false));
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = pass(vec![tab]);
        assert_eq!(pass(Vec::new()), (Some("mech.mount_kind".to_owned()), true));
    }
}
