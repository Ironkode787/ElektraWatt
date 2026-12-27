// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A heater names no conductor (doc 07 §2.4): its wires are those of what feeds it, between two phases as between a phase
//! and the neutral, drawn here or imported, with a part or without, and in a project an earlier version saved.

use crate::common;
use crate::joined_contacts::{drawn, place};
use crate::pins_of_a_part::{connect, devices, file, newest, stands};
use crate::qet_bound::{def, placed, wire};
use crate::qet_elements::{choose, found, functions, imported, kind, older, own_part, tagged};

use ew_api::{Session, SessionOptions};
use ew_derive::{PotentialPartition, WirePropsOf};
use ew_ids::Id;
use ew_model::{AnyRow, EndpointKey, Op};
use ew_schema::{Device, FnDef, Function, LibCopy, LibDocument, PotentialType, Sha256};
use serde_json::json;

/// The colour and the cross-section of every wire, in order.
fn looks(s: &Session) -> Vec<(String, String)> {
    let q = s.query();
    let partition = q.get::<PotentialPartition>(());
    let mut out: Vec<(String, String)> = (q.connections().iter())
        .filter_map(|(id, c)| {
            let ew_schema::Endpoint::Cp(f, idx) = &c.a else {
                return None;
            };
            let potential = partition.potential_at(EndpointKey::Cp(*f, *idx))?;
            let props = q.get::<WirePropsOf>(potential.id);
            let p = props.wires.get(&id)?;
            let colour = (p.colour.as_ref()).map(|c| format!("{:?}", c.value));
            let csa = p.csa.as_ref().and_then(|c| c.value.area_mm2());
            Some((
                colour.unwrap_or_default(),
                csa.map(|c| c.to_string()).unwrap_or_default(),
            ))
        })
        .collect();
    out.sort();
    out
}

/// Three heaters of QElectroTech's own kind in delta behind three terminals; their points are `named`.
fn delta(named: [&str; 2]) -> String {
    let ends = |a, b| [(0, -10, "n", a), (0, 10, "s", b)];
    let generic = kind(&[("type", "generic")]);
    let defs = [
        def(
            "50_heatings",
            "element",
            "simple",
            "",
            1,
            &ends(named[0], named[1]),
        ),
        def("", "terminal", "terminal", &generic, 2, &ends("", "")),
    ];
    let at = |i: u32| (100 + 100 * i, ["U", "V", "W"][i as usize]);
    let elements: Vec<String> = (0..3)
        .flat_map(|i| {
            let (x, phase) = at(i);
            let (terminal, heater) = (format!("X1:{phase}"), format!("-R{}", i + 1));
            [
                placed("terminal.elmt", 1 + i, (x, 100), 2, &terminal, true, "", &[]),
                placed(
                    "50_heatings/element.elmt",
                    4 + i,
                    (x, 300),
                    2,
                    &heater,
                    true,
                    "",
                    &[],
                ),
            ]
        })
        .collect();
    let wires: Vec<String> = (0..3)
        .flat_map(|i| {
            [
                wire(1 + i, 2, 1, 4 + i, 1, 0, &[]),
                wire(4 + i, 1, 1, 4 + (i + 1) % 3, 1, 0, &[]),
            ]
        })
        .collect();
    file(&defs, &elements, &wires)
}

/// The starter symbol `key` placed at column `col` as a device of its own, lettered `letter`; the device and its function.
fn put(s: &mut Session, key: &str, col: i64, letter: &str) -> (Id<Device>, Id<Function>) {
    let known = devices(s);
    place(s, key, col, &json!({"new_device": {"letter": letter}}));
    let device = newest(s, &known);
    (device, functions(s, device)[0].0)
}

const HEATER: &str = "ew.iec.heater@qet10";
const BREAKER: &str = "ew.iec.mcb-1p@qet10";

/// Three of the starter's heaters drawn here in delta, a breaker before each corner; the heaters.
fn delta_here() -> (Session, Vec<Id<Device>>) {
    let (mut s, _) = drawn();
    let heaters: Vec<_> = (0..3).map(|i| put(&mut s, HEATER, 60 + 10 * i, "E")).collect();
    for i in 0..3 {
        let (_, feeds) = put(&mut s, BREAKER, 26 + 10 * i, "F");
        let i = i as usize;
        connect(&mut s, (feeds, 1), (heaters[i].1, 0));
        connect(&mut s, (heaters[i].1, 1), (heaters[(i + 1) % 3].1, 0));
    }
    (s, heaters.into_iter().map(|(d, _)| d).collect())
}

/// The interruption point `name` placed at column `col`, where the supply comes in; its function.
fn comes_in(s: &mut Session, col: i64, name: &str) -> Id<Function> {
    const POINT: &str = "ew.gen.ip-target@qet10";
    let embed = s.starter_embed(POINT);
    if let Some(embed) = embed {
        common::run_cmd(s, "library.embed", json!(embed));
    }
    let step = ew_units::Grid::QET_10PX;
    let params = json!({
        "page": common::first_page(s).to_string(),
        "symbol": s.starter_symbol_copy(POINT).expect("a starter symbol").to_string(),
        "pos": [step.at(col).expect("on the page"), step.at(40).expect("on the page")],
        "name": name, "direction": "target",
    });
    let known: Vec<_> = s.query().functions().ids().collect();
    common::run_cmd(s, "ip.place", params);
    let point = (s.query().functions().ids())
        .find(|f| !known.contains(f))
        .expect("the point");
    common::run_cmd(s, "ip.supply_in", json!({"points": [point.to_string()]}));
    point
}

/// One heater drawn here between L1 and N of 230 V, which come into the drawings at two interruption points, each through
/// a breaker.
fn single_phase() -> (Session, Id<Device>) {
    let (mut s, _) = drawn();
    let (device, heater) = put(&mut s, HEATER, 60, "E");
    for (i, (name, ptype)) in (0u16..).zip([("L1", "l1"), ("N", "n")]) {
        let (_, feeds) = put(&mut s, BREAKER, 26 + 10 * i64::from(i), "F");
        connect(&mut s, (feeds, 1), (heater, i));
        let point = comes_in(&mut s, 80 + 10 * i64::from(i), name);
        connect(&mut s, (point, 0), (feeds, 0));
        let at = json!({"cp": {"function": point.to_string(), "idx": 0}});
        let params =
            json!({"at": at, "name": name, "ptype": ptype, "voltage": "230", "env": {"ac_dc": "ac"}});
        common::run_cmd(&mut s, "potential.define", params);
    }
    (s, device)
}

/// Whether every wire of `s` is black, 0.75 mm², and no potential of two types is found.
fn on_phase_wires(s: &Session) -> Result<(), String> {
    let (looks, conflicts) = (looks(s), found(s, "EW-POT-001").len());
    let right = (looks.iter()).all(|(colour, csa)| colour.contains("Bk") && csa == "0.75");
    if looks.len() == 6 && right && conflicts == 0 {
        return Ok(());
    }
    Err(format!("{conflicts} conflicts, {looks:?}"))
}

/// Two parts of one's own for a heater: one that prints 1 and 2, and one that prints L and N.
const PARTS: [(&str, [&str; 3]); 2] = [("HTR-12", ["1", "2", "PE"]), ("HTR-LN", ["L", "N", "PE"])];

fn own_heaters(s: &mut Session) {
    for (number, pins) in PARTS {
        own_part(s, number, &[("ew.fn.heater", &pins)]);
    }
}

/// Heaters in delta stay on phase wires whatever their file calls their points, imported now or by an earlier version,
/// before they have a part and after.
#[test]
fn imported_heaters_in_delta_stay_on_phase_wires() {
    for named in [["", ""], ["1", "2"], ["L", "N"]] {
        for (when, s) in [
            ("imported now", imported("delta", &delta(named))),
            ("an older project", older(&delta(named))),
        ] {
            let heaters = ["-R1", "-R2", "-R3"].map(|tag| tagged(&s, tag));
            let (heater, pins, _) = functions(&s, heaters[0])[0].clone();
            assert_eq!(
                s.imported_element(heater.as_uuid()).map(|e| e.function),
                Some("ew.fn.heater")
            );
            assert_eq!(
                pins,
                if named == ["L", "N"] { named } else { ["1", "2"] },
                "{when}"
            );
            assert_eq!(on_phase_wires(&s), Ok(()), "{when}: {named:?}");
            for (number, prints) in PARTS {
                let mut s = Session::new(s.world().model.clone(), SessionOptions::default());
                own_heaters(&mut s);
                for heater in heaters {
                    assert_eq!(stands(&s, heater, number), Ok(()), "{when}: {named:?}");
                    choose(&mut s, heater, number);
                }
                assert_eq!(on_phase_wires(&s), Ok(()), "{when}: {named:?} with {number}");
                assert_eq!(
                    functions(&s, heaters[0])[0].1[..2],
                    prints[..2],
                    "{when}: {named:?}"
                );
            }
        }
    }
}

/// The starter's own heater in delta, without a part and with one.
#[test]
fn heaters_drawn_here_in_delta_stay_on_phase_wires() {
    assert_eq!(on_phase_wires(&delta_here().0), Ok(()));
    for (number, _) in PARTS {
        let (mut s, heaters) = delta_here();
        own_heaters(&mut s);
        for heater in heaters {
            assert_eq!(stands(&s, heater, number), Ok(()));
            choose(&mut s, heater, number);
        }
        assert_eq!(on_phase_wires(&s), Ok(()), "{number}");
    }
}

/// A heater between a phase and the neutral has the black and the blue wire of what feeds it.
#[test]
fn a_heater_between_a_phase_and_the_neutral_has_their_wires() {
    let (s, _) = single_phase();
    let looks = looks(&s);
    let both = |k: usize, code: &str| looks[k..k + 2].iter().all(|l| l.0.contains(code) && l.1 == "1.5");
    assert!(looks.len() == 4 && both(0, "Bk") && both(2, "Bu"), "{looks:?}");
    assert_eq!(found(&s, "EW-POT-001").len(), 0);
}

/// `s` as a version whose heater said L and N saved it, opened now.
fn saved_before(s: &Session) -> Session {
    let model = s.world().model.clone();
    let copy = {
        let q = s.query();
        let is = |c: &LibCopy<FnDef>| {
            c.item
                .meta
                .key
                .as_ref()
                .is_some_and(|k| k.as_str() == "ew.fn.heater")
        };
        let copy = q
            .fndefs()
            .iter()
            .find(|(_, c)| is(c))
            .map(|(_, c)| LibCopy::clone(c));
        copy.expect("the heater's copy")
    };
    let mut old = copy.clone();
    old.version = "0.1.0".to_owned();
    let said = [("L", PotentialType::L), ("N", PotentialType::N)];
    let mut cps = old.item.cps.as_slice().to_vec();
    for (cp, (name, role)) in cps.iter_mut().zip(said) {
        cp.designation = name.parse().expect("a name");
        cp.potential_role = Some(role);
    }
    old.item.cps = ew_schema::KeyedList::from_vec(cps).expect("three points");
    let hash = ew_format::library_copy_hash(&LibDocument::Fndef(old.clone())).expect("a hash");
    old.sha256 = Sha256(hash);
    let op = Op::update(AnyRow::of(copy), AnyRow::of(old));
    let model = model
        .apply_history(&[op], model.rev().next())
        .expect("an older project");
    Session::new(model, SessionOptions::default())
}

/// A project an earlier version saved opens with phase wires at its heaters in delta, and with the same wires at one
/// between a phase and the neutral; its heater prints 1 and 2, and takes a part.
#[test]
fn an_older_projects_heater_names_no_conductor_when_it_opens() {
    let (s, heaters) = delta_here();
    let mut s = saved_before(&s);
    assert_eq!(on_phase_wires(&s), Ok(()));
    assert_eq!(functions(&s, heaters[0])[0].1, ["1", "2", "PE"]);
    assert_eq!(s.history().entries().len(), 0, "no undo step");
    own_heaters(&mut s);
    assert_eq!(stands(&s, heaters[0], "HTR-12"), Ok(()));
    choose(&mut s, heaters[0], "HTR-12");
    assert_eq!(on_phase_wires(&s), Ok(()));

    let (s, _) = single_phase();
    assert_eq!(looks(&saved_before(&s)), looks(&s));
    assert_eq!(s.supply_location("+UP"), Ok(None));
    for bad in ["++UP", "UP=1", "UP&2", "=UP"] {
        assert!(s.supply_location(bad).is_err(), "{bad} should be refused");
    }
}

/// The starter's definitions name a conductor only at a pin that stands on it in every circuit: none of a function with
/// two points beside earth and no output, which is a load.
#[test]
fn no_load_of_the_starter_names_a_conductor() {
    let earth = |r: &Option<PotentialType>| matches!(r, Some(PotentialType::Pe | PotentialType::Fe));
    let functions: Vec<FnDef> = (ew_library::starter::items().iter())
        .filter_map(|i| match LibDocument::from_json(i.json).expect("a document") {
            LibDocument::Fndef(c) => Some(c.item),
            _ => None,
        })
        .collect();
    let says: Vec<_> = (functions.iter())
        .filter(|f| {
            let live = || f.cps.iter().filter(|c| !earth(&c.potential_role));
            live().count() == 2
                && !live().any(|c| c.source_output)
                && live().any(|c| c.potential_role.is_some())
        })
        .map(|f| f.meta.key.as_ref().map(|k| k.as_str().to_owned()))
        .collect();
    assert!(!functions.is_empty() && says.is_empty(), "{says:?}");
}
