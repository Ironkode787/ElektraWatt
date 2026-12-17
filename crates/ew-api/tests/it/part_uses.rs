// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Two identical added parts on one device (FT-2514): a placement names the part use it realises by its added-part
//! number (`Placement.added`), so both blocks stand in the cabinet, each with its own placement, pins, footprint and
//! row of the Unplaced devices navigator. On the sample's breaker -102F1, given the starter breaker EW-GEN-MCB-4 or a
//! breaker of a library of the person's own twice, placed on a free rail added to the plate; a project saved before
//! the member (a placement of an added part without it) reads as before. A removed block takes its placement along, a
//! placement naming a use the device lacks realises nothing, a block is placed by its number, and every text names the
//! two blocks apart. No part use has two placements, whatever the data, and the own part's placement follows the own
//! part and never takes over a block.

use std::path::Path;

use crate::common::{self, Dir};

use ew_api::output::NavKind;
use ew_api::{
    AnyCommand, CmdError, NewProjectKind, Origin, ProjectTemplate, Session, SessionOptions, StoreOptions,
};
use ew_derive::layout::{PlacementGeometry, placement_of_function};
use ew_ids::Id;
use ew_schema::{Carrier, Device, Function, LayoutSpace, Part, PartRef, Placement, Record};
use serde_json::{Value, json};

fn id_json<T>(id: Id<T>) -> Value {
    serde_json::to_value(id).expect("an ID serialises")
}

/// The project copy of the part numbered `number`.
fn copy_numbered(s: &Session, number: &str) -> Id<Part> {
    (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("the copy {number}"))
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

/// A free rail added to -UC1's plate.
fn free_rail(s: &mut Session) -> Id<Carrier> {
    let surface = s.panel_tables("902").expect("902").surface_id;
    let receipt = common::run_cmd(
        s,
        "layout.carrier.add",
        json!({"surface": surface, "kind": "rail",
            "path": [[25_000_000, 120_000_000], [495_000_000, 120_000_000]],
            "params": {"rail": {"profile": "ts35x7_5"}}}),
    );
    Id::from_uuid(receipt.outcome.primary.expect("the new rail").1.as_uuid())
}

fn blocks(part: Id<Part>, copies: &[Value]) -> Blocks {
    let mut s = common::sample();
    let rail = free_rail(&mut s);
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

    /// [`Blocks::place`] of the added part `n` (`layout.place {added}`).
    fn place_added(&mut self, mm: i64, n: u16) -> Result<Id<Placement>, CmdError> {
        let cmd = AnyCommand {
            name: "layout.place".into(),
            params: json!({"device": id_json(self.device), "part": id_json(self.part), "added": n,
                "carrier": {"carrier": id_json(self.rail)}, "pose": common::rail_at(mm * 10), "mode": "free"}),
        };
        self.s.execute(&cmd).map(|r| Id::from_uuid(common::made(&r)))
    }

    /// Removes the added part `n` from the device (`fields.set` of `parts`, as Remove part does): the notices said.
    fn remove(&mut self, n: u16) -> Vec<String> {
        let mut uses =
            serde_json::to_value(&self.s.query().devices().get(self.device).expect("-102F1").parts)
                .expect("the uses");
        uses.as_array_mut()
            .expect("a list")
            .retain(|u| u["added"] != json!(n));
        let receipt = common::run_cmd(
            &mut self.s,
            "fields.set",
            json!({"kind": "device", "targets": [id_json(self.device)], "path": "parts", "value": uses}),
        );
        receipt
            .outcome
            .notices
            .iter()
            .map(ew_api::Text::english)
            .collect()
    }

    /// The printed number of the part added twice.
    fn number(&self) -> String {
        ew_derive::printed_number(&self.s.query(), &PartRef::new(self.part))
    }

    /// The placement `p`, while it is there.
    fn placement(&self, p: Id<Placement>) -> Option<Placement> {
        self.s
            .query()
            .table::<Placement>()
            .get(p)
            .map(|x| Placement::clone(x))
    }

    /// The findings of the rule `rule`.
    fn findings(&self, rule: &str) -> Vec<ew_checks::Finding> {
        ew_checks::run(&self.s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.rule == rule)
            .collect()
    }

    /// The added-part numbers of the device's part uses the space lists as unplaced.
    fn unplaced(&self) -> Vec<Option<u16>> {
        let space = (self.s.query().table::<LayoutSpace>().ids().next()).expect("the layout space");
        (self.s.unplaced(space).iter())
            .filter(|w| w.device == self.device)
            .map(|w| w.part.as_ref().and_then(|u| u.added))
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
        (self.findings("EW-LAY-003").iter())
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
        assert!(sound(&b.s, b.device, "both blocks wait").is_empty());
        let first = b.place(100).expect("the first block placed");
        assert_eq!(b.added_of(first), Some(n1));
        assert_eq!(b.unplaced(), [Some(n2)], "one placed, the other waits");
        assert_eq!(b.rows(), 1);
        assert!(sound(&b.s, b.device, "one block placed").is_empty());
        let second = b.place(200).expect("the second block placed");
        assert_eq!(b.added_of(second), Some(n2));
        assert!(b.unplaced().is_empty());
        assert_eq!(b.rows(), 0);
        assert!(b.place(300).is_err(), "both blocks are placed");
        assert!(b.lay003().is_empty());
        assert!(sound(&b.s, b.device, "both blocks placed").is_empty());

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

/// Moving a block's placement with its part named keeps the block it realises; replacing the part everywhere (Replace in
/// this project…) follows each placement by its number; removing a block takes its placement along, which the notice
/// says.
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
        assert!(sound(&b.s, b.device, "a block moved").is_empty());

        let other = (b.s.query().parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
            .map(|(id, _)| id)
            .expect("-102F1's own part");
        common::run_cmd(
            &mut b.s,
            "part.assign",
            json!({"devices": [id_json(b.device)], "part": id_json(other), "mode": "replace_everywhere",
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
        assert!(sound(&b.s, b.device, "the part replaced").is_empty());

        let said = b.remove(n2);
        assert_eq!(
            said,
            [format!(
                "EW-GEN-MCB-1 (added part {n2}) is taken off -102F1, and its placement out of the cabinet layout with it"
            )]
        );
        assert!(
            b.placement(second).is_none(),
            "the removed block's placement went with it"
        );
        assert!(b.lay003().is_empty());
        assert_eq!(b.unplaced(), Vec::<Option<u16>>::new());
        assert!(sound(&b.s, b.device, "a block removed").is_empty());
    }
}

/// The reviewer's walk: block 1 placed, block 2 placed, block 1 removed: its placement goes with it in that step (the
/// toast says so), and a breaker added after, which may take the freed number, waits in Unplaced devices, EW-LAY-001
/// naming it; no placement stands for it, and its pins do not stand at block 2's. Undo brings block 1 and its placement
/// back; redo takes both away again.
#[test]
fn a_removed_block_takes_its_placement_and_a_part_added_after_waits() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, n2] = b.numbers;
        let first = b.place(100).expect("block 1");
        let second = b.place(200).expect("block 2");
        let number = b.number();
        assert_eq!(
            b.remove(n1),
            [format!(
                "{number} (added part {n1}) is taken off -102F1, and its placement out of the cabinet layout with it"
            )]
        );
        assert!(b.placement(first).is_none(), "block 1's placement went with it");
        assert_eq!(b.added_of(second), Some(n2));
        assert!(sound(&b.s, b.device, "block 1 removed").is_empty());

        let mcb1 = copy_numbered(&b.s, "EW-GEN-MCB-1");
        common::run_cmd(
            &mut b.s,
            "part.assign",
            json!({"devices": [id_json(b.device)], "part": id_json(mcb1)}),
        );
        let m = (b.s.query().devices().get(b.device).expect("-102F1").parts.iter())
            .find(|u| u.part.copy == mcb1 && u.added.is_some())
            .and_then(|u| u.added)
            .expect("EW-GEN-MCB-1 added");
        let space = (b.s.query().table::<LayoutSpace>().ids().next()).expect("the layout space");
        let waiting: Vec<_> = (b.s.unplaced(space).iter())
            .filter(|w| w.device == b.device)
            .map(|w| w.part.as_ref().map(|u| (u.part.copy, u.added)))
            .collect();
        assert_eq!(waiting, [Some((mcb1, Some(m)))], "the new breaker waits");
        assert!(b.lay003().is_empty());
        assert!(sound(&b.s, b.device, "a breaker added after").is_empty());
        let lay001: Vec<String> = (b.findings("EW-LAY-001").iter())
            .map(ew_checks::Finding::message)
            .filter(|m| m.starts_with("+CAB-102F1 "))
            .collect();
        assert_eq!(lay001.len(), 1, "{lay001:?}");
        assert!(
            lay001[0].starts_with(&format!(
                "+CAB-102F1 with its part EW-GEN-MCB-1 (added part {m}) is not placed"
            )),
            "{lay001:?}"
        );
        {
            let q = b.s.query();
            for (_, pl) in q
                .table::<Placement>()
                .iter()
                .filter(|(_, p)| p.device == b.device)
            {
                assert_ne!(
                    pl.part.as_ref().map(|r| (r.copy, pl.added)),
                    Some((mcb1, Some(m))),
                    "no placement stands for it"
                );
            }
            for f in b.functions(Some(m)) {
                assert_ne!(
                    placement_of_function(&q, f),
                    Some(second),
                    "its pins are not block 2's"
                );
            }
        }

        b.s.undo(&Origin::Gui).expect("undo the assignment");
        b.s.undo(&Origin::Gui).expect("undo the removal");
        let back = b.placement(first).expect("block 1's placement is back");
        assert_eq!((back.part.map(|r| r.copy), back.added), (Some(part), Some(n1)));
        assert_eq!(b.unplaced(), Vec::<Option<u16>>::new());
        assert!(sound(&b.s, b.device, "the removal undone").is_empty());
        b.s.redo(&Origin::Gui).expect("redo the removal");
        assert!(b.placement(first).is_none());
        assert!(sound(&b.s, b.device, "the removal redone").is_empty());
    }
}

/// A placement naming a part use the device does not have (a file edited by hand: -102F1's placement names an added
/// part 7 of EW-GEN-MCB-4, the device has an added part 1 of it) realises nothing: none of the device's pins stand at
/// it, the device and its block wait in Unplaced devices, and EW-LAY-003 names the use with its number. Its quick fix
/// realises the device's primary part where no other placement does, and is not offered where one does.
#[test]
fn a_placement_naming_a_use_the_device_lacks_realises_nothing() {
    let [(starter, _), _] = the_parts();
    let probe = common::sample();
    let device = Id::<Device>::from_uuid(probe.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = common::placement_of(&probe, "-102F1");
    let own_part = (probe.query().devices().get(device).expect("-102F1").parts.first())
        .map(|u| u.part.copy)
        .expect("its own part");
    let leftover =
        Id::<Placement>::from_uuid(ew_ids::Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_2515));
    // `keep_own`: -102F1's own placement stays beside the one naming the missing use.
    let session = |keep_own: bool| {
        let (project, mut records, lib) = common::sample_records();
        let mut extra = None;
        for r in &mut records {
            match r {
                Record::Device(d) if d.id == device => d.parts.push(
                    serde_json::from_value(
                        json!({"part": {"copy": id_json(starter)}, "qty": "1", "added": 1}),
                    )
                    .expect("a part use"),
                ),
                Record::Placement(p) if p.id == own => {
                    let mut named = p.clone();
                    named.id = leftover;
                    named.part = Some(PartRef::new(starter));
                    named.added = Some(7);
                    named.pose.t[0].0 += 40_000_000;
                    extra = Some(named);
                }
                _ => {}
            }
        }
        if !keep_own {
            records.retain(|r| !matches!(r, Record::Placement(p) if p.id == own));
        }
        records.push(Record::Placement(extra.expect("-102F1's placement")));
        common::session_of(project, records, lib)
    };

    let mut s = session(false);
    let b = |s: Session| Blocks {
        s,
        device,
        part: starter,
        rail: Id::from_uuid(ew_ids::Uuid::nil()),
        own,
        numbers: [1, 1],
    };
    let blocks = b(s);
    assert_eq!(
        blocks.unplaced(),
        [None, Some(1)],
        "the device and its block wait"
    );
    assert_eq!(sound(&blocks.s, device, "the use missing"), [leftover]);
    {
        let q = blocks.s.query();
        for f in (blocks.functions(None).into_iter()).chain(blocks.functions(Some(1))) {
            assert_eq!(placement_of_function(&q, f), None, "no pin stands at it");
        }
    }
    let lay003 = blocks.findings("EW-LAY-003");
    let [found] = lay003.as_slice() else {
        panic!("one finding: {lay003:?}")
    };
    assert_eq!(
        found.message(),
        "the placement of +CAB-102F1 realises part EW-GEN-MCB-4 (added part 7), which the device no longer uses or another \
         of its placements realises; place the device with one of its parts, or give it the part back"
    );
    // Its Realised part row names the use as EW-LAY-003 does.
    let sheet = blocks.s.property_sheet(&[leftover.as_uuid()]);
    let row = (sheet.sections.iter().flat_map(|s| &s.rows))
        .find(|r| r.key == "placement/derived.realised_part")
        .expect("the Realised part row");
    let ew_api::output::RowValue::One { text, .. } = &row.value else {
        panic!("{:?}", row.value)
    };
    assert_eq!(text, "EW-GEN-MCB-4 \u{b7} 7");
    let fix = found.fix.clone().expect("its quick fix");
    assert_eq!(fix.label.english(), "Realise the primary part");
    assert_eq!(fix.params["part"], json!(own_part.to_string()));
    assert_eq!(fix.params.get("added"), None, "the own part has no number");
    s = blocks.s;
    common::run_cmd(&mut s, &fix.command, fix.params);
    let row = Placement::clone(s.query().table::<Placement>().get(leftover).expect("placed"));
    assert_eq!(
        (row.part.map(|r| r.copy), row.added),
        (Some(own_part), None),
        "the fix realises the primary part"
    );
    let blocks = b(s);
    assert!(blocks.lay003().is_empty());
    assert!(sound(&blocks.s, device, "the quick fix applied").is_empty());

    // Where the device's own placement realises its primary part already, no fix is offered.
    let blocks = b(session(true));
    let lay003 = blocks.findings("EW-LAY-003");
    let [found] = lay003.as_slice() else {
        panic!("one finding: {lay003:?}")
    };
    assert_eq!(found.fix, None);
    assert_eq!(
        sound(&blocks.s, device, "the use missing, own placement kept"),
        [leftover]
    );
}

/// What a person sees of `device`'s placements, and what every reader takes from the one assignment of its placements
/// to its part uses (`case` says which data): no use is realised by two placements; a placement realises a use of the
/// part it names, of its number where it gives one; each placement's footprint, legend row and Realised part row show
/// the part it stands for (`realisation`: none for the device's own place without a part, the unknown square and an
/// empty row without a source), and the legend lists no part more often than the device uses it; every part use to
/// place is placed or waits in Unplaced devices, never both, and nothing else waits; EW-LAY-001 says the device is not
/// placed exactly where none of its placements is its place (`device_placement`); EW-LAY-003 names exactly the
/// placements that realise nothing; and each added part's pins stand at the placement that realises it, or, where none
/// does, at no placement of another added part placed by itself and none that realises nothing. The placements that
/// realise nothing.
fn sound(s: &Session, device: Id<Device>, case: &str) -> Vec<Id<Placement>> {
    let q = s.query();
    let dev = Device::clone(q.devices().get(device).expect("the device"));
    let mine: Vec<Placement> = (q.table::<Placement>().iter())
        .filter(|(_, p)| p.device == device)
        .map(|(_, p)| Placement::clone(p))
        .collect();
    let stands: Vec<ew_schema::Realisation> = (mine.iter())
        .map(|p| ew_derive::layout::realisation(&q, &dev, p))
        .collect();
    let kinds: Vec<ew_schema::Realised> = stands.iter().map(|s| s.realised).collect();
    let realised: Vec<(Id<Placement>, Option<usize>)> = (mine.iter().zip(&kinds))
        .map(|(p, k)| (p.id, k.index()))
        .collect();
    let mut used: Vec<usize> = realised.iter().filter_map(|(_, i)| *i).collect();
    used.sort_unstable();
    assert!(
        used.windows(2).all(|w| w[0] != w[1]),
        "{case}: a use with two placements: {realised:?}"
    );
    for (p, (_, i)) in mine.iter().zip(&realised) {
        if let Some(i) = i {
            // A placement naming no part realises a use without a number (the device's primary).
            match &p.part {
                Some(r) => assert_eq!(dev.parts[*i].part.copy, r.copy, "{case}"),
                None => assert_eq!(dev.parts[*i].added, None, "{case}"),
            }
            assert!(p.added.is_none_or(|n| dev.parts[*i].added == Some(n)), "{case}");
        }
    }
    // Each placement as a person sees it: its footprint, its legend row and its Realised part row show the part it
    // stands for.
    let mut listed_parts: Vec<Id<Part>> = Vec::new();
    for (p, st) in mine.iter().zip(&stands) {
        let g = q.get::<PlacementGeometry>(p.id);
        let g = g.as_ref().as_ref().expect("a footprint");
        assert_eq!(g.part, st.part, "{case}: the footprint of {:?}", p.id);
        if st.part.is_none() {
            assert!(
                g.unknown,
                "{case}: the device's own place without a part is the unknown square"
            );
        }
        let legend = ew_derive::layout::layout_legend(&q, g.surface);
        let rows: Vec<_> = (legend.iter())
            .filter(|r| r.item == ew_derive::layout::LegendItem::Placement(p.id))
            .collect();
        let [row] = rows.as_slice() else {
            panic!("{case}: one legend row of {:?}: {rows:?}", p.id)
        };
        assert_eq!(row.part, st.part, "{case}: the legend row of {:?}", p.id);
        if st.realised != ew_schema::Realised::Nothing {
            listed_parts.extend(row.part.as_ref().map(|r| r.copy));
        }
        let word = (st.part.as_ref())
            .map(|r| {
                let number = ew_derive::printed_number(&q, r);
                match ew_derive::layout::shared_added(&dev, r, st.added) {
                    Some(n) => format!("{number} \u{b7} {n}"),
                    None => number,
                }
            })
            .unwrap_or_default();
        let sheet = s.property_sheet(&[p.id.as_uuid()]);
        let row = (sheet.sections.iter().flat_map(|s| &s.rows))
            .find(|r| r.key == "placement/derived.realised_part")
            .expect("the Realised part row");
        let ew_api::output::RowValue::One { text, .. } = &row.value else {
            panic!("{:?}", row.value)
        };
        assert_eq!(text, &word, "{case}: the Realised part row of {:?}", p.id);
        // Its source is the primary part exactly where the placement names no part and realises a use.
        assert_eq!(
            common::chip(&row.provenance) == ("derived", "primary part".to_owned()),
            p.part.is_none() && matches!(st.realised, ew_schema::Realised::Use(_)),
            "{case}: the source of the Realised part row of {:?}",
            p.id
        );
    }
    for c in &listed_parts {
        let rows = listed_parts.iter().filter(|x| *x == c).count();
        let uses = dev.parts.iter().filter(|u| u.part.copy == *c).count();
        assert!(
            rows <= uses,
            "{case}: the legend lists {c:?} {rows} times, the device uses it {uses} times"
        );
    }
    // The uses to place are placed or wait, never both; nothing else waits.
    let key = ew_derive::layout::use_key;
    let space = (q.table::<LayoutSpace>().ids().next()).expect("the layout space");
    let waiting: Vec<(Id<Part>, Option<u16>)> = (s.unplaced(space).iter())
        .filter(|w| w.device == device)
        .filter_map(|w| w.part.as_ref().map(key))
        .collect();
    let placed: Vec<(Id<Part>, Option<u16>)> = used.iter().map(|i| key(&dev.parts[*i])).collect();
    let to_place: Vec<(Id<Part>, Option<u16>)> = match q.get::<ew_derive::layout::Mountable>(device).as_ref()
    {
        ew_derive::layout::Mountability::Mountable { uses, .. } => uses.iter().map(key).collect(),
        _ => Vec::new(),
    };
    for u in &to_place {
        assert_ne!(
            placed.contains(u),
            waiting.contains(u),
            "{case}: use {u:?} placed or waiting"
        );
    }
    for u in &waiting {
        assert!(to_place.contains(u), "{case}: {u:?} waits but is no use to place");
    }
    let findings = ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online).findings;
    let not_placed = (findings.iter()).any(|f| {
        f.rule == "EW-LAY-001"
            && f.discriminator == "unplaced"
            && (f.targets.iter())
                .any(|t| t.kind == ew_schema::Kind::Device && t.id.as_uuid() == device.as_uuid())
    });
    assert_eq!(
        not_placed,
        ew_derive::layout::device_placement(&q, &dev).is_none(),
        "{case}: EW-LAY-001 says the device is not placed where none of its placements is its place"
    );
    let lost: Vec<Id<Placement>> = (mine.iter().zip(&kinds))
        .filter(|(_, k)| **k == ew_schema::Realised::Nothing)
        .map(|(p, _)| p.id)
        .collect();
    let mut named: Vec<ew_ids::Uuid> = findings
        .into_iter()
        .filter(|f| f.rule == "EW-LAY-003")
        .flat_map(|f| f.targets)
        .filter(|t| t.kind == ew_schema::Kind::Placement)
        .map(|t| t.id.as_uuid())
        .collect();
    named.sort();
    let mut expected: Vec<ew_ids::Uuid> = lost.iter().map(|p| p.as_uuid()).collect();
    expected.sort();
    assert_eq!(named, expected, "{case}: EW-LAY-003");
    // The added part that stands for the device where its own part mounts not (its primary part) and the device has
    // no own place without a part, whose placement carries the device's other pins.
    let own_place = kinds.contains(&ew_schema::Realised::Place);
    let primary = ew_derive::layout::primary_use(&q, &dev)
        .and_then(|u| u.added)
        .filter(|_| !own_place);
    for n in dev.parts.iter().filter_map(|u| u.added) {
        let of = |i: &Option<usize>, pred: &dyn Fn(Option<u16>) -> bool| {
            i.is_some_and(|i| pred(dev.parts[i].added))
        };
        let at = (realised.iter().find(|(_, i)| of(i, &|a| a == Some(n)))).map(|(p, _)| *p);
        let elsewhere: Vec<Id<Placement>> = (realised.iter().zip(&kinds))
            .filter(|((_, i), k)| {
                **k == ew_schema::Realised::Nothing || of(i, &|a| a.is_some_and(|m| m != n) && a != primary)
            })
            .map(|((p, _), _)| *p)
            .collect();
        for (f, _) in q
            .functions()
            .iter()
            .filter(|(_, f)| f.device == Some(device) && f.added == Some(n))
        {
            let stands = placement_of_function(&q, f);
            match at {
                Some(p) => assert_eq!(stands, Some(p), "{case}: added part {n}'s pins"),
                None => assert!(
                    stands.is_none_or(|p| !elsewhere.contains(&p)),
                    "{case}: added part {n}'s pins"
                ),
            }
        }
    }
    lost
}

/// The one assignment over every small case, as a file may hold it: -102F1 (its own part EW-GEN-MCB-1) with one or two
/// added parts of its own part's copy or of another (EW-GEN-MCB-4), each placed, its placement with or without the
/// number, and its own placement with or without the number of added part 1. Whatever the data, no part use has two
/// placements and the readers agree ([`sound`]); with every number written nothing is reported; without numbers a
/// block of another part is realised as before the number, and of the placements naming the own part's copy one
/// realises the own use and the others nothing (EW-LAY-003).
#[test]
fn every_part_use_has_at_most_one_placement_and_the_readers_agree() {
    let [(starter, _), _] = the_parts();
    let probe = common::sample();
    let device = Id::<Device>::from_uuid(probe.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = common::placement_of(&probe, "-102F1");
    let own_copy = (probe.query().devices().get(device).expect("-102F1").parts.first())
        .map(|u| u.part.copy)
        .expect("its own part");
    drop(probe);
    let id = |n: u128| ew_ids::Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0000 + n);
    for block_copy in [own_copy, starter] {
        for blocks in [1u16, 2] {
            for own_number in [None, Some(1)] {
                for numbered in 0..(1u16 << blocks) {
                    let case = format!(
                        "{blocks} block(s) of {}, own placement numbered {own_number:?}, block placements numbered \
                         {numbered:b}",
                        if block_copy == own_copy {
                            "its own part"
                        } else {
                            "another part"
                        }
                    );
                    let (project, mut records, lib) = common::sample_records();
                    let mut extra = Vec::new();
                    let mut cloned = false;
                    for r in &mut records {
                        match r {
                            Record::Device(d) if d.id == device => {
                                for k in 1..=blocks {
                                    d.parts.push(
                                        serde_json::from_value(json!({"part": {"copy": id_json(block_copy)},
                                            "qty": "1", "added": k}))
                                        .expect("a part use"),
                                    );
                                }
                            }
                            Record::Function(f)
                                if f.device == Some(device) && f.added.is_none() && !cloned =>
                            {
                                cloned = true;
                                for k in 1..=blocks {
                                    let mut g = f.clone();
                                    g.id = Id::from_uuid(id(0x2600 + u128::from(k)));
                                    g.added = Some(k);
                                    g.role = ew_schema::FnRole::Aux;
                                    extra.push(Record::Function(g));
                                }
                            }
                            Record::Placement(p) if p.id == own => {
                                for k in 1..=blocks {
                                    let mut b = p.clone();
                                    b.id = Id::from_uuid(id(0x2700 + u128::from(k)));
                                    b.part = Some(PartRef::new(block_copy));
                                    b.added = ((numbered >> (k - 1)) & 1 == 1).then_some(k);
                                    b.pose.t[0].0 += i64::from(k) * 40_000_000;
                                    extra.push(Record::Placement(b));
                                }
                                p.part = Some(PartRef::new(own_copy));
                                p.added = own_number;
                            }
                            _ => {}
                        }
                    }
                    records.extend(extra);
                    let s = common::session_of(project, records, lib);
                    let lost = sound(&s, device, &case);
                    let all = (1u16 << blocks) - 1;
                    if own_number.is_none() && numbered == all {
                        assert!(lost.is_empty(), "{case}: {lost:?}");
                    }
                    // Without numbers, the placements naming the own part's copy share its one own use: all but one
                    // realise nothing; those of another part realise its blocks.
                    if own_number.is_none() && numbered == 0 {
                        let expected = if block_copy == own_copy {
                            usize::from(blocks)
                        } else {
                            0
                        };
                        assert_eq!(lost.len(), expected, "{case}: {lost:?}");
                    }
                }
            }
        }
    }
}

/// The reviewer's walk, with the starter breaker and a breaker of the person's own: -102F1 given the part as its own
/// part and twice as an added part, block 1 placed. Choose part on the own part carries the own placement to the new
/// part and leaves block 1's placement its block; replacing the part every use of it holds carries both, each by its
/// use; clearing the own part leaves the own placement, the device's place, without a part and without a notice (it
/// takes no block, and carries the device's own pins), and choosing a part again it carries that part; undo at each
/// step. In every state no use has two placements, nothing is reported, and the blocks' pins stand at their own
/// placements ([`sound`]).
#[test]
fn the_own_part_changed_or_cleared_keeps_its_placement_and_never_takes_a_block() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, _] = b.numbers;
        let device = id_json(b.device);
        let assign = |b: &mut Blocks, params: Value| common::run_cmd(&mut b.s, "part.assign", params);
        assign(
            &mut b,
            json!({"devices": [&device], "part": id_json(part), "copies": copies, "mode": "replace"}),
        );
        let block = b.place_added(100, n1).expect("block 1");
        let named = |b: &Blocks, p: Id<Placement>| {
            let row = b.placement(p).expect("placed");
            (row.part.map(|r| r.copy), row.added)
        };
        assert_eq!(
            named(&b, b.own),
            (Some(part), None),
            "the own placement follows Choose part"
        );
        assert!(sound(&b.s, b.device, "the part own and added").is_empty());

        let mcb1 = copy_numbered(&b.s, "EW-GEN-MCB-1");
        assign(
            &mut b,
            json!({"devices": [&device], "part": id_json(mcb1), "mode": "replace"}),
        );
        assert_eq!(named(&b, b.own), (Some(mcb1), None), "Choose part");
        assert_eq!(named(&b, block), (Some(part), Some(n1)), "Choose part");
        assert!(sound(&b.s, b.device, "Choose part").is_empty());
        b.s.undo(&Origin::Gui).expect("undo Choose part");
        assert!(sound(&b.s, b.device, "Choose part undone").is_empty());

        assign(
            &mut b,
            json!({"devices": [&device], "part": id_json(mcb1), "mode": "replace_everywhere", "from": id_json(part)}),
        );
        assert_eq!(named(&b, b.own), (Some(mcb1), None), "replace from");
        assert_eq!(named(&b, block), (Some(mcb1), Some(n1)), "replace from");
        assert!(sound(&b.s, b.device, "replace from").is_empty());
        b.s.undo(&Origin::Gui).expect("undo the replacement");
        assert!(sound(&b.s, b.device, "the replacement undone").is_empty());

        let mut uses = serde_json::to_value(&b.s.query().devices().get(b.device).expect("-102F1").parts)
            .expect("the uses");
        uses.as_array_mut()
            .expect("a list")
            .retain(|u| u.get("added").is_some());
        let receipt = common::run_cmd(
            &mut b.s,
            "fields.set",
            json!({"kind": "device", "targets": [id_json(b.device)], "path": "parts", "value": uses}),
        );
        let said: Vec<String> = receipt
            .outcome
            .notices
            .iter()
            .map(ew_api::Text::english)
            .collect();
        assert!(
            !said.iter().any(|s| s.contains("out of the cabinet layout")),
            "nothing left the layout: {said:?}"
        );
        assert_eq!(
            named(&b, b.own),
            (None, None),
            "the own placement stays, without a part"
        );
        assert_eq!(named(&b, block), (Some(part), Some(n1)), "Remove part");
        assert!(sound(&b.s, b.device, "Remove part").is_empty());
        let own_place = |b: &Blocks| {
            let q = b.s.query();
            let dev = q.devices().get(b.device).expect("-102F1").clone();
            ew_derive::layout::realisation(&q, &dev, &b.placement(b.own).expect("placed")).realised
        };
        assert_eq!(
            own_place(&b),
            ew_schema::Realised::Place,
            "the device's place, no block's"
        );
        {
            let q = b.s.query();
            for f in b.functions(None) {
                assert_eq!(placement_of_function(&q, f), Some(b.own), "the device's own pins");
            }
        }

        // Choosing a part again: the placement carries it.
        assign(
            &mut b,
            json!({"devices": [&device], "part": id_json(mcb1), "mode": "replace"}),
        );
        {
            let q = b.s.query();
            let dev = q.devices().get(b.device).expect("-102F1").clone();
            let held = ew_derive::layout::realised_use(&q, &dev, &b.placement(b.own).expect("placed"));
            assert_eq!(
                held.map(|u| (u.part.copy, u.added)),
                Some((mcb1, None)),
                "it realises the part chosen"
            );
        }
        assert_eq!(
            named(&b, b.own),
            (None, None),
            "it stays the device's place without a part"
        );
        assert!(sound(&b.s, b.device, "a part chosen again").is_empty());
        b.s.undo(&Origin::Gui).expect("undo the choice");
        assert_eq!(own_place(&b), ew_schema::Realised::Place);
        assert!(sound(&b.s, b.device, "the choice undone").is_empty());
        b.s.undo(&Origin::Gui).expect("undo the removal");
        assert_eq!(named(&b, b.own), (Some(part), None), "back");
        assert!(sound(&b.s, b.device, "undone").is_empty());
    }
}

/// The reviewer's walk on -102F1, with the starter breaker and a breaker of the person's own: its part cleared, then a
/// breaker added (an added part: -102F1 has a main function), then the added part placed on a free rail. Its own
/// placement stays the device's place without a part all along: the unknown square, no part in the legend, an empty
/// Realised part row; the device is placed, so EW-LAY-001 never says "+CAB-102F1 is not placed". The added part waits in
/// Unplaced devices as a part of -102F1 (a row of its own, EW-LAY-001 naming the part) until it is placed beside the
/// device's place, and the legend then lists it once ([`sound`] in every state).
#[test]
fn a_part_added_after_the_part_is_cleared_stands_beside_the_device_place() {
    for (part, copies) in the_parts() {
        let mut s = common::sample();
        let rail = free_rail(&mut s);
        let device = Id::<Device>::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
        let own = common::placement_of(&s, "-102F1");
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [id_json(device)], "path": "parts", "value": []}),
        );
        assert!(sound(&s, device, "the part cleared").is_empty());
        common::run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [id_json(device)], "part": id_json(part), "copies": copies}),
        );
        let n = (s.query().devices().get(device).expect("-102F1").parts.iter())
            .find_map(|u| u.added)
            .expect("an added part");
        let mut b = Blocks {
            s,
            device,
            part,
            rail,
            own,
            numbers: [n, n],
        };
        let footprint = |b: &Blocks| {
            let q = b.s.query();
            let g = q.get::<PlacementGeometry>(b.own);
            let g = g.as_ref().as_ref().expect("a footprint");
            (g.unknown, g.part.clone())
        };
        assert_eq!(
            footprint(&b),
            (true, None),
            "the device's place is the unknown square"
        );
        assert!(sound(&b.s, device, "a part added").is_empty());
        assert_eq!(b.unplaced(), [Some(n)], "the added part waits");
        assert_eq!(b.rows(), 1, "as a part of -102F1");
        let number = b.number();
        let lay001: Vec<String> = (b.findings("EW-LAY-001").iter())
            .map(ew_checks::Finding::message)
            .filter(|m| m.starts_with("+CAB-102F1 "))
            .collect();
        assert_eq!(lay001.len(), 1, "{lay001:?}");
        assert!(
            lay001[0].starts_with(&format!("+CAB-102F1 with its part {number} is not placed")),
            "{lay001:?}"
        );

        let block = b.place_added(100, n).expect("the added part placed");
        assert!(b.unplaced().is_empty());
        assert_eq!(
            footprint(&b),
            (true, None),
            "the device's place stays without a part"
        );
        assert!(sound(&b.s, device, "the added part placed").is_empty());
        let q = b.s.query();
        for f in b.functions(Some(n)) {
            assert_eq!(placement_of_function(&q, f), Some(block), "the added part's pins");
        }
        for f in b.functions(None) {
            assert_eq!(placement_of_function(&q, f), Some(own), "the device's own pins");
        }
    }
}

/// Two part uses of two parts without a number on one device (a table import, a script): -102F1 given EW-GEN-MCB-1, its own part on its own placement, and EW-GEN-MCB-4, placed on a free rail. Each placement
/// follows its use by its part: swapping the two changes no placement and says nothing; taking EW-GEN-MCB-1 off takes
/// its placement along, the notice naming EW-GEN-MCB-1, and leaves EW-GEN-MCB-4's placement standing, now the device's
/// place.
#[test]
fn further_uses_without_a_number_follow_by_their_part() {
    let mut s = common::sample();
    let rail = free_rail(&mut s);
    let device = Id::<Device>::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = common::placement_of(&s, "-102F1");
    let (mcb1, mcb4) = (
        copy_numbered(&s, "EW-GEN-MCB-1"),
        copy_numbered(&s, "EW-GEN-MCB-4"),
    );
    let set = |s: &mut Session, copies: &[Id<Part>]| -> Vec<String> {
        let uses: Vec<Value> = (copies.iter())
            .map(|c| json!({"part": {"copy": id_json(*c)}, "qty": "1"}))
            .collect();
        let receipt = common::run_cmd(
            s,
            "fields.set",
            json!({"kind": "device", "targets": [id_json(device)], "path": "parts", "value": uses}),
        );
        receipt
            .outcome
            .notices
            .iter()
            .map(ew_api::Text::english)
            .collect()
    };
    set(&mut s, &[mcb1, mcb4]);
    let mut b = Blocks {
        s,
        device,
        part: mcb4,
        rail,
        own,
        numbers: [0, 0],
    };
    let other = b.place(100).expect("EW-GEN-MCB-4 placed");
    let named = |b: &Blocks, p: Id<Placement>| b.placement(p).and_then(|r| r.part).map(|r| r.copy);
    assert_eq!((named(&b, own), named(&b, other)), (Some(mcb1), Some(mcb4)));
    assert!(sound(&b.s, device, "two uses without a number").is_empty());

    let said = set(&mut b.s, &[mcb4, mcb1]);
    assert!(
        !said.iter().any(|s| s.contains("out of the cabinet layout")),
        "nothing left: {said:?}"
    );
    assert_eq!(
        (named(&b, own), named(&b, other)),
        (Some(mcb1), Some(mcb4)),
        "swapped, each keeps its part"
    );
    assert!(sound(&b.s, device, "swapped").is_empty());
    b.s.undo(&Origin::Gui).expect("undo the swap");
    assert!(sound(&b.s, device, "the swap undone").is_empty());

    let said = set(&mut b.s, &[mcb4]);
    assert_eq!(
        said,
        ["EW-GEN-MCB-1 is taken off -102F1, and its placement out of the cabinet layout with it"]
    );
    assert!(
        b.placement(own).is_none(),
        "EW-GEN-MCB-1's placement went with it"
    );
    assert_eq!(named(&b, other), Some(mcb4), "EW-GEN-MCB-4's stays");
    assert!(sound(&b.s, device, "EW-GEN-MCB-1 taken off").is_empty());
    let q = b.s.query();
    let dev = Device::clone(q.devices().get(device).expect("-102F1"));
    assert_eq!(
        ew_derive::layout::device_placement(&q, &dev),
        Some(other),
        "the device's place"
    );
}

/// `part.assign` `replace_all` takes both blocks off: their placements go with them, each said; the device's own
/// placement follows its new part. A paste of the device's symbols makes a device of its own whose blocks wait: no
/// placement is pasted, and the original's placements realise its blocks as before.
#[test]
fn replace_all_and_a_paste_put_no_block_where_it_was_never_placed() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, n2] = b.numbers;
        let first = b.place(100).expect("block 1");
        let second = b.place(200).expect("block 2");

        // A paste of -102F1's symbols on its page.
        let folio = "102";
        let reps: Vec<ew_ids::Uuid> = (b.s.page_tables(folio).expect(folio).reps.iter())
            .filter(|r| r.device == Some(b.device.as_uuid()))
            .map(|r| r.id)
            .collect();
        let text = b.s.copy_fragment(&reps).expect("copied").text;
        let fragment = ew_api::window::parse_fragment(&text).expect("reads").params;
        let page = b.s.page_tables(folio).expect(folio).page;
        // Far right of the symbols on the page: 400 steps of the connection grid (7937500 nm each).
        let x = fragment["anchor"][0].as_i64().expect("x") + 400 * 7_937_500;
        let y = fragment["anchor"][1].as_i64().expect("y");
        let before: Vec<Id<Placement>> = b.s.query().table::<Placement>().ids().collect();
        common::run_cmd(
            &mut b.s,
            "edit.paste",
            json!({"page": page.to_string(), "at": [x, y], "fragment": fragment}),
        );
        let after: Vec<Id<Placement>> = b.s.query().table::<Placement>().ids().collect();
        assert_eq!(after, before, "no placement is pasted");
        assert_eq!((b.added_of(first), b.added_of(second)), (Some(n1), Some(n2)));
        assert!(b.lay003().is_empty());
        assert!(sound(&b.s, b.device, "its symbols pasted").is_empty());

        let mcb1 = copy_numbered(&b.s, "EW-GEN-MCB-1");
        let receipt = common::run_cmd(
            &mut b.s,
            "part.assign",
            json!({"devices": [id_json(b.device)], "part": id_json(mcb1), "mode": "replace_all"}),
        );
        let said: Vec<String> = receipt
            .outcome
            .notices
            .iter()
            .map(ew_api::Text::english)
            .collect();
        for n in [n1, n2] {
            let gone = format!(
                "(added part {n}) is taken off -102F1, and its placement out of the cabinet layout with it"
            );
            assert!(said.iter().any(|s| s.ends_with(&gone)), "{gone}: {said:?}");
        }
        assert!(b.placement(first).is_none() && b.placement(second).is_none());
        let own = b.placement(b.own).expect("the own placement stays");
        assert_eq!(own.part.map(|r| r.copy), Some(mcb1), "it follows the new part");
        assert!(b.lay003().is_empty());
        assert!(sound(&b.s, b.device, "every part replaced").is_empty());
    }
}

/// The second block placed before the first: `layout.place {added}` realises the block it names, the first waits; an
/// added part the device does not have is refused in words.
#[test]
fn the_second_block_placed_first_by_its_number() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, n2] = b.numbers;
        let second = b.place_added(100, n2).expect("block 2 first");
        assert_eq!(b.added_of(second), Some(n2));
        assert_eq!(b.unplaced(), [Some(n1)], "block 1 waits");
        assert!(sound(&b.s, b.device, "block 2 placed first").is_empty());
        let first = b.place(200).expect("then block 1");
        assert_eq!(b.added_of(first), Some(n1));
        let refused = b.place_added(300, 99).expect_err("no added part 99");
        assert!(
            refused
                .to_string()
                .contains("-102F1 has no added part 99 of this part"),
            "{refused}"
        );
        assert!(sound(&b.s, b.device, "then block 1").is_empty());
    }
}

/// The two blocks read apart in every text that names them, in English and in Dutch: their Unplaced devices rows
/// ("-102F1 · EW-GEN-MCB-4 (added part 1)"), EW-LAY-001, the assembly list's note, and a placement's Realised part
/// row, whose choices are one per block and whose choice of the other block realises that one.
#[test]
fn the_two_blocks_read_apart_and_the_realised_part_chooses_one() {
    for (part, copies) in the_parts() {
        let mut b = blocks(part, &copies);
        let [n1, n2] = b.numbers;
        let number = b.number();
        let cat = ew_api::catalogue();
        let labels = |b: &Blocks, lang: &str| -> Vec<String> {
            let wanted = [b.device.as_uuid(), b.part.as_uuid()];
            (b.s.navigator_texts(NavKind::Unplaced).nodes.iter())
                .filter(|n| n.records == wanted)
                .map(|n| cat.text_or_english(&n.label, lang))
                .collect()
        };
        assert_eq!(
            labels(&b, "en-GB"),
            [n1, n2].map(|n| format!("-102F1 \u{b7} {number} (added part {n})"))
        );
        assert_eq!(
            labels(&b, "nl-NL"),
            [n1, n2].map(|n| format!("-102F1 \u{b7} {number} (toegevoegd artikel {n})"))
        );
        let lay001: Vec<String> = (b.findings("EW-LAY-001").iter())
            .map(ew_checks::Finding::message)
            .collect();
        for n in [n1, n2] {
            let named = format!("+CAB-102F1 with its part {number} (added part {n}) is not placed");
            assert!(
                lay001.iter().any(|m| m.starts_with(&named)),
                "{named}: {lay001:?}"
            );
        }
        let csv = ew_api::output::row_export(
            &b.s.query(),
            &ew_api::output::RowExport::Kind("assembly_list".to_owned()),
            None,
        )
        .expect("the assembly list")
        .csv;
        for n in [n1, n2] {
            let note = format!("{number} (added part {n})");
            assert!(
                csv.lines().any(|l| l.contains("-102F1") && l.contains(&note)),
                "{note}: {csv}"
            );
        }

        let first = b.place(100).expect("block 1");
        let id = first.as_uuid();
        let sheet = b.s.property_sheet(&[id]);
        let row = (sheet.sections.iter().flat_map(|s| &s.rows))
            .find(|r| r.key == "placement/derived.realised_part")
            .expect("the Realised part row");
        let ew_api::output::FieldType::Enum { options } = &row.ty else {
            panic!("{:?}", row.ty)
        };
        for n in [n1, n2] {
            assert!(options.contains(&format!("{number} \u{b7} {n}")), "{options:?}");
        }
        let ew_api::output::RowValue::One { text, .. } = &row.value else {
            panic!("{:?}", row.value)
        };
        assert_eq!(text, &format!("{number} \u{b7} {n1}"));
        let words = ew_api::output::realised_part_choice_words(text).expect("its words");
        assert_eq!(
            cat.text_or_english(&words, "nl-NL"),
            format!("{number} (toegevoegd artikel {n1})")
        );
        let cmd =
            b.s.layout_edit(&ew_api::output::LayoutEdit {
                kind: "placement".to_owned(),
                target: id,
                others: Vec::new(),
                row: "derived.realised_part".to_owned(),
                text: format!("{number} \u{b7} {n2}"),
            })
            .expect("the choice compiles");
        b.s.execute(&cmd).expect("the choice commits");
        assert_eq!(b.added_of(first), Some(n2), "the placement realises block 2");
        assert_eq!(b.unplaced(), [Some(n1)]);
        assert!(sound(&b.s, b.device, "block 2 chosen").is_empty());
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
    assert!(sound(&b.s, b.device, "two different added parts placed").is_empty());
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
    assert!(sound(&b.s, device, "a placement without the number").is_empty());
}

/// A project saved before the part uses were told apart (doc 12 §2.3): -102F1 uses its own part twice without a number,
/// as a table import made it, and its own placement stands for the first. On open the second use takes the number 1:
/// both uses are there, the placed one stays placed, the other waits in Unplaced devices and is placed by
/// `layout.place`.
#[test]
fn an_older_project_with_one_part_used_twice_opens_with_both_uses() {
    let probe = common::sample();
    let device = Id::<Device>::from_uuid(probe.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = common::placement_of(&probe, "-102F1");
    let (project, mut records, lib) = common::sample_records();
    let mut part = None;
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == device
        {
            let first = d.parts.first().cloned().expect("its own part");
            part = Some(first.part.copy);
            d.parts.push(first);
        }
    }
    let part = part.expect("-102F1");
    let s = common::session_of(project, records, lib);
    let mut b = Blocks {
        s,
        device,
        part,
        rail: Id::from_uuid(ew_ids::Uuid::nil()),
        own,
        numbers: [1, 1],
    };
    let uses: Vec<(Id<Part>, Option<u16>)> =
        (b.s.query().devices().get(device).expect("-102F1").parts.iter())
            .map(|u| (u.part.copy, u.added))
            .collect();
    assert_eq!(
        uses,
        [(part, None), (part, Some(1))],
        "both uses, the second numbered"
    );
    assert!(b.placement(own).is_some(), "the placed one stays");
    assert_eq!(b.unplaced(), [Some(1)], "the other waits");
    assert!(sound(&b.s, device, "an older project opened").is_empty());
    b.rail = free_rail(&mut b.s);
    let placed = b.place(100).expect("the other placed");
    assert_eq!(b.added_of(placed), Some(1));
    assert!(b.unplaced().is_empty());
    assert!(sound(&b.s, device, "both uses placed").is_empty());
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
    assert!(sound(&b.s, target, "a device joined whole").is_empty());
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
    let device = Id::from_uuid(copy.resolve_reference("tag:-102F1").expect("-102F1"));
    assert!(sound(&copy, device, "the copy").is_empty());
}

/// A use is named by its part and its number (FT-2540), as the window sends it: -102F1 with its own breaker P, a breaker
/// A of the person's own as its own part too (as a table row gives it) and A again as added part 1, the block placed
/// from its Unplaced row and A's own use placed beside it. Replace part… on the block's row changes the block alone,
/// which keeps its number and its placement; a selected placement names its use whole; A's own row refuses P, which the
/// device holds as its own already, in words, and takes another part, its placement following; the others, their
/// numbers and their placements stand throughout.
#[test]
fn replace_part_on_a_row_names_its_use_and_the_others_stand_with_their_placements() {
    use ew_api::{AssignMode, PartPick, PartTarget};
    let mut s = common::sample();
    let rail = free_rail(&mut s);
    let device: Id<Device> = Id::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let own_place = common::placement_of(&s, "-102F1");
    let p = copy_numbered(&s, "EW-GEN-MCB-1");
    let other = copy_numbered(&s, "EW-GEN-MCB-4");
    let (a, doc) = common::own_breaker(&s, "10");
    let a: Id<Part> = a.parse().expect("an ID");
    common::run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [id_json(device)], "part": id_json(a), "copies": [doc]}),
    );
    let uses = |s: &Session| -> Vec<(Id<Part>, Option<u16>)> {
        (s.query().devices().get(device).expect("-102F1").parts.iter())
            .map(|u| (u.part.copy, u.added))
            .collect()
    };
    let mut parts =
        serde_json::to_value(&s.query().devices().get(device).expect("-102F1").parts).expect("JSON");
    let mut own_a = parts[1].clone();
    own_a.as_object_mut().expect("a use").remove("added");
    parts.as_array_mut().expect("a list").insert(1, own_a);
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [id_json(device)], "path": "parts", "value": parts}),
    );
    assert_eq!(uses(&s), [(p, None), (a, None), (a, Some(1))]);

    // Place in the layout from Unplaced: the block's row names its part and its number.
    let space = (s.query().table::<LayoutSpace>().ids().next()).expect("the layout space");
    let row = (s.unplaced(space).into_iter())
        .find(|w| w.device == device)
        .and_then(|w| w.part)
        .expect("the block waits");
    assert_eq!((row.part.copy, row.added), (a, Some(1)));
    let place = |s: &mut Session, added: Option<u16>, mm: i64| -> Id<Placement> {
        let mut params = json!({"device": id_json(device), "part": id_json(a),
            "carrier": {"carrier": id_json(rail)}, "pose": common::rail_at(mm * 10), "mode": "free"});
        if let Some(n) = added {
            params["added"] = json!(n);
        }
        Id::from_uuid(common::made(&common::run_cmd(s, "layout.place", params)))
    };
    let block = place(&mut s, row.added, 200);
    let own_a = place(&mut s, None, 100);
    let stands = |s: &Session, pl: Id<Placement>| {
        let row = s.query().table::<Placement>().get(pl).expect("placed").clone();
        (row.part.as_ref().map(|r| r.copy), row.added)
    };
    assert_eq!(stands(&s, block), (Some(a), Some(1)));
    assert_eq!(stands(&s, own_a), (Some(a), None));
    let own = stands(&s, own_place);

    let replace = |s: &Session, added: Option<u16>, to: Id<Part>| {
        let target = PartTarget::Devices {
            devices: vec![device.as_uuid()],
            mode: AssignMode::Replace {
                from: a.as_uuid(),
                added,
            },
        };
        s.part_pick_command(&target, &PartPick::Held(to.as_uuid()))
            .expect("the command")
    };
    let cmd = replace(&s, Some(1), p);
    s.execute(&cmd).expect("the block replaced");
    assert_eq!(uses(&s), [(p, None), (a, None), (p, Some(1))]);
    assert_eq!(
        stands(&s, block),
        (Some(p), Some(1)),
        "the block's placement follows"
    );
    assert_eq!(stands(&s, own_a), (Some(a), None));
    assert_eq!(stands(&s, own_place), own);
    assert_eq!(
        s.placement_part(block.as_uuid()),
        Some((device.as_uuid(), Some((p.as_uuid(), Some(1))))),
        "a selected placement names its use whole"
    );
    assert!(sound(&s, device, "the block replaced").is_empty());

    // The part dialog foresees the refusal: on A's own row P cannot stand, in words; on A's added row, and another
    // part on the own row, can.
    let own_twice = |added: Option<u16>, to: Id<Part>| {
        let target = PartTarget::Devices {
            devices: vec![device.as_uuid()],
            mode: AssignMode::Replace {
                from: a.as_uuid(),
                added,
            },
        };
        (s.own_twice_text(&target, &PartPick::Held(to.as_uuid()))).map(|t| t.english())
    };
    assert_eq!(
        own_twice(None, p).as_deref(),
        Some("-102F1 has it as its own part already; a device has a part as its own only once")
    );
    assert_eq!(own_twice(Some(1), p), None);
    assert_eq!(own_twice(None, other), None);
    // The command's refusal names the device by its tag and the part, as it stands.
    let steps = s.history().entries().len();
    let cmd = replace(&s, None, p);
    match s.execute(&cmd) {
        Err(CmdError::Rejected { text, .. }) => assert_eq!(
            text.english(),
            "-102F1 has EW-GEN-MCB-1 as its own part already, and a device has a part as its own only once: choose another \
             part, or replace one of its added parts instead"
        ),
        other => panic!("two own P: {other:?}"),
    }
    assert_eq!(s.history().entries().len(), steps, "nothing written");

    let cmd = replace(&s, None, other);
    s.execute(&cmd).expect("A's own use replaced");
    assert_eq!(uses(&s), [(p, None), (other, None), (p, Some(1))]);
    assert_eq!(stands(&s, own_a), (Some(other), None), "its placement follows");
    assert_eq!(stands(&s, block), (Some(p), Some(1)));
    assert_eq!(stands(&s, own_place), own);
    assert!(sound(&s, device, "A's own use replaced").is_empty());
}

/// A cable's cores follow its own part alone: a cable part added to it, or replaced on its added row, leaves its cores
/// as they are (a part with fewer cores than the cable has wires is no refusal there); its own part replaced gives them.
#[test]
fn a_cables_cores_follow_its_own_part_and_never_an_added_one() {
    use ew_api::{AssignMode, PartPick, PartTarget};
    let mut s = common::sample();
    let cable: Id<Device> = Id::from_uuid(s.resolve_reference("tag:-104W1").expect("-104W1"));
    let cores = |s: &Session| -> Vec<(String, Option<ew_schema::Csa>)> {
        let mut out: Vec<_> = (s.query().conductors().iter())
            .filter(|(_, c)| c.cable == cable)
            .map(|(_, c)| (c.core.to_string(), c.csa.clone()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    };
    let own = copy_numbered(&s, "EW-GEN-CBL-6");
    let two = copy_numbered(&s, "EW-GEN-CBL-2");
    let five = copy_numbered(&s, "EW-GEN-CBL-17");
    let uses = |s: &Session| -> Vec<(Id<Part>, Option<u16>)> {
        (s.query().devices().get(cable).expect("-104W1").parts.iter())
            .map(|u| (u.part.copy, u.added))
            .collect()
    };
    assert_eq!(uses(&s), [(own, None)]);
    let before = cores(&s);
    let pick = |s: &mut Session, mode: AssignMode, to: Id<Part>| {
        let target = PartTarget::Devices {
            devices: vec![cable.as_uuid()],
            mode,
        };
        let cmd = (s.part_pick_command(&target, &PartPick::Held(to.as_uuid()))).expect("the command");
        s.execute(&cmd)
    };
    pick(&mut s, AssignMode::Append, two).expect("a cable part added");
    assert_eq!(uses(&s), [(own, None), (two, Some(1))]);
    assert_eq!(cores(&s), before, "an added part gives no cores");
    let added_row = AssignMode::Replace {
        from: two.as_uuid(),
        added: Some(1),
    };
    pick(&mut s, added_row, five).expect("the added row replaced");
    assert_eq!(uses(&s), [(own, None), (five, Some(1))]);
    assert_eq!(cores(&s), before, "nor one replaced");
    let own_row = AssignMode::Replace {
        from: own.as_uuid(),
        added: None,
    };
    pick(&mut s, own_row, five).expect("its own part replaced");
    let given = (s
        .query()
        .parts()
        .get(five)
        .expect("EW-GEN-CBL-17")
        .item
        .sections
        .cable_cores)
        .clone();
    let now = cores(&s);
    assert_ne!(now, before);
    assert!(
        now.iter()
            .all(|(core, csa)| given.iter().any(|g| g.core.as_str() == core && g.csa == *csa)),
        "its own part's cores: {now:?}"
    );
}

/// A module's `plc_module.part_use`, a position among its part uses, names the same use whatever leaves before it: on
/// the valve terminal -201K1 with the uses EX-VTM-8, MCB-1 #1, DO-1 #2 and VTM-1 #3 and its PLC data from DO-1,
/// Remove part on MCB-1 leaves DO-1 the module's part; a use replaced in place keeps it; the module's own use removed
/// clears it and says so; an index that names no use, or a use without PLC data, is EW-PLC-017, with a fix that clears
/// it.
#[test]
fn a_modules_named_part_use_follows_its_use() {
    use ew_api::{AssignMode, PartPick, PartTarget};
    let mut s = common::sample();
    let module: Id<Device> = Id::from_uuid(s.resolve_reference("tag:-201K1").expect("-201K1"));
    let [vtm, mcb, dout, din] =
        ["EW-GEN-VTM-1", "EW-GEN-MCB-1", "EW-GEN-DO-1", "EW-GEN-DI-1"].map(|n| copy_numbered(&s, n));
    // The terminal's own part, made in Parts from the starter's VTM-1.
    let own = copy_numbered(&s, "EX-VTM-8");
    for copy in [mcb, dout, vtm] {
        let target = PartTarget::Devices {
            devices: vec![module.as_uuid()],
            mode: AssignMode::Append,
        };
        let cmd = (s.part_pick_command(&target, &PartPick::Held(copy.as_uuid()))).expect("the command");
        s.execute(&cmd).expect("a part added");
    }
    let set = |s: &mut Session, path: &str, value: Value| {
        common::run_cmd(
            s,
            "fields.set",
            json!({"kind": "device", "targets": [id_json(module)], "path": path, "value": value}),
        )
    };
    set(&mut s, "plc_module.part_use", json!(2));
    let uses = |s: &Session| -> Vec<(Id<Part>, Option<u16>)> {
        (s.query().devices().get(module).expect("-201K1").parts.iter())
            .map(|u| (u.part.copy, u.added))
            .collect()
    };
    assert_eq!(
        uses(&s),
        [(own, None), (mcb, Some(1)), (dout, Some(2)), (vtm, Some(3))]
    );
    let read = |s: &Session| {
        let q = s.query();
        let named = (q
            .devices()
            .get(module)
            .expect("-201K1")
            .aspects
            .plc_module
            .as_ref())
        .and_then(|m| m.part_use);
        (named, ew_derive::module_part(&q, module).map(|(c, _)| c.id))
    };
    assert_eq!(read(&s), (Some(2), Some(dout)));
    // The module's Part use row names the use as the Parts row does, and keeps the number it stores.
    let sheet = s.property_sheet(&[module.as_uuid()]);
    let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .find(|r| r.path == "plc_module.part_use")
        .expect("the Part use row");
    let ew_api::output::RowValue::One { json: stored, text } = &row.value else {
        panic!("one value: {:?}", row.value);
    };
    assert_eq!(stored, &json!(2));
    assert!(
        text == "EW-GEN-DO-1" && row.words.len() == 1,
        "the use by its part's number, not its position: {text}"
    );
    let without = |s: &Session, n: u16| {
        let mut list =
            serde_json::to_value(&s.query().devices().get(module).expect("-201K1").parts).expect("JSON");
        list.as_array_mut()
            .expect("a list")
            .retain(|u| u["added"] != json!(n));
        list
    };
    // Remove part on the use before the module's.
    let list = without(&s, 1);
    let receipt = set(&mut s, "parts", list);
    assert_eq!(read(&s), (Some(1), Some(dout)), "the module keeps its part");
    assert!(
        !receipt
            .outcome
            .notices
            .iter()
            .any(|n| n.key() == "notice-module-part-gone")
    );
    // The module's use replaced in place keeps its place.
    let replace = PartTarget::Devices {
        devices: vec![module.as_uuid()],
        mode: AssignMode::Replace {
            from: dout.as_uuid(),
            added: Some(2),
        },
    };
    let cmd = (s.part_pick_command(&replace, &PartPick::Held(din.as_uuid()))).expect("the command");
    s.execute(&cmd).expect("replaced");
    assert_eq!(
        read(&s),
        (Some(1), Some(din)),
        "the replacing part is the module's"
    );
    // The module's own use removed: cleared, and said.
    let list = without(&s, 2);
    let receipt = set(&mut s, "parts", list);
    assert_eq!(read(&s).0, None);
    assert!(
        receipt
            .outcome
            .notices
            .iter()
            .any(|n| n.key() == "notice-module-part-gone"),
        "{:?}",
        receipt.outcome.notices
    );
    // An index that names no use, then one that names a use without PLC data: EW-PLC-017, the fix clears it.
    let findings = |s: &Session| -> Vec<ew_checks::Finding> {
        ew_checks::run(&s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-PLC-017" && f.targets[0].id == module.cast())
            .collect()
    };
    set(&mut s, "plc_module.part_use", json!(9));
    let [f] = findings(&s).try_into().expect("one finding");
    assert_eq!(f.text.key(), "plc-part-use-none");
    let target = PartTarget::Devices {
        devices: vec![module.as_uuid()],
        mode: AssignMode::Append,
    };
    let cmd = (s.part_pick_command(&target, &PartPick::Held(mcb.as_uuid()))).expect("the command");
    s.execute(&cmd).expect("the breaker again");
    assert_eq!(uses(&s)[2].0, mcb);
    set(&mut s, "plc_module.part_use", json!(2));
    let [f] = findings(&s).try_into().expect("one finding");
    assert!(f.message().contains("EW-GEN-MCB-1"), "{}", f.message());
    let fix = f.fix.expect("a fix");
    common::run_cmd(&mut s, &fix.command, fix.params);
    assert_eq!(read(&s), (None, Some(own)));
    assert!(findings(&s).is_empty());
}

/// A cable's gland and outer diameter come from its own part, never from a cable part added to it, wherever the added
/// use stands among its uses.
#[test]
fn a_cables_gland_is_proposed_from_its_own_part_and_never_an_added_one() {
    use ew_api::{AssignMode, PartPick, PartTarget};
    let mut s = common::sample();
    let cable: Id<Device> = Id::from_uuid(s.resolve_reference("tag:-104W1").expect("-104W1"));
    let own = copy_numbered(&s, "EW-GEN-CBL-6");
    let other = copy_numbered(&s, "EW-GEN-CBL-17");
    let target = PartTarget::Devices {
        devices: vec![cable.as_uuid()],
        mode: AssignMode::Append,
    };
    let cmd = (s.part_pick_command(&target, &PartPick::Held(other.as_uuid()))).expect("the command");
    s.execute(&cmd).expect("a cable part added");
    let mut uses =
        serde_json::to_value(&s.query().devices().get(cable).expect("-104W1").parts).expect("the uses");
    uses.as_array_mut().expect("a list").reverse();
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [id_json(cable)], "path": "parts", "value": uses}),
    );
    let q = s.query();
    let device = q.devices().get(cable).expect("-104W1");
    assert_eq!(device.parts[0].added, Some(1), "the added part stands first");
    assert_eq!(
        ew_derive::layout::cable_part_use(&q, device).map(|p| p.copy),
        Some(own)
    );
}
