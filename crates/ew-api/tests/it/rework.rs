// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list (doc 13 §3.5) against a released copy of the sample.
//!
//! - `the_rework_list_since_v1_0_lists_the_fitters_work`: a copy of the sample released as V1.0, compared with the
//!   sample changed afterwards (-104E2 removed with its wires, 104.5 moved from the DI module's input 2 to 4, 101.7
//!   made 2.5 mm², 103.2's length typed 900 mm, longer than its way, a pushbutton -102S3 added with two wires): the rows are
//!   `tests/expected/rework.csv` (`EW_BLESS=1` writes it). 104.8, which takes 104.6's number, is no row.
//! - `another_part_and_another_tube_number_are_on_the_list`: the parts and the tubes, with the labels they ask for.
//! - `the_release_is_found_by_its_revision`: the released copy finds V1.0's archive beside it, and a file of that name
//!   that is another archive is refused in words.

use crate::common;
use crate::release::{NoGit, options, store_options};

use std::path::{Path, PathBuf};

use ew_api::{
    AnyCommand, Approval, Origin, Recovery, ReleaseContext, ReworkBase, ReworkError, Session, SessionOptions,
    Submit,
};
use ew_derive::{FunctionCps, Q, ReworkAction, ReworkSubject};
use ew_ids::{Id, Uuid};
use ew_mltext::Ident;
use ew_schema::{
    Connection, Date, Device, Endpoint, Function, NumberSpec, PartyRole, Record, Representation,
};
use ew_units::{Dec3, Nm};
use serde_json::json;

fn expected() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/expected/rework.csv"))
}

/// A copy of the sample in `base`, its revision V1.0 approved by a checker and released, its archive in the default
/// root beside it; the copy's directory.
fn released_copy(base: &Path) -> PathBuf {
    let (dir, state) = (base.join("sample.ew"), base.join("state"));
    common::copy_dir(Path::new(ew_testdir::SAMPLE), &dir);
    let (mut s, report) = Session::open(
        &dir,
        store_options(&state),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the copy opens");
    let integrity = ew_api::integrity_items(&report);
    let mut parties = serde_json::to_value(&s.query().project().parties).expect("the parties");
    parties
        .as_array_mut()
        .expect("a list")
        .push(serde_json::json!({"role": "checker", "name": "Test office"}));
    s.execute_with(
        &AnyCommand {
            name: "fields.set".into(),
            params: serde_json::json!({
                "kind": "project", "targets": [s.query().project().id.to_string()], "path": "parties",
                "value": parties,
            }),
        },
        Submit::from(Origin::Gui),
    )
    .expect("a checker");
    let revision = s
        .query()
        .table::<ew_schema::Revision>()
        .ids()
        .next()
        .expect("V1.0");
    s.execute_with(
        &AnyCommand {
            name: "revision.set_author".into(),
            params: serde_json::json!({"revision": revision.to_string(), "role": "author"}),
        },
        Submit::from(Origin::Gui),
    )
    .expect("its author");
    s.save().expect("saved");
    let approval = Approval {
        label: "V1.0".into(),
        checker: PartyRole::Checker,
        date: Date::new(2026, 11, 20).expect("a date"),
        waivers_ack: Vec::new(),
    };
    s.approve(&approval, &integrity).expect("approved");
    s.save().expect("the sign-off saves");
    let context = ReleaseContext {
        label: "V1.0".into(),
        date: Date::new(2026, 11, 20).expect("a date"),
    };
    s.release(&context, &integrity, &options(&NoGit, None))
        .expect("released");
    s.close();
    dir
}

/// The archive a release of V1.0 writes beside the copy `dir`.
fn archive_of(dir: &Path) -> PathBuf {
    dir.with_extension("ew-archive").join("V1.0.ewarchive")
}

/// A project archive is a state of the project as a release's archive is: the list against the one exported from the
/// released copy is the list against the release. A file that is none is refused, and one that is not there says so.
#[test]
fn the_rework_list_compares_with_a_project_archive() {
    let base = ew_testdir::Tmp::new("ew-rework-ewz");
    let dir = released_copy(&base);
    let (then, _) = Session::open_read_only(&dir, "test").expect("the released copy opens");
    let file = base.join("before the change.ewz");
    std::fs::write(&file, then.export_ewz().expect("exported").bytes).expect("written");
    let now = changed_sample();
    let list = |file: PathBuf| {
        now.rework(&ReworkBase::File(file))
            .map(|r| now.rework_csv(&r))
            .map_err(|e| ew_api::output::rework_refusal(&e).key())
    };
    let since = list(file.clone()).expect("the project archive opens");
    assert_eq!(
        since,
        list(archive_of(&dir)).expect("the release's archive opens")
    );
    assert!(since.contains("data,Remove device,-104E2,"), "{since}");
    // It is no release: the label files of the change go by the file's name, not by the last release in it.
    let labels = now
        .label_files(
            &ew_api::LabelScope::Changes(ReworkBase::File(file.clone())),
            None,
            None,
        )
        .expect("the label files");
    assert!(
        labels
            .iter()
            .all(|f| f.name.contains("since before") && !f.name.contains("since V1.0")),
        "{:?}",
        labels.iter().map(|f| &f.name).collect::<Vec<_>>()
    );
    std::fs::write(&file, b"no archive").expect("written");
    assert_eq!(list(file), Err("rework-not-an-archive"));
    assert_eq!(list(base.join("missing.ewz")), Err("rework-not-opened"));
}

/// Where a breaker is exchanged the list names each wire that stays on it, an end a row: it comes off the old one and
/// goes back on the new one, and no row reads as a new or a removed wire. A cable that is exchanged names the gland it
/// goes through; its cores are new and have no such row.
#[test]
fn the_wires_that_stay_on_an_exchanged_device_come_off_and_go_back_on() {
    let base = ew_testdir::Tmp::new("ew-rework-reconnect");
    let file = base.join("before.ewz");
    let sample = common::sample();
    std::fs::write(&file, sample.export_ewz().expect("exported").bytes).expect("written");
    let (breaker, (own, mut part)) = (device(&sample, "-102F1"), common::own_breaker(&sample, "16"));
    // The breaker of the person's own names its first clamp another way.
    part["cp_pattern"][0]["designation"] = json!("IN");
    let hashed = |doc: &serde_json::Value| {
        let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
        json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).expect("a hash")).to_string())
    };
    part["sha256"] = hashed(&part);
    let cable = device(&sample, "-104W1");
    let (project, mut records, mut lib) = common::sample_records();
    lib.push(ew_schema::LibDocument::from_value(part).expect("a part document"));
    // The cable's part with a number of the person's own: as thick, so through the same gland.
    let mut thick = (lib.iter())
        .filter_map(|d| serde_json::to_value(d).ok())
        .find(|d| d["part_number"] == "EW-GEN-CBL-6")
        .expect("the cable's part");
    let (library, item) = (Uuid::from_u128(0xc1), Uuid::from_u128(0xc2));
    let copy: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    thick["id"] = json!(copy.to_string());
    thick["library_id"] = json!(library.to_string());
    thick["item_id"] = json!(item.to_string());
    thick["part_number"] = json!("OWN-CBL");
    thick["sha256"] = hashed(&thick);
    lib.push(ew_schema::LibDocument::from_value(thick).expect("a part document"));
    for r in &mut records {
        match r {
            Record::Device(d) if d.id == breaker => d.parts[0].part.copy = own.parse().expect("an ID"),
            Record::Device(d) if d.id == cable => d.parts[0].part.copy = copy,
            _ => {}
        }
    }
    let now = common::session_of(project, records, lib);
    let rework = now.rework(&ReworkBase::File(file)).expect("the archive opens");
    let list = now.rework_csv(&rework);
    let rows: Vec<&str> = (list.lines())
        .filter(|l| l.starts_with("data,Take off and connect again,"))
        .collect();
    // A clamp the new part names another way is named as it was too.
    let renamed: Vec<&&str> = rows.iter().filter(|r| r.contains("IN")).collect();
    assert!(!renamed.is_empty(), "{rows:?}");
    for row in renamed {
        assert!(
            row.contains("from -102F1:1 to -102F1:IN, the wire stays"),
            "{row}"
        );
    }
    // The tubes and bus cables have no such row, and the list says so.
    assert!(
        list.contains(
            "a tube or a bus cable that must be taken off and put back when its device is replaced"
        ),
        "{list}"
    );
    let q = now.query();
    let ends: Vec<String> = (q.get::<ew_derive::WireRecordSet>(()).iter())
        .flat_map(|w| w.wire.ends.map(|e| e.cp))
        .filter(|cp| q.functions().get(cp.function).and_then(|f| f.device) == Some(breaker))
        .map(|cp| ew_derive::cp_label(&q, cp))
        .collect();
    assert!(!ends.is_empty());
    assert_eq!(rows.len(), ends.len(), "{list}");
    for end in &ends {
        let says = match end.strip_suffix(":IN") {
            Some(tag) => format!("from {tag}:1 to {end}, the wire stays"),
            None => format!("at {end}, the wire stays"),
        };
        assert!(rows.iter().any(|r| r.contains(&says)), "{says}: {rows:?}");
    }
    assert!(
        !list
            .lines()
            .any(|l| l.starts_with("data,Add,") || l.starts_with("data,Pull,")),
        "{list}"
    );
    let replaced =
        (list.lines().find(|l| l.starts_with("data,Replace cable,-104W1,"))).expect("the cable's row");
    assert!(replaced.contains("open gland "), "{replaced}");
    assert!(
        replaced.contains(" and close it again on the new cable"),
        "{replaced}"
    );
}

/// A breaker that keeps its tag and gets a part a person made himself is on the list, and so is a tube that a new page
/// number marks anew; the labels of the change hold the breaker's and both markers of the tube. The list says what it
/// does not compare, and says it too where it has no work.
#[test]
fn another_part_and_another_tube_number_are_on_the_list() {
    let base = ew_testdir::Tmp::new("ew-rework-parts");
    let file = base.join("before.ewz");
    let sample = common::sample();
    std::fs::write(&file, sample.export_ewz().expect("exported").bytes).expect("written");
    let (breaker, (own, part)) = (device(&sample, "-102F1"), common::own_breaker(&sample, "16"));
    let (project, mut records, mut lib) = common::sample_records();
    lib.push(ew_schema::LibDocument::from_value(part).expect("a part document"));
    for r in &mut records {
        match r {
            Record::Device(d) if d.id == breaker => d.parts[0].part.copy = own.parse().expect("an ID"),
            Record::Page(p) if p.folio.number == 201 => p.folio.number = 210,
            _ => {}
        }
    }
    let now = common::session_of(project, records, lib);
    let against = ReworkBase::File(file);
    let rework = now.rework(&against).expect("the archive opens");
    let list = now.rework_csv(&rework);
    let row = |start: &str| {
        (list.lines().find(|l| l.starts_with(start))).unwrap_or_else(|| panic!("no {start}: {list}"))
    };
    let replaced = row("data,Replace device,-102F1,");
    assert!(replaced.contains("part EW-GEN-MCB-1 → OWN-MCB-C16"), "{replaced}");
    let tube = row("data,Re-mark,210.1,");
    assert_eq!(tube.matches("201.1 → 210.1").count(), 2, "{tube}");
    // The work counts the markers to write anew, not their rows.
    let markers: usize = (list.lines().filter(|l| l.starts_with("data,Re-mark,")))
        .map(|l| l.matches("marker at ").count())
        .sum();
    assert_eq!(rework.markers, markers);
    let rows = rework.counts.iter().find(|(a, _)| *a == ReworkAction::Remark);
    assert!(rows.is_some_and(|(_, n)| *n < markers), "{rows:?}, {markers}");
    // What it does not compare stands on it.
    assert!(row("heading,\"Not on this list").contains("the hinge side of a door; "));
    let labels = now
        .label_files(&ew_api::LabelScope::Changes(against), None, None)
        .expect("the label files");
    let of = |set: ew_derive::LabelSet| {
        (labels.iter().filter(|f| f.set == set))
            .flat_map(|f| f.names(None).into_iter().zip(f.why.clone()))
            .collect::<Vec<_>>()
    };
    let breaker = of(ew_derive::LabelSet::DeviceLabels)
        .into_iter()
        .find(|(n, _)| n.contains("-102F1"))
        .expect("the breaker's label");
    assert_eq!(breaker.1, ew_api::LabelWhy::Replaced);
    let tubes = of(ew_derive::LabelSet::TubeMarkers);
    assert_eq!(
        tubes.iter().filter(|(n, _)| n.ends_with(" 210.1")).count(),
        2,
        "{tubes:?}"
    );
}

/// A tube whose length nobody typed, in a project without estimates, says that its length is missing, as on every list
/// (doc 09 §3.6): no line of the rework list explains a dash.
#[test]
fn a_tube_without_a_length_says_so() {
    let base = ew_testdir::Tmp::new("ew-rework-tube");
    let file = base.join("before.ewz");
    std::fs::write(&file, common::sample().export_ewz().expect("exported").bytes).expect("written");
    let (mut project, mut records, lib) = common::sample_records();
    project.settings.fluid.estimates = Default::default();
    for r in &mut records {
        match r {
            Record::Page(p) if p.folio.number == 201 => p.folio.number = 210,
            Record::Connection(c) => {
                if let ew_schema::ConnectionKind::Fluid(line) = &mut c.kind {
                    line.length = ew_schema::LengthSource::Missing;
                }
            }
            _ => {}
        }
    }
    let now = common::session_of(project, records, lib);
    let list = now.rework_csv(&now.rework(&ReworkBase::File(file)).expect("the archive opens"));
    let tube =
        (list.lines().find(|l| l.starts_with("data,Re-mark,210.1,"))).unwrap_or_else(|| panic!("{list}"));
    assert!(tube.contains(",length missing,"), "{tube}");
}

/// A device and a cable that go in say what the workshop needs: the device its place and its part, the cable its type
/// and, in the column of the wires' lengths, its own: the millimetres typed, else the words every list has for a length
/// from the part or a missing one.
#[test]
fn a_new_device_and_a_new_cable_name_their_part_their_place_and_their_length() {
    let base = ew_testdir::Tmp::new("ew-rework-new");
    let (dir, file) = (base.join("sample.ew"), base.join("before.ewz"));
    common::copy_dir(Path::new(ew_testdir::SAMPLE), &dir);
    let (mut before, _) = Session::open(
        &dir,
        store_options(&base.join("state")),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the copy opens");
    let (contactor, cable) = (device(&before, "-102Q1"), device(&before, "-103W1"));
    before
        .execute_with(
            &AnyCommand {
                name: "fields.set".into(),
                params: json!({
                    "kind": "device", "targets": [contactor.to_string(), cable.to_string()], "path": "state",
                    "value": "not_fitted",
                }),
            },
            Submit::from(Origin::Gui),
        )
        .expect("both are taken out of the state before");
    before.save().expect("saved");
    std::fs::write(&file, before.export_ewz().expect("exported").bytes).expect("written");
    let now = |length: ew_schema::LengthSource| {
        let (project, mut records, lib) = common::sample_records();
        for r in &mut records {
            if let Record::Device(d) = r
                && d.id == cable
                && let Some(c) = &mut d.aspects.cable
            {
                c.length = length.clone();
            }
        }
        common::session_of(project, records, lib)
    };
    let row = |now: &Session, start: &str| {
        let list = now.rework_csv(
            &now.rework(&ReworkBase::File(file.clone()))
                .expect("the archive opens"),
        );
        (list.lines().find(|l| l.starts_with(start)).map(str::to_owned))
            .unwrap_or_else(|| panic!("no {start}: {list}"))
    };
    let typed = now(ew_schema::LengthSource::Manual(Nm(8_000_000_000)));
    let mounted = row(&typed, "data,Mount device,-102Q1,");
    assert!(
        mounted.contains("Mounting plate, page 902") && mounted.contains("; EW-GEN-CON-1"),
        "{mounted}"
    );
    let added = row(&typed, "data,Add cable,-103W1,");
    assert!(added.contains("EW-GEN-CBL-"), "{added}");
    for (length, printed) in [
        (ew_schema::LengthSource::Manual(Nm(8_000_000_000)), ",8000,"),
        (ew_schema::LengthSource::Missing, ",length missing,"),
        (ew_schema::LengthSource::FromPart, ",from part,"),
    ] {
        let added = row(&now(length), "data,Add cable,-103W1,");
        assert!(added.contains(printed), "{printed}: {added}");
    }
}

/// A bridge that is gone comes off its strip: the row names the strip and the terminals the bridge joined.
#[test]
fn a_bridge_that_is_gone_comes_off_its_strip() {
    let base = ew_testdir::Tmp::new("ew-rework-bridge");
    let file = base.join("before.ewz");
    let sample = common::sample();
    std::fs::write(&file, sample.export_ewz().expect("exported").bytes).expect("written");
    let q = sample.query();
    let (strip, bridge) = q
        .devices()
        .ids()
        .find_map(|d| Some((d, q.get::<ew_derive::StripBridges>(d).first()?.clone())))
        .expect("a strip with a bridge");
    let (tag, terminals) = (ew_derive::short_tag(&q, strip), bridge.designations(&q));
    // The part stands in brackets: the terminals before it are a list of their own.
    let part = (bridge.part.as_ref())
        .map(|p| format!(" ({})", ew_derive::printed_number(&q, p)))
        .expect("the sample's bridge has a part");
    drop(q);
    let (project, mut records, lib) = common::sample_records();
    records.retain(|r| !matches!(r, Record::Connection(c) if bridge.connections.contains(&c.id)));
    let now = common::session_of(project, records, lib);
    let list = now.rework_csv(&now.rework(&ReworkBase::File(file)).expect("the archive opens"));
    let row = (list.lines())
        .find(|l| l.starts_with(&format!("data,Change parts,{tag},")))
        .unwrap_or_else(|| panic!("{list}"));
    let said = format!("take off the bridge {}, {}{part}", terminals.0, terminals.1);
    assert!(row.contains(&said), "{said}: {row}");
}

/// Two wires that change cores are a row each, and the labels of the change hold the markers at their ends in the
/// cabinet: the cores those sat on are other wires now. A device that gets its first part is not mounted, and its
/// label is new.
#[test]
fn a_wire_on_another_core_and_a_first_part_have_their_labels() {
    let base = ew_testdir::Tmp::new("ew-rework-cores");
    let file = base.join("before.ewz");
    let (dir, state) = (base.join("sample.ew"), base.join("state"));
    common::copy_dir(Path::new(ew_testdir::SAMPLE), &dir);
    let (mut sample, _) = Session::open(
        &dir,
        store_options(&state),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the copy opens");
    let lamp = device(&sample, "-102E1");
    // Two wires of one cable, by their connections and cores.
    let (first, second) = {
        let q = sample.query();
        let mut of: std::collections::BTreeMap<Id<Device>, Vec<_>> = std::collections::BTreeMap::new();
        for r in q.get::<ew_derive::WireRecordSet>(()).iter() {
            if let Some(c) = r.wire.core {
                let cable = (q.table::<ew_schema::Conductor>().get(c))
                    .expect("the core")
                    .cable;
                of.entry(cable)
                    .or_default()
                    .push((r.wire.constituents.clone(), c));
            }
        }
        let two = of
            .into_values()
            .find(|w| w.len() > 1)
            .expect("a cable of two wires");
        (two[0].clone(), two[1].clone())
    };
    // The release: the sample in a shop that marks cores, with the lamp's part taken off.
    common::run_cmd(
        &mut sample,
        "project.settings.set",
        serde_json::json!({"member": "workshop.mark_cores", "value": true}),
    );
    common::run_cmd(
        &mut sample,
        "fields.set",
        serde_json::json!({"kind": "device", "targets": [lamp.to_string()], "path": "parts", "value": []}),
    );
    sample.save().expect("saved");
    std::fs::write(&file, sample.export_ewz().expect("exported").bytes).expect("written");
    let (mut project, mut records, lib) = common::sample_records();
    project.settings.workshop.mark_cores = true;
    for r in &mut records {
        if let Record::Connection(c) = r
            && let ew_schema::ConnectionKind::Core(core) = &mut c.kind
        {
            if first.0.contains(&c.id) {
                *core = second.1;
            } else if second.0.contains(&c.id) {
                *core = first.1;
            }
        }
    }
    sample.close();
    let now = common::session_of(project, records, lib);
    let against = ReworkBase::File(file);
    let list = now.rework_csv(&now.rework(&against).expect("the archive opens"));
    let rows = |action: &str| {
        list.lines()
            .filter(|l| l.starts_with(&format!("data,{action},")))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows("Change core").len(), 2, "{list}");
    assert!(rows("Change core").iter().all(|l| l.contains("core ")), "{list}");
    assert!(rows("Mount device").is_empty(), "{list}");
    let labels = now
        .label_files(&ew_api::LabelScope::Changes(against), None, None)
        .expect("the label files");
    let why = |set: ew_derive::LabelSet| {
        (labels.iter().filter(|f| f.set == set))
            .flat_map(|f| f.why.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        why(ew_derive::LabelSet::WireMarkers),
        [ew_api::LabelWhy::Replaced; 2],
        "{list}"
    );
    assert_eq!(
        why(ew_derive::LabelSet::DeviceLabels),
        [ew_api::LabelWhy::New],
        "{list}"
    );
}

/// The device tagged `tag` of the sample.
fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).expect("a device"))
}

/// The carrier connection of the sample's wire numbered `number`.
fn wire(s: &Session, number: &str) -> Id<Connection> {
    s.navigator_table(ew_api::output::NavKind::Connections)
        .nodes
        .iter()
        .find(|n| n.table_row && n.label == number)
        .map(|n| Id::from_uuid(n.records[0]))
        .unwrap_or_else(|| panic!("no wire {number}"))
}

/// The CP of device `d` whose designation is `designation`, of its first function that has one.
fn cp(q: &Q, d: Id<Device>, designation: &str) -> Endpoint {
    q.idx()
        .functions_of_device(d)
        .find_map(|f| {
            q.get::<FunctionCps>(f)
                .iter()
                .find(|c| c.designation == designation)
                .map(|c| Endpoint::Cp(f, c.idx))
        })
        .unwrap_or_else(|| panic!("no CP {designation}"))
}

/// The sample changed after V1.0 as the scenario says (see the module documentation).
fn changed_sample() -> Session {
    let s = common::sample();
    let q = s.query();
    let lamp = device(&s, "-104E2");
    let (moved, thicker, longer) = (wire(&s, "104.5"), wire(&s, "101.7"), wire(&s, "103.2"));
    let module = device(&s, "-104A1-A1");
    let (input_2, input_4) = (cp(&q, module, "2"), cp(&q, module, "4"));
    // Terminal 3 of -X1021, clamp a (side 1).
    let strip_3 = cp(&q, device(&s, "-X1021:3"), "1");
    let model = device(&s, "-102S1");
    let (project, mut records, lib) = common::sample_records();
    // A pushbutton -102S3, drawn as the pushbutton -102S1 is, three cells to the right, with a wire from -X1021:3 and one to input 2.
    let (s3, s3_function, s3_rep) = (
        Id::<Device>::from_uuid(Uuid::from_u128(0x019b_76da_ffff_7000_8000_0000_0000_0001)),
        Id::<Function>::from_uuid(Uuid::from_u128(0x019b_76da_ffff_7000_8000_0000_0000_0002)),
        Id::<Representation>::from_uuid(Uuid::from_u128(0x019b_76da_ffff_7000_8000_0000_0000_0003)),
    );
    let mut added = Vec::new();
    let mut model_function = None;
    for r in &records {
        match r {
            Record::Device(d) if d.id == model => {
                let mut d = d.clone();
                d.id = s3;
                d.tag.counter = Some(3);
                added.push(Record::Device(d));
            }
            Record::Function(f) if f.device == Some(model) && model_function.is_none() => {
                model_function = Some(f.id);
                let mut f = f.clone();
                f.id = s3_function;
                f.device = Some(s3);
                added.push(Record::Function(f));
            }
            _ => {}
        }
    }
    let model_function = model_function.expect("-102S1 function");
    let rep = records
        .iter()
        .find_map(|r| match r {
            Record::Representation(r) if r.functions == [model_function] => Some(r.clone()),
            _ => None,
        })
        .expect("-102S1 symbol");
    let page = rep.page;
    let mut new_rep = rep.clone();
    new_rep.id = s3_rep;
    new_rep.functions = vec![s3_function];
    new_rep.pos.x = Nm(rep.pos.x.0 + 3 * 7_937_500 * 2);
    added.push(Record::Representation(new_rep));
    let pins = q.get::<FunctionCps>(model_function);
    let pin = |designation: &str| {
        pins.iter()
            .find(|c| c.designation == designation)
            .map(|c| Endpoint::Cp(s3_function, c.idx))
            .unwrap_or_else(|| panic!("no pin {designation}"))
    };
    let new_wire = |n: u128, a: Endpoint, b: Endpoint| {
        let mut c: Connection = serde_json::from_value(serde_json::json!({
            "id": Uuid::from_u128(0x019b_76da_ffff_7000_8000_0000_0000_0010 + n).to_string(),
            "a": {"cp": [Uuid::nil().to_string(), 0]}, "b": {"cp": [Uuid::nil().to_string(), 0]},
        }))
        .expect("a connection");
        c.a = a;
        c.b = b;
        c.page = Some(page);
        Record::Connection(c)
    };
    added.push(new_wire(0, strip_3, pin("13")));
    added.push(new_wire(1, pin("14"), input_2.clone()));
    drop(q);
    for r in &mut records {
        if let Record::Connection(c) = r {
            if c.id == moved {
                if c.a == input_2 {
                    c.a = input_4.clone();
                } else {
                    c.b = input_4.clone();
                }
            } else if c.id == thicker {
                c.overrides.csa = Some(ew_schema::Csa::Mm2(Dec3(2_500)));
            } else if c.id == longer {
                c.overrides.length = Some(Nm(900_000_000));
            }
        }
    }
    records.extend(added);
    let mut s = common::session_of(project, records, lib);
    // -104E2 goes with its wires, as Delete takes it (its junction's sequence kept whole).
    let delete = AnyCommand {
        name: "edit.delete".into(),
        params: serde_json::json!({"targets": [{"kind": "device", "id": lamp.to_string()}]}),
    };
    match s.execute(&delete) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&delete).and_then(|p| s.commit(p)),
        other => other,
    }
    .expect("-104E2 is deleted");
    s
}

#[test]
fn the_rework_list_since_v1_0_lists_the_fitters_work() {
    let base = ew_testdir::Tmp::new("ew-rework");
    let dir = released_copy(&base);
    let now = changed_sample();
    let rework = now
        .rework(&ReworkBase::File(archive_of(&dir)))
        .expect("the archive opens");
    let csv = now.rework_csv(&rework);
    if ew_testdir::bless() {
        std::fs::write(expected(), &csv).expect("rework.csv");
    }
    let want = std::fs::read_to_string(expected()).expect("rework.csv (EW_BLESS=1 writes it)");
    assert_eq!(csv, want.replace("\r\n", "\n"));
    // A surface has one name on every paper: the removed lamp's place starts as the assembly list's block of its
    // surface starts in the release ("Door, page 904"; the plate's block of devices without a rail, the earth stud's,
    // comes first).
    let (released, _) = Session::open_read_only(&dir, "test").expect("the released copy opens");
    let assembly = ew_api::output::row_export(
        &released.query(),
        &ew_api::output::RowExport::Kind("assembly_list".to_owned()),
        None,
    )
    .expect("the assembly lists")
    .csv;
    let removed = csv
        .lines()
        .find(|l| l.starts_with("data,Remove device,-104E2,"))
        .expect("-104E2 is removed");
    let surface = assembly
        .lines()
        .filter_map(|l| l.strip_prefix("heading,\""))
        .find(|h| h.contains("devices without a rail") && h.contains("page 904"))
        .and_then(|h| h.split(", seen").next())
        .expect("the door's block");
    assert!(
        removed.contains(&format!("\"{surface} · X ")),
        "{surface}: {removed}"
    );
}

#[test]
fn the_release_is_found_by_its_revision() {
    let base = ew_testdir::Tmp::new("ew-rework-found");
    let dir = released_copy(&base);
    let (s, _) = Session::open_read_only(&dir, "test").expect("the released copy opens");
    let releases = s.rework_releases();
    let labels: Vec<&str> = releases.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["V1.0"]);
    let v1 = releases[0].revision;
    assert_eq!(s.release_archive(v1).expect("found"), archive_of(&dir));
    let rework = s.rework(&ReworkBase::Release(v1)).expect("compared");
    assert_eq!(rework.rows, 0, "nothing changed since the release");
    // Another file under the archive's name is not the release's archive.
    std::fs::write(archive_of(&dir), b"not the archive").expect("written");
    match s.release_archive(v1) {
        Err(e @ ReworkError::OtherArchive { .. }) => {
            assert!(e.to_string().contains("is not the archive of V1.0"), "{e}");
        }
        other => panic!("{other:?}"),
    }
}

/// The released copy `dir` with its release record naming the archive `name` where it named `was`: `revisions.jsonl`
/// and the manifest's hash of it rewritten, as a project file edited by hand or sent by someone else.
fn naming_archive(dir: &Path, was: &str, name: &str) {
    let path = dir.join("revisions.jsonl");
    let before = std::fs::read(&path).expect("revisions.jsonl");
    let text = String::from_utf8(before.clone()).expect("UTF-8");
    let stored = |n: &str| format!("\"name\":{}", serde_json::to_string(n).expect("a JSON string"));
    assert_eq!(text.matches(&stored(was)).count(), 1, "{text}");
    std::fs::write(&path, text.replace(&stored(was), &stored(name))).expect("revisions.jsonl written");
    let after = std::fs::read(&path).expect("revisions.jsonl");
    let manifest = dir.join("manifest.json");
    let m = std::fs::read_to_string(&manifest).expect("the manifest");
    let (old, new) = (
        ew_format::hash_text(&ew_format::sha256(&before)),
        ew_format::hash_text(&ew_format::sha256(&after)),
    );
    assert_eq!(
        m.matches(&old).count(),
        1,
        "the manifest lists revisions.jsonl once"
    );
    std::fs::write(&manifest, m.replace(&old, &new)).expect("the manifest written");
}

/// The released revision of the copy `dir`, opened read-only, and why its archive is not taken.
fn archive_refusal(dir: &Path) -> (ReworkError, ReworkError, usize) {
    let (s, _) = Session::open_read_only(dir, "test").expect("the copy opens");
    let v1 = s
        .query()
        .table::<ew_schema::Revision>()
        .ids()
        .next()
        .expect("V1.0");
    let refused = s.release_archive(v1).expect_err("not taken");
    (refused, s.why_no_release(), s.rework_releases().len())
}

/// A release record names its archive by a path that leaves the archive folder (`..`, absolute with either
/// separator, a UNC name, a drive): the name is refused in words that name the release and what its archive is called,
/// and nothing is read, although the path leads to the release's own archive, which would be taken if it were read.
#[test]
fn an_archive_name_that_leaves_its_folder_is_refused_and_nothing_is_read() {
    let base = ew_testdir::Tmp::new("ew-rework-name");
    let dir = released_copy(&base);
    let outside = base.join("outside.ewarchive");
    std::fs::copy(archive_of(&dir), &outside).expect("the archive copied outside its folder");
    let absolute = outside.to_string_lossy().into_owned();
    let mut was = "V1.0.ewarchive".to_owned();
    for name in [
        "../outside.ewarchive".to_owned(),
        "..\\outside.ewarchive".to_owned(),
        absolute.replace('\\', "/"),
        absolute.replace('/', "\\"),
        "\\\\host\\share\\outside.ewarchive".to_owned(),
        "C:outside.ewarchive".to_owned(),
        "NUL.ewarchive".to_owned(),
    ] {
        naming_archive(&dir, &was, &name);
        let (refused, why, found) = archive_refusal(&dir);
        match &refused {
            ReworkError::NotAFileName { label } => assert_eq!(label, "V1.0", "{name}"),
            other => panic!("{name}: {other:?}"),
        }
        assert!(
            refused
                .to_string()
                .contains("a release's archive is V1.0.ewarchive"),
            "{refused}"
        );
        assert!(matches!(why, ReworkError::NotAFileName { .. }), "{name}: {why:?}");
        assert_eq!(found, 0, "{name}: no release to compare with");
        was = name;
    }
}

/// A file under the archive's name larger than an archive may be (2 GiB) is refused without being read. A sparse
/// file, so the test writes nothing of that size (Unix only: Windows gives a file of that length its clusters).
#[cfg(unix)]
#[test]
fn an_archive_larger_than_an_archive_may_be_is_not_read() {
    let base = ew_testdir::Tmp::new("ew-rework-large");
    let dir = released_copy(&base);
    let file = std::fs::File::create(archive_of(&dir)).expect("the archive replaced");
    file.set_len(2 * 1024 * 1024 * 1024 + 1).expect("a sparse length");
    drop(file);
    let (refused, _, found) = archive_refusal(&dir);
    assert!(
        matches!(
            refused,
            ReworkError::Open(ew_api::ArchiveOpenError::TooLarge { .. })
        ),
        "{refused:?}"
    );
    assert_eq!(found, 0);
}

/// A release whose archive is not in the folder beside the project is said as what it is, not as no release: which
/// release, the archive's name and where it is missing.
#[test]
fn a_release_whose_archive_is_missing_is_said_so() {
    let base = ew_testdir::Tmp::new("ew-rework-missing");
    let dir = released_copy(&base);
    std::fs::remove_file(archive_of(&dir)).expect("the archive removed");
    let (_, why, found) = archive_refusal(&dir);
    assert_eq!(found, 0);
    match &why {
        ReworkError::NoArchive { label, name, .. } => {
            assert_eq!((label.as_str(), name.as_str()), ("V1.0", "V1.0.ewarchive"));
        }
        other => panic!("{other:?}"),
    }
}

/// The release package of the first release has no release behind it, also where its own archive is missing: no
/// rework list row, which would say that the archive of a release behind the project is not found.
#[test]
fn the_first_release_s_package_offers_no_rework_list_without_its_archive() {
    let base = ew_testdir::Tmp::new("ew-rework-first-package");
    let dir = released_copy(&base);
    std::fs::remove_file(archive_of(&dir)).expect("the archive removed");
    let (s, _) = Session::open(
        &dir,
        store_options(&base.join("state-package")),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the copy opens");
    let plan = s.package_plan(&ew_api::PackageAsk::default());
    assert!(!plan.draft(), "a release package of {:?}", plan.revision);
    let rework: Vec<_> = plan
        .members
        .iter()
        .filter(|m| m.member == ew_api::PackageMember::Rework)
        .collect();
    assert!(rework.is_empty(), "{rework:?}");
}

/// An end kept on its CP but made another way is re-made: 101.1's To end at -101Q1:1, a ferrule in the release, set
/// bare by hand now. A person made it by name, so its Because cell is empty.
#[test]
fn an_end_made_another_way_is_re_made() {
    let base = ew_testdir::Tmp::new("ew-rework-remake");
    let dir = released_copy(&base);
    let mut now = common::sample();
    let row = {
        let t = now.navigator_table(ew_api::output::NavKind::Connections);
        let r = t
            .nodes
            .iter()
            .find(|n| n.table_row && n.label == "101.1")
            .expect("101.1");
        r.records.clone()
    };
    let (holder, at_a) = now.wire_end(&row, 1).expect("an end of the project");
    let cmd = AnyCommand {
        name: "fields.set".into(),
        params: serde_json::json!({"kind": "connection", "targets": [holder.to_string()],
            "path": if at_a { "overrides.end_a" } else { "overrides.end_b" }, "value": {"treatment": "bare"}}),
    };
    now.execute(&cmd).expect("an end set by hand");
    let rework = now
        .rework(&ReworkBase::File(archive_of(&dir)))
        .expect("the archive opens");
    let csv = now.rework_csv(&rework);
    assert!(
        csv.lines().any(|l| l.starts_with("data,Re-make end,101.1,")
            && l.contains(",\"at -101Q1:1: ferrule 2.5, blue collar → bare\",,")),
        "{csv}"
    );
}

/// The sample with a second copy of the strip -X1031 and its terminals under another counter, which no release has; the
/// new strip and its terminals.
fn sample_with_new_strip() -> (Session, Id<Device>, Vec<Id<Device>>) {
    let s = common::sample();
    let strip = device(&s, "-X1031");
    drop(s);
    let (project, mut records, lib) = common::sample_records();
    let fresh = |n: u128| Uuid::from_u128(0x019b_76da_fffe_7000_8000_0000_0000_0000 + n);
    let (new_strip, mut n) = (Id::<Device>::from_uuid(fresh(0)), 1);
    let mut terminals: Vec<(Id<Device>, Id<Device>)> = Vec::new();
    let mut added = Vec::new();
    for r in &records {
        if let Record::Device(d) = r {
            if d.id == strip {
                let mut d = d.clone();
                d.id = new_strip;
                d.tag.counter = Some(1041);
                added.push(Record::Device(d));
            } else if d.aspects.terminal.as_ref().is_some_and(|t| t.strip == strip) {
                let mut d = d.clone();
                let old = d.id;
                d.id = Id::from_uuid(fresh(n));
                n += 1;
                if let Some(t) = d.aspects.terminal.as_mut() {
                    t.strip = new_strip;
                }
                terminals.push((old, d.id));
                added.push(Record::Device(d));
            }
        }
    }
    for r in &records {
        if let Record::Function(f) = r
            && let Some((_, new)) = terminals.iter().find(|(old, _)| f.device == Some(*old))
        {
            let mut f = f.clone();
            f.id = Id::from_uuid(fresh(n));
            n += 1;
            f.device = Some(*new);
            added.push(Record::Function(f));
        }
    }
    records.extend(added);
    (
        common::session_of(project, records, lib),
        new_strip,
        terminals.into_iter().map(|(_, t)| t).collect(),
    )
}

/// Labels for these changes holds a new strip's marker (doc 13 §5.4): the rework list has no row of its own for a
/// strip the release did not have, only one per terminal it adds, and the strip's marker goes with their markers.
#[test]
fn the_labels_for_the_changes_hold_a_new_strips_marker() {
    let base = ew_testdir::Tmp::new("ew-rework-strip");
    let dir = released_copy(&base);
    let (now, strip, terminals) = sample_with_new_strip();
    let tag = ew_derive::short_tag(&now.query(), strip);
    let files = now
        .label_files(
            &ew_api::LabelScope::Changes(ReworkBase::File(archive_of(&dir))),
            Some(ew_api::FileForm::Csv),
            None,
        )
        .expect("the label files");
    let of = |set: ew_derive::LabelSet| files.iter().find(|f| f.set == set);
    let strips = of(ew_derive::LabelSet::StripMarkers).expect("the strip markers");
    assert_eq!(strips.count, 1, "the new strip's marker alone");
    assert!(String::from_utf8_lossy(&strips.bytes).contains(&tag), "{tag}");
    let added = of(ew_derive::LabelSet::TerminalMarkers).expect("the terminal markers");
    assert_eq!(added.count, terminals.len(), "the new terminals' markers");
}

/// A row a person did not make by name says why (doc 13 §3.5): the wire from -101G1:+1 to -102F1:1 made 1.5 mm² on its
/// own connection, as its Size cell would, is a Replace whose only reason is its wire part's: the stock gives it by size
/// and colour and has none of 1.5 mm² DBU, which the row says in words. The jumper from -101G1:+1 to -101G1:+2, its twin
/// ferrule's partner at -101G1:+1, is re-made because of it. 104.8 has no connection of its own: set on the one it shares with 104.4, the size reaches both, and
/// 104.8's row says so.
#[test]
fn a_consequence_says_why_it_is_there() {
    let base = ew_testdir::Tmp::new("ew-rework-reason");
    let dir = released_copy(&base);
    let sample = common::sample();
    let shared = wire(&sample, "104.8");
    let thick = common::wire_between(&sample, "-101G1,+1", "-102F1,1");
    let jumper = common::wire_between(&sample, "-101G1,+1", "-101G1,+2");
    let thicker = sample
        .query()
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .find(|r| r.number.as_ref() == Some(&thick))
        .and_then(|r| r.own().first().copied())
        .expect("the wire to -102F1:1 has a connection of its own");
    drop(sample);
    let (now, csv) = resized(&dir, thicker, ew_schema::Csa::Mm2(Dec3(1_500)));
    drop(now);
    let row = |csv: &str, no: &str| {
        csv.lines()
            .find(|l| l.split(',').nth(2) == Some(no))
            .unwrap_or_else(|| panic!("no row of {no}: {csv}"))
            .to_owned()
    };
    let by_hand = row(&csv, &thick);
    assert!(
        by_hand.starts_with(&format!("data,Replace,{thick},"))
            && by_hand.contains(
                ",no wire part in the workshop stock matches 1.5 mm² DBU. The lists show no part for it.,"
            ),
        "{by_hand}"
    );
    let partner = row(&csv, &jumper);
    assert!(
        partner.starts_with(&format!("data,Re-make end,{jumper},"))
            && partner.contains(&format!(
                ",\"{thick} at -101G1:+1, in the same twin ferrule, changed size\","
            )),
        "{partner}"
    );
    let (_, csv) = resized(&dir, shared, ew_schema::Csa::Mm2(Dec3(1_500)));
    let follows = row(&csv, "104.8");
    assert!(
        follows.contains("the size is set on a connection shared with 104.4"),
        "{follows}"
    );
}

/// An end of a wire given by its gauge is named as the wire list names it, the gauge with its area to the hundredth
/// (FR-CON-032): 101.1 made AWG 14 has its ferrules re-made to its size, "ferrule 14 AWG (2.08)", never the area alone.
#[test]
fn a_ferrule_of_a_gauges_size_is_named_by_the_gauge() {
    let base = ew_testdir::Tmp::new("ew-rework-gauge");
    let dir = released_copy(&base);
    let sample = common::sample();
    let resize = wire(&sample, "101.1");
    drop(sample);
    let (_, csv) = resized(&dir, resize, ew_schema::Csa::Awg(14));
    let row = csv
        .lines()
        .find(|l| l.split(',').nth(2) == Some("101.1"))
        .unwrap_or_else(|| panic!("no row of 101.1: {csv}"));
    assert!(
        row.contains("at -101Q1:1: ferrule 2.5, blue collar → ferrule 14 AWG (2.08)")
            && !row.contains("2.081"),
        "{row}"
    );
}

/// The sample with the connection `thicker` made `size`, and its rework list against the release in `dir` as CSV.
fn resized(dir: &Path, thicker: Id<Connection>, size: ew_schema::Csa) -> (Session, String) {
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let Record::Connection(c) = r
            && c.id == thicker
        {
            c.overrides.csa = Some(size.clone());
        }
    }
    let now = common::session_of(project, records, lib);
    let rework = now
        .rework(&ReworkBase::File(archive_of(dir)))
        .expect("the archive opens");
    let csv = now.rework_csv(&rework);
    (now, csv)
}

/// Labels for these changes name each label they hold, what it is for and what it says (doc 13 §5.4), so that a person
/// reads them before he prints: the device label of the new pushbutton -102S3 and the wire markers of its new wires.
#[test]
fn the_labels_for_the_changes_are_named() {
    let base = ew_testdir::Tmp::new("ew-rework-named");
    let dir = released_copy(&base);
    let now = changed_sample();
    let files = now
        .label_files(
            &ew_api::LabelScope::Changes(ReworkBase::File(archive_of(&dir))),
            Some(ew_api::FileForm::Csv),
            None,
        )
        .expect("the label files");
    let names = |set: ew_derive::LabelSet| {
        files
            .iter()
            .find(|f| f.set == set)
            .map(|f| f.names(None))
            .unwrap_or_default()
    };
    let devices = names(ew_derive::LabelSet::DeviceLabels);
    assert!(devices.iter().any(|n| n == "+CAB-102S3 · -102S3"), "{devices:?}");
    let wires = names(ew_derive::LabelSet::WireMarkers);
    assert!(
        wires.iter().any(|n| n == "102.10 at +CAB-X1021:3/a · -102S3:13"),
        "{wires:?}"
    );
    // A file of the change is named so, and none is taken for a file of every label.
    for f in &files {
        assert!(f.name.ends_with(" changed since V1.0.csv"), "{}", f.name);
    }
}

/// The sample with the wire numbered `number` deleted and drawn anew (a new ID) with its end at the CP `from` landing on
/// `to`, its length typed `mm` where given: its records.
fn drawn_anew(number: &str, from: Endpoint, to: Endpoint, mm: Option<i64>) -> Session {
    let sample = common::sample();
    let moved = wire(&sample, number);
    drop(sample);
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let Record::Connection(c) = r
            && c.id == moved
        {
            c.id = Id::from_uuid(Uuid::from_u128(0x019b_76da_ffff_7000_8000_0000_0000_0020));
            if c.a == from {
                c.a = to.clone();
            } else {
                assert_eq!(c.b, from, "{number} ends at the CP it leaves");
                c.b = to.clone();
            }
            c.overrides.length = mm.map(|mm| Nm(mm * 1_000_000));
        }
    }
    common::session_of(project, records, lib)
}

/// The rework list of `now` against the release in `dir` as CSV lines.
fn rework_lines(now: &Session, dir: &Path) -> Vec<String> {
    let rework = now
        .rework(&ReworkBase::File(archive_of(dir)))
        .expect("the archive opens");
    now.rework_csv(&rework).lines().map(str::to_owned).collect()
}

/// The rows of the wire numbered `number` among `lines`.
fn rows_of(lines: &[String], number: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|l| l.split(',').nth(2) == Some(number))
        .cloned()
        .collect()
}

/// The sample with 104.5 deleted and drawn anew from -X1041:2 to the DI module's input 4, its length typed `mm` where
/// given.
fn redrawn(mm: Option<i64>) -> Session {
    let sample = common::sample();
    let q = sample.query();
    let module = device(&sample, "-104A1-A1");
    let (input_2, input_4) = (cp(&q, module, "2"), cp(&q, module, "4"));
    drop(q);
    drop(sample);
    drawn_anew("104.5", input_2, input_4, mm)
}

/// The package of a change holds the rework list (doc 13-package §8.2, decision 31 of the M4 plan): the released copy
/// with 101.7 made 4 mm² offers it, ticked, with the work and the labels of the change; the package writes the rework
/// list as an Excel file with the lists and the label files of the change with the label files, each named for the
/// change, and Contents says first what the package is for the built cabinet. Left out, none of it is written.
#[test]
fn the_package_of_a_change_holds_the_rework_list() {
    let base = ew_testdir::Tmp::new("ew-rework-package");
    let dir = released_copy(&base);
    let (mut s, _) = Session::open(
        &dir,
        store_options(&base.join("state-change")),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the copy opens");
    let thicker = wire(&s, "101.7");
    common::run_cmd(
        &mut s,
        "fields.set",
        serde_json::json!({"kind": "connection", "targets": [thicker.to_string()], "path": "overrides.csa",
            "value": "4"}),
    );
    let ask = ew_api::PackageAsk {
        date: Some(ew_api::output::PdfDate::ymd(2026, 11, 27)),
        ..ew_api::PackageAsk::default()
    };
    let plan = s.package_plan(&ask);
    let member = plan
        .members
        .iter()
        .find(|m| m.member == ew_api::PackageMember::Rework)
        .expect("the rework list is offered");
    let holds = member
        .holds
        .as_ref()
        .map(|t| ew_api::catalogue().text_or_english(t, "en-GB"))
        .unwrap_or_default();
    let why_not = member
        .why_not
        .as_ref()
        .map(|t| ew_api::catalogue().text_or_english(t, "en-GB"));
    assert!(holds.starts_with("the work since V1.0: "), "{holds} {why_not:?}");
    let entries = |ask: &ew_api::PackageAsk| {
        let bytes = s
            .package_job(ask)
            .expect("a package")
            .run(None)
            .expect("written")
            .bytes;
        ew_zip::read(&bytes, &ew_zip::ZipLimits::default()).expect("a ZIP")
    };
    let written = entries(&ask);
    let names: Vec<&str> = written.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"Lists/SAMPLE-E Rework list since V1.0.xlsx"),
        "{names:?}"
    );
    let changed: Vec<&&str> = names
        .iter()
        .filter(|n| n.starts_with("Labels/") && n.ends_with(" changed since V1.0.xlsx"))
        .collect();
    assert!(!changed.is_empty(), "{names:?}");
    // The whole label files stay, beside them.
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("Labels/") && !n.contains(" changed since ")),
        "{names:?}"
    );
    let contents = written
        .iter()
        .find(|e| e.name == "Contents.txt")
        .map(|e| String::from_utf8_lossy(&e.data).into_owned())
        .expect("Contents");
    let first: Vec<&str> = contents
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(3)
        .collect();
    assert!(
        first[2].starts_with("If the cabinet was built as V1.0, the work since V1.0 is in the rework list, Lists/SAMPLE-E Rework list since V1.0.xlsx, "),
        "{first:?}"
    );
    // The Labels folder's line counts the whole label files' labels and the change's apart, each named.
    let folder = contents
        .lines()
        .find(|l| l.trim_start().starts_with("Labels/"))
        .expect("the Labels folder's line");
    assert!(
        folder.contains(" labels for the whole cabinet, and in the files named “changed since V1.0” ")
            && folder
                .contains(" of the change only. The columns have the names that the label program expects: "),
        "{folder}"
    );
    let left_out = ew_api::PackageAsk {
        leave_out: vec![ew_api::PackageMember::Rework],
        ..ask.clone()
    };
    let without = entries(&left_out);
    assert!(
        without
            .iter()
            .all(|e| !e.name.contains("Rework list") && !e.name.contains(" changed since ")),
        "left out"
    );
}

/// A package whose release archive stops reading between its dialog and its build (the dialog offered the rework list)
/// fails with a sentence for the package: it points at the Rework list, which says why, not at that list's Archive
/// file… button, which the package has not; in English and in Dutch.
#[test]
fn a_package_whose_archive_stops_reading_points_at_the_rework_list() {
    let base = ew_testdir::Tmp::new("ew-rework-package-unread");
    let dir = released_copy(&base);
    let (mut s, _) = Session::open(
        &dir,
        store_options(&base.join("state-unread")),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("the copy opens");
    let thicker = wire(&s, "101.7");
    common::run_cmd(
        &mut s,
        "fields.set",
        serde_json::json!({"kind": "connection", "targets": [thicker.to_string()], "path": "overrides.csa",
            "value": "4"}),
    );
    let ask = ew_api::PackageAsk::default();
    let job = s.package_job(&ask).expect("a package");
    let (archive, _) = s.package_plan(&ask).rework.expect("the release's archive");
    std::fs::write(&archive, b"not an archive").unwrap();
    let e = job.run(None).expect_err("the archive does not read");
    for (lang, says, button) in [
        (
            "en-GB",
            "Output ▸ Workshop ▸ Rework list… for the reason.",
            "Archive file…",
        ),
        (
            "nl-NL",
            "Uitvoer ▸ Werkplaats ▸ Wijzigingslijst… voor de reden.",
            "Archiefbestand…",
        ),
    ] {
        let words = e.words(lang);
        assert!(
            words.ends_with(says) && !words.contains(button),
            "{lang}: {words}"
        );
    }
}

/// A wire deleted and drawn anew from the same terminal to another pin is the same wire for the fitter (doc 13 §3.5):
/// one row, Move end, that names the end that stays, the pin it leaves and the pin it goes to; where its new length is
/// not known it says so. Where the new way is longer than the wire, the row is a Replace that says by how much it is too
/// short, and it says one thing with the labels of the change: a new wire, both ends made and marked anew, and both its
/// markers in the change's label file, as replaced.
#[test]
fn a_wire_drawn_anew_to_another_pin_is_one_moved_end() {
    let base = ew_testdir::Tmp::new("ew-rework-redrawn");
    let dir = released_copy(&base);
    let shorter = rows_of(&rework_lines(&redrawn(Some(500)), &dir), "104.5");
    assert_eq!(shorter.len(), 1, "{shorter:?}");
    assert!(
        shorter[0].starts_with("data,Move end,104.5,")
            && shorter[0].contains("end -104A1-A1:2 → -104A1-A1:4, the end at -X1041:2/a stays")
            && !shorter[0].contains("is not known"),
        "{shorter:?}"
    );
    let unknown = rows_of(&rework_lines(&redrawn(None), &dir), "104.5");
    assert!(
        unknown.len() == 1
            && unknown[0].starts_with("data,Move end,104.5,")
            && unknown[0]
                .contains(",the length of the new route is not known. Check that the wire is long enough.,"),
        "{unknown:?}"
    );
    let now = redrawn(Some(5000));
    let longer = rows_of(&rework_lines(&now, &dir), "104.5");
    assert_eq!(longer.len(), 1, "{longer:?}");
    let row = &longer[0];
    assert!(
        row.starts_with("data,Replace,104.5,")
            && row
                .contains("end -104A1-A1:2 → -104A1-A1:4, so cut a new wire, then finish and mark both ends")
            && row.contains(" mm too short to reach -104A1-A1:4. Cut a new wire."),
        "{row}"
    );
    assert!(
        !row.contains(" stays") && !row.contains(" the "),
        "nothing of a replaced wire stays: {row}"
    );
    let files = now
        .label_files(
            &ew_api::LabelScope::Changes(ReworkBase::File(archive_of(&dir))),
            Some(ew_api::FileForm::Csv),
            None,
        )
        .expect("the label files");
    let markers = files
        .iter()
        .find(|f| f.set == ew_derive::LabelSet::WireMarkers)
        .expect("the wire markers of the change");
    let replaced: Vec<String> = markers
        .names(None)
        .into_iter()
        .zip(&markers.why)
        .filter(|(n, _)| n.starts_with("104.5 at "))
        .map(|(n, why)| {
            assert_eq!(*why, ew_api::LabelWhy::Replaced, "{n}");
            n
        })
        .collect();
    assert_eq!(replaced.len(), 2, "both markers new: {replaced:?}");
}

/// A wire drawn anew at a twin clamp leaves its partner alone (doc 13 §3.5): 102.8, twin with 102.7 at -102Q1:14,
/// deleted and drawn from -102Q1:14 to the DI module's input 4 is one Move end; 102.7's twin ferrule takes the same
/// wire as its partner in both states, so 102.7 has no row.
#[test]
fn a_wire_drawn_anew_at_a_twin_clamp_leaves_its_partner_alone() {
    let base = ew_testdir::Tmp::new("ew-rework-twin");
    let dir = released_copy(&base);
    let sample = common::sample();
    let q = sample.query();
    let (lamp_x1, input_4) = (
        cp(&q, device(&sample, "-102E1"), "X1"),
        cp(&q, device(&sample, "-104A1-A1"), "4"),
    );
    drop(q);
    drop(sample);
    let lines = rework_lines(&drawn_anew("102.8", lamp_x1, input_4, None), &dir);
    let moved = rows_of(&lines, "102.8");
    assert!(
        moved.len() == 1
            && moved[0].starts_with("data,Move end,102.8,")
            && moved[0].contains("-102Q1:14 stays"),
        "{moved:?}"
    );
    assert!(rows_of(&lines, "102.7").is_empty(), "{lines:#?}");
}

/// What only a workshop setting changed says that setting by its name (doc 13 §3.5): a routed length made with another
/// Reserve per end, longer by more than that reserve, says so and not that Route has laid the wire again, and a wire part the workshop's stock now gives first to a
/// wire of its size and colour says that.
#[test]
fn a_change_a_workshop_setting_made_names_it() {
    let base = ew_testdir::Tmp::new("ew-rework-setting");
    let dir = released_copy(&base);
    let mut now = common::sample();
    let (number, csa, colour) = now
        .query()
        .get::<ew_derive::WireRecordSet>(())
        .iter()
        .find_map(|r| match (&r.csa, &r.colour, &r.number) {
            (Some(c), Some(k), Some(n)) => match &c.value {
                ew_schema::Csa::Mm2(d) => {
                    Some((n.clone(), d.to_string(), serde_json::to_value(&k.value).ok()?))
                }
                _ => None,
            },
            _ => None,
        })
        .expect("a wire with a size and a colour");
    let (part, doc) = common::wire_part(0x7102, "WIRE-FITS", &csa, &colour);
    let mut stock: Vec<serde_json::Value> = now
        .query()
        .project()
        .settings
        .workshop
        .stock
        .iter()
        .map(|r| serde_json::json!({"copy": r.copy.to_string()}))
        .collect();
    stock.insert(0, serde_json::json!({"copy": part.to_string()}));
    common::run_cmd(
        &mut now,
        "workshop.stock",
        serde_json::json!({"stock": stock, "copies": [doc]}),
    );
    common::run_cmd(
        &mut now,
        "project.settings.set",
        serde_json::json!({"member": "workshop.reserve", "value": 150_000_000}),
    );
    let rework = now
        .rework(&ReworkBase::File(archive_of(&dir)))
        .expect("the archive opens");
    let csv = now.rework_csv(&rework);
    let lengths: Vec<&str> = csv
        .lines()
        .filter(|l| l.starts_with("data,Check length,"))
        .collect();
    assert!(!lengths.is_empty(), "{csv}");
    for row in lengths {
        assert!(
            row.contains(",the workshop setting Reserve per end changed,"),
            "{row}"
        );
    }
    let replaced = csv
        .lines()
        .find(|l| l.starts_with(&format!("data,Replace,{number},")))
        .unwrap_or_else(|| panic!("no Replace row of {number}: {csv}"));
    assert!(
        replaced.contains("the wire part is chosen from the workshop's Stock by size and colour"),
        "{replaced}"
    );
    assert!(!csv.contains("Route has laid the wire again"), "{csv}");
}

/// A text of several words keeps its spaces in the labels and on the rework list: a wire's end marked by hand and a door
/// device's plate, which their markers print on two lines, and a tube's number, whose marker holds one.
#[test]
fn a_text_broken_between_two_words_keeps_its_space() {
    let base = ew_testdir::Tmp::new("ew-rework-words");
    let file = base.join("before.ewz");
    let mut s = common::sample();
    let lamp = device(&s, "-102E1");
    std::fs::write(&file, s.export_ewz().expect("exported").bytes).expect("written");
    let (wire, at_a) = {
        let q = s.query();
        let wires = q.get::<ew_derive::WireRecordSet>(());
        let r = (wires.iter()).find(|r| r.number.as_deref() == Some("101.1"));
        r.and_then(|r| r.ends[0].hand_at).expect("wire 101.1")
    };
    let tube = {
        let q = s.query();
        let tubes = q.get::<ew_derive::TubeRows>(());
        tubes.first().expect("a tube").id
    };
    let end = if at_a {
        "overrides.end_a"
    } else {
        "overrides.end_b"
    };
    for (kind, target, path, value) in [
        (
            "connection",
            wire.to_string(),
            end,
            json!({"marker": {"text": "Conveyor drive"}}),
        ),
        (
            "connection",
            tube.to_string(),
            "number",
            json!({"frozen": "Clamp 2 open"}),
        ),
        (
            "device",
            lamp.to_string(),
            "function_text",
            json!({"en": "Conveyor belt runs now"}),
        ),
    ] {
        let edit = json!({"kind": kind, "targets": [target], "path": path, "value": value});
        common::run_cmd(&mut s, "fields.set", edit);
    }
    let rework = s.rework(&ReworkBase::File(file)).expect("the archive opens");
    let list = s.rework_csv(&rework);
    let q = s.query();
    let labels = q.get::<ew_derive::LabelRows>(());
    for (text, lines) in [
        ("Conveyor drive", 2),
        ("Clamp 2 open", 1),
        ("Conveyor belt runs now", 2),
    ] {
        let label = (labels.iter()).find(|l| l.lines.concat().replace(' ', "") == text.replace(' ', ""));
        let label = label.unwrap_or_else(|| panic!("no label of {text}"));
        assert_eq!(label.lines.join(" "), text, "{:?}", label.set);
        assert!(label.fits && label.lines.len() == lines, "{label:?}");
        assert_eq!(label.said, [text], "{:?}", label.set);
        // The plate is new: the list prints its lines.
        let printed = if label.set == ew_derive::LabelSet::Plates {
            label.lines.join(" / ")
        } else {
            text.to_owned()
        };
        assert!(list.contains(&printed), "{printed}: {list}");
    }
}

/// Through a real release: a wire deleted after V1.0 and drawn again between the same two connection points gets its
/// old number back (also after saving and reopening the project) and produces no rework row against V1.0. A 0.5.5
/// release record without `wires` opens and writes back byte for byte.
#[test]
fn a_wire_deleted_and_drawn_again_after_release_keeps_its_number_and_has_no_rework_row() {
    let base = ew_testdir::Tmp::new("ew-rework-redrawn-same");
    let dir = released_copy(&base);
    let state = base.join("state-reopen");
    // Reopen the released project from disk: ReleaseRecord.wires survived save and open.
    let (mut s, _) = Session::open(
        &dir,
        store_options(&state),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("reopen released project");
    let (wire_id, page, a, b, orig_no) = {
        let q = s.query();
        let rev = ew_derive::last_released_revision(&q).expect("V1.0");
        assert!(
            rev.release
                .as_ref()
                .and_then(|r| r.wires.as_ref())
                .is_some_and(|w| !w.is_empty()),
            "V1.0 persisted its numbered wires"
        );
        // Pick a simple 1-segment wire on page 102 with an assigned number.
        let wires = q.get::<ew_derive::WireRecordSet>(());
        let r = wires
            .iter()
            .find(|r| {
                r.number.as_deref().is_some_and(|n| n.starts_with("102."))
                    && r.wire.constituents.len() == 1
                    && r.wire.core.is_none()
            })
            .expect("a single-segment wire on page 102");
        let conn = q.connections().get(r.wire.id).expect("connection");
        (
            r.wire.id,
            conn.page.expect("page"),
            r.wire.ends[0].cp,
            r.wire.ends[1].cp,
            r.number.clone().expect("number"),
        )
    };
    // Delete the wire and draw it again between the exact same two connection points.
    common::run_cmd(
        &mut s,
        "connection.delete",
        json!({"connections": [wire_id.to_string()]}),
    );
    common::run_cmd(
        &mut s,
        "connection.draw",
        json!({
            "a": {"cp": {"function": a.function.to_string(), "idx": a.idx}},
            "b": {"cp": {"function": b.function.to_string(), "idx": b.idx}},
            "page": page.to_string(),
            "route": [],
            "kind": "wire",
        }),
    );
    // Route lays the redrawn wire's cabinet way again, as the sample had it at release.
    let space = s
        .query()
        .table::<ew_schema::LayoutSpace>()
        .ids()
        .next()
        .expect("layout space");
    common::run_cmd(&mut s, "layout.route", json!({"space": space.to_string()}));
    // The redrawn wire got its released number back, and the rework list against V1.0 has no row for it.
    let q = s.query();
    let wires = q.get::<ew_derive::WireRecordSet>(());
    assert!(
        wires
            .iter()
            .any(|r| r.number.as_deref() == Some(orig_no.as_str())),
        "redrawn wire got {orig_no} back"
    );
    drop(q);
    let rework = s
        .rework(&ReworkBase::File(archive_of(&dir)))
        .expect("rework against V1.0");
    let csv = s.rework_csv(&rework);
    assert_eq!(rework.rows, 0, "no rework row after redrawing {orig_no}: {csv}");
    s.close();

    // A 0.5.5 project whose revisions.jsonl has a ReleaseRecord without `wires` opens and writes back byte for byte.
    let revs_path = dir.join("revisions.jsonl");
    let mut lines: Vec<String> = std::fs::read_to_string(&revs_path)
        .expect("read revisions.jsonl")
        .lines()
        .map(|l| {
            let mut v: serde_json::Value = serde_json::from_str(l).expect("json");
            if let Some(rel) = v.get_mut("release").and_then(serde_json::Value::as_object_mut) {
                rel.remove("wires");
            }
            serde_json::to_string(&v).expect("ser")
        })
        .collect();
    // Canonicalise once via ew_schema::Record to get the exact 0.5.5 canonical line.
    for line in &mut lines {
        let rec: ew_schema::Record = serde_json::from_str(line).expect("parse 0.5.5 rev");
        *line = serde_json::to_string(&rec).expect("canonical 0.5.5 rev");
    }
    let old_text = format!("{}\n", lines.join("\n"));
    std::fs::write(&revs_path, &old_text).expect("write 0.5.5 revisions.jsonl");
    let (s_old, _) = Session::open(
        &dir,
        store_options(&base.join("state-055")),
        SessionOptions::default(),
        Recovery::Keep,
    )
    .expect("open 0.5.5 project");
    // Touch nothing on revisions, save a full snapshot via project metadata no-op or save revisions untouched.
    let q_old = s_old.query();
    let rev_old = ew_derive::last_released_revision(&q_old).expect("0.5.5 V1.0");
    assert!(rev_old.release.as_ref().and_then(|r| r.wires.as_ref()).is_none());
    let roundtrip = serde_json::to_string(&ew_schema::Record::Revision((*rev_old).clone())).expect("ser");
    assert!(
        old_text.lines().any(|l| l == roundtrip),
        "0.5.5 release record writes back byte for byte"
    );
    drop(q_old);
    s_old.close();
}

/// Where a moved end keeps its marker and the staying end's marker changes, both languages name the marker (not "the
/// one" / "die", which also reads as the ferrule beside it).
#[test]
fn moved_end_marker_sentence_names_the_marker_in_both_languages() {
    let base = ew_testdir::Tmp::new("ew-rework-marker-langs");
    let dir = released_copy(&base);
    let mut now = changed_sample();
    let rework = now
        .rework(&ReworkBase::File(archive_of(&dir)))
        .expect("the archive opens");
    for (lang, both, one) in [
        (
            "en-GB",
            "and the marker at the moved end stay, the marker at the other end is new",
            "the marker at the moved end stays, the marker at the other end is new",
        ),
        (
            "nl-NL",
            "en de merker op het verplaatste einde blijven, de merker op het andere einde is nieuw",
            "de merker op het verplaatste einde blijft, de merker op het andere einde is nieuw",
        ),
    ] {
        let (_, rows) = now.rework_texts(&rework, Some(lang));
        let row = |wire: &str| {
            rows.iter()
                .find(|r| r.get(1).map(String::as_str) == Some(wire))
                .expect("wire row")
                .join(" | ")
        };
        assert!(row("104.5").contains(both), "{lang}: {}", row("104.5"));
        assert!(row("104.7").contains(one), "{lang}: {}", row("104.7"));
    }
    // The end that stays set by hand to no marker loses it: the row speaks of the marker at the moved end alone.
    let (wire, at_a) = {
        let q = now.query();
        let wires = q.get::<ew_derive::WireRecordSet>(());
        let r = (wires.iter()).find(|r| r.number.as_deref() == Some("104.5"));
        r.and_then(|r| r.ends[0].hand_at).expect("wire 104.5")
    };
    let path = if at_a {
        "overrides.end_a"
    } else {
        "overrides.end_b"
    };
    let edit = json!({"kind": "connection", "targets": [wire.to_string()], "path": path, "value": {"marker": "none"}});
    common::run_cmd(&mut now, "fields.set", edit);
    let rework = now
        .rework(&ReworkBase::File(archive_of(&dir)))
        .expect("the archive opens");
    let (_, rows) = now.rework_texts(&rework, Some("en-GB"));
    let row = rows
        .iter()
        .find(|r| r.get(1).map(String::as_str) == Some("104.5"))
        .expect("wire row")
        .join(" | ");
    assert!(
        row.contains("and the marker at the moved end stay;") && row.contains("→ —"),
        "{row}"
    );
    // Step 5 counts the markers the labels of the change print, not the one that goes.
    let printed = now
        .label_files(
            &ew_api::LabelScope::Changes(ReworkBase::File(archive_of(&dir))),
            None,
            None,
        )
        .expect("the label files");
    let texts = (printed.iter().flat_map(|f| &f.why)).filter(|w| **w == ew_api::LabelWhy::Text);
    assert_eq!(rework.markers, texts.count(), "{rows:?}");
}

/// A number that moved to another wire says nothing of which wire is which (doc 13 §3.5): wires are paired by their
/// connections and their ends. Renumber wires…, a neighbour's number typed, two numbers swapped and one number on two
/// wires (a paste's) each move a number between the two wires at -102Q1:14: 102.8 (to -102E1:X1) and one more, drawn
/// to a spare pin.
#[test]
fn a_number_moved_to_another_wire_pairs_no_other_wires() {
    use ReworkAction::{Add, MoveEnd, Pull};
    let sample = common::sample();
    let w8 = wire(&sample, "102.8");
    let q = sample.query();
    let pin = |tag: &str, pin: &str| cp(&q, device(&sample, tag), pin);
    let (door, clamp) = (pin("-102E1", "X1"), pin("-102Q1", "14"));
    // Pins nothing is wired to, so no case joins two potentials.
    let (spare, lamp, coil) = (
        pin("-104A1-A1", "1"),
        pin("-104A1-A1", "3"),
        pin("-104A1-A1", "4"),
    );
    let number = |n: &str| NumberSpec::Frozen(Ident::from_input(n).expect("a number"));
    let id = |i: u128| Id::from_uuid(Uuid::from_u128(0x019b_76da_ffff_7000_8000_0000_0000_0030 + i));
    let other: Id<Connection> = id(0);
    // The sample with each wire of `drawn` from -102Q1:14, drawn like 102.8 under its number, then `edit` made to each
    // connection (`false` takes it out).
    let wired = |drawn: &[(Id<Connection>, &Endpoint, &str)], edit: &dyn Fn(&mut Connection) -> bool| {
        let (project, mut records, lib) = common::sample_records();
        let like = records.iter().find_map(|r| match r {
            Record::Connection(c) if c.id == w8 => Some(c.clone()),
            _ => None,
        });
        for (id, to, n) in drawn {
            let mut c = like.clone().expect("102.8");
            (c.id, c.a, c.b, c.number) = (*id, clamp.clone(), (*to).clone(), number(n));
            c.route.clear();
            records.push(Record::Connection(c));
        }
        // Without ways in the cabinet no length says a moved wire is too short.
        records.retain_mut(|r| match r {
            Record::Connection(c) => edit(c),
            Record::CommittedRoute(_) => false,
            _ => true,
        });
        common::session_of(project, records, lib)
    };
    // The connection with `from` as one end goes to `to` there.
    let moved = |c: &mut Connection, from: &Endpoint, to: &Endpoint| {
        let end = if c.a == *from { &mut c.a } else { &mut c.b };
        assert_eq!(end, from);
        *end = to.clone();
        c.route.clear();
    };
    let neighbour = (other, &spare, "102.70");
    let before = wired(&[neighbour], &|_| true);
    let twice = wired(&[(other, &spare, "N1")], &|c| {
        if c.id == w8 {
            c.number = number("N1");
        }
        true
    });
    let cases = [
        (
            "Renumber wires… after an end moved and a wire was added",
            &before,
            wired(&[neighbour, (id(1), &lamp, "102.8")], &|c| {
                if c.id == w8 {
                    moved(c, &door, &coil);
                    c.number = number("102.90");
                }
                true
            }),
            [(MoveEnd, "102.90"), (Add, "102.8")],
        ),
        (
            "the pulled neighbour's number typed",
            &before,
            wired(&[neighbour], &|c| {
                if c.id == w8 {
                    moved(c, &door, &coil);
                    c.number = number("102.70");
                }
                c.id != other
            }),
            [(Pull, "102.70"), (MoveEnd, "102.70")],
        ),
        (
            "two numbers swapped, each with an end moved",
            &before,
            wired(&[neighbour], &|c| {
                if c.id == w8 {
                    moved(c, &door, &coil);
                    c.number = number("102.70");
                } else if c.id == other {
                    moved(c, &spare, &lamp);
                    c.number = number("102.8");
                }
                true
            }),
            [(MoveEnd, "102.70"), (MoveEnd, "102.8")],
        ),
        (
            "one number on two wires",
            &twice,
            wired(&[(id(1), &lamp, "N1")], &|c| {
                if c.id == w8 {
                    moved(c, &door, &coil);
                    c.number = number("N2");
                }
                true
            }),
            [(MoveEnd, "N1"), (MoveEnd, "N2")],
        ),
    ];
    for (what, before, now, expected) in cases {
        let numbers: Vec<&str> = expected.iter().map(|(_, n)| *n).collect();
        let mut rows: Vec<(ReworkAction, String)> = ew_derive::rework(&before.query(), &now.query())
            .into_iter()
            .filter_map(|item| match item.subject {
                ReworkSubject::Wire(w) => w.number.clone().map(|n| (item.action, n)),
                _ => None,
            })
            .filter(|(_, n)| numbers.contains(&n.as_str()))
            .collect();
        let mut expected = expected.map(|(a, n)| (a, n.to_owned())).to_vec();
        rows.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
        expected.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
        assert_eq!(rows, expected, "{what}");
    }
}
