// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The getters of the shell, which the window and the headless runner read to paint or to describe: its mode and
//! settings, the open project and its page, the history, the banner and the dialog, the requests taken once, the
//! status bar and the alias table of a run.

use super::*;
use crate::shell::whole::Whole;

impl Frame {
    /// The mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The configuration the shell was made with.
    pub fn config(&self) -> &ShellConfig {
        &self.config
    }

    /// The settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Records the main window's geometry: kept in memory and written to `settings.toml` by
    /// [`ShellModel::shutdown`], not on every move.
    pub fn set_window(&mut self, geometry: crate::window::WindowGeometry) {
        self.settings.window = Some(geometry);
    }

    /// Whether a project is open.
    pub fn has_project(&self) -> bool {
        self.project.is_some()
    }

    /// Which screen the window shows (architecture §9.1): the first run while it lasts, else the company-standard
    /// wizard, else Parts (unless it stepped aside for a page), else the open project, else the start page.
    pub fn screen(&self) -> Screen {
        if self.first_run().is_some() {
            Screen::FirstRun
        } else if self.wizard().is_some() {
            Screen::Wizard
        } else if self.parts_place.as_deref().is_some_and(|p| !p.aside)
            && (self.has_project() || self.parts_alone.is_some())
        {
            Screen::Parts
        } else if self.has_project() {
            Screen::Project
        } else {
            Screen::Start
        }
    }

    /// The open project's session, for the dialogs' specs and describe lines.
    pub(crate) fn project_session(&self) -> Option<&ew_api::Session> {
        self.project.as_ref().map(|p| &p.session)
    }

    /// The open project's directory name (never its path).
    pub fn project_name(&self) -> Option<&str> {
        self.project.as_ref().map(|p| p.name.as_str())
    }

    /// The open project's folder, which a session record keeps out of its lines (doc 16 §3.11); never printed.
    pub fn project_folder(&self) -> Option<&Path> {
        self.project.as_ref().map(|p| p.dir.as_path())
    }

    /// How the open project can be used.
    pub fn access(&self) -> Option<AccessMode> {
        self.project.as_ref().map(|p| p.access)
    }

    /// Whether the open project can be changed and saved.
    pub fn is_writable(&self) -> bool {
        matches!(self.access(), Some(AccessMode::Edit))
    }

    /// Whether the open project has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.session.is_dirty())
    }

    /// The folio labels of the pages the window shows, in page order: the printed pages and the places of report blocks
    /// without rows, which do not print (`PageRow::printed`); empty without a project.
    pub fn page_labels(&self) -> &[String] {
        self.project.as_ref().map_or(&[], |p| p.labels.as_slice())
    }

    /// The number of pages.
    pub fn page_count(&self) -> usize {
        self.page_labels().len()
    }

    /// The 0-based index of the current page: the focused group's active tab's page in page order.
    pub fn page_index(&self) -> usize {
        self.current_page().and_then(|p| self.row_index(p)).unwrap_or(0)
    }
}

impl Whole {
    /// The folio of the page in front; `None` off a page: a station's view in front (it shows no page), no project,
    /// or the tab's page gone. It never stands for another page (it was the first page's off a page).
    pub fn current_folio(&self) -> Option<&str> {
        if self.station_tab().is_some() {
            return None;
        }
        self.tab_folio()
    }

    /// The folio of the page a station's view in front stands on (the page it was opened from, whose catalogue it
    /// offers and to which it goes back); `None` without a station's view in front.
    pub fn station_page_folio(&self) -> Option<&str> {
        self.station_tab()?;
        self.tab_folio()
    }
}

impl Frame {
    /// The folio of the page of the tab in front, a station's view's too; `None` where that page is not in the
    /// project.
    fn tab_folio(&self) -> Option<&str> {
        let index = self.row_index(self.current_page()?)?;
        self.page_labels().get(index).map(String::as_str)
    }

    /// The revision of the open project's model, which a rendered page image is tagged with.
    pub fn revision(&self) -> Option<u64> {
        self.project.as_ref().map(|p| p.session.world().rev.0)
    }
}

impl ShellModel {
    /// Whether the open project has a step to undo.
    pub fn can_undo(&self) -> bool {
        if let Some(editor) = self.symbol_editor() {
            return editor.can_undo();
        }
        self.project
            .as_ref()
            .is_some_and(|p| p.session.history().cursor() > 0)
    }

    /// Whether the open project has a step to redo.
    pub fn can_redo(&self) -> bool {
        if let Some(editor) = self.symbol_editor() {
            return editor.can_redo();
        }
        self.project.as_ref().is_some_and(|p| {
            let h = p.session.history();
            h.cursor() < h.entries().len()
        })
    }
}

impl Frame {
    /// The company-standard wizard, while it is open.
    pub fn wizard(&self) -> Option<&Wizard> {
        self.onboarding.wizard.as_ref()
    }

    /// The first-run flow, while it is open.
    pub fn first_run(&self) -> Option<&FirstRun> {
        self.onboarding.first_run.as_ref()
    }

    /// The dock layout of the project view.
    pub fn layout(&self) -> &Layout {
        &self.panes.layout
    }

    /// A number that changes when the shell replaces the layout (a workspace was loaded or reset): the frame
    /// rebuilds its dock tree from [`Frame::layout`] then.
    pub fn layout_version(&self) -> u64 {
        self.panes.version
    }

    /// The open project is read-only because an earlier session left a journal: it can be discarded.
    pub fn can_discard_journal(&self) -> bool {
        matches!(
            self.access(),
            Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-recovery")
        )
    }
}

impl ShellModel {
    /// Shows `text` as the status bar's note of the page on show ([`ShellModel::status_note`]).
    pub(crate) fn note_status(&mut self, text: String) {
        let epoch = self.project.as_ref().map(|p| p.epoch);
        self.status_note = Some((text, epoch, self.revision(), self.focused_page_id()));
    }

    /// The status bar's note: shown once, until the project changes or another one opens, and a note of a page while
    /// that page is on show ("Moved 5 mm down: 4 devices" said of another page would not hold there).
    pub fn status_note(&self) -> Option<&str> {
        let (text, epoch, rev, page) = self.status_note.as_ref()?;
        (*epoch == self.project.as_ref().map(|p| p.epoch)
            && *rev == self.revision()
            && page.is_none_or(|p| self.focused_page_id() == Some(p)))
        .then_some(text.as_str())
    }
}

impl Frame {
    /// The project a tutorial asked to open in a second window of the program, taken once by the window.
    pub fn take_window_request(&mut self) -> Option<PathBuf> {
        self.window_request.take()
    }

    /// The project waiting for a second window, if any (tests and the describe text).
    pub fn window_request(&self) -> Option<&Path> {
        self.window_request.as_deref()
    }

    /// The documentation page F1 asked for, taken once by the window.
    pub fn take_doc_request(&mut self) -> Option<DocRequest> {
        self.doc_request.take()
    }

    /// The documentation page F1 asked for while the window has not taken it (the headless mode never does).
    pub fn doc_request(&self) -> Option<&DocRequest> {
        self.doc_request.as_ref()
    }

    /// The target of the last documentation request (`how-to/application-window.html#start-page`).
    pub fn last_help(&self) -> Option<&str> {
        self.last_help.as_deref()
    }

    /// What the window names under the pointer (a button, a menu item, a row, a part of a screen), set by the window
    /// every frame: F1's first answer and the status bar's "F1: …" (`crate::help::pointer_topic`).
    pub fn help_under(&self) -> Option<&crate::help::HelpUnder> {
        self.help_under.as_ref()
    }

    /// Sets what the window names under the pointer, `None` over nothing it names (every frame; a view state, no
    /// action).
    pub fn set_help_under(&mut self, under: Option<crate::help::HelpUnder>) {
        self.help_under = under;
    }

    /// The banner, if one is showing: a message, else the banner of a state that holds (saves held by a change on disk,
    /// the cloud-synced folder).
    pub fn banner(&self) -> Option<&str> {
        self.shown_banner().map(|b| b.text.as_str())
    }

    /// The key of the banner that is showing ([`Frame::banner`]), by which a line of a session record names it
    /// (doc 16 §3.11): the key of its text (of its first sentence, where notes follow it), or the word of its kind
    /// where no key says its text (`failed`, a failure's message; `hint`, a check rule's).
    pub fn banner_key(&self) -> Option<&str> {
        self.shown_banner().map(|b| b.key.as_str())
    }

    /// The banner that is showing: the message, else the state's.
    fn shown_banner(&self) -> Option<&said::Banner> {
        self.banner.as_ref().or(self.collab.state_banner.as_ref())
    }

    /// The message banner alone (an action's failure or notice), without a state banner under it.
    pub fn message_banner(&self) -> Option<&str> {
        self.banner.as_ref().map(|b| b.text.as_str())
    }

    /// Shows the text of `key` with `args` as the banner: what the shell, the window or its platform says that is no
    /// action's failure.
    pub fn show_banner(&mut self, key: Key<'_>, args: &[&str]) {
        self.banner = Some(said::Banner::of(key, args));
    }

    /// Says why an action the window ran did nothing, where the person is looking, when nothing on screen said it
    /// (a button that is not greyed but refused stayed silent): beside the open dialog's buttons, else as the
    /// toast and the status line a click on a greyed command gives ([`ShellModel::explain_disabled`]).
    pub fn say_refusal(&mut self, text: String) {
        if self.dialog.is_some() {
            self.dialog_refusal = Some((self.dialog_gen, text));
        } else {
            self.disabled_toast(text);
        }
    }

    /// Why the last action pressed in the open dialog did nothing ([`Frame::say_refusal`]).
    pub fn dialog_refusal(&self) -> Option<&str> {
        match (&self.dialog, &self.dialog_refusal) {
            (Some(_), Some((generation, text))) if *generation == self.dialog_gen => Some(text),
            _ => None,
        }
    }
}

impl ShellModel {
    /// The window title: `<directory name> - ElektraWatt` (an open template: `Template <name> - ElektraWatt`), with
    /// `*` before it while the project is dirty.
    pub fn title(&self) -> String {
        match &self.project {
            None => strings::text(key!("window-title-start")).to_owned(),
            Some(p) => {
                let title = match self.editing_template() {
                    Some(name) => strings::format(key!("window-title-template"), &[&name]),
                    None => strings::format(key!("window-title"), &[&p.name]),
                };
                if p.session.is_dirty() {
                    format!("*{title}")
                } else {
                    title
                }
            }
        }
    }
}

impl Frame {
    /// The palette, while it is open.
    pub fn palette(&self) -> Option<&PaletteState> {
        self.palette.as_ref()
    }

    /// The dialog that is open.
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// The generation of the dialog's opening: it changes whenever a dialog opens or is opened again (a collision dialog
    /// rebuilt by a second change), never while one is answered.
    pub fn dialog_generation(&self) -> u64 {
        self.dialog_gen
    }

    /// Whether the application should end (after `app.quit`).
    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// The path prompt the window must show, taken once.
    pub fn take_prompt(&mut self) -> Option<PromptRequest> {
        self.prompt.take()
    }
}

impl ShellModel {
    /// The status-bar fields, left to right (doc 16a §5.8): with the notifications field
    /// while the log is not empty and, last, the job field while a job runs; `hide_job` leaves the job field out (the
    /// window's 200 ms rule: a job younger than that shows none; the describe text and the transcript pass `false`).
    pub fn status_fields(&self, hide_job: bool) -> Vec<String> {
        status::fields(self, hide_job)
    }
}

impl Frame {
    /// The reason text of a read-only project.
    pub fn read_only_reason(&self) -> Option<&'static str> {
        match self.access() {
            Some(AccessMode::ReadOnly { reason_key }) => Some(strings::text(reason_key)),
            _ => None,
        }
    }

    /// The committed `command.run` steps of this run for `--record`, in commit order.
    pub fn recorded_commands(&self) -> &[RecordedCommand] {
        &self.record.steps
    }

    /// `text` with every UUID printed as its alias `@n`: the machine text of the transcript and of
    /// `ui.describe`. A UUID first seen here gets the next number (printing is an observation, so it takes `&self`; the
    /// table is a cell like the call counters).
    pub fn alias_text(&self, text: &str) -> String {
        crate::alias::alias_text(&mut self.aliases.borrow_mut(), text)
    }

    /// The UUID text (lower case) that alias `@n` names in this run, if the table holds it.
    pub fn alias_uuid(&self, n: usize) -> Option<String> {
        self.aliases.borrow().uuid(n).map(str::to_owned)
    }

    /// The alias number of `uuid` in this run, if it has been printed.
    pub fn alias_number(&self, uuid: &str) -> Option<usize> {
        self.aliases.borrow().number_of(uuid)
    }

    /// How many aliases this run has printed.
    pub fn alias_count(&self) -> usize {
        self.aliases.borrow().len()
    }

    /// Starts a new alias table: each headless script run starts one; a project opened or created within a run keeps
    /// the run's table.
    pub fn reset_aliases(&mut self) {
        self.aliases.get_mut().clear();
    }

    /// Names the script file for the origin of model commands (`Origin::CmdLog { file }`).
    pub fn set_origin_file(&mut self, name: &str) {
        self.origin_file = name.to_owned();
    }

    /// The sheet display list of one page through the session's memo store (phase 1 of the page view, spec section
    /// 5.3); runs on the thread that owns the model.
    ///
    /// # Errors
    ///
    /// The export job's message when the folio names no page.
    pub fn page_content(&self, folio: &str) -> Result<ExportPages, String> {
        let Some(p) = &self.project else {
            return Err(strings::text(key!("reason-no-project")).to_owned());
        };
        self.page_content_calls.set(self.page_content_calls.get() + 1);
        p.session
            .export_pages(&ExportOptions {
                pages: PageSelection::Folios(vec![folio.to_owned()]),
                // The canvas shows the page's underlays (FR-IMP-030) and its screen-only layer.
                underlays: true,
                screen: true,
                ..ExportOptions::default()
            })
            .map_err(|e| e.to_string())
    }
}
