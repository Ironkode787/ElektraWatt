// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pneumatic parts by kind (doc 07 §5.14), made in Parts with made-up makers and numbers: what a valve of one's own
//! writes and what replacing the sample's valve by it keeps.

use crate::parts_place::{run, sample_with_my_parts};

use ew_api::{AssignMode, Session};
use ew_ids::{Id, Uuid};
use ew_schema::{ContactKind, Endpoint, FnDef, Function, LibRef};

/// The device tagged `tag`.
fn device(s: &Session, tag: &str) -> Id<ew_schema::Device> {
    Id::from_uuid(s.resolve_reference(tag).unwrap_or_else(|_| panic!("no device {tag}")))
}

/// The functions of `device` whose definition is of contact kind `kind`, by ID.
fn functions(s: &Session, device: Id<ew_schema::Device>, kind: &ContactKind) -> Vec<Id<Function>> {
    let q = s.query();
    let mut out: Vec<Id<Function>> = (q.idx().functions_of_device(device).into_iter())
        .filter(|f| {
            (q.functions().get(*f))
                .and_then(|f| q.fndefs().get(f.def))
                .is_some_and(|d| d.item.contact_kind == *kind)
        })
        .collect();
    out.sort();
    out
}

/// The connections at the port `port` of function `f`, each with its other end.
fn tubes_at(s: &Session, f: Id<Function>, port: &str) -> Vec<(Uuid, Endpoint)> {
    let q = s.query();
    let func = q.functions().get(f).expect("the function");
    let def = q.fndefs().get(func.def).expect("its definition");
    let idx = (def.item.cps.iter())
        .find(|c| c.designation.as_str() == port)
        .map(|c| c.idx)
        .unwrap_or_else(|| panic!("no port {port}"));
    let here = Endpoint::Cp(f, idx);
    (q.connections().iter())
        .filter_map(|(id, c)| match (&c.a, &c.b) {
            (a, b) if *a == here => Some((id.as_uuid(), b.clone())),
            (a, b) if *b == here => Some((id.as_uuid(), a.clone())),
            _ => None,
        })
        .collect()
}

/// Proofs 4 and 5 of doc 07 §5.14: a 5/2 valve for a terminal with two solenoids, made from its card, is saved with its
/// solenoids 14 and 12; the sample's valve replaced by it everywhere (§5.14.4), -201K1-Q1 keeps its ID, its position
/// on the terminal, its symbol's place on 201 and its tubes at ports 2 and 4, is drawn with the new valve's symbol in
/// that place and has both coils (N-FL-1).
#[test]
fn a_valve_replaced_by_another_valve_function_keeps_its_place_and_its_tubes() {
    let tmp = ew_testdir::Tmp::new("pneumatic-replace");
    let mut s = sample_with_my_parts(&tmp);
    let start = ew_api::parts::start_named("terminal_valve").expect("its card");
    let mut sheet = s.start_sheet(start).expect("a valve for a terminal");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "VX-52-2"),
        ("pieces[0].what", "ew.fn.valve-5-2-sol-sol"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    let made = s.new_part_command(&sheet).expect("its command");
    run(&mut s, &made.command);
    let (copy, new_ref) = {
        let q = s.query();
        let (id, c) = (q.parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "VX-52-2")
            .expect("the project holds it");
        let solenoids: Vec<&str> = (c.item.sections.fluid.as_ref())
            .map(|f| f.solenoids.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();
        assert_eq!(solenoids, ["14", "12"], "Save writes its solenoids");
        let r: LibRef = serde_json::from_value(serde_json::json!({
            "library": c.library_id.as_uuid().to_string(),
            "item": c.item_id.as_uuid().to_string(),
            "version_req": "*",
        }))
        .unwrap();
        (id.as_uuid(), r)
    };

    let q1 = device(&s, "-201K1-Q1");
    let [valve] = functions(&s, q1, &ContactKind::Valve)[..] else {
        panic!("one valve function")
    };
    let (position, from, rep_before, tubes) = {
        let q = s.query();
        let d = q.devices().get(q1).expect("the valve");
        let [rep] = q.idx().reps_of_function(valve).collect::<Vec<_>>()[..] else {
            panic!("the valve drawn once")
        };
        let r = q.reps().get(rep).expect("its representation").clone();
        let tubes = [tubes_at(&s, valve, "2"), tubes_at(&s, valve, "4")];
        (d.position, d.parts[0].part.copy.as_uuid(), r, tubes)
    };
    assert!(tubes.iter().all(|t| t.len() == 1), "{tubes:?}");
    let users: Vec<Uuid> = (s.query().devices().iter())
        .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == from))
        .map(|(id, _)| id.as_uuid())
        .collect();
    let cmd = s
        .assign_part(&users, &new_ref, AssignMode::ReplaceEverywhere { from }, ew_units::Dec3::ONE)
        .expect("Replace in this project");
    run(&mut s, &cmd);

    let q = s.query();
    let d = q.devices().get(q1).expect("the valve keeps its ID");
    assert_eq!(d.parts[0].part.copy.as_uuid(), copy);
    assert_eq!(d.position, position, "its position on the terminal");
    assert_eq!(functions(&s, q1, &ContactKind::Valve), [valve], "its valve function");
    let new_def: Id<FnDef> = q.functions().get(valve).expect("the valve function").def;
    assert_eq!(
        q.fndefs().get(new_def).and_then(|d| d.item.meta.key.as_ref().map(|k| k.as_str().to_owned())).as_deref(),
        Some("ew.fn.valve-5-2-sol-sol")
    );
    let rep = q.reps().get(rep_before.id).expect("its representation");
    assert_eq!(rep.pos, rep_before.pos, "its symbol's place");
    assert_eq!(rep.page, rep_before.page);
    let symbol = q.symbols().get(rep.symbol).expect("its symbol, held");
    let draws: Id<FnDef> =
        ew_ids::v5::lib_copy_id(symbol.item.fndef.library.as_uuid(), symbol.item.fndef.item.as_uuid());
    assert_eq!(draws, new_def, "drawn with the new valve's symbol");
    assert_eq!([tubes_at(&s, valve, "2"), tubes_at(&s, valve, "4")], tubes, "its tubes at 2 and 4");
    assert_eq!(functions(&s, q1, &ContactKind::Coil).len(), 2, "both coils");
}
