// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `part.edit_copy` at the command layer, in place, with each refusal at its pointer; and `copies` on `fields.set` and
//! `fields.set_many`.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{EditPartCopy, KindName, SetManyFields};
use ew_commands::{CmdError, Engine, Origin};
use ew_format::library_copy_hash;
use ew_ids::{Id, v5};
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{LibCopy, LibDocument, Manufacturer, Part, Sha256};
use serde_json::{Value, json};

/// The project ID of the mini project.
fn project_uuid() -> ew_ids::Uuid {
    project().id.as_uuid()
}

/// A library of the copies these tests embed (not the project's).
const LIB_Q: u128 = 0xc000;
const ITEM_Q: u128 = 0xc001;
const ITEM_MFR_Q: u128 = 0xc002;
/// The item of the project-local copy.
const ITEM_LOCAL: u128 = 0xc010;

fn with_hash<T: Clone>(mut copy: LibCopy<T>, wrap: fn(LibCopy<T>) -> LibDocument) -> LibCopy<T> {
    let hash = library_copy_hash(&wrap(copy.clone())).expect("a hash");
    copy.sha256 = Sha256(hash);
    copy
}

/// A part copy of library `library`, item `item`, with its copy identity and true hash.
fn part_copy(library: ew_ids::Uuid, item: ew_ids::Uuid, number: &str) -> LibCopy<Part> {
    let mut c = part(v5::lib_copy_id(library, item), number);
    c.library_id = Id::from_uuid(library);
    c.item_id = Id::from_uuid(item);
    with_hash(c, LibDocument::Part)
}

/// The project-local part copy of the in-place tests.
fn local_copy() -> LibCopy<Part> {
    part_copy(project_uuid(), uuid(ITEM_LOCAL), "LOCAL-1")
}

/// A manufacturer document of [`LIB_Q`] in the `lib/` JSON form.
fn manufacturer_doc() -> (Id<Manufacturer>, Value) {
    let id: Id<Manufacturer> = v5::lib_copy_id(uuid(LIB_Q), uuid(ITEM_MFR_Q));
    let doc = LibDocument::from_value(json!({
        "$k": "manufacturer", "id": id.to_string(), "library_id": uuid(LIB_Q).to_string(),
        "item_id": uuid(ITEM_MFR_Q).to_string(), "version": "1.0.0",
        "sha256": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
        "key": "QX", "name": "Q Electric",
    }))
    .expect("a manufacturer");
    let LibDocument::Manufacturer(c) = doc else {
        unreachable!()
    };
    let c = with_hash(c, LibDocument::Manufacturer);
    (id, serde_json::to_value(LibDocument::Manufacturer(c)).unwrap())
}

/// The mini model with the project-local copy added.
fn model() -> Model {
    let (p, r, _) = mini_project_parts();
    let mut lib = library();
    lib.push(LibDocument::Part(local_copy()));
    Model::from_records(p, r, lib).expect("valid")
}

fn copy_of(e: &Engine, id: Id<Part>) -> Option<LibCopy<Part>> {
    e.model().table::<LibCopy<Part>>().get(&id).map(|c| (**c).clone())
}

/// The edited item of `copy` with `description`.
fn described(copy: &LibCopy<Part>, description: &str) -> Value {
    let mut v = serde_json::to_value(&copy.item).unwrap();
    v["description"] = json!(description);
    v
}

fn edit(copy: Id<Part>, part: Value) -> EditPartCopy {
    EditPartCopy {
        copy,
        part,
        copies: Vec::new(),
        redraw: Vec::new(),
    }
}

fn run(e: &mut Engine, cmd: &EditPartCopy) -> Result<ew_commands::Receipt, CmdError> {
    let preview = e.preview(cmd)?;
    e.commit(preview)
}

fn pointer(err: CmdError) -> String {
    match err {
        CmdError::InvalidParams { command, path, .. } => {
            assert_eq!(command, "part.edit_copy");
            path
        }
        other => panic!("expected InvalidParams, got {other:?}"),
    }
}

/// PS6's command half: a project-local copy is rewritten in place (same IDs, its version one patch higher, the hash of the new item);
/// undo restores the records byte for byte. `part.edit_copy` is Bulk: it runs only through a preview.
#[test]
fn a_project_local_copy_is_edited_in_place() {
    let mut e = engine(model());
    let before = lines(e.model());
    let c = local_copy();
    let err = e.execute(&edit(c.id, described(&c, "Changed"))).unwrap_err();
    assert!(matches!(err, CmdError::NeedsPreview { .. }), "{err:?}");
    let receipt = run(&mut e, &edit(c.id, described(&c, "MCB 1P+N C4"))).expect("in place");
    assert_eq!(
        receipt.outcome.primary,
        Some((ew_schema::Kind::Part, c.id.cast()))
    );
    let after = copy_of(&e, c.id).expect("same copy");
    assert_eq!(
        (after.library_id, after.item_id, after.version.as_str()),
        (c.library_id, c.item_id, "1.0.1")
    );
    assert_eq!(after.item.description.as_neutral(), Some("MCB 1P+N C4"));
    assert_eq!(
        Some(after.sha256.0),
        library_copy_hash(&LibDocument::Part(after.clone())),
        "EW-CORE-014: the hash of the new item"
    );
    e.undo(&Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
}

/// PS7's command half (R7): a library's copy is corrected in place too: the same copy of the same library and item, its
/// version one patch higher, no `meta.source.fork_of`, and the use that named it names it still; a version that has no
/// next patch stays.
#[test]
fn a_librarys_copy_is_corrected_in_place() {
    let mut e = engine(model());
    let held = copy_of(&e, PART_MCB).expect("held");
    let copies = |e: &Engine| ew_derive::Q::new(e.model()).parts().iter().count();
    let before = copies(&e);
    for (description, version) in [("MCB 1P+N C4", "1.0.1"), ("MCB 1P+N C6", "1.0.2")] {
        run(&mut e, &edit(PART_MCB, described(&held, description))).expect("in place");
        let after = copy_of(&e, PART_MCB).expect("the same copy");
        assert_eq!(
            (after.library_id, after.item_id, after.version.as_str()),
            (held.library_id, held.item_id, version)
        );
        assert_eq!(after.item.description.as_neutral(), Some(description));
        assert_eq!(after.item.meta, held.item.meta);
    }
    assert_eq!(copies(&e), before, "no second copy");
    let q = ew_derive::Q::new(e.model());
    let breaker = q.devices().get(DEV_101F1).expect("held");
    assert_eq!(breaker.parts[0].part.copy, PART_MCB);
    let mut odd = local_copy();
    odd.version = "new".into();
    let (p, records, _) = mini_project_parts();
    let mut lib = library();
    lib.push(LibDocument::Part(odd.clone()));
    let mut e = engine(Model::from_records(p, records, lib).expect("valid"));
    run(&mut e, &edit(odd.id, described(&odd, "x"))).expect("in place");
    assert_eq!(copy_of(&e, odd.id).expect("held").version, odd.version);
}

/// The refusals, each at its pointer, and the unchanged item refused as a whole.
#[test]
fn every_refusal_has_its_pointer() {
    let mut e = engine(model());
    let local = local_copy();
    let item = || serde_json::to_value(&local.item).unwrap();
    let with = |k: &str, v: Value| {
        let mut p = item();
        p[k] = v;
        p
    };
    let cases: Vec<(EditPartCopy, &str)> = vec![
        (edit(id(0xdead), item()), "/copy"),
        (edit(local.id, json!("a part")), "/part"),
        (
            edit(local.id, with("manufacturer", Value::Null)),
            "/part/manufacturer",
        ),
        (
            edit(local.id, with("part_number", json!("  "))),
            "/part/part_number",
        ),
        (edit(local.id, with("unit", json!("pcs"))), "/part/unit"),
        (
            edit(
                local.id,
                with(
                    "tech_data",
                    json!([{"key": "in", "value": "C"}, {"key": "in", "value": "B"}]),
                ),
            ),
            "/part/tech_data/1",
        ),
        (
            edit(
                local.id,
                with(
                    "manufacturer",
                    json!({"library": uuid(LIB_Q).to_string(),
                    "item": uuid(ITEM_MFR_Q).to_string(), "version_req": "*"}),
                ),
            ),
            "/part/manufacturer",
        ),
    ];
    for (cmd, at) in cases {
        let err = e.preview(&cmd).map(|_| ()).unwrap_err();
        assert_eq!(pointer(err), at, "{cmd:?}");
    }
    // Any member of a part changes: a project-local copy takes a new CP pattern, new mechanical data and
    // new free properties, and a library's copy new mechanical data (no list of members is fixed).
    let pins = edit(
        local.id,
        with("cp_pattern", json!([{"idx": 1, "designation": "1"}])),
    );
    assert!(e.preview(&pins).is_ok(), "a local copy's pins change");
    let mech = edit(
        local.id,
        with("mech", json!({"width": 1_000_000, "height": 1_000_000})),
    );
    assert!(e.preview(&mech).is_ok(), "a local copy's size changes");
    let props = edit(
        local.id,
        with("free_props", json!([{"key": "colour", "value": "grey"}])),
    );
    assert!(e.preview(&props).is_ok(), "a local copy's free properties change");
    let mut mcb = serde_json::to_value(&copy_of(&e, PART_MCB).unwrap().item).unwrap();
    mcb["mech"] = json!({"width": 18_000_000, "height": 90_000_000});
    assert!(
        e.preview(&edit(PART_MCB, mcb)).is_ok(),
        "a library's copy takes a new size"
    );
    // A document of `copies` that does not read as a library document.
    let mut bad_copies = edit(local.id, described(&local, "x"));
    bad_copies.copies = vec![json!({"$k": "part"})];
    assert_eq!(
        pointer(e.preview(&bad_copies).map(|_| ()).unwrap_err()),
        "/copies/0"
    );
    // The unchanged item is refused as a whole.
    match e.preview(&edit(local.id, item())).map(|_| ()).unwrap_err() {
        CmdError::Rejected { text, .. } => assert!(
            text.english().contains("unchanged"),
            "{text}",
            text = text.english()
        ),
        other => panic!("{other:?}"),
    }
    // A manufacturer the project lacks is accepted when `copies` carries it.
    let (mfr, doc) = manufacturer_doc();
    let mut ok = edit(
        local.id,
        with(
            "manufacturer",
            json!({"library": uuid(LIB_Q).to_string(),
            "item": uuid(ITEM_MFR_Q).to_string(), "version_req": "*"}),
        ),
    );
    ok.copies = vec![doc];
    run(&mut e, &ok).expect("with the manufacturer embedded");
    assert!(e.model().table::<LibCopy<Manufacturer>>().get(&mfr).is_some());
}

/// A part kept in the project is written with a web address the program takes and no other, refused at its place
/// with the sentence the library's way in has.
#[test]
fn a_web_address_the_program_does_not_take_is_refused_at_its_place() {
    let mut e = engine(model());
    let c = local_copy();
    let with = |url: &str| {
        let mut p = serde_json::to_value(&c.item).unwrap();
        p["documents"] = json!([
            {"title": "Datasheet", "url": "https://example.invalid/d.pdf"},
            {"title": "Manual", "url": url},
        ]);
        p
    };
    for bad in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        r"\\server\share\doc.pdf",
        r"https://example.invalid\x",
    ] {
        match e.preview(&edit(c.id, with(bad))).map(|_| ()).unwrap_err() {
            CmdError::InvalidParams {
                command, path, text, ..
            } => {
                assert_eq!(command, "part.edit_copy");
                assert_eq!(path, "/part/documents/1/url", "{bad}");
                assert_eq!(text.english(), "a web address starts with http:// or https://");
            }
            other => panic!("{bad}: {other:?}"),
        }
    }
    run(&mut e, &edit(c.id, with("https://example.invalid/m.pdf"))).expect("a web address is taken");
}

/// The technical data are put into key order, so a caller may list them in any order.
#[test]
fn technical_data_are_sorted() {
    let mut e = engine(model());
    let local = local_copy();
    let mut p = serde_json::to_value(&local.item).unwrap();
    p["tech_data"] = json!([{"key": "rated_current", "value": {"value": "4", "unit": "A"}},
                            {"key": "characteristic", "value": "C"}]);
    run(&mut e, &edit(local.id, p)).expect("unsorted input");
    let keys: Vec<String> = copy_of(&e, local.id)
        .unwrap()
        .item
        .tech_data
        .iter()
        .map(|t| t.key.as_str().to_owned())
        .collect();
    assert_eq!(keys, ["characteristic", "rated_current"]);
}

/// PS4's command half: `fields.set` with `copies` embeds the closure in the same transaction (one undo step),
/// reuses a held copy of the same hash, and refuses another version at `/copies/<i>`; `fields.set_many` likewise,
/// and refuses `copies` on an entry.
#[test]
fn fields_set_embeds_its_copies() {
    let mut e = engine(model());
    let before = lines(e.model());
    let q = part_copy(uuid(LIB_Q), uuid(ITEM_Q), "FX-BRG-1");
    let doc = serde_json::to_value(LibDocument::Part(q.clone())).unwrap();
    let mut cmd = set_fields(
        KindName::Connection,
        CON_W11A.cast(),
        "overrides.wire_part",
        json!({"copy": q.id.to_string()}),
    );
    // Without the copy the link dangles.
    assert!(e.execute(&cmd).is_err());
    cmd.copies = vec![doc.clone()];
    e.execute(&cmd).expect("embedded and set");
    assert_eq!(copy_of(&e, q.id), Some(q.clone()));
    // The same document again is reused.
    let mut again = set_fields(
        KindName::Connection,
        CON_W11B.cast(),
        "overrides.wire_part",
        json!({"copy": q.id.to_string()}),
    );
    again.copies = vec![doc.clone()];
    e.execute(&again).expect("reused");
    // Another version (another hash) is refused at /copies/0.
    let mut v2 = q.clone();
    v2.version = "1.1.0".into();
    v2.item.description = ew_mltext::MlText::neutral("changed");
    let v2 = with_hash(v2, LibDocument::Part);
    let mut other = set_fields(
        KindName::Connection,
        CON_W22.cast(),
        "overrides.wire_part",
        json!({"copy": q.id.to_string()}),
    );
    other.copies = vec![serde_json::to_value(LibDocument::Part(v2)).unwrap()];
    match e.execute(&other).unwrap_err() {
        CmdError::InvalidParams { path, text, .. } => {
            assert_eq!(path, "/copies/0");
            assert!(
                text.english().contains("it from the library"),
                "{text}",
                text = text.english()
            );
        }
        err => panic!("{err:?}"),
    }
    e.undo(&Origin::Gui).expect("undo");
    e.undo(&Origin::Gui).expect("undo the embedding set: one step");
    assert_eq!(lines(e.model()), before);
    // fields.set_many: the command's copies embed; an entry's are refused.
    let mut many = SetManyFields {
        edits: vec![set_fields(
            KindName::Connection,
            CON_W11A.cast(),
            "overrides.wire_part",
            json!({"copy": q.id.to_string()}),
        )],
        copies: vec![doc.clone()],
    };
    e.execute(&many).expect("set_many embeds");
    assert!(copy_of(&e, q.id).is_some());
    e.undo(&Origin::Gui).expect("undo");
    many.edits[0].copies = vec![doc];
    many.copies = Vec::new();
    match e.execute(&many).unwrap_err() {
        CmdError::InvalidParams { path, .. } => assert_eq!(path, "/edits/0/copies"),
        err => panic!("{err:?}"),
    }
}
