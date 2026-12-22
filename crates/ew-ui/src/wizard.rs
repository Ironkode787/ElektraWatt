// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The template wizard screen (UX/UI doc 16 section 9.2, FR-PRJ-010), in three columns: the steps on the left, each
//! with a check once done; in the middle the step's title and what it is, its fields in one column and under them its
//! Result, the worked example of what the fields make (live while a field is typed in), and whether it can be changed
//! later, above a bar with Back and the step's one Primary button (doc 16a §6.2); the Example in the rest of the
//! window, the cover page or a schematic page rendered by the CPU renderer with the current choices on the canvas's
//! surround.
//!
//! Every control dispatches a `wizard.*` action. A text field commits when it loses the keyboard focus (Enter or a
//! click elsewhere), so the example page, which is rebuilt from its project, follows each committed value; the
//! Result follows each key. A text the field refuses stays in it, with why under it.

use egui::{Align, Layout, Panel, RichText, TextEdit, Ui, Vec2};
use ew_viewmodel::key;
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::strings;
use ew_viewmodel::wizard::{
    CHECK_SCHEME_FIELD, FieldKind, FieldMeta, LOGO_FIELD, NAME_FIELD, Step, USE_FOR_NEW_FIELD, Wizard,
    fields_of, level_sentence, validate_field, xref_example,
};
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::{self, Kind, Tip};
use crate::icons::IconId;
use crate::page_view::PageView;
use crate::theme::shares::{WIZARD_STEP, WIZARD_STEPS};
use crate::theme::{self};

fn set(events: &mut Vec<Event>, field: &str, value: &str) {
    events.push(Event::Action(
        "wizard.set",
        json!({ "field": field, "value": value }),
    ));
}

/// A text field that commits on losing the focus, its label in `type.small` over it; the text being typed is kept in
/// egui's temporary data and returned while the field has the focus. Its placeholder is an example value
/// (`wizard-placeholder-<field>`), when the field has one. The logo's field has Browse… beside it (`wizard.logo`).
fn text_field(ui: &mut Ui, events: &mut Vec<Event>, meta: &FieldMeta, value: &str) -> Option<String> {
    let t = components::tokens(ui);
    let id = ui.make_persistent_id(("wizard-field", meta.key));
    let shown: String = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.to_owned());
    let mut buffer = shown;
    let caption = ui.label(components::small_secondary(&t, strings::text(meta.label_key)));
    let browse = (meta.key == LOGO_FIELD).then(|| strings::text(key!("new-project-browse")));
    let width = browse.map_or(f32::INFINITY, |b| {
        let button =
            components::text_width(ui, b, theme::font(&t.type_body)) + 2.0 * ui.spacing().button_padding.x;
        (ui.available_width() - button - t.space_3).max(0.0)
    });
    let mut edit = if meta.kind == FieldKind::Multiline {
        TextEdit::multiline(&mut buffer)
            .desired_rows(4)
            .desired_width(width)
    } else {
        TextEdit::singleline(&mut buffer)
            .desired_width(width)
            .min_size(Vec2::new(0.0, t.size_control))
    };
    if let Some(example) = strings::lookup(&format!("wizard-placeholder-{}", meta.key)) {
        edit = edit.hint_text(example);
    }
    let response = ui
        .horizontal(|ui| {
            let response = ui.add(edit).labelled_by(caption.id);
            if let Some(b) = browse {
                ui.add_space(t.space_3);
                if components::button(ui, Kind::Secondary, b, None, 0.0).clicked() {
                    events.push(Event::Action("wizard.logo", Value::Null));
                }
            }
            response
        })
        .inner;
    if response.changed()
        && meta.key == "first_revision"
        && buffer != value
        && validate_field(meta.key, &buffer).is_ok()
    {
        ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
        set(events, meta.key, &buffer);
        return Some(buffer);
    }
    if response.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if buffer != value {
            // The logo's file goes as Browse…'s does, by the action whose parameter says that it is a path.
            if meta.key == LOGO_FIELD {
                events.push(Event::left("wizard.logo", json!({ "path": buffer })));
            } else {
                let params = json!({ "field": meta.key, "value": buffer });
                events.push(Event::left("wizard.set", params));
            }
        }
        None
    } else if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
        Some(buffer)
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
        None
    }
}

/// A choice field: a radio group, one choice per line. The check level says what it is for and, under each level, what
/// it stops (the words of Check level…).
fn choice_field(ui: &mut Ui, events: &mut Vec<Event>, meta: &FieldMeta, choices: &[&str], value: &str) {
    let t = components::tokens(ui);
    let level = meta.key == CHECK_SCHEME_FIELD;
    ui.label(strings::text(meta.label_key));
    if level {
        secondary(ui, &t, strings::text(key!("check-level-purpose")));
    }
    for choice in choices {
        let text = strings::text(strings::Key::run_time(&format!("choice-{}-{choice}", meta.key)));
        let radio = ui.radio(*choice == value, text);
        components::focus_ring(ui, &radio, t.radius_sm);
        if radio.clicked() && *choice != value {
            set(events, meta.key, choice);
        }
        if level && let Some(sentence) = level_sentence(choice) {
            under(ui, &t, sentence);
        }
    }
}

/// A line in `type.small`, secondary, under the control above it and indented to its text, with no gap above it.
fn under(ui: &mut Ui, t: &theme::Tokens, text: &str) {
    ui.add_space(-ui.spacing().item_spacing.y);
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.add_space(t.space_6);
            secondary(ui, t, text);
        });
    });
}

/// A line in `type.small`, secondary, wrapped.
fn secondary(ui: &mut Ui, t: &theme::Tokens, text: &str) {
    ui.add(egui::Label::new(crate::components::small_secondary(t, text)).wrap());
}

/// A text field of the review step that commits on losing the focus: the template's Name (`wizard.set {field:
/// "name"}`) or its Folder (`wizard.folder {folder}`), in a form row of `label`.
fn review_field(ui: &mut Ui, label: &str, value: &str, width: f32, commit: impl FnOnce(String)) {
    components::form_row(ui, label, |ui, caption| {
        let id = ui.make_persistent_id(("wizard-review-field", label));
        let mut buffer: String = ui
            .data_mut(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| value.to_owned());
        let t = components::tokens(ui);
        let response = ui
            .add(
                TextEdit::singleline(&mut buffer)
                    .desired_width(width)
                    .min_size(Vec2::new(0.0, t.size_control)),
            )
            .labelled_by(caption);
        if response.changed() && buffer != value {
            ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
            commit(buffer);
        } else if response.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
            if buffer != value {
                commit(buffer);
            }
        } else if response.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, buffer));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
    });
}

/// The review step (doc 16 §9.2): the template's Name and Folder as form rows (Browse… beside the folder, the line
/// under it says where Create makes it), then the choices by step, each step's lines "label: value" with Change,
/// which goes to it; "not in the template" only on a line that is not; then New projects start from this template.
fn review(ui: &mut Ui, shell: &ShellModel, wizard: &Wizard, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let width = ui.available_width();
    let finished = wizard.finished_dir().is_some();
    let field_width = (width - t.size_dialog_label - t.space_3).max(0.0);
    let name = shell.wizard_name().unwrap_or_default();
    // Once the template is made, its name and folder are no longer asked for.
    if !finished {
        review_field(ui, strings::text(key!("form-name")), &name, field_width, |text| {
            set(events, NAME_FIELD, &text);
        });
        if let Some(folder) = shell.wizard_folder() {
            let browse = strings::text(key!("new-project-browse"));
            let button = components::text_width(ui, browse, theme::font(&t.type_body))
                + 2.0 * ui.spacing().button_padding.x;
            let folder = folder.to_string_lossy().into_owned();
            components::form_row(ui, strings::text(key!("new-project-folder")), |ui, caption| {
                let id = ui.make_persistent_id("wizard-review-folder");
                let mut buffer: String = ui
                    .data_mut(|d| d.get_temp::<String>(id))
                    .unwrap_or_else(|| folder.clone());
                let response = ui
                    .add(
                        TextEdit::singleline(&mut buffer)
                            .desired_width((field_width - button - t.space_3).max(0.0))
                            .min_size(Vec2::new(0.0, t.size_control)),
                    )
                    .labelled_by(caption);
                if response.changed() && buffer != folder {
                    ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
                    events.push(Event::Action("wizard.folder", json!({ "folder": buffer })));
                } else if response.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(id));
                    if buffer != folder {
                        events.push(Event::Action("wizard.folder", json!({ "folder": buffer })));
                    }
                } else if response.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, buffer));
                } else {
                    ui.data_mut(|d| d.remove::<String>(id));
                }
                ui.add_space(t.space_3);
                if components::button(ui, Kind::Secondary, browse, None, 0.0).clicked() {
                    events.push(Event::Action("wizard.folder", Value::Null));
                }
            });
        }
    }
    if let (Some(target), false) = (shell.wizard_target(), finished) {
        ui.horizontal(|ui| {
            ui.add_space(t.size_dialog_label + t.space_3);
            secondary(
                ui,
                &t,
                &strings::format(key!("wizard-made-in"), &[&target.to_string_lossy()]),
            );
        });
    }
    if let Some(error) = wizard.error() {
        ui.horizontal(|ui| {
            ui.add_space(t.size_dialog_label + t.space_3);
            ui.add(egui::Label::new(RichText::new(error).color(t.error.color32())).wrap());
        });
    }
    ui.add_space(t.space_5);
    // The window is a person: Create writes the check level too (its command is HumanOnly).
    let lines = wizard.review(true);
    let change = strings::text(key!("wizard-review-change"));
    let change_width = components::text_width(ui, change, theme::font(&t.type_small));
    let number = t.space_6;
    let title = t.size_dialog_label + t.space_3;
    for step in Step::ALL.into_iter().filter(|s| *s != Step::Review) {
        let of_step: Vec<_> = lines.iter().filter(|l| l.step == step).collect();
        if of_step.is_empty() {
            continue;
        }
        let rule = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [rule.left_top(), egui::pos2(rule.left() + width, rule.top())],
            theme::stroke(t.border_width, t.border_subtle),
        );
        ui.add_space(t.space_3);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = t.space_3;
            ui.allocate_ui_with_layout(Vec2::new(number, 0.0), Layout::right_to_left(Align::Min), |ui| {
                ui.label(components::small_tertiary(&t, step.number().to_string()));
            });
            ui.allocate_ui_with_layout(
                Vec2::new(title - number - t.space_3, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(title - number - t.space_3);
                    ui.add(egui::Label::new(strings::text(step.title_key())).wrap());
                },
            );
            let values = (width - title - change_width - 2.0 * t.space_3).max(0.0);
            ui.allocate_ui_with_layout(Vec2::new(values, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(values);
                ui.spacing_mut().item_spacing.y = t.space_1;
                for line in &of_step {
                    let text = if line.written {
                        line.sentence()
                    } else {
                        let why = if line.key == CHECK_SCHEME_FIELD {
                            key!("wizard-kept-script")
                        } else {
                            key!("wizard-kept")
                        };
                        format!("{} ({})", line.sentence(), strings::text(why))
                    };
                    ui.add(egui::Label::new(components::small_secondary(&t, text)).wrap());
                }
            });
            if !finished
                && components::link(
                    ui,
                    egui::Link::new(components::styled(change, &t.type_small, t.accent)),
                )
                .clicked()
            {
                events.push(Event::Action("wizard.goto", json!({ "step": step.index() })));
            }
        });
        ui.add_space(t.space_3);
    }
    // Whether new projects start from the template: a choice of the settings, on at first.
    ui.add_space(t.space_4);
    let mut on = wizard.use_for_new();
    let reason = wizard.use_for_new_reason();
    let mut check = ui.add_enabled(
        reason.is_none(),
        egui::Checkbox::new(&mut on, strings::text(key!("wizard-use-for-new"))),
    );
    if let Some(why) = reason {
        check = check.disabled_tip(strings::text(why));
    }
    if check.changed() {
        set(events, USE_FOR_NEW_FIELD, if on { "true" } else { "false" });
    }
    under(ui, &t, strings::text(key!("wizard-use-for-new-note")));
}

/// The step on show (doc 16 §9.2): its title, what it is, its fields in one column, then over a hairline its Result
/// (what the fields make, live while a field is typed in) and whether and where it can be changed later; the review
/// step lists the choices instead.
fn step_form(ui: &mut Ui, shell: &ShellModel, wizard: &Wizard, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let step = wizard.step();
    ui.label(
        RichText::new(format!("{}. {}", step.number(), strings::text(step.title_key())))
            .font(theme::font(&t.type_display)),
    );
    ui.add_space(t.space_2);
    ui.add(egui::Label::new(components::body_secondary(&t, strings::text(step.hint_key()))).wrap());
    ui.add_space(t.space_5);
    if step == Step::Review {
        review(ui, shell, wizard, events);
        return;
    }
    let mut typed: Option<(&str, String)> = None;
    for meta in fields_of(step) {
        // A refused text stays in its field, with why under it.
        let refused = wizard.refused().filter(|(f, _)| *f == meta.key);
        let value = refused.map_or_else(|| wizard.draft().get(meta.key).to_owned(), |(_, t)| t.to_owned());
        match meta.kind {
            FieldKind::Choice(choices) => choice_field(ui, events, meta, choices, &value),
            FieldKind::Text | FieldKind::Multiline => {
                if let Some(text) = text_field(ui, events, meta, &value) {
                    typed = Some((meta.key, text));
                }
            }
        }
        if meta.key == "colour" && value == "custom" {
            ui.add_space(t.space_3);
            custom_colour_editor(ui, wizard, events);
        }
        if meta.key == "xref" {
            ui.add_space(t.space_3);
            xref_comparison_cards(ui, &value, events);
        }
        if refused.is_some()
            && let Some(error) = wizard.error()
        {
            ui.add_space(t.space_1);
            ui.add(egui::Label::new(RichText::new(error).color(t.error.color32())).wrap());
        }
        ui.add_space(t.space_5);
    }
    if wizard.refused().is_none()
        && let Some(error) = wizard.error()
    {
        ui.colored_label(t.error.color32(), error);
        ui.add_space(t.space_4);
    }
    // The Result under the fields, over a hairline.
    let rule = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [rule.left_top(), rule.right_top()],
        theme::stroke(t.border_width, t.border_subtle),
    );
    ui.add_space(t.space_4);
    ui.label(components::group_label(
        &t,
        strings::text(key!("wizard-example-heading")),
    ));
    ui.add_space(t.space_2);
    for line in wizard.example(typed.as_ref().map(|(f, text)| (*f, text.as_str()))) {
        ui.add(egui::Label::new(line).wrap());
    }
    ui.add_space(t.space_4);
    ui.add(egui::Label::new(components::small_tertiary(&t, strings::text(step.later_key()))).wrap());
    ui.add_space(t.space_4);
}

/// The bar at the foot of the step: Close and Start over as quiet buttons at the left, Back and the step's Primary
/// (Next, or Create on the last step) at the right; once the template is written, Close.
fn footer(ui: &mut Ui, wizard: &Wizard, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    let size = Vec2::new(ui.available_width(), t.size_control);
    // Close with answers in the wizard asks first: they are kept, or dropped, or the person goes back.
    if wizard.closing() {
        // The question on its own (wrapping) line, the three answers in a row under it at the right.
        ui.add(egui::Label::new(strings::text(key!("wizard-closing"))).wrap());
        ui.add_space(t.space_3);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = t.space_3;
            for (kind, label, answer) in [
                (Kind::Primary, key!("wizard-cancel"), "keep"),
                (Kind::Secondary, key!("wizard-closing-stay"), "stay"),
                (Kind::Danger, key!("wizard-closing-discard"), "discard"),
            ] {
                if components::button(ui, kind, strings::text(label), None, 0.0).clicked() {
                    events.push(Event::Action("wizard.cancel", json!({ "answer": answer })));
                }
            }
        });
        return;
    }
    let mut push = |action: &'static str| events.push(Event::Action(action, Value::Null));
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = t.space_3;
        if wizard.finished_dir().is_none() {
            if components::button(ui, Kind::Subtle, strings::text(key!("wizard-cancel")), None, 0.0)
                .tip(strings::text(key!("wizard-cancel-tip")))
                .clicked()
            {
                push("wizard.cancel");
            }
            if components::button(ui, Kind::Subtle, strings::text(key!("wizard-reset")), None, 0.0)
                .tip(strings::text(key!("wizard-reset-tip")))
                .clicked()
            {
                push("wizard.reset");
            }
        }
        // Right to left: the rightmost button first.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if wizard.finished_dir().is_some() {
                if components::button(ui, Kind::Primary, strings::text(key!("wizard-close")), None, 0.0)
                    .clicked()
                {
                    push("wizard.cancel");
                }
                return;
            }
            let (label, action) = if wizard.step() == Step::Review {
                (key!("wizard-create"), "wizard.finish")
            } else {
                (key!("wizard-next"), "wizard.next")
            };
            if components::button(ui, Kind::Primary, strings::text(label), None, 0.0).clicked() {
                push(action);
            }
            if wizard.step() != Step::Company
                && components::button(ui, Kind::Secondary, strings::text(key!("wizard-back")), None, 0.0)
                    .clicked()
            {
                push("wizard.back");
            }
        });
    });
}

/// The step list (doc 16 §9.2): "New template" and under it the name of the template being made, then a row per step,
/// its number, its name and a check once it is passed, the current one in the Selected state across the column.
fn steps(ui: &mut Ui, shell: &ShellModel, wizard: &Wizard, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    ui.add_space(t.space_5);
    ui.horizontal(|ui| {
        ui.add_space(t.space_5);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = t.space_1;
            ui.label(components::title(&t, strings::text(key!("wizard-title"))));
            if let Some(name) = shell.wizard_name() {
                ui.label(components::small_secondary(&t, name));
            }
        });
    });
    ui.add_space(t.space_4);
    ui.spacing_mut().item_spacing.y = 0.0;
    for step in Step::ALL {
        let done = wizard.is_done(step);
        let current = step == wizard.step();
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), t.size_row + t.space_2),
            egui::Sense::hover(),
        );
        let response = ui.interact(
            rect,
            egui::Id::unique(("wizard-step", step.index())),
            egui::Sense::click(),
        );
        let name = format!("{}. {}", step.number(), strings::text(step.title_key()));
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, &name));
        if done {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(strings::text(key!("wizard-step-done")));
            });
        }
        let painter = ui.painter();
        if current {
            painter.rect_filled(rect, theme::SQUARE, t.accent_subtle.color32());
            let bar = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.top() + t.space_2),
                egui::pos2(rect.left() + t.space_1, rect.bottom() - t.space_2),
            );
            painter.rect_filled(bar, theme::radius(t.radius_mark), t.accent.color32());
        }
        crate::command_bar::state_overlay(ui, &t, &response, true, 0.0);
        let small = theme::font(&t.type_small);
        let number = step.number().to_string();
        let number_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left() + t.space_5, rect.top()),
            egui::pos2(rect.left() + t.space_5 + t.space_5, rect.bottom()),
        );
        ui.painter().text(
            egui::pos2(number_rect.right(), number_rect.center().y),
            egui::Align2::RIGHT_CENTER,
            number,
            small,
            t.text_tertiary.color32(),
        );
        let (font, colour) = if current {
            (theme::font(&t.type_body_strong), t.text_primary)
        } else if done {
            (theme::font(&t.type_body), t.text_primary)
        } else {
            (theme::font(&t.type_body), t.text_secondary)
        };
        let check = egui::Rect::from_center_size(
            egui::pos2(rect.right() - t.space_5 - t.icon_sm / 2.0, rect.center().y),
            Vec2::splat(t.icon_sm),
        );
        components::paint_text(
            ui,
            egui::Rect::from_min_max(
                egui::pos2(number_rect.right() + t.space_3, rect.top()),
                egui::pos2(check.left() - t.space_3, rect.bottom()),
            ),
            strings::text(step.title_key()),
            font,
            colour,
        );
        if done {
            crate::icons::paint(
                ui.painter(),
                IconId::check,
                check,
                t.text_secondary.color32(),
                t.icon_stroke,
            );
        }
        if response.clicked() && !current {
            events.push(Event::Action("wizard.goto", json!({ "step": step.index() })));
        }
    }
}

/// The Example (doc 16 §9.2): a head row with the segmented control Cover page and Schematic page, and under it the
/// page on `canvas.surround` with `elevation.1`, fitted to the pane with `space.6` around it.
fn example(
    ui: &mut Ui,
    shell: &ShellModel,
    wizard: &Wizard,
    preview: &mut PageView,
    events: &mut Vec<Event>,
) {
    let t = components::tokens(ui);
    let head = t.size_command_row;
    let full = ui.max_rect();
    let head_rect = egui::Rect::from_min_size(full.min, Vec2::new(full.width(), head));
    ui.painter()
        .rect_filled(head_rect, theme::SQUARE, t.surface_panel.color32());
    ui.painter().line_segment(
        [head_rect.left_bottom(), head_rect.right_bottom()],
        theme::stroke(t.border_width, t.border_default),
    );
    let label = strings::text(key!("wizard-preview-title"));
    let label_galley = ui.painter().layout_no_wrap(
        if t.type_label.upper {
            label.to_uppercase()
        } else {
            label.to_owned()
        },
        theme::font(&t.type_label),
        t.text_secondary.color32(),
    );
    let label_at = egui::pos2(
        head_rect.left() + t.space_6,
        head_rect.center().y - label_galley.size().y / 2.0,
    );
    let label_width = label_galley.size().x;
    ui.painter()
        .galley(label_at, label_galley, t.text_secondary.color32());
    let examples = ew_viewmodel::wizard::ExamplePage::ALL;
    let labels = examples.map(|e| strings::text(e.label_key()));
    let small = theme::font(&t.type_small);
    let each = labels
        .iter()
        .map(|l| components::text_width(ui, l, small.clone()) + 2.0 * t.space_4)
        .fold(0.0_f32, f32::max);
    let track = egui::Rect::from_min_size(
        egui::pos2(
            label_at.x + label_width + t.space_4,
            head_rect.center().y - (t.size_control_inline + 2.0 * t.space_1) / 2.0,
        ),
        Vec2::new(
            labels.len() as f32 * each + 2.0 * t.space_1,
            t.size_control_inline + 2.0 * t.space_1,
        ),
    );
    let chosen = examples
        .iter()
        .position(|e| *e == wizard.example_page())
        .unwrap_or_default();
    if let Some(i) = components::segmented(
        ui,
        track,
        egui::Id::unique("wizard-example"),
        label,
        &labels,
        chosen,
    ) {
        set(events, "preview", examples[i].word());
    }
    let pane = egui::Rect::from_min_max(egui::pos2(full.left(), head_rect.bottom()), full.max);
    ui.painter()
        .rect_filled(pane, theme::SQUARE, t.canvas_surround.color32());
    let sheet = pane.shrink(t.space_6);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(sheet));
    let folio = wizard.preview_folio();
    preview.show_source(&mut child, wizard.preview_rev(), &folio, &|_| {
        shell.wizard_preview_content()
    });
}

/// The editable colour profile table shown when `"custom"` is selected in the Colour step.
fn custom_colour_editor(ui: &mut Ui, wizard: &Wizard, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.y = t.space_2;
        ui.label(components::small_secondary(
            &t,
            strings::text(key!("wizard-colour-copy-from")),
        ));
        for (preset, label_key) in [
            ("sample", key!("choice-colour-sample")),
            ("en60204-machine", key!("choice-colour-en60204-machine")),
            (
                "iec60445-installation",
                key!("choice-colour-iec60445-installation"),
            ),
        ] {
            if components::button(ui, Kind::Secondary, strings::text(label_key), None, 0.0).clicked() {
                events.push(Event::Action("wizard.reset_colours", json!({ "preset": preset })));
            }
        }
    });
    ui.add_space(t.space_2);
    let rows = wizard.draft().custom_colour_rows();
    egui::Grid::new("wizard-custom-colour-grid")
        .num_columns(5)
        .spacing([t.space_3, t.space_2])
        .striped(true)
        .show(ui, |ui| {
            ui.label(components::small_secondary(
                &t,
                strings::text(key!("wizard-colour-col-group")),
            ));
            ui.label(components::small_secondary(
                &t,
                strings::text(key!("wizard-colour-col-function")),
            ));
            ui.label(components::small_secondary(
                &t,
                strings::text(key!("wizard-colour-col-potential")),
            ));
            ui.label(String::new());
            ui.label(components::small_secondary(
                &t,
                strings::text(key!("wizard-colour-col-code")),
            ));
            ui.end_row();
            for (idx, row) in rows.iter().enumerate() {
                ui.label(RichText::new(&row.group).font(theme::font(&t.type_small)));
                ui.label(RichText::new(&row.function).font(theme::font(&t.type_small)));
                ui.label(RichText::new(&row.potential_type).font(theme::font(&t.type_small)));
                let (swatch_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                paint_swatch(ui.painter(), swatch_rect, &row.swatches, &t);
                let cell_id = ui.make_persistent_id(("wizard-colour-row", idx));
                let mut buf = ui
                    .data(|d| d.get_temp::<String>(cell_id))
                    .unwrap_or_else(|| row.code.clone());
                let resp = ui.add(
                    TextEdit::singleline(&mut buf)
                        .id(cell_id.with("edit"))
                        .desired_width(68.0)
                        .min_size(Vec2::new(0.0, t.size_control_inline)),
                );
                let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter || resp.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(cell_id));
                    if buf.trim() != row.code {
                        events.push(Event::left(
                            "wizard.set_colour_row",
                            json!({ "row": idx, "colour": buf }),
                        ));
                    }
                } else if resp.has_focus() {
                    ui.data_mut(|d| d.insert_temp(cell_id, buf));
                } else {
                    ui.data_mut(|d| d.remove::<String>(cell_id));
                }
                ui.end_row();
            }
        });
}

/// Paints a 12×12 px colour swatch (solid for 1 code, diagonal/split half-and-half for 2 codes).
fn paint_swatch(painter: &egui::Painter, rect: egui::Rect, swatches: &[(u8, u8, u8)], t: &theme::Tokens) {
    let color = |(r, g, b)| egui::Color32::from_rgb(r, g, b);
    match swatches {
        [one] => {
            painter.rect_filled(rect, theme::SQUARE, color(*one));
        }
        [a, b, ..] => {
            let left = egui::Rect::from_min_max(rect.min, egui::pos2(rect.center().x, rect.max.y));
            let right = egui::Rect::from_min_max(egui::pos2(rect.center().x, rect.min.y), rect.max);
            painter.rect_filled(left, theme::SQUARE, color(*a));
            painter.rect_filled(right, theme::SQUARE, color(*b));
        }
        [] => {
            painter.rect_filled(rect, theme::SQUARE, t.canvas_sheet.color32());
        }
    }
    painter.rect_stroke(
        rect,
        theme::SQUARE,
        theme::stroke(t.border_width, t.border_default),
        egui::StrokeKind::Inside,
    );
}

/// Side-by-side clickable vector cards comparing QET vs EPLAN cross-reference formatting.
fn xref_comparison_cards(ui: &mut Ui, selected: &str, events: &mut Vec<Event>) {
    let t = components::tokens(ui);
    secondary(ui, &t, strings::text(key!("wizard-xref-cards-hint")));
    ui.add_space(t.space_2);
    let qet_target = xref_example("qet");
    let eplan_target = xref_example("eplan");
    ui.columns(2, |cols| {
        let specs = [
            (
                "qet",
                qet_target.as_str(),
                strings::text(key!("wizard-xref-qet-note")),
            ),
            (
                "eplan",
                eplan_target.as_str(),
                strings::text(key!("wizard-xref-eplan-note")),
            ),
        ];
        for (col, (choice, target, note)) in cols.iter_mut().zip(specs) {
            let is_selected = selected == choice;
            let border = if is_selected {
                theme::stroke(2.0 * t.border_width, t.accent)
            } else {
                theme::stroke(t.border_width, t.border_default)
            };
            let card_bg = if is_selected {
                t.surface_raised.color32()
            } else {
                t.surface_panel.color32()
            };
            let resp = egui::Frame::new()
                .fill(card_bg)
                .stroke(border)
                .corner_radius(theme::radius(t.radius_md))
                .inner_margin(t.space_3)
                .show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(target)
                            .font(theme::font(&t.type_body))
                            .strong()
                            .color(if is_selected {
                                t.accent.color32()
                            } else {
                                t.text_primary.color32()
                            }),
                    );
                    ui.add_space(t.space_2);
                    let (diagram, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), egui::Sense::hover());
                    paint_xref_diagram(ui.painter(), diagram, target, &t);
                    ui.add_space(t.space_1);
                    secondary(ui, &t, note);
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, note));
            components::focus_ring(col, &resp, t.radius_md);
            if resp.clicked() && !is_selected {
                set(events, "xref", choice);
            }
        }
    });
}

fn paint_xref_diagram(painter: &egui::Painter, rect: egui::Rect, xref_text: &str, t: &theme::Tokens) {
    painter.rect_filled(rect, theme::radius(t.radius_sm), t.canvas_sheet.color32());
    painter.rect_stroke(
        rect,
        theme::radius(t.radius_sm),
        theme::stroke(t.border_width, t.border_subtle),
        egui::StrokeKind::Inside,
    );
    let sym = theme::stroke(1.5 * t.border_width, t.text_primary);
    let wire = theme::stroke(t.border_width, t.text_secondary);
    let cy = rect.center().y - 6.0;
    let left_x = rect.left() + 26.0;
    // Coil box + vertical leads on the left.
    let coil = egui::Rect::from_center_size(egui::pos2(left_x, cy), Vec2::new(16.0, 12.0));
    painter.line_segment([egui::pos2(left_x, rect.top() + 6.0), coil.center_top()], wire);
    painter.line_segment([coil.center_bottom(), egui::pos2(left_x, cy + 16.0)], wire);
    painter.rect_stroke(coil, theme::SQUARE, sym, egui::StrokeKind::Middle);
    painter.text(
        egui::pos2(coil.right() + 6.0, cy),
        egui::Align2::LEFT_CENTER,
        strings::text(key!("wizard-xref-coil")),
        theme::font(&t.type_small),
        t.text_secondary.color32(),
    );
    // Dashed cross-reference arrow from coil area to contact on the right.
    let contact_x = rect.right() - 48.0;
    painter.line_segment(
        [egui::pos2(contact_x - 20.0, cy), egui::pos2(contact_x - 6.0, cy)],
        wire,
    );
    painter.line_segment(
        [
            egui::pos2(contact_x - 6.0, cy - 6.0),
            egui::pos2(contact_x - 6.0, cy + 6.0),
        ],
        sym,
    );
    painter.line_segment(
        [
            egui::pos2(contact_x + 4.0, cy - 6.0),
            egui::pos2(contact_x + 4.0, cy + 6.0),
        ],
        sym,
    );
    painter.line_segment(
        [egui::pos2(contact_x + 4.0, cy), egui::pos2(contact_x + 18.0, cy)],
        wire,
    );
    painter.text(
        egui::pos2(contact_x, cy + 12.0),
        egui::Align2::CENTER_TOP,
        xref_text,
        theme::font(&t.type_body),
        t.accent.color32(),
    );
}

/// Paints the wizard into `ui` in three columns (doc 16 §9.2): the step list, the step with its bar at its foot, and
/// the Example in the rest of the window; `preview` is the page view that draws the example page. An installation
/// without the sample project has no example pages: no Example column, rather than a column that only says so (the
/// Result under each step still shows what the choices make).
pub fn show(ui: &mut Ui, shell: &ShellModel, preview: &mut PageView, events: &mut Vec<Event>) {
    let Some(wizard) = shell.wizard() else { return };
    // The wizard is one stop of F6: its node, then its columns' controls.
    crate::focus::node(
        ui,
        shell,
        ew_viewmodel::shell::Focus::Stop(ew_viewmodel::shell::Stop::Flow),
        strings::text(key!("pane-flow")),
    );
    let t = components::tokens(ui);
    let chrome = egui::Frame::new()
        .fill(t.surface_chrome.color32())
        .stroke(theme::stroke(t.border_width, t.border_default));
    let mut nav_events = Vec::new();
    Panel::left("wizard-steps")
        .resizable(false)
        .exact_size(WIZARD_STEPS)
        .frame(chrome)
        .show(ui, |ui| steps(ui, shell, wizard, &mut nav_events));
    let step = |ui: &mut Ui, events: &mut Vec<Event>, nav_events: &mut Vec<Event>| {
        let panel = egui::Frame::new().fill(t.surface_panel.color32());
        Panel::bottom("wizard-bar")
            .frame(
                panel
                    .stroke(theme::stroke(t.border_width, t.border_default))
                    .inner_margin(egui::Margin::symmetric(
                        theme::margin_px(t.space_7),
                        theme::margin_px(t.space_4),
                    )),
            )
            .show(ui, |ui| footer(ui, wizard, nav_events));
        egui::CentralPanel::default().frame(panel).show(ui, |ui| {
            // The scroll area takes the panel's width, so its bar sits at the panel's edge and not on the fields.
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(
                            theme::margin_px(t.space_7),
                            theme::margin_px(t.space_6),
                        ))
                        .show(ui, |ui| step_form(ui, shell, wizard, events));
                });
        });
    };
    // The Example takes what the step leaves; drawn before the step, so the step's fields end the keyboard's order.
    if shell.has_sample() {
        Panel::right("wizard-preview")
            .resizable(false)
            .exact_size((ui.available_width() - WIZARD_STEP).max(0.0))
            .frame(egui::Frame::new().stroke(theme::stroke(t.border_width, t.border_default)))
            .show(ui, |ui| example(ui, shell, wizard, preview, events));
    }
    step(ui, events, &mut nav_events);
    // Flush field commits from `step_form` (lost_focus) before step navigation (`wizard.next`/`goto`/`finish`).
    events.extend(nav_events);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    #[test]
    fn xref_comparison_cards_render_and_switch_selection_on_click() {
        let qet_note = strings::text(key!("wizard-xref-qet-note"));
        let eplan_note = strings::text(key!("wizard-xref-eplan-note"));
        let captured: std::rc::Rc<std::cell::RefCell<Vec<Event>>> =
            std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let events_ref = std::rc::Rc::clone(&captured);
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        let mut ready = false;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(620.0, 260.0))
            .build_ui(move |ui| {
                if !ready {
                    crate::fonts::install(ui.ctx());
                    crate::theme::install(ui.ctx(), &t);
                    ready = true;
                    return;
                }
                let mut events = Vec::new();
                xref_comparison_cards(ui, "qet", &mut events);
                events_ref.borrow_mut().extend(events);
            });
        h.run();
        let _ = h.get_by_label_contains(&xref_example("qet"));
        let _ = h.get_by_label_contains(&xref_example("eplan"));
        let qet_btn = h.get_by_role_and_label(egui::Role::Button, qet_note);
        assert_eq!(
            qet_btn.accesskit_node().toggled(),
            Some(egui::accesskit::Toggled::True)
        );
        let eplan_btn = h.get_by_role_and_label(egui::Role::Button, eplan_note);
        assert_eq!(
            eplan_btn.accesskit_node().toggled(),
            Some(egui::accesskit::Toggled::False)
        );
        eplan_btn.click();
        h.run();
        let emitted = captured.borrow();
        assert!(
            emitted.iter().any(|e| matches!(
                e,
                Event::Action("wizard.set", v) if v["field"] == "xref" && v["value"] == "eplan"
            )),
            "clicking EPLAN card should emit wizard.set xref=eplan: {emitted:?}"
        );
    }
}
