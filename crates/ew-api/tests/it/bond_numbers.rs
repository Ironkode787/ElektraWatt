// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The potential overview numbers its bonds the declared ones first, then the drawn ones (doc 09 §2.4): an
//! earth wire drawn before a bond was declared does not take its number.

use crate::common;

use ew_ids::Uuid;
use ew_reports::render::{RenderOptions, render};
use ew_schema::Record;
use serde_json::{Value, json};

/// The function definition of the sample's power supply (`ew.fn.psu-ac-dc`): CP 2 is its PE pin, CP 6 a 0 V pin.
const PSU_DEF: &str = "a5722bff-01d3-5a05-b24f-ec54f7252a45";
const PE: u16 = 2;
const ZERO_VOLT: u16 = 6;

/// The starter supply's two + clamps are one point, and its two - clamps another: a wire on "-1" and one on "-2" are on
/// one potential (a first project had two).
#[test]
fn the_starter_supply_joins_its_equal_outputs() {
    let s = common::sample();
    let q = s.query();
    let (supply, _) = q
        .functions()
        .iter()
        .find(|(_, f)| f.def.as_uuid().to_string() == PSU_DEF)
        .expect("the sample's power supply");
    let name = |i: u16| {
        let cps = q.get::<ew_derive::FunctionCps>(supply);
        cps.iter().find(|c| c.idx == i).unwrap().designation.clone()
    };
    let joined: Vec<(String, String)> = q
        .get::<ew_derive::FunctionLinksOf>(supply)
        .declared
        .iter()
        .map(|l| match *l {
            ew_derive::DeclaredLink::Short { a, b } => (name(a), name(b)),
            ref other => panic!("{other:?}"),
        })
        .collect();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(joined, [pair("+1", "+2"), pair("-1", "-2")]);
}

/// The potentials at the outputs of the sample's supply when its part calls them `names`, one wire of its + and one of
/// its - moved to the second output of each. With `joins` off, by a definition that joins nothing, as it was before.
fn potentials_at_the_outputs(names: [&str; 4], joins: bool) -> Vec<String> {
    use ew_schema::{Endpoint, LibDocument, Record};
    let (project, mut records, mut lib) = common::sample_records();
    for doc in &mut lib {
        match doc {
            LibDocument::Part(p) if p.item.part_number.as_str() == "EW-GEN-PSU-1" => {
                let mut cps: Vec<_> = p.item.cp_pattern.iter().cloned().collect();
                for (cp, name) in cps.iter_mut().skip(3).zip(names) {
                    cp.designation = name.parse().expect("a name");
                }
                p.item.cp_pattern = ew_schema::KeyedList::from_vec(cps).expect("keyed by their places");
            }
            LibDocument::Fndef(d) if d.id.as_uuid().to_string() == PSU_DEF && !joins => {
                d.item.internal.clear();
            }
            _ => {}
        }
    }
    let supply = (records.iter())
        .find_map(|r| match r {
            Record::Function(f) if f.def.as_uuid().to_string() == PSU_DEF => Some(f.id),
            _ => None,
        })
        .expect("the sample's power supply");
    for (first, second) in [(3, 4), (5, 6)] {
        let end = (records.iter_mut())
            .find_map(|r| match r {
                Record::Connection(c) => [&mut c.a, &mut c.b]
                    .into_iter()
                    .find(|e| **e == Endpoint::Cp(supply, first)),
                _ => None,
            })
            .expect("a wire at the output");
        *end = Endpoint::Cp(supply, second);
    }
    let s = common::session_of(project, records, lib);
    let q = s.query();
    let all = q.get::<ew_derive::PotentialPartition>(());
    (3..=6)
        .map(|i| {
            let at = all.potential_at(ew_model::EndpointKey::Cp(supply, i));
            format!("{:?}", at.expect("a wire is there").id)
        })
        .collect()
}

/// A supply of one's own with two voltages keeps two potentials, exactly as a definition without joins gives them: the
/// joins of the starter's definition hold for a part that names its outputs as the starter does, and for no other.
#[test]
fn two_voltages_of_ones_own_supply_are_two_potentials() {
    let one_each = potentials_at_the_outputs(["+1", "+2", "-1", "-2"], true);
    assert_eq!((&one_each[0], &one_each[2]), (&one_each[1], &one_each[3]));
    assert_ne!(one_each[0], one_each[2]);
    let names = ["+24V", "+12V", "0V1", "0V2"];
    let apart = potentials_at_the_outputs(names, true);
    assert_ne!(apart[0], apart[1]);
    assert_ne!(apart[2], apart[3]);
    assert_eq!(apart, potentials_at_the_outputs(names, false));
}

#[test]
fn a_drawn_bond_never_takes_a_declared_bonds_number() {
    let (project, records, lib) = common::sample_records();
    let mut values: Vec<Value> = records
        .iter()
        .map(|r| serde_json::to_value(r).expect("a record"))
        .collect();
    // The sample's declared bond, and its power supply's function: a 0 V pin and a PE pin.
    let bond: Uuid = values
        .iter()
        .find(|v| v["$k"] == "bond")
        .and_then(|v| v["id"].as_str()?.parse().ok())
        .expect("the sample's bond");
    let supply = values
        .iter()
        .find(|v| v["$k"] == "function" && v["def"] == PSU_DEF)
        .expect("the sample's power supply")
        .clone();
    let page = values
        .iter()
        .find(|v| v["$k"] == "connection" && v["a"]["cp"][0] == supply["id"])
        .map(|v| v["page"].clone())
        .expect("its page");
    // An earth wire from its 0 V pin to its PE pin, drawn before the bond was declared (an ID before the bond's).
    let wire = Uuid::from_u128(bond.as_u128() - 1);
    values.push(json!({
        "$k": "connection",
        "id": wire.to_string(),
        "a": {"cp": [supply["id"], ZERO_VOLT]},
        "b": {"cp": [supply["id"], PE]},
        "page": page,
    }));
    let records: Vec<Record> = values
        .into_iter()
        .map(|v| Record::from_value(v).expect("a record"))
        .collect();
    let s = common::session_of(project, records, lib);
    let q = s.query();
    let rows =
        ew_reports::project_rows(&q, &ew_schema::ReportKind::PotentialOverview, None).expect("the kind");
    let opts = RenderOptions::default();
    let cell = |row: &ew_reports::Row, key: &str| {
        rows.column(key)
            .and_then(|i| row.cells.get(i))
            .map(|c| render(&q, c, &opts))
            .unwrap_or_default()
    };
    // Each bond row: its number and its record (the bond's, or a drawn bond's wire).
    let bonds: Vec<(String, Option<Uuid>)> = rows
        .rows
        .iter()
        .filter(|r| cell(r, "kind") == "Bond")
        .map(|r| {
            let label = cell(r, "potential");
            let number = label.split(' ').next().unwrap_or_default().to_owned();
            let record = match r.id.0.first() {
                Some(ew_reports::RowKey::Entity(id)) => Some(*id),
                _ => None,
            };
            (number, record)
        })
        .collect();
    let number = |id: Uuid| {
        bonds
            .iter()
            .find(|(_, r)| *r == Some(id))
            .map(|(n, _)| n.as_str())
    };
    assert_eq!(number(bond), Some("B1"), "the declared bond: {bonds:?}");
    assert!(
        number(wire).is_some_and(|n| n != "B1"),
        "the earth wire after it: {bonds:?}"
    );
}
