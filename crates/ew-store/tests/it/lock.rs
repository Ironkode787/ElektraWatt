// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lock file `.~ew.lock` of doc 05 §7 (ADR-0010 amendment 1; FR-COL-006, FR-COL-026), end to end on
//! the real file system with the small fixture: acquisition, read-only fallback, heartbeat,
//! lock loss, stale detection, takeover, release and the pruning of `.~ew.lock.stale-*` files.

// Test target: scratch-directory names from the clock, and the lock record's start time from the clock in whole seconds; every compared time is derived from that start (the lock logic itself takes the time as an argument).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::common::{small_fixture, tree};
use ew_store::lock::new_session_id;
use ew_store::{
    Access, Changes, Clock, Identity, LockRecord, LockState, ManualClock, OpenMode, Opened, ProcessProbe,
    ProcessState, ReadOnlyReason, SaveError, Standing, Store, StoreOptions,
};

const LOCK: &str = ".~ew.lock";
const STALE_PREFIX: &str = ".~ew.lock.stale-";
const MIN: Duration = Duration::from_secs(60);

/// A probe that reports the listed PIDs dead and every other PID alive without a start time.
#[derive(Debug)]
struct Probe(BTreeSet<u32>);

impl ProcessProbe for Probe {
    fn probe(&self, pid: u32) -> ProcessState {
        if self.0.contains(&pid) {
            ProcessState::Dead
        } else {
            ProcessState::Alive { started: None }
        }
    }
}

/// A scratch directory tree removed at the end of the test.
struct Scratch {
    base: ew_testdir::Tmp,
    project: PathBuf,
    state: PathBuf,
    clock: Arc<ManualClock>,
    start: SystemTime,
}

impl Scratch {
    fn new() -> Scratch {
        let base = ew_testdir::Tmp::new("ew-store-lock");
        let project = base.join("sample.ew");
        let state = base.join("state");
        std::fs::create_dir_all(&state).unwrap();
        ew_testdir::write_folder(&project, &small_fixture()).unwrap();
        // Whole seconds: the lock record and file times are compared at second precision.
        // The start of the test's manual clock; every compared time is derived from it.
        let whole = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let start = UNIX_EPOCH + Duration::from_secs(whole);
        Scratch {
            base,
            project,
            state,
            clock: Arc::new(ManualClock::new(start)),
            start,
        }
    }

    fn lock_path(&self) -> PathBuf {
        self.project.join(LOCK)
    }

    fn lock_bytes(&self) -> Vec<u8> {
        std::fs::read(self.lock_path()).unwrap()
    }

    fn lock_record(&self) -> LockRecord {
        LockRecord::parse(&self.lock_bytes()).expect("the lock file holds a record")
    }

    fn set_lock_mtime(&self, t: SystemTime) {
        set_mtime(&self.lock_path(), t);
    }

    fn opts(&self, pid: u32, host: &str, dead: &[u32]) -> StoreOptions {
        let mut o = StoreOptions::new("ElektraWatt test");
        o.state_dir = Some(self.state.clone());
        o.clock = Arc::clone(&self.clock) as Arc<dyn Clock>;
        o.identity = Identity {
            session: new_session_id(),
            user: "<os user>".into(),
            host: host.into(),
            pid,
            pid_started: UNIX_EPOCH,
            app_version: "ElektraWatt test".into(),
        };
        o.probe = Arc::new(Probe(dead.iter().copied().collect()));
        o
    }

    fn snapshot(&self) -> BTreeMap<String, Vec<u8>> {
        tree(&self.project)
    }

    fn stale_files(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.project)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with(STALE_PREFIX))
            .collect();
        v.sort();
        v
    }
}

fn set_mtime(path: &Path, t: SystemTime) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(t).unwrap();
}

fn locked_by(opened: &Opened) -> ew_store::LockInfo {
    match &opened.report.access {
        Access::ReadOnly(ReadOnlyReason::LockedBy(info)) => (**info).clone(),
        other => panic!("expected a read-only session locked by another, got {other:?}"),
    }
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

#[test]
fn first_open_takes_the_lock() {
    let s = Scratch::new();
    let o = s.opts(1001, "<host>", &[]);
    let session = o.identity.session.clone();
    let opened = Store::open(&s.project, o).unwrap();
    assert_eq!(opened.report.access, Access::Edit);
    assert!(s.lock_path().exists());
    let rec = s.lock_record();
    assert_eq!(rec.session, session);
    assert_eq!(rec.user, "<os user>");
    assert_eq!(rec.host, "<host>");
    assert_eq!(rec.pid, 1001);
    assert_eq!(rec.app_version, "ElektraWatt test");
    assert_eq!(
        s.lock_bytes(),
        rec.to_text().into_bytes(),
        "the file is the record's line"
    );
}

#[test]
fn second_instance_opens_read_only_naming_the_holder() {
    let s = Scratch::new();
    let a = Store::open(&s.project, s.opts(1001, "<host>", &[])).unwrap();
    assert_eq!(a.report.access, Access::Edit);
    let a_record = s.lock_record();
    let a_bytes = s.lock_bytes();

    let mut b = Store::open(&s.project, s.opts(1002, "<host>", &[])).unwrap();
    let info = locked_by(&b);
    assert_eq!(info.record.as_ref(), Some(&a_record));
    assert_eq!(info.standing, Standing::Here);
    assert_eq!(
        format!("{}", info.record.as_ref().unwrap()),
        format!("<os user>@<host> since {}", a_record.started_at)
    );

    let before = s.snapshot();
    match b.store.save(&b.model, Changes::All) {
        Err(SaveError::ReadOnly(_)) => {}
        other => panic!("expected SaveError::ReadOnly, got {other:?}"),
    }
    assert_eq!(s.snapshot(), before, "a read-only save writes nothing");
    assert_eq!(s.lock_bytes(), a_bytes, "B never touched the lock");
    drop(b);
    assert_eq!(s.lock_bytes(), a_bytes, "B's drop does not release A's lock");
    drop(a);
}

#[test]
fn read_only_mode_never_takes_the_lock() {
    let s = Scratch::new();
    let mut o = s.opts(1001, "<host>", &[]);
    o.mode = OpenMode::ReadOnly;
    let opened = Store::open(&s.project, o).unwrap();
    assert_eq!(opened.report.access, Access::ReadOnly(ReadOnlyReason::Requested));
    assert!(!s.lock_path().exists());
}

#[test]
fn heartbeat_refreshes_and_detects_loss() {
    let s = Scratch::new();
    let mut a = Store::open(&s.project, s.opts(1001, "<host>", &[])).unwrap();
    s.clock.advance(5 * MIN);
    assert_eq!(a.store.heartbeat().unwrap(), LockState::Held);
    let mtime = std::fs::metadata(s.lock_path()).unwrap().modified().unwrap();
    assert_eq!(secs(mtime), secs(s.clock.now()));

    // C takes the lock over behind A's back.
    let c = s.opts(1003, "<other host>", &[]).identity.record(s.clock.now());
    std::fs::write(s.lock_path(), c.to_text()).unwrap();
    assert_eq!(a.store.heartbeat().unwrap(), LockState::Lost(Some(c.clone())));
    match a.store.access() {
        Access::ReadOnly(ReadOnlyReason::LockLost(rec)) => assert_eq!(rec.as_deref(), Some(&c)),
        other => panic!("expected LockLost, got {other:?}"),
    }
    let before = s.snapshot();
    assert!(a.store.save(&a.model, Changes::All).is_err());
    assert_eq!(s.snapshot(), before);
    drop(a);
    assert_eq!(
        s.lock_record(),
        c,
        "a session that lost the lock leaves the new holder's lock alone"
    );

    // Variant: the lock file is deleted.
    let s = Scratch::new();
    let mut a = Store::open(&s.project, s.opts(1001, "<host>", &[])).unwrap();
    std::fs::remove_file(s.lock_path()).unwrap();
    assert_eq!(a.store.heartbeat().unwrap(), LockState::Lost(None));
    assert!(matches!(
        a.store.access(),
        Access::ReadOnly(ReadOnlyReason::LockLost(None))
    ));
}

#[test]
fn save_after_lock_loss_writes_nothing() {
    let s = Scratch::new();
    let mut a = Store::open(&s.project, s.opts(1001, "<host>", &[])).unwrap();
    let (edited, keys) = crate::common::edit_device(&a.model, 0, "unsaved after lock loss");
    let c = s.opts(1003, "<other host>", &[]).identity.record(s.clock.now());
    std::fs::write(s.lock_path(), c.to_text()).unwrap();
    let before = s.snapshot();
    match a.store.save(&edited, Changes::Keys(&keys)) {
        Err(SaveError::LockLost(rec)) => assert_eq!(rec.as_deref(), Some(&c)),
        other => panic!("expected SaveError::LockLost, got {other:?}"),
    }
    assert_eq!(s.snapshot(), before);
}

/// A crashes (its lock stays, last heartbeat at the clock's start) and the clock moves `after`.
fn crashed_holder(s: &Scratch, host: &str, pid: u32, after: Duration) -> String {
    let o = s.opts(pid, host, &[]);
    let session = o.identity.session.clone();
    let a = Store::open(&s.project, o).unwrap();
    assert_eq!(a.report.access, Access::Edit);
    a.store.crash();
    s.set_lock_mtime(s.start);
    s.clock.advance(after);
    session
}

/// A probe returning one fixed [`ProcessState`] for every PID.
#[derive(Debug)]
struct FixedProbe(ProcessState);

impl ProcessProbe for FixedProbe {
    fn probe(&self, _pid: u32) -> ProcessState {
        self.0
    }
}

#[test]
fn who_may_write() {
    let rec_start = UNIX_EPOCH + Duration::from_secs(1_792_222_918);
    struct Row {
        label: &'static str,
        raw_lock: Option<&'static [u8]>,
        holder_host: &'static str,
        holder_pid: u32,
        holder_started: SystemTime,
        opener_host: &'static str,
        opener_pid: u32,
        opener_started: SystemTime,
        age: Duration,
        probe: ProcessState,
        standing: Standing,
        edit_plain: bool,
        edit_take_over: bool,
    }
    let rows = [
        Row {
            label: "same host runs, 61 minutes old",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: 61 * MIN,
            probe: ProcessState::Alive {
                started: Some(rec_start),
            },
            standing: Standing::Here,
            edit_plain: false,
            edit_take_over: false,
        },
        Row {
            label: "same host runs, started before the record's time",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: Duration::ZERO,
            probe: ProcessState::Alive {
                started: Some(rec_start - 5 * MIN),
            },
            standing: Standing::Here,
            edit_plain: false,
            edit_take_over: false,
        },
        Row {
            label: "same host, no process",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: Duration::ZERO,
            probe: ProcessState::Dead,
            standing: Standing::Dead,
            edit_plain: true,
            edit_take_over: true,
        },
        Row {
            label: "same host, PID started two minutes later",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: Duration::ZERO,
            probe: ProcessState::Alive {
                started: Some(rec_start + 2 * MIN),
            },
            standing: Standing::Dead,
            edit_plain: true,
            edit_take_over: true,
        },
        Row {
            label: "same host, my own PID with another start",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1002,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start + 2 * MIN,
            age: Duration::ZERO,
            probe: ProcessState::Alive {
                started: Some(rec_start + 2 * MIN),
            },
            standing: Standing::Dead,
            edit_plain: true,
            edit_take_over: true,
        },
        Row {
            label: "same host, probe unknown, fresh",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: Duration::ZERO,
            probe: ProcessState::Unknown,
            standing: Standing::Unsure,
            edit_plain: false,
            edit_take_over: true,
        },
        Row {
            label: "other host, 59 minutes",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<other host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: 59 * MIN,
            probe: ProcessState::Dead,
            standing: Standing::Elsewhere,
            edit_plain: false,
            edit_take_over: false,
        },
        Row {
            label: "other host, 61 minutes",
            raw_lock: None,
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<other host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: 61 * MIN,
            probe: ProcessState::Alive {
                started: Some(rec_start),
            },
            standing: Standing::Unsure,
            edit_plain: false,
            edit_take_over: true,
        },
        Row {
            label: "no record, 59 minutes",
            raw_lock: Some(b"not a lock record\n"),
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: 59 * MIN,
            probe: ProcessState::Dead,
            standing: Standing::Elsewhere,
            edit_plain: false,
            edit_take_over: false,
        },
        Row {
            label: "no record, 61 minutes",
            raw_lock: Some(b"not a lock record\n"),
            holder_host: "<host>",
            holder_pid: 1001,
            holder_started: rec_start,
            opener_host: "<host>",
            opener_pid: 1002,
            opener_started: rec_start,
            age: 61 * MIN,
            probe: ProcessState::Alive {
                started: Some(rec_start),
            },
            standing: Standing::Unsure,
            edit_plain: false,
            edit_take_over: true,
        },
    ];

    for row in rows {
        let setup = |take_over: bool| -> (Scratch, StoreOptions) {
            let s = Scratch::new();
            if let Some(raw) = row.raw_lock {
                std::fs::write(s.lock_path(), raw).unwrap();
                s.set_lock_mtime(s.start);
                s.clock.advance(row.age);
            } else {
                let mut h = s.opts(row.holder_pid, row.holder_host, &[]);
                h.identity.pid_started = row.holder_started;
                let a = Store::open(&s.project, h).unwrap();
                assert_eq!(a.report.access, Access::Edit, "{}", row.label);
                a.store.crash();
                s.set_lock_mtime(s.start);
                s.clock.advance(row.age);
            }
            let mut b = s.opts(row.opener_pid, row.opener_host, &[]);
            b.identity.pid_started = row.opener_started;
            b.probe = Arc::new(FixedProbe(row.probe));
            b.take_over = take_over;
            (s, b)
        };

        // Check standing via Lock::read before opening.
        let (s, b) = setup(false);
        let read = b.lock(&s.project).read(s.clock.now()).unwrap().unwrap();
        assert_eq!(read.standing, row.standing, "standing: {}", row.label);

        // Open without take_over.
        let opened = Store::open(&s.project, b).unwrap();
        if row.edit_plain {
            assert_eq!(opened.report.access, Access::Edit, "plain: {}", row.label);
        } else {
            assert_eq!(
                locked_by(&opened).standing,
                row.standing,
                "plain read-only: {}",
                row.label
            );
        }
        drop(opened);

        // Open with take_over = true.
        let (s, b) = setup(true);
        let b_session = b.identity.session.clone();
        let opened = Store::open(&s.project, b).unwrap();
        if row.edit_take_over {
            assert_eq!(opened.report.access, Access::Edit, "take_over: {}", row.label);
            assert_eq!(s.lock_record().session, b_session, "{}", row.label);
        } else {
            assert_eq!(
                locked_by(&opened).standing,
                row.standing,
                "take_over refused: {}",
                row.label
            );
        }
        drop(opened);
    }
}

#[test]
fn two_takeovers_one_winner() {
    let s = Scratch::new();
    crashed_holder(&s, "<host>", 1001, 61 * MIN);
    let mut b_opts = s.opts(1002, "<other host>", &[]);
    b_opts.take_over = true;
    let mut b = Store::open(&s.project, b_opts).unwrap();
    assert_eq!(b.report.access, Access::Edit);
    // B's lock is fresh: its heartbeat sets the modification time to the clock's now.
    assert_eq!(b.store.heartbeat().unwrap(), LockState::Held);
    let b_record = s.lock_record();

    // C, starting from the same stale state, meets B's fresh lock.
    let mut c_opts = s.opts(1003, "<host>", &[]);
    c_opts.take_over = true;
    let c = Store::open(&s.project, c_opts).unwrap();
    assert_eq!(locked_by(&c).standing, Standing::Elsewhere);
    assert_eq!(s.lock_record(), b_record);
    drop(c);
    drop(b);

    // A racing winner already renamed: the stale target name exists while A's stale lock is in place.
    // C is on another host, since A's PID "runs" under `Probe(&[])`.
    let s = Scratch::new();
    let a_session = crashed_holder(&s, "<host>", 1001, 61 * MIN);
    let a_record = s.lock_record();
    let target = s.project.join(format!("{STALE_PREFIX}{a_session}"));
    std::fs::write(&target, b"winner").unwrap();
    let mut c_opts = s.opts(1003, "<other host>", &[]);
    c_opts.take_over = true;
    let c = Store::open(&s.project, c_opts).unwrap();
    assert!(matches!(
        c.report.access,
        Access::ReadOnly(ReadOnlyReason::LockedBy(_))
    ));
    assert_eq!(s.lock_record(), a_record, "C did not take the lock");
    assert_eq!(std::fs::read(&target).unwrap(), b"winner");
}

#[test]
fn two_concurrent_opens_on_a_dead_lock_have_one_winner() {
    use std::sync::Barrier;

    for round in 0..2 {
        let s = Scratch::new();
        crashed_holder(&s, "<host>", 1001, Duration::ZERO);
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = [1002_u32, 1003]
            .into_iter()
            .map(|pid| {
                let project = s.project.clone();
                let mut opts = s.opts(pid, "<host>", &[1001]);
                opts.clock = Arc::new(ew_store::SystemClock);
                let session = opts.identity.session.clone();
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    let opened = Store::open(&project, opts).unwrap();
                    (session, opened)
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let winners: Vec<&str> = results
            .iter()
            .filter(|(_, o)| o.report.access == Access::Edit)
            .map(|(session, _)| session.as_str())
            .collect();
        assert_eq!(winners.len(), 1, "round {round}: exactly one winner");
        let winner = winners[0];
        assert_eq!(
            s.lock_record().session,
            winner,
            "round {round}: lock names winner"
        );
        let losers: Vec<_> = results
            .iter()
            .filter(|(_, o)| o.report.access != Access::Edit)
            .collect();
        assert_eq!(losers.len(), 1, "round {round}: exactly one loser");
        let info = locked_by(&losers[0].1);
        match info.record.as_ref() {
            Some(rec) => {
                assert_eq!(info.standing, Standing::Here, "round {round}");
                assert_eq!(rec.session, winner, "round {round}: loser names winner");
            }
            // A racing loser can read the winner's freshly created lock file before `write_all` finishes.
            None => assert_eq!(info.standing, Standing::Elsewhere, "round {round}"),
        }
        drop(results);
    }
}

#[test]
fn a_takeover_that_crashed_after_its_hard_link_does_not_block_the_next_one() {
    // The rename without replacement is a hard link plus an unlink; a crash between
    // the two leaves `.~ew.lock.stale-<session>` beside the lock, both the stale record. Every later
    // takeover used to lose to that copy.
    let s = Scratch::new();
    let a_session = crashed_holder(&s, "<host>", 1001, 61 * MIN);
    let a_record = s.lock_record();
    let copy = s.project.join(format!("{STALE_PREFIX}{a_session}"));
    std::fs::hard_link(s.lock_path(), &copy).unwrap();
    let mut b = s.opts(1002, "<other host>", &[]);
    b.take_over = true;
    let b_session = b.identity.session.clone();
    let taken = Store::open(&s.project, b).unwrap();
    assert_eq!(taken.report.access, Access::Edit);
    assert_eq!(s.lock_record().session, b_session);
    assert_eq!(
        LockRecord::parse(&std::fs::read(&copy).unwrap()),
        Some(a_record),
        "the stale record is kept as evidence"
    );
    assert_eq!(s.stale_files(), [format!("{STALE_PREFIX}{a_session}")]);
}

#[test]
fn one_project_through_two_paths_has_one_journal() {
    // The journal directory is keyed by the canonical project path.
    let s = Scratch::new();
    let a = Store::open(&s.project, s.opts(1001, "<host>", &[])).unwrap();
    let dir = a
        .store
        .journal_dir()
        .expect("a journal with a state dir")
        .to_path_buf();
    a.store.close();
    let other = s.base.join(".").join("sample.ew");
    assert_ne!(other.as_os_str(), s.project.as_os_str(), "a different text");
    let b = Store::open(&other, s.opts(1002, "<host>", &[])).unwrap();
    assert_eq!(b.store.journal_dir(), Some(dir.as_path()));
    b.store.close();
}

#[test]
fn close_releases_and_drop_releases() {
    let s = Scratch::new();
    let o = s.opts(1001, "<host>", &[]);
    let session = o.identity.session.clone();
    let opened = Store::open(&s.project, o).unwrap();
    let jdir = opened
        .store
        .journal_dir()
        .expect("a journal with a state dir")
        .to_path_buf();
    let has_segment = |session: &str| {
        std::fs::read_dir(&jdir)
            .map(|d| {
                d.filter_map(Result::ok)
                    .any(|e| e.file_name().to_string_lossy().starts_with(session))
            })
            .unwrap_or(false)
    };
    assert!(has_segment(&session), "the edit session journals");
    assert!(s.lock_path().exists());
    opened.store.close();
    assert!(!s.lock_path().exists());
    assert!(!has_segment(&session));

    // Drop without close: the lock goes, the journal segment stays.
    let o = s.opts(1002, "<host>", &[]);
    let session = o.identity.session.clone();
    let opened = Store::open(&s.project, o).unwrap();
    assert_eq!(opened.report.access, Access::Edit);
    assert!(s.lock_path().exists());
    assert!(has_segment(&session));
    drop(opened);
    assert!(!s.lock_path().exists());
    assert!(has_segment(&session), "drop keeps the journal segment");
}

#[test]
fn stale_lock_files_are_pruned() {
    let s = Scratch::new();
    let old = s.project.join(format!("{STALE_PREFIX}x"));
    let fresh = s.project.join(format!("{STALE_PREFIX}y"));
    std::fs::write(&old, b"old").unwrap();
    std::fs::write(&fresh, b"fresh").unwrap();
    set_mtime(&old, s.start - 61 * MIN);
    set_mtime(&fresh, s.start - 10 * MIN);
    let opened = Store::open(&s.project, s.opts(1001, "<host>", &[])).unwrap();
    assert_eq!(opened.report.access, Access::Edit);
    assert!(
        !old.exists(),
        "a stale-lock file older than 60 minutes is deleted"
    );
    assert!(fresh.exists(), "a fresh one is kept");
}
