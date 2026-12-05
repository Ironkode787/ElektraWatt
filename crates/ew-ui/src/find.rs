// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The find pane: the search text, the replacement (find and replace), the
//! toggles, the field checkboxes, the folio filter, the results with their matches marked, and the replace card.
//!
//! **Input.** Every gesture is a registry action (`find.*`, `preview.*`); the pane builds no command. In the text,
//! the replacement and the folio fields Enter runs the search (`find.run`; typing alone does not search) and
//! Ctrl+Enter replaces (`find.replace_all` builds the card, the next one applies it as `preview.apply`).
//! While the pane has the shell's focus and no field is edited: Up, Down, Home and End move the result cursor, Enter shows the result (`find.jump`),
//! Ctrl+Enter replaces or applies, Escape goes back to the canvas (closing the card first).
//!
//! **Accessibility.** The pane is a `Group` named "Find and replace"; the fields are text inputs and the toggles check
//! boxes labelled by their names; the results are a list box whose options are named by the result's line in plain
//! text, so that a screen reader reads it plainly, and described by the same line with the matches in `[[…]]` (never
//! colour alone: the window also draws them bold and underlined); only the rows on show are built. The card and
//! the pane's note are polite live regions.

use egui::text::{LayoutJob, TextFormat};
use egui::{Key, Modifiers, Sense, TextEdit, Ui};
use ew_viewmodel::find::{FIELDS, FindHit, field_label_key, field_word, hit_label, marked};
use ew_viewmodel::key;
use ew_viewmodel::properties::CardOrigin;
use ew_viewmodel::shell::{Focus, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::components::Tip as _;

/// The find pane's state between frames.
#[derive(Default)]
pub struct FindPane {
    text: String,
    replacement: String,
    folios: String,
    /// Whether the pane had the shell's focus in the last frame (the text field takes the focus when it gets it).
    was_ours: bool,
    /// The width the first row's buttons took in the last frame, their gaps included: the fields share the rest.
    buttons: f32,
}

/// The text of a result line: folio and cell, subject, field, the string (with its matches marked as `[[…]]` when
/// `marks`), the replacement or why it is not replaced.
pub fn result_line(hit: &FindHit, marks: bool) -> String {
    let text = if marks { marked(hit) } else { hit.before.clone() };
    hit_line(hit, &text)
}

/// A result line around the string `text` ([`result_line`]).
fn hit_line(hit: &FindHit, text: &str) -> String {
    let mut line = strings::format(key!("find-hit"), &[&hit.subject, &hit_label(hit), text]);
    if let Some(cell) = hit.cell.as_deref().or(hit.folio.as_deref()) {
        line = strings::format(key!("find-hit-at"), &[cell, &line]);
    }
    match (&hit.after, &hit.replaceable) {
        (Some(after), _) => strings::format(key!("find-hit-replaced"), &[&line, after]),
        (None, Err(why)) => strings::format(
            key!("find-hit-not-replaced"),
            &[&line, &strings::format(key!("find-not-replaced"), &[why])],
        ),
        (None, Ok(())) => line,
    }
}

impl FindPane {
    /// A pane with empty fields.
    pub fn new() -> FindPane {
        FindPane::default()
    }

    /// Paints the find pane of `shell` into `ui`.
    pub(crate) fn show(&mut self, ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let f = shell.find_state();
        let rect = ui.available_rect_before_wrap();
        let pane_id = ui.scope_id().with("find-pane");
        let pane = ui.interact(rect, pane_id, Sense::focusable_noninteractive());
        let pane_name = strings::text(key!("pane-find")).to_owned();
        pane.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, &pane_name));
        let ours = shell.focus() == Some(Focus::Find);
        let arrived = ours && !self.was_ours;
        self.was_ours = ours;
        if ours && !arrived && !pane.has_focus() && !ui.ctx().text_edit_focused() && shell.dialog().is_none()
        {
            pane.request_focus();
        }
        if pane.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    pane_id,
                    egui::EventFilter {
                        horizontal_arrows: false,
                        vertical_arrows: true,
                        tab: false,
                        escape: false,
                    },
                );
            });
            Self::keys(ui, shell, events);
        }
        if pane.gained_focus() && !ours {
            events.push(Event::Action("ui.focus", json!({"area": "find"})));
        }
        // The fields follow the shell when they are not being typed into (a script or another window changed them).
        if !ui.ctx().text_edit_focused() {
            self.text = f.text().to_owned();
            self.replacement = f.replacement().to_owned();
            self.folios = f.folios().join(", ");
        }
        // Doc 16a §4.9: the field rows and the status line at the header's inset, `space.4` each side.
        let inset = crate::theme::margin_px(crate::theme::current(ui.ctx()).space_4);
        let rows = egui::Frame::new().inner_margin(egui::Margin {
            left: inset,
            right: inset,
            top: 0,
            bottom: 0,
        });
        ui.scope_builder(egui::UiBuilder::new().accessibility_parent(pane_id), |ui| {
            Self::card(ui, shell, events);
            rows.show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let gap = ui.spacing().item_spacing.x;
                    let fields = if f.replace_mode() { 2.0 } else { 1.0 };
                    // Doc 16a §2, as for the folio field: the fields share what the row has
                    // beside the buttons, so they grow with the pane; where that cannot show a field's placeholder (with
                    // a button's padding each side), each field takes a row of its own.
                    let row = ui.max_rect().width();
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let least = [key!("find-text"), key!("find-replacement")]
                        .into_iter()
                        .map(|k| {
                            ui.fonts_mut(|fonts| {
                                fonts
                                    .layout_no_wrap(
                                        strings::text(k).to_owned(),
                                        font.clone(),
                                        crate::theme::NONE,
                                    )
                                    .size()
                                    .x
                            })
                        })
                        .fold(0.0_f32, f32::max)
                        .ceil()
                        + 2.0 * ui.spacing().button_padding.x;
                    let each = ((row - self.buttons - gap * fields) / fields).floor();
                    let width = if each >= least { each } else { row };
                    let name = strings::text(key!("find-text")).to_owned();
                    let response = Self::field(
                        ui,
                        &mut self.text,
                        &name,
                        width,
                        events,
                        "find.text",
                        (shell, ours),
                    );
                    if arrived {
                        response.request_focus();
                    }
                    if f.replace_mode() {
                        let name = strings::text(key!("find-replacement")).to_owned();
                        Self::field(
                            ui,
                            &mut self.replacement,
                            &name,
                            width,
                            events,
                            "find.replacement",
                            (shell, ours),
                        );
                    }
                    let mut buttons = 0.0;
                    let run = crate::components::button(
                        ui,
                        crate::components::Kind::Primary,
                        strings::text(key!("find-run")),
                        None,
                        0.0,
                    );
                    buttons += run.rect.width() + gap;
                    if run.clicked() {
                        events.push(Event::Action("find.run", json!({})));
                    }
                    if f.replace_mode() {
                        let all = crate::components::button(
                            ui,
                            crate::components::Kind::Secondary,
                            strings::text(key!("find-replace-all")),
                            None,
                            0.0,
                        );
                        buttons += all.rect.width() + gap;
                        if all.clicked() {
                            events.push(Event::Action("find.replace_all", json!({})));
                        }
                    }
                    let close = crate::components::button(
                        ui,
                        crate::components::Kind::Secondary,
                        strings::text(key!("find-close")),
                        None,
                        0.0,
                    );
                    buttons += close.rect.width();
                    if close.clicked() {
                        events.push(Event::Action("find.close", json!({})));
                    }
                    // The buttons' width is known once they are laid out: a change lays the row out again.
                    if (buttons - self.buttons).abs() > 0.5 {
                        self.buttons = buttons;
                        ui.ctx().request_repaint();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let (regex, case, word, selection) = f.options();
                    for (option, on, key) in [
                        ("regex", regex, key!("find-regex")),
                        ("match_case", case, key!("find-match-case")),
                        ("whole_word", word, key!("find-whole-word")),
                        ("in_selection", selection, key!("find-in-selection")),
                    ] {
                        let mut now = on;
                        let name = strings::text(key).to_owned();
                        let response = ui.checkbox(&mut now, &name);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &name)
                        });
                        if now != on {
                            events.push(Event::Action("find.option", json!({"option": option, "on": now})));
                        }
                    }
                    ui.separator();
                    for field in FIELDS {
                        let on = f.fields().contains(&field);
                        let mut now = on;
                        let name = strings::text(field_label_key(field)).to_owned();
                        let response = ui.checkbox(&mut now, &name);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &name)
                        });
                        if now != on {
                            let fields: Vec<&str> = FIELDS
                                .into_iter()
                                .filter(|x| if *x == field { now } else { f.fields().contains(x) })
                                .map(field_word)
                                .collect();
                            events.push(Event::Action("find.fields", json!({ "fields": fields })));
                        }
                    }
                    ui.separator();
                    let name = strings::text(key!("find-folios")).to_owned();
                    // The field takes the rest of its row; where the rest cannot show the whole placeholder
                    // (with a button's padding each side), it wraps to a row of its own and takes all of that.
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let hint = ui.fonts_mut(|fonts| {
                        fonts
                            .layout_no_wrap(name.clone(), font, crate::theme::NONE)
                            .size()
                            .x
                    });
                    let least = hint.ceil() + 2.0 * ui.spacing().button_padding.x;
                    // What is left of the current row (`available_width` is a whole row's in a wrapping layout).
                    let rest = (ui.max_rect().right() - ui.cursor().min.x).floor();
                    let width = if rest >= least {
                        rest
                    } else {
                        ui.max_rect().width()
                    };
                    let response = ui.add(
                        TextEdit::singleline(&mut self.folios)
                            .desired_width(width)
                            .hint_text(&name),
                    );
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name));
                    Self::report_focus(&response, ours, events);
                    if response.changed() {
                        let folios: Vec<&str> = self
                            .folios
                            .split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect();
                        events.push(Event::Action("find.folios", json!({ "folios": folios })));
                    }
                    Self::enter_keys(ui, shell, &response, events);
                });
                Self::status(ui, shell);
            });
            Self::results(ui, shell, events);
        });
    }

    /// A field that gains the focus (a click, Tab) makes the pane the shell's focus (see `focus.rs`).
    fn report_focus(response: &egui::Response, ours: bool, events: &mut Vec<Event>) {
        crate::focus::report_focus(response, ours, "find", events);
    }

    /// A text field labelled `name`, `width` wide, whose changes go to `action`; Enter runs the search, Ctrl+Enter
    /// replaces.
    fn field(
        ui: &mut Ui,
        text: &mut String,
        name: &str,
        width: f32,
        events: &mut Vec<Event>,
        action: &'static str,
        (shell, ours): (&ShellModel, bool),
    ) -> egui::Response {
        let response = ui.add(TextEdit::singleline(text).desired_width(width).hint_text(name));
        Self::report_focus(&response, ours, events);
        let label = name.to_owned();
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &label));
        if response.changed() {
            events.push(Event::Action(action, json!({ "text": text.as_str() })));
        }
        Self::enter_keys(ui, shell, &response, events);
        response
    }

    /// Enter in a field runs the search; Ctrl+Enter replaces: the first builds the card (`find.replace_all`), the
    /// next applies it (the shell's [`ShellModel::shortcut_action`]), as with no field focused and in `app.rs`.
    fn enter_keys(ui: &Ui, shell: &ShellModel, response: &egui::Response, events: &mut Vec<Event>) {
        if response.has_focus()
            && ui
                .ctx()
                .input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter))
        {
            let (action, params) = shell.shortcut_action("find.replace_all");
            events.push(Event::Action(action, params));
        } else if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            events.push(Event::Action("find.run", json!({})));
        }
    }

    /// The pane's keys while it has the focus and no field is edited.
    fn keys(ui: &Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let pressed = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        if pressed(Modifiers::COMMAND, Key::Enter) {
            let (action, params) = shell.shortcut_action("find.replace_all");
            events.push(Event::Action(action, params));
        } else if pressed(Modifiers::NONE, Key::ArrowDown) {
            events.push(Event::Action("find.row", json!({"step": 1})));
        } else if pressed(Modifiers::NONE, Key::ArrowUp) {
            events.push(Event::Action("find.row", json!({"step": -1})));
        } else if pressed(Modifiers::NONE, Key::Home) {
            events.push(Event::Action("find.row", json!({"to": 1})));
        } else if pressed(Modifiers::NONE, Key::End) {
            let n = shell.find_state().results().map_or(0, |r| r.hits.len());
            if n > 0 {
                events.push(Event::Action("find.row", json!({ "to": n })));
            }
        } else if pressed(Modifiers::NONE, Key::Enter) {
            events.push(Event::Action("find.jump", json!({})));
        }
    }

    /// The replace card (doc 16a §6.23): "Replace" with its revision and status badge, the
    /// summary as a polite live region, the first tag changes, Apply and Cancel.
    fn card(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let Some(card) = shell.properties().card() else {
            return;
        };
        if !matches!(card.origin, CardOrigin::Find { .. }) {
            return;
        }
        let summary = strings::format(
            key!("find-card-line"),
            &[
                &card.changes.to_string(),
                &card.targets.to_string(),
                &card.preview.derived.tags.len().to_string(),
                &card.preview.derived.xrefs.len().to_string(),
            ],
        );
        let tags: Vec<String> = card
            .preview
            .derived
            .tags
            .iter()
            .take(20)
            .map(|tag| format!("{} → {}", tag.before, tag.after))
            .collect();
        let inline = crate::components::InlineCard {
            title: strings::text(key!("card-title-find")),
            summary: &summary,
            apply: "preview.apply",
            strip: true,
        };
        crate::components::inline_card(ui, shell, inline, events, |ui, _| {
            for tag in &tags {
                ui.label(tag);
            }
        });
    }

    /// The results' count, the stale badge, the error, the truncation and the note.
    fn status(ui: &mut Ui, shell: &ShellModel) {
        let f = shell.find_state();
        // A search without hits says so once, in the empty state under this line ([`Self::results`]).
        let mut line = match f.results() {
            None => String::new(),
            Some(r) if r.hits.is_empty() && r.error.is_none() => String::new(),
            Some(r) => strings::format_count(ew_viewmodel::count_key!("find-results"), r.hits.len()),
        };
        if f.stale(shell.revision()) {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&format!("[{}]", strings::text(key!("find-stale"))));
        }
        if let Some(r) = f.results() {
            if let Some(e) = &r.error {
                line = ew_viewmodel::find::error_text(e);
            }
            if r.truncated {
                line.push_str(&format!(" · {}", strings::text(key!("find-truncated"))));
            }
        }
        if let Some(note) = f.note() {
            if !line.is_empty() {
                line.push_str(" · ");
            }
            line.push_str(note);
        }
        if line.is_empty() {
            return;
        }
        let response = ui.label(&line);
        ui.ctx().accesskit_node_builder(response.id, |n| {
            n.set_live(egui::accesskit::Live::Polite);
            n.set_value(line);
        });
    }

    /// The results: a list box of one line per hit, the matches bold and underlined, the cursor's line selected.
    fn results(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let f = shell.find_state();
        // Doc 16a §6.17: before a search, and after one without hits, the empty state.
        let Some(r) = f.results() else {
            crate::components::empty_state(
                ui,
                crate::icons::IconId::search,
                strings::text(key!("empty-find-start")),
                strings::text(key!("empty-find-start-text")),
                None,
            );
            return;
        };
        if r.hits.is_empty() && r.error.is_none() {
            let line = match f.last_query().map(|q| q.text.as_str()) {
                Some(text) if !text.is_empty() => strings::format(key!("empty-nav-filter"), &[text]),
                _ => strings::text(key!("find-no-results")).to_owned(),
            };
            // The one line that says so, and the next step; a screen reader hears it as the count before.
            let group = ui.scope_id().with(("empty-state", line.as_str()));
            crate::components::empty_state(
                ui,
                crate::icons::IconId::search,
                &line,
                strings::text(key!("empty-find-text")),
                None,
            );
            ui.ctx().accesskit_node_builder(group, |n| {
                n.set_live(egui::accesskit::Live::Polite);
            });
            return;
        }
        let list_id = ui.scope_id().with("find-results");
        let list_rect = ui.available_rect_before_wrap();
        let list = ui.interact(
            egui::Rect::from_min_size(list_rect.min, egui::Vec2::new(list_rect.width(), 1.0)),
            list_id,
            Sense::hover(),
        );
        let list_name = strings::format_count(ew_viewmodel::count_key!("find-results"), r.hits.len());
        list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBox, true, &list_name));
        let row = f.row();
        // One line of body text in a button's padding per result; only the rows on show are built.
        let height = (ui.text_style_height(&egui::TextStyle::Body) + 2.0 * ui.spacing().button_padding.y)
            .max(ui.spacing().interact_size.y);
        ui.scope_builder(egui::UiBuilder::new().accessibility_parent(list_id), |ui| {
            // Rows edge to edge, each as wide as the list, as the navigators' (doc 16a §6.6): a press between two
            // rows reaches one of them.
            ui.spacing_mut().item_spacing.y = 0.0;
            let pitch = height;
            let shown = egui::ScrollArea::vertical()
                .id_salt("find-results-scroll")
                .auto_shrink([false, false])
                // A target taken by the pitch holds for the offset it was taken at: an animated scroll ran past the
                // cursor's row.
                .animated(false)
                .show_rows(ui, height, r.hits.len(), |ui, range| {
                    // The cursor's row off the built rows: scrolled to by the pitch (the closure starts at row
                    // `range.start`), and the next frame builds it where the scroll has brought it.
                    if let Some(i) = row
                        && !range.contains(&i)
                    {
                        let top = ui.max_rect().top() + (i as f32 - range.start as f32) * pitch;
                        let target = egui::Rect::from_min_size(
                            egui::pos2(ui.max_rect().left(), top),
                            egui::vec2(1.0, height),
                        );
                        ui.scroll_to_rect(target, None);
                        ui.ctx().request_repaint();
                    }
                    for (i, hit) in r.hits.iter().enumerate().take(range.end).skip(range.start) {
                        let selected = row == Some(i);
                        // One line per row, so the rows keep the pitch; the name and the description
                        // carry the whole line.
                        let response = ui.add(
                            egui::Button::selectable(selected, Self::job(ui, hit))
                                .wrap_mode(egui::TextWrapMode::Truncate)
                                .min_size(egui::vec2(ui.available_width(), height)),
                        );
                        if selected {
                            response.scroll_to_me(None);
                        }
                        let name = result_line(hit, false);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &name)
                        });
                        let marked = result_line(hit, true);
                        // egui gives `WidgetInfo::selected` to AccessKit as toggled only: the option says it is
                        // selected itself.
                        ui.ctx().accesskit_node_builder(response.id, |n| {
                            n.set_description(marked);
                            n.set_selected(selected);
                        });
                        // A cut row shows its whole line in its tooltip (doc 16a §6.6).
                        let response = response.tip(name);
                        if response.double_clicked() {
                            events.push(Event::Action("ui.focus", json!({"area": "find"})));
                            events.push(Event::Action("find.row", json!({ "to": i + 1 })));
                            events.push(Event::Action("find.jump", json!({})));
                        } else if response.clicked() {
                            events.push(Event::Action("ui.focus", json!({"area": "find"})));
                            events.push(Event::Action("find.row", json!({ "to": i + 1 })));
                        }
                    }
                });
            // The dock follows the results' height.
            crate::dock::report_content(
                ui,
                ew_viewmodel::layout::PaneKind::Find,
                shown.inner_rect,
                shown.content_size.y,
            );
        });
    }

    /// A result's line as a layout job: the matches bold (strong colour) and underlined, the rest plain.
    fn job(ui: &Ui, hit: &FindHit) -> LayoutJob {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let plain = TextFormat::simple(font.clone(), ui.visuals().text_color());
        let t = crate::theme::current(ui.ctx());
        let strong = TextFormat {
            underline: egui::Stroke::new(t.border_width, ui.visuals().strong_text_color()),
            color: ui.visuals().strong_text_color(),
            ..TextFormat::simple(font, ui.visuals().strong_text_color())
        };
        let mut job = LayoutJob::default();
        // The line around a mark where the string goes, which is painted with its matches between.
        let line = hit_line(hit, "\u{1f}");
        let (head, tail) = line.split_once('\u{1f}').unwrap_or((&line, ""));
        job.append(head, 0.0, plain.clone());
        let mut at = 0;
        for (s, e) in &hit.ranges {
            if *s < at || *e > hit.before.len() {
                continue;
            }
            job.append(&hit.before[at..*s], 0.0, plain.clone());
            job.append(&hit.before[*s..*e], 0.0, strong.clone());
            at = *e;
        }
        job.append(&hit.before[at..], 0.0, plain.clone());
        job.append(tail, 0.0, plain);
        job
    }
}
