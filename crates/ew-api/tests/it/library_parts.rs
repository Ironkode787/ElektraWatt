// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! In the Session: the system libraries' parts (the compiled-in generic starter parts) are listed for a
//! new project, and choosing one in the part dialog is one `part.assign` that carries the part with its closure, so
//! that the command replays without a library.

use crate::common;

use ew_api::library::LibraryTiers;
use ew_api::{
    AnyCommand, AssignMode, NewProjectKind, PartPick, PartTarget, ProjectTemplate, Session, SessionOptions,
};
use ew_ids::Uuid;
use ew_schema::LibRef;
use serde_json::json;

fn fresh() -> Session {
    let options = SessionOptions {
        ids: Some(ew_testids::seeded_ids(7)),
        ..SessionOptions::default()
    };
    Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options).unwrap()
}

/// A fresh project with the device E1 (no part); its ID.
fn with_device() -> (Session, Uuid) {
    let mut s = fresh();
    s.execute(&AnyCommand {
        name: "device.create".into(),
        params: json!({"letter": "E", "counter": 1}),
    })
    .unwrap();
    let q = s.query();
    let [id] = q
        .devices()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .collect::<Vec<_>>()
        .try_into()
        .expect("one device");
    drop(q);
    (s, id)
}

#[test]
fn a_new_project_lists_the_sixteen_starter_parts_with_their_manufacturer() {
    let s = fresh();
    let parts = s.library_parts();
    assert!(!parts.is_empty());
    assert!(
        parts
            .iter()
            .all(|c| c.item.part_number.as_str().starts_with("EW-GEN-"))
    );
    assert!(
        parts
            .iter()
            .all(|c| s.library_manufacturer(&c.item.manufacturer) == "Generic")
    );
    // A new project holds its workshop stock (the generic ferrules and markers) and no other part.
    let q = s.query();
    let stock: Vec<_> = q
        .project()
        .settings
        .workshop
        .stock
        .iter()
        .map(|r| r.copy)
        .collect();
    assert!(!stock.is_empty());
    assert!(
        q.parts()
            .iter()
            .all(|(id, p)| { stock.contains(&id) || p.item.part_number.as_str().starts_with("EW-GEN-LKN-") }),
        "only the stock and its locknut accessories are embedded"
    );
}

/// No starter part raises EW-CORE-065: a description says what the part is, its ratings are its technical data
/// (doc 15 §4.2), so a project that holds every starter part draws no description lint.
#[test]
fn no_starter_part_raises_the_description_lint() {
    let mut s = fresh();
    let parts = s.library_parts();
    let refs: Vec<_> = (parts.iter())
        .map(|c| s.library_part_ref(c.id.as_uuid()).expect("a library part"))
        .collect();
    let embed = common::embed_of(&s, &refs);
    s.execute(&embed).expect("embedded");
    let q = s.query();
    let held: Vec<&str> = q
        .parts()
        .iter()
        .map(|(_, p)| p.item.part_number.as_str())
        .collect();
    assert!(parts.iter().all(|c| held.contains(&c.item.part_number.as_str())));
    drop(q);
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let lint: Vec<String> = (check.findings.iter())
        .filter(|f| f.rule == "EW-CORE-065")
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect();
    assert_eq!(lint, Vec::<String>::new());
}

/// The catalogue's parts as the picker lists them: maker, part number and whether the project holds the part.
fn catalogue_order(s: &Session) -> Vec<(String, String, bool)> {
    let folio = s.page_labels()[0].clone();
    s.place_catalogue(&folio)
        .expect("a drawn page")
        .parts
        .into_iter()
        .map(|p| (p.manufacturer, p.part_number, p.library.is_none()))
        .collect()
}

/// The chooser lists the parts the project holds first, then those
/// of the libraries it does not, each by (maker, part number); embedding a part (here by the part dialog's
/// `part.assign`, which carries the part with its closure) moves it to the front, among the project's own.
#[test]
fn embedding_a_library_part_moves_it_among_the_projects_parts() {
    let (mut s, device) = with_device();
    let before = catalogue_order(&s);
    assert!(before.len() > 2, "the starter parts are listed");
    assert!(
        before
            .iter()
            .all(|(_, n, held)| !held || n.starts_with("EW-GEN-LKN-")),
        "none is held yet (except stock locknut accessories)"
    );
    let keys: Vec<(bool, &str, &str)> = before
        .iter()
        .map(|(m, n, held)| (!held, m.as_str(), n.as_str()))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted, "held first, then maker, then part-number order");
    // A part that is not the first of its maker: embedding it brings it to the front.
    let number = before[before.len() / 2].1.clone();
    let part = (s.library_parts().into_iter())
        .find(|c| c.item.part_number.as_str() == number)
        .expect("the library part");
    let pick = PartPick::Library {
        library: part.library_id.as_uuid(),
        item: part.item_id.as_uuid(),
    };
    let target = PartTarget::Devices {
        devices: vec![device],
        mode: AssignMode::Append,
    };
    let cmd = s.part_pick_command(&target, &pick).expect("a library part");
    s.execute(&cmd).unwrap();
    let held_before = before.iter().filter(|(_, _, held)| *held).count();
    let after = catalogue_order(&s);
    let held_after = held_before + 1;
    assert_eq!(
        after.iter().filter(|(_, _, held)| *held).count(),
        held_after,
        "the part is held now"
    );
    assert!(
        after[..held_after].iter().any(|(_, n, _)| *n == number),
        "{number} is among the project's own parts at the front"
    );
    let names = |v: &[(String, String, bool)]| -> Vec<(String, String)> {
        v.iter().map(|(m, n, _)| (m.clone(), n.clone())).collect()
    };
    let mut expected = names(&before);
    let moved = expected.remove(before.len() / 2);
    let insert_at = after
        .iter()
        .position(|(_, n, _)| *n == number)
        .expect("embedded part");
    assert!(insert_at < held_after, "embedded part is in the held prefix");
    expected.insert(insert_at, moved);
    assert_eq!(names(&after), expected, "the others keep their order");
}

/// A part names its maker by the library record's name, not its key: a library part whose
/// manufacturer the project does not hold is listed under the same text as the part is once embedded.
#[test]
fn a_part_names_its_maker_by_the_library_records_name_not_its_key() {
    let root = ew_testdir::Tmp::new("ew-api-maker-name");
    let tiers = LibraryTiers {
        system: Vec::new(),
        community: root.join("data").join("packs"),
        company: vec![root.join("company")],
        user: root.join("data").join("libraries"),
        cache: root.join("cache"),
    };
    let project = serde_json::from_str(
        r#"{"id":"7f0c2a91-5d3e-7b48-9a61-0e2f4c8d1b37","derivation_profile":"2027.1"}"#,
    )
    .unwrap();
    let mut s = Session::from_records(
        project,
        [],
        [],
        SessionOptions {
            libraries: Some(tiers),
            ..SessionOptions::default()
        },
    )
    .unwrap();
    let lib = s
        .libraries_mut()
        .create(
            &root.join("company").join("makers.ewlib"),
            "makers",
            "Makers",
            "CC0-1.0",
        )
        .unwrap();
    s.libraries_mut()
        .write(lib, &ew_testkit::library::generated_parts(1, lib))
        .unwrap();
    let r: LibRef = serde_json::from_value(json!({
        "library": lib.to_string(),
        "item": ew_testkit::library::manufacturer_item(lib, 0).to_string(),
        "version_req": "^1"
    }))
    .unwrap();
    let name = s.library_manufacturer(&r);
    drop(s);
    std::fs::remove_dir_all(&root).unwrap();
    // The record's key is "M00"; its name is what the chooser groups by.
    assert_eq!(name, "Manufacturer 00");
}
