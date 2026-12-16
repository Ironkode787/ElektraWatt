// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A parts table whose function template names a function definition of the project's own library (a held
//! FnDef with a key the starter has not) is read and imported, so a part can carry a function drawn by a symbol of the
//! project's own; before, the parts import refused it as an unknown FnDef. A key no FnDef has stays refused. A part on
//! such a function listed under Cylinders shows the Cylinder group.

use ew_api::import::{Said, read_parts_tables};
use ew_api::part_fields::Group;
use ew_api::{Session, SessionOptions};
use ew_ids::{Id, Uuid};
use ew_schema::{FnDef, LibDocument, Part};
use serde_json::json;

/// The key of the person's own function definition.
const OWN: &str = "own.fn.signal";

/// A FnDef of a library of the person's own, keyed [`OWN`], listed under `category`, with its copy identity and hash.
fn own_fndef(category: [&str; 3]) -> LibDocument {
    let (library, item) = (Uuid::from_u128(0x0e11), Uuid::from_u128(0x0e12));
    let id: Id<FnDef> = ew_ids::v5::lib_copy_id(library, item);
    let mut doc = LibDocument::from_value(json!({
        "$k": "fndef",
        "id": id.to_string(),
        "library_id": library.to_string(),
        "item_id": item.to_string(),
        "version": "1.0.0",
        "sha256": format!("sha256:{}", "0".repeat(64)),
        "meta": {"key": OWN},
        "category": category,
        "contact_kind": "black_box",
        "cps": [{"idx": 0, "designation": "X1"}, {"idx": 1, "designation": "X2"}]
    }))
    .expect("a FnDef");
    let hash = ew_format::library_copy_hash(&doc).expect("a hash");
    if let LibDocument::Fndef(c) = &mut doc {
        c.sha256 = ew_schema::Sha256(hash);
    }
    doc
}

/// A project that holds `lib`.
fn session_of(lib: Vec<LibDocument>) -> Session {
    let project = serde_json::from_str(
        r#"{"id":"3c1e7a52-9b04-4d6f-8e21-5a7d0c9b2f14","derivation_profile":"2027.1"}"#,
    )
    .expect("a project");
    Session::from_records(project, [], lib, SessionOptions::default()).expect("a session")
}

/// A project that holds [`own_fndef`], a signal lamp's.
fn session() -> Session {
    session_of(vec![own_fndef(["Lamp", "Signal", "Own"])])
}

/// A parts table with one part whose template's one function is the FnDef `fndef`, in a folder of its own.
fn table(name: &str, fndef: &str) -> ew_testdir::Tmp {
    let dir = ew_testdir::Tmp::new(&format!("ew-parts-own-{name}"));
    std::fs::write(
        dir.join("parts.csv"),
        "key,manufacturer,part_number\nLAMP-1,Own,LAMP-1\n",
    )
    .expect("parts.csv");
    std::fs::write(
        dir.join("part_templates.csv"),
        format!("key,part,n,fndef,main,cps\nLAMP-1:0,LAMP-1,0,{fndef},true,\n"),
    )
    .expect("part_templates.csv");
    dir
}

#[test]
fn a_template_names_a_function_definition_of_the_projects_own_library() {
    let mut s = session();
    let dir = table("held", OWN);
    let read = read_parts_tables(&dir.join("parts.csv"), &s);
    std::fs::remove_dir_all(&dir).expect("the folder goes");
    let read = read.expect("the table reads: its FnDef is the project's own");
    let template = &read.copies[0]["function_template"][0];
    assert_eq!(template["fndef"]["key"], OWN, "{template}");
    assert_eq!(template["fndef"]["library"], Uuid::from_u128(0x0e11).to_string());
    let preview = s
        .preview_with(&read.params(), ew_api::Submit::from(ew_api::Origin::Gui))
        .expect("parts.import previews");
    s.commit(preview).expect("parts.import commits");
    assert_eq!(s.query().parts().iter().count(), 1, "the one part of the table");
}

#[test]
fn a_key_no_function_definition_has_stays_refused() {
    let s = session();
    let dir = table("unknown", "own.fn.nowhere");
    let read = read_parts_tables(&dir.join("parts.csv"), &s);
    std::fs::remove_dir_all(&dir).expect("the folder goes");
    let e = read.expect_err("an unknown FnDef");
    assert!(
        e.said_by_default()
            .contains("unknown function definition “own.fn.nowhere”"),
        "{e}"
    );
}

/// A pneumatic part of the person's own drawn as his own function listed under Cylinders shows the Cylinder group (doc
/// 11 §2.6 rule 4), and Listed under proposes that category: both read where the part is listed one way, its function
/// found in the project's held copy, not among the starter's functions.
#[test]
fn a_part_on_a_cylinder_function_of_ones_own_shows_the_cylinder_group() {
    let (library, item) = (Uuid::from_u128(0x0e21), Uuid::from_u128(0x0e22));
    let id: Id<Part> = ew_ids::v5::lib_copy_id(library, item);
    let mut part = LibDocument::from_value(json!({
        "$k": "part",
        "id": id.to_string(),
        "library_id": library.to_string(),
        "item_id": item.to_string(),
        "version": "1.0.0",
        "sha256": format!("sha256:{}", "0".repeat(64)),
        "kind": "device",
        "part_number": "OWN-CYL-1",
        "manufacturer": {"library": library.to_string(), "item": library.to_string(), "version_req": "*"},
        "function_template": [{"fndef": {"library": Uuid::from_u128(0x0e11).to_string(),
            "item": Uuid::from_u128(0x0e12).to_string(), "version_req": "^1", "key": OWN}, "main": true}],
        "sections": {"fluid": {}}
    }))
    .expect("a part");
    let hash = ew_format::library_copy_hash(&part).expect("a hash");
    if let LibDocument::Part(c) = &mut part {
        c.sha256 = ew_schema::Sha256(hash);
    }
    let s = session_of(vec![own_fndef(["CylinderFluid", "DoubleActing", "Own"]), part]);
    let d = s.part_draft(id.as_uuid()).expect("its sheet");
    assert!(d.sections().contains(&Group::Cylinder), "{:?}", d.sections());
    assert_eq!(
        s.proposed_category(&d).as_deref(),
        Some("CylinderFluid/DoubleActing/Own")
    );
}
