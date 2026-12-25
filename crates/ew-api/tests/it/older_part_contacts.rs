// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project of an earlier version, whose parts hold a list of contacts beside their pieces (doc 07 §2.5): it opens
//! without a finding and unmarked, its next save writes its parts without the list, and a crash journal that version
//! left recovers to what the same edits give now, as a command log a person kept replays to it.
//!
//! The older files are made by hand from the sample, from a journal this version writes and from a log's lines: a part
//! takes the list back and the hash of its item with it. This version cannot write them.

// The tests read rows through the untracked readers (dev-dependency `ew-model/raw-read`).
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use ew_api::{CmdLog, NewProjectKind, OpenReport, ProjectTemplate, Recovery, Session, SessionOptions};
use ew_format::{hash_text, library_copy_hash, sha256};
use ew_schema::LibDocument;
use ew_store::lock::Identity;
use ew_store::mem::{DirSync, MemVfs};
use ew_store::{ManualClock, ProcessProbe, ProcessState, StoreOptions, Vfs};
use serde_json::{Value, json};

use crate::common::{self, run_cmd};

const T0: u64 = 1_792_222_930;

/// Every process but this one is dead: a crashed session's lock is stale.
#[derive(Debug)]
struct Alive(u32);

impl ProcessProbe for Alive {
    fn probe(&self, pid: u32) -> ProcessState {
        if pid == self.0 {
            ProcessState::Alive { started: None }
        } else {
            ProcessState::Dead
        }
    }
}

fn root() -> PathBuf {
    PathBuf::from("/r/p.ew")
}

/// The project opened by process `pid`, `pid` minutes after the first.
fn open(vfs: &Arc<MemVfs>, pid: u32, recovery: Recovery) -> (Session, OpenReport) {
    let at = UNIX_EPOCH + Duration::from_secs(T0 + 60 * u64::from(pid));
    let mut o = StoreOptions::new("ElektraWatt test");
    o.vfs = Arc::clone(vfs) as Arc<dyn Vfs>;
    o.clock = Arc::new(ManualClock::new(at));
    o.probe = Arc::new(Alive(pid));
    o.identity = Identity {
        session: ew_store::lock::new_session_id(),
        user: "<os user>".into(),
        host: "<host>".into(),
        pid,
        pid_started: at - Duration::from_secs(12),
        app_version: "ElektraWatt test".into(),
    };
    o.state_dir = Some(PathBuf::from("/state"));
    Session::open(&root(), o, SessionOptions::default(), recovery).expect("the project opens")
}

/// `part` as an earlier version stored it: a list of `contacts` contacts beside its pieces, and the hash of its item
/// with that list.
fn older(part: &Value, contacts: usize) -> Value {
    let mut part = part.clone();
    part["contacts"] = json!(vec![json!({"kind": "no", "cps": ["13", "14"]}); contacts]);
    hashed(part)
}

/// `part` as a library document with the hash of its item.
fn hashed(mut part: Value) -> Value {
    part["$k"] = json!("part");
    let doc = LibDocument::from_value(part.clone()).expect("a part");
    part["sha256"] = json!(hash_text(&library_copy_hash(&doc).expect("a hash")));
    part
}

/// A contactor of the person's own, made from the sample's: a starter part is never changed.
fn own_contactor(s: &Session) -> Value {
    let mut own = (parts(s).into_values())
        .find(|p| p["part_number"] == "EW-GEN-CON-1")
        .expect("the sample's contactor");
    let (_, wire) = common::wire_part(0x70, "WALK-K", "1.5", &json!(["RD"]));
    for member in ["id", "library_id", "item_id", "part_number"] {
        own[member] = wire[member].clone();
    }
    hashed(own)
}

/// The item of `part` as `part.edit_copy` takes it, described as `words`.
fn item_described(part: &Value, words: &str) -> Value {
    let mut item = part.clone();
    for member in ["$k", "id", "library_id", "item_id", "version", "sha256"] {
        item.as_object_mut().expect("a part").remove(member);
    }
    item["description"] = json!({"en-GB": words});
    item
}

/// The sample in memory.
fn sample() -> Arc<MemVfs> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).expect("the sample's folder") {
            let path = e.expect("an entry").path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                let rel = path.strip_prefix(base).expect("below").to_string_lossy();
                out.insert(rel.replace('\\', "/"), std::fs::read(&path).expect("a file"));
            }
        }
    }
    let dir = Path::new(ew_testdir::SAMPLE);
    let mut files = BTreeMap::new();
    walk(dir, dir, &mut files);
    let vfs = Arc::new(MemVfs::new(DirSync::Explicit));
    for (rel, bytes) in files {
        vfs.put(&ew_store::join(&root(), &rel), &bytes);
    }
    vfs.put_dir(Path::new("/state"));
    vfs
}

/// The project on disk as an earlier version saved it: a list of contacts in every part that has pieces.
fn age_the_project(vfs: &MemVfs) {
    let files = vfs.files(&root());
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).expect("the manifest");
    for (rel, bytes) in files.iter().filter(|(rel, _)| rel.starts_with("lib/parts/")) {
        let part: Value = serde_json::from_slice(bytes).expect("a part");
        if part.get("function_template").is_some() {
            let text = ew_format::pretty(&older(&part, 4).to_string());
            manifest["files"][rel.as_str()] = json!(hash_text(&sha256(text.as_bytes())));
            vfs.put(&ew_store::join(&root(), rel), text.as_bytes());
        }
    }
    let manifest = serde_json::to_vec_pretty(&manifest).expect("the manifest");
    vfs.put(&ew_store::join(&root(), "manifest.json"), &manifest);
}

/// The part copies of the session as their files' text, by ID.
fn parts(s: &Session) -> BTreeMap<String, Value> {
    (s.query().parts().iter())
        .map(|(_, p)| {
            let row = serde_json::to_value(&**p).expect("a part serialises");
            (row["id"].as_str().expect("an ID").to_owned(), row)
        })
        .collect()
}

/// The parts that `is` holds otherwise than `was`, and those it lacks.
fn otherwise(is: &BTreeMap<String, Value>, was: &BTreeMap<String, Value>) -> Vec<String> {
    let mut out: Vec<String> = (is.iter())
        .filter(|(id, p)| was.get(*id) != Some(p))
        .map(|(id, p)| format!("{p}\nwas {:?}", was.get(id).map(Value::to_string)))
        .collect();
    out.extend((was.keys()).filter(|id| !is.contains_key(*id)).cloned());
    out
}

/// The findings of an open on the library copies, in words.
fn on_copies(report: &OpenReport) -> Vec<String> {
    (report.findings.iter())
        .filter(|f| f.file.as_ref().is_some_and(|p| p.as_str().starts_with("lib/")))
        .map(|f| format!("{:?} {}", f.code(), f.message))
        .collect()
}

/// The part files on disk that hold a list of contacts.
fn with_a_list(vfs: &MemVfs) -> usize {
    (vfs.files(&root()).iter())
        .filter(|(rel, bytes)| {
            rel.starts_with("lib/parts/") && String::from_utf8_lossy(bytes).contains("\"contacts\"")
        })
        .count()
}

/// A title for the first page, an edit that touches no part.
fn retitle(s: &mut Session, title: &str) {
    let page = common::first_page(s);
    run_cmd(
        s,
        "fields.set",
        json!({"kind": "page", "targets": [page.to_string()], "path": "title", "value": title}),
    );
}

#[test]
fn an_older_project_opens_unmarked_and_its_next_save_writes_its_parts_without_the_list() {
    let vfs = sample();
    age_the_project(&vfs);
    let now = parts(&common::sample());
    assert!(with_a_list(&vfs) > 0, "the case: parts with a list");
    let (mut s, report) = open(&vfs, 1, Recovery::Keep);
    assert_eq!(on_copies(&report), Vec::<String>::new());
    assert!(!s.is_dirty());
    assert_eq!(otherwise(&parts(&s), &now), Vec::<String>::new());
    retitle(&mut s, "Edited");
    s.save().expect("the save");
    s.close();
    assert_eq!(with_a_list(&vfs), 0);
    let (s, report) = open(&vfs, 2, Recovery::Keep);
    assert_eq!(on_copies(&report), Vec::<String>::new());
    assert_eq!(otherwise(&parts(&s), &now), Vec::<String>::new());
    s.close();
}

/// The journal in the state directory with its part rows as an earlier version wrote them, `held` the parts of the disk
/// as this version holds them. A changed part's line names the members that changed alone: its hash, which was that of
/// the item with its list, and the list itself only where the edit changed it, as the last one here does.
fn age_the_journal(vfs: &MemVfs, mut held: BTreeMap<String, Value>) {
    let files = vfs.files(Path::new("/state"));
    let (name, bytes) = (files.iter())
        .find(|(name, _)| name.ends_with(".jsonl"))
        .expect("a journal");
    let mut out = String::new();
    let mut listed = 4;
    for line in std::str::from_utf8(bytes).expect("UTF-8").lines() {
        let mut entry: Value = serde_json::from_str(line).expect("a line");
        for op in entry["ops"].as_array_mut().into_iter().flatten() {
            if op["k"][0] != "part" {
                continue;
            }
            let id = op["k"][1].as_str().expect("an ID").to_owned();
            for whole in ["put", "del"] {
                if let Some(row) = op.get_mut(whole) {
                    held.insert(id.clone(), row.clone());
                    *row = older(row, 4);
                    row.as_object_mut().expect("a row").remove("$k");
                }
            }
            if op.get("set").is_some() {
                let before = held[&id].clone();
                let mut after = before.clone();
                for (name, value) in op["set"].as_object().expect("the members") {
                    after[name] = value.clone();
                }
                let last = after["description"].to_string().contains("last");
                op["was"]["sha256"] = older(&before, listed)["sha256"].clone();
                if last {
                    op["was"]["contacts"] = older(&before, listed)["contacts"].clone();
                    listed -= 1;
                    op["set"]["contacts"] = older(&after, listed)["contacts"].clone();
                }
                op["set"]["sha256"] = older(&after, listed)["sha256"].clone();
                held.insert(id, after);
            }
        }
        out.push_str(&entry.to_string());
        out.push('\n');
    }
    vfs.put(&Path::new("/state").join(name), out.as_bytes());
}

/// A journal of an earlier version replays to what its edits give now: a part changed twice, one embedded and one
/// embedded and taken back, on the generation it was written on and on one this version saved since.
#[test]
fn an_older_versions_journal_recovers_its_parts_without_the_list() {
    for moved in [false, true] {
        let vfs = sample();
        let (mut s, _) = open(&vfs, 0, Recovery::Keep);
        let own = own_contactor(&s);
        run_cmd(&mut s, "library.embed", json!({"copies": [own.clone()]}));
        s.save().expect("the save");
        s.close();
        age_the_project(&vfs);

        let (mut s, _) = open(&vfs, 1, Recovery::Keep);
        let disk = parts(&s);
        for words in ["the first edit", "the last edit"] {
            run_cmd(
                &mut s,
                "part.edit_copy",
                json!({"copy": own["id"], "part": item_described(&own, words)}),
            );
        }
        let red = json!(["RD"]);
        let (_, kept) = common::wire_part(0x71, "WALK-1", "1.5", &red);
        run_cmd(&mut s, "library.embed", json!({"copies": [kept]}));
        let (_, gone) = common::wire_part(0x72, "WALK-2", "2.5", &red);
        run_cmd(&mut s, "library.embed", json!({"copies": [gone]}));
        s.undo(&ew_api::Origin::Gui).expect("the undo");
        let edited = parts(&s);
        // The session crashes: no save, no clean close.
        drop(s);
        age_the_journal(&vfs, disk);
        if moved {
            let (mut other, _) = open(&vfs, 2, Recovery::Keep);
            retitle(&mut other, "Elsewhere");
            other.save().expect("the save");
            other.close();
        }

        let (mut s, report) = open(&vfs, 3, Recovery::Apply);
        let info = report.recovery.expect("the journal");
        assert_eq!(info.base_matches, !moved);
        assert!(s.recovery_refusal().is_none(), "{:?}", s.recovery_refusal());
        assert_eq!(
            otherwise(&parts(&s), &edited),
            Vec::<String>::new(),
            "moved: {moved}"
        );
        s.save().expect("the save");
        s.close();
        assert_eq!(with_a_list(&vfs), 0);
        let (s, report) = open(&vfs, 4, Recovery::Apply);
        assert!(report.recovery.is_none(), "nothing left to recover");
        assert_eq!(on_copies(&report), Vec::<String>::new());
        assert_eq!(otherwise(&parts(&s), &edited), Vec::<String>::new());
        s.close();
    }
}

/// A command log of an earlier version (`elektrawatt --record`, replayed by `ew apply`) gives the parts it gives
/// without their lists: a part embedded, the same part edited, and a device pasted twice, its part's copy embedded by
/// the first paste and held already at the second.
#[test]
fn an_older_versions_command_log_replays_its_parts_without_the_list() {
    let sample = common::sample();
    let own = own_contactor(&sample);
    let breaker = sample.resolve_reference("tag:-102F1").expect("the breaker");
    let reps: Vec<_> = (sample.page_tables("102").expect("the page").reps.iter())
        .filter(|r| r.device == Some(breaker))
        .map(|r| r.id)
        .collect();
    let copied = sample.copy_fragment(&reps).expect("copied");
    let fragment = ew_api::window::parse_fragment(&copied.text)
        .expect("the copy reads")
        .params;
    let replayed = |with_lists: bool| {
        let stored = |part: &Value| match part["$k"].as_str() {
            Some("part") if with_lists => older(part, 4),
            _ => part.clone(),
        };
        let mut item = item_described(&own, "edited by the log");
        let mut fragment = fragment.clone();
        if with_lists {
            item["contacts"] = older(&own, 5)["contacts"].clone();
        }
        for copy in fragment["copies"].as_array_mut().expect("the copies") {
            *copy = stored(copy);
        }
        let paste = json!({"cmd": "edit.paste", "params":
            {"page": {"ref": "folio:1"}, "at": fragment["anchor"], "fragment": fragment}});
        let lines = [
            json!({"$schema": ew_api::CMDLOG_SCHEMA}),
            json!({"cmd": "library.embed", "params": {"copies": [stored(&own)]}}),
            json!({"cmd": "part.edit_copy", "params": {"copy": own["id"], "part": item}}),
            paste.clone(),
            paste,
        ];
        let text = lines.map(|l| format!("{l}\n")).concat();
        assert_eq!(text.contains("\"contacts\""), with_lists, "the case");
        let mut s = Session::new_project(
            ProjectTemplate::Builtin,
            NewProjectKind::Schematic,
            SessionOptions::default(),
        )
        .expect("a new project");
        s.run_script(&CmdLog::parse(&text).expect("a log"), "kept.ewcmd")
            .expect("the log replays");
        parts(&s)
    };
    assert_eq!(otherwise(&replayed(true), &replayed(false)), Vec::<String>::new());
}
