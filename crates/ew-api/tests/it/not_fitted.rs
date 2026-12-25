// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the program says in words of a device set Not fitted (doc 03 §4.2), on the sample: the package's contents, the
//! plugs to propose, the notes under the tube list, why a cable has no gland, and the SQL views.

use ew_api::Session;
use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::output::NavKind;
use ew_api::sql::Profile;
use ew_ids::{Id, Uuid};
use ew_schema::LibDocument;
use serde_json::json;

use crate::common::{run_cmd as run, sample, sample_records, session_of};
use crate::package::{ask, entry, package};
use crate::regulator::function;

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

/// A plug without a part in port 2 of the spare valve -201K1-Q3.
fn plug(s: &mut Session) {
    let valve = function(s, device(s, "-201K1-Q3"));
    let params = json!({"function": valve.to_string(), "idx": 1, "closure": {"kind": "plug"}});
    run(s, "fluid.port.close", params);
}

/// The silencer -201X2 screwed into its port, without its tube.
fn screw_in(s: &mut Session) {
    let silencer = Id::from_uuid(function(s, device(s, "-201X2")));
    let line = {
        let q = s.query();
        let at = |(cp, _): &(ew_derive::CpRef, _)| cp.function == silencer;
        let mut lines = q.connections().iter();
        let line =
            lines.find(|(_, c)| ew_derive::port_to_port(&q, c).is_some_and(|ends| ends.iter().any(at)));
        line.expect("its tube").0.to_string()
    };
    run(s, "fluid.tube.screw_in", json!({"lines": [line]}));
}

fn nothing(_: &mut Session) {}

/// No part says how deep it is, so the closed-door check judges none of the devices.
fn no_depths(s: &mut Session) {
    let (project, records, mut lib) = sample_records();
    for doc in &mut lib {
        if let LibDocument::Part(p) = doc
            && let Some(mech) = p.item.mech.as_mut()
        {
            mech.depth = None;
        }
    }
    *s = session_of(project, records, lib);
}

/// The lamp -102E1 among the devices the closed-door check does not judge.
fn not_judged(s: &Session) -> String {
    let judged = s.door_judgements();
    let mut tags = judged
        .iter()
        .flat_map(|j| &j.unjudged)
        .map(|(_, tag)| tag.as_str());
    tags.find(|t| t.ends_with("-102E1"))
        .map(|_| "-102E1".to_owned())
        .unwrap_or_default()
}

/// What Contents says of the assembly lists.
fn contents(s: &Session) -> String {
    let (_, entries) = package(s, &ask());
    let text = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let line = text.lines().find(|l| l.contains("Assembly lists.xlsx"));
    line.and_then(|l| l.split("goes: ").nth(1))
        .unwrap_or_default()
        .to_owned()
}

fn proposed_plugs(s: &Session) -> String {
    let proposal = s.propose_fittings(&[]);
    proposal
        .plugs
        .iter()
        .map(|g| g.ports.len())
        .sum::<usize>()
        .to_string()
}

/// The notes under the tube list on plugs without a part and on what is screwed in.
fn tube_notes(s: &Session) -> String {
    let notes = s.table_notes(NavKind::Tubes);
    let of = |n: &String| n.contains("no part") || n.contains("no tube");
    (notes.iter().map(ew_api::Text::english).filter(of)).collect()
}

fn no_gland(s: &Session) -> String {
    let why = s.cable_no_gland_why(device(s, "-103W1"));
    why.map(|t| t.english()).unwrap_or_default()
}

fn sql(s: &Session, query: &str) -> String {
    let report = s.check(&PRE_DELIVERY, CheckMode::Release);
    let views = s.sql_projection(Some(&report)).expect("the projection builds");
    let set = views
        .reader(Profile::EW_SQL)
        .expect("a reader")
        .query(query)
        .expect("rows");
    let words: Vec<String> = set.rows[0].iter().map(|v| v.text()).collect();
    words.join(" ")
}

fn terminal(s: &Session) -> String {
    sql(
        s,
        "SELECT state, part_number FROM api_v1_terminal WHERE tag = '-X1031:U'",
    )
}

fn valve(s: &Session) -> String {
    sql(
        s,
        "SELECT state, valve_part FROM api_v1_valve_position WHERE valve_tag = '-201K1-Q1'",
    )
}

struct Case {
    /// The case in words, which a failure names.
    case: &'static str,
    change: fn(&mut Session),
    device: &'static str,
    says: fn(&Session) -> String,
    fitted: &'static str,
    not_fitted: &'static str,
}

const CASES: &[Case] = &[
    Case {
        case: "Contents counts the strips of the assembly lists",
        change: nothing,
        device: "-X1031",
        says: contents,
        fitted: "2 rails, 4 strips.",
        not_fitted: "2 rails, 3 strips.",
    },
    Case {
        case: "Propose fittings: a plug in a valve of the terminal",
        change: plug,
        device: "-201K1",
        says: proposed_plugs,
        fitted: "1",
        not_fitted: "0",
    },
    Case {
        case: "the tube list's note on the plug in that valve",
        change: plug,
        device: "-201K1",
        says: tube_notes,
        fitted: "Closed with a plug, no part: -201K1-Q3:2.",
        not_fitted: "",
    },
    Case {
        case: "the tube list's note on a silencer screwed in",
        change: screw_in,
        device: "-201X2",
        says: tube_notes,
        fitted: "Screwed into the port, no tube: -201X2 in -201K1:3.",
        not_fitted: "",
    },
    Case {
        case: "the same note, by the terminal the silencer stands in",
        change: screw_in,
        device: "-201K1",
        says: tube_notes,
        fitted: "Screwed into the port, no tube: -201X2 in -201K1:3.",
        not_fitted: "",
    },
    Case {
        case: "why a cable that leaves the cabinet has no gland",
        change: nothing,
        device: "-103W1",
        says: no_gland,
        fitted: "",
        not_fitted: "",
    },
    Case {
        case: "the devices the closed-door check does not judge",
        change: no_depths,
        device: "-102E1",
        says: not_judged,
        fitted: "-102E1",
        not_fitted: "",
    },
    Case {
        case: "the SQL view of a strip's terminal",
        change: nothing,
        device: "-X1031",
        says: terminal,
        fitted: "used EW-GEN-TRM-1",
        not_fitted: "not fitted ",
    },
    Case {
        case: "the SQL view of a terminal's valve",
        change: nothing,
        device: "-201K1",
        says: valve,
        fitted: "used EW-GEN-VLV-3",
        not_fitted: "not_fitted ",
    },
];

#[test]
fn a_device_not_fitted_is_told_as_one_that_is_not_there() {
    let mut wrong = Vec::new();
    for c in CASES {
        let mut s = sample();
        (c.change)(&mut s);
        let id = device(&s, c.device).to_string();
        for (state, want) in [
            ("used", c.fitted),
            ("reserved", c.fitted),
            ("not_fitted", c.not_fitted),
        ] {
            let params = json!({"kind": "device", "targets": [id], "path": "state", "value": state});
            run(&mut s, "fields.set", params);
            let says = (c.says)(&s);
            if says != want {
                wrong.push(format!("{}, {state}: {says:?}", c.case));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
