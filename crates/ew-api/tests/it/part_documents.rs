// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part's documents on its sheet (doc 07 §5.15): a file added to a part of one's own is held until Save, goes into
//! My parts with it, and reads back; what a part does not take is refused.

use crate::common;
use crate::parts_place::run;

use ew_api::parts::Lives;
use ew_api::{AddDocumentError, DocumentTarget, PartDraftError, PartSheet, Session, SessionOptions};
use ew_ids::Uuid;

const PDF: &[u8] = b"%PDF-1.7\n% a made-up datasheet\n%%EOF\n";

fn png() -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    b.extend_from_slice(&13u32.to_be_bytes());
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&40u32.to_be_bytes());
    b.extend_from_slice(&30u32.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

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

/// A new part's sheet of one's own, its maker and number typed.
fn new_sheet(s: &Session, number: &str) -> PartSheet {
    let mut sheet = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", number),
        ("kind", "terminal"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    sheet
}

/// The copy the project holds of the part numbered `number`.
fn copy_of(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("the project holds {number}"))
}

fn file(tmp: &std::path::Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = tmp.join(name);
    std::fs::write(&path, bytes).expect("written");
    path
}

fn bytes_of(target: Option<Result<DocumentTarget, ew_api::library::LibraryError>>) -> Vec<u8> {
    match target.expect("a document").expect("in a library") {
        DocumentTarget::File { bytes, .. } => bytes.to_vec(),
        DocumentTarget::Web(url) => panic!("a file, not {url}"),
    }
}

#[test]
fn a_file_added_to_a_new_part_is_saved_with_it_and_reads_back() {
    let tmp = ew_testdir::Tmp::new("part-documents-new");
    let mut s = project(&tmp.0);
    let datasheet = file(&tmp.0, "AB-12 datasheet.pdf", PDF);
    let mut sheet = new_sheet(&s, "AB-12");
    s.draft_add_document(&mut sheet, &datasheet).expect("added");
    assert_eq!(sheet.documents[0].title, "AB-12 datasheet");
    // Held by the sheet: its bytes are read before Save.
    assert_eq!(bytes_of(s.draft_document(&sheet, 0)), PDF);
    s.set_draft_field(&mut sheet, "documents[0].kind", "datasheet")
        .expect("its kind");
    let made = s.new_part_command(&sheet).expect("saved");
    run(&mut s, &made.command);
    let copy = copy_of(&s, "AB-12");
    assert_eq!(bytes_of(s.part_document(copy, 0)), PDF);
    let again = s.part_draft(copy).expect("its sheet");
    let row = &again.documents[0];
    assert_eq!(
        (row.title.as_str(), &row.kind),
        ("AB-12 datasheet", &ew_schema::DocumentKind::Datasheet)
    );
    assert_eq!(row.file.as_ref().and_then(|f| f.len), Some(PDF.len() as u64));
}

#[test]
fn a_saved_part_takes_a_picture_and_an_address_and_cancel_writes_nothing() {
    let tmp = ew_testdir::Tmp::new("part-documents-own");
    let mut s = project(&tmp.0);
    let made = {
        let sheet = new_sheet(&s, "AB-13");
        s.new_part_command(&sheet).expect("saved")
    };
    run(&mut s, &made.command);
    let photo = file(&tmp.0, "front.png", &png());
    let sha = ew_schema::Sha256(ew_format::sha256(&png()));
    let mut sheet = s.part_draft(copy_of(&s, "AB-13")).expect("its sheet");
    s.draft_add_document(&mut sheet, &photo).expect("added");
    assert_eq!(sheet.documents[0].kind, ew_schema::DocumentKind::Picture);
    // Not saved: no library has it.
    assert_eq!(s.libraries().document_len(&sha), None);
    sheet.add_web_document();
    // A row nothing is typed into yet is no change of its own.
    s.set_draft_field(
        &mut sheet,
        "documents[1].url",
        "https://example.invalid/manual.pdf",
    )
    .expect("an address");
    assert_eq!(sheet.documents[1].title_hint().as_deref(), Some("manual"));
    let plan = s.own_parts_save(&[&sheet]).expect("planned");
    s.write_own_save(&plan).expect("written");
    assert_eq!(s.libraries().document_len(&sha), Some(png().len() as u64));
    let (library, item) = sheet.source.expect("where it came from");
    let again = s.library_part_draft(library, item).expect("its sheet");
    assert_eq!(again.documents.len(), 2);
    assert_eq!(again.documents[1].title, "manual");
    assert_eq!(bytes_of(s.draft_document(&again, 0)), png());
    assert!(matches!(
        s.draft_document(&again, 1),
        Some(Ok(DocumentTarget::Web(url))) if url == "https://example.invalid/manual.pdf"
    ));
}

#[test]
fn what_a_part_does_not_take_is_refused_at_its_row() {
    let tmp = ew_testdir::Tmp::new("part-documents-refused");
    let s = project(&tmp.0);
    let mut sheet = new_sheet(&s, "AB-14");
    let text = file(&tmp.0, "notes.txt", b"not a document");
    assert!(matches!(
        s.draft_add_document(&mut sheet, &text),
        Err(AddDocumentError::File(
            ew_api::library::DocumentError::UnsupportedFormat { .. }
        ))
    ));
    // A PNG above the pixel limit is refused before Save.
    let mut big_png = b"\x89PNG\r\n\x1a\n".to_vec();
    big_png.extend_from_slice(&13u32.to_be_bytes());
    big_png.extend_from_slice(b"IHDR");
    big_png.extend_from_slice(&65535u32.to_be_bytes());
    big_png.extend_from_slice(&65535u32.to_be_bytes());
    big_png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let huge_pic = file(&tmp.0, "huge.png", &big_png);
    assert!(matches!(
        s.draft_add_document(&mut sheet, &huge_pic),
        Err(AddDocumentError::File(
            ew_api::library::DocumentError::TooManyPixels {
                width: 65535,
                height: 65535,
                ..
            }
        ))
    ));
    // A damaged PDF is still accepted at the door (no PDF parsing on add).
    let damaged_pdf = file(&tmp.0, "damaged.pdf", b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n");
    s.draft_add_document(&mut sheet, &damaged_pdf).expect("PDF kept");
    assert!(sheet.remove_document(0));
    assert!(sheet.documents.is_empty());
    sheet.add_web_document();
    s.draft_add_document(&mut sheet, &file(&tmp.0, "AB-14.pdf", PDF))
        .expect("added");
    for (field, typed) in [("documents[0].url", "file:///C:/x"), ("documents[1].title", " ")] {
        let _ = s.set_draft_field(&mut sheet, field, typed);
    }
    let fields: Vec<&str> = sheet.messages.iter().map(|m| m.field.as_str()).collect();
    assert_eq!(fields, ["documents[0].url", "documents[1].title"]);
    assert!(!s.sheet_reads(&sheet));
    // Taking the first row out takes what was said of it, and the second's message moves up with it.
    assert!(sheet.remove_document(0));
    let fields: Vec<&str> = sheet.messages.iter().map(|m| m.field.as_str()).collect();
    assert_eq!(fields, ["documents[0].title"]);
}

#[test]
fn a_part_only_in_this_project_or_not_ones_own_keeps_no_file() {
    let tmp = ew_testdir::Tmp::new("part-documents-here");
    let mut s = project(&tmp.0);
    let mut sheet = new_sheet(&s, "AB-15");
    sheet.to_library = false;
    let made = s.new_part_command(&sheet).expect("kept to the project");
    run(&mut s, &made.command);
    let datasheet = file(&tmp.0, "AB-15.pdf", PDF);
    let mut here = s.part_draft(copy_of(&s, "AB-15")).expect("its sheet");
    assert_eq!(s.sheet_lives(&here), Lives::OnlyHere);
    assert!(matches!(
        s.draft_add_document(&mut here, &datasheet),
        Err(AddDocumentError::OnlyHere)
    ));
    // A web address needs no file.
    here.add_web_document();
    s.set_draft_field(&mut here, "documents[0].url", "https://example.invalid")
        .expect("an address");
    assert!(s.sheet_reads(&here));
    let starter = (s.library_parts().into_iter())
        .find(|c| c.library_id.as_uuid() == ew_api::library::starter_parts_library())
        .expect("a starter part");
    let mut not_mine = s
        .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
        .expect("its sheet");
    assert!(matches!(
        s.draft_add_document(&mut not_mine, &datasheet),
        Err(AddDocumentError::NotYours)
    ));
    assert!(matches!(
        s.set_draft_field(&mut not_mine, "documents[0].title", "x"),
        Err(PartDraftError::Refused(_))
    ));
}
