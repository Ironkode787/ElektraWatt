// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list (doc 13-rework-cabinet) through the session: the labels of a moved device, the settings that a
//! fitter checks on a regulator and on a bus port, and a marker text that its marker prints over two lines.

use std::path::Path;

use ew_api::{LabelScope, LabelWhy, Recovery, ReworkBase, Session, SessionOptions};
use ew_derive::LabelSet;
use ew_schema::{Record, WayStep};
use serde_json::{Value, json};

use crate::common::{copy_dir, placement_of, run_cmd, sample_records, session_of};
use crate::release::store_options;

/// A copy of the sample in `dir` that `change` changed and saved, open, and its archive to compare with.
pub(crate) fn archived(dir: &Path, change: impl FnOnce(&mut Session)) -> (Session, ReworkBase) {
    let project = dir.join("sample.ew");
    copy_dir(Path::new(ew_testdir::SAMPLE), &project);
    let state = store_options(&dir.join("state"));
    let (mut s, _) =
        Session::open(&project, state, SessionOptions::default(), Recovery::Keep).expect("the copy opens");
    change(&mut s);
    s.save().expect("saved");
    let file = dir.join("before.ewz");
    std::fs::write(&file, s.export_ewz().expect("exported").bytes).expect("written");
    (s, ReworkBase::File(file))
}

/// The rows of `s` against `base` that start with `start`.
fn rows(s: &Session, base: &ReworkBase, start: &str) -> Vec<String> {
    let list = s.rework_csv(&s.rework(base).expect("the archive opens"));
    (list.lines().filter(|l| l.starts_with(start)))
        .map(str::to_owned)
        .collect()
}

/// The label beside a device stays behind where the device moves, so a shop that sets one there prints one anew; a shop
/// that labels the device alone prints none.
#[test]
fn a_moved_device_needs_the_label_beside_it() {
    for (goes, wanted) in [
        ("on_device", None),
        ("on_device_and_beside", Some((LabelWhy::Moved, 1))),
    ] {
        let dir = ew_testdir::Tmp::new("ew-rework-beside");
        let (mut s, base) = archived(&dir, |s| {
            let params = json!({"member": "workshop.device_labels", "value": goes});
            run_cmd(s, "project.settings.set", params);
        });
        let lamp = placement_of(&s, "-104E2").to_string();
        let pose = json!({"t": [390_000_000, 480_000_000, 0], "q": [1_000_000_000, 0, 0, 0]});
        run_cmd(
            &mut s,
            "layout.move",
            json!({"placement": lamp, "pose": pose, "mode": "free"}),
        );
        assert_eq!(rows(&s, &base, "data,Move device,-104E2,").len(), 1);
        let files = s
            .label_files(&LabelScope::Changes(base), None, None)
            .expect("the label files");
        let found = (files.iter().filter(|f| f.set == LabelSet::DeviceLabels))
            .find(|f| f.names(None).iter().any(|n| n.contains("-104E2")))
            .map(|f| (f.why[0], f.count));
        assert_eq!(found, wanted, "{goes}");
    }
}

/// A regulator's set pressure, a port's bus address and its terminating resistor are set on the device: each that
/// changed is a row with both values, and the row of a new regulator says what to set it to.
#[test]
fn what_is_set_on_a_device_is_checked() {
    let set = |s: &mut Session, kind: &str, id: &str, path: &str, value: Value| {
        run_cmd(
            s,
            "fields.set",
            json!({"kind": kind, "targets": [id], "path": path, "value": value}),
        );
    };
    let dir = ew_testdir::Tmp::new("ew-rework-set");
    let mut regulator = String::new();
    let (mut s, base) = archived(&dir, |s| {
        regulator = crate::regulator::regulate(s).to_string();
        set(s, "device", &regulator, "duty.set_pressure", json!("4"));
    });
    assert_eq!(rows(&s, &base, "data,Check setting,"), Vec::<String>::new());
    let unchanged = ew_testdir::Tmp::new("ew-rework-unset");
    let (_, before) = archived(&unchanged, |_| ());
    let new = rows(&s, &before, "data,Check setting,");
    assert!(
        new.len() == 1 && new[0].contains("Set pressure — → 4 bar"),
        "{new:?}"
    );

    set(&mut s, "device", &regulator, "duty.set_pressure", json!("4.5"));
    let port = s
        .query()
        .functions()
        .iter()
        .find(|(_, f)| {
            let address = f.bus_port.as_ref().map(|p| json!(p.address));
            address == Some(json!({"value": {"profibus": 3}}))
        })
        .map(|(f, _)| f.to_string())
        .expect("a slave's port");
    set(
        &mut s,
        "function",
        &port,
        "bus_port.address",
        json!({"value": {"profibus": 7}}),
    );
    let changed = rows(&s, &base, "data,Check setting,");
    let has = |words: &str| changed.iter().any(|r| r.contains(words));
    assert!(has("Set pressure 4 bar → 4.5 bar"), "{changed:?}");
    assert!(has("Bus address 3 → 7"), "{changed:?}");
    assert_eq!(changed.len(), 2, "{changed:?}");
}

/// A marker too narrow for its text prints it over two lines; the list says the text whole, for a person who writes or
/// orders it.
#[test]
fn a_text_broken_on_its_marker_is_said_whole() {
    let (project, mut records, lib) = sample_records();
    for r in &mut records {
        if let Record::Page(p) = r
            && p.folio.number == 104
        {
            // The marker holds 12 characters a line: -104A1-A2:L+ is one line, 10400A1-A2:L+ is two.
            p.folio.number = 10_400;
        }
    }
    let now = session_of(project, records, lib);
    let dir = ew_testdir::Tmp::new("ew-rework-broken");
    let (_, base) = archived(&dir, |_| ());
    let list = rows(&now, &base, "data,Re-mark,").join("\n");
    assert!(
        list.contains("marker at -X104001:1/a: -104A1-A2:L+ → 10400A1-A2:L+;"),
        "{list}"
    );
    // The marker's own column writes its two lines.
    assert!(list.contains(",10400A1-A2: / L+,"), "{list}");
}

/// A list without work still says what it does not compare: with a release that has no layout of the cabinet, that is
/// all it has to say.
#[test]
fn a_list_without_work_says_what_it_does_not_compare() {
    let dir = ew_testdir::Tmp::new("ew-rework-empty");
    let (s, base) = archived(&dir, |_| ());
    let list = s.rework_csv(&s.rework(&base).expect("the archive opens"));
    let rows: Vec<&str> = list.lines().skip(1).collect();
    assert_eq!(rows.len(), 1, "{list}");
    assert!(
        rows[0].starts_with("heading,\"Not on this list, so see the drawings: "),
        "{list}"
    );
}

/// A wire's sizes before and after are written with the reader's decimal mark, in the change as in its own column.
#[test]
fn a_changed_size_is_written_with_a_comma_in_dutch() {
    let (project, mut records, lib) = sample_records();
    let dir = ew_testdir::Tmp::new("ew-rework-comma");
    let (then, base) = archived(&dir, |_| ());
    let number = crate::common::wire_between(&then, "-101G1,+1", "-104A1,L+");
    let wires = then.query().get::<ew_derive::WireRecordSet>(());
    let wire = wires.iter().find(|r| r.number.as_ref() == Some(&number));
    let wire = wire
        .and_then(|r| r.own().first().copied())
        .expect("its own connection");
    for r in &mut records {
        if let Record::Connection(c) = r
            && c.id == wire
        {
            c.overrides.csa = Some(ew_schema::Csa::Mm2(ew_units::Dec3(1_500)));
        }
    }
    let now = session_of(project, records, lib);
    let rework = now.rework(&base).expect("the archive opens");
    let (_, rows) = now.rework_texts(&rework, Some("nl-NL"));
    let row = (rows.iter().find(|r| r[1] == number)).unwrap_or_else(|| panic!("{rows:?}"));
    let words = row.join(" | ");
    assert!(words.contains("0,75 → 1,5"), "{words}");
    assert!(!words.contains("0.75 →") && !words.contains("→ 1.5"), "{words}");
}

/// The review's own case: the cabinet's duct goes 100 mm down. Every wire whose way ran in it has a row that says so,
/// before Route lays the wires again; after it those that are too short now are cut anew and get both their markers.
#[test]
fn a_wire_in_a_duct_that_moved_is_checked_or_cut_anew() {
    let dir = ew_testdir::Tmp::new("ew-rework-duct");
    let (released, base) = archived(&dir, |_| ());
    let (project, mut records, lib) = sample_records();
    let ran_in = |records: &[Record], duct| -> Vec<String> {
        let wires: Vec<_> = (records.iter())
            .filter_map(|r| match r {
                Record::CommittedRoute(w) => Some(w),
                _ => None,
            })
            .filter(|w| (w.way.iter()).any(|s| matches!(s, WayStep::Duct(d) if d.carrier == duct)))
            .map(|w| w.wire)
            .collect();
        (released.query().get::<ew_derive::WireRecordSet>(()).iter())
            .filter(|r| wires.contains(&r.wire.id))
            .filter_map(|r| r.number.clone())
            .collect()
    };
    let duct = (records.iter())
        .find_map(|r| match r {
            Record::Carrier(c) if !ran_in(&records, c.id).is_empty() => Some(c.id),
            _ => None,
        })
        .expect("a duct with wires");
    let wires = ran_in(&records, duct);
    for r in &mut records {
        if let Record::Carrier(c) = r
            && c.id == duct
        {
            c.path.iter_mut().for_each(|p| p.y.0 -= 100_000_000);
        }
    }
    let mut now = session_of(project, records, lib);
    let row_of = |list: &[String], wire: &str| -> String {
        let of: Vec<_> = (list.iter())
            .filter(|l| l.split(',').nth(2) == Some(wire) && l.contains("Duct 1 is moved"))
            .collect();
        assert_eq!(of.len(), 1, "{wire}: {list:?}");
        of[0].clone()
    };
    let list = rows(&now, &base, "data,");
    for wire in &wires {
        let row = row_of(&list, wire);
        assert!(row.starts_with("data,Check length,"), "{row}");
    }
    let labels = |s: &Session| {
        s.label_files(&LabelScope::Changes(base.clone()), None, None)
            .expect("the label files")
            .iter()
            .filter(|f| f.set == LabelSet::WireMarkers)
            .map(|f| f.count)
            .sum::<usize>()
    };
    assert_eq!(labels(&now), 0);

    let space = now.cabinet_of_folio("902").expect("the cabinet's page");
    run_cmd(&mut now, "layout.route", json!({"space": space}));
    let list = rows(&now, &base, "data,");
    let anew = (wires.iter())
        .filter(|w| {
            let row = row_of(&list, w);
            let short = row.contains(" mm too short to reach ");
            assert_eq!(row.starts_with("data,Replace,"), short, "{row}");
            short
        })
        .count();
    assert!(anew > 0, "{list:?}");
    assert!(labels(&now) >= 2 * anew);
}
