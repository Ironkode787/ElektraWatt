// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! First run, the company-standard wizard, the quick switches and F1.
//!
//! The first-run flow and the wizard are screens of their own: start's state holds them and the actions
//! `first_run.*` and `wizard.*` change it, so the headless mode drives them like the window does. Their answers go
//! into the settings (first run) or the draft file and, at the end, the basic project (wizard). Nothing here
//! opens a connection.

use std::path::{Path, PathBuf};

use ew_api::{AnyCommand, NewProjectKind, ProjectTemplate, Session};
use serde_json::{Map, Value, json};

use super::State;
use crate::first_run::{self, FirstRun, FirstRunStep};
use crate::help;
use crate::key;
use crate::notifications::NoteTone;
use crate::settings::{CANVAS_BACKENDS, DENSITIES, KEYMAPS, ORIGINS, THEMES};
use crate::shell::jobs::encode_path;
use crate::shell::typed::Field;
use crate::shell::whole::Area;
use crate::shell::{DocRequest, Mode, Outcome, Prompt, dir_name, failed, open_error_text, string_param};
use crate::strings;
use crate::wizard::{
    CHECK_SCHEME_FIELD, DRAFT_FILE, Draft, LOGO_FIELD, NAME_FIELD, Step, USE_FOR_NEW_FIELD, Wizard,
    run_commands,
};
use ew_api::commands::Command as _;
use ew_api::commands::SetCheckSchemes;

/// The first-run flow, the start-up offer and the company-standard wizard of the shell.
#[derive(Default)]
pub(in crate::shell::start) struct OnboardingState {
    /// The first-run flow, while it is open.
    pub(in crate::shell::start) first_run: Option<FirstRun>,
    /// The start-up offer: leftover journals and the crash log of an earlier session.
    pub(in crate::shell::start) startup: Option<super::startup::StartupOffer>,
    /// The log folder `startup.open_log_folder` asks the window to open: its `file://` URL and the folder.
    pub(in crate::shell::start) folder_request: Option<(String, PathBuf)>,
    /// The company-standard wizard, while it is open.
    pub(in crate::shell::start) wizard: Option<Wizard>,
}

/// Whether `field` is one of the wizard's.
fn in_wizard(field: &Field) -> bool {
    matches!(field, Field::WizardText { .. } | Field::WizardColour { .. })
}

impl Area<State> {
    // -----------------------------------------------------------------------------------------------------------
    // Settings and help

    /// Sets one quick-switch setting; the reason of a failure is an [`Outcome`].
    fn apply_setting(&mut self, key: &str, value: &Value) -> Result<(), Outcome> {
        let text = value.as_str();
        // A value that is not one of the choices names them (doc 16a §8 item 5).
        let choice = |choices: &[&str]| {
            text.filter(|t| choices.contains(t))
                .map(str::to_owned)
                .ok_or_else(|| {
                    let given = text.map_or_else(|| value.to_string(), str::to_owned);
                    failed(key!("error-not-one-of"), &[&given, &choices.join(", ")])
                })
        };
        match key {
            // The languages View ▸ Language offers; the texts follow at once.
            "language" => {
                let tags: Vec<&str> = strings::languages().into_iter().map(|(tag, _)| tag).collect();
                let language = choice(&tags)?;
                // A toast keeps the words of its language, so a switch takes the toasts on show off the
                // screen (the log keeps them).
                if language != self.settings.language {
                    self.notes.clear_visible();
                }
                self.settings.language = language;
                strings::set_locale(&self.settings.language);
                self.refetch_for_language();
                // The Parts list, read in the window's language (a part's description), is read again.
                if self.parts_place.is_some() {
                    self.parts_refresh();
                }
                self.reword_banners();
                // The Place tool's label in the new language at once, not at the pointer's next move.
                let relabelled = self.with_tool(|t, cx| {
                    t.as_any_mut()
                        .and_then(|a| a.downcast_mut::<crate::tools::PlaceTool>())
                        .and_then(|p| p.relabel(cx))
                });
                if let Some(Some(crate::tools::ToolOutput::Transient(o))) = relabelled {
                    self.tools.overlay = o;
                }
            }
            "keymap" => self.settings.keymap = choice(&KEYMAPS)?,
            "theme" => self.settings.theme = choice(&THEMES)?,
            "density" => self.settings.density = choice(&DENSITIES)?,
            "canvas_backend" => self.settings.canvas_backend = choice(&CANVAS_BACKENDS)?,
            "comes_from" => {
                self.settings.comes_from = match text {
                    Some("") => String::new(),
                    _ => choice(&ORIGINS)?,
                }
            }
            // The template new projects start from; a folder not in the list joins it.
            "basic_project" => {
                self.settings.basic_project = match value {
                    Value::Null => None,
                    Value::String(s) if s.is_empty() => None,
                    Value::String(s) => {
                        self.settings.add_template(s, None);
                        Some(s.clone())
                    }
                    _ => return Err(failed(key!("error-bad-param"), &["value"])),
                }
            }
            _ => return Err(failed(key!("error-bad-param"), &["key"])),
        }
        self.save_settings();
        Ok(())
    }

    /// The command bar's active tab: without a project, Project in place of a tab that needs one (the start page's
    /// bar shows what can be done there); the chosen tab comes back with a project.
    pub fn command_tab(&self) -> crate::command_bar::Tab {
        if crate::command_bar::tab_reason(self, self.chrome.tab).is_some() {
            crate::command_bar::Tab::Project
        } else {
            self.chrome.tab
        }
    }

    /// Whether the command bar is collapsed to its tab row: the person's choice, and always on a screen with no
    /// project (the start page, the first run, the wizard); the choice comes back with a project.
    pub fn command_bar_collapsed(&self) -> bool {
        self.chrome.bar_collapsed || self.bar_without_project()
    }

    /// Whether the screen has no project to show commands for (the start page, the first run, the wizard): the
    /// command bar is its tab row there, whatever the person chose (doc 16a §5.2).
    pub(crate) fn bar_without_project(&self) -> bool {
        matches!(
            self.screen(),
            crate::shell::Screen::Start | crate::shell::Screen::FirstRun | crate::shell::Screen::Wizard
        )
    }

    /// `view.command_tab { tab }`: shows the tab's groups in the command bar; an unknown tab is refused with
    /// `error-bad-param`.
    pub(crate) fn act_command_tab(&mut self, p: &Map<String, Value>) -> Outcome {
        match string_param(p, "tab") {
            Err(e) => e,
            Ok(None) => failed(key!("error-missing-param"), &["tab"]),
            Ok(Some(word)) => match crate::command_bar::Tab::from_word(word) {
                Some(tab) => {
                    self.chrome.tab = tab;
                    Outcome::Done
                }
                None => failed(key!("error-bad-param"), &["tab"]),
            },
        }
    }

    /// `view.command_bar { collapsed? }`: collapses the command bar to its tab row or restores it; without the
    /// parameter it toggles (Ctrl+F1, a double-click on a tab).
    pub(crate) fn act_command_bar(&mut self, p: &Map<String, Value>) -> Outcome {
        self.chrome.bar_collapsed = match p.get("collapsed") {
            None => !self.chrome.bar_collapsed,
            Some(Value::Bool(b)) => *b,
            Some(_) => return failed(key!("error-bad-param"), &["collapsed"]),
        };
        Outcome::Done
    }

    /// `view.theme { value }` and `view.density { value }`: the setting `key` from the `value`
    /// parameter; an unknown value is refused with `error-bad-param`.
    pub(crate) fn act_view_setting(&mut self, key: &str, p: &Map<String, Value>) -> Outcome {
        let Some(value) = p.get("value") else {
            return failed(key!("error-missing-param"), &["value"]);
        };
        match self.apply_setting(key, value) {
            Ok(()) => Outcome::Done,
            Err(e) => e,
        }
    }

    pub(crate) fn act_settings_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let key = match string_param(p, "key") {
            Err(e) => return e,
            Ok(Some(k)) => k.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["key"]),
        };
        let Some(value) = p.get("value") else {
            return failed(key!("error-missing-param"), &["value"]);
        };
        match self.apply_setting(&key, value) {
            Ok(()) => Outcome::Done,
            Err(e) => e,
        }
    }

    /// Asks the window to open the documentation page of `topic`.
    pub(in crate::shell) fn request_doc(&mut self, topic: &str) {
        let Some(anchor) = help::anchor(topic).or_else(|| help::anchor("home")) else {
            return;
        };
        self.request_doc_target(help::html_target(&anchor));
    }

    /// Asks the window to open `target`, a page of the built book (`how-to/x.html#fragment`): in a Dutch window the
    /// Dutch book's page (`<docs_dir>/nl/<target>`) when the book has it, else the English one.
    pub(in crate::shell) fn request_doc_target(&mut self, target: String) {
        let (page, url) = self
            .config
            .resources
            .docs_dir
            .as_deref()
            .filter(|d| d.is_dir())
            .map(|d| {
                let page = target.split_once('#').map_or(target.as_str(), |(page, _)| page);
                let nl = d.join("nl");
                if strings::locale() == "nl" && nl.join(page).is_file() {
                    (format!("nl/{page}"), file_url(&nl, &target))
                } else {
                    (page.to_owned(), file_url(d, &target))
                }
            })
            .unzip();
        self.state_mut().last_help = Some(target.clone());
        self.state_mut().doc_request = Some(DocRequest { target, url, page });
    }

    /// The documentation page F1 asked for, taken once by the window.
    pub fn take_doc_request(&mut self) -> Option<DocRequest> {
        self.state_mut().doc_request.take()
    }

    /// The documentation page F1 asked for while the window has not taken it (the headless mode never does).
    pub fn doc_request(&self) -> Option<&DocRequest> {
        self.state().doc_request.as_ref()
    }

    /// The target of the last documentation request (`how-to/application-window.html#start-page`).
    pub fn last_help(&self) -> Option<&str> {
        self.state().last_help.as_deref()
    }

    /// Names the guide page `file` in a toast, where a run without a browser answers a guide link (the offscreen visual
    /// driver: `book/how-to/plc-workspace.html`).
    pub fn note_guide_page(&mut self, file: &str) {
        self.notify_with(strings::format(key!("toast-guide-page"), &[file]), "help", false);
    }

    pub(crate) fn act_documentation(&mut self, p: &Map<String, Value>) -> Outcome {
        let topic = match string_param(p, "topic") {
            Err(e) => return e,
            Ok(Some(t)) if help::anchor(t).is_some() => t.to_owned(),
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["topic"]),
            // F1 with the pointer on nothing the window names, and Help ▸ What is this?: the focus, the selection,
            // the tool, the screen (a finding's row of the Messages pane its rule's page).
            Ok(None) => crate::help::context_topic(self),
        };
        self.request_doc(&topic);
        Outcome::Done
    }

    /// `help.guide {guide}` (Help ▸ Guides, F5): the page of a how-to guide of the book's table of contents.
    pub(crate) fn act_help_guide(&mut self, p: &Map<String, Value>) -> Outcome {
        match string_param(p, "guide") {
            Err(e) => e,
            Ok(None) => failed(key!("error-missing-param"), &["guide"]),
            Ok(Some(g)) if crate::actions::guides().any(|(name, _)| name == g) => {
                self.request_doc_target(format!("how-to/{g}.html"));
                Outcome::Done
            }
            Ok(Some(_)) => failed(key!("error-bad-param"), &["guide"]),
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // First run

    /// The first-run flow, while it is open.
    pub fn first_run(&self) -> Option<&FirstRun> {
        self.state().onboarding.first_run.as_ref()
    }

    /// Opens the first-run flow when it has never been finished or skipped (the window calls this at start; the
    /// headless mode never does).
    pub fn start_first_run_if_needed(&mut self) {
        if !self.settings.first_run_done && self.state().onboarding.first_run.is_none() {
            self.state_mut().onboarding.first_run = Some(FirstRun {
                step: FirstRunStep::Language,
            });
        }
    }

    pub(crate) fn act_first_run_open(&mut self, p: &Map<String, Value>) -> Outcome {
        let step = match string_param(p, "step") {
            Err(e) => return e,
            Ok(None) => FirstRunStep::Language,
            Ok(Some(name)) => match ["language", "origin", "privacy", "appearance"]
                .iter()
                .position(|n| *n == name)
                .and_then(FirstRunStep::from_index)
            {
                Some(s) => s,
                None => return failed(key!("error-bad-param"), &["step"]),
            },
        };
        self.palette = None;
        self.dialog = None;
        self.state_mut().onboarding.first_run = Some(FirstRun { step });
        Outcome::Done
    }

    pub(crate) fn act_first_run_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let field = match string_param(p, "field") {
            Err(e) => return e,
            Ok(Some(f)) => f.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["field"]),
        };
        let Some(value) = p.get("value") else {
            return failed(key!("error-missing-param"), &["value"]);
        };
        if field == "ui_scale" {
            return self.dispatch("view.ui_scale", &serde_json::json!({ "scale": value }));
        }
        if let Err(e) = self.apply_setting(&field, value) {
            return e;
        }
        if field == "comes_from" {
            // Step 2 sets the keymap preset (doc 16 section 9.1).
            self.settings.keymap = first_run::keymap_for_origin(&self.settings.comes_from).to_owned();
            self.save_settings();
        }
        Outcome::Done
    }

    pub(crate) fn act_first_run_step(&mut self, delta: isize) -> Outcome {
        if let Some(run) = &mut self.state_mut().onboarding.first_run {
            let index = run.step.index().saturating_add_signed(delta);
            run.step = FirstRunStep::from_index(index).unwrap_or(run.step);
        }
        Outcome::Done
    }

    /// `first_run.finish` (Done on the last step): the flow ends on the start page, which on its first start asks what
    /// to do first (doc 16 §9.1).
    pub(crate) fn act_first_run_finish(&mut self) -> Outcome {
        self.state_mut().onboarding.first_run = None;
        self.settings.first_run_done = true;
        self.save_settings();
        Outcome::Done
    }

    // -----------------------------------------------------------------------------------------------------------
    // The company-standard wizard

    /// The company-standard wizard, while it is open.
    pub fn wizard(&self) -> Option<&Wizard> {
        self.state().onboarding.wizard.as_ref()
    }

    /// Puts the wizard away for what takes the screen instead, a project opened or made, or Parts: finished or not,
    /// its draft kept as Close keeps it.
    pub(crate) fn put_wizard_away(&mut self) {
        if self.wizard().is_none() {
            return;
        }
        self.persist_draft();
        self.state_mut().onboarding.wizard = None;
        self.forget_typed(in_wizard);
    }

    fn draft_path(&self) -> Option<PathBuf> {
        self.config.config_dir.as_ref().map(|d| d.join(DRAFT_FILE))
    }

    /// Writes the draft to the configuration directory (doc 16 section 9.2: kept until the wizard finishes).
    fn persist_draft(&mut self) {
        let (Some(path), Some(w)) = (self.draft_path(), &self.state().onboarding.wizard) else {
            return;
        };
        // A finished wizard has written its basic project and removed its draft.
        if w.finished.is_some() {
            return;
        }
        let text = w.draft.to_json(w.step);
        let failed_text = strings::keyed(key!("wizard-error-draft-write"), Vec::new());
        let written = path
            .parent()
            .map_or(Ok(()), |dir| {
                std::fs::create_dir_all(dir)?;
                crate::settings::user_only_dir(dir);
                Ok(())
            })
            .and_then(|()| crate::settings::write_user_only(&path, text.as_bytes()));
        if written.is_err()
            && let Some(w) = &mut self.state_mut().onboarding.wizard
        {
            // The wizard says so itself; it is not the settings file that failed.
            w.error = Some(failed_text.into());
        }
    }

    fn sample_for_preview(&self) -> Option<PathBuf> {
        self.config.resources.sample_dir.clone().filter(|d| d.is_dir())
    }

    /// Brings the wizard's live preview up to date with its draft and the field being typed (opens the sample project
    /// and applies the settings commands when they changed). The frame calls it before it paints; the actions that
    /// change the draft call it too, so `ui.describe` and `view.snapshot` see the current preview.
    pub fn wizard_prepare_preview(&mut self) {
        if self.state().onboarding.wizard.is_none() {
            return;
        }
        let sample = self.sample_for_preview();
        let version = self.config.app_version.clone();
        let typed = self.being_typed().and_then(|t| match &t.field {
            Field::WizardText { name } => Some((name.clone(), t.text.clone())),
            _ => None,
        });
        if let Some(w) = &mut self.state_mut().onboarding.wizard {
            let typed = typed.as_ref().map(|(name, text)| (name.as_str(), text.as_str()));
            w.ensure_preview(sample.as_deref(), &version, typed);
        }
    }

    /// The display list of the wizard's preview page.
    ///
    /// # Errors
    ///
    /// The text of why there is none (no wizard, no sample project, a refused command).
    pub fn wizard_preview_content(&self) -> Result<ew_api::output::ExportPages, String> {
        match &self.state().onboarding.wizard {
            Some(w) => w.preview_content(),
            None => Err(strings::text(key!("reason-no-wizard")).to_owned()),
        }
    }

    pub(crate) fn act_wizard_open(&mut self) -> Outcome {
        self.palette = None;
        self.dialog = None;
        let saved = self
            .draft_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| Draft::from_json(&t));
        let (mut draft, step) = saved.unwrap_or_else(|| (Draft::default(), Step::Company));
        let lost = draft.logo_lost();
        // A saved value a rule made since refuses (a numbering format): the wizard opens at its field, which shows
        // it with why it was not kept, as a value typed and refused is shown.
        let dropped = draft.take_dropped();
        let at = dropped
            .as_ref()
            .and_then(|(field, ..)| crate::wizard::field_meta(field))
            .map_or(step, |f| f.step);
        let mut wizard = Wizard::new(draft, at);
        // The steps up to the one the draft was saved at stay done.
        if step > at {
            wizard.furthest = step;
        }
        self.forget_typed(in_wizard);
        let mut held = None;
        if let Some((field, value, why)) = dropped {
            let message = strings::format(key!("wizard-notice-saved-dropped"), &[&value, &why.words()]);
            held = Some((field, value, message));
        } else if lost {
            wizard.error = Some(strings::keyed(key!("wizard-notice-logo-gone"), Vec::new()).into());
        }
        self.state_mut().onboarding.wizard = Some(wizard);
        if let Some((field, value, message)) = held
            && !self.hold_wizard_text(&field, &value, &message)
            && let Some(w) = &mut self.state_mut().onboarding.wizard
        {
            w.error = Some(strings::Kept::said(message));
        }
        self.wizard_prepare_preview();
        Outcome::Done
    }

    pub(crate) fn act_wizard_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let field = match string_param(p, "field") {
            Err(e) => return e,
            Ok(Some(f)) => f.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["field"]),
        };
        let value = match string_param(p, "value") {
            Err(e) => return e,
            Ok(Some(v)) => v.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["value"]),
        };
        let Some(w) = &mut self.state_mut().onboarding.wizard else {
            return Outcome::refused(key!("reason-no-wizard"));
        };
        if field == "preview" {
            match crate::wizard::ExamplePage::from_word(&value) {
                Some(example) => w.example = example,
                None => return failed(key!("error-bad-param"), &["value"]),
            }
            return Outcome::Done;
        }
        // The last step's name of the template: its name in the list and its folder's; empty, the name made from the
        // company's name again.
        if field == NAME_FIELD {
            let name = value.trim();
            let why = if name.is_empty() {
                None
            } else if !super::templates::folder_name_ok(name) {
                Some(strings::text(key!("new-project-bad-name")).to_owned())
            } else if self.settings.templates.iter().any(|t| t.name.trim() == name) {
                Some(strings::format(key!("templates-name-taken"), &[name]))
            } else {
                None
            };
            let Some(w) = &mut self.state_mut().onboarding.wizard else {
                return Outcome::refused(key!("reason-no-wizard"));
            };
            if w.finished.is_some() {
                return Outcome::refused(key!("reason-wizard-finished"));
            }
            if let Some(message) = why {
                w.error = Some(strings::Kept::said(message.clone()));
                return Outcome::Failed { message };
            }
            w.name = (!name.is_empty()).then(|| name.to_owned());
            w.error = None;
            return Outcome::Done;
        }
        // The last step's New projects start from this company standard: a choice of the settings, not of the
        // template.
        if field == USE_FOR_NEW_FIELD {
            match value.as_str() {
                "true" => w.use_for_new = true,
                "false" => w.use_for_new = false,
                _ => return failed(key!("error-bad-param"), &["value"]),
            }
            return Outcome::Done;
        }
        if w.finished.is_some() {
            return Outcome::refused(key!("reason-wizard-finished"));
        }
        match w.draft.set(&field, &value) {
            Ok(()) => {
                w.error = None;
                self.forget_typed(|f| matches!(f, Field::WizardText { name } if *name == field));
                self.persist_draft();
                self.wizard_prepare_preview();
                Outcome::Done
            }
            // A typed text stays in its field with why under it, and the wizard keeps to the step; a refused choice
            // is not kept (the field shows the draft's value) and the steps stay free, as its words may send the
            // person to another step. The draft keeps its value either way.
            Err(why) => {
                let message = why.words();
                w.error = None;
                if !self.hold_wizard_text(&field, &value, &message)
                    && let Some(w) = &mut self.state_mut().onboarding.wizard
                {
                    w.error = Some(strings::Kept::said(message.clone()));
                }
                self.said_at(crate::shell::said::Said::Wizard);
                Outcome::Failed { message }
            }
        }
    }

    pub(crate) fn act_wizard_set_colour_row(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(row) = p
            .get("row")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
        else {
            return failed(key!("error-missing-param"), &["row"]);
        };
        let colour = match string_param(p, "colour") {
            Err(e) => return e,
            Ok(Some(c)) => c.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["colour"]),
        };
        let Some(w) = &mut self.state_mut().onboarding.wizard else {
            return Outcome::refused(key!("reason-no-wizard"));
        };
        if w.finished.is_some() {
            return Outcome::refused(key!("reason-wizard-finished"));
        }
        match w.draft.set_colour_row(row, &colour) {
            Ok(()) => {
                w.error = None;
                self.forget_typed(|f| *f == Field::WizardColour { row });
                self.persist_draft();
                self.wizard_prepare_preview();
                Outcome::Done
            }
            Err(why) => {
                let message = why.words();
                w.error = Some(strings::Kept::said(message.clone()));
                self.said_at(crate::shell::said::Said::Wizard);
                Outcome::Failed { message }
            }
        }
    }

    pub(crate) fn act_wizard_reset_colours(&mut self, p: &Map<String, Value>) -> Outcome {
        let preset = match string_param(p, "preset") {
            Err(e) => return e,
            Ok(Some(v)) => v.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["preset"]),
        };
        let Some(w) = &mut self.state_mut().onboarding.wizard else {
            return Outcome::refused(key!("reason-no-wizard"));
        };
        if w.finished.is_some() {
            return Outcome::refused(key!("reason-wizard-finished"));
        }
        match w.draft.reset_custom_colours(&preset) {
            Ok(()) => {
                w.error = None;
                self.forget_typed(|f| matches!(f, Field::WizardColour { .. }));
                self.persist_draft();
                self.wizard_prepare_preview();
                Outcome::Done
            }
            Err(why) => {
                let message = why.words();
                w.error = Some(strings::Kept::said(message.clone()));
                self.said_at(crate::shell::said::Said::Wizard);
                Outcome::Failed { message }
            }
        }
    }

    /// Holds `text` of the wizard's field `field` as refused for `why`: the field keeps showing it with why under it.
    /// `false` for a choice, which is not kept (the field shows the draft's value).
    fn hold_wizard_text(&mut self, field: &str, text: &str, why: &str) -> bool {
        let Some(meta) = crate::wizard::field_meta(field)
            .filter(|f| !matches!(f.kind, crate::wizard::FieldKind::Choice(_)))
        else {
            return false;
        };
        let name = field.to_owned();
        self.hold_refused(
            Field::WizardText { name },
            text,
            strings::text(meta.label_key),
            why.to_owned(),
        );
        true
    }

    /// Why the wizard's field that holds a refused text did not take it.
    pub(super) fn wizard_text_refused(&self) -> Option<String> {
        let refused = self.texts_refused().find(|t| in_wizard(&t.field));
        refused.and_then(|t| t.refused.clone())
    }

    /// While a field's text is refused the wizard stays on its step, saying why under the field (a refused text was
    /// put back silently when Next followed the click that refused it).
    fn wizard_refused(&mut self) -> Option<Outcome> {
        let message = self.wizard_text_refused()?;
        self.said_at(crate::shell::said::Said::Wizard);
        Some(Outcome::Failed { message })
    }

    fn set_wizard_step(&mut self, step: Step) {
        if let Some(w) = &mut self.state_mut().onboarding.wizard {
            w.go_to(step);
            w.error = None;
        }
        self.persist_draft();
    }

    pub(crate) fn act_wizard_step(&mut self, delta: isize) -> Outcome {
        if let Some(out) = self.wizard_refused() {
            return out;
        }
        if let Some(w) = &mut self.state_mut().onboarding.wizard {
            if delta > 0 && w.step == Step::Company && w.draft.get("company_name").trim().is_empty() {
                let message = strings::text(key!("wizard-error-company-name")).to_owned();
                w.error = Some(strings::keyed(key!("wizard-error-company-name"), Vec::new()).into());
                return Outcome::Failed { message };
            }
            let index = w.step.index().saturating_add_signed(delta);
            let step = Step::from_index(index).unwrap_or(w.step);
            self.set_wizard_step(step);
        }
        Outcome::Done
    }

    pub(crate) fn act_wizard_goto(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(index) = p.get("step").and_then(Value::as_u64) else {
            return failed(key!("error-missing-param"), &["step"]);
        };
        if let Some(out) = self.wizard_refused() {
            return out;
        }
        match usize::try_from(index).ok().and_then(Step::from_index) {
            Some(step) => {
                self.set_wizard_step(step);
                Outcome::Done
            }
            None => failed(key!("error-bad-param"), &["step"]),
        }
    }

    pub(crate) fn act_wizard_reset(&mut self) -> Outcome {
        self.forget_typed(in_wizard);
        if let Some(w) = &mut self.state_mut().onboarding.wizard {
            *w = Wizard::new(Draft::default(), Step::Company);
        }
        if let Some(path) = self.draft_path() {
            let _ = std::fs::remove_file(path);
        }
        self.wizard_prepare_preview();
        Outcome::Done
    }

    /// `wizard.cancel {answer?}`: Close. In the window a wizard with answers in it first asks (the bar says the answers
    /// are kept and offers to drop them): `answer` `keep` closes and keeps the draft for the next time, `discard`
    /// closes and drops it, `stay` goes back to the wizard. A script, a finished wizard and one without answers close
    /// at once, the draft kept.
    pub(crate) fn act_wizard_cancel(&mut self, p: &Map<String, Value>) -> Outcome {
        let answer = match string_param(p, "answer") {
            Err(e) => return e,
            Ok(a) => a,
        };
        let (frame, state) = self.split();
        let Some(w) = &mut state.onboarding.wizard else {
            return Outcome::refused(key!("reason-no-wizard"));
        };
        let ask = frame.mode == Mode::Gui && w.finished.is_none() && w.has_answers();
        match answer {
            None if ask => {
                w.closing = true;
                return Outcome::Done;
            }
            None | Some("keep") => self.persist_draft(),
            Some("discard") => {
                if let Some(path) = self.draft_path() {
                    let _ = std::fs::remove_file(path);
                }
            }
            Some("stay") => {
                w.closing = false;
                return Outcome::Done;
            }
            Some(_) => return failed(key!("error-bad-param"), &["answer"]),
        }
        self.state_mut().onboarding.wizard = None;
        self.forget_typed(in_wizard);
        Outcome::Done
    }

    /// Escape on the wizard (`ui.dismiss`): its Close, which asks as Close does; Escape on that question is its Stay,
    /// as Escape cancels a question.
    pub(crate) fn dismiss_wizard(&mut self) -> Outcome {
        let closing = self
            .state()
            .onboarding
            .wizard
            .as_ref()
            .is_some_and(Wizard::closing);
        let answer = closing.then(|| ("answer".to_owned(), Value::from("stay")));
        self.act_wizard_cancel(&answer.into_iter().collect())
    }

    /// The folder the template's own folder is made in: the one chosen with Browse…, else the user's templates folder;
    /// `None` without a wizard, or without a folder chosen and a projects folder.
    pub fn wizard_folder(&self) -> Option<PathBuf> {
        let w = self.state().onboarding.wizard.as_ref()?;
        w.folder.clone().or_else(|| self.templates_dir())
    }

    /// The name of the template being made: the name typed on the last step, else the name of the folder Create makes
    /// ([`Area::wizard_target`]), else the company's name; `None` without a wizard.
    pub fn wizard_name(&self) -> Option<String> {
        let w = self.state().onboarding.wizard.as_ref()?;
        if let Some(done) = &w.finished {
            return Some(w.name.clone().unwrap_or_else(|| dir_name(done)));
        }
        w.name
            .clone()
            .or_else(|| self.wizard_target().map(|d| dir_name(&d)))
    }

    /// Where Create makes the template now: a folder of the name typed on the last step, else one named after its
    /// company (else a name in words) with a number after the name when a folder of that name holds something already,
    /// so a full folder is never a dead end; in [`Area::wizard_folder`]. `None` without a wizard, or without a
    /// folder chosen and a projects folder.
    pub fn wizard_target(&self) -> Option<PathBuf> {
        let w = self.state().onboarding.wizard.as_ref()?;
        let parent = self.wizard_folder()?;
        if let Some(name) = &w.name {
            return Some(parent.join(name));
        }
        // A character no folder name may hold becomes a dash.
        let typed: String = w
            .draft
            .get("company_name")
            .trim()
            .chars()
            .map(|c| {
                if super::templates::folder_char_ok(c) {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let typed = typed.trim_end_matches(['.', ' ']);
        let base = if super::templates::folder_name_ok(typed) {
            typed.to_owned()
        } else {
            strings::text(key!("wizard-template-default-name")).to_owned()
        };
        (1..)
            .map(|n| match n {
                1 => parent.join(&base),
                n => parent.join(format!("{base} {n}")),
            })
            .find(|dir| !super::templates::taken(dir))
    }

    /// `wizard.folder {folder?}`: Browse… beside the last step's Folder, the folder the template's own folder is made
    /// in; without `folder` the window asks for one, and a chooser that comes back with nothing changes nothing.
    pub(crate) fn act_wizard_folder(&mut self, p: &Map<String, Value>) -> Outcome {
        let folder = match string_param(p, "folder") {
            Err(e) => return e,
            Ok(None) => return self.need_path("wizard.folder", Prompt::Folder, "folder", p),
            Ok(Some(f)) => f.trim().to_owned(),
        };
        let Some(w) = &mut self.state_mut().onboarding.wizard else {
            return Outcome::refused(key!("reason-no-wizard"));
        };
        if !folder.is_empty() {
            w.folder = Some(PathBuf::from(folder));
        }
        Outcome::Done
    }

    /// `wizard.logo {path?}`: Browse… beside the logo field, a logo file (SVG, PNG or JPEG) for the company; without
    /// `path` the window asks for one. The file is read as a typed path is (`wizard.set` of the logo field).
    pub(crate) fn act_wizard_logo(&mut self, p: &Map<String, Value>) -> Outcome {
        match string_param(p, "path") {
            Err(e) => e,
            Ok(None) => self.need_path("wizard.logo", Prompt::OpenImage, "path", p),
            Ok(Some(path)) => {
                let params = json!({ "field": LOGO_FIELD, "value": path });
                self.dispatch("wizard.set", &params)
            }
        }
    }

    pub(crate) fn act_wizard_finish(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(draft) = self.state().onboarding.wizard.as_ref().map(|w| w.draft.clone()) else {
            return Outcome::refused(key!("reason-no-wizard"));
        };
        if self
            .state()
            .onboarding
            .wizard
            .as_ref()
            .is_some_and(|w| w.finished.is_some())
        {
            return Outcome::refused(key!("reason-wizard-finished"));
        }
        if let Some(out) = self.wizard_refused() {
            return out;
        }
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => PathBuf::from(dir),
            Ok(None) => match self.wizard_target() {
                Some(dir) => dir,
                None => return self.need_path("wizard.finish", Prompt::NewFolder, "dir", p),
            },
        };
        if let Some(outcome) = self.require_free_dir(&dir) {
            let (frame, state) = self.split();
            if let Some(w) = &mut state.onboarding.wizard {
                w.error = frame.banner.as_ref().map(|b| strings::Kept::said(b.text.clone()));
            }
            return outcome;
        }
        let typed = self
            .state()
            .onboarding
            .wizard
            .as_ref()
            .and_then(|w| w.name.clone());
        let name = typed.clone().unwrap_or_else(|| dir_name(&dir));
        let use_for_new = self
            .state()
            .onboarding
            .wizard
            .as_ref()
            .is_some_and(|w| w.use_for_new);
        match self.write_basic_project(&draft, &dir) {
            Ok(unstable) => {
                // The template joins the list; it is used for new projects only when the last step says so.
                let dir_text = dir.to_string_lossy().into_owned();
                self.settings.add_template(&dir_text, typed);
                if use_for_new {
                    self.settings.basic_project = Some(dir_text);
                }
                self.save_settings();
                if let Some(path) = self.draft_path() {
                    let _ = std::fs::remove_file(path);
                }
                // The wizard stays on the review step, which lists what the template holds, until it is closed.
                if let Some(w) = &mut self.state_mut().onboarding.wizard {
                    w.finished = Some(dir.clone());
                    w.step = Step::Review;
                    w.error = None;
                }
                // A success carries the success mark of a toast, not the banner's warning triangle.
                self.notify_toned(
                    strings::format(
                        if use_for_new {
                            key!("banner-wizard-done")
                        } else {
                            key!("banner-wizard-done-listed")
                        },
                        &[&name],
                    ),
                    NoteTone::Success,
                );
                // After the success, so that the format's warning is the newest toast.
                self.warn_unreleased(unstable);
                Outcome::Done
            }
            Err(message) => {
                if let Some(w) = &mut self.state_mut().onboarding.wizard {
                    w.error = Some(strings::Kept::said(message.clone()));
                }
                Outcome::Failed { message }
            }
        }
    }

    /// Builds the template of `draft` from the built-in one through model commands and writes it to `dir`; whether
    /// the manifest written is marked `unstable`. In the window the check level is part of it: `project.checks.set` is
    /// `HumanOnly` (ADR-0008 amendment 3, it decides check outcomes), and a person pressing Create is that person; a
    /// script's template keeps the draft's level out, as the command refuses it.
    fn write_basic_project(&self, draft: &Draft, dir: &Path) -> Result<bool, String> {
        let commands = draft.commands().map_err(|key| strings::text(key).to_owned())?;
        let mut session = Session::new_project(
            ProjectTemplate::Builtin,
            NewProjectKind::Basic,
            self.session_options(),
        )
        .map_err(|e| strings::format(key!("error-wizard-write"), &[&open_error_text(&e)]))?;
        run_commands(&mut session, "wizard", &commands)?;
        if self.mode == Mode::Gui {
            let cmd = AnyCommand::named::<SetCheckSchemes>(
                json!({ "release_scheme": draft.get(CHECK_SCHEME_FIELD) }),
            );
            session.execute(&cmd).map_err(|e| {
                strings::format(
                    key!("wizard-error-command"),
                    // In the window's language.
                    &[
                        SetCheckSchemes::NAME,
                        &crate::shell::tools::command_error_words(&e),
                    ],
                )
            })?;
        }
        session
            .create(dir, self.store_options())
            .map_err(|e| strings::format(key!("error-wizard-write"), &[&open_error_text(&e)]))?;
        let unstable = session.store().is_some_and(|s| s.writes_unstable());
        session.close();
        Ok(unstable)
    }
}

/// The `file://` URL of `target` (a page and heading of the book, ours and safe) below the built book `dir`.
fn file_url(dir: &Path, target: &str) -> String {
    let path = dir.to_string_lossy().replace('\\', "/");
    // A verbatim Windows path (`\\?\C:\...`, what `canonicalize` gives) is the plain one.
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    let path = encode_path(path.trim_end_matches('/'));
    if path.starts_with('/') {
        format!("file://{path}/{target}")
    } else {
        format!("file:///{path}/{target}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_are_made_for_unix_and_windows_paths() {
        assert_eq!(
            file_url(Path::new("/opt/ew/docs"), "a/b.html#c"),
            "file:///opt/ew/docs/a/b.html#c"
        );
        assert_eq!(
            file_url(Path::new("C:\\Program Files\\EW\\docs"), "x.html"),
            "file:///C:/Program%20Files/EW/docs/x.html"
        );
        assert_eq!(
            file_url(Path::new("\\\\?\\C:\\EW\\docs"), "x.html"),
            "file:///C:/EW/docs/x.html",
            "a verbatim path is the plain one"
        );
    }

    #[test]
    fn nothing_in_a_directory_name_can_leave_the_url() {
        let url = file_url(
            Path::new("/tmp/a&b^c%d \"e\" #f?g'h;i|j<k>l$m`n/\u{e9}"),
            "p.html#x",
        );
        assert_eq!(
            url,
            "file:///tmp/a%26b%5Ec%25d%20%22e%22%20%23f%3Fg%27h%3Bi%7Cj%3Ck%3El%24m%60n/%C3%A9/p.html#x"
        );
        // Only the unreserved characters, the separators and the target's own `#` are left.
        let (path, fragment) = url.split_once("p.html#").unwrap();
        assert!(
            path.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~/%:".contains(&b)),
            "{url}"
        );
        assert_eq!(fragment, "x");
        assert_eq!(encode_path("C:/x y"), "C:/x%20y");
        assert_eq!(encode_path("a:b"), "a%3Ab", "a colon is kept only as a drive's");
    }
}
