// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reference form of the commands: a fixture company library with the sample project's power supply part
//! EW-GEN-PSU-1 and its 2-pole breaker part EW-GEN-MCB-4 (at version 1.0.0 there; and a breaker MCB-4-C16 made up for
//! the replacement), with their manufacturer; `Session::embed_command`, `assign_part`, `update_from_library` and
//! `library_status` over it and over the sample.

use crate::common::{self, Dir};

use std::path::Path;

use ew_api::library::{LibraryTiers, Registry};
use ew_api::output::page_view;
use ew_api::{
    AnyCommand, ApiError, AssignMode, ChangeClass, CmdError, CmdLog, CopyState, Session, SessionOptions,
};
use ew_derive::PageOrder;
use ew_ids::{Id, Uuid, v5};
use ew_schema::{Device, LibDocument, LibRef, Part};
use ew_units::Dec3;
use serde_json::{Value, json};

const PROJECT: &str = r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#;

/// The item of the made-up breaker MCB-4-C16.
const MCB_C16: Uuid = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_a916);

fn tiers(root: &Path) -> LibraryTiers {
    LibraryTiers {
        company: vec![root.join("company")],
        ..common::tiers(root)
    }
}

/// The sample's copy of a part number, as JSON.
fn sample_part(number: &str) -> Value {
    let (_, _, lib) = common::sample_records();
    let doc = lib
        .iter()
        .find(|d| matches!(d, LibDocument::Part(p) if p.item.part_number.as_str() == number))
        .expect("a part of the sample");
    serde_json::to_value(doc).unwrap()
}

/// The sample's manufacturer copy of the part number's manufacturer, as JSON.
fn sample_manufacturer_of(number: &str) -> Value {
    let part = sample_part(number);
    let item = part["manufacturer"]["item"].clone();
    let (_, _, lib) = common::sample_records();
    let doc = lib
        .iter()
        .find(|d| matches!(d, LibDocument::Manufacturer(m) if json!(m.item_id.as_uuid().to_string()) == item))
        .expect("a manufacturer of the sample");
    serde_json::to_value(doc).unwrap()
}

/// A document of the sample moved into the library `lib` at version 1.0.0 (the registry recomputes the copy ID and
/// hash on write).
fn into_library(mut v: Value, lib: Uuid) -> LibDocument {
    v["library_id"] = json!(lib.to_string());
    v["version"] = json!("1.0.0");
    if v.get("manufacturer").is_some() {
        v["manufacturer"]["library"] = json!(lib.to_string());
        v["manufacturer"]["version_req"] = json!("^1");
    }
    LibDocument::from_value(v).expect("a library document")
}

/// The fixture documents: EW-GEN-PSU-1 and EW-GEN-MCB-4 with their manufacturer, and MCB-4-C16 (a C16 breaker).
fn fixture_docs(lib: Uuid) -> Vec<LibDocument> {
    let mut mcb16 = sample_part("EW-GEN-MCB-4");
    mcb16["item_id"] = json!(MCB_C16.to_string());
    mcb16["part_number"] = json!("MCB-4-C16");
    mcb16["meta"]["key"] = json!("MCB-4-C16");
    mcb16["tech_data"] = json!([{"key": "rated_current", "value": {"value": "16", "unit": "A"}}]);
    vec![
        into_library(sample_part("EW-GEN-PSU-1"), lib),
        into_library(sample_part("EW-GEN-MCB-4"), lib),
        into_library(mcb16, lib),
        into_library(sample_manufacturer_of("EW-GEN-PSU-1"), lib),
    ]
}

/// A fresh company library holding the fixture documents.
fn company(name: &str) -> (Dir, LibraryTiers, Uuid) {
    let root = Dir(ew_testdir::fresh_dir(name));
    let t = tiers(&root.0);
    let mut reg = Registry::open(&t).unwrap();
    let lib = reg
        .create(
            &root.0.join("company").join("acme.ewlib"),
            "acme",
            "Acme",
            "CC0-1.0",
        )
        .unwrap();
    reg.write(lib, &fixture_docs(lib)).unwrap();
    (root, t, lib)
}

fn options(libraries: Option<LibraryTiers>) -> SessionOptions {
    SessionOptions {
        libraries,
        ..SessionOptions::default()
    }
}

/// The sample with the libraries of `tiers`.
fn sample(tiers: Option<LibraryTiers>) -> Session {
    let (project, records, lib) = common::sample_records();
    Session::from_records(project, records, lib, options(tiers)).unwrap()
}

fn lib_ref(lib: Uuid, item: Uuid) -> LibRef {
    serde_json::from_value(json!({"library": lib.to_string(), "item": item.to_string(), "version_req": "^1"}))
        .unwrap()
}

fn item_of(number: &str) -> Uuid {
    sample_part(number)["item_id"].as_str().unwrap().parse().unwrap()
}

fn copy_in(lib: Uuid, item: Uuid) -> Uuid {
    let id: Id<Part> = v5::lib_copy_id(lib, item);
    id.as_uuid()
}

/// The sample's held copy of a part number.
fn held_copy(number: &str) -> Uuid {
    sample_part(number)["id"].as_str().unwrap().parse().unwrap()
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(tag)
            .unwrap_or_else(|_| panic!("no device {tag}")),
    )
}

/// The slot texts printed by the representations of a device, on every page.
fn slot_texts(s: &Session, d: Id<Device>) -> Vec<String> {
    let q = s.query();
    let mut out = Vec::new();
    for entry in &q.get::<PageOrder>(()).entries {
        for rep in page_view(&q, entry).reps {
            let of_device = rep
                .rep
                .functions
                .iter()
                .any(|f| q.functions().get(*f).and_then(|f| f.device) == Some(d));
            if of_device {
                out.extend(rep.slots.iter().map(|s| s.text.clone()));
            }
        }
    }
    out
}

fn part_uses(s: &Session, d: Id<Device>) -> Vec<Uuid> {
    let q = s.query();
    q.devices()
        .get(d)
        .unwrap()
        .parts
        .iter()
        .map(|u| u.part.copy.as_uuid())
        .collect()
}

/// A library document as JSON with the hash of its item (as a copy carries it).
fn with_hash(v: Value) -> Value {
    let doc = LibDocument::from_value(v).unwrap();
    let hash = ew_format::library_copy_hash(&doc).unwrap();
    let mut v = serde_json::to_value(&doc).unwrap();
    v["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    v
}

/// -101G1 takes the company library's EW-GEN-PSU-1 in place of the sample's copy: the library, the item and the part
/// use that the project holds afterwards.
fn replace_psu_on_g1(s: &mut Session, lib: Uuid) -> (Id<Device>, Uuid) {
    let g1 = device(s, "-101G1");
    let item = item_of("EW-GEN-PSU-1");

    let cmd = s
        .assign_part(
            &[g1.as_uuid()],
            &lib_ref(lib, item),
            AssignMode::Replace {
                from: held_copy("EW-GEN-PSU-1"),
                added: None,
            },
            Dec3::ONE,
        )
        .unwrap();
    s.execute(&cmd).unwrap();
    (g1, item)
}

/// Commits a command, through a preview when it is bulk.
fn commit(s: &mut Session, cmd: &AnyCommand) {
    let preview = s.preview(cmd).unwrap();
    s.commit(preview).unwrap();
}

fn invalid_path(e: CmdError) -> (String, String) {
    match e {
        CmdError::InvalidParams { path, text, .. } => (path, text.english()),
        other => panic!("expected InvalidParams, got {other:?}"),
    }
}

/// `embed_command` by reference embeds EW-GEN-PSU-1 with its manufacturer and its template FnDef in one
/// command, and the command replays on a session with no library.
#[test]
fn embedding_by_reference_carries_the_closure_and_replays_without_a_library() {
    let (_root, t, lib) = company("ew-api-em1");
    let project: ew_schema::Project = serde_json::from_str(PROJECT).unwrap();
    let mut s = Session::from_records(project.clone(), [], [], options(Some(t))).unwrap();
    let cmd = s.embed_command(&[lib_ref(lib, item_of("EW-GEN-PSU-1"))]).unwrap();
    assert_eq!(cmd.name, "library.embed");
    let kinds: Vec<&str> = cmd.params["copies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["$k"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["part", "fndef", "manufacturer"],
        "the item first, then FnDefs, then manufacturers"
    );
    s.execute(&cmd).unwrap();
    assert_eq!(s.history().entries().len(), 1, "one command");
    let held = |s: &Session| {
        let q = s.query();
        (
            q.parts().ids().map(|i| i.as_uuid()).collect::<Vec<_>>(),
            q.fndefs().ids().map(|i| i.as_uuid()).collect::<Vec<_>>(),
            q.manufacturers().ids().map(|i| i.as_uuid()).collect::<Vec<_>>(),
        )
    };
    let (parts, fndefs, makers) = held(&s);
    assert_eq!(parts, [copy_in(lib, item_of("EW-GEN-PSU-1"))]);
    assert_eq!((fndefs.len(), makers.len()), (1, 1));
    // The manufacturer names itself from the embedded copy.
    let q = s.query();
    let part = q.parts().get(Id::from_uuid(parts[0])).unwrap();
    assert_eq!(
        ew_derive::manufacturer_name(&q, &part.item.manufacturer),
        "Generic"
    );
    drop(q);
    // The replay: a command log line on a session that has no library at all.
    let line = json!({"cmd": cmd.name, "params": cmd.params});
    let text = format!("{{\"$schema\":\"ew.cmdlog/1\",\"label\":\"EM-1\"}}\n{line}\n");
    let mut replay = Session::from_records(project, [], [], options(None)).unwrap();
    replay
        .run_script(&CmdLog::parse(&text).unwrap(), "em1.ewcmd")
        .unwrap();
    assert_eq!(held(&replay), held(&s));
    // Asking again: the project holds everything.
    assert_eq!(
        s.embed_command(&[lib_ref(lib, item_of("EW-GEN-PSU-1"))])
            .unwrap_err(),
        ApiError::NothingToDo
    );
}

/// Every rejection of `part.assign`, with its pointer.
#[test]
fn every_rejection_of_part_assign_names_its_pointer() {
    let (_root, t, lib) = company("ew-api-em2");
    let mut s = sample(Some(t));
    let f55 = device(&s, "-102F1").as_uuid().to_string();
    let f1 = device(&s, "-101F1").as_uuid().to_string();
    let held_part = held_copy("EW-GEN-MCB-4").to_string();
    let lib_part = copy_in(lib, item_of("EW-GEN-MCB-4")).to_string();
    let closure = s
        .assign_part(
            &[device(&s, "-102F1").as_uuid()],
            &lib_ref(lib, item_of("EW-GEN-MCB-4")),
            AssignMode::Append,
            Dec3::ONE,
        )
        .unwrap();
    let copies = closure.params["copies"].clone();
    let run = |s: &mut Session, params: Value| {
        invalid_path(
            s.execute(&AnyCommand {
                name: "part.assign".into(),
                params,
            })
            .unwrap_err(),
        )
    };
    let cases: Vec<(Value, &str, &str)> = vec![
        (
            json!({"devices": [], "part": held_part}),
            "/devices",
            "at least one device",
        ),
        (
            json!({"devices": [Uuid::from_u128(7).to_string()], "part": held_part}),
            "/devices/0",
            "the device is not in the project",
        ),
        (
            json!({"devices": [f55, f55], "part": held_part}),
            "/devices/1",
            "listed twice",
        ),
        (
            json!({"devices": [f55], "part": lib_part}),
            "/part",
            "neither held",
        ),
        (
            json!({"devices": [f55], "part": held_part, "from": held_part}),
            "/from",
            "goes with mode `replace` or `replace_everywhere` only",
        ),
        (
            json!({"devices": [f55], "part": held_part, "mode": "replace", "from": held_part}),
            "/devices/0",
            "does not use the part to replace",
        ),
        (
            json!({"devices": [f1], "part": held_part, "qty": "0"}),
            "/qty",
            "greater than 0",
        ),
        (
            json!({"devices": [f1], "part": lib_part, "copies": [copies[0], copies[0]]}),
            "/copies/1",
            "listed twice",
        ),
    ];
    for (params, path, text) in cases {
        let (p, m) = run(&mut s, params.clone());
        assert_eq!(p, path, "{params}: {m}");
        assert!(m.contains(text), "{params}: {m}");
    }
    // A copy of an item the project holds at another version: update from library first.
    s.execute(&closure).unwrap();
    let mut other = copies[0].clone();
    other["version"] = json!("1.0.1");
    other["description"] = json!("Miniature circuit breaker 1P+N, C10");
    let other = with_hash(other);
    let (p, m) = run(
        &mut s,
        json!({"devices": [f1], "part": lib_part, "copies": [other]}),
    );
    assert_eq!(p, "/copies/0");
    assert!(m.contains("update from library first"), "{m}");
    assert_eq!(
        s.history().entries().len(),
        1,
        "only the valid assignment committed"
    );
}

/// Assigning EW-GEN-MCB-4 to -102F1 from the company library embeds the part and its maker's
/// manufacturer copy, sets the part use and prints the manufacturer, the part number and the rating in the slots.
#[test]
fn assigning_from_a_company_library_embeds_and_prints() {
    let (_root, t, lib) = company("ew-api-em3");
    let mut s = sample(Some(t));
    let f55 = device(&s, "-102F1");
    let before = slot_texts(&s, f55);
    assert!(before.iter().any(|t| t == "EW-GEN-MCB-1"), "{before:?}");
    let makers = s.query().manufacturers().ids().count();
    let cmd = s
        .assign_part(
            &[f55.as_uuid()],
            &lib_ref(lib, item_of("EW-GEN-MCB-4")),
            AssignMode::ReplaceAll,
            Dec3::ONE,
        )
        .unwrap();
    let kinds: Vec<&str> = cmd.params["copies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["$k"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["part", "manufacturer"]);
    s.execute(&cmd).unwrap();
    assert_eq!(part_uses(&s, f55), [copy_in(lib, item_of("EW-GEN-MCB-4"))]);
    assert_eq!(s.query().manufacturers().ids().count(), makers + 1);
    // The part number prints; the starter's maker Generic names no maker, so its slot stays empty.
    let after = slot_texts(&s, f55);
    assert!(after.iter().any(|t| t == "EW-GEN-MCB-4"), "{after:?}");
    assert!(
        !after.iter().any(|t| t == "EW-GEN-MCB-1" || t == "Generic"),
        "{after:?}"
    );
}

/// Replacing EW-GEN-MCB-4 by another MCB across the devices that use it lists -101F1 in the preview and
/// commits once.
#[test]
fn replacing_a_part_across_devices_lists_them_and_commits_once() {
    let (_root, t, lib) = company("ew-api-em4");
    let mut s = sample(Some(t));
    let from = held_copy("EW-GEN-MCB-4");
    let users: Vec<Uuid> = s
        .query()
        .devices()
        .iter()
        .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == from))
        .map(|(id, _)| id.as_uuid())
        .collect();
    let f1 = device(&s, "-101F1");
    assert!(users.contains(&f1.as_uuid()));
    let cmd = s
        .assign_part(
            &users,
            &lib_ref(lib, MCB_C16),
            AssignMode::ReplaceEverywhere { from },
            Dec3::ONE,
        )
        .unwrap();
    let preview = s.preview(&cmd).unwrap();
    let changed: Vec<Uuid> = preview
        .diff()
        .changes
        .iter()
        .filter(|c| c.key.0 == ew_schema::Kind::Device)
        .map(|c| c.key.1.as_uuid())
        .collect();
    assert!(changed.contains(&f1.as_uuid()), "{changed:?}");
    let steps = s.history().entries().len();
    s.commit(preview).unwrap();
    assert_eq!(s.history().entries().len(), steps + 1);
    assert_eq!(part_uses(&s, f1), [copy_in(lib, MCB_C16)]);
    let texts = slot_texts(&s, f1);
    assert!(
        texts.iter().any(|t| t == "MCB-4-C16") && texts.iter().any(|t| t == "16 A"),
        "{texts:?}"
    );
}

/// Updating EW-GEN-PSU-1 with a description change is a patch; the plan shows the field diff and
/// -101G1 before the commit; the library status says so before and after.
#[test]
fn a_patch_update_shows_the_field_diff_and_the_device() {
    let (_root, t, lib) = company("ew-api-em5");
    let mut s = sample(Some(t));
    let (g1, item) = replace_psu_on_g1(&mut s, lib);
    let copy = copy_in(lib, item);
    let state = |s: &Session| {
        s.library_status()
            .into_iter()
            .find(|c| c.copy == copy)
            .map(|c| (c.state, c.devices))
            .unwrap()
    };
    assert_eq!(state(&s), (CopyState::Current, vec![g1]));
    assert_eq!(
        s.update_from_library(&[copy], &[]).unwrap_err(),
        ApiError::NothingToDo
    );
    // The library's next version: a description change.
    let mut next = serde_json::to_value(s.libraries().resolve(&lib_ref(lib, item)).unwrap()).unwrap();
    next["version"] = json!("1.0.1");
    next["description"] = json!("Power supply 1 AC / DC, 24 V, 20 A");
    s.libraries_mut()
        .write(lib, &[LibDocument::from_value(next).unwrap()])
        .unwrap();
    assert_eq!(
        state(&s).0,
        CopyState::UpdateAvailable {
            version: "1.0.1".into(),
            class: ChangeClass::Patch
        }
    );
    let plan = s.update_from_library(&[copy], &[]).unwrap();
    assert_eq!(plan.copies.len(), 1);
    let c = &plan.copies[0];
    assert_eq!(
        (c.from.as_str(), c.to.as_str(), c.class),
        ("1.0.0", "1.0.1", ChangeClass::Patch)
    );
    let members: Vec<&str> = c.fields.iter().map(|f| f.member.as_str()).collect();
    assert_eq!(members, ["description"]);
    assert_eq!(c.fields[0].new, Some(json!("Power supply 1 AC / DC, 24 V, 20 A")));
    assert_eq!(plan.devices, [g1]);
    assert!(!plan.representations.is_empty());
    assert!(
        plan.derived.is_empty(),
        "a description changes no tag and no cross-reference"
    );
    assert_eq!(plan.command.name, "library.update");
    // Bulk: refused without a preview, committed through one.
    assert!(matches!(
        s.execute(&plan.command),
        Err(CmdError::NeedsPreview { .. })
    ));
    commit(&mut s, &plan.command);
    let q = s.query();
    let held = q.parts().get(Id::from_uuid(copy)).unwrap();
    assert_eq!(
        (held.version.as_str(), held.item.description.as_neutral()),
        ("1.0.1", Some("Power supply 1 AC / DC, 24 V, 20 A"))
    );
    drop(q);
    assert_eq!(state(&s).0, CopyState::Current);
}

/// A coil voltage held in a copy's technical data and its coil (`fluid.coil`) alike, which the library's next version
/// holds in its coil alone: the update's lines say nothing of it, as its value stays.
#[test]
fn an_update_that_moves_a_coil_voltage_to_the_coil_says_nothing_of_it() {
    let (_root, t, lib) = company("ew-api-coil-moved");
    let mut s = sample(Some(t));
    let (_g1, item) = replace_psu_on_g1(&mut s, lib);
    let copy = copy_in(lib, item);
    let mut next = serde_json::to_value(s.libraries().resolve(&lib_ref(lib, item)).unwrap()).unwrap();
    let mut version = |v: &str, tech: Value| {
        next["version"] = json!(v);
        next["tech_data"] = tech;
        next["sections"] = json!({"fluid": {"coil": {"voltage": "24", "env": "dc"}}});
        s.libraries_mut()
            .write(lib, &[LibDocument::from_value(next.clone()).unwrap()])
            .unwrap();
        let plan = s.update_from_library(&[copy], &[]).unwrap();
        let lines: Vec<String> = plan.copies[0].summary.iter().map(ew_api::Text::english).collect();
        commit(&mut s, &plan.command);
        lines
    };
    version(
        "1.0.1",
        json!([{"key": "coil_voltage", "value": {"value": "24", "unit": "V"}}]),
    );
    let lines = version("1.0.2", json!([]));
    assert!(
        !lines.iter().any(|l| l.to_lowercase().contains("voltage")),
        "{lines:?}"
    );
}

/// The library's next version of EW-GEN-PSU-1 names a manufacturer the project does not hold. The plan's
/// `library.update` embeds it in the same command; the command without it is refused with the missing item listed.
#[test]
fn an_update_embeds_the_new_versions_missing_closure_or_is_refused() {
    let (_root, t, lib) = company("ew-api-em9");
    let mut s = sample(Some(t));
    let (_, item) = replace_psu_on_g1(&mut s, lib);
    let copy = copy_in(lib, item);
    // The next version names a new manufacturer of the library.
    let maker_item = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0640);
    let mut maker = sample_manufacturer_of("EW-GEN-PSU-1");
    maker["item_id"] = json!(maker_item.to_string());
    maker["key"] = json!("PowerCo");
    maker["name"] = json!("PowerCo");
    let mut next = serde_json::to_value(s.libraries().resolve(&lib_ref(lib, item)).unwrap()).unwrap();
    next["version"] = json!("1.1.0");
    next["manufacturer"]["item"] = json!(maker_item.to_string());
    s.libraries_mut()
        .write(
            lib,
            &[into_library(maker, lib), LibDocument::from_value(next).unwrap()],
        )
        .unwrap();
    let plan = s.update_from_library(&[copy], &[]).unwrap();
    let embed: Vec<(&str, &str)> = plan.command.params["embed"]
        .as_array()
        .expect("the closure the new version adds")
        .iter()
        .map(|d| (d["$k"].as_str().unwrap(), d["item_id"].as_str().unwrap()))
        .collect();
    let maker_text = maker_item.to_string();
    assert_eq!(embed, [("manufacturer", maker_text.as_str())]);
    // Without `embed`: refused, the missing item listed.
    let mut bare = plan.command.clone();
    bare.params.as_object_mut().unwrap().remove("embed");
    match s.preview(&bare).unwrap_err() {
        CmdError::Rejected { text, .. } => assert_eq!(
            text.english(),
            "no library holds what the new versions name: a manufacturer, named by EW-GEN-PSU-1 at version 1.1.0; make \
             it in Parts (New part… or New symbol), then try again"
        ),
        other => panic!("expected the missing closure refused, got {other:?}"),
    }
    // With it: one command, and the part names the embedded manufacturer.
    commit(&mut s, &plan.command);
    let q = s.query();
    let held = q.parts().get(Id::from_uuid(copy)).unwrap();
    assert_eq!(held.version.as_str(), "1.1.0");
    assert_eq!(
        ew_derive::manufacturer_name(&q, &held.item.manufacturer),
        "PowerCo"
    );
}

/// The held symbol copy with this key, as JSON.
fn held_symbol(s: &Session, key: &str) -> Value {
    let q = s.query();
    let doc = q
        .symbols()
        .iter()
        .find(|(_, c)| c.item.meta.key.as_ref().is_some_and(|k| k.as_str() == key))
        .map(|(_, c)| LibDocument::Symbol((*c).as_ref().clone()))
        .expect("a held symbol");
    serde_json::to_value(doc).unwrap()
}

/// A changed library document: version 9.0.0 and the hash of its item.
fn rehashed(mut v: Value) -> Value {
    v["version"] = json!("9.0.0");
    with_hash(v)
}

/// A symbol update that moves the anchor is minor and changes cross-reference texts, which the
/// preview lists; one that removes a connected CP is refused with the list.
#[test]
fn a_symbol_update_is_minor_with_a_moved_anchor_and_refused_without_a_connected_cp() {
    let mut s = sample(None);
    let old = held_symbol(&s, "ew.gen.ip@qet10");
    let mut moved = old.clone();
    moved["anchor"] = json!({"named": [80_000_000, 0]});
    let moved = rehashed(moved);
    let diff = ew_api::classify_update(
        &LibDocument::from_value(old.clone()).unwrap(),
        &LibDocument::from_value(moved.clone()).unwrap(),
    );
    assert_eq!(diff.class, ChangeClass::Minor);
    let cmd = AnyCommand {
        name: "library.update".into(),
        params: json!({"copies": [moved]}),
    };
    let preview = s.preview(&cmd).unwrap();
    let derived = s.derived_diff(&preview);
    assert!(
        !derived.xrefs.is_empty(),
        "the moved anchor moves the cross-referenced cells"
    );
    // A removed CP that is connected: refused, with the list.
    let mut cut = old.clone();
    cut["cps"] = json!([]);
    let cut = rehashed(cut);
    let diff = ew_api::classify_update(
        &LibDocument::from_value(old).unwrap(),
        &LibDocument::from_value(cut.clone()).unwrap(),
    );
    assert_eq!(diff.class, ChangeClass::Major);
    let e = s
        .preview(&AnyCommand {
            name: "library.update".into(),
            params: json!({"copies": [cut]}),
        })
        .unwrap_err();
    let CmdError::Rejected { text, .. } = &e else {
        panic!("{e:?}")
    };
    let reason = &text.english();
    // The attached records in words, a wire by its number, never by its ID; whole: the six outgoing marks of 101
    // (1L1, 1L2, 1L3, PE, 0V and 24V), each with its wire.
    // Each pin by its interruption point's name and printed designation, never by a raw member.
    let list = reason
        .strip_prefix("the update takes away pins that something is connected to; keep those pins in the part, or remove what is connected first: ")
        .unwrap_or_else(|| panic!("{reason}"));
    let pieces: Vec<&str> = list.split("; ").collect();
    assert_eq!(pieces.len(), 6, "{reason}");
    for name in ["1L1", "1L2", "1L3", "PE", "0V", "24V"] {
        assert!(
            pieces
                .iter()
                .any(|p| p.starts_with(&format!("interruption point {name}:"))),
            "{name}: {reason}"
        );
    }
    for piece in &pieces {
        assert!(
            piece.starts_with("interruption point ") && piece.contains(": wire 101."),
            "{piece}"
        );
        assert!(
            !piece.contains("fn_cp") && !piece.contains("without a device"),
            "{piece}"
        );
    }
}

/// A declared patch that removes a CP is classified major, whatever its version says.
#[test]
fn a_declared_patch_that_removes_a_cp_is_major() {
    let old = sample_part("EW-GEN-PSU-1");
    let mut new = old.clone();
    new["version"] = json!("1.0.1");
    new["cp_pattern"].as_array_mut().unwrap().pop();
    let diff = ew_api::classify_update(
        &LibDocument::from_value(old).unwrap(),
        &LibDocument::from_value(new).unwrap(),
    );
    assert_eq!(diff.class, ChangeClass::Major);
    let reasons: Vec<String> = diff.major_reasons.iter().map(ew_api::Text::english).collect();
    assert_eq!(reasons, ["CP 6 (-2) disappears"]);
}

/// The CP-map path of `library.update`: a part whose CP index changes designation is major, the connected CP needs a
/// mapping, and the mapping moves the connection endpoints.
#[test]
fn a_major_part_update_remaps_connections_through_the_cp_map() {
    // A medium definition at pin 3, "+1": it goes with the wires there, as the pin's potential does.
    let (project, mut records, lib) = common::sample_records();
    let g1 = {
        let s = sample(None);
        let (q, g1) = (s.query(), device(&s, "-101G1"));
        q.idx().functions_of_device(g1).min().expect("its function")
    };
    let medium = records.iter().find_map(|r| match r {
        ew_schema::Record::Medium(m) => Some(m.id),
        _ => None,
    });
    let def = Uuid::from_u128(0xdef);
    let line = json!({"$k": "medium_def", "id": def.to_string(), "at": {"cp": [g1, 3]}, "medium": medium});
    records.push(ew_schema::Record::from_value(line).expect("a definition"));
    let mut s = Session::from_records(project, records, lib, options(None)).unwrap();
    let old = sample_part("EW-GEN-PSU-1");
    let copy = held_copy("EW-GEN-PSU-1");
    // CPs 3 and 4 ("+1", "+2") swap names with 5 and 6 ("-1", "-2"): by designation, 3 → 5, 4 → 6, 5 → 3 and 6 → 4.
    let mut new = old.clone();
    let pattern = new["cp_pattern"].as_array_mut().unwrap();
    for cp in pattern.iter_mut() {
        let d = match cp["designation"].as_str().unwrap() {
            "+1" => "-1",
            "+2" => "-2",
            "-1" => "+1",
            "-2" => "+2",
            other => other,
        };
        cp["designation"] = json!(d);
    }
    let new = rehashed(new);
    let ends_at = |s: &Session, idx: u16| -> usize {
        let q = s.query();
        let g1 = device(s, "-101G1");
        let f = q
            .functions()
            .iter()
            .find(|(_, f)| f.device == Some(g1))
            .map(|(id, _)| id)
            .unwrap();
        q.connections()
            .iter()
            .filter(|(_, c)| {
                [&c.a, &c.b]
                    .iter()
                    .any(|e| matches!(e, ew_schema::Endpoint::Cp(g, i) if *g == f && *i == idx))
            })
            .count()
    };
    let before: Vec<usize> = (0..7).map(|i| ends_at(&s, i)).collect();
    commit(
        &mut s,
        &AnyCommand {
            name: "library.update".into(),
            params: json!({"copies": [new]}),
        },
    );
    let after: Vec<usize> = (0..7).map(|i| ends_at(&s, i)).collect();
    assert_eq!(
        after,
        [
            before[0], before[1], before[2], before[5], before[6], before[3], before[4]
        ]
    );
    let q = s.query();
    assert_eq!(q.parts().get(Id::from_uuid(copy)).unwrap().version, "9.0.0");
    let defs = q.table::<ew_schema::MediumDef>();
    let at = defs.get(Id::from_uuid(def)).map(|d| d.at.clone());
    assert_eq!(at, Some(ew_schema::Endpoint::Cp(g1, 5)), "\"+1\" is pin 5 now");
}

/// The sample with its supply held as before its pins had names of their own ("+", "+", "-", "-" at 0.1.3), and the
/// current supply as JSON: an older project that Update library brings to the current starter parts.
fn sample_with_the_old_supply() -> (Session, Value) {
    let (project, records, mut lib) = common::sample_records();
    let current = sample_part("EW-GEN-PSU-1");
    let mut old = current.clone();
    for cp in old["cp_pattern"].as_array_mut().unwrap() {
        let d = cp["designation"].as_str().unwrap();
        if let Some(sign) = ["+", "-"].into_iter().find(|s| d.starts_with(s)) {
            cp["designation"] = json!(sign);
        }
    }
    old["version"] = json!("0.1.3");
    let old = LibDocument::from_value(with_hash(old)).unwrap();
    for d in &mut lib {
        if matches!(d, LibDocument::Part(p) if p.item.part_number.as_str() == "EW-GEN-PSU-1") {
            *d = old.clone();
        }
    }
    (
        Session::from_records(project, records, lib, options(None)).unwrap(),
        current,
    )
}

/// What is attached at -101G1's pins: per pin index, the connections that end there and the names of the potentials
/// defined there.
fn attached_to_g1(s: &Session) -> Vec<(usize, Vec<String>)> {
    let q = s.query();
    let g1 = device(s, "-101G1");
    let f = q
        .functions()
        .iter()
        .find(|(_, f)| f.device == Some(g1))
        .map(|(id, _)| id)
        .unwrap();
    let at = |e: &ew_schema::Endpoint, idx: u16| matches!(e, ew_schema::Endpoint::Cp(g, i) if *g == f && *i == idx);
    (0..7)
        .map(|idx| {
            let wires = (q.connections().iter())
                .filter(|(_, c)| at(&c.a, idx) || at(&c.b, idx))
                .count();
            let potentials = (q.potential_defs().iter())
                .filter(|(_, p)| at(&p.at, idx))
                .map(|(_, p)| p.name.to_string())
                .collect();
            (wires, potentials)
        })
        .collect()
}

/// A project that holds the supply from before its pins were named "+1", "+2", "-1", "-2" takes the current supply
/// by Update library: the renamed pins are matched by their place among the pins (the other pins keep theirs), the
/// wires and the potentials 24V and 0V stay on them, and the outcome says which pins were taken so.
#[test]
fn an_update_takes_a_renamed_pin_by_its_place_and_keeps_its_wires() {
    let (mut s, current) = sample_with_the_old_supply();
    let before = attached_to_g1(&s);
    let names: Vec<&str> = before
        .iter()
        .flat_map(|(_, p)| p.iter().map(String::as_str))
        .collect();
    assert!(names.contains(&"24V") && names.contains(&"0V"), "{before:?}");
    let preview = s
        .preview(&AnyCommand {
            name: "library.update".into(),
            params: json!({"copies": [current]}),
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let notices: Vec<String> = preview
        .outcome()
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    assert_eq!(notices.len(), 2, "{notices:?}");
    for said in [
        "-101G1: ",
        "+ is now +1",
        "- is now -1",
        "(matched by their place among the pins)",
    ] {
        assert!(notices[0].contains(said), "{said}: {notices:?}");
    }
    // That what is connected stays connected is said once, after the devices.
    assert_eq!(notices[1], "What is connected to a renamed pin stays connected.");
    s.commit(preview).unwrap();
    assert_eq!(attached_to_g1(&s), before);
    let q = s.query();
    let held = q.parts().get(Id::from_uuid(held_copy("EW-GEN-PSU-1"))).unwrap();
    assert_eq!(held.version.as_str(), "0.1.4");
}

/// Update library's preview says each thing that changes once, in its part's lines, a pin by the name a person gave it:
/// the supply's renamed pins read "Pin + is named +1", never by their index, and not a second time as why the change
/// is major ("CP 3 changes its designation from + to +1").
#[test]
fn the_update_plan_names_each_pin_change_once_by_its_name() {
    let (s, current) = sample_with_the_old_supply();
    let doc = LibDocument::from_value(with_hash(current)).unwrap();
    let plan = s.update_from_documents(&[doc], &[]).unwrap();
    let copy = &plan.copies[0];
    assert!(copy.title.starts_with("EW-GEN-PSU-1"), "{}", copy.title);
    let lines: Vec<String> = copy.summary.iter().map(ew_api::Text::english).collect();
    assert!(lines.iter().any(|l| l == "Pin + is named +1"), "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|l| !l.contains("CP ") && !l.contains("Connection point")),
        "{lines:?}"
    );
}

/// Update library's preview says in words which pins of a function a newer definition joins inside, or joins no longer,
/// under the name of the function as its symbol is named: what is wired to them becomes one point.
#[test]
fn the_update_plan_says_which_pins_are_joined() {
    let (project, records, mut lib) = common::sample_records();
    let is_supply = |d: &&LibDocument| match d {
        LibDocument::Fndef(c) => {
            !c.item.internal.is_empty() && c.item.category.0.as_str() == "PowerSupplyAcDc"
        }
        _ => false,
    };
    let newest = lib
        .iter()
        .find(is_supply)
        .expect("the supply's definition")
        .clone();
    let without = |doc: &LibDocument, version: &str| {
        let mut v = serde_json::to_value(doc).expect("JSON");
        v.as_object_mut().expect("an object").remove("internal");
        v["version"] = serde_json::json!(version);
        LibDocument::from_value(with_hash(v)).expect("a definition")
    };
    let said = |lib: Vec<LibDocument>, to: LibDocument| {
        let s = common::session_of(project.clone(), records.clone(), lib);
        let plan = s.update_from_documents(&[to], &[]).expect("a plan");
        let copy = &plan.copies[0];
        let lines: Vec<String> = copy.summary.iter().map(ew_api::Text::english).collect();
        (copy.title.clone(), lines)
    };
    let (_, later) = said(lib.clone(), without(&newest, "0.2.0"));
    assert_eq!(
        later,
        [
            "The two pins + are no longer joined inside the device: what is wired to them is two points",
            "The two pins - are no longer joined inside the device: what is wired to them is two points",
        ]
    );
    for doc in &mut lib {
        if *doc == newest {
            *doc = without(&newest, "0.1.0");
        }
    }
    let (title, lines) = said(lib, newest);
    assert_eq!(
        lines,
        [
            "The two pins + are joined inside the device: what is wired to them is one point",
            "The two pins - are joined inside the device: what is wired to them is one point",
        ]
    );
    assert!(title.starts_with("Power supply"), "{title}");
}

/// Update library's preview says each member of a part that changes by one rule, in the window's language: a value by
/// its word in the part fields' declaration and its text as the Parts form shows it, a pin's value under the pin's name,
/// a technical value by its word, the members nothing declares counted in one line; never a member's name or its JSON.
#[test]
fn the_update_plan_says_each_changed_member_by_its_declared_word() {
    let s = common::sample();
    let q = s.query();
    let (copy, held) = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-TRM-1")
        .map(|(id, c)| (id, c.clone()))
        .expect("EW-GEN-TRM-1");
    drop(q);
    let mut doc = serde_json::to_value(&*held).expect("JSON");
    doc["$k"] = serde_json::json!("part");
    doc["version"] = serde_json::json!("0.1.5");
    doc["description"] =
        serde_json::json!({"en": "Feed-through terminal, grey", "nl": "Doorgangsklem, grijs"});
    doc["cp_pattern"][0]["csa_min"] = serde_json::json!("0.5");
    // A declared value, one the program knows that nothing declares, and one of the maker's own.
    doc["tech_data"] = serde_json::json!([
        {"key": "colour", "value": "BU"},
        {"key": "max_temp", "value": "T85"},
        {"key": "rated_voltage", "value": {"value": "800", "unit": "V"}}
    ]);
    // Where its data came from, which nobody reads, and a member the program does not know.
    doc["meta"]["sources"] = serde_json::json!(["ew.original", "maker"]);
    doc["acme.shelf"] = serde_json::json!("B4");
    let doc = LibDocument::from_value(with_hash(doc)).expect("a part document");
    let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
    let c = plan
        .copies
        .iter()
        .find(|c| c.copy == copy.as_uuid())
        .expect("its copy");
    let catalogue = ew_api::catalogue();
    let lines = |language: &str| -> Vec<String> {
        c.summary
            .iter()
            .map(|t| catalogue.text_or_english(t, language))
            .collect()
    };
    let (en, nl) = (lines("en-GB"), lines("nl-NL"));
    for want in [
        "Description: Feed-through terminal → Feed-through terminal, grey",
        "1 other value changes too",
    ] {
        assert!(en.iter().any(|l| l == want), "{want}: {en:#?}");
    }
    assert!(
        en.iter()
            .any(|l| l.starts_with("Pin 1, takes from: ") && l.ends_with(" → 0.5")),
        "{en:#?}"
    );
    assert!(en.iter().any(|l| l.ends_with(": GY → BU")), "{en:#?}");
    assert!(
        nl.iter().any(|l| l.starts_with("Beschrijving: "))
            && nl.iter().any(|l| l.starts_with("Aansluiting 1, neemt vanaf: ")),
        "{nl:#?}"
    );
    // A technical value by its name in each language, a key of the maker's own by the words it is made of.
    assert!(en.iter().any(|l| l.starts_with("Rated voltage: ")), "{en:#?}");
    assert!(nl.iter().any(|l| l.starts_with("Nominale spanning: ")), "{nl:#?}");
    assert!(en.iter().any(|l| l.starts_with("Max temp: ")), "{en:#?}");
    for l in &en {
        assert!(
            !l.contains('{') && !l.contains('[') && !l.contains("Cp pattern") && !l.contains("Tech data"),
            "{l}"
        );
    }
}

/// A pin of a part is its index, whatever it is named (doc 14 §5.2.3 rule 10): a supply whose pins were renamed while two
/// others changed places keeps every wire; one that lost a pin is refused, naming that pin and its wire, not the
/// renamed ones.
#[test]
fn an_update_refuses_the_pin_that_goes_and_not_a_renamed_one() {
    let (mut s, current) = sample_with_the_old_supply();
    let lost = {
        let mut v = current.clone();
        v["cp_pattern"].as_array_mut().unwrap().pop();
        v
    };
    let reordered = {
        let mut v = current.clone();
        let pattern = v["cp_pattern"].as_array_mut().unwrap();
        let (n, pe) = (
            pattern[1]["designation"].clone(),
            pattern[2]["designation"].clone(),
        );
        pattern[1]["designation"] = pe;
        pattern[2]["designation"] = n;
        v
    };
    let mut preview = |new: Value| {
        s.preview(&AnyCommand {
            name: "library.update".into(),
            params: json!({"copies": [rehashed(new)]}),
        })
    };
    preview(reordered).expect("every pin is there");
    let e = preview(lost).unwrap_err();
    let CmdError::Rejected { text, .. } = &e else {
        panic!("{e:?}")
    };
    let reason = text.english();
    assert!(reason.contains("-101G1:-: wire 101."), "{reason}");
    assert!(!reason.contains("-101G1:+"), "{reason}");
}

/// `library.update`'s other refusals: a copy the project does not hold, a downgrade, a mapping for no copy.
#[test]
fn library_update_refuses_what_it_cannot_update() {
    let (_root, t, lib) = company("ew-api-update-refusals");
    let mut s = sample(Some(t));
    let not_held = serde_json::to_value(s.libraries().resolve(&lib_ref(lib, MCB_C16)).unwrap()).unwrap();
    let run = |s: &mut Session, params: Value| {
        invalid_path(
            s.preview(&AnyCommand {
                name: "library.update".into(),
                params,
            })
            .unwrap_err(),
        )
    };
    let (p, m) = run(&mut s, json!({"copies": [not_held]}));
    assert_eq!(p, "/copies/0");
    assert_eq!(
        m,
        format!(
            "the project holds no copy of {} at version {}; embed it first (library.embed or part.assign)",
            not_held["part_number"].as_str().unwrap(),
            not_held["version"].as_str().unwrap()
        )
    );
    // A manufacturer by its name and key, never "a manufacturer".
    let maker_item = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_1524);
    let mut maker = sample_manufacturer_of("EW-GEN-PSU-1");
    maker["item_id"] = json!(maker_item.to_string());
    maker["key"] = json!("PWC");
    maker["name"] = json!("PowerCo");
    s.libraries_mut().write(lib, &[into_library(maker, lib)]).unwrap();
    let maker = serde_json::to_value(s.libraries().resolve(&lib_ref(lib, maker_item)).unwrap()).unwrap();
    let (p, m) = run(&mut s, json!({"copies": [maker]}));
    assert_eq!(p, "/copies/0");
    assert_eq!(
        m,
        "the project holds no copy of manufacturer PowerCo (PWC) at version 1.0.0; embed it first (library.embed \
         or part.assign)"
    );
    // A symbol by its name, a PLC profile by its label.
    let symbol_item = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_1525);
    let mut symbol = held_symbol(&s, "ew.gen.ip@qet10");
    symbol["item_id"] = json!(symbol_item.to_string());
    symbol["name"] = json!({"en": "Cabinet light"});
    // Version 1: `lib_ref` asks for `^1`.
    symbol["version"] = json!("1.0.0");
    s.libraries_mut()
        .write(lib, &[into_library(symbol, lib)])
        .unwrap();
    let symbol = serde_json::to_value(s.libraries().resolve(&lib_ref(lib, symbol_item)).unwrap()).unwrap();
    // The registry resolves no PLC profile: the profile's copy is made here, its ID and hash as a copy's.
    let profile_item = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_1526);
    let mut profile: Value =
        serde_json::from_str(include_str!("../../../../content/plc-profiles/iec-61131-3.json"))
            .expect("the IEC profile");
    profile["library_id"] = json!(lib.to_string());
    profile["item_id"] = json!(profile_item.to_string());
    profile["id"] = json!(copy_in(lib, profile_item).to_string());
    let profile = with_hash(profile);
    for (doc, want) in [
        (
            symbol,
            "the project holds no copy of symbol Cabinet light at version 1.0.0; embed it first (library.embed or \
             part.assign)",
        ),
        (
            profile,
            "the project holds no copy of PLC profile IEC 61131-3 at version 0.1.0; embed it first (library.embed \
             or part.assign)",
        ),
    ] {
        let (p, m) = run(&mut s, json!({"copies": [doc]}));
        assert_eq!((p.as_str(), m.as_str()), ("/copies/0", want));
    }
    let mut lower = sample_part("EW-GEN-PSU-1");
    lower["description"] = json!("older");
    lower["version"] = json!("0.0.1");

    let lower = with_hash(lower);
    let (p, m) = run(&mut s, json!({"copies": [lower]}));
    assert_eq!(p, "/copies/0/version");
    assert!(m.contains("downgrade"), "{m}");
    let (p, _) = run(
        &mut s,
        json!({"copies": [rehashed(sample_part("EW-GEN-PSU-1"))], "cp_maps": [{"copy": Uuid::from_u128(1).to_string(), "map": []}]}),
    );
    assert_eq!(p, "/cp_maps/0/copy");
    let (p, _) = run(
        &mut s,
        json!({"copies": [rehashed(sample_part("EW-GEN-PSU-1"))], "cp_maps": [{"copy": held_copy("EW-GEN-PSU-1").to_string(), "map": [[9, 0]]}]}),
    );
    assert_eq!(p, "/cp_maps/0/map/0/0");
}

/// Deprecating EW-GEN-MCB-4 with a successor; the sample still opens unchanged with the library, and
/// `library_status` offers the successor for -101F1 once it holds the library's copy.
#[test]
fn a_deprecated_part_offers_its_successor() {
    let (_root, t, lib) = company("ew-api-em8");
    let item = item_of("EW-GEN-MCB-4");
    {
        let mut reg = Registry::open(&t).unwrap();
        let mut v = serde_json::to_value(reg.resolve(&lib_ref(lib, item)).unwrap()).unwrap();
        v["version"] = json!("1.1.0");
        v["meta"]["status"] = json!({"deprecated": {"successor": lib_ref(lib, MCB_C16)}});
        reg.write(lib, &[LibDocument::from_value(v).unwrap()]).unwrap();
    }
    // The sample opens as it does without libraries: every page the same.
    let plain = sample(None);
    let mut s = sample(Some(t));
    let pages = |s: &Session| {
        let q = s.query();
        q.get::<PageOrder>(())
            .entries
            .iter()
            .map(|e| page_view(&q, e))
            .collect::<Vec<_>>()
    };
    assert!(pages(&s) == pages(&plain));
    // -101F1 takes the library's copy (at version 1.0.0 here, the version the project had embedded before).
    let f1 = device(&s, "-101F1");
    let mut v = sample_part("EW-GEN-MCB-4");
    v["library_id"] = json!(lib.to_string());
    v["id"] = json!(copy_in(lib, item).to_string());
    v["manufacturer"]["library"] = json!(lib.to_string());
    v["manufacturer"]["version_req"] = json!("^1");
    let v = with_hash(v);
    let maker = serde_json::to_value(s.libraries().closure(&lib_ref(lib, item)).unwrap()[1].clone()).unwrap();
    s.execute(&AnyCommand {
        name: "part.assign".into(),
        params: json!({"devices": [f1.as_uuid().to_string()], "part": copy_in(lib, item).to_string(),
            "copies": [v, maker], "mode": "replace", "from": held_copy("EW-GEN-MCB-4").to_string()}),
    })
    .unwrap();
    let status = s.library_status();
    let mcb = status.iter().find(|c| c.copy == copy_in(lib, item)).unwrap();
    assert_eq!(mcb.devices, [f1]);
    assert_eq!(
        mcb.state,
        CopyState::Deprecated {
            successor: Some(lib_ref(lib, MCB_C16))
        }
    );
    // The successor resolves and can replace it on -101F1.
    let cmd = s
        .assign_part(
            &[f1.as_uuid()],
            &lib_ref(lib, MCB_C16),
            AssignMode::Replace {
                from: copy_in(lib, item),
                added: None,
            },
            Dec3::ONE,
        )
        .unwrap();
    s.execute(&cmd).unwrap();
    assert_eq!(part_uses(&s, f1), [copy_in(lib, MCB_C16)]);
}

/// The symbols of the sample that took the `plc_address` slot after 0.1.0, by key.
const PRE_FT698: [&str; 3] = [
    "ew.iec.lamp@qet10",
    "ew.iec.position-switch-no@qet10",
    "ew.iso.valve-5-2-sol-spring@qet10",
];

/// A 0.2.0 starter symbol as its 0.1.0 predecessor: the appended `plc_address` slot (and a function-text slot appended
/// after it) and its arrangement entries removed, the version and the hash of the item put back. The 5/2 valve's 0.3.0 also loses its
/// function-text fallback and names its FnDef's 0.1 again.
fn before_ft698(doc: &LibDocument) -> LibDocument {
    let mut v = serde_json::to_value(doc).unwrap();
    // The Dutch name came later still.
    v["name"].as_object_mut().unwrap().remove("nl");
    if v["fndef"]["version_req"] == json!("^0.2") {
        v["fndef"]["version_req"] = json!("^0.1");
    }
    for slot in v["text_slots"].as_array_mut().unwrap() {
        slot.as_object_mut().unwrap().remove("fallback");
    }
    // The function-text slot appended later still (FT-2209) and the solenoid valve's cross-reference slot appended
    // after it (doc 11 §3.1) go first.
    let mut dropped = Vec::new();
    let slots = v["text_slots"].as_array_mut().unwrap();
    while slots
        .last()
        .is_some_and(|s| s["kind"] == json!("function_text") || s["kind"] == json!("xref"))
    {
        slots.pop();
        dropped.push(json!(slots.len()));
    }
    let last = slots.pop().unwrap();
    assert_eq!(last["kind"], json!("plc_address"), "the appended slot");
    dropped.push(json!(slots.len()));
    for a in v["arrangements"].as_array_mut().unwrap() {
        a["slots"]
            .as_array_mut()
            .unwrap()
            .retain(|i| !dropped.contains(i));
    }
    v["version"] = json!("0.1.0");
    LibDocument::from_value(with_hash(v)).unwrap()
}

/// The key of a symbol document.
fn symbol_key(d: &LibDocument) -> Option<String> {
    match d {
        LibDocument::Symbol(c) => c.item.meta.key.as_ref().map(|k| k.as_str().to_owned()),
        _ => None,
    }
}

/// The product path of a symbol change: over the sample as an older project held it (its lamp, position switch and
/// 5/2 valve at 0.1.0, rebuilt from the new copies), the library status offers exactly those three copies an update, a
/// minor one to the starter's 0.2.x (the 5/2 valve a major one to its shipped version, which names the FnDef's 0.2); "update
/// from library" updates them in one command, after which the held copies equal the sample's own, no copy has an
/// update left and the valve -201K1-Q1 prints its channel address Q0.0.
#[test]
fn update_from_library_brings_older_symbols_to_the_plc_address_slot() {
    let (project, records, mut lib) = common::sample_records();
    let mut current = Vec::new();
    for doc in &mut lib {
        let Some(key) = symbol_key(doc).filter(|k| PRE_FT698.contains(&k.as_str())) else {
            continue;
        };
        current.push(doc.clone());
        let before = before_ft698(doc);
        // The 5/2 valve was redrawn on the 12 mm module since (0.4.0), and the lamp's and the switch's texts moved
        // to the drafting design's first places (06a §5.2): taking the later members off the shipped drawings no longer
        // gives their published 0.1.0; each rebuilt copy still names 0.1.0, which is what the update reads.
        assert!(
            matches!(&before, LibDocument::Symbol(c) if c.version == "0.1.0"),
            "{key}"
        );
        *doc = before;
    }
    assert_eq!(current.len(), PRE_FT698.len());
    let mut s = Session::from_records(project, records, lib, options(None)).unwrap();
    let copies: Vec<Uuid> = current
        .iter()
        .map(|d| match d {
            LibDocument::Symbol(c) => c.id.as_uuid(),
            _ => unreachable!("symbols only"),
        })
        .collect();
    let valve = device(&s, "-201K1-Q1");
    assert!(!slot_texts(&s, valve).iter().any(|t| t == "Q0.0"));
    // Each update is to the shipped version; the 5/2 valve's is the major one past its redrawing (0.4.0).
    let target = |copy: Uuid| {
        let doc = current
            .iter()
            .find(|d| matches!(d, LibDocument::Symbol(c) if c.id.as_uuid() == copy));
        let version = match doc {
            Some(LibDocument::Symbol(c)) => c.version.to_string(),
            _ => String::new(),
        };
        let valve = doc.and_then(symbol_key).as_deref() == Some("ew.iso.valve-5-2-sol-spring@qet10");
        let class = if valve {
            ChangeClass::Major
        } else {
            ChangeClass::Minor
        };
        (version, class)
    };
    for c in s.library_status() {
        if copies.contains(&c.copy) {
            let (version, class) = target(c.copy);
            assert_eq!(
                c.state,
                CopyState::UpdateAvailable { class, version },
                "{}",
                c.copy
            );
        } else {
            assert!(!matches!(c.state, CopyState::UpdateAvailable { .. }), "{c:?}");
        }
    }
    let plan = s.update_from_library(&copies, &[]).unwrap();
    let mut planned: Vec<(Uuid, &str, String, ChangeClass)> = plan
        .copies
        .iter()
        .map(|c| (c.copy, c.from.as_str(), c.to.clone(), c.class))
        .collect();
    planned.sort_by_key(|p| p.0);
    let mut expected: Vec<(Uuid, &str, String, ChangeClass)> = copies
        .iter()
        .map(|c| (*c, "0.1.0", target(*c).0, target(*c).1))
        .collect();
    expected.sort_by_key(|p| p.0);
    assert_eq!(planned, expected);
    commit(&mut s, &plan.command);
    for doc in &current {
        let key = symbol_key(doc).unwrap();
        assert_eq!(held_symbol(&s, &key), serde_json::to_value(doc).unwrap(), "{key}");
    }
    assert!(
        s.library_status()
            .iter()
            .all(|c| !matches!(c.state, CopyState::UpdateAvailable { .. }))
    );
    assert!(slot_texts(&s, valve).iter().any(|t| t == "Q0.0"));
}

/// A damaged library copy a device names is named by its part's words, as the installed
/// library gives them, never by its file: the part number and the library's name.
#[test]
fn a_damaged_copy_is_named_by_its_installed_part() {
    let (root, t, lib) = company("ew-api-damaged-named");
    let mut s = sample(Some(t.clone()));
    let (_, item) = replace_psu_on_g1(&mut s, lib);
    let dir = root.0.join("project");
    s.create(&dir, ew_api::StoreOptions::new("0.0.0-test")).unwrap();
    s.close();
    let copy = copy_in(lib, item);
    std::fs::write(
        dir.join("lib/parts").join(format!("{copy}.json")),
        "{\"$k\": \"part\",\n",
    )
    .unwrap();
    let (s, _) = Session::open(
        &dir,
        ew_api::StoreOptions::new("0.0.0-test"),
        options(Some(t)),
        ew_api::Recovery::Keep,
    )
    .unwrap();
    let damaged = s.damaged_copy().expect("a damaged copy");
    // The copy and the record that names it in words, whole; a record names it, so a Save As is refused.
    assert_eq!(
        damaged.words.english(),
        "the library copy of part EW-GEN-PSU-1 named by -101G1"
    );
    assert!(!damaged.left_out);
    assert_eq!(
        (damaged.device, damaged.part),
        (
            Some("-101G1".to_owned()),
            Some(("EW-GEN-PSU-1".to_owned(), "Acme".to_owned()))
        )
    );
}

/// A newer version of a part copy that adds a PLC section reaches the devices that use it through
/// `library.update` (the copy keeps its ID): N0 gives -102G1 the `plc_module` aspect and N1 its channels in the same
/// step.
#[test]
fn an_update_that_adds_a_plc_section_makes_the_device_a_module() {
    let mut s = sample(None);
    let g1 = device(&s, "-101G1");
    let mut newer = sample_part("EW-GEN-PSU-1");
    newer["sections"]["plc"] = json!({
        "role": "module",
        "io": [{"dir": "in", "bits": 8}],
        "channels": {"count": 2, "kind": "di"},
    });
    let newer = rehashed(newer);
    commit(
        &mut s,
        &AnyCommand {
            name: "library.update".into(),
            params: json!({"copies": [newer]}),
        },
    );
    let q = s.query();
    assert!(
        q.devices()
            .get(g1)
            .and_then(|d| d.aspects.plc_module.clone())
            .is_some()
    );
    let channels = q
        .table::<ew_schema::Channel>()
        .iter()
        .filter(|(_, c)| c.module == g1)
        .count();
    assert_eq!(channels, 2);
}

/// FT-2368: Update library's refusal for a removed connected pin speaks in window words (no `cp_maps`) in English
/// and Dutch, and names each wire once even when the update carries both the symbol and its FnDef (and when multiple
/// copies affect the same function CP).
#[test]
fn update_refusal_for_removed_pin_speaks_window_words_and_names_each_wire_once() {
    let mut s = sample(None);
    let sym = held_symbol(&s, "ew.gen.ip@qet10");
    let fndef_ref = &sym["fndef"];
    let fndef_id = v5::lib_copy_id::<ew_schema::FnDef>(
        fndef_ref["library"].as_str().unwrap().parse().unwrap(),
        fndef_ref["item"].as_str().unwrap().parse().unwrap(),
    );
    let fndef = s
        .query()
        .table::<ew_schema::LibCopy<ew_schema::FnDef>>()
        .get(fndef_id)
        .map(|c| serde_json::to_value(LibDocument::Fndef((*c).as_ref().clone())).unwrap())
        .expect("IP FnDef copy");

    let mut cut_sym = sym;
    cut_sym["cps"] = json!([]);
    let cut_sym = rehashed(cut_sym);

    let mut cut_fndef = fndef;
    cut_fndef["cps"] = json!([]);
    let cut_fndef = rehashed(cut_fndef);

    let err = s
        .preview(&AnyCommand {
            name: "library.update".into(),
            params: json!({"copies": [cut_sym, cut_fndef]}),
        })
        .expect_err("removing connected pin is refused");
    let CmdError::Rejected { text, .. } = err else {
        panic!("expected Rejected, got {err:?}");
    };
    let en = ew_api::catalogue().text_or_english(&text, "en-GB");
    let nl = ew_api::catalogue().text_or_english(&text, "nl-NL");
    assert!(!en.contains("cp_maps"), "{en}");
    assert!(!nl.contains("cp_maps"), "{nl}");
    let en_list = en
        .strip_prefix(
            "the update takes away pins that something is connected to; keep those pins in the part, or remove what is connected first: ",
        )
        .unwrap_or_else(|| panic!("{en}"));
    assert!(
        nl.starts_with(
            "de bijwerking neemt pennen weg waarop iets is aangesloten; houd die pennen in het artikel, of verwijder eerst wat erop is aangesloten: "
        ),
        "{nl}"
    );
    let items: Vec<&str> = en_list.split("; ").collect();
    let unique: std::collections::BTreeSet<&str> = items.iter().copied().collect();
    assert!(!items.is_empty(), "{en}");
    assert_eq!(items.len(), unique.len(), "duplicate entries in {en}");
}
