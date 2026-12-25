// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Part uses told apart (doc 12 §2.3, EW-INV-027) where a project comes from outside the edit path: a project saved
//! before, or edited by hand, opened (the steps on open, each on its own); the tables `ew import csv` writes; a part
//! made as a person makes one, given to a device twice and listed again by a script.

use std::collections::BTreeMap;
use std::path::Path;

use crate::common;
use ew_api::Session;
use ew_api::import::{ImportMode, StarterLibrary, create_project, import_tables, read_tables};
use ew_ids::{Id, Uuid};
use ew_schema::{Device, LayoutSpace, Part, Placement, Record, ReportBlock};
use serde_json::{Value, json};

type Uses = Vec<(Id<Part>, Option<u16>)>;

/// The part uses of `device`: copy and added-part number.
fn uses(s: &Session, device: Id<Device>) -> Uses {
    (s.query().devices().get(device).expect("the device").parts.iter())
        .map(|u| (u.part.copy, u.added))
        .collect()
}

/// The text of the Parts row in Properties of `devices` (its English, which the command line prints).
fn parts_row(s: &Session, devices: &[Id<Device>]) -> String {
    let sheet = s.property_sheet(&devices.iter().map(|d| d.as_uuid()).collect::<Vec<_>>());
    let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .find(|r| r.key == "device/parts")
        .expect("the Parts row");
    match &row.value {
        ew_api::output::RowValue::One { text, .. } => text.clone(),
        other => panic!("{other:?}"),
    }
}

/// The placement `p`'s added-part number.
fn added(s: &Session, p: Id<Placement>) -> Option<u16> {
    s.query()
        .table::<Placement>()
        .get(p)
        .expect("the placement")
        .added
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
    ew_commands::normalise::steps_on_open(s.world().model.clone(), &|_, _| None, &|_| None)
        .1
        .len()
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
    let own = probe.query().devices().get(device).expect("-102F1").parts[0]
        .part
        .copy;
    let b = probe.query().devices().get(other).expect("-101F1").parts[0]
        .part
        .copy;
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
    Id::from_uuid(Uuid::from_u128(
        0x019f_0000_0000_7000_8000_0000_0000_2500 + u128::from(last),
    ))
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
            project
                .settings
                .extra
                .insert("wire_default".to_owned(), json!({"csa": "4"}));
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
    assert!(
        !legends.is_empty() && legends.iter().all(|l| *l == (None, false)),
        "the legend lists: {legends:?}"
    );
    assert!(
        !s.query().project().settings.extra.contains_key("wire_default"),
        "the setting"
    );
    assert_eq!(a_second_open(&s), 0, "a second open changes nothing");
    common::run_cmd(
        &mut s,
        "part.assign",
        json!({"devices": [device.to_string()], "part": b.to_string()}),
    );
    assert_eq!(
        uses(&s, device).last(),
        Some(&(b, Some(4))),
        "an edit of -102F1 is taken"
    );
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

/// A second part used twice without a number, each use placed: the second use takes the number 1 and its placement
/// (the second by ID) names it; both stay placed, nothing waits and nothing realises nothing.
#[test]
fn a_second_part_used_twice_with_two_placements_keeps_both_placed() {
    let (s, device, own, b) = opened(
        &[("own", None), ("b", None), ("b", None)],
        &[(1, "b", None), (2, "b", None)],
        |_, _| {},
    );
    assert_eq!(uses(&s, device), [(own, None), (b, None), (b, Some(1))]);
    assert_eq!((added(&s, made(1)), added(&s, made(2))), (None, Some(1)));
    assert!(realise_nothing(&s).is_empty());
    assert!(unplaced(&s, device).is_empty());
    assert_eq!(a_second_open(&s), 0);
}

/// The own part used three times, the own placement and a second one naming the part: the later uses take 1 and 2;
/// the own placement stays the device's, the second realised nothing before and realises nothing now, and both
/// numbered uses wait.
#[test]
fn three_uses_of_the_own_part_take_two_numbers() {
    let (s, device, own, _) = opened(
        &[("own", None), ("own", None), ("own", None)],
        &[(3, "own", None)],
        |_, _| {},
    );
    assert_eq!(uses(&s, device), [(own, None), (own, Some(1)), (own, Some(2))]);
    assert_eq!(added(&s, made(3)), None);
    assert_eq!(realise_nothing(&s), [made(3).as_uuid()]);
    assert_eq!(unplaced(&s, device), [Some(1), Some(2)]);
    assert_eq!(a_second_open(&s), 0);
}

/// The table rows that give a device, a terminal and a cable a part twice: the project `ew import csv` writes holds
/// the second use numbered, read from its files before any session opens it.
#[test]
fn the_tables_project_holds_its_second_uses_numbered() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let work = ew_testdir::Tmp::new("ew-api-part-uses-tables");
    let tables = work.join("tables");
    std::fs::create_dir_all(&tables).unwrap();
    let twice = [
        ("devices.csv", "-102F1,", "A9F78116"),
        ("devices.csv", "-3W1,", "6XV1830-0EH10"),
        ("terminals.csv", "-X1031:1,", "PT 2.5-TWIN"),
    ];
    for e in std::fs::read_dir(repo.join("fixtures/tables")).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let mut text = std::fs::read_to_string(&p).unwrap();
        for (file, row, part) in twice {
            if file == name {
                let line = (text.lines()).find(|l| l.starts_with(row)).expect(row).to_owned();
                assert!(line.contains(&format!(",{part},")), "{line}");
                text = text.replace(
                    &line,
                    &line.replace(&format!(",{part},"), &format!(",{part};{part},")),
                );
            }
        }
        std::fs::write(tables.join(&name), text).unwrap();
    }
    let library = StarterLibrary::from_dir(&repo.join("content")).expect("the starter content");
    let batch =
        import_tables(&read_tables(&tables).unwrap(), &library, ImportMode::Strict).expect("imported");
    let twice_in_batch: Vec<String> = (batch.records.iter())
        .filter_map(|r| match r {
            Record::Device(d) if d.parts.len() == 2 && d.parts[0].part.copy == d.parts[1].part.copy => {
                Some(d.id.to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(twice_in_batch.len(), 3, "the three rows");
    let out = work.join("new.ew");
    let mut store = ew_api::StoreOptions::new(env!("CARGO_PKG_VERSION"));
    store.state_dir = None;
    create_project(&batch, &out, store).expect("written");
    let mut written: BTreeMap<String, Vec<Option<u64>>> = BTreeMap::new();
    let mut stack = vec![out];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "jsonl") {
                for line in std::fs::read_to_string(&p).unwrap().lines() {
                    let v: Value = serde_json::from_str(line).unwrap();
                    if v["$k"] == "device" && twice_in_batch.iter().any(|id| v["id"] == json!(id)) {
                        let numbers = (v["parts"].as_array().unwrap().iter())
                            .map(|u| u.get("added").and_then(Value::as_u64))
                            .collect();
                        written.insert(v["id"].as_str().unwrap().to_owned(), numbers);
                    }
                }
            }
        }
    }
    assert_eq!(written.len(), 3);
    assert!(written.values().all(|n| *n == [None, Some(1)]), "{written:?}");
}

/// A part made as a person makes one (the Parts place's draft and its command), given to -102F1 twice by Add part…
/// (`part.assign` mode `append`): the numbers 1 and 2; a script that lists it twice more without a number
/// (`fields.set` of `parts`): the first stands as a part of the device's own of another copy, the second takes 3.
#[test]
fn a_part_of_ones_own_given_twice_and_listed_again_is_told_apart() {
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (f, v) in [
        ("manufacturer", "Acme"),
        ("part_number", "OWN-AUX-11"),
        ("kind", "device"),
        ("mech.width", "9"),
        ("mech.height", "45"),
        ("mech.mount_kind", "ts35x7_5"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let command = s.new_part_command(&d).expect("the new part's command").command;
    common::run_cmd(&mut s, &command.name, command.params.clone());
    let part = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "OWN-AUX-11")
        .map(|(id, _)| id)
        .expect("the part in the project");
    let device = Id::<Device>::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let own = uses(&s, device)[0];
    for _ in 0..2 {
        common::run_cmd(
            &mut s,
            "part.assign",
            json!({"devices": [device.to_string()], "part": part.to_string()}),
        );
    }
    assert_eq!(uses(&s, device), [own, (part, Some(1)), (part, Some(2))]);
    let one = parts_row(&s, &[device]);
    assert!(
        one.ends_with(" × 1 · OWN-AUX-11 (added part 1) × 1 · OWN-AUX-11 (added part 2) × 1"),
        "the Parts row reads the two apart: {one}"
    );
    // A selection whose devices hold the same uses reads them as one device does.
    let other = Id::<Device>::from_uuid(s.resolve_reference("tag:-101F1").expect("-101F1"));
    let same =
        serde_json::to_value(&s.query().devices().get(device).expect("-102F1").parts).expect("its uses");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [other.to_string()], "path": "parts", "value": same}),
    );
    assert_eq!(parts_row(&s, &[device, other]), one);
    common::add_part_use_to(&mut s, device.as_uuid(), part.as_uuid(), "1");
    common::add_part_use_to(&mut s, device.as_uuid(), part.as_uuid(), "1");
    assert_eq!(
        uses(&s, device),
        [
            own,
            (part, Some(1)),
            (part, Some(2)),
            (part, None),
            (part, Some(3))
        ]
    );
    // A selection whose devices now hold different uses reads each device's uses as that device alone does.
    let sheet = s.property_sheet(&[device.as_uuid(), other.as_uuid()]);
    let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .find(|r| r.key == "device/parts")
        .expect("the Parts row");
    let ew_api::output::RowValue::Varies { texts, .. } = &row.value else {
        panic!("{:?}", row.value)
    };
    let mut alone = vec![parts_row(&s, &[device]), parts_row(&s, &[other])];
    alone.sort_by(|a, b| ew_mltext::natural_cmp(a, b).then_with(|| a.cmp(b)));
    assert_eq!(*texts, alone);
    assert!(texts.iter().all(|t| t.contains("(added part 1)")), "{texts:?}");
}
