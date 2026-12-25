// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The typed part, manufacturer and macro data through the files (ADR-0011 amendment 4): the fixture copies
//! are written and read back unchanged, each with the hash of its compact JSON; a `macro_instance` line lives
//! in its page's file at rank 46; a file written before the members were typed, with the members in `extra`,
//! reads typed and is rewritten canonically.

use std::collections::BTreeMap;

use ew_format::{
    FilePath, FindingKind, Limits, Severity, hash_text, lib_document_text, lib_file, library_copy_hash, load,
    record_file, record_line, sha256,
};
use ew_schema::{LibDocument, Record, Sha256};

use crate::write_and_read;

const PAGE_ID: &str = "8e41c0d2-1b7f-5a39-a6c4-0f5e2d913b7a";
const PAGE: &str = r#"{"$k":"page","id":"8e41c0d2-1b7f-5a39-a6c4-0f5e2d913b7a","folio":{"section":"0e8b3d61-a74c-5f12-b5e9-82d4c1f06a3e","number":101},"kind":"multi_line","structure":{"function":"7d2c95e0-1f4a-5b38-a6e7-0c93b5d1f284","location":"a41f6c2d-8e05-5d97-b3c1-5f2e8a7d9c60"},"title":{"en-GB":"Power Supply 1 - Main Current"},"grid":{"num":7937500,"den":3}}"#;
const STRUCTURE_BOX: &str = r#"{"$k":"structure_box","id":"5a0c1e2d-3b4f-5a61-8000-000000000005","page":"8e41c0d2-1b7f-5a39-a6c4-0f5e2d913b7a","outline":[[20000000,40000000],[80000000,40000000],[80000000,64000000],[20000000,64000000]],"style":"dash_dot","caption":"External Connection","assigns":{"location":"a41f6c2d-8e05-5d97-b3c1-5f2e8a7d9c60"}}"#;
const REPORT_BLOCK: &str = r#"{"$k":"report_block","id":"5a0c1e2d-3b4f-5a61-8000-000000000006","source":{"kind":"part_data"},"form":"2b8d4f60-1e3a-5c97-8d05-f4a6c2e9b713","first_folio":201,"embedded":{"page":"8e41c0d2-1b7f-5a39-a6c4-0f5e2d913b7a","rect":[[10000000,180000000],[120000000,270000000]]}}"#;
/// A macro instance placed on the page with value set 1: two members, local → created.
const MACRO_INSTANCE: &str = r#"{"$k":"macro_instance","id":"4b7d2e91-0c58-5a36-8f1e-d9a3c6b07e24","macro":"a6e3f0b8-5d12-5c79-9b4a-1e8d7c2f0a63","variant":"A","value_set":"1","values":{"counter":1},"members":[["00000000-0000-5000-8000-000000000001","c7a90e35-42d8-5f61-8b03-9d2e6f1a47c2"],["00000000-0000-5000-8000-000000000002","1d6f3a92-7c05-5b8e-94a1-e3c2087f5d19"]],"page":"8e41c0d2-1b7f-5a39-a6c4-0f5e2d913b7a"}"#;

const LIB: &str = "6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47";

type Files = BTreeMap<FilePath, Vec<u8>>;

fn p(s: &str) -> FilePath {
    FilePath::new(s).unwrap()
}

fn record(line: &str) -> Record {
    Record::from_json(line).unwrap()
}

fn lib_ref(item: &str) -> String {
    format!(r#"{{"library":"{LIB}","item":"{item}","version_req":"^1"}}"#)
}

/// One fixture copy: its kind, copy ID, item ID and the compact JSON of its item, members in declaration
/// order (doc 07 §2.5).
struct Fixture {
    kind: &'static str,
    copy: &'static str,
    item_id: &'static str,
    item: String,
}

impl Fixture {
    /// The copy's compact JSON: the copy envelope, the `sha256` of the item text, then the item's members.
    fn compact(&self) -> String {
        let hash = hash_text(&sha256(self.item.as_bytes()));
        format!(
            r#"{{"$k":"{}","id":"{}","library_id":"{LIB}","item_id":"{}","version":"1.0.0","sha256":"{hash}",{}"#,
            self.kind,
            self.copy,
            self.item_id,
            &self.item[1..]
        )
    }

    fn doc(&self) -> LibDocument {
        LibDocument::from_json(&self.compact()).unwrap()
    }
}

/// The fixtures: 2904602 with `mech` (W×H×D, `ts35x7_5`, rail offset), an alternative and a macro link;
/// PT 2.5-TWIN with the clamp members; a contactor; an enclosure, a duct, a rail and a mounting
/// plate section; a configured product with components; a CPU with bus ports and an interlinking block with supply
/// groups, each with members and words of a newer format, which the hash covers too; a manufacturer and a macro.
fn fixtures() -> Vec<Fixture> {
    let mfr = lib_ref("0f7b2c94-5d3a-5e81-a6f9-2b8c0e4d7a13");
    let f = |kind, copy, item_id, item: String| Fixture {
        kind,
        copy,
        item_id,
        item,
    };
    vec![
        f(
            "part",
            "e5d2a8f1-0c37-5b94-8e6a-4f1d93c7b025",
            "8b42c7d9-1e06-5a3f-b8d5-6c0e2f9a4b71",
            format!(
                r#"{{"meta":{{"key":"pxc.2904602","licence":"CC0-1.0"}},"manufacturer":{mfr},"part_number":"2904602","description":{{"en-GB":"Power supply 1 AC / 24 V DC, 20 A"}},"cp_pattern":[{{"idx":0,"designation":"L"}},{{"idx":1,"designation":"N"}}],"mech":{{"width":60000000,"height":130000000,"depth":125000000,"mount_kind":"ts35x7_5","rail_offset":[30000000,65000000],"clearance":{{"top":50000000,"bottom":50000000}},"front_2d":[[[0,0],[60000000,0],[60000000,130000000],[0,130000000]]],"mass":1100}},"alternatives":[{{"part":{},"kind":"successor"}}],"macros":[{{"rep_type":"multi_line","macro":{}}}]}}"#,
                lib_ref("3c1e8a52-7d94-5b06-a2f8-9e0b4c6d1f37"),
                lib_ref("d2c8a5e1-7b40-5f93-8e6d-0a3b9f1c4e57")
            ),
        ),
        f(
            "part",
            "a07c4e19-d25b-5f83-9c16-4e8b0d7a2f35",
            "61b3e9d0-4a27-5c8f-9e15-b2d7a0c4f683",
            format!(
                r#"{{"kind":"terminal","manufacturer":{mfr},"part_number":"3209549","type_designation":"PT 2.5-TWIN","cp_pattern":[{{"idx":0,"designation":"1","clamp_type":"push_in","csa_min":"0.14","csa_max":"4","max_conductors":2,"twin_ferrule":true}},{{"idx":1,"designation":"1","clamp_type":"push_in","csa_min":"0.14","csa_max":"4"}}]}}"#
            ),
        ),
        f(
            "part",
            "2f9d4b61-8e03-5a7c-b5d1-0c6e3a9f2b48",
            "74e0c2a9-1b6d-5f38-8a4e-d9c3f5b7021e",
            format!(
                r#"{{"manufacturer":{mfr},"part_number":"K-2C-24VDC","cp_pattern":[{{"idx":0,"designation":"A1"}},{{"idx":1,"designation":"A2"}},{{"idx":2,"designation":"13"}},{{"idx":3,"designation":"14"}},{{"idx":4,"designation":"21"}},{{"idx":5,"designation":"22"}}]}}"#
            ),
        ),
        f(
            "part",
            "9a4c7e02-3d18-5b6f-a0e9-5f2b8d1c7e64",
            "c3f81d5a-6e29-5047-b8c2-1a9e4d7f0b35",
            format!(
                r#"{{"kind":"enclosure","manufacturer":{mfr},"part_number":"ENCL-600x600x250","sections":{{"enclosure":{{"width":600000000,"height":600000000,"depth":250000000,"wall":1500000,"plate":{}}}}}}}"#,
                lib_ref("e8b2a4f6-0c73-5d19-9f5e-3b7c1d0a6e82")
            ),
        ),
        f(
            "part",
            "5e1b9d73-a246-5c08-8f3d-7c0a2e6b4f91",
            "0d6a3f8c-2b95-5e71-a4c0-8f1e7b3d5a26",
            format!(
                r#"{{"kind":"duct","manufacturer":{mfr},"part_number":"DUCT-60x80","unit":"m","sections":{{"duct":{{"inner_width":56000000,"inner_height":76000000,"slot_pitch":12500000}}}}}}"#
            ),
        ),
        f(
            "part",
            "b7d03e5a-91c4-5f26-8e0b-4a6c2f9d1e73",
            "f4a9c1e7-5d30-5b82-9c6f-0e2d8b4a7c15",
            format!(
                r#"{{"kind":"rail","manufacturer":{mfr},"part_number":"NS 35/7,5 PERF 2000MM","sections":{{"rail":{{"profile":"ts35x7_5","stock_length":2000000000}}}}}}"#
            ),
        ),
        f(
            "part",
            "1c8e5f2b-7a09-5d43-b6e1-9d3f0c7a2b58",
            "e8b2a4f6-0c73-5d19-9f5e-3b7c1d0a6e82",
            format!(
                r#"{{"kind":"mounting_plate","manufacturer":{mfr},"part_number":"PLATE-535x575","sections":{{"mounting_plate":{{"width":535000000,"height":575000000,"thickness":3000000}}}}}}"#
            ),
        ),
        f(
            "part",
            "6f2a8c4e-0d57-5b91-a3e8-c1b7d5f9e026",
            "a85d2c09-3f7e-5146-9b2a-6e0d4c8f1b73",
            format!(
                r#"{{"kind":"configured","manufacturer":{mfr},"part_number":"CFG-K2C-X2","configured":{{"order_code":"K-2C-24VDC+2xPT","components":[{{"part":{},"qty":"1"}},{{"part":{},"qty":"2"}}]}}}}"#,
                lib_ref("74e0c2a9-1b6d-5f38-8a4e-d9c3f5b7021e"),
                lib_ref("61b3e9d0-4a27-5c8f-9e15-b2d7a0c4f683")
            ),
        ),
        f(
            "part",
            "3d7e1a95-2c48-5b06-9f1d-8a4c0e6b2f73",
            "c19f4b62-7e03-5a8d-b4c5-1e9a0d3f6b28",
            format!(
                r#"{{"manufacturer":{mfr},"part_number":"CPU-DP","sections":{{"plc":{{"role":"station"}},"bus":{{"ports":[{{"interface":"DP","bus":"profibus_dp","role":"master","termination":"off","connector":"sub_d9","address_range":{{"min":1,"max":125}},"signals":{{"B":"3"}}}},{{"interface":"X9","bus":"sercos","role":"observer","termination":"auto"}}],"rates":[9600,12000000]}}}}}}"#
            ),
        ),
        f(
            "part",
            "5e2b8c41-9d07-5f36-a1c8-4b7e0d2f9a65",
            "a83c1f70-4b29-5e6d-8c05-7f1a3e9b0d42",
            format!(
                r#"{{"manufacturer":{mfr},"part_number":"550208","sections":{{"plc":{{"role":"station","supply_groups":[{{"kind":"electronics","cps":{{"l_plus":"4","m":"2"}}}},{{"kind":"load","cps":{{"l_plus":"5","m":"1"}},"feeds":"outputs","fuse":"2 A"}},{{"kind":"sensor","cps":{{"l_plus":"7","m":"6"}}}}],"earth":{{"pin":"3"}}}}}}}}"#
            ),
        ),
        f(
            "manufacturer",
            "1e9b4c07-3a62-5d8f-b0e5-7c2d8a4f9b16",
            "0f7b2c94-5d3a-5e81-a6f9-2b8c0e4d7a13",
            r#"{"meta":{"key":"ew.mfr.eaton","licence":"CC0-1.0"},"key":"EATON","name":"Eaton","aliases":["Eaton / Holec"],"brands":["Holec"]}"#
                .to_owned(),
        ),
        f(
            "macro",
            "a6e3f0b8-5d12-5c79-9b4a-1e8d7c2f0a63",
            "d2c8a5e1-7b40-5f93-8e6d-0a3b9f1c4e57",
            r#"{"meta":{"key":"ew.macro.psu-block","licence":"CC0-1.0"},"name":{"en-GB":"PSU block"},"kind":"window","variants":[{"rep_type":"multi_line","key":"A","fragment":{"format":"ew-fragment v1","records":[]}}],"variables":[{"name":"counter","ty":"tag_counter","bindings":[{"record":"00000000-0000-5000-8000-000000000001","field":"device.tag.counter"}],"default":1}],"groups":[{"name":"fuses","members":["00000000-0000-5000-8000-000000000002"],"include":"with_fuses"}],"value_sets":[{"name":"1","values":{"counter":1}}],"thumbnail":"sha256:0000000000000000000000000000000000000000000000000000000000000000"}"#
                .to_owned(),
        ),
    ]
}

/// Every fixture copy is canonical, its `sha256` is the hash of its item's compact JSON, and it is written
/// to `lib/<kind dir>/<copy id>.json` and read back unchanged, with no finding and nothing to rewrite.
#[test]
fn every_fixture_copy_round_trips_with_the_hash_of_its_compact_json() {
    let fixtures = fixtures();
    let docs: Vec<LibDocument> = fixtures.iter().map(Fixture::doc).collect();
    for (fixture, doc) in fixtures.iter().zip(&docs) {
        assert_eq!(
            serde_json::to_string(doc).unwrap(),
            fixture.compact(),
            "not canonical"
        );
        assert_eq!(
            library_copy_hash(doc),
            Some(sha256(fixture.item.as_bytes())),
            "{} {}",
            fixture.kind,
            fixture.copy
        );
        let dir = match fixture.kind {
            "part" => "parts",
            "manufacturer" => "manufacturers",
            _ => "macros",
        };
        assert_eq!(
            lib_file(doc).unwrap().as_str(),
            format!("lib/{dir}/{}.json", fixture.copy)
        );
    }
    let (files, loaded) = write_and_read(&[record(PAGE)], &docs);
    assert!(loaded.findings.is_empty(), "{:?}", loaded.findings);
    assert!(loaded.rewrite.is_empty(), "{:?}", loaded.rewrite);
    assert!(loaded.opaque.is_empty() && loaded.kept_docs.is_empty());
    assert_eq!(loaded.lib.len(), docs.len());
    for doc in &docs {
        assert!(loaded.lib.contains(doc), "{:?} not loaded", doc.kind());
        let path = lib_file(doc).unwrap();
        assert_eq!(files[&path], lib_document_text(doc).unwrap().into_bytes());
    }
}

/// The file half: a `macro_instance` line lives in its page's file and is written at rank 46, after the
/// structure box (44) and the embedded report block (45), and reads back unchanged.
#[test]
fn a_macro_instance_line_round_trips_in_its_page_file_at_rank_46() {
    let records = [
        record(MACRO_INSTANCE),
        record(REPORT_BLOCK),
        record(STRUCTURE_BOX),
        record(PAGE),
    ];
    let page_file = format!("pages/{PAGE_ID}.jsonl");
    let anchors = ew_format::RecordAnchors::new(&records);
    assert_eq!(record_file(&records[0], &anchors).unwrap().as_str(), page_file);
    let (files, loaded) = write_and_read(&records, &[]);
    let text = String::from_utf8(files[&p(&page_file)].clone()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines, [PAGE, STRUCTURE_BOX, REPORT_BLOCK, MACRO_INSTANCE]);
    assert!(loaded.findings.is_empty(), "{:?}", loaded.findings);
    assert!(loaded.rewrite.is_empty());
    assert!(loaded.records.contains(&record(MACRO_INSTANCE)));
    assert_eq!(record_line(&record(MACRO_INSTANCE)).unwrap(), MACRO_INSTANCE);
}

/// A copy as a build before its members were typed wrote it: `take` moves them to the `extra` that kept them, written
/// after the typed members and in byte-wise order inside; the copy hash was taken over that text.
fn as_an_older_build_wrote(
    fixture: &Fixture,
    take: impl FnOnce(&mut ew_schema::Part, fn(serde_json::Value) -> serde_json::Value),
) -> LibDocument {
    let mut doc = fixture.doc();
    let LibDocument::Part(copy) = &mut doc else {
        panic!("a part");
    };
    // a `Value` holds its members byte-wise, as the older build's `extra` did
    take(&mut copy.item, |v| serde_json::from_str(&v.to_string()).unwrap());
    copy.sha256 = Sha256(sha256(serde_json::to_string(&copy.item).unwrap().as_bytes()));
    doc
}

/// The old file opens with the members typed, is reported not canonical (info) and rewritten at the next
/// save; its stored `sha256`, taken over the byte-wise order, is reported by EW-CORE-014 (accepted within
/// 0.1).
#[test]
fn a_part_an_older_build_wrote_reads_typed_and_is_rewritten_canonically() {
    use serde_json::to_value;
    let fixtures = fixtures();
    let of = |number: &str| fixtures.iter().find(|f| f.item.contains(number)).unwrap();
    let (supply, cpu) = (of("2904602"), of("CPU-DP"));
    let mechanical = as_an_older_build_wrote(supply, |item, byte_wise| {
        let mech = to_value(item.mech.take().unwrap()).unwrap();
        let alternatives = to_value(std::mem::take(&mut item.alternatives)).unwrap();
        let macros = to_value(std::mem::take(&mut item.macros)).unwrap();
        for (name, value) in [("alternatives", alternatives), ("macros", macros), ("mech", mech)] {
            item.extra.insert(name.into(), byte_wise(value));
        }
    });
    let bus = as_an_older_build_wrote(cpu, |item, byte_wise| {
        let bus = to_value(item.sections.bus.take().unwrap()).unwrap();
        item.sections.extra.insert("bus".into(), byte_wise(bus));
    });
    for (fixture, old_doc, byte_wise) in [
        (
            supply,
            mechanical,
            r#""clearance": {"bottom": 50000000, "top": 50000000}"#,
        ),
        (cpu, bus, r#""address_range": {"max": 125, "min": 1}"#),
    ] {
        let old_text = lib_document_text(&old_doc).unwrap();
        assert!(old_text.contains(byte_wise), "{old_text}");
        let path = lib_file(&old_doc).unwrap();
        let loaded = load(
            None,
            &Files::from([(path.clone(), old_text.clone().into_bytes())]),
            &Limits::default(),
        );
        let found: Vec<(FindingKind, Severity)> =
            loaded.findings.iter().map(|f| (f.kind, f.severity())).collect();
        assert_eq!(
            found,
            [
                (FindingKind::LibraryHash, Severity::Warning),
                (FindingKind::NonCanonical, Severity::Info)
            ],
            "{path}"
        );
        assert_eq!(loaded.findings[0].code(), Some("EW-CORE-014"));
        assert!(loaded.rewrite.contains(&path), "{path} is not rewritten");
        assert!(!loaded.read_only);
        let ([LibDocument::Part(copy)], LibDocument::Part(expected), LibDocument::Part(old)) =
            (loaded.lib.as_slice(), fixture.doc(), &old_doc)
        else {
            panic!("one part: {:?}", loaded.lib);
        };
        // typed, nothing left in `extra`; only the stored hash is the old one
        assert_eq!(copy.item, expected.item);
        assert_eq!(copy.sha256, old.sha256);
        // the rewrite writes the canonical text of the typed document
        let rewritten = lib_document_text(&loaded.lib[0]).unwrap();
        assert_ne!(rewritten, old_text);
        assert_eq!(LibDocument::from_json(&rewritten).unwrap(), loaded.lib[0]);
    }
}

/// When the byte-wise order of an old file already is the canonical one (a single new member after the last
/// typed one, itself with one member), the file reads clean and its hash still matches: nothing to rewrite.
#[test]
fn an_old_part_whose_order_agrees_reads_clean() {
    let item = r#"{"manufacturer":{"library":"6a1d0f3e-8b25-5c74-9e1a-d3f60b8c2e47","item":"0f7b2c94-5d3a-5e81-a6f9-2b8c0e4d7a13","version_req":"^1"},"part_number":"2904602","mech":{"mass":1100}}"#;
    let fixture = Fixture {
        kind: "part",
        copy: "e5d2a8f1-0c37-5b94-8e6a-4f1d93c7b025",
        item_id: "8b42c7d9-1e06-5a3f-b8d5-6c0e2f9a4b71",
        item: item.to_owned(),
    };
    let doc = fixture.doc();
    let path = lib_file(&doc).unwrap();
    let mut files = Files::new();
    files.insert(path, lib_document_text(&doc).unwrap().into_bytes());
    let loaded = load(None, &files, &Limits::default());
    assert!(loaded.findings.is_empty(), "{:?}", loaded.findings);
    assert!(loaded.rewrite.is_empty());
}

/// The contactor as an earlier version stored it: a list of its contacts beside its pieces, before the mechanical data,
/// and the hash of its item with that list.
fn with_a_list_of_contacts(description: &str) -> (LibDocument, Fixture) {
    let mut fixture = fixtures().swap_remove(2);
    fixture.item = fixture.item.replace(
        r#""cp_pattern""#,
        &format!(r#""description":{{"en-GB":"{description}"}},"cp_pattern""#),
    );
    let now = fixture.doc();
    let end = fixture.item.len() - 1;
    fixture.item.insert_str(
        end,
        r#","contacts":[{"kind":"no","cps":["13","14"]},{"kind":"nc","cps":["21","22"]}]"#,
    );
    (now, fixture)
}

/// A part stored with a list of contacts loses it in every reader, its hash that of what is left (doc 07 §2.5): the
/// loader reports nothing and writes the file at the next save, a document it keeps verbatim included, and a merge with a
/// side that has no list more asks nothing.
#[test]
fn a_stored_list_of_contacts_goes_without_a_finding() {
    let (now, older) = with_a_list_of_contacts("Contactor");
    let path = lib_file(&now).unwrap();
    let pretty = |f: &Fixture| ew_format::pretty(&f.compact()).into_bytes();
    let read = |bytes: Vec<u8>| load(None, &Files::from([(path.clone(), bytes)]), &Limits::default());
    let loaded = read(pretty(&older));
    let parts = |l: &ew_format::Loaded| -> Vec<String> {
        (l.findings.iter())
            .filter(|f| f.file.as_ref() == Some(&path))
            .map(|f| format!("{:?} {}", f.kind, f.message))
            .collect()
    };
    assert_eq!(parts(&loaded), Vec::<String>::new());
    assert_eq!(loaded.lib, std::slice::from_ref(&now));
    assert!(loaded.migrated.contains(&path) && loaded.rewrite.is_empty());

    // A document with a variant that does not read is kept as its text: without the list too.
    let mut broken = with_a_list_of_contacts("Contactor").1;
    let end = broken.item.len() - 1;
    (broken.item).insert_str(
        end,
        r#","tech_data":[{"key":"rated_current","value":{"value":9}}]"#,
    );
    let kept = read(pretty(&broken)).kept_docs;
    assert_eq!(kept.len(), 1, "the case: a value that does not read");
    let text = String::from_utf8(kept[0].text.clone()).unwrap();
    assert!(!text.contains("contacts"), "{text}");

    // One side saved the part as it is by this version, the other edited it by the earlier one: the edit is taken, no
    // conflict is held on the hash.
    let (edited, edited_older) = with_a_list_of_contacts("Edited");
    let edited = lib_document_text(&edited).unwrap();
    let [older, edited_older] = [&older, &edited_older].map(|f| String::from_utf8(pretty(f)).unwrap());
    let saved = lib_document_text(&now).unwrap();
    for (ours, theirs) in [(&saved, &edited_older), (&edited_older, &saved)] {
        let [base, ours, theirs] =
            [&older, ours, theirs].map(|t| ew_format::MergeSide::current(t.as_bytes()));
        let merged = ew_format::merge_file(
            path.as_str(),
            base,
            ours,
            theirs,
            &Limits::default(),
            &ew_format::MIGRATIONS,
        );
        assert_eq!(merged.conflicts, 0);
        assert_eq!(String::from_utf8(merged.bytes).unwrap(), edited);
    }
}
