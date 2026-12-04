// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project of an earlier version stores no wire number (doc 08 §5.7): opened, each wire takes the number it printed,
//! with no undo step and nothing marked changed, and the next save that writes an edit writes the numbers.

use std::collections::BTreeMap;

use crate::common;

use ew_api::{AnyCommand, Recovery, Session, SessionOptions, StoreOptions};
use ew_ids::Id;
use ew_schema::{Connection, NumberSpec, Record};
use ew_testdir::Tmp;

/// Every numbered wire's printed number.
fn printed(s: &Session) -> BTreeMap<Id<Connection>, String> {
    s.query()
        .get::<ew_derive::WireNumbers>(())
        .wires
        .iter()
        .filter_map(|w| Some((w.wire, w.number.as_ref()?.label.clone())))
        .collect()
}

/// The sample with its stored counters taken off reads as an earlier version wrote it: the session gives every wire
/// the number the sample prints (its numbers stand in drawing order), and a second open gives the same.
#[test]
fn a_project_without_stored_numbers_opens_with_the_numbers_it_printed() {
    let sample = printed(&common::sample());
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let Record::Connection(c) = r
            && matches!(c.number, NumberSpec::Assigned(_))
        {
            c.number = NumberSpec::Unassigned;
        }
    }
    let opened = common::session_of(project, records, lib);
    assert_eq!(printed(&opened), sample);
    assert!(!opened.is_dirty(), "the numbering is no edit");
    assert!(!opened.history().can_undo(), "and no undo step");
    let again = Session::new(opened.world().model.clone(), SessionOptions::default());
    assert_eq!(
        again.world().model.rev(),
        opened.world().model.rev(),
        "nothing is numbered twice"
    );
    assert_eq!(printed(&again), sample);
}

/// A project of the format's first version opened from its folder: every wire drawn on a page has a number; a save
/// without an edit writes nothing, the first save of an edit writes the numbers with it.
#[test]
fn an_older_projects_numbers_go_to_disk_with_the_first_saved_edit() {
    let tmp = Tmp::new("wire-numbers-open");
    let dir = tmp.path("J-E-2416.ew");
    ew_testdir::copy_dir(&common::repo().join("fixtures/format/0.1/J-E-2416.ew"), &dir);
    let mut store = StoreOptions::new("0.0.0-test");
    store.state_dir = Some(tmp.path("state"));
    let stored = |dir: &std::path::Path| {
        walk(dir)
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
            .map(|p| {
                std::fs::read_to_string(p)
                    .unwrap_or_default()
                    .matches("\"assigned\"")
                    .count()
            })
            .sum::<usize>()
    };
    assert_eq!(stored(&dir), 0, "the fixture stores no number");
    let (mut s, _) = Session::open(&dir, store, SessionOptions::default(), Recovery::Keep).expect("it opens");
    // The counters the open gave (a number of its own, from the import, stays as it is).
    let numbered = s
        .query()
        .get::<ew_derive::WireNumbers>(())
        .wires
        .iter()
        .filter(|w| w.number.as_ref().is_some_and(|n| n.counter.is_some()))
        .count();
    assert!(numbered > 0, "its wires are numbered");
    assert!(!s.is_dirty());
    s.save().expect("a save without an edit");
    assert_eq!(stored(&dir), 0, "nothing was written");
    let cmd = AnyCommand {
        name: "project.settings.set".into(),
        params: serde_json::json!({ "member": "drawing", "value": { "wire_numbers": true } }),
    };
    s.execute(&cmd).expect("an edit");
    s.save().expect("the save of the edit");
    assert_eq!(stored(&dir), numbered, "the numbers are on disk");
}

/// A session on a project of an earlier version that crashed after an edit: its journal replays over the numbers the
/// open gives, so every wire prints after the recovery what it printed in the session (a wire put back by Undo stores
/// its counter; the others on its page are not numbered anew above it).
#[test]
fn a_crashed_sessions_edits_come_back_over_the_numbers_it_printed() {
    let tmp = Tmp::new("wire-numbers-crash");
    let dir = tmp.path("J-E-2416.ew");
    ew_testdir::copy_dir(&common::repo().join("fixtures/format/0.1/J-E-2416.ew"), &dir);
    let store = || {
        let mut o = StoreOptions::new("0.0.0-test");
        o.state_dir = Some(tmp.path("state"));
        o
    };
    let (mut s, _) =
        Session::open(&dir, store(), SessionOptions::default(), Recovery::Keep).expect("it opens");
    // A wire the open numbered, on the page with the most such wires.
    let wire = {
        let q = s.query();
        let numbers = q.get::<ew_derive::WireNumbers>(());
        let mut by_page: BTreeMap<Id<ew_schema::Page>, Vec<Id<Connection>>> = BTreeMap::new();
        for w in &numbers.wires {
            if let Some(n) = w.number.as_ref().filter(|n| n.counter.is_some()) {
                by_page.entry(n.page).or_default().push(w.wire);
            }
        }
        let page = by_page
            .into_values()
            .max_by_key(Vec::len)
            .expect("a numbered page");
        assert!(page.len() > 1, "the page holds other numbered wires");
        page[page.len() / 2]
    };
    let cmd = AnyCommand {
        name: "connection.delete".into(),
        params: serde_json::json!({ "connections": [wire.to_string()] }),
    };
    s.execute(&cmd).expect("the wire deleted");
    s.undo(&ew_api::Origin::Gui).expect("and put back");
    let live = printed(&s);
    drop(s); // the crash: no save, the journal stays.
    let (recovered, report) =
        Session::open(&dir, store(), SessionOptions::default(), Recovery::Apply).expect("it opens again");
    assert!(report.recovery.is_some(), "the journal was there");
    assert_eq!(printed(&recovered), live);
}

/// Every file under `dir`.
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}
