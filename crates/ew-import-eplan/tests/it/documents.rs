// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The documents of an EDZ (doc 14 §5.2, doc 07 §3.6): what comes with which part, what is left out and what the
//! report says of it. Every archive is made here, of made-up parts and a few bytes with a document's first ones.

use ew_import_eplan::{FndefMap, PartsRead, read_parts};
use ew_interop_api::{ImportError, ImportInput, LimitWhat, Limits};

use crate::reader::{Entry, one_folder, seven, seven_of, zip_of};

const PDF: &[u8] = b"%PDF-1.7\n% made up\n";

/// The first bytes of a PNG of `w` by `h` pixels.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

/// The part XML of the made-up part `number` with `attributes` and `inner`.
fn part(number: &str, attributes: &str, inner: &str) -> Vec<u8> {
    format!(r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_MANUFACTURER="ACME" {attributes}>{inner}</part>"#)
        .into_bytes()
}

fn read(bytes: &[u8]) -> Result<PartsRead, ImportError> {
    let input = ImportInput::new("k.edz", bytes.to_vec()).unwrap();
    read_parts(&input, &FndefMap::shipped(), &Limits::default())
}

/// The findings of a read, each as its kind and arguments.
fn said(read: &PartsRead) -> Vec<String> {
    read.entries.iter().map(|e| e.say.to_string()).collect()
}

/// The titles of the documents of draft `n`.
fn titles(read: &PartsRead, n: usize) -> Vec<String> {
    read.drafts[n]
        .body
        .get("documents")
        .and_then(|d| d.as_array())
        .map_or_else(Vec::new, |d| {
            d.iter()
                .map(|d| d["title"].as_str().unwrap().to_owned())
                .collect()
        })
}

fn files(read: &PartsRead) -> Vec<&str> {
    read.files.iter().map(|f| f.name.as_str()).collect()
}

/// A member is a document by its first bytes, never by its name; a name with folders gives a title and a text, never a
/// path; what is no document is counted by its ending.
#[test]
fn a_document_is_told_by_its_content_and_its_name_is_a_text() {
    let k22 = part("K-22", "", "");
    let members = [
        ("items/K-22.part.xml", k22.as_slice()),
        ("docs/de/Manual v2.pdf", PDF),
        ("docs/photo.txt", &png(10, 10)),
        ("docs/plan.pdf", b"no PDF at all"),
        ("cad/a.dwg", b"a"),
        ("cad/b.dwg", b"b"),
        ("3d/k.e3d", b"e"),
    ];
    let zipped: Vec<Entry<'_>> = (members.iter())
        .map(|(name, data)| Entry::deflated(name, data))
        .collect();
    for edz in [zip_of(&zipped, None), seven(&members, false)] {
        let read = read(&edz).unwrap();
        assert_eq!(files(&read), ["Manual v2.pdf", "photo.txt"]);
        assert_eq!(&*read.files[0].bytes, PDF);
        assert_eq!(titles(&read, 0), ["Manual v2", "photo"]);
        let documents = &read.drafts[0].body["documents"];
        // The kind of a document that is no picture is the default, which the JSON leaves out.
        assert_eq!(documents[0].get("kind"), None);
        assert_eq!(documents[1]["kind"], "picture");
        assert_eq!(
            read.drafts[0].body["as_read"]["documents"][0]["name"],
            "Manual v2.pdf"
        );
        let said = said(&read);
        assert!(
            said.contains(&"eplan-part-documents: part=K-22, count=2".to_owned()),
            "{said:?}"
        );
        assert!(
            said.contains(&"eplan-edz-not-read: list=2 .dwg, 1 .pdf".to_owned()),
            "{said:?}"
        );
        assert!(
            said.contains(&"eplan-edz-models-ignored: count=1".to_owned()),
            "{said:?}"
        );
    }
    // A name that climbs out of the archive refuses it whole, a directory entry included.
    for bad in [Entry::stored("../x.pdf", PDF), Entry::stored("../../evil/", b"")] {
        let out = zip_of(&[Entry::stored("items/K-22.part.xml", &k22), bad], None);
        assert!(read(&out).is_err());
    }
}

/// With two parts a document goes to each whose attributes or free properties name it, and one that none names is said
/// by name and left out; a picture a part names and the file holds is no missing picture.
#[test]
fn each_part_takes_the_documents_that_name_it() {
    let k22 = part(
        "K-22",
        r#"P_ARTICLE_PICTUREFILE="$(MD_IMG)\ACME\k22.png" P_ARTICLE_EXTERNAL_DOCUMENT_1="$(MD_DOC)\ACME\k22.pdf""#,
        r#"<freeproperty name="doc" value="shared.pdf"/>"#,
    );
    let k23 = part(
        "K-23",
        r#"P_ARTICLE_PICTUREFILE="k23.png" P_ARTICLE_EXTERNAL_DOCUMENT_1="en_US@shared.pdf;""#,
        "",
    );
    let (own, shared, orphan) = (
        [PDF, b"own"].concat(),
        [PDF, b"shared"].concat(),
        [PDF, b"orphan"].concat(),
    );
    let read = read(&seven(
        &[
            ("part/k22.part.xml", &k22),
            ("part/k23.part.xml", &k23),
            ("documents/ACME/k22.pdf", &own),
            ("documents/shared.pdf", &shared),
            ("documents/orphan.pdf", &orphan),
            ("pictures/ACME/k22.png", &png(2, 2)),
        ],
        false,
    ))
    .unwrap();
    // Each part has a line of its own although each is the first of its file, so its notes are its alone.
    let lines: Vec<u32> = read.drafts.iter().map(|d| d.line).collect();
    assert!(lines[0] < lines[1], "{lines:?}");
    let documents = read
        .entries
        .iter()
        .filter(|e| e.say.kind == "eplan-part-documents");
    let noted: Vec<Option<u32>> = documents
        .map(|e| e.location.as_ref().and_then(|l| l.line))
        .collect();
    assert_eq!(noted, [Some(lines[0]), Some(lines[1])]);
    assert_eq!(titles(&read, 0), ["k22", "shared", "k22"]);
    assert_eq!(titles(&read, 1), ["shared"]);
    assert_eq!(files(&read), ["k22.pdf", "shared.pdf", "k22.png"]);
    let said = said(&read);
    assert!(
        said.contains(&"eplan-document-unnamed: file=orphan.pdf".to_owned()),
        "{said:?}"
    );
    let pictures: Vec<&String> = said
        .iter()
        .filter(|s| s.starts_with("eplan-part-picture"))
        .collect();
    assert_eq!(pictures, ["eplan-part-picture: part=K-23"]);
}

/// A document above the limit of its format is left out, its part comes in with the others, and the report says the
/// size and the limit without also claiming a named picture is missing.
#[test]
fn a_part_comes_in_without_a_document_above_its_limit() {
    let mut big = png(10, 10);
    big.resize(16 * 1024 * 1024 + 1, 0);
    let k22 = part("K-22", r#"P_ARTICLE_PICTUREFILE="big.png""#, "");
    let members = [
        ("K-22.part.xml", k22.as_slice()),
        ("big.png", &big),
        ("small.pdf", PDF),
    ];
    let stored: Vec<Entry<'_>> = (members.iter())
        .map(|(name, data)| Entry::stored(name, data))
        .collect();
    for edz in [zip_of(&stored, None), seven(&members, false)] {
        let read = read(&edz).unwrap();
        assert_eq!(files(&read), ["small.pdf"]);
        assert_eq!(titles(&read, 0), ["small"]);
        let said = said(&read);
        let large = said.iter().find(|s| s.starts_with("eplan-document-too-large"));
        let large = large.unwrap_or_else(|| panic!("{said:?}"));
        assert!(
            large.contains("file=big.png") && large.contains("limit=16777216"),
            "{large}"
        );
        assert!(
            !said.iter().any(|s| s.starts_with("eplan-part-picture")),
            "an oversized picture must not also report a missing picture: {said:?}"
        );
    }
}

/// The EDZ and what it unpacks to are bounded before the memory is taken, and a member whose header lies about its size
/// is stopped by the bytes counted.
#[test]
fn an_edz_above_its_bounds_or_with_a_lying_header_is_refused() {
    let mut big = b"7z\xbc\xaf\x27\x1c".to_vec();
    big.resize(128 * 1024 * 1024 + 1, 0);
    assert_eq!(
        read(&big).unwrap_err(),
        ImportError::limit(LimitWhat::FileSize, 128 * 1024 * 1024)
    );
    let huge = seven_of(&[0; 16], &one_folder(&[0x01, 0x00], 16, 300 * 1024 * 1024));
    assert_eq!(
        read(&huge).unwrap_err(),
        ImportError::limit(LimitWhat::ExpandedArchiveSize, 256 * 1024 * 1024)
    );
    let k22 = part("K-22", "", "");
    let long = [PDF, &[b'x'; 4000]].concat();
    let mut lying_stored = PDF.to_vec();
    lying_stored.resize(400 * 1024, b' ');
    for lie in [
        // It unpacks to more than the header says.
        Entry::deflated("a.pdf", &long).declaring(100),
        // It holds less than the header says.
        Entry::deflated("a.pdf", &long).declaring(5000),
        Entry::stored("a.pdf", PDF).declaring(200),
        // A stored member claiming more than the document limit when its bytes are far smaller.
        Entry::stored("a.pdf", &lying_stored).declaring(70 * 1024 * 1024),
    ] {
        let edz = zip_of(&[Entry::stored("K-22.part.xml", &k22), lie], None);
        assert!(matches!(read(&edz), Err(ImportError::Malformed { .. })));
    }
}
