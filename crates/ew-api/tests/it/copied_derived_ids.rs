// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Records whose ID a copy derives from their owner (FT-2478). Two PLC channels of one module with one number: data
//! that bypassed the rule `v5(module, "channel", number)`, as an import, a script or a hand-edited file can leave it,
//! and EW-CORE-008 `duplicate_number` reports. Every way of copying it (a project made from a basic project, a copy of
//! pages, a macro) keeps both channels: the one holding the derived ID keeps it in the copy, the other takes an ID of
//! its own, the same in a replay, and EW-CORE-008 names it there as in the original; a paste carries no channel and
//! makes none twice. Two stored ways of one
//! wire, whose ID is `v5(wire, "route")`, are kept so by a project made from a basic project, the one copy that
//! carries them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::common::{self, Dir, tiers};

use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::library::Registry;
use ew_api::{
    AnyCommand, CmdLog, CopyFolios, InsertAt, MacroScope, MacroSpec, MacroValues, NewProjectKind,
    PageCopySpec, ProjectTemplate, Session, SessionOptions, StoreOptions,
};
use ew_ids::{Id, Uuid};
use ew_mltext::MlText;
use ew_schema::{Channel, CommittedRoute, Kind, LibDocument, Project, Record};
use serde_json::json;

/// The second channel's ID in the original.
const TWIN: Uuid = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_2478);

/// The sample's records with a second channel beside the first channel of a module drawn on 201 (the valve
/// terminal), of the same module and number, under [`TWIN`].
fn with_twin() -> (Project, Vec<Record>, Vec<LibDocument>) {
    let (project, mut records, lib) = common::sample_records();
    let probe = common::session_of(project.clone(), records.clone(), lib.clone());
    let on_201: BTreeSet<Uuid> = (probe.page_tables("201").expect("page 201").reps.iter())
        .filter_map(|r| r.device)
        .collect();
    let first = records
        .iter()
        .find_map(|r| match r {
            Record::Channel(c) if on_201.contains(&c.module.as_uuid()) => Some(c.clone()),
            _ => None,
        })
        .expect("a channel of a module drawn on 201");
    records.push(Record::Channel(Channel {
        id: Id::from_uuid(TWIN),
        ..first
    }));
    (project, records, lib)
}

fn session(seed: u64, libraries: Option<ew_api::library::LibraryTiers>) -> Session {
    let (project, records, lib) = with_twin();
    let options = SessionOptions {
        libraries,
        ids: Some(ew_testids::seeded_ids(seed)),
        ..SessionOptions::default()
    };
    Session::from_records(project, records, lib, options).expect("the project opens with its twin channels")
}

/// The channels that share their module and number with another: per (module, number) their IDs.
fn twins(s: &Session) -> BTreeMap<(Uuid, u16), BTreeSet<Uuid>> {
    let mut by: BTreeMap<(Uuid, u16), BTreeSet<Uuid>> = BTreeMap::new();
    for (id, c) in s.query().table::<Channel>().iter() {
        by.entry((c.module.as_uuid(), c.number))
            .or_default()
            .insert(id.as_uuid());
    }
    by.retain(|_, ids| ids.len() > 1);
    by
}

/// The channels EW-CORE-008 `duplicate_number` names.
fn named(s: &Session) -> BTreeSet<Uuid> {
    s.check(&PRE_DELIVERY, CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-CORE-008" && f.discriminator == "duplicate_number")
        .flat_map(|f| f.targets.clone())
        .filter(|t| t.kind == Kind::Channel)
        .map(|t| t.id.as_uuid())
        .collect()
}

/// Of every two channels of one module and number, one holds the derived ID and EW-CORE-008 names the other; `groups`
/// such pairs are there.
#[track_caller]
fn kept_apart(s: &Session, groups: usize) {
    let twins = twins(s);
    assert_eq!(twins.len(), groups, "{twins:?}");
    let named = named(s);
    for ((module, number), ids) in &twins {
        let derived: Id<()> = ew_ids::v5::plc_channel_id(Id::<()>::from_uuid(*module), *number);
        assert!(
            ids.contains(&derived.as_uuid()),
            "one keeps the derived ID: {ids:?}"
        );
        let others: BTreeSet<Uuid> = ids
            .iter()
            .copied()
            .filter(|id| *id != derived.as_uuid())
            .collect();
        assert_eq!(others.len(), 1, "{ids:?}");
        assert!(
            others.is_subset(&named),
            "EW-CORE-008 names {others:?}: {named:?}"
        );
    }
}

/// The channel IDs of a session, all of them.
fn channel_ids(s: &Session) -> BTreeSet<Uuid> {
    s.query()
        .table::<Channel>()
        .ids()
        .map(|id| id.as_uuid())
        .collect()
}

#[test]
fn the_original_holds_one_pair_and_ew_core_008_names_the_twin() {
    let s = session(1, None);
    kept_apart(&s, 1);
    assert!(named(&s).contains(&TWIN));
}

/// `basic` written as a project directory under `work`, and two projects made from it with one seed.
fn two_copies(mut basic: Session, work: &Dir) -> (Session, Session) {
    let mut store = StoreOptions::new("ElektraWatt test");
    store.state_dir = Some(work.0.join("state"));
    let dir = work.0.join("basic.ew");
    basic.create(&dir, store).expect("the basic project written");
    basic.close();
    let copy = || {
        Session::new_project(
            ProjectTemplate::Directory(Path::new(&dir)),
            NewProjectKind::Schematic,
            SessionOptions {
                ids: Some(ew_testids::seeded_ids(3)),
                ..SessionOptions::default()
            },
        )
        .expect("the copy reads")
    };
    (copy(), copy())
}

/// A project made from a basic project that holds the pair keeps both channels; two copies with one seed hold the same
/// IDs.
#[test]
fn a_project_from_a_basic_project_keeps_both_channels() {
    let work = Dir(ew_testdir::fresh_dir("ew-api-twin-channels-basic"));
    let (a, b) = two_copies(session(2, None), &work);
    kept_apart(&a, 1);
    assert!(
        !channel_ids(&a).contains(&TWIN),
        "the twin is copied under a new ID"
    );
    assert_eq!(channel_ids(&a), channel_ids(&b), "one seed, the same IDs");
}

/// A stored way's ID is derived from its wire's (`v5(wire, "route")`) as a channel's from its module's: a project made
/// from a basic project holding two ways of one wire keeps both, the one holding the derived ID keeps it, and two
/// copies with one seed hold the same IDs.
#[test]
fn a_project_from_a_basic_project_keeps_two_ways_of_one_wire() {
    let (project, mut records, lib) = common::sample_records();
    let way = records
        .iter()
        .find_map(|r| match r {
            Record::CommittedRoute(w) => Some(w.clone()),
            _ => None,
        })
        .expect("the sample is routed");
    records.push(Record::CommittedRoute(CommittedRoute {
        id: Id::from_uuid(TWIN),
        ..way
    }));
    let work = Dir(ew_testdir::fresh_dir("ew-api-twin-ways-basic"));
    let (a, b) = two_copies(common::session_of(project, records, lib), &work);
    let ways = |s: &Session| -> BTreeMap<Uuid, BTreeSet<Uuid>> {
        let mut by: BTreeMap<Uuid, BTreeSet<Uuid>> = BTreeMap::new();
        for (id, w) in s.query().table::<CommittedRoute>().iter() {
            by.entry(w.wire.as_uuid()).or_default().insert(id.as_uuid());
        }
        by.retain(|_, ids| ids.len() > 1);
        by
    };
    let twins = ways(&a);
    let [(wire, ids)] = twins.iter().collect::<Vec<_>>()[..] else {
        panic!("one wire with two ways: {twins:?}")
    };
    let derived: Id<()> = ew_ids::v5::route_id(Id::<()>::from_uuid(*wire));
    assert!(
        ids.contains(&derived.as_uuid()),
        "one keeps the derived ID: {ids:?}"
    );
    assert!(!ids.contains(&TWIN), "the second is copied under a new ID");
    assert_eq!(twins, ways(&b), "one seed, the same IDs");
}

/// The representations of the module of [`TWIN`] on 201.
fn reps_of_module(s: &Session) -> Vec<Uuid> {
    let module = s
        .query()
        .table::<Channel>()
        .get(Id::from_uuid(TWIN))
        .expect("the twin")
        .module;
    (s.page_tables("201").expect("201").reps.iter())
        .filter(|r| r.device == Some(module.as_uuid()))
        .map(|r| r.id)
        .collect()
}

/// A paste carries no channel: the pasted module takes its channels from its part, one per number, so the pair stays
/// the original's alone, and the paste replayed from its command log gives the same IDs. A fragment that carries the
/// pair (a script's) is refused in words.
#[test]
fn a_paste_makes_no_pair_and_replays_to_the_same_ids() {
    let mut s = session(4, None);
    let text = s.copy_fragment(&reps_of_module(&s)).expect("copied").text;
    let fragment = ew_api::window::parse_fragment(&text).expect("reads").params;
    let page = s.page_tables("201").expect("201").page;
    // Far right of the symbols on the page: 400 steps of the connection grid (7937500 nm each).
    let x = fragment["anchor"][0].as_i64().expect("x") + 400 * 7_937_500;
    let y = fragment["anchor"][1].as_i64().expect("y");
    let paste = |fragment: &serde_json::Value| AnyCommand {
        name: "edit.paste".into(),
        params: json!({"page": page.to_string(), "at": [x, y], "fragment": fragment}),
    };
    let mut carrying = fragment.clone();
    let channels: Vec<serde_json::Value> = {
        let q = s.query();
        let module = q
            .table::<Channel>()
            .get(Id::from_uuid(TWIN))
            .expect("the twin")
            .module;
        (q.table::<Channel>().iter())
            .filter(|(_, c)| c.module == module)
            .map(|(_, c)| serde_json::to_value(Record::Channel(Channel::clone(c))).expect("a record"))
            .collect()
    };
    carrying["records"]
        .as_array_mut()
        .expect("the records")
        .extend(channels);
    let refused = s
        .preview(&paste(&carrying))
        .expect_err("a fragment with channels");
    assert!(!refused.to_string().is_empty());
    let before = channel_ids(&s);
    let cmd = paste(&fragment);
    let preview = s.preview(&cmd).expect("the paste");
    s.commit(preview).expect("committed");
    assert!(
        channel_ids(&s).len() > before.len(),
        "the pasted module has its channels"
    );
    kept_apart(&s, 1);
    replays_alike(&s, &cmd, 4);
}

/// The command `cmd` run from a command log on a fresh session of the seed `seed` gives the channel IDs `s` holds.
#[track_caller]
fn replays_alike(s: &Session, cmd: &AnyCommand, seed: u64) {
    let mut replay = session(seed, None);
    let line = json!({"cmd": cmd.name, "params": cmd.params});
    let text = format!("{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"FT-2478\"}}\n{line}\n");
    replay
        .run_script(&CmdLog::parse(&text).expect("a log"), "ft2478.ewcmd")
        .expect("the replay runs");
    assert_eq!(
        channel_ids(&replay),
        channel_ids(s),
        "the replay makes the same IDs"
    );
}

/// A copy of page 201 copies the pair; replayed, the same IDs.
#[test]
fn a_copy_of_pages_keeps_both_channels_and_replays_to_the_same_ids() {
    let mut s = session(5, None);
    let spec = PageCopySpec {
        pages: vec![s.page_tables("201").expect("201").page],
        folios: CopyFolios::Offset(50),
        structure: Vec::new(),
        rename: Vec::new(),
    };
    let cmd = s.copy_pages(&spec).expect("the copy compiles").command;
    let preview = s.preview(&cmd).expect("the copy");
    s.commit(preview).expect("committed");
    kept_apart(&s, 2);
    replays_alike(&s, &cmd, 5);
}

/// Page 201 saved as a page macro and inserted after it copies the pair; replayed, the same IDs.
#[test]
fn a_macro_keeps_both_channels_and_replays_to_the_same_ids() {
    let root = Dir(ew_testdir::fresh_dir("ew-api-twin-channels-macro"));
    let t = tiers(&root.0);
    let lib = Registry::open(&t)
        .unwrap()
        .create(&t.user.join("mine.ewlib"), "mine", "Mine", "CC0-1.0")
        .unwrap();
    let mut s = session(6, Some(t));
    let p201 = s.page_tables("201").expect("201").page;
    let spec = MacroSpec {
        key: "valve-page".into(),
        name: MlText::neutral("Valve manifold page"),
        description: MlText::neutral(""),
        scope: MacroScope::Pages(vec![p201]),
        origin: None,
        keep_tags: Vec::new(),
        variables: Vec::new(),
        groups: Vec::new(),
        value_sets: Vec::new(),
    };
    let saved = s.save_macro(lib, &spec).expect("the macro saved");
    let cmd = s
        .insert_macro(
            &saved.reference,
            &InsertAt {
                page: p201,
                at: None,
                orient: ew_units::Orient2::R0,
            },
            &MacroValues::default(),
            Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_2479),
        )
        .expect("the insertion compiles");
    let preview = s.preview(&cmd).expect("the insertion");
    s.commit(preview).expect("committed");
    kept_apart(&s, 2);
    replays_alike(&s, &cmd, 6);
}
