// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire's size against its protection (doc 08 §4.2, §8.1): a cross-section set by hand below what the rating of
//! the wire's protecting device needs by the current table is EW-POT-022, whose fix takes the proposed size; and a
//! wire behind a protective device that nothing feeds says on its Cross-section row why the rating is not used.

use crate::common;

use ew_api::checks::{self, CheckMode};
use ew_derive::{ConnWireProps, PropSource, SizeRule};
use ew_ids::Id;
use ew_schema::Connection;
use serde_json::json;

/// The wires of `s` whose size comes from a 16 A rating (the sample's C16 breakers).
fn behind_breakers(s: &ew_api::Session) -> Vec<Id<Connection>> {
    let q = s.query();
    let ids: Vec<Id<Connection>> = q.connections().ids().collect();
    ids.into_iter()
        .filter(|id| {
            q.get::<ConnWireProps>(*id).iter().any(|(wire, props)| {
                *wire == *id
                    && props.csa.as_ref().is_some_and(|c| {
                        matches!(
                            c.source,
                            PropSource::SizeRow {
                                rule: SizeRule::Rating(_),
                                ..
                            }
                        )
                    })
            })
        })
        .collect()
}

/// The open EW-POT-022 findings of `s` on the connection `wire`.
fn findings_on(s: &ew_api::Session, wire: Id<Connection>) -> Vec<ew_api::checks::Finding> {
    s.check(&checks::DRAFTING, CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.is_open() && f.rule == "EW-POT-022" && f.targets.iter().any(|t| t.id == wire.cast()))
        .collect()
}

fn set_csa(s: &mut ew_api::Session, wire: Id<Connection>, value: serde_json::Value) {
    common::run_cmd(
        s,
        "fields.set",
        json!({"kind": "connection", "targets": [wire.as_uuid().to_string()], "path": "overrides.csa", "value": value}),
    );
}

/// A size set by hand in AWG or kcmil is judged by its area and printed as given: AWG 18 (0.823 mm²) and 1 kcmil
/// (0.507 mm²) fall short of 16 A; AWG 12 (3.309 mm²) and 250 kcmil carry it.
#[test]
fn a_gauge_set_by_hand_below_its_breakers_rating_is_pot022_in_its_own_unit() {
    let mut s = common::sample();
    let wire = *behind_breakers(&s).first().expect("a wire behind a C16 breaker");
    for (size, short) in [
        (json!({"awg": 18}), Some("AWG18")),
        (json!({"kcmil": "1"}), Some("1 kcmil")),
        (json!({"awg": 12}), None),
        (json!({"kcmil": "250"}), None),
    ] {
        set_csa(&mut s, wire, size.clone());
        let found = findings_on(&s, wire);
        assert_eq!(found.len(), usize::from(short.is_some()), "{size}: {found:?}");
        if let (Some(f), Some(text)) = (found.first(), short) {
            assert!(
                f.message().contains(&format!("is manually set to {text}")),
                "{}",
                f.message()
            );
        }
    }
}

#[test]
fn a_size_set_by_hand_below_its_breakers_rating_is_pot022_and_its_fix_takes_the_proposal() {
    let mut s = common::sample();
    let wire = *behind_breakers(&s).first().expect("a wire behind a C16 breaker");
    assert!(findings_on(&s, wire).is_empty(), "a derived size is no finding");
    // 0.5 mm², below the table's first row, falls short of 16 A as 1.5 mm² does; 2.5 mm² carries it.
    for (size, short) in [("0.5", true), ("1.5", true), ("2.5", false), ("4", false)] {
        set_csa(&mut s, wire, json!(size));
        let found = findings_on(&s, wire);
        assert_eq!(found.len(), usize::from(short), "{size} mm²: {found:?}");
        if let Some(f) = found.first() {
            assert!(
                f.message().contains("2.5 mm²"),
                "the proposed size: {}",
                f.message()
            );
            assert!(f.message().contains("16 A"), "the rating: {}", f.message());
        }
    }
    set_csa(&mut s, wire, json!("0.5"));
    let fix = findings_on(&s, wire)
        .into_iter()
        .next()
        .and_then(|f| f.fix)
        .expect("the finding's fix");
    // The wire's size without the setting is the proposal, so the fix takes the setting away.
    assert_eq!(fix.params["value"], serde_json::Value::Null);
    common::run_cmd(&mut s, &fix.command, fix.params.clone());
    assert!(findings_on(&s, wire).is_empty(), "after the fix");
}

/// The size of a cable's cores comes from the cable a person chose, so the check judges it: a cable behind a 16 A breaker
/// whose cores are too thin is one finding, whatever the number of its cores and their wires, with the way to choose
/// another cable; cores that carry the rating, and a cable's own size where nothing rated stands before it, are none.
#[test]
fn a_cable_with_cores_below_its_breakers_rating_is_one_finding() {
    let mut s = common::sample();
    let found = |s: &ew_api::Session| -> Vec<ew_api::checks::Finding> {
        s.check(&checks::DRAFTING, CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.is_open() && f.rule == "EW-POT-024")
            .collect()
    };
    assert_eq!(found(&s).len(), 0, "the sample's cables carry their ratings");
    // The cable whose cores the most of its wires stand behind a breaker of 16 A with: its cores one by one thinner.
    let cores: Vec<(ew_ids::Uuid, ew_ids::Uuid)> = {
        let q = s.query();
        let behind: Vec<Id<Connection>> = q
            .connections()
            .iter()
            .filter(|(_, c)| matches!(c.kind, ew_schema::ConnectionKind::Core(_)))
            .map(|(id, _)| id)
            .collect();
        let mut out = Vec::new();
        for id in behind {
            let c = q.connections().get(id).expect("listed");
            let ew_schema::ConnectionKind::Core(core) = c.kind else {
                continue;
            };
            let Some(p) = [&c.a, &c.b]
                .into_iter()
                .find_map(ew_model::EndpointKey::of)
                .and_then(|e| ew_derive::potential_id_at(&q, e))
            else {
                continue;
            };
            let wires = q.get::<ew_derive::PhysicalWiresOf>(p);
            let rated = (wires.wires.iter().find(|w| w.constituents.contains(&id)))
                .and_then(|w| ew_derive::required_rating(&q, p, w))
                .is_some_and(|r| r.current >= ew_units::Dec3(10_000));
            if rated && let Some(k) = q.conductors().get(core).filter(|k| !k.shield) {
                out.push((k.cable.as_uuid(), core.as_uuid()));
            }
        }
        out
    };
    let cable = cores.first().expect("a cable behind a breaker").0;
    let of_it: Vec<String> = cores
        .iter()
        .filter(|(c, _)| *c == cable)
        .map(|(_, k)| k.to_string())
        .collect();
    assert!(of_it.len() > 1, "several of its cores stand behind it");
    let set = |s: &mut ew_api::Session, size: &str| {
        common::run_cmd(
            s,
            "fields.set",
            json!({"kind": "conductor", "targets": of_it, "path": "csa", "value": size}),
        );
    };
    set(&mut s, "0.34");
    let short = found(&s);
    assert_eq!(short.len(), 1, "one finding for the cable: {short:?}");
    let f = &short[0];
    assert!(f.targets.iter().any(|t| t.id.as_uuid() == cable), "on the cable");
    let names = |s: &ew_api::Session, ids: &[String]| -> Vec<String> {
        let q = s.query();
        (q.conductors().iter())
            .filter(|(id, _)| ids.contains(&id.to_string()))
            .map(|(_, c)| c.core.to_string())
            .collect()
    };
    let message = f.message();
    assert!(message.contains(" of 0.34 mm²"), "{message}");
    let list = message
        .split(" has cores ")
        .nth(1)
        .and_then(|m| m.split(" of 0.34").next());
    let list = list.unwrap_or_else(|| panic!("the cores by name: {message}"));
    for core in names(&s, &of_it) {
        assert!(list.split([',', ' ']).any(|w| w == core), "{core} in {message}");
    }
    set(&mut s, "6");
    assert_eq!(found(&s).len(), 0, "6 mm² carries it");
    // One core too thin is named alone.
    let one = vec![of_it[0].clone()];
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "conductor", "targets": one, "path": "csa", "value": "0.34"}),
    );
    let message = found(&s)[0].message();
    let core = names(&s, &one).pop().expect("the core");
    assert!(
        message.contains(&format!(" has core {core} of 0.34 mm²")),
        "{message}"
    );
    // Clearing the cores' size gives one finding with Edit part… (no quick fix) and discriminator csa_unknown.
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "conductor", "targets": of_it, "path": "csa", "value": null}),
    );
    let unknown = found(&s);
    assert_eq!(unknown.len(), 1, "one finding for cleared cores: {unknown:?}");
    let u = &unknown[0];
    assert!(u.fix.is_none(), "no quick fix when Edit part… applies: {u:?}");
    let lack = u.part_lack.expect("Edit part… target for missing core csa");
    assert_eq!(lack.field, "sections.cable_cores[].csa");
    assert!(
        u.message().contains("has no cross-section for"),
        "{}",
        u.message()
    );
}
