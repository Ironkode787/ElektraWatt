// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Part uses told apart (doc 12 §2.3, EW-INV-027) where a project comes from outside the edit path: a project saved
//! before, or edited by hand, opened (the steps on open, each on its own).

use crate::common;
use ew_api::Session;
use ew_ids::{Id, Uuid};
use ew_schema::{Device, LayoutSpace, Part, Placement, Record, ReportBlock};
use serde_json::json;

type Uses = Vec<(Id<Part>, Option<u16>)>;

/// The part uses of `device`: copy and added-part number.
fn uses(s: &Session, device: Id<Device>) -> Uses {
    (s.query().devices().get(device).expect("the device").parts.iter())
        .map(|u| (u.part.copy, u.added))
        .collect()
}

/// The placement `p`'s added-part number.
fn added(s: &Session, p: Id<Placement>) -> Option<u16> {
    s.query().table::<Placement>().get(p).expect("the placement").added
}

/// The added-part numbers of `device`'s uses that wait in Unplaced devices.
fn unplaced(s: &Session, device: Id<Device>) -> Vec<Option<u16>> {
    let space = (s.query().table::<LayoutSpace>().ids().next()).expect("the layout space");
    (s.unplaced(space).iter())
        .filter(|w| w.device == device)
        .map(|w| w.part.as_ref().and_then(|u| u.added))
        .collect()
}

/// The placements EW-LAY-003 names: those that realise no use.
fn realise_nothing(s: &Session) -> Vec<Uuid> {
    (ew_checks::run(&s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online).findings)
        .into_iter()
        .filter(|f| f.rule == "EW-LAY-003")
        .flat_map(|f| f.targets)
        .filter(|t| t.kind == ew_schema::Kind::Placement)
        .map(|t| t.id.as_uuid())
        .collect()
}

/// What the steps on open change when the project opens again: nothing, once they have run.
fn a_second_open(s: &Session) -> usize {
    ew_commands::normalise::steps_on_open(s.world().model.clone()).1.len()
}

/// The sample's records with -102F1's part uses replaced by `parts` (each a copy, `own` for -102F1's own part and `b`
/// for -101F1's, and a number) and the placements `extra` of -102F1 added: copies of its own placement, further along,
/// naming the part and number given, each with the ID [`made`] gives its last digits (after the sample's IDs), edited
/// by `edit`; then opened. Returns the session, -102F1 and the two copies.
fn opened(
    parts: &[(&str, Option<u16>)],
    extra: &[(u8, &str, Option<u16>)],
    edit: impl FnOnce(&mut ew_schema::Project, &mut Vec<Record>),
) -> (Session, Id<Device>, Id<Part>, Id<Part>) {
    let probe = common::sample();
    let device = Id::<Device>::from_uuid(probe.resolve_reference("tag:-102F1").expect("-102F1"));
    let other = Id::<Device>::from_uuid(probe.resolve_reference("tag:-101F1").expect("-101F1"));
    let own_place = common::placement_of(&probe, "-102F1");
    let own = probe.query().devices().get(device).expect("-102F1").parts[0].part.copy;
    let b = probe.query().devices().get(other).expect("-101F1").parts[0].part.copy;
    let (mut project, mut records, lib) = common::sample_records();
    let copy = |name: &str| if name == "own" { own } else { b };
    let mut placed = Vec::new();
    for r in &mut records {
        match r {
            Record::Device(d) if d.id == device => {
                let first = d.parts[0].clone();
                d.parts = (parts.iter())
                    .map(|(name, n)| {
                        let mut u = first.clone();
                        u.part.copy = copy(name);
                        u.added = *n;
                        u
                    })
                    .collect();
            }
            Record::Placement(p) if p.id == own_place => {
                let mut x = p.clone();
                for (last, name, n) in extra {
                    x.id = made(*last);
                    x.part = Some(ew_schema::PartRef::new(copy(name)));
                    x.added = *n;
                    x.pose.t[0].0 += 40_000_000;
                    placed.push(Record::Placement(x.clone()));
                }
            }
            _ => {}
        }
    }
    records.extend(placed);
    edit(&mut project, &mut records);
    (common::session_of(project, records, lib), device, own, b)
}

/// The placement made by [`opened`] with the last two hex digits `last`.
fn made(last: u8) -> Id<Placement> {
    Id::from_uuid(Uuid::from_u128(0x019f_0000_0000_7000_8000_0000_0000_2500 + u128::from(last)))
}

/// A project edited by hand: -102F1 uses its own part twice without a number and -101F1's part twice under the number
/// 1, its legend lists hold a first folio and a section, its settings `wire_default`. Each step on open takes its own:
/// the uses are told apart (the first of each keeps what it had, the later ones take the lowest free numbers), the legend
/// lists follow their layout pages, the setting is gone; -102F1 then takes an edit, and a second open changes nothing.
#[test]
fn a_number_given_twice_takes_its_step_beside_the_other_steps_on_open() {
    let (mut s, device, own, b) = opened(
        &[("own", None), ("own", None), ("b", Some(1)), ("b", Some(1))],
        &[],
        |project, records| {
            project.settings.extra.insert("wire_default".to_owned(), json!({"csa": "4"}));
            let section = (records.iter())
                .find_map(|r| match r {
                    Record::Section(x) => Some(x.id),
                    _ => None,
                })
                .expect("a section");
            for r in records {
                if let Record::ReportBlock(x) = r
                    && x.layout_page.is_some()
                {
                    x.first_folio = Some(902);
                    x.section = Some(section);
                }
            }
        },
    );
    assert_eq!(
        uses(&s, device),
        [(own, None), (own, Some(2)), (b, Some(1)), (b, Some(3))],
        "the part uses told apart"
    );
    let legends: Vec<(Option<u32>, bool)> = (s.query().table::<ReportBlock>().iter())
        .filter(|(_, x)| x.layout_page.is_some())
        .map(|(_, x)| (x.first_folio, x.section.is_some()))
        .collect();
    assert!(!legends.is_empty() && legends.iter().all(|l| *l == (None, false)), "the legend lists: {legends:?}");
    assert!(!s.query().project().settings.extra.contains_key("wire_default"), "the setting");
    assert_eq!(a_second_open(&s), 0, "a second open changes nothing");
    common::run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [device.to_string()], "part": b.to_string()}),
    );
    assert_eq!(uses(&s, device).last(), Some(&(b, Some(4))), "an edit of -102F1 is taken");
}

/// A number given three times: the first keeps it, the others take the next free numbers, in order.
#[test]
fn a_number_given_three_times_takes_the_next_free_numbers() {
    let (s, device, own, b) = opened(
        &[("own", None), ("b", Some(1)), ("b", Some(1)), ("b", Some(1))],
        &[],
        |_, _| {},
    );
    assert_eq!(
        uses(&s, device),
        [(own, None), (b, Some(1)), (b, Some(2)), (b, Some(3))]
    );
    assert_eq!(a_second_open(&s), 0);
}

/// Two uses that shared the number 1, each with a placement naming it: the first by ID realised the first use and
/// still does; the second realised nothing, as before (EW-LAY-003), and the use that took the number 2 waits.
#[test]
fn two_placements_of_two_uses_that_shared_a_number_keep_what_they_realised() {
    let (s, device, own, b) = opened(
        &[("own", None), ("b", Some(1)), ("b", Some(1))],
        &[(1, "b", Some(1)), (2, "b", Some(1))],
        |_, _| {},
    );
    assert_eq!(uses(&s, device), [(own, None), (b, Some(1)), (b, Some(2))]);
    assert_eq!((added(&s, made(1)), added(&s, made(2))), (Some(1), Some(1)));
    assert_eq!(realise_nothing(&s), [made(2).as_uuid()]);
    assert_eq!(unplaced(&s, device), [Some(2)]);
    assert_eq!(a_second_open(&s), 0);
}
