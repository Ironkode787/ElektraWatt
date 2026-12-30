// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Format compatibility and invariants for `Part.documents` and `AsRead.documents` (FT-3103, step 1).

use std::path::PathBuf;

use crate::common::fill;
use ew_schema::{
    AsRead, AsReadDocument, AssetFormat, AssetRef, Cause, DocumentKind, Extra, LibDocument, PartDocument,
    SchemaError, Sha256, ValueCause, is_web_address, web_address_cause,
};
use serde::{Deserialize, Serialize};

/// Removes insignificant JSON whitespace outside strings so a pretty-printed 0.5.5 project file can be
/// compared byte-for-byte with compact `serde_json::to_string` output without reordering any member.
fn compact_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
            out.push(ch);
        } else if !ch.is_ascii_whitespace() {
            out.push(ch);
        }
    }
    out
}

/// Every part copy in the frozen 0.5.5-form project opens unchanged and writes back byte-for-byte without
/// adding `documents`.
#[test]
fn project_parts_of_0_5_5_open_unchanged_and_write_byte_for_byte() {
    let parts_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/format/0.1/J-E-2416.ew/lib/parts");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&parts_dir)
        .expect("read fixtures/format/0.1/J-E-2416.ew/lib/parts")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    entries.sort();
    assert!(!entries.is_empty(), "fixture project has part copies");

    for path in entries {
        let raw = std::fs::read_to_string(&path).expect("read part file");
        let expected_compact = compact_whitespace(&raw);
        assert!(
            !expected_compact.contains("\"documents\""),
            "{} already had documents",
            path.display()
        );
        let doc = LibDocument::from_json(&raw).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let LibDocument::Part(copy) = &doc else {
            panic!("{}: expected part", path.display());
        };
        assert!(copy.item.documents.is_empty());
        let written = serde_json::to_string(&doc).expect("serialize part");
        assert_eq!(
            written,
            expected_compact,
            "{}: wrote differently than 0.5.5",
            path.display()
        );
    }
}

/// A 0.5.5 library part record (including one with `as_read` but no `documents`) opens unchanged and writes
/// back byte-for-byte identically.
#[test]
fn library_part_line_of_0_5_5_writes_byte_for_byte() {
    let lines = [
        fill(
            r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.0.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-OLD-100","description":{"en-GB":"Contactor 24 V DC"}}"#,
        ),
        fill(
            r#"{"$k":"part","id":"@PART_CONT","library_id":"@LIB","item_id":"@ITEM_CONT","version":"1.0.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-OLD-200","as_read":{"pins":["A1","A2"]}}"#,
        ),
    ];
    for line in lines {
        let doc = LibDocument::from_json(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        let LibDocument::Part(copy) = &doc else {
            panic!("expected part");
        };
        assert!(copy.item.documents.is_empty());
        if let Some(as_read) = &copy.item.as_read {
            assert!(as_read.documents.is_empty());
        }
        let written = serde_json::to_string(&doc).expect("serialize");
        assert_eq!(written, line);
        assert!(!written.contains("\"documents\""));
    }
}

/// Simulates a 0.5.5 reader that knows `as_read.pins` and `extra`, but neither `Part.documents` nor
/// `AsRead.documents`: both members survive in `extra` and round-trip back to the exact new `LibDocument`.
#[test]
fn older_reader_keeps_documents_and_as_read_documents_in_extra() {
    #[derive(Serialize, Deserialize)]
    struct OldAsRead {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pins: Vec<String>,
        #[serde(flatten)]
        extra: Extra,
    }

    #[derive(Serialize, Deserialize)]
    struct OldPartEnvelope {
        #[serde(rename = "$k")]
        k: String,
        id: String,
        library_id: String,
        item_id: String,
        version: String,
        sha256: String,
        manufacturer: serde_json::Value,
        part_number: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        as_read: Option<OldAsRead>,
        #[serde(flatten)]
        extra: Extra,
    }

    let line = fill(
        r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.3.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-DOC-200","as_read":{"pins":["1","2"],"documents":[{"name":"sheet.pdf","sha256":"@HASH"}]},"documents":[{"title":"Datasheet","kind":"datasheet","file":{"sha256":"@HASH","format":"pdf"}},{"title":"Product page","url":"https://example.invalid/part"}]}"#,
    );
    let original = LibDocument::from_json(&line).expect("new reader reads line");
    let written = serde_json::to_string(&original).expect("new writer writes line");
    assert_eq!(written, line);

    let old: OldPartEnvelope = serde_json::from_str(&written).expect("0.5.5 reader reads line");
    assert!(old.extra.contains_key("documents"));
    assert!(
        old.as_read
            .as_ref()
            .expect("as_read kept")
            .extra
            .contains_key("documents")
    );

    let saved_by_old = serde_json::to_string(&old).expect("0.5.5 writer saves back");
    let reopened = LibDocument::from_json(&saved_by_old).expect("new reader reopens 0.5.5 output");
    assert_eq!(reopened, original);
    assert_eq!(serde_json::to_string(&reopened).expect("serialize"), line);
}

/// `PartDocument` rejects missing both `file` and `url` and rejects having both, with the JSON Pointer on both
/// deserialisation and `LibDocument::validate`.
#[test]
fn part_document_requires_exactly_one_of_file_or_url() {
    let neither = fill(
        r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.0.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-DOC-BAD1","documents":[{"title":"Missing source"}]}"#,
    );
    let err = LibDocument::from_json(&neither).unwrap_err();
    assert_eq!(
        err,
        SchemaError::Cause {
            path: "/documents/0".into(),
            cause: Cause::Value(ValueCause::DocumentSource),
        }
    );

    let both = fill(
        r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.0.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-DOC-BAD2","documents":[{"title":"Good","url":"https://example.invalid/ok"},{"title":"Both","file":{"sha256":"@HASH","format":"pdf"},"url":"https://example.invalid/both"}]}"#,
    );
    let err = LibDocument::from_json(&both).unwrap_err();
    assert_eq!(
        err,
        SchemaError::Cause {
            path: "/documents/1".into(),
            cause: Cause::Value(ValueCause::DocumentSource),
        }
    );

    // Rust-constructed invalid `PartDocument` is also caught by `LibDocument::validate`.
    let valid_line = fill(
        r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.0.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-DOC-VAL"}"#,
    );
    let mut doc = LibDocument::from_json(&valid_line).expect("valid part");
    let LibDocument::Part(copy) = &mut doc else {
        panic!("expected part");
    };
    let hash = Sha256([0x42; 32]);
    copy.item.documents.push(PartDocument {
        title: "Neither".into(),
        kind: DocumentKind::Datasheet,
        file: None,
        url: None,
        extra: Extra::new(),
    });
    assert_eq!(
        doc.validate().unwrap_err(),
        SchemaError::Cause {
            path: "/documents/0".into(),
            cause: Cause::Value(ValueCause::DocumentSource),
        }
    );

    let LibDocument::Part(copy) = &mut doc else {
        panic!("expected part");
    };
    copy.item.documents[0].file = Some(AssetRef {
        sha256: hash,
        format: AssetFormat::Pdf,
        size: None,
    });
    copy.item.documents[0].url = Some("https://example.invalid/dup".into());
    assert_eq!(
        doc.validate().unwrap_err(),
        SchemaError::Cause {
            path: "/documents/0".into(),
            cause: Cause::Value(ValueCause::DocumentSource),
        }
    );

    let LibDocument::Part(copy) = &mut doc else {
        panic!("expected part");
    };
    copy.item.documents[0].url = None;
    copy.item.as_read = Some(AsRead {
        pieces: Vec::new(),
        pins: Vec::new(),
        documents: vec![AsReadDocument {
            name: "datasheet.pdf".into(),
            sha256: hash,
            extra: Extra::new(),
        }],
        extra: Extra::new(),
    });
    doc.validate().expect("valid with file only");
}

#[test]
fn asset_format_document_predicate_matches_pdf_png_jpeg() {
    assert!(AssetFormat::Pdf.is_document());
    assert!(AssetFormat::Png.is_document());
    assert!(AssetFormat::Jpeg.is_document());
    assert!(!AssetFormat::Svg.is_document());
    assert!(!AssetFormat::Dxf.is_document());
    assert!(!AssetFormat::Ttf.is_document());
    assert!(!AssetFormat::Otf.is_document());
}

/// `is_web_address` accepts only `http://` or `https://` with a host after the scheme and no white space, control
/// character or backslash; reading a persisted part with another URL still succeeds, while `LibDocument::validate`
/// refuses it with `ValueCause::WebAddress`.
#[test]
fn web_address_is_checked_on_validate_and_tolerated_on_read() {
    for ok in [
        "http://example.invalid",
        "https://example.invalid/manual.pdf?v=1#p2",
        "https://example.invalid:8443/a",
        "http://[::1]/a",
        "http://[::1]:80",
        "https://bücher.example.invalid/é",
    ] {
        assert!(is_web_address(ok), "{ok}");
    }
    // A backslash is a path or a share to the system that opens it, and an address without a host names no page.
    for bad in [
        r"https://example.invalid\foo",
        r"http://\\server\share\doc.pdf",
        r"https://\",
        "http:///etc/passwd",
        "https:///C:/Windows/win.ini",
        "http://?q=1",
        "http://#frag",
    ] {
        assert!(!is_web_address(bad), "{bad:?}");
    }
    for bad in [
        "",
        "http://",
        "https://",
        "HTTP://example.invalid",
        "file:///etc/passwd",
        "javascript:alert(1)",
        r"\\host\share\doc.pdf",
        "ftp://example.invalid/a",
        "https://example.invalid/a b",
        "https://example.invalid/a\nb",
        "https://example.invalid/a\u{0000}b",
        "https://example.invalid/a\u{007f}b",
        "https://example.invalid/a\u{00a0}b",
    ] {
        assert!(!is_web_address(bad), "{bad:?}");
    }

    // An address with a user name or a password is told apart, so that the sentence says what to take out.
    assert_eq!(
        web_address_cause("https://user:password@example.invalid"),
        Some(ValueCause::WebAddressUser)
    );
    assert_eq!(web_address_cause("http://:80/x"), Some(ValueCause::WebAddress));

    // A persisted record holding a non-http(s) URL still opens cleanly on read...
    let legacy_url = fill(
        r#"{"$k":"part","id":"@PART_MECH","library_id":"@LIB","item_id":"@ITEM_PSU","version":"1.0.0","sha256":"@HASH","manufacturer":{"library":"@LIB","item":"@ITEM_MFR","version_req":"^1"},"part_number":"EW-DOC-URL","documents":[{"title":"Old FTP","url":"ftp://example.invalid/old.pdf"}]}"#,
    );
    let doc = LibDocument::from_json(&legacy_url).expect("reading tolerates another scheme");
    // ...but `validate` refuses it when writing, with the typed `ValueCause::WebAddress`.
    assert_eq!(
        doc.validate().unwrap_err(),
        SchemaError::Cause {
            path: "/documents/0/url".into(),
            cause: Cause::Value(ValueCause::WebAddress),
        }
    );
}
