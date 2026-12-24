// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve on a valve terminal whose own part gives its ports a thread (doc 11 §2.6 rule 5, EW-FL-029 and EW-FL-030):
//! the tube list asks a fitting at them, Propose fittings… offers one, the parts list counts it, and the checks name the
//! ports without one and a terminal that says another size of the same port. On the sample's terminal, its parts
//! changed.

use ew_api::Session;
use ew_derive::part_fields::solenoids_of;
use ew_derive::{BomMode, BomRows, TubeRows};
use ew_schema::{LibDocument, Record};
use serde_json::json;

use crate::common::{run_cmd as run, sample_records, session_of};
use crate::regulator::findings;

/// The sample with G1/8 threads on ports 2 and 4 of its valves for a terminal, and M5 on their ports 1, 3 and 5, which
/// face the terminal; the terminal's own entries for ports 2 and 4 (6 mm push-in) kept where `base` says them too (its
/// own supply 1, 3 and 5 are G1/4).
fn threaded(base: bool) -> Session {
    let (project, records, lib) = sample_records();
    session_of(project, records, with_threads(lib, base))
}

fn with_threads(mut lib: Vec<LibDocument>, base: bool) -> Vec<LibDocument> {
    let fndefs: std::collections::BTreeMap<_, _> = (lib.iter())
        .filter_map(|d| match d {
            LibDocument::Fndef(c) => Some((c.item_id, c.item.clone())),
            _ => None,
        })
        .collect();
    let working = |d: &str| d == "2" || d == "4";
    for doc in &mut lib {
        let LibDocument::Part(c) = doc else { continue };
        let valve = c.item.function_template.iter().any(|t| {
            fndefs
                .get(&t.fndef.item)
                .is_some_and(|d| !solenoids_of(d).is_empty())
        });
        let Some(fluid) = &mut c.item.sections.fluid else {
            continue;
        };
        if valve {
            fluid.ports.retain(|p| !working(p.designation.as_str()));
            for (port, thread) in [
                ("2", "G1/8"),
                ("4", "G1/8"),
                ("1", "M5"),
                ("3", "M5"),
                ("5", "M5"),
            ] {
                fluid.ports.push(
                    serde_json::from_value(json!({"designation": port, "thread": thread})).expect("a port"),
                );
            }
        } else if fluid.positions.is_some() && !base {
            fluid.ports.retain(|p| !working(p.designation.as_str()));
        }
    }
    lib
}

/// The tubes' ends at the valves' working ports, each as printed: whether the list says "push-in port" there and
/// whether it has a fitting.
fn valve_ends(s: &Session) -> Vec<(String, bool, bool)> {
    let q = s.query();
    let rows = q.get::<TubeRows>(());
    let mut out: Vec<(String, bool, bool)> = (rows.iter())
        .flat_map(|r| [&r.from, &r.to])
        .filter(|e| e.text.contains("-Q") && (e.port == "2" || e.port == "4"))
        .map(|e| (e.text.clone(), e.what.push_in().is_some(), e.fitting.is_some()))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn a_valve_s_own_thread_asks_a_fitting_on_the_terminal() {
    // Before: the terminal's push-in ports take the tubes themselves, and nothing is asked.
    let (project, records, lib) = sample_records();
    let before = session_of(project, records, lib);
    assert!(valve_ends(&before).iter().all(|(_, push_in, _)| *push_in));
    assert_eq!(findings(&before, "EW-FL-030"), Vec::<String>::new());

    let listed = |s: &Session, number: &str| -> ew_units::Dec3 {
        let q = s.query();
        let rows = q.get::<BomRows>(BomMode::Component);
        (rows.iter().find(|r| r.part_number == number)).map_or(ew_units::Dec3::ZERO, |r| r.qty)
    };
    let mut s = threaded(false);
    let ends = valve_ends(&s);
    assert!(!ends.is_empty());
    assert!(
        ends.iter().all(|(_, push_in, fitted)| !push_in && !fitted),
        "{ends:?}"
    );
    let missing = findings(&s, "EW-FL-030");
    assert!(missing.iter().any(|m| m.contains("-201K1-Q1")), "{missing:?}");
    assert_eq!(findings(&s, "EW-FL-029"), Vec::<String>::new());

    let proposal = s.propose_fittings(&[]);
    let chosen: Vec<Option<usize>> = proposal.groups.iter().map(|_| Some(0)).collect();
    assert!(
        proposal
            .groups
            .iter()
            .any(|g| g.thread == "G1/8" && !g.offers.is_empty())
    );
    let fitting = proposal.groups[0].offers[0].number.clone();
    let (set, held) = (proposal.ends_set(&chosen), listed(&s, &fitting));
    let command = proposal.command(&chosen).expect("fittings to set");
    run(&mut s, &command.name, command.params.clone());
    assert!(
        valve_ends(&s).iter().all(|(_, _, fitted)| *fitted),
        "{:?}",
        valve_ends(&s)
    );
    assert_eq!(findings(&s, "EW-FL-030"), Vec::<String>::new());
    let more = listed(&s, &fitting).0 - held.0;
    assert_eq!(
        more,
        i64::try_from(set).unwrap() * ew_units::Dec3::ONE.0,
        "{fitting} on the parts list"
    );
}

#[test]
fn a_valve_and_its_terminal_that_disagree_about_a_port_are_named() {
    let s = threaded(true);
    assert!(
        valve_ends(&s).iter().all(|(_, push_in, _)| *push_in),
        "the terminal's part decides: {:?}",
        valve_ends(&s)
    );
    let said = findings(&s, "EW-FL-029");
    assert!(
        said.iter()
            .any(|m| m.contains("-201K1-Q1") && m.contains("G1/8") && m.contains("6 mm")),
        "{said:?}"
    );
    // Its supply and exhaust ports are not the terminal's own, and the message names the valve once.
    assert!(!said.iter().any(|m| m.contains("M5")), "{said:?}");
    assert!(
        said.iter().any(|m| m.starts_with("-201K1-Q1: its own part")),
        "{said:?}"
    );
}

/// A tube without a part and a size has EW-FL-007 alone: Propose fittings… has none for it, so EW-FL-030 does not
/// promise one.
#[test]
fn a_tube_without_a_size_is_not_promised_a_fitting() {
    let (project, mut records, lib) = sample_records();
    for r in &mut records {
        if let Record::Connection(c) = r
            && let ew_schema::ConnectionKind::Fluid(line) = &mut c.kind
        {
            line.tube = ew_schema::TubeSpec::default();
        }
        if let Record::Medium(m) = r {
            m.default_tube = ew_schema::TubeSpec::default();
            m.line_kind_tubes.clear();
        }
    }
    let s = session_of(project, records, with_threads(lib, false));
    assert!(!valve_ends(&s).is_empty());
    let proposal = s.propose_fittings(&[]);
    assert!(proposal.groups.is_empty(), "the command has nothing to give");
    assert!(!findings(&s, "EW-FL-007").is_empty());
    assert_eq!(findings(&s, "EW-FL-030"), Vec::<String>::new());
}
