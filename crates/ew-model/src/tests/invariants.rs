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

type Path = fn(&Model, &[Op]) -> Result<Model, ModelError>;

/// A rule on a model: the batches it lets pass and those it refuses, each named.
struct On<'a>(&'a Model, Path, &'a str);

/// The rule `rule` on `m`, its batches applied by [`apply`] or by [`edit`].
fn on<'a>(m: &'a Model, path: Path, rule: &'a str) -> On<'a> {
    On(m, path, rule)
}

impl On<'_> {
    fn takes(self, name: &str, ops: impl AsRef<[Op]>) -> Self {
        if let Err(e) = self.1(self.0, ops.as_ref()) {
            panic!("{name}: refused: {e:?}");
        }
        self
    }

    fn refuses(self, name: &str, ops: impl AsRef<[Op]>) -> Self {
        match self.1(self.0, ops.as_ref()) {
            Err(ModelError::Invariant { id, .. }) if id == self.2 => self,
            Err(e) => panic!("{name}: expected {}, got {e:?}", self.2),
            Ok(_) => panic!("{name}: expected {}, but the batch was taken", self.2),
        }
    }
}

/// A batch on the history path, which undo and redo take.
fn apply(m: &Model, ops: &[Op]) -> Result<Model, ModelError> {
    m.apply_history(ops, m.rev().next())
}

/// A batch on the edit path (`apply_with`, as every command commits), with no prevent hook.
fn edit(m: &Model, ops: &[Op]) -> Result<Model, ModelError> {
    m.apply_with(ops, m.rev().next(), &ApplyOptions::default())
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-001

/// A reference names a record that exists, and a record that goes takes along what hangs on it.
#[test]
fn inv001_refs_resolve() {
    let m = mini_project();
    let aux = |def| ins(function(nid(0x10_000), DEV_101F1, def, FnRole::Aux));
    on(&m, apply, crate::REFS_RESOLVE)
        .takes(
            "a function whose device and definition exist",
            [aux(FNDEF_CONTACT)],
        )
        .refuses("a function of a missing definition", [aux(nid(0x10_001))])
        .refuses(
            "a cable removed while its conductors stay",
            [Op::delete(m.row(&Device::key(DEV_3W1)).unwrap())],
        );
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

#[test]
fn inv002_one_main_function() {
    let m = mini_project();
    assert!(m.integrity_check().is_ok());
    let of_101f1 = |role| vec![ins(function(nid(0x10_000), DEV_101F1, FNDEF_CONTACT, role))];
    let new = nid(0x10_000);
    on(&m, apply, crate::ONE_MAIN_FUNCTION)
        .takes("an auxiliary function beside the main one", of_101f1(FnRole::Aux))
        .takes("a device without functions", [ins(device(new, "Q", 9))])
        .refuses("a second main function", of_101f1(FnRole::Main))
        .refuses(
            "the main function moved away, its old device left without one",
            [
                ins(device(new, "Q", 9)),
                upd(&m, FN_102F2, |f: &mut Function| f.device = Some(new)),
            ],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-003

/// The accepted side, an interruption point without a device, is the first row of `inv013_ip_one_representation`.
#[test]
fn inv003_device_iff_not_ip() {
    let m = mini_project();
    let mut bare = function(nid(0x10_000), DEV_101F1, FNDEF_CONTACT, FnRole::Aux);
    bare.device = None;
    // the role Aux keeps EW-INV-002 out of it
    let mut ip = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    ip.device = Some(DEV_101F1);
    ip.role = FnRole::Aux;
    on(&m, apply, crate::DEVICE_IFF_NOT_IP)
        .refuses("a normal function without a device", [ins(bare)])
        .refuses("an interruption point with a device", [ins(ip)]);
}

// ---------------------------------------------------------------------------------------------------------
// CI-01

#[test]
fn ci01_endpoints_differ() {
    let m = mini_project();
    let to = |idx| {
        vec![ins(connection(
            nid(0x10_000),
            Some(PAGE_101),
            cp(FN_101F1, 0),
            cp(FN_101F1, idx),
        ))]
    };
    on(&m, apply, crate::ENDPOINTS_DIFFER)
        .takes("two points of one function", to(2))
        .refuses("one point twice", to(0));
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-004

#[test]
fn inv004_rep_one_device() {
    let m = mini_project();
    let ip = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    let drawn = |functions| ins(rep(nid(0x10_001), PAGE_102, functions));
    let pair = drawn(vec![FN_102F2, FN_102F2_AUX]);
    on(&m, apply, crate::REP_ONE_DEVICE)
        .takes("two functions of one device", [pair.clone()])
        .takes(
            "an interruption point beside a device's function",
            [ins(ip.clone()), drawn(vec![FN_101F1, ip.id])],
        )
        .refuses("functions of two devices", [drawn(vec![FN_101F1, FN_102G1])]);
    let m = apply(&m, &[pair]).expect("the pair is drawn");
    let moved = upd(&m, FN_102F2_AUX, |f: &mut Function| {
        f.device = Some(DEV_101F1);
        f.role = FnRole::Aux;
    });
    on(&m, apply, crate::REP_ONE_DEVICE).refuses("a drawn function moved to another device", [moved]);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-005

/// A pin map with distinct symbol points is taken. One that names a point twice cannot be built: the keyed list of the
/// schema refuses it.
#[test]
fn inv005_pin_map_unique() {
    let mut r = rep(nid(0x10_000), PAGE_101, vec![FN_101F1]);
    let entry = |n| PinMapEntry {
        symbol_cp: n,
        function: FN_101F1,
        idx: n,
        extra: Default::default(),
    };
    r.pin_map = KeyedList::from_vec(vec![entry(0), entry(1)]).expect("distinct symbol points");
    apply(&mini_project(), &[ins(r)]).expect("two points mapped");
}

// ---------------------------------------------------------------------------------------------------------
// CI-04

/// The accepted side is `transient_violation_inside_batch_ok`.
#[test]
fn ci04_junction_sequence() {
    let m = mini_project();
    let unlisted = connection(nid(0x10_000), Some(PAGE_102), at_junction(J5), cp(FN_T3, 0));
    on(&m, apply, crate::JUNCTION_SEQUENCE)
        .refuses("a connection its junction does not list", [ins(unlisted)])
        .refuses(
            "a connection taken off its junction, which still lists it",
            [upd(&m, CON_W22, |c: &mut Connection| c.a = cp(FN_102G1, 6))],
        )
        .refuses(
            "a connection listed twice",
            [upd(&m, J5, |j: &mut Junction| {
                j.sequence = vec![CON_J5_IN, CON_W22, CON_W27, CON_W22];
            })],
        );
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

#[test]
fn inv006_conductor_cable() {
    let m = mini_project();
    let of = |device| vec![ins(conductor(nid(0x10_000), device, "D"))];
    on(&m, apply, crate::CONDUCTOR_CABLE)
        .takes("a conductor of a cable", of(DEV_3W1))
        .refuses("a conductor of a device that is no cable", of(DEV_101F1))
        .refuses(
            "a cable with conductors that stops being one",
            [upd(&m, DEV_3W1, |d: &mut Device| d.aspects.cable = None)],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-007

#[test]
fn inv007_terminal_strip() {
    let m = mini_project();
    let held_by = |strip| vec![ins(terminal(nid(0x10_000), strip, 4, "4"))];
    on(&m, apply, crate::TERMINAL_STRIP)
        .takes("a terminal on a strip", held_by(DEV_X1031))
        .refuses("a terminal on a device that is no strip", held_by(DEV_101F1))
        .refuses(
            "a strip with terminals that stops being one",
            [upd(&m, DEV_X1031, |d: &mut Device| d.aspects.strip = None)],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-008

#[test]
fn inv008_structure_acyclic() {
    let m = mini_project();
    let (a, b) = (nid(0x10_000), nid(0x10_001));
    let two = |parent_of_a| {
        vec![
            ins(structure_node(a, Aspect::Location, "A", Some(parent_of_a))),
            ins(structure_node(b, Aspect::Location, "B", Some(a))),
        ]
    };
    on(&m, apply, crate::STRUCTURE_ACYCLIC)
        .takes("a chain of nodes", two(LOC))
        .refuses("two nodes, each the other's parent", two(b))
        .refuses(
            "a node that is its own parent",
            [upd(&m, LOC, |n: &mut StructureNode| n.parent = Some(LOC))],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-009

#[test]
fn inv009_device_acyclic() {
    let m = mini_project();
    let under = |id, parent| upd(&m, id, |d: &mut Device| d.parent = Some(parent));
    let mut child = device(nid(0x10_000), "Q", 9);
    child.parent = Some(DEV_102F2);
    on(&m, apply, crate::DEVICE_ACYCLIC)
        .takes("a device under another", [ins(child)])
        .refuses(
            "two devices, each the other's parent",
            [under(DEV_101F1, DEV_102G1), under(DEV_102G1, DEV_101F1)],
        )
        .refuses("a device that is its own parent", [under(DEV_101F1, DEV_101F1)]);
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-015

/// A terminal inherits from its strip and a device from its parent. Both edges one way are taken; a round of the two is
/// refused, though no parent chain is one (EW-INV-009 holds).
#[test]
fn inv015_inheritance_acyclic() {
    let m = mini_project();
    let (b, a) = (nid(0x10_000), nid(0x10_001));
    let mut own = terminal(b, DEV_X1031, 5, "5");
    own.parent = Some(DEV_X1031);
    let mut child = device(a, "Q", 9);
    child.parent = Some(DEV_X1031);
    let both = [ins(own), ins(child)];
    let taken = apply(&m, &both).expect("a terminal and a device whose parent is the strip");
    assert!(taken.integrity_check().is_ok());

    let mut under_b = device(a, "K", 9);
    under_b.parent = Some(b);
    let m = apply(&m, &[ins(terminal(b, DEV_X1031, 5, "5")), ins(under_b)])
        .expect("valid without the closing edge");
    let strip_under = |parent| {
        vec![upd(&m, DEV_X1031, |d: &mut Device| {
            d.parent = Some(parent);
            d.tag.scheme = ew_schema::TagScheme::Child;
        })]
    };
    on(&m, apply, crate::INHERITANCE_ACYCLIC)
        .refuses("a strip whose parent is its terminal", strip_under(b))
        .refuses("a strip whose parent hangs under its terminal", strip_under(a));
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

#[test]
fn inv010_exclusive_aspects() {
    let m = mini_project();
    let new_terminal = || terminal(nid(0x10_000), DEV_X1031, 5, "5");
    let new_strip = || strip(nid(0x10_000), "X", 2000);
    let new_cable = || cable(nid(0x10_001), "W", 2);
    let (strip_aspect, cable_aspect) = (new_strip().aspects.strip, new_cable().aspects.cable);
    assert!(strip_aspect.is_some() && cable_aspect.is_some());
    let with = |mut d: Device, strip: bool| {
        if strip {
            d.aspects.strip = strip_aspect.clone();
        } else {
            d.aspects.cable = cable_aspect.clone();
        }
        vec![ins(d)]
    };
    on(&m, apply, crate::EXCLUSIVE_ASPECTS)
        .takes("a terminal", [ins(new_terminal())])
        .takes("a strip and a cable", [ins(new_strip()), ins(new_cable())])
        .refuses("a terminal that is a strip", with(new_terminal(), true))
        .refuses("a terminal that is a cable", with(new_terminal(), false))
        .refuses("a strip that is a cable", with(new_strip(), false))
        .refuses(
            "a cable that becomes a strip",
            [upd(&m, DEV_3W1, |d: &mut Device| {
                d.aspects.strip = strip_aspect.clone()
            })],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-011

/// Changing a parent's aspect judges its children too.
#[test]
fn inv011_structure_same_aspect() {
    let m = mini_project();
    let child = nid(0x10_000);
    let under = |aspect, name, parent| vec![ins(structure_node(child, aspect, name, Some(parent)))];
    on(&m, apply, crate::STRUCTURE_SAME_ASPECT)
        .takes(
            "a child of the parent's aspect",
            under(Aspect::Location, "L2", LOC),
        )
        .refuses(
            "a function node under a location",
            under(Aspect::Function, "F2", LOC),
        );
    // no record's structure slot names FUNC_P01, so no other rule judges the change
    let m = apply(&m, &under(Aspect::Function, "P01.1", FUNC_P01)).expect("same aspect");
    let turned = |id| {
        upd(&m, id, |n: &mut StructureNode| {
            n.aspect = ew_schema::Open::Known(Aspect::Location);
        })
    };
    on(&m, apply, crate::STRUCTURE_SAME_ASPECT)
        .refuses("a parent turned without its child", [turned(FUNC_P01)])
        .takes(
            "a parent turned with its child",
            [turned(FUNC_P01), turned(child)],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-012

#[test]
fn inv012_no_stored_report_page() {
    let m = mini_project();
    let of = |kind| {
        let mut p = page(nid(0x10_000), Some(SEC1), 103, "New page");
        p.kind = kind;
        vec![ins(p)]
    };
    on(&m, apply, crate::NO_STORED_REPORT_PAGE)
        .takes("a drawing page", of(PageType::MultiLine))
        .refuses("a report page", of(PageType::Report));
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-013

#[test]
fn inv013_ip_one_representation() {
    let m = mini_project();
    let new = ip_function(nid(0x10_000), "L-9", IpDirection::Source);
    let id = new.id;
    let drawn = ins(rep(nid(0x10_001), PAGE_101, vec![id]));
    let pair = [ins(new), drawn];
    let m = apply(&m, &pair).expect("a new point with its one representation");
    let another = ip_function(nid(0x10_002), "L-8", IpDirection::Source);
    on(&m, apply, crate::IP_ONE_REPRESENTATION)
        .refuses("a new point drawn nowhere", [ins(another)])
        .refuses(
            "a second representation",
            [ins(rep(nid(0x10_003), PAGE_102, vec![FN_IP_101]))],
        )
        .refuses(
            "the only representation removed, the point left",
            [Op::delete(m.row(&Representation::key(REP_IP_101)).unwrap())],
        )
        .refuses(
            "a representation pointed at another point, which leaves its own bare",
            [upd(&m, REP_IP_101, |r: &mut Representation| {
                r.functions = vec![id]
            })],
        );
}

// ---------------------------------------------------------------------------------------------------------
// EW-INV-014

/// A block on pages of its own names the first of them. An embedded one and a legend list (`layout_page`), whose pages
/// are numbered after its layout page, need not.
#[test]
fn inv014_report_block_folio() {
    let m = mini_project();
    let block = |first_folio: Option<u32>, embedded: bool, legend: bool| -> ReportBlock {
        let mut b: ReportBlock = serde_json::from_value(json!({
            "id": Uuid::from_u128(0x10_000).to_string(),
            "source": {"kind": "toc"},
            "form": FORM.as_uuid().to_string(),
        }))
        .expect("a valid report block");
        b.first_folio = first_folio;
        if embedded {
            let page = PAGE_101.as_uuid().to_string();
            b.embedded = Some(
                serde_json::from_value(json!({"page": page, "rect": [[0, 0], [1000, 1000]]}))
                    .expect("a place"),
            );
        }
        b.layout_page = legend.then_some(PAGE_102);
        b
    };
    let (embedded, legend) = (block(None, true, false), block(None, false, true));
    on(&m, apply, crate::REPORT_BLOCK_FOLIO)
        .takes(
            "a block with a first folio",
            [ins(block(Some(907), false, false))],
        )
        .takes("an embedded block without one", [ins(embedded.clone())])
        .takes("a legend list without one", [ins(legend.clone())])
        .refuses("a block without one", [ins(block(None, false, false))]);
    for (name, b) in [
        ("an embedded block taken off its page", embedded),
        ("a legend list taken off its layout page", legend),
    ] {
        let id = b.id;
        let m = apply(&m, &[ins(b)]).unwrap();
        let bare = upd(&m, id, |b: &mut ReportBlock| {
            b.embedded = None;
            b.layout_page = None;
        });
        on(&m, apply, crate::REPORT_BLOCK_FOLIO).refuses(name, [bare]);
    }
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

/// An update of the released revision of [`with_history`].
fn released(m: &Model, f: impl FnOnce(&mut Revision)) -> Vec<Op> {
    vec![upd(m, nid(0x60_001), f)]
}

/// An update of the open revision of [`with_history`].
fn open(m: &Model, f: impl FnOnce(&mut Revision)) -> Vec<Op> {
    vec![upd(m, nid(0x60_002), f)]
}

#[test]
fn inv016_one_open_revision() {
    let m = with_history();
    let new = |label, state| vec![ins(revision(0x60_003, label, state))];
    on(&m, apply, crate::ONE_OPEN_REVISION)
        .takes(
            "a withdrawal beside the open one",
            new("V1.0", RevisionState::Withdrawn),
        )
        .refuses("a second open revision", new("V3.0", RevisionState::Open))
        .refuses(
            "a released one opened again",
            released(&m, |r| r.state = RevisionState::Open),
        );
}

/// A withdrawal may repeat the label of the revision it withdraws; no other revision may.
#[test]
fn inv017_revision_label_unique() {
    let m = with_history();
    let new = |label, state| vec![ins(revision(0x60_003, label, state))];
    on(&m, apply, crate::REVISION_LABEL_UNIQUE)
        .takes(
            "a withdrawal of a used label",
            new("V2.0", RevisionState::Withdrawn),
        )
        .refuses(
            "a second revision of one label",
            new("V1.0", RevisionState::Released),
        )
        .refuses(
            "the open revision given a released one's label",
            open(&m, |r| r.label = ew_mltext::Ident::from_input("V1.0").unwrap()),
        );
}

/// D-34, FR-REV-005.
#[test]
fn inv018_revision_four_eyes() {
    use ew_schema::PartyRole::{Checker, Engineer};
    let m = with_history();
    let by = |author, checker| {
        open(&m, |r| {
            r.author = author;
            r.checker = checker;
        })
    };
    on(&m, apply, crate::REVISION_FOUR_EYES)
        .takes(
            "author and checker of two roles",
            by(Some(Engineer), Some(Checker)),
        )
        .takes("a checker without an author", by(None, Some(Checker)))
        .refuses("one role for both", by(Some(Engineer), Some(Engineer)));
}

/// A page note is not a link: it may name a page that does not exist.
#[test]
fn inv019_page_notes_unique() {
    let m = with_history();
    let notes = |pages: [_; 3]| open(&m, |r| r.page_notes = pages.map(note).into());
    on(&m, apply, crate::REVISION_PAGE_NOTE_UNIQUE)
        .takes(
            "notes on three pages, one of them missing",
            notes([PAGE_101, PAGE_102, nid(0x60_0ff)]),
        )
        .refuses("two notes on one page", notes([PAGE_101, PAGE_102, PAGE_101]));
}

/// A released revision may go (the undo of its creation deletes it) and the open one may be released; neither a released
/// one nor a withdrawal is updated: a withdrawal is a new record.
#[test]
fn inv020_revision_immutable() {
    let withdrawal = revision(0x60_003, "V1.0", RevisionState::Withdrawn);
    let m = apply(&with_history(), &[ins(withdrawal)]).expect("a withdrawal record");
    let v1 = Op::delete(m.row(&Revision::key(nid(0x60_001))).expect("V1.0"));
    let relabelled = upd(&m, nid(0x60_003), |r: &mut Revision| {
        r.label = ew_mltext::Ident::from_input("V0.1").unwrap();
    });
    on(&m, apply, crate::REVISION_IMMUTABLE)
        .takes("a released revision removed", [v1])
        .takes(
            "the open revision released",
            open(&m, |r| r.state = RevisionState::Released),
        )
        .refuses(
            "a released revision described anew",
            released(&m, |r| r.description = ew_mltext::MlText::neutral("rewritten")),
        )
        .refuses(
            "a released revision withdrawn in place",
            released(&m, |r| r.state = RevisionState::Withdrawn),
        )
        .refuses("a withdrawal given another label", [relabelled]);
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

#[test]
fn inv022_page_item_and_box_page() {
    let m = mini_project();
    let line = |page| vec![ins(crate::fixture::graphic_line(nid(0x43_000), page))];
    let boxed = |page, of| vec![ins(crate::fixture::structure_box(nid(0x44_000), page, of, None))];
    on(&m, edit, crate::REFS_RESOLVE)
        .takes("a graphic on its page", line(PAGE_101))
        .takes("a structure box on its page", boxed(PAGE_101, Some(LOC)))
        .refuses("a graphic on a missing page", line(nid(0x39)))
        .refuses("a structure box on a missing page", boxed(nid(0x39), None));
}

#[test]
fn inv023_marker_connections() {
    let m = mini_project();
    let marker = |page, of| vec![ins(crate::fixture::wire_marker(nid(0x43_000), page, of))];
    on(&m, edit, crate::REFS_RESOLVE)
        .takes(
            "connections of its own page",
            marker(PAGE_102, vec![CON_W22, CON_W27]),
        )
        .refuses(
            "a missing connection",
            marker(PAGE_102, vec![CON_W22, nid(0x4ff)]),
        );
    on(&m, edit, crate::MARKER_CONNECTIONS)
        .refuses("a connection of another page", marker(PAGE_101, vec![CON_W22]));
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

/// A fluid line joins fluid ports of one medium; a wire ends at no fluid port, an overview connection may.
#[test]
fn inv024_fluid_lines() {
    let m = with_fluid_ports();
    let line = |b| fluid(0x24_300, cp(nid(FQ1), 0), b);
    let mut pilot = fluid(0x24_301, cp(nid(FQ1), 1), cp(nid(FQ2), 1));
    if let ew_schema::ConnectionKind::Fluid(f) = &mut pilot.kind {
        f.line_kind = ew_schema::LineKind::Pilot;
    }
    let wire = connection(nid(0x24_300), Some(PAGE_102), cp(FN_101F1, 0), cp(nid(FQ1), 0));
    let mut overview = wire.clone();
    overview.kind = ew_schema::ConnectionKind::Overview;
    on(&m, edit, crate::FLUID_LINES)
        .takes(
            "a line and a pilot line between pneumatic ports",
            [ins(line(cp(nid(FQ2), 0))), ins(pilot)],
        )
        .takes("an overview connection to a fluid port", [ins(overview)])
        .refuses("a line to an electrical point", [ins(line(cp(FN_101F1, 0)))])
        .refuses("a wire to a fluid port", [ins(wire)])
        .refuses("a line from pneumatic to hydraulic", [ins(line(cp(nid(FH), 0)))]);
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
fn inv026_section_structure_aspect() {
    use ew_schema::Slot::Node;
    let m = mini_project();
    let slots = |function, location: Option<_>| {
        vec![upd(&m, SEC1, |s: &mut ew_schema::Section| {
            s.structure.function = Some(Node(function));
            if let Some(l) = location {
                s.structure.location = Some(Node(l));
            }
        })]
    };
    on(&m, edit, crate::SECTION_STRUCTURE_ASPECT)
        .takes("each slot of its own aspect", slots(FUNC_P01, Some(LOC)))
        .refuses("a location in the function slot", slots(LOC, None));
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

/// Uses of one copy stand apart by their added-part number.
#[test]
fn inv027_part_uses_apart() {
    use crate::fixture::{PART_MCB, PART_PSU};
    let m = mini_project();
    let with = |copies: &[_]| vec![upd(&m, DEV_101F1, |d: &mut Device| d.parts = uses(copies))];
    on(&m, edit, crate::PART_USES_APART)
        .takes(
            "one copy twice, once with a number, and another copy",
            with(&[(PART_MCB, None), (PART_MCB, Some(1)), (PART_PSU, None)]),
        )
        .refuses(
            "one copy twice without a number",
            with(&[(PART_MCB, None), (PART_MCB, None)]),
        )
        .refuses(
            "one number twice",
            with(&[(PART_MCB, None), (PART_MCB, Some(1)), (PART_PSU, Some(1))]),
        );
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
