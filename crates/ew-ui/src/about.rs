// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dialogs of the shell: the complete About (FR-UI-038: the version,
//! the page-view renderer, the privacy state, the licence, the repository, the engineering-verification
//! disclaimer and the support status, with buttons for the third-party notices and the documentation), the
//! notices, the keyboard shortcuts, the unsaved-changes question, the question about an earlier session's journal,
//! the recovery dialog, Go to page, Save layout as and the creation dialogs of pages, structure nodes
//! and external references. Each answer is an [`Event`]; Escape closes the dialog through
//! `ui.dismiss`.

use egui::{ScrollArea, Ui};
use ew_viewmodel::dialogs::DialogAnswer;
use ew_viewmodel::key;
use ew_viewmodel::shell::fluid::dialogs::FluidDialog;
use ew_viewmodel::shell::outputs::dialogs::OutputsDialog;
use ew_viewmodel::shell::pages::dialogs::PagesDialog;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::plc::dialogs::PlcDialog;
use ew_viewmodel::shell::schematic::dialogs::SchematicDialog;
use ew_viewmodel::shell::start::dialogs::StartDialog;
use ew_viewmodel::shell::{Dialog, FormDialog, ShellModel};
use ew_viewmodel::strings;
use serde_json::{Value, json};

use crate::app::Event;
use crate::components::Tip as _;
use crate::fields::kept_field;

/// The time of epoch milliseconds `ms` as `2026-10-28 14:03` (UTC, the recovery dialog's hover text: the standard library has no local time zone and the
/// application takes no new dependency for one); `None` for 0 (unknown).
fn utc_text(ms: u64) -> Option<String> {
    if ms == 0 {
        return None;
    }
    let d = ew_viewmodel::ew_api::output::date_from_epoch(i64::try_from(ms / 1000).ok()?)?;
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        d.year, d.month, d.day, d.hour, d.minute
    ))
}

/// Now in epoch milliseconds, from the clock the lock and the journal use (`ew_store::SystemClock`); 0 before 1970.
fn now_ms() -> u64 {
    use ew_viewmodel::ew_api::Clock as _;
    ew_viewmodel::ew_api::SystemClock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The key of the test-only clock of [`set_now_for_tests`].
const NOW_FOR_TESTS: &str = "ew-now-for-tests";

/// Makes the recovery dialog measure its elapsed time against `now_ms` (epoch milliseconds) instead of the system
/// clock, for a stable image in the pixel gate. Tests only: the product never calls it and keeps the store's
/// clock.
#[doc(hidden)]
pub fn set_now_for_tests(ctx: &egui::Context, now_ms: u64) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(NOW_FOR_TESTS), now_ms));
}

/// Now for the recovery dialog: the test clock of [`set_now_for_tests`] when one is set, else [`now_ms`].
fn dialog_now_ms(ctx: &egui::Context) -> u64 {
    ctx.data(|d| d.get_temp::<u64>(egui::Id::unique(NOW_FOR_TESTS)))
        .unwrap_or_else(now_ms)
}

/// Where the frame in which a question gave the keyboard back to the field `field` is kept.
fn given_back(field: egui::Id) -> egui::Id {
    field.with("given-back")
}

/// Gives the keyboard back to `field`, which had it when a question opened: its caret stands where it stood.
pub(crate) fn give_back(ctx: &egui::Context, field: egui::Id) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(given_back(field), frame));
    ctx.memory_mut(|m| m.request_focus(field));
}

/// A pre-filled field selects its whole text when it takes the focus, as the Properties editor does,
/// so that what is typed replaces the proposal instead of being appended to it.
fn select_all_on_focus(ui: &Ui, field: &egui::Response, text: &str) {
    let back = ui.data(|d| d.get_temp::<u64>(given_back(field.id))) == Some(ui.ctx().cumulative_frame_nr());
    if !field.gained_focus() || back || text.is_empty() {
        return;
    }
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), field.id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    state.store(ui.ctx(), field.id);
    ui.ctx().request_repaint();
}

/// A one-line text field that tells the shell what is typed (`on_change`) and says "go" on Enter.
fn name_field(
    ui: &mut Ui,
    hint_key: strings::Key<'_>,
    text: &str,
    just_opened: bool,
) -> (Option<String>, bool) {
    let t = crate::theme::current(ui.ctx());
    let mut field = text.to_owned();
    // A dialog's only field fills the body's width, `size.control` high (doc 16a §6.5).
    let edit = kept_field(ui, &mut field, |ui, e| {
        ui.add(
            e.hint_text(strings::text(hint_key))
                .desired_width(f32::INFINITY)
                .min_size(egui::vec2(0.0, t.size_control)),
        )
    });
    if just_opened {
        edit.request_focus();
    }
    select_all_on_focus(ui, &edit, text);
    let changed = (field != text).then(|| field.clone());
    let enter = edit.lost_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
        && crate::dialog::enter_may_submit(ui.ctx());
    (changed, enter)
}

/// Paints the open dialog, if any, in the dialog frame ([`crate::dialog`]): the specification's
/// title, body and buttons, with each dialog's own content between the body and the footer. `form_key`: the frame
/// took Ctrl+Enter for a form dialog, which submits it as Enter in its text field does.
pub fn show(
    ctx: &egui::Context,
    shell: &ShellModel,
    preview: &mut crate::page_view::PageView,
    just_opened: bool,
    form_key: bool,
    events: &mut Vec<Event>,
) {
    let Some(d) = shell.dialog() else {
        return;
    };
    let mut spec = ew_viewmodel::dialogs::spec(d, shell);
    // About (doc 16a §6.12, small dialog): the footer keeps the Primary (Close) only; the privacy statement, the
    // notices and the documentation are links in the body, so the footer fits the 440-px frame and shares its left
    // edge with the title and the body.
    let links = if matches!(d, Dialog::About) {
        std::mem::take(&mut spec.secondary)
    } else {
        Vec::new()
    };
    let mut link_clicked: Option<DialogAnswer> = None;
    let has_field = matches!(
        d,
        Dialog::GotoPage { .. }
            | Dialog::SaveWorkspace { .. }
            | Dialog::Form(_)
            | Dialog::Parts(PartsDialog::PartChoose(_))
            | Dialog::Shortcuts
            | Dialog::Outputs(OutputsDialog::Print(_))
            | Dialog::Outputs(OutputsDialog::ExportPdf(_))
            | Dialog::Start(StartDialog::NewProject(_))
    );
    // The print pre-dialog is `size.dialog.preview` wide, growing with the window; a creation form of fields stops
    // growing at its width at the main resolution.
    let (t, window) = (crate::theme::current(ctx), ctx.content_rect().width());
    let width = match d {
        Dialog::Outputs(OutputsDialog::Print(_)) => Some(crate::dialog::preview_width(&t, window)),
        Dialog::Form(f) if matches!(f.action, "report_block.new" | "report_block.wire_standard") => {
            Some(crate::dialog::preview_width(&t, window))
        }
        Dialog::Form(f) if f.action == "report_block.rows" => Some(rows_form_width(&t, window)),
        Dialog::Form(_) => Some(crate::dialog::fields_form_width(&t, window)),
        // New project's starts and the templates' list grow with the window.
        Dialog::Start(StartDialog::NewProject(_)) | Dialog::Start(StartDialog::Templates(_)) => {
            Some(crate::dialog::form_width(&t, window))
        }
        // The table of text styles is a wide one: it grows with the window as the print pre-dialog does.
        Dialog::Pages(PagesDialog::TextStyles(_)) => Some(crate::dialog::preview_width(&t, window)),
        // The rework list's rows take the width a wide table needs, as the text styles do.
        Dialog::Outputs(OutputsDialog::Rework(_)) => Some(crate::dialog::preview_width(&t, window)),
        Dialog::Outputs(OutputsDialog::Labels(l)) => Some(if l.printed().is_empty() {
            t.size_dialog_form.min(window)
        } else {
            crate::dialog::fields_form_width(&t, window)
        }),
        // The part dialog has two panes, the list and what follows (doc 16a §6.27), as wide as the print pre-dialog.
        Dialog::Parts(PartsDialog::PartChoose(_)) => Some(crate::dialog::preview_width(&t, window)),
        // Package… has two panes, as wide as the print pre-dialog (doc 13-package §8.5).
        Dialog::Outputs(OutputsDialog::Package(_)) => Some(crate::dialog::preview_width(&t, window)),
        _ => None,
    };
    // Choose picks the list's active row, which the window keeps; until the person chooses one it waits.
    if let Dialog::Parts(PartsDialog::PartChoose(c)) = d
        && let Some(i) = crate::part_dialog::active(ctx)
    {
        spec.primary.answer = DialogAnswer::Action("part.pick", json!({ "index": i + 1 }));
        if !c.offers.is_empty() {
            // The row the person is on: greyed with its reason where it is the part in use or cannot stand there.
            spec.primary.disabled = c.greyed(i);
        }
    }
    // What Submit sends (the field's text as typed this frame) and whether Enter in a field submitted.
    let mut submit_text: Option<String> = None;
    let mut submit = false;
    // The print pre-dialog's first focus is its Primary, Print… (doc 16a §6.12), which is disabled
    // until the set is built: it takes the focus once it can, while no other widget holds it.
    let focus_primary = if matches!(d, Dialog::Outputs(OutputsDialog::Print(_))) {
        ctx.memory(|m| m.focused().is_none())
    } else if matches!(d, Dialog::Outputs(OutputsDialog::ExportPdf(_))) {
        // Export PDF's first focus is Export…: Enter exports the whole project, as Export PDF did before it asked.
        just_opened
    } else if let Dialog::Form(form) = d {
        // Doc 16a §6.12: a form's first focus is its first text field, else its Primary, never a check box.
        just_opened && !form.fields.iter().any(|f| form.shows(&f.name) && f.is_text())
    } else {
        just_opened && !has_field
    };
    // Doc 16a §6.12: a form whose Primary is disabled at open and that has no text field gives its first
    // focus to its first control.
    let primary_disabled = spec.primary.disabled.is_some();
    // Beside the Close of a dialog that is a place to work in, which stands still under the pointer: the same click again
    // goes on.
    let refused = shell.dialog_refusal();
    let place = spec.primary.answer == DialogAnswer::Dismiss && !spec.asks;
    let (refusal, foot) = if place { (None, refused) } else { (refused, None) };
    let clicked = crate::dialog::show_sized(
        ctx,
        &spec,
        width,
        focus_primary,
        refusal.as_deref(),
        foot.as_deref(),
        |ui| match d {
            Dialog::About => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::current(ui.ctx()).space_4;
                    for b in &links {
                        if crate::components::link(ui, egui::Link::new(&b.label)).clicked() {
                            link_clicked = Some(b.answer.clone());
                        }
                    }
                });
            }
            Dialog::Notices => {
                let blocks = notice_blocks(&ew_viewmodel::about::notices_text(shell));
                let t = crate::theme::current(ui.ctx());
                ScrollArea::vertical()
                    .max_height(t.size_row * 12.0)
                    .show(ui, |ui| {
                        // The underlined headings in `type.body.strong`, the text between them reflowed.
                        for (i, block) in blocks.iter().enumerate() {
                            match block {
                                NoticeBlock::Heading(h) => {
                                    if i > 0 {
                                        ui.add_space(t.space_3);
                                    }
                                    ui.label(crate::components::body_strong(&t, h));
                                }
                                NoticeBlock::Text(text) => {
                                    ui.add(
                                        egui::Label::new(egui::RichText::new(reflow(text)).monospace())
                                            .wrap(),
                                    );
                                }
                            }
                        }
                    });
            }
            // The keymap editor.
            Dialog::Shortcuts => crate::keymap_editor::show(ui, shell, just_opened, events),
            // One block per colliding field: the record and the field in `type.body.strong`, then
            // base, mine and theirs in `type.small`, and the choice of mine or theirs.
            Dialog::Start(StartDialog::ExternalChange { rows }) => {
                let t = crate::theme::current(ui.ctx());
                ScrollArea::vertical()
                    .max_height(t.size_row * 10.0)
                    .show(ui, |ui| {
                        for (i, r) in rows.iter().enumerate() {
                            if i > 0 {
                                ui.add_space(t.space_3);
                            }
                            ui.label(crate::components::body_strong(
                                &t,
                                strings::format(key!("external-row"), &[&r.record, &r.field]),
                            ));
                            let small = |ui: &mut Ui, name: ew_viewmodel::strings::Key<'_>, value: &str| {
                                ui.label(crate::components::small_secondary(
                                    &t,
                                    strings::format(key!("external-side"), &[strings::text(name), value]),
                                ));
                            };
                            small(ui, key!("external-base"), &r.base);
                            ui.horizontal(|ui| {
                                for (take, word, name, value) in [
                                    (
                                        ew_viewmodel::ew_api::external::Take::Mine,
                                        "mine",
                                        key!("external-mine"),
                                        &r.mine,
                                    ),
                                    (
                                        ew_viewmodel::ew_api::external::Take::Theirs,
                                        "theirs",
                                        key!("external-theirs"),
                                        &r.theirs,
                                    ),
                                ] {
                                    let label =
                                        strings::format(key!("external-side"), &[strings::text(name), value]);
                                    if ui.radio(r.take == take, label).clicked() {
                                        events.push(Event::Action(
                                            "external.choose",
                                            json!({ "row": i + 1, "take": word }),
                                        ));
                                    }
                                }
                            });
                        }
                    });
            }
            Dialog::Start(StartDialog::EditHere {
                user,
                host,
                last_seen_ms,
                ..
            }) => {
                if let Some(ms) = last_seen_ms {
                    let ago = strings::elapsed_text(*ms, dialog_now_ms(ui.ctx()));
                    let line = match (host.as_deref(), user.as_deref()) {
                        (Some(h), Some(u)) if !h.is_empty() && !u.is_empty() => {
                            strings::format(key!("edit-here-last-seen"), &[h, u, &ago])
                        }
                        _ => strings::format(key!("edit-here-last-seen-no-record"), &[&ago]),
                    };
                    ui.label(line);
                }
            }
            Dialog::Start(StartDialog::ConfirmUpgrade { .. })
            | Dialog::Start(StartDialog::OpenEwz { .. })
            | Dialog::Start(StartDialog::ImportDrawing { .. })
            | Dialog::ImportEplan { .. }
            | Dialog::Start(StartDialog::ConfirmGitSetup { .. })
            | Dialog::DiscardStation
            | Dialog::Schematic(SchematicDialog::ChooseStation { .. }) => {}
            Dialog::Plc(PlcDialog::PlcImport(card)) => crate::automation::plc_import(ui, card, events),
            Dialog::Fluid(FluidDialog::ProposeFittings(card)) => {
                crate::automation::propose_fittings(ui, card, events)
            }
            // The import card lists the kinds of findings under what they ask of the reader: a heading per group, then
            // one row per kind, the first few of each group.
            Dialog::Start(StartDialog::ImportQet { groups, .. }) => {
                let t = crate::theme::current(ui.ctx());
                for group in groups {
                    ui.add_space(t.space_2);
                    ui.label(egui::RichText::new(group.heading()).strong());
                    for row in group
                        .rows()
                        .iter()
                        .take(ew_viewmodel::dialogs::IMPORT_KINDS_LISTED)
                    {
                        ui.label(crate::components::small_secondary(&t, row));
                    }
                    if let Some(more) = ew_viewmodel::dialogs::import_more_kinds(group) {
                        ui.label(crate::components::small_secondary(&t, more));
                    }
                }
            }
            Dialog::Start(StartDialog::ReimportMatch { .. }) => {}
            // The re-import card lists its rows under T8.
            Dialog::Start(StartDialog::Reimport { rows, .. }) => {
                let t = crate::theme::current(ui.ctx());
                for row in rows.iter().take(ew_viewmodel::dialogs::IMPORT_PAGES_LISTED) {
                    ui.label(crate::components::small_secondary(
                        &t,
                        ew_viewmodel::shell::text_words(row),
                    ));
                }
            }
            Dialog::ConfirmPurge { files, .. } => {
                let t = crate::theme::current(ui.ctx());
                for f in files.iter().take(ew_viewmodel::shell::PURGE_LISTED) {
                    ui.label(crate::components::small_secondary(&t, f));
                }
            }
            // The elapsed time against the store's clock; the exact time (UTC, no time-zone source) as a small
            // secondary line under it (a hover tooltip covered the buttons).
            Dialog::Recovery {
                last_change_ms,
                failed,
                ..
            } => {
                let t = crate::theme::current(ui.ctx());
                if let Some(when) = utc_text(*last_change_ms) {
                    let ago = strings::elapsed_text(*last_change_ms, dialog_now_ms(ui.ctx()));
                    ui.label(strings::format(key!("recovery-last-change"), &[&ago]));
                    ui.label(crate::components::small_tertiary(
                        &t,
                        strings::format(key!("recovery-last-change-utc"), &[&when]),
                    ));
                }
                if let Some(reason) = failed {
                    ui.colored_label(
                        t.error.color32(),
                        strings::format(key!("recovery-failed"), &[strings::text(*reason)]),
                    );
                }
            }
            Dialog::GotoPage { text } => {
                let (changed, enter) = name_field(ui, key!("goto-hint"), text, just_opened);
                if let Some(t) = &changed {
                    events.push(Event::GotoText(t.clone()));
                }
                submit_text = Some(changed.unwrap_or_else(|| text.clone()));
                submit |= enter;
            }
            Dialog::SaveWorkspace { text } => {
                let (changed, enter) = name_field(ui, key!("save-workspace-hint"), text, just_opened);
                if let Some(t) = &changed {
                    events.push(Event::WorkspaceText(t.clone()));
                }
                submit_text = Some(changed.unwrap_or_else(|| text.clone()));
                submit |= enter;
            }
            Dialog::Form(form) => {
                // A revision dialog's list (the gate's findings, the release's steps) under its body.
                if form.revision() {
                    let t = crate::theme::current(ui.ctx());
                    for line in shell.revision_list() {
                        ui.add(egui::Label::new(crate::components::small_secondary(&t, line)).wrap());
                    }
                }
                if matches!(form.action, "report_block.new" | "report_block.wire_standard") {
                    ui.columns(2, |cols| {
                        submit |=
                            form_fields(&mut cols[0], shell, form, just_opened, primary_disabled, events);
                        report_form_preview(&mut cols[1], shell, form, preview);
                    });
                } else {
                    submit |= form_fields(ui, shell, form, just_opened, primary_disabled, events);
                }
            }
            Dialog::Start(StartDialog::NewProject(d)) => {
                submit |= crate::templates::new_project(ui, d, just_opened, events)
            }
            Dialog::Start(StartDialog::Templates(d)) => crate::templates::templates(ui, shell, d, events),
            Dialog::Pages(PagesDialog::TextStyles(d)) => {
                crate::text_styles::text_styles(ui, shell, d, just_opened, events)
            }
            Dialog::Outputs(OutputsDialog::Rework(d)) => crate::rework::body(ui, d, events),
            Dialog::Outputs(OutputsDialog::Labels(d)) => crate::labels::body(ui, d, events),
            Dialog::Outputs(OutputsDialog::Package(d)) => crate::package::body(ui, d, events),
            Dialog::Parts(PartsDialog::PartChoose(c)) => {
                crate::part_dialog::chooser(ui, shell, c, just_opened, events)
            }
            Dialog::Outputs(OutputsDialog::Print(p)) => crate::print_dialog::body(ui, shell, p, events),
            Dialog::Outputs(OutputsDialog::ExportPdf(c)) => crate::print_dialog::export_body(ui, c, events),
            Dialog::ConfirmDiscard { .. }
            | Dialog::Start(StartDialog::ConfirmJournalDiscard)
            | Dialog::Parts(PartsDialog::ConfirmRemovePart { .. })
            | Dialog::Parts(PartsDialog::ConfirmLeavePart { .. })
            | Dialog::ConfirmReplaceDxf { .. } => {}
            // What the Save changes, in sections drawn as the part dialog draws what follows.
            Dialog::Parts(PartsDialog::SavePart(card)) => {
                ui.spacing_mut().item_spacing.y = crate::theme::current(ui.ctx()).space_1;
                crate::part_dialog::follows(
                    ui,
                    &ew_viewmodel::shell::parts::dialogs::save_part_sections(card),
                );
            }
        },
    );
    let mut clicked = clicked.or(link_clicked);
    submit |= form_key && matches!(d, Dialog::Form(_));
    // Enter in New project's fields presses Create, when it can be pressed.
    if submit && matches!(d, Dialog::Start(StartDialog::NewProject(_))) {
        submit = false;
        if spec.primary.disabled.is_none() {
            clicked = clicked.or_else(|| Some(spec.primary.answer.clone()));
        }
    }
    // Enter in a revision dialog presses its Primary (Approve, Set author, Withdraw; Cancel in
    // Release, whose step is the destructive button), never a plain form submit; so it does in a form whose Primary is
    // an action of its own (Create enclosure's "Create and draw on a new panel layout page").
    if submit
        && let Dialog::Form(form) = d
        && (form.revision() || matches!(spec.primary.answer, DialogAnswer::Action(..)))
    {
        submit = false;
        clicked = clicked.or_else(|| Some(spec.primary.answer.clone()));
    }
    if clicked == Some(DialogAnswer::Submit) {
        submit = true;
    }
    // The window reads the date; the shell never does (a revision's approval and release are dated).
    if let Some(DialogAnswer::Action(action, Value::Object(params))) = &mut clicked
        && ew_viewmodel::actions::dated(action)
        && !params.contains_key("date")
    {
        params.insert(
            "date".to_owned(),
            Value::from(crate::clock::Clock::of(ctx).today()),
        );
    }
    match clicked {
        Some(DialogAnswer::Action(action, params)) => events.push(Event::Action(action, params)),
        Some(DialogAnswer::Confirm(answer)) => events.push(Event::Confirm(answer)),
        // Close of a dialog that is a place to work in is not its Escape: it gives what is typed there.
        Some(DialogAnswer::Dismiss) if spec.primary.answer == DialogAnswer::Dismiss && !spec.asks => {
            events.push(Event::Action("ui.dismiss", json!({ "close": true })));
        }
        Some(DialogAnswer::Dismiss) => events.push(Event::Action("ui.dismiss", Value::Null)),
        Some(DialogAnswer::OpenPrivacy) => events.push(Event::OpenPrivacy),
        Some(DialogAnswer::Submit) | None => {}
    }
    if submit {
        match d {
            Dialog::GotoPage { .. } => events.push(Event::GotoGo(submit_text.unwrap_or_default())),
            Dialog::SaveWorkspace { .. } => events.push(Event::Action(
                "view.workspace_save",
                json!({ "name": submit_text.unwrap_or_default() }),
            )),
            Dialog::Form(_) => events.push(Event::FormSubmit),
            _ => {}
        }
    }
}

/// The fields of a creation or renumber form, one row each: the label in the dialog size's fixed label
/// column (`size.dialog.label`, then `space.3`), so the field edges line up from one dialog to the next, and the field filling the
/// rest of the body, `size.control` high. A text field has no placeholder (its label names it); a choice shows doc
/// 16a §8's words ([`strings::choice_text`]) behind a `chevron-down`; a yes-or-no choice is a check box. `true` when
/// Enter in a text field submits the form.
/// Surface…'s table of faces: its heads, then per face a radio button with its name, its size and its page; a click
/// chooses the face (the form's field `name`).
#[allow(clippy::too_many_arguments)]
fn surface_table(
    ui: &mut Ui,
    t: &crate::theme::Tokens,
    name: &str,
    value: &str,
    heads: &[String; 3],
    rows: &[(String, [String; 3])],
    first_control: &mut bool,
    events: &mut Vec<Event>,
) {
    egui::Grid::new(("surface-table", name))
        .num_columns(3)
        .spacing(egui::vec2(t.space_6, t.space_2))
        .striped(false)
        .show(ui, |ui| {
            for head in heads {
                ui.label(crate::components::small_secondary(t, head));
            }
            ui.end_row();
            for (v, [face, size, page]) in rows {
                let radio = ui.radio(v == value, face.as_str());
                if radio.clicked() && v != value {
                    events.push(Event::FormField(name.to_owned(), v.clone()));
                }
                if v == value && std::mem::take(first_control) {
                    radio.request_focus();
                }
                crate::components::focus_ring(ui, &radio, t.radius_sm);
                ui.label(size.as_str());
                ui.label(page.as_str());
                ui.end_row();
            }
        });
}

fn form_fields(
    ui: &mut Ui,
    shell: &ShellModel,
    form: &FormDialog,
    just_opened: bool,
    primary_disabled: bool,
    events: &mut Vec<Event>,
) -> bool {
    let t = crate::theme::current(ui.ctx());
    let mut submit = false;
    let mut first = just_opened;
    // With no text field to take it, the first control takes the first focus while the Primary is disabled.
    let mut first_control =
        just_opened && primary_disabled && !form.fields.iter().any(|f| form.shows(&f.name) && f.is_text());
    // The label column is at least `size.dialog.label` and grows to the widest label, up to half
    // the body; a label wider still wraps, so a label is never cut ("Library (cannot be undone)").
    let font = egui::TextStyle::Body.resolve(ui.style());
    let widest = form
        .fields
        .iter()
        .map(|f| {
            ui.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(f.label_text(), font.clone(), crate::theme::NONE)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    let label_width = form_label_width(t.size_dialog_label, widest.ceil(), ui.available_width());
    for f in form.fields.iter().filter(|f| form.shows(&f.name)) {
        // Surface…'s face: a table of the cabinet's faces, one chosen, across the body (doc 12 §3.8).
        if let Some((heads, rows)) = shell.surface_rows().filter(|_| f.name == "surface") {
            surface_table(
                ui,
                &t,
                &f.name,
                &f.value,
                &heads,
                &rows,
                &mut first_control,
                events,
            );
            continue;
        }
        let label_text = f.label_text();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let label = ui
                .allocate_ui_with_layout(
                    egui::vec2(label_width, t.size_control),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(label_width, t.size_control));
                        ui.add(egui::Label::new(label_text).wrap())
                    },
                )
                .inner;
            // `space.3` between the label column and the field (doc 16a §6.8's label-to-value gap).
            ui.add_space(t.space_3);
            if f.is_toggle() {
                let mut on = f.value == "true";
                // Enter on the focused check box is no click (egui's): it neither toggles nor submits;
                // Space toggles it. The check box takes the next automatic id.
                if ui.memory(|m| m.has_focus(ui.next_auto_id())) {
                    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                }
                // At the field column's start, as the fields' text.
                let check = ui
                    .add(egui::Checkbox::without_text(&mut on))
                    .labelled_by(label.id);
                if check.changed() {
                    events.push(Event::FormField(f.name.to_string(), on.to_string()));
                }
                if std::mem::take(&mut first_control) {
                    check.request_focus();
                }
                crate::components::focus_ring(ui, &check, t.radius_sm);
            } else if let Some(words) = f.fixed() {
                // Nothing to choose: the one value's words, as text.
                ui.add(egui::Label::new(words).wrap()).labelled_by(label.id);
            } else if !f.options.is_empty() {
                // A choice list built at run time, shown by its words.
                let shown = f
                    .options
                    .iter()
                    .find(|(v, _)| *v == f.value)
                    .map_or_else(String::new, |(_, w)| w.clone());
                let combo = crate::components::choice(
                    ui,
                    egui::ComboBox::from_id_salt(("form-option", &f.name))
                        .selected_text(shown)
                        .width(ui.available_width())
                        .height(list_height(ui)),
                    |ui| {
                        menu_rows(ui, &t);
                        for (value, words) in &f.options {
                            // A group's heading over its first option (Report block…'s kinds, New page…'s types).
                            if let Some(heading) = shell.form_option_heading(form, &f.name, value) {
                                ui.label(crate::components::small_secondary(&t, &heading));
                            }
                            let disabled = shell.form_option_disabled(form, &f.name, value);
                            let mut item = ui
                                .add_enabled_ui(!disabled, |ui| {
                                    crate::components::choice_row(ui, f.value == *value, words)
                                })
                                .inner
                                .disabled_tip(disabled.then(|| {
                                    words
                                        .split_once(" \u{2014} ")
                                        .map_or(words.as_str(), |(_, why)| why)
                                }));
                            if let Some(tip) = shell.form_choice_tip(form, &f.name, value) {
                                item = item.on_hover_text(tip);
                            }
                            if !disabled && item.clicked() {
                                events.push(Event::FormField(f.name.to_string(), value.clone()));
                            }
                        }
                    },
                );
                let combo = combo.response.labelled_by(label.id);
                if std::mem::take(&mut first_control) {
                    combo.request_focus();
                }
            } else if f.choices.is_empty() {
                let mut text = f.value.clone();
                // A length's unit after its field (Cut allowance per end's "mm"), `space.2` from it.
                let unit = form.unit(&f.name);
                let unit_width = unit.map_or(0.0, |u| {
                    let w = ui.fonts_mut(|fonts| {
                        fonts
                            .layout_no_wrap(u.to_owned(), font.clone(), crate::theme::NONE)
                            .size()
                            .x
                    });
                    w + t.space_2
                });
                // Its ID is its own, not its place in the form: a line that comes or goes above it (the line under Part)
                // must not take the keys from it.
                let edit = kept_field(ui, &mut text, |ui, e| {
                    let mut e = e
                        .id(egui::Id::unique(("form-text", form.action, &f.name)))
                        .desired_width(ui.available_width() - unit_width)
                        .min_size(egui::vec2(0.0, t.size_control));
                    // An empty field's value in grey: what the program takes while it is empty (Leakage allowance's 10).
                    if let Some(absent) = form.placeholder(&f.name) {
                        e = e.hint_text(absent);
                    }
                    ui.add(e).labelled_by(label.id)
                });
                if let Some(unit) = unit {
                    ui.add_space(t.space_2);
                    ui.label(unit);
                }
                if first {
                    edit.request_focus();
                    first = false;
                }
                select_all_on_focus(ui, &edit, &f.value);
                if text != f.value {
                    events.push(Event::FormField(f.name.to_string(), text));
                }
                submit |= edit.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && crate::dialog::enter_may_submit(ui.ctx());
            } else if form.segmented(&f.name) {
                // A choice of two or three short words as a segmented control (doc 16a §6.20, Numbering's None | Per
                // page).
                let words: Vec<String> = f.choices.iter().map(|c| form.choice_words(&f.name, c)).collect();
                let labels: Vec<(&str, bool)> = words
                    .iter()
                    .zip(f.choices.iter())
                    .map(|(w, c)| (w.as_str(), f.value == *c))
                    .collect();
                if let Some(i) = crate::tool_view::segmented(ui, &f.label_text(), &labels) {
                    events.push(Event::FormField(f.name.to_string(), f.choices[i].to_owned()));
                }
            } else {
                let combo = crate::components::choice(
                    ui,
                    egui::ComboBox::from_id_salt(("form-choice", &f.name))
                        .selected_text(form.choice_words(&f.name, &f.value))
                        .width(ui.available_width())
                        .height(list_height(ui)),
                    |ui| {
                        menu_rows(ui, &t);
                        for choice in f.choices {
                            let word = form.choice_words(&f.name, choice);
                            let mut item = crate::components::choice_row(ui, f.value == *choice, word);
                            if let Some(tip) = shell.form_choice_tip(form, &f.name, choice) {
                                item = item.on_hover_text(tip);
                            }
                            if item.clicked() {
                                events.push(Event::FormField(f.name.to_string(), (*choice).to_owned()));
                            }
                        }
                    },
                );
                let combo = combo.response.labelled_by(label.id);
                if std::mem::take(&mut first_control) {
                    combo.request_focus();
                }
            }
        });
        // A field's line under it, in the field column, `type.small` secondary (doc 16a
        // §6.12): the line sits with its field, `space.1` under it, and the row gap follows it to the next field.
        if let Some(note) = shell.form_note(form, &f.name) {
            field_line(ui, &t, label_width, note);
        }
        // The supply form's conductors stand between the voltage and where they come from.
        if form.table_after() == Some(f.name.as_ref())
            && let Some(table) = &form.table
        {
            crate::value_table::show(ui, table, events);
            for line in shell.form_table_note(form, None) {
                ui.label(crate::components::small_secondary(&t, &line));
            }
            ui.add_space(t.space_4);
        }
    }
    // The form's line at its foot, in the field column as a field's line (Title block fields' Checked).
    if let Some(foot) = shell.form_foot(form) {
        field_line(ui, &t, label_width, foot);
    }
    // Save as macro's value-set table under the fields, the refusal under it.
    if let Some(table) = form.table.as_ref().filter(|_| form.table_after().is_none()) {
        let row = crate::value_table::show(ui, table, events);
        // What the column under the pointer holds, and where the choice is kept (List columns…, doc 13 §3.7).
        for line in shell.form_table_note(form, row) {
            ui.label(crate::components::small_secondary(&t, &line));
        }
    }
    // The refusal under the fields keeps the room it took while the form is open: when it goes (the field is changed),
    // the dialog keeps its height and no button moves under the pointer (Apply
    // would jump up and the click miss it).
    let room_id = egui::Id::unique(("form-error-room", form.action));
    if just_opened {
        ui.data_mut(|d| d.remove::<f32>(room_id));
    }
    let room = ui.data(|d| d.get_temp::<f32>(room_id)).unwrap_or(0.0);
    let top = ui.cursor().top();
    if let Some(error) = form.error.as_ref().and_then(strings::Kept::words) {
        // A command's refusal is lower-case to stand after a title; alone under the fields it starts as a sentence.
        ui.colored_label(t.error.color32(), strings::sentence_start(&error).as_ref());
    }
    let used = ui.cursor().top() - top;
    if used < room {
        // `allocate_space` extends `min_rect` so the dialog's ScrollArea keeps its height when the error clears.
        ui.allocate_space(egui::vec2(
            0.0,
            (room - used - ui.spacing().item_spacing.y).max(0.0),
        ));
    } else {
        ui.data_mut(|d| d.insert_temp(room_id, used));
    }
    submit
}

/// Live sample/project report preview column for `report_block.new` and `report_block.wire_standard`.
fn report_form_preview(
    ui: &mut Ui,
    shell: &ShellModel,
    form: &FormDialog,
    preview: &mut crate::page_view::PageView,
) {
    let t = crate::theme::current(ui.ctx());
    ui.label(crate::components::small_secondary(
        &t,
        strings::text(key!("form-preview-heading")),
    ));
    ui.add_space(t.space_2);
    let (kind, cover) = if form.action == "report_block.wire_standard" {
        let on_cover = form
            .fields
            .iter()
            .find(|f| f.name == "place")
            .is_some_and(|f| f.value == "cover");
        ("profile_tables", on_cover)
    } else {
        let kind = form
            .fields
            .iter()
            .find(|f| f.name == "kind")
            .map(|f| f.value.as_str())
            .unwrap_or("");
        (kind, false)
    };
    let (rev, folio, result) = shell.report_preview_for(kind, cover);
    let avail_w = ui.available_width().max(260.0);
    let height = (avail_w * 0.72).clamp(240.0, 380.0);
    let (pane, _) = ui.allocate_exact_size(egui::vec2(avail_w, height), egui::Sense::hover());
    ui.painter().rect_filled(
        pane,
        crate::theme::radius(t.radius_sm),
        t.canvas_surround.color32(),
    );
    ui.painter().rect_stroke(
        pane,
        crate::theme::radius(t.radius_sm),
        crate::theme::stroke(t.border_width, t.border_subtle),
        egui::StrokeKind::Inside,
    );
    let inner = pane.shrink(t.space_3);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    match result.as_ref() {
        Ok(_) if !folio.is_empty() => {
            preview.show_source(&mut child, rev, &folio, &|_| result.as_ref().clone());
        }
        _ => {
            child.centered_and_justified(|ui| {
                ui.label(crate::components::small_secondary(
                    &t,
                    strings::text(key!("form-preview-unavailable")),
                ));
            });
        }
    }
}

/// A line in a form's field column under the row above it: `space.1` under it, `type.small` secondary, wrapped.
fn field_line(ui: &mut Ui, t: &crate::theme::Tokens, label_width: f32, line: String) {
    ui.add_space(t.space_1 - ui.spacing().item_spacing.y);
    ui.scope(|ui| {
        // The row is the line's own height, not a control's, so the line is not centred between the fields.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.add_space(label_width + t.space_3);
            ui.add(egui::Label::new(crate::components::small_secondary(t, line)).wrap());
        });
    });
}

/// The height a form's list opens to: every choice in view without a scroll (New page's thirteen types, Panel
/// layout among the last: a shorter list would hide the rest below its fold),
/// up to three quarters of the window; the list opens on whichever side of its field has the room.
fn list_height(ui: &Ui) -> f32 {
    ui.ctx().content_rect().height() * crate::theme::shares::FORM_LIST_HEIGHT_SHARE
}

/// A form list's rows are menu rows (doc 16a §4.9: `size.row`, no gap), so New page's thirteen types stand under their
/// field at the 1280 × 800 floor.
fn menu_rows(ui: &mut Ui, t: &crate::theme::Tokens) {
    ui.spacing_mut().interact_size.y = t.size_row;
    ui.spacing_mut().item_spacing.y = 0.0;
}

/// The width of a form's label column: `floor` (`size.dialog.label`), grown to the `widest` label, at most half of
/// the `body` (a label wider still wraps).
fn form_label_width(floor: f32, widest: f32, body: f32) -> f32 {
    widest.min(body / 2.0).max(floor)
}

/// One block of the notices text: an underlined heading, or the text up to the next heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NoticeBlock {
    Heading(String),
    Text(String),
}

/// The notices text as headings and text: the SPDX header lines of each notices file are dropped (they are
/// the files' licensing, not notices), a line underlined by a line of "=" or "-" (three or more) becomes a heading
/// without its rule, and the blank lines at a block's ends are trimmed.
pub(crate) fn notice_blocks(text: &str) -> Vec<NoticeBlock> {
    fn rule(line: &str) -> bool {
        let t = line.trim();
        t.len() >= 3 && (t.chars().all(|c| c == '=') || t.chars().all(|c| c == '-'))
    }
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            !(t.starts_with("SPDX-FileCopyrightText:") || t.starts_with("SPDX-License-Identifier:"))
        })
        .collect();
    let mut out = Vec::new();
    let mut body: Vec<&str> = Vec::new();
    let flush = |body: &mut Vec<&str>, out: &mut Vec<NoticeBlock>| {
        let text = body.join("\n");
        let text = text.trim_matches('\n');
        if !text.trim().is_empty() {
            out.push(NoticeBlock::Text(text.to_owned()));
        }
        body.clear();
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if !line.trim().is_empty() && !rule(line) && lines.get(i + 1).is_some_and(|n| rule(n)) {
            flush(&mut body, &mut out);
            out.push(NoticeBlock::Heading(line.trim().to_owned()));
            i += 2;
            continue;
        }
        body.push(line);
        i += 1;
    }
    flush(&mut body, &mut out);
    out
}

/// The notices text with its hard line breaks inside a paragraph joined, so the label's own wrap is the only one (the
/// file's hard wrap wrapped again left orphan words such as "user"). A line keeps its break when it or the
/// previous line is empty, or when it starts a list item, an underline or an SPDX header line, or is indented (licence
/// texts keep their layout).
pub(crate) fn reflow(text: &str) -> String {
    fn keeps_break(line: &str) -> bool {
        let t = line.trim_start();
        line.len() != t.len()
            || t.starts_with(['-', '*', '•', '#', '='])
            || t.starts_with("SPDX-")
            || t.split_once(['.', ')']).is_some_and(|(n, _)| {
                !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_alphanumeric())
            })
    }
    let mut out = String::with_capacity(text.len());
    let mut prev_blank = true;
    for line in text.lines() {
        let blank = line.trim().is_empty();
        if !out.is_empty() {
            if blank || prev_blank || keeps_break(line) {
                out.push('\n');
            } else {
                out.push(' ');
            }
        }
        out.push_str(if blank { "" } else { line.trim_end() });
        prev_blank = blank;
    }
    out
}

/// Width of Custom rows…: keeps `fields_form_width` below [`crate::parts_place::WIDE`], grows to `preview_width` at 2560 × 1440.
fn rows_form_width(t: &crate::theme::Tokens, window: f32) -> f32 {
    if window >= crate::parts_place::WIDE {
        crate::dialog::preview_width(t, window)
    } else {
        crate::dialog::fields_form_width(t, window)
    }
}

#[cfg(test)]
mod tests {
    use super::{NoticeBlock, form_label_width, notice_blocks, reflow};

    /// The label column grows to its widest label, keeps its floor, stops at half the body.
    #[test]
    fn form_label_column_fits_its_widest_label() {
        assert_eq!(form_label_width(120.0, 80.0, 400.0), 120.0, "the floor");
        assert_eq!(form_label_width(120.0, 170.0, 400.0), 170.0, "the widest label");
        assert_eq!(
            form_label_width(120.0, 260.0, 400.0),
            200.0,
            "half the body; the label wraps"
        );
    }

    /// No SPDX header line and no underline rule reaches the dialog; the underlined lines are headings.
    #[test]
    fn notice_blocks_drop_the_spdx_header_and_turn_rules_into_headings() {
        let text = "SPDX-FileCopyrightText: 2026 X\nSPDX-License-Identifier: CC0-1.0\n\nTitle\n=====\n\nIntro line.\n\n\
                    Fonts\n-----\n\nA font.\n  Indented: 1\n";
        assert_eq!(
            notice_blocks(text),
            [
                NoticeBlock::Heading("Title".into()),
                NoticeBlock::Text("Intro line.".into()),
                NoticeBlock::Heading("Fonts".into()),
                NoticeBlock::Text("A font.\n  Indented: 1".into()),
            ]
        );
    }

    #[test]
    fn the_notices_show_no_spdx_line_and_no_rule() {
        let blocks = notice_blocks(ew_viewmodel::about::NOTICE);
        assert!(matches!(&blocks[0], NoticeBlock::Heading(h) if h == "ElektraWatt third-party notices"));
        for b in &blocks {
            let (NoticeBlock::Heading(t) | NoticeBlock::Text(t)) = b;
            for line in t.lines() {
                assert!(!line.trim_start().starts_with("SPDX-"), "{line}");
                let l = line.trim();
                assert!(
                    !(l.len() >= 3 && (l.chars().all(|c| c == '=') || l.chars().all(|c| c == '-'))),
                    "{line}"
                );
            }
        }
    }

    #[test]
    fn reflow_joins_the_lines_of_a_paragraph_and_keeps_list_items_and_indented_lines() {
        let text =
            "This font is free software; you can give it to any\nuser under the licence.\n\nSecond para.";
        assert_eq!(
            reflow(text),
            "This font is free software; you can give it to any user under the licence.\n\nSecond para.",
            "a paragraph"
        );
        let text = "Terms:\n- one\n- two\n  indented\n1. first\nnext";
        assert_eq!(
            reflow(text),
            "Terms:\n- one\n- two\n  indented\n1. first next",
            "list items and indented lines"
        );
    }

    #[test]
    fn reflow_leaves_no_orphan_line_in_the_notices() {
        let out = reflow(ew_viewmodel::about::NOTICE);
        assert!(out.contains("a face of the user "), "{out}");
        assert!(!out.lines().any(|l| l.trim() == "user"), "{out}");
    }

    #[test]
    fn rows_of_your_own_dialog_grows_at_2560() {
        let t = crate::theme::tokens(crate::theme::Theme::Light, crate::theme::Density::Comfortable);
        assert_eq!(
            super::rows_form_width(&t, 1920.0),
            crate::dialog::fields_form_width(&t, 1920.0)
        );
        assert_eq!(
            super::rows_form_width(&t, 2560.0),
            crate::dialog::preview_width(&t, 2560.0)
        );
        assert!(super::rows_form_width(&t, 2560.0) > super::rows_form_width(&t, 1920.0));
    }
}
