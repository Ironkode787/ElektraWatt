// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `terminal.insert` and `terminal.move` (acceptance SE1, SE2) and `strip.accessories`
//! through `fields.set` (SE3), on the mini project's -X1031 grown to twenty terminals
//! designated 1 … 20 at seq 1 … 20, the groups 1–4 "Pneumatics", 5–10 "Spare", 11–14 "Pneumatics" and 15–20
//! "Spare", and the bridge BR1 from :1 to :3. The same examples on a whole project run in `ew-testkit`
//! (`tests/terminal_insert_move.rs`).
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use std::collections::BTreeMap;

use common::*;
use ew_commands::commands::{
    AddTerminals, CreateDevice, InsertTerminals, KindName, MoveTerminals, SetFields, TerminalSpec,
};
use ew_commands::{CmdError, Engine, Origin};
use ew_ids::Id;
use ew_mltext::MlText;
use ew_model::ModelError;
use ew_model::fixture::*;
use ew_schema::{
    ConnectionKind, Device, FnRole, Kind, PartRef, PartUse, Record, StripAccessory, TerminalGroup,
};
use serde_json::json;

/// The groups of the grown -X1031 as `(from_seq, to_seq, label)`.
const GROUPS: [(u32, u32, &str); 4] = [
    (1, 4, "Pneumatics"),
    (5, 10, "Spare"),
    (11, 14, "Pneumatics"),
    (15, 20, "Spare"),
];

fn spec(designation: &str) -> TerminalSpec {
    TerminalSpec {
        designation: ident(designation),
        seq: None,
        function_text: MlText::default(),
        levels: vec![],
        rail_bonded: false,
    }
}

fn set_strip(e: &mut Engine, path: &str, value: serde_json::Value) -> Result<(), CmdError> {
    e.execute(&SetFields {
        kind: KindName::Device,
        targets: vec![DEV_X1031.cast()],
        path: path.into(),
        value,
        copies: Vec::new(),
    })
    .map(|_| ())
}

/// The mini project with -X1031 grown to twenty terminals (see the module comment); the history is cleared.
fn twenty_terminal_strip() -> Engine {
    let mut model_engine = engine(mini_model());
    let specs = (4..=20)
        .map(|n| TerminalSpec {
            seq: Some(n),
            ..spec(&n.to_string())
        })
        .collect();
    model_engine
        .execute(&AddTerminals {
            strip: DEV_X1031,
            fndef: FNDEF_TERMINAL,
            terminals: specs,
        })
        .expect("terminals 4 to 20 are added");
    let groups: Vec<_> = GROUPS
        .iter()
        .map(|(from, to, label)| json!({"from_seq": from, "to_seq": to, "label": label}))
        .collect();
    set_strip(&mut model_engine, "strip.groups", json!(groups)).expect("the groups are set");
    // A fresh history over the grown model; another seed, so new IDs do not repeat the set-up's.
    engine_seeded(model_engine.model().clone(), SEED + 1)
}

/// The terminal of -X1031 designated `designation`.
fn terminal(e: &Engine, designation: &str) -> Id<Device> {
    e.model()
        .table::<Device>()
        .iter()
        .find(|(_, d)| {
            d.aspects
                .terminal
                .as_ref()
                .is_some_and(|t| t.strip == DEV_X1031 && t.designation.as_str() == designation)
        })
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("terminal {designation}"))
}

/// Designation → seq of every terminal of -X1031.
fn seqs(e: &Engine) -> BTreeMap<String, u32> {
    e.model()
        .table::<Device>()
        .iter()
        .filter_map(|(_, d)| d.aspects.terminal.as_ref())
        .filter(|t| t.strip == DEV_X1031)
        .map(|t| (t.designation.as_str().to_owned(), t.seq))
        .collect()
}

fn strip_aspect(e: &Engine) -> ew_schema::Strip {
    e.model()
        .table::<Device>()
        .get(&DEV_X1031)
        .and_then(|d| d.aspects.strip.clone())
        .expect("the strip aspect")
}

fn groups(e: &Engine) -> Vec<(u32, u32, MlText)> {
    strip_aspect(e)
        .groups
        .iter()
        .map(|g: &TerminalGroup| (g.from_seq, g.to_seq, g.label.clone()))
        .collect()
}

fn group(from: u32, to: u32, label: &str) -> (u32, u32, MlText) {
    (from, to, MlText::neutral(label))
}

/// Every connection record as its JSON line.
fn connections(e: &Engine) -> Vec<String> {
    lines(e.model())
        .into_iter()
        .filter(|(k, _)| k.0 == Kind::Connection)
        .map(|(_, l)| l)
        .collect()
}

fn invalid<T: std::fmt::Debug>(r: Result<T, CmdError>) -> (String, String) {
    match r {
        Err(CmdError::InvalidParams { path, text, .. }) => (path, text.english()),
        other => panic!("expected InvalidParams, got {other:?}"),
    }
}

fn not_found<T: std::fmt::Debug>(r: Result<T, CmdError>) {
    match r {
        Err(CmdError::NotFound { .. }) => {}
        other => panic!("expected NotFound, got {other:?}"),
    }
}

fn insert(before: Option<Id<Device>>, designations: &[&str]) -> InsertTerminals {
    InsertTerminals {
        strip: DEV_X1031,
        before,
        fndef: FNDEF_TERMINAL,
        terminals: designations.iter().map(|d| spec(d)).collect(),
        parts: vec![],
    }
}

/// A new, empty strip -X9.
fn new_strip(e: &mut Engine) -> Id<Device> {
    let r = e
        .execute(&CreateDevice {
            letter: ident("X"),
            counter: Some(9),
            kind: None,
            parts: vec![],
            function_text: MlText::default(),
            structure: Default::default(),
            strip: Some(serde_json::from_value(json!({})).expect("an empty strip aspect")),
            main_fndef: None,
            frozen_tag: None,
        })
        .expect("the strip is created");
    r.outcome.primary.expect("the strip").1.cast()
}

fn accessory(after_seq: u32) -> serde_json::Value {
    json!({"after_seq": after_seq, "kind": "end_clamp", "part": {"copy": PART_MCB}})
}

// ---------------------------------------------------------------------------------------------------------
// SE1: terminal.insert

/// The insert example: before :5 with one terminal designated 21.
#[test]
fn insert_before_5_shifts_the_following_terminals_and_groups() {
    let mut e = twenty_terminal_strip();
    let before = lines(e.model());
    let bridges = connections(&e);
    let t5 = terminal(&e, "5");
    let r = e.execute(&insert(Some(t5), &["21"])).unwrap();
    let s = seqs(&e);
    for n in 1..=4u32 {
        assert_eq!(s[&n.to_string()], n, "terminal {n} keeps its seq");
    }
    for n in 5..=20u32 {
        assert_eq!(s[&n.to_string()], n + 1, "terminal {n} moves up by one");
    }
    assert_eq!(s["21"], 5, "the new terminal takes seq 5");
    assert_eq!(
        groups(&e),
        [
            group(1, 4, "Pneumatics"),
            group(6, 11, "Spare"),
            group(12, 15, "Pneumatics"),
            group(16, 21, "Spare"),
        ],
        "seq 5 is in no group"
    );
    // No designation changes: the twenty designations are where they were, and the new one is 21.
    let designations: Vec<&String> = s.keys().collect();
    assert_eq!(designations.len(), 21);
    assert_eq!(connections(&e), bridges, "no bridge or wire changes");
    // The outcome names the new terminal; it is a terminal device with a main function of the FnDef.
    let new = terminal(&e, "21");
    assert_eq!(r.outcome.primary, Some((Kind::Device, new.cast())));
    let device = e.model().table::<Device>().get(&new).cloned().expect("new");
    assert_eq!(device.tag.counter, Some(5), "the tag counter is the seq");
    assert!(device.parts.is_empty());
    // One undo step restores the project.
    assert_eq!(e.history().entries().len(), 1);
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(lines(e.model()), before);
}

/// An accessory after 4 stays before the inserted terminal; one after 5 moves with terminal 5.
#[test]
fn insert_shifts_accessories_at_or_after_the_position() {
    let mut e = twenty_terminal_strip();
    set_strip(
        &mut e,
        "strip.accessories",
        json!([accessory(4), accessory(5), accessory(20)]),
    )
    .unwrap();
    let t5 = terminal(&e, "5");
    e.execute(&insert(Some(t5), &["21"])).unwrap();
    let after: Vec<u32> = strip_aspect(&e)
        .accessories
        .iter()
        .map(|a: &StripAccessory| a.after_seq)
        .collect();
    assert_eq!(after, [4, 6, 21]);
}

/// Without `before` the terminals go after the last; several are numbered in list order with the parts given.
#[test]
fn insert_at_the_end_numbers_in_list_order_with_parts() {
    let mut e = twenty_terminal_strip();
    let groups_before = groups(&e);
    let mut cmd = insert(None, &["A", "B"]);
    cmd.parts = vec![PartUse {
        part: PartRef::new(PART_MCB),
        qty: dec3("1"),
        added: None,
        extra: ew_schema::Extra::new(),
    }];
    let r = e.execute(&cmd).unwrap();
    let s = seqs(&e);
    assert_eq!((s["A"], s["B"]), (21, 22));
    assert_eq!(s["20"], 20);
    assert_eq!(groups(&e), groups_before);
    assert_eq!(r.outcome.primary, Some((Kind::Device, terminal(&e, "A").cast())));
    for d in ["A", "B"] {
        let device = e
            .model()
            .table::<Device>()
            .get(&terminal(&e, d))
            .cloned()
            .unwrap();
        assert_eq!(device.parts, cmd.parts, "{d}");
    }
}

/// An empty strip starts at seq 1.
#[test]
fn insert_into_an_empty_strip_starts_at_1() {
    let mut e = engine(mini_model());
    let strip = new_strip(&mut e);
    let r = e
        .execute(&InsertTerminals {
            strip,
            ..insert(None, &["1"])
        })
        .unwrap();
    let new: Id<Device> = r.outcome.primary.expect("primary").1.cast();
    let device = e.model().table::<Device>().get(&new).cloned().unwrap();
    assert_eq!(device.aspects.terminal.as_ref().map(|t| t.seq), Some(1));
}

#[test]
fn insert_rejections_name_their_pointer() {
    let mut e = twenty_terminal_strip();
    let t5 = terminal(&e, "5");
    // Not a strip.
    let cmd = InsertTerminals {
        strip: DEV_101F1,
        ..insert(None, &["21"])
    };
    assert_eq!(invalid(e.execute(&cmd)).0, "/strip");
    // `before` of another strip, and `before` that is not a terminal.
    let other = InsertTerminals {
        strip: DEV_X1031,
        before: Some(DEV_101F1),
        ..insert(None, &["21"])
    };
    assert_eq!(invalid(e.execute(&other)).0, "/before");
    let strip_itself = insert(Some(DEV_X1031), &["21"]);
    assert_eq!(invalid(e.execute(&strip_itself)).0, "/before");
    // An empty list.
    assert_eq!(invalid(e.execute(&insert(Some(t5), &[]))).0, "/terminals");
    // A spec with `seq`.
    let mut with_seq = insert(Some(t5), &["21", "22"]);
    with_seq.terminals[1].seq = Some(7);
    let (path, message) = invalid(e.execute(&with_seq));
    assert_eq!(path, "/terminals/1/seq");
    assert_eq!(message, "the position follows from `before`; leave out `seq`");
    // A designation the strip has, and one given twice.
    assert_eq!(
        invalid(e.execute(&insert(Some(t5), &["21", "7"]))).0,
        "/terminals/1/designation"
    );
    assert_eq!(
        invalid(e.execute(&insert(Some(t5), &["21", "22", "21"]))).0,
        "/terminals/2/designation"
    );
    // Missing records.
    not_found(e.execute(&InsertTerminals {
        strip: id(0x9f0),
        ..insert(None, &["21"])
    }));
    not_found(e.execute(&insert(Some(id(0x9f1)), &["21"])));
    not_found(e.execute(&InsertTerminals {
        fndef: id(0x9f2),
        ..insert(None, &["21"])
    }));
    let mut dangling = insert(None, &["21"]);
    dangling.parts = vec![PartUse {
        part: PartRef::new(id(0x9f3)),
        qty: dec3("1"),
        added: None,
        extra: ew_schema::Extra::new(),
    }];
    not_found(e.execute(&dangling));
    assert!(e.history().entries().is_empty(), "nothing committed");
}

/// A shifted or new seq beyond `u32::MAX` is refused at `/terminals`.
#[test]
fn insert_rejects_a_seq_beyond_u32_max() {
    let mut e = twenty_terminal_strip();
    let t20 = terminal(&e, "20");
    set_strip(&mut e, "strip.groups", json!([])).unwrap();
    e.execute(&SetFields {
        kind: KindName::Device,
        targets: vec![t20.cast()],
        path: "terminal.seq".into(),
        value: json!(u32::MAX),
        copies: Vec::new(),
    })
    .unwrap();
    let rev = e.model().rev();
    // Shifting :20 (seq u32::MAX) up overflows.
    let t5 = terminal(&e, "5");
    assert_eq!(invalid(e.execute(&insert(Some(t5), &["21"]))).0, "/terminals");
    // At the end there is no seq after u32::MAX.
    assert_eq!(invalid(e.execute(&insert(None, &["21"]))).0, "/terminals");
    assert_eq!(e.model().rev(), rev);
}

// ---------------------------------------------------------------------------------------------------------
// SE2: terminal.move

/// The move example: :13 before :11.
#[test]
fn move_13_before_11_permutes_the_changed_range() {
    let mut e = twenty_terminal_strip();
    set_strip(&mut e, "strip.accessories", json!([accessory(12)])).unwrap();
    let before = lines(e.model());
    let (groups_before, accessories_before) = (groups(&e), strip_aspect(&e).accessories);
    let bridges = connections(&e);
    let r = e
        .execute(&MoveTerminals {
            terminals: vec![terminal(&e, "13")],
            before: Some(terminal(&e, "11")),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(r.outcome.primary, None);
    let s = seqs(&e);
    assert_eq!((s["13"], s["11"], s["12"]), (11, 12, 13));
    for n in (1..=10u32).chain(14..=20) {
        assert_eq!(s[&n.to_string()], n, "terminal {n} keeps its seq");
    }
    assert_eq!(groups(&e), groups_before, "the groups stay (11–14 Pneumatics)");
    assert_eq!(
        strip_aspect(&e).accessories,
        accessories_before,
        "the accessories stay"
    );
    assert_eq!(connections(&e), bridges);
    assert_eq!(e.history().entries().len(), 2, "the accessories, then the move");
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(lines(e.model()), before);
}

/// Without `before` the terminals go to the end, in strip order whatever the list order.
#[test]
fn move_to_the_end() {
    let mut e = twenty_terminal_strip();
    let before = lines(e.model());
    let groups_before = groups(&e);
    e.execute(&MoveTerminals {
        terminals: vec![terminal(&e, "5"), terminal(&e, "2")],
        before: None,
        ..Default::default()
    })
    .unwrap();
    let s = seqs(&e);
    assert_eq!(s["1"], 1);
    // 3, 4, 6, …, 20 close up from seq 2; then 2 and 5 take 19 and 20.
    assert_eq!((s["3"], s["4"], s["6"], s["20"]), (2, 3, 4, 18));
    assert_eq!((s["2"], s["5"]), (19, 20));
    assert_eq!(groups(&e), groups_before);
    e.undo(&Origin::Gui).unwrap();
    assert_eq!(lines(e.model()), before);
}

#[test]
fn move_rejections_name_their_pointer() {
    let mut e = twenty_terminal_strip();
    let (t1, t2, t3) = (terminal(&e, "1"), terminal(&e, "2"), terminal(&e, "3"));
    let mv = |terminals: Vec<Id<Device>>, before: Option<Id<Device>>| MoveTerminals {
        terminals,
        before,
        ..Default::default()
    };
    // An empty list.
    assert_eq!(invalid(e.execute(&mv(vec![], None))).0, "/terminals");
    // A terminal listed twice.
    assert_eq!(invalid(e.execute(&mv(vec![t1, t1], None))).0, "/terminals/1");
    // A device that is not a terminal.
    assert_eq!(
        invalid(e.execute(&mv(vec![t1, DEV_101F1], None))).0,
        "/terminals/1"
    );
    // `before` among the moved.
    assert_eq!(invalid(e.execute(&mv(vec![t1, t2], Some(t2)))).0, "/before");
    // `before` that is not a terminal of the strip.
    assert_eq!(invalid(e.execute(&mv(vec![t1], Some(DEV_101F1)))).0, "/before");
    // An order that does not change: :2 before :3, :20 to the end.
    let (path, message) = invalid(e.execute(&mv(vec![t2], Some(t3))));
    assert_eq!(
        (path.as_str(), message.as_str()),
        ("/terminals", "the terminals are already there")
    );
    let t20 = terminal(&e, "20");
    assert_eq!(invalid(e.execute(&mv(vec![t20], None))).0, "/terminals");
    // Missing records.
    not_found(e.execute(&mv(vec![id(0x9f0)], None)));
    not_found(e.execute(&mv(vec![t1], Some(id(0x9f1)))));
    assert!(e.history().entries().is_empty(), "nothing committed");
}

/// Terminals of two strips are refused at the first of the other strip.
#[test]
fn move_rejects_terminals_of_two_strips() {
    let mut e = twenty_terminal_strip();
    let other = new_strip(&mut e);
    let r = e
        .execute(&InsertTerminals {
            strip: other,
            ..insert(None, &["1"])
        })
        .unwrap();
    let foreign: Id<Device> = r.outcome.primary.expect("terminal").1.cast();
    let t1 = terminal(&e, "1");
    let (path, _) = invalid(e.execute(&MoveTerminals {
        terminals: vec![t1, foreign],
        before: None,
        ..Default::default()
    }));
    assert_eq!(path, "/terminals/1");
    let (path, _) = invalid(e.execute(&MoveTerminals {
        terminals: vec![t1],
        before: Some(foreign),
        ..Default::default()
    }));
    assert_eq!(path, "/before");
}

// ---------------------------------------------------------------------------------------------------------
// SE3: strip.accessories through fields.set

#[test]
fn strip_accessories_are_set_by_fields_set() {
    let mut e = twenty_terminal_strip();
    set_strip(&mut e, "strip.accessories", json!([accessory(20)])).unwrap();
    let accessories = strip_aspect(&e).accessories;
    assert_eq!(accessories.len(), 1);
    assert_eq!(accessories[0].after_seq, 20);
    assert_eq!(accessories[0].part, PartRef::new(PART_MCB));
    assert_eq!(e.history().entries().len(), 1);
}

/// A part copy that does not exist is refused by the link check at the end of the transaction (EW-INV-001).
#[test]
fn a_dangling_accessory_part_is_refused_by_the_link_check() {
    let mut e = twenty_terminal_strip();
    let before = lines(e.model());
    let r = set_strip(
        &mut e,
        "strip.accessories",
        json!([{"after_seq": 20, "kind": "end_clamp", "part": {"copy": id::<ew_schema::Part>(0x9f4)}}]),
    );
    match r {
        Err(CmdError::Model(ModelError::Invariant { id, message, .. }, _)) => {
            assert_eq!(id, "EW-INV-001");
            assert!(message.contains("strip.accessories[].part.copy"), "{message}");
        }
        other => panic!("expected the link check to refuse, got {other:?}"),
    }
    assert_eq!(lines(e.model()), before);
    assert!(e.history().entries().is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// terminal.move to another strip (doc 08 §6.11)

/// The terminals of `strip` in its order, by designation.
fn order_of(e: &Engine, strip: Id<Device>) -> Vec<String> {
    let mut on: Vec<(u32, String)> = (e.model().table::<Device>().iter())
        .filter_map(|(_, d)| d.aspects.terminal.as_ref())
        .filter(|t| t.strip == strip)
        .map(|t| (t.seq, t.designation.as_str().to_owned()))
        .collect();
    on.sort();
    on.into_iter().map(|(_, d)| d).collect()
}

fn refusal_key(e: &CmdError) -> &str {
    match e {
        CmdError::InvalidParams { text, .. } | CmdError::Rejected { text, .. } => text.key(),
        other => panic!("a refusal in words, got {other:?}"),
    }
}

/// The grown -X1031 and a strip -X9 with the terminals `there`.
fn two_strips(there: &[&str]) -> (Engine, Id<Device>) {
    let mut e = twenty_terminal_strip();
    let other = new_strip(&mut e);
    if !there.is_empty() {
        e.execute(&InsertTerminals {
            strip: other,
            ..insert(None, there)
        })
        .expect("the other strip's terminals");
    }
    (e, other)
}

fn on_strip(e: &Engine, strip: Id<Device>, designation: &str) -> Id<Device> {
    (e.model().table::<Device>().iter())
        .find(|(_, d)| {
            (d.aspects.terminal.as_ref())
                .is_some_and(|t| t.strip == strip && t.designation.as_str() == designation)
        })
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("terminal {designation}"))
}

#[test]
fn terminals_that_come_to_another_strip_have_a_number_and_a_place_there() {
    // (on the strip already, moved from -X1031, before, typed numbers, the strip's terminals after it)
    type Case = (
        &'static [&'static str],
        &'static [&'static str],
        Option<&'static str>,
        &'static [&'static str],
        &'static [&'static str],
    );
    let cases: &[Case] = &[
        // Free numbers stay, whatever stands there.
        (&[], &["5", "6"], None, &[], &["5", "6"]),
        (
            &["1", "2", "3"],
            &["5", "6"],
            None,
            &[],
            &["1", "2", "3", "5", "6"],
        ),
        // One taken: all count on from the strip's highest.
        (
            &["1", "2", "3", "5"],
            &["5", "6", "7"],
            None,
            &[],
            &["1", "2", "3", "5", "6", "7", "8"],
        ),
        (&["6", "9"], &["6", "5"], None, &[], &["6", "9", "10", "11"]),
        // A place named.
        (&["1", "2"], &["5", "6"], Some("2"), &[], &["1", "5", "6", "2"]),
        // A name that is no number is no number taken.
        (&["1", "PE"], &["5"], Some("PE"), &[], &["1", "5", "PE"]),
        // Typed numbers.
        (&["1", "2"], &["5"], None, &["4"], &["1", "2", "4"]),
        (
            &["1", "2"],
            &["5", "6"],
            Some("1"),
            &["7", "PE"],
            &["7", "PE", "1", "2"],
        ),
    ];
    for (there, moved, before, typed, after) in cases {
        let (mut e, other) = two_strips(there);
        let was = lines(e.model());
        let command = MoveTerminals {
            terminals: moved.iter().map(|d| terminal(&e, d)).collect(),
            before: before.map(|d| on_strip(&e, other, d)),
            strip: Some(other),
            designations: typed.iter().map(|d| ident(d)).collect(),
            ..Default::default()
        };
        e.execute(&command)
            .unwrap_or_else(|x| panic!("{moved:?} to {there:?}: {x:?}"));
        assert_eq!(
            order_of(&e, other),
            *after,
            "{moved:?} to {there:?} before {before:?}"
        );
        e.undo(&Origin::Gui).unwrap();
        assert_eq!(lines(e.model()), was, "one step back");
    }
}

/// What a terminal is by its strip changes, what it is itself does not: the bridge between moved terminals comes along
/// under a free group, wires and cores stay on their points, and the groups left behind stay where they are.
#[test]
fn a_moved_terminal_keeps_its_wires_and_a_bridge_comes_along() {
    // -X9 has a bridge of its own on group 1, as -X1031 has from :1 to :3.
    let (other, t1, t2) = (id(0x9a0), id(0x9a1), id(0x9a2));
    let mut e = engine(mini_model_with(|records| {
        let mut bridge = connection(id(0x9a5), None, cp(id(0x9a3), 0), cp(id(0x9a4), 0));
        bridge.kind = ConnectionKind::Bridge(ew_schema::BridgeSpec {
            kind: ew_schema::BridgeKind::PlugIn,
            group: 1,
            shaft: 1,
            extra: Default::default(),
        });
        records.extend([
            Record::Device(strip(other, "X", 9)),
            Record::Device(ew_model::fixture::terminal(t1, other, 1, "1")),
            Record::Device(ew_model::fixture::terminal(t2, other, 2, "2")),
            Record::Function(function(id(0x9a3), t1, FNDEF_TERMINAL, FnRole::Main)),
            Record::Function(function(id(0x9a4), t2, FNDEF_TERMINAL, FnRole::Main)),
            Record::Connection(bridge),
        ]);
        // :3 is drawn by a symbol of its own, as :1 is.
        records.push(Record::Representation(rep(id(0x9a6), PAGE_102, vec![FN_T3])));
    }));
    // Which end of a wire a list names first follows the strip; the clamps do not.
    let wires_of = |e: &Engine| -> std::collections::BTreeSet<String> {
        (wire_clamps(e.model()).into_iter())
            .map(|mut ends| {
                ends.sort_by_key(|x| format!("{x:?}"));
                format!("{ends:?}")
            })
            .collect()
    };
    let (wires, groups_before) = (wires_of(&e), groups(&e));
    e.execute(&MoveTerminals {
        terminals: vec![DEV_T1, DEV_T3],
        strip: Some(other),
        ..Default::default()
    })
    .expect("both ends of the bridge move");
    let ConnectionKind::Bridge(spec) = row(&e, CON_BR1).kind.clone() else {
        panic!("BR1 is a bridge")
    };
    assert_eq!(spec.group, 2, "the lowest number the strip does not use");
    assert_eq!(wires_of(&e), wires);
    assert_eq!(groups(&e), groups_before);
}

#[test]
fn a_strip_left_with_nothing_goes_and_a_step_says_so() {
    let (mut e, other) = two_strips(&["1", "2"]);
    let all = vec![on_strip(&e, other, "1"), on_strip(&e, other, "2")];
    let to_x1031 = |terminals: Vec<Id<Device>>| MoveTerminals {
        terminals,
        strip: Some(DEV_X1031),
        ..Default::default()
    };
    let r = e.execute(&to_x1031(vec![all[0]])).expect("one of two");
    assert!(get(&e, other).is_some() && r.outcome.notices.is_empty());
    let r = e.execute(&to_x1031(vec![all[1]])).expect("the last");
    assert!(get(&e, other).is_none());
    assert_eq!(r.outcome.notices.len(), 1);
    // A new strip in one step: the settings and the letter of the first one's, no tag of its own.
    let r = e
        .execute(&MoveTerminals {
            terminals: all.clone(),
            new_strip: true,
            ..Default::default()
        })
        .expect("a new strip");
    assert!(r.outcome.notices.is_empty());
    let strip = row(&e, all[0])
        .aspects
        .terminal
        .clone()
        .expect("a terminal")
        .strip;
    assert_ne!(strip, DEV_X1031);
    assert_eq!(row(&e, strip).tag.letter, ident("X"));
}

#[test]
fn a_move_to_another_strip_is_refused_in_words() {
    let (mut e, other) = two_strips(&["1", "4"]);
    let to = |terminals: Vec<Id<Device>>, typed: &[&str]| MoveTerminals {
        terminals,
        strip: Some(other),
        designations: typed.iter().map(|d| ident(d)).collect(),
        ..Default::default()
    };
    let t5 = terminal(&e, "5");
    let rows: [(MoveTerminals, &str); 5] = [
        // The bridge's other terminal stays.
        (to(vec![DEV_T1], &[]), "refusal-terminal-strip-bridge"),
        // The typed number is taken.
        (to(vec![t5], &["4"]), "refusal-terminal-strip-number-used"),
        // One number typed for two.
        (
            to(vec![t5, terminal(&e, "6")], &["7", "7"]),
            "refusal-terminal-strip-number-used",
        ),
        // Only the strip's segment draws it, with a wire and a core on it.
        (to(vec![DEV_T2], &[]), "refusal-terminal-strip-segment"),
        // A typed number for each, or none.
        (to(vec![t5], &["7", "8"]), "refusal-terminal-move-designations"),
    ];
    for (command, key) in rows {
        let refused = e.execute(&command).expect_err(key);
        assert_eq!(refusal_key(&refused), key);
    }
}

/// A terminal is named by its strip and its number: a tag typed on one is refused, one an older project has can go.
#[test]
fn a_terminal_takes_no_tag_of_its_own() {
    let mut e = twenty_terminal_strip();
    let mut set = |value: serde_json::Value| {
        e.execute(&SetFields {
            kind: KindName::Device,
            targets: vec![DEV_T1.cast()],
            path: "tag.frozen".into(),
            value,
            copies: Vec::new(),
        })
    };
    let refused = set(json!({"text": "T77"})).expect_err("a tag of its own");
    assert_eq!(refusal_key(&refused), "refusal-terminal-named-by-strip");
    set(serde_json::Value::Null).expect("none is what it has");
}
