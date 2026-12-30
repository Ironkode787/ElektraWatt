// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A device whose part is replaced by one drawn otherwise is drawn as its new part draws it (doc 07 §5.11, the
//! normaliser `part_functions`): the sample's 1-pole breaker -102F1 given the 3-pole EW-GEN-MCB-3 by the part
//! dialog's `part.assign` and by `fields.set` of its parts (Properties, a script), or keeping its part EW-GEN-MCB-1
//! updated to a version drawn as a 3-pole one (Update library), takes the 3-pole definition and symbol, its two wires
//! stay on pins 1 and 2, in one undo step that redo brings back whole, and a project saved after it opens the same;
//! drawn besides on a page of another grid and as an overview, it follows its part on each; with a second part that
//! shares its definition, an update of that part leaves it as it was; given a part whose definition no symbol of the
//! project draws, it stays as it was and the step says why.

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
                    added: None,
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
        let after = (def, symbols, ends);
        s.undo(&ew_api::Origin::Gui).expect("undo");
        assert_eq!(drawn(&s), before, "{path}: one undo step");
        s.redo(&ew_api::Origin::Gui).expect("redo");
        assert_eq!(drawn(&s), after, "{path}: redo brings it all back");
    }
}

/// Saved after the part dialog drew -102F1 anew, the project opens with it drawn so.
#[test]
fn a_device_drawn_anew_is_saved_and_opens_so() {
    let tmp = ew_testdir::Tmp::new("drawn-anew-saved");
    let dir = tmp.0.join("sample.ew");
    common::copy_dir(std::path::Path::new(ew_testdir::SAMPLE), &dir);
    let store = || {
        let mut store = ew_api::StoreOptions::new("0.0.0-test");
        store.state_dir = Some(tmp.0.join("state"));
        store
    };
    let (mut s, _) = Session::open(
        &dir,
        store(),
        ew_api::SessionOptions::default(),
        ew_api::Recovery::Keep,
    )
    .expect("the copy opens");
    let target = PartTarget::Devices {
        devices: vec![s.resolve_reference("tag:-102F1").expect("-102F1")],
        mode: AssignMode::Replace {
            from: held(&s, "EW-GEN-MCB-1"),
            added: None,
        },
    };
    let cmd = s
        .part_pick_command(&target, &PartPick::Held(held(&s, "EW-GEN-MCB-3")))
        .expect("part.assign");
    s.execute(&cmd).expect("the part is replaced");
    let after = drawn(&s);
    assert_eq!(after.0, "ew.fn.mcb-3p");
    s.save().expect("saved");
    s.close();
    let (s, _) = Session::open(
        &dir,
        store(),
        ew_api::SessionOptions::default(),
        ew_api::Recovery::Keep,
    )
    .expect("opens again");
    assert_eq!(drawn(&s), after, "opened as saved");
}

/// The sample with a library of the person's own holding overview symbols of the 1-pole and the 3-pole breaker
/// (made from the starter's): the session over it and the library.
fn sample_with_overview_symbols(root: &std::path::Path) -> (Session, Uuid) {
    let tiers = ew_api::library::LibraryTiers {
        company: vec![root.join("company")],
        ..common::tiers(root)
    };
    let mut reg = ew_api::library::Registry::open(&tiers).expect("the libraries");
    let lib = reg
        .create(&root.join("company").join("own.ewlib"), "own", "Own", "CC0-1.0")
        .expect("a library of his own");
    let starter = |key: &str| -> serde_json::Value {
        (reg.libraries().into_iter())
            .flat_map(|l| reg.documents(l.id, ew_schema::Kind::Symbol))
            .find(|d| matches!(d, ew_schema::LibDocument::Symbol(c) if c.item.meta.key.as_ref().is_some_and(|k| k.as_str() == key)))
            .map(|d| serde_json::to_value(d).expect("JSON"))
            .unwrap_or_else(|| panic!("{key}"))
    };
    let overview = |key: &str, item: u128| {
        let mut v = starter(key);
        v["library_id"] = json!(lib.to_string());
        v["item_id"] = json!(Uuid::from_u128(item).to_string());
        v["version"] = json!("1.0.0");
        v["meta"]["key"] = json!(format!("own.{key}.overview"));
        v["rep_type"] = json!("overview");
        ew_schema::LibDocument::from_value(v).expect("a symbol document")
    };
    let docs = [
        overview("ew.iec.mcb-1p@qet10", 0x5e47_0000_0000_4000_8000_0000_0000_0d01),
        overview("ew.iec.mcb-3p@qet10", 0x5e47_0000_0000_4000_8000_0000_0000_0d03),
    ];
    reg.write(lib, &docs).expect("written");
    let (project, records, copies) = common::sample_records();
    let options = ew_api::SessionOptions {
        libraries: Some(tiers),
        ..ew_api::SessionOptions::default()
    };
    (
        Session::from_records(project, records, copies, options).expect("the sample"),
        lib,
    )
}

/// -102F1 drawn besides with the starter's 1-pole symbol of the 4 mm grid on a page of that grid, and with his own
/// overview symbol on an overview page, given the 3-pole breaker by the part dialog: the project holds the 3-pole
/// symbol of the QET grid alone, so the command carries the 4 mm one and his overview one, the ones the normaliser draws
/// with, and every page draws it 3-pole.
#[test]
fn a_device_drawn_on_another_grid_and_as_an_overview_follows_its_part_on_each() {
    let root = common::Dir(ew_testdir::fresh_dir("drawn-anew-kinds"));
    let (mut s, lib) = sample_with_overview_symbols(&root.0);
    let d = s.resolve_reference("tag:-102F1").expect("-102F1");
    let main = {
        let q = s.query();
        (q.idx().functions_of_device(Id::<Device>::from_uuid(d)))
            .filter_map(|f| q.functions().get(f))
            .find(|f| f.role == FnRole::Main)
            .map(|f| f.id.as_uuid())
            .expect("its main function")
    };
    let after = common::first_page(&s);
    let page = |s: &mut Session, params: serde_json::Value| -> Uuid {
        let r = common::run_cmd(s, "page.create", params);
        r.outcome.primary.expect("the page").1.as_uuid()
    };
    // On a page of the 4 mm grid, with the starter's 1-pole symbol of that grid.
    let mm4 = page(
        &mut s,
        json!({"after": after.to_string(), "grid": {"num": 4_000_000, "den": 1}}),
    );
    let embed = s.starter_embed("ew.iec.mcb-1p").expect("the 4 mm symbol");
    common::run_cmd(&mut s, "library.embed", json!(embed));
    let symbol_of = |s: &Session, key: &str| -> Uuid {
        (s.query().symbols().iter())
            .find(|(_, c)| c.item.meta.key.as_ref().is_some_and(|k| k.as_str() == key))
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("{key} is held"))
    };
    let at = |k: i64| [k * 4_000_000, k * 4_000_000];
    let one_pole = symbol_of(&s, "ew.iec.mcb-1p");
    common::run_cmd(
        &mut s,
        "device.place",
        json!({"page": mm4.to_string(), "symbol": one_pole.to_string(), "pos": at(20),
            "target": {"existing_function": {"function": main.to_string()}}}),
    );
    // On an overview page, with his own overview symbol of the 1-pole breaker.
    let overview = page(&mut s, json!({"after": after.to_string(), "kind": "overview"}));
    let own = (s.libraries().documents(lib, ew_schema::Kind::Symbol).into_iter())
        .find(|doc| matches!(doc, ew_schema::LibDocument::Symbol(c) if c.item.meta.key.as_ref().is_some_and(|k| k.as_str() == "own.ew.iec.mcb-1p@qet10.overview")))
        .expect("his overview symbol");
    common::run_cmd(&mut s, "library.embed", json!({"copies": [own]}));
    let step: i64 = 7_937_500;
    let own_overview = symbol_of(&s, "own.ew.iec.mcb-1p@qet10.overview");
    common::run_cmd(
        &mut s,
        "device.place",
        json!({"page": overview.to_string(), "symbol": own_overview.to_string(),
            "pos": [10 * step, 10 * step], "target": {"existing_function": {"function": main.to_string()}}}),
    );
    let before = drawn(&s);
    assert_eq!(before.1.len(), 3, "drawn on three pages: {before:?}");
    let target = PartTarget::Devices {
        devices: vec![d],
        mode: AssignMode::Replace {
            from: held(&s, "EW-GEN-MCB-1"),
            added: None,
        },
    };
    let cmd = s
        .part_pick_command(&target, &PartPick::Held(held(&s, "EW-GEN-MCB-3")))
        .expect("part.assign");
    let receipt = s.execute(&cmd).expect("the part is replaced");
    let said: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    let (def, symbols, ends) = drawn(&s);
    assert_eq!(def, "ew.fn.mcb-3p", "the function follows the part: {said:?}");
    assert!(
        symbols.len() == 3 && symbols.iter().all(|k| k == "ew.fn.mcb-3p"),
        "{symbols:?}"
    );
    assert_eq!(ends, before.2, "the wires stay on pins 1 and 2");
    // Each drawn with a symbol of its own page's grid and its own type.
    let q = s.query();
    for r in q.idx().reps_of_function(Id::from_uuid(main)) {
        let rep = q.reps().get(r).expect("a representation");
        let symbol = q.symbols().get(rep.symbol).expect("a held symbol");
        let page = q.pages().get(rep.page).expect("its page");
        assert_eq!(
            (&symbol.item.rep_type, symbol.item.grid),
            (&rep.rep_type, page.grid),
            "{:?}",
            symbol.item.meta.key
        );
    }
}

/// -102F1 with a second part of his own drawn as its first (the same 1-pole definition): his part updated to a
/// version drawn as a 3-pole breaker whose pins have other names is no reason to refuse, since -102F1's function follows
/// its first part, which does not change; it stays drawn as it was, its wires where they were.
#[test]
fn an_update_of_a_second_part_that_shares_the_definition_leaves_the_device_as_it_was() {
    let mut s = common::sample();
    let (copy, doc) = common::own_breaker(&s, "16");
    common::run_cmd(&mut s, "library.embed", json!({"copies": [doc.clone()]}));
    common::add_part_use(&mut s, "-102F1", copy.parse().expect("a copy ID"), "1");
    let before = drawn(&s);
    let three = (s.query().parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-3")
        .map(|(_, c)| c.item.clone())
        .expect("the 3-pole breaker");
    let mut next = doc;
    next["version"] = json!("9.0.0");
    next["function_template"] = serde_json::to_value(&three.function_template).expect("JSON");
    next["cp_pattern"] = serde_json::to_value(&three.cp_pattern).expect("JSON");
    for (i, cp) in next["cp_pattern"]
        .as_array_mut()
        .expect("pins")
        .iter_mut()
        .enumerate()
    {
        cp["designation"] = json!(format!("L{}", i + 1));
    }
    let parsed = ew_schema::LibDocument::from_value(next.clone()).expect("a part document");
    next["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    let doc = ew_schema::LibDocument::from_value(next).expect("a part document");
    let plan = s
        .update_from_documents(&[doc], &[])
        .unwrap_or_else(|e| panic!("the update is planned: {e}"));
    assert!(plan.refused.is_none(), "{:?}", plan.refused);
    match s.execute(&plan.command) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&plan.command).and_then(|p| s.commit(p)),
        other => other,
    }
    .expect("the update commits");
    assert_eq!(drawn(&s), before, "drawn as it was");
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
        .map(|c| c.copies)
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
    let said: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    assert!(
        said.iter()
            .any(|n| n.starts_with("-102F1 is still drawn as before because the project has no symbol for")),
        "{said:?}"
    );
    // Keeping a main function for want of a symbol must not mark it as a leftover contact.
    let q = s.query();
    let main = (q.idx().functions_of_device(ew_ids::Id::from_uuid(f1)))
        .filter_map(|f| q.functions().get(f))
        .find(|f| f.role == ew_schema::FnRole::Main)
        .expect("main function");
    assert!(
        !ew_derive::left_over(main),
        "main function marked left_over: {main:?}"
    );
    assert!(main.cp_overrides.is_empty(), "{:?}", main.cp_overrides);
}
