// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The potential overview numbers its bonds the declared ones first, then the drawn ones (doc 09 §2.4): an
//! earth wire drawn before a bond was declared does not take its number. A bond an earlier version left without its wire
//! is no bond, and goes when the project opens (doc 08 §3.7).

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

/// The sample with its supply's outputs called `names` by its part, and that supply. With `joins` off, by a definition
/// that joins nothing, as it was before; with `moved`, one wire of its + and one of its - is at the second output of each.
fn supply_with_outputs(
    names: [&str; 4],
    joins: bool,
    moved: bool,
) -> (ew_api::Session, ew_ids::Id<ew_schema::Function>) {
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
    for (first, second) in [(3, 4), (5, 6)].into_iter().filter(|_| moved) {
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
    (common::session_of(project, records, lib), supply)
}

/// The potentials at the outputs of [`supply_with_outputs`].
fn potentials_at_the_outputs(names: [&str; 4], joins: bool) -> Vec<String> {
    let (s, supply) = supply_with_outputs(names, joins, true);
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

/// The wire at the "+12V" of a supply of one's own is offered a new potential of that voltage, not the project's one 24 V
/// potential; at an output of 24 V it is offered that one.
#[test]
fn an_offered_name_follows_the_output_s_voltage() {
    let offered = |second: &str| {
        let names = ["+24V", second, "0V1", "0V2"];
        let (mut s, supply) = supply_with_outputs(names, true, false);
        // The wire at its second output replaced by one to a pin that says nothing of its own.
        let bare = {
            let q = s.query();
            let all = q.get::<ew_derive::PotentialPartition>(());
            let of_device = q.functions().iter().filter(|(_, f)| f.device.is_some());
            let bare = of_device.map(|(f, _)| f).find_map(|f| {
                let cps = q.get::<ew_derive::FunctionCps>(f);
                let free = |i| {
                    let joined = ew_derive::joined_points(&q, ew_derive::CpRef::new(f, i));
                    joined.iter().all(|c| all.potential_at(c.key()).is_none())
                };
                let cp = cps.iter().find(|c| {
                    c.potential_role.is_none() && !ew_derive::is_fluid(&c.discipline) && free(c.idx)
                })?;
                Some((f, cp.idx))
            });
            bare.expect("a pin without a wire")
        };
        let end = |(f, idx): (ew_ids::Id<ew_schema::Function>, u16)| json!({"cp": {"function": f.to_string(), "idx": idx}});
        let wire_at = |s: &ew_api::Session| {
            s.query()
                .idx()
                .connections_at_cp(supply, 4)
                .next()
                .expect("a wire")
        };
        let own = wire_at(&s).to_string();
        for (name, params) in [
            ("connection.delete", json!({ "connections": [own] })),
            ("connection.draw", json!({"a": end((supply, 4)), "b": end(bare)})),
        ] {
            let command = ew_api::AnyCommand {
                name: name.into(),
                params,
            };
            s.execute(&command).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        let wire = wire_at(&s);
        let offer = s.potential_offer(wire.as_uuid()).expect("an offer");
        (offer.name, offer.ptype, offer.new)
    };
    let (name, ptype, new) = offered("+12V");
    assert_eq!((name.as_str(), ptype.as_str(), new), ("12V", "l_plus", true));
    let (name, _, new) = offered("+24V'");
    assert_eq!((name.as_str(), new), ("24V", false));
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
    // The SQL view numbers them as the overview does.
    let projection = s.sql_projection(None).expect("the projection");
    let view = (projection.reader(ew_api::sql::Profile::EW_SQL).expect("a reader"))
        .query("SELECT label, id FROM api_v1_bond ORDER BY label")
        .expect("the bonds");
    let labelled: Vec<(String, Option<Uuid>)> = (view.rows.iter())
        .map(|r| (r[0].text(), r[1].text().parse().ok()))
        .collect();
    let mut printed = bonds.clone();
    printed.sort();
    assert_eq!(labelled, printed);
}

/// A project of an earlier version with a bond left without its wire, made before the sample's, and a second bond on
/// the sample's bond wire opens with the sample's bond alone, so its overview has the one row and EW-POT-002 counts one.
/// It is not marked changed; the first save of an edit takes the two off the disk.
#[test]
fn an_older_projects_leftover_bonds_go_when_it_opens() {
    let tmp = ew_testdir::Tmp::new("leftover-bonds");
    let dir = tmp.path("older.ew");
    ew_testdir::copy_dir(&common::repo().join("fixtures/sample/sample.ew"), &dir);
    let bond_lines = || -> Vec<(std::path::PathBuf, Value)> {
        (std::fs::read_dir(dir.join("devices"))
            .expect("the devices")
            .flatten())
        .flat_map(|e| {
            let text = std::fs::read_to_string(e.path()).expect("a file");
            let lines: Vec<Value> = (text.lines())
                .filter(|l| l.starts_with(r#"{"$k":"bond""#))
                .map(|l| serde_json::from_str(l).expect("a record"))
                .collect();
            lines.into_iter().map(move |l| (e.path(), l))
        })
        .collect()
    };
    let [(file, bond)] = <[_; 1]>::try_from(bond_lines()).expect("the sample's one bond");
    let id: Uuid = bond["id"].as_str().and_then(|i| i.parse().ok()).expect("its ID");
    let text = std::fs::read_to_string(&file).unwrap();
    let line = text.lines().find(|l| l.starts_with(r#"{"$k":"bond""#)).unwrap();
    // The lines as an earlier version wrote them, so a save has nothing to put in order.
    let with_id = |id: u128| line.replace(bond["id"].as_str().unwrap(), &Uuid::from_u128(id).to_string());
    let via = format!(r#","via":{}"#, bond["via"]);
    let leftover = with_id(id.as_u128() - 1).replace(&via, "");
    let second = with_id(id.as_u128() + 1).replace("pelv_0v_pe", "equipotential");
    let three = format!("{leftover}\n{line}\n{second}");
    std::fs::write(&file, text.replace(line, &three)).unwrap();
    assert_eq!(bond_lines().len(), 3);

    let open = || {
        let mut store = ew_api::StoreOptions::new("0.0.0-test");
        store.state_dir = Some(tmp.path("state"));
        let options = ew_api::SessionOptions::default();
        ew_api::Session::open(&dir, store, options, ew_api::Recovery::Keep)
            .expect("it opens")
            .0
    };
    let mut s = open();
    let bonds = |s: &ew_api::Session| -> Vec<Uuid> { s.query().bonds().ids().map(|b| b.as_uuid()).collect() };
    assert_eq!(bonds(&s), [id]);
    let rows = |s: &ew_api::Session| {
        let q = s.query();
        let rows =
            ew_reports::project_rows(&q, &ew_schema::ReportKind::PotentialOverview, None).expect("the kind");
        (rows.rows.iter())
            .filter(|r| r.id.0.contains(&ew_reports::RowKey::Name("bond".to_owned())))
            .count()
    };
    assert_eq!(rows(&s), rows(&common::sample()));
    let found = ew_api::checks::run(
        &s.query(),
        &ew_api::checks::FULL,
        ew_api::checks::CheckMode::Online,
    );
    assert!(found.findings.iter().all(|f| f.rule != "EW-POT-002"));
    assert!(!s.is_dirty() && !s.history().can_undo());
    s.save().expect("a save without an edit");
    assert_eq!(bond_lines().len(), 3, "nothing was written");
    let cmd = ew_api::AnyCommand {
        name: "project.settings.set".into(),
        params: json!({ "member": "drawing", "value": { "wire_numbers": false } }),
    };
    s.execute(&cmd).expect("an edit");
    assert!(s.is_dirty());
    s.save().expect("the save of the edit");
    let left: Vec<Value> = bond_lines().into_iter().map(|(_, b)| b).collect();
    assert_eq!(left, [bond]);
    drop(s);
    assert_eq!(bonds(&open()), [id]);
}
