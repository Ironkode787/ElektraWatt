// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! FR-UI-050's recovery half: a dirty session ended without a clean
//! close (`shutdown`) leaves its journal; the next editing open shows the project read-only with the recovery dialog
//! and writes nothing before a choice. Recover opens it editable and dirty with the edits, a notification and a
//! marker; Open read-only keeps the journal and the read-only access; Discard… asks, then opens it editable without
//! the edits; with the project saved by another session meanwhile so that a field collides, Recover fails, re-opens
//! read-only and says why.

use crate::common;
use ew_viewmodel::key;
use ew_viewmodel::shell::start::dialogs::StartDialog;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::{SAMPLE, Tmp, copy_dir, done, refused};
use ew_api::{Clock as _, CmdLog, Recovery, Session, SessionOptions, StoreOptions, SystemClock};
use ew_viewmodel::shell::{AccessMode, ConfirmAnswer, Dialog, Mode, Outcome, ShellConfig, ShellModel};
use serde_json::json;

fn config(tmp: &Tmp) -> ShellConfig {
    tmp.config()
}

fn shell(tmp: &Tmp, mode: Mode) -> ShellModel {
    ShellModel::new(mode, config(tmp))
}

fn project(tmp: &Tmp) -> PathBuf {
    tmp.0.join("small.ew")
}

fn open(s: &mut ShellModel, dir: &Path) {
    done(s, "file.open", json!({ "dir": dir.to_string_lossy() }));
}

/// The title of folio 101 set by a command-log line (one undo step).
fn set_title(s: &mut ShellModel, title: &str) {
    done(
        s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [{"ref": "folio:101"}],
            "path": "title", "value": title}}),
    );
}

/// Writes a lock left by a killed process on this computer (PID 0, which no system gives a program).
fn plant_dead_lock(dir: &Path) {
    let mut id = StoreOptions::new("0.0.0-test").identity;
    id.pid = 0;
    let rec = id.record(SystemClock.now());
    std::fs::write(dir.join(".~ew.lock"), rec.to_text()).unwrap();
}

/// A saved one-page project, then a session that edits its title and ends dirty without a clean close.
fn crashed(tmp: &Tmp) -> PathBuf {
    let dir = project(tmp);
    let mut s = shell(tmp, Mode::Headless);
    crate::common::make_project(&mut s, &dir, &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Saved"}),
    );
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    open(&mut s, &dir);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    set_title(&mut s, "Unsaved");
    assert!(s.is_dirty());
    // The end of a killed run with unsaved work: the journal and the dead process's lock stay.
    s.shutdown();
    plant_dead_lock(&dir);
    dir
}

/// Every file below `dirs` with its bytes (the project and the journals), leaving lock files out.
fn files(dirs: &[PathBuf]) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name == ".~ew.lock" || name.starts_with(".~ew.lock.stale-") {
                    continue;
                }
                out.insert(p.clone(), std::fs::read(&p).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    for d in dirs {
        walk(d, &mut out);
    }
    out
}

/// The Pages navigator's line of folio 101 (with its title).
fn title(s: &ShellModel) -> String {
    s.describe()
        .lines()
        .find(|l| l.contains("page \"101\" \""))
        .unwrap_or_default()
        .to_owned()
}

fn dialog_line(s: &ShellModel) -> String {
    s.describe()
        .lines()
        .find(|l| l.starts_with("  recovery "))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_leftover_journal_opens_read_only_with_the_dialog_and_nothing_is_written_before_a_choice() {
    use ew_viewmodel::actions::find;
    let tmp = Tmp::new("jb7-dialog");
    let dir = crashed(&tmp);
    let watched = [dir.clone(), tmp.0.join("config").join("state")];
    let before = files(&watched);
    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    assert!(matches!(
        s.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-recovery")
    ));
    let d = s.describe();
    assert!(
        d.contains(
            "dialog \"Recover unsaved changes?\"\n  label \"ElektraWatt stopped before the last changes to \
             small.ew were saved.\"\n  recovery transactions 1 base matches\n  button \"Recover\"\n  button \"Open \
             read-only\"\n  button \"Discard…\""
        ),
        "{d}"
    );
    assert!(!d.contains("Last change"), "no time in the describe text");
    assert_eq!(files(&watched), before, "nothing is written before a choice");
    // Anything but the dialog's answers is refused while it is open.
    assert_eq!(refused(&mut s, "help.about", json!({})), "reason-dialog-open");
    assert_eq!(
        refused(&mut s, "file.open", json!({"dir": dir.to_string_lossy()})),
        "reason-dialog-open"
    );
    assert_eq!(files(&watched), before);
    // The recovery flag of the registry entry decides: an action marked `answers_recovery` (ui.describe) goes and one
    // without it (help.about) refuses.
    assert!(find("ui.describe").unwrap().answers_recovery);
    assert!(!find("help.about").unwrap().answers_recovery);
    done(&mut s, "ui.describe", json!({}));
    assert_eq!(refused(&mut s, "help.about", json!({})), "reason-dialog-open");
    assert!(s.dialog().is_some(), "the dialog stays open");
    s.shutdown();
}

#[test]
fn recover_opens_the_project_editable_and_dirty_with_the_edits() {
    let tmp = Tmp::new("jb7-recover");
    let dir = crashed(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    assert!(title(&s).contains("Saved"), "the disk state: {}", title(&s));
    done(&mut s, "journal.recover", json!({}));
    assert_eq!(s.dialog(), None);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    assert!(s.is_dirty(), "recovered changes are unsaved");
    assert!(title(&s).contains("Unsaved"), "the edit is back: {}", title(&s));
    assert_eq!(s.toast().unwrap().text, "Recovered 1 change. Save to keep it.");
    assert_eq!(s.markers().len(), 1);
    assert_eq!(
        ew_viewmodel::strings::render(&s.markers()[0].text),
        "Recovered 1 change from the journal"
    );
    assert_eq!(s.banner(), None);
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    // The next open finds no journal and the saved edit.
    open(&mut s, &dir);
    assert_eq!(s.dialog(), None);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    assert!(title(&s).contains("Unsaved"));
    s.shutdown();
}

#[test]
fn open_read_only_keeps_the_journal_and_the_read_only_access() {
    let tmp = Tmp::new("jb7-keep");
    let dir = crashed(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    let watched = [dir.clone(), tmp.0.join("config").join("state")];
    let before = files(&watched);
    done(&mut s, "journal.keep", json!({}));
    assert_eq!(s.dialog(), None);
    assert!(s.can_discard_journal(), "read-only for the journal, as built");
    assert_eq!(
        s.banner(),
        Some(
            "This project has changes that were never saved, so it opened read-only. Open it again and choose \
             Recover to get them back."
        )
    );
    assert_eq!(
        refused(&mut s, "journal.recover", json!({})),
        "reason-no-recovery"
    );
    // Editing is refused (read-only); the journal is still there for the next open.
    assert_eq!(files(&watched), before);
    done(&mut s, "file.close", json!({}));
    open(&mut s, &dir);
    assert!(matches!(s.dialog(), Some(Dialog::Recovery { .. })));
    // Escape is Open read-only too.
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.dialog(), None);
    assert!(s.can_discard_journal());
    s.shutdown();
}

#[test]
fn discard_asks_then_opens_editable_without_the_edits() {
    let tmp = Tmp::new("jb7-discard");
    let dir = crashed(&tmp);
    // The window: Discard… asks; Cancel returns to the recovery dialog; Discard deletes the journal.
    let mut gui = shell(&tmp, Mode::Gui);
    open(&mut gui, &dir);
    done(&mut gui, "file.discard_journal", json!({}));
    assert!(matches!(
        gui.dialog(),
        Some(Dialog::Start(StartDialog::ConfirmJournalDiscard))
    ));
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Cancel), Outcome::Done);
    assert!(matches!(gui.dialog(), Some(Dialog::Recovery { .. })));
    done(&mut gui, "file.discard_journal", json!({}));
    assert_eq!(gui.answer_confirm(ConfirmAnswer::Discard), Outcome::Done);
    assert_eq!(gui.dialog(), None);
    assert_eq!(gui.access(), Some(AccessMode::Edit));
    assert!(!gui.is_dirty());
    assert!(title(&gui).contains("Saved"), "the edit is gone");
    gui.shutdown();
    // The journal is gone: the next open is editable at once.
    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    assert_eq!(s.dialog(), None);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    s.shutdown();
}

#[test]
fn a_script_discards_with_confirm() {
    let tmp = Tmp::new("jb7-script");
    let dir = crashed(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    match s.dispatch("file.discard_journal", &json!({})) {
        Outcome::Failed { message } => assert!(message.contains("\"confirm\": true"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(
        matches!(s.dialog(), Some(Dialog::Recovery { .. })),
        "asking changes nothing"
    );
    done(&mut s, "file.discard_journal", json!({"confirm": true}));
    assert_eq!(s.dialog(), None);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    assert!(title(&s).contains("Saved"));
    s.shutdown();
}

#[test]
fn a_collision_with_a_save_of_another_session_fails_the_recovery_and_reopens_read_only() {
    let tmp = Tmp::new("jb7-moved");
    let dir = crashed(&tmp);
    // Another session saves the same field meanwhile (it opens with the journal kept, as `ew` would).
    let mut store = StoreOptions::new("0.0.0-test");
    store.state_dir = Some(tmp.0.join("config").join("state"));
    let (mut other, report) = Session::open(&dir, store, SessionOptions::default(), Recovery::Keep).unwrap();
    assert!(report.recovery.is_some());
    let log = CmdLog::parse(
        "{\"$schema\":\"ew.cmdlog/1\",\"label\":\"other\"}\n{\"cmd\":\"fields.set\",\"params\":{\"kind\":\"page\",\
         \"targets\":[{\"ref\":\"folio:101\"}],\"path\":\"title\",\"value\":\"Elsewhere\"}}\n",
    )
    .unwrap();
    other.run_script(&log, "other").unwrap();
    other.save().unwrap();
    other.close();

    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    assert_eq!(dialog_line(&s), "  recovery transactions 1 base moved");
    let watched = [tmp.0.join("config").join("state")];
    done(&mut s, "journal.recover", json!({}));
    assert_eq!(
        dialog_line(&s),
        "  recovery transactions 1 base moved failed \"the same data was also changed in the project on disk. Use the merge panel to recover the changes.\""
    );
    let d = s.describe();
    assert!(!d.contains("button \"Recover\""), "{d}");
    assert!(
        d.contains("  button \"Open read-only\"\n  button \"Discard…\""),
        "{d}"
    );
    assert!(matches!(
        s.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-recovery")
    ));
    assert!(title(&s).contains("Elsewhere"), "the disk state");
    assert!(!files(&watched).is_empty(), "the leftover journal stays");
    assert_eq!(
        refused(&mut s, "journal.recover", json!({})),
        "reason-recovery-failed"
    );
    // Discard still answers it.
    done(&mut s, "file.discard_journal", json!({"confirm": true}));
    assert_eq!(s.access(), Some(AccessMode::Edit));
    assert!(title(&s).contains("Elsewhere"));
    s.shutdown();
}

/// A copy of the sample, the original of a Save As.
fn original(tmp: &Tmp) -> PathBuf {
    let original = tmp.sample_copy();
    copy_dir(Path::new(SAMPLE), &original);
    original
}

/// Opens `original` for editing and makes one unsaved edit (page 995).
fn edit(s: &mut ShellModel, original: &Path) {
    open(s, original);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    done(
        s,
        "command.run",
        json!({"cmd": "page.create", "params": {"number": 995}}),
    );
    assert!(s.is_dirty());
}

fn has_995(s: &ShellModel) -> bool {
    s.page_labels().iter().any(|l| l == "995")
}

/// Save As closes the original cleanly once the copy exists, so the
/// edits that went into the copy leave no journal behind and the original reopens editable, without the recovery
/// dialog and unchanged on disk.
#[test]
fn save_as_closes_the_original_so_it_reopens_editable_without_a_journal() {
    let tmp = Tmp::new("ft499-save-as");
    let mut s = shell(&tmp, Mode::Headless);
    let original = original(&tmp);
    let on_disk = files(std::slice::from_ref(&original));
    let state = tmp.0.join("config").join("state");
    let copy = tmp.0.join("copy.ew");
    edit(&mut s, &original);
    // The original's journal: the only one so far.
    let journal: Vec<PathBuf> = files(std::slice::from_ref(&state)).into_keys().collect();
    assert_eq!(journal.len(), 1, "{journal:?}");
    let journal_dir = journal[0].parent().unwrap().to_path_buf();
    done(&mut s, "file.save_as", json!({ "dir": copy.to_string_lossy() }));
    assert!(!s.is_dirty());
    assert!(!journal_dir.exists(), "the original's journal is gone");
    done(&mut s, "file.close", json!({}));
    assert!(
        files(std::slice::from_ref(&state)).is_empty(),
        "no journal is left"
    );
    assert_eq!(
        files(std::slice::from_ref(&original)),
        on_disk,
        "the original's records are as before the edit"
    );
    open(&mut s, &original);
    assert_eq!(s.dialog(), None);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    assert!(!s.can_discard_journal());
    assert!(!has_995(&s), "the original has no edit");
    done(&mut s, "file.close", json!({}));
    open(&mut s, &copy);
    assert!(has_995(&s), "the copy has the edit");
    s.shutdown();
}

/// A Save As that cannot create its folder leaves the original and its journal as they were, so the dirty
/// original is still recoverable after the session ends without a clean close.
#[test]
fn a_failed_save_as_keeps_the_original_journal() {
    let tmp = Tmp::new("ft499-failed");
    let mut s = shell(&tmp, Mode::Headless);
    let original = original(&tmp);
    edit(&mut s, &original);
    let blocker = tmp.0.join("a-file");
    std::fs::write(&blocker, b"x").unwrap();
    let target = blocker.join("copy.ew");
    match s.dispatch("file.save_as", &json!({ "dir": target.to_string_lossy() })) {
        Outcome::Failed { .. } => {}
        other => panic!("{other:?}"),
    }
    assert!(s.is_dirty());
    s.shutdown();
    let mut again = shell(&tmp, Mode::Headless);
    open(&mut again, &original);
    assert!(matches!(again.dialog(), Some(Dialog::Recovery { .. })));
    done(&mut again, "journal.recover", json!({}));
    assert!(has_995(&again), "the edit is recovered");
    again.shutdown();
}

/// While the recovery dialog is open over a drawing, a drawing tool refuses with the editor's reason, as the
/// menus grey it (the one gate), not with the page's.
#[test]
fn the_recovery_dialog_refuses_with_the_reason_the_gate_gives() {
    let tmp = Tmp::new("jb7-symbol-editor");
    let dir = crashed(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    crate::common::new_drawing(&mut s, "Recovered contact");
    // The drawing has changes: the way to another project asks about it, and `discard` passes.
    done(&mut s, "file.open", json!({ "dir": dir, "discard": true }));
    assert!(matches!(s.dialog(), Some(Dialog::Recovery { .. })));
    assert!(s.symbol_editor().is_some(), "the drawing stays under the dialog");
    assert_eq!(refused(&mut s, "tool.wire", json!({})), "symbol-editor-active");
    s.shutdown();
}

/// A lock held by a session that is still running opens the project read-only in a second window and refuses edits.
#[test]
fn a_lock_held_by_a_live_session_opens_read_only_and_refuses_edits() {
    let tmp = Tmp::new("lock-live");
    let dir = project(&tmp);
    let mut holder = shell(&tmp, Mode::Headless);
    crate::common::make_project(&mut holder, &dir, &[]);
    done(
        &mut holder,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Live"}),
    );
    done(&mut holder, "file.save", json!({}));
    assert_eq!(holder.access(), Some(AccessMode::Edit));

    let mut second = shell(&tmp, Mode::Headless);
    open(&mut second, &dir);
    assert!(matches!(
        second.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-locked")
    ));
    assert_eq!(
        second.banner(),
        Some(
            "This project is already open on this computer, so it opened read-only here. Close it there and open it \
             here again to edit it."
        )
    );
    assert_eq!(second.dialog(), None);
    assert_eq!(
        refused(
            &mut second,
            "page.new",
            json!({"folio": "102", "type": "multi_line", "title": "Blocked"}),
        ),
        "reason-read-only"
    );
    second.shutdown();
    holder.shutdown();
}

/// A lock left by a killed program without unsaved work opens for editing, with no dialog and no banner.
#[test]
fn a_lock_left_by_a_killed_program_without_unsaved_work_opens_for_editing() {
    let tmp = Tmp::new("lock-dead-clean");
    let dir = project(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    crate::common::make_project(&mut s, &dir, &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Saved"}),
    );
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    s.shutdown();
    plant_dead_lock(&dir);

    let mut again = shell(&tmp, Mode::Headless);
    open(&mut again, &dir);
    assert_eq!(again.access(), Some(AccessMode::Edit));
    assert_eq!(again.dialog(), None);
    assert_eq!(again.banner(), None);
    again.shutdown();
}

/// An unsure lock from another computer (older than an hour) opens read-only behind the "Edit this project here?"
/// dialog; Open read-only (Escape) keeps it read-only with the banner, and Edit here takes it over for editing.
#[test]
fn an_unsure_lock_from_another_host_asks_edit_here_and_each_button_works() {
    let tmp = Tmp::new("lock-unsure");
    let dir = project(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    crate::common::make_project(&mut s, &dir, &[]);
    done(
        &mut s,
        "page.new",
        json!({"folio": "101", "type": "multi_line", "title": "Saved"}),
    );
    done(&mut s, "file.save", json!({}));
    done(&mut s, "file.close", json!({}));
    s.shutdown();

    // Plant a lock from another computer whose last heartbeat was 2 hours ago.
    let mut id = StoreOptions::new("0.0.0-test").identity;
    id.user = "colleague".into();
    id.host = "other-workstation".into();
    let two_hours_ago = SystemClock.now() - std::time::Duration::from_secs(2 * 3600);
    let lock_path = dir.join(".~ew.lock");
    std::fs::write(&lock_path, id.record(two_hours_ago).to_text()).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&lock_path)
        .unwrap()
        .set_modified(two_hours_ago)
        .unwrap();

    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    assert!(matches!(
        s.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-locked")
    ));
    assert_eq!(
        s.banner(),
        Some(
            "This project may be open somewhere else, so it opened read-only. Open it again to edit it here."
        )
    );
    assert!(matches!(
        s.dialog(),
        Some(Dialog::Start(StartDialog::EditHere { .. }))
    ));
    let d = s.describe();
    assert!(
        d.contains(
            "dialog \"Edit this project here?\"\n  label \"small.ew may still be open somewhere else. If you edit \
             it here, it can no longer be saved there.\"\n  button \"Open read-only\"\n  button \"Edit here\""
        ),
        "{d}"
    );
    assert!(
        !d.contains("colleague") && !d.contains("other-workstation") && !d.contains("Last in use"),
        "the describe text holds no user, host or time: {d}"
    );

    // Open read-only (Escape) closes the dialog and keeps read-only with the banner.
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(s.dialog(), None);
    assert!(matches!(
        s.access(),
        Some(AccessMode::ReadOnly { reason_key }) if reason_key == key!("readonly-locked")
    ));
    assert_eq!(
        s.banner(),
        Some(
            "This project may be open somewhere else, so it opened read-only. Open it again to edit it here."
        )
    );

    // Reopen and press Edit here (`file.open` with `take_over: true`): opens for editing, no dialog, no banner.
    done(&mut s, "file.close", json!({}));
    open(&mut s, &dir);
    assert!(matches!(
        s.dialog(),
        Some(Dialog::Start(StartDialog::EditHere { .. }))
    ));
    done(
        &mut s,
        "file.open",
        json!({ "dir": dir.to_string_lossy(), "take_over": true }),
    );
    assert_eq!(s.dialog(), None);
    assert_eq!(s.access(), Some(AccessMode::Edit));
    assert_eq!(s.banner(), None);
    s.shutdown();
}

/// If another program takes the project while the recovery dialog is open, Recover says the project is now open
/// somewhere else instead of blaming the journal, and keeps the journal.
#[test]
fn recover_when_taken_meanwhile_names_in_use_and_keeps_the_journal() {
    let tmp = Tmp::new("lock-recover-in-use");
    let dir = crashed(&tmp);
    let mut s = shell(&tmp, Mode::Headless);
    open(&mut s, &dir);
    assert!(matches!(s.dialog(), Some(Dialog::Recovery { .. })));
    // Another live session opens the project while the recovery dialog is up.
    let mut holder_opts = StoreOptions::new("0.0.0-test");
    holder_opts.state_dir = None;
    let (holder, report) =
        Session::open(&dir, holder_opts, SessionOptions::default(), Recovery::Keep).unwrap();
    assert_eq!(report.access, ew_api::Access::Edit);

    let state = [tmp.0.join("config").join("state")];
    done(&mut s, "journal.recover", json!({}));
    assert_eq!(
        dialog_line(&s),
        "  recovery transactions 1 base matches failed \"the project is now open somewhere else\""
    );
    assert!(!files(&state).is_empty(), "the leftover journal stays");
    s.shutdown();
    holder.close();
}
