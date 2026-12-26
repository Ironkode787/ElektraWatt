// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Added parts of a device (doc 07 §5.11) and the names of their pins: every entry (`part.assign` mode `append`,
//! `rep.join_device`, `device.place` `from_part` with a device) reaches the same device and functions; a part change
//! follows the group of part uses it is made in, by the names the parts give the pins; an added part that leaves takes
//! its free functions along. Every part here is one a person made himself.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    AssignModeParam, AssignPart, JoinDevice, KeepPart, KindName, OnRail, PlaceSymbol, PlaceTarget, TakeOff,
};
use ew_commands::{CmdError, Engine, Origin};
use ew_ids::{Id, Uuid};
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{
    AccessoryChoice, BoxCp, BoxSpec, ContactKind, CpData, CpOverride, Device, Dir4, Extra, FnDef, FnRole,
    Function, FunctionKind, KeyedList, LibCopy, LibDocument, Part, PartRef, PartUse, Record, Representation,
    SymbolDef, TemplateFn,
};
use serde_json::json;

// ---------------------------------------------------------------------------------------------------------
// The fixture: parts of one's own

const ITEM_COIL: Uuid = Uuid::from_u128(0x9a01);
const ITEM_NO: Uuid = Uuid::from_u128(0x9a02);
const ITEM_NC: Uuid = Uuid::from_u128(0x9a03);
const ITEM_POLE: Uuid = Uuid::from_u128(0x9a04);
const ITEM_BOX: Uuid = Uuid::from_u128(0x9a05);
const ITEM_IO: Uuid = Uuid::from_u128(0x9a06);
/// MY-ACC: an accessory both blocks and the contactor offer (optional), by its library item.
const ITEM_ACC: Uuid = Uuid::from_u128(0x9a07);

/// MY-K: a contactor, its coil the main entry and a NO contact 13-14.
const PART_K: Id<Part> = id(0x5a01);
/// MY-AUX: an auxiliary block, NO 53-54 (main) and NC 61-62.
const PART_AUX: Id<Part> = id(0x5a02);
/// MY-AUX-20: another block, NO 53-54 (main) and NO 63-64.
const PART_AUX20: Id<Part> = id(0x5a03);
/// MY-SW: a main switch, its pole 1-2.
const PART_SW: Id<Part> = id(0x5a04);
/// AUX-N: a block of one NO contact named 1-2.
const PART_AUXN: Id<Part> = id(0x5a05);
/// MY-BOX: a part whose pins A, B and C a black box takes, without a template.
const PART_BOXP: Id<Part> = id(0x5a06);

/// -K1: MY-K, its coil drawn, its NO contact unplaced.
const DEV_K1: Id<Device> = id(0x1a01);
/// -S2: MY-AUX, drawn by its NC (wired at 61), its NO unplaced.
const DEV_S2: Id<Device> = id(0x1a02);
/// -Q1: MY-SW, its pole drawn.
const DEV_Q1: Id<Device> = id(0x1a03);
/// -S3: AUX-N, its NO drawn.
const DEV_S3: Id<Device> = id(0x1a04);
/// -K2: MY-K, coil and NO both drawn.
const DEV_K2: Id<Device> = id(0x1a05);
/// -K3: MY-K, only its NO drawn.
const DEV_K3: Id<Device> = id(0x1a06);

const FN_K1_COIL: Id<Function> = id(0x2a01);
const FN_K1_NO: Id<Function> = id(0x2a02);
const FN_S2_NO: Id<Function> = id(0x2a03);
const FN_S2_NC: Id<Function> = id(0x2a04);
const FN_Q1: Id<Function> = id(0x2a05);
const FN_S3: Id<Function> = id(0x2a06);
const FN_K2_COIL: Id<Function> = id(0x2a07);
const FN_K2_NO: Id<Function> = id(0x2a08);
const FN_K3_COIL: Id<Function> = id(0x2a09);
const FN_K3_NO: Id<Function> = id(0x2a0a);

const REP_K1: Id<Representation> = id(0x3a01);
const REP_S2: Id<Representation> = id(0x3a02);
const REP_Q1: Id<Representation> = id(0x3a03);
const REP_S3: Id<Representation> = id(0x3a04);
const REP_K2_COIL: Id<Representation> = id(0x3a05);
const REP_K2_NO: Id<Representation> = id(0x3a06);
const REP_K3_NO: Id<Representation> = id(0x3a07);

const CON_S2: Id<ew_schema::Connection> = id(0x4a01);
const SYM_NC: Id<SymbolDef> = id(0x6a01);
const SYM_NO: Id<SymbolDef> = id(0x6a02);

fn def(item: Uuid) -> Id<FnDef> {
    ew_ids::v5::lib_copy_id(LIBRARY_X, item)
}

/// The copy ID of the accessory MY-ACC, as a part's declaration names it.
fn acc() -> Id<Part> {
    ew_ids::v5::lib_copy_id(LIBRARY_X, ITEM_ACC)
}

fn fndef_of(item: Uuid, cps: &[&str], kind: ContactKind) -> LibDocument {
    let mut copy = fndef_copy_for(LIBRARY_X, item, cps);
    copy.item.contact_kind = kind;
    LibDocument::Fndef(copy)
}

fn entry(item: Uuid, main: bool, cps: Vec<u16>) -> TemplateFn {
    TemplateFn {
        fndef: lib_ref_to(LIBRARY_X, item),
        main,
        cps,
        symbol: None,
        extra: Extra::new(),
    }
}

/// A part of one's own: its pins (pattern index = position) and its entries.
fn own_part(id: Id<Part>, number: &str, pins: &[&str], entries: Vec<TemplateFn>) -> LibDocument {
    let mut p = part(id, number);
    p.item.cp_pattern = KeyedList::from_vec(
        (pins.iter().enumerate())
            .map(|(i, d)| {
                serde_json::from_value::<CpData>(serde_json::json!({"idx": i, "designation": d}))
                    .expect("a CP")
            })
            .collect(),
    )
    .expect("distinct pins");
    p.item.function_template = entries;
    LibDocument::Part(p)
}

fn the_library() -> Vec<LibDocument> {
    let mut lib = library();
    lib.push(fndef_of(ITEM_COIL, &["A1", "A2"], ContactKind::Coil));
    lib.push(fndef_of(ITEM_NO, &["13", "14"], ContactKind::No));
    lib.push(fndef_of(ITEM_NC, &["21", "22"], ContactKind::Nc));
    lib.push(fndef_of(ITEM_POLE, &["1", "2"], ContactKind::Pole));
    lib.push(fndef_of(ITEM_BOX, &["X1", "X2"], ContactKind::BlackBox));
    lib.push(fndef_of(ITEM_IO, &["I0", "M"], ContactKind::PlcIo));
    lib.push(own_part(
        PART_K,
        "MY-K",
        &["A1", "A2", "13", "14"],
        vec![
            entry(ITEM_COIL, true, vec![0, 1]),
            entry(ITEM_NO, false, vec![2, 3]),
        ],
    ));
    lib.push(own_part(
        PART_AUX,
        "MY-AUX",
        &["53", "54", "61", "62"],
        vec![
            entry(ITEM_NO, true, vec![0, 1]),
            entry(ITEM_NC, false, vec![2, 3]),
        ],
    ));
    lib.push(own_part(
        PART_AUX20,
        "MY-AUX-20",
        &["53", "54", "63", "64"],
        vec![
            entry(ITEM_NO, true, vec![0, 1]),
            entry(ITEM_NO, false, vec![2, 3]),
        ],
    ));
    lib.push(own_part(
        PART_SW,
        "MY-SW",
        &["1", "2"],
        vec![entry(ITEM_POLE, true, vec![0, 1])],
    ));
    lib.push(own_part(
        PART_AUXN,
        "AUX-N",
        &["1", "2"],
        vec![entry(ITEM_NO, true, vec![0, 1])],
    ));
    lib.push(own_part(PART_BOXP, "MY-BOX", &["A", "B", "C"], vec![]));
    lib.push(LibDocument::Part(part(acc(), "MY-ACC")));
    // The contactor and the block offer the accessory MY-ACC, which a device may take or decline.
    for doc in &mut lib {
        if let LibDocument::Part(p) = doc
            && (p.id == PART_K || p.id == PART_AUX)
        {
            p.item.accessories = serde_json::from_value(json!([{
                "part": lib_ref_to(LIBRARY_X, ITEM_ACC),
                "qty": "1",
                "per": "unit",
                "optional": true
            }]))
            .expect("an accessory");
        }
    }
    lib.push(LibDocument::Symbol(symbol_using(SYM_NC, LIBRARY_X, ITEM_NC)));
    lib.push(LibDocument::Symbol(symbol_using(SYM_NO, LIBRARY_X, ITEM_NO)));
    lib
}

fn one_use(part: Id<Part>) -> Vec<PartUse> {
    vec![PartUse {
        part: PartRef::new(part),
        qty: dec3("1"),
        added: None,
        extra: Extra::new(),
    }]
}

fn made(f: Id<Function>, device: Id<Device>, item: Uuid, role: FnRole, entry: u16) -> Record {
    let mut x = function(f, device, def(item), role);
    x.template_entry = Some(entry);
    Record::Function(x)
}

fn drawn(r: Id<Representation>, f: Id<Function>, x: i64) -> Record {
    let mut rep = rep(r, PAGE_102, vec![f]);
    rep.pos = pt(x * 4 * G, 8 * G);
    Record::Representation(rep)
}

fn with_part(d: Id<Device>, letter: &str, n: u32, part: Id<Part>) -> Record {
    let mut dev = device(d, letter, n);
    dev.parts = one_use(part);
    Record::Device(dev)
}

fn the_model() -> Model {
    model_with(|_| {})
}

/// [`the_model`] with its records changed by `change` first.
fn model_with(change: impl FnOnce(&mut Vec<Record>)) -> Model {
    model_from(change, |_| {})
}

/// [`the_model`] with its records changed by `change` and its library by `change_lib` first.
fn model_from(
    change: impl FnOnce(&mut Vec<Record>),
    change_lib: impl FnOnce(&mut Vec<LibDocument>),
) -> Model {
    let (project, mut records, _) = mini_project_parts();
    records.extend([
        with_part(DEV_K1, "K", 11, PART_K),
        with_part(DEV_S2, "S", 12, PART_AUX),
        with_part(DEV_Q1, "Q", 11, PART_SW),
        with_part(DEV_S3, "S", 13, PART_AUXN),
        with_part(DEV_K2, "K", 12, PART_K),
        with_part(DEV_K3, "K", 13, PART_K),
        made(FN_K1_COIL, DEV_K1, ITEM_COIL, FnRole::Main, 0),
        made(FN_K1_NO, DEV_K1, ITEM_NO, FnRole::Aux, 1),
        made(FN_S2_NO, DEV_S2, ITEM_NO, FnRole::Main, 0),
        made(FN_S2_NC, DEV_S2, ITEM_NC, FnRole::Aux, 1),
        made(FN_Q1, DEV_Q1, ITEM_POLE, FnRole::Main, 0),
        made(FN_S3, DEV_S3, ITEM_NO, FnRole::Main, 0),
        made(FN_K2_COIL, DEV_K2, ITEM_COIL, FnRole::Main, 0),
        made(FN_K2_NO, DEV_K2, ITEM_NO, FnRole::Aux, 1),
        made(FN_K3_COIL, DEV_K3, ITEM_COIL, FnRole::Main, 0),
        made(FN_K3_NO, DEV_K3, ITEM_NO, FnRole::Aux, 1),
        drawn(REP_K1, FN_K1_COIL, 1),
        drawn(REP_S2, FN_S2_NC, 2),
        drawn(REP_Q1, FN_Q1, 3),
        drawn(REP_S3, FN_S3, 4),
        drawn(REP_K2_COIL, FN_K2_COIL, 5),
        drawn(REP_K2_NO, FN_K2_NO, 6),
        drawn(REP_K3_NO, FN_K3_NO, 7),
        Record::Connection(connection(CON_S2, Some(PAGE_102), cp(FN_S2_NC, 0), cp(FN_T1, 2))),
    ]);
    change(&mut records);
    let mut lib = the_library();
    change_lib(&mut lib);
    Model::from_records(project, records, lib).expect("valid model")
}

/// `part.assign` mode `replace` without `from`: Choose part…, the device's own part.
fn own(device: Id<Device>, part: Id<Part>) -> AssignPart {
    AssignPart {
        mode: AssignModeParam::Replace,
        from: None,
        ..add(device, part)
    }
}

/// A rename of pin `idx` to `name`, as a `cp_overrides` entry.
fn rename(idx: u16, name: &str) -> CpOverride {
    CpOverride {
        idx,
        designation: Some(ident(name)),
        alias: None,
        description: None,
        unused: false,
        closure: None,
        by_program: false,
        extra: Extra::new(),
    }
}

// ---------------------------------------------------------------------------------------------------------
// Helpers

fn join(rep: Id<Representation>, device: Id<Device>) -> JoinDevice {
    JoinDevice { rep, device }
}

fn add(device: Id<Device>, part: Id<Part>) -> AssignPart {
    AssignPart {
        devices: vec![device],
        part,
        copies: Vec::new(),
        mode: AssignModeParam::Append,
        from: None,
        added: None,
        qty: None,
        variant: None,
        on_rail: OnRail::Push,
        take_off: Vec::new(),
    }
}

fn replace(device: Id<Device>, from: Id<Part>, part: Id<Part>) -> AssignPart {
    AssignPart {
        mode: AssignModeParam::Replace,
        from: Some(from),
        ..add(device, part)
    }
}

/// The printed pin names of function `f` (its renames applied).
fn pins(e: &Engine, f: Id<Function>) -> Vec<String> {
    let q = ew_derive::Q::new(e.model());
    q.get::<ew_derive::FunctionCps>(f)
        .iter()
        .map(|c| c.designation.to_string())
        .collect()
}

/// A function as what it is without its ID: (FnDef, role, added part, template entry, pins).
type Seen = (Id<FnDef>, FnRole, Option<u16>, Option<u16>, Vec<String>);

/// The functions of `d`, each as what it is without its ID ([`Seen`]).
fn functions_of(e: &Engine, d: Id<Device>) -> Vec<Seen> {
    let mut out: Vec<_> = rows::<Function>(e)
        .into_iter()
        .filter(|f| f.device == Some(d))
        .map(|f| (f.def, f.role.clone(), f.added, f.template_entry, pins(e, f.id)))
        .collect();
    out.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    out
}

/// The part uses of `d` as (part copy, added-part number).
fn uses_of(e: &Engine, d: Id<Device>) -> Vec<(Id<Part>, Option<u16>)> {
    get::<Device>(e, d)
        .expect("the device")
        .parts
        .iter()
        .map(|u| (u.part.copy, u.added))
        .collect()
}

fn notices(r: &ew_commands::Receipt) -> String {
    (r.outcome.notices.iter())
        .map(ew_l10n::Text::english)
        .collect::<Vec<_>>()
        .join(" | ")
}

#[track_caller]
fn refused_with<T: std::fmt::Debug>(r: Result<T, CmdError>, needle: &str) {
    let text = match r {
        Err(CmdError::InvalidParams { text, .. }) => text.english(),
        other => reason(other),
    };
    assert!(text.contains(needle), "`{text}` lacks `{needle}`");
}

#[track_caller]
fn checked(e: &Engine) {
    e.model().integrity_check().expect("the model holds together");
}

// ---------------------------------------------------------------------------------------------------------
// The join

/// A contact without a part joins a device whose main function is of any contact kind (coil, pole, NO, NC, black
/// box, PLC I/O) as a new auxiliary function; a terminal, a strip and a cable take none, each refused in words.
#[test]
fn a_contact_without_a_part_joins_any_device_but_a_terminal_a_strip_or_a_cable() {
    let kinds = [ITEM_COIL, ITEM_POLE, ITEM_NO, ITEM_NC, ITEM_BOX, ITEM_IO];
    for (k, item) in kinds.into_iter().enumerate() {
        let target: Id<Device> = id(0x1b00 + k as u128);
        let source: Id<Device> = id(0x1c00);
        let (f, g): (Id<Function>, Id<Function>) = (id(0x2b00), id(0x2b01));
        let (r, drawn_target): (Id<Representation>, Id<Representation>) = (id(0x3b00), id(0x3b01));
        let (project, mut records, _) = mini_project_parts();
        records.extend([
            Record::Device(device(target, "K", 40)),
            Record::Device(device(source, "S", 41)),
            Record::Function(Function {
                kind: if item == ITEM_BOX {
                    FunctionKind::BlackBox
                } else {
                    FunctionKind::Normal
                },
                ..function(f, target, def(item), FnRole::Main)
            }),
            Record::Function(function(g, source, def(ITEM_NO), FnRole::Main)),
            drawn(r, g, 2),
            // The target's main function drawn: no slot, a new auxiliary function.
            drawn(drawn_target, f, 3),
        ]);
        let mut e = engine(Model::from_records(project, records, the_library()).expect("valid model"));
        e.execute(&join(r, target)).expect("rep.join_device");
        let moved = get::<Function>(&e, g).expect("the function");
        assert_eq!(
            (moved.device, moved.role, moved.added),
            (Some(target), FnRole::Aux, None),
            "{k}"
        );
        checked(&e);
    }
    let mut e = engine(the_model());
    let rev = e.model().rev();
    refused_with(
        e.execute(&join(REP_S3, DEV_T1)),
        "is a terminal and cannot have more functions",
    );
    refused_with(
        e.execute(&join(REP_S3, DEV_X1031)),
        "is a terminal strip and cannot have more functions",
    );
    refused_with(
        e.execute(&join(REP_S3, DEV_3W1)),
        "is a cable and cannot have more functions",
    );
    assert_eq!(e.model().rev(), rev, "nothing written");
}

/// A block of one's own drawn by its contact that is not the main one joins a contactor whole: the contactor keeps
/// its main function, its own part and its tag; the block is its added part 1, both its functions carry the number,
/// the wire stays; no slot is filled and nothing is renamed (53-54 waits); one undo restores it.
#[test]
fn a_block_joins_whole_and_the_contactor_stays_what_it_was() {
    let mut e = engine(the_model());
    let before = lines(e.model());
    let k1_before = get::<Device>(&e, DEV_K1).expect("-K1");
    let r = e.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    checked(&e);
    assert!(notices(&r).contains("MY-AUX is now a part of"), "{}", notices(&r));
    assert_eq!(uses_of(&e, DEV_K1), vec![(PART_K, None), (PART_AUX, Some(1))]);
    let k1 = get::<Device>(&e, DEV_K1).expect("-K1");
    assert_eq!(k1.tag, k1_before.tag, "the tag stays");
    assert_eq!(k1.own_part().map(|u| u.part.copy), Some(PART_K));
    let coil = get::<Function>(&e, FN_K1_COIL).expect("the coil");
    assert_eq!(
        (coil.role, coil.added),
        (FnRole::Main, None),
        "the main function stays"
    );
    for f in [FN_S2_NO, FN_S2_NC] {
        let g = get::<Function>(&e, f).expect("a moved function");
        assert_eq!((g.device, g.role, g.added), (Some(DEV_K1), FnRole::Aux, Some(1)));
        assert!(g.cp_overrides.is_empty(), "nothing renamed");
    }
    assert_eq!(pins(&e, FN_S2_NO), ["53", "54"]);
    assert!(
        get::<Function>(&e, FN_K1_NO).is_some(),
        "-K1's own slot is not filled"
    );
    assert!(
        get::<ew_schema::Connection>(&e, CON_S2).is_some(),
        "the wire stays"
    );
    assert!(get::<Device>(&e, DEV_S2).is_none(), "the block's device goes");
    e.undo(&Origin::Gui).expect("undo");
    checked(&e);
    assert_eq!(lines(e.model()), before, "one undo step");
}

/// A contactor's spare contact joins alone: no part use reaches the target and the notice names the part that went;
/// with the coil drawn too it is refused in words.
#[test]
fn a_spare_contact_joins_alone_and_is_refused_while_its_coil_is_drawn() {
    let mut e = engine(the_model());
    let r = e.execute(&join(REP_K3_NO, DEV_Q1)).expect("rep.join_device");
    checked(&e);
    assert_eq!(
        uses_of(&e, DEV_Q1),
        vec![(PART_SW, None)],
        "no part use reaches -Q1"
    );
    assert!(get::<Device>(&e, DEV_K3).is_none(), "the second contactor goes");
    assert!(get::<Function>(&e, FN_K3_COIL).is_none(), "its coil goes with it");
    let said = notices(&r);
    assert!(said.contains("K13 was removed with its part MY-K"), "{said}");
    let f = get::<Function>(&e, FN_K3_NO).expect("the contact");
    assert_eq!((f.device, f.added, f.template_entry), (Some(DEV_Q1), None, None));
    refused_with(
        e.execute(&join(REP_K2_NO, DEV_Q1)),
        "has other symbols or wires. Join it by the main symbol",
    );
}

/// The wrong direction loses nothing: a main switch joined by its main symbol onto a contact's device becomes its added
/// part, the pole an auxiliary function of it, its pins named 1.1 and 1.2 where 1 and 2 are taken; the contact's
/// device keeps its own part and its main function.
#[test]
fn the_main_switch_joined_onto_a_contact_loses_no_part() {
    let mut e = engine(the_model());
    let r = e.execute(&join(REP_Q1, DEV_S3)).expect("rep.join_device");
    checked(&e);
    assert_eq!(uses_of(&e, DEV_S3), vec![(PART_AUXN, None), (PART_SW, Some(1))]);
    let pole = get::<Function>(&e, FN_Q1).expect("the pole");
    assert_eq!((pole.role, pole.added), (FnRole::Aux, Some(1)));
    assert_eq!(get::<Function>(&e, FN_S3).map(|f| f.role), Some(FnRole::Main));
    assert_eq!(pins(&e, FN_Q1), ["1.1", "1.2"]);
    assert!(notices(&r).contains("are named 1.1 and 1.2"), "{}", notices(&r));
}

// ---------------------------------------------------------------------------------------------------------
// Add part…

/// Add part… on a device with a part, on one without a part, and twice with the same block: the functions are made,
/// the numbers distinct, each function follows its own use; a device without a main function takes the part as its
/// own.
#[test]
fn add_part_makes_the_functions_with_distinct_numbers() {
    let mut e = engine(the_model());
    e.execute(&add(DEV_K1, PART_AUX)).expect("part.assign append");
    e.execute(&add(DEV_K1, PART_AUX)).expect("a second block");
    checked(&e);
    assert_eq!(
        uses_of(&e, DEV_K1),
        vec![(PART_K, None), (PART_AUX, Some(1)), (PART_AUX, Some(2))]
    );
    let added = |n: u16| {
        rows::<Function>(&e)
            .into_iter()
            .filter(|f| f.device == Some(DEV_K1) && f.added == Some(n))
            .map(|f| (f.role, f.template_entry))
            .collect::<Vec<_>>()
    };
    for n in [1, 2] {
        let mut made = added(n);
        made.sort_by_key(|(_, t)| *t);
        assert_eq!(
            made,
            [(FnRole::Aux, Some(0)), (FnRole::Aux, Some(1))],
            "block {n}"
        );
    }
    // A device without a part: its main function stays, the block's functions are made.
    let (project, mut records, _) = mini_project_parts();
    let (bare, coil): (Id<Device>, Id<Function>) = (id(0x1d00), id(0x2d00));
    records.extend([
        Record::Device(device(bare, "K", 50)),
        Record::Function(function(coil, bare, def(ITEM_COIL), FnRole::Main)),
    ]);
    let mut e = engine(Model::from_records(project, records, the_library()).expect("valid model"));
    e.execute(&add(bare, PART_AUX)).expect("part.assign append");
    checked(&e);
    assert_eq!(uses_of(&e, bare), vec![(PART_AUX, Some(1))]);
    assert_eq!(
        functions_of(&e, bare).len(),
        3,
        "the coil and the block's two contacts"
    );
    // A device made without a symbol has no main function: the part is its own, as always.
    let empty: Id<Device> = id(0x1d01);
    let (project, mut records, _) = mini_project_parts();
    records.push(Record::Device(device(empty, "K", 51)));
    let mut e = engine(Model::from_records(project, records, the_library()).expect("valid model"));
    e.execute(&add(empty, PART_AUX)).expect("part.assign append");
    assert_eq!(uses_of(&e, empty), vec![(PART_AUX, None)]);
}

/// Add part… and the join of the same block reach the same device and functions, compared without IDs.
#[test]
fn add_part_and_the_join_reach_the_same_device() {
    let mut by_add = engine(the_model());
    by_add
        .execute(&add(DEV_K1, PART_AUX))
        .expect("part.assign append");
    let mut by_join = engine(the_model());
    by_join.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    assert_eq!(uses_of(&by_add, DEV_K1), uses_of(&by_join, DEV_K1));
    assert_eq!(functions_of(&by_add, DEV_K1), functions_of(&by_join, DEV_K1));
}

/// The default pin names on attaching: contact numbers move to the lowest free tens (a second identical block), other
/// names take a number in front (1.1, 1.2), nothing is renamed where nothing collides, a name the person gave stays.
#[test]
fn arriving_pins_take_free_names_and_keep_a_persons_name() {
    let mut e = engine(the_model());
    e.execute(&add(DEV_K1, PART_AUX)).expect("the first block");
    let r = e.execute(&add(DEV_K1, PART_AUX)).expect("the second block");
    let second: Vec<Vec<String>> = {
        let mut fs: Vec<Function> = rows::<Function>(&e)
            .into_iter()
            .filter(|f| f.device == Some(DEV_K1) && f.added == Some(2))
            .collect();
        fs.sort_by_key(|f| f.template_entry);
        fs.iter().map(|f| pins(&e, f.id)).collect()
    };
    assert_eq!(second, [vec!["23", "24"], vec!["31", "32"]], "{}", notices(&r));
    // A name the person gave stays; the other pin takes the number in front.
    let mut e = engine(the_model());
    let renamed = CpOverride {
        idx: 0,
        designation: Some(ident("X1")),
        alias: None,
        description: None,
        unused: false,
        closure: None,
        by_program: false,
        extra: Extra::new(),
    };
    e.execute(&set_fields(
        KindName::Function,
        FN_S3.cast(),
        "cp_overrides",
        serde_json::json!([renamed]),
    ))
    .expect("a rename");
    e.execute(&join(REP_S3, DEV_Q1)).expect("rep.join_device");
    assert_eq!(pins(&e, FN_S3), ["X1", "1.2"]);
}

// ---------------------------------------------------------------------------------------------------------
// What follows a part change

/// Replace of the own part leaves the added part's functions alone; Replace of the added part follows entry by entry by
/// the names the part gives the pins and leaves the main function alone; a wire on a pin the new part lacks keeps the
/// function as it was, never on no pin.
#[test]
fn a_replacement_follows_its_own_group_only() {
    let mut e = engine(the_model());
    e.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    let added_before = (get::<Function>(&e, FN_S2_NO), get::<Function>(&e, FN_S2_NC));
    // Replace the block (added part 1) by MY-AUX-20: its NO stays (the same FnDef), its NC is wired at 61, which the new
    // part lacks.
    let block = AssignPart {
        added: Some(1),
        ..replace(DEV_K1, PART_AUX, PART_AUX20)
    };
    let r = e.execute(&block).expect("part.assign replace");
    checked(&e);
    assert_eq!(uses_of(&e, DEV_K1), vec![(PART_K, None), (PART_AUX20, Some(1))]);
    let coil = get::<Function>(&e, FN_K1_COIL).expect("the coil");
    assert_eq!(
        (coil.def, coil.role),
        (def(ITEM_COIL), FnRole::Main),
        "the main function stays"
    );
    assert_eq!(
        get::<Function>(&e, FN_S2_NC).map(|f| f.def),
        Some(def(ITEM_NC)),
        "{}",
        notices(&r)
    );
    assert!(get::<ew_schema::Connection>(&e, CON_S2).is_some());
    // Without the wire the NC follows the second NO entry.
    e.undo(&Origin::Gui).expect("undo");
    e.execute(&ew_commands::commands::DeleteConnections {
        connections: vec![CON_S2],
    })
    .expect("connection.delete");
    e.execute(&block).expect("part.assign replace");
    let nc = get::<Function>(&e, FN_S2_NC).expect("the contact");
    assert_eq!(
        (nc.def, nc.template_entry, nc.added),
        (def(ITEM_NO), Some(1), Some(1))
    );
    assert_eq!(pins(&e, FN_S2_NC), ["63", "64"]);
    // Replace of the own part leaves the block's functions as they were.
    let mut e = engine(the_model());
    e.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    e.execute(&replace(DEV_K1, PART_K, PART_SW))
        .expect("the own part replaced");
    assert_eq!(
        (get::<Function>(&e, FN_S2_NO), get::<Function>(&e, FN_S2_NC)),
        added_before,
        "the added functions stay"
    );
}

/// A renamed pin belongs to the pin: a wired renamed pin does not block the replacement, the rename follows its pin;
/// a rename on a pin the new part lacks goes with a notice.
#[test]
fn a_renamed_pin_follows_its_pin_and_goes_only_with_it() {
    let mut e = engine(the_model());
    e.execute(&set_fields(
        KindName::Function,
        FN_S2_NC.cast(),
        "cp_overrides",
        serde_json::json!([rename(0, "X61")]),
    ))
    .expect("a rename");
    // MY-AUX's NC on -S2 is its own part's: replaced by MY-AUX-20 its main NO stays, its NC (wired at 61, renamed X61)
    // finds no pin 61 and stays as it was, the wire and the name on it.
    e.execute(&replace(DEV_S2, PART_AUX, PART_AUX20))
        .expect("part.assign replace");
    assert_eq!(pins(&e, FN_S2_NC)[0], "X61");
    // Unwired, the NC follows the NO entry: its pin 61 is gone and the name with it, which a notice says.
    let mut e = engine(the_model());
    e.execute(&set_fields(
        KindName::Function,
        FN_S2_NC.cast(),
        "cp_overrides",
        serde_json::json!([rename(1, "X62")]),
    ))
    .expect("a rename");
    e.execute(&ew_commands::commands::DeleteConnections {
        connections: vec![CON_S2],
    })
    .expect("connection.delete");
    let r = e
        .execute(&replace(DEV_S2, PART_AUX, PART_AUX20))
        .expect("part.assign replace");
    assert_eq!(pins(&e, FN_S2_NC), ["63", "64"]);
    assert!(notices(&r).contains("X62"), "{}", notices(&r));
}

/// An added part that leaves by `fields.set` of `parts` takes its free functions along; one that is drawn refuses the
/// step in words, and nothing is written.
#[test]
fn removing_an_added_part_takes_its_free_functions_and_refuses_a_drawn_one() {
    let mut e = engine(the_model());
    e.execute(&add(DEV_K1, PART_AUX)).expect("part.assign append");
    e.execute(&set_fields(
        KindName::Device,
        DEV_K1.cast(),
        "parts",
        serde_json::to_value(one_use(PART_K)).expect("JSON"),
    ))
    .expect("the block removed");
    checked(&e);
    assert!(
        rows::<Function>(&e)
            .iter()
            .all(|f| f.device != Some(DEV_K1) || f.added.is_none()),
        "the block's functions went"
    );
    let mut e = engine(the_model());
    e.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    let rev = e.model().rev();
    refused_with(
        e.execute(&set_fields(
            KindName::Device,
            DEV_K1.cast(),
            "parts",
            serde_json::to_value(one_use(PART_K)).expect("JSON"),
        )),
        "are drawn at",
    );
    assert_eq!(e.model().rev(), rev, "nothing written");
}

/// `part.assign`'s `take_off`, each refused in words at its place and nothing written: with mode `append` (`/take_off`);
/// naming a device not among `devices`, a number the device does not carry, the use the step replaces, and a block a
/// wire holds on a pin while nothing draws it (`/take_off/0`). -K1 carries MY-AUX as its added part 1, its NO wired.
#[test]
fn take_off_is_refused_in_words_at_its_place() {
    const FN_K1_AUX_NO: Id<Function> = id(0x2a0b);
    const FN_K1_AUX_NC: Id<Function> = id(0x2a0c);
    const CON_K1_AUX: Id<ew_schema::Connection> = id(0x4a02);
    let mut e = engine(model_with(|records| {
        for r in records.iter_mut() {
            if let Record::Device(d) = r
                && d.id == DEV_K1
            {
                d.parts.push(PartUse {
                    added: Some(1),
                    ..one_use(PART_AUX).remove(0)
                });
            }
        }
        for (f, item, entry) in [(FN_K1_AUX_NO, ITEM_NO, 0), (FN_K1_AUX_NC, ITEM_NC, 1)] {
            let mut x = function(f, DEV_K1, def(item), FnRole::Aux);
            (x.template_entry, x.added) = (Some(entry), Some(1));
            records.push(Record::Function(x));
        }
        records.push(Record::Connection(connection(
            CON_K1_AUX,
            Some(PAGE_102),
            cp(FN_K1_AUX_NO, 0),
            cp(FN_T1, 1),
        )));
    }));
    checked(&e);
    let off = |device, added| vec![TakeOff { device, added }];
    let cases = [
        (
            AssignPart {
                take_off: off(DEV_K1, 1),
                ..add(DEV_K1, PART_AUX20)
            },
            "/take_off",
            "refusal-assign-take-off-mode",
        ),
        (
            AssignPart {
                take_off: off(DEV_K2, 1),
                ..replace(DEV_K1, PART_K, PART_AUX20)
            },
            "/take_off/0",
            "refusal-assign-take-off-device",
        ),
        (
            AssignPart {
                take_off: off(DEV_K1, 7),
                ..replace(DEV_K1, PART_K, PART_AUX20)
            },
            "/take_off/0",
            "refusal-assign-take-off-none",
        ),
        (
            AssignPart {
                added: Some(1),
                take_off: off(DEV_K1, 1),
                ..replace(DEV_K1, PART_AUX, PART_AUX20)
            },
            "/take_off/0",
            "refusal-assign-take-off-replaced",
        ),
        (
            AssignPart {
                take_off: off(DEV_K1, 1),
                ..replace(DEV_K1, PART_K, PART_AUX20)
            },
            "/take_off/0",
            "refusal-assign-take-off-wired-many",
        ),
    ];
    let rev = e.model().rev();
    for (step, at, key) in cases {
        match e.execute(&step) {
            Err(CmdError::InvalidParams { path, text, .. }) => {
                let said = text.english();
                assert_eq!((path.as_str(), text.key()), (at, key), "{said}");
                assert!(
                    key != "refusal-assign-take-off-device" || said.contains("only be removed from a device"),
                    "{said}"
                );
            }
            other => panic!("{key}: refused, not {other:?}"),
        }
        assert_eq!(e.model().rev(), rev, "{key}: nothing written");
    }
}

/// `device.place` `from_part` with a device: the part is added to that device and the entry placed, one undo step.
#[test]
fn placing_a_parts_entry_onto_a_device_adds_the_part() {
    let mut e = engine(the_model());
    let before = lines(e.model());
    let r = e
        .execute(&PlaceSymbol {
            page: PAGE_102,
            symbol: SYM_NC,
            pos: pt(40 * G, 20 * G),
            orient: Default::default(),
            rep_type: None,
            variant: 0,
            target: PlaceTarget::FromPart {
                part: PART_AUX,
                template: 1,
                letter: ident("S"),
                part_variant: None,
                device: Some(DEV_K1),
            },
            connect: Vec::new(),
            copies: Vec::new(),
            into: None,
            replace: false,
        })
        .expect("device.place");
    checked(&e);
    assert_eq!(uses_of(&e, DEV_K1), vec![(PART_K, None), (PART_AUX, Some(1))]);
    let rep = get::<Representation>(&e, primary(&r)).expect("the representation");
    let f = get::<Function>(&e, rep.functions[0]).expect("the placed function");
    assert_eq!(
        (f.device, f.added, f.template_entry),
        (Some(DEV_K1), Some(1), Some(1))
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before, "one undo step");
}

// ---------------------------------------------------------------------------------------------------------
// The device's own part, the slots, black boxes, accessories, older projects and library updates

/// Choose part… gives a device its own part: a switch drawn from its symbol and given a block (the imported switch)
/// takes the switch's part as its own beside the block, without a second function; a device with no part at all takes
/// it as its own; a device without a function (made in the Devices list) too.
#[test]
fn choose_part_gives_the_device_its_own_part_and_keeps_its_added_parts() {
    let (switch, pole): (Id<Device>, Id<Function>) = (id(0x1d10), id(0x2d10));
    let (bare, coil): (Id<Device>, Id<Function>) = (id(0x1d11), id(0x2d11));
    let empty: Id<Device> = id(0x1d12);
    let mut e = engine(model_with(|r| {
        r.extend([
            Record::Device(device(switch, "Q", 70)),
            Record::Function(function(pole, switch, def(ITEM_POLE), FnRole::Main)),
            Record::Device(device(bare, "K", 70)),
            Record::Function(function(coil, bare, def(ITEM_COIL), FnRole::Main)),
            Record::Device(device(empty, "S", 70)),
        ]);
    }));
    e.execute(&add(switch, PART_AUXN)).expect("the block added");
    let before = functions_of(&e, switch).len();
    e.execute(&own(switch, PART_SW)).expect("Choose part…");
    checked(&e);
    assert_eq!(uses_of(&e, switch), vec![(PART_AUXN, Some(1)), (PART_SW, None)]);
    assert_eq!(
        get::<Device>(&e, switch).and_then(|d| d.own_part().map(|u| u.part.copy)),
        Some(PART_SW)
    );
    assert_eq!(
        functions_of(&e, switch).len(),
        before,
        "no second switch function"
    );
    assert_eq!(
        get::<Function>(&e, pole).map(|f| (f.role, f.added)),
        Some((FnRole::Main, None))
    );
    // A device with no part at all, and one of auxiliary functions only.
    e.execute(&own(bare, PART_K))
        .expect("Choose part… on a device without a part");
    assert_eq!(uses_of(&e, bare), vec![(PART_K, None)]);
    assert_eq!(pins(&e, coil), ["A1", "A2"], "the coil follows its part");
    e.execute(&own(empty, PART_AUXN))
        .expect("Choose part… on a device without a function");
    assert_eq!(uses_of(&e, empty), vec![(PART_AUXN, None)]);
    checked(&e);
}

/// A contactor with a free contact of its own (13-14, its part's entry 1) and one of an added block (53-54, the block's
/// entry 0): a contact without a part joined to it fills the contactor's own, which the window names first.
#[test]
fn a_join_fills_the_devices_own_free_contact_before_an_added_ones() {
    let (source, contact, rep): (Id<Device>, Id<Function>, Id<Representation>) =
        (id(0x1d20), id(0x2d20), id(0x3d20));
    let mut e = engine(model_with(|r| {
        r.extend([
            Record::Device(device(source, "S", 80)),
            Record::Function(function(contact, source, def(ITEM_NO), FnRole::Main)),
            drawn(rep, contact, 9),
        ]);
    }));
    e.execute(&add(DEV_K1, PART_AUX)).expect("the block added");
    e.execute(&join(rep, DEV_K1)).expect("rep.join_device");
    let drawn: Vec<Id<Function>> = get::<Representation>(&e, rep).expect("the symbol").functions;
    assert_eq!(drawn, [FN_K1_NO], "the contactor's own 13-14");
    assert_eq!(pins(&e, FN_K1_NO), ["13", "14"]);
}

/// A box drawn without a part keeps its own pins when a part is added to its device; a box with a part of its own
/// takes that part's pins, never an added part's standing before it.
#[test]
fn a_black_box_takes_its_pins_from_its_own_part_never_an_added_one() {
    let (boxed, f, r): (Id<Device>, Id<Function>, Id<Representation>) = (id(0x1d30), id(0x2d30), id(0x3d30));
    let (with_part, g): (Id<Device>, Id<Function>) = (id(0x1d31), id(0x2d31));
    let pin = |idx: u16, x: i64, name: &str| BoxCp {
        idx,
        pos: pt(x * G, 0),
        dir: Dir4::Up,
        name: Some(ident(name)),
        extra: Extra::new(),
    };
    let mut e = engine(model_with(|records| {
        let mut rep = rep(r, PAGE_102, vec![f]);
        rep.pos = pt(40 * G, 40 * G);
        rep.box_ = Some(BoxSpec {
            outline: vec![pt(0, 0), pt(8 * G, 0), pt(8 * G, 4 * G), pt(0, 4 * G)],
            cps: vec![pin(2, 2, "IN"), pin(3, 6, "OUT")],
            inner: vec![],
            slots: None,
            extra: Extra::new(),
        });
        let mut dev = device(with_part, "A", 71);
        dev.parts = vec![
            PartUse {
                part: PartRef::new(PART_AUX),
                qty: dec3("1"),
                added: Some(1),
                extra: Extra::new(),
            },
            one_use(PART_BOXP).remove(0),
        ];
        records.extend([
            Record::Device(device(boxed, "A", 70)),
            Record::Function(Function {
                kind: FunctionKind::BlackBox,
                ..function(f, boxed, def(ITEM_BOX), FnRole::Main)
            }),
            Record::Representation(rep),
            Record::Device(dev),
            Record::Function(Function {
                kind: FunctionKind::BlackBox,
                ..function(g, with_part, def(ITEM_BOX), FnRole::Main)
            }),
        ]);
    }));
    let before = pins(&e, f);
    assert!(before.contains(&"IN".to_owned()), "{before:?}");
    e.execute(&add(boxed, PART_AUX))
        .expect("a part added to the box's device");
    assert_eq!(pins(&e, f), before, "the box keeps its own pins");
    assert_eq!(pins(&e, g), ["A", "B", "C"], "the box takes its own part's pins");
}

/// A block joined whole onto a device that chose otherwise for an accessory they both offer: the device keeps its
/// choice, and a notice names the block's that went.
#[test]
fn an_accessory_choice_the_join_drops_is_named() {
    let choice = |part: Option<PartRef>| AccessoryChoice {
        of: acc(),
        part,
        extra: Extra::new(),
    };
    let mut e = engine(model_with(|records| {
        for r in records.iter_mut() {
            if let Record::Device(d) = r {
                if d.id == DEV_K1 {
                    d.accessory_choices = vec![choice(Some(PartRef::new(acc())))];
                } else if d.id == DEV_S2 {
                    d.accessory_choices = vec![choice(None)];
                }
            }
        }
    }));
    let r = e.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    assert_eq!(
        get::<Device>(&e, DEV_K1).map(|d| d.accessory_choices),
        Some(vec![choice(Some(PartRef::new(acc())))]),
        "the device keeps its own choice"
    );
    let said = notices(&r);
    assert!(
        said.contains(" for the accessory MY-ACC was removed, and"),
        "{said}"
    );
}

/// A kept accessory is one part with My parts' own copy of it: a device that chose about both keeps its choice about My
/// parts', and the part that named the project's names My parts', at the version it had.
#[test]
fn a_device_with_a_choice_about_both_copies_keeps_the_one_about_the_kept_part() {
    let elsewhere = Uuid::from_u128(0x9300);
    let old: Id<Part> = ew_ids::v5::lib_copy_id(elsewhere, ITEM_ACC);
    let choice = |of: Id<Part>, part: Option<Id<Part>>| AccessoryChoice {
        of,
        part: part.map(PartRef::new),
        extra: Extra::new(),
    };
    let model = model_from(
        |records| {
            for r in records.iter_mut() {
                if let Record::Device(d) = r
                    && d.id == DEV_K1
                {
                    d.parts.push(PartUse {
                        added: Some(1),
                        ..one_use(PART_AUX).remove(0)
                    });
                    d.accessory_choices = vec![choice(old, None), choice(acc(), Some(acc()))];
                }
            }
        },
        |lib| {
            for doc in lib.iter_mut() {
                if let LibDocument::Part(p) = doc {
                    if p.id == acc() {
                        (p.library_id, p.item_id) = (Id::from_uuid(LIBRARY_X), Id::from_uuid(ITEM_ACC));
                    } else if p.id == PART_K {
                        p.item.accessories[0].part = lib_ref_to(elsewhere, ITEM_ACC);
                    }
                }
            }
            let mut p = part(old, "MY-ACC");
            (p.library_id, p.item_id) = (Id::from_uuid(elsewhere), Id::from_uuid(ITEM_ACC));
            lib.push(LibDocument::Part(p));
        },
    );
    let mut e = engine(model);
    let part_k = |e: &Engine| (**e.model().table::<LibCopy<Part>>().get(&PART_K).expect("MY-K")).clone();
    let was = part_k(&e);
    e.execute(&KeepPart {
        from: old,
        to: acc(),
        copies: Vec::new(),
        also: Vec::new(),
    })
    .expect("part.keep");
    assert_eq!(
        get::<Device>(&e, DEV_K1).map(|d| d.accessory_choices),
        Some(vec![choice(acc(), Some(acc()))])
    );
    let now = part_k(&e);
    let named = &now.item.accessories[0].part;
    assert_eq!(
        (named.library.as_uuid(), named.item.as_uuid()),
        (LIBRARY_X, ITEM_ACC)
    );
    assert_eq!(now.version, was.version);
    let hash = ew_format::library_copy_hash(&LibDocument::Part(now.clone()));
    assert_eq!(Some(now.sha256.0), hash, "its hash is its item's");
}

/// A device as 0.4.0 stored it, two part uses without numbers and functions on both, read from its stored text: every
/// function prints the pins it printed then, and the device is written back without a number.
#[test]
fn a_device_as_0_4_0_stored_it_prints_the_pins_it_printed() {
    let dev: Id<Device> = id(0x1d40);
    let fns: [Id<Function>; 4] = [id(0x2d40), id(0x2d41), id(0x2d42), id(0x2d43)];
    let line = |s: String| Record::from_json(&s).unwrap_or_else(|e| panic!("{e}: {s}"));
    let function = |f: Id<Function>, item: Uuid, role: &str, entry: u16| {
        line(format!(
            r#"{{"$k":"function","id":"{f}","device":"{dev}","def":"{}","role":"{role}","template_entry":{entry}}}"#,
            def(item)
        ))
    };
    let (project, mut records, _) = mini_project_parts();
    records.extend([
        line(format!(
            r#"{{"$k":"device","id":"{dev}","tag":{{"letter":"K","counter":90}},"parts":[{{"part":{{"copy":"{PART_K}"}},"qty":"1"}},{{"part":{{"copy":"{PART_AUX}"}},"qty":"1"}}]}}"#
        )),
        function(fns[0], ITEM_COIL, "main", 0),
        function(fns[1], ITEM_NO, "aux", 1),
        function(fns[2], ITEM_NO, "aux", 0),
        function(fns[3], ITEM_NC, "aux", 1),
    ]);
    let e = engine(Model::from_records(project, records, the_library()).expect("valid model"));
    let printed: Vec<Vec<String>> = fns.iter().map(|f| pins(&e, *f)).collect();
    assert_eq!(
        printed,
        [
            vec!["A1", "A2"],
            vec!["13", "14"],
            vec!["53", "54"],
            vec!["61", "62"]
        ]
    );
    let stored = serde_json::to_value(get::<Device>(&e, dev).expect("the device")).expect("its JSON");
    assert!(
        stored["parts"]
            .as_array()
            .is_some_and(|l| l.iter().all(|u| u.get("added").is_none())),
        "{stored}"
    );
}

/// `sha256:<hex>` of a library document's item, as `library.update` checks it.
fn sha_text(v: &serde_json::Value) -> String {
    let doc = LibDocument::from_value(v.clone()).expect("a library document");
    let hash = ew_format::library_copy_hash(&doc).expect("a known kind");
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// A renamed pin belongs to its pin through a library update: the block joined to the contactor has its NC wired at
/// 61 and both pins renamed; a new version of the block whose second entry is a NO contact draws the function as that
/// NO, its wire and both names on the same pins.
#[test]
fn a_library_update_keeps_a_rename_on_its_pin() {
    // The block as a library's copy: its copy ID is its library's and item's (`lib_copy`: library 0x9000, item 0x9003).
    let aux: Id<Part> = ew_ids::v5::lib_copy_id(Uuid::from_u128(0x9000), Uuid::from_u128(0x9003));
    let mut e = engine(model_from(
        |records| {
            for r in records.iter_mut() {
                if let Record::Device(d) = r
                    && d.id == DEV_S2
                {
                    d.parts = one_use(aux);
                }
            }
        },
        |lib| {
            for doc in lib.iter_mut() {
                if let LibDocument::Part(p) = doc
                    && p.id == PART_AUX
                {
                    p.id = aux;
                }
            }
        },
    ));
    e.execute(&join(REP_S2, DEV_K1)).expect("rep.join_device");
    e.execute(&set_fields(
        KindName::Function,
        FN_S2_NC.cast(),
        "cp_overrides",
        json!([rename(0, "X61"), rename(1, "X62")]),
    ))
    .expect("the renames");
    let held = the_library()
        .into_iter()
        .find_map(|d| match d {
            LibDocument::Part(mut p) if p.id == PART_AUX => {
                p.id = aux;
                Some(p)
            }
            _ => None,
        })
        .expect("MY-AUX");
    let mut v = serde_json::to_value(LibDocument::Part(held)).expect("a library document");
    v["version"] = json!("1.1.0");
    v["function_template"][1]["fndef"] =
        serde_json::to_value(lib_ref_to(LIBRARY_X, ITEM_NO)).expect("a reference");
    v["sha256"] = json!(sha_text(&v));
    let update = ew_commands::AnyCommand {
        name: "library.update".into(),
        params: json!({ "copies": [v] }),
    };
    let preview = e.preview(&update).expect("library.update previews");
    e.commit(preview).expect("library.update");
    checked(&e);
    assert_eq!(get::<Function>(&e, FN_S2_NC).map(|f| f.def), Some(def(ITEM_NO)));
    assert_eq!(pins(&e, FN_S2_NC), ["X61", "X62"]);
    let wire = get::<ew_schema::Connection>(&e, CON_S2).expect("the wire stays");
    assert_eq!(wire.a, cp(FN_S2_NC, 0));
}

// ---------------------------------------------------------------------------------------------------------
// Part uses told apart (doc 12 §2.3, EW-INV-027)

/// `parts` of `uses` (copy, added-part number) as `fields.set` sends them: the Parts row, the strip editor's Part cell,
/// a script.
fn set_uses(device: Id<Device>, uses: &[(Id<Part>, Option<u16>)]) -> ew_commands::commands::SetFields {
    let value: Vec<PartUse> = (uses.iter())
        .map(|(part, added)| PartUse {
            added: *added,
            ..one_use(*part).remove(0)
        })
        .collect();
    set_fields(
        KindName::Device,
        device.cast(),
        "parts",
        serde_json::to_value(value).expect("JSON"),
    )
}

/// A second use of a part the device uses without a number takes the next free number from the engine, on every kind
/// of device that has part uses: a device with a main function, one without (made without a symbol), a terminal of a
/// strip (the strip editor's Part cell) and a cable; a caller that sends a number another use carries is refused in
/// words, and nothing is written.
#[test]
fn a_second_use_of_a_part_takes_the_next_free_number_on_every_kind_of_device() {
    let bare: Id<Device> = id(0x1d02);
    let mut e = engine(model_with(|records| {
        records.push(Record::Device(device(bare, "U", 52)))
    }));
    for (d, own_copy) in [
        (DEV_K1, PART_K),
        (bare, PART_BOXP),
        (DEV_T1, PART_BOXP),
        (DEV_3W1, PART_BOXP),
    ] {
        e.execute(&set_uses(
            d,
            &[(own_copy, None), (PART_AUX, Some(1)), (own_copy, None)],
        ))
        .unwrap_or_else(|err| panic!("{d:?}: {err}"));
        checked(&e);
        assert_eq!(
            uses_of(&e, d),
            vec![(own_copy, None), (PART_AUX, Some(1)), (own_copy, Some(2))],
            "{d:?}"
        );
        let rev = e.model().rev();
        match e.execute(&set_uses(
            d,
            &[(own_copy, None), (PART_AUX, Some(1)), (PART_SW, Some(1))],
        )) {
            Err(CmdError::Model(ew_model::ModelError::Invariant { id, .. }, Some(text))) => {
                assert_eq!(id, ew_model::PART_USES_APART);
                let words = text.english();
                assert!(
                    words.contains("each added part of a device has its own"),
                    "{words}"
                );
            }
            other => panic!("{d:?}: {other:?}"),
        }
        assert_eq!(e.model().rev(), rev, "{d:?}: nothing written");
    }
}

/// A use is named by its part and its number (FT-2540): on a device, one without a main function, a terminal of a strip
/// and a cable that each hold their own part P, a part A as their own too and A again as added part 1, Replace part…
/// on A's added row changes that use alone and it keeps its number; A's own row changes A alone; a use without a number
/// never takes the part the device holds as its own (refused in words, nothing written), one with a number may
/// (`[P, P#1]`); Replace in this project (`replace_everywhere`) swaps every use of the part, each keeping its number.
#[test]
fn a_replace_names_one_use_by_its_part_and_its_number_on_every_kind_of_device() {
    let bare: Id<Device> = id(0x1d04);
    // A part of one's own without a template, for the own rows.
    let plain: Id<Part> = id(0x5a08);
    let mut e = engine(model_from(
        |records| records.push(Record::Device(device(bare, "U", 54))),
        |lib| lib.push(LibDocument::Part(part(plain, "MY-PLAIN"))),
    ));
    let a = acc();
    let replace_use = |d: Id<Device>, added: Option<u16>, to: Id<Part>| AssignPart {
        added,
        ..replace(d, a, to)
    };
    for (d, p) in [
        (DEV_K1, PART_K),
        (bare, PART_BOXP),
        (DEV_T1, PART_BOXP),
        (DEV_3W1, PART_BOXP),
    ] {
        e.execute(&set_uses(d, &[(p, None), (a, None), (a, Some(1))]))
            .unwrap_or_else(|err| panic!("{d:?}: {err}"));
        e.execute(&replace_use(d, Some(1), p))
            .unwrap_or_else(|err| panic!("{d:?}: {err}"));
        checked(&e);
        assert_eq!(
            uses_of(&e, d),
            vec![(p, None), (a, None), (p, Some(1))],
            "{d:?}: the added row alone, its number kept"
        );

        let rev = e.model().rev();
        let refused = e.execute(&replace_use(d, None, p)).expect_err("two own P");
        // Refused as it stands, naming the device and the part, never a parameter by its position.
        match refused {
            CmdError::Rejected { text, .. } => {
                assert_eq!(text.key(), "refusal-assign-own-twice");
                assert!(
                    text.english().contains("as its own part"),
                    "{text}",
                    text = text.english()
                );
            }
            other => panic!("{d:?}: {other:?}"),
        }
        assert_eq!(e.model().rev(), rev, "{d:?}: nothing written");

        e.execute(&replace_use(d, None, plain))
            .unwrap_or_else(|err| panic!("{d:?}: {err}"));
        assert_eq!(
            uses_of(&e, d),
            vec![(p, None), (plain, None), (p, Some(1))],
            "{d:?}: the own row alone"
        );
        let missing = e
            .execute(&AssignPart {
                added: Some(7),
                ..replace(d, p, plain)
            })
            .expect_err("no P#7");
        assert!(
            matches!(&missing, CmdError::InvalidParams { text, .. } if text.key() == "refusal-assign-added-unused"),
            "{missing:?}"
        );

        e.execute(&set_uses(d, &[(p, None), (a, None), (a, Some(1))]))
            .unwrap_or_else(|err| panic!("{d:?}: {err}"));
        e.execute(&AssignPart {
            mode: AssignModeParam::ReplaceEverywhere,
            ..replace(d, a, plain)
        })
        .unwrap_or_else(|err| panic!("{d:?}: {err}"));
        checked(&e);
        assert_eq!(
            uses_of(&e, d),
            vec![(p, None), (plain, None), (plain, Some(1))],
            "{d:?}: every use of A, each keeping its number"
        );
    }
}

/// Add part… on a device without a main function: the first part is its own (no number, no function), the same part
/// again and another part are added parts with the next numbers, which the toast says, and no function is made.
#[test]
fn add_part_on_a_device_without_a_main_function_numbers_every_part_after_its_own() {
    let bare: Id<Device> = id(0x1d03);
    let mut e = engine(model_with(|records| {
        records.push(Record::Device(device(bare, "U", 53)))
    }));
    e.execute(&add(bare, PART_BOXP)).expect("its own part");
    let again = e.execute(&add(bare, PART_BOXP)).expect("the same part again");
    assert!(
        notices(&again).contains("is now a part of"),
        "{}",
        notices(&again)
    );
    e.execute(&add(bare, PART_AUX)).expect("a block");
    checked(&e);
    assert_eq!(
        uses_of(&e, bare),
        vec![(PART_BOXP, None), (PART_BOXP, Some(1)), (PART_AUX, Some(2))]
    );
    assert_eq!(functions_of(&e, bare), Vec::new(), "no function without a main");
}

/// A device with a block whose functions it made: a second use of its own part without a number (a script, a table
/// row) takes the next number after the block's, and every function stays as it was.
#[test]
fn a_use_beside_a_block_takes_the_next_number_and_the_blocks_functions_stay() {
    let mut e = engine(the_model());
    e.execute(&add(DEV_K1, PART_AUX)).expect("part.assign append");
    let block = functions_of(&e, DEV_K1);
    e.execute(&set_uses(
        DEV_K1,
        &[(PART_K, None), (PART_AUX, Some(1)), (PART_K, None)],
    ))
    .expect("fields.set parts");
    checked(&e);
    assert_eq!(
        uses_of(&e, DEV_K1),
        vec![(PART_K, None), (PART_AUX, Some(1)), (PART_K, Some(2))]
    );
    assert_eq!(functions_of(&e, DEV_K1), block);
}
