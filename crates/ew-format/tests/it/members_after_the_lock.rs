// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A member added after a format's release is appended after the released members, `source_ref` included (ADR-0011
//! amendment 4): an older build keeps it in `extra` and writes it after them, so the line it writes is this build's
//! canonical line too.

use ew_format::record_line;
use ew_schema::Record;

/// An imported list block with the members 0.3.5 added: its line holds them after `source_ref`, in the order an older
/// build writes them from `extra`.
#[test]
fn a_report_blocks_new_members_follow_its_source_ref() {
    let line = concat!(
        r#"{"$k":"report_block","id":"3c5e7a90-1b2d-5f46-8a0c-e2d4f6b8a1c3","source":{"kind":"parts_summary"},"#,
        r#""form":"7d9f1b3e-5a7c-5e02-9b4d-f6a8c0e2b4d6","first_folio":907,"#,
        r#""source_ref":{"lineage":"4e6a8c0e-2b4d-5f68-8a1c-3e5f7a9b1d2f","key":"lists|907"},"#,
        r#""caption":{"en":"Above"},"legend":{"en":"Below"},"added_rows":[{"cells":{"tag":{"en":"-X9"}}}],"#,
        r#""layout_page":"9b1d3f5a-7c9e-5b24-8d6f-0a2c4e6a8c0e"}"#,
    );
    let record: Record = serde_json::from_str(line).expect("a report block");
    assert_eq!(record_line(&record).expect("its line"), line);
}

/// An end plate's part item without `accessory_kind`, as every copy before 0.4.5 is, and with it.
const PLATE: &str = r#"{"kind":"accessory","manufacturer":{"library":"6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47","item":"0f7b2c94-5d3a-5e81-a6f9-2b8c0e4d7a13","version_req":"^1"},"part_number":"EP-1"}"#;
const PLATE_SAID: &str = r#"{"kind":"accessory","manufacturer":{"library":"6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47","item":"0f7b2c94-5d3a-5e81-a6f9-2b8c0e4d7a13","version_req":"^1"},"part_number":"EP-1","accessory_kind":"end_plate"}"#;
/// The same with what the part took from its maker's file (`as_read`, doc 14 §5.2.3).
const PLATE_READ: &str = r#"{"kind":"accessory","manufacturer":{"library":"6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47","item":"0f7b2c94-5d3a-5e81-a6f9-2b8c0e4d7a13","version_req":"^1"},"part_number":"EP-1","as_read":{"pieces":[{"fndef":{"library":"6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47","item":"7c2f9e10-4b6d-5a83-9d1e-0f5a3c8b7e24","version_req":"^1"},"pins":["13","14"]}],"pins":["PE"]}}"#;

/// A part's `accessory_kind` (0.4.5) and `as_read` (0.5.0, ADR-0011 amendment 8) are optional and its item's last
/// members: a copy saved without them and one with each read typed without a finding, keep the hash of their item, and
/// are written back byte for byte.
#[test]
fn a_parts_accessory_kind_and_what_it_took_are_optional_and_round_trip() {
    use ew_format::{hash_text, lib_document_text, lib_file, library_copy_hash, sha256};
    use ew_schema::{AccessoryKind, LibDocument};
    for (item, said) in [
        (PLATE, None),
        (PLATE_SAID, Some(AccessoryKind::EndPlate)),
        (PLATE_READ, None),
    ] {
        let hash = hash_text(&sha256(item.as_bytes()));
        let line = format!(
            r#"{{"$k":"part","id":"3d7e1a95-2c48-5b06-9f1d-8a4c0e6b2f73","library_id":"6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47","item_id":"c19f4b62-7e03-5a8d-b4c5-1e9a0d3f6b28","version":"1.0.0","sha256":"{hash}",{}"#,
            &item[1..]
        );
        let doc = LibDocument::from_json(&line).expect("a part copy");
        assert_eq!(serde_json::to_string(&doc).expect("its line"), line);
        assert_eq!(library_copy_hash(&doc), Some(sha256(item.as_bytes())));
        let LibDocument::Part(copy) = &doc else {
            panic!("a part")
        };
        assert_eq!(copy.item.accessory_kind, said);
        assert_eq!(copy.item.as_read.is_some(), item == PLATE_READ);
        assert!(copy.item.extra.is_empty(), "{:?}", copy.item.extra);
        let (files, loaded) = crate::write_and_read(&[], std::slice::from_ref(&doc));
        assert!(loaded.findings.is_empty(), "{:?}", loaded.findings);
        assert!(loaded.rewrite.is_empty(), "{:?}", loaded.rewrite);
        assert_eq!(loaded.lib, std::slice::from_ref(&doc));
        let path = lib_file(&doc).expect("its file");
        assert_eq!(
            files[&path],
            lib_document_text(&doc).expect("its text").into_bytes()
        );
    }
}
