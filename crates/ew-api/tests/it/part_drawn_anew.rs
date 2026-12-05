// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A device whose part is replaced by one drawn otherwise is drawn as its new part draws it (doc 07 §5.11, the
//! normaliser `part_functions`): the sample's 1-pole breaker -102F1 given the 3-pole EW-GEN-MCB-3 by the part
//! dialog's `part.assign` and by `fields.set` of its parts (Properties, a script), or keeping its part EW-GEN-MCB-1
//! updated to a version drawn as a 3-pole one (Update library), takes the 3-pole definition and symbol, its two wires
//! stay on pins 1 and 2, in one undo step; given a part whose definition no symbol of the project draws, it stays as it
//! was and the step says why.

use ew_api::{AnyCommand, AssignMode, PartPick, PartTarget, Session};
use ew_ids::{Id, Uuid};
use ew_schema::{Device, FnRole, LibCopy, SymbolDef};
use serde_json::json;

use crate::common;

/// What -102F1 is drawn as: its main function's FnDef key, the FnDef keys its symbols draw, and its wires' ends at it.
fn drawn(s: &Session) -> (String, Vec<String>, Vec<String>) {
    let q = s.query();
    let d: Id<Device> = Id::from_uuid(s.resolve_reference("tag:-102F1").expect("-102F1"));
    let f = (q.idx().functions_of_device(d))
        .filter_map(|f| q.functions().get(f))
        .find(|f| f.role == FnRole::Main)
        .expect("a main function");
    let key = |def: Id<ew_schema::FnDef>| {
        q.table::<LibCopy<ew_schema::FnDef>>()
            .get(def)
            .and_then(|c| c.item.meta.key.as_ref().map(|k| k.as_str().to_owned()))
            .unwrap_or_default()
    };
    let symbols = (q.idx().reps_of_function(f.id))
        .filter_map(|r| q.reps().get(r))
        .filter_map(|r| q.table::<LibCopy<SymbolDef>>().get(r.symbol))
        .map(|c| {
            key(ew_ids::v5::lib_copy_id(
                c.item.fndef.library.as_uuid(),
                c.item.fndef.item.as_uuid(),
            ))
        })
        .collect();
    let mut ends: Vec<String> = q
        .connections()
        .iter()
        .flat_map(|(_, c)| [c.a.clone(), c.b.clone()])
        .filter_map(|e| match e {
            ew_schema::Endpoint::Cp(g, i) if g == f.id => {
                Some(ew_derive::cp_label(&q, ew_derive::CpRef::new(g, i)))
            }
            _ => None,
        })
        .collect();
    ends.sort();
    (key(f.def), symbols, ends)
}

/// The copy of the held part numbered `number`.
fn held(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("{number} is held"))
}

#[test]
fn a_part_drawn_otherwise_draws_its_device_anew_by_every_path() {
    let before = drawn(&common::sample());
    assert_eq!(before.0, "ew.fn.mcb-1p");
    type Path<'a> = (&'a str, &'a dyn Fn(&Session) -> AnyCommand);
    let paths: [Path<'_>; 3] = [
        ("the part dialog", &|s: &Session| {
            let target = PartTarget::Devices {
                devices: vec![s.resolve_reference("tag:-102F1").expect("-102F1")],
                mode: AssignMode::Replace {
                    from: held(s, "EW-GEN-MCB-1"),
                },
            };
            s.part_pick_command(&target, &PartPick::Held(held(s, "EW-GEN-MCB-3")))
                .expect("part.assign")
        }),
        ("its parts set", &|s: &Session| AnyCommand {
            name: "fields.set".into(),
            params: json!({"kind": "device", "targets": [s.resolve_reference("tag:-102F1").expect("-102F1").to_string()],
                "path": "parts", "value": [{"part": {"copy": held(s, "EW-GEN-MCB-3").to_string()}, "qty": "1"}]}),
        }),
        ("its part updated", &|s: &Session| {
            let q = s.query();
            let part = |n: &str| {
                (q.parts().iter())
                    .find(|(_, c)| c.item.part_number.as_str() == n)
                    .map(|(_, c)| (**c).clone())
                    .expect(n)
            };
            let three = part("EW-GEN-MCB-3").item;
            let mut next = part("EW-GEN-MCB-1");
            next.version = "9.0.0".to_owned();
            next.item.function_template = three.function_template;
            next.item.cp_pattern = three.cp_pattern;
            let hash = ew_format::library_copy_hash(&ew_schema::LibDocument::Part(next.clone())).unwrap();
            next.sha256 = ew_schema::Sha256(hash);
            let doc = ew_schema::LibDocument::Part(next);
            drop(q);
            s.update_from_documents(&[doc], &[])
                .expect("the update plan")
                .command
        }),
    ];
    for (path, cmd) in paths {
        let mut s = common::sample();
        let cmd = cmd(&s);
        match s.execute(&cmd) {
            Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)),
            other => other,
        }
        .unwrap_or_else(|e| panic!("{path}: {e}"));
        let (def, symbols, ends) = drawn(&s);
        assert_eq!(def, "ew.fn.mcb-3p", "{path}: the function follows the part");
        assert!(
            symbols.iter().all(|k| k == "ew.fn.mcb-3p") && !symbols.is_empty(),
            "{path}: {symbols:?}"
        );
        assert_eq!(ends, before.2, "{path}: the wires stay on pins 1 and 2");
        s.undo(&ew_api::Origin::Gui).expect("undo");
        assert_eq!(drawn(&s), before, "{path}: one undo step");
    }
}

#[test]
fn a_part_no_symbol_draws_leaves_the_device_as_it_was_and_says_why() {
    let mut s = common::sample();
    // His own breaker of the 1-pole-and-neutral definition, which no symbol the project holds draws.
    let (copy, doc) = common::own_breaker(&s, "16");
    let mut doc = doc;
    let mcb2 = s
        .library_parts()
        .into_iter()
        .find(|c| c.item.part_number.as_str() == "EW-GEN-MCB-2")
        .expect("the starter's 1P+N breaker");
    doc["function_template"] = serde_json::to_value(&mcb2.item.function_template).expect("JSON");
    doc["cp_pattern"] = serde_json::to_value(&mcb2.item.cp_pattern).expect("JSON");
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    let fndefs: Vec<serde_json::Value> = s
        .starter_embed_part(mcb2.id.as_uuid(), "ew.iec.mcb-1pn@qet10")
        .expect("resolves")
        .and_then(|c| c["copies"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d["$k"] == "fndef")
        .collect();
    common::run_cmd(&mut s, "library.embed", json!({"copies": fndefs}));
    let before = drawn(&s);
    let f1 = s.resolve_reference("tag:-102F1").expect("-102F1");
    let receipt = s
        .execute(&AnyCommand {
            name: "fields.set".into(),
            params: json!({"kind": "device", "targets": [f1.to_string()], "path": "parts",
                "value": [{"part": {"copy": copy}, "qty": "1"}], "copies": [doc]}),
        })
        .expect("the part is given");
    assert_eq!(drawn(&s), before, "drawn as before");
    let said: Vec<String> = receipt.outcome.notices.iter().map(ToString::to_string).collect();
    assert!(
        said.iter()
            .any(|n| n.starts_with("-102F1 is still drawn as before: no symbol of the project draws")),
        "{said:?}"
    );
}
