// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! start's sections of the describe text (ADR-0035 amendment 5, decision 5): the lines of the start page, of the first-run
//! flow, of the company-standard wizard and of the start-up offer, each a read of start's lens that `describe` calls where
//! the section stood, so the order of the text cannot change.

use super::State;
use super::recent::StartsFrom;
use super::startup::StartupOffer;
use crate::actions;
use crate::describe::user;
use crate::first_run::FirstRunStep;
use crate::key;
use crate::settings::{KEYMAPS, LANGUAGES, THEMES};
use crate::shell::Mode;
use crate::shell::whole::Area;
use crate::strings;
use crate::strings::Key;
use crate::wizard::{FieldKind, Step, fields_of};

impl Area<State> {
    /// The start page (doc 16 §3.7): the recent projects by name and the ones not found, what new projects start from, the
    /// buttons by their labels, the two settings and the privacy line; no folder and no time, so a transcript is the same on
    /// every machine and day.
    pub(crate) fn start_page_lines(&self, lines: &mut Vec<String>) {
        let button = |key: Key<'_>| format!("  button \"{}\"", strings::text(key));
        let action = |id: &str| {
            let label = actions::find(id).map_or("", |a| a.label());
            format!("  button \"{label}\"")
        };
        let page = self.start_page();
        lines.push("start page".to_owned());
        lines.push(action("file.open"));
        lines.push(action("file.new"));
        for row in &page.recent {
            lines.push(format!("  recent {} \"{}\"", row.index + 1, row.name));
        }
        if page.recent.is_empty() {
            lines.push(button(key!("start-sample")));
            lines.push(button(key!("start-first-tutorial")));
            lines.push(button(key!("start-first-new")));
        }
        // The names only: a transcript holds no folder.
        for name in page.missing_names() {
            lines.push(format!("  not found \"{name}\""));
        }
        if !page.missing.is_empty() {
            lines.push(button(key!("start-recent-remove")));
        }
        match &page.starts_from {
            StartsFrom::Template { name, .. } => {
                lines.push(format!("  starts from \"{name}\""));
                lines.push(button(key!("templates-edit")));
            }
            StartsFrom::Missing { name } => {
                lines.push(format!("  starts from \"{name}\" not found"));
            }
            StartsFrom::NoneChosen => lines.push("  starts from none".to_owned()),
            StartsFrom::NoneYet => {
                lines.push("  starts from none".to_owned());
                lines.push(button(key!("start-template-make")));
            }
        }
        lines.push(action("templates.open"));
        lines.push(button(key!("start-sample")));
        lines.push(button(key!("start-tutorials")));
        lines.push(button(key!("start-import-qet")));
        lines.push(action("parts.open"));
        let settings = self.settings();
        lines.push(format!(
            "  quick \"{}\": \"{}\" (options: {})",
            strings::text(key!("start-quick-language")),
            quick_label("language", &settings.language),
            quoted_list(LANGUAGES.iter().map(|l| quick_label("language", l)))
        ));
        lines.push(format!(
            "  quick \"{}\": \"{}\" (options: {})",
            strings::text(key!("start-quick-keymap")),
            quick_label("keymap", &settings.keymap),
            quoted_list(KEYMAPS.iter().map(|k| quick_label("keymap", k)))
        ));
        // This version has no update check, whatever the stored setting says.
        let privacy = strings::text(key!("start-update-check"));
        lines.push(format!("  label \"{privacy}\""));
    }

    pub(crate) fn first_run_lines(&self, lines: &mut Vec<String>) {
        let Some(run) = self.first_run() else { return };
        let s = self.settings();
        lines.push(format!(
            "first run \"{}\": step {} of {} \"{}\"",
            strings::text(key!("firstrun-title")),
            run.step.index() + 1,
            FirstRunStep::ALL.len(),
            strings::text(run.step.title_key())
        ));
        let text_key = match run.step {
            FirstRunStep::Language => key!("firstrun-text-language"),
            FirstRunStep::Origin => key!("firstrun-text-origin"),
            FirstRunStep::Privacy => key!("firstrun-text-privacy"),
            FirstRunStep::Appearance => key!("firstrun-text-appearance"),
        };
        lines.push(format!("  label \"{}\"", strings::text(text_key)));
        match run.step {
            FirstRunStep::Language => lines.push(format!(
                "  choice \"{}\": \"{}\"",
                strings::text(key!("firstrun-step-language")),
                quick_label("language", &s.language)
            )),
            FirstRunStep::Origin => lines.push(format!(
                "  choice \"{}\": \"{}\"",
                strings::text(key!("firstrun-step-origin")),
                if s.comes_from.is_empty() {
                    "-".to_owned()
                } else {
                    quick_label("origin", &s.comes_from)
                }
            )),
            FirstRunStep::Privacy => {
                lines.push(format!(
                    "  button \"{}\"",
                    strings::text(key!("about-privacy-button"))
                ));
            }
            FirstRunStep::Appearance => {
                lines.push(format!(
                    "  choice \"{}\": \"{}\" (options: {})",
                    strings::text(key!("firstrun-theme")),
                    quick_label("theme", &s.theme),
                    quoted_list(THEMES.iter().map(|t| quick_label("theme", t)))
                ));
                lines.push(format!(
                    "  choice \"{}\": {}%",
                    strings::text(key!("firstrun-scale")),
                    (s.ui_scale * 100.0).round()
                ));
            }
        }
        for (key, _) in crate::first_run::footer(run.step) {
            lines.push(format!("  button \"{}\"", strings::text(key)));
        }
    }

    pub(crate) fn wizard_lines(&self, lines: &mut Vec<String>) {
        let Some(w) = self.wizard() else { return };
        let step = w.step();
        lines.push(format!(
            "wizard \"{}\": step {} of {} \"{}\" (#{})",
            strings::text(key!("wizard-title")),
            step.index() + 1,
            Step::ALL.len(),
            strings::text(step.title_key()),
            step.number()
        ));
        lines.push(format!("  label \"{}\"", strings::text(step.hint_key())));
        lines.push(format!("  label \"{}\"", strings::text(step.later_key())));
        if step == Step::Review {
            // The name and the folder as form rows (the folder by its name: paths never), then the choices by step.
            lines.push(format!(
                "  field \"{}\": \"{}\"",
                strings::text(key!("form-name")),
                self.wizard_name().unwrap_or_default()
            ));
            if w.finished_dir().is_none()
                && let Some(folder) = self.wizard_folder()
            {
                lines.push(format!(
                    "  field \"{}\": \"{}\"",
                    strings::text(key!("new-project-folder")),
                    folder
                        .file_name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_default()
                ));
                lines.push(format!(
                    "  button \"{}\"",
                    strings::text(key!("new-project-browse"))
                ));
            }
            let mut shown = None;
            for line in w.review(self.mode() == Mode::Gui) {
                if shown != Some(line.step) {
                    shown = Some(line.step);
                    lines.push(format!(
                        "  step {} \"{}\" button \"{}\"",
                        line.step.number(),
                        strings::text(line.step.title_key()),
                        strings::text(key!("wizard-review-change"))
                    ));
                }
                lines.push(format!(
                    "  review \"{}\": \"{}\" {}",
                    line.label,
                    line.value,
                    if line.written { "written" } else { "kept" }
                ));
            }
            lines.push(format!(
                "  check \"{}\": {}",
                strings::text(key!("wizard-use-for-new")),
                if w.use_for_new() { "on" } else { "off" }
            ));
        } else {
            for f in fields_of(step) {
                let label = strings::text(f.label_key);
                match f.kind {
                    FieldKind::Choice(choices) => {
                        let options = choices.iter().map(|c| {
                            strings::text(Key::run_time(&format!("choice-{}-{c}", f.key))).to_owned()
                        });
                        lines.push(format!(
                            "  choice \"{label}\": \"{}\" (options: {})",
                            w.draft().display_value(f),
                            quoted_list(options)
                        ));
                    }
                    FieldKind::Text | FieldKind::Multiline => {
                        lines.push(format!("  field \"{label}\": \"{}\"", w.draft().display_value(f)));
                    }
                }
            }
            for line in w.example(None) {
                lines.push(format!("  example \"{}\"", line.trim_start()));
            }
        }
        if let Some(error) = w.error() {
            lines.push(format!("  error: {error}"));
        }
        let preview = match w.preview_content() {
            Ok(_) => "ready".to_owned(),
            Err(why) => format!("unavailable \"{why}\""),
        };
        lines.push(format!(
            "  preview \"{}\": {preview}",
            strings::text(if w.preview_is_cover() {
                key!("wizard-preview-cover")
            } else {
                key!("wizard-preview-page")
            })
        ));
        if w.finished_dir().is_some() {
            // The template is written; what is left is Close.
            lines.push(format!("  button \"{}\"", strings::text(key!("wizard-close"))));
            return;
        }
        // Close with answers in it asks what becomes of them.
        if w.closing() {
            lines.push(format!("  label \"{}\"", strings::text(key!("wizard-closing"))));
            for key in [
                key!("wizard-cancel"),
                key!("wizard-closing-stay"),
                key!("wizard-closing-discard"),
            ] {
                lines.push(format!("  button \"{}\"", strings::text(key)));
            }
            return;
        }
        if step != Step::Company {
            lines.push(format!("  button \"{}\"", strings::text(key!("wizard-back"))));
        }
        if step == Step::Review {
            lines.push(format!("  button \"{}\"", strings::text(key!("wizard-create"))));
        } else {
            lines.push(format!("  button \"{}\"", strings::text(key!("wizard-next"))));
        }
        lines.push(format!("  button \"{}\"", strings::text(key!("wizard-reset"))));
        lines.push(format!("  button \"{}\"", strings::text(key!("wizard-cancel"))));
    }

    /// The start-up offer's lines: its title, the crash line, one row per project, the refusal of the last
    /// answer and the buttons, as the window's dialog shows them.
    pub(crate) fn startup_lines(&self, lines: &mut Vec<String>) {
        let Some(offer) = self.startup_offer() else {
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
                user(&StartupOffer::project_row(p)),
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
}

/// `"a" | "b"`: the options of a choice, each quoted as user text.
fn quoted_list(items: impl Iterator<Item = String>) -> String {
    items.map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(" | ")
}

fn quick_label(prefix: &str, value: &str) -> String {
    strings::text(Key::run_time(&format!("{prefix}-{value}"))).to_owned()
}
