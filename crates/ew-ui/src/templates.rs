// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The New project and Templates dialogs' own content (doc 16 §3.7, doc 16a §6.12), between the dialog frame's body
//! and its footer. New project: the name, the folder with Browse… and where the project is made, the job (its number,
//! drawing number, customer and end user, the two followers in grey while untyped), Start from (one line
//! per start, each with what it brings, the one used for new projects with its badge) and Also copy its pages where
//! the chosen start has pages. Templates: the choice of what new projects start from, as entry rows with their
//! actions, and the line after an action. Every control dispatches the action the shell's dialog names.

use egui::{RichText, TextEdit, Ui};
use ew_viewmodel::dialogs::DialogAnswer;
use ew_viewmodel::key;
use ew_viewmodel::shell::{NewProjectDialog, TemplatesDialog};
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::{self, Kind};
use crate::icons::IconId;
use crate::theme;

/// A line in `type.small`, secondary, wrapped, under the control above it: indented by `indent`, the line's own height
/// and no gap above it, so that it reads as that control's (doc 16a §6.12).
fn under(ui: &mut Ui, t: &theme::Tokens, indent: f32, text: &str) {
    ui.add_space(-ui.spacing().item_spacing.y);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            small(ui, t, text);
        });
    });
}

/// A line in `type.small`, secondary, wrapped.
fn small(ui: &mut Ui, t: &theme::Tokens, text: &str) {
    ui.add(egui::Label::new(crate::components::small_secondary(t, text)).wrap());
}

/// A one-line text field that dispatches `new_project.set {<param>: text}` as it is typed; Enter in it presses
/// Create (`submit`). `focus`: it takes the keyboard focus. `follows`: while nothing is typed, the value it follows in
/// grey and, at its right, whose value that is ("as the job number").
#[allow(clippy::too_many_arguments)]
fn text_field(
    ui: &mut Ui,
    value: &str,
    param: &str,
    width: f32,
    label: egui::Id,
    focus: bool,
    follows: Option<(&str, &str)>,
    events: &mut Vec<Event>,
) -> bool {
    let t = components::tokens(ui);
    let mut text = value.to_owned();
    let mut field = TextEdit::singleline(&mut text)
        .desired_width(width)
        .min_size(egui::vec2(0.0, t.size_control));
    if let Some((followed, _)) = follows {
        field = field.hint_text(components::styled(followed, &t.type_body, t.text_tertiary));
    }
    let edit = ui.add(field).labelled_by(label);
    if let Some((_, whose)) = follows {
        let rect = edit.rect;
        ui.painter().text(
            egui::pos2(rect.right() - t.space_3, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            whose,
            theme::font(&t.type_small),
            t.text_tertiary.color32(),
        );
    }
    if focus {
        edit.request_focus();
    }
    if text != value {
        events.push(Event::Action("new_project.set", json!({ param: text })));
    }
    edit.lost_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
        && crate::dialog::enter_may_submit(ui.ctx())
}

/// The New project dialog's content; `true` when Enter in a field asks for Create.
pub(crate) fn new_project(
    ui: &mut Ui,
    d: &NewProjectDialog,
    just_opened: bool,
    events: &mut Vec<Event>,
) -> bool {
    let t = components::tokens(ui);
    let mut submit = false;
    components::form_row(ui, strings::text(key!("new-project-name")), |ui, label| {
        submit |= text_field(
            ui,
            &d.name,
            "name",
            ui.available_width(),
            label,
            just_opened,
            None,
            events,
        );
    });
    components::form_row(ui, strings::text(key!("new-project-folder")), |ui, label| {
        let browse = strings::text(key!("new-project-browse"));
        let button = ui.fonts_mut(|f| {
            f.layout_no_wrap(browse.to_owned(), theme::font(&t.type_body), theme::NONE)
                .size()
                .x
        }) + 2.0 * ui.spacing().button_padding.x;
        let width = (ui.available_width() - button - t.space_3).max(0.0);
        submit |= text_field(ui, &d.folder, "folder", width, label, false, None, events);
        ui.add_space(t.space_3);
        if components::button(ui, Kind::Secondary, browse, None, 0.0).clicked() {
            events.push(Event::Action("new_project.browse", Value::Null));
        }
    });
    // Where the project is made, once there is a name and a folder; the line keeps its room before, so the rows under
    // it do not move when it appears.
    let made_in = if d.name.trim().is_empty() || d.folder.trim().is_empty() {
        " ".to_owned()
    } else {
        strings::format(key!("new-project-made-in"), &[&d.target().to_string_lossy()])
    };
    under(ui, &t, t.size_dialog_label + t.space_3, &made_in);
    // The job: what the title blocks and the cover print. The drawing number follows the job number and the end user
    // the customer while nothing is typed in them.
    ui.add_space(t.space_2);
    ui.label(crate::components::body_strong(
        &t,
        strings::text(key!("new-project-job")),
    ));
    let problem = d.job_problem();
    let job = [
        (key!("field-word-project-ref"), &d.reference, "reference", None),
        (
            key!("field-word-drawing-id"),
            &d.drawing_id,
            "drawing_id",
            Some((d.reference.as_str(), key!("new-project-as-job-number"))),
        ),
        (key!("choice-customer"), &d.customer, "customer", None),
        (
            key!("choice-end-user"),
            &d.end_user,
            "end_user",
            Some((d.customer.as_str(), key!("new-project-as-customer"))),
        ),
    ];
    for (word, value, param, follows) in job {
        components::form_row(ui, strings::text(word), |ui, label| {
            let follows = follows
                .filter(|_| value.trim().is_empty())
                .map(|(followed, whose)| (followed, strings::text(whose)));
            submit |= text_field(
                ui,
                value,
                param,
                ui.available_width(),
                label,
                false,
                follows,
                events,
            );
        });
        if let Some((_, why)) = problem.as_ref().filter(|(field, _)| *field == param) {
            ui.horizontal(|ui| {
                ui.add_space(t.size_dialog_label + t.space_3);
                ui.add(egui::Label::new(RichText::new(why).color(t.error.color32())).wrap());
            });
        }
    }
    under(
        ui,
        &t,
        t.size_dialog_label + t.space_3,
        strings::text(key!("new-project-job-what")),
    );
    ui.add_space(t.space_2);
    ui.label(crate::components::body_strong(
        &t,
        strings::text(key!("new-project-start-from")),
    ));
    // Every start on show with what it brings; a long list scrolls inside the dialog.
    egui::ScrollArea::vertical()
        .max_height(ui.ctx().content_rect().height() * crate::theme::shares::LIST_HEIGHT_SHARE)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (i, line) in d.starts.iter().enumerate() {
                ui.horizontal(|ui| {
                    let chosen = i == d.chosen;
                    if ui.radio(chosen, line.name.as_str()).clicked() && !chosen {
                        events.push(Event::Action("new_project.set", json!({ "start": i + 1 })));
                    }
                    if line.star {
                        components::caption_chip(ui, strings::text(key!("new-project-for-new")));
                    }
                    // Another project… chosen already: another one can be chosen.
                    if line.other
                        && line.dir.is_some()
                        && components::button(
                            ui,
                            Kind::Subtle,
                            strings::text(key!("new-project-other-change")),
                            None,
                            0.0,
                        )
                        .clicked()
                    {
                        events.push(Event::Action("new_project.other", Value::Null));
                    }
                });
                under(ui, &t, t.space_6, &line.what);
            }
        });
    let pages = d.start().pages;
    if pages > 0 {
        ui.add_space(t.space_2);
        let mut on = d.pages;
        let label = strings::format_count(ew_viewmodel::count_key!("new-project-copy-pages"), pages);
        if ui.checkbox(&mut on, label).changed() {
            events.push(Event::Action("new_project.set", json!({ "pages": on })));
        }
        under(ui, &t, t.space_6, strings::text(key!("new-project-pages-note")));
    }
    // On the pages: Wire numbers, unticked every time (the customer's drawing rules decide, doc 03 §5.1).
    ui.add_space(t.space_2);
    ui.label(crate::components::body_strong(
        &t,
        strings::text(key!("new-project-on-pages")),
    ));
    let mut on = d.wire_numbers();
    if ui
        .checkbox(&mut on, strings::text(key!("new-project-wire-numbers")))
        .changed()
    {
        events.push(Event::Action("new_project.set", json!({ "wire_numbers": on })));
    }
    under(
        ui,
        &t,
        t.space_6,
        strings::text(key!("new-project-wire-numbers-what")),
    );
    // Why Create cannot run, or why the last Create failed, over Create: a disabled button said it only on hover; else
    // what Create makes besides the project (a folder not there yet). The line keeps its room while there is nothing
    // to say, so the dialog does not move when one appears.
    // A field of the job says its own refusal under it.
    let under_field = problem.map(|(_, why)| why);
    let (reason, colour) = match (
        d.error.as_ref().and_then(ew_viewmodel::strings::Kept::words),
        d.problem().filter(|p| Some(p) != under_field.as_ref()),
    ) {
        (Some(error), _) => (error, t.error),
        (None, Some(problem)) => (problem, t.text_secondary),
        (None, None) => (d.note().unwrap_or_else(|| " ".to_owned()), t.text_secondary),
    };
    ui.add_space(t.space_2);
    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
        ui.add(egui::Label::new(RichText::new(reason).color(colour.color32())).wrap());
    });
    submit
}

/// The Templates dialog's content (doc 16 §3.7): under "New projects start from" one card of entry rows that is a
/// radio group, a row per template (its name and what it holds; Edit and a More menu of Rename, Show in folder and
/// Remove from the list) and a last row No template; the line after an action under it. Without a template the empty
/// state. New template…, Add from a folder… and Close are the footer's.
pub(crate) fn templates(ui: &mut Ui, d: &TemplatesDialog, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    if d.rows.is_empty() {
        components::empty_state(
            ui,
            IconId::template,
            strings::text(key!("templates-none")),
            strings::text(key!("templates-text")),
            None,
        );
        return;
    }
    let heading = strings::text(key!("start-starts-from"));
    ui.label(components::group_label(&t, heading));
    let n = d.rows.len() + 1;
    let any = d.rows.iter().any(|r| r.star);
    let more = strings::text(key!("templates-more"));
    let id = egui::Id::unique("templates-list");
    egui::ScrollArea::vertical()
        .max_height(ui.ctx().content_rect().height() * crate::theme::shares::LIST_HEIGHT_SHARE)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            components::entry_list(ui, id, heading, true, false, |ui| {
                for (i, row) in d.rows.iter().enumerate() {
                    let index = i + 1;
                    if d.renaming == Some(i) {
                        ui.horizontal(|ui| {
                            ui.set_min_height(t.size_row_entry);
                            ui.add_space(t.space_5);
                            rename_field(ui, &t, i, &row.name, events);
                        });
                        continue;
                    }
                    let (edit, menu) = ew_viewmodel::dialogs::template_row_actions(index, row);
                    let edit_width = components::text_width(ui, &edit.label, theme::font(&t.type_body))
                        + t.icon_sm
                        + ui.spacing().icon_spacing
                        + 2.0 * ui.spacing().button_padding.x;
                    let entry = components::EntryRow {
                        id: id.with(i),
                        lead: components::EntryLead::Radio(row.star),
                        name: &row.name,
                        line: &row.what,
                        path: false,
                        meta: None,
                        meta_width: 0.0,
                        cursor: false,
                        focus: false,
                        place: (index, n),
                        tip: strings::format(key!("templates-folder"), &[&row.dir]),
                        refusal: None,
                        actions_width: edit_width + t.space_2 + t.size_control_inline,
                        actions_always: true,
                    };
                    let response = components::entry_row(ui, &entry, |ui| {
                        ui.spacing_mut().item_spacing.x = t.space_2;
                        let button = components::icon_button(ui, IconId::dots, more);
                        egui::Popup::menu(&button).show(|ui| {
                            let rows: Vec<(Option<IconId>, &str, Option<&str>)> = (menu.iter())
                                .map(|b| {
                                    let icon = b.icon.and_then(IconId::from_key);
                                    (icon, b.label.as_str(), b.tip.as_deref())
                                })
                                .collect();
                            if let Some(chosen) = crate::menu::row_choices(ui, &rows)
                                && let DialogAnswer::Action(action, params) = &menu[chosen].answer
                            {
                                events.push(Event::Action(action, params.clone()));
                            }
                        });
                        let pressed = components::button_with_icon(
                            ui,
                            Kind::Subtle,
                            Some(IconId::pencil),
                            &edit.label,
                            edit.disabled.as_deref(),
                            0.0,
                        )
                        .clicked();
                        if pressed && let DialogAnswer::Action(action, params) = &edit.answer {
                            events.push(Event::Action(action, params.clone()));
                        }
                    });
                    if response.clicked() && !row.star {
                        events.push(Event::Action("templates.use", json!({ "index": index })));
                    }
                }
                // No template: the chosen row while none is in use.
                let none = components::EntryRow {
                    id: id.with("none"),
                    lead: components::EntryLead::Radio(!any),
                    name: strings::text(key!("templates-none-row")),
                    line: strings::text(key!("templates-none-row-what")),
                    path: false,
                    meta: None,
                    meta_width: 0.0,
                    cursor: false,
                    focus: false,
                    place: (n, n),
                    tip: String::new(),
                    refusal: None,
                    actions_width: 0.0,
                    actions_always: true,
                };
                if components::entry_row(ui, &none, |_| {}).clicked()
                    && let Some(DialogAnswer::Action(action, params)) =
                        ew_viewmodel::dialogs::templates_none_answer(d)
                {
                    events.push(Event::Action(action, params));
                }
            });
        });
    if let Some(note) = d.note.as_ref().and_then(ew_viewmodel::strings::Kept::words) {
        small(ui, &t, &note);
    }
}

/// The selected template's name as a field: Enter, Save name or leaving the field renames it (`templates.rename`),
/// Escape leaves it.
fn rename_field(ui: &mut Ui, t: &theme::Tokens, i: usize, name: &str, events: &mut Vec<Event>) {
    let id = egui::Id::unique(("template-rename", i));
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| name.to_owned());
    let edit = ui.add(
        TextEdit::singleline(&mut text)
            .desired_width(t.size_text_measure.min(ui.available_width() * 0.5))
            .min_size(egui::vec2(0.0, t.size_control)),
    );
    let label = strings::text(key!("form-name"));
    ui.ctx().accesskit_node_builder(edit.id, |n| n.set_label(label));
    if !edit.has_focus() && !edit.lost_focus() && ui.data(|d| d.get_temp::<String>(id)).is_none() {
        edit.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    // Enter, Tab or a click elsewhere: the name typed is kept; Escape leaves it as it was.
    let left = edit.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape));
    let save = components::button(
        ui,
        Kind::Primary,
        strings::text(key!("templates-rename-ok")),
        None,
        0.0,
    )
    .clicked();
    if left || save {
        ui.data_mut(|d| d.remove::<String>(id));
        events.push(Event::Action(
            "templates.rename",
            json!({ "index": i + 1, "name": text }),
        ));
    }
}
