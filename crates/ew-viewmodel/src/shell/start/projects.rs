// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project in and out of the shell: Open, Save, Save as, Close and Quit with the unsaved-changes guard; New
//! project, Open sample project and Tutorials, Import QElectroTech project, and discarding the journal of an
//! earlier session.
//!
//! All of them end in a `Session` from `ew-api` that the shell holds like an opened project: an open is
//! `Session::open` with the store's and the session's options, a new project is
//! `Session::new_project` followed by `Session::create` into the directory the user chose, an import is
//! `ew_api::import::import_qet` followed by `Session::create`, the discard is an open with `Recovery::Discard`.
//!
//! Not here: the shell's state and its dispatch are in `shell.rs`; Undo and Redo there too; the import of a drawing
//! and of EPLAN data in `shell/start/drawing_import.rs` and `shell/start/eplan_import.rs`.

use std::path::{Path, PathBuf};

use ew_api::ew_jobs::{Job, JobEnd, JobOptions};
use ew_api::import::{
    Detected, LineageInfo, QetLineages, Refusal, ReimportClass, ReimportError, Said, StarterLibrary,
    detect_qet_reimport, import_qet_batch, imported_of, migration_counts, reimport_qet_batch,
};
use ew_api::{
    Access, NewJob, NewProjectKind, OpenError, OpenReport, Origin, ProjectTemplate, ReadOnlyReason, Recovery,
    SaveError, Session, SessionOptions, StoreOptions,
};
use serde_json::{Map, Value};

use super::State;
use super::dialogs::StartDialog;
use super::templates::job_param;
use crate::key;
use crate::notifications::NoteTone;
use crate::shell::Frame;
use crate::shell::imports::{ImportJob, PendingImport, ReimportFound, ReimportJob};
use crate::shell::leave::Leave;
use crate::shell::said::Banner;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{
    AccessMode, Dialog, HistoryMarker, Mode, Opened, Outcome, Project, Prompt, Record, damaged_banner,
    dir_name, failed, flag, left_out_copies, open_error_text, string_param, tools,
};
use crate::strings;
use crate::strings::Key;

/// The body of a re-import job: the importer once, into the accepted proposal's lineage (`proposed`), else with the
/// file's own lineage, which is the batch when the project holds that lineage. Only a file of a proposed lineage that
/// `accept` takes without an earlier proposal is imported a second time, into that lineage.
fn find_reimport(
    lineages: &QetLineages,
    name: &str,
    bytes: Vec<u8>,
    library: &StarterLibrary,
    proposed: Option<LineageInfo>,
    accept: bool,
) -> Result<ReimportFound, ReimportError> {
    let lineage = match proposed {
        Some(l) => l,
        None => match detect_qet_reimport(lineages, name, bytes.clone(), library)? {
            (Detected::Lineage(lineage), Some(batch)) => {
                return Ok(ReimportFound::Batch {
                    lineage,
                    batch: Box::new(batch),
                });
            }
            (
                Detected::Proposed {
                    lineage,
                    source_name,
                    percent,
                },
                _,
            ) if !accept => {
                return Ok(ReimportFound::Proposed {
                    lineage,
                    source: source_name,
                    percent,
                });
            }
            (detected, _) => *detected.lineage(),
        },
    };
    let batch = reimport_qet_batch(lineages, name, bytes, library, &lineage)?;
    Ok(ReimportFound::Batch {
        lineage,
        batch: Box::new(batch),
    })
}

/// An import that was not applied, in the window's language: a refusal of the transaction is a command error, which the
/// window words by its own function for those; the rest by the error's own words.
pub(crate) fn apply_error_words(e: &ew_api::import::ApplyError) -> String {
    match e {
        ew_api::import::ApplyError::Refused(command) => crate::shell::tools::command_error_words(command),
        other => other.said(strings::rule_language()),
    }
}

/// The banner of a refused import: an importer's refusal in "Cannot import <file>: <why>", the stop of an importer
/// and a breach of the contract as the program words them (they name the file themselves).
pub(crate) fn refusal_banner(file: &str, refusal: &Refusal) -> Banner {
    match refusal {
        Refusal::Panicked { .. } | Refusal::Contract { .. } => {
            Banner::failed(refusal.said(strings::rule_language()))
        }
        Refusal::Import(e) => Banner::of(
            key!("error-import"),
            &[file, &ew_api::import::refusal_said(e, strings::rule_language())],
        ),
    }
}

impl Area<State> {
    /// The template of a new project: the `template` parameter (`builtin`, or empty as New project's Create sends it,
    /// or a directory), else the template the settings use for new projects when it still is a directory, else the
    /// built-in one.
    fn template_dir(&self, p: &Map<String, Value>) -> Result<Option<PathBuf>, Outcome> {
        match string_param(p, "template")? {
            Some("builtin" | "") => Ok(None),
            Some(dir) => Ok(Some(PathBuf::from(dir))),
            None => Ok(self
                .settings
                .basic_project
                .as_deref()
                .map(PathBuf::from)
                .filter(|d| d.is_dir())),
        }
    }

    /// A new project goes into an empty or absent directory (doc 16: "a new, empty directory"): `Some` with the
    /// failed outcome (and its banner) when `dir` holds anything. Checked before anything is closed or written.
    pub(in crate::shell) fn require_free_dir(&mut self, dir: &Path) -> Option<Outcome> {
        let free = match std::fs::read_dir(dir) {
            Ok(mut entries) => entries.next().is_none(),
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        };
        if free {
            return None;
        }
        Some(self.fail_banner(Banner::of(key!("error-dir-not-empty"), &[])))
    }

    /// Whether the sample project is installed (its directory exists and holds `manifest.json`).
    pub fn has_sample(&self) -> bool {
        self.config
            .resources
            .sample_dir
            .as_deref()
            .is_some_and(|dir| dir.is_dir() && dir.join("manifest.json").is_file())
    }

    /// Makes `session` the open project: it was just written to `dir` (`Session::create`), so it holds the lock and
    /// is editable.
    fn install_new(&mut self, leave: &Leave, session: Session, dir: &Path, banner: Option<Banner>) {
        let labels = session.page_labels();
        self.record = Record {
            dir: Some(dir.to_path_buf()),
            ..Record::default()
        };
        self.epochs += 1;
        let epoch = self.epochs;
        self.put_project(
            leave,
            Project {
                session,
                epoch,
                dir: dir.to_path_buf(),
                name: dir_name(dir),
                access: AccessMode::Edit,
                labels,
                rows: Vec::new(),
                sections: Vec::new(),
            },
        );
        self.install_view();
        let opened = self.today_ms();
        self.settings.push_recent(&dir.to_string_lossy(), opened);
        self.save_settings();
        self.banner = banner;
        // A template's image over the pixel limit is named as an open names it.
        for note in self.undrawn_image_notes() {
            self.note_banner(note);
        }
    }

    /// Writes `session` into `dir` and makes it the open project; the message of a failure carries the reason, never
    /// a path.
    pub(in crate::shell) fn create_and_install(
        &mut self,
        leave: &Leave,
        mut session: Session,
        dir: &Path,
        failure_key: Key<'_>,
        banner: Option<Banner>,
    ) -> Outcome {
        match session.create(dir, self.store_options()) {
            Ok(()) => {
                let unstable = session.store().is_some_and(|s| s.writes_unstable());
                self.install_new(leave, session, dir, banner);
                self.warn_unreleased(unstable);
                Outcome::Done
            }
            Err(e) => self.fail_banner(Banner::of(failure_key, &[&open_error_text(&e)])),
        }
    }

    /// `file.new {dir?, template?, pages?, object?, reference?, drawing_id?, customer?, end_user?}`: a new project in
    /// the free folder `dir` from `template` (`builtin`, the empty project, or a template or project folder; absent,
    /// the template used for new projects). A template's pages and the devices on them come along only with `pages`.
    /// The job's members (doc 07 §2.8) are written into it as it is made; one absent or empty keeps the template's
    /// value, and a number the frame cannot print (a line break) is refused. Without `dir` the window opens the New
    /// project dialog, whose Create gives them all.
    pub(crate) fn act_new(&mut self, p: &Map<String, Value>) -> Outcome {
        let leave = or_return!(self.leave_project("file.new", p));
        let template = or_return!(self.template_dir(p));
        let job = or_return!(job_param(p));
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => PathBuf::from(dir),
            Ok(None) if self.mode == Mode::Gui => return self.open_new_project(),
            Ok(None) => return self.need_path("file.new", Prompt::NewFolder, "dir", p),
        };
        let wire_numbers = p.get("wire_numbers").map(|_| flag(p, "wire_numbers"));
        let out = self.new_project_in(
            &leave,
            &dir,
            template.as_deref(),
            flag(p, "pages"),
            wire_numbers,
            job,
        );
        // The dialog says why Create failed; it closes once the project is made.
        match (&out, &mut self.dialog) {
            (Outcome::Failed { message }, Some(Dialog::Start(StartDialog::NewProject(d)))) => {
                d.error = Some(strings::Kept::said(message.clone()));
                self.banner = None;
            }
            (Outcome::Done, Some(Dialog::Start(StartDialog::NewProject(_)))) => self.dialog = None,
            _ => {}
        }
        out
    }

    /// Makes the project of [`Area::act_new`] in `dir` and opens it.
    fn new_project_in(
        &mut self,
        leave: &Leave,
        dir: &Path,
        template: Option<&Path>,
        pages: bool,
        wire_numbers: Option<bool>,
        job: NewJob,
    ) -> Outcome {
        if let Some(outcome) = self.require_free_dir(dir) {
            return outcome;
        }
        self.close_project(leave);
        let from = match template {
            Some(d) if pages => ProjectTemplate::Directory(d),
            Some(d) => ProjectTemplate::DirectoryWithoutPages(d),
            None => ProjectTemplate::Builtin,
        };
        // The folders on the way that are not there yet are made with the project; a creation that fails takes
        // away those it left empty, the deepest first.
        let missing: Vec<PathBuf> = dir
            .ancestors()
            .take_while(|a| !a.as_os_str().is_empty() && !a.exists())
            .map(Path::to_path_buf)
            .collect();
        let options = SessionOptions {
            wire_numbers,
            job,
            ..self.session_options()
        };
        match Session::new_project(from, NewProjectKind::Schematic, options) {
            Ok(session) => {
                let out = self.create_and_install(leave, session, dir, key!("error-new"), None);
                if out != Outcome::Done {
                    for made in &missing {
                        let _ = std::fs::remove_dir(made);
                    }
                }
                out
            }
            Err(e) => self.fail_banner(Banner::of(key!("error-new"), &[&open_error_text(&e)])),
        }
    }

    pub(crate) fn act_open_sample(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(sample) = self.config.resources.sample_dir.clone().filter(|d| d.is_dir()) else {
            return failed(key!("error-no-sample"), &[]);
        };
        let leave = or_return!(self.leave_project("file.open_sample", p));
        let outcome = self.open_dir(&leave, &sample, true);
        if outcome == Outcome::Done {
            // The sample lives in the installation: it is not a recent project, and a copy is made with Save as.
            self.settings.remove_recent(&sample.to_string_lossy());
            self.save_settings();
            if let Some(project) = &mut self.project {
                project.access = AccessMode::ReadOnly {
                    reason_key: key!("readonly-sample"),
                };
            }
            self.banner = Some(Banner::of(key!("banner-sample"), &[]));
        }
        outcome
    }

    /// `help.tutorials {tutorial?, dir?, discard?}` (Help ▸ Tutorials): each tutorial's page opens at once. `first-page` works in
    /// a new project from the basic project, `reports-and-pdf` (and no `tutorial`, the tutorials page) in a copy of the
    /// sample project; the others are their page alone (they start from the first tutorial's project, or a
    /// QElectroTech file). A practice project is made without a question, in a new numbered folder under `Tutorials`
    /// of the user's projects folder (`dir` names another; a run without a projects folder asks for one). The open
    /// project stays open: the practice project opens in a second window of the program; without an open project it
    /// opens in this one. A toast says where it is and offers Show in folder.
    pub(crate) fn act_tutorials(&mut self, p: &Map<String, Value>) -> Outcome {
        let tutorial = match string_param(p, "tutorial") {
            Err(e) => return e,
            Ok(Some(t)) if !crate::actions::tutorials().any(|(name, _)| name == t) => {
                return failed(key!("error-bad-param"), &["tutorial"]);
            }
            Ok(t) => t.map(str::to_owned),
        };
        // The template of the practice project: the basic project, or a copy of the sample (its records under new
        // identities); a tutorial without one is its page alone.
        let sample = self.config.resources.sample_dir.clone().filter(|d| d.is_dir());
        let template = match tutorial.as_deref() {
            Some("first-page") => Some(None),
            None | Some("reports-and-pdf") => sample.map(Some),
            Some(_) => None,
        };
        let Some(template) = template else {
            match tutorial.as_deref() {
                Some(name) => self.request_doc_target(format!("tutorials/{name}.html")),
                None => self.request_doc("tutorials"),
            }
            return Outcome::Done;
        };
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => PathBuf::from(dir),
            Ok(None) => match self.tutorial_dir(tutorial.as_deref().unwrap_or("tutorials")) {
                Some(dir) => dir,
                None => return self.need_path("help.tutorials", Prompt::NewFolder, "dir", p),
            },
        };
        if let Some(outcome) = self.require_free_dir(&dir) {
            return outcome;
        }
        let from = match &template {
            Some(sample) => ProjectTemplate::Directory(sample),
            None => ProjectTemplate::Builtin,
        };
        // A practice project is the same on every PC, as its page tells it: the starter's stock, not one kept here.
        let options = SessionOptions {
            stock: Vec::new(),
            ..self.session_options()
        };
        // Made in this window it takes the place of what is open here with no project (Parts).
        let leave = match self.has_project() {
            true => None,
            false => Some(or_return!(self.leave_project("help.tutorials", p))),
        };
        let session = match Session::new_project(from, NewProjectKind::Schematic, options) {
            Ok(s) => s,
            Err(e) => {
                return self.fail_banner(Banner::of(key!("error-new"), &[&open_error_text(&e)]));
            }
        };
        let outcome = if let Some(leave) = &leave {
            let banner = template.map(|_| Banner::of(key!("banner-tutorial-copy"), &[]));
            let outcome = self.create_and_install(leave, session, &dir, key!("error-new"), banner);
            if outcome == Outcome::Done {
                self.notify_folder(
                    strings::text(key!("toast-tutorial-here")).to_owned(),
                    "tutorial",
                    dir.clone(),
                );
            }
            outcome
        } else {
            self.write_for_second_window(session, &dir)
        };
        if outcome == Outcome::Done {
            match tutorial.as_deref() {
                Some(name) => self.request_doc_target(format!("tutorials/{name}.html")),
                None => self.request_doc("tutorials"),
            }
            self.note_missing_guide();
        }
        outcome
    }

    /// The folder of a new practice project of tutorial `name`: `<projects folder>/Tutorials/<name>-<n>` with the first
    /// `n` from 1 that is not taken; `None` without a projects folder.
    fn tutorial_dir(&self, name: &str) -> Option<PathBuf> {
        let root = self.config.projects_dir.as_ref()?.join("Tutorials");
        (1..)
            .map(|n| root.join(format!("{name}-{n}")))
            .find(|dir| !dir.exists())
    }

    /// Writes the practice project `session` into `dir` beside the open project, which stays open, and asks the
    /// window to open it in a second window of the program; it joins the recent projects, so it is found again
    /// there. The message of a failure carries the reason, never a path.
    fn write_for_second_window(&mut self, mut session: Session, dir: &Path) -> Outcome {
        if let Err(e) = session.create(dir, self.store_options()) {
            return self.fail_banner(Banner::of(key!("error-new"), &[&open_error_text(&e)]));
        }
        session.close();
        let opened = self.today_ms();
        self.settings.push_recent(&dir.to_string_lossy(), opened);
        self.save_settings();
        self.state_mut().window_request = Some(dir.to_path_buf());
        self.notify_folder(
            strings::text(key!("toast-tutorial-second-window")).to_owned(),
            "tutorial",
            dir.to_path_buf(),
        );
        Outcome::Done
    }

    /// The project a tutorial asked to open in a second window of the program, taken once by the window.
    pub fn take_window_request(&mut self) -> Option<PathBuf> {
        self.state_mut().window_request.take()
    }

    /// The project waiting for a second window, if any (tests and the describe text).
    pub fn window_request(&self) -> Option<&Path> {
        self.state().window_request.as_deref()
    }

    /// Without an installed guide a tutorial's project opens with no banner over it, and the status
    /// bar says once that the guide is not installed.
    fn note_missing_guide(&mut self) {
        if self.state().doc_request.as_ref().is_some_and(|r| r.url.is_none()) {
            self.state_mut().doc_request = None;
            let epoch = self.project.as_ref().map(|p| p.epoch);
            self.status_note = Some((
                strings::keyed(key!("status-guide-missing"), Vec::new()).into(),
                epoch,
                self.revision(),
                None,
            ));
        }
    }

    /// `file.import {file?}` (File ▸ Import…): one file dialog for a QElectroTech project (`.qet`), whose import it
    /// starts (`file.import_qet`), and a project archive (`.ewz`), whose Open .ewz dialog it opens (`file.open_ewz`);
    /// any other file is refused in words.
    pub(crate) fn act_import(&mut self, p: &Map<String, Value>) -> Outcome {
        let file = match string_param(p, "file") {
            Err(e) => return e,
            Ok(Some(file)) => file.to_owned(),
            Ok(None) => return self.need_path("file.import", Prompt::OpenImport, "file", p),
        };
        let extension = std::path::Path::new(&file)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        let mut params = p.clone();
        match extension.as_deref() {
            Some("qet") => self.import_qet("file.import", &params),
            Some("ewz") => {
                params.remove("file");
                params.insert("path".to_owned(), Value::String(file));
                self.act_open_ewz(&params)
            }
            Some(e) if crate::shell::DrawingKind::of(e).is_some() => self.act_import_drawing(&params),
            Some(e) if crate::shell::EplanKind::of(e).is_some() => self.import_eplan("file.import", &params),
            _ => Outcome::refused(key!("reason-import-kind")),
        }
    }

    pub(crate) fn act_import_qet(&mut self, p: &Map<String, Value>) -> Outcome {
        self.import_qet("file.import_qet", p)
    }

    /// The import of a QElectroTech project, asked for by the way out `action`, which every step of it runs again.
    fn import_qet(&mut self, action: &'static str, p: &Map<String, Value>) -> Outcome {
        // The open project closes when the card's Create project is pressed, which asks again.
        let _ = or_return!(self.leave_project(action, p));
        let file = match string_param(p, "file") {
            Err(e) => return e,
            Ok(Some(file)) => PathBuf::from(file),
            Ok(None) => return self.need_path(action, Prompt::OpenQet, "file", p),
        };
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => PathBuf::from(dir),
            Ok(None) => return self.need_path(action, Prompt::NewFolder, "dir", p),
        };
        if let Some(outcome) = self.require_free_dir(&dir) {
            return outcome;
        }
        let name = file
            .file_name()
            .map_or_else(|| "project.qet".to_owned(), |n| n.to_string_lossy().into_owned());
        let Ok(bytes) = std::fs::read(&file) else {
            return failed(key!("error-import-read"), &[&name]);
        };
        let (library, library_notes) = match self.mapped_library(&file) {
            Ok(l) => l,
            Err(why) => return failed(key!("error-import"), &[&name, &why]),
        };
        // The importer runs as a job (its own thread and `catch_unwind`), so the window stays responsive;
        // the import's transaction follows on this thread, since a session is not `Send`.
        let options = JobOptions {
            name: "import".to_owned(),
            waker: self.jobs.waker.clone(),
            gate: self.jobs.hooks.gate(),
        };
        let job_name = name.clone();
        let hooks = self.jobs.hooks.clone();
        let job = Job::spawn(options, move |_| {
            // A test fault (a debug build only): the job's body panics, as an importer's panic would end it.
            hooks.fault("import");
            Ok(import_qet_batch(&job_name, bytes, &library))
        });
        let Ok(job) = job else {
            return failed(key!("error-import-read"), &[&name]);
        };
        let pending = ImportJob {
            job,
            name,
            dir,
            library_notes,
        };
        // A script (headless or driving the window) waits for the job, so its next step finds the card.
        if self.mode == Mode::Headless || !self.is_person() {
            let ImportJob {
                job,
                name,
                dir,
                library_notes,
            } = pending;
            return self.finish_import(job.wait(), name, dir, library_notes);
        }
        self.banner = Some(Banner::of(key!("banner-importing"), &[&pending.name]));
        self.import.job = Some(pending);
        Outcome::Done
    }

    /// Takes the end of a running import job (the window every frame, through `poll_jobs`) and goes on with the import
    /// card.
    pub(in crate::shell) fn poll_import(&mut self) {
        if self.dialog.is_none()
            && let Some(card) = self.import.pending.as_mut().and_then(|p| p.waiting.take())
        {
            let _ = self.open_dialog(card);
        }
        // And the re-import's proposal or card.
        if self.dialog.is_none()
            && let Some(dialog) = self.import.reimport_waiting.take()
        {
            let _ = self.open_dialog(dialog);
        }
        let ended = self.import.job.as_mut().and_then(|pending| pending.job.try_end());
        if let Some(end) = ended
            && let Some(pending) = self.import.job.take()
        {
            let _ = self.finish_import(end, pending.name, pending.dir, pending.library_notes);
        }
        // And the re-import's.
        let ended = self
            .import
            .reimport_job
            .as_mut()
            .and_then(|pending| pending.job.try_end());
        if let Some(end) = ended
            && let Some(pending) = self.import.reimport_job.take()
        {
            let _ = self.finish_reimport(end, pending.name, pending.path, pending.epoch);
        }
    }

    /// The end of an import job: a refusal (T1 for a panic, T2, the importer's words) in the banner, else the batch
    /// committed into a new project by `import.apply` and shown on the import card.
    pub(in crate::shell) fn finish_import(
        &mut self,
        end: JobEnd<Result<ew_api::import::ImportBatch, Refusal>>,
        name: String,
        dir: PathBuf,
        library_notes: Vec<ew_api::Text>,
    ) -> Outcome {
        let batch = match end {
            JobEnd::Done(Ok(batch)) => Ok(batch),
            JobEnd::Done(Err(refusal)) => Err(refusal),
            JobEnd::Panicked | JobEnd::Failed(_) => Err(Refusal::Panicked { file: name.clone() }),
            // A cancelled job is no internal error.
            JobEnd::Cancelled => {
                return self.fail_banner(Banner::of(key!("error-import-cancelled"), &[&name]));
            }
        };
        let imported = match batch {
            Ok(batch) => imported_of(
                batch,
                ew_api::SessionOptions {
                    ids: self.new_ids(),
                    hold_texts: self.hold_texts,
                    ..ew_api::SessionOptions::default()
                },
            ),
            Err(e) => return self.fail_banner(refusal_banner(&name, &e)),
        };
        let counts = imported.counts();
        let session = match imported.session {
            Ok(s) => s,
            Err(reason) => {
                return self.fail_banner(Banner::of(key!("error-import"), &[&name, &reason]));
            }
        };
        // The import card first (its summary and pages); Apply asks the checkpoint confirmation, then
        // writes and opens the project. Cancel writes nothing.
        let (errors, warnings, infos) = migration_counts(&session);
        // The banner counts the migration report's findings, as the card does, each count
        // with its plural form; it replaces the "Importing…" banner.
        let mut banner = Banner::of(
            key!("banner-imported"),
            &[
                &name,
                &strings::format_count(crate::count_key!("import-card-pages"), counts.pages),
                &strings::format_count(crate::count_key!("import-card-devices"), counts.devices),
                &strings::format_count(
                    crate::count_key!("import-card-findings"),
                    errors + warnings + infos,
                ),
            ],
        );
        // The library's notes as notices of their own, worded again at a language switch as the banner is.
        for note in &library_notes {
            banner = banner.and(&Banner::notice(note));
        }
        let importing = strings::format(key!("banner-importing"), &[&name]);
        if self.message_banner() == Some(importing.as_str()) {
            self.banner = None;
        }
        // What Create project makes: the folder and each count with its plural form ("1 page"), worded where the card is
        // drawn.
        let count = |key, n| ew_api::TextArg::Text(strings::counted(key, n, Vec::new()));
        let summary = strings::keyed(
            key!("import-card-does"),
            vec![
                dir_name(&dir).into(),
                count(crate::count_key!("import-card-pages"), counts.pages),
                count(crate::count_key!("import-card-devices"), counts.devices),
                count(crate::count_key!("import-card-connections"), counts.connections),
            ],
        );
        // The verdict: what the findings as a whole ask of the reader.
        let verdict = if errors > 0 {
            strings::counted(
                crate::count_key!("import-card-verdict-errors"),
                errors,
                Vec::new(),
            )
        } else if warnings > 0 {
            strings::counted(
                crate::count_key!("import-card-verdict-warnings"),
                warnings,
                Vec::new(),
            )
        } else {
            key!("import-card-verdict-clean").into()
        };
        // The kinds of findings under what they ask: one row per rule, its count and its title, the most frequent first.
        let kinds = ew_api::import::migration_kinds(&session);
        let groups = [
            (ew_api::checks::Severity::Error, key!("import-card-group-errors")),
            (
                ew_api::checks::Severity::Warning,
                key!("import-card-group-warnings"),
            ),
            (ew_api::checks::Severity::Info, key!("import-card-group-infos")),
        ]
        .into_iter()
        .filter_map(|(severity, heading)| {
            let rows: Vec<(usize, String)> = kinds
                .iter()
                .filter(|k| k.severity == severity)
                .map(|k| (k.count, k.rule.clone()))
                .collect();
            (!rows.is_empty()).then_some(crate::shell::ImportGroup {
                heading_key: heading,
                kinds: rows,
            })
        })
        .collect();
        let card = Dialog::Start(StartDialog::ImportQet {
            file: name.clone(),
            summary,
            verdict,
            notes: library_notes,
            groups,
        });
        // A dialog open when the job ends stays; the card waits until it closes (`poll_import`).
        let waiting = if self.dialog.is_some() {
            Some(card)
        } else {
            let _ = self.open_dialog(card);
            None
        };
        self.import.pending = Some(PendingImport {
            session,
            dir,
            banner,
            waiting,
        });
        Outcome::Done
    }

    /// `file.import_qet_apply {confirm}` (the import card's Create project): the project written into the chosen
    /// folder and opened. The card says what is made, so its button is the confirmation and sends `confirm`; a
    /// script names it too. Without an import card it is refused.
    pub(crate) fn act_import_qet_apply(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(Dialog::Start(StartDialog::ImportQet { file, .. })) = self.dialog.as_ref() else {
            return Outcome::refused(key!("reason-no-import"));
        };
        if !flag(p, "confirm") {
            return failed(key!("error-import-confirm"), &[file]);
        }
        // The project open now (it stayed editable while the importer ran) asks again before it closes; the
        // question opens over the card, and Cancel returns to it.
        let leave = or_return!(self.leave_project("file.import_qet_apply", p));
        self.dialog = None;
        let Some(pending) = self.import.pending.take() else {
            return Outcome::refused(key!("reason-no-import"));
        };
        self.close_project(&leave);
        let outcome = self.create_and_install(
            &leave,
            pending.session,
            &pending.dir,
            key!("error-import-write"),
            Some(pending.banner),
        );
        if outcome == Outcome::Done {
            self.show_import_findings();
            // QElectroTech's wires of one potential share its number: the switch that keeps it, offered.
            if self
                .project_session()
                .is_some_and(ew_api::import::numbers_by_potential)
            {
                let number = self.session_offer(
                    "number_by_potential",
                    key!("action-project-wire-numbering"),
                    vec![("project.wire_numbering", serde_json::json!({ "on": true }))],
                );
                let said = strings::text(key!("note-import-numbers")).to_owned();
                self.notes
                    .push(crate::notifications::Note::of("import_numbers", vec![said]).offering([number]));
            }
        }
        outcome
    }

    /// What an import into the open project found, in view: Messages on the migration report.
    pub(super) fn show_import_findings(&mut self) {
        let mut on = Map::new();
        on.insert("on".into(), Value::from(true));
        let _ = self.act_messages_show(&on);
        let _ = self.act_messages_migration(&on);
    }

    /// The question of a way out open now says `note` in a toast when it is cancelled.
    pub(super) fn say_when_cancelled(&mut self, note: Key<'static>) {
        if let Some(Dialog::ConfirmDiscard { pending, .. }) = &mut self.dialog {
            pending.cancelled = Some(note);
        }
    }

    /// The starter library an import resolves its built-in keys in, and the banner's note when there is none.
    fn import_library(&self) -> (StarterLibrary, Option<ew_api::Text>) {
        match self.config.resources.content_dir.as_deref() {
            Some(content) => match StarterLibrary::from_dir(content) {
                Ok(l) => (l, None),
                Err(_) => (
                    StarterLibrary::compiled(),
                    Some(key!("banner-import-no-content").into()),
                ),
            },
            None => (
                StarterLibrary::compiled(),
                Some(key!("banner-import-no-content").into()),
            ),
        }
    }

    /// [`Self::import_library`] with the symbol map beside the QElectroTech file `file` (doc 14 §4.17), and the note of
    /// the banner and the card, each a sentence of its own: no starter content, the map read. Err: why the map is
    /// refused, in its words.
    fn mapped_library(&self, file: &std::path::Path) -> Result<(StarterLibrary, Vec<ew_api::Text>), String> {
        let (library, note) = self.import_library();
        let library = library
            .with_symbol_map_beside(file)
            .map_err(|e| ew_api::import::Said::said(&e, strings::rule_language()))?;
        let rows = library.symbol_map_rows();
        let map = (rows > 0).then(|| {
            strings::keyed(
                key!("banner-import-map"),
                vec![
                    ew_api::import::MAP_FILE.into(),
                    strings::counted(crate::count_key!("import-map-rows"), rows, Vec::new()).into(),
                ],
            )
        });
        Ok((library, note.into_iter().chain(map).collect()))
    }

    /// `file.reimport_qet {file?, accept?}`: the QElectroTech file re-imported into its earlier
    /// import in the open project. A file matched by its items asks T6 first (`accept: true` answers it); a file of
    /// another project is refused with T7; else the re-import card shows T8 and its rows. Nothing changes until Apply.
    /// As the import, the importer runs as a job, once; the plan and its preview follow on this thread.
    pub(crate) fn act_reimport_qet(&mut self, p: &Map<String, Value>) -> Outcome {
        let file = match string_param(p, "file") {
            Err(e) => return e,
            Ok(Some(file)) => PathBuf::from(file),
            Ok(None) => return self.need_path("file.reimport_qet", Prompt::OpenQet, "file", p),
        };
        if !self.is_writable() {
            return Outcome::refused(key!("reason-read-only"));
        }
        let name = file
            .file_name()
            .map_or_else(|| "project.qet".to_owned(), |n| n.to_string_lossy().into_owned());
        let Ok(bytes) = std::fs::read(&file) else {
            return failed(key!("error-import-read"), &[&name]);
        };
        // A symbol map beside the file binds the re-import too (doc 14 §4.17).
        let (library, _) = match self.mapped_library(&file) {
            Ok(l) => l,
            Err(why) => return failed(key!("error-import"), &[&name, &why]),
        };
        let accept = flag(p, "accept");
        let project = or_return!(crate::shell::gated(&self.project));
        let epoch = project.epoch;
        let lineages = match project.session.qet_lineages() {
            Ok(l) => l,
            Err(e) => return self.reimport_refused(&name, &e),
        };
        // The proposal this file was shown names its lineage: accepted, the job imports the file into it at once.
        let proposed = self
            .import
            .reimport_proposal
            .take()
            .filter(|(at, path, _)| accept && *at == epoch && *path == file)
            .map(|(_, _, lineage)| lineage);
        let options = JobOptions {
            name: "reimport".to_owned(),
            waker: self.jobs.waker.clone(),
            gate: self.jobs.hooks.gate(),
        };
        let job_name = name.clone();
        let hooks = self.jobs.hooks.clone();
        let job = Job::spawn(options, move |_| {
            // A test fault (a debug build only), as the import job has.
            hooks.fault("reimport");
            Ok(find_reimport(
                &lineages, &job_name, bytes, &library, proposed, accept,
            ))
        });
        let Ok(job) = job else {
            return failed(key!("error-import-read"), &[&name]);
        };
        let pending = ReimportJob {
            job,
            name,
            path: file,
            epoch,
        };
        // A script (headless or driving the window) waits for the job, so its next step finds the card.
        if self.mode == Mode::Headless || !self.is_person() {
            let ReimportJob {
                job,
                name,
                path,
                epoch,
            } = pending;
            return self.finish_reimport(job.wait(), name, path, epoch);
        }
        self.banner = Some(Banner::of(key!("banner-importing"), &[&pending.name]));
        self.import.reimport_job = Some(pending);
        Outcome::Done
    }

    /// The banner and outcome of a refused re-import.
    fn reimport_refused(&mut self, name: &str, e: &ReimportError) -> Outcome {
        self.fail_banner(match e {
            ReimportError::Refused(r) => refusal_banner(name, r),
            ReimportError::NotAnImport { .. } => Banner::failed(e.said(strings::rule_language())),
            ReimportError::Apply(e) => Banner::of(key!("error-import"), &[name, &apply_error_words(e)]),
        })
    }

    /// The end of a re-import job: a refusal in the banner, T6 for a proposed lineage, else the plan and its preview
    /// on this thread and the re-import card; T6 and the card wait behind a dialog open now. A job of a
    /// project that closed meanwhile shows nothing, whatever its end, and takes only its own "Importing…" banner away.
    pub(in crate::shell) fn finish_reimport(
        &mut self,
        end: JobEnd<Result<ReimportFound, ReimportError>>,
        name: String,
        path: PathBuf,
        epoch: u64,
    ) -> Outcome {
        // The job's end takes its own "Importing…" banner away, whatever follows.
        let importing = strings::format(key!("banner-importing"), &[&name]);
        if self.message_banner() == Some(importing.as_str()) {
            self.banner = None;
        }
        if self.project.as_ref().is_none_or(|p| p.epoch != epoch) {
            return Outcome::Done;
        }
        let found = match end {
            JobEnd::Done(Ok(found)) => found,
            JobEnd::Done(Err(e)) => return self.reimport_refused(&name, &e),
            JobEnd::Panicked | JobEnd::Failed(_) => {
                return self.reimport_refused(
                    &name,
                    &ReimportError::Refused(Refusal::Panicked { file: name.clone() }),
                );
            }
            JobEnd::Cancelled => {
                return self.fail_banner(Banner::of(key!("error-import-cancelled"), &[&name]));
            }
        };
        let Some(project) = self.project.as_mut() else {
            return Outcome::Done;
        };
        let (lineage, batch) = match found {
            ReimportFound::Proposed {
                lineage,
                source,
                percent,
            } => {
                self.palette = None;
                let dialog = Dialog::Start(StartDialog::ReimportMatch {
                    path: path.to_string_lossy().into_owned(),
                    file: name,
                    source,
                    percent,
                });
                self.import.reimport_proposal = Some((epoch, path, lineage));
                return self.open_or_wait(dialog);
            }
            ReimportFound::Batch { lineage, batch } => (lineage, *batch),
        };
        let reimport = match project.session.plan_qet_reimport(&name, batch, &lineage) {
            Ok(r) => r,
            Err(e) => return self.reimport_refused(&name, &e),
        };
        let n = |c: ReimportClass| ew_api::TextArg::from(reimport.plan.count(c).to_string());
        // A file that writes nothing says so, as a table import does, and its Apply is disabled.
        let nothing = reimport.preview.is_none();
        // The file has not changed since its last import (records the user edited are kept, and
        // counted).
        let kept = reimport.plan.count(ReimportClass::EwChanged);
        let summary = if nothing && kept > 0 {
            strings::keyed(key!("reimport-card-nothing-kept"), vec![kept.to_string().into()])
        } else if nothing {
            strings::keyed(key!("reimport-card-nothing"), Vec::new())
        } else {
            strings::keyed(
                key!("reimport-card-summary"),
                vec![
                    name.clone().into(),
                    n(ReimportClass::Added),
                    n(ReimportClass::SourceChanged),
                    n(ReimportClass::EwChanged),
                    n(ReimportClass::Conflict),
                    n(ReimportClass::Removed),
                    n(ReimportClass::Unchanged),
                ],
            )
        };
        // Each member's values in words, as the property grid shows them.
        let session = &project.session;
        let value = |m: &str, v: Option<&Value>, kind: &str| session.member_words(kind, m, v);
        let mut rows = Vec::new();
        for row in &reimport.plan.rows {
            let key = match row.class {
                ReimportClass::Added => key!("reimport-row-added"),
                ReimportClass::SourceChanged => key!("reimport-row-source"),
                ReimportClass::Conflict => key!("reimport-row-both"),
                ReimportClass::Removed => key!("reimport-row-removed"),
                ReimportClass::EwChanged | ReimportClass::Unchanged => continue,
            };
            rows.push(strings::keyed(key, vec![row.record.clone()]));
            for m in &row.members {
                rows.push(strings::keyed(
                    key!("reimport-row-member"),
                    vec![
                        strings::field_label_text(row.key.0.name(), &m.path).into(),
                        value(&m.path, m.ours.as_ref(), row.key.0.name()).into(),
                        name.clone().into(),
                        value(&m.path, m.theirs.as_ref(), row.key.0.name()).into(),
                    ],
                ));
            }
        }
        self.palette = None;
        self.import.reimport_pending = Some(reimport);
        self.open_or_wait(Dialog::Start(StartDialog::Reimport {
            file: name,
            summary,
            rows,
            nothing,
        }))
    }

    /// Opens the re-import's `dialog` (over its own proposal or card), or, while another dialog is open, keeps it until
    /// that one closes (`poll_import`).
    fn open_or_wait(&mut self, dialog: Dialog) -> Outcome {
        if self.dialog.as_ref().is_some_and(|d| {
            !matches!(
                d,
                Dialog::Start(StartDialog::ReimportMatch { .. })
                    | Dialog::Start(StartDialog::Reimport { .. })
            )
        }) {
            self.import.reimport_waiting = Some(dialog);
            return Outcome::Done;
        }
        self.open_dialog(dialog)
    }

    /// `file.reimport_qet_apply` (the re-import card's Apply): the previewed re-import committed as one
    /// undo step (nothing when it changes nothing). Without a re-import card it is refused.
    pub(crate) fn act_reimport_qet_apply(&mut self) -> Outcome {
        // The card is checked before it is taken, so a refusal closes no other dialog.
        if !matches!(self.dialog, Some(Dialog::Start(StartDialog::Reimport { .. }))) {
            return Outcome::refused(key!("reason-no-reimport"));
        }
        // A re-import that writes nothing has no Apply; the card stays.
        if matches!(
            self.dialog,
            Some(Dialog::Start(StartDialog::Reimport { nothing: true, .. }))
        ) {
            return Outcome::refused(key!("reason-table-import-nothing"));
        }
        let Some(Dialog::Start(StartDialog::Reimport { file, .. })) = self.dialog.take() else {
            return Outcome::refused(key!("reason-no-reimport"));
        };
        let (Some(pending), Some(project)) = (self.import.reimport_pending.take(), self.project.as_mut())
        else {
            return Outcome::refused(key!("reason-no-reimport"));
        };
        let outcome = match project.session.apply_reimport(pending) {
            Ok(_) => {
                self.notify_toned(
                    strings::format(key!("banner-reimported"), &[&file]),
                    NoteTone::Success,
                );
                Outcome::Done
            }
            Err(e) => self.fail_banner(Banner::of(key!("error-import"), &[&file, &apply_error_words(&e)])),
        };
        self.refresh_rows();
        if outcome == Outcome::Done {
            self.show_import_findings();
        }
        outcome
    }

    pub(crate) fn act_discard_journal(&mut self, p: &Map<String, Value>) -> Outcome {
        if !flag(p, "confirm") {
            return match self.mode {
                Mode::Headless => failed(key!("error-confirm-needed"), &[]),
                // Discard… of the recovery dialog, which Cancel returns to.
                Mode::Gui => self.ask(Dialog::Start(StartDialog::ConfirmJournalDiscard)),
            };
        }
        let leave = or_return!(self.leave_project("file.discard_journal", p));
        // The confirmed discard answers the recovery dialog too.
        if matches!(self.dialog, Some(Dialog::Recovery { .. })) {
            self.dialog = None;
        }
        let Some(dir) = self.project.as_ref().map(|p| p.dir.clone()) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        // The read-only session goes (it holds no lock and owns no journal), then the project opens for editing and
        // deletes the leftover journal on the way (doc 05 section 8.3: "Open without recovering" is the other path).
        self.close_project(&leave);
        let name = dir_name(&dir);
        let opened = self
            .open_for_editing_with(&dir, Recovery::Discard, false)
            .and_then(|(session, mut report)| {
                // The report still names the journal that the open just deleted.
                report.recovery = None;
                self.settle_open(&dir, session, report, false)
            });
        match opened {
            Ok(crate::shell::Opened {
                session,
                access,
                banner,
                ..
            }) => {
                let labels = session.page_labels();
                self.record = Record {
                    dir: Some(dir.clone()),
                    ..Record::default()
                };
                self.epochs += 1;
                let epoch = self.epochs;
                self.put_project(
                    &leave,
                    Project {
                        session,
                        epoch,
                        dir,
                        name,
                        access,
                        labels,
                        rows: Vec::new(),
                        sections: Vec::new(),
                    },
                );
                self.install_view();
                match banner {
                    Some(b) => self.banner = Some(b),
                    None => self.notify_toned(
                        strings::text(key!("banner-journal-discarded")).to_owned(),
                        NoteTone::Success,
                    ),
                }
                Outcome::Done
            }
            Err(e) => self.fail_banner(Banner::of(key!("error-open"), &[&name, &open_error_text(&e)])),
        }
    }
}

fn read_only_key(reason: &ReadOnlyReason) -> Key<'static> {
    match reason {
        ReadOnlyReason::Requested => key!("readonly-requested"),
        ReadOnlyReason::LockedBy(_) => key!("readonly-locked"),
        ReadOnlyReason::NotWritable(_) => key!("readonly-not-writable"),
        ReadOnlyReason::Integrity => key!("readonly-integrity"),
        ReadOnlyReason::Format(_) => key!("readonly-format"),
        ReadOnlyReason::LockLost(_) => key!("readonly-lock-lost"),
    }
}

/// The banner for a held lock, worded by its standing (doc 05 §7.3).
fn locked_banner(info: &ew_api::LockInfo) -> Banner {
    match info.standing {
        ew_api::Standing::Here => Banner::of(key!("banner-locked-here"), &[]),
        ew_api::Standing::Elsewhere => match &info.record {
            Some(r) if !r.user.is_empty() && !r.host.is_empty() => {
                Banner::of(key!("banner-locked-elsewhere"), &[&r.user, &r.host])
            }
            _ => Banner::of(key!("banner-locked-in-use"), &[]),
        },
        ew_api::Standing::Unsure | ew_api::Standing::Dead => {
            Banner::of(key!("banner-locked-unsure"), &[])
        }
    }
}

/// The reason key of a save error (its `Display` carries file system paths that a transcript must not):
/// `ew_api::save_error_text`'s.
fn save_error_key(e: &SaveError) -> Key<'static> {
    Key::run_time(ew_api::save_error_text(e).key())
}

impl Area<State> {
    pub(crate) fn act_open(&mut self, p: &Map<String, Value>) -> Outcome {
        let leave = or_return!(self.leave_project("file.open", p));
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => PathBuf::from(dir),
            Ok(None) => return self.need_path("file.open", Prompt::OpenFolder, "dir", p),
        };
        self.open_dir_with(&leave, &dir, flag(p, "read_only"), flag(p, "take_over"))
    }

    pub(crate) fn act_open_recent(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(index) = p.get("index").and_then(Value::as_u64) else {
            return failed(key!("error-missing-param"), &["index"]);
        };
        let Some(path) = usize::try_from(index)
            .ok()
            .and_then(|i| self.settings.recent.get(i))
            .map(|r| r.path.clone())
        else {
            return failed(key!("error-bad-param"), &["index"]);
        };
        let leave = or_return!(self.leave_project("file.open_recent", p));
        self.open_dir(&leave, Path::new(&path), false)
    }

    /// Closes the open project (if any) and opens `dir`: a failure leaves the start page with a banner.
    pub(in crate::shell) fn open_dir(&mut self, leave: &Leave, dir: &Path, read_only: bool) -> Outcome {
        self.open_dir_with(leave, dir, read_only, false)
    }

    fn open_dir_with(&mut self, leave: &Leave, dir: &Path, read_only: bool, take_over: bool) -> Outcome {
        self.close_project(leave);
        let name = dir_name(dir);
        let path_text = dir.to_string_lossy().into_owned();
        let version = self.config.app_version.clone();
        let opened = if read_only {
            Session::open_read_only(dir, &version)
        } else {
            self.open_for_editing_with(dir, Recovery::Keep, take_over)
        };
        let opened = opened.and_then(|(session, report)| self.settle_open(dir, session, report, read_only));
        let Opened {
            session,
            report,
            access,
            banner,
            recovery,
            edit_here,
        } = match opened {
            Ok(o) => o,
            Err(e) => {
                // A listed project stays in the list: the banner says why it did not open, and one whose folder is
                // gone joins the start page's Not found line with the next look.
                let out = self.fail_banner(Banner::of(key!("error-open"), &[&name, &open_error_text(&e)]));
                if self.settings.recent.iter().any(|r| r.path == path_text) {
                    self.look_for_recent();
                }
                return out;
            }
        };
        let integrity = ew_api::integrity_items(&report);
        let findings = integrity
            .iter()
            .filter(|i| i.severity != ew_api::checks::Severity::Info)
            .count();
        self.banner = banner;
        if findings > 0 {
            let key = crate::count_key!("banner-findings");
            self.note_banner(Banner::counted(key, findings));
        }
        let labels = session.page_labels();
        if self.record.dir.as_deref() != Some(dir) {
            self.record = Record {
                dir: Some(dir.to_path_buf()),
                ..Record::default()
            };
        }
        self.epochs += 1;
        let epoch = self.epochs;
        // The read-only project of a leftover journal comes with the recovery dialog; an unsure lock asks
        // "Edit this project here?".
        let dialog = recovery
            .map(|(transactions, base_matches, last_change_ms)| Dialog::Recovery {
                name: name.clone(),
                transactions,
                base_matches,
                last_change_ms,
                failed: None,
            })
            .or_else(|| {
                edit_here.map(|(user, host, last_seen_ms)| {
                    Dialog::Start(StartDialog::EditHere {
                        dir: path_text.clone(),
                        name: name.clone(),
                        user,
                        host,
                        last_seen_ms,
                    })
                })
            });
        self.put_project(
            leave,
            Project {
                session,
                epoch,
                dir: dir.to_path_buf(),
                name,
                access,
                labels,
                rows: Vec::new(),
                sections: Vec::new(),
            },
        );
        if let Some(dialog) = dialog {
            let _ = self.open_dialog(dialog);
        }
        // A project the start-up offer lists is no longer offered once it is open.
        self.opened_offered_project(dir);
        // The cloud-synced folder and the older format say so; the merge driver's status is read.
        if let Some(note) = self.opened_extras(dir, report.migrated_from.as_deref()) {
            self.note_banner(note);
        }
        // Each image over the pixel limit that an earlier build took in is kept, not drawn, and named.
        for note in self.undrawn_image_notes() {
            self.note_banner(note);
        }
        self.install_view();
        // A template is no recent project.
        if self.editing_template().is_none() {
            let opened = self.today_ms();
            self.settings.push_recent(&path_text, opened);
        }
        self.save_settings();
        // The gate's integrity findings, the release's warnings of opening and the offer of
        // an incomplete release.
        self.revision_opened(integrity);
        Outcome::Done
    }

    /// The open project's images that no drawing shows, one sentence each: which image
    /// (the company logo, or the folios that show it), its size in pixels, that it is kept but not drawn, and the
    /// remedy.
    fn undrawn_image_notes(&self) -> Vec<Banner> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        // `ew-api`'s notices, which `ew` prints in the same words.
        project
            .session
            .undrawn_image_notices()
            .iter()
            .map(Banner::notice)
            .collect()
    }

    /// The store options of this shell: the application version and the journal directory.
    pub(in crate::shell) fn store_options(&self) -> StoreOptions {
        let mut store = StoreOptions::new(&self.config.app_version);
        if let Some(state) = &self.config.state_dir {
            store.state_dir = Some(state.clone());
        }
        if let Some(chain) = self.collab.migrations {
            store.migrations = chain;
        }
        if let Some(released) = self.collab.released {
            store.released = released;
        }
        store
    }

    /// The library tiers of the shell's sessions and of its drawings: the configuration's, else the settings folder's
    /// (My parts is then that folder's, as for a window run on a settings folder of its own), each with the company
    /// libraries of the settings key `libraries.company` after any the configuration names.
    pub(in crate::shell) fn configured_libraries(&self) -> Option<ew_api::library::LibraryTiers> {
        let company = self.settings.company_libraries(self.config.config_dir.as_deref());
        let tiers = self.config.libraries.clone().or_else(|| {
            let dir = self.config.config_dir.as_deref()?;
            Some(ew_api::library::LibraryTiers::under(
                dir,
                &dir.join("library-index"),
                Vec::new(),
                Vec::new(),
            ))
        });
        tiers.map(|mut tiers| {
            for dir in company {
                if !tiers.company.contains(&dir) {
                    tiers.company.push(dir);
                }
            }
            tiers
        })
    }

    /// The source of new IDs of a session the shell makes: a test's, else the system's (`None`), on a session record's
    /// tape when there is one (doc 16 §3.11).
    fn new_ids(&self) -> Option<Box<dyn ew_api::IdSource + Send>> {
        let own = self.id_source.map(|make| make());
        match &self.id_tape {
            Some(tape) => Some(tape.source(own)),
            None => own,
        }
    }

    pub(in crate::shell) fn session_options(&self) -> SessionOptions {
        let libraries = self.configured_libraries();
        SessionOptions {
            origin: Origin::Gui,
            ids: self.new_ids(),
            libraries,
            // A new project's created date.
            today: self.today_date(),
            // A new project's stock: the one kept for new projects.
            stock: self
                .settings
                .shop_stock
                .iter()
                .filter_map(|e| e.split_once('/'))
                .filter_map(|(l, i)| Some((l.parse().ok()?, i.parse().ok()?)))
                .collect(),
            hold_texts: self.hold_texts,
            ..SessionOptions::default()
        }
    }

    pub(in crate::shell) fn open_for_editing_with(
        &self,
        dir: &Path,
        recovery: Recovery,
        take_over: bool,
    ) -> Result<(Session, OpenReport), OpenError> {
        let mut store = self.store_options();
        // A half-synced cloud folder is read again before a missing file makes it read-only.
        store.cloud_synced = self.cloud_of(dir).is_some();
        store.take_over = take_over;
        Session::open(dir, store, self.session_options(), recovery)
    }

    /// Decides the access of a freshly opened session: a leftover journal re-opens it read-only.
    fn settle_open(
        &self,
        dir: &Path,
        session: Session,
        report: OpenReport,
        read_only: bool,
    ) -> Result<Opened, OpenError> {
        if !read_only && let Some(info) = &report.recovery {
            // The editing session is closed again (its own journal goes, the leftover one stays) and the project
            // re-opens through `open_read_only`; the recovery dialog answers the rest.
            let recovery = Some((info.transactions, info.base_matches, info.last_change_ms));
            session.close();
            let (again, again_report) = Session::open_read_only(dir, &self.config.app_version)?;
            return Ok(Opened {
                session: again,
                report: again_report,
                access: AccessMode::ReadOnly {
                    reason_key: key!("readonly-recovery"),
                },
                banner: Some(Banner::of(key!("banner-recovery"), &[])),
                recovery,
                edit_here: None,
            });
        }
        Ok(match &report.access {
            Access::Edit => Opened {
                session,
                report,
                access: AccessMode::Edit,
                banner: None,
                recovery: None,
                edit_here: None,
            },
            Access::ReadOnly(reason) => {
                let key = read_only_key(reason);
                // A damaged library copy a device uses is named, with the way out.
                let damaged = matches!(reason, ReadOnlyReason::Integrity)
                    .then(|| session.damaged_copy())
                    .flatten();
                let banner = (!read_only).then(|| {
                    if let ReadOnlyReason::LockedBy(info) = reason {
                        locked_banner(info)
                    } else {
                        damaged
                            .as_ref()
                            .map(damaged_banner)
                            .unwrap_or_else(|| Banner::of(key!("banner-read-only"), &[strings::text(key)]))
                    }
                });
                let edit_here = match reason {
                    ReadOnlyReason::LockedBy(info)
                        if !read_only && info.standing == ew_api::Standing::Unsure =>
                    {
                        Some((
                            info.record
                                .as_ref()
                                .map(|r| r.user.clone())
                                .filter(|s| !s.is_empty()),
                            info.record
                                .as_ref()
                                .map(|r| r.host.clone())
                                .filter(|s| !s.is_empty()),
                            info.modified.map(ew_api::clock::epoch_ms),
                        ))
                    }
                    _ => None,
                };
                Opened {
                    session,
                    report,
                    access: AccessMode::ReadOnly { reason_key: key },
                    banner,
                    recovery: None,
                    edit_here,
                }
            }
        })
    }

    /// The clean close of the open project: its journal goes and the lock is released. Callers reach it only for
    /// a clean project or after the user chose Discard. What a discard loses leaves the record too.
    pub(in crate::shell) fn close_project(&mut self, leave: &Leave) {
        if let Some(p) = self.take_project(leave) {
            self.record.steps = self.record.saved_steps.clone();
            self.record.undone.clear();
            p.session.close();
        }
        self.area = None;
        self.focus = None;
        self.reset_tools();
        self.property_grid = crate::properties::PropertiesState::default();
        self.parts_map = None;
        // The toasts of the project go with it (the log keeps them; their Undo expires with the session), and
        // so do its history markers.
        self.notes.clear_visible();
        self.markers.clear();
        // The Preview tab's lists and the history panel's state are the project's.
        self.preview.clear();
        self.history.clear();
        // The revision dialogs' state and the release's warnings are the project's.
        self.revision = Default::default();
        self.messages.release_notes = None;
        // The migration report is the choice of the project it was made for.
        self.messages.migration = false;
        // The re-import's proposal and a waiting proposal or card are the project's.
        self.import.reimport_proposal = None;
        self.import.reimport_waiting = None;
    }

    /// `file.save` (Ctrl+S, the app menu's Save, the quick-access button): what is in front of the person
    /// ([`crate::actions::save_front`]): Parts' Save for the drawing or a part with something to save, with its one
    /// sentence or its question; else the project.
    pub(crate) fn act_save(&mut self) -> Outcome {
        match crate::actions::save_front(self) {
            crate::actions::SaveFront::Drawing | crate::actions::SaveFront::Part => {
                run_handler!(self, "parts.save", &serde_json::Map::new())
            }
            crate::actions::SaveFront::Project => self.save_project(),
        }
    }

    /// A person's save: with changes it takes today's date as the project's edited date (`Session::save`).
    pub(in crate::shell) fn save_project(&mut self) -> Outcome {
        let today = self.today_date();
        self.save_project_on(today)
    }

    /// Saves the project, writing `today` as its edited date when it has changes (`None`: a save a step makes
    /// itself, which keeps the date, as an approval's must to keep the content its sign-off covers).
    pub(in crate::shell) fn save_project_on(&mut self, today: Option<ew_api::catalog::Date>) -> Outcome {
        let frame: &mut Frame = self;
        let p = or_return!(crate::shell::gated_mut(&mut frame.project));
        p.session.set_today(today);
        let result = p.session.save();
        p.session.set_today(None);
        match result {
            Ok(saved) => {
                frame.record.saved_steps = frame.record.steps.clone();
                // A save is a marker line of the history panel.
                let rev = p.session.world().rev.0;
                self.markers.push(HistoryMarker {
                    rev,
                    text: strings::keyed(key!("marker-saved"), Vec::new()),
                });
                // Every save that wrote an unreleased format says so.
                self.warn_unreleased(saved.unstable);
                Outcome::Done
            }
            // The first save of a project of an older format asks once.
            Err(SaveError::UpgradeConsent { from }) => self.ask_upgrade(&from),
            Err(e) => {
                let out = self.fail_banner(Banner::of(
                    key!("error-save"),
                    &[strings::text(save_error_key(&e))],
                ));
                // After Decide later, a save held by the collisions shows their dialog again.
                if matches!(e, SaveError::ExternalCollisions) && self.dialog.is_none() {
                    self.open_collisions();
                }
                out
            }
        }
    }

    /// S1 as the toast of a write whose manifest is marked `unstable`.
    pub(crate) fn warn_unreleased(&mut self, unstable: bool) {
        if unstable {
            self.notify_toned(
                strings::text(key!("toast-saved-unreleased-format")).to_owned(),
                crate::notifications::NoteTone::Warning,
            );
        }
    }

    pub(crate) fn act_save_as(&mut self, p: &Map<String, Value>) -> Outcome {
        // A project whose damaged library copy a record names is not copied: the copy would not open.
        // One that no record names is left out of the copy, which says so.
        let damaged = self.project.as_ref().and_then(|p| p.session.damaged_copy());
        if let Some(d) = damaged.as_ref().filter(|d| !d.left_out) {
            return self.fail_banner(match (&d.device, &d.part) {
                (Some(device), Some((part, library))) => {
                    Banner::of(key!("error-save-as-damaged-copy"), &[device, part, library])
                }
                (Some(device), None) => Banner::of(key!("error-save-as-damaged-copy-unnamed"), &[device]),
                (None, _) => Banner::of(
                    key!("error-save-as-damaged-copy-record"),
                    &[&tools::rejected_words(&d.words)],
                ),
            });
        }
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => PathBuf::from(dir),
            Ok(None) => return self.need_path("file.save_as", Prompt::NewFolder, "dir", p),
        };
        let store = self.store_options();
        let project = or_return!(crate::shell::gated_mut(&mut self.project));
        match project.session.create(&dir, store) {
            Ok(()) => {
                let unstable = project.session.store().is_some_and(|s| s.writes_unstable());
                project.dir = dir.clone();
                project.name = dir_name(&dir);
                project.access = AccessMode::Edit;
                self.record.dir = Some(dir.clone());
                self.record.saved_steps = self.record.steps.clone();
                let opened = self.today_ms();
                self.settings.push_recent(&dir.to_string_lossy(), opened);
                self.save_settings();
                if let Some(d) = damaged {
                    self.collab.damaged = None;
                    self.refresh_state_banner();
                    let text = match left_out_copies(&d.left_out_words) {
                        Some(all) => {
                            strings::format(key!("toast-save-as-left-out-many"), &[&dir_name(&dir), &all])
                        }
                        None => strings::format(
                            key!("toast-save-as-left-out"),
                            &[&dir_name(&dir), &tools::rejected_words(&d.words)],
                        ),
                    };
                    self.notify_toned(text, crate::notifications::NoteTone::Warning);
                }
                self.warn_unreleased(unstable);
                Outcome::Done
            }
            Err(e) => self.fail_banner(Banner::of(key!("error-save-as"), &[&open_error_text(&e)])),
        }
    }

    /// `library.update_damaged` (the damaged-copy banner's Update from library): every damaged library
    /// copy an installed library holds is written from it, and the project opens again, writable when the integrity
    /// check passes, else read-only with its banner; a toast says what was updated and names the copies that were not.
    /// A refusal (another session holding the project among them) is a banner in words, nothing written.
    pub(crate) fn act_update_damaged(&mut self, p: &Map<String, Value>) -> Outcome {
        let leave = or_return!(self.leave_project("library.update_damaged", p));
        let project = or_return!(crate::shell::gated_mut(&mut self.project));
        let dir = project.dir.clone();
        let done = match project.session.update_damaged_copies() {
            Ok(done) => done,
            Err(refusal) => {
                return self.fail_banner(Banner::of(
                    key!("error-update-damaged"),
                    &[&tools::rejected_words(&refusal)],
                ));
            }
        };
        let outcome = self.open_dir(&leave, &dir, false);
        if outcome != Outcome::Done {
            return outcome;
        }
        // The toast names each copy written with its version.
        let updated = ew_api::comma_joined(done.updated);
        match (updated, ew_api::comma_joined(done.not_updated)) {
            (updated, Some(left)) => self.notify_toned(
                strings::format(
                    key!("toast-damaged-copies-not-updated"),
                    &[
                        &updated.as_ref().map(tools::rejected_words).unwrap_or_default(),
                        &tools::rejected_words(&left),
                    ],
                ),
                crate::notifications::NoteTone::Warning,
            ),
            (Some(updated), None) => self.notify_toned(
                strings::format(
                    key!("toast-damaged-copies-updated"),
                    &[&tools::rejected_words(&updated)],
                ),
                crate::notifications::NoteTone::Success,
            ),
            (None, None) => {}
        }
        Outcome::Done
    }

    pub(crate) fn act_close(&mut self, p: &Map<String, Value>) -> Outcome {
        let leave = or_return!(self.leave_project("file.close", p));
        self.close_project(&leave);
        self.parts_follow_project();
        Outcome::Done
    }

    /// `file.save_project`: the project, while the symbol editor shows and Save is the symbol's.
    pub(crate) fn act_save_project(&mut self) -> Outcome {
        self.save_project()
    }

    /// Whether the application should end (after `app.quit`).
    pub fn should_quit(&self) -> bool {
        self.state().quit
    }

    pub(crate) fn act_quit(&mut self, p: &Map<String, Value>) -> Outcome {
        let leave = or_return!(self.leave_project("app.quit", p));
        self.close_project(&leave);
        // What `discard` passed goes with the program.
        if self.drawing_unsaved() {
            self.drop_drawing_in_hand();
        }
        self.state_mut().quit = true;
        Outcome::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{ShellConfig, ShellModel};

    /// A cancelled import job shows its own text, not T1's internal error.
    #[test]
    fn a_cancelled_import_job_shows_the_cancel_text() {
        let dir = ew_testdir::Tmp::new("ew-vm-import-cancelled");
        let mut shell = ShellModel::new(Mode::Gui, ShellConfig::in_dir(&dir, "0.0.0-test"));
        let text = "The import of example.qet was cancelled; nothing was imported.";
        assert_eq!(
            shell.finish_import(
                JobEnd::Cancelled,
                "example.qet".to_owned(),
                dir.join("p.ew"),
                Vec::new()
            ),
            Outcome::Failed {
                message: text.to_owned()
            }
        );
        assert_eq!(shell.banner(), Some(text));
        assert!(shell.dialog().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod save_error_tests {
    use super::{SaveError, key, save_error_key, strings};

    /// A save refused at the manifest's ceiling says so in words and ends with what the user can do.
    #[test]
    fn the_generation_limit_names_the_limit_and_save_as() {
        let message = strings::format(
            key!("error-save"),
            &[strings::text(save_error_key(&SaveError::GenerationLimit))],
        );
        assert_eq!(
            message,
            "Saving failed: this project has been saved the greatest number of times its format allows; save it to a \
             new folder (Save as\u{2026}), which starts the count again."
        );
    }
}
