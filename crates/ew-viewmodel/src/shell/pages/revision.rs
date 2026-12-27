// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The revision dialogs of Check ▸ Revision: Approve revision, Release revision, Withdraw
//! revision and Set revision author, and the offer of an incomplete release when a project opens; with the release's
//! housekeeping warnings in Messages.
//!
//! Each dialog is a form of its own action with parameters (as `project.purge_assets` with `confirm`): without
//! `confirm` the action opens the form, or fills the open one with the parameters given; `cancel` closes it; with
//! `confirm` it validates the fields (the typed label, the role, the reason, the date the window passed, the git
//! consent), then submits the `HumanOnly` command.
//!
//! **Who may confirm**: the `HumanOnly` gate is per submission. The submission carries the shell's own origin
//! ([`Frame::origin`](crate::shell::Frame::origin)): `Origin::Gui` only in the window a person drives. The headless
//! shell and a window a script drives
//! ([`ShellModel::new_scripted`](crate::shell::ShellModel::new_scripted), the visual driver) open, fill, validate and
//! frame the dialogs, but their confirm is refused with `error-revision-person`, and the session judges the same
//! origin again (`Session::approve_as`, `release_as`, `complete_release_as`, `discard_incomplete_release_as`, and
//! `execute_with` for withdraw and set author), so no parameter or script line reaches a release.

use std::path::Path;

use ew_api::checks::{CheckReport, Finding, FindingState, IntegrityItem};
use ew_api::commands::{SetRevisionAuthor, WithdrawRevision};
use ew_api::output::Parallelism;
use ew_api::{
    AnyCommand, Approval, ApproveError, ArchiveRootWhy, CmdError, DynCommand, GateError, IncompleteReason,
    IncompleteWhy, PartyRole, ReleaseContext, ReleaseError, ReleaseOptions, ReleasePlan, ReleaseTrouble,
    Submit, TroubleKind,
};
use serde_json::{Map, Value, json};

use super::State;
use crate::jobs::{io_cause, read_cause};
use crate::key;
use crate::shell::forms::{FormDialog, FormField};
use crate::shell::revision_state::{RevisionState, RevisionStep};
use crate::shell::tools::command_failed;
use crate::shell::whole::{Area, run_handler};
use crate::shell::{Dialog, Outcome, failed, string_param};
use crate::strings;
use crate::strings::Key;

/// The action of Approve revision.
const APPROVE: &str = "revision.approve";
/// The action of Release revision.
const RELEASE: &str = "revision.release";
/// The action of Withdraw revision.
const WITHDRAW: &str = "revision.withdraw";
/// The action of Set revision author.
const SET_AUTHOR: &str = "revision.set_author";
/// The action of the incomplete-release offer.
const INCOMPLETE: &str = "revision.incomplete";
/// The `how` of completing an incomplete release.
const COMPLETE: &str = "complete";
/// The `how` of discarding an incomplete release's archive.
const DISCARD: &str = "discard";

/// The most findings a dialog lists before "and <n> more".
const LISTED: usize = 8;

/// The step a gate that cannot run offers: Save where saving lets it run.
fn gate_step(e: &GateError) -> Option<RevisionStep> {
    matches!(
        e,
        GateError::Unsaved | GateError::NoManifest | GateError::Digest(_)
    )
    .then_some(RevisionStep::Save)
}

/// The last path component of `path` (a text in words names a file, never its folder path).
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// One finding as a dialog lists it: its subject and message in words (no rule ID), the message in the UI language as
/// Messages renders it (W51 finding F).
fn finding_line(f: &Finding) -> String {
    let message = ew_api::checks::messages::render(f, strings::rule_language());
    let subject = f.subject_in(strings::rule_language());
    if subject.is_empty() || message.starts_with(&subject) {
        message
    } else {
        strings::format(key!("revision-finding"), &[&subject, &message])
    }
}

/// The listed findings: at most [`LISTED`], then "and <n> more".
fn finding_list<'a>(findings: impl ExactSizeIterator<Item = &'a Finding>) -> Vec<String> {
    let total = findings.len();
    let mut list: Vec<String> = findings.take(LISTED).map(finding_line).collect();
    if total > LISTED {
        list.push(strings::format(
            key!("revision-more"),
            &[&(total - LISTED).to_string()],
        ));
    }
    list
}

/// A party role from its file name (`checker`); `None` for an unknown word.
fn role_of(word: &str) -> Option<PartyRole> {
    match serde_json::from_value::<PartyRole>(Value::String(word.to_owned())) {
        Ok(PartyRole::Unknown(_)) | Err(_) => None,
        Ok(r) => Some(r),
    }
}

/// A party role in words (`panel builder`).
fn role_words(role: &PartyRole) -> String {
    ew_api::role_name(role).replace('_', " ")
}

/// A form field.
fn field(
    name: &'static str,
    label_key: Key<'static>,
    choices: &'static crate::shell::choices::ClosedChoices,
    value: String,
) -> FormField {
    FormField {
        label: None,
        name: name.into(),
        label_key,
        choices,
        options: Vec::new(),
        value,
    }
}

/// The release's housekeeping warning in words with the file name only, its cause from the error's kind: a record's
/// as a file's, the records' folder's as a folder's.
fn trouble_text(t: &ReleaseTrouble) -> String {
    let error = std::io::Error::from(t.kind);
    let (key, cause) = match t.what {
        TroubleKind::RecordNotRemoved => (key!("release-trouble-not-removed"), read_cause(&error)),
        TroubleKind::RecordsNotRead => (key!("release-trouble-not-read"), io_cause(&error)),
        TroubleKind::RecordNotUpdated => (key!("release-trouble-not-updated"), read_cause(&error)),
    };
    strings::format(key, &[&t.file_name(), &cause])
}

/// Why an incomplete release is not this project's, cannot be completed or is not offered for discarding, in words:
/// the archive by its file name, a file of the project by its path in the project or its name, never the `Display`
/// text. A match without a wildcard, so a new kind needs its words.
fn incomplete_words(r: &IncompleteReason) -> String {
    let archive = r.archive.as_str();
    let text = |key: Key<'_>| strings::text(key).to_owned();
    match &r.why {
        IncompleteWhy::Damaged(_) => strings::format(key!("incomplete-damaged"), &[archive]),
        IncompleteWhy::NoDescription => strings::format(key!("incomplete-no-description"), &[archive]),
        IncompleteWhy::OtherProject => strings::format(key!("incomplete-other-project"), &[archive]),
        IncompleteWhy::OtherRevision => strings::format(key!("incomplete-other-revision"), &[archive]),
        IncompleteWhy::Changed { .. } => text(key!("incomplete-changed")),
        IncompleteWhy::Gate(g) => gate_words(g),
        IncompleteWhy::ChangedOnDisk(path) => strings::format(key!("incomplete-changed-on-disk"), &[path]),
        IncompleteWhy::Pending(path) => strings::format(key!("incomplete-pending"), &[path]),
        IncompleteWhy::Unreadable { path, kind } => strings::format(
            key!("incomplete-unreadable"),
            &[&file_name(path), &read_cause(&std::io::Error::from(*kind))],
        ),
        IncompleteWhy::NotSaved(_) => text(key!("incomplete-not-saved")),
        IncompleteWhy::TagElsewhere(tag) => strings::format(key!("incomplete-tag-elsewhere"), &[tag]),
        IncompleteWhy::NoStateDir => strings::format(key!("incomplete-no-state-dir"), &[archive]),
        IncompleteWhy::NoRecord => strings::format(key!("incomplete-no-record"), &[archive]),
        IncompleteWhy::OtherRecord => strings::format(key!("incomplete-other-record"), &[archive]),
    }
}

/// Why the release gate cannot run, in words (never the `Display` text).
fn gate_words(e: &GateError) -> String {
    match e {
        GateError::NoProject => strings::text(key!("gate-no-project")).to_owned(),
        GateError::Unsaved => strings::text(key!("gate-unsaved")).to_owned(),
        GateError::IncompleteSave => strings::text(key!("gate-incomplete-save")).to_owned(),
        GateError::NoManifest => strings::text(key!("gate-no-manifest")).to_owned(),
        GateError::Digest(_) => strings::text(key!("gate-digest")).to_owned(),
        GateError::NoOpenRevision { .. } => strings::text(key!("gate-no-open-revision")).to_owned(),
        GateError::NotTheOpenRevision { label, open } => {
            strings::format(key!("gate-not-open-revision"), &[label, open])
        }
    }
}

/// A gate's safety waiver in words: the rule's title and the object its finding is on, as the Messages table names a
/// waived finding (never the waiver's ID).
fn waiver_words(report: &CheckReport, waiver: &str) -> String {
    let finding = report
        .findings
        .iter()
        .find(|f| matches!(&f.state, FindingState::Waived { waiver: w } if w == waiver));
    let Some(f) = finding else {
        return strings::text(key!("revision-waiver-gone")).to_owned();
    };
    // The rule's title in the window's language.
    let title = ew_api::checks::messages::title(f.rule, strings::rule_language()).unwrap_or_else(|| {
        ew_api::checks::rule(f.rule).map_or_else(|| f.rule.to_owned(), |r| r.meta().title())
    });
    let subject = f.subject_in(strings::rule_language());
    if subject.is_empty() {
        title
    } else {
        strings::format(key!("revision-waiver"), &[&title, &subject])
    }
}

/// The approval's refusal in words: each [`ApproveError`] the window can meet has a text of its
/// own, a waiver is named by its rule and object, a refused command goes through [`command_failed`];
/// the CLI keeps the `Display` texts. `report` is the gate's report the waivers are looked up in.
fn approve_words(e: &ApproveError, report: Option<&CheckReport>, params: &Value) -> String {
    let reason = match e {
        // Whole sentences of their own.
        ApproveError::Command(c) => return refusal_text(command_failed(c, params)),
        ApproveError::Gate(g) => return strings::format(key!("revision-gate-error"), &[&gate_words(g)]),
        ApproveError::NoAuthor { label } => return strings::format(key!("revision-no-author"), &[label]),
        // Reasons the sentence "The revision cannot be approved: …." takes.
        ApproveError::ReadOnly => strings::text(key!("approve-read-only")).to_owned(),
        ApproveError::FourEyes { role } => strings::format(key!("approve-four-eyes"), &[&role_words(role)]),
        ApproveError::Blocked(list) => {
            strings::format_count(crate::count_key!("approve-blocked"), list.len())
        }
        ApproveError::Unacknowledged(ids) => {
            let named: Vec<String> = ids
                .iter()
                .map(|id| {
                    report.map_or_else(
                        || strings::text(key!("revision-waiver-gone")).to_owned(),
                        |r| waiver_words(r, &id.to_string()),
                    )
                })
                .collect();
            strings::format(key!("approve-unacknowledged"), &[&named.join("; ")])
        }
    };
    strings::format(key!("error-revision-approve"), &[&reason])
}

/// The message of a refusal [`Outcome`] (a command's refusal in words).
fn refusal_text(out: Outcome) -> String {
    match out {
        Outcome::Failed { message } => message,
        Outcome::Refused { reason: reason_key } => strings::render(&reason_key),
        _ => String::new(),
    }
}

/// A release error in words: a text of its own for every [`ReleaseError`], with file names instead
/// of paths; never the `Display` text, which stays the CLI's. A match without a wildcard, so a new variant needs its
/// words.
fn release_words(e: &ReleaseError) -> String {
    let text = |key: Key<'_>| strings::text(key).to_owned();
    match e {
        ReleaseError::HumanOnly { .. } => text(key!("release-error-person")),
        // The gate's own reason: every sentence that takes a release error says already that the release did not run.
        ReleaseError::Gate(g) => gate_words(g),
        ReleaseError::ReadOnly => text(key!("release-error-read-only")),
        ReleaseError::Blocked(list) => {
            strings::format_count(crate::count_key!("release-error-blocked"), list.len())
        }
        ReleaseError::ArchiveRoot { root, why } => {
            let why = match why {
                ArchiveRootWhy::NoParent => text(key!("release-error-archive-root-no-parent")),
                ArchiveRootWhy::InsideProject => text(key!("release-error-archive-root-inside")),
            };
            strings::format(key!("release-error-archive-root"), &[&file_name(root), &why])
        }
        ReleaseError::Incomplete { archive } => {
            strings::format(key!("release-error-incomplete"), &[&file_name(archive)])
        }
        ReleaseError::GitConsent { tag, .. } => strings::format(key!("release-error-git-consent"), &[tag]),
        ReleaseError::TagExists { tag } => strings::format(key!("release-error-tag-exists"), &[tag]),
        ReleaseError::Git(_) => text(key!("release-error-git")),
        ReleaseError::Save(_) => text(key!("release-error-save")),
        ReleaseError::Generation(_) => text(key!("release-error-generation")),
        ReleaseError::Output(_) => text(key!("release-error-output")),
        ReleaseError::Archive(_) => text(key!("release-error-archive")),
        ReleaseError::Write(_) => text(key!("release-error-write")),
        ReleaseError::Tag(_) => text(key!("release-error-tag")),
        ReleaseError::Stamp(_) => text(key!("release-error-stamp")),
        ReleaseError::Unsettled(_) => text(key!("release-error-unsettled")),
        ReleaseError::Undecided(_) => text(key!("release-error-undecided")),
        ReleaseError::Io { path, error } => {
            strings::format(key!("release-error-io"), &[&file_name(path), &read_cause(error)])
        }
        ReleaseError::NoIncomplete => text(key!("release-error-no-incomplete")),
        ReleaseError::NotCompletable(why) => {
            strings::format(key!("release-error-not-completable"), &[&incomplete_words(why)])
        }
        ReleaseError::Foreign(why) => {
            strings::format(key!("release-error-foreign"), &[&incomplete_words(why)])
        }
        ReleaseError::Unproven { why, completable } => strings::format(
            if *completable {
                key!("release-error-unproven")
            } else {
                key!("release-error-unproven-kept")
            },
            &[&incomplete_words(why)],
        ),
    }
}

impl Area<State> {
    // -----------------------------------------------------------------------------------------------------------
    // Reading

    /// The open revision's label, if the open project has one.
    pub fn open_revision_label(&self) -> Option<String> {
        self.project.as_ref()?.session.open_revision_label()
    }

    /// Where the open project's revision stands (`Session::revision_standing`): the status bar's revision field.
    pub(crate) fn revision_standing(&self) -> Option<ew_api::RevisionStanding> {
        self.project.as_ref()?.session.revision_standing()
    }

    /// The label of the released revision while the project has no open one: the release the next change leaves as it
    /// is; `None` otherwise.
    pub(in crate::shell) fn released_label(&self) -> Option<String> {
        // An open revision first, cheaply: every dispatch asks, and the standing of an open one counts changed pages.
        if self.open_revision_label().is_some() {
            return None;
        }
        match self.revision_standing()? {
            ew_api::RevisionStanding::Released { label, .. } => Some(label),
            ew_api::RevisionStanding::Open { .. } | ew_api::RevisionStanding::Unknown { .. } => None,
        }
    }

    /// The first change after a release opens the next revision (doc 15 §5.3): said where the change is made, of the
    /// same project (another project opened, or this one opened again, is a new epoch and says nothing). The three values
    /// are the project's epoch, its revision and [`Self::released_label`], all read before the action.
    pub(in crate::shell) fn say_revision_opened(
        &mut self,
        (epoch, rev, released): (Option<u64>, Option<u64>, Option<String>),
    ) {
        if let Some(last) = released
            && self.project_epoch() == epoch
            && self.revision() != rev
            && let Some(open) = self.open_revision_label()
        {
            self.notify_revision_opened(&open, &last);
        }
    }

    /// The toast of the change that opened revision `open` after the release `last`: "This change opens revision
    /// V2.0: V1.0 stays as released", with Revisions.
    fn notify_revision_opened(&mut self, open: &str, last: &str) {
        let text = strings::format(key!("toast-revision-opened"), &[open, last]);
        let offer = self.session_validity().map(|v| {
            crate::notifications::Offer::steps(
                "revisions",
                key!("action-lists-revisions"),
                v,
                vec![("lists.revisions", Value::Object(Map::new()))],
            )
        });
        self.notes
            .push(crate::notifications::Note::new("revision", text).offering([offer]));
    }

    /// `lists.revisions` (Check ▸ Revision ▸ Revisions, and a click on the status bar's revision field): the first page
    /// of the project's revision overview, every revision with its date and what changed; else, in the window, Report
    /// block… on that kind, whose Create makes it.
    pub(crate) fn act_lists_revisions(&mut self) -> Outcome {
        const KIND: &str = "revision_overview";
        match self.list_folio(&[KIND]) {
            Some(folio) => self.open_list(&folio),
            None if self.mode == crate::shell::Mode::Gui => {
                run_handler!(
                    self,
                    "report_block.new",
                    &Map::from_iter([("kind".to_owned(), Value::from(KIND))])
                )
            }
            None => Outcome::refused(key!("reason-no-revision-overview")),
        }
    }

    /// The labels of the open project's released revisions that are not withdrawn.
    pub fn released_labels(&self) -> Vec<String> {
        self.project
            .as_ref()
            .map(|p| p.session.released_labels())
            .unwrap_or_default()
    }

    /// Whether an incomplete release was found when the project opened (and is not settled yet).
    pub fn has_incomplete_release(&self) -> bool {
        self.revision.incomplete.is_some()
    }

    /// The list under the open revision dialog's paragraphs: the gate's findings or the release's steps (the window
    /// draws it in `type.small`; `ui.describe` lists it as `item` lines).
    pub fn revision_list(&self) -> &[String] {
        if self.in_revision_form() {
            &self.revision.list
        } else {
            &[]
        }
    }

    /// The open revision dialog's paragraphs (at most three), its revision label and whether it can be confirmed
    /// (`false`: the gate blocks or cannot run, and the dialog shows Close only); `None` without a revision dialog.
    pub fn revision_dialog(&self) -> Option<(&[String], &str, bool)> {
        self.in_revision_form().then_some((
            self.revision.body.as_slice(),
            self.revision.label.as_str(),
            !self.revision.blocked,
        ))
    }

    /// The step the open revision dialog offers beside Close, while it cannot go on.
    pub(crate) fn revision_step(&self) -> Option<RevisionStep> {
        self.revision
            .step
            .filter(|_| self.in_revision_form() && self.revision.blocked)
    }

    /// What the incomplete-release offer lets the person do: complete the release with the archive, discard the
    /// archive (each `false` when the release refuses it).
    pub(crate) fn incomplete_choices(&self) -> (bool, bool) {
        self.revision
            .incomplete
            .as_ref()
            .map_or((false, false), |f| (f.refusal.is_none(), f.unproven.is_none()))
    }

    /// Whether the open dialog is one of the revision forms.
    fn in_revision_form(&self) -> bool {
        matches!(&self.dialog, Some(Dialog::Form(f)) if f.action.starts_with("revision."))
    }

    /// The value of field `name` of the open form, trimmed.
    fn form_value(&self, name: &str) -> String {
        match &self.dialog {
            Some(Dialog::Form(f)) => f
                .fields
                .iter()
                .find(|x| x.name == name)
                .map(|x| x.value.trim().to_owned())
                .unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// A refusal of the open revision form's fields: it stays in the form.
    fn revision_failed(&mut self, message: String) -> Outcome {
        if self.in_revision_form()
            && let Some(Dialog::Form(f)) = &mut self.dialog
        {
            f.error = Some(strings::Kept::said(message.clone()));
        }
        Outcome::Failed { message }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Opening a project, draining the release's warnings

    /// After a project opened: keeps its integrity findings for the gate, shows the release's
    /// housekeeping warnings of opening, and offers an incomplete release of the open revision when there
    /// is one and no other dialog is open.
    pub(in crate::shell) fn revision_opened(&mut self, integrity: Vec<IntegrityItem>) {
        self.revision = RevisionState {
            integrity,
            ..RevisionState::default()
        };
        if self.is_writable() {
            let found = self
                .project
                .as_ref()
                .and_then(|p| p.session.incomplete_release(None).ok().flatten());
            if let Some(found) = found.filter(|f| f.foreign.is_none()) {
                self.revision.incomplete = Some(found);
                if self.dialog.is_none() {
                    self.open_incomplete();
                }
            }
        }
        self.drain_release_troubles();
    }

    /// Drains `Session::take_release_troubles` and shows each warning once as a Messages
    /// entry (severity Warning, rule column "Release", the file name only), with one toast that points to Messages. An
    /// empty drain shows nothing.
    fn drain_release_troubles(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        let epoch = project.epoch;
        let mut shown: Vec<String> = match &self.messages.release_notes {
            Some((e, notes)) if *e == epoch => notes.clone(),
            _ => Vec::new(),
        };
        let before = shown.len();
        // Each once: the same warning of the same file (the open's sweep and the incomplete-release scan read the
        // same records) is one entry.
        for text in project.session.take_release_troubles().iter().map(trouble_text) {
            if !shown.contains(&text) {
                shown.push(text);
            }
        }
        let count = shown.len() - before;
        if count == 0 {
            return;
        }
        self.messages.release_notes = Some((epoch, shown));
        // The Messages table is rebuilt with them at its next fetch, whatever the revision.
        if let Some(n) = self.navs.get_mut(&crate::navigators::NavKind::Messages) {
            n.table = None;
        }
        self.fetch_messages_table();
        // Its own key, so it does not replace the release's toast (a toast of a visible key replaces that one).
        self.notify_with(
            strings::format(key!("toast-release-troubles"), &[&count.to_string()]),
            "release",
            false,
        );
    }

    /// The shared start of every revision action: a writable project, the `cancel` parameter, `save` (Save and continue: the
    /// project saved, the form opened again on it), and the date the window
    /// passed (kept for the confirm). `Some` when the action is done.
    fn revision_start(&mut self, action: &str, p: &Map<String, Value>) -> Option<Outcome> {
        if !self.has_project() {
            return Some(Outcome::refused(key!("reason-no-project")));
        }
        if !self.is_writable() {
            return Some(Outcome::refused(key!("reason-read-only")));
        }
        match crate::shell::jobs::bool_param(p, "cancel", false) {
            Err(e) => return Some(e),
            Ok(true) => {
                if self.in_form_of(action) {
                    self.dialog = None;
                }
                return Some(Outcome::Done);
            }
            Ok(false) => {}
        }
        // Save and continue: the project saved, the dialog opens again on it. A save that asks first (the upgrade of an
        // older format) leaves its question in front: answered, the project is saved, and the step is taken again.
        match crate::shell::jobs::bool_param(p, "save", false) {
            Err(e) => return Some(e),
            Ok(true) => {
                let saved = self.save_project();
                if saved != Outcome::Done || self.is_dirty() {
                    return Some(saved);
                }
                if self.in_form_of(action) {
                    self.dialog = None;
                }
            }
            Ok(false) => {}
        }
        match string_param(p, "date") {
            Err(e) => return Some(e),
            Ok(Some(d)) if !d.trim().is_empty() => self.revision.date = Some(d.trim().to_owned()),
            Ok(_) => {}
        }
        None
    }

    /// Fills the open form's fields from the text parameters `names` that `p` carries.
    fn fill_form(&mut self, p: &Map<String, Value>, names: &[&str]) -> Result<(), Outcome> {
        for name in names {
            let value = match p.get(*name) {
                None => continue,
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => b.to_string(),
                Some(_) => return Err(failed(key!("error-bad-param"), &[name])),
            };
            if let Some(Dialog::Form(f)) = &mut self.dialog
                && let Some(x) = f.fields.iter_mut().find(|x| x.name == *name)
            {
                x.value = value;
                f.error = None;
            }
        }
        Ok(())
    }

    /// The date the window passed, parsed; the refusal names the missing parameter.
    fn revision_date(&mut self) -> Result<ew_api::catalog::Date, Outcome> {
        match self
            .revision
            .date
            .as_deref()
            .map(str::parse::<ew_api::catalog::Date>)
        {
            Some(Ok(d)) => Ok(d),
            _ => Err(self.revision_failed(strings::format(key!("error-missing-param"), &["date"]))),
        }
    }

    /// The confirm of a `HumanOnly` step is refused to every shell no person drives (the headless
    /// shell, a window a script drives), with the whole text in words; the refusal stays in the dialog.
    fn person_gate(&mut self) -> Result<(), Outcome> {
        if self.person {
            Ok(())
        } else {
            Err(self.revision_failed(strings::text(key!("error-revision-person")).to_owned()))
        }
    }

    /// Closes the open revision form after a completed step.
    fn revision_done(&mut self) {
        if self.in_revision_form() {
            self.dialog = None;
        }
        self.revision.body.clear();
        self.revision.list.clear();
        self.revision.blocked = false;
        self.revision.step = None;
    }

    /// Opens a revision form.
    fn open_revision_form(
        &mut self,
        action: &'static str,
        title_key: Key<'static>,
        ok_key: Key<'static>,
        fields: Vec<FormField>,
    ) -> Outcome {
        self.open_dialog(Dialog::Form(FormDialog {
            action,
            title_key,
            ok_key,
            fields,
            error: None,
            table: None,
        }))
    }

    /// The release options of the shell: the default archive root beside the project directory, the `git` executable.
    fn release_options<'g>(git: &'g ew_api::git::GitExe, consent: bool) -> ReleaseOptions<'g> {
        ReleaseOptions {
            archive_root: None,
            git,
            git_consent: consent,
            parallelism: Parallelism::threads(
                std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get),
            ),
        }
    }

    /// Marks the project saved after a step that saved it (the history panel's marker line, the script record).
    fn revision_saved(&mut self) {
        self.record.saved_steps = self.record.steps.clone();
        if let Some(p) = &self.project {
            let rev = p.session.world().rev.0;
            self.markers.push(crate::shell::HistoryMarker {
                rev,
                text: strings::keyed(key!("marker-saved"), Vec::new()),
            });
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Approve revision

    /// `revision.approve {role?, typed?, date?, save?, confirm?, cancel?}` (Check ▸ Revision ▸ Approve revision…): the checker's
    /// sign-off on the open revision (`revision.approve` through `Session::approve_as`). The form shows the gate's
    /// result on the saved project (refused while any error other than EW-REL-001 is open, and without an author), the
    /// safety waivers the sign-off acknowledges, the checker's role and the label typed to confirm; the approval is
    /// saved, as `ew revision approve` saves it.
    pub(crate) fn act_revision_approve(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(out) = self.revision_start(APPROVE, p) {
            return out;
        }
        let Some(label) = self.open_revision_label() else {
            return Outcome::refused(key!("reason-no-open-revision"));
        };
        if !self.in_form_of(APPROVE) {
            self.open_approve(&label);
        }
        if let Err(e) = self.fill_form(p, &["role", "typed"]) {
            return e;
        }
        let confirm = or_return!(crate::shell::jobs::bool_param(p, "confirm", false));
        if !confirm {
            return Outcome::Done;
        }
        if self.revision.blocked {
            let message = self.revision.body.join(" ");
            return self.revision_failed(message);
        }
        let Some(role) = role_of(&self.form_value("role")) else {
            return self.revision_failed(strings::text(key!("error-revision-role")).to_owned());
        };
        if self.form_value("typed") != label {
            return self.revision_failed(strings::format(key!("error-revision-typed"), &[&label]));
        }
        let date = or_return!(self.revision_date());
        let gate = match self
            .project
            .as_ref()
            .map(|p| p.session.release_gate(&label, &self.revision.integrity))
        {
            Some(Ok(g)) => g,
            Some(Err(e)) => {
                return self
                    .revision_failed(strings::format(key!("revision-gate-error"), &[&gate_words(&e)]));
            }
            None => return Outcome::Done,
        };
        if let Err(e) = self.person_gate() {
            return e;
        }
        let approval = Approval {
            label: label.clone(),
            checker: role.clone(),
            date,
            waivers_ack: gate.safety_waivers.clone(),
        };
        let origin = self.origin();
        let integrity = std::mem::take(&mut self.revision.integrity);
        let result = match &mut self.project {
            Some(p) => p.session.approve_as(&origin, &approval, &integrity),
            None => return Outcome::Done,
        };
        self.revision.integrity = integrity;
        if let Err(e) = result {
            // Words, not IDs, in every revision refusal.
            // A refused parameter of the approval's command is named by its member (the shell built the command).
            return self.revision_failed(approve_words(&e, Some(&gate.report), &Value::Null));
        }
        self.revision_done();
        // The approval's own save keeps the edited date: the sign-off covers the content as saved.
        let saved = self.save_project_on(None);
        self.notify_with(
            strings::format(key!("toast-revision-approved"), &[&label]),
            "edit",
            false,
        );
        saved
    }

    /// Opens the Approve form: the gate's result on the saved project, the author, the waivers.
    fn open_approve(&mut self, label: &str) {
        let Some(project) = &self.project else {
            return;
        };
        let author = project
            .session
            .open_revision_roles()
            .and_then(|(_, author, _)| author);
        let gate = project.session.release_gate(label, &self.revision.integrity);
        let mut body = Vec::new();
        let mut list = Vec::new();
        let mut blocked = true;
        let mut step = None;
        match (&author, gate) {
            (None, _) => {
                body.push(strings::format(key!("revision-no-author"), &[label]));
                step = Some(RevisionStep::SetAuthor);
            }
            (_, Err(e)) => {
                body.push(strings::format(key!("revision-gate-error"), &[&gate_words(&e)]));
                step = gate_step(&e);
            }
            (Some(author), Ok(gate)) => {
                let blockers = gate.approval_blockers();
                if blockers.is_empty() {
                    blocked = false;
                    body.push(strings::format(
                        key!("revision-approve-text"),
                        &[label, &role_words(author)],
                    ));
                    if !gate.safety_waivers.is_empty() {
                        body.push(strings::format_count(
                            crate::count_key!("revision-waivers"),
                            gate.safety_waivers.len(),
                        ));
                    }
                } else {
                    body.push(strings::format_count(
                        crate::count_key!("revision-approve-blocked"),
                        blockers.len(),
                    ));
                    list = finding_list(blockers.into_iter());
                }
            }
        }
        let fields = if blocked {
            Vec::new()
        } else {
            vec![
                field(
                    "role",
                    key!("form-revision-checker"),
                    &crate::shell::choices::ROLES,
                    "checker".to_owned(),
                ),
                field(
                    "typed",
                    key!("form-revision-typed"),
                    &crate::shell::choices::NONE,
                    String::new(),
                ),
            ]
        };
        self.revision.label = label.to_owned();
        self.revision.body = body;
        self.revision.list = list;
        self.revision.blocked = blocked;
        self.revision.step = step;
        self.open_revision_form(
            APPROVE,
            key!("revision-approve-title"),
            key!("dialog-approve"),
            fields,
        );
    }

    // -----------------------------------------------------------------------------------------------------------
    // Release revision

    /// `revision.release {typed?, git?, date?, save?, confirm?, cancel?}` (Check ▸ Revision ▸ Release revision…): the atomic
    /// release of the open revision (doc 05 §14.1, `Session::release_as`). The form lists the gate's blockers (then it
    /// only closes), or the six steps with the archive and the git tag; the label is typed to confirm, and in a git
    /// repository the commit and the tag are agreed to. Cancel is the Primary; Release is the destructive button. An
    /// incomplete release of the label is offered first ([`Self::act_revision_incomplete`]).
    pub(crate) fn act_revision_release(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(out) = self.revision_start(RELEASE, p) {
            return out;
        }
        let Some(label) = self.open_revision_label() else {
            return Outcome::refused(key!("reason-no-open-revision"));
        };
        if !self.in_form_of(RELEASE) {
            let found = self
                .project
                .as_ref()
                .and_then(|p| p.session.incomplete_release(None).ok().flatten());
            if let Some(found) = found.filter(|f| f.label == label && f.foreign.is_none()) {
                self.revision.incomplete = Some(found);
                return self.open_incomplete();
            }
            self.open_release(&label);
        }
        if let Err(e) = self.fill_form(p, &["typed", "git"]) {
            return e;
        }
        let confirm = or_return!(crate::shell::jobs::bool_param(p, "confirm", false));
        if !confirm {
            return Outcome::Done;
        }
        if self.revision.blocked {
            let message = self.revision.body.join(" ");
            return self.revision_failed(message);
        }
        if self.form_value("typed") != label {
            return self.revision_failed(strings::format(key!("error-revision-typed"), &[&label]));
        }
        let git = ew_api::git::GitExe::default();
        let plan = match self.project.as_ref().map(|p| {
            p.session.judge_release(
                &label,
                &self.revision.integrity,
                &Self::release_options(&git, false),
            )
        }) {
            Some(Ok(plan)) => plan,
            Some(Err(e)) => {
                let text = release_words(&e);
                return self.revision_failed(strings::format(key!("error-revision-release"), &[&text]));
            }
            None => return Outcome::Done,
        };
        let consent = self.form_value("git") == "true";
        if let Some((_, tag)) = &plan.git
            && !consent
        {
            return self.revision_failed(strings::format(key!("error-revision-git"), &[tag]));
        }
        let date = or_return!(self.revision_date());
        if let Err(e) = self.person_gate() {
            return e;
        }
        let ctx = ReleaseContext {
            label: label.clone(),
            date,
        };
        let origin = self.origin();
        let integrity = std::mem::take(&mut self.revision.integrity);
        let result = match &mut self.project {
            Some(p) => p
                .session
                .release_as(&origin, &ctx, &integrity, &Self::release_options(&git, consent)),
            None => return Outcome::Done,
        };
        self.revision.integrity = integrity;
        let out = match result {
            Ok(done) => {
                self.revision_done();
                self.revision_saved();
                self.notify_with(
                    strings::format(
                        key!("toast-revision-released"),
                        &[&done.label, &file_name(&done.archive)],
                    ),
                    "edit",
                    false,
                );
                self.warn_unreleased(done.unstable);
                Outcome::Done
            }
            Err(e) => {
                if let ReleaseError::Blocked(list) = &e {
                    self.revision.list = finding_list(list.iter());
                }
                let text = release_words(&e);
                self.revision_failed(strings::format(key!("error-revision-release"), &[&text]))
            }
        };
        self.drain_release_troubles();
        out
    }

    /// Opens the Release form: the blockers, or the six steps and the fields.
    fn open_release(&mut self, label: &str) {
        let git = ew_api::git::GitExe::default();
        let Some(judged) = self.project.as_ref().map(|p| {
            p.session.judge_release(
                label,
                &self.revision.integrity,
                &Self::release_options(&git, false),
            )
        }) else {
            return;
        };
        let mut list = Vec::new();
        let mut fields = Vec::new();
        let step = match &judged {
            Err(ReleaseError::Gate(e)) => gate_step(e),
            _ => None,
        };
        let (body, blocked) = match judged {
            Ok(plan) => {
                list = self.release_steps(label, &plan);
                fields.push(field(
                    "typed",
                    key!("form-revision-typed"),
                    &crate::shell::choices::NONE,
                    String::new(),
                ));
                if plan.git.is_some() {
                    fields.push(field(
                        "git",
                        key!("form-revision-git"),
                        &crate::shell::choices::BOOL,
                        "false".to_owned(),
                    ));
                }
                (
                    vec![strings::text(key!("revision-release-text")).to_owned()],
                    false,
                )
            }
            Err(ReleaseError::Blocked(findings)) => {
                list = finding_list(findings.iter());
                (
                    vec![strings::format_count(
                        crate::count_key!("revision-release-blocked"),
                        findings.len(),
                    )],
                    true,
                )
            }
            Err(e) => (
                vec![strings::format(
                    key!("revision-release-cannot"),
                    &[&release_words(&e)],
                )],
                true,
            ),
        };
        self.revision.label = label.to_owned();
        self.revision.body = body;
        self.revision.list = list;
        self.revision.blocked = blocked;
        self.revision.step = step;
        self.open_revision_form(
            RELEASE,
            key!("revision-release-title"),
            key!("dialog-release"),
            fields,
        );
    }

    /// The six steps of a release as the Release form lists them.
    fn release_steps(&self, label: &str, plan: &ReleasePlan) -> Vec<String> {
        let folder = plan.archive.parent().map(file_name).unwrap_or_default();
        let mut steps = vec![
            strings::text(key!("revision-step-gate")).to_owned(),
            strings::text(key!("revision-step-freeze")).to_owned(),
        ];
        match &plan.git {
            Some((_, tag)) => {
                steps.push(strings::text(key!("revision-step-commit")).to_owned());
                steps.push(strings::format(
                    key!("revision-step-archive"),
                    &[&file_name(&plan.archive), &folder],
                ));
                steps.push(strings::format(key!("revision-step-tag"), &[tag]));
            }
            None => {
                steps.push(strings::text(key!("revision-step-no-commit")).to_owned());
                steps.push(strings::format(
                    key!("revision-step-archive"),
                    &[&file_name(&plan.archive), &folder],
                ));
                steps.push(strings::text(key!("revision-step-no-tag")).to_owned());
            }
        }
        steps.push(strings::format(key!("revision-step-stamp"), &[label]));
        steps
    }

    // -----------------------------------------------------------------------------------------------------------
    // The incomplete release

    /// `revision.incomplete {how?, git?, confirm?, cancel?}` (Check ▸ Revision ▸ Settle the incomplete release…, and
    /// offered when the project opens): an archive of the open revision that a crashed release left (doc 05 §14.1 "On
    /// failure"). `how` `complete` stamps the revision released with it (`Session::complete_release_as`), `discard`
    /// removes it and its tag (`Session::discard_incomplete_release_as`), each offered only when the release allows it.
    /// Not now (the Primary) closes the offer.
    ///
    /// Completing an incomplete release asks, like a release: `how` without `confirm`
    /// opens its confirmation: completing shows the git consent toggle when the project folder is in a git repository
    /// (off, as the Release form's), discarding says what it deletes; each confirms with its danger button, Cancel is
    /// the Primary. The consent passed is the toggle's value, never a constant.
    pub(crate) fn act_revision_incomplete(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(out) = self.revision_start(INCOMPLETE, p) {
            return out;
        }
        let found = self
            .project
            .as_ref()
            .and_then(|p| p.session.incomplete_release(None).ok().flatten())
            .filter(|f| f.foreign.is_none());
        let Some(found) = found else {
            self.revision.incomplete = None;
            return Outcome::refused(key!("reason-no-incomplete-release"));
        };
        self.revision.incomplete = Some(found);
        let how = match string_param(p, "how") {
            Err(e) => return e,
            Ok(Some("complete")) => Some(COMPLETE),
            Ok(Some("discard")) => Some(DISCARD),
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["how"]),
            Ok(None) => None,
        };
        let confirm = or_return!(crate::shell::jobs::bool_param(p, "confirm", false));
        let Some(how) = how else {
            if confirm {
                return failed(key!("error-missing-param"), &["how"]);
            }
            if !self.in_form_of(INCOMPLETE) || self.settle_stage().is_some() {
                self.open_incomplete();
            }
            return Outcome::Done;
        };
        if self.settle_stage() != Some(how) {
            let refusal = self.revision.incomplete.as_ref().and_then(|f| {
                if how == COMPLETE {
                    f.refusal.as_ref().map(|why| {
                        strings::format(key!("revision-incomplete-refused"), &[&incomplete_words(why)])
                    })
                } else {
                    f.unproven
                        .as_ref()
                        .map(|_| strings::text(key!("revision-incomplete-unproven")).to_owned())
                }
            });
            if let Some(message) = refusal {
                return self.revision_failed(message);
            }
            self.open_settle(how);
        }
        if let Err(e) = self.fill_form(p, &["git"]) {
            return e;
        }
        if !confirm {
            return Outcome::Done;
        }
        let label = self
            .revision
            .incomplete
            .as_ref()
            .map(|f| f.label.clone())
            .unwrap_or_default();
        let git = ew_api::git::GitExe::default();
        let consent = self.form_value("git") == "true";
        if how == COMPLETE {
            match self.project.as_ref().map(|p| p.session.settle_git(&label, &git)) {
                Some(Ok(Some((_, tag)))) if !consent => {
                    return self.revision_failed(strings::format(key!("error-revision-git"), &[&tag]));
                }
                Some(Err(e)) => {
                    let text = release_words(&e);
                    return self.revision_failed(strings::format(key!("error-revision-settle"), &[&text]));
                }
                _ => {}
            }
        }
        if let Err(e) = self.person_gate() {
            return e;
        }
        let options = Self::release_options(&git, consent);
        let origin = self.origin();
        let integrity = std::mem::take(&mut self.revision.integrity);
        let result = match &mut self.project {
            Some(p) if how == COMPLETE => {
                p.session
                    .complete_release_as(&origin, &integrity, &options)
                    .map(|done| {
                        let toast = strings::format(
                            key!("toast-revision-released"),
                            &[&done.label, &file_name(&done.archive)],
                        );
                        (toast, done.unstable)
                    })
            }
            Some(p) => p
                .session
                .discard_incomplete_release_as(&origin, &options)
                .map(|_| {
                    (
                        strings::format(key!("toast-revision-discarded"), &[&label]),
                        false,
                    )
                }),
            None => return Outcome::Done,
        };
        self.revision.integrity = integrity;
        let out = match result {
            Ok((toast, unstable)) => {
                if how == COMPLETE {
                    self.revision_saved();
                }
                self.revision.incomplete = None;
                self.revision_done();
                self.notify_with(toast, "edit", false);
                self.warn_unreleased(unstable);
                Outcome::Done
            }
            Err(e) => {
                let text = release_words(&e);
                self.revision_failed(strings::format(key!("error-revision-settle"), &[&text]))
            }
        };
        self.drain_release_troubles();
        out
    }

    /// Opens the offer of the incomplete release in hand.
    fn open_incomplete(&mut self) -> Outcome {
        let Some(found) = &self.revision.incomplete else {
            return Outcome::Done;
        };
        let mut body = vec![strings::format(
            key!("revision-incomplete-text"),
            &[&found.label, &file_name(&found.archive)],
        )];
        match &found.refusal {
            Some(why) => body.push(strings::format(
                key!("revision-incomplete-refused"),
                &[&incomplete_words(why)],
            )),
            None => body.push(strings::text(key!("revision-incomplete-complete")).to_owned()),
        }
        if found.unproven.is_some() {
            body.push(strings::text(key!("revision-incomplete-unproven")).to_owned());
        }
        let label = found.label.clone();
        let blocked = found.refusal.is_some() && found.unproven.is_some();
        self.revision.label = label;
        self.revision.blocked = blocked;
        self.revision.body = body;
        self.revision.list = Vec::new();
        self.open_revision_form(
            INCOMPLETE,
            key!("revision-incomplete-title"),
            key!("dialog-not-now"),
            Vec::new(),
        )
    }

    /// The confirmation of the incomplete release that is open (`complete` or `discard`), by its confirming button;
    /// `None` for the offer, or without the form.
    pub(crate) fn settle_stage(&self) -> Option<&'static str> {
        match &self.dialog {
            Some(Dialog::Form(f)) if f.action == INCOMPLETE => match f.ok_key {
                k if k == key!("dialog-complete-release") => Some(COMPLETE),
                k if k == key!("dialog-discard-archive") => Some(DISCARD),
                _ => None,
            },
            _ => None,
        }
    }

    /// Opens the confirmation of completing (`how` [`COMPLETE`]) or discarding the incomplete release in hand:
    /// what it does, the git consent toggle (off) when completing commits and tags in a git repository.
    fn open_settle(&mut self, how: &'static str) {
        let Some(found) = &self.revision.incomplete else {
            return;
        };
        let label = found.label.clone();
        let archive = file_name(&found.archive);
        let mut body = Vec::new();
        let mut fields = Vec::new();
        let (title_key, ok_key) = if how == COMPLETE {
            body.push(strings::format(
                key!("revision-complete-text"),
                &[&label, &archive],
            ));
            let git = ew_api::git::GitExe::default();
            if let Some(Ok(Some((_, tag)))) =
                self.project.as_ref().map(|p| p.session.settle_git(&label, &git))
            {
                body.push(strings::format(key!("revision-complete-git"), &[&tag]));
                fields.push(field(
                    "git",
                    key!("form-revision-git"),
                    &crate::shell::choices::BOOL,
                    "false".to_owned(),
                ));
            }
            (key!("revision-complete-title"), key!("dialog-complete-release"))
        } else {
            body.push(strings::format(
                key!("revision-discard-text"),
                &[&archive, &label],
            ));
            (key!("revision-discard-title"), key!("dialog-discard-archive"))
        };
        self.revision.label = label;
        self.revision.body = body;
        self.revision.list = Vec::new();
        self.revision.blocked = false;
        self.open_revision_form(INCOMPLETE, title_key, ok_key, fields);
    }

    // -----------------------------------------------------------------------------------------------------------
    // Withdraw revision

    /// `revision.withdraw {revision?, reason?, confirm?, cancel?}` (Check ▸ Revision ▸ Withdraw revision…): a withdrawal
    /// record after a released revision (`revision.withdraw`, doc 15 §5.10); the revision (by its label, the last
    /// released one by default) and the reason are required. Undoable as one step; not saved.
    pub(crate) fn act_revision_withdraw(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(out) = self.revision_start(WITHDRAW, p) {
            return out;
        }
        let labels = self.released_labels();
        let Some(last) = labels.last().cloned() else {
            return Outcome::refused(key!("reason-no-released-revision"));
        };
        if !self.in_form_of(WITHDRAW) {
            self.revision.label = last.clone();
            self.revision.body = vec![strings::text(key!("revision-withdraw-text")).to_owned()];
            self.revision.list = Vec::new();
            self.revision.blocked = false;
            self.open_revision_form(
                WITHDRAW,
                key!("revision-withdraw-title"),
                key!("dialog-withdraw"),
                vec![
                    field(
                        "revision",
                        key!("form-revision-revision"),
                        &crate::shell::choices::NONE,
                        last,
                    ),
                    field(
                        "reason",
                        key!("form-revision-reason"),
                        &crate::shell::choices::NONE,
                        String::new(),
                    ),
                ],
            );
        }
        if let Err(e) = self.fill_form(p, &["revision", "reason"]) {
            return e;
        }
        let confirm = or_return!(crate::shell::jobs::bool_param(p, "confirm", false));
        if !confirm {
            return Outcome::Done;
        }
        let label = self.form_value("revision");
        let Some(id) = self
            .project
            .as_ref()
            .and_then(|p| p.session.released_revision(&label))
            .filter(|_| labels.contains(&label))
        else {
            return self.revision_failed(strings::format(key!("error-revision-unknown"), &[&label]));
        };
        let reason = self.form_value("reason");
        if reason.is_empty() {
            return self.revision_failed(strings::text(key!("error-revision-reason")).to_owned());
        }
        if let Err(e) = self.person_gate() {
            return e;
        }
        // The reason is what a person typed: the engine reads it (it is text, normalised) and refuses it in words.
        let cmd = AnyCommand::named::<WithdrawRevision>(json!({
            "revision": id.to_string(),
            "reason": reason,
        }));
        match self.submit_revision_command(&cmd) {
            Ok(()) => {
                self.revision_done();
                self.notify_with(
                    strings::format(key!("toast-revision-withdrawn"), &[&label]),
                    "edit",
                    true,
                );
                Outcome::Done
            }
            Err(e) => self.revision_command_failed(&e, &cmd),
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Set revision author

    /// `revision.set_author {role?, confirm?, cancel?}` (Check ▸ Revision ▸ Set revision author…): the author of the
    /// open revision as a party role (`revision.set_author`); never the checker's. Undoable as one step;
    /// not saved.
    pub(crate) fn act_revision_set_author(&mut self, p: &Map<String, Value>) -> Outcome {
        if let Some(out) = self.revision_start(SET_AUTHOR, p) {
            return out;
        }
        let Some((id, author, _)) = self
            .project
            .as_ref()
            .and_then(|p| p.session.open_revision_roles())
        else {
            return Outcome::refused(key!("reason-no-open-revision"));
        };
        let label = self.open_revision_label().unwrap_or_default();
        if !self.in_form_of(SET_AUTHOR) {
            let current = author
                .as_ref()
                .map_or_else(|| "author".to_owned(), ew_api::role_name);
            self.revision.label = label.clone();
            self.revision.body = vec![strings::format(key!("revision-author-text"), &[&label])];
            self.revision.list = Vec::new();
            self.revision.blocked = false;
            self.open_revision_form(
                SET_AUTHOR,
                key!("revision-author-title"),
                key!("dialog-set-author"),
                vec![field(
                    "role",
                    key!("form-revision-author"),
                    &crate::shell::choices::ROLES,
                    current,
                )],
            );
        }
        if let Err(e) = self.fill_form(p, &["role"]) {
            return e;
        }
        let confirm = or_return!(crate::shell::jobs::bool_param(p, "confirm", false));
        if !confirm {
            return Outcome::Done;
        }
        let Some(role) = role_of(&self.form_value("role")) else {
            return self.revision_failed(strings::text(key!("error-revision-role")).to_owned());
        };
        if let Err(e) = self.person_gate() {
            return e;
        }
        let cmd = SetRevisionAuthor {
            revision: id,
            role: role.clone(),
        };
        match self.submit_revision_command(&cmd) {
            Ok(()) => {
                self.revision_done();
                self.notify_with(
                    strings::format(key!("toast-revision-author"), &[&label, &role_words(&role)]),
                    "edit",
                    true,
                );
                Outcome::Done
            }
            Err(e) => self.revision_command_failed(&e, &cmd),
        }
    }

    /// Submits a revision command from the shell's own origin (`Origin::Gui` only in the window a person drives; the
    /// session refuses a `HumanOnly` command from any other).
    fn submit_revision_command(&mut self, cmd: &dyn DynCommand) -> Result<(), CmdError> {
        let origin = self.origin();
        let Some(project) = &mut self.project else {
            // Not reached: `revision_start` refuses every revision action without a project.
            return Ok(());
        };
        project
            .session
            .execute_with(cmd, Submit::from(origin))
            .map(|_| ())
    }

    /// A refused revision command, shown through [`command_failed`] (a refused parameter is named by its
    /// field's words); the refusal stays in the dialog.
    fn revision_command_failed(&mut self, e: &CmdError, cmd: &dyn DynCommand) -> Outcome {
        let params = cmd.to_json().unwrap_or(Value::Null);
        let message = refusal_text(command_failed(e, &params));
        self.revision_failed(message)
    }
}

#[cfg(test)]
mod tests {
    //! The revision dialogs' refusals and the release's warnings as whole texts in words.

    use std::path::PathBuf;

    use ew_api::checks::{CheckMode, CheckReport, Counts, Finding, FindingState, Target};
    use ew_api::{
        ApproveError, ArchiveRootWhy, CmdError, GateError, IncompleteReason, IncompleteWhy, Origin,
        ReleaseError, ReleaseTrouble, TroubleKind,
    };
    use serde_json::Value;

    use super::{approve_words, command_failed, incomplete_words, refusal_text, release_words, trouble_text};
    use crate::strings;

    const WAIVER: &str = "01900000-0000-7000-8000-000000000001";

    /// A finding of EW-REL-001 ("Four eyes") on `subject`.
    fn finding(subject: &str) -> Finding {
        let meta = ew_api::checks::rule("EW-REL-001").expect("a shipped rule").meta();
        Finding::new(meta, std::iter::empty::<Target>(), "d", subject)
    }

    /// A report whose one finding, on `subject`, is waived by `waiver`.
    fn waived(subject: &str, waiver: &str) -> CheckReport {
        let mut f = finding(subject);
        f.state = FindingState::Waived {
            waiver: waiver.to_owned(),
        };
        CheckReport {
            scheme: "pre-delivery",
            mode: CheckMode::Release,
            rules: vec![ew_api::checks::rule("EW-REL-001").expect("a shipped rule").meta()],
            findings: vec![f],
            counts: Counts::default(),
        }
    }

    /// Each `ApproveError` the window can meet reads as a whole text in words: no rule ID, no waiver
    /// ID, no `Display` or `Debug` text; a refused command goes through `command_failed`.
    #[test]
    fn every_approval_refusal_reads_in_words() {
        let unacknowledged = ApproveError::Unacknowledged(vec![WAIVER.parse().expect("an ID")]);
        let cases: Vec<(ApproveError, Option<CheckReport>, &str)> = vec![
            (
                ApproveError::ReadOnly,
                None,
                "The revision cannot be approved: the project is open read-only.",
            ),
            (
                ApproveError::NoAuthor {
                    label: "V1.0".to_owned(),
                },
                None,
                "V1.0 has no author yet. Set one with Set revision author…, then save.",
            ),
            (
                ApproveError::FourEyes {
                    role: ew_api::PartyRole::PanelBuilder,
                },
                None,
                "The revision cannot be approved: the panel builder is the same party as the author, and the four-eyes rule requires a checker from another party.",
            ),
            (
                ApproveError::Blocked(vec![finding("device -K1")]),
                None,
                "The revision cannot be approved: the release gate has 1 error besides the four-eyes rule.",
            ),
            (
                ApproveError::Blocked(vec![finding("device -K1"), finding("device -K2")]),
                None,
                "The revision cannot be approved: the release gate has 2 errors besides the four-eyes rule.",
            ),
            (
                unacknowledged.clone(),
                Some(waived("device -K1", WAIVER)),
                "The revision cannot be approved: the safety waivers in force are not acknowledged in the sign-off: Four-eyes principle on device -K1.",
            ),
            (
                unacknowledged,
                None,
                "The revision cannot be approved: the safety waivers in force are not acknowledged in the sign-off: a waiver for a finding that the check no longer reports.",
            ),
            (
                ApproveError::Gate(GateError::Unsaved),
                None,
                "The release gate cannot run: the project has unsaved changes and must be saved first.",
            ),
            (
                ApproveError::Command(CmdError::invalid_params(
                    "revision.approve",
                    "/checker",
                    ew_commands::text!("refusal-revision-checker-is-author"),
                )),
                None,
                "Approve revision: Checker: the checker and the author are the same party. Four eyes need two parties. Choose another checker.",
            ),
        ];
        for (e, report, text) in cases {
            let words = approve_words(&e, report.as_ref(), &Value::Null);
            assert_eq!(words, text, "{e:?}");
            assert!(!words.contains(WAIVER), "no waiver ID: {words}");
        }
    }

    /// In a Dutch window the approval names a safety waiver in force by its rule's Dutch title.
    #[test]
    fn a_dutch_approval_names_the_waiver_in_force_by_its_dutch_title() {
        let unacknowledged = ApproveError::Unacknowledged(vec![WAIVER.parse().expect("an ID")]);
        assert!(strings::set_locale("nl"));
        let words = approve_words(&unacknowledged, Some(&waived("-K1", WAIVER)), &Value::Null);
        assert!(strings::set_locale("en"));
        assert_eq!(
            words,
            "De revisie kan niet worden goedgekeurd: de geldende veiligheidsvrijstellingen zijn niet erkend in de goedkeuring: Vierogenprincipe op -K1."
        );
    }

    /// Every `GateError` in words.
    #[test]
    fn every_gate_refusal_reads_in_words() {
        let cases = [
            (
                GateError::NoProject,
                "the project is not saved in a project folder",
            ),
            (
                GateError::Unsaved,
                "the project has unsaved changes and must be saved first",
            ),
            (
                GateError::IncompleteSave,
                "the project is still being saved, so wait until this is finished",
            ),
            (
                GateError::NoManifest,
                "the project has not been saved yet and must be saved first",
            ),
            (
                GateError::NoOpenRevision {
                    label: "V1.0".to_owned(),
                },
                "the project has no open revision",
            ),
            (
                GateError::NotTheOpenRevision {
                    label: "V1.0".to_owned(),
                    open: "V2.0".to_owned(),
                },
                "V1.0 is not the open revision, but V2.0 is",
            ),
        ];
        for (e, text) in cases {
            assert_eq!(
                approve_words(&ApproveError::Gate(e), None, &Value::Null),
                format!("The release gate cannot run: {text}.")
            );
        }
    }

    /// The `ReleaseError`s the window can meet, in words with file names only (never `Display`, which
    /// stays the CLI's; never the origin's `Debug`).
    #[test]
    fn every_release_refusal_reads_in_words() {
        let dir = PathBuf::from("projects").join("release-min");
        let archive = PathBuf::from("projects")
            .join("release-min.ew-archive")
            .join("V1.0.ewarchive");
        let reason = |why| IncompleteReason {
            archive: "V1.0.ewarchive".to_owned(),
            why,
        };
        let cases: Vec<(ReleaseError, String)> = vec![
            (
                ReleaseError::HumanOnly {
                    origin: Origin::CmdLog {
                        file: "x.ewcmd".to_owned(),
                    },
                },
                "a release must be started by a person in the program window".to_owned(),
            ),
            (
                ReleaseError::Gate(GateError::Unsaved),
                "the project has unsaved changes and must be saved first".to_owned(),
            ),
            (ReleaseError::ReadOnly, "the project is open read-only".to_owned()),
            (
                ReleaseError::Blocked(vec![finding("device -K1")]),
                "the release gate has 1 finding that blocks the release".to_owned(),
            ),
            (
                ReleaseError::Blocked(vec![finding("device -K1"), finding("device -K2")]),
                "the release gate has 2 findings that block the release".to_owned(),
            ),
            (
                ReleaseError::ArchiveRoot {
                    root: PathBuf::from("projects").join("archives"),
                    why: ArchiveRootWhy::InsideProject,
                },
                "the archive folder archives cannot be used: it is inside the project folder, but the archive must be stored outside the project"
                    .to_owned(),
            ),
            (
                ReleaseError::ArchiveRoot {
                    root: PathBuf::from("projects"),
                    why: ArchiveRootWhy::NoParent,
                },
                "the archive folder projects cannot be used: the project folder has no parent folder in which the archive folder can be placed"
                    .to_owned(),
            ),
            (
                ReleaseError::Incomplete {
                    archive: archive.clone(),
                },
                "the archive V1.0.ewarchive already exists because an earlier release was not completed, so use Settle the incomplete release… first"
                    .to_owned(),
            ),
            (
                ReleaseError::GitConsent {
                    worktree: dir.clone(),
                    tag: "ew/rev/V1.0".to_owned(),
                },
                "the project folder is in a git repository, so “Commit and tag in git” must be ticked to agree to the commit and the tag ew/rev/V1.0"
                    .to_owned(),
            ),
            (
                ReleaseError::TagExists {
                    tag: "ew/rev/V1.0".to_owned(),
                },
                "the git tag ew/rev/V1.0 already exists and cannot be moved by a release".to_owned(),
            ),
            (
                ReleaseError::Io {
                    path: archive.clone(),
                    error: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "C:\\secret (os error 5)"),
                },
                "V1.0.ewarchive could not be used: access to the folder or the file was denied".to_owned(),
            ),
            (
                ReleaseError::Io {
                    path: archive.clone(),
                    error: std::io::Error::other("(os error 1117)"),
                },
                "V1.0.ewarchive could not be used: the system reports an error".to_owned(),
            ),
            (ReleaseError::NoIncomplete, "there is no incomplete release".to_owned()),
            (
                ReleaseError::NotCompletable(reason(IncompleteWhy::Changed {
                    generation: 4,
                    saved: 5,
                })),
                "it cannot be completed: the project changed since the archive was written".to_owned(),
            ),
            (
                ReleaseError::Foreign(reason(IncompleteWhy::OtherProject)),
                "the archive V1.0.ewarchive in that folder is from another project, and the archive is kept".to_owned(),
            ),
            (
                ReleaseError::Unproven {
                    why: reason(IncompleteWhy::NoRecord),
                    completable: true,
                },
                "there is no record of a release from this project folder that wrote the archive V1.0.ewarchive, so it cannot \
                 be confirmed that it is a leftover from this folder, and the archive is kept until you complete the release \
                 with it or delete the file manually as a leftover"
                    .to_owned(),
            ),
            (
                ReleaseError::Unproven {
                    why: reason(IncompleteWhy::OtherRecord),
                    completable: false,
                },
                "the release from this project folder wrote a different file with the name V1.0.ewarchive, so it cannot be \
                 confirmed that this one is a leftover from this folder, and the archive is kept until you delete the file manually as a leftover"
                    .to_owned(),
            ),
        ];
        for (e, text) in cases {
            assert_eq!(release_words(&e), text, "{e:?}");
        }
        // Why an archive folder cannot be used is worded in the window's language, as the sentence around it.
        let inside = ReleaseError::ArchiveRoot {
            root: PathBuf::from("archives"),
            why: ArchiveRootWhy::InsideProject,
        };
        assert!(strings::set_locale("nl"));
        let words = release_words(&inside);
        assert!(strings::set_locale("en"));
        assert_eq!(
            words,
            "de archiefmap archives kan niet worden gebruikt: deze map staat in de projectmap, maar het archief moet \
             buiten het project worden bewaard"
        );
    }

    /// A refused withdrawal goes through `command_failed`, as the action shows it: the command by its
    /// title, the parameter by its field's words.
    #[test]
    fn a_refused_withdrawal_reads_in_words() {
        let e = CmdError::invalid_params(
            "revision.withdraw",
            "/reason",
            ew_commands::text!("refusal-revision-withdraw-no-reason"),
        );
        let params = serde_json::json!({ "revision": WAIVER, "reason": " " });
        assert_eq!(
            refusal_text(command_failed(&e, &params)),
            "Withdraw revision: Reason: enter a reason for the withdrawal"
        );
    }

    /// The counts of the blocked dialogs take their noun's number, for one and for two.
    #[test]
    fn the_blocked_counts_take_their_nouns_number() {
        let text = |n: usize, key| strings::format_count(key, n);
        let approve = crate::count_key!("revision-approve-blocked");
        let release = crate::count_key!("revision-release-blocked");
        assert_eq!(
            text(1, approve),
            "The release gate has 1 error besides the four-eyes rule. Correct or waive it first:"
        );
        assert_eq!(
            text(2, approve),
            "The release gate has 2 errors besides the four-eyes rule. Correct or waive them first:"
        );
        assert_eq!(
            text(1, release),
            "The release is blocked by 1 finding of the release gate:"
        );
        assert_eq!(
            text(2, release),
            "The release is blocked by 2 findings of the release gate:"
        );
    }

    /// Every kind of an incomplete release's reason has its words in each language, filled and apart, never the
    /// `Display` English: one sample per kind, walked by a match with no wildcard. No reason names a folder.
    #[test]
    fn every_reason_of_an_incomplete_release_reads_in_each_language() {
        let reasons = [
            IncompleteWhy::Damaged(ew_api::archive::ArchiveError::Layout("x".into())),
            IncompleteWhy::NoDescription,
            IncompleteWhy::OtherProject,
            IncompleteWhy::OtherRevision,
            IncompleteWhy::Changed {
                generation: 4,
                saved: 5,
            },
            IncompleteWhy::Gate(GateError::Unsaved),
            IncompleteWhy::ChangedOnDisk("pages/p1.jsonl".into()),
            IncompleteWhy::Pending("pages/p1.jsonl".into()),
            IncompleteWhy::Unreadable {
                path: PathBuf::from("the-folder").join("manifest.json"),
                kind: std::io::ErrorKind::PermissionDenied,
            },
            IncompleteWhy::NotSaved(ew_api::archive::ArchiveError::Project("x".into())),
            IncompleteWhy::TagElsewhere("ew/rev/V1.0".into()),
            IncompleteWhy::NoStateDir,
            IncompleteWhy::NoRecord,
            IncompleteWhy::OtherRecord,
        ]
        .map(|why| IncompleteReason {
            archive: "V1.0.ewarchive".to_owned(),
            why,
        });
        for r in &reasons {
            match r.why {
                IncompleteWhy::Damaged(_)
                | IncompleteWhy::NoDescription
                | IncompleteWhy::OtherProject
                | IncompleteWhy::OtherRevision
                | IncompleteWhy::Changed { .. }
                | IncompleteWhy::Gate(_)
                | IncompleteWhy::ChangedOnDisk(_)
                | IncompleteWhy::Pending(_)
                | IncompleteWhy::Unreadable { .. }
                | IncompleteWhy::NotSaved(_)
                | IncompleteWhy::TagElsewhere(_)
                | IncompleteWhy::NoStateDir
                | IncompleteWhy::NoRecord
                | IncompleteWhy::OtherRecord => {}
            }
        }
        let en: Vec<String> = reasons.iter().map(incomplete_words).collect();
        assert!(strings::set_locale("nl"));
        let nl: Vec<String> = reasons.iter().map(incomplete_words).collect();
        assert!(strings::set_locale("en"));
        for ((r, en), nl) in reasons.iter().zip(&en).zip(&nl) {
            assert_ne!(en, nl);
            for words in [en, nl] {
                assert_ne!(*words, r.to_string());
                assert!(!words.contains('{') && !words.contains("the-folder"), "{words}");
            }
        }
        assert_eq!(
            nl[2],
            "het archief V1.0.ewarchive in die map hoort bij een ander project"
        );
    }

    /// A release's housekeeping warning names the file and its cause in words from the error's kind,
    /// never the OS text or its code: a record's as a file's, the records' folder's as a folder's.
    #[test]
    fn the_release_warnings_name_their_cause_in_words() {
        let trouble = |what, kind| ReleaseTrouble {
            what,
            path: PathBuf::from("state").join("releases"),
            error: "The directory name is invalid. (os error 267)".to_owned(),
            kind,
        };
        let cases = [
            (
                TroubleKind::RecordsNotRead,
                std::io::ErrorKind::NotFound,
                "The release records in the folder releases could not be read: the folder does not exist.",
            ),
            (
                TroubleKind::RecordsNotRead,
                std::io::ErrorKind::PermissionDenied,
                "The release records in the folder releases could not be read: access to the folder or the file was \
                 denied.",
            ),
            (
                TroubleKind::RecordsNotRead,
                std::io::ErrorKind::NotADirectory,
                "The release records in the folder releases could not be read: there is a file in the path where a folder is expected.",
            ),
            (
                TroubleKind::RecordsNotRead,
                std::io::ErrorKind::Other,
                "The release records in the folder releases could not be read: the system reports an error.",
            ),
            (
                TroubleKind::RecordNotRemoved,
                std::io::ErrorKind::PermissionDenied,
                "The release record releases could not be removed: access to the folder or the file was denied.",
            ),
            (
                TroubleKind::RecordNotUpdated,
                std::io::ErrorKind::NotFound,
                "The release record of releases could not be updated with the time of the archive: the file does not exist. If the release is discarded after a crash, the archive is kept.",
            ),
        ];
        for (what, kind, text) in cases {
            assert_eq!(trouble_text(&trouble(what, kind)), text);
        }
    }
}
