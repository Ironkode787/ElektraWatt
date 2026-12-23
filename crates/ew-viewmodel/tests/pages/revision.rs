// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The revision dialogs of Check ▸ Revision on copies of `fixtures/release-min` (one open
//! revision V1.0 with its author; no finding but EW-REL-001 before the sign-off). The dialogs open, fill, validate and
//! cancel in the headless shell through their own actions; a scripted confirm is refused with its whole text; a
//! person at the window approves, releases and withdraws. The release's housekeeping warnings in Messages.
//! A scripted purge is refused. Every refusal in words, the
//! incomplete release's confirmations with the git consent, counts in their noun's number, the
//! check messages without a command, the release's warnings with their cause in words.

use crate::common;
use ew_viewmodel::shell::start::dialogs::StartDialog;

use std::path::{Path, PathBuf};

use common::{Tmp, copy_dir, done, failed, refused};
use ew_testdir::RELEASE_MIN;
use ew_viewmodel::dialogs::{DialogAnswer, spec};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Dialog, Mode, ShellConfig, ShellModel};
use serde_json::{Value, json};

/// The date the window would pass (the shell never reads a clock).
const DATE: &str = "2026-10-30";
/// The refusal of every confirm that no person at the window made, as a whole text.
const PERSON: &str = "This needs a person at the window: a revision is approved, released, withdrawn or given its \
                      author only by a confirmation made there, never by a script, a replay or a plugin.";

/// A copy of the release fixture in `tmp`.
fn fixture_copy(tmp: &Tmp) -> PathBuf {
    let dir = tmp.0.join("release-min");
    copy_dir(Path::new(RELEASE_MIN), &dir);
    dir
}

fn config(tmp: &Tmp) -> ShellConfig {
    tmp.config()
}

/// The shell `make` makes, with the copy `dir` open for editing, on the heap: a test holds a pointer to it, never the
/// shell itself (about 38 KB, more with each member it gains), so that a test of several shells keeps its own frame
/// small; the shell is made in this function's frame, which is gone when it returns.
fn opened(make: impl FnOnce() -> ShellModel, dir: &Path) -> Box<ShellModel> {
    let mut shell = Box::new(make());
    done(&mut shell, "file.open", json!({ "dir": dir.to_string_lossy() }));
    shell
}

/// How a test makes a shell of one kind ([`opened`] makes it on the heap).
type Make = fn(ShellConfig) -> ShellModel;

/// The two shells no person drives: the headless one and a window a script drives.
const SCRIPTED: [Make; 2] = [|c| ShellModel::new(Mode::Headless, c), ShellModel::new_scripted];

/// The open form's action, its fields as `(name, value)` and its error.
fn form(shell: &ShellModel) -> (&'static str, Vec<(String, String)>, Option<String>) {
    match shell.dialog() {
        Some(Dialog::Form(f)) => (
            f.action,
            f.fields
                .iter()
                .map(|x| (x.name.to_string(), x.value.clone()))
                .collect(),
            f.error.as_ref().and_then(ew_viewmodel::strings::Kept::words),
        ),
        other => panic!("no form: {other:?}"),
    }
}

/// The lines of `ui.describe` from the dialog line on.
fn dialog_text(shell: &mut ShellModel) -> String {
    let d = shell.describe();
    let at = d.find("dialog \"").unwrap_or_else(|| panic!("no dialog in {d}"));
    d[at..]
        .lines()
        .take_while(|l| l.starts_with("dialog") || l.starts_with("  "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The archive a release of V1.0 writes beside the copy `dir` (the default root).
fn archive_of(dir: &Path) -> PathBuf {
    dir.parent()
        .unwrap()
        .join("release-min.ew-archive")
        .join("V1.0.ewarchive")
}

/// The first step (the dialogs open, fill, validate and cancel in the headless shell, through
/// their own actions with parameters): Approve, Release and Set author open with the gate's result in words, take
/// their fields from parameters, refuse a wrong typed label (whole text, kept in the dialog) and close with `cancel`.
#[test]
fn the_revision_dialogs_open_fill_validate_and_cancel_headless() {
    let tmp = Tmp::new("revision-headless");
    let dir = fixture_copy(&tmp);
    let mut s = opened(|| ShellModel::new(Mode::Headless, config(&tmp)), &dir);

    // Approve: the gate passes but for EW-REL-001; the checker's role and the typed label.
    done(&mut s, "revision.approve", json!({}));
    assert_eq!(
        dialog_text(&mut s),
        "dialog \"Approve revision V1.0\"\n  label \"The checker signs off the saved content of V1.0, written by the \
         author. The release gate runs on the saved project first; the sign-off is saved.\"\n  field \"Checker's role\": \
         \"checker\"\n  field \"Type the label to confirm\": \"\"\n  button \"Approve\"\n  button \"Cancel\""
    );
    done(&mut s, "revision.approve", json!({ "typed": "V0.9" }));
    assert_eq!(
        form(&s).1,
        vec![
            ("role".to_owned(), "checker".to_owned()),
            ("typed".to_owned(), "V0.9".to_owned())
        ]
    );
    assert_eq!(
        failed(
            &mut s,
            "revision.approve",
            json!({ "confirm": true, "date": DATE })
        ),
        "Type the revision label V1.0 to confirm."
    );
    assert_eq!(
        form(&s).2.as_deref(),
        Some("Type the revision label V1.0 to confirm.")
    );
    assert_eq!(
        failed(
            &mut s,
            "revision.approve",
            json!({ "role": "nobody", "typed": "V1.0", "confirm": true })
        ),
        "Choose a role."
    );
    done(&mut s, "revision.approve", json!({ "cancel": true }));
    assert!(s.dialog().is_none(), "cancel closes the dialog");

    // Release: refused by the gate's EW-REL-001 before the sign-off, so it shows the blocker and Close only. Counts take their noun's number (one finding)
    // and the check messages name no command.
    done(&mut s, "revision.release", json!({}));
    assert_eq!(
        dialog_text(&mut s),
        "dialog \"Release revision V1.0?\"\n  label \"The release is blocked by 1 finding of the release gate:\"\n  \
         item \"revision V1.0: checker not set; the checker approves the revision\"\n  button \"Close\""
    );
    done(&mut s, "revision.release", json!({ "cancel": true }));
    assert!(s.dialog().is_none());

    // Set author: the role field, the current author preselected.
    done(&mut s, "revision.set_author", json!({ "role": "engineer" }));
    assert_eq!(
        dialog_text(&mut s),
        "dialog \"Set the author of V1.0\"\n  label \"The party with this role is the author of V1.0; the checker who \
         approves it must have another role.\"\n  field \"Author's role\": \"engineer\"\n  button \"Set author\"\n  \
         button \"Cancel\""
    );
    done(&mut s, "revision.set_author", json!({ "cancel": true }));

    // Withdraw needs a released revision.
    assert_eq!(
        refused(&mut s, "revision.withdraw", json!({})),
        "reason-no-released-revision"
    );
    assert_eq!(
        refused(&mut s, "revision.incomplete", json!({})),
        "reason-no-incomplete-release"
    );
    s.shutdown();
}

/// The second step (the scripted confirm is refused, asserted on its whole text): every
/// confirm of a headless shell and of a window a script drives (the visual driver's `ShellModel::new_scripted`) is
/// refused with the person text and changes nothing.
#[test]
fn a_scripted_confirm_is_refused_with_the_whole_text() {
    let tmp = Tmp::new("revision-scripted");
    let dir = fixture_copy(&tmp);
    for make in SCRIPTED {
        let mut s = opened(|| make(config(&tmp)), &dir);
        assert!(!s.is_person());
        let rev = s.revision();
        let approve = json!({ "role": "checker", "typed": "V1.0", "date": DATE, "confirm": true });
        assert_eq!(failed(&mut s, "revision.approve", approve), PERSON);
        assert_eq!(
            form(&s).2.as_deref(),
            Some(PERSON),
            "the refusal stays in the dialog"
        );
        done(&mut s, "revision.approve", json!({ "cancel": true }));
        assert_eq!(
            failed(
                &mut s,
                "revision.set_author",
                json!({ "role": "engineer", "confirm": true })
            ),
            PERSON
        );
        done(&mut s, "ui.dismiss", Value::Null);
        assert_eq!(s.revision(), rev, "nothing was submitted");
        assert!(!s.is_dirty());
        s.shutdown();
    }
    // The sign-off is in place (a person approved it): the scripted release confirm is refused all the same, and no
    // archive is written.
    let mut person = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(
        &mut person,
        "revision.approve",
        json!({ "role": "checker", "typed": "V1.0", "date": DATE, "confirm": true }),
    );
    person.shutdown();
    for make in SCRIPTED {
        let mut s = opened(|| make(config(&tmp)), &dir);
        done(&mut s, "revision.release", json!({}));
        assert_eq!(form(&s).1, vec![("typed".to_owned(), String::new())]);
        let release = json!({ "typed": "V1.0", "date": DATE, "confirm": true });
        assert_eq!(failed(&mut s, "revision.release", release), PERSON);
        assert!(!archive_of(&dir).exists(), "nothing was released");
        assert_eq!(s.open_revision_label().as_deref(), Some("V1.0"));
        s.shutdown();
    }
}

/// The completing half (an ew-viewmodel test proves the completing half (approve, release,
/// withdraw on `fixtures/release-min`) by confirming the dialog through the same window-input path a click
/// takes): the window's shell (`ShellModel::new(Mode::Gui, …)`) dispatches each dialog's confirm button, as the window
/// does on a click (with the date it reads).
#[test]
fn a_person_at_the_window_approves_releases_and_withdraws() {
    let tmp = Tmp::new("revision-person");
    let dir = fixture_copy(&tmp);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    assert!(s.is_person());

    // The confirm the window sends is the dialog's own button: Approve is the Primary.
    done(&mut s, "revision.approve", json!({}));
    let d = s.dialog().cloned().unwrap();
    let approve = spec(&d, &s).primary.answer;
    assert_eq!(
        approve,
        DialogAnswer::Action("revision.approve", json!({ "confirm": true }))
    );
    done(&mut s, "revision.approve", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": DATE }),
    );
    assert!(s.dialog().is_none());
    assert!(!s.is_dirty(), "the approval is saved");
    assert!(
        s.notifications()
            .visible()
            .iter()
            .any(|n| n.text == "Approved revision V1.0; saved."),
        "the toast"
    );

    // Release: the six steps; Cancel is the Primary, Release the destructive button.
    done(&mut s, "revision.release", json!({}));
    let d = s.dialog().cloned().unwrap();
    let r = spec(&d, &s);
    assert!(r.confirms_destruction());
    assert_eq!(
        r.danger.as_ref().map(|b| b.answer.clone()),
        Some(DialogAnswer::Action(
            "revision.release",
            json!({ "confirm": true })
        ))
    );
    let text = dialog_text(&mut s);
    assert!(
        text.contains(
            "  item \"4. Write and verify the archive V1.0.ewarchive in the folder release-min.ew-archive\""
        ),
        "{text}"
    );
    assert!(
        text.contains("  item \"3. No git commit: the project folder is not in a git repository\""),
        "{text}"
    );
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": DATE }),
    );
    assert!(s.dialog().is_none());
    assert!(archive_of(&dir).exists(), "the archive is written");
    assert_eq!(s.open_revision_label(), None, "V1.0 is released");
    assert_eq!(s.released_labels(), vec!["V1.0".to_owned()]);
    assert!(
        s.notifications()
            .visible()
            .iter()
            .any(|n| n.text == "Released revision V1.0 as V1.0.ewarchive."),
        "the toast"
    );

    // Withdraw: the last released revision, a reason required.
    done(&mut s, "revision.withdraw", json!({}));
    assert_eq!(
        form(&s).1,
        vec![
            ("revision".to_owned(), "V1.0".to_owned()),
            ("reason".to_owned(), String::new())
        ]
    );
    assert_eq!(
        failed(&mut s, "revision.withdraw", json!({ "confirm": true })),
        "Give the reason for the withdrawal."
    );
    assert_eq!(
        failed(
            &mut s,
            "revision.withdraw",
            json!({ "revision": "V9.9", "reason": "wrong", "confirm": true })
        ),
        "V9.9 is not a released revision of this project."
    );
    done(
        &mut s,
        "revision.withdraw",
        json!({ "revision": "V1.0", "reason": "issued in error", "confirm": true }),
    );
    assert!(s.dialog().is_none());
    assert!(s.released_labels().is_empty(), "V1.0 is withdrawn");
    s.shutdown();
}

/// A dialog's specification as plain data: its title, paragraphs, Primary, other buttons and danger button, each
/// button as `(label, answer)`.
type Buttons = Vec<(String, DialogAnswer)>;
fn whole_spec(shell: &ShellModel) -> (String, Vec<String>, Buttons, Buttons, Buttons) {
    let d = shell.dialog().cloned().expect("a dialog");
    let s = spec(&d, shell);
    let button = |b: &ew_viewmodel::dialogs::DialogButton| (b.label.clone(), b.answer.clone());
    (
        s.title.clone(),
        s.body.clone(),
        vec![button(&s.primary)],
        s.secondary.iter().map(button).collect(),
        s.danger.iter().map(button).collect(),
    )
}

/// The approved fixture copy `dir` with an incomplete release of V1.0 beside it: the archive of a released copy of it
/// (`<other>/release-min`, outside `dir`'s folder), copied into `dir`'s archive root, as a release that stopped before
/// its stamp leaves it. No run record of `dir` proves it `dir`'s own.
fn incomplete_beside(tmp: &Tmp, dir: &Path, other: &Path) {
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(tmp)), dir);
    done(
        &mut s,
        "revision.approve",
        json!({ "role": "checker", "typed": "V1.0", "date": DATE, "confirm": true }),
    );
    s.shutdown();
    copy_dir(dir, other);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(tmp)), other);
    done(
        &mut s,
        "revision.release",
        json!({ "typed": "V1.0", "date": DATE, "confirm": true }),
    );
    s.shutdown();
    std::fs::create_dir_all(archive_of(dir).parent().unwrap()).unwrap();
    std::fs::copy(archive_of(other), archive_of(dir)).unwrap();
}

/// The incomplete-release offer at open: an archive of the open revision's label in the archive root (a release
/// that stopped before its stamp, here the archive of a released copy) is offered when the project opens: Not now (the
/// Primary) and Complete release; no Discard archive, since no run record of this folder proves it its own.
///
/// Completing an incomplete release asks, like a release: Complete release opens its
/// confirmation, Cancel the Primary and Complete release the danger button; outside a git repository it shows no
/// consent toggle. A scripted shell's confirm is refused with the person text; the window's
/// completes the release.
#[test]
fn the_incomplete_release_is_offered_at_open_and_completed_by_a_person() {
    let tmp = Tmp::new("revision-incomplete");
    let dir = fixture_copy(&tmp);
    let other = tmp.0.join("other").join("release-min");
    incomplete_beside(&tmp, &dir, &other);

    let mut h = opened(|| ShellModel::new_scripted(config(&tmp)), &dir);
    assert_eq!(form(&h).0, "revision.incomplete", "offered at open");
    assert!(h.has_incomplete_release());
    assert_eq!(
        whole_spec(&h),
        (
            "Settle the incomplete release of V1.0?".to_owned(),
            vec![
                "A release of V1.0 stopped before its stamp and left the archive V1.0.ewarchive.".to_owned(),
                "Complete release stamps the revision released with it, committing and tagging it when the project \
                 folder is in a git repository."
                    .to_owned(),
                "It is not provably this folder's own leftover, so it is not offered for discarding; remove the file \
                 by hand if you know it is one."
                    .to_owned(),
            ],
            vec![("Not now".to_owned(), DialogAnswer::Dismiss)],
            vec![(
                "Complete release".to_owned(),
                DialogAnswer::Action("revision.incomplete", json!({ "how": "complete" }))
            )],
            vec![],
        )
    );
    // Not this folder's own: no discard confirmation either.
    assert_eq!(
        failed(&mut h, "revision.incomplete", json!({ "how": "discard" })),
        "It is not provably this folder's own leftover, so it is not offered for discarding; remove the file by hand \
         if you know it is one."
    );
    done(&mut h, "revision.incomplete", json!({ "how": "complete" }));
    let confirmation = (
        "Complete the release of V1.0?".to_owned(),
        vec![
            "Completing stamps V1.0 released with the archive V1.0.ewarchive and saves the project. It cannot be \
             undone."
                .to_owned(),
        ],
        vec![("Cancel".to_owned(), DialogAnswer::Dismiss)],
        vec![],
        vec![(
            "Complete release".to_owned(),
            DialogAnswer::Action(
                "revision.incomplete",
                json!({ "how": "complete", "confirm": true }),
            ),
        )],
    );
    assert_eq!(whole_spec(&h), confirmation);
    assert!(form(&h).1.is_empty(), "no git consent outside a repository");
    assert_eq!(
        failed(
            &mut h,
            "revision.incomplete",
            json!({ "how": "complete", "confirm": true })
        ),
        PERSON
    );
    assert_eq!(h.open_revision_label().as_deref(), Some("V1.0"));
    h.shutdown();

    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    assert_eq!(form(&s).0, "revision.incomplete");
    done(&mut s, "revision.incomplete", json!({ "how": "complete" }));
    assert_eq!(whole_spec(&s), confirmation);
    done(
        &mut s,
        "revision.incomplete",
        json!({ "how": "complete", "confirm": true }),
    );
    assert!(s.dialog().is_none());
    assert!(!s.has_incomplete_release());
    assert_eq!(s.open_revision_label(), None, "V1.0 is released with the archive");
    assert_eq!(s.released_labels(), vec!["V1.0".to_owned()]);
    s.shutdown();
}

/// `git` in `dir` with `args`; its standard output on success.
fn git_in(dir: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The consent passed is the toggle's value, never a constant `true`: in a git repository
/// the confirmation of Complete release shows the consent toggle, off; confirming with it off is refused with the
/// whole text (the release would commit and tag), and nothing is committed or tagged; with it on the release completes
/// and the tag is created. Skipped without a git executable on the path.
#[test]
fn ruling2_completing_in_a_git_repository_passes_the_toggle_as_consent() {
    if git_in(Path::new("."), &["--version"]).is_none() {
        eprintln!("skipped: no git executable on the path");
        return;
    }
    let tmp = Tmp::new("revision-complete-git");
    let repo = tmp.0.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    for args in [
        &["init", "--quiet"][..],
        &["config", "user.name", "ElektraWatt test"],
        &["config", "user.email", "test@example.invalid"],
        &["config", "commit.gpgsign", "false"],
        &["config", "tag.gpgsign", "false"],
        &["config", "core.autocrlf", "false"],
    ] {
        git_in(&repo, args).unwrap_or_else(|| panic!("git {args:?}"));
    }
    std::fs::write(repo.join("README"), "a repository of the revision test\n").unwrap();
    git_in(&repo, &["add", "README"]).unwrap();
    git_in(&repo, &["commit", "--quiet", "-m", "init"]).unwrap();
    let dir = repo.join("release-min");
    copy_dir(Path::new(RELEASE_MIN), &dir);
    let other = tmp.0.join("other").join("release-min");
    incomplete_beside(&tmp, &dir, &other);
    let head = git_in(&repo, &["rev-parse", "HEAD"]);

    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(&mut s, "revision.incomplete", json!({ "how": "complete" }));
    let (title, body, ..) = whole_spec(&s);
    assert_eq!(title, "Complete the release of V1.0?");
    assert_eq!(
        body,
        vec![
            "Completing stamps V1.0 released with the archive V1.0.ewarchive and saves the project. It cannot be \
             undone."
                .to_owned(),
            "The project folder is in a git repository: completing commits it and creates the tag ew/rev/V1.0."
                .to_owned(),
        ]
    );
    assert_eq!(
        form(&s).1,
        vec![("git".to_owned(), "false".to_owned())],
        "the toggle, off"
    );
    assert_eq!(
        failed(
            &mut s,
            "revision.incomplete",
            json!({ "how": "complete", "confirm": true })
        ),
        "Tick \u{201c}Commit and tag in git\u{201d}: the project folder is in a git repository, and the release \
         commits it and creates the tag ew/rev/V1.0."
    );
    assert_eq!(git_in(&repo, &["rev-parse", "HEAD"]), head, "nothing committed");
    assert_eq!(git_in(&repo, &["tag", "--list"]).as_deref(), Some(""), "no tag");
    assert_eq!(s.open_revision_label().as_deref(), Some("V1.0"));

    done(
        &mut s,
        "revision.incomplete",
        json!({ "how": "complete", "git": true, "confirm": true }),
    );
    assert!(s.dialog().is_none());
    assert_eq!(s.open_revision_label(), None, "V1.0 is released");
    assert_eq!(
        git_in(&repo, &["tag", "--list"]).as_deref(),
        Some("ew/rev/V1.0\n"),
        "the tag of the consented completion"
    );
    assert_ne!(git_in(&repo, &["rev-parse", "HEAD"]), head, "committed");
    s.shutdown();
}

/// Writes the run record that proves the incomplete release of `dir` its own (as the release that wrote the archive
/// would have kept it before a crash), through the release's own record format (`ew_api::archive`), in the shell's
/// state directory.
fn record_as_own(tmp: &Tmp, dir: &Path) {
    write_own_record(dir, &tmp.0.join("config").join("state"));
}

/// [`record_as_own`] for the state directory `state`.
fn write_own_record(dir: &Path, state: &Path) {
    use ew_api::{Recovery, Session, SessionOptions, StoreOptions, archive};
    let mut options = StoreOptions::new("revision-test");
    options.state_dir = Some(state.to_path_buf());
    let (session, _) = Session::open(dir, options, SessionOptions::default(), Recovery::Keep).expect("opens");
    let found = session
        .incomplete_release(None)
        .expect("looks")
        .expect("the incomplete release");
    let store = session.store().expect("a store");
    let vfs = &**store.vfs();
    let state = store.state_dir().expect("a state directory");
    let (_, generation, _) = found.facts.clone().expect("its facts");
    let record = archive::RunRecord {
        project_dir: archive::path_text(vfs, store.root()),
        archive: archive::path_text(vfs, &found.archive),
        project: session.query().project().id.to_string(),
        revision: found.revision.to_string(),
        label: found.label.clone(),
        generation,
        sha256: found.sha256.to_string(),
        modified: vfs
            .stat(&found.archive)
            .ok()
            .and_then(|s| s.modified)
            .and_then(archive::record_time),
        run: "revision-test-run".to_owned(),
    };
    archive::write_run_record(vfs, state, &record).expect("the record");
    drop(session);
}
/// Discard archive also gets a danger confirmation with Cancel as the primary button: a
/// provably own incomplete release offers Discard archive (the danger button of the offer), which opens its
/// confirmation; cancelled there, the archive stays and the release is still incomplete.
#[test]
fn ruling2_a_discard_cancelled_at_its_confirmation_keeps_the_archive() {
    let tmp = Tmp::new("revision-discard");
    let dir = fixture_copy(&tmp);
    let other = tmp.0.join("other").join("release-min");
    incomplete_beside(&tmp, &dir, &other);
    record_as_own(&tmp, &dir);
    let bytes = std::fs::read(archive_of(&dir)).unwrap();

    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    let (title, _, primary, secondary, danger) = whole_spec(&s);
    assert_eq!(title, "Settle the incomplete release of V1.0?");
    assert_eq!(primary, vec![("Not now".to_owned(), DialogAnswer::Dismiss)]);
    assert_eq!(
        secondary,
        vec![(
            "Complete release".to_owned(),
            DialogAnswer::Action("revision.incomplete", json!({ "how": "complete" }))
        )]
    );
    assert_eq!(
        danger,
        vec![(
            "Discard archive".to_owned(),
            DialogAnswer::Action("revision.incomplete", json!({ "how": "discard" }))
        )]
    );
    done(&mut s, "revision.incomplete", json!({ "how": "discard" }));
    assert_eq!(
        whole_spec(&s),
        (
            "Discard the archive of V1.0?".to_owned(),
            vec![
                "Discarding deletes the archive V1.0.ewarchive, and the git tag this release created, if any; V1.0 \
                 stays open. It cannot be undone."
                    .to_owned()
            ],
            vec![("Cancel".to_owned(), DialogAnswer::Dismiss)],
            vec![],
            vec![(
                "Discard archive".to_owned(),
                DialogAnswer::Action("revision.incomplete", json!({ "how": "discard", "confirm": true }))
            )],
        )
    );
    // Cancel (the Primary) closes it: nothing is discarded.
    done(&mut s, "ui.dismiss", Value::Null);
    assert!(s.dialog().is_none());
    assert_eq!(
        std::fs::read(archive_of(&dir)).unwrap(),
        bytes,
        "the archive stays"
    );
    assert!(s.has_incomplete_release());
    assert_eq!(s.open_revision_label().as_deref(), Some("V1.0"));
    // The same through `cancel`: the confirmation closes, the archive stays.
    done(&mut s, "revision.incomplete", json!({ "how": "discard" }));
    done(&mut s, "revision.incomplete", json!({ "cancel": true }));
    assert!(s.dialog().is_none());
    assert_eq!(std::fs::read(archive_of(&dir)).unwrap(), bytes);
    s.shutdown();
}

/// After a release, the window drains them and shows each once as a Messages entry in
/// words, with the file name only. The entry has severity Warning, and its rule column names the source in a word
/// ("Release"), not an ID. One toast points to Messages in its text: a state directory whose release records
/// cannot be read gives one warning under Warnings ▸ Release and one toast; an open without trouble shows none.
#[test]
fn the_release_warnings_show_once_in_messages() {
    let tmp = Tmp::new("revision-ft842");
    let dir = fixture_copy(&tmp);
    // No trouble: nothing in Messages, no toast.
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(&mut s, "messages.show", json!({ "on": true }));
    let t = s.nav(NavKind::Messages).and_then(|n| n.table()).unwrap();
    assert!(t.nodes.iter().all(|n| !n.key.contains("rule:release")));
    assert!(
        s.notifications()
            .visible()
            .iter()
            .all(|n| !n.text.contains("see Messages"))
    );
    s.shutdown();
    // The folder of the release records is a file: the records cannot be read when the project opens.
    let releases = tmp.0.join("config").join("state").join("releases");
    let _ = std::fs::remove_dir_all(&releases);
    std::fs::create_dir_all(releases.parent().unwrap()).unwrap();
    std::fs::write(&releases, b"not a folder").unwrap();
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(&mut s, "messages.show", json!({ "on": true }));
    let t = s.nav(NavKind::Messages).and_then(|n| n.table()).unwrap();
    let rows: Vec<_> = t
        .nodes
        .iter()
        .filter(|n| n.key.starts_with("severity:warning/rule:release/"))
        .collect();
    assert_eq!(rows.len(), 1, "one entry");
    let row = rows[0];
    assert_eq!(row.role, NavRole::Finding);
    assert_eq!(
        row.cells,
        vec![
            "warning".to_owned(),
            "Release".to_owned(),
            // The cause in words from the error's kind, never the OS text or its code.
            "The release records in the folder releases could not be read: the path holds a file where a folder \
             should be."
                .to_owned(),
            String::new(),
            String::new(),
            String::new(),
            "open".to_owned(),
        ]
    );
    let group = &t.nodes[row.parent.unwrap() as usize];
    assert_eq!((group.label.as_str(), group.role), ("Release", NavRole::Rule));
    assert_eq!(t.nodes[group.parent.unwrap() as usize].key, "severity:warning");
    let toasts: Vec<_> = s
        .notifications()
        .visible()
        .iter()
        .filter(|n| n.text.contains("see Messages"))
        .map(|n| n.text.clone())
        .collect();
    assert_eq!(
        toasts,
        vec!["The release left housekeeping warnings (1): see Messages.".to_owned()]
    );
    // Shown once: another fetch of the table keeps the one entry and adds no toast.
    done(&mut s, "messages.show", json!({ "on": false }));
    done(&mut s, "messages.show", json!({ "on": true }));
    let t = s.nav(NavKind::Messages).and_then(|n| n.table()).unwrap();
    assert_eq!(
        t.nodes
            .iter()
            .filter(|n| n.key.starts_with("severity:warning/rule:release/"))
            .count(),
        1
    );
    assert_eq!(
        s.notifications()
            .visible()
            .iter()
            .filter(|n| n.text.contains("see Messages"))
            .count(),
        1
    );
    s.shutdown();
}

/// Words, not IDs, in every revision refusal: the gate that cannot run on unsaved
/// changes, the checker of the author's party and a refused author each read as a whole text in words; the refused
/// author goes through `command_failed` (the command by its title, the parameter by its field's words)
/// and stays in the dialog.
#[test]
fn ruling1_the_revision_refusals_read_in_words() {
    let tmp = Tmp::new("revision-words");
    let dir = fixture_copy(&tmp);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(
        &mut s,
        "revision.set_author",
        json!({ "role": "engineer", "confirm": true }),
    );
    // The gate runs on the saved project: with the new author unsaved it cannot run.
    done(&mut s, "revision.approve", json!({}));
    assert_eq!(
        dialog_text(&mut s),
        "dialog \"Approve revision V1.0\"\n  label \"The release gate cannot run: the project has unsaved changes; \
         save it first.\"\n  button \"Save and go on\"\n  button \"Close\""
    );
    done(&mut s, "revision.approve", json!({ "cancel": true }));
    done(&mut s, "file.save", json!({}));
    // The checker of the author's party.
    assert_eq!(
        failed(
            &mut s,
            "revision.approve",
            json!({ "role": "engineer", "typed": "V1.0", "date": DATE, "confirm": true })
        ),
        "The approval was refused: the engineer is the author's party; the four-eyes rule needs a checker of another \
         party."
    );
    done(&mut s, "revision.approve", json!({ "cancel": true }));
    // Approved by the checker; the author may not then take the checker's role.
    done(
        &mut s,
        "revision.approve",
        json!({ "role": "checker", "typed": "V1.0", "date": DATE, "confirm": true }),
    );
    let refusal = failed(
        &mut s,
        "revision.set_author",
        json!({ "role": "checker", "confirm": true }),
    );
    assert_eq!(
        refusal,
        // A refusal text is words, with no JSON pointer, UUID, requirement ID or nanometres
        "Set revision author: Role: the author is the checker's party; four eyes need another party: choose another \
         author"
    );
    assert_eq!(
        form(&s).2.as_deref(),
        Some(refusal.as_str()),
        "kept in the dialog"
    );
    s.shutdown();
}

/// A scripted purge is refused: the scripted window opens the purge
/// confirmation but its confirm is refused and deletes nothing; the headless shell refuses the action.
#[test]
fn ruling4_a_scripted_purge_is_refused() {
    let tmp = Tmp::new("revision-purge");
    let dir = tmp.0.join("small.ew");
    let logo = |bytes: &[u8]| json!({"cmd": "project.company.set", "params": {"logo": ew_api::base64_encode(bytes)}});
    {
        let mut s = Box::new(ShellModel::new(Mode::Gui, config(&tmp)));
        crate::common::make_project(&mut s, &dir, &[]);
        done(
            &mut s,
            "command.run",
            logo(br#"<svg viewBox="0 0 8 2"><rect width="8" height="2"/></svg>"#),
        );
        done(&mut s, "file.save", json!({}));
        done(
            &mut s,
            "command.run",
            logo(br#"<svg viewBox="0 0 3 3"><circle r="1"/></svg>"#),
        );
        done(&mut s, "file.save", json!({}));
        s.shutdown();
    }
    let files = || -> usize { std::fs::read_dir(dir.join("assets")).unwrap().count() };
    let before = files();
    let mut s = opened(|| ShellModel::new_scripted(config(&tmp)), &dir);
    done(&mut s, "project.purge_assets", json!({}));
    assert!(matches!(s.dialog(), Some(Dialog::ConfirmPurge { .. })));
    assert_eq!(
        refused(&mut s, "project.purge_assets", json!({ "confirm": true })),
        "reason-human-only"
    );
    assert_eq!(files(), before, "nothing was purged");
    s.shutdown();
    let mut h = opened(|| ShellModel::new(Mode::Headless, config(&tmp)), &dir);
    assert_eq!(
        refused(&mut h, "project.purge_assets", json!({ "confirm": true })),
        "reason-human-only"
    );
    assert_eq!(files(), before);
    h.shutdown();
}

/// The number of findings a revision dialog's list stands for: its lines, or the listed ones and "and <n> more".
fn listed_count(list: &[String]) -> usize {
    match list.last().and_then(|l| {
        l.strip_prefix("and ")?
            .strip_suffix(" more")?
            .parse::<usize>()
            .ok()
    }) {
        Some(more) => list.len() - 1 + more,
        None => list.len(),
    }
}

/// A copy of the sample whose release gate has errors (the sample's has none), its open revision V1.0 given its author
/// as the window gives it (a person's Set author), saved: the supply cables -101W1 and -103W1 lack their length
/// (EW-CORE-033 twice). Open in a headless shell.
fn with_gate_errors(tmp: &Tmp) -> Box<ShellModel> {
    let dir = tmp.sample_copy();
    copy_dir(Path::new(common::SAMPLE), &dir);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(tmp)), &dir);
    done(
        &mut s,
        "revision.set_author",
        json!({ "role": "engineer", "confirm": true }),
    );
    for cable in ["tag:-101W1", "tag:-103W1"] {
        done(
            &mut s,
            "command.run",
            json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": cable}],
                "path": "cable.length", "value": "missing"}}),
        );
    }
    done(&mut s, "file.save", json!({}));
    s.shutdown();
    opened(|| ShellModel::new(Mode::Headless, config(tmp)), &dir)
}

/// On a copy of the sample with errors (V1.0 open, its author set) the blocked Approve names the four-eyes rule by its
/// title and the count in the plural, and the blocked Release counts its findings in the plural (the approval's errors
/// and the four-eyes finding). The count is the dialog's own list.
#[test]
fn ruling1_ruling4_the_errors_are_counted_in_words() {
    let tmp = Tmp::new("revision-errors");
    let mut s = with_gate_errors(&tmp);
    done(&mut s, "revision.approve", json!({}));
    let errors = listed_count(s.revision_list());
    assert!(errors >= 2, "several errors: {:?}", s.revision_list());
    let (body, label, confirmable) = s.revision_dialog().expect("the Approve form");
    assert_eq!(
        (body.to_vec(), label, confirmable),
        (
            vec![format!(
                "The release gate has {errors} errors besides the four-eyes rule; correct or waive them first:"
            )],
            "V1.0",
            false
        )
    );
    done(&mut s, "revision.approve", json!({ "cancel": true }));
    done(&mut s, "revision.release", json!({}));
    let blockers = listed_count(s.revision_list());
    let (body, _, confirmable) = s.revision_dialog().expect("the Release form");
    assert_eq!(
        (body.to_vec(), confirmable),
        (
            vec![format!(
                "The release is blocked by {blockers} findings of the release gate:"
            )],
            false
        )
    );
    assert_eq!(
        blockers,
        errors + 1,
        "the approval's errors and the four-eyes finding"
    );
    s.shutdown();
}

/// In nl-NL the Approve and Release dialogs list the gate's findings in Dutch, as Messages
/// renders them, never the English message.
#[test]
fn the_revision_dialogs_list_the_findings_in_dutch() {
    let tmp = Tmp::new("revision-nl");
    let mut s = with_gate_errors(&tmp);
    done(&mut s, "view.language", json!({ "value": "nl" }));
    done(&mut s, "revision.approve", json!({}));
    let approve = s.revision_list().to_vec();
    done(&mut s, "revision.approve", json!({ "cancel": true }));
    done(&mut s, "revision.release", json!({}));
    let release = s.revision_list().to_vec();
    let first = [
        "-101W1 heeft nog geen lengte: typ die in de eigenschappen, of routeer de kabel in de layout",
        "-103W1 heeft nog geen lengte: typ die in de eigenschappen, of routeer de kabel in de layout",
    ];
    assert_eq!(
        (&approve[..2], &release[..2]),
        (&first.map(String::from)[..], &first.map(String::from)[..])
    );
    s.shutdown();
}

/// Output ▸ Workshop ▸ Rework list… (doc 13 §3.5): on a project without a release the dialog says how to get one and
/// Export… is greyed; after V1.0 is released it compares with V1.0 and finds nothing to change; a length typed since
/// then is one length to check, which Export… writes as CSV with a toast that names the file. With V1.0's archive gone
/// from beside the project, the dialog says so (not "no released revision"), in English and in Dutch.
#[test]
fn the_rework_list_compares_with_the_release() {
    let tmp = Tmp::new("revision-rework");
    let dir = fixture_copy(&tmp);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(&mut s, "rework.show", json!({}));
    assert_eq!(
        dialog_text(&mut s),
        "dialog \"Rework list\"\n  field \"Compare with\": \"\"\n  note \"This project has no released revision yet: \
         the rework list compares with a release. Release it on the Check tab, or choose an archive file.\"\n  button \
         \"Export…\" disabled: This project has no released revision yet: the rework list compares with a release. \
         Release it on the Check tab, or choose an archive file.\n  button \"Close\""
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "revision.approve", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": DATE }),
    );
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": DATE }),
    );
    done(&mut s, "rework.show", json!({}));
    let text = dialog_text(&mut s);
    assert!(
        text.contains("  field \"Compare with\": \"V1.0, released ")
            && text.contains("  label \"The list has no work: ")
            // What it does not compare is said without work too.
            && text.contains("  label \"Not on this list, so see the drawings: "),
        "{text}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "navigator.show", json!({"kind": "connections"}));
    done(
        &mut s,
        "navigator.table",
        json!({"kind": "connections", "on": true}),
    );
    done(
        &mut s,
        "table.set",
        json!({"kind": "connections", "column": "length", "value": "650", "rows": ["1.1"]}),
    );
    done(&mut s, "rework.show", json!({ "revision": "V1.0" }));
    let text = dialog_text(&mut s);
    assert!(
        text.contains("  label \"The work, in the order a fitter does it: 1 length to check.\""),
        "{text}"
    );
    assert!(text.contains("length — → 650 mm"), "{text}");
    let file = tmp.0.join("rework.csv");
    done(&mut s, "rework.export", json!({ "path": file.to_string_lossy() }));
    let csv = std::fs::read_to_string(&file).expect("the rework list is written");
    assert!(csv.starts_with("row,Action,No.,"), "{csv}");
    assert!(csv.contains("data,Check length,1.1,"), "{csv}");
    assert!(
        s.notifications()
            .visible()
            .iter()
            .any(|n| n.text == "Wrote the rework list to rework.csv."),
        "the toast"
    );
    done(&mut s, "ui.dismiss", json!({}));
    // Two devices with other tags: the wire between them is one row of two markers, and the work counts the markers.
    for (from, to) in [("tag:-1F1", "-1F9"), ("tag:-1E1", "-1E9")] {
        done(&mut s, "select.set", json!({ "refs": [from] }));
        done(
            &mut s,
            "props.set",
            json!({ "row": "device/derived.tag", "value": to }),
        );
    }
    done(&mut s, "rework.show", json!({ "revision": "V1.0" }));
    let text = dialog_text(&mut s);
    done(&mut s, "rework.export", json!({ "path": file.to_string_lossy() }));
    let csv = std::fs::read_to_string(&file).expect("the rework list is written");
    let marked = (csv.lines().filter(|l| l.starts_with("data,Re-mark,"))).collect::<Vec<_>>();
    let markers: usize = marked.iter().map(|l| l.matches("marker at ").count()).sum();
    assert!(markers > marked.len(), "{csv}");
    assert!(
        text.contains(&format!("{markers} markers to re-mark")),
        "{text}\n{csv}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    // V1.0's archive gone from the folder beside the project: said as what it is, in the window's language.
    let root = ew_api::archive::default_root(&dir).expect("an archive folder");
    std::fs::remove_file(root.join("V1.0.ewarchive")).expect("the archive removed");
    done(&mut s, "rework.show", json!({}));
    let text = dialog_text(&mut s);
    assert!(
        text.contains(
            "  note \"V1.0 is released, but its archive, V1.0.ewarchive, is not in the folder beside the project: \
             choose it with Archive file…\""
        ),
        "{text}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "view.language", json!({ "value": "nl" }));
    done(&mut s, "rework.show", json!({}));
    let text = dialog_text(&mut s);
    assert!(
        text.contains(
            "  note \"V1.0 is vrijgegeven, maar het archief ervan, V1.0.ewarchive, staat niet in de map naast het \
             project: kies het met Archiefbestand…\""
        ),
        "{text}"
    );
    s.shutdown();
}

/// A file chosen with Archive file… that is no archive is said so in the window's language, not in the
/// archive reader's English (which names its entries).
#[test]
fn a_file_that_is_no_archive_is_said_so_in_the_windows_language() {
    let tmp = Tmp::new("revision-rework-junk");
    let dir = fixture_copy(&tmp);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(&mut s, "view.language", json!({ "value": "nl" }));
    let junk = tmp.0.join("V1.0.ewarchive");
    std::fs::write(&junk, b"not an archive").expect("written");
    done(
        &mut s,
        "rework.archive",
        json!({ "path": junk.to_string_lossy() }),
    );
    let text = dialog_text(&mut s);
    assert!(
        text.contains("  note \"Het bestand is geen archief van ElektraWatt, of het is beschadigd"),
        "{text}"
    );
    s.shutdown();
}

/// The text of the status bar's revision field, empty without one.
fn revision_field(shell: &ShellModel) -> String {
    ew_viewmodel::status::bar(shell, false)
        .into_iter()
        .find(|f| f.kind == ew_viewmodel::status::StatusKind::Revision)
        .map(|f| f.text)
        .unwrap_or_default()
}

/// The window says where the revision stands and where its commands are: the status bar names it ("V1.0 open",
/// "V1.0 released …", "V2.0 open · … since V1.0"), the Check tab holds its group, the first change after the release
/// says once that it opens the next revision, and a release refused for unsaved changes offers Save and go on.
#[test]
fn the_window_says_where_the_revision_stands_and_offers_its_steps() {
    let tmp = Tmp::new("revision-stands");
    let dir = fixture_copy(&tmp);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    assert_eq!(revision_field(&s), "V1.0 open");
    let check = ew_viewmodel::command_bar::command_bar_of(&s, ew_viewmodel::command_bar::Tab::Check);
    let group = check
        .groups
        .iter()
        .find(|g| g.group == ew_viewmodel::command_bar::Group::Revision)
        .expect("the Check tab's Revision group");
    let ids: Vec<&str> = group.buttons.iter().map(|b| b.id).collect();
    assert_eq!(
        ids,
        [
            "revision.set_author",
            "revision.approve",
            "revision.release",
            "lists.revisions",
            "rework.show"
        ]
    );

    done(&mut s, "revision.approve", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": DATE }),
    );
    // Approved: the release is the next step, and the field says so.
    assert_eq!(revision_field(&s), "V1.0 approved");
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": DATE }),
    );
    assert!(
        revision_field(&s).starts_with("V1.0 released "),
        "{}",
        revision_field(&s)
    );

    let opened = "This change opens revision V2.0: V1.0 stays as released.";
    let said = |s: &ShellModel| s.notifications().entries().filter(|n| n.text == opened).count();
    assert_eq!(said(&s), 0);
    done(&mut s, "navigator.show", json!({"kind": "connections"}));
    done(
        &mut s,
        "navigator.table",
        json!({"kind": "connections", "on": true}),
    );
    for length in ["650", "700"] {
        done(
            &mut s,
            "table.set",
            json!({"kind": "connections", "column": "length", "value": length, "rows": ["1.1"]}),
        );
    }
    assert_eq!(said(&s), 1, "said once, at the change that opened V2.0");
    let field = revision_field(&s);
    assert!(
        field.starts_with("V2.0 open · ") && field.ends_with(" since V1.0"),
        "{field}"
    );

    // Release with unsaved changes names the step and offers it.
    done(&mut s, "revision.release", json!({}));
    let d = s.dialog().cloned().unwrap();
    let r = spec(&d, &s);
    assert_eq!(r.primary.label, "Save and go on");
    assert_eq!(
        r.primary.answer,
        DialogAnswer::Action("revision.release", json!({ "save": true }))
    );
    done(&mut s, "revision.release", json!({ "save": true }));
    assert!(!s.is_dirty(), "saved");
    assert_eq!(form(&s).0, "revision.release", "the release's dialog again");
    assert_ne!(
        spec(&s.dialog().cloned().unwrap(), &s).primary.label,
        "Save and go on"
    );
    s.shutdown();
}

/// The toast of the first change after a release speaks of this project only: opening another project with an open
/// revision, making a new one, opening the released one again or a step that changes nothing says nothing; a change of
/// the released project then says it once.
#[test]
fn the_next_revision_toast_speaks_of_this_project_only() {
    let tmp = Tmp::new("revision-opened-this");
    let dir = fixture_copy(&tmp);
    let other = tmp.0.join("other.ew");
    copy_dir(Path::new(RELEASE_MIN), &other);
    let mut s = opened(|| ShellModel::new(Mode::Gui, config(&tmp)), &dir);
    done(&mut s, "revision.approve", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.approve",
        json!({ "confirm": true, "date": DATE }),
    );
    done(&mut s, "revision.release", json!({ "typed": "V1.0" }));
    done(
        &mut s,
        "revision.release",
        json!({ "confirm": true, "date": DATE }),
    );
    let said = |s: &ShellModel| {
        s.notifications()
            .entries()
            .filter(|n| n.text.starts_with("This change opens revision"))
            .count()
    };
    let open = |s: &mut ShellModel, dir: &Path| {
        done(
            s,
            "file.open",
            json!({ "dir": dir.to_string_lossy(), "discard": true }),
        );
    };
    open(&mut s, &other);
    assert_eq!(said(&s), 0, "another project opened");
    open(&mut s, &dir);
    done(
        &mut s,
        "file.new",
        json!({ "dir": tmp.0.join("new.ew").to_string_lossy() }),
    );
    assert_eq!(said(&s), 0, "a new project made");
    open(&mut s, &dir);
    assert_eq!(said(&s), 0, "the released project opened again");
    done(&mut s, "navigator.show", json!({"kind": "connections"}));
    done(
        &mut s,
        "navigator.table",
        json!({"kind": "connections", "on": true}),
    );
    assert_eq!(said(&s), 0, "a step that changes nothing");
    done(
        &mut s,
        "table.set",
        json!({"kind": "connections", "column": "length", "value": "650", "rows": ["1.1"]}),
    );
    assert_eq!(said(&s), 1, "the change of the released project");
    s.shutdown();
}

fn same(value: Value) -> Result<Value, ew_api::MigrationError> {
    Ok(value)
}

/// A chain from the test format `0.0` to this one that changes nothing but the stamp.
static CHAIN: ew_api::Migrations = ew_api::Migrations {
    kinds: &[],
    formats: &[ew_api::FormatStep {
        from: "0.0",
        to: "0.1",
        manifest: same,
        record: same,
    }],
};

/// Save and go on on a project of an older format: the upgrade question comes first and stays in front (the revision's
/// dialog never covers it); answered, the project is saved, and Approve then opens without a step before it.
#[test]
fn save_and_go_on_asks_the_upgrade_first() {
    let tmp = Tmp::new("revision-save-upgrade");
    let dir = fixture_copy(&tmp);
    let manifest = std::fs::read_to_string(dir.join("manifest.json")).unwrap();
    let old = manifest
        .replace("\"format\": \"0.1\"", "\"format\": \"0.0\"")
        .replace("\"min_reader\": \"0.1\"", "\"min_reader\": \"0.0\"");
    assert_ne!(old, manifest);
    std::fs::write(dir.join("manifest.json"), old).unwrap();
    let mut s = Box::new(ShellModel::new(Mode::Gui, config(&tmp)));
    s.set_migrations_for_tests(Some(&CHAIN));
    done(&mut s, "file.open", json!({ "dir": dir.to_string_lossy() }));
    assert!(s.is_dirty(), "a migrated project differs from its files");
    done(&mut s, "revision.approve", json!({ "save": true }));
    assert!(
        matches!(
            s.dialog(),
            Some(Dialog::Start(StartDialog::ConfirmUpgrade { .. }))
        ),
        "{:?}",
        s.dialog()
    );
    done(&mut s, "file.upgrade", json!({}));
    assert!(!s.is_dirty(), "saved");
    done(&mut s, "revision.approve", json!({}));
    assert_eq!(form(&s).0, "revision.approve");
    assert_ne!(
        spec(&s.dialog().cloned().unwrap(), &s).primary.label,
        "Save and go on"
    );
    s.shutdown();
}

/// A text that sends a person to set the revision's author names the path the window has, in the registry's words: the
/// Check tab, its Revision group and the button "Set author" (Check ▸ Revision ▸ Set author), in both languages; EW-REL-001's
/// finding and the refusals of the revision commands said the palette's "Set revision author…" there.
#[test]
fn a_text_that_names_the_author_s_path_names_the_window_s() {
    use ew_viewmodel::key;
    let path = || {
        [
            key!("menu-check"),
            key!("group-revision"),
            key!("bar-revision-set-author"),
        ]
        .map(ew_viewmodel::strings::text)
        .join(" \u{25b8} ")
    };
    // The grid's reason on the revision's read-only Author and Checker rows says it too.
    let en = [
        include_str!("../../../ew-checks/texts/en-GB/rules.ftl"),
        include_str!("../../../ew-commands/texts/en-GB/refusals.ftl"),
        include_str!("../../../ew-api/texts/en-GB/session.ftl"),
    ];
    for file in en {
        assert!(file.contains(&format!(" {}", path())), "{}", path());
        assert!(!file.contains("Set revision author…"));
    }
    assert!(ew_viewmodel::strings::set_locale("nl"));
    let nl = [
        include_str!("../../../ew-checks/texts/nl-NL/rules.ftl"),
        include_str!("../../../ew-commands/texts/nl-NL/refusals.ftl"),
        include_str!("../../../ew-api/texts/nl-NL/session.ftl"),
    ];
    for file in nl {
        assert!(file.contains(&format!(" {}", path())), "{}", path());
        assert!(!file.contains("Auteur van revisie instellen…"));
    }
    assert!(ew_viewmodel::strings::set_locale("en"));
}
