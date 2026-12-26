// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which side of a terminal is the field (doc 08 §6.3) in a project whose devices have no location, and what Swap sides
//! leaves alone.

use ew_api::Session;
use ew_derive::{CpRef, FunctionCps, Q};
use ew_ids::Id;
use ew_schema::{Connection, ConnectionKind, Device, EndMarker, EndOverride, Endpoint, Record, Side};
use serde_json::json;

use crate::common::{self, run_cmd};
use crate::pins_of_a_part::made;

/// The wires (no cores) at the clamps of side `side` of the terminal `t`.
fn wires_at(q: &Q, t: Id<Device>, side: &Side) -> Vec<Id<Connection>> {
    q.idx()
        .functions_of_device(t)
        .flat_map(|f| {
            (q.get::<FunctionCps>(f).iter())
                .filter(|c| c.side.as_ref() == Some(side))
                .flat_map(|c| q.idx().connections_at_cp(f, c.idx).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        })
        .filter(|c| (q.connections().get(*c)).is_some_and(|c| matches!(c.kind, ConnectionKind::Wire)))
        .collect()
}

/// Swap sides moves nothing and leaves the wires what they are: on every terminal of the sample drawn alone with a wire
/// on both sides, each wire keeps its number, and the length and the marker a person set on one stay with it and reach
/// no other. The wires exchange clamps, so none of them is known again by its clamps.
#[test]
fn swap_sides_keeps_every_wire_s_number_and_values() {
    let probe = common::sample();
    let q = probe.query();
    let alone = |t: Id<Device>| {
        q.idx().functions_of_device(t).all(|f| {
            (q.idx().reps_of_function(f)).all(|r| q.reps().get(r).is_some_and(|r| r.functions.len() == 1))
        })
    };
    // Each terminal with one of its wires, whose end there gets a marker of its own.
    let terminals: Vec<(Id<Device>, Id<Connection>)> = (q.devices().iter())
        .filter(|(t, d)| d.aspects.terminal.is_some() && alone(*t))
        .filter_map(|(t, _)| {
            wires_at(&q, t, &Side::Side2).first()?;
            Some((t, *wires_at(&q, t, &Side::Side1).first()?))
        })
        .collect();
    let functions_of = |t| q.idx().functions_of_device(t).collect::<Vec<_>>();
    let ends: Vec<_> = terminals.iter().map(|(t, w)| (*w, functions_of(*t))).collect();
    assert!(!terminals.is_empty());
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        if let Record::Connection(c) = r
            && let Some((_, at)) = ends.iter().find(|(w, _)| *w == c.id)
        {
            c.overrides.length = Some(ew_units::Nm::from_mm(1234));
            let end = Some(EndOverride {
                marker: Some(EndMarker::Text("OWN".parse().unwrap())),
                ..EndOverride::default()
            });
            if matches!(c.a, Endpoint::Cp(f, _) if at.contains(&f)) {
                c.overrides.end_a = end;
            } else {
                c.overrides.end_b = end;
            }
        }
    }
    let values = |s: &Session| -> Vec<String> {
        (s.query().connections().iter())
            .map(|(id, c)| format!("{id} {:?} {:?}", c.number, c.overrides))
            .collect()
    };
    for (t, _) in terminals {
        let mut s = common::session_of(project.clone(), records.clone(), lib.clone());
        let before = values(&s);
        run_cmd(
            &mut s,
            "terminal.swap_sides",
            json!({"terminals": [t.to_string()]}),
        );
        let changed: Vec<_> = (before.iter().zip(values(&s))).filter(|(b, a)| *b != a).collect();
        assert!(changed.is_empty(), "{changed:#?}");
    }
}

/// A wire between the two clamps of one terminal turns with them: the end set by hand at one clamp stands at the other
/// afterwards, as every wire's does, and undo puts it back.
#[test]
fn swap_sides_takes_each_end_of_a_wire_between_the_two_clamps_along() {
    let mut s = common::sample();
    let t = terminal(&s, "-X1021:1");
    let f = s
        .query()
        .idx()
        .functions_of_device(t)
        .next()
        .expect("its function");
    let draw = json!({"a": {"cp": [f, 0]}, "b": {"cp": [f, 1]}});
    let drawn = run_cmd(&mut s, "connection.draw", draw);
    let wire = drawn.outcome.primary.expect("the wire").1.to_string();
    for (path, treatment) in [("overrides.end_a", "bare"), ("overrides.end_b", "ring_lug")] {
        let set =
            json!({"kind": "connection", "targets": [wire], "path": path, "value": {"treatment": treatment}});
        run_cmd(&mut s, "fields.set", set);
    }
    let ends = |s: &Session| {
        let made = made(s, wire.parse().expect("an ID"));
        [0, 1].map(|idx| made[&CpRef::new(f, idx)].clone())
    };
    assert_eq!(ends(&s), ["Bare", "RingLug"]);
    run_cmd(
        &mut s,
        "terminal.swap_sides",
        json!({"terminals": [t.to_string()]}),
    );
    assert_eq!(ends(&s), ["RingLug", "Bare"]);
    s.undo(&ew_api::Origin::Gui).expect("undone");
    assert_eq!(ends(&s), ["Bare", "RingLug"]);
}

/// The sample as a first-timer draws it: no device has a location, and the motor's cable is drawn as wires.
fn without_locations() -> Session {
    let (project, mut records, lib) = common::sample_records();
    for r in &mut records {
        match r {
            Record::Device(d) => d.structure.location = None,
            Record::Page(p) => p.structure.location = None,
            Record::Connection(c) if matches!(c.kind, ConnectionKind::Core(_)) => {
                c.kind = ConnectionKind::Wire
            }
            _ => {}
        }
    }
    common::session_of(project, records, lib)
}

fn terminal(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("{tag}: {e:?}")),
    )
}

/// What the check says of terminals turned the wrong way.
fn turned(s: &Session) -> Vec<String> {
    (s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter())
    .filter(|f| f.rule == "EW-TERM-007")
    .map(|f| f.message().to_string())
    .collect()
}

/// Every finding of the project, in words; not the one that a wire's way in the cabinet ended at the other clamp
/// (EW-LAY-011), which is true of every wire Swap sides moves.
fn findings(s: &Session) -> Vec<String> {
    let mut all: Vec<String> = (s
        .check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter())
    .filter(|f| f.rule != "EW-LAY-011")
    .map(|f| format!("{} {}", f.rule, f.message()))
    .collect();
    all.sort();
    all
}

/// A bond goes with the wires of its clamp: on the sample's terminal that carries the bond of the 0 V to the PE, every
/// wire keeps its potentials, its number, its size and its colour, no finding is new, and one Undo brings all of it back.
#[test]
fn swap_sides_takes_the_bond_at_a_clamp_along() {
    let mut s = common::sample();
    let t = terminal(&s, "-X1021:8");
    let wires = |s: &Session| -> Vec<String> {
        let q = s.query();
        (q.get::<ew_derive::WireRecordSet>(()).iter())
            .map(|r| {
                let potentials: Vec<String> = (r.wire.potentials.iter())
                    .map(|p| q.get::<ew_derive::PotentialNameOf>(*p).name.text.clone())
                    .collect();
                let id = r.wire.id;
                format!("{id} {:?} {potentials:?} {:?} {:?}", r.number, r.csa, r.colour)
            })
            .collect()
    };
    let before = (wires(&s), findings(&s));
    run_cmd(
        &mut s,
        "terminal.swap_sides",
        json!({"terminals": [t.to_string()]}),
    );
    assert_eq!((wires(&s), findings(&s)), before);
    s.undo(&ew_api::Origin::Gui).expect("one step");
    assert_eq!((wires(&s), findings(&s)), before);
}

/// The definition of a potential at a clamp stays at the end of the wire it was set for.
#[test]
fn swap_sides_takes_a_definition_at_a_clamp_along() {
    let mut s = common::sample();
    let t = terminal(&s, "-X1021:1");
    let wire = wires_at(&s.query(), t, &Side::Side1)[0];
    let end = |s: &Session| -> (Id<ew_schema::Function>, u16) {
        let q = s.query();
        let c = q.connections().get(wire).expect("the wire");
        [&c.a, &c.b]
            .into_iter()
            .find_map(|e| match e {
                Endpoint::Cp(f, i) if q.functions().get(*f).and_then(|f| f.device) == Some(t) => {
                    Some((*f, *i))
                }
                _ => None,
            })
            .expect("its end at the terminal")
    };
    let before = end(&s);
    run_cmd(
        &mut s,
        "potential.define",
        json!({"at": {"cp": {"function": before.0.to_string(), "idx": before.1}}, "name": "STOP"}),
    );
    let defined_at = |s: &Session| {
        (s.query().potential_defs().iter())
            .find(|(_, d)| d.name.as_str() == "STOP")
            .map(|(_, d)| d.at.clone())
    };
    let found = findings(&s);
    run_cmd(
        &mut s,
        "terminal.swap_sides",
        json!({"terminals": [t.to_string()]}),
    );
    let after = end(&s);
    assert_ne!(after, before);
    assert_eq!(defined_at(&s), Some(Endpoint::Cp(after.0, after.1)));
    assert_eq!(findings(&s), found);
    s.undo(&ew_api::Origin::Gui).expect("one step");
    assert_eq!(defined_at(&s), Some(Endpoint::Cp(before.0, before.1)));
}

/// Where no location tells which wires go to the field, nothing says that both sides are the cabinet's: the strip's
/// setting says which is which, in the window's hint and in the papers alike. The check has no sign of the field there,
/// so it says nothing of the motor's earth on the other side than its phases.
#[test]
fn without_a_location_the_strip_s_setting_names_its_sides_and_the_check_says_nothing() {
    let mut s = without_locations();
    let pe = terminal(&s, "-X1031:PE");
    let sides = |s: &Session| {
        s.terminal_sides(pe.as_uuid())
            .expect("a terminal")
            .sides
            .field_on_2()
    };
    assert_eq!(sides(&s), Some(true));
    let said = |s: &Session| {
        let q = s.query();
        let notes = ew_reports::kinds::reading_notes(&q, true, &ew_derive::short_names(&q));
        (notes.iter())
            .map(|t| ew_derive::text_in(&ew_reports::words::in_languages(t), None).to_owned())
            .find(|t| t.contains("-X1031") || t.starts_with("On a terminal"))
    };
    let words = "Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field.";
    assert!(said(&s).is_some_and(|t| t.ends_with(words)), "{:?}", said(&s));
    run_cmd(
        &mut s,
        "terminal.swap_sides",
        json!({"terminals": [pe.to_string()]}),
    );
    assert_eq!(turned(&s), Vec::<String>::new());
    assert_eq!(
        sides(&s),
        Some(true),
        "the strip's sides stay what its setting says"
    );
}

/// A device of the cabinet with more wires on one side of a strip than on the other, as a relay has whose coil lies on
/// side 1 and whose contact on side 2, all without a location: nothing goes to the field, and the check says nothing.
#[test]
fn a_device_wired_to_both_sides_of_a_strip_is_no_fault_without_a_location() {
    use crate::lists_through_terminals::{STEP, cp, devices, function_of, made, place, run};
    let mut s = common::new_project(3302);
    let page = common::first_page(&s).to_string();
    let card = crate::plc_window::place(&mut s, "EW-GEN-DI-1", 2);
    let card = function_of(&s, card);
    let before = devices(&s);
    run(&mut s, "device.create", json!({"letter": "X", "strip": {}}));
    let strip = made(before, devices(&s));
    for (n, clamp) in [(1, 0), (2, 1), (3, 1)] {
        let t = place(
            &mut s,
            "EW-GEN-TRM-1",
            "ew.iec.terminal@qet10",
            json!({"new_terminal": {"strip": strip.to_string(), "designation": n.to_string()}}),
            (4 * n + 1) * STEP,
        );
        let t = function_of(&s, t);
        let pin = u16::try_from(n - 1).expect("a pin");
        run(
            &mut s,
            "connection.draw",
            json!({"a": cp(card, pin), "b": cp(t, clamp), "page": page}),
        );
    }
    assert_eq!(turned(&s), Vec::<String>::new());
}

/// The terminal of a motor's earth turns to its first wire as the motor's phases lie, also where no location says that
/// the motor stands in the field.
#[test]
fn a_motor_s_earth_turns_beside_its_phases() {
    let mut s = without_locations();
    let pe = terminal(&s, "-X1031:PE");
    let (gone, wire) = {
        let q = s.query();
        let to_motor = wires_at(&q, pe, &Side::Side2);
        let wire = q
            .connections()
            .get(to_motor[0])
            .expect("the wire to the motor")
            .clone();
        let gone: Vec<String> = (to_motor.iter())
            .chain(&wires_at(&q, pe, &Side::Side1))
            .map(ToString::to_string)
            .collect();
        (gone, wire)
    };
    run_cmd(&mut s, "connection.delete", json!({ "connections": gone }));
    // Drawn from the clamp of the cabinet's side.
    let end = |s: &Session, e: &Endpoint| {
        let Endpoint::Cp(f, i) = e else { panic!("{e:?}") };
        let q = s.query();
        let here = q.functions().get(*f).and_then(|f| f.device) == Some(pe);
        let side_1 = (q.get::<FunctionCps>(*f).iter())
            .find(|c| c.side == Some(Side::Side1))
            .map(|c| c.idx);
        let idx = if here {
            side_1.expect("a clamp of side 1")
        } else {
            *i
        };
        json!({"cp": {"function": f.to_string(), "idx": idx}})
    };
    let (a, b) = (end(&s, &wire.a), end(&s, &wire.b));
    let page = wire.page.map(|p| p.to_string());
    let made = common::made(&run_cmd(
        &mut s,
        "connection.draw",
        json!({"a": a, "b": b, "page": page}),
    ));
    assert!(s.terminals_to_turn(&[made]).contains(&pe.as_uuid()));
}

/// A terminal turns when every wire on it is new, on whichever of its sides and levels, and all that tell a side ask for
/// the other one: with a wire that was there before, or one that lies right, it stays as it is drawn.
#[test]
fn a_terminal_turns_when_all_its_wires_are_new() {
    let mut s = common::sample();
    let t = terminal(&s, "-X1031:U");
    // Its wire to the cabinet and its core to the motor.
    let both = |s: &Session| -> Vec<ew_ids::Uuid> {
        let q = s.query();
        let of = |f| {
            q.idx()
                .connected_cps_of_function(f)
                .into_iter()
                .flat_map(|(_, c)| c)
        };
        let on = q.idx().functions_of_device(t).flat_map(of);
        on.map(|c| c.as_uuid()).collect()
    };
    let turns = |s: &Session, new: &[ew_ids::Uuid]| s.terminals_to_turn(new).contains(&t.as_uuid());
    assert_eq!(both(&s).len(), 2);
    assert!(!turns(&s, &both(&s)), "both lie right");
    run_cmd(
        &mut s,
        "terminal.swap_sides",
        json!({"terminals": [t.to_string()]}),
    );
    let new = both(&s);
    assert!(turns(&s, &new));
    assert!(
        !turns(&s, &new[..1]) && !turns(&s, &new[1..]),
        "the other was there before"
    );
}

/// The papers say where the field is from the wires, also without a cabinet drawn (a cable's cores go to the field) and
/// where some terminals of the field's side feed the cabinet; "differs per terminal" is only said of a strip whose
/// field lies on both sides.
#[test]
fn the_papers_say_where_the_field_is_whatever_the_project_has() {
    let notes = |s: &Session| -> Vec<String> {
        let q = s.query();
        (ew_reports::kinds::reading_notes(&q, true, &ew_derive::short_names(&q)).iter())
            .map(|t| ew_derive::text_in(&ew_reports::words::in_languages(t), None).to_owned())
            .collect()
    };
    let s = crate::field_devices::without_a_layout();
    let words = "-X1031 and -X1041 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field.";
    assert!(notes(&s).iter().any(|t| t.ends_with(words)), "{:#?}", notes(&s));

    let mut s = common::sample();
    let button = terminal(&s, "-102S2");
    crate::field_devices::move_to(&mut s, &[button], "+FLD");
    let words = "On -X1021 Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field, with wires of the \
                 cabinet on it too.";
    assert!(notes(&s).iter().any(|t| t == words), "{:#?}", notes(&s));
}
