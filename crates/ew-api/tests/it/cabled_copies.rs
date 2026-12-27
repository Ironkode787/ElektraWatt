// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A copy and a macro of devices joined by a cable (doc 06 §3.6): the copy and the inserted macro get plain wires with
//! no cable mark, and the copy's notice names each core it leaves unbound by the cable's tag and the core's name.

use crate::common;

use std::collections::BTreeSet;

use ew_api::Session;
use ew_ids::{Id, Uuid};
use ew_schema::{Device, Page};
use serde_json::json;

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

/// Row 7: copying and pasting (in-project) devices with a three-core cable makes plain wires with no cable mark, and
/// the "Left unbound" notice names each core by its cable tag and core name (`-1W1 1`), never "a conductor".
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
    let want_core = format!("{cable_tag} 1");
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
