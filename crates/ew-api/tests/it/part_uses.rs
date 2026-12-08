// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two identical added parts on one device (FT-2514): a placement names the part use it realises by its added-part
//! number (`Placement.added`), so both blocks stand in the cabinet, each with its own placement, pins, footprint and
//! row of the Unplaced devices navigator. On the sample's breaker -102F1, given the starter breaker EW-GEN-MCB-4 or a
//! breaker of a library of the person's own twice, placed on a free rail added to the plate; a project saved before
//! the member (a placement of an added part without it) reads as before.

use std::path::Path;

use crate::common::{self, Dir};

use ew_api::output::NavKind;
use ew_api::{AnyCommand, CmdError, NewProjectKind, ProjectTemplate, Session, SessionOptions, StoreOptions};
use ew_derive::layout::{PlacementGeometry, placement_of_function};
use ew_ids::Id;
use ew_schema::{Carrier, Device, Function, LayoutSpace, Part, PartRef, Placement, Record};
use serde_json::{Value, json};

fn id_json<T>(id: Id<T>) -> Value {
    serde_json::to_value(id).expect("an ID serialises")
}

/// The parts added twice: the starter breaker the sample holds, and a breaker of the person's own library with the
/// document `part.assign` embeds.
fn the_parts() -> [(Id<Part>, Vec<Value>); 2] {
    let s = common::sample();
    let starter = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-4")
        .map(|(id, _)| id)
        .expect("the starter breaker");
    let (own, doc) = common::own_breaker(&s, "10");
    [(starter, Vec::new()), (own.parse().expect("an ID"), vec![doc])]
}

/// The sample with a free rail on -UC1's plate, and -102F1 with `part` added twice.
struct Blocks {
    s: Session,
    device: Id<Device>,
    part: Id<Part>,
    rail: Id<Carrier>,
    /// -102F1's own placement on rail 1.
    own: Id<Placement>,
    /// The two blocks' added-part numbers, in the device's order.
    numbers: [u16; 2],
}

fn blocks(part: Id<Part>, copies: &[Value]) -> Blocks {
    let mut s = common::sample();
    let surface = s.panel_tables("902").expect("902").surface_id;
    let receipt = common::run_cmd(
        &mut s,
        "layout.carrier.add",
        json!({"surface": surface, "kind": "rail",
            "path": [[25_000_000, 120_000_000], [495_000_000, 120_000_000]],
            "params": {"rail": {"profile": "ts35x7_5"}}}),
    );
    let rail = Id::from_uuid(receipt.outcome.primary.expect("the new rail").1.as_uuid());
    let device = Id::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = common::placement_of(&s, "-102F1");
    for _ in 0..2 {
        common::run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [id_json(device)], "part": id_json(part), "copies": copies}),
        );
    }
    let numbers: Vec<u16> = (s.query().devices().get(device).expect("-102F1").parts.iter())
        .filter(|u| u.part.copy == part)
        .filter_map(|u| u.added)
        .collect();
    let numbers = <[u16; 2]>::try_from(numbers).expect("two added parts");
    Blocks {
        s,
        device,
        part,
        rail,
        own,
        numbers,
    }
}

impl Blocks {
    /// `layout.place` of the device's part `part` on the free rail at `mm` with mode free: the placement.
    fn place(&mut self, mm: i64) -> Result<Id<Placement>, CmdError> {
        let cmd = AnyCommand {
            name: "layout.place".into(),
            params: json!({"device": id_json(self.device), "part": id_json(self.part),
                "carrier": {"carrier": id_json(self.rail)}, "pose": common::rail_at(mm * 10), "mode": "free"}),
        };
        self.s.execute(&cmd).map(|r| Id::from_uuid(common::made(&r)))
    }

    /// The added-part numbers of the device's part uses the space lists as unplaced.
    fn unplaced(&self) -> Vec<Option<u16>> {
        let space = (self.s.query().table::<LayoutSpace>().ids().next()).expect("the layout space");
        (self.s.unplaced(space).iter())
            .filter(|(d, _)| *d == self.device)
            .map(|(_, u)| u.as_ref().and_then(|u| u.added))
            .collect()
    }

    /// The Unplaced devices navigator's rows of the device's part `part`.
    fn rows(&self) -> usize {
        let wanted = [self.device.as_uuid(), self.part.as_uuid()];
        (self.s.navigator_table(NavKind::Unplaced).nodes.iter())
            .filter(|n| n.records == wanted)
            .count()
    }

    fn added_of(&self, p: Id<Placement>) -> Option<u16> {
        self.s
            .query()
            .table::<Placement>()
            .get(p)
            .expect("the placement")
            .added
    }

    /// The device's functions of the added part `number` (`None`: its own).
    fn functions(&self, number: Option<u16>) -> Vec<Id<Function>> {
        (self.s.query().functions().iter())
            .filter(|(_, f)| f.device == Some(self.device) && f.added == number)
            .map(|(id, _)| id)
            .collect()
    }

    /// The placements EW-LAY-003 names: those whose part use left the device.
    fn lay003(&self) -> Vec<ew_ids::Uuid> {
        ew_checks::run(&self.s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .iter()
            .filter(|f| f.rule == "EW-LAY-003")
            .flat_map(|f| f.targets.clone())
            .filter(|t| t.kind == ew_schema::Kind::Placement)
            .map(|t| t.id.as_uuid())
            .collect()
    }
}

/// Both blocks wait as two rows; `layout.place` of the copy realises the first unplaced block, then the second; a
/// third is refused; each block's pins stand at its own placement and the device's own at its own; the two footprints
/// are two.
#[test]
fn two_identical_added_parts_each_stand_at_their_own_placement() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, n2] = b.numbers;
        assert_eq!(b.unplaced(), [Some(n1), Some(n2)], "both blocks wait");
        assert_eq!(b.rows(), 2, "a row each");
        let first = b.place(100).expect("the first block placed");
        assert_eq!(b.added_of(first), Some(n1));
        assert_eq!(b.unplaced(), [Some(n2)], "one placed, the other waits");
        assert_eq!(b.rows(), 1);
        let second = b.place(200).expect("the second block placed");
        assert_eq!(b.added_of(second), Some(n2));
        assert!(b.unplaced().is_empty());
        assert_eq!(b.rows(), 0);
        assert!(b.place(300).is_err(), "both blocks are placed");
        assert!(b.lay003().is_empty());

        let q = b.s.query();
        for (placement, number) in [(first, Some(n1)), (second, Some(n2)), (b.own, None)] {
            let functions = b.functions(number);
            assert!(!functions.is_empty(), "the functions of {number:?}");
            for f in functions {
                assert_eq!(placement_of_function(&q, f), Some(placement), "{number:?}");
            }
        }
        let footprint = |p: Id<Placement>| {
            let g = q.get::<PlacementGeometry>(p);
            let g = g.as_ref().as_ref().expect("a footprint");
            assert!(!g.unknown);
            g.footprint
        };
        assert_ne!(footprint(first), footprint(second));
    }
}

/// Moving a block's placement with its part named keeps the block it realises; replacing the part follows each
/// placement by its number; removing a block leaves its placement, which EW-LAY-003 names.
#[test]
fn a_block_moved_replaced_or_removed_keeps_its_placement_apart() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, n2] = b.numbers;
        let first = b.place(100).expect("the first block");
        let second = b.place(200).expect("the second block");
        let pose = |b: &Blocks, p: Id<Placement>| {
            serde_json::to_value(b.s.query().table::<Placement>().get(p).expect("placed").pose)
                .expect("a pose")
        };
        let params = json!({"placement": id_json(first), "pose": pose(&b, first), "part": id_json(part)});
        common::run_cmd(&mut b.s, "layout.move", params);
        assert_eq!(b.added_of(first), Some(n1), "the move keeps its block");

        let other = (b.s.query().parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
            .map(|(id, _)| id)
            .expect("-102F1's own part");
        common::run_cmd(
            &mut b.s,
            "part.assign",
            json!({"devices": [id_json(b.device)], "part": id_json(other), "mode": "replace",
                "from": id_json(part)}),
        );
        for (p, n) in [(first, n1), (second, n2)] {
            let row = b.s.query().table::<Placement>().get(p).expect("placed").clone();
            assert_eq!(
                (row.part.as_ref().map(|r| r.copy), row.added),
                (Some(other), Some(n))
            );
        }
        assert!(b.lay003().is_empty());
        assert!(b.unplaced().is_empty());

        let mut uses = serde_json::to_value(&b.s.query().devices().get(b.device).expect("-102F1").parts)
            .expect("the uses");
        uses.as_array_mut()
            .expect("a list")
            .retain(|u| u["added"] != json!(n2));
        common::run_cmd(
            &mut b.s,
            "fields.set",
            json!({"kind": "device", "targets": [id_json(b.device)], "path": "parts", "value": uses}),
        );
        assert_eq!(b.lay003(), [second.as_uuid()], "the removed block's placement");
        assert_eq!(b.unplaced(), Vec::<Option<u16>>::new());
    }
}

/// Two different added parts are placed side by side as before, each its own.
#[test]
fn two_different_added_parts_are_placed_each_its_own() {
    let [(starter, _), (own, docs)] = the_parts();
    let mut b = blocks(starter, &[]);
    common::run_cmd(
        &mut b.s,
        "part.assign",
        json!({"devices": [id_json(b.device)], "part": id_json(own), "copies": docs}),
    );
    let theirs = (b.s.query().devices().get(b.device).expect("-102F1").parts.iter())
        .find(|u| u.part.copy == own)
        .and_then(|u| u.added);
    b.place(100).expect("a starter block");
    b.place(200).expect("the other starter block");
    b.part = own;
    let mine = b.place(300).expect("the own breaker");
    assert_eq!(b.added_of(mine), theirs);
    assert!(b.unplaced().is_empty());
    assert!(b.lay003().is_empty());
}

/// A project saved before the member: a placement of an added part that names its part but no number realises the
/// device's first use of that part, as it did; the part is placed, nothing is reported, and a second placement of it is
/// refused.
#[test]
fn a_placement_without_the_number_reads_as_before() {
    let [(starter, _), _] = the_parts();
    let probe = common::sample();
    let device = Id::<Device>::from_uuid(probe.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = common::placement_of(&probe, "-102F1");
    let (project, mut records, lib) = common::sample_records();
    let mut legacy = None;
    for r in &mut records {
        match r {
            Record::Device(d) if d.id == device => d.parts.push(
                serde_json::from_value(json!({"part": {"copy": id_json(starter)}, "qty": "1", "added": 1}))
                    .expect("a part use"),
            ),
            Record::Placement(p) if p.id == own => {
                let mut old = p.clone();
                old.id = Id::from_uuid(ew_ids::Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_2514));
                old.part = Some(PartRef::new(starter));
                old.pose.t[0].0 += 40_000_000;
                legacy = Some(old);
            }
            _ => {}
        }
    }
    let legacy = legacy.expect("-102F1's placement");
    assert_eq!(legacy.added, None, "saved before the member");
    records.push(Record::Placement(legacy));
    let s = common::session_of(project, records, lib);
    let mut b = Blocks {
        s,
        device,
        part: starter,
        rail: Id::from_uuid(ew_ids::Uuid::nil()),
        own,
        numbers: [1, 1],
    };
    assert!(b.unplaced().is_empty(), "the block is placed");
    assert!(b.lay003().is_empty());
    b.rail = (b.s.query().table::<Carrier>().ids().next()).expect("a rail");
    assert!(b.place(100).is_err(), "placed already");
}

/// A breaker joined whole onto -102F1 becomes its added part, and its placement, which named no number, realises that
/// added part (its number): it stands beside -102F1's own placement, nothing waits, nothing is reported, and the
/// joined functions' pins stand at it.
#[test]
fn a_device_joined_whole_brings_its_placement_as_its_added_part() {
    let mut s = common::sample();
    let target = Id::<Device>::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let source = Id::<Device>::from_uuid(s.resolve_reference("tag:-103F1").expect("-103F1"));
    let own = common::placement_of(&s, "-102F1");
    let moved = common::placement_of(&s, "-103F1");
    let rep = (*s.query().get::<ew_derive::MainRep>(source)).expect("-103F1 is drawn");
    common::run_cmd(
        &mut s,
        "rep.join_device",
        json!({"rep": id_json(rep), "device": id_json(target)}),
    );
    let row = (s
        .query()
        .table::<Placement>()
        .get(moved)
        .expect("the placement stays"))
    .clone();
    assert_eq!(row.device, target);
    let n = row.added.expect("it names the added part");
    let used = (s.query().devices().get(target).expect("-102F1").parts.iter())
        .find(|u| u.added == Some(n))
        .map(|u| u.part.copy);
    assert_eq!(used, row.part.as_ref().map(|r| r.copy));
    let b = Blocks {
        s,
        device: target,
        part: used.expect("the added part"),
        rail: Id::from_uuid(ew_ids::Uuid::nil()),
        own,
        numbers: [n, n],
    };
    assert!(b.unplaced().is_empty());
    assert!(b.lay003().is_empty());
    let q = b.s.query();
    for f in b.functions(Some(n)) {
        assert_eq!(placement_of_function(&q, f), Some(moved));
    }
}

/// A project made from a basic project keeps each placement's number.
#[test]
fn a_copy_keeps_the_numbers_of_its_placements() {
    let [(starter, _), _] = the_parts();
    let mut b = blocks(starter, &[]);
    b.place(100).expect("the first block");
    b.place(200).expect("the second block");
    let numbers = |s: &Session| {
        let mut n: Vec<Option<u16>> = (s.query().table::<Placement>().iter())
            .map(|(_, p)| p.added)
            .collect();
        n.sort();
        n
    };
    let before = numbers(&b.s);
    let work = Dir(ew_testdir::fresh_dir("ew-api-part-uses-copy"));
    let mut store = StoreOptions::new("ElektraWatt test");
    store.state_dir = Some(work.0.join("state"));
    let dir = work.0.join("basic.ew");
    b.s.create(&dir, store).expect("written");
    b.s.close();
    let copy = Session::new_project(
        ProjectTemplate::Directory(Path::new(&dir)),
        NewProjectKind::Schematic,
        SessionOptions::default(),
    )
    .expect("the copy reads");
    assert_eq!(numbers(&copy), before);
}
