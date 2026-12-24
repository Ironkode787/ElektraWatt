// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! outputs' dialogs (ADR-0035 amendment 5, decision 4): the dialogs outputs alone opens, held by `Dialog::Outputs`, with
//! what the whole's matches read of each: its specification (`dialogs::spec`), its describe lines and its help topic.

use serde_json::json;

use super::State;
use super::labels::{LabelsDialog, Which};
use super::package::PackageDialog;
use super::print::{PageChoice, PrintBuild, PrintDialog, PrintRange};
use super::rework::{Against, ReworkDialog};
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, cancel, close, small};
use crate::help::action_topic;
use crate::key;
use crate::shell::whole::Area;
use crate::strings;

/// A dialog that outputs alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum OutputsDialog {
    /// Output ▸ Workshop ▸ Rework list… (`rework.show`): what it compares with, the work in one line, the rows;
    /// Export… and Close.
    Rework(Box<ReworkDialog>),
    /// Output ▸ Workshop ▸ Labels… (`labels.show`): which labels, the files with their ticks, the label file's profile
    /// with Change…, the labels that do not fit; Export and Close.
    Labels(Box<LabelsDialog>),
    /// Output ▸ Workshop ▸ Package… (`package.export`): what goes in, what stood in the release check, the revision,
    /// Without personal data and the file; Write (draft) package and Cancel.
    Package(Box<PackageDialog>),
    /// Output ▸ Print…: the print pre-dialog, its options beside the preview of the print
    /// set, which builds as a job; Print… and Open in PDF viewer hand the built set to the window's platform.
    Print(Box<PrintDialog>),
    /// Output ▸ Export PDF…: which pages, the Range of Print… ([`PageChoice`]), with Export…, which
    /// asks for the file.
    ExportPdf(Box<PageChoice>),
}

impl OutputsDialog {
    /// The help topic of the dialog (`help::dialog_topic`).
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            // Rework list…: its button's section of the command bar page.
            OutputsDialog::Rework(_) => action_topic("rework.show").unwrap_or("dialog-form"),
            // Labels…: its button's section of the command bar page.
            OutputsDialog::Labels(_) => action_topic("labels.show").unwrap_or("dialog-form"),
            // Package…: its button's section of the command bar page.
            OutputsDialog::Package(_) => action_topic("package.export").unwrap_or("dialog-form"),
            OutputsDialog::Print(_) => "dialog-print",
            // Export PDF's choice of pages: the export's own section.
            OutputsDialog::ExportPdf(_) => action_topic("file.export_pdf").unwrap_or("dialog-print"),
        }
    }
}

impl Area<State> {
    /// The specification of outputs' dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &OutputsDialog) -> DialogSpec {
        match dialog {
            OutputsDialog::Rework(d) => rework_spec(d),
            OutputsDialog::Labels(d) => labels_spec(d),
            OutputsDialog::Package(d) => package_spec(d),
            // Print… the Primary (Enter), Open in PDF viewer and Cancel; both print
            // buttons disabled, with the reason, until the set is built.
            OutputsDialog::Print(_) => print_spec(self),
            OutputsDialog::ExportPdf(c) => export_pdf_spec(c),
        }
    }

    /// The describe text's lines of outputs' dialog `dialog` after its title, its specification `spec`.
    pub(crate) fn dialog_lines(&self, dialog: &OutputsDialog, spec: &DialogSpec, lines: &mut Vec<String>) {
        match dialog {
            // Rework list…: what it compares with, the work, the headings and the rows, or why there is no list.
            OutputsDialog::Rework(d) => rework_dialog_lines(d, lines),
            // Package…: each member with its tick, what it holds and its form, what it lacks; the check's line and its
            // findings (a shown one with its records); the revision; Without personal data; the file.
            OutputsDialog::Package(d) => {
                for r in &d.rows {
                    let tick = if r.on { "[x]" } else { "[ ]" };
                    lines.push(format!(
                        "  member {tick} {} \"{}\" \"{}\" \"{}\"",
                        r.member.key(),
                        r.words,
                        r.holds,
                        r.form
                    ));
                    // Each with its way: Edit part… at a part's field (`parts.open`), else Workshop stock… (`parts.stock`).
                    for lack in &r.lacks {
                        let at = lack.action.1["field"]
                            .as_str()
                            .map(|f| format!(" at {f}"))
                            .unwrap_or_default();
                        lines.push(format!(
                            "    lacks \"{}\" offers {}{at}",
                            lack.text, lack.action.0
                        ));
                    }
                }
                lines.push(format!("  check \"{}\"", d.ready));
                for f in &d.findings {
                    lines.push(format!(
                        "  finding {} {} \"{}\"",
                        f.rule,
                        f.severity.name(),
                        f.message()
                    ));
                    if f.shown {
                        lines.push(format!("    shows \"{}\"", f.targets.join(", ")));
                    }
                }
                for l in &d.lengths {
                    lines.push(format!("  length \"{l}\""));
                }
                lines.push(format!("  revision \"{}\"", d.revision.0));
                let personal = if d.personal { "[x]" } else { "[ ]" };
                lines.push(format!("  personal {personal}"));
                lines.push(format!("  file \"{}\"", user(&d.file_name())));
                for line in &spec.body {
                    lines.push(format!("  label \"{line}\""));
                }
            }
            // Labels…: which labels, the label file's profile, each file with its tick and count, or why there is none.
            OutputsDialog::Labels(d) => {
                let which = match &d.which {
                    Which::All => "all".to_owned(),
                    Which::Release(i) => {
                        format!(
                            "since \"{}\"",
                            d.releases.get(*i).map(|(r, _)| r.label.as_str()).unwrap_or("")
                        )
                    }
                    Which::File(_) => "since archive file".to_owned(),
                };
                lines.push(format!("  labels {which}"));
                if let Some(note) = d.since_note.as_ref().and_then(strings::Kept::words) {
                    lines.push(format!("  note \"{note}\""));
                }
                lines.push(format!("  profile \"{}\"", d.profile));
                match &d.files {
                    Ok(files) => {
                        for f in files {
                            lines.push(format!(
                                "  file {} \"{}\" \"{}\" {} \"{}\"",
                                if f.on { "[x]" } else { "[ ]" },
                                f.set,
                                f.marker_part,
                                f.count,
                                f.name
                            ));
                        }
                        for (file, groups) in d.printed() {
                            lines.push(format!("  prints \"{file}\""));
                            for (why, labels) in groups {
                                if !why.is_empty() {
                                    lines.push(format!("    why \"{why}\""));
                                }
                                for l in labels {
                                    lines.push(format!("    label \"{l}\""));
                                }
                            }
                        }
                        if !d.misfits.is_empty() {
                            lines.push(format!("  misfits {}", d.misfits.len()));
                        }
                        if d.show_misfits {
                            for m in &d.misfits {
                                lines.push(format!("  misfit \"{m}\""));
                            }
                        }
                    }
                    Err(why) => lines.push(format!("  why \"{why}\"")),
                }
            }
            // The options, then the preview: its page and stamp, the progress, the empty state or the
            // failure.
            OutputsDialog::Print(d) => print_lines(self, d, lines),
            OutputsDialog::ExportPdf(c) => choice_lines(c, lines),
        }
    }
}

/// Rework list…: Export… (greyed while there is no list) and Close; what it compares with, the work and the rows are
/// the dialog's own.
fn rework_spec(d: &ReworkDialog) -> DialogSpec {
    let export = DialogButton {
        disabled: d.list.as_ref().err().cloned(),
        ..DialogButton::new(
            key!("rework-export"),
            DialogAnswer::Action("rework.export", json!({})),
        )
    };
    DialogSpec {
        form: true,
        view: true,
        secondary: vec![close()],
        ..small(strings::text(key!("rework-title")).to_owned(), Vec::new(), export)
    }
}

/// Labels…: Export the ticked files (greyed without one, with why), and Close.
fn labels_spec(d: &LabelsDialog) -> DialogSpec {
    let none = !d.files.as_ref().is_ok_and(|f| f.iter().any(|f| f.on));
    let export = DialogButton {
        disabled: match &d.files {
            Err(why) => Some(why.clone()),
            Ok(_) if none => Some(strings::text(key!("reason-labels-none")).to_owned()),
            Ok(_) => None,
        },
        ..DialogButton::new(
            key!("labels-export"),
            DialogAnswer::Action("labels.write", json!({})),
        )
    };
    DialogSpec {
        form: true,
        view: true,
        secondary: vec![close()],
        ..small(strings::text(key!("labels-title")).to_owned(), Vec::new(), export)
    }
}

/// Package…: Write draft package (a draft) or Write package (a release), greyed with why while an error of the release
/// check stands in a released revision; Replace once the file exists; Cancel. The panes are the dialog's own.
fn package_spec(d: &PackageDialog) -> DialogSpec {
    let (label, params) = if d.asks_replace {
        (key!("package-replace"), d.export_params(true))
    } else if d.draft {
        (key!("package-write-draft"), d.export_params(false))
    } else {
        (key!("package-write"), d.export_params(false))
    };
    let write = DialogButton {
        disabled: d.refused.clone(),
        ..DialogButton::new(label, DialogAnswer::Action("package.export", params))
    };
    // The rework list among the files where the package offers it (a release behind the project).
    let rework = d
        .rows
        .iter()
        .any(|r| r.member == ew_api::PackageMember::Rework && r.content);
    let text = if rework {
        key!("package-text-rework")
    } else {
        key!("package-text")
    };
    let mut body = vec![strings::text(text).to_owned()];
    if d.asks_replace {
        body.push(strings::format(key!("package-exists"), &[&d.file_name()]));
    }
    DialogSpec {
        form: true,
        view: true,
        secondary: vec![cancel()],
        ..small(strings::text(key!("package-title")).to_owned(), body, write)
    }
}

/// Print: a form with Print…, Open in PDF viewer and Cancel.
fn print_spec(model: &Area<State>) -> DialogSpec {
    let reason = model.print_disabled_reason();
    let mut print = DialogButton::new(
        key!("print-button"),
        DialogAnswer::Action("print.send", json!({ "via": "printer" })),
    );
    let mut viewer = DialogButton::new(
        key!("print-viewer-button"),
        DialogAnswer::Action("print.send", json!({ "via": "viewer" })),
    );
    print.disabled.clone_from(&reason);
    viewer.disabled = reason;
    DialogSpec {
        secondary: vec![viewer, cancel()],
        form: true,
        view: true,
        ..small(strings::text(key!("print-title")).to_owned(), Vec::new(), print)
    }
}

/// Export PDF: the choice of pages ([`PageChoice`]), with Export… (the export of the
/// pages chosen, which asks for the file; disabled while none is) and Cancel.
fn export_pdf_spec(c: &PageChoice) -> DialogSpec {
    let mut export = DialogButton::new(
        key!("export-pdf-button"),
        DialogAnswer::Action("file.export_pdf", c.params()),
    );
    if c.selection().is_none() {
        export.disabled = Some(strings::text(key!("reason-print-no-pages")).to_owned());
    }
    DialogSpec {
        secondary: vec![cancel()],
        form: true,
        view: true,
        ..small(
            strings::text(key!("prompt-export-title")).to_owned(),
            Vec::new(),
            export,
        )
    }
}

/// The lines of the Rework list… dialog.
fn rework_dialog_lines(d: &ReworkDialog, lines: &mut Vec<String>) {
    let against = match &d.against {
        Against::Nothing => String::new(),
        Against::Release(i) => d.releases.get(*i).map(|(_, w)| user(w)).unwrap_or_default(),
        Against::File(path) => user(
            &path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
    };
    lines.push(format!(
        "  field \"{}\": \"{against}\"",
        strings::text(key!("rework-compare-with"))
    ));
    match &d.list {
        Ok(list) => {
            if !list.nothing.is_empty() {
                lines.push(format!("  label \"{}\"", user(&list.nothing)));
            }
            for (step, counts) in &list.work {
                lines.push(format!("  label \"{}\": \"{}\"", user(step), user(counts)));
            }
            if !list.rows.is_empty() {
                lines.push(format!("  header \"{}\"", user(&list.header.join("\" \""))));
            }
            for row in &list.rows {
                if row.heading {
                    lines.push(format!("  heading \"{}\"", user(&row.cells.join(""))));
                    continue;
                }
                lines.push(format!("  row \"{}\"", user(&row.cells.join("\" \""))));
                if !row.because.is_empty() {
                    lines.push(format!(
                        "    label \"{}\"",
                        user(&strings::format(key!("rework-because-line"), &[&row.because]))
                    ));
                }
            }
            lines.push(format!("  label \"{}\"", user(&list.not_listed)));
        }
        Err(why) => lines.push(format!("  note \"{}\"", user(why))),
    }
}

/// The lines of a choice of pages (Print…'s and Export PDF's): `range`, the selected pages, the section rows or the
/// Pages field with its refusal.
fn choice_lines(c: &PageChoice, lines: &mut Vec<String>) {
    lines.push(format!(
        "  field \"{}\": \"{}\"",
        strings::text(key!("print-range")),
        strings::text(c.range.label_key())
    ));
    if c.range == PrintRange::Selected {
        lines.push(format!("  pages \"{}\"", user(&c.selected.join(", "))));
    }
    if c.range == PrintRange::Sections {
        for s in &c.sections {
            let tick = if s.ticked { "ticked" } else { "not ticked" };
            lines.push(format!("  check \"{}\" {tick}", user(&s.label())));
        }
    }
    if c.range == PrintRange::Pages {
        lines.push(format!(
            "  field \"{}\": \"{}\"",
            strings::text(key!("print-range-pages")),
            user(&c.pages)
        ));
        if let Some(e) = c.pages_error.as_ref().and_then(strings::Kept::words) {
            lines.push(format!("  error: {}", user(&e)));
        }
    }
}

/// The print pre-dialog's lines: its choice of pages, `paper`, the two check boxes, then the preview.
fn print_lines(model: &Area<State>, d: &PrintDialog, lines: &mut Vec<String>) {
    choice_lines(&d.choice, lines);
    lines.push(format!(
        "  field \"{}\": \"{}\"",
        strings::text(key!("print-paper")),
        PrintDialog::paper_text(d.paper)
    ));
    for (key, on) in [(key!("print-fit"), d.fit), (key!("print-mono"), d.monochrome)] {
        let tick = if on { "ticked" } else { "not ticked" };
        lines.push(format!("  check \"{}\" {tick}", strings::text(key)));
    }
    match &d.build {
        PrintBuild::Built { .. } => {
            if let (Some(set), Some(caption)) = (model.print_set(), model.print_page_text()) {
                let folio = set.pages.get(d.page).map_or("", |p| p.label.as_str());
                let mut line = format!("  preview \"{caption}\" page {}", user(folio));
                if let Some(Some(stamp)) = set.stamps.get(d.page) {
                    line.push_str(&format!(" stamp \"{stamp}\""));
                }
                lines.push(line);
            }
        }
        PrintBuild::Building => {
            let text = model.print_progress_text().unwrap_or_default();
            lines.push(format!(
                "  preview {} \"{text}\"",
                crate::jobs::JobKind::Print.word()
            ));
        }
        PrintBuild::Empty => lines.push(format!(
            "  preview \"{}\" \"{}\"",
            strings::text(key!("print-empty-title")),
            strings::text(key!("print-empty-text"))
        )),
        PrintBuild::Failed(cause) => lines.push(format!(
            "  preview error: {}",
            user(&strings::format(key!("print-failed"), &[&strings::render(cause)]))
        )),
    }
}
