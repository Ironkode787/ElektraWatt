// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cut followed by a paste is a move (doc 06 §3.6): the sample's terminals of -X1021, cut on folio 102 and pasted on
//! folio 101, are the same terminals of the same strip with their parts, the block of two levels and the bridges they
//! had, and nothing is left behind (no wire left open on 102, no bridge twice). And a strip whose terminals a cut
//! left behind is deleted with them once no wire reaches them, while one with a terminal drawn or wired is refused in
//! words that say where.

use crate::common;

use std::collections::BTreeSet;

use ew_api::Session;
use ew_ids::{Id, Uuid};
use ew_schema::{Connection, Device, Page};
use serde_json::json;

/// The sample's strip whose terminals 1 to 8 are drawn alone on folio 102, bridged and wired.
fn strip(s: &Session) -> Id<Device> {
    Id::from_uuid(s.resolve_reference("tag:-X1021").expect("the strip"))
}

/// The strip's terminals, with their parts and levels.
fn terminals(s: &Session, strip: Id<Device>) -> BTreeSet<(Uuid, String, usize)> {
    let q = s.query();
    q.idx()
        .terminals_of_strip(strip)
        .filter_map(|t| {
            let d = q.devices().get(t)?;
            Some((
                t.as_uuid(),
                format!("{:?}", d.parts),
                d.aspects.terminal.as_ref()?.levels.len(),
            ))
        })
        .collect()
}

/// The symbols of the strip's terminals on folio `folio`.
fn symbols_on(s: &Session, strip: Id<Device>, folio: &str) -> Vec<Uuid> {
    let mine: BTreeSet<Uuid> = terminals(s, strip).into_iter().map(|t| t.0).collect();
    s.page_tables(folio)
        .unwrap()
        .reps
        .iter()
        .filter(|r| r.device.is_some_and(|d| mine.contains(&d)))
        .map(|r| r.id)
        .collect()
}

/// The connections that end at the strip's terminals, with their pages.
fn wires_at(s: &Session, strip: Id<Device>) -> Vec<(Id<Connection>, Option<Id<Page>>)> {
    let q = s.query();
    let fns: BTreeSet<_> = q
        .idx()
        .terminals_of_strip(strip)
        .flat_map(|t| q.idx().functions_of_device(t).collect::<Vec<_>>())
        .collect();
    q.connections()
        .iter()
        .filter(|(_, c)| {
            [&c.a, &c.b]
                .iter()
                .any(|e| e.function().is_some_and(|f| fns.contains(&f)))
        })
        .map(|(id, c)| (id, c.page))
        .collect()
}

/// The folio's page.
fn page(s: &Session, folio: &str) -> Id<Page> {
    let q = s.query();
    q.pages()
        .iter()
        .find(|(_, p)| p.folio.number.to_string() == folio)
        .map(|(id, _)| id)
        .expect("the page")
}

/// Cut as the window cuts: the fragment of `reps`, then `edit.delete` of them.
fn cut(s: &mut Session, reps: &[Uuid]) -> serde_json::Value {
    let fragment = ew_api::window::parse_fragment(&s.copy_fragment(reps).expect("copied").text)
        .expect("the copy reads")
        .params;
    let targets: Vec<_> = reps
        .iter()
        .map(|r| json!({"kind": "representation", "id": r.to_string()}))
        .collect();
    common::run_cmd(s, "edit.delete", json!({ "targets": targets }));
    fragment
}

/// The strip's bridge groups as their terminals, and how many bridge connections it has.
fn bridges(s: &Session, strip: Id<Device>) -> (BTreeSet<Vec<Uuid>>, usize) {
    let q = s.query();
    let groups = q.get::<ew_derive::StripBridges>(strip);
    (
        groups
            .iter()
            .map(|g| g.terminals.iter().map(|t| t.as_uuid()).collect())
            .collect(),
        groups.iter().map(|g| g.connections.len()).sum(),
    )
}

fn delete_strip(strip: Id<Device>) -> ew_api::AnyCommand {
    ew_api::AnyCommand {
        name: "edit.delete".into(),
        params: json!({"targets": [{"kind": "device", "id": strip.as_uuid().to_string()}]}),
    }
}

#[test]
fn cut_terminals_pasted_on_another_page_are_the_same_terminals() {
    let mut s = common::sample();
    let strip = strip(&s);
    // A block of two levels first: terminal 6 joined into 5.
    let five = s.resolve_reference("tag:-X1021:5").expect("terminal 5");
    let six = s.resolve_reference("tag:-X1021:6").expect("terminal 6");
    let six_rep = s
        .page_tables("102")
        .unwrap()
        .reps
        .iter()
        .find(|r| r.device == Some(six))
        .expect("6 on 102")
        .id;
    common::run_cmd(
        &mut s,
        "rep.join_device",
        json!({"rep": six_rep.to_string(), "device": five.to_string()}),
    );
    let before = terminals(&s, strip);
    let bridged = bridges(&s, strip);
    assert!(!bridged.0.is_empty(), "the sample's bridges");
    let (p101, p102) = (page(&s, "101"), page(&s, "102"));
    assert!(
        wires_at(&s, strip).iter().any(|(_, p)| *p == Some(p102)),
        "wired on 102"
    );
    let reps = symbols_on(&s, strip, "102");
    let fragment = cut(&mut s, &reps);
    let devices = s.query().devices().iter().count();
    let at = fragment["anchor"].clone();
    common::run_cmd(
        &mut s,
        "edit.paste",
        json!({"page": p101.to_string(), "at": at, "fragment": fragment}),
    );
    assert_eq!(
        terminals(&s, strip),
        before,
        "the same terminals of the same strip, parts and levels"
    );
    assert_eq!(s.query().devices().iter().count(), devices, "no device made anew");
    assert_eq!(symbols_on(&s, strip, "101").len(), reps.len(), "drawn on 101");
    assert!(symbols_on(&s, strip, "102").is_empty());
    assert_eq!(bridges(&s, strip), bridged, "the same bridges, each once");
    assert!(
        wires_at(&s, strip).iter().all(|(_, p)| *p != Some(p102)),
        "no wire left open on 102"
    );
}

#[test]
fn a_strip_left_unplaced_by_a_cut_is_deleted_with_its_terminals_and_a_drawn_one_is_refused() {
    let mut s = common::sample();
    let strip = strip(&s);
    let drawn = s
        .execute(&delete_strip(strip))
        .expect_err("a strip whose terminals are drawn");
    assert!(drawn.to_string().contains("is drawn on page 102"), "{drawn}");
    let reps = symbols_on(&s, strip, "102");
    cut(&mut s, &reps);
    // The cut leaves the wires to the devices it did not take open, ending at the unplaced terminals: drawn on no
    // page, they could not be found to delete first, so the strip takes them along.
    let left = wires_at(&s, strip);
    assert!(!left.is_empty(), "wires left at the cut terminals");
    common::run_cmd(&mut s, "edit.delete", delete_strip(strip).params);
    let q = s.query();
    assert!(q.devices().get(strip).is_none(), "the strip goes");
    assert!(
        q.devices()
            .iter()
            .all(|(_, d)| d.aspects.terminal.as_ref().is_none_or(|t| t.strip != strip)),
        "with its terminals"
    );
    assert!(
        left.iter().all(|(c, _)| q.connections().get(*c).is_none()),
        "and their wires"
    );
}

/// The paste that brings the cut terminals back to folio 101 removes the wires the cut left open at them on 102, and
/// its notice says how many and on which page.
#[test]
fn the_paste_names_the_wires_it_removes_on_the_old_page() {
    let mut s = common::sample();
    let strip = strip(&s);
    let (p101, p102) = (page(&s, "101"), page(&s, "102"));
    let reps = symbols_on(&s, strip, "102");
    let fragment = cut(&mut s, &reps);
    // The wires on 102 to devices the cut did not take (those between the terminals are in the copy).
    let copied: BTreeSet<String> = fragment["records"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["$k"] == "connection")
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    let left = wires_at(&s, strip)
        .iter()
        .filter(|(c, p)| *p == Some(p102) && !copied.contains(&c.as_uuid().to_string()))
        .count();
    assert!(left > 1, "the cut leaves wires open on 102");
    let at = fragment["anchor"].clone();
    let receipt = common::run_cmd(
        &mut s,
        "edit.paste",
        json!({"page": p101.to_string(), "at": at, "fragment": fragment}),
    );
    let notices: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    // Each wire by its number, the first three and how many more, page first (doc 06 §3.6).
    let said = format!(
        "page 102 loses wire 102.1, wire 102.2, wire 102.6 and {} more, which ended at the moved symbols",
        left - 3
    );
    assert!(notices.contains(&said), "{notices:?}");
}

/// The symbols of the devices `devices` on folio `folio`.
fn reps_of(s: &Session, folio: &str, devices: &[Uuid]) -> Vec<Uuid> {
    s.page_tables(folio)
        .unwrap()
        .reps
        .iter()
        .filter(|r| r.device.is_some_and(|d| devices.contains(&d)))
        .map(|r| r.id)
        .collect()
}

/// A wire cut and pasted is the same wire in another place and keeps its number's counter where that is free on the
/// page it comes to; a copy pasted is a new wire and takes the next free number (doc 08 §5.3). The door's push buttons
/// -102S2 and -102S1 and the wire between them, cut from 102 and pasted on a new page: the wire prints its counter
/// there. Copied from the new page and pasted beside them: the copy's wire takes the page's next free number.
#[test]
fn a_cut_wire_keeps_its_counter_and_a_copy_takes_the_next_free() {
    let mut s = common::sample();
    let number = common::wire_between(&s, "-102S2 (door),12", "-102S1 (door),13");
    let counter = number.rsplit_once('.').expect("<page>.<counter>").1.to_owned();
    let after = page(&s, "104").to_string();
    let receipt = common::run_cmd(
        &mut s,
        "page.create",
        json!({"kind": "multi_line", "after": after}),
    );
    let new_page: Uuid = receipt
        .outcome
        .primary
        .map(|(_, id)| id.as_uuid())
        .expect("the new page");
    let folio = s
        .query()
        .pages()
        .get(Id::from_uuid(new_page))
        .map(|p| ew_derive::folio_label(p))
        .expect("its folio");
    let buttons: Vec<Uuid> = ["-102S1", "-102S2"]
        .iter()
        .map(|t| s.resolve_reference(&format!("tag:{t}")).expect("the button"))
        .collect();
    let reps = reps_of(&s, "102", &buttons);
    let fragment = cut(&mut s, &reps);
    let at = fragment["anchor"].clone();
    common::run_cmd(
        &mut s,
        "edit.paste",
        json!({"page": new_page.to_string(), "at": at, "fragment": fragment}),
    );
    // The buttons take the new page's tags; the wire between them is the one wire there.
    let on_page = |s: &Session| -> BTreeSet<String> {
        s.wire_numbers()
            .into_iter()
            .map(|(_, n)| n)
            .filter(|n| n.starts_with(&format!("{folio}.")))
            .collect()
    };
    assert_eq!(
        on_page(&s),
        BTreeSet::from([format!("{folio}.{counter}")]),
        "the cut wire keeps its counter on the page it comes to"
    );
    let reps = reps_of(&s, &folio, &buttons);
    let copy = ew_api::window::parse_fragment(&s.copy_fragment(&reps).expect("copied").text)
        .expect("the copy reads")
        .params;
    let anchor = &copy["anchor"];
    let beside = json!([anchor[0].as_i64().expect("x") + 39_687_500, anchor[1].clone()]);
    let before: BTreeSet<String> = s.wire_numbers().into_iter().map(|(_, n)| n).collect();
    common::run_cmd(
        &mut s,
        "edit.paste",
        json!({"page": new_page.to_string(), "at": beside, "fragment": copy}),
    );
    let now: BTreeSet<String> = s.wire_numbers().into_iter().map(|(_, n)| n).collect();
    let new: Vec<&String> = now.difference(&before).collect();
    let next = counter.parse::<u32>().expect("a counter") + 1;
    assert_eq!(
        new,
        [&format!("{folio}.{next}")],
        "the copy's wire takes the next free number"
    );
}

/// Two 3-pole breakers on page 1 joined by a 3-core cable (marked on page 1), plus an empty page 2.
fn two_devices_three_core_cable(seed: u64) -> (Session, Id<Device>, Vec<Uuid>, Uuid, Uuid) {
    let mut s = common::new_project(seed);
    let p1 = common::first_page(&s);
    let p2 = common::made(&run_cmd_in(&mut s, "page.create", json!({"number": 2})));
    if let Some(embed) = s.starter_embed("ew.iec.mcb-3p@qet10") {
        run_cmd_in(&mut s, "library.embed", json!(embed));
    }
    let sym = s
        .starter_symbol_copy("ew.iec.mcb-3p@qet10")
        .expect("mcb-3p")
        .to_string();
    let grid = ew_units::Grid::QET_10PX;
    let at = |col: i64, row: i64| json!([grid.at(col).unwrap().0, grid.at(row).unwrap().0]);
    let mut reps = Vec::new();
    let mut fns = Vec::new();
    for row in [10, 30] {
        let r = run_cmd_in(
            &mut s,
            "device.place",
            json!({"page": p1.to_string(), "symbol": sym, "pos": at(20, row), "target": {"new_device": {"letter": "F"}}}),
        );
        let rep = r
            .created
            .iter()
            .find(|k| k.0 == ew_schema::Kind::Representation)
            .expect("rep")
            .1
            .as_uuid();
        let func = r
            .created
            .iter()
            .find(|k| k.0 == ew_schema::Kind::Function)
            .expect("fn")
            .1
            .as_uuid();
        reps.push(rep);
        fns.push(func);
    }
    let tables = s.page_tables("1").expect("page 1");
    let pin = |f: Uuid, idx: u16| {
        let c = tables
            .cps
            .iter()
            .find(|c| c.function == f && c.idx == idx)
            .expect("pin");
        json!([c.at.0, c.at.1])
    };
    let mut cores = Vec::new();
    for (n, (a_idx, b_idx)) in [(1u16, 0u16), (3, 2), (5, 4)].into_iter().enumerate() {
        let wire = common::made(&run_cmd_in(
            &mut s,
            "connection.draw",
            json!({
                "page": p1.to_string(),
                "a": {"cp": {"function": fns[0].to_string(), "idx": a_idx}},
                "b": {"cp": {"function": fns[1].to_string(), "idx": b_idx}},
                "route": [pin(fns[0], a_idx), pin(fns[1], b_idx)],
            }),
        ));
        cores.push(json!({"core": (n + 1).to_string(), "wires": [wire.to_string()]}));
    }
    let cable = Id::from_uuid(common::made(&run_cmd_in(
        &mut s,
        "cable.create",
        json!({"conductors": cores}),
    )));
    (s, cable, reps, p1, p2)
}

fn run_cmd_in(s: &mut Session, name: &str, params: serde_json::Value) -> ew_api::Receipt {
    common::run_cmd(s, name, params)
}

/// The connections that are cores of `cable` on page `page`.
fn cores_on(s: &Session, cable: Id<Device>, page: Id<Page>) -> usize {
    let q = s.query();
    let own: BTreeSet<_> = q.idx().conductors_of_cable(cable).collect();
    q.idx()
        .connections_by_page(page)
        .filter(|c| {
            q.connections()
                .get(*c)
                .is_some_and(|c| matches!(c.kind, ew_schema::ConnectionKind::Core(k) if own.contains(&k)))
        })
        .count()
}

/// The cable marks of `cable` on page `page`.
fn cable_marks_on(s: &Session, cable: Id<Device>, page: Id<Page>) -> usize {
    let q = s.query();
    let own: BTreeSet<_> = q.idx().conductors_of_cable(cable).collect();
    q.idx()
        .page_items_by_page(page)
        .filter_map(|id| q.page_items().get(id))
        .filter_map(|item| ew_derive::cable_mark(&q, item))
        .filter(|m| {
            m.cores.iter().all(|(c, _)| {
                q.connections().get(*c).is_some_and(|c| match &c.kind {
                    ew_schema::ConnectionKind::Core(k) => own.contains(k),
                    ew_schema::ConnectionKind::Bus(b) => b.cable == Some(cable),
                    _ => false,
                })
            })
        })
        .count()
}

/// Major B: two devices with a three-core cable, cut and pasted on the same page and on another page, keep all three
/// cores on their cable and get their cable's mark via `mark_cores`; undoing once takes the paste back cleanly.
/// Neighbours: a copy (not a cut) makes plain wires without the old cable's cores; a bus line cut and pasted keeps
/// its bus cable and mark.
#[test]
fn cut_and_paste_of_a_three_core_cable_keeps_its_cores_and_mark() {
    let grid = ew_units::Grid::QET_10PX;

    // 1. Cut and paste on the same page, then undo once.
    let (mut s, cable, reps, p1, _) = two_devices_three_core_cable(7101);
    assert_eq!(cores_on(&s, cable, Id::from_uuid(p1)), 3);
    assert_eq!(cable_marks_on(&s, cable, Id::from_uuid(p1)), 1);
    let fragment = cut(&mut s, &reps);
    let ax = fragment["anchor"][0].as_i64().unwrap();
    let ay = fragment["anchor"][1].as_i64().unwrap();
    let shifted = json!([grid.at(grid.snap(ew_units::Nm(ax)) + 15).unwrap().0, ay]);
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p1.to_string(), "at": shifted, "fragment": fragment}),
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p1)),
        3,
        "same page: 3 cores on cable"
    );
    assert_eq!(
        cable_marks_on(&s, cable, Id::from_uuid(p1)),
        1,
        "same page: cable mark placed"
    );
    s.undo(&ew_api::Origin::Gui).expect("undo paste");
    assert_eq!(
        s.page_tables("1").unwrap().reps.len(),
        0,
        "undone paste removes reps"
    );

    // 2. Cut and paste on another page, then a second paste must not steal the cores, then undo once.
    let (mut s, cable, reps, p1, p2) = two_devices_three_core_cable(7102);
    let fragment = cut(&mut s, &reps);
    let at = fragment["anchor"].clone();
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": at, "fragment": fragment}),
    );
    assert_eq!(cores_on(&s, cable, Id::from_uuid(p1)), 0);
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        3,
        "other page: 3 cores on cable"
    );
    assert_eq!(
        cable_marks_on(&s, cable, Id::from_uuid(p2)),
        1,
        "other page: cable mark placed"
    );
    let beside = json!([
        grid.at(grid.snap(ew_units::Nm(at[0].as_i64().unwrap())) + 15)
            .unwrap()
            .0,
        at[1]
    ]);
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": beside, "fragment": fragment}),
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        3,
        "second paste after cut makes plain wires and does not steal cores"
    );
    assert_eq!(
        s.query().idx().connections_by_page(Id::from_uuid(p2)).count(),
        6,
        "3 cores from first paste + 3 plain wires from second paste"
    );
    s.undo(&ew_api::Origin::Gui).expect("undo second paste");
    s.undo(&ew_api::Origin::Gui).expect("undo first paste");
    assert_eq!(cores_on(&s, cable, Id::from_uuid(p2)), 0);
    assert_eq!(cable_marks_on(&s, cable, Id::from_uuid(p2)), 0);

    // 3. Neighbour: Copy (not Cut) and paste makes plain wires without the old cable's cores.
    let (mut s, cable, reps, p1, p2) = two_devices_three_core_cable(7103);
    let copy = ew_api::window::parse_fragment(&s.copy_fragment(&reps).expect("copied").text)
        .expect("reads")
        .params;
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": copy["anchor"], "fragment": copy}),
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p1)),
        3,
        "original cable untouched"
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        0,
        "copy has no cores of old cable"
    );
    assert_eq!(
        s.query().idx().connections_by_page(Id::from_uuid(p2)).count(),
        3,
        "copy made 3 plain wires"
    );
    assert_eq!(cable_marks_on(&s, cable, Id::from_uuid(p2)), 0);

    // 4. Neighbour: bus line with a cable, cut and pasted on another bus page.
    let mut s = common::sample();
    let p105 = page(&s, "105");
    let bus_line = s
        .query()
        .idx()
        .connections_by_page(p105)
        .find(|c| {
            s.query()
                .connections()
                .get(*c)
                .is_some_and(|c| matches!(c.kind, ew_schema::ConnectionKind::Bus(_)))
        })
        .expect("a bus line on 105");
    let bus_cable = Id::from_uuid(common::made(&run_cmd_in(
        &mut s,
        "bus.cable.set",
        json!({"lines": [bus_line.to_string()], "create": {"letter": "W"}}),
    )));
    assert_eq!(cable_marks_on(&s, bus_cable, p105), 1);
    let bus_reps: Vec<Uuid> = s.page_tables("105").unwrap().reps.iter().map(|r| r.id).collect();
    let bus_page2 = Id::from_uuid(common::made(&run_cmd_in(
        &mut s,
        "page.create",
        json!({"kind": "bus_topology", "after": p105.to_string()}),
    )));
    let fragment = cut(&mut s, &bus_reps);
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": bus_page2.to_string(), "at": fragment["anchor"], "fragment": fragment}),
    );
    let has_bus_cable = s.query().idx().connections_by_page(bus_page2).any(|c| {
        s.query().connections().get(c).is_some_and(
            |c| matches!(&c.kind, ew_schema::ConnectionKind::Bus(b) if b.cable == Some(bus_cable)),
        )
    });
    assert!(has_bus_cable, "pasted bus line keeps its bus cable");
    assert_eq!(
        cable_marks_on(&s, bus_cable, bus_page2),
        1,
        "pasted bus line gets its cable mark"
    );

    // 5. Cut and paste of devices whose wires carry a person's wire annotation (unselected): the annotation follows.
    let mut s = common::sample();
    let p102 = page(&s, "102");
    let p103 = page(&s, "103");
    let f1 = s.resolve_reference("tag:-103F1").expect("-103F1");
    let q1 = s.resolve_reference("tag:-102Q1").expect("-102Q1");
    let reps_103 = reps_of(&s, "103", &[f1, q1]);
    let fns_103: BTreeSet<Uuid> = s
        .page_tables("103")
        .unwrap()
        .reps
        .iter()
        .filter(|r| reps_103.contains(&r.id))
        .flat_map(|r| r.functions.iter().copied())
        .collect();
    let t103 = s.page_tables("103").unwrap();
    let wires_103: Vec<Uuid> = t103
        .connections
        .iter()
        .filter(|c| {
            let of = |e: &ew_api::output::TableEnd| match e {
                ew_api::output::TableEnd::Cp { function, .. } => fns_103.contains(function),
                _ => false,
            };
            of(&c.a) && of(&c.b)
        })
        .map(|c| c.id)
        .collect();
    assert_eq!(wires_103.len(), 3);
    let mid = t103
        .connections
        .iter()
        .find(|c| c.id == wires_103[1])
        .expect("mid");
    let at_mid = [
        (mid.polyline[0].0 + mid.polyline[1].0) / 2,
        (mid.polyline[0].1 + mid.polyline[1].1) / 2,
    ];
    run_cmd_in(
        &mut s,
        "marker.place",
        json!({
            "page": p103.to_string(),
            "connections": wires_103.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "at": at_mid,
            "csa": "2.5",
            "colours": [["BK"], ["BU"], ["WH"]],
        }),
    );
    let fragment = cut(&mut s, &reps_103);
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p102.to_string(), "at": fragment["anchor"], "fragment": fragment}),
    );
    assert!(
        s.page_tables("102")
            .unwrap()
            .items
            .iter()
            .any(|i| i.kind == "wire_marker" && i.text.as_deref() == Some("2.5 BK BU WH")),
        "wire annotation follows its cut wires onto page 102"
    );
}

/// Row 7: copying and pasting (in-project) devices with a three-core cable makes plain wires with no cable mark, and
/// the "Left unbound" notice names each core by its cable tag and core name (`-1W1:1`), never "a conductor".
#[test]
fn copy_and_paste_of_cable_names_cores_in_unbound_notice() {
    let (mut s, cable, reps, p1, p2) = two_devices_three_core_cable(7108);
    let cable_tag = ew_derive::short_tag(&s.query(), cable);
    let copy = ew_api::window::parse_fragment(&s.copy_fragment(&reps).expect("copied").text)
        .expect("reads")
        .params;
    let receipt = run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": copy["anchor"], "fragment": copy}),
    );
    assert_eq!(cores_on(&s, cable, Id::from_uuid(p1)), 3, "originals untouched");
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        0,
        "copy has plain wires only"
    );
    assert_eq!(
        cable_marks_on(&s, cable, Id::from_uuid(p2)),
        0,
        "no cable mark on copy"
    );
    let en: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    let nl: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(|t| ew_api::catalogue().text_or_english(t, "nl-NL"))
        .collect();
    let want_core = format!("{cable_tag}:1");
    assert!(
        en.iter()
            .any(|m| m.contains(&want_core) && !m.contains("a conductor")),
        "English unbound notice names {want_core}, not 'a conductor': {en:?}"
    );
    assert!(
        nl.iter()
            .any(|m| m.contains(&want_core) && !m.contains("een ader")),
        "Dutch unbound notice names {want_core}, not 'een ader': {nl:?}"
    );
}

/// Macro flaw: saving a macro of two devices and a three-core cable strips cable core IDs and cable marks so
/// inserting the macro produces plain wires with no cable mark and nothing "left unbound".
#[test]
fn saved_macro_of_cabled_devices_inserts_plain_wires_with_nothing_unbound() {
    let root = common::Dir(ew_testdir::fresh_dir("ew-api-macro-plain-wires"));
    let tiers = common::tiers(&root.0);
    let lib = ew_api::library::Registry::open(&tiers)
        .unwrap()
        .create(&tiers.user.join("mine.ewlib"), "mine", "Mine", "CC0-1.0")
        .unwrap();
    let (s, cable, reps, p1, p2) = two_devices_three_core_cable(7109);
    // Re-open the same model with the writable user library attached so `save_macro` can write to it.
    let mut s = Session::new(
        s.world().model.clone(),
        ew_api::SessionOptions {
            libraries: Some(tiers),
            ..ew_api::SessionOptions::default()
        },
    );
    let mark = s
        .query()
        .idx()
        .page_items_by_page(Id::from_uuid(p1))
        .find(|id| {
            s.query()
                .page_items()
                .get(*id)
                .is_some_and(|i| i.kind.wire_marker().is_some())
        })
        .expect("cable mark on page 1")
        .as_uuid();
    let mut scope_ids = reps.clone();
    scope_ids.push(mark);
    let spec = ew_api::MacroSpec {
        key: "cabled-pair".into(),
        name: ew_mltext::MlText::neutral("Cabled pair"),
        description: ew_mltext::MlText::neutral(""),
        scope: ew_api::MacroScope::Window(scope_ids),
        origin: None,
        keep_tags: Vec::new(),
        variables: Vec::new(),
        groups: Vec::new(),
        value_sets: Vec::new(),
    };
    let saved = s.save_macro(lib, &spec).expect("macro saved");
    let cmd = s
        .insert_macro(
            &saved.reference,
            &ew_api::InsertAt {
                page: p2,
                at: Some(ew_units::Pt2::new(
                    ew_units::Nm(52_916_667),
                    ew_units::Nm(26_458_333),
                )),
                orient: ew_units::Orient2::R0,
            },
            &ew_api::MacroValues::default(),
            Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_7109),
        )
        .expect("macro insertion compiles");
    let receipt = s.execute(&cmd).expect("macro inserted");
    assert_eq!(cores_on(&s, cable, Id::from_uuid(p2)), 0, "macro has plain wires");
    assert_eq!(
        s.query().idx().connections_by_page(Id::from_uuid(p2)).count(),
        3,
        "macro inserted 3 plain wires"
    );
    assert_eq!(
        cable_marks_on(&s, cable, Id::from_uuid(p2)),
        0,
        "no stale cable mark"
    );
    let unbound: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .filter(|n| ew_api::lost_work(n))
        .map(ew_api::Text::english)
        .collect();
    assert!(
        unbound.is_empty(),
        "macro insertion must say nothing is left unbound: {unbound:?}"
    );
}

/// Window-like Cut (plain devices + reps + wires all deleted so `kept` is empty): Paste #1 brings back all three
/// cores under their own wire IDs with their cable mark, Paste #2 makes plain wires without stealing cores and names
/// the core in its unbound notice, and Row 18: a cut core already held by another wire comes back as a plain wire
/// without EW-CORE-036.
#[test]
fn cut_paste_with_empty_kept_and_taken_core_and_two_cable_annotation() {
    let grid = ew_units::Grid::QET_10PX;

    // 1. Cut deleting reps, plain devices and wires (`kept` empty): Paste #1 keeps cores, Paste #2 copies plainly.
    let (mut s, cable, reps, p1, p2) = two_devices_three_core_cable(7110);
    let fragment = ew_api::window::parse_fragment(&s.copy_fragment(&reps).expect("copied").text)
        .expect("reads")
        .params;
    let mut targets: Vec<serde_json::Value> = reps
        .iter()
        .map(|r| json!({"kind": "representation", "id": r.to_string()}))
        .collect();
    for r in s.page_tables("1").unwrap().reps {
        if let Some(d) = r.device {
            targets.push(json!({"kind": "device", "id": d.to_string()}));
        }
    }
    for c in s.query().idx().connections_by_page(Id::from_uuid(p1)) {
        targets.push(json!({"kind": "connection", "id": c.to_string()}));
    }
    run_cmd_in(&mut s, "edit.delete", json!({"targets": targets}));
    assert_eq!(s.page_tables("1").unwrap().reps.len(), 0);
    let at = fragment["anchor"].clone();
    run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": at, "fragment": fragment}),
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        3,
        "Paste #1 keeps all 3 cores"
    );
    assert_eq!(
        cable_marks_on(&s, cable, Id::from_uuid(p2)),
        1,
        "Paste #1 marks cable"
    );
    let cable_tag = ew_derive::short_tag(&s.query(), cable);
    let beside = json!([
        grid.at(grid.snap(ew_units::Nm(at[0].as_i64().unwrap())) + 15)
            .unwrap()
            .0,
        at[1]
    ]);
    let r2 = run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": beside, "fragment": fragment}),
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        3,
        "Paste #2 does not steal cores"
    );
    assert_eq!(
        s.query().idx().connections_by_page(Id::from_uuid(p2)).count(),
        6,
        "Paste #2 adds 3 plain wires"
    );
    let notices2: Vec<String> = r2.outcome.notices.iter().map(ew_api::Text::english).collect();
    assert!(
        notices2.iter().any(|n| n.contains(&format!("{cable_tag}:1"))),
        "Paste #2 names the core in its unbound notice: {notices2:?}"
    );
    s.undo(&ew_api::Origin::Gui).expect("undo paste 2");
    s.undo(&ew_api::Origin::Gui).expect("undo paste 1");
    assert_eq!(cores_on(&s, cable, Id::from_uuid(p2)), 0);

    // 2. Row 18: a cut core held by another wire before Paste comes back as a plain wire (no EW-CORE-036).
    let (mut s, cable, reps, p1, p2) = two_devices_three_core_cable(7111);
    let cond1 = s.query().idx().conductors_of_cable(cable).next().expect("core 1");
    let fragment = ew_api::window::parse_fragment(&s.copy_fragment(&reps).expect("copied").text)
        .expect("reads")
        .params;
    let mut del: Vec<serde_json::Value> = reps
        .iter()
        .map(|r| json!({"kind": "representation", "id": r.to_string()}))
        .collect();
    for c in s.query().idx().connections_by_page(Id::from_uuid(p1)) {
        del.push(json!({"kind": "connection", "id": c.to_string()}));
    }
    run_cmd_in(&mut s, "edit.delete", json!({"targets": del}));
    // Draw another wire on page 1 and bind it to `cond1` before pasting the cut fragment on page 2.
    let sym = s
        .starter_symbol_copy("ew.iec.mcb-3p@qet10")
        .expect("mcb-3p")
        .to_string();
    let pt_at = |col: i64, row: i64| json!([grid.at(col).unwrap().0, grid.at(row).unwrap().0]);
    let mut extra_fns = Vec::new();
    for row in [10, 30] {
        let r = run_cmd_in(
            &mut s,
            "device.place",
            json!({"page": p1.to_string(), "symbol": sym, "pos": pt_at(45, row), "target": {"new_device": {"letter": "F"}}}),
        );
        extra_fns.push(
            r.created
                .iter()
                .find(|k| k.0 == ew_schema::Kind::Function)
                .expect("fn")
                .1
                .as_uuid(),
        );
    }
    let t1 = s.page_tables("1").unwrap();
    let pin = |f: Uuid, idx: u16| {
        let c = t1
            .cps
            .iter()
            .find(|c| c.function == f && c.idx == idx)
            .expect("pin");
        json!([c.at.0, c.at.1])
    };
    let other_wire = common::made(&run_cmd_in(
        &mut s,
        "connection.draw",
        json!({
            "page": p1.to_string(),
            "a": {"cp": {"function": extra_fns[0].to_string(), "idx": 1}},
            "b": {"cp": {"function": extra_fns[1].to_string(), "idx": 0}},
            "route": [pin(extra_fns[0], 1), pin(extra_fns[1], 0)],
        }),
    ));
    run_cmd_in(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [other_wire.to_string()], "path": "kind", "value": {"core": cond1.to_string()}}),
    );
    let r = run_cmd_in(
        &mut s,
        "edit.paste",
        json!({"page": p2.to_string(), "at": fragment["anchor"], "fragment": fragment}),
    );
    assert_eq!(
        cores_on(&s, cable, Id::from_uuid(p2)),
        2,
        "only the 2 free cores come back"
    );
    assert_eq!(
        s.query().idx().connections_by_page(Id::from_uuid(p2)).count(),
        3,
        "the taken core came back as a plain wire"
    );
    assert!(
        r.outcome.notices.iter().any(ew_api::lost_work),
        "taken core reported as left unbound: {:?}",
        r.outcome.notices
    );
    let run = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online);
    assert!(
        !run.findings.iter().any(|f| f.rule == "EW-CORE-036"),
        "no core held twice: {:?}",
        run.findings
    );

    // 3. Cross-project Copy of a person's wire annotation spanning cores of TWO different cables is NOT dropped.
    let (mut s, _cable1, reps, p1, _) = two_devices_three_core_cable(7112);
    let conns: Vec<Id<Connection>> = s.query().idx().connections_by_page(Id::from_uuid(p1)).collect();
    assert_eq!(conns.len(), 3);
    // Put the third wire onto a second cable so the three wires belong to two different cables.
    run_cmd_in(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [conns[2].to_string()], "path": "kind", "value": "wire"}),
    );
    run_cmd_in(
        &mut s,
        "cable.create",
        json!({"conductors": [{"core": "1", "wires": [conns[2].to_string()]}]}),
    );
    let mid_route = s.query().connections().get(conns[1]).unwrap().route.clone();
    let at_mid = [
        (mid_route[0].x.0 + mid_route[1].x.0) / 2,
        (mid_route[0].y.0 + mid_route[1].y.0) / 2,
    ];
    run_cmd_in(
        &mut s,
        "marker.place",
        json!({
            "page": p1.to_string(),
            "connections": conns.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "at": at_mid,
            "csa": "2.5",
            "colours": [["BK"], ["BU"], ["WH"]],
        }),
    );
    let copy = ew_api::window::parse_fragment(&s.copy_fragment(&reps).expect("copied").text)
        .expect("reads")
        .params;
    let mut other = common::new_project(7113);
    let other_p1 = common::first_page(&other);
    run_cmd_in(
        &mut other,
        "edit.paste",
        json!({"page": other_p1.to_string(), "at": copy["anchor"], "fragment": copy}),
    );
    assert!(
        other
            .page_tables("1")
            .unwrap()
            .items
            .iter()
            .any(|i| i.kind == "wire_marker" && i.text.as_deref() == Some("2.5 BK BU WH")),
        "2-cable wire annotation survived cross-project paste"
    );
}

/// Row 23 (doc 06 §3.6): a script cut of ONLY one symbol of a multi-symbol device (-102Q1's coil on 102, leaving its
/// wires on 102 open) pasted on a new page removes ONLY the wires at the cut coil on 102, keeps every wire at the
/// device's other symbols (6 power wires on 103, auxiliary contact wires on 102), and emits the page-first notice in
/// English and Dutch; Undo restores everything.
#[test]
fn script_cut_of_coil_removes_only_coil_wires_with_page_first_notice() {
    let mut s = common::sample();
    let q1 = Id::from_uuid(s.resolve_reference("tag:-102Q1").expect("-102Q1"));
    let p102 = page(&s, "102");
    let p103 = page(&s, "103");
    // Find -102Q1's coil rep on 102 (pins A1/A2; distinct from its auxiliary contact on 102).
    let t102 = s.page_tables("102").unwrap();
    let coil_rep = t102
        .reps
        .iter()
        .find(|r| {
            r.device == Some(q1.as_uuid())
                && t102
                    .cps
                    .iter()
                    .any(|cp| r.functions.contains(&cp.function) && cp.label.ends_with("A1"))
        })
        .expect("-102Q1 coil on 102")
        .clone();
    let coil_fns: BTreeSet<Id<ew_schema::Function>> =
        coil_rep.functions.iter().map(|f| Id::from_uuid(*f)).collect();
    let q1_wires = |s: &Session| -> [BTreeSet<Id<Connection>>; 3] {
        let q = s.query();
        let all_fns: BTreeSet<_> = q.idx().functions_of_device(q1).collect();
        let mut coil_102 = BTreeSet::new();
        let mut other_102 = BTreeSet::new();
        let mut on_103 = BTreeSet::new();
        for (cid, c) in q.connections().iter() {
            let ends = [&c.a, &c.b];
            if ends
                .iter()
                .any(|e| e.function().is_some_and(|f| coil_fns.contains(&f)))
                && c.page == Some(p102)
            {
                coil_102.insert(cid);
            } else if ends
                .iter()
                .any(|e| e.function().is_some_and(|f| all_fns.contains(&f)))
            {
                if c.page == Some(p102) {
                    other_102.insert(cid);
                } else if c.page == Some(p103) {
                    on_103.insert(cid);
                }
            }
        }
        [coil_102, other_102, on_103]
    };
    let [coil_before, aux_before, power_before] = q1_wires(&s);
    assert!(!coil_before.is_empty(), "coil has wires on 102");
    assert!(!aux_before.is_empty(), "aux contact has wires on 102");
    assert_eq!(power_before.len(), 6, "six power wires at -102Q1 on 103");

    let new_page: Uuid = common::run_cmd(
        &mut s,
        "page.create",
        json!({"kind": "multi_line", "after": p103.to_string()}),
    )
    .outcome
    .primary
    .map(|(_, id)| id.as_uuid())
    .expect("new page");

    let fragment = cut(&mut s, &[coil_rep.id]);
    let at = fragment["anchor"].clone();
    let receipt = common::run_cmd(
        &mut s,
        "edit.paste",
        json!({"page": new_page.to_string(), "at": at, "fragment": fragment}),
    );

    let [coil_after, aux_after, power_after] = q1_wires(&s);
    assert!(coil_after.is_empty(), "coil's open wires on 102 were removed");
    assert_eq!(
        aux_after.len(),
        aux_before.len(),
        "aux contact wires on 102 stay connected (T-junction to removed coil branch collapses cleanly): {aux_after:?}"
    );
    assert_eq!(power_after, power_before, "all 6 power wires on 103 stay intact");

    let en: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    let nl: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(|t| ew_api::catalogue().text_or_english(t, "nl-NL"))
        .collect();
    assert!(
        en.iter()
            .any(|m| m.starts_with("page 102 loses ") && m.ends_with(", which ended at the moved symbols")),
        "page-first English notice: {en:?}"
    );
    assert!(
        !en.iter().any(|m| m.contains("page 103")),
        "nothing about page 103: {en:?}"
    );
    assert!(
        nl.iter().any(|m| m.starts_with("pagina 102 verliest ")
            && (m.ends_with(", die op de verplaatste symbolen eindigde")
                || m.ends_with(", die op de verplaatste symbolen eindigden"))),
        "page-first Dutch notice: {nl:?}"
    );

    // Undo paste, then undo cut -> all coil, aux and power wires are back.
    s.undo(&ew_api::Origin::Gui).expect("undo paste");
    s.undo(&ew_api::Origin::Gui).expect("undo cut");
    assert_eq!(q1_wires(&s), [coil_before, aux_before, power_before]);
}
