// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The describe text's lines of the dialog on show, one step per dialog that needs more than a few.

use super::*;
#[allow(clippy::wildcard_imports)]
use crate::shell::start;

pub(super) fn dialog(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(d) = model.dialog() else {
        return;
    };
    // The title and the buttons are the dialog's specification (`dialogs::spec`), the window's too;
    // the buttons in the order Primary, the others, the destructive one.
    let spec = crate::dialogs::spec(d, model);
    lines.push(format!("dialog \"{}\"", user(&spec.title)));
    match d {
        Dialog::About => {
            for line in &spec.body {
                lines.push(format!("  label \"{line}\""));
            }
        }
        Dialog::Notices => {
            let text = crate::about::notices_text(model);
            lines.push(format!("  notices: {} lines", text.lines().count()));
        }
        // The editor's rows with a binding (the effective keymap, filtered by the search).
        Dialog::Shortcuts => {
            for row in model.keymap_rows().iter().filter(|r| !r.chords.is_empty()) {
                lines.push(format!(
                    "  {} \"{}\" {}",
                    row.action,
                    row.label,
                    row.chords.join(", ")
                ));
            }
        }
        Dialog::ConfirmDiscard { pending, .. } => {
            for line in &spec.body {
                lines.push(format!("  label \"{line}\""));
            }
            lines.push(format!("  pending {}", pending.action));
        }
        Dialog::ConfirmRemovePart { .. }
        | Dialog::ConfirmLeavePart { .. }
        | Dialog::ConfirmReplaceDxf { .. } => {
            for line in &spec.body {
                lines.push(format!("  label \"{line}\""));
            }
        }
        // Its lead and each section on one line, the heading before its lines.
        Dialog::SavePart(card) => {
            for line in crate::dialogs::save_part_lines(card) {
                lines.push(format!("  label \"{line}\""));
            }
        }
        // A dialog of plc's: its own read.
        Dialog::Plc(d) => model
            .lens::<crate::shell::plc::State>()
            .dialog_lines(d, &spec, lines),
        // The paragraphs.
        Dialog::DiscardStation | Dialog::ImportEplan { .. } | Dialog::ChooseStation { .. } => {
            for line in &spec.body {
                lines.push(format!("  label \"{}\"", user(line)));
            }
        }
        // The time of the last change is the window's only (never in the transcript).
        Dialog::Recovery {
            name,
            transactions,
            base_matches,
            failed,
            ..
        } => {
            lines.push(format!(
                "  label \"{}\"",
                user(&strings::format(key!("recovery-text"), &[name]))
            ));
            let base = if *base_matches { "matches" } else { "moved" };
            let mut line = format!("  recovery transactions {transactions} base {base}");
            if let Some(reason) = failed {
                line.push_str(&format!(" failed \"{}\"", user(reason)));
            }
            lines.push(line);
        }
        Dialog::GotoPage { text } => {
            lines.push(format!(
                "  field \"{}\": \"{text}\"",
                strings::text(key!("goto-hint"))
            ));
        }
        Dialog::SaveWorkspace { text } => {
            lines.push(format!(
                "  field \"{}\": \"{text}\"",
                strings::text(key!("save-workspace-hint"))
            ));
        }
        // At most 20 file names, then "and <n> more".
        Dialog::ConfirmPurge { files, .. } => purge_dialog_lines(files, lines),
        // The query, the window of results (50 rows, never the total) and the active row's
        // detail.
        Dialog::PartChoose(c) => part_choose_lines(c, lines),
        // A dialog of outputs': its own read.
        Dialog::Outputs(d) => model
            .lens::<crate::shell::outputs::State>()
            .dialog_lines(d, &spec, lines),
        // A creation dialog, one `field` line per field in order; the refusal of the last attempt
        // follows the fields as an `error:` line.
        Dialog::Form(form) => form_dialog_lines(model, form, &spec, lines),
        // A dialog of start's: its own read.
        Dialog::Start(d) => model
            .lens::<crate::shell::start::State>()
            .dialog_lines(d, &spec, lines),
        // Text styles: each style by its group and name with its height, typeface, bold and the note of a small one;
        // the style it opened at, and the line after a change.
        Dialog::TextStyles(d) => text_styles_dialog_lines(model, d, lines),
    }
    for b in spec.buttons() {
        match &b.disabled {
            Some(reason) => lines.push(format!("  button \"{}\" disabled: {reason}", b.label)),
            None => lines.push(format!("  button \"{}\"", b.label)),
        }
    }
}

/// The lines of the dialog that confirms the purge of unused files.
fn purge_dialog_lines(files: &[String], lines: &mut Vec<String>) {
    lines.push(format!(
        "  label \"{}\"",
        strings::text(key!("confirm-purge-text"))
    ));
    for f in files.iter().take(crate::shell::PURGE_LISTED) {
        lines.push(format!("  item \"{}\"", user(f)));
    }
    if files.len() > crate::shell::PURGE_LISTED {
        let more = (files.len() - crate::shell::PURGE_LISTED).to_string();
        lines.push(format!(
            "  label \"{}\"",
            strings::format(key!("confirm-purge-more"), &[&more])
        ));
    }
}

/// The lines of a form dialog.
fn form_dialog_lines(
    model: &ShellModel,
    form: &crate::shell::FormDialog,
    spec: &crate::dialogs::DialogSpec,
    lines: &mut Vec<String>,
) {
    // A revision dialog's paragraphs and its list (the gate's findings, the release's steps)
    // before its fields.
    // The Auto-fill rail dialog's line about its devices too.
    for line in &spec.body {
        lines.push(format!("  label \"{}\"", user(line)));
    }
    if form.action.starts_with("revision.") {
        for item in model.revision_list() {
            lines.push(format!("  item \"{}\"", user(item)));
        }
    }
    for f in form.fields.iter().filter(|f| form.shows(&f.name)) {
        // A run-time choice by its words, never its value (an ID).
        let value = f
            .options
            .iter()
            .find(|(v, _)| *v == f.value)
            .map_or(f.value.as_str(), |(_, w)| w.as_str());
        lines.push(format!("  field \"{}\": \"{}\"", f.label_text(), value));
    }
    if let Some(e) = &form.error {
        lines.push(format!("  error: {e}"));
    }
}

/// The lines of the Text styles dialog.
fn text_styles_dialog_lines(
    model: &ShellModel,
    d: &crate::shell::pages::text_styles::TextStylesDialog,
    lines: &mut Vec<String>,
) {
    for row in model.text_style_rows() {
        lines.push(format!(
            "  style \"{}\"{} {}: {} mm, {}{}{}",
            user(&row.name),
            if d.focus.as_deref() == Some(row.key.as_str()) {
                " (opened at)"
            } else {
                ""
            },
            crate::shell::pages::text_styles::group_words(row.group),
            row.height,
            crate::shell::pages::text_styles::face_words(&row.face),
            if row.bold { ", bold" } else { "" },
            row.small.as_ref().map(|s| format!(" ({s})")).unwrap_or_default(),
        ));
    }
    if let Some(note) = &d.note {
        lines.push(format!("  note \"{}\"", user(note)));
    }
}

/// The start-up offer's lines: its title, the crash line, one row per project, the refusal of the last
/// answer and the buttons, as the window's dialog shows them.
pub(super) fn startup_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(offer) = model.lens::<start::State>().startup_offer() else {
        return;
    };
    let spec = offer.spec();
    lines.push(format!("startup \"{}\"", user(&spec.title)));
    for line in &spec.body {
        lines.push(format!("  label \"{}\"", user(line)));
    }
    for (i, p) in offer.projects.iter().enumerate() {
        lines.push(format!(
            "  project {} \"{}\" path \"{}\"",
            i + 1,
            user(&crate::shell::start::startup::StartupOffer::project_row(p)),
            user(&p.path.to_string_lossy())
        ));
    }
    if let Some(e) = &offer.refusal {
        lines.push(format!("  error: {}", user(e)));
    }
    for b in spec.buttons() {
        lines.push(format!("  button \"{}\"", b.label));
    }
}
