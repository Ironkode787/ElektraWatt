// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's part of the jobs and notifications (doc 16 §8.2, §8.3): the PDF export as a job with its entries and actions, the
//! notifications and their log, and the recovery dialog's answers.
//!
//! **Threads.** The `Session` never leaves this thread: `file.export_pdf` takes `Session::export_job` (a snapshot) and
//! hands it to a job of `ew_jobs`; nothing on the job's thread touches the shell. The end of a job is taken by
//! [`Whole::poll_jobs`] (the window calls it every frame, the script runner before every step) or, headless, by a
//! waiting `file.export_pdf` or `jobs.wait`. Polling makes no `Session` call.

use std::path::{Path, PathBuf};

use ew_api::commands::{
    AttachChildren, ChildSpec, DeleteSelection, KindName, SetFields, SetManyFields, TargetRef,
};
#[cfg(debug_assertions)]
use ew_api::ew_jobs::Gate;
use ew_api::ew_jobs::{JobEnd, Waker};
use ew_api::output::{ExportOptions, Id};
use ew_api::{AnyCommand, Recovery, Session};
use serde_json::{Map, Value};

use super::leave::Leave;
use super::said::Banner;
use super::whole::Whole;
use super::{
    AccessMode, Dialog, HistoryMarker, Mode, Outcome, Project, Prompt, Record, dir_name, failed,
    open_error_text, string_param,
};
use crate::jobs::{ExportDone, JobKind, JobStatus, JobsState};
use crate::layout::PaneKind;
use crate::notifications::{Note, NoteTone, Notification, NotificationLog, Offer, Run, Validity};
use crate::shell::Frame;
use crate::strings;
use crate::strings::Key;
use crate::{count_key, key};

/// The key of a placement's toast that names the wires it made ([`Frame::notify_wired`]).
const WIRED: &str = "wired";

/// A `uint` parameter: `Ok(None)` when absent, `Err` when present with another type.
fn uint_param(p: &Map<String, Value>, name: &str) -> Result<Option<u64>, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .map(Some)
            .ok_or_else(|| failed(key!("error-bad-param"), &[name])),
    }
}

/// A `bool` parameter with its default.
pub(super) fn bool_param(p: &Map<String, Value>, name: &str, default: bool) -> Result<bool, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// An export's pages by kind in words ("1 drawing page and 10 report pages"): the drawing pages, the
/// section divider pages and the report pages that it has, each count with its plural form.
fn page_words(done: &ExportDone) -> String {
    let kinds = done.kinds;
    let reports = done.pages.saturating_sub(kinds.drawing + kinds.dividers);
    let parts: Vec<String> = [
        (kinds.drawing, crate::count_key!("export-pages-drawing")),
        (kinds.dividers, crate::count_key!("export-pages-divider")),
        (reports, crate::count_key!("export-pages-report")),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, key)| strings::format_count(key, n))
    .collect();
    if parts.is_empty() {
        return strings::format_count(crate::count_key!("export-pages-drawing"), 0);
    }
    strings::and_list(&parts)
}

/// The numbers `1, 2 and 3` of a refusal that names the valid ones.
fn number_list(numbers: &[u64]) -> String {
    let texts: Vec<String> = numbers.iter().map(u64::to_string).collect();
    if texts.is_empty() {
        return strings::text(key!("list-none")).to_owned();
    }
    strings::and_list(&texts)
}

/// The `file://` URL of a local file or folder (the privacy file, the log folder): the path's characters outside the
/// unreserved set percent-encoded, so nothing in a folder name can leave the URL.
pub(crate) fn file_url_of(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    let encoded = encode_path(path);
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Percent-encodes every byte of `path` that is not unreserved (`A-Z a-z 0-9 - . _ ~`) or a path separator, a
/// Windows drive's colon after one letter excepted, so that nothing in a directory name can end the URL or be read as
/// part of a command line (`&`, `^`, `%`, quotes, spaces, `#`, `?`, non-ASCII).
pub(in crate::shell) fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for (i, byte) in path.bytes().enumerate() {
        let drive_colon = byte == b':'
            && i == 1
            && path.as_bytes()[0].is_ascii_alphabetic()
            && matches!(path.as_bytes().get(2), None | Some(b'/'));
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') || drive_colon {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The export target made absolute when the job starts (against the working directory), so the entry's path and
/// Open PDF's path name the written file even when a script passed a relative path. A path `std::path::absolute` cannot handle (an empty one) stays as it is.
pub(super) fn absolute_target(path: PathBuf) -> PathBuf {
    std::path::absolute(&path).unwrap_or(path)
}

/// Whether `target` lies inside the project directory `dir`: compared on the canonical paths when both exist, else on
/// the absolute ones (component by component, so `p.ew2` is not inside `p.ew`).
pub(super) fn inside(dir: &Path, target: &Path) -> bool {
    let folder = target.parent().unwrap_or(target);
    match (std::fs::canonicalize(dir), std::fs::canonicalize(folder)) {
        (Ok(d), Ok(f)) => f.starts_with(d),
        _ => match (std::path::absolute(dir), std::path::absolute(folder)) {
            (Ok(d), Ok(f)) => f.starts_with(d),
            _ => false,
        },
    }
}

impl Frame {
    // -----------------------------------------------------------------------------------------------------------
    // Getters

    /// The jobs and the Jobs pane's entries.
    pub fn jobs(&self) -> &JobsState {
        &self.jobs
    }

    /// Whether the Jobs pane is in the layout.
    pub fn jobs_shown(&self) -> bool {
        self.panes.layout.panes().contains(&PaneKind::Jobs)
    }

    /// The notifications: the visible toasts and the log.
    pub fn notifications(&self) -> &NotificationLog {
        &self.notes
    }

    /// The newest visible toast.
    pub fn toast(&self) -> Option<&Notification> {
        self.notes.newest_visible()
    }
}

impl Whole {
    /// Whether `n`'s action is valid now: Undo while the step it reports is the next undo step of the same
    /// project session; Open while the file it names was written in this session. `false` without an action.
    pub fn notification_valid(&self, n: &Notification) -> bool {
        n.action().is_some_and(|a| self.note_action_reason(n, a).is_ok())
    }

    /// Whether the offer `word` of `n` can run, else why not: Undo while its step is the next undo step, Open
    /// always, Show changes while its history entry is still there, a tip's action while its project session is
    /// open, an offer on a page while the page is there (on show, where it acts on the page on show), Back to the
    /// editor while the draft is kept.
    ///
    /// # Errors
    ///
    /// The reason key: the project closed since, a later change, the history entry gone, the draft discarded.
    pub fn note_action_reason(&self, n: &Notification, word: &str) -> Result<(), Key<'static>> {
        let session = |epoch: u64| {
            self.project
                .as_ref()
                .filter(|p| p.epoch == epoch)
                .map(|p| &p.session)
                .ok_or(key!("reason-action-project-closed"))
        };
        let ok = |valid: bool, why: Key<'static>| if valid { Ok(()) } else { Err(why) };
        let Some(offer) = n.offer(word) else {
            return Err(key!("reason-action-expired"));
        };
        match &offer.validity {
            Validity::Always => Ok(()),
            Validity::Page { epoch, page, shown } => {
                session(*epoch)?;
                let there = if *shown {
                    self.focused_page_id() == Some(*page)
                } else {
                    self.page_rows().iter().any(|r| r.id == *page)
                };
                ok(there, key!("reason-action-expired"))
            }
            Validity::History { epoch, entry, rev } => ok(
                session(*epoch)?
                    .history()
                    .entries()
                    .get(*entry)
                    .is_some_and(|e| e.rev().0 == *rev),
                key!("reason-action-history-gone"),
            ),
            Validity::Undo { epoch, cursor, rev } => {
                let h = session(*epoch)?.history();
                ok(
                    h.cursor() == *cursor
                        && cursor
                            .checked_sub(1)
                            .and_then(|i| h.entries().get(i))
                            .is_some_and(|e| e.rev().0 == *rev),
                    key!("reason-action-undo-later"),
                )
            }
            Validity::Session { epoch } => session(*epoch).map(|_| ()),
            Validity::SymbolDraft => ok(
                self.kept_symbol_editor().is_some(),
                key!("reason-action-draft-gone"),
            ),
        }
    }
}

impl Frame {
    /// The history's marker lines of the open project session (exports, recoveries), in the order they were added.
    pub fn markers(&self) -> &[HistoryMarker] {
        &self.markers
    }

    /// The written file the window must hand to the system's file opener (Open PDF), taken once: its path, never a
    /// `file://` URL (the URL handed to Windows' URL handler opened nothing).
    pub fn take_open_request(&mut self) -> Option<PathBuf> {
        self.jobs.open_request.take()
    }

    /// The web address the window must hand to the system's browser, taken once.
    pub fn take_address_request(&mut self) -> Option<String> {
        self.jobs.address_request.take()
    }

    /// Takes the toast `serial` off the screen (the window's 8 seconds, or its Close button); the log keeps it.
    pub fn dismiss_toast(&mut self, serial: u64) {
        self.notes.dismiss(serial);
    }

    /// The window's repaint request, called by a job after each progress report and at its end.
    pub fn set_job_waker(&mut self, waker: Option<Waker>) {
        self.jobs.waker = waker;
    }

    /// Holds the jobs from now on, as a session record's replay runs (doc 16 §3.11): every export waits before it
    /// writes its file, and no poll takes a print build's end, until the record's wait line that names it takes it
    /// ([`Frame::take_job_ends`], `Whole::take_print_end`). A cancel before then is seen as the window saw
    /// it.
    pub fn hold_jobs(&mut self) {
        self.jobs.hold();
    }

    /// The test gate of the jobs started from now on (a debug build's; the product never sets one).
    #[cfg(debug_assertions)]
    pub fn set_job_gate_for_tests(&mut self, gate: Option<Gate>) {
        self.jobs.hooks.gate = gate;
    }

    /// A test fault of the export jobs started from now on (a debug build's): `Some("sibling")` makes the body panic
    /// right after the sibling file is written and synced, before the rename; `Some("table-read")` makes the table
    /// import's read panic inside its guard.
    #[cfg(debug_assertions)]
    pub fn set_job_panic_for_tests(&mut self, at: Option<&'static str>) {
        self.jobs.hooks.panic_at = at;
    }

    // -----------------------------------------------------------------------------------------------------------
    // Notifications

    /// Shows `text` as a toast of `key` and logs it (the toasts of edits map to key `edit`); `undo` offers Undo of the step
    /// just committed, valid while it is the next undo step.
    pub(super) fn notify_with(&mut self, text: String, key: &'static str, undo: bool) {
        let undo = if undo { self.undo_offer() } else { None };
        self.notes.push(Note::new(key, text).offering([undo]));
    }

    /// Says which ports `closes` closed and with which plug (doc 11 §8.4 rules 7 and 8), with Undo.
    pub(super) fn notify_closed(&mut self, closes: &[ew_api::commands::ClosePort]) {
        let words = (self.project_session().map(|s| s.closed_words(closes))).unwrap_or_default();
        if !words.is_empty() {
            let words: Vec<String> = words.iter().map(strings::render).collect();
            self.notify(words.join(" "), true);
        }
    }

    /// Shows `text` as a toast: what a command did that the page does not show by itself (a new strip, the
    /// wires a placement drew); `undo` offers Undo. The toasts of these callers share the key `edit`, so a
    /// newer one replaces an older one on screen; every one enters the notifications log.
    pub(super) fn notify(&mut self, text: String, undo: bool) {
        self.notify_with(text, "edit", undo);
    }

    /// Shows a placement's sentences `made` that name the wires it made, with Undo, as a toast of key `wired`: the next
    /// placement's toast (key `edit`) leaves it up, and the next placement that made wires adds its sentences to it,
    /// so no wire made goes unsaid.
    /// `without` is its last sentence, the way to place without wires, said once at the end.
    pub(super) fn notify_wired(&mut self, made: Vec<String>, without: String) {
        let mut sentences = match self.notes.visible().iter().find(|n| n.key == WIRED) {
            Some(earlier) => {
                let mut earlier = earlier.sentences.clone();
                if earlier.last() == Some(&without) {
                    earlier.pop();
                }
                earlier
            }
            None => Vec::new(),
        };
        sentences.extend(made);
        sentences.push(without);
        let undo = self.undo_offer();
        self.notes.push(Note::of(WIRED, sentences).offering([undo]));
    }

    /// What keeps an action offered on the current top undo step valid: while that step is the next undo step.
    pub(super) fn undo_validity(&self) -> Option<Validity> {
        self.project.as_ref().and_then(|p| {
            let h = p.session.history();
            let cursor = h.cursor();
            let rev = h.entries().get(cursor.checked_sub(1)?)?.rev().0;
            Some(Validity::Undo {
                epoch: p.epoch,
                cursor,
                rev,
            })
        })
    }

    /// [`Self::undo_validity`], but `None` when the action on hand committed no step (the top entry is from an
    /// earlier action, so offering Undo on this action's toast would undo the step before).
    pub(super) fn committed_undo_validity(&self) -> Option<Validity> {
        let v = self.undo_validity()?;
        let Validity::Undo { epoch, rev, .. } = v else {
            return None;
        };
        if let Some(Some((before_epoch, before_rev))) = self.notes.action_rev()
            && before_epoch == epoch
            && rev <= before_rev
        {
            return None;
        }
        Some(v)
    }

    /// Undo of the step just committed in this action, valid while that step is the next undo step; `None` when the
    /// action committed nothing.
    pub(super) fn undo_offer(&self) -> Option<Offer> {
        self.committed_undo_validity().map(Offer::undo)
    }

    /// What keeps an offer valid while the open project session lasts.
    pub(super) fn session_validity(&self) -> Option<Validity> {
        self.project
            .as_ref()
            .map(|p| Validity::Session { epoch: p.epoch })
    }

    /// What keeps an offer on page `page` valid: while the project session lasts and the page is in it; with `shown`,
    /// while it is the page on show.
    pub(super) fn page_validity(&self, page: ew_api::output::Uuid, shown: bool) -> Option<Validity> {
        self.project.as_ref().map(|p| Validity::Page {
            epoch: p.epoch,
            page,
            shown,
        })
    }

    /// The offer `word` with the label of `label`, the actions `steps` with their parameters, valid while the
    /// project session lasts.
    pub(super) fn session_offer(
        &self,
        word: &'static str,
        label: Key<'static>,
        steps: Vec<(&'static str, Value)>,
    ) -> Option<Offer> {
        self.session_validity()
            .map(|v| Offer::steps(word, label, v, steps))
    }

    /// Rack… (a valve terminal's Positions…): the view of station `station`, offered while the project session lasts.
    pub(super) fn rack_offer(&self, station: ew_api::output::Uuid) -> Option<Offer> {
        self.session_offer(
            "rack",
            self.rack_label(station),
            vec![(
                "plc.rack_editor",
                serde_json::json!({ "station": station.to_string() }),
            )],
        )
    }

    /// Go to page: page `page` (an Undo or a Redo changed it, and it is not the page on show), offered while it is in
    /// the project.
    pub(super) fn go_to_offer(&self, page: ew_api::output::Uuid) -> Option<Offer> {
        let folio = self
            .page_rows()
            .iter()
            .find(|r| r.id == page)
            .map(|r| r.folio.clone());
        folio.zip(self.page_validity(page, false)).map(|(folio, v)| {
            Offer::steps(
                "go_to",
                key!("note-action-go-to-page"),
                v,
                vec![("page.goto", serde_json::json!({ "folio": folio }))],
            )
        })
    }

    /// Shows `text` as a toast of key `edit` that offers `offer` (the rack of a station, Route these too… on a page,
    /// Swap two valves, Show item numbers, Fit the layout to the sheet, New station…).
    pub(super) fn notify_offer(&mut self, text: String, offer: Option<Offer>) {
        self.notes.push(Note::new("edit", text).offering([offer]));
    }

    /// Shows `text` as a toast of key `edit` with Undo of the step just committed and `offer` (Use it now).
    pub(super) fn notify_undo_and(&mut self, text: String, offer: Option<Offer>) {
        let undo = self.undo_offer();
        self.notes.push(Note::new("edit", text).offering([undo, offer]));
    }

    /// Shows `text` as a toast of key `edit` with Undo (the step just made) and Go to page `page`.
    pub(super) fn notify_undo_or_go_to(&mut self, text: String, page: ew_api::output::Uuid) {
        if self.project.is_none() {
            return;
        }
        let undo = self.undo_offer();
        let go_to = self.go_to_offer(page);
        self.notes.push(Note::new("edit", text).offering([undo, go_to]));
    }

    /// Shows `text` as a toast of key `key` for the `files` an export wrote to `folder`: Open, which opens `file` (the one
    /// a person looks at first) with the system's program, named where the export wrote several, and Show in folder
    /// ([`written_offers`]).
    pub(super) fn notify_written(
        &mut self,
        text: String,
        key: &'static str,
        (file, files): (PathBuf, usize),
        folder: PathBuf,
    ) {
        self.notes
            .push(Note::new(key, text).offering(written_offers(file, Some(folder), files > 1)));
    }

    /// Shows `text` as a toast of key `key` with Show in folder, which opens `folder` in the system's file manager.
    pub(super) fn notify_folder(&mut self, text: String, key: &'static str, folder: PathBuf) {
        let offer = Offer::new(
            "show_folder",
            strings::text(key!("toast-show-folder")).to_owned(),
            Validity::Always,
            Run::Open(folder),
        );
        self.notes.push(Note::new(key, text).offering([Some(offer)]));
    }

    /// Asks the window to open `path` with the system (a folder in its file manager); headless there is no opener. A file
    /// or folder moved or deleted since it was written is said in words first (the system says nothing, or that it
    /// could not open it).
    pub(super) fn open_with_system(&mut self, path: PathBuf) -> Outcome {
        if !path.exists() {
            return Outcome::refused(key!("reason-written-gone"));
        }
        match self.mode {
            Mode::Headless => Outcome::refused(key!("reason-no-opener")),
            Mode::Gui => {
                self.jobs.open_request = Some(path);
                Outcome::Done
            }
        }
    }

    /// Asks the window to open the web address `url` in the system's browser: a document of a part, and only an `http`
    /// or `https` address with a host and no user name, whatever the file that holds it says
    /// ([`ew_api::web_address_refusal`]).
    pub(super) fn open_address(&mut self, url: String) -> Outcome {
        if let Some(reason) = ew_api::web_address_refusal(&url) {
            return Outcome::Refused { reason };
        }
        match self.mode {
            Mode::Headless => Outcome::refused(key!("reason-no-opener")),
            Mode::Gui => {
                self.jobs.address_request = Some(url);
                Outcome::Done
            }
        }
    }

    /// Shows a result's `text` as a toast of key `edit` whose icon follows `tone` (the check's worst severity).
    pub(super) fn notify_toned(&mut self, text: String, tone: NoteTone) {
        self.notes.push(Note::new("edit", text).toned(tone));
    }

    /// `notifications.show {on?}` (View ▸ Notifications, the status bar's field): the log popup.
    pub(crate) fn act_notifications_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let want = or_return!(bool_param(p, "on", !self.notes.popup));
        self.notes.popup = want;
        Outcome::Done
    }
}

/// `text`, what an export wrote (`files` of them), after the sentence that it took the place of an earlier file of that
/// name (`replaced`), which no undo brings back: first, as a long folder at the end of `text` cuts a toast short.
pub(in crate::shell) fn said_replaced(text: String, files: usize, replaced: bool) -> String {
    if replaced {
        format!(
            "{} {text}",
            strings::format_count(count_key!("toast-export-replaced"), files)
        )
    } else {
        text
    }
}

impl Whole {
    /// `notifications.run {entry?, action}`: a log entry's action while it is valid; without `entry`, the newest
    /// entry's that offers `action`.
    pub(crate) fn act_notifications_run(&mut self, p: &Map<String, Value>) -> Outcome {
        let word = match string_param(p, "action") {
            Err(e) => return e,
            Ok(Some(word)) => word.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["action"]),
        };
        // Without `entry`, the newest message that offers `action`: the button a person presses on the toast in
        // front, which a script cannot name by its serial.
        let serial = match uint_param(p, "entry") {
            Err(e) => return e,
            Ok(Some(n)) => n,
            Ok(None) => match self
                .notes
                .serials()
                .into_iter()
                .rev()
                .find(|s| self.notes.get(*s).is_some_and(|n| n.offer(&word).is_some()))
            {
                Some(s) => s,
                None => return failed(key!("error-no-such-action"), &[&word]),
            },
        };
        let Some(entry) = self.notes.get(serial).cloned() else {
            return failed(
                key!("error-unknown-notification"),
                &[&serial.to_string(), &number_list(&self.notes.serials())],
            );
        };
        if entry.offer(&word).is_none() {
            return failed(key!("error-no-such-action"), &[&word]);
        }
        self.run_action_of(&entry, &word)
    }

    /// Runs `entry`'s offer `word`: refused with its reason when it can no longer run. Undo undoes the step (the toast
    /// goes); Open hands the file to the system's opener; the generic offer's actions run in their order (the toast
    /// goes; a `once` offer is spent).
    fn run_action_of(&mut self, entry: &Notification, word: &str) -> Outcome {
        if let Err(reason_key) = self.note_action_reason(entry, word) {
            return Outcome::Refused {
                reason: reason_key.into(),
            };
        }
        // An offer that its first run spent is gone (`entry` is the log's copy; the log knows it is spent).
        let spent = self
            .notes
            .get(entry.serial)
            .and_then(|n| n.offer(word))
            .is_some_and(|o| o.spent);
        let Some(offer) = entry.offer(word).cloned().filter(|_| !spent) else {
            return Outcome::refused(key!("reason-action-expired"));
        };
        match offer.run {
            Run::Undo => {
                // The toast's Undo is spent: it goes from the screen.
                self.notes.dismiss(entry.serial);
                self.history.unsaid = true;
                let out = self.dispatch("edit.undo", &Value::Null);
                self.history.unsaid = false;
                out
            }
            Run::Open(path) => self.open_with_system(path),
            // Route these too…: on the page it names, while that page is on show (its validity).
            Run::RouteHis => {
                self.notes.dismiss(entry.serial);
                self.route_his_card()
            }
            // Two valves swap their positions: the first takes the second's, the second the first's.
            Run::Swap { device, holder } => {
                self.notes.dismiss(entry.serial);
                let seat = self.project_session().and_then(|s| {
                    let h = s.query().devices().get(holder.to_string().parse().ok()?)?.clone();
                    Some((h.parent?.as_uuid(), h.position?))
                });
                let Some((parent, position)) = seat else {
                    return Outcome::refused(key!("reason-action-expired"));
                };
                self.run_logged(&AttachChildren {
                    parent: Id::from_uuid(parent),
                    children: vec![ChildSpec {
                        device: Id::from_uuid(device),
                        position: Some(position),
                    }],
                    swap: true,
                })
            }
            Run::Steps { steps, once, keeps } => {
                if !keeps {
                    self.notes.dismiss(entry.serial);
                }
                if once {
                    self.notes.spend(entry.serial, word);
                }
                let mut out = Outcome::Done;
                for (action, params) in &steps {
                    out = self.dispatch(action, params);
                    if out != Outcome::Done {
                        break;
                    }
                }
                if out == Outcome::Done && word == "connect" {
                    self.route_connected();
                }
                out
            }
        }
    }

    /// Lays the wire the last step drew along the way Route gives it, in the same undo step; a wire Route finds no way
    /// for says so.
    fn route_connected(&mut self) {
        let Some(session) = self.project_session() else {
            return;
        };
        let drawn = session.history().entries().last().and_then(|e| e.changes().ok());
        let ids: Vec<_> = (drawn.iter().flat_map(|d| &d.changes))
            .filter(|c| c.key.0.name() == "connection")
            .map(|c| c.key.1.as_uuid())
            .collect();
        // The page the wire is on, whatever page is on show by now.
        let page = (ids.iter())
            .find_map(|w| session.query().connections().get(Id::from_uuid(*w))?.page)
            .map(|p| p.as_uuid());
        let folio = page.and_then(|p| {
            self.page_rows()
                .iter()
                .find(|r| r.id == p)
                .map(|r| r.folio.clone())
        });
        let lost = folio.map_or(0, |folio| self.route_in_step(&folio, ids));

        if lost > 0 {
            let text = strings::format_count(count_key!("toast-wires-unrouted"), lost);
            self.notify(text, true);
        }
    }
}

impl Frame {
    /// Shows a paste's `text` with its Undo and Keep, which freezes each tag of `kept` (a device and its tag before the
    /// paste) as it read, both valid while the paste is the next undo step. Keep is left out when no tag can be read
    /// back as typed; its label names the tag when it keeps one.
    pub(super) fn notify_keep_tags(&mut self, text: String, kept: &[(ew_api::output::Uuid, String)]) {
        let edits: Vec<SetFields> = self.project_session().map_or_else(Vec::new, |s| {
            kept.iter()
                .filter_map(|(d, tag)| {
                    let parsed = s.parse_field_input("device", "tag.frozen", tag).ok()?;
                    (!parsed.value.is_null()).then(|| SetFields {
                        kind: KindName::Device,
                        targets: vec![Id::from_uuid(*d)],
                        path: "tag.frozen".to_owned(),
                        value: parsed.value,
                        copies: Vec::new(),
                    })
                })
                .collect()
        });
        if edits.is_empty() {
            self.notify(text, true);
            return;
        }
        // Its label names the one tag it keeps ("Keep -X1021").
        let label = match kept {
            [(_, tag)] => strings::format(key!("note-action-keep-tag"), &[tag]),
            _ => strings::text(key!("note-action-keep-tags")).to_owned(),
        };
        let Ok(keep_all) = AnyCommand::of(&SetManyFields {
            edits,
            copies: Vec::new(),
        }) else {
            self.notify(text, true);
            return;
        };
        let step = crate::notifications::command_step(&keep_all);
        let keep = self.committed_undo_validity().map(|v| {
            Offer::steps("keep_tag", key!("note-action-keep-tags"), v, vec![step])
                .once()
                .labelled(label)
        });
        self.notes
            .push(Note::new("edit", text).offering([self.undo_offer(), keep]));
    }

    /// The `edit.delete` of the terminals and cables `left` and of each strip that would keep none of its terminals and
    /// draws nothing itself (a strip's segment), in one step.
    pub(super) fn removal_command(&self, left: &[ew_api::output::Uuid]) -> Option<DeleteSelection> {
        let session = self.project_session()?;
        let q = session.query();
        let idx = q.idx();
        let device = |id: ew_api::output::Uuid| TargetRef {
            kind: KindName::Device,
            id: Id::from_uuid(id),
        };
        let mut targets: Vec<TargetRef> = left.iter().map(|d| device(*d)).collect();
        let strips: std::collections::BTreeSet<_> = left
            .iter()
            .filter_map(|t| {
                q.devices()
                    .get(t.to_string().parse().ok()?)?
                    .aspects
                    .terminal
                    .as_ref()
                    .map(|a| a.strip)
            })
            .collect();
        for strip in strips {
            let emptied = idx.terminals_of_strip(strip).all(|t| left.contains(&t.as_uuid()));
            let drawn = idx
                .functions_of_device(strip)
                .any(|f| idx.reps_of_function(f).next().is_some());
            if emptied && !drawn {
                targets.push(device(strip.as_uuid()));
            }
        }
        (!targets.is_empty()).then_some(DeleteSelection { targets })
    }

    /// Shows the toast that the parts list leaves out the devices without a part, when there are any:
    /// how many, with Select them and Type not known yet….
    #[inline(never)]
    pub(super) fn notify_unlisted(&mut self) {
        let Some(devices) = self
            .project_session()
            .map(|s| ew_api::output::unlisted_devices(&s.query()))
        else {
            return;
        };
        let text = match devices.len() {
            0 => return,
            n => strings::format_count(crate::count_key!("toast-parts-unlisted"), n),
        };
        let select: Vec<ew_api::output::Uuid> = devices.iter().map(|d| d.as_uuid()).collect();
        // Its own key, so it stands beside the toast of the step that added the list (with its Undo). Beside Select
        // them, Type not known yet… lists them by a description.
        let offers = [
            self.session_offer(
                "select_unlisted",
                key!("note-action-select-unlisted"),
                vec![
                    crate::notifications::select_step(&select),
                    ("props.focus", Value::Null),
                ],
            ),
            self.session_offer(
                "list_unlisted",
                key!("action-part-placeholder"),
                vec![
                    crate::notifications::select_step(&select),
                    ("part.placeholder", serde_json::json!({})),
                ],
            ),
        ];
        self.notes.push(Note::new("unlisted", text).offering(offers));
    }
}

impl Frame {
    /// `toast.dismiss`: the newest visible toast goes (the log keeps it).
    pub(crate) fn act_toast_dismiss(&mut self) -> Outcome {
        if let Some(serial) = self.notes.newest_visible().map(|n| n.serial) {
            self.notes.dismiss(serial);
        }
        Outcome::Done
    }
}

impl Whole {
    /// `file.export_dxf {dir?, confirm?, wait?}` (Output ▸ Export DXF…, doc 09 §4.9): the DXF set as a job writing
    /// every page and the pictures they name into the folder `dir` as a whole. A folder that holds files no earlier
    /// DXF export wrote is refused before the job starts, so no file of the user's is ever removed; one that holds an
    /// earlier set is replaced only with `confirm` (the window asks first).
    pub(crate) fn act_export_dxf(&mut self, p: &Map<String, Value>) -> Outcome {
        let dir = match string_param(p, "dir") {
            Err(e) => return e,
            Ok(Some(dir)) => absolute_target(PathBuf::from(dir)),
            Ok(None) => return self.need_path("file.export_dxf", Prompt::SaveDxf, "dir", p),
        };
        let (wait, confirm) = match (bool_param(p, "wait", true), bool_param(p, "confirm", false)) {
            (Ok(w), Ok(c)) => (w, c),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return failed(key!("error-bad-param"), &["dir"]);
        };
        if self
            .jobs
            .entries()
            .any(|e| e.is_running() && matches!(e.kind, JobKind::Pdf | JobKind::Table | JobKind::Dxf))
        {
            return Outcome::refused(key!("reason-export-running"));
        }
        // A set renamed over a folder of the open project would damage it; the project's own folder (or one that holds
        // it) holds other files, which the next check refuses.
        if inside(&project.dir, &dir) {
            return Outcome::refused(key!("reason-export-into-project"));
        }
        // The first file no earlier set wrote, by its name; a folder that cannot be read, by the cause.
        match ew_api::file::foreign_entry(&dir, &ew_api::output::DXF_SET_EXTENSIONS) {
            Ok(None) => {}
            Ok(Some(name)) => {
                return Outcome::Refused {
                    reason: strings::keyed(key!("reason-export-dxf-folder"), vec![name.into()]),
                };
            }
            Err(ew_api::file::FileSetError::Io { error, .. }) => {
                return Outcome::Failed {
                    message: crate::jobs::io_cause(&error),
                };
            }
            Err(ew_api::file::FileSetError::Foreign(name)) => {
                return Outcome::Refused {
                    reason: strings::keyed(key!("reason-export-dxf-folder"), vec![name.into()]),
                };
            }
        }
        // An earlier set's files may hold a person's later edits in a CAD program: the window asks before they go
        // (doc 16a §6.12), a script says `confirm`.
        let files = std::fs::read_dir(&dir).map_or(0, |d| {
            d.flatten()
                .filter(|e| e.file_name() != ew_api::file::FILE_SET_MARK)
                .count()
        });
        if files > 0 && !confirm {
            return match self.mode {
                Mode::Headless => failed(key!("error-export-dxf-confirm"), &[]),
                Mode::Gui => self.open_dialog(Dialog::ConfirmReplaceDxf {
                    dir: dir.to_string_lossy().into_owned(),
                    folder: name,
                    files,
                }),
            };
        }
        // The confirmation gives way.
        if matches!(&self.dialog, Some(Dialog::ConfirmReplaceDxf { .. })) {
            self.dialog = None;
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let rev = project.session.world().rev.0;
        let epoch = project.epoch;
        let job = project.session.export_dxf_job(&ExportOptions::default());
        self.count(|c| c.export_job += 1);
        let number = match self.jobs.start_dxf(job, dir, name, rev, epoch) {
            Ok(n) => n,
            Err(_) => {
                return self.fail_banner(Banner::of(
                    key!("error-export"),
                    &[strings::text(key!("error-no-thread"))],
                ));
            }
        };
        if self.mode == Mode::Headless && wait {
            return self.wait_job(number);
        }
        Outcome::Done
    }
}

impl Whole {
    /// Takes the ends of the jobs that have finished (the window every frame, the script runner before every step).
    /// An export a replay holds ([`Frame::hold_jobs`]) is left to the wait line that names it, also when it ended
    /// before its hold (a failure before it wrote): a poll that took that end left the line nothing to take. Makes no
    /// `Session` call.
    pub fn poll_jobs(&mut self) {
        // The print pre-dialog's build too.
        self.poll_print();
        // And the import's, and a drawing import's.
        self.poll_import();
        self.poll_drawing();
        self.poll_reads();
        // And the look for the recent projects' folders.
        self.poll_recent_look();
        let ended: Vec<(u64, JobEnd<ExportDone>)> = self
            .jobs
            .entries
            .iter_mut()
            .filter(|e| e.held.is_none())
            .filter_map(|e| {
                let end = e.handle.as_mut()?.try_end()?;
                e.handle = None;
                Some((e.number, end))
            })
            .collect();
        for (number, end) in ended {
            self.finish_job(number, end);
        }
        self.run_reader(false);
    }

    /// Waits for every running job and takes its end (its entry, notification and marker), as `jobs.wait` does for
    /// one. The headless runner calls it at the end of a run, before its unsaved-changes check, so a script whose
    /// export did not wait (`wait: false`) still writes its file, and its transcript, file and log are the same on
    /// every run.
    ///
    /// Returns, in job order, the notification texts of the failed, cancelled or panicked ends that no step waited
    /// for, whether their end was taken now or by an earlier poll: the runner prints each as
    /// `error: <text>` and exits 1. Which poll took an end depends on timing; this list does not.
    pub fn wait_jobs(&mut self) -> Vec<String> {
        // A replay's held exports go on to their ends.
        self.jobs.let_all_go();
        // The reader's pages are drawn.
        self.run_reader(true);
        // A running drawing import ends in its dialog, page or underlay, a running read in its import's.
        self.wait_drawing();
        self.wait_reads();
        self.wait_recent_look();
        // A running import job ends in its card.
        if let Some(pending) = self.import.job.take() {
            let end = pending.job.wait();
            let _ = self.finish_import(end, pending.name, pending.dir, pending.library_notes);
        }
        // So does a running re-import job.
        if let Some(pending) = self.import.reimport_job.take() {
            let end = pending.job.wait();
            let _ = self.finish_reimport(end, pending.name, pending.path, pending.epoch);
        }
        let running: Vec<u64> = self
            .jobs
            .entries()
            .filter(|e| e.handle.is_some())
            .map(|e| e.number)
            .collect();
        for number in running {
            if let Some(handle) = self.jobs.get_mut(number).and_then(|e| e.handle.take()) {
                let end = handle.wait();
                let _ = self.finish_job(number, end);
            }
        }
        self.jobs
            .entries()
            .filter_map(|e| e.unseen_failure.clone())
            .collect()
    }
}

impl Frame {
    /// Takes the ends of the running exports of `kinds` (each the word of its kind, [`JobKind::word`]) in their order,
    /// each as a step that waits for it does ([`Frame::wait_job`]): a session record's wait line (doc 16 §3.11),
    /// which names the jobs whose ends the window took, in the order it took them. A job's number is no name for it
    /// there: a print the platform runs takes one in a frame, which a replay runs at other lines. Its kind is: the
    /// exports refuse a second of a kind while one runs. Each goes on past a replay's hold for it, and no other job
    /// does. Returns the kinds among them of which no export runs here.
    pub fn take_job_ends<K: AsRef<str>>(&mut self, kinds: &[K]) -> Vec<String> {
        let mut absent = Vec::new();
        for kind in kinds {
            let kind = kind.as_ref();
            let running = self
                .jobs
                .entries()
                .find(|e| e.handle.is_some() && e.kind.word() == kind)
                .map(|e| e.number);
            match running {
                Some(number) => {
                    let _ = self.wait_job(number);
                }
                None => absent.push(kind.to_owned()),
            }
        }
        absent
    }

    /// Waits for job `number` and takes its end; the step's outcome by the end. The waiting step sees
    /// the end, so it is not an unseen failure, also when a poll took the end before this step; the
    /// entry is marked as waited for, whatever its end.
    pub(super) fn wait_job(&mut self, number: u64) -> Outcome {
        let Some(handle) = self.jobs.get_mut(number).and_then(|e| e.handle.take()) else {
            if let Some(entry) = self.jobs.get_mut(number) {
                entry.unseen_failure = None;
                entry.waited = true;
            }
            return Outcome::Done;
        };
        self.jobs.let_go(number);
        let end = handle.wait();
        let outcome = self.finish_job(number, end);
        if let Some(entry) = self.jobs.get_mut(number) {
            entry.unseen_failure = None;
            entry.waited = true;
        }
        outcome
    }

    /// The end of job `number`: its entry's status, the notification, the history marker. Returns the
    /// outcome a waiting step reports.
    pub(super) fn finish_job(&mut self, number: u64, end: JobEnd<ExportDone>) -> Outcome {
        let current = self.project.as_ref().map(|p| (p.epoch, p.session.world().rev.0));
        let Some(entry) = self.jobs.get_mut(number) else {
            return Outcome::Done;
        };
        entry.handle = None;
        let same_session = current.is_some_and(|(epoch, _)| epoch == entry.epoch);
        // A failure shows in the failure's tone; a cancel is no failure.
        let tone = matches!(end, JobEnd::Failed(_) | JobEnd::Panicked).then_some(NoteTone::Error);
        let mut drawn_whole = Vec::new();
        let (status, text, action, outcome) = match end {
            JobEnd::Done(done) => {
                let kib = done.bytes.div_ceil(1024);
                let now = current
                    .filter(|(epoch, rev)| *epoch == entry.epoch && *rev != entry.rev)
                    .map(|(_, rev)| rev);
                // The file's name, the page count, the size and the folder it is in;
                // a DXF set's folder, which holds one file per page.
                // A table has no pages; its end says the size only.
                let table = entry.kind == JobKind::Table;
                // A DXF set's end says that its folder holds DXF files.
                let pdf = if entry.kind == JobKind::Dxf {
                    key!("toast-export-dxf")
                } else {
                    key!("toast-export-pdf")
                };
                // The pages by kind ("1 drawing page and 10 report pages"), each count with its
                // plural form.
                let pages = page_words(&done);
                let dxf = entry.kind == JobKind::Dxf;
                let folder = if dxf {
                    entry.path.clone()
                } else {
                    entry.path.parent().map(Path::to_path_buf).unwrap_or_default()
                };
                let shown = if dxf {
                    entry.path.display().to_string()
                } else {
                    entry.name.clone()
                };
                let place = folder.display().to_string();
                let text = match (entry.kind, table) {
                    // A package names its file and how many files it holds, a draft's said so.
                    (JobKind::Package { draft }, _) => strings::format_counted(
                        if draft {
                            crate::count_key!("toast-package-draft")
                        } else {
                            crate::count_key!("toast-package")
                        },
                        done.pages,
                        &[&entry.name],
                    ),
                    (_, false) => strings::format(pdf, &[&shown, &pages, &kib.to_string(), &place]),
                    (_, true) => strings::format(
                        key!("toast-export-table"),
                        &[&entry.name, &kib.to_string(), &place],
                    ),
                };
                let text = said_replaced(text, if dxf { done.pages } else { 1 }, entry.replaces);
                // A file's toast shows its folder too; a DXF set's Open opens its folder already.
                let offers = written_offers(entry.path.clone(), (!dxf).then_some(folder), false);
                drawn_whole = done.drawn_whole;
                (
                    JobStatus::Done {
                        pages: (!table).then_some(done.pages),
                        kib,
                        now,
                    },
                    text,
                    Some(offers),
                    Outcome::Done,
                )
            }
            JobEnd::Cancelled => {
                let text = strings::text(key!("toast-export-cancelled")).to_owned();
                (
                    JobStatus::Cancelled,
                    text.clone(),
                    None,
                    Outcome::Failed { message: text },
                )
            }
            JobEnd::Failed(cause) => {
                // The text ends its own sentence: a cause's closing full stop would double it.
                let text = strings::format(
                    key!("toast-export-failed"),
                    &[cause.strip_suffix('.').unwrap_or(&cause)],
                );
                (
                    JobStatus::Failed(cause),
                    text.clone(),
                    None,
                    Outcome::Failed { message: text },
                )
            }
            JobEnd::Panicked => {
                let cause = strings::text(key!("job-cause-internal")).to_owned();
                let text = strings::text(key!("toast-export-internal")).to_owned();
                (
                    JobStatus::Failed(cause),
                    text.clone(),
                    None,
                    Outcome::Failed { message: text },
                )
            }
        };
        let marker_key = match entry.kind {
            JobKind::Table => key!("marker-export-table"),
            JobKind::Dxf => key!("marker-export-dxf"),
            _ => key!("marker-export"),
        };
        let marker = matches!(status, JobStatus::Done { .. })
            .then(|| strings::keyed(marker_key, vec![entry.name.clone().into()]))
            .filter(|_| same_session)
            .map(|text| HistoryMarker { rev: entry.rev, text });
        entry.status = status;
        if matches!(outcome, Outcome::Failed { .. }) {
            entry.unseen_failure = Some(text.clone());
        }
        let offers = action.unwrap_or([None, None]);
        // A toast of its own under the end's, whose lines the folder's path may fill. A logo on every page names them
        // all: the toast the first of them, the notifications' list every one.
        if !drawn_whole.is_empty() {
            let said = |shown| {
                strings::format_counted(
                    crate::count_key!("toast-export-dxf-whole"),
                    drawn_whole.len(),
                    &[&crate::preview::shortened(&drawn_whole, shown)],
                )
            };
            self.notes.push(
                Note::new("export-whole", said(usize::MAX))
                    .briefly(said(6))
                    .toned(NoteTone::Warning),
            );
        }
        let note = Note::new("export", text).offering(offers);
        self.notes.push(match tone {
            Some(tone) => note.toned(tone),
            None => note,
        });
        if let Some(m) = marker {
            self.markers.push(m);
        }
        outcome
    }

    /// The job a `jobs.*` action names: `job` when given (refused with the valid numbers when the pane has no such
    /// entry), else `default`'s pick.
    fn job_number(
        &self,
        p: &Map<String, Value>,
        default: impl Fn(&JobsState) -> Option<u64>,
        none: Key<'static>,
    ) -> Result<u64, Outcome> {
        match uint_param(p, "job")? {
            Some(n) if self.jobs.get(n).is_some() => Ok(n),
            Some(n) => Err(failed(
                key!("error-unknown-job"),
                &[&n.to_string(), &number_list(&self.jobs.numbers())],
            )),
            None => default(&self.jobs).ok_or(Outcome::Refused { reason: none.into() }),
        }
    }

    /// `jobs.show {on?}` (View ▸ Jobs, the status bar's job field): the Jobs pane in the bottom dock.
    pub(crate) fn act_jobs_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let shown = self.jobs_shown();
        let want = or_return!(bool_param(p, "on", !shown));
        if want != shown {
            let layout = if want {
                self.panes.layout.with_bottom(PaneKind::Jobs)
            } else {
                self.panes.layout.without(PaneKind::Jobs)
            };
            self.replace_layout(layout);
        }
        Outcome::Done
    }

    /// `jobs.cancel {job?}`: sets the cancel flag of a running job (the newest by default); its end arrives later.
    pub(crate) fn act_jobs_cancel(&mut self, p: &Map<String, Value>) -> Outcome {
        let number = match self.job_number(
            p,
            |j| j.newest_running().map(|e| e.number),
            key!("reason-no-running-job"),
        ) {
            Ok(n) => n,
            Err(e) => return e,
        };
        let Some(entry) = self.jobs.get(number) else {
            return Outcome::refused(key!("reason-job-finished"));
        };
        match (&entry.handle, &entry.cancel) {
            (Some(h), _) => {
                h.cancel();
                Outcome::Done
            }
            // A print the platform runs ends, aborted, at its next band.
            (None, Some(cancel)) if entry.is_running() => {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                Outcome::Done
            }
            _ => Outcome::refused(key!("reason-job-finished")),
        }
    }

    /// `jobs.wait {job?}` (headless only): waits for a job and takes its end; by default the newest job no step has
    /// waited for, whether it still runs or a poll already took its end, so neither the choice nor the outcome depends
    /// on which poll took an end. Done at once when there is none.
    pub(crate) fn act_jobs_wait(&mut self, p: &Map<String, Value>) -> Outcome {
        let unseen = |j: &JobsState| j.entries().filter(|e| !e.waited).last().map(|e| e.number);
        let number = match self.job_number(p, unseen, key!("reason-no-running-job")) {
            Ok(n) => n,
            // Every job was waited for: there is nothing to wait for.
            Err(Outcome::Refused { .. }) => return Outcome::Done,
            Err(e) => return e,
        };
        // The job's own end (cancelled, failed) is its entry's and its notification's; the wait itself is done.
        let _ = self.wait_job(number);
        Outcome::Done
    }

    /// `jobs.open_result {job?}`: the written file of a finished export (the newest by default) in the system's viewer;
    /// headless there is no opener.
    pub(crate) fn act_jobs_open_result(&mut self, p: &Map<String, Value>) -> Outcome {
        let newest_done = |j: &JobsState| {
            j.entries()
                .filter(|e| matches!(e.status, JobStatus::Done { .. }))
                .last()
                .map(|e| e.number)
        };
        let number = or_return!(self.job_number(p, newest_done, key!("reason-no-result")));
        let Some(entry) = self.jobs.get(number) else {
            return Outcome::refused(key!("reason-no-result"));
        };
        if !matches!(entry.status, JobStatus::Done { .. }) {
            return Outcome::refused(key!("reason-no-result"));
        }
        let path = entry.path.clone();
        self.open_with_system(path)
    }

    // -----------------------------------------------------------------------------------------------------------
    // The recovery dialog

    /// `journal.keep` (Open read-only, Escape): the dialog closes; the project stays read-only and the journal stays.
    pub(crate) fn act_journal_keep(&mut self) -> Outcome {
        if matches!(self.dialog, Some(Dialog::Recovery { .. })) {
            self.dialog = None;
        }
        Outcome::Done
    }
}

impl Whole {
    /// `journal.recover` (Recover): the read-only session closes and the project re-opens with `Recovery::Apply`. When
    /// the opened store still reports the leftover journal (the replay failed) or the open is not an editing one, that
    /// session closes again (the leftover stays), the project re-opens read-only and the dialog shows the reason with
    /// Open read-only and Discard… only. Otherwise the project is open for editing and dirty, with a notification
    /// and a history marker.
    pub(crate) fn act_journal_recover(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(Dialog::Recovery {
            name,
            transactions,
            base_matches,
            last_change_ms,
            failed: None,
        }) = self.dialog.clone()
        else {
            return Outcome::refused(key!("reason-recovery-failed"));
        };
        let Some(dir) = self.project.as_ref().map(|p| p.dir.clone()) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let leave = or_return!(self.leave_project("journal.recover", p));
        self.dialog = None;
        // The read-only session holds no lock and owns no journal.
        self.close_project(&leave);
        let opened = self.open_for_editing_with(&dir, Recovery::Apply, false);
        let (session, report) = match opened {
            Ok(o) => o,
            Err(e) => {
                return self.fail_banner(Banner::of(key!("error-open"), &[&name, &open_error_text(&e)]));
            }
        };
        let replayed = session.store().is_some_and(|s| s.recovery().is_none())
            && matches!(report.access, ew_api::Access::Edit);
        if !replayed {
            // Its own (empty) journal goes, the leftover stays.
            session.close();
            let reason = if matches!(
                report.access,
                ew_api::Access::ReadOnly(ew_api::ReadOnlyReason::LockedBy(_))
            ) {
                key!("recovery-failed-in-use")
            } else if base_matches {
                key!("recovery-failed-replay")
            } else {
                key!("recovery-failed-moved")
            };
            let fresh = report
                .recovery
                .as_ref()
                .map(|r| (r.transactions, r.base_matches, r.last_change_ms));
            let (transactions, base_matches, last_change_ms) =
                fresh.unwrap_or((transactions, base_matches, last_change_ms));
            let again = match Session::open_read_only(&dir, &self.config.app_version) {
                Ok((session, _)) => session,
                Err(e) => {
                    return self.fail_banner(Banner::of(key!("error-open"), &[&name, &open_error_text(&e)]));
                }
            };
            self.install_project(
                &leave,
                &dir,
                again,
                AccessMode::ReadOnly {
                    reason_key: key!("readonly-recovery"),
                },
            );
            self.banner = Some(Banner::of(key!("banner-recovery"), &[]));
            let _ = self.open_dialog(Dialog::Recovery {
                name,
                transactions,
                base_matches,
                last_change_ms,
                failed: Some(reason),
            });
            return Outcome::Done;
        }
        self.install_project(&leave, &dir, session, AccessMode::Edit);
        self.banner = None;
        let count = transactions;
        self.notify_with(
            strings::format_count(count_key!("toast-recovered"), count),
            "recovery",
            false,
        );
        if let Some(rev) = self.revision() {
            self.markers.push(HistoryMarker {
                rev,
                text: strings::counted(count_key!("marker-recovered"), count, Vec::new()),
            });
        }
        Outcome::Done
    }
}

impl Whole {
    /// Holds `session` as the open project of `dir` with `access` (the recovery's re-opens): a new project session, the
    /// record of `dir` kept.
    fn install_project(&mut self, leave: &Leave, dir: &Path, session: Session, access: AccessMode) {
        let labels = session.page_labels();
        if self.record.dir.as_deref() != Some(dir) {
            self.record = Record {
                dir: Some(dir.to_path_buf()),
                ..Record::default()
            };
        }
        self.epochs += 1;
        let epoch = self.epochs;
        self.put_project(
            leave,
            Project {
                session,
                epoch,
                dir: dir.to_path_buf(),
                name: dir_name(dir),
                access,
                labels,
                rows: Vec::new(),
                sections: Vec::new(),
            },
        );
        self.install_view();
    }
}

/// What the toast of a file an export wrote offers, the one rule of every export (PDF, DXF, a list's file, the
/// package, the drawings for drilling, the label files): Open, which opens `file` with the system's program (`named`,
/// of an export of several files: "Open Door-template.pdf", so that it says which of them it opens), and Show in folder,
/// which opens `folder` in the file manager (`None` where Open opens a folder already, a DXF set's).
pub(super) fn written_offers(file: PathBuf, folder: Option<PathBuf>, named: bool) -> [Option<Offer>; 2] {
    let label = match file.file_name().filter(|_| named) {
        Some(name) => strings::format(key!("toast-open-file"), &[&name.to_string_lossy()]),
        None => strings::text(key!("toast-open")).to_owned(),
    };
    let open = Offer::new("open", label, Validity::Always, Run::Open(file));
    let show = folder.map(|f| {
        Offer::new(
            "show_folder",
            strings::text(key!("toast-show-folder")).to_owned(),
            Validity::Always,
            Run::Open(f),
        )
    });
    [Some(open), show]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A relative target is made absolute when the job starts, so its `file://` URL is
    /// the working directory's file, never `file:///out.pdf`.
    #[test]
    fn a_relative_target_gets_the_url_of_the_absolute_file() {
        let target = absolute_target(PathBuf::from("out.pdf"));
        assert!(target.is_absolute(), "{target:?}");
        assert_eq!(target, std::path::absolute("out.pdf").unwrap());
        let url = file_url_of(&target);
        assert_ne!(url, "file:///out.pdf");
        assert!(url.starts_with("file:///") || url.starts_with("file://"), "{url}");
        assert!(url.ends_with("/out.pdf"), "{url}");
        assert!(url.len() > "file:///out.pdf".len(), "{url}");
        // An absolute target is kept as it is.
        assert_eq!(absolute_target(target.clone()), target);
    }
}
