// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's documents through the imports (doc 14 §5.2.3, doc 07 §3.6): the files of an EDZ go into the library with
//! their part, a second import follows what a person made of them, a project takes no file, and a table gives a
//! datasheet's web address. Every archive is made here, of made-up parts and a few bytes with a document's first ones.

use crate::common::{self, Dir};

use ew_api::catalog::{ColumnMap, ImportInput};
use ew_api::eplan::{self, FndefMap};
use ew_api::library::Registry;
use ew_api::parts_set::{SetRefusal, SetStatus};
use ew_api::{Session, SessionOptions};
use ew_ids::{Id, Uuid};
use ew_schema::{DocumentKind, LibDocument, LibRef, PartDocument};
use serde_json::json;

const MANUAL: &[u8] = b"%PDF-1.7\n% made up, first\n";
const NEWER: &[u8] = b"%PDF-1.7\n% made up, second\n";

/// The first bytes of a PNG of 4 by 4 pixels.
fn png() -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(4u32.to_be_bytes());
    b.extend(4u32.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

/// An EDZ (a ZIP) of the made-up part K-22 of ACME with `description`, and `files` beside its part file.
fn edz(description: &str, files: &[(&str, &[u8])]) -> ImportInput {
    ImportInput::new("k.edz", edz_of("K-22", description, files)).unwrap()
}

/// The bytes of an EDZ as [`edz`] makes one, of the part `number`.
fn edz_of(number: &str, description: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let part = format!(
        r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_DESCR1="{description}"/>"#
    );
    let name = format!("{number}.part.xml");
    let mut members = vec![(name.as_str(), ew_zip::Method::Stored, part.as_bytes())];
    members.extend(files.iter().map(|(n, d)| (*n, ew_zip::Method::Stored, *d)));
    ew_zip::write(&members).unwrap()
}

/// A new project whose person has a user folder under `root`.
fn project(root: &std::path::Path) -> Session {
    Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        SessionOptions {
            libraries: Some(common::tiers(root)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project")
}

/// The one part of library `lib`.
fn held(reg: &Registry, lib: Uuid) -> ew_schema::LibCopy<ew_schema::Part> {
    let mut parts = reg.documents(lib, ew_schema::Kind::Part);
    assert_eq!(parts.len(), 1, "one part");
    let LibDocument::Part(part) = parts.remove(0) else {
        panic!("a part")
    };
    let item = LibRef {
        library: Id::from_uuid(lib),
        item: Id::from_uuid(part.item_id.as_uuid()),
        version_req: "*".into(),
        extra: Default::default(),
    };
    match reg.resolve(&item).unwrap() {
        LibDocument::Part(p) => p,
        _ => panic!("a part"),
    }
}

/// What the set's read says of its files, a sentence each.
fn file_words(set: &ew_api::parts_set::PartsSet, lang: &str) -> Vec<String> {
    set.file_said(lang).into_iter().map(|l| l.said).collect()
}

/// Each document's title and kind, with the bytes the library keeps for it.
fn documents(reg: &Registry, part: &ew_schema::Part) -> Vec<(String, DocumentKind, Vec<u8>)> {
    (part.documents.iter())
        .map(|d| {
            let file = d.file.expect("a file");
            let (_, bytes) = reg.document(&file.sha256).expect("the library keeps it");
            (d.title.clone(), d.kind.clone(), bytes)
        })
        .collect()
}

fn words(says: &[ew_interop_api::Say]) -> Vec<String> {
    says.iter().map(|s| ew_api::import::said(s, "en-GB")).collect()
}

/// The set of an EDZ saved into My parts keeps its files; the same file again changes nothing; a document a person
/// removed stays out, and a file that changed under its name replaces the one read, the title and the kind as he made
/// them.
#[test]
fn a_part_takes_the_documents_of_its_edz_and_a_second_import_keeps_what_a_person_made_of_them() {
    let root = Dir(ew_testdir::fresh_dir("eplan-documents"));
    let mut s = project(&root.0);
    let fndefs = FndefMap::shipped();
    let photo = png();
    let first = edz(
        "Contactor",
        &[("docs/manual.pdf", MANUAL), ("docs/photo.png", &photo)],
    );
    let import = ew_api::parts_set::SetTarget::of(s.libraries())
        .read_eplan(&first, &fndefs)
        .unwrap();
    let set = s.eplan_set(&first, &fndefs, import);
    assert_eq!(s.save_set(&set).unwrap(), (1, 0));
    let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
    let part = held(s.libraries(), lib);
    assert_eq!(
        documents(s.libraries(), &part.item),
        [
            ("manual".to_owned(), DocumentKind::Document, MANUAL.to_vec()),
            ("photo".to_owned(), DocumentKind::Picture, photo.clone()),
        ]
    );

    let write = (None, true, false);
    let again = eplan::import_into_library(s.libraries_mut(), lib, &first, &fndefs, write, false).unwrap();
    assert_eq!(again.import.counts().unchanged, 1);
    assert_eq!(held(s.libraries(), lib), part, "the same file changes nothing");

    // A person renames the manual and takes the photo away.
    let mut mine = part.clone();
    mine.item.documents.truncate(1);
    mine.item.documents[0].title = "Manual (EN)".to_owned();
    mine.item.documents[0].kind = DocumentKind::Manual;
    mine.item.documents.push(PartDocument {
        title: "Page".to_owned(),
        kind: DocumentKind::Datasheet,
        file: None,
        url: Some("https://example.invalid/k22".to_owned()),
        extra: Default::default(),
    });
    mine.version = "1.0.1".into();
    s.libraries_mut().write(lib, &[LibDocument::Part(mine)]).unwrap();

    let second = edz(
        "Contactor",
        &[("docs/manual.pdf", NEWER), ("docs/photo.png", &photo)],
    );
    let done = eplan::import_into_library(s.libraries_mut(), lib, &second, &fndefs, write, false).unwrap();
    let after = held(s.libraries(), lib);
    let kept = &after.item.documents;
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert_eq!(
        (kept[0].title.as_str(), &kept[0].kind),
        ("Manual (EN)", &DocumentKind::Manual)
    );
    let (_, bytes) = s.libraries().document(&kept[0].file.unwrap().sha256).unwrap();
    assert_eq!(bytes, NEWER);
    assert_eq!(kept[1].title, "Page", "what a person added stays");
    let row = &done.import.rows[0];
    assert!(
        words(&row.laid).contains(&"manual.pdf changed and replaces the one the part had.".to_owned()),
        "{:?}",
        words(&row.laid)
    );
    assert!(
        words(&row.stays)
            .iter()
            .any(|w| w.starts_with("photo.png from the file is not added.")),
        "{:?}",
        words(&row.stays)
    );
    // Read once more, nothing changes, and the photo still stays out.
    let third = eplan::import_into_library(s.libraries_mut(), lib, &second, &fndefs, write, false).unwrap();
    assert_eq!(third.import.counts().unchanged, 1);
    assert_eq!(held(s.libraries(), lib), after);

    // A picture above the pixel limit in an EDZ is left out instead of blocking Save.
    let mut huge_png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    huge_png.extend(65535u32.to_be_bytes());
    huge_png.extend(65535u32.to_be_bytes());
    huge_png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let with_huge = ImportInput::new(
        "huge.edz",
        edz_of(
            "K-24",
            "Relay",
            &[("docs/manual.pdf", MANUAL), ("docs/huge.png", &huge_png)],
        ),
    )
    .unwrap();
    let import = ew_api::parts_set::SetTarget::of(s.libraries())
        .read_eplan(&with_huge, &fndefs)
        .unwrap();
    let set = s.eplan_set(&with_huge, &fndefs, import);
    assert_eq!(s.save_set(&set).unwrap(), (1, 0));
    let k24 = (s.libraries().documents(lib, ew_schema::Kind::Part).into_iter())
        .find_map(|d| match d {
            LibDocument::Part(p) if p.item.part_number.as_str() == "K-24" => Some(p),
            _ => None,
        })
        .expect("K-24 saved");
    assert_eq!(k24.item.documents.len(), 1);
    assert_eq!(k24.item.documents[0].title, "manual");
}

/// An EDZ above its bound is refused by its size alone, before its bytes are read, and among several files its line
/// names the file once while the others still come in.
#[test]
fn an_edz_above_its_bound_is_not_read() {
    let root = Dir(ew_testdir::fresh_dir("eplan-edz-size"));
    let path = root.0.join("big.edz");
    let mut file = std::fs::File::create(&path).unwrap();
    std::io::Write::write_all(&mut file, b"PK").unwrap();
    file.set_len(128 * 1024 * 1024 + 1).unwrap();
    let refused = eplan::read_input(&path, ew_api::catalog::table_limits()).unwrap_err();
    assert!(
        matches!(refused, ew_api::catalog::CatalogError::Import(_)),
        "{refused}"
    );

    let small = root.0.join("small.edz");
    std::fs::write(&small, edz_of("K-22", "Contactor", &[])).unwrap();
    let s = project(&root.0);
    let fndefs = FndefMap::shipped();
    let paths = vec![path, small];
    let read = ew_api::parts_set::SetTarget::of(s.libraries())
        .read_eplan_files(&paths, &[], &fndefs)
        .unwrap();
    let set = s.eplan_files_set("2 files", paths, Vec::new(), &fndefs, read);
    assert_eq!(set.rows.len(), 1);
    for (lang, start) in [
        ("en-GB", "big.edz was not read because "),
        ("nl-NL", "big.edz is niet gelezen, want "),
    ] {
        let said = file_words(&set, lang);
        assert!(said[0].starts_with(start), "{lang}: {said:?}");
        assert_eq!(
            said[0].matches("big.edz").count(),
            1,
            "{lang}: file name must not repeat: {:?}",
            said[0]
        );
        assert!(said[0].contains("128\u{a0}MiB"), "{lang}: {:?}", said[0]);
    }
}

/// Several files read as one set: a part two of them hold is one row and its repeat, each file says what it gave and
/// one that cannot be read says why while the others come in, and Save writes the documents though the set holds none.
/// A file that no longer reads at Save writes nothing and the set says so.
#[test]
fn several_files_are_one_set_whose_save_writes_every_document() {
    let root = Dir(ew_testdir::fresh_dir("eplan-several"));
    let mut s = project(&root.0);
    let fndefs = FndefMap::shipped();
    let file = |name: &str, bytes: &[u8]| {
        let path = root.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let photo = png();
    let manual: &[(&str, &[u8])] = &[("manual.pdf", MANUAL)];
    let a = file("a.edz", &edz_of("K-22", "Contactor", manual));
    let b = file(
        "b.edz",
        &edz_of(
            "K-23",
            "Relay",
            &[("photo.png", &photo), ("drawing.dwg", b"made up")],
        ),
    );
    let again = file("again.edz", &edz_of("K-22", "Contactor", manual));
    let paths = vec![a, root.0.join("missing.edz"), b.clone(), again];
    let alone = vec!["list.csv".to_owned()];
    let read = |s: &Session| {
        let read = ew_api::parts_set::SetTarget::of(s.libraries())
            .read_eplan_files(&paths, &alone, &fndefs)
            .unwrap();
        s.eplan_files_set("5 files", paths.clone(), alone.clone(), &fndefs, read)
    };
    let set = read(&s);
    assert!(
        set.import.files.is_empty(),
        "no file's bytes are held while the set shows"
    );
    let said = file_words(&set, "en-GB");
    let not_read = [
        "list.csv was not read. Import it on its own",
        "missing.edz was not read because it cannot be opened",
        "a.edz holds 1 part",
        "b.edz holds 1 part",
    ];
    assert_eq!(said[..4], not_read, "{said:?}");
    assert!(
        said[4].contains(".dwg"),
        "what b.edz leaves out stands under it: {said:?}"
    );
    assert_eq!(said[5..], ["again.edz holds 1 part"], "{said:?}");
    let lines: Vec<u32> = set.rows.iter().map(|r| r.line).collect();
    assert_eq!(set.rows[2].status, SetStatus::Repeats(lines[0]), "{:?}", set.rows);
    assert!(lines[0] < lines[1] && lines[1] < lines[2], "{lines:?}");

    assert_eq!(s.save_set(&set).unwrap(), (2, 0));
    let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
    let saved: Vec<Vec<u8>> = (s.libraries().documents(lib, ew_schema::Kind::Part).into_iter())
        .flat_map(|d| match d {
            LibDocument::Part(p) => documents(s.libraries(), &p.item),
            _ => Vec::new(),
        })
        .map(|(_, _, bytes)| bytes)
        .collect();
    assert!(
        saved.contains(&MANUAL.to_vec()) && saved.contains(&photo),
        "{}",
        saved.len()
    );

    // What is looked at is what is written: b.edz gone since, nothing is written and the rows are judged anew.
    std::fs::write(&paths[0], edz_of("K-22", "Contactor, new words", manual)).unwrap();
    let changed = read(&s);
    assert!(changed.counts().1 == 1, "{:?}", changed.rows);
    std::fs::remove_file(&b).unwrap();
    let held = s.libraries().documents(lib, ew_schema::Kind::Part);
    let Err(ew_api::parts_set::SetSaveError::Changed(fresh)) = s.save_set(&changed) else {
        panic!("b.edz is gone")
    };
    let said = file_words(&fresh, "en-GB");
    assert!(
        said.iter().any(|l| l.starts_with("b.edz was not read because")),
        "{said:?}"
    );
    assert_eq!(s.libraries().documents(lib, ew_schema::Kind::Part), held);
}

/// A project's copy takes the file's data but none of its files, and the update says so.
#[test]
fn a_project_takes_no_document_file_from_an_edz() {
    let (project, records, mut lib) = common::sample_records();
    let own = project.id.to_string();
    let zero = format!("sha256:{}", "0".repeat(64));
    let (maker, part) = (Uuid::from_u128(0xD1), Uuid::from_u128(0xD2));
    let id = |item: Uuid| {
        ew_ids::v5::lib_copy_id::<()>(own.parse().unwrap(), item)
            .as_uuid()
            .to_string()
    };
    let copy = |mut doc: serde_json::Value| {
        let hash = ew_format::library_copy_hash(&LibDocument::from_value(doc.clone()).unwrap()).unwrap();
        doc["sha256"] = json!(ew_schema::Sha256(hash).to_string());
        LibDocument::from_value(doc).unwrap()
    };
    lib.push(copy(json!({
        "$k": "manufacturer", "id": id(maker), "library_id": own, "item_id": maker.to_string(),
        "version": "1.0.0", "sha256": zero, "key": "ACME", "name": "ACME"
    })));
    lib.push(copy(json!({
        "$k": "part", "id": id(part), "library_id": own, "item_id": part.to_string(),
        "version": "1.0.0", "sha256": zero, "meta": {"key": "acme.k22"},
        "manufacturer": {"library": own, "item": maker.to_string(), "version_req": "*"},
        "part_number": "K-22", "description": "Old words"
    })));
    let mut s = common::session_of(project, records, lib);
    let import = s
        .eplan_parts(
            &edz("Contactor", &[("manual.pdf", MANUAL)]),
            &FndefMap::shipped(),
            None,
        )
        .unwrap();
    let update = s.update_parts_from_import(&import).unwrap();
    let plan = update.plan.expect("its description comes in");
    let stays: Vec<String> = (plan.stays.iter())
        .map(|l| ew_api::catalogue().text_for(l, None))
        .collect();
    let line = "1 document from the file is not added to the copy in this project.";
    assert!(stays.iter().any(|l| l.starts_with(line)), "{stays:?}");
    let preview = s.preview(&plan.command).unwrap();
    s.commit(preview).unwrap();
    let q = s.query();
    let held = q.parts().get(Id::from_uuid(id(part).parse().unwrap())).unwrap();
    assert_eq!(held.item.documents, []);
}

/// Updating a project's copy from an EDZ does not warn about a document the person already removed (recorded in
/// `as_read.documents`), whether unchanged or updated under the same name, while still warning about new or kept
/// documents whose files differ.
#[test]
fn a_project_update_does_not_warn_about_a_document_a_person_removed() {
    let (project, records, mut lib) = common::sample_records();
    let own = project.id.to_string();
    let zero = format!("sha256:{}", "0".repeat(64));
    let (maker, part) = (Uuid::from_u128(0xD3), Uuid::from_u128(0xD4));
    let id = |item: Uuid| {
        ew_ids::v5::lib_copy_id::<()>(own.parse().unwrap(), item)
            .as_uuid()
            .to_string()
    };
    let copy = |mut doc: serde_json::Value| {
        let hash = ew_format::library_copy_hash(&LibDocument::from_value(doc.clone()).unwrap()).unwrap();
        doc["sha256"] = json!(ew_schema::Sha256(hash).to_string());
        LibDocument::from_value(doc).unwrap()
    };
    let manual_sha = ew_schema::Sha256(ew_format::sha256(MANUAL)).to_string();
    let photo = png();
    let photo_sha = ew_schema::Sha256(ew_format::sha256(&photo)).to_string();
    lib.push(copy(json!({
        "$k": "manufacturer", "id": id(maker), "library_id": own, "item_id": maker.to_string(),
        "version": "1.0.0", "sha256": zero, "key": "ACME", "name": "ACME"
    })));
    // K-22 holds manual.pdf and remembers having read both manual.pdf and photo.png (the person removed photo.png).
    lib.push(copy(json!({
        "$k": "part", "id": id(part), "library_id": own, "item_id": part.to_string(),
        "version": "1.0.1", "sha256": zero, "meta": {"key": "acme.k22"},
        "manufacturer": {"library": own, "item": maker.to_string(), "version_req": "*"},
        "part_number": "K-22", "description": "Contactor",
        "documents": [{
            "title": "manual", "kind": "document",
            "file": {"sha256": manual_sha, "format": "pdf"}
        }],
        "as_read": {
            "documents": [
                {"name": "manual.pdf", "sha256": manual_sha},
                {"name": "photo.png", "sha256": photo_sha}
            ]
        }
    })));
    let s = common::session_of(project, records, lib);
    let fndefs = FndefMap::shipped();

    // 1. Re-reading the exact same EDZ emits no "not added to the copy in this project" warning.
    let same = s
        .eplan_parts(
            &edz(
                "Contactor",
                &[("docs/manual.pdf", MANUAL), ("docs/photo.png", &photo)],
            ),
            &fndefs,
            None,
        )
        .unwrap();
    let update = s.update_parts_from_import(&same).unwrap();
    assert!(update.plan.is_none());
    assert!(
        update.stays.is_empty(),
        "removed document must not warn: {:?}",
        update.stays
    );

    // 2. Re-reading with a changed photo.png under the same name still respects the person's removal.
    let mut photo2 = photo.clone();
    photo2.push(0);
    let changed_removed = s
        .eplan_parts(
            &edz(
                "Contactor",
                &[("docs/manual.pdf", MANUAL), ("docs/photo.png", &photo2)],
            ),
            &fndefs,
            None,
        )
        .unwrap();
    let update = s.update_parts_from_import(&changed_removed).unwrap();
    assert!(
        update.stays.is_empty(),
        "updated file for removed document must not warn: {:?}",
        update.stays
    );

    // 3. Re-reading with a brand-new document (or changed manual.pdf) still warns.
    let added_doc = s
        .eplan_parts(
            &edz(
                "Contactor",
                &[("docs/manual.pdf", NEWER), ("docs/photo.png", &photo)],
            ),
            &fndefs,
            None,
        )
        .unwrap();
    let update = s.update_parts_from_import(&added_doc).unwrap();
    let stays: Vec<String> = (update.stays.iter())
        .flat_map(|(_, lines)| lines.iter())
        .map(|l| ew_api::catalogue().text_for(l, None))
        .collect();
    assert!(
        stays
            .iter()
            .any(|l| l.starts_with("1 document from the file is not added to the copy in this project.")),
        "{stays:?}"
    );
}

/// A table's column of a datasheet's web address sets it, Export writes it back, another address replaces it, and what
/// is no web address refuses its row in words.
#[test]
fn a_table_sets_the_web_address_of_a_parts_datasheet() {
    let root = Dir(ew_testdir::fresh_dir("parts-set-datasheet"));
    let mut s = project(&root.0);
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("datasheet", "Sheet"),
        ],
    )
    .unwrap();
    let table = |address: &str| {
        let text = format!("Maker;Article;Sheet\nACME;K-22;{address}\n");
        ImportInput::new("parts.csv", text.into_bytes()).unwrap()
    };
    let set = s.table_set(&table("C:\\docs\\k22.pdf"), &map).unwrap();
    let SetStatus::Refused(SetRefusal::Field { why, .. }) = &set.rows[0].status else {
        panic!("{:?}", set.rows[0].status)
    };
    let said = format!("{why:?}");
    assert!(said.contains("error-datasheet-not-web"), "{said}");
    let user_set = s
        .table_set(&table("https://user:pass@example.invalid/k22.pdf"), &map)
        .unwrap();
    let SetStatus::Refused(SetRefusal::Field { why, .. }) = &user_set.rows[0].status else {
        panic!("{:?}", user_set.rows[0].status)
    };
    let user_said = format!("{why:?}");
    assert!(
        user_said.contains("error-part-document-user"),
        "userinfo address must give the user/password reason: {user_said}"
    );
    let address = |s: &Session| {
        let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
        let part = held(s.libraries(), lib).item;
        (part.documents.iter())
            .map(|d| (d.kind.clone(), d.url.clone().unwrap_or_default()))
            .collect::<Vec<_>>()
    };
    for url in ["https://example.invalid/k22", "https://example.invalid/k22-b"] {
        let set = s.table_set(&table(url), &map).unwrap();
        s.save_set(&set).unwrap();
        assert_eq!(address(&s), [(DocumentKind::Datasheet, url.to_owned())]);
        let again = s.table_set(&table(url), &map).unwrap();
        assert_eq!(again.rows[0].status, SetStatus::Same);
    }
    let lib = eplan::find_user_parts_library(s.libraries()).unwrap();
    let part = held(s.libraries(), lib);
    let sheet = s.library_part_draft(lib, part.item_id.as_uuid()).unwrap();
    let columns = ew_api::parts_many::table_columns(std::slice::from_ref(&sheet));
    let datasheet = columns
        .iter()
        .find(|(m, _)| m == "datasheet")
        .map(|(_, v)| v.clone());
    assert_eq!(datasheet, Some(vec!["https://example.invalid/k22-b".to_owned()]));
}
