// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The driver status: the window's half of collaboration.
//!
//! - **External change** (doc 05 §9, §16): [`Area::poll_disk`] polls the project on disk (the window every
//!   [`ew_api::external::POLL_EVERY`] and when it regains the focus, never during a gesture; `project.check_disk` at
//!   once). An applied change is a toast "External change applied: …" with Undo and Show changes; a collision opens the
//!   collision dialog (mine or theirs per field, All mine, All theirs, Decide later) and a banner says saves wait; an
//!   unreadable change is a banner; a read-only window reloads and keeps its page, zoom and selection where the
//!   records exist.
//! - **Cloud folders**: a project in a cloud-synced folder shows a banner at open, and its session reads an
//!   unreadable change again before saves wait. Online-only placeholders are not detected (de-scoped, doc 05 §15).
//! - **`.ewz`**: File ▸ Export .ewz… (`file.export_ewz`) writes the saved generation; File ▸ Open .ewz…
//!   (`file.open_ewz`) asks Extract and open or Open read-only.
//! - **The upgrade**: the first save of a project in an older format asks once (`file.upgrade`).
//! - **The merge driver** (doc 05 §11.1, §16): the status bar's "Merge driver not configured" for a project in a git
//!   worktree without `merge.elektrawatt.driver`; "Set up merge driver" (`git.setup`) asks, then writes the
//!   configuration and the managed blocks as `ew git setup` does.

use std::path::{Path, PathBuf};

use ew_api::external::{QUIESCENCE, Take};
use ew_api::{DiskPoll, ExternalApplied, ExternalError};
use serde_json::{Map, Value, json};

use super::State;
use super::dialogs::StartDialog;
use crate::key;
use crate::notifications::{Note, Offer, Validity};
use crate::shell::Frame;
use crate::shell::jobs::bool_param;
use crate::shell::said::Banner;
use crate::shell::whole::Area;
use crate::shell::{Dialog, Outcome, Prompt, RecordedCommand, failed, string_param};
use crate::strings;

/// One colliding field in the collision dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CollisionRow {
    /// The record in words: its kind and its label in the property grid's words (`connection 102.1`).
    pub record: String,
    /// The field in the property grid's words (`Colour override`), or the whole record when one side deleted it.
    pub field: String,
    /// The value at the baseline, as text.
    pub base: String,
    /// The value in this window.
    pub mine: String,
    /// The value on disk.
    pub theirs: String,
    /// Whether the row is the whole record (one side deleted it), not one field.
    pub whole: bool,
    /// The side chosen.
    pub take: Take,
}

/// The rows of the collision dialog counted as they read: `2 fields and 1 record`, a whole-record row
/// counted as a record.
pub(in crate::shell::start) fn collision_count(rows: &[CollisionRow]) -> String {
    let records = rows.iter().filter(|r| r.whole).count();
    let fields = rows.len() - records;
    let mut parts = Vec::new();
    if fields > 0 {
        parts.push(strings::format_count(
            crate::count_key!("external-fields"),
            fields,
        ));
    }
    if records > 0 {
        parts.push(strings::format_count(
            crate::count_key!("external-records"),
            records,
        ));
    }
    strings::and_list(&parts)
}

/// The most polls `project.check_disk` makes while the change settles.
const CHECK_POLLS: usize = 5;

/// A side of a collision as the dialog shows it: for a field its value with record IDs named ([`value_text`]); for the
/// whole record (one side deleted it) whether that side holds it, changed or deleted.
fn side_text(session: &ew_api::Session, whole: bool, base: bool, v: Option<&Value>) -> String {
    match (whole, v) {
        (false, v) => value_text(v.map(|v| session.named_json(v)).as_ref()),
        (true, None) => strings::text(key!("external-deleted")).to_owned(),
        (true, Some(_)) if base => strings::text(key!("external-present")).to_owned(),
        (true, Some(_)) => strings::text(key!("external-changed")).to_owned(),
    }
}

/// A value as the collision dialog shows it: a text as it is, a list of texts joined with commas, any other value as
/// its JSON text, or the word for an absent one.
fn value_text(v: Option<&Value>) -> String {
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    match v {
        None => strings::text(key!("external-absent")).to_owned(),
        Some(Value::Array(items)) => items.iter().map(text).collect::<Vec<_>>().join(", "),
        Some(v) => text(v),
    }
}

/// Why a git step of the merge driver's setup failed, in words: git missing, not started (why) or refusing (its exit
/// code). A tag name is no step of the setup; its words are there for the match to stay whole.
fn git_cause(e: &ew_api::git::GitError) -> String {
    use ew_api::git::GitError as G;
    match e {
        G::Missing => strings::text(key!("git-cause-missing")).to_owned(),
        G::Spawn(e) => strings::format(key!("git-cause-not-started"), &[&crate::jobs::io_cause(e)]),
        G::Failed { code: Some(code), .. } => strings::format(key!("git-cause-failed"), &[&code.to_string()]),
        G::Failed { code: None, .. } => strings::text(key!("git-cause-ended")).to_owned(),
        G::TagName { label } => strings::format(key!("git-cause-tag-name"), &[label]),
    }
}

impl Area<State> {
    /// Polls the open project for an external change: the window calls it every
    /// [`ew_api::external::POLL_EVERY`], when it regains the focus and, while it answers `true`, again after
    /// [`QUIESCENCE`]; never during a gesture. `true` while a change is settling.
    pub fn poll_disk(&mut self) -> bool {
        let Some(project) = self.project.as_mut() else {
            return false;
        };
        let poll = project.session.poll_disk();
        let settling = matches!(poll, DiskPoll::Settling | DiskPoll::Unreadable { retrying: true });
        self.disk_changed(poll);
        self.refresh_state_banner();
        settling
    }

    /// `project.check_disk` (File ▸ Check for changes on disk): polls now, and while the change settles again after
    /// [`QUIESCENCE`], as the window's timer would.
    pub(crate) fn act_check_disk(&mut self) -> Outcome {
        if self.project.is_none() {
            return Outcome::refused(key!("reason-no-project"));
        }
        for _ in 0..CHECK_POLLS {
            if !self.poll_disk() {
                break;
            }
            std::thread::sleep(QUIESCENCE);
        }
        Outcome::Done
    }

    /// What a poll found, in the window.
    fn disk_changed(&mut self, poll: DiskPoll) {
        match poll {
            DiskPoll::Applied(applied) => self.external_applied(&applied),
            DiskPoll::Collisions => {
                // A new change: its dialog replaces one of an earlier change, never another dialog.
                self.collab.collisions_shown = false;
                if self.dialog.is_none()
                    || matches!(
                        self.dialog,
                        Some(Dialog::Start(StartDialog::ExternalChange { .. }))
                    )
                {
                    self.open_collisions();
                }
            }
            // The held change is unchanged: its dialog opens once another dialog has closed, never after Decide later.
            DiskPoll::Held => {
                if !self.collab.collisions_shown && self.dialog.is_none() {
                    self.open_collisions();
                }
            }
            DiskPoll::Reloaded => self.reloaded(),
            // The disk is back to the baseline: nothing is held, so the collision dialog has nothing to apply.
            DiskPoll::Unchanged => {
                self.release_banner();
                if matches!(
                    self.dialog,
                    Some(Dialog::Start(StartDialog::ExternalChange { .. }))
                ) {
                    self.dialog = None;
                }
            }
            DiskPoll::Settling | DiskPoll::GitBusy | DiskPoll::Unreadable { .. } => {}
        }
    }

    /// The banner of the state that holds, in the UI language (doc 16a §6.11): saves held by a change on disk
    /// that collides or cannot be read, else the cloud-synced folder until the user dismisses it. It
    /// stays while its state holds, whatever action runs; only resolving the state (or Dismiss, for the cloud folder)
    /// takes it away.
    pub(crate) fn refresh_state_banner(&mut self) {
        let banner = self.project.as_ref().and_then(|p| {
            if p.session.external_collisions().is_some() {
                return Some(Banner::of(key!("banner-external-collisions"), &[]));
            }
            if p.session.external_unreadable() {
                return Some(Banner::of(key!("banner-external-unreadable"), &[]));
            }
            if let Some(banner) = self.damaged_state(p.epoch).map(crate::shell::damaged_banner) {
                return Some(banner);
            }
            if self.collab.cloud_dismissed {
                return None;
            }
            p.session.cloud_service().map(|service| match service.name() {
                Some(name) => Banner::of(key!("banner-cloud"), &[name]),
                None => Banner::of(key!("banner-cloud-other"), &[]),
            })
        });
        self.collab.state_banner = banner;
    }

    /// Whether the collisions of a change on disk wait for a choice: the held-saves banner's Primary reopens their dialog
    /// (`external.review`, doc 16a §6.11).
    pub fn external_choice_waiting(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| p.session.external_collisions().is_some())
    }

    /// Whether the damaged-copy banner offers Update from library (`library.update_damaged`): the
    /// open project is read-only for a damaged library copy and an installed library holds one the open dropped.
    pub fn damaged_update_offered(&self) -> bool {
        self.project
            .as_ref()
            .and_then(|p| self.damaged_state(p.epoch))
            .is_some_and(|d| d.in_library)
    }

    /// Whether the banner shown may be dismissed: a message, or the cloud folder's; never saves held by a change on disk,
    /// which only a choice (or the disk) resolves.
    pub fn banner_dismissable(&self) -> bool {
        self.banner.is_some()
            || !self.project.as_ref().is_some_and(|p| {
                p.session.external_collisions().is_some()
                    || p.session.external_unreadable()
                    || self.damaged_state(p.epoch).is_some()
            })
    }

    /// The damaged library copy that made the open project of `epoch` read-only (W52 F7).
    fn damaged_state(&self, epoch: u64) -> Option<&ew_api::DamagedCopy> {
        self.collab
            .damaged
            .as_ref()
            .filter(|(e, _)| *e == epoch)
            .map(|(_, d)| d)
    }

    /// Dismisses the state banner where that is allowed (the cloud folder's).
    pub(in crate::shell) fn dismiss_state_banner(&mut self) {
        if self.banner_dismissable() {
            self.collab.cloud_dismissed = true;
        }
        self.refresh_state_banner();
    }

    /// `external.review` (the held-saves banner's Choose…): the collision dialog again, mine chosen.
    pub(crate) fn act_external_review(&mut self) -> Outcome {
        if !self.external_choice_waiting() {
            return Outcome::refused(key!("reason-no-external-change"));
        }
        // Never over another dialog.
        if self.dialog.is_some() {
            return Outcome::refused(key!("reason-dialog-open"));
        }
        self.open_collisions();
        Outcome::Done
    }

    /// Takes a refused save's banner that named a held change away once it is no longer held.
    fn release_banner(&mut self) {
        let refusals = [
            key!("saveerr-external-collisions"),
            key!("saveerr-external-unreadable"),
        ]
        .map(|k| strings::format(key!("error-save"), &[strings::text(k)]));
        if self
            .message_banner()
            .is_some_and(|b| refusals.iter().any(|r| r == b))
        {
            self.banner = None;
        }
    }

    /// An applied external change: the views follow, the step is recorded, the toast offers Undo and Show changes.
    fn external_applied(&mut self, a: &ExternalApplied) {
        self.release_banner();
        if matches!(
            self.dialog,
            Some(Dialog::Start(StartDialog::ExternalChange { .. }))
        ) {
            self.dialog = None;
        }
        self.refresh_rows();
        let Some(p) = self.project.as_ref() else {
            return;
        };
        let epoch = p.epoch;
        let entry = a
            .entry
            .and_then(|i| Some((i, p.session.history().entries().get(i)?.rev().0)));
        if entry.is_some() {
            self.record.steps.push(RecordedCommand {
                cmd: "external.apply".to_owned(),
                params: json!({ "generation": a.generation }),
                folded: false,
            });
        }
        let records = strings::format_count(crate::count_key!("external-changes"), a.records);
        // Nothing of theirs was taken (All mine): the window says it kept the user's version.
        // Nothing taken and nothing kept (the same edit made on both sides) has words of its own.
        let mut text = if a.records == 0 && a.kept == 0 {
            strings::text(key!("toast-external-same")).to_owned()
        } else if a.records == 0 && a.kept > 0 {
            let kept = strings::format_count(crate::count_key!("external-changes"), a.kept);
            strings::format(key!("toast-external-kept"), &[&kept])
        } else if a.folios.is_empty() {
            strings::format(key!("toast-external"), &[&records])
        } else if let [folio] = a.folios.as_slice() {
            strings::format(key!("toast-external-folio"), &[&records, folio])
        } else {
            strings::format(
                key!("toast-external-folios"),
                &[&records, &strings::and_list(&a.folios)],
            )
        };
        if let Some(hash) = &a.commit {
            // The commit goes inside the sentence, before its full stop.
            text = format!(
                "{}{}.",
                strings::without_stop(&text),
                strings::format(key!("toast-external-git"), &[hash])
            );
        }
        let (undo, show) = match entry {
            Some((index, rev)) => (
                Some(Offer::undo(Validity::Undo {
                    epoch,
                    cursor: index + 1,
                    rev,
                })),
                Some(
                    Offer::steps(
                        "show_changes",
                        key!("toast-show-changes"),
                        Validity::History {
                            epoch,
                            entry: index,
                            rev,
                        },
                        vec![
                            ("history.show", serde_json::json!({ "on": true })),
                            ("history.changes", serde_json::json!({ "entry": index + 1 })),
                        ],
                    )
                    .keeping(),
                ),
            ),
            None => (None, None),
        };
        self.notes
            .push(Note::new("external", text).offering([undo, show]));
    }

    /// Opens the collision dialog with every colliding field, mine chosen.
    pub(in crate::shell) fn open_collisions(&mut self) {
        let Some(p) = self.project.as_ref() else {
            return;
        };
        let Some(collisions) = p.session.external_collisions() else {
            return;
        };
        let rows = collisions
            .iter()
            .map(|c| {
                let (kind, id) = c.key;
                let words = strings::kind_heading(kind.name());
                let label = p
                    .session
                    .record_label(kind, id.as_uuid())
                    .map_or_else(|| words.clone(), |l| format!("{words} {l}"));
                let whole = c.path.is_empty();
                let side = |base: bool, v: Option<&Value>| side_text(&p.session, whole, base, v);
                CollisionRow {
                    record: label,
                    field: if whole {
                        strings::text(key!("external-whole-record")).to_owned()
                    } else {
                        strings::field_label(kind.name(), &c.path)
                    },
                    base: side(true, c.base.as_ref()),
                    mine: side(false, c.mine.as_ref()),
                    theirs: side(false, c.theirs.as_ref()),
                    whole,
                    take: Take::Mine,
                }
            })
            .collect();
        self.palette = None;
        self.collab.collisions_shown = true;
        self.dialog_gen += 1;
        self.dialog = Some(Dialog::Start(StartDialog::ExternalChange { rows }));
    }

    /// `external.choose {row, take}`: the side of one row of the collision dialog (from 1).
    pub(crate) fn act_external_choose(&mut self, p: &Map<String, Value>) -> Outcome {
        let take = match string_param(p, "take") {
            Err(e) => return e,
            Ok(Some("mine")) => Take::Mine,
            Ok(Some("theirs")) => Take::Theirs,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["take"]),
            Ok(None) => return failed(key!("error-missing-param"), &["take"]),
        };
        let row = p
            .get("row")
            .and_then(Value::as_u64)
            .and_then(|r| usize::try_from(r).ok());
        let Some(Dialog::Start(StartDialog::ExternalChange { rows })) = &mut self.dialog else {
            return Outcome::refused(key!("reason-no-external-change"));
        };
        match row.and_then(|r| r.checked_sub(1)).and_then(|r| rows.get_mut(r)) {
            Some(r) => {
                r.take = take;
                Outcome::Done
            }
            None => failed(key!("error-bad-param"), &["row"]),
        }
    }

    /// `external.apply {take?}`: applies the held change with the dialog's choices, or with `mine` or `theirs` for
    /// every field (All mine, All theirs), as one step.
    pub(crate) fn act_external_apply(&mut self, p: &Map<String, Value>) -> Outcome {
        let all = match string_param(p, "take") {
            Err(e) => return e,
            Ok(Some("mine")) => Some(Take::Mine),
            Ok(Some("theirs")) => Some(Take::Theirs),
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["take"]),
            Ok(None) => None,
        };
        let choices: Vec<Take> = match (&self.dialog, all) {
            (Some(Dialog::Start(StartDialog::ExternalChange { rows })), all) => {
                rows.iter().map(|r| all.unwrap_or(r.take)).collect()
            }
            (_, Some(all)) => {
                let n = self
                    .project
                    .as_ref()
                    .and_then(|p| p.session.external_collisions())
                    .map_or(0, <[_]>::len);
                vec![all; n]
            }
            (_, None) => Vec::new(),
        };
        let project = or_return!(crate::shell::gated_mut(&mut self.project));
        if project.session.external_collisions().is_none() {
            return Outcome::refused(key!("reason-no-external-change"));
        }
        match project.session.apply_external(&choices) {
            Ok(applied) => {
                self.external_applied(&applied);
                Outcome::Done
            }
            Err(ExternalError::Nothing) => Outcome::refused(key!("reason-no-external-change")),
            // The collisions changed since they were shown: the dialog shows the new ones for a new choice.
            Err(ExternalError::Changed) => {
                self.open_collisions();
                failed(key!("error-external-changed"), &[])
            }
            Err(ExternalError::Choices(_)) => failed(key!("error-external-choices"), &[]),
            Err(ExternalError::Command(e)) => crate::shell::tools::command_failed(&e, &Value::Null),
        }
    }

    /// A read-only window after its session reloaded: the page, the zoom and the selection stay where their
    /// records exist; the views follow the new generation.
    fn reloaded(&mut self) {
        // The session's model moved on by one revision: the canvases replace their pages and keep their views, and the
        // page rows and their folios are read again (`refresh_rows`).
        let exists = |s: &ew_api::Session, e: &ew_dl::EntityRef| s.can_be_picked(e.0);
        let frame: &mut Frame = self;
        if let Some(p) = frame.project.as_ref() {
            frame.tools.selection.items.retain(|e| exists(&p.session, e));
            if frame
                .tools
                .selection
                .primary
                .is_some_and(|e| !exists(&p.session, &e))
            {
                frame.tools.selection.primary = None;
            }
        }
        self.tools.selection.generation += 1;
        self.refresh_rows();
    }

    // -------------------------------------------------------------------------------------------------------------
    // Opening: the cloud banner, the upgrade banner, the driver status

    /// What the window learns when a project opened in `dir`: the cloud-synced folder and the merge driver's status
    /// (doc 05 §16); the banner for a project of an older format. Returns the banner's note to add, if any.
    pub(in crate::shell) fn opened_extras(&mut self, dir: &Path, migrated: Option<&str>) -> Option<Banner> {
        let cloud = self.cloud_of(dir);
        if let Some(p) = self.project.as_mut() {
            p.session.set_cloud_service(cloud);
        }
        // Only a window that edits can commit a merge: a read-only one shows no driver status.
        let edits = self
            .project
            .as_ref()
            .is_some_and(|p| matches!(p.access, crate::shell::AccessMode::Edit));
        self.collab.driver_missing = edits && driver_missing(dir);
        // A damaged library copy's banner is a state banner too, while the project stays open.
        self.collab.damaged = self.project.as_ref().and_then(|p| {
            let integrity = matches!(p.access, crate::shell::AccessMode::ReadOnly { reason_key }
                if reason_key == key!("readonly-integrity"));
            integrity
                .then(|| p.session.damaged_copy())
                .flatten()
                .map(|d| (p.epoch, d))
        });
        // The cloud folder's banner is a state banner.
        self.collab.cloud_dismissed = false;
        self.refresh_state_banner();
        migrated.map(|_| Banner::of(key!("banner-older-format"), &[]))
    }

    /// An environment variable as the window reads it (the cloud detection, `$APPIMAGE`): a test's environment when one
    /// is set (a debug build's), else the process's; `None` when unset or empty.
    fn env_var(&self, name: &str) -> Option<std::ffi::OsString> {
        match &self.collab.cloud_env {
            Some(vars) => vars
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
                .filter(|v| !v.is_empty()),
            None => crate::settings::env_path(name).map(PathBuf::into_os_string),
        }
    }

    /// The cloud-synced folder the project folder `dir` lies in, if any.
    pub(in crate::shell) fn cloud_of(&self, dir: &Path) -> Option<ew_api::cloud::CloudService> {
        ew_api::cloud::detect(&ew_api::OsVfs, &|name| self.env_var(name), dir)
    }

    /// Whether the status bar shows "Merge driver not configured" (doc 05 §16): the open project is in a git worktree
    /// whose git configuration has no `merge.elektrawatt.driver`.
    pub fn merge_driver_missing(&self) -> bool {
        self.project.is_some() && self.collab.driver_missing
    }

    /// The environment the window reads from now on (the cloud detection, `$APPIMAGE`), instead of the process's
    /// (a debug build's).
    #[cfg(debug_assertions)]
    pub fn set_cloud_env_for_tests(&mut self, vars: Option<Vec<(String, std::ffi::OsString)>>) {
        self.collab.cloud_env = vars;
    }

    /// The migration chain of the stores the shell opens from now on, instead of the shipped one (a debug build's): a
    /// test's chain makes a project of an older format.
    #[cfg(debug_assertions)]
    pub fn set_migrations_for_tests(&mut self, chain: Option<&'static ew_api::Migrations>) {
        self.collab.migrations = chain;
    }

    /// The released formats of the stores the shell opens from now on, instead of the shipped list (a debug
    /// build's): a list without this build's format makes every save mark its manifest `unstable`.
    #[cfg(debug_assertions)]
    pub fn set_released_for_tests(&mut self, released: Option<&'static [&'static str]>) {
        self.collab.released = released;
    }

    /// The `ew` executable `git.setup` configures from now on, instead of the one beside this program (a
    /// debug build's).
    #[cfg(debug_assertions)]
    pub fn set_ew_exe_for_tests(&mut self, path: Option<PathBuf>) {
        self.collab.ew_exe = path;
    }

    /// `git.setup {confirm?}` (the status bar's "Set up merge driver"): without `confirm` the dialog that asks; with it
    /// the four keys in the repository's git configuration and the managed blocks in the project folder, as
    /// `ew git setup` writes them.
    pub(crate) fn act_git_setup(&mut self, p: &Map<String, Value>) -> Outcome {
        let confirm = or_return!(bool_param(p, "confirm", false));
        let project = or_return!(crate::shell::gated(&self.project));
        let dir = project.dir.clone();
        let Ok(Some(root)) = ew_api::git::worktree_root(&ew_api::OsVfs, &dir) else {
            return Outcome::refused(key!("reason-not-in-git"));
        };
        if !confirm {
            self.palette = None;
            self.dialog_gen += 1;
            self.dialog = Some(Dialog::Start(StartDialog::ConfirmGitSetup {
                folder: crate::shell::dir_name(&dir),
            }));
            return Outcome::Done;
        }
        let Some(ew) = self.collab.ew_exe.clone().or_else(ew_beside_program) else {
            return Outcome::refused(key!("reason-no-ew"));
        };
        if matches!(
            self.dialog,
            Some(Dialog::Start(StartDialog::ConfirmGitSetup { .. }))
        ) {
            self.dialog = None;
        }
        // From an AppImage, git runs the AppImage with `ew` first, never its transient mount.
        let [image, mount] = ["APPIMAGE", "APPDIR"].map(|name| self.env_var(name).map(PathBuf::from));
        let ew = ew_api::git::ew_command(&ew, image.as_deref(), mount.as_deref());
        let git = ew_api::git::GitExe::default();
        for (k, v) in ew_api::git::driver_config(&ew) {
            if let Err(e) = git.config_set(&root, k, &v, ew_api::git::ConfigScope::Repository) {
                return self.fail_banner(Banner::of(key!("error-git-setup"), &[&git_cause(&e)]));
            }
        }
        if let Err(e) = ew_api::git::write_blocks(&ew_api::OsVfs, &dir) {
            return self.fail_banner(Banner::of(key!("error-git-setup"), &[&crate::jobs::io_cause(&e)]));
        }
        self.collab.driver_missing = driver_missing(&dir);
        self.notes.push(Note::new(
            "edit",
            strings::text(key!("toast-git-setup")).to_owned(),
        ));
        Outcome::Done
    }

    // -------------------------------------------------------------------------------------------------------------
    // The upgrade

    /// The first save of a project of an older format: the dialog that asks once (a save refused for the consent).
    pub(in crate::shell) fn ask_upgrade(&mut self, from: &str) -> Outcome {
        self.palette = None;
        self.dialog_gen += 1;
        self.dialog = Some(Dialog::Start(StartDialog::ConfirmUpgrade {
            from: from.to_owned(),
        }));
        Outcome::Done
    }

    /// `file.upgrade` (the upgrade dialog's Upgrade and save): the consent, then the save, which writes the backup
    /// beside the project folder first.
    pub(crate) fn act_upgrade(&mut self) -> Outcome {
        let p = or_return!(crate::shell::gated_mut(&mut self.project));
        p.session.confirm_upgrade();
        if matches!(
            self.dialog,
            Some(Dialog::Start(StartDialog::ConfirmUpgrade { .. }))
        ) {
            self.dialog = None;
        }
        // A save in the new format is no change of the project's: its edited date stays.
        let saved = self.save_project_on(None);
        if saved == Outcome::Done && self.message_banner() == Some(strings::text(key!("banner-older-format")))
        {
            self.banner = None;
        }
        saved
    }

    // -------------------------------------------------------------------------------------------------------------
    // `.ewz`

    /// `file.export_ewz {path?, replace?}` (File ▸ Export .ewz…): the project's saved generation as an `.ewz`, written
    /// through a temporary file renamed over the target; a project with unsaved changes exports what is saved and says
    /// so.
    pub(crate) fn act_export_ewz(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => crate::shell::jobs::absolute_target(PathBuf::from(path)),
            Ok(None) => {
                let mut rest = p.clone();
                rest.insert("replace".to_owned(), Value::Bool(true));
                return self.need_path("file.export_ewz", Prompt::SaveEwz, "path", &rest);
            }
        };
        let replace = or_return!(bool_param(p, "replace", false));
        let project = or_return!(crate::shell::gated(&self.project));
        if crate::shell::jobs::inside(&project.dir, &path) {
            return Outcome::refused(key!("reason-export-into-project"));
        }
        if path.exists() && !replace {
            return Outcome::refused(key!("reason-file-exists"));
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let export = match project.session.export_ewz() {
            Ok(e) => e,
            Err(e) => {
                let why = strings::render(&ew_api::export_ewz_refusal(&e));
                return self.fail_banner(Banner::of(key!("error-export-ewz"), &[&why]));
            }
        };
        let replaced = path.is_file();
        if let Err(e) = ew_api::file::write_replacing(&path, &export.bytes) {
            return self.fail_banner(Banner::of(
                key!("error-export-ewz"),
                &[&crate::jobs::io_cause(&e)],
            ));
        }
        let text = if export.unsaved {
            strings::format(key!("toast-ewz-unsaved"), &[&name])
        } else {
            strings::format(key!("toast-ewz"), &[&name])
        };
        // Open and Show in folder, as every export that writes a file offers them.
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let text = crate::shell::jobs::said_replaced(text, 1, replaced);
        self.notify_written(text, "export", (path, 1), folder);
        Outcome::Done
    }

    /// `file.open_ewz {path?, how?}` (File ▸ Open .ewz…): without `how` the dialog that asks; `extract` unpacks it into
    /// a new folder beside it (`<name>.ew`, refused when that exists) and opens that; `read_only` opens it from memory.
    pub(crate) fn act_open_ewz(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => PathBuf::from(path),
            Ok(None) => return self.need_path("file.open_ewz", Prompt::OpenEwz, "path", p),
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match string_param(p, "how") {
            Err(e) => e,
            Ok(None) => {
                self.palette = None;
                self.dialog_gen += 1;
                self.dialog = Some(Dialog::Start(StartDialog::OpenEwz {
                    path: path.to_string_lossy().into_owned(),
                    name,
                }));
                Outcome::Done
            }
            Ok(Some("read_only")) => {
                let leave = or_return!(self.leave_project("file.open_ewz", p));
                self.dialog = None;
                self.open_dir(&leave, &path, true)
            }
            Ok(Some("extract")) => {
                let leave = or_return!(self.leave_project("file.open_ewz", p));
                self.dialog = None;
                let target = path.with_extension("ew");
                // A folder of that name refuses the extract before anything is written; the reason the archive or the
                // extract gives is said, naming no path.
                use ew_api::ewz::ExtractError;
                let nothing = key!("error-extract-ewz");
                let refused = if target.exists() {
                    Some((
                        nothing,
                        ew_api::extract_refusal(&ExtractError::Exists(target.clone())),
                    ))
                } else {
                    match ew_api::ewz::read_file(&ew_api::OsVfs, &path) {
                        Err(e) => Some((nothing, ew_api::ewz_refusal(&e))),
                        Ok(archive) => match ew_api::ewz::extract(&ew_api::OsVfs, &archive, &target) {
                            Ok(()) => None,
                            // The one extract that leaves its whole folder behind.
                            Err(e @ ExtractError::NotDurable { .. }) => {
                                Some((key!("error-extract-not-durable"), ew_api::extract_refusal(&e)))
                            }
                            Err(e) => Some((nothing, ew_api::extract_refusal(&e))),
                        },
                    }
                };
                match refused {
                    None => self.open_dir(&leave, &target, false),
                    Some((frame, why)) => {
                        let args = vec![name.as_str().into(), ew_api::TextArg::Text(why)];
                        self.fail_banner(Banner::refusal(&strings::keyed(frame, args)))
                    }
                }
            }
            Ok(Some(_)) => failed(key!("error-bad-param"), &["how"]),
        }
    }
}

/// Whether the project folder `dir` is in a git worktree whose git configuration has no merge driver (exit status
/// only); `false` outside a worktree or without git.
fn driver_missing(dir: &Path) -> bool {
    if !matches!(ew_api::git::worktree_root(&ew_api::OsVfs, dir), Ok(Some(_))) {
        return false;
    }
    ew_api::git::GitExe::default()
        .config_has(
            dir,
            "merge.elektrawatt.driver",
            ew_api::git::ConfigScope::Repository,
        )
        .is_ok_and(|set| !set)
}

/// The `ew` executable beside this program, if it is there.
fn ew_beside_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let ew = exe.with_file_name(format!("ew{}", std::env::consts::EXE_SUFFIX));
    ew.is_file().then_some(ew)
}

#[cfg(test)]
mod tests {
    use super::git_cause;
    use crate::strings;
    use ew_api::git::GitError as G;

    /// Every kind of a git step's failure has its words in each language, filled and apart: one sample per kind,
    /// walked by a match with no wildcard; never the `Display` English, and the exit code as git gave it.
    #[test]
    fn every_kind_of_a_git_failure_reads_in_each_language() {
        let kinds = || {
            [
                G::Missing,
                G::Spawn(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
                G::Failed {
                    step: "config",
                    code: Some(3),
                },
                G::Failed {
                    step: "config",
                    code: None,
                },
                G::TagName { label: "V 1".into() },
            ]
        };
        for e in &kinds() {
            match e {
                G::Missing | G::Spawn(_) | G::Failed { .. } | G::TagName { .. } => {}
            }
        }
        let en: Vec<String> = kinds().iter().map(git_cause).collect();
        assert!(strings::set_locale("nl"));
        let nl: Vec<String> = kinds().iter().map(git_cause).collect();
        assert!(strings::set_locale("en"));
        for ((e, en), nl) in kinds().iter().zip(&en).zip(&nl) {
            assert_ne!(en, nl);
            for words in [en, nl] {
                assert_ne!(*words, e.to_string());
                assert!(!words.contains('{') && !words.contains('`'), "{words}");
            }
        }
        assert_eq!(
            en[2],
            "git refused to change the repository's settings (exit code 3)"
        );
        assert_eq!(
            nl[2],
            "git weigerde de instellingen van de repository te wijzigen (afsluitcode 3)"
        );
    }
}
