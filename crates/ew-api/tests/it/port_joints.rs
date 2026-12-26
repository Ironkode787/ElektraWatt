// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An end that goes into another part's port (doc 11 §2.8), on the sample with parts of one's own: a column drawn with
//! a flow control that screws into the cylinder, and a project whose part said nothing put right by its part, Turn it
//! round and Screw it in.

use std::collections::BTreeMap;

use ew_api::commands::{DriveValve, SpeedParam};
use ew_api::{AnyCommand, Session};
use ew_derive::{Q, TubeRows};
use ew_ids::{Id, Uuid};
use ew_schema::{Connection, ConnectionKind, Device, Part};
use serde_json::{Value, json};

use crate::common;
use crate::drive_cylinder::{drive, own_part, own_part_with};

/// Two spare valves of the sample's valve terminal.
const SPARE: &str = "-201K1-Q3";
const SPARE_2: &str = "-201K1-Q4";

fn run(s: &mut Session, name: &str, params: Value) -> Vec<String> {
    let r = s
        .execute(&AnyCommand {
            name: name.into(),
            params,
        })
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    r.outcome.notices.iter().map(ew_api::Text::english).collect()
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(s.resolve_reference(&format!("tag:{tag}")).expect(tag))
}

/// An own flow control OWN-FCV-7 with the ports `ports`.
fn flow_control(s: &mut Session, n: u128, ports: Value) -> Id<Part> {
    own_part_with(s, "EW-GEN-FCV-1", "OWN-FCV-7", n, |p| {
        p["sections"]["fluid"]["ports"] = ports;
    })
}

/// Its ports as its sheet says them: port 1 a push-in for 6 mm, port 2 an external thread.
fn screws_in() -> Value {
    json!([
        {"designation": "1", "push_in_od": 6_000_000},
        {"designation": "2", "connection": "external_thread", "thread": "G1/8"},
    ])
}

/// The column of `valve` with `cylinder` and a flow control `flow` at each port, drawn; its toast.
fn driven(s: &mut Session, valve: &str, cylinder: Id<Part>, flow: Id<Part>) -> String {
    let cmd = DriveValve {
        speed: SpeedParam::FlowControls,
        speed_part: Some(flow),
        ..drive(device(s, valve), Some(cylinder))
    };
    let any = s.drive_command(cmd).expect("composed");
    let r = s.execute(&any).unwrap_or_else(|e| panic!("{e}"));
    r.outcome.notices[0].english()
}

/// The lines at the devices made from part number `number`: each with whether it is a joint and its route.
fn lines(q: &Q, number: &str) -> BTreeMap<Uuid, (bool, Connection)> {
    let of = |f: &ew_derive::CpRef| {
        let d = ew_derive::port_device(q, *f)?;
        let part = q.devices().get(d)?.own_part()?.part.copy;
        Some(q.parts().get(part)?.item.part_number.as_str() == number)
    };
    (q.connections().iter())
        .filter(|(_, c)| {
            ew_derive::port_to_port(q, c).is_some_and(|ends| ends.iter().any(|(cp, _)| of(cp) == Some(true)))
        })
        .map(|(id, c)| {
            let joint = ew_derive::port_mounted(q, c).is_some();
            (id.as_uuid(), (joint, (**c).clone()))
        })
        .collect()
}

/// The findings of `rule`: each message with its fix.
fn findings(s: &Session, rule: &str) -> Vec<(String, Option<ew_checks::QuickFix>)> {
    (s.check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
        .findings
        .iter())
    .filter(|f| f.rule == rule)
    .map(|f| (f.message(), f.fix.clone()))
    .collect()
}

/// Drive a cylinder… with a flow control whose port 2 goes in (rules 17 to 19): the port that goes in at the cylinder,
/// two tubes and two joints, no tube part at a joint, the toast counting tubes; the lists and the checks ask nothing at
/// the joints.
#[test]
fn a_column_with_a_flow_control_that_screws_in_has_two_tubes() {
    let mut s = common::sample();
    let cylinder = own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-1", 0);
    let flow = flow_control(&mut s, 1, screws_in());
    let rows = |s: &Session| s.query().get::<TubeRows>(()).len();
    let (before, missing) = (rows(&s), findings(&s, "EW-FL-007").len());
    let said = driven(&mut s, SPARE, cylinder, flow);
    assert!(
        said.ends_with("with 2 flow controls (screwed into its ports) and 2 tubes."),
        "{said}"
    );
    assert_eq!(rows(&s) - before, 2);
    let q = s.query();
    let drawn = lines(&q, "OWN-FCV-7");
    assert_eq!(drawn.len(), 4);
    for (joint, c) in drawn.values() {
        let ConnectionKind::Fluid(line) = &c.kind else {
            panic!("a fluid line");
        };
        assert_eq!(*joint, line.tube.is_empty(), "a joint alone has no tube: {c:?}");
        let ends = ew_derive::port_to_port(&q, c).expect("port to port");
        let own = |(cp, _): &&(ew_derive::CpRef, _)| {
            (q.functions().get(cp.function))
                .and_then(|f| q.fndefs().get(f.def))
                .is_some_and(|d| d.item.category.0.as_str() == "FlowControl")
        };
        let (cp, _) = ends.iter().find(own).expect("the flow control's end");
        assert_eq!(ew_derive::port_name(&q, *cp), if *joint { "2" } else { "1" });
    }
    drop(q);
    assert_eq!(findings(&s, "EW-FL-031"), []);
    assert_eq!(findings(&s, "EW-FL-032"), []);
    assert_eq!(findings(&s, "EW-FL-007").len(), missing);
}

/// A project of last month (rules 14, 15, 22 and 23): its part says nothing, so the program drew port 1 at the cylinder
/// and counts four tubes, and asks once. The part says External thread: port 2 of each is now said to stand at the
/// valve, and Turn it round puts each right without moving a line; a tube with a part of its own stays a tube until
/// Screw it in. Undo gives each step back.
#[test]
fn a_part_that_says_it_at_last_puts_every_use_right() {
    let mut s = common::sample();
    let cylinder = own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-1", 0);
    let flow = flow_control(
        &mut s,
        1,
        json!([{"designation": "1", "push_in_od": 6_000_000}, {"designation": "2", "thread": "G1/8"}]),
    );
    let joints = |s: &Session| lines(&s.query(), "OWN-FCV-7").values().filter(|l| l.0).count();
    let said = driven(&mut s, SPARE, cylinder, flow);
    assert!(said.ends_with("with 2 flow controls and 4 tubes."), "{said}");
    driven(&mut s, SPARE_2, cylinder, flow);
    assert_eq!(joints(&s), 0);
    assert_eq!(lines(&s.query(), "OWN-FCV-7").len(), 8);
    let asked = findings(&s, "EW-FL-032");
    assert!(
        asked.len() == 1 && asked[0].0.starts_with("OWN-FCV-7 (-"),
        "once for the part: {asked:?}"
    );
    assert_eq!(findings(&s, "EW-FL-031"), []);

    // The part's word, in one step for all its uses.
    say_ports(&mut s, screws_in());
    assert_eq!(findings(&s, "EW-FL-032"), []);
    // Port 2 of each is at the valve, on a tube with the part its push-in port asks: each is named with Turn it round,
    // which moves no line and leaves each tube its part.
    let asked = findings(&s, "EW-FL-031");
    assert_eq!(asked.len(), 4, "{asked:?}");
    let all = |s: &Session| -> BTreeMap<Uuid, Connection> {
        (lines(&s.query(), "OWN-FCV-7").into_iter())
            .map(|(id, (_, c))| (id, c))
            .collect()
    };
    let before = all(&s);
    for (words, fix) in &asked {
        assert!(
            words.contains(", away from the cylinder. Use Turn it round to screw it into port "),
            "{words}"
        );
        let fix = fix.clone().expect("a fix");
        assert_eq!(fix.command, "rep.turn_round");
        run(&mut s, &fix.command, fix.params);
    }
    let after = all(&s);
    assert!(before.keys().eq(after.keys()));
    for (id, was) in &before {
        let is = &after[id];
        assert_eq!((&was.route, &was.kind), (&is.route, &is.kind), "no line moves");
        assert_ne!(
            (&was.a, &was.b),
            (&is.a, &is.b),
            "each goes over to the other port"
        );
    }
    // The stretch at the cylinder took the tube part of its line too: a tube of its own until Screw it in.
    let asked = findings(&s, "EW-FL-031");
    assert_eq!((asked.len(), joints(&s)), (4, 0), "{asked:?}");
    for (words, fix) in &asked {
        assert!(
            words.ends_with(" is drawn at it. Use Screw it in, or choose a fitting for that end."),
            "{words}"
        );
        let fix = fix.clone().expect("a fix");
        assert_eq!(fix.command, "fluid.tube.screw_in");
        run(&mut s, &fix.command, fix.params);
    }
    assert_eq!(joints(&s), 4);
    assert_eq!(findings(&s, "EW-FL-031"), []);
    for _ in 0..4 {
        s.undo(&ew_api::Origin::Gui).unwrap();
    }
    assert_eq!(all(&s), after);
    for _ in 0..4 {
        s.undo(&ew_api::Origin::Gui).unwrap();
    }
    assert_eq!(all(&s), before);
}

/// The ports of the held OWN-FCV-7 become `ports`, for all its uses.
fn say_ports(s: &mut Session, ports: Value) {
    let (copy, mut item) = {
        let q = s.query();
        let copy = q.devices().iter().find_map(|(_, d)| {
            let c = d.own_part()?.part.copy;
            (q.parts().get(c)?.item.part_number.as_str() == "OWN-FCV-7").then_some(c)
        });
        let copy = copy.expect("a flow control");
        let item = serde_json::to_value(&q.parts().get(copy).expect("held").item).expect("JSON");
        (copy, item)
    };
    item["sections"]["fluid"]["ports"] = ports;
    common::run_cmd(
        s,
        "part.edit_copy",
        json!({"copy": copy.to_string(), "part": item}),
    );
}

/// The same project with Propose fittings… applied first, as the program offers it (rules 5, 14, 15, 22): when the part
/// says External thread, no fitting is lost from the lists and none hides a finding. The checks name what stands the
/// wrong way round and each fitting that does not go there; Turn it round and Screw it in take off the fittings that go
/// on no end any more and name them; a line that is a joint but for its fittings is one after Turn it round. Undo gives
/// every step back.
#[test]
fn fittings_set_before_the_part_said_it_hide_nothing_and_go_with_the_command() {
    let mut s = common::sample();
    let cylinder = own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-1", 0);
    let silent =
        json!([{"designation": "1", "push_in_od": 6_000_000}, {"designation": "2", "thread": "G1/8"}]);
    let flow = flow_control(&mut s, 1, silent);
    driven(&mut s, SPARE, cylinder, flow);
    let mine: Vec<Uuid> = lines(&s.query(), "OWN-FCV-7").into_keys().collect();
    let proposal = s.propose_fittings(&mine);
    let first = vec![Some(0); proposal.groups.len()];
    s.execute(&proposal.command(&first).expect("a command"))
        .expect("set");
    let fittings = |s: &Session| {
        let q = s.query();
        let rows = q.get::<TubeRows>(());
        let mut at: Vec<String> = (rows.iter())
            .filter(|r| mine.contains(&r.id.as_uuid()))
            .flat_map(|r| [&r.from, &r.to])
            .filter(|e| e.fitting.is_some())
            .map(|e| e.text.clone())
            .collect();
        at.sort();
        at
    };
    let joints = |s: &Session| lines(&s.query(), "OWN-FCV-7").values().filter(|l| l.0).count();
    // One of the two stretches at the cylinder has nothing but its fitting.
    let at_cylinder: Vec<Uuid> = {
        let q = s.query();
        (lines(&q, "OWN-FCV-7").into_iter())
            .filter(|(_, (_, c))| {
                (ew_derive::port_to_port(&q, c).expect("ports").iter()).any(|(cp, _)| {
                    ew_derive::port_device(&q, *cp).is_some_and(|d| ew_derive::is_actuator(&q, d))
                })
            })
            .map(|(id, _)| id)
            .collect()
    };
    assert_eq!(at_cylinder.len(), 2);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "path": "tube_part", "targets": [at_cylinder[0].to_string()], "value": null}),
    );
    let set = fittings(&s);
    assert_eq!(set.len(), 4, "port 2 and the cylinder, twice: {set:?}");
    assert_eq!(findings(&s, "EW-FL-031"), []);

    say_ports(&mut s, screws_in());
    assert_eq!((fittings(&s), joints(&s)), (set.clone(), 0), "nothing is lost");
    let said = findings(&s, "EW-FL-031");
    let of = |words: &str| {
        said.iter()
            .filter(|f| f.0.contains(words))
            .cloned()
            .collect::<Vec<_>>()
    };
    let (wrong, round) = (
        of(" does not go on port 2 of "),
        of(", away from the cylinder. Use Turn it round"),
    );
    assert_eq!((said.len(), wrong.len(), round.len()), (4, 2, 2), "{said:?}");
    assert!(
        wrong[0].0.starts_with("Fitting EW-GEN-FIT-6 does not go on port 2 of -")
            && wrong[0].0.ends_with(
                ": the fitting has an external thread and the port has an external thread. Remove the fitting and use Propose \
                 fittings… to choose one with an internal thread."
            ),
        "{wrong:?}"
    );
    // Its fix takes the fitting off that end, and what stands the wrong way round is said as before.
    let fix = wrong[0].1.clone().expect("a fix");
    run(&mut s, &fix.command, fix.params);
    assert_eq!((fittings(&s).len(), findings(&s, "EW-FL-031").len()), (3, 3));
    s.undo(&ew_api::Origin::Gui).expect("undone");
    assert_eq!(fittings(&s), set);

    let off = "Fitting removed because it is no longer needed there: ";
    let mut took: Vec<usize> = Vec::new();
    for (_, fix) in &round {
        let fix = fix.clone().expect("a fix");
        let said = run(&mut s, &fix.command, fix.params);
        let said = said.iter().find(|n| n.starts_with(off)).expect("said");
        took.push(said.matches("EW-GEN-FIT-6 at -").count());
    }
    took.sort_unstable();
    assert_eq!(
        took,
        [1, 2],
        "the one at port 1, and with it the one at the joint"
    );
    assert_eq!((fittings(&s).len(), joints(&s)), (1, 1));
    let said = findings(&s, "EW-FL-031");
    let [(words, Some(fix))] = &said[..] else {
        panic!("the stretch with a tube part: {said:?}");
    };
    assert!(
        words.contains(" is drawn at it. Use Screw it in, or choose a fitting for that end."),
        "{words}"
    );
    let said = run(&mut s, &fix.command, fix.params.clone());
    assert!(said.iter().any(|n| n.starts_with(off)), "{said:?}");
    assert_eq!((fittings(&s), joints(&s)), (Vec::new(), 2));
    assert_eq!(findings(&s, "EW-FL-031"), []);
    let left = |s: &Session| {
        (lines(&s.query(), "OWN-FCV-7").values())
            .filter(|(_, c)| matches!(&c.kind, ConnectionKind::Fluid(l) if l.fitting_a.is_some() || l.fitting_b.is_some()))
            .count()
    };
    assert_eq!(left(&s), 0, "none stays unseen on a joint");
    for _ in 0..3 {
        s.undo(&ew_api::Origin::Gui).expect("undone");
    }
    assert_eq!((fittings(&s), joints(&s)), (set, 0));
}

/// A device of part `part` placed on page 201 of the sample as the symbol `key`, on the grid at `at` steps: its
/// function.
fn placed(s: &mut Session, part: Id<Part>, (letter, key): (&str, &str), at: [i64; 2]) -> Uuid {
    let page = s.page_tables("201").expect("page 201").page;
    let embed = s.starter_embed_part(part.as_uuid(), key).expect("closure");
    let copies = embed.map_or_else(Vec::new, |e| e.copies);
    let symbol = s.starter_symbol_copy(key).expect("its symbol");
    let r = common::run_cmd(
        s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(),
            "pos": [at[0] * 7_937_500, at[1] * 7_937_500],
            "target": {"from_part": {"part": part.to_string(), "template": 0, "letter": letter}}, "copies": copies}),
    );
    let made = r
        .created
        .iter()
        .find(|(kind, _)| *kind == ew_schema::Kind::Function);
    made.expect("its function").1.as_uuid()
}

/// A gauge of one's own with an external thread, drawn at a port with the Tube tool and its tube part chosen, stands in
/// that port: the notice says so and no tube part is stored. Turn it round is refused for it in words, since it has one
/// port; a flow control turned takes what closes its port along, so that it stays where it is on the page.
#[test]
fn a_gauge_of_ones_own_is_screwed_in_as_it_is_drawn() {
    let mut s = common::sample();
    let gauge = own_part_with(&mut s, "EW-GEN-GAU-1", "OWN-GAU-1", 0, |p| {
        p["sections"]["fluid"]["ports"] =
            json!([{"designation": "1", "connection": "external_thread", "thread": "G1/8"}]);
    });
    let gauge = placed(&mut s, gauge, ("P", "ew.iso.pressure-gauge@qet10"), [4, 4]);
    let valve = device(&s, SPARE);
    let valve = {
        let q = s.query();
        let f = (q.idx().functions_of_device(valve)).find(|f| {
            q.get::<ew_derive::FunctionCps>(*f)
                .iter()
                .any(|c| c.designation == "4")
        });
        f.expect("its valve function").as_uuid()
    };
    run(
        &mut s,
        "fluid.port.close",
        json!({"function": valve.to_string(), "idx": 1}),
    );
    let tube = {
        let q = s.query();
        let t = (q.parts().iter()).find(|(_, p)| p.item.kind == ew_schema::PartKind::Tube);
        t.expect("a tube part").0.to_string()
    };
    let before = s.query().get::<TubeRows>(()).len();
    let said = run(
        &mut s,
        "connection.draw",
        json!({"a": {"cp": {"function": gauge.to_string(), "idx": 0}},
            "b": {"cp": {"function": valve.to_string(), "idx": 1}},
            "kind": {"fluid": {"tube": {"part": {"copy": tube}}}}}),
    );
    assert!(
        said.iter()
            .any(|t| t.ends_with(" is screwed into port 2 of -201K1-Q3 without a tube.")),
        "{said:?}"
    );
    assert_eq!(s.query().get::<TubeRows>(()).len(), before);

    // On a tube of its own it wants the fitting with an internal thread: the check says so, Propose fittings… has it,
    // and set, nothing is left to say. Undo gives the joint back.
    let line = {
        let q = s.query();
        let l = (q.connections().iter()).find(|(_, c)| {
            ew_derive::port_mounted(&q, c).is_some_and(|j| j.end.function == Id::from_uuid(gauge))
        });
        l.expect("the joint").0.as_uuid()
    };
    run(
        &mut s,
        "fluid.length.set",
        json!({"lines": [line.to_string()], "length": 500_000_000}),
    );
    let tube = json!({"lines": [line.to_string()], "set": {"part": {"copy": tube}}});
    run(&mut s, "fluid.tube.set", tube);
    assert_eq!(findings(&s, "EW-FL-031").len(), 1);
    let proposal = s.propose_fittings(&[line]);
    let [group] = &proposal.groups[..] else {
        panic!("one end: {:?}", proposal.groups);
    };
    assert_eq!(
        (group.external, group.offers[0].number.as_str()),
        (true, "EW-GEN-FIT-I-G18-6")
    );
    s.execute(&proposal.command(&[Some(0)]).expect("a command"))
        .expect("set");
    assert_eq!(findings(&s, "EW-FL-031"), []);
    for _ in 0..3 {
        s.undo(&ew_api::Origin::Gui).expect("undone");
    }
    assert_eq!(s.query().get::<TubeRows>(()).len(), before);
    let rep_of = |s: &Session, f: Uuid| {
        let q = s.query();
        let r = (q.reps().iter()).find(|(_, r)| r.functions.contains(&Id::from_uuid(f)));
        r.expect("drawn").0
    };
    let turn = |s: &mut Session, f: Uuid| {
        let rep = rep_of(s, f).to_string();
        s.execute(&AnyCommand {
            name: "rep.turn_round".into(),
            params: json!({"rep": rep}),
        })
    };
    let why = turn(&mut s, gauge).expect_err("one port").to_string();
    assert!(
        why.contains("Only a device with two ports can be turned round"),
        "{why}"
    );

    let flow = flow_control(&mut s, 1, screws_in());
    let flow = placed(&mut s, flow, ("R", "ew.iso.flow-control-one-way@qet10"), [8, 4]);
    let name = |s: &Session, idx: u16| {
        let cps = s.query().get::<ew_derive::FunctionCps>(Id::from_uuid(flow));
        cps.iter().find(|c| c.idx == idx).map(|c| c.designation.clone())
    };
    assert_eq!(name(&s, 0).as_deref(), Some("1"));
    run(
        &mut s,
        "fluid.port.close",
        json!({"function": flow.to_string(), "idx": 0, "closure": {"kind": "plug"}}),
    );
    let closed = |s: &Session| [0, 1].map(|i| s.closed_port(flow, i).is_some());
    assert_eq!(closed(&s), [true, false]);
    turn(&mut s, flow).expect("turned");
    assert_eq!(closed(&s), [false, true]);
    turn(&mut s, flow).expect("turned back");
    assert_eq!(closed(&s), [true, false]);
}

/// A gauge of one's own whose part says nothing of its mounting, in the valve's cabinet (rule 9, doc 13 §3.5): on a
/// tube it asks for a place there; screwed into the valve's port it is held by that port, so the check asks for none,
/// the assembly list names the port and the rework list says that it goes there. A flow control in a cylinder's port is
/// named so too.
#[test]
fn what_a_port_holds_asks_for_no_place_and_the_rework_list_says_where_it_goes() {
    let dir = ew_testdir::Tmp::new("ew-port-rework");
    let (mut s, _) = crate::rework_cabinet::archived(&dir, |_| {});
    let gauge = own_part_with(&mut s, "EW-GEN-GAU-1", "OWN-GAU-1", 0, |p| {
        p["sections"]["fluid"]["ports"] =
            json!([{"designation": "1", "connection": "external_thread", "thread": "G1/8"}]);
        assert!(p.get("mech").is_none(), "it says nothing of its mounting");
    });
    let gauge = placed(&mut s, gauge, ("P", "ew.iso.pressure-gauge@qet10"), [4, 4]);
    let valve = device(&s, SPARE);
    let (valve_port, cabinet, tag, device_id) = {
        let q = s.query();
        let f = (q.idx().functions_of_device(valve)).find(|f| {
            q.get::<ew_derive::FunctionCps>(*f)
                .iter()
                .any(|c| c.designation == "4")
        });
        let d = q
            .functions()
            .get(Id::from_uuid(gauge))
            .and_then(|f| f.device)
            .expect("its device");
        let node = (q
            .get::<ew_derive::StructureOf>(valve)
            .node(ew_rds::Aspect::Location))
        .expect("in a cabinet");
        (
            f.expect("its valve function").as_uuid(),
            node.to_string(),
            ew_derive::short_tag(&q, d),
            d.to_string(),
        )
    };
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [device_id], "path": "structure.location", "value": {"node": cabinet}}),
    );
    run(
        &mut s,
        "connection.draw",
        json!({"a": {"cp": {"function": gauge.to_string(), "idx": 0}},
            "b": {"cp": {"function": valve_port.to_string(), "idx": 1}},
            "kind": {"fluid": {"length": {"manual": 500_000_000}}}}),
    );
    let asks = |s: &Session| {
        (findings(s, "EW-LAY-001").iter())
            .filter(|f| f.0.contains(&format!("{tag} ")))
            .count()
    };
    assert_eq!(asks(&s), 1, "on a tube it is a device of the cabinet");
    s.save().expect("saved");
    let file = dir.join("with-tube.ewz");
    std::fs::write(&file, s.export_ewz().expect("exported").bytes).expect("written");
    let base = ew_api::ReworkBase::File(file);
    let line = {
        let q = s.query();
        let on = |c: &Connection| {
            ew_derive::port_to_port(&q, c)
                .is_some_and(|e| e.iter().any(|(cp, _)| cp.function == Id::from_uuid(gauge)))
        };
        (q.connections().iter())
            .find(|(_, c)| on(c))
            .expect("drawn")
            .0
            .to_string()
    };
    run(&mut s, "fluid.tube.screw_in", json!({"lines": [line]}));
    assert_eq!(asks(&s), 0, "held by the port");
    let list = s.rework_csv(&s.rework(&base).expect("the archive opens"));
    let rows: Vec<&str> = list.lines().filter(|l| l.contains(&tag)).collect();
    assert!(
        rows.iter()
            .any(|l| l.starts_with(&format!("data,Move device,{tag},")) && l.contains("in port -201K1-Q3:2")),
        "{rows:?}"
    );
    assert!(rows.iter().all(|l| !l.contains("place missing")), "{rows:?}");

    // New since that archive, the same parts say in their rows which port they go in.
    let cylinder = own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-1", 2);
    let flow = flow_control(&mut s, 1, screws_in());
    driven(&mut s, SPARE_2, cylinder, flow);
    let list = s.rework_csv(&s.rework(&base).expect("the archive opens"));
    let new: Vec<&str> = (list.lines())
        .filter(|l| l.starts_with("data,Mount device,") && l.contains("in port +FLD-"))
        .collect();
    assert_eq!(new.len(), 2, "{list}");
    assert!(
        new[0].contains(":A; OWN-FCV-7,") && new[1].contains(":B; OWN-FCV-7,"),
        "{new:?}"
    );
}
