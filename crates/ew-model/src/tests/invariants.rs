// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One positive and at least one negative test per structural invariant of `invariants.md`.

use ew_ids::{Id, Uuid};
use ew_rds::Aspect;
use ew_schema::{
    Connection, Device, FnDef, FnRole, Function, IpDirection, Junction, KeyedList, LibCopy, LibDocument,
    PageNote, PageType, Part, PinMapEntry, Record, ReportBlock, Representation, Revision, RevisionState,
    StructureNode, SymbolDef,
};
use serde_json::json;

use crate::fixture::{
    CON_J5_IN, CON_W22, CON_W27, DEV_3W1, DEV_101F1, DEV_102F2, DEV_102G1, DEV_X1031, FN_101F1, FN_102F2,
    FN_102F2_AUX, FN_102G1, FN_IP_101, FN_T3, FNDEF_CONTACT, FORM, FUNC_P01, ITEM_X, ITEM_Y, J5, LIBRARY_X,
    LOC, PAGE_101, PAGE_102, REP_IP_101, SEC1, at_junction, cable, conductor, connection, cp, device,
    fndef_copy_for, function, ip_function, mini_project, mini_project_parts, page, part_using, rep, strip,
    structure_node, symbol_using, terminal,
};
use crate::{AnyKey, AnyRow, ApplyOptions, Entity, Model, ModelError, Op, Rev, RowId, invert_batch};

fn nid<T>(n: u128) -> Id<T> {
    Id::from_uuid(Uuid::from_u128(n))
}

/// Panics with the actual result unless it is the rejection `rule`.
fn rejected_by(r: Result<Model, ModelError>, rule: &str) {
    match &r {
        Err(ModelError::Invariant { id, .. }) if *id == rule => {}
        Err(e) => panic!("expected {rule}, got error: {e:?}"),
        Ok(_) => panic!("expected {rule}, but the batch was accepted"),
    }
}

fn ins<T: Entity>(record: T) -> Op {
    Op::insert(AnyRow::of(record))
}

/// An update op of the row `id`: the current row with `f` applied.
fn upd<T: Entity + Clone>(m: &Model, id: RowId<T>, f: impl FnOnce(&mut T)) -> Op {
    let before = m.row(&T::key(id)).expect("row exists");
    let mut record = (**before.get::<T>().expect("kind matches")).clone();
    f(&mut record);
    Op::update(before, AnyRow::of(record))
}

fn apply(m: &Model, ops: &[Op]) -> Result<Model, ModelError> {
    m.apply_history(ops, Rev(1))
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-001

/// A new function whose device and def exist is accepted.
#[test]
fn inv001_refs_resolve_ok() {
    let m = mini_project();
    let f = function(nid(0x10_000), DEV_101F1, FNDEF_CONTACT, FnRole::Aux);
    assert!(apply(&m, &[ins(f)]).is_ok());
}

/// A function naming a missing FnDef is rejected.
#[test]
fn inv001_refs_resolve_rejected() {
    let m = mini_project();
    let f = function(nid(0x10_000), DEV_101F1, nid(0x10_001), FnRole::Aux);
    rejected_by(apply(&m, &[ins(f)]), crate::REFS_RESOLVE);
}

/// Removing a device while its conductors (cascade referrers) remain is rejected.
#[test]
fn inv001_removed_target_with_cascade_referrer_rejected() {
    let m = mini_project();
    let op = Op::delete(m.row(&Device::key(DEV_3W1)).unwrap());
    rejected_by(apply(&m, &[op]), crate::REFS_RESOLVE);
}

/// Removing a strip that terminals name is a forbid-link `Referenced` error.
#[test]
fn inv001_forbid_referenced() {
    let m = mini_project();
    let op = Op::delete(m.row(&Device::key(DEV_X1031)).unwrap());
    let err = apply(&m, &[op]).expect_err("must be rejected");
    assert!(
        matches!(err, ModelError::Referenced { ref link, .. } if link == "device.terminal.strip"),
        "{err:?}"
    );
}

/// The integrity check of a load rejects a dangling reference.
#[test]
fn integrity_check_on_load_rejected() {
    let (p, mut records, lib) = mini_project_parts();
    records.push(Record::Representation(rep(
        nid(0x10_000),
        PAGE_101,
        vec![nid(0x10_001)],
    )));
    let r = Model::from_records(p, records, lib);
    rejected_by(r, crate::REFS_RESOLVE);
}

/// The all-violations form reports a second dangling reference that the integrity check's first
/// violation hides, the first of them being the integrity check's error.
#[test]
fn integrity_violations_report_every_dangling_reference() {
    let (p, mut records, lib) = mini_project_parts();
    let (gone_a, gone_b) = (nid::<Function>(0x10_001), nid::<Function>(0x10_003));
    let keys: [AnyKey; 2] = [
        (ew_schema::Kind::Function, gone_a.cast()),
        (ew_schema::Kind::Function, gone_b.cast()),
    ];
    records.push(Record::Representation(rep(nid(0x10_000), PAGE_101, vec![gone_a])));
    records.push(Record::Representation(rep(nid(0x10_002), PAGE_101, vec![gone_b])));
    let missing = keys.into();
    let m =
        Model::from_records_missing(p, records, lib, &missing).expect("the missing targets are tolerated");
    let all = m.integrity_violations();
    let named: Vec<AnyKey> = all
        .iter()
        .map(|e| match e {
            ModelError::Invariant { id, keys, .. } if *id == crate::REFS_RESOLVE => keys[1],
            other => panic!("expected EW-INV-001, got {other:?}"),
        })
        .collect();
    assert_eq!(named, keys);
    assert_eq!(m.integrity_check(), Err(all[0].clone()));
    assert!(mini_project().integrity_violations().is_empty());
}

/// A `LibRef` referrer that the removal of its copy leaves behind is no violation of EW-INV-001: the history
/// path (`apply`, which undo and redo use) accepts the removal, and the result passes the integrity check,
/// because the symbol's `LibRef` then names nothing (NFR-REL-11). That an edit may not remove it is EW-INV-021.
#[test]
fn inv001_lib_ref_referrer_left_by_removal_ok() {
    let (m, fkey, _) = lib_ref_model(true);
    let op = Op::delete(m.row(&fkey).unwrap());
    let m1 = apply(&m, &[op]).expect("the history path removes the copy");
    assert!(m1.row(&fkey).is_none());
    assert!(m1.integrity_check().is_ok());
}

/// A load-tolerant link (a fluid tee's part) naming a missing part loads, as an older build could leave it, and an
/// edit that keeps it commits; an edit that writes a new missing target is rejected, on the edit path only.
#[test]
fn inv001_load_tolerant_added_target_rejected() {
    let fitting = |n: u128| -> Option<ew_schema::PartRef> {
        Some(serde_json::from_value(json!({ "copy": crate::fixture::uid(nid::<Part>(n)) })).unwrap())
    };
    let (project, mut records, lib) = mini_project_parts();
    for r in &mut records {
        if let Record::Junction(j) = r
            && j.id == J5
        {
            j.fitting = fitting(0x4f_000);
        }
    }
    let m = Model::from_records(project, records, lib).expect("a stale load-tolerant target loads");
    let kept = upd(&m, J5, |j: &mut Junction| j.sequence.reverse());
    assert!(edit(&m, &[kept]).is_ok(), "an edit keeps the stale target");
    let added = upd(&m, J5, |j: &mut Junction| j.fitting = fitting(0x4f_001));
    assert!(
        apply(&m, std::slice::from_ref(&added)).is_ok(),
        "the history path does not judge it"
    );
    rejected_by(edit(&m, &[added]), crate::REFS_RESOLVE);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-021 (delete-time): the `LibRef` keep-alive

/// The mini project with an embedded symbol copy whose `fndef` names `ITEM_X` of `LIBRARY_X`, with or
/// without the FnDef copy that the `LibRef` resolves to; the keys of that FnDef copy and of the symbol.
fn lib_ref_model(embedded: bool) -> (Model, AnyKey, AnyKey) {
    let copy = fndef_copy_for(LIBRARY_X, ITEM_X, &["1"]);
    let sym = symbol_using(nid(0x21_000), LIBRARY_X, ITEM_X);
    let fkey = <LibCopy<FnDef> as Entity>::key(copy.id);
    let skey = <LibCopy<SymbolDef> as Entity>::key(sym.id);
    let (project, records, mut lib) = mini_project_parts();
    lib.push(LibDocument::Symbol(sym));
    if embedded {
        lib.push(LibDocument::Fndef(copy));
    }
    let m = Model::from_records(project, records, lib).expect("a valid model");
    (m, fkey, skey)
}

/// A batch on the edit path (`apply_with`, as every command commits), with no prevent hook.
fn edit(m: &Model, ops: &[Op]) -> Result<Model, ModelError> {
    m.apply_with(ops, m.rev().next(), &ApplyOptions::default())
}

/// An edit may remove an embedded FnDef copy that no record names, and a copy together with the last record
/// that names it, in one batch.
#[test]
fn inv021_unnamed_copy_removed_by_an_edit_ok() {
    let (m, fkey, skey) = lib_ref_model(true);
    let both = [
        Op::delete(m.row(&skey).unwrap()),
        Op::delete(m.row(&fkey).unwrap()),
    ];
    assert!(edit(&m, &both).is_ok(), "the copy with its referrer");
    let m1 = edit(&m, &both[..1]).expect("the symbol alone");
    let op = Op::delete(m1.row(&fkey).unwrap());
    assert!(edit(&m1, &[op]).is_ok(), "the copy nothing names any more");
}

/// An edit that removes an FnDef copy which a record still names through a `LibRef` is `Referenced`, for a
/// symbol's `fndef` and for a part's function template, also when the removal op was made by hand (not by
/// the delete plan, which refuses it first): the rule is the model's, not a command's.
#[test]
fn inv021_named_copy_removed_by_an_edit_referenced() {
    let (m, fkey, skey) = lib_ref_model(true);
    let op = Op::delete(m.row(&fkey).unwrap());
    match edit(&m, std::slice::from_ref(&op)).unwrap_err() {
        ModelError::Referenced {
            link,
            target,
            referrer,
        } => assert_eq!(
            (link.as_str(), target, referrer),
            ("symbol.fndef.item", fkey, skey)
        ),
        other => panic!("expected Referenced, got {other:?}"),
    }
    // the same removal with an unrelated change in the batch: still refused
    let node = structure_node(nid(0x21_001), Aspect::Location, "J2", Some(LOC));
    assert!(matches!(
        edit(&m, &[ins(node), op]),
        Err(ModelError::Referenced { link, .. }) if link == "symbol.fndef.item"
    ));

    let copy = fndef_copy_for(LIBRARY_X, ITEM_Y, &["1"]);
    let part = part_using(nid(0x21_002), "TPL-21", LIBRARY_X, ITEM_Y);
    let pkey = <LibCopy<Part> as Entity>::key(part.id);
    let fkey = <LibCopy<FnDef> as Entity>::key(copy.id);
    let m = edit(&m, &[ins(copy), ins(part)]).expect("embedding a part with its FnDef");
    match edit(&m, &[Op::delete(m.row(&fkey).unwrap())]).unwrap_err() {
        ModelError::Referenced {
            link,
            target,
            referrer,
        } => assert_eq!(
            (link.as_str(), target, referrer),
            ("part.function_template[].fndef.item", fkey, pkey)
        ),
        other => panic!("expected Referenced, got {other:?}"),
    }
}

/// The history path restores the state before an embedding. A symbol names an FnDef item the project
/// does not embed (valid); embedding the copy makes the `LibRef` a link. The edit path refuses to remove the
/// copy again (a user's delete of a named copy), the history path (the undo of the embedding) restores the
/// state before it, which passes the integrity check, and redo embeds it again.
#[test]
fn inv021_undo_of_an_embedding_restores_the_state_before_ok() {
    let (m0, fkey, skey) = lib_ref_model(false);
    assert!(
        m0.integrity_check().is_ok(),
        "a LibRef to a copy that is not embedded"
    );
    let embed = [ins(fndef_copy_for(LIBRARY_X, ITEM_X, &["1"]))];
    let m1 = edit(&m0, &embed).expect("embedding the FnDef the symbol names");
    let named: Vec<AnyKey> = m1.referrers(&fkey).into_iter().map(|(_, k)| k).collect();
    assert_eq!(named, vec![skey], "the LibRef is a link now");
    let undo = invert_batch(&embed);
    assert!(
        matches!(edit(&m1, &undo), Err(ModelError::Referenced { .. })),
        "an edit may not remove the named copy"
    );
    let m2 = m1
        .apply_history(&undo, m1.rev().next())
        .expect("the undo of the embedding");
    assert!(m2.content_eq(&m0), "undo restores the state before the embedding");
    assert!(m2.integrity_check().is_ok());
    let m3 = m2
        .apply_history(&embed, m2.rev().next())
        .expect("the redo of the embedding");
    assert!(m3.content_eq(&m1));
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-002

/// The fixture is valid and an extra Aux function next to the Main is accepted.
#[test]
fn inv002_one_main_function_ok() {
    let m = mini_project();
    assert!(m.integrity_check().is_ok());
    let f = function(nid(0x10_000), DEV_101F1, FNDEF_CONTACT, FnRole::Aux);
    assert!(apply(&m, &[ins(f)]).is_ok());
}

/// A device without functions is allowed.
#[test]
fn inv002_zero_functions_ok() {
    let m = mini_project();
    assert!(apply(&m, &[ins(device(nid(0x10_000), "Q", 9))]).is_ok());
}

/// A second Main function on a device is rejected.
#[test]
fn inv002_one_main_function_rejected() {
    let m = mini_project();
    let f = function(nid(0x10_000), DEV_101F1, FNDEF_CONTACT, FnRole::Main);
    rejected_by(apply(&m, &[ins(f)]), crate::ONE_MAIN_FUNCTION);
}

/// Moving the Main away leaves the old device (a neighbour) without one.
#[test]
fn inv002_main_moved_away_rejected() {
    let m = mini_project();
    let new = nid(0x10_000);
    let ops = [
        ins(device(new, "Q", 9)),
        upd(&m, FN_102F2, |f: &mut Function| f.device = Some(new)),
    ];
    rejected_by(apply(&m, &ops), crate::ONE_MAIN_FUNCTION);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-003

/// A new interruption point without a device is accepted, together with its one representation.
#[test]
fn inv003_device_iff_not_ip_ok() {
    let m = mini_project();
    let f = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    let r = rep(nid(0x10_001), PAGE_101, vec![f.id]);
    assert!(apply(&m, &[ins(f), ins(r)]).is_ok());
}

/// A Normal function without a device is rejected.
#[test]
fn inv003_device_iff_not_ip_rejected() {
    let m = mini_project();
    let mut f = function(nid(0x10_000), DEV_101F1, FNDEF_CONTACT, FnRole::Aux);
    f.device = None;
    rejected_by(apply(&m, &[ins(f)]), crate::DEVICE_IFF_NOT_IP);
}

/// An interruption point with a device is rejected (role Aux isolates the rule from EW-INV-002).
#[test]
fn inv003_ip_with_device_rejected() {
    let m = mini_project();
    let mut f = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    f.device = Some(DEV_101F1);
    f.role = FnRole::Aux;
    rejected_by(apply(&m, &[ins(f)]), crate::DEVICE_IFF_NOT_IP);
}

// ---------------------------------------------------------------------------------------------------------
// CI-01

/// A connection between two different CPs of one function is accepted.
#[test]
fn ci01_endpoints_differ_ok() {
    let m = mini_project();
    let c = connection(nid(0x10_000), Some(PAGE_101), cp(FN_101F1, 0), cp(FN_101F1, 2));
    assert!(apply(&m, &[ins(c)]).is_ok());
}

/// A connection with identical endpoints is rejected.
#[test]
fn ci01_endpoints_differ_rejected() {
    let m = mini_project();
    let c = connection(nid(0x10_000), Some(PAGE_101), cp(FN_101F1, 0), cp(FN_101F1, 0));
    rejected_by(apply(&m, &[ins(c)]), crate::ENDPOINTS_DIFFER);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-004

/// A representation drawing two functions of one device is accepted.
#[test]
fn inv004_rep_one_device_ok() {
    let m = mini_project();
    let r = rep(nid(0x10_000), PAGE_102, vec![FN_102F2, FN_102F2_AUX]);
    assert!(apply(&m, &[ins(r)]).is_ok());
}

/// A new interruption-point function may be drawn with a device's function (in one batch with its representation).
#[test]
fn inv004_ip_function_excepted_ok() {
    let m = mini_project();
    let ip = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    let r = rep(nid(0x10_001), PAGE_101, vec![FN_101F1, ip.id]);
    assert!(apply(&m, &[ins(ip), ins(r)]).is_ok());
}

/// A representation drawing functions of two devices is rejected.
#[test]
fn inv004_rep_one_device_rejected() {
    let m = mini_project();
    let r = rep(nid(0x10_000), PAGE_101, vec![FN_101F1, FN_102G1]);
    rejected_by(apply(&m, &[ins(r)]), crate::REP_ONE_DEVICE);
}

/// Moving a drawn function to another device breaks the representation (a neighbour).
#[test]
fn inv004_function_moved_rejected() {
    let m = mini_project();
    let r = rep(nid(0x10_000), PAGE_102, vec![FN_102F2, FN_102F2_AUX]);
    let m = m.apply_history(&[ins(r)], Rev(1)).unwrap();
    let op = upd(&m, FN_102F2_AUX, |f: &mut Function| {
        f.device = Some(DEV_101F1);
        f.role = FnRole::Aux;
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REP_ONE_DEVICE);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-005

fn pin_map_entries(second_symbol_cp: u16) -> Vec<PinMapEntry> {
    [(0, 0), (second_symbol_cp, 1)]
        .into_iter()
        .map(|(symbol_cp, idx)| PinMapEntry {
            symbol_cp,
            function: FN_101F1,
            idx,
            extra: Default::default(),
        })
        .collect()
}

fn pin_map_rep(second_symbol_cp: u16) -> Representation {
    let mut r = rep(nid(0x10_000), PAGE_101, vec![FN_101F1]);
    r.pin_map = KeyedList::from_vec(pin_map_entries(second_symbol_cp)).expect("distinct symbol CPs");
    r
}

/// A pin map with distinct symbol CPs is accepted.
#[test]
fn inv005_pin_map_unique_ok() {
    let m = mini_project();
    assert!(apply(&m, &[ins(pin_map_rep(1))]).is_ok());
}

/// A pin map with a repeated symbol CP cannot be built: `KeyedList` makes the violation unrepresentable
/// (the `pin_map_unique` check stays as a backstop for rows that bypass the constructor).
#[test]
fn inv005_pin_map_unique_rejected() {
    assert!(KeyedList::from_vec(pin_map_entries(0)).is_err());
}

// ---------------------------------------------------------------------------------------------------------
// CI-04

/// The fixture satisfies CI-04 and a connection added together with its junction entry is accepted.
#[test]
fn ci04_junction_sequence_ok() {
    let m = mini_project();
    assert!(m.integrity_check().is_ok());
    let c = nid(0x10_000);
    let ops = [
        ins(connection(c, Some(PAGE_102), at_junction(J5), cp(FN_T3, 0))),
        upd(&m, J5, |j: &mut Junction| j.sequence.push(c)),
    ];
    assert!(apply(&m, &ops).is_ok());
}

/// A connection ending at a junction that does not list it is rejected.
#[test]
fn ci04_junction_sequence_rejected() {
    let m = mini_project();
    let c = connection(nid(0x10_000), Some(PAGE_102), at_junction(J5), cp(FN_T3, 0));
    rejected_by(apply(&m, &[ins(c)]), crate::JUNCTION_SEQUENCE);
}

/// Rewiring a connection away from a junction without updating it is rejected (old junction is a neighbour).
#[test]
fn ci04_rewired_connection_rejected() {
    let m = mini_project();
    let op = upd(&m, CON_W22, |c: &mut Connection| c.a = cp(FN_102G1, 6));
    rejected_by(apply(&m, &[op]), crate::JUNCTION_SEQUENCE);
}

/// A sequence listing a connection twice is rejected.
#[test]
fn ci04_duplicate_entry_rejected() {
    let m = mini_project();
    let op = upd(&m, J5, |j: &mut Junction| {
        j.sequence = vec![CON_J5_IN, CON_W22, CON_W27, CON_W22];
    });
    rejected_by(apply(&m, &[op]), crate::JUNCTION_SEQUENCE);
}

/// A CI-04 violation that is repaired later in the same batch is accepted (ADR-0009 decision 1).
#[test]
fn transient_violation_inside_batch_ok() {
    let m = mini_project();
    let c = nid(0x10_000);
    let ops = [
        ins(connection(c, Some(PAGE_102), at_junction(J5), cp(FN_T3, 0))),
        upd(&m, J5, |j: &mut Junction| j.sequence.push(c)),
    ];
    let m1 = apply(&m, &ops).expect("transient violation is legal");
    assert_eq!(m1.table::<Junction>().row(&J5).unwrap().value().sequence.len(), 4);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-006

/// A conductor of a cable device is accepted.
#[test]
fn inv006_conductor_cable_ok() {
    let m = mini_project();
    assert!(apply(&m, &[ins(conductor(nid(0x10_000), DEV_3W1, "D"))]).is_ok());
}

/// A conductor of a device without the cable aspect is rejected.
#[test]
fn inv006_conductor_cable_rejected() {
    let m = mini_project();
    let c = conductor(nid(0x10_000), DEV_101F1, "D");
    rejected_by(apply(&m, &[ins(c)]), crate::CONDUCTOR_CABLE);
}

/// Removing the cable aspect from a cable that has conductors is rejected.
#[test]
fn inv006_cable_aspect_removed_rejected() {
    let m = mini_project();
    let op = upd(&m, DEV_3W1, |d: &mut Device| d.aspects.cable = None);
    rejected_by(apply(&m, &[op]), crate::CONDUCTOR_CABLE);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-007

/// A terminal on a strip is accepted.
#[test]
fn inv007_terminal_strip_ok() {
    let m = mini_project();
    assert!(apply(&m, &[ins(terminal(nid(0x10_000), DEV_X1031, 4, "4"))]).is_ok());
}

/// A terminal whose strip lacks the strip aspect is rejected.
#[test]
fn inv007_terminal_strip_rejected() {
    let m = mini_project();
    let t = terminal(nid(0x10_000), DEV_101F1, 1, "1");
    rejected_by(apply(&m, &[ins(t)]), crate::TERMINAL_STRIP);
}

/// Removing the strip aspect from a strip that has terminals is rejected.
#[test]
fn inv007_strip_aspect_removed_rejected() {
    let m = mini_project();
    let op = upd(&m, DEV_X1031, |d: &mut Device| d.aspects.strip = None);
    rejected_by(apply(&m, &[op]), crate::TERMINAL_STRIP);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-008

/// A chain of location nodes is accepted.
#[test]
fn inv008_structure_acyclic_ok() {
    let m = mini_project();
    let (a, b) = (nid(0x10_000), nid(0x10_001));
    let ops = [
        ins(structure_node(a, Aspect::Location, "A", Some(LOC))),
        ins(structure_node(b, Aspect::Location, "B", Some(a))),
    ];
    assert!(apply(&m, &ops).is_ok());
}

/// Two nodes that are each other's parent are rejected.
#[test]
fn inv008_structure_acyclic_rejected() {
    let m = mini_project();
    let (a, b) = (nid(0x10_000), nid(0x10_001));
    let ops = [
        ins(structure_node(a, Aspect::Location, "A", Some(b))),
        ins(structure_node(b, Aspect::Location, "B", Some(a))),
    ];
    rejected_by(apply(&m, &ops), crate::STRUCTURE_ACYCLIC);
}

/// A node that is its own parent is rejected.
#[test]
fn inv008_self_parent_rejected() {
    let m = mini_project();
    let op = upd(&m, LOC, |n: &mut StructureNode| n.parent = Some(LOC));
    rejected_by(apply(&m, &[op]), crate::STRUCTURE_ACYCLIC);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-009

/// A device nested under another device is accepted.
#[test]
fn inv009_device_acyclic_ok() {
    let m = mini_project();
    let mut d = device(nid(0x10_000), "Q", 9);
    d.parent = Some(DEV_102F2);
    assert!(apply(&m, &[ins(d)]).is_ok());
}

/// Two devices that are each other's parent are rejected.
#[test]
fn inv009_device_acyclic_rejected() {
    let m = mini_project();
    let ops = [
        upd(&m, DEV_101F1, |d: &mut Device| d.parent = Some(DEV_102G1)),
        upd(&m, DEV_102G1, |d: &mut Device| d.parent = Some(DEV_101F1)),
    ];
    rejected_by(apply(&m, &ops), crate::DEVICE_ACYCLIC);
}

/// A device that is its own parent is rejected.
#[test]
fn inv009_self_parent_rejected() {
    let m = mini_project();
    let op = upd(&m, DEV_101F1, |d: &mut Device| d.parent = Some(DEV_101F1));
    rejected_by(apply(&m, &[op]), crate::DEVICE_ACYCLIC);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-015

/// A terminal whose parent is its own strip, and a child of a terminal's strip, are accepted: both edges
/// of each point the same way.
#[test]
fn inv015_inheritance_acyclic_ok() {
    let m = mini_project();
    let mut t = terminal(nid(0x10_000), DEV_X1031, 5, "5");
    t.parent = Some(DEV_X1031);
    let mut child = device(nid(0x10_001), "Q", 9);
    child.parent = Some(DEV_X1031);
    let m = apply(&m, &[ins(t), ins(child)]).expect("accepted");
    assert!(m.integrity_check().is_ok());
}

/// Review probe 1: terminal B of strip S, and S's parent is B. No parent chain is cyclic (EW-INV-009
/// holds), but S inherits from B and B from S.
#[test]
fn inv015_strip_whose_parent_is_its_terminal_rejected() {
    let m = mini_project();
    let b = terminal(nid(0x10_000), DEV_X1031, 5, "5");
    let m = apply(&m, &[ins(b)]).expect("the terminal alone is valid");
    let op = upd(&m, DEV_X1031, |d: &mut Device| {
        d.parent = Some(nid(0x10_000));
        d.tag.scheme = ew_schema::TagScheme::Child;
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::INHERITANCE_ACYCLIC);
}

/// Review probe 2: A's parent is terminal B, B's strip is S, S's parent is A.
#[test]
fn inv015_three_device_cycle_rejected() {
    let m = mini_project();
    let a = nid::<Device>(0x10_001);
    let mut dev_a = device(a, "K", 9);
    dev_a.parent = Some(nid(0x10_000));
    let b = terminal(nid(0x10_000), DEV_X1031, 5, "5");
    let m = apply(&m, &[ins(b), ins(dev_a)]).expect("valid without the closing edge");
    let op = upd(&m, DEV_X1031, |d: &mut Device| d.parent = Some(a));
    rejected_by(m.apply_history(&[op], Rev(2)), crate::INHERITANCE_ACYCLIC);
}

/// The integrity check of a loaded project rejects an inheritance cycle (it runs every invariant on every
/// record, `Model::from_records`).
#[test]
fn inv015_cycle_rejected_on_load() {
    let (p, mut records, lib) = mini_project_parts();
    records.push(Record::Device(terminal(nid(0x10_000), DEV_X1031, 5, "5")));
    for r in &mut records {
        if let Record::Device(d) = r {
            if d.id == DEV_X1031 {
                d.parent = Some(nid(0x10_000));
            }
        }
    }
    rejected_by(Model::from_records(p, records, lib), crate::INHERITANCE_ACYCLIC);
}

/// A `senses` link that mounts -101F1 on -102F2.
fn mount_101f1_on_102f2() -> Record {
    serde_json::from_value(json!({
        "$k": "device_link", "id": crate::fixture::uid(nid::<Device>(0x15_000)),
        "from": crate::fixture::uid(DEV_101F1), "to": crate::fixture::uid(DEV_102F2), "kind": "senses",
        "at": "retracted",
    }))
    .unwrap()
}

/// The mini project with -101F1 mounted on -102F2, whose parent is `parent`, loaded.
fn mounted_model(parent: Option<Id<Device>>) -> Model {
    let (project, mut records, lib) = mini_project_parts();
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == DEV_102F2
        {
            d.parent = parent;
        }
    }
    records.push(mount_101f1_on_102f2());
    Model::from_records(project, records, lib).expect("a loaded file's mounts are not judged by EW-INV-015")
}

/// A file with a round through a mount (-101F1 mounted on -102F2, a child of -101F1) opens, and edits that do not close
/// it commit, one of a device of the round among them.
#[test]
fn inv015_loaded_round_through_a_mount_ok() {
    let m = mounted_model(Some(DEV_101F1));
    let other = upd(&m, DEV_102G1, |d: &mut Device| d.parent = Some(DEV_102F2));
    assert!(edit(&m, &[other]).is_ok(), "an edit of another device");
    let same = upd(&m, DEV_102F2, |d: &mut Device| {
        d.structure.location = Some(ew_schema::Slot::Node(LOC))
    });
    assert!(
        edit(&m, &[same]).is_ok(),
        "an edit of the actuator that keeps its parent"
    );
}

/// A parent that closes a round through a mount is rejected, and so is the mount that closes one.
#[test]
fn inv015_round_through_a_mount_rejected() {
    let m = mounted_model(None);
    let op = upd(&m, DEV_102F2, |d: &mut Device| d.parent = Some(DEV_101F1));
    rejected_by(edit(&m, &[op]), crate::INHERITANCE_ACYCLIC);

    let m = mini_project();
    let child = upd(&m, DEV_102F2, |d: &mut Device| d.parent = Some(DEV_101F1));
    let m = edit(&m, &[child]).expect("without the mount");
    let Record::DeviceLink(link) = mount_101f1_on_102f2() else {
        panic!("a device link")
    };
    rejected_by(edit(&m, &[ins(link)]), crate::INHERITANCE_ACYCLIC);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-010

/// A plain terminal device is accepted.
#[test]
fn inv010_terminal_aspects_ok() {
    let m = mini_project();
    assert!(apply(&m, &[ins(terminal(nid(0x10_000), DEV_X1031, 5, "5"))]).is_ok());
}

/// A terminal that also has the strip aspect is rejected.
#[test]
fn inv010_terminal_aspects_rejected() {
    let m = mini_project();
    let strip_aspect = m
        .row(&Device::key(DEV_X1031))
        .unwrap()
        .get::<Device>()
        .unwrap()
        .aspects
        .strip
        .clone();
    let mut t = terminal(nid(0x10_000), DEV_X1031, 5, "5");
    t.aspects.strip = strip_aspect;
    rejected_by(apply(&m, &[ins(t)]), crate::EXCLUSIVE_ASPECTS);
}

/// A strip and a cable, each with its single aspect, are accepted.
#[test]
fn inv010_strip_and_cable_alone_ok() {
    let m = mini_project();
    let ops = [
        ins(strip(nid(0x10_000), "X", 2000)),
        ins(cable(nid(0x10_001), "W", 2)),
    ];
    assert!(apply(&m, &ops).is_ok());
}

/// A terminal that also has the cable aspect is rejected.
#[test]
fn inv010_terminal_cable_rejected() {
    let m = mini_project();
    let cable_aspect = m
        .row(&Device::key(DEV_3W1))
        .unwrap()
        .get::<Device>()
        .unwrap()
        .aspects
        .cable
        .clone();
    assert!(cable_aspect.is_some());
    let mut t = terminal(nid(0x10_000), DEV_X1031, 5, "5");
    t.aspects.cable = cable_aspect;
    rejected_by(apply(&m, &[ins(t)]), crate::EXCLUSIVE_ASPECTS);
}

/// A strip that also has the cable aspect is rejected.
#[test]
fn inv010_strip_cable_rejected() {
    let m = mini_project();
    let mut s = strip(nid(0x10_000), "X", 2000);
    s.aspects.cable = cable(nid(0x10_001), "W", 2).aspects.cable;
    assert!(s.aspects.cable.is_some());
    rejected_by(apply(&m, &[ins(s)]), crate::EXCLUSIVE_ASPECTS);
}

/// Adding the strip aspect to the existing cable by an update is rejected.
#[test]
fn inv010_aspect_added_by_update_rejected() {
    let m = mini_project();
    let strip_aspect = m
        .row(&Device::key(DEV_X1031))
        .unwrap()
        .get::<Device>()
        .unwrap()
        .aspects
        .strip
        .clone();
    let op = upd(&m, DEV_3W1, |d: &mut Device| d.aspects.strip = strip_aspect);
    rejected_by(apply(&m, &[op]), crate::EXCLUSIVE_ASPECTS);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-011

/// A child with the parent's aspect is accepted.
#[test]
fn inv011_structure_same_aspect_ok() {
    let m = mini_project();
    let n = structure_node(nid(0x10_000), Aspect::Location, "L2", Some(LOC));
    assert!(apply(&m, &[ins(n)]).is_ok());
}

/// A Function-aspect node under a Location node is rejected.
#[test]
fn inv011_structure_same_aspect_rejected() {
    let m = mini_project();
    let n = structure_node(nid(0x10_000), Aspect::Function, "F2", Some(LOC));
    rejected_by(apply(&m, &[ins(n)]), crate::STRUCTURE_SAME_ASPECT);
}

/// A model with one child (a Function node) under the root `FUNC_P01`, which no record's structure slot names.
fn model_with_function_child() -> (Model, Id<StructureNode>) {
    let m = mini_project();
    let child = nid(0x10_000);
    let n = structure_node(child, Aspect::Function, "P01.1", Some(FUNC_P01));
    (apply(&m, &[ins(n)]).expect("same aspect"), child)
}

/// Changing only a parent's aspect while its child keeps the old one is rejected (the children of a touched node are evaluated).
#[test]
fn inv011_parent_aspect_changed_rejected() {
    let (m, _) = model_with_function_child();
    let op = upd(&m, FUNC_P01, |n: &mut StructureNode| {
        n.aspect = ew_schema::Open::Known(Aspect::Location);
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::STRUCTURE_SAME_ASPECT);
}

/// Changing a parent's aspect together with its children's, in one batch, is accepted.
#[test]
fn inv011_parent_and_children_changed_together_ok() {
    let (m, child) = model_with_function_child();
    let ops = [
        upd(&m, FUNC_P01, |n: &mut StructureNode| {
            n.aspect = ew_schema::Open::Known(Aspect::Location);
        }),
        upd(&m, child, |n: &mut StructureNode| {
            n.aspect = ew_schema::Open::Known(Aspect::Location);
        }),
    ];
    assert!(m.apply_history(&ops, Rev(2)).is_ok());
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-012

/// A stored MultiLine page is accepted.
#[test]
fn inv012_no_stored_report_page_ok() {
    let m = mini_project();
    let p = page(nid(0x10_000), Some(SEC1), 103, "New page");
    assert!(apply(&m, &[ins(p)]).is_ok());
}

/// A stored Report page is rejected.
#[test]
fn inv012_no_stored_report_page_rejected() {
    let m = mini_project();
    let mut p = page(nid(0x10_000), Some(SEC1), 103, "Report");
    p.kind = PageType::Report;
    rejected_by(apply(&m, &[ins(p)]), crate::NO_STORED_REPORT_PAGE);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-013

/// A function and a representation, a new interruption point drawn once, in one batch.
fn new_ip_with_rep(function: u128, representation: u128) -> [Op; 2] {
    let f = ip_function(nid(function), "L-9", IpDirection::Source);
    let r = rep(nid(representation), PAGE_101, vec![f.id]);
    [ins(f), ins(r)]
}

/// A new interruption point with its one representation, created in one batch, is accepted.
#[test]
fn inv013_ip_with_one_rep_ok() {
    let m = mini_project();
    assert!(apply(&m, &new_ip_with_rep(0x10_000, 0x10_001)).is_ok());
}

/// A new interruption point without any representation is rejected.
#[test]
fn inv013_ip_without_rep_rejected() {
    let m = mini_project();
    let f = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    rejected_by(apply(&m, &[ins(f)]), crate::IP_ONE_REPRESENTATION);
}

/// A second representation of an interruption point is rejected.
#[test]
fn inv013_second_rep_rejected() {
    let m = mini_project();
    let r = rep(nid(0x10_000), PAGE_102, vec![FN_IP_101]);
    rejected_by(apply(&m, &[ins(r)]), crate::IP_ONE_REPRESENTATION);
}

/// Removing the only representation of an interruption point, without the function, is rejected.
#[test]
fn inv013_rep_removed_without_function_rejected() {
    let m = mini_project();
    let op = Op::delete(m.row(&Representation::key(REP_IP_101)).unwrap());
    rejected_by(apply(&m, &[op]), crate::IP_ONE_REPRESENTATION);
}

/// Repointing a representation to another interruption point leaves the old one bare and the new one drawn twice.
#[test]
fn inv013_rep_repointed_rejected() {
    let x = nid(0x10_000);
    let m = apply(&mini_project(), &new_ip_with_rep(0x10_000, 0x10_001)).unwrap();
    let op = upd(&m, REP_IP_101, |r: &mut Representation| r.functions = vec![x]);
    rejected_by(m.apply_history(&[op], Rev(2)), crate::IP_ONE_REPRESENTATION);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-014

/// A report block of the built-in kind `toc`; page-oriented unless it is embedded on `embedded`.
fn report_block(n: u128, first_folio: Option<u32>, embedded: Option<Id<ew_schema::Page>>) -> ReportBlock {
    let mut v = json!({
        "id": Uuid::from_u128(n).to_string(),
        "source": {"kind": "toc"},
        "form": FORM.as_uuid().to_string(),
    });
    if let Some(folio) = first_folio {
        v["first_folio"] = json!(folio);
    }
    if let Some(page) = embedded {
        v["embedded"] = json!({"page": page.as_uuid().to_string(), "rect": [[0, 0], [1000, 1000]]});
    }
    serde_json::from_value(v).expect("a valid report block")
}

/// A page-oriented report block with a first folio is accepted.
#[test]
fn inv014_report_block_folio_ok() {
    let m = mini_project();
    let b = report_block(0x10_000, Some(907), None);
    assert!(apply(&m, &[ins(b)]).is_ok());
}

/// An embedded report block needs no first folio.
#[test]
fn inv014_embedded_without_folio_ok() {
    let m = mini_project();
    let b = report_block(0x10_000, None, Some(PAGE_101));
    assert!(b.embedded.is_some() && b.first_folio.is_none());
    assert!(apply(&m, &[ins(b)]).is_ok());
}

/// A page-oriented report block without a first folio is rejected.
#[test]
fn inv014_report_block_folio_rejected() {
    let m = mini_project();
    let b = report_block(0x10_000, None, None);
    rejected_by(apply(&m, &[ins(b)]), crate::REPORT_BLOCK_FOLIO);
}

/// A legend list (`layout_page`) needs no first folio: its pages are numbered after its layout page. Taking its layout
/// page off leaves a page-oriented block without one, which is rejected.
#[test]
fn inv014_legend_list_without_folio_ok_and_its_layout_page_removed_rejected() {
    let m = mini_project();
    let mut b = report_block(0x10_000, None, None);
    b.layout_page = Some(PAGE_102);
    let id = b.id;
    let m = apply(&m, &[ins(b)]).expect("a legend list without a first folio");
    let op = upd(&m, id, |b: &mut ReportBlock| b.layout_page = None);
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REPORT_BLOCK_FOLIO);
}

/// Making an embedded block without a folio page-oriented (`embedded` removed) is rejected.
#[test]
fn inv014_embedded_removed_rejected() {
    let m = mini_project();
    let b = report_block(0x10_000, None, Some(PAGE_101));
    let id = b.id;
    let m = m.apply_history(&[ins(b)], Rev(1)).unwrap();
    let op = upd(&m, id, |b: &mut ReportBlock| b.embedded = None);
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REPORT_BLOCK_FOLIO);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-016 … EW-INV-019: revisions

fn revision(n: u128, label: &str, state: RevisionState) -> Revision {
    Revision {
        id: nid(n),
        v: 1,
        label: ew_mltext::Ident::from_input(label).expect("a label"),
        date: None,
        author: None,
        checker: None,
        description: ew_mltext::MlText::default(),
        state,
        page_notes: Vec::new(),
        withdraws: None,
        source_ref: None,
        reason: ew_mltext::MlText::default(),
        release: None,
        sign_off: None,
        extra: Default::default(),
    }
}

fn note(page: Id<ew_schema::Page>) -> PageNote {
    PageNote {
        page,
        description: ew_mltext::MlText::default(),
        extra: Default::default(),
    }
}

/// A history of two revisions: V1.0 released (historic), V2.0 open.
fn with_history() -> Model {
    let m = mini_project();
    let v1 = revision(0x60_001, "V1.0", RevisionState::Released);
    let v2 = revision(0x60_002, "V2.0", RevisionState::Open);
    m.apply_history(&[ins(v1), ins(v2)], Rev(1))
        .expect("the history is valid")
}

/// One open revision among released and withdrawn ones is accepted.
#[test]
fn inv016_one_open_revision_ok() {
    let m = with_history();
    let w = revision(0x60_003, "V1.0", RevisionState::Withdrawn);
    assert!(m.apply_history(&[ins(w)], Rev(2)).is_ok());
}

/// A second open revision is rejected.
#[test]
fn inv016_second_open_revision_rejected() {
    let m = with_history();
    let v3 = revision(0x60_003, "V3.0", RevisionState::Open);
    rejected_by(m.apply_history(&[ins(v3)], Rev(2)), crate::ONE_OPEN_REVISION);
}

/// Reopening a released revision while another is open is rejected.
#[test]
fn inv016_reopened_revision_rejected() {
    let m = with_history();
    let op = upd(&m, nid(0x60_001), |r: &mut Revision| {
        r.state = RevisionState::Open
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::ONE_OPEN_REVISION);
}

/// Distinct labels are accepted, and a withdrawal record may repeat the label of the revision it withdraws.
#[test]
fn inv017_revision_label_unique_ok() {
    let m = with_history();
    let w = revision(0x60_003, "V2.0", RevisionState::Withdrawn);
    assert!(m.apply_history(&[ins(w)], Rev(2)).is_ok());
}

/// A second revision with an existing label is rejected.
#[test]
fn inv017_duplicate_label_rejected() {
    let m = with_history();
    let twin = revision(0x60_003, "V1.0", RevisionState::Released);
    rejected_by(
        m.apply_history(&[ins(twin)], Rev(2)),
        crate::REVISION_LABEL_UNIQUE,
    );
}

/// Relabelling the open revision to a released revision's label is rejected.
#[test]
fn inv017_relabel_rejected() {
    let m = with_history();
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.label = ew_mltext::Ident::from_input("V1.0").unwrap();
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REVISION_LABEL_UNIQUE);
}

/// Author and checker of different roles, or either unset, are accepted.
#[test]
fn inv018_revision_four_eyes_ok() {
    let m = with_history();
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.author = Some(ew_schema::PartyRole::Engineer);
        r.checker = Some(ew_schema::PartyRole::Checker);
    });
    let m = m.apply_history(&[op], Rev(2)).expect("author and checker differ");
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| r.author = None);
    assert!(m.apply_history(&[op], Rev(3)).is_ok());
}

/// The same party as author and checker is rejected (D-34, FR-REV-005).
#[test]
fn inv018_author_is_checker_rejected() {
    let m = with_history();
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.author = Some(ew_schema::PartyRole::Engineer);
        r.checker = Some(ew_schema::PartyRole::Engineer);
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REVISION_FOUR_EYES);
}

/// Notes on two pages are accepted, also for a page that does not exist (a page note is not a link).
#[test]
fn inv019_page_notes_unique_ok() {
    let m = with_history();
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.page_notes = vec![note(PAGE_101), note(PAGE_102), note(nid(0x60_0ff))];
    });
    assert!(m.apply_history(&[op], Rev(2)).is_ok());
}

/// Two notes on one page are rejected.
#[test]
fn inv019_two_notes_on_one_page_rejected() {
    let m = with_history();
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.page_notes = vec![note(PAGE_101), note(PAGE_102), note(PAGE_101)];
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REVISION_PAGE_NOTE_UNIQUE);
}

/// A released revision may be removed (the undo of its creation needs a delete), and the open revision may
/// become Released (the release command, later).
#[test]
fn inv020_released_revision_delete_ok() {
    let m = with_history();
    let op = Op::delete(m.row(&Revision::key(nid(0x60_001))).expect("V1.0"));
    let m = m
        .apply_history(&[op], Rev(2))
        .expect("a released revision is removed");
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.state = RevisionState::Released;
    });
    assert!(m.apply_history(&[op], Rev(3)).is_ok());
}

/// An update of a released revision is rejected: a member, or its state (a withdrawal is a new record), and
/// so is an update of a withdrawal record.
#[test]
fn inv020_released_revision_update_rejected() {
    let m = with_history();
    let op = upd(&m, nid(0x60_001), |r: &mut Revision| {
        r.description = ew_mltext::MlText::neutral("rewritten");
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REVISION_IMMUTABLE);
    let op = upd(&m, nid(0x60_001), |r: &mut Revision| {
        r.state = RevisionState::Withdrawn;
    });
    rejected_by(m.apply_history(&[op], Rev(2)), crate::REVISION_IMMUTABLE);
    let w = revision(0x60_003, "V1.0", RevisionState::Withdrawn);
    let m = m.apply_history(&[ins(w)], Rev(2)).expect("a withdrawal record");
    let op = upd(&m, nid(0x60_003), |r: &mut Revision| {
        r.label = ew_mltext::Ident::from_input("V0.1").unwrap();
    });
    rejected_by(m.apply_history(&[op], Rev(3)), crate::REVISION_IMMUTABLE);
}

/// Deleting a page that a revision notes leaves the note (history), and the integrity check of a loaded
/// project with two open revisions rejects it.
#[test]
fn inv016_two_open_revisions_rejected_on_load() {
    let m = with_history();
    let op = upd(&m, nid(0x60_002), |r: &mut Revision| {
        r.page_notes = vec![note(PAGE_101)]
    });
    let m = m.apply_history(&[op], Rev(2)).unwrap();
    let plan = m.delete_plan(&ew_schema::Page::key(PAGE_101)).expect("a plan");
    let after = m
        .apply_history(&plan, Rev(3))
        .expect("the page goes, the note stays");
    let kept = after.revisions.get(&nid(0x60_002)).unwrap();
    assert_eq!(kept.page_notes.len(), 1);

    let (project, mut records, lib) = mini_project_parts();
    records.push(Record::Revision(revision(0x60_001, "V1.0", RevisionState::Open)));
    records.push(Record::Revision(revision(0x60_002, "V2.0", RevisionState::Open)));
    rejected_by(
        Model::from_records(project, records, lib),
        crate::ONE_OPEN_REVISION,
    );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-022 and EW-INV-023 (ADR-0009 amendment 8)

/// A graphic and a structure box on an existing page are accepted.
#[test]
fn inv022_items_and_boxes_on_their_page_ok() {
    let m = mini_project();
    let ops = [
        ins(crate::fixture::graphic_line(nid(0x43_000), PAGE_101)),
        ins(crate::fixture::structure_box(
            nid(0x44_000),
            PAGE_101,
            Some(LOC),
            None,
        )),
    ];
    assert!(edit(&m, &ops).is_ok());
}

/// A page item or a structure box on a page that does not exist is rejected, through the page link of EW-INV-001.
#[test]
fn inv022_item_on_missing_page_rejected() {
    let m = mini_project();
    rejected_by(
        edit(&m, &[ins(crate::fixture::graphic_line(nid(0x43_000), nid(0x39)))]),
        crate::REFS_RESOLVE,
    );
    rejected_by(
        edit(
            &m,
            &[ins(crate::fixture::structure_box(
                nid(0x44_000),
                nid(0x39),
                None,
                None,
            ))],
        ),
        crate::REFS_RESOLVE,
    );
}

/// A wire marker listing connections of its own page is accepted.
#[test]
fn inv023_marker_on_its_page_ok() {
    let m = mini_project();
    let marker = crate::fixture::wire_marker(nid(0x43_000), PAGE_102, vec![CON_W22, CON_W27]);
    assert!(edit(&m, &[ins(marker)]).is_ok());
}

/// A wire marker listing a connection that does not exist is rejected, by EW-INV-001's edit half of a load-tolerant
/// link.
#[test]
fn inv023_missing_connection_rejected() {
    let m = mini_project();
    let marker = crate::fixture::wire_marker(nid(0x43_000), PAGE_102, vec![CON_W22, nid(0x4ff)]);
    rejected_by(edit(&m, &[ins(marker)]), crate::REFS_RESOLVE);
}

/// A wire marker listing a connection of another page is rejected.
#[test]
fn inv023_connection_on_another_page_rejected() {
    let m = mini_project();
    let marker = crate::fixture::wire_marker(nid(0x43_000), PAGE_101, vec![CON_W22]);
    rejected_by(edit(&m, &[ins(marker)]), crate::MARKER_CONNECTIONS);
}

/// A connection moved to another page while a marker lists it is rejected.
#[test]
fn inv023_connection_moved_off_its_page_rejected() {
    let m = mini_project();
    let marker = crate::fixture::wire_marker(nid(0x43_000), PAGE_102, vec![CON_W22]);
    let m = edit(&m, &[ins(marker)]).expect("a marker");
    let op = upd(&m, CON_W22, |c: &mut Connection| c.page = Some(PAGE_101));
    rejected_by(edit(&m, &[op]), crate::MARKER_CONNECTIONS);
}

/// A project whose wire marker lists a deleted connection and one of another page (an older build kept the record
/// verbatim) loads: the integrity check does not judge the list (a load finding reports it); an edit that keeps the
/// stale entries and one that drops them both commit, and so do their undo and redo.
#[test]
fn inv023_stale_list_loads_and_edits_keep_it_ok() {
    let mut records: Vec<Record> = Vec::new();
    let base = mini_project();
    let marker = crate::fixture::wire_marker(nid(0x43_000), PAGE_102, vec![CON_W22, nid(0x4ff), CON_W11A_ID]);
    records.push(Record::PageItem(marker.clone()));
    let m = reload_with(&base, records);
    let moved = upd(&m, marker.id, |i: &mut ew_schema::PageItem| {
        if let ew_schema::PageItemKind::WireMarker(w) = &mut i.kind {
            w.at = ew_units::Pt2::new(ew_units::Nm(0), ew_units::Nm(0));
        }
    });
    let m1 = edit(&m, std::slice::from_ref(&moved)).expect("an edit that keeps the stale entries");
    let undone = m1
        .apply_history(&invert_batch(&[moved]), m1.rev().next())
        .expect("undo");
    assert!(undone.content_eq(&m));
    let cleaned = upd(&m, marker.id, |i: &mut ew_schema::PageItem| {
        if let ew_schema::PageItemKind::WireMarker(w) = &mut i.kind {
            w.connections = vec![CON_W22];
        }
    });
    let m2 = edit(&m, std::slice::from_ref(&cleaned)).expect("an edit that writes a clean list");
    assert!(
        m2.apply_history(&invert_batch(&[cleaned]), m2.rev().next())
            .is_ok(),
        "undo restores the stale list"
    );
}

/// An edit that adds a stale entry to a list is rejected, also when the list held stale entries already.
#[test]
fn inv023_added_stale_entry_rejected() {
    let base = mini_project();
    let marker = crate::fixture::wire_marker(nid(0x43_000), PAGE_102, vec![CON_W22, nid(0x4ff)]);
    let m = reload_with(&base, vec![Record::PageItem(marker.clone())]);
    let op = upd(&m, marker.id, |i: &mut ew_schema::PageItem| {
        if let ew_schema::PageItemKind::WireMarker(w) = &mut i.kind {
            w.connections.push(nid(0x4fe));
        }
    });
    rejected_by(edit(&m, &[op]), crate::REFS_RESOLVE);
}

/// The ID of `CON_W11A`, a connection of page 101.
const CON_W11A_ID: Id<Connection> = crate::fixture::CON_W11A;

/// The mini project plus `extra` records, loaded through `Model::from_records` (the integrity check of an
/// open).
fn reload_with(_base: &Model, extra: Vec<Record>) -> Model {
    let (project, mut records, lib) = crate::fixture::mini_project_parts();
    records.extend(extra);
    Model::from_records(project, records, lib).expect("a stale list is not an integrity violation")
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-024 (ADR-0009 amendment 9)

/// A FnDef copy with two CPs of `discipline`.
fn fluid_fndef(def: Id<FnDef>, discipline: ew_schema::Discipline) -> LibCopy<FnDef> {
    let mut copy = crate::fixture::fndef(def, &["1", "2"]);
    let cps = copy
        .item
        .cps
        .iter()
        .cloned()
        .map(|mut c| {
            c.discipline = discipline.clone();
            c
        })
        .collect();
    copy.item.cps = KeyedList::from_vec(cps).expect("distinct CP indexes");
    copy
}

const PNEU: u128 = 0x24_000;
const HYD: u128 = 0x24_001;
const FQ1: u128 = 0x24_201;
const FQ2: u128 = 0x24_202;
const FH: u128 = 0x24_203;

/// The mini project with two pneumatic valves and a hydraulic one: their FnDefs, devices and functions.
fn with_fluid_ports() -> Model {
    let m = mini_project();
    let mut ops = vec![
        ins(fluid_fndef(nid(PNEU), ew_schema::Discipline::Pneumatic)),
        ins(fluid_fndef(nid(HYD), ew_schema::Discipline::Hydraulic)),
    ];
    for (dev, f, def, counter) in [
        (0x24_101, FQ1, PNEU, 1),
        (0x24_102, FQ2, PNEU, 2),
        (0x24_103, FH, HYD, 3),
    ] {
        ops.push(ins(device(nid(dev), "Q", counter)));
        ops.push(ins(function(nid(f), nid(dev), nid(def), FnRole::Main)));
    }
    edit(&m, &ops).expect("the valves")
}

fn fluid(id: u128, a: ew_schema::Endpoint, b: ew_schema::Endpoint) -> Connection {
    let mut c = connection(nid(id), Some(PAGE_102), a, b);
    c.kind = ew_schema::ConnectionKind::Fluid(Box::default());
    c
}

/// A project loaded with the FnDef copy of a valve dropped as damaged, a fluid line at that valve's port: an
/// edit that embeds another copy (the update of a second damaged copy from its library) touches a copy, so EW-INV-024
/// judges every line; the port whose definition is gone is not judged, so the edit is no misfit. Before the fix the
/// port was "no fluid port" and every such update was refused.
#[test]
fn inv024_a_port_without_its_definition_is_not_judged() {
    let (project, mut records, mut lib) = mini_project_parts();
    lib.push(LibDocument::Fndef(fluid_fndef(
        nid(HYD),
        ew_schema::Discipline::Hydraulic,
    )));
    for (dev, f, counter) in [(0x24_101, FQ1, 1), (0x24_102, FQ2, 2)] {
        records.push(Record::Device(device(nid(dev), "Q", counter)));
        records.push(Record::Function(function(
            nid(f),
            nid(dev),
            nid(PNEU),
            FnRole::Main,
        )));
    }
    records.push(Record::Connection(fluid(
        0x24_401,
        cp(nid(FQ1), 0),
        cp(nid(FQ2), 0),
    )));
    let dropped: std::collections::BTreeSet<AnyKey> =
        [(ew_schema::Kind::Fndef, nid::<FnDef>(PNEU).cast())].into();
    let loaded =
        Model::from_records_missing(project, records, lib, &dropped).expect("the dropped copy is tolerated");
    let other = fluid_fndef(nid(0x24_002), ew_schema::Discipline::Pneumatic);
    edit(&loaded, &[ins(other)]).expect("embedding another copy is no misfit");
}

/// A fluid line between two pneumatic ports and a pilot line between them are accepted.
#[test]
fn inv024_fluid_line_between_fluid_ports_ok() {
    let m = with_fluid_ports();
    let mut pilot = fluid(0x24_301, cp(nid(FQ1), 1), cp(nid(FQ2), 1));
    if let ew_schema::ConnectionKind::Fluid(f) = &mut pilot.kind {
        f.line_kind = ew_schema::LineKind::Pilot;
    }
    let ops = [ins(fluid(0x24_300, cp(nid(FQ1), 0), cp(nid(FQ2), 0))), ins(pilot)];
    assert!(edit(&m, &ops).is_ok());
}

/// A fluid line from a pneumatic port to an electrical CP is rejected.
#[test]
fn inv024_fluid_line_to_an_electrical_cp_rejected() {
    let m = with_fluid_ports();
    let line = fluid(0x24_300, cp(nid(FQ1), 0), cp(FN_101F1, 0));
    rejected_by(edit(&m, &[ins(line)]), crate::FLUID_LINES);
}

/// A wire to a fluid port is rejected; an overview connection to it is accepted.
#[test]
fn inv024_wire_to_a_fluid_port_rejected() {
    let m = with_fluid_ports();
    let wire = connection(nid(0x24_300), Some(PAGE_102), cp(FN_101F1, 0), cp(nid(FQ1), 0));
    rejected_by(edit(&m, &[ins(wire.clone())]), crate::FLUID_LINES);
    let mut overview = wire;
    overview.kind = ew_schema::ConnectionKind::Overview;
    assert!(edit(&m, &[ins(overview)]).is_ok());
}

/// A fluid line from a hydraulic port to a pneumatic one is rejected.
#[test]
fn inv024_hydraulic_to_pneumatic_rejected() {
    let m = with_fluid_ports();
    let line = fluid(0x24_300, cp(nid(FQ1), 0), cp(nid(FH), 0));
    rejected_by(edit(&m, &[ins(line)]), crate::FLUID_LINES);
}

/// A junction that joins a fluid line and a wire is rejected, in one batch and when the wire comes later; a
/// junction of two fluid lines is accepted.
#[test]
fn inv024_junction_with_a_wire_and_a_fluid_line_rejected() {
    let m = with_fluid_ports();
    let j = nid::<Junction>(0x24_400);
    let line = fluid(0x24_300, cp(nid(FQ1), 0), at_junction(j));
    let wire = connection(nid(0x24_301), Some(PAGE_102), cp(FN_101F1, 0), at_junction(j));
    let both = crate::fixture::junction(j, PAGE_102, vec![line.id, wire.id]);
    rejected_by(
        edit(&m, &[ins(both), ins(line.clone()), ins(wire.clone())]),
        crate::FLUID_LINES,
    );
    let line2 = fluid(0x24_302, cp(nid(FQ2), 0), at_junction(j));
    let fluid_only = crate::fixture::junction(j, PAGE_102, vec![line.id, line2.id]);
    let m = edit(&m, &[ins(fluid_only), ins(line.clone()), ins(line2.clone())]).expect("fluid lines");
    let seq = upd(&m, j, |x: &mut Junction| {
        x.sequence = vec![line.id, line2.id, wire.id]
    });
    rejected_by(edit(&m, &[seq, ins(wire)]), crate::FLUID_LINES);
}

/// The media are collected across any number of junctions: hydraulic to pneumatic through three junctions in
/// series is rejected; pneumatic to pneumatic through them is accepted.
#[test]
fn inv024_media_across_three_junctions_in_series() {
    let m = with_fluid_ports();
    let j: Vec<Id<Junction>> = (0..3).map(|n| nid::<Junction>(0x24_410 + n)).collect();
    let chain = |far: u128| {
        let lines = [
            fluid(0x24_310, cp(nid(FQ1), 0), at_junction(j[0])),
            fluid(0x24_311, at_junction(j[0]), at_junction(j[1])),
            fluid(0x24_312, at_junction(j[1]), at_junction(j[2])),
            fluid(0x24_313, at_junction(j[2]), cp(nid(far), 0)),
        ];
        let mut ops: Vec<_> = (0..3)
            .map(|n| {
                ins(crate::fixture::junction(
                    j[n],
                    PAGE_102,
                    vec![lines[n].id, lines[n + 1].id],
                ))
            })
            .collect();
        ops.extend(lines.into_iter().map(ins));
        ops
    };
    rejected_by(edit(&m, &chain(FH)), crate::FLUID_LINES);
    assert!(edit(&m, &chain(FQ2)).is_ok());
}

/// The walk over a ring of three junctions ends: hydraulic to pneumatic across the ring is rejected;
/// pneumatic to pneumatic across it is accepted.
#[test]
fn inv024_media_across_a_ring_of_three_junctions() {
    let m = with_fluid_ports();
    let j: Vec<Id<Junction>> = (0..3).map(|n| nid::<Junction>(0x24_420 + n)).collect();
    let ring = |far: u128| {
        let lines = [
            fluid(0x24_320, cp(nid(FQ1), 0), at_junction(j[0])),
            fluid(0x24_321, at_junction(j[0]), at_junction(j[1])),
            fluid(0x24_322, at_junction(j[1]), at_junction(j[2])),
            fluid(0x24_323, at_junction(j[2]), at_junction(j[0])),
            fluid(0x24_324, at_junction(j[1]), cp(nid(far), 0)),
        ];
        let sequences = [
            vec![lines[0].id, lines[1].id, lines[3].id],
            vec![lines[1].id, lines[2].id, lines[4].id],
            vec![lines[2].id, lines[3].id],
        ];
        let mut ops: Vec<_> = sequences
            .into_iter()
            .enumerate()
            .map(|(n, seq)| ins(crate::fixture::junction(j[n], PAGE_102, seq)))
            .collect();
        ops.extend(lines.into_iter().map(ins));
        ops
    };
    rejected_by(edit(&m, &ring(FH)), crate::FLUID_LINES);
    assert!(edit(&m, &ring(FQ2)).is_ok());
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-025 (ADR-0009 amendment 10)

/// The mini project, loaded with -101F1 under `parent` and a link -101F1 drives -102F2.
fn drives_model(parent: Id<Device>) -> Model {
    let (project, mut records, lib) = mini_project_parts();
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == DEV_101F1
        {
            d.parent = Some(parent);
        }
    }
    records.push(
        serde_json::from_value(json!({
            "$k": "device_link", "id": crate::fixture::uid(nid::<Device>(0x25_000)),
            "from": crate::fixture::uid(DEV_101F1), "to": crate::fixture::uid(DEV_102F2), "kind": "drives",
        }))
        .unwrap(),
    );
    Model::from_records(project, records, lib).expect("a loaded file is not judged by EW-INV-025")
}

/// A file an older build wrote, whose valve drives the terminal that holds it, loads; an edit of another device, and
/// one of the valve that keeps the link, commit.
#[test]
fn inv025_loaded_violation_does_not_block_other_edits_ok() {
    let m = drives_model(DEV_102F2);
    let other = upd(&m, DEV_102G1, |d: &mut Device| d.parent = Some(DEV_102F2));
    assert!(edit(&m, &[other]).is_ok(), "an edit of another device");
    let valve = upd(&m, DEV_101F1, |d: &mut Device| d.parent = Some(DEV_102F2));
    assert!(
        edit(&m, &[valve]).is_ok(),
        "an edit of the valve that keeps the link"
    );
}

/// Moving the module that holds a valve under the device the valve drives is rejected: the move makes the target an
/// ancestor of the valve, though the batch touches neither the link nor the valve.
#[test]
fn inv025_move_under_the_driven_device_rejected() {
    let m = drives_model(DEV_102G1);
    let op = upd(&m, DEV_102G1, |d: &mut Device| d.parent = Some(DEV_102F2));
    rejected_by(edit(&m, &[op]), crate::DRIVES_TARGET);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-026

#[test]
fn inv026_section_structure_aspect_ok() {
    let m = mini_project();
    let op = upd(&m, SEC1, |s: &mut ew_schema::Section| {
        s.structure.function = Some(ew_schema::Slot::Node(FUNC_P01));
        s.structure.location = Some(ew_schema::Slot::Node(LOC));
    });
    assert!(edit(&m, &[op]).is_ok());
}

#[test]
fn inv026_section_structure_aspect_rejected() {
    let m = mini_project();
    let op = upd(&m, SEC1, |s: &mut ew_schema::Section| {
        s.structure.function = Some(ew_schema::Slot::Node(LOC));
    });
    rejected_by(edit(&m, &[op]), crate::SECTION_STRUCTURE_ASPECT);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-027

/// -101F1's part uses: `copies` with the added-part numbers beside them.
fn uses(copies: &[(Id<Part>, Option<u16>)]) -> Vec<ew_schema::PartUse> {
    copies
        .iter()
        .map(|(c, added)| ew_schema::PartUse {
            part: ew_schema::PartRef::new(*c),
            qty: ew_units::Dec3::ONE,
            added: *added,
            extra: ew_schema::Extra::new(),
        })
        .collect()
}

/// A second use of one copy with a number, and a use of another copy without one, stand beside the own part.
#[test]
fn inv027_uses_of_one_copy_apart_by_number_ok() {
    use crate::fixture::{PART_MCB, PART_PSU};
    let m = mini_project();
    let op = upd(&m, DEV_101F1, |d: &mut Device| {
        d.parts = uses(&[(PART_MCB, None), (PART_MCB, Some(1)), (PART_PSU, None)]);
    });
    assert!(edit(&m, &[op]).is_ok());
}

#[test]
fn inv027_two_uses_of_one_copy_without_a_number_rejected() {
    let m = mini_project();
    let op = upd(&m, DEV_101F1, |d: &mut Device| {
        d.parts = uses(&[(crate::fixture::PART_MCB, None), (crate::fixture::PART_MCB, None)]);
    });
    rejected_by(edit(&m, &[op]), crate::PART_USES_APART);
}

#[test]
fn inv027_one_number_twice_rejected() {
    use crate::fixture::{PART_MCB, PART_PSU};
    let m = mini_project();
    let op = upd(&m, DEV_101F1, |d: &mut Device| {
        d.parts = uses(&[(PART_MCB, None), (PART_MCB, Some(1)), (PART_PSU, Some(1))]);
    });
    rejected_by(edit(&m, &[op]), crate::PART_USES_APART);
}

/// A file an older build wrote with two uses of one copy without a number loads: the step on open numbers them.
#[test]
fn inv027_a_loaded_file_is_not_judged() {
    let (project, mut records, lib) = mini_project_parts();
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == DEV_101F1
        {
            d.parts = uses(&[(crate::fixture::PART_MCB, None), (crate::fixture::PART_MCB, None)]);
        }
    }
    assert!(Model::from_records(project, records, lib).is_ok());
}
