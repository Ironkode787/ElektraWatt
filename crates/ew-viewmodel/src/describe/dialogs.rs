// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The describe text's lines of the dialog on show, one step per dialog that needs more than a few.

#[allow(clippy::wildcard_imports)]
use super::*;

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
        Dialog::ConfirmJournalDiscard
        | Dialog::ConfirmRemovePart { .. }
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
        // The paragraphs; the collision dialog's rows with base, mine, theirs and the side chosen.
        Dialog::DiscardStation
        | Dialog::ConfirmUpgrade { .. }
        | Dialog::OpenEwz { .. }
        | Dialog::ImportDrawing { .. }
        | Dialog::ImportEplan { .. }
        | Dialog::ConfirmGitSetup { .. }
        | Dialog::ChooseStation { .. } => {
            for line in &spec.body {
                lines.push(format!("  label \"{}\"", user(line)));
            }
        }
        // The import card's paragraphs, then its groups of findings as the dialog lists them.
        Dialog::ImportQet { groups, .. } => import_qet_dialog_lines(groups, &spec, lines),
        // The proposal's paragraph; the re-import card's summary and its listed rows.
        Dialog::ReimportMatch { .. } => {
            for line in &spec.body {
                lines.push(format!("  label \"{}\"", user(line)));
            }
        }
        Dialog::Reimport { rows, .. } => {
            for line in &spec.body {
                lines.push(format!("  label \"{}\"", user(line)));
            }
            for row in rows.iter().take(crate::dialogs::IMPORT_PAGES_LISTED) {
                lines.push(format!("  row \"{}\"", user(row)));
            }
        }
        Dialog::ExternalChange { rows } => {
            for line in &spec.body {
                lines.push(format!("  label \"{}\"", user(line)));
            }
            for (i, r) in rows.iter().enumerate() {
                let take = match r.take {
                    ew_api::external::Take::Mine => "mine",
                    ew_api::external::Take::Theirs => "theirs",
                };
                lines.push(format!(
                    "  row {} \"{} · {}\" base \"{}\" mine \"{}\" theirs \"{}\" chosen {take}",
                    i + 1,
                    user(&r.record),
                    user(&r.field),
                    user(&r.base),
                    user(&r.mine),
                    user(&r.theirs),
                ));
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
        // New project: the name, the folder, the lines of Start from with what each brings, the pages box where the
        // chosen line has pages, and why Create cannot run.
        Dialog::NewProject(d) => new_project_dialog_lines(d, lines),
        // Templates: each template with what it holds and whether new projects start from it, the selected one, and
        // the line under the list.
        Dialog::Templates(d) => templates_dialog_lines(d, lines),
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

/// The lines of the QET import's card.
fn import_qet_dialog_lines(
    groups: &[crate::shell::ImportGroup],
    spec: &crate::dialogs::DialogSpec,
    lines: &mut Vec<String>,
) {
    for line in &spec.body {
        lines.push(format!("  label \"{}\"", user(line)));
    }
    for group in groups {
        lines.push(format!("  group \"{}\"", user(&group.heading)));
        for row in group.rows.iter().take(crate::dialogs::IMPORT_KINDS_LISTED) {
            lines.push(format!("    kind \"{}\"", user(row)));
        }
        if let Some(more) = crate::dialogs::import_more_kinds(group) {
            lines.push(format!("    more \"{}\"", user(&more)));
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

/// The lines of the New project dialog.
fn new_project_dialog_lines(d: &crate::shell::NewProjectDialog, lines: &mut Vec<String>) {
    lines.push(format!(
        "  field \"{}\": \"{}\"",
        strings::text(key!("new-project-name")),
        user(&d.name)
    ));
    lines.push(format!(
        "  field \"{}\": \"{}\"",
        strings::text(key!("new-project-folder")),
        user(&d.folder)
    ));
    for (i, line) in d.starts.iter().enumerate() {
        lines.push(format!(
            "  start {}{}{} \"{}\": \"{}\"",
            i + 1,
            if i == d.chosen { " (chosen)" } else { "" },
            if line.star { " (for new projects)" } else { "" },
            user(&line.name),
            user(&line.what)
        ));
    }
    if d.start().pages > 0 {
        lines.push(format!(
            "  check \"{}\": {}",
            user(&strings::format_count(
                crate::count_key!("new-project-copy-pages"),
                d.start().pages
            )),
            if d.pages { "on" } else { "off" }
        ));
    }
    for e in d.problem().iter().chain(&d.error) {
        lines.push(format!("  error: {e}"));
    }
    if let Some(note) = d.note().filter(|_| d.error.is_none()) {
        lines.push(format!("  note: {note}"));
    }
}

/// The lines of the Templates dialog.
fn templates_dialog_lines(d: &crate::shell::TemplatesDialog, lines: &mut Vec<String>) {
    if d.rows.is_empty() {
        lines.push(format!("  label \"{}\"", strings::text(key!("templates-none"))));
    } else {
        lines.push(format!(
            "  label \"{}\"",
            strings::text(key!("start-starts-from"))
        ));
    }
    for (i, row) in d.rows.iter().enumerate() {
        lines.push(format!(
            "  template {}{} \"{}\": \"{}\"",
            i + 1,
            if row.star { " (for new projects)" } else { "" },
            user(&row.name),
            user(&row.what)
        ));
    }
    if !d.rows.is_empty() {
        lines.push(format!(
            "  template none{} \"{}\": \"{}\"",
            if d.rows.iter().any(|r| r.star) {
                ""
            } else {
                " (for new projects)"
            },
            strings::text(key!("templates-none-row")),
            strings::text(key!("templates-none-row-what"))
        ));
        // Every row has the same actions: Edit, and its More menu (a row that cannot be opened greys Edit with the words
        // its line above says).
        let (edit, menu) = crate::dialogs::template_row_actions(1, &d.rows[0]);
        for b in std::iter::once(&edit).chain(&menu) {
            lines.push(format!("  row button \"{}\"", user(&b.label)));
        }
    }
    if let Some(note) = &d.note {
        lines.push(format!("  note \"{}\"", user(note)));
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
    let Some(offer) = model.startup_offer() else {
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
