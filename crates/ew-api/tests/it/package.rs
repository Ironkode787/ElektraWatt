// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The package for the workshop on the sample (doc 13-package §8): the same bytes twice, a manifest that names every
//! other entry with its hash, the lists as their Excel exports, Contents with the wires without a length, the draft
//! mark on a draft's pages and none on a release's, Without personal data, and a release package refused while an
//! error of the release check stands.

use crate::common;

use std::sync::Arc;

use ew_api::output::{ListFormat, PdfDate, RowExport, RowsOutput, list_output, row_export, workbook_dump};
use ew_api::{PackageAsk, PackageError, PackageMember, Session};
use ew_schema::{Date, Record, RevisionState};
use ew_zip::{Entry, ZipLimits};
use serde_json::json;

/// The package's date in these tests.
const DATE: PdfDate = PdfDate::ymd(2026, 11, 27);

pub(crate) fn ask() -> PackageAsk {
    PackageAsk {
        date: Some(DATE),
        ..PackageAsk::default()
    }
}

/// The package of `s` as asked, its entries read back.
pub(crate) fn package(s: &Session, ask: &PackageAsk) -> (Vec<u8>, Vec<Entry>) {
    let bytes = s
        .package_job(ask)
        .expect("a package")
        .run(None)
        .expect("written")
        .bytes;
    let entries = ew_zip::read(&bytes, &ZipLimits::default()).expect("a ZIP");
    (bytes, entries)
}

pub(crate) fn entry(entries: &[Entry], kind_path: impl Fn(&str) -> bool) -> &Entry {
    entries.iter().find(|e| kind_path(&e.name)).expect("the entry")
}

/// The entries the manifest names of the member kind `kind` (`wire_list`, `pages`), in byte order of their paths.
fn of_kind<'a>(entries: &'a [Entry], kind: &str) -> Vec<&'a Entry> {
    let manifest: serde_json::Value =
        serde_json::from_slice(&entry(entries, |n| n == "manifest.json").data).expect("JSON");
    let paths: Vec<&str> = manifest["members"]
        .as_array()
        .expect("members")
        .iter()
        .filter(|m| m["kind"] == kind)
        .filter_map(|m| m["path"].as_str())
        .collect();
    entries
        .iter()
        .filter(|e| paths.contains(&e.name.as_str()))
        .collect()
}

/// The one entry of the member kind `kind`.
fn one_of_kind<'a>(entries: &'a [Entry], kind: &str) -> &'a Entry {
    match of_kind(entries, kind).as_slice() {
        [e] => e,
        other => panic!("{} entries of {kind}", other.len()),
    }
}

/// The text of every page of the PDF `bytes`.
pub(crate) fn pdf_texts(bytes: &[u8]) -> Vec<String> {
    let bytes: Arc<[u8]> = Arc::from(bytes);
    let pages = ew_scene::pdf_text::pdf_page_labels(Arc::clone(&bytes))
        .expect("a PDF")
        .len();
    (1..=u32::try_from(pages).expect("pages"))
        .map(|p| {
            ew_scene::pdf_text::pdf_page_text(Arc::clone(&bytes), p)
                .expect("the page")
                .runs
                .iter()
                .map(|r| r.text.clone())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect()
}

/// The sample with its revision V1.0 released, the records edited by `edit` first.
fn released(edit: impl FnOnce(&Session, &mut Vec<Record>), without_ways: bool) -> Session {
    let probe = common::sample();
    let (project, mut records, lib) = common::sample_records();
    if without_ways {
        records.retain(|r| !matches!(r, Record::CommittedRoute(_)));
    }
    for r in &mut records {
        if let Record::Revision(rev) = r {
            rev.state = RevisionState::Released;
            rev.date = Some(Date::new(2026, 11, 28).expect("a date"));
        }
    }
    edit(&probe, &mut records);
    common::session_of(project, records, lib)
}

/// -X1031 10 mm further along its rail, after its wires were laid: their ways no longer valid (EW-LAY-011, an error).
fn move_x1031(probe: &Session, records: &mut [Record]) {
    let x1031 = probe.resolve_reference("tag:-X1031").expect("-X1031");
    for r in records.iter_mut() {
        if let Record::Placement(p) = r
            && p.device.as_uuid() == x1031
        {
            p.pose.t[0] = ew_units::Nm(p.pose.t[0].0 + 10_000_000);
        }
    }
}

/// Two packages of the sample are the same bytes; the manifest names every other entry once, with its kind, its size
/// and its SHA-256, in byte order of the paths; the drawings, each workshop list, the label files and the drawings for
/// drilling are there, in their folders; the sample's Contents is as blessed.
#[test]
fn the_package_is_the_same_bytes_twice_and_its_manifest_names_each_entry() {
    let s = common::sample();
    let plan = s.package_plan(&ask());
    assert!(plan.draft() && plan.revision.as_deref() == Some("V1.0"));
    assert_eq!(plan.file_name, "SAMPLE-E V1.0 2026-11-27 draft package.zip");
    let (one, entries) = package(&s, &ask());
    let (two, _) = package(&s, &ask());
    assert!(one == two, "the same bytes");
    // No member holds the clock, which two writes in one second would not show: given a day far from today, every
    // workbook's core properties and every PDF's creation date are that day at midnight.
    let dated = PackageAsk {
        date: Some(PdfDate::ymd(2001, 2, 3)),
        ..PackageAsk::default()
    };
    let (_, old) = package(&s, &dated);
    let (mut books, mut pdfs) = (0, 0);
    for e in &old {
        if e.name.ends_with(".xlsx") {
            let parts = ew_zip::read(&e.data, &ZipLimits::default()).expect("a workbook");
            let core =
                String::from_utf8(entry(&parts, |n| n == "docProps/core.xml").data.clone()).expect("UTF-8");
            for tag in ["created", "modified"] {
                let at = format!(
                    "<dcterms:{tag} xsi:type=\"dcterms:W3CDTF\">2001-02-03T00:00:00Z</dcterms:{tag}>"
                );
                assert!(core.contains(&at), "{}: {core}", e.name);
            }
            books += 1;
        } else if e.name.ends_with(".pdf") {
            let date = b"D:20010203000000";
            assert!(e.data.windows(date.len()).any(|w| w == date), "{}", e.name);
            pdfs += 1;
        }
    }
    assert!(books > 0 && pdfs > 0, "{books} workbooks, {pdfs} PDFs");
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted, "in byte order of the paths");
    let manifest: serde_json::Value =
        serde_json::from_slice(&entry(&entries, |n| n == "manifest.json").data).expect("JSON");
    assert_eq!(manifest["draft"], true);
    assert_eq!(manifest["revision"]["state"], "open");
    assert_eq!(manifest["date"], "2026-11-27");
    let members = manifest["members"].as_array().expect("members");
    let others: Vec<&Entry> = entries.iter().filter(|e| e.name != "manifest.json").collect();
    assert_eq!(members.len(), others.len());
    for e in others {
        let m = members
            .iter()
            .find(|m| m["path"] == e.name.as_str())
            .unwrap_or_else(|| panic!("{} in the manifest", e.name));
        assert_eq!(m["bytes"], e.data.len());
        let hex: String = <sha2::Sha256 as sha2::Digest>::digest(&e.data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(m["sha256"], hex);
    }
    let kinds: Vec<&str> = members.iter().filter_map(|m| m["kind"].as_str()).collect();
    // No release is behind the sample: no rework list is offered, and the package is as it was before it was.
    assert!(
        plan.members.iter().all(|m| m.member != PackageMember::Rework),
        "no rework list without a release"
    );
    for m in std::iter::once(PackageMember::Contents).chain(plan.members.iter().map(|m| m.member)) {
        assert!(kinds.contains(&m.key()), "{} in the package", m.key());
    }
    // Their names and folders are the blessed Contents'.
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let contents = contents.replace(env!("CARGO_PKG_VERSION"), "<version>");
    let expected =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/package/Contents.txt");
    ew_testdir::compare_or_bless(&expected, contents.as_bytes());
}

/// What a person did to a list goes with it in the package and in `ew export bom` (doc 09 §3.8): a row typed into the
/// wire list, the columns chosen for it with a heading of one's own, a wire left out of it on purpose, and the same of
/// the parts list. A list nobody changed keeps its kind's columns. A wire that a second wire list still has stays in.
#[test]
fn a_typed_row_the_chosen_columns_and_a_row_left_out_go_with_a_list() {
    let mut s = Session::new(common::sample().world().model.clone(), Default::default());
    let block = |s: &Session, folio: u32| {
        let q = s.query();
        let found = q
            .report_blocks()
            .iter()
            .find(|(_, b)| b.first_folio == Some(folio));
        found.expect("the list").0
    };
    let (wires, parts) = (block(&s, 907), block(&s, 901));
    let (wire, part) = {
        let q = s.query();
        // The first row's cell of the column `key`, and its records: it goes when all of them are left out.
        let first = |b, key: &str| {
            let set = ew_reports::rows_of(&q, b);
            let i = (set.rows.iter().position(|r| !r.sources.is_empty())).expect("a row");
            let name = ew_reports::csv::row_texts(&q, &set, i)[set.column(key).expect("the column")].clone();
            let records: Vec<String> = set.rows[i].sources.iter().map(ToString::to_string).collect();
            (name, records)
        };
        (first(wires, "no"), first(parts, "part_number"))
    };
    for (of, path, value) in [
        (
            wires,
            "added_rows",
            json!([{"cells": {"no": "Spare", "from": "Bag of 5"}}]),
        ),
        (
            wires,
            "columns",
            json!([{"key": "from", "weight": 2, "heading": {"en-GB": "Start"}}, {"key": "no", "weight": 1}]),
        ),
        (wires, "manual", json!({"exclude": wire.1})),
        (
            parts,
            "added_rows",
            json!([{"cells": {"part_number": "EW-OWN-9", "qty": "3"}}]),
        ),
        (
            parts,
            "columns",
            json!([{"key": "part_number", "weight": 2}, {"key": "qty", "weight": 1}]),
        ),
        (parts, "manual", json!({"exclude": part.1})),
    ] {
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "report_block", "targets": [of.to_string()], "path": path, "value": value}),
        );
    }
    let (_, entries) = package(&s, &ask());
    let list = |kind: &str| workbook_dump(&one_of_kind(&entries, kind).data).expect("a workbook");
    let dump = list("wire_list");
    assert_eq!(dump.lines().nth(1), Some("Start\tNo."), "{dump}");
    assert!(
        dump.lines().any(|l| l == "Bag of 5\tSpare"),
        "the typed row: {dump}"
    );
    let has = |dump: &str| dump.lines().any(|l| l.ends_with(&format!("\t{}", wire.0)));
    assert!(!has(&dump), "wire {} is left out: {dump}", wire.0);
    let q = s.query();
    let whole = q.get::<ew_derive::WireRecordSet>(()).len();
    let bridges = ew_derive::bridge_groups(&q).len();
    // Two head lines, the heading of the bridges and the rows the page has: a wire goes with the devices of its ends.
    let printed = ew_reports::rows_of(&q, wires).data_rows();
    assert_eq!(dump.lines().count(), 2 + 1 + printed, "{dump}");
    assert!(printed < whole + bridges + 1, "the page leaves one out");
    assert!(
        list("cut_list").contains("Part number"),
        "no choice made: the kind's columns"
    );
    let bom = row_export(&q, &RowExport::Bom(ew_api::BomMode::Component), None).expect("the parts list");
    assert_eq!(bom.csv.lines().next(), Some("row,Part number,Qty"), "{}", bom.csv);
    assert!(bom.csv.lines().any(|l| l == "data,EW-OWN-9,3"), "{}", bom.csv);
    let whole = q.get::<ew_derive::BomRows>(ew_api::BomMode::Component).len();
    assert_eq!(
        bom.rows,
        whole - 1 + 1,
        "one part out, the typed row in: {}",
        bom.csv
    );
    let left_out = format!("data,{},", part.0);
    assert!(
        !bom.csv.lines().any(|l| l.starts_with(&left_out)),
        "{left_out} {}",
        bom.csv
    );
    drop(q);

    // A second wire list, which has the wire.
    let (project, mut records, lib) = common::sample_records();
    let mut second = None;
    for r in &mut records {
        if let Record::ReportBlock(b) = r
            && b.first_folio == Some(907)
        {
            let mut other = b.clone();
            other.id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(0x5050_0002));
            other.first_folio = Some(970);
            second = Some(other);
            b.manual = serde_json::from_value(json!({"exclude": wire.1})).expect("a selection");
            b.columns =
                serde_json::from_value(json!([{"key": "from", "weight": 1}, {"key": "no", "weight": 1}]))
                    .expect("columns");
        }
    }
    records.push(Record::ReportBlock(second.expect("The wire list")));
    let (_, entries) = package(&common::session_of(project, records, lib), &ask());
    let dump = workbook_dump(&one_of_kind(&entries, "wire_list").data).expect("a workbook");
    assert!(has(&dump), "wire {} stands in the other list: {dump}", wire.0);
}

/// Each list of the package is the list as Export list… writes it, for people: the wire list's file is the one
/// `list_output` writes, byte for byte, with the columns its page prints (the ends' parts and strip lengths among them,
/// not the engineering columns), no `id` column and no hidden sheet of the round trip; every strip of the sample has
/// its rows in the assembly lists; Contents counts the field wires without a length, with their reason (102.8 and 102.9
/// with the lamp -102E1 moved to +FLD: the sample's own field devices are wired by cables).
#[test]
fn the_lists_are_the_lists_exports_and_contents_counts_the_wires_without_a_length() {
    let s = common::sample_with_field_wires(true);
    let (_, entries) = package(&s, &ask());
    let sheet = |bytes: &[u8]| workbook_dump(bytes).expect("a workbook");
    let q = s.query();
    let RowsOutput::Xlsx(wires) = list_output(
        &q,
        &RowExport::Kind("wire_list".to_owned()),
        None,
        &ListFormat::Xlsx(s.workbook_meta(Some(DATE)).date),
    )
    .expect("The wire list")
    .output
    else {
        panic!("a workbook")
    };
    drop(q);
    let member = one_of_kind(&entries, "wire_list");
    assert!(
        member.data == wires,
        "the wire list's file:\n{}\n---\n{}",
        workbook_dump(&member.data).unwrap_or_default(),
        workbook_dump(&wires).unwrap_or_default()
    );
    let dump = sheet(&member.data);
    let header = dump.lines().nth(1).unwrap_or_default();
    assert!(!dump.contains("[_ew"), "no sheet of the round trip: {dump}");
    assert!(
        header.starts_with("No.\tFrom\tCP at From\tTo\tCP at To\t")
            && header.contains("\tFrom part\tFrom strip length mm\t"),
        "the page's columns, no id: {header}"
    );
    assert!(
        !header.contains("Potential") && !header.contains("Via"),
        "{header}"
    );
    let assembly = sheet(&one_of_kind(&entries, "assembly_list").data);
    for strip in ["-X1011", "-X1021", "-X1031", "-X1041"] {
        assert!(assembly.contains(strip), "{strip}");
    }
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(contents.starts_with('\u{feff}') && contents.contains("\r\n"));
    let site = s
        .package_plan(&ask())
        .without_length
        .into_iter()
        .find(|n| n.why == ew_api::NoLengthWhy::Site)
        .expect("field wires without a length");
    assert!(
        contents.contains(&format!(
            "{} wires have no length because one end of each is made on site ({})",
            site.count,
            site.numbers.join(", ")
        )),
        "{contents}"
    );
}

/// Contents tells two strips of one typed tag in two cabinets apart, as the wire list's first page does (doc 09 §3.6):
/// it said of `-X1021` that both its sides are the cabinet's and that its field side differs per terminal, each of
/// another strip.
#[test]
fn contents_tells_two_strips_of_one_tag_apart() {
    let mut s = common::sample();
    let id = |s: &Session, tag: &str| s.resolve_reference(&format!("tag:{tag}")).expect("the strip");
    let strip = id(&s, "-X1041");
    let field = (s.layout_locations().into_iter())
        .find(|(_, code)| code == "+FLD")
        .map(|(id, _)| id.to_string())
        .expect("the field");
    let part = (s.layout_part_offers("enclosure").into_iter())
        .find(|o| o.number == "EW-GEN-ENC-1" && o.copies.is_empty())
        .expect("the enclosure part")
        .part;
    common::run_cmd(
        &mut s,
        "layout.enclosure.create_from_part",
        serde_json::json!({"location": field, "part": part.to_string()}),
    );
    for (path, value) in [
        ("structure.location", serde_json::json!(field)),
        ("tag.frozen", serde_json::json!({"text": "X1021"})),
    ] {
        common::run_cmd(
            &mut s,
            "fields.set",
            serde_json::json!({"kind": "device", "targets": [strip.to_string()], "path": path, "value": value}),
        );
    }
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let sides: Vec<&str> = contents.lines().filter(|l| l.starts_with("  On ")).collect();
    assert!(
        ["+CAB-X1021", "+FLD-X1021"]
            .iter()
            .all(|t| sides.iter().any(|l| l.contains(t))),
        "{sides:#?}"
    );
    assert!(!sides.iter().any(|l| l.contains(" -X1021")), "{sides:#?}");
}

/// A draft's pages carry the draft mark; the package of a release carries none, and one whose only finding is EW-MFG-001
/// (wires without a length: an info) is written.
#[test]
fn a_drafts_pages_carry_the_mark_and_a_releases_none() {
    let draft = common::sample();
    let (_, entries) = package(&draft, &ask());
    let pages = pdf_texts(&one_of_kind(&entries, "pages").data);
    assert!(!pages.is_empty());
    assert!(pages.iter().all(|p| p.contains("Draft V1.0: not released")));
    let release = released(|_, _| {}, true);
    let plan = release.package_plan(&ask());
    assert!(!plan.draft() && !plan.refused(), "{:?}", plan.errors());
    assert!(plan.findings().iter().any(|f| f.rule == "EW-MFG-001"));
    let (_, entries) = package(&release, &ask());
    let pdf = one_of_kind(&entries, "pages");
    assert!(pdf_texts(&pdf.data).iter().all(|p| !p.contains("Draft")));
    let manifest: serde_json::Value =
        serde_json::from_slice(&entry(&entries, |n| n == "manifest.json").data).expect("JSON");
    assert_eq!(manifest["revision"]["state"], "released");
    assert_eq!(manifest["date"], "2026-11-28", "the release's date");
}

/// Contents speaks to the fitter (doc 13-package §8.2): a finding stands by its rule's title and what it is about, its
/// message with what the designer does at the window staying in the check; the wires without a length say what the
/// fitter does; the label files' columns are said in words beside their names, which stay the label program's. The
/// release whose wires have no ways (EW-MFG-001), in English and in Dutch.
#[test]
fn contents_speaks_to_the_fitter_not_to_the_designer() {
    let release = released(|_, _| {}, true);
    let (_, entries) = package(&release, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let plan = release.package_plan(&ask());
    let finding = plan
        .findings()
        .into_iter()
        .find(|f| f.rule == "EW-MFG-001")
        .expect("EW-MFG-001");
    let title = ew_checks::messages::title("EW-MFG-001", "en-GB").expect("a title");
    assert!(
        contents.contains(&format!(
            "  EW-MFG-001 info: {title}: {}",
            finding.subject_in("en-GB")
        )),
        "{contents}"
    );
    for designer in ["Route gives", "type it", "Enter the lengths", "right-click"] {
        assert!(!contents.contains(designer), "{designer}: {contents}");
    }
    assert!(
        contents.contains("have no length yet and must be measured by the fitter"),
        "{contents}"
    );
    assert!(
        contents.contains(
            "The columns have the names that the label program expects: Text 1 (line 1 of the label)"
        ),
        "{contents}"
    );
    drop(plan);

    let mut dutch = released(|_, _| {}, true);
    common::run_cmd(
        &mut dutch,
        "project.settings.set",
        serde_json::json!({"member": "languages", "value": {"source": "nl-NL"}}),
    );
    let (_, entries) = package(&dutch, &ask());
    let inhoud = String::from_utf8(entry(&entries, |n| n == "Inhoud.txt").data.clone()).expect("UTF-8");
    assert!(inhoud.contains("de monteur worden gemeten"), "{inhoud}");
    assert!(
        inhoud.contains("De kolommen hebben de namen die het labelprogramma verwacht: ")
            && inhoud.contains("For (waar het hoort)"),
        "{inhoud}"
    );
    for designer in ["Routeren geeft", "typ ze", "Klik er met rechts"] {
        assert!(!inhoud.contains(designer), "{designer}: {inhoud}");
    }
}

/// A wire of no cabinet the package builds is not the fitter's to measure (doc 13-package §8.6): with the door's push
/// buttons -102S1 and -102S2 moved to +FLD and no way laid, their wire 102.3 runs inside +FLD, and Contents says where
/// it lies, in English and in Dutch, where the cabinet's wires say the fitter measures them.
#[test]
fn contents_says_a_wire_outside_the_built_cabinets_is_not_the_fitters_to_measure() {
    let in_field = |language: Option<&str>| {
        let probe = common::sample();
        let q = probe.query();
        let buttons: Vec<_> = q
            .devices()
            .iter()
            .filter(|(d, _)| ["-102S1", "-102S2"].contains(&ew_derive::short_tag(&q, *d).as_str()))
            .map(|(d, _)| d)
            .collect();
        assert_eq!(buttons.len(), 2, "the sample's door push buttons");
        let field = q
            .structure_nodes()
            .iter()
            .find(|(_, n)| n.code.as_str() == "FLD")
            .map(|(id, _)| id)
            .expect("+FLD");
        drop(q);
        let (mut project, mut records, lib) = common::sample_records();
        records.retain(|r| !matches!(r, Record::CommittedRoute(_)));
        for r in &mut records {
            if let Record::Device(d) = r
                && buttons.contains(&d.id)
            {
                d.structure.location = Some(ew_schema::Slot::Node(field));
            }
        }
        if let Some(language) = language {
            project.languages =
                Some(serde_json::from_value(serde_json::json!({"source": language, "others": []})).unwrap());
        }
        common::session_of(project, records, lib)
    };
    let s = in_field(None);
    let elsewhere = s
        .package_plan(&ask())
        .without_length
        .into_iter()
        .find(|n| n.why == ew_api::NoLengthWhy::NotLaid && n.cabinet.is_none())
        .expect("wires of no cabinet");
    assert!(elsewhere.numbers.iter().any(|n| n == "102.3"), "{elsewhere:?}");
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let line = contents
        .lines()
        .find(|l| l.contains("102.3"))
        .expect("the line of 102.3");
    assert!(
        line.ends_with(&format!(
            "not both in a cabinet in this package ({}).",
            elsewhere.numbers.join(", ")
        )),
        "{contents}"
    );
    assert!(!line.contains("the fitter"), "{line}");
    let (_, entries) = package(&in_field(Some("nl-NL")), &ask());
    let inhoud = String::from_utf8(entry(&entries, |n| n == "Inhoud.txt").data.clone()).expect("UTF-8");
    assert!(
        inhoud.contains("niet allebei in een kast van dit pakket zitten"),
        "{inhoud}"
    );
}

/// The contactor -102Q1 of the sample's cabinet without a location, and no way laid: its wires are made in the shop, so
/// the wire list of the one cabinet prints neither end with +CAB, as if the wire left it; the cut list says that -102Q1 has no
/// location where it would say only that the length is missing, and Contents says so of the cabinet's wires.
#[test]
fn a_wire_to_a_device_without_a_location_stays_in_the_cabinet_and_the_lists_say_why_it_has_no_length() {
    let probe = common::sample();
    let q = probe.query();
    let contactor = q
        .devices()
        .iter()
        .find(|(d, _)| ew_derive::short_tag(&q, *d) == "-102Q1")
        .map(|(d, _)| d)
        .expect("-102Q1");
    drop(q);
    let (project, mut records, lib) = common::sample_records();
    records.retain(|r| !matches!(r, Record::CommittedRoute(_)));
    for r in &mut records {
        if let Record::Device(d) = r
            && d.id == contactor
        {
            d.structure.location = Some(ew_schema::Slot::None);
        }
    }
    let s = common::session_of(project, records, lib);
    let lines = |kind: &str| {
        let q = s.query();
        ew_api::output::row_export(&q, &RowExport::Kind(kind.to_owned()), None)
            .unwrap_or_else(|e| panic!("{kind}: {e}"))
            .csv
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let q = s.query();
    let list = ew_reports::project_rows(&q, &ew_schema::ReportKind::WireList, None).expect("The wire list");
    let wires: Vec<String> = (0..list.rows.len())
        .map(|i| ew_reports::csv::window_texts(&q, &list, i).join(","))
        .filter(|l| l.contains("-102Q1,"))
        .collect();
    drop(q);
    assert!(!wires.is_empty());
    assert!(wires.iter().all(|l| !l.contains("+CAB")), "{wires:#?}");
    let cut = lines("cut_list");
    assert!(
        cut.iter()
            .any(|l| l.contains("length missing: -102Q1 has no location")),
        "{cut:#?}"
    );
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(
        contents.contains("has no location. They must be measured by the fitter."),
        "{contents}"
    );
}

/// Without personal data no entry names a party marked as personal data (the sample's panel builder, and its end user
/// marked so here, whom the title blocks print); with them kept, the drawings name the end user; the session keeps both.
#[test]
fn without_personal_data_no_entry_names_the_personal_parties() {
    let mut s = common::sample();
    let mut parties = serde_json::to_value(&s.query().project().parties).expect("the parties");
    for p in parties.as_array_mut().expect("a list") {
        if p["role"] == "end_user" {
            p["personal_data"] = serde_json::Value::Bool(true);
        }
    }
    let project = s.query().project().id.to_string();
    common::run_cmd(
        &mut s,
        "fields.set",
        serde_json::json!({"kind": "project", "targets": [project], "path": "parties", "value": parties}),
    );
    let named = |entries: &[Entry], party: &str| {
        entries.iter().any(|e| {
            if e.name.ends_with(".pdf") {
                pdf_texts(&e.data).iter().any(|p| p.contains(party))
            } else if e.name.ends_with(".xlsx") {
                workbook_dump(&e.data).is_ok_and(|d| d.contains(party))
            } else {
                String::from_utf8_lossy(&e.data).contains(party)
            }
        })
    };
    let (_, kept) = package(&s, &ask());
    assert!(
        named(&kept, "Sample End User"),
        "the kept drawings name the end user"
    );
    let ask = PackageAsk {
        omit_personal: true,
        ..ask()
    };
    let (_, left_out) = package(&s, &ask);
    for party in ["Sample End User", "Sample Panel Builder"] {
        assert!(!named(&left_out, party), "{party}");
    }
    assert!(named(&left_out, "Sample Customer"), "a party not marked stays");
    let manifest: serde_json::Value =
        serde_json::from_slice(&entry(&left_out, |n| n == "manifest.json").data).expect("JSON");
    assert_eq!(manifest["personal_data"], "left_out");
    let parties = serde_json::to_string(&s.query().project().parties).expect("JSON");
    assert!(parties.contains("Sample End User"), "the session keeps it");
}

/// A release package is refused while an error of the release check stands, naming it: -X1031 moved after its wires
/// were laid, so their ways no longer valid (EW-LAY-011). The refusal carries the findings, so a Dutch window says it in
/// Dutch and the command line in English.
#[test]
fn a_release_package_with_an_open_error_is_refused_naming_it() {
    let s = released(|probe, records| move_x1031(probe, records), false);
    let plan = s.package_plan(&ask());
    assert!(plan.refused());
    match s.package_job(&ask()) {
        Err(e @ PackageError::Refused(_)) => {
            let english = e.to_string();
            assert!(english.contains("are out of"), "{english}");
            assert!(
                english.contains("stop a release package") || english.contains("stops a release package")
            );
            let dutch = e.words("nl-NL");
            assert!(
                dutch.contains("houd") && dutch.contains("vrijgavepakket tegen: "),
                "{dutch}"
            );
            assert!(!dutch.contains("are out of"), "{dutch}");
        }
        other => panic!("refused: {other:?}"),
    }
}

/// The sample's workshop stock without the parts `drop` picks, as the `stock` of `workshop.stock`.
fn stock_without(s: &Session, drop: impl Fn(&ew_schema::Part) -> bool) -> Vec<serde_json::Value> {
    let q = s.query();
    q.project()
        .settings
        .workshop
        .stock
        .iter()
        .filter(|r| q.parts().get(r.copy).is_some_and(|c| !drop(&c.item)))
        .map(|r| serde_json::json!({"copy": r.copy.to_string()}))
        .collect()
}

/// A marker of one's own (owner, 2026-11-26): a stock without a marker that marks cables (the sample's without the
/// generic one) makes the label files' row say so; a cable marker made here and added to the stock prints the cable
/// markers, the line goes, and the package's cable markers' file names the part.
#[test]
fn a_cable_marker_of_ones_own_prints_the_cable_markers() {
    let mut s = common::sample();
    let without = stock_without(&s, |p| {
        p.sections
            .marker
            .as_ref()
            .is_some_and(|m| m.marks == ew_schema::MarkTarget::Cable)
    });
    common::run_cmd(
        &mut s,
        "workshop.stock",
        serde_json::json!({"stock": without, "copies": []}),
    );
    let lacks = |s: &Session| {
        s.package_plan(&ask())
            .members
            .into_iter()
            .find(|m| m.member == PackageMember::Labels)
            .expect("the label files")
            .lacks
    };
    assert_eq!(lacks(&s).len(), 1, "the cable markers lack a marker part");
    let (part, mut doc) = common::wire_part(0x7301, "MY-CM-16", "1.5", &serde_json::json!(["BK"]));
    doc["kind"] = serde_json::json!("marker");
    doc["sections"] = serde_json::json!({"marker": {"marks": "cable", "lines": 1, "chars": 16}});
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = serde_json::json!(
        ew_schema::Sha256(ew_format::library_copy_hash(&parsed).expect("a hash")).to_string()
    );
    let mut stock = serde_json::to_value(&s.query().project().settings.workshop.stock).expect("the stock");
    stock
        .as_array_mut()
        .expect("a list")
        .push(serde_json::json!({"copy": part.to_string()}));
    common::run_cmd(
        &mut s,
        "workshop.stock",
        serde_json::json!({"stock": stock, "copies": [doc]}),
    );
    assert!(lacks(&s).is_empty());
    let (_, entries) = package(&s, &ask());
    let labels = of_kind(&entries, "labels");
    assert!(
        labels.iter().any(|e| e.name.contains("MY-CM-16")),
        "{:?}",
        labels.iter().map(|e| &e.name).collect::<Vec<_>>()
    );
}

/// A project in Dutch names its package's folders and files in Dutch: `Inhoud.txt`, `Lijsten/` and each list by its
/// kind's Dutch name, as Report block… names it; its Contents says what stood in Dutch, the severity too (a draft whose
/// -X1031 moved after its wires were laid: EW-LAY-011, an error, "fout").
#[test]
fn a_dutch_project_names_its_files_in_dutch() {
    let probe = common::sample();
    let (project, mut records, lib) = common::sample_records();
    move_x1031(&probe, &mut records);
    let mut s = common::session_of(project, records, lib);
    common::run_cmd(
        &mut s,
        "project.settings.set",
        serde_json::json!({"member": "languages", "value": {"source": "nl-NL"}}),
    );
    let (_, entries) = package(&s, &ask());
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"Inhoud.txt"), "{names:?}");
    // The revision stands in each name, as in the drawings'.
    assert!(
        names.contains(&"Lijsten/SAMPLE-E V1.0 Draadlijst.xlsx"),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("Boortekeningen/")),
        "{names:?}"
    );
    let contents = String::from_utf8(entry(&entries, |n| n == "Inhoud.txt").data.clone()).expect("UTF-8");
    assert!(contents.contains("  EW-LAY-011 fout: "), "{contents}");
    // Its Excel lists name their sheets in Dutch too (decision 26); the label files say in Dutch what they are printed
    // on and where a label goes, and Contents which cabinet the package builds.
    let wires = workbook_dump(&entry(&entries, |n| n == "Lijsten/SAMPLE-E V1.0 Draadlijst.xlsx").data)
        .expect("a workbook");
    assert!(wires.starts_with("[Draadlijst]\n"), "{wires}");
    for words in [
        "Dit pakket is bedoeld om +CAB te bouwen. Niet erin gemonteerd",
        "de apparaten van +FLD (-103M1, -104B1, -201B1, -201B2, -201B3, -201B4, -201M1, -201M2)",
        "labels op EW-GEN-MRK-1, Draadmerker, 2 regels van 12 tekens. Eén aan elk eind van een draad",
    ] {
        assert!(contents.contains(words), "{words}: {contents}");
    }
}

/// Without personal data on a released revision changes nothing but the parties left out (doc 13-package §8.7): the
/// copy is no edit of the project, so no revision opens in it. Every page and every drawing for drilling read the
/// released V1.0 and none a draft or a V2.0; the manifest and Contents say V1.0 released; and every member is the same
/// bytes as the package with personal data, the manifest aside, but for the one personal party the sample prints: its
/// panel builder, on the cover.
#[test]
fn without_personal_data_a_release_stays_the_release() {
    let s = released(|_, _| {}, false);
    let kept = package(&s, &ask()).1;
    let omit = PackageAsk {
        omit_personal: true,
        ..ask()
    };
    let (_, left_out) = package(&s, &omit);
    for e in &left_out {
        if e.name.ends_with(".pdf") {
            for page in pdf_texts(&e.data) {
                assert!(
                    !page.contains("V2.0") && !page.contains("Draft"),
                    "{}: {page}",
                    e.name
                );
            }
        }
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&entry(&left_out, |n| n == "manifest.json").data).expect("JSON");
    assert_eq!(manifest["revision"]["state"], "released");
    assert_eq!(manifest["revision"]["label"], "V1.0");
    let contents = String::from_utf8(entry(&left_out, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(
        contents.contains("revision V1.0, released on 2026-11-28"),
        "{contents}"
    );
    assert_eq!(kept.len(), left_out.len());
    // The sample's panel builder is a personal party, and the cover prints the company's name: that line alone is left
    // out of the drawings.
    let personal = "Sample Panel Builder";
    let lines = |page: &str, without: bool| -> Vec<String> {
        (page.lines())
            .filter(|l| !(without && *l == personal))
            .map(str::to_owned)
            .collect()
    };
    for (a, b) in kept.iter().zip(&left_out) {
        assert_eq!(a.name, b.name);
        if a.name == "manifest.json" || a.data == b.data {
            continue;
        }
        assert!(a.name.ends_with(".pdf"), "{} differs", a.name);
        let (with, without) = (pdf_texts(&a.data), pdf_texts(&b.data));
        assert!(
            with.iter().any(|p| p.lines().any(|l| l == personal)),
            "{}",
            a.name
        );
        assert_eq!(with.len(), without.len(), "{}", a.name);
        for (p, q) in with.iter().zip(&without) {
            assert_eq!(lines(p, true), lines(q, false), "{}", a.name);
        }
    }
}

/// A project without a panel layout: Route lays none of its wires, so Contents counts every wire without a length under
/// that reason, and the release check names none of them (no EW-MFG-001).
#[test]
fn a_project_without_a_layout_counts_its_wires_without_a_length() {
    let (project, mut records, lib) = common::sample_records();
    // The layout's records go, and what shows them on a page (a surface's view, a legend).
    records.retain(|r| {
        r.kind()
            .is_none_or(|k| ew_schema::Kind::file_rule(k) != ew_schema::FileRule::LayoutFile)
            && !matches!(r, Record::PageItem(i) if format!("{:?}", i.kind).starts_with("SurfaceView"))
            && !matches!(r, Record::ReportBlock(b) if b.layout_page.is_some())
    });
    let s = common::session_of(project, records, lib);
    let plan = s.package_plan(&ask());
    let none = plan
        .without_length
        .iter()
        .find(|n| n.why == ew_api::NoLengthWhy::NoLayout)
        .expect("the wires of a project without a layout");
    assert!(!none.in_a_finding());
    assert!(plan.findings().iter().all(|f| f.rule != "EW-MFG-001"));
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(
        contents.contains(&format!(
            "{} wires have no length yet and must be measured by the fitter",
            none.count
        )),
        "{contents}"
    );
    // Without a rail the assembly list holds the strips alone; the sample's says where each device goes as well.
    let line = |c: &str| {
        c.lines()
            .find(|l| l.contains("Assembly lists.xlsx"))
            .map(str::to_owned)
            .unwrap_or_default()
    };
    assert!(line(&contents).ends_with(" strips."), "{contents}");
    let (_, sample) = package(&common::sample(), &ask());
    let sample = String::from_utf8(entry(&sample, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(
        line(&sample).contains("Where each device goes: ") && line(&sample).contains(" rails, "),
        "{sample}"
    );
}

/// What the wire list and the label files need of the workshop stock and do not find is said under their rows and in
/// Contents, in the words of the field's reader, with parts made here (owner, 2026-11-26): a ferrule without a sleeve
/// length, a wire marker without its characters per line, the sample's ring lug end that no stock part takes, and the
/// wires that no wire part of the stock matches (the sample's stock taken without its wire parts and its ring lug). A
/// line about one part's missing field carries the part and the field, which Edit part… opens; a line about the stock
/// carries none.
#[test]
fn what_the_lists_lack_of_the_stock_is_said() {
    let mut s = common::sample();
    let without = stock_without(&s, |p| {
        p.kind == ew_schema::PartKind::Wire || p.sections.ferrule.as_ref().is_some_and(|f| f.stud.is_some())
    });
    let own = |n: u128, number: &str, kind: &str, sections: serde_json::Value| {
        let (part, mut doc) = common::wire_part(n, number, "1.5", &serde_json::json!(["BK"]));
        doc["kind"] = serde_json::json!(kind);
        doc["sections"] = sections;
        let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
        doc["sha256"] = serde_json::json!(
            ew_schema::Sha256(ew_format::library_copy_hash(&parsed).expect("a hash")).to_string()
        );
        (part, doc)
    };
    let (ferrule, ferrule_doc) = own(
        0x7401,
        "MY-FER-075",
        "ferrule",
        serde_json::json!({"ferrule": {"csa_min": "0.75", "csa_max": "0.75"}}),
    );
    let (marker, marker_doc) = own(
        0x7402,
        "MY-WM",
        "marker",
        serde_json::json!({"marker": {"marks": "wire", "lines": 1}}),
    );
    let mut stock = vec![
        serde_json::json!({"copy": ferrule.to_string()}),
        serde_json::json!({"copy": marker.to_string()}),
    ];
    stock.extend(without);
    common::run_cmd(
        &mut s,
        "workshop.stock",
        serde_json::json!({"stock": stock, "copies": [ferrule_doc, marker_doc]}),
    );
    let plan = s.package_plan(&ask());
    let member = |m: PackageMember| plan.members.iter().find(|p| p.member == m).expect("the member");
    let lacks_of =
        |m: PackageMember| -> Vec<String> { member(m).lacks.iter().map(|l| l.text.english()).collect() };
    let wires = lacks_of(PackageMember::List("wire_list"));
    let part_of = |said: &str| {
        member(PackageMember::List("wire_list"))
            .lacks
            .iter()
            .find(|l| l.text.english() == said)
            .map(|l| l.part)
    };
    assert_eq!(
        part_of("MY-FER-075: Without a sleeve length, no strip length is printed in the wire list."),
        Some(Some(ew_derive::part_fields::PartLack {
            copy: ferrule,
            field: "sections.ferrule.sleeve"
        })),
        "the ferrule's line is about its sleeve length"
    );
    assert_eq!(
        part_of("No ring lug in the workshop stock fits 2.5 mm². Those ends are listed without a part."),
        Some(None),
        "a line about the stock names no part"
    );
    for said in [
        "MY-FER-075: Without a sleeve length, no strip length is printed in the wire list.",
        "No ring lug in the workshop stock fits 2.5 mm². Those ends are listed without a part.",
    ] {
        assert!(wires.iter().any(|l| l == said), "{said}: {wires:#?}");
    }
    assert!(
        wires
            .iter()
            .any(|l| l.starts_with("No wire part in the workshop stock matches ")),
        "{wires:#?}"
    );
    let labels = lacks_of(PackageMember::Labels);
    assert!(
        labels
            .iter()
            .any(|l| l.starts_with("MY-WM: Without ") && l.contains("characters")),
        "{labels:#?}"
    );
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    for said in wires.iter().chain(&labels) {
        assert!(contents.contains(&format!("  {said}")), "{said}: {contents}");
    }
}

/// A draft of a project that carries no date (no edited or created date, none given): Contents says so, where it
/// said "made on 1980-01-01"; the members keep the fixed date, so two writes are the same bytes.
#[test]
fn a_project_without_a_date_says_so_in_contents() {
    let (mut project, records, lib) = common::sample_records();
    project.master.edited = None;
    project.master.created = None;
    let s = common::session_of(project, records, lib);
    let undated = PackageAsk::default();
    assert!(s.package_plan(&undated).undated);
    let (bytes, entries) = package(&s, &undated);
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(
        contents.contains("Package for the workshop, revision V1.0, no project date\r\n"),
        "{contents}"
    );
    assert!(!contents.contains("1980"), "{contents}");
    assert_eq!(package(&s, &undated).0, bytes, "the same bytes");
    // A date given by the caller is named as before.
    assert!(!s.package_plan(&ask()).undated);
}

/// The revision and its state have one reading (`Session::revision_standing`), which the package takes: never released
/// (V1.0 open, a draft); released with its day (a release package of that day); released with no day recorded (a
/// release package that says so, not a day made up); a state of a newer format (neither open nor released: a draft).
/// The open revision after a release and the approved one are the window's tests (`revision.rs`): they need a saved
/// project.
#[test]
fn the_revision_stands_once_for_the_status_bar_and_the_package() {
    use ew_api::RevisionStanding as S;
    let never = common::sample();
    assert_eq!(
        never.revision_standing(),
        Some(S::Open {
            label: "V1.0".to_owned(),
            approved: false,
            since: None
        })
    );
    assert!(never.package_plan(&ask()).draft());

    let dated = released(|_, _| {}, true);
    let day = Date::new(2026, 11, 28).expect("a date");
    assert_eq!(
        dated.revision_standing(),
        Some(S::Released {
            label: "V1.0".to_owned(),
            on: Some(day)
        })
    );
    let plan = dated.package_plan(&ask());
    assert!(!plan.draft() && plan.released_on.is_some());

    let undated = released(
        |_, records| {
            for r in records.iter_mut() {
                if let Record::Revision(rev) = r {
                    rev.date = None;
                }
            }
        },
        true,
    );
    assert_eq!(
        undated.revision_standing(),
        Some(S::Released {
            label: "V1.0".to_owned(),
            on: None
        })
    );
    let plan = undated.package_plan(&ask());
    assert!(
        !plan.draft() && plan.released_on.is_none(),
        "a release, its day not made up"
    );
    let (_, entries) = package(&undated, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    assert!(
        contents.contains("revision V1.0, released, release date unknown"),
        "{contents}"
    );

    let newer = released(
        |_, records| {
            for r in records.iter_mut() {
                if let Record::Revision(rev) = r {
                    rev.state = RevisionState::Unknown(serde_json::json!("checked"));
                }
            }
        },
        true,
    );
    assert_eq!(
        newer.revision_standing(),
        Some(S::Unknown {
            label: "V1.0".to_owned()
        })
    );
    let plan = newer.package_plan(&ask());
    assert!(plan.draft() && plan.revision.as_deref() == Some("V1.0"));
}

/// Contents says of a label file the marker it is printed on by its own description and the lines and characters its
/// marker section gives (doc 13-package §8.2): the terminal marker EW-GEN-MRK-2, whose description names no size, holds
/// 1 line of 4 characters; the wire marker's description names its size, said once. A marker with no description (as
/// one of one's own may come) is said by its size alone, and one without a size by its number alone: no "on X, .".
#[test]
fn contents_says_each_markers_size_from_its_part() {
    use ew_schema::{LibDocument, Sha256};
    let contents = |lib: Vec<LibDocument>| {
        let (project, records, _) = common::sample_records();
        let s = common::session_of(project, records, lib);
        let (_, entries) = package(&s, &ask());
        String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8")
    };
    let (_, _, lib) = common::sample_records();
    let sample = contents(lib.clone());
    for words in [
        " labels on EW-GEN-MRK-2, Terminal marker for 5.2 mm terminals, 1 line of 4 characters. One on each terminal",
        " labels on EW-GEN-MRK-1, Wire marker, 2 lines of 12 characters. One at each end",
    ] {
        assert!(sample.contains(words), "{words}: {sample}");
    }
    let own = |lines: Option<u8>| {
        lib.iter()
            .cloned()
            .map(|d| match d {
                LibDocument::Part(mut copy) if copy.item.part_number.as_str() == "EW-GEN-MRK-2" => {
                    copy.item.description = ew_mltext::MlText::default();
                    let marker = copy.item.sections.marker.as_mut().expect("a marker section");
                    marker.lines = lines;
                    marker.chars = Some(8);
                    copy.sha256 =
                        Sha256(ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap());
                    LibDocument::Part(copy)
                }
                other => other,
            })
            .collect::<Vec<_>>()
    };
    let sized = contents(own(Some(2)));
    assert!(
        sized.contains(" labels on EW-GEN-MRK-2, 2 lines of 8 characters. One on each terminal"),
        "{sized}"
    );
    let bare = contents(own(None));
    assert!(
        bare.contains(" labels on EW-GEN-MRK-2. One on each terminal"),
        "{bare}"
    );
    assert!(!bare.contains(", ."), "{bare}");
}

/// Contents says of a label file how many of its texts do not fit their marker part, from the labels' own fit, which
/// the labels list's Note reads (doc 13-package §8.2): the sample's four strip tags ("-X1011", six characters), in a
/// stock without a marker for strips, on the terminal marker of 4 characters, so that its sentence that the tag is
/// printed on that marker is not contradicted by the rows; the terminal markers, which fit, say nothing of it.
#[test]
fn contents_says_how_many_labels_do_not_fit_their_marker() {
    let (mut project, records, lib) = common::sample_records();
    let strips = (lib.iter())
        .find_map(|d| match d {
            ew_schema::LibDocument::Part(c)
                if (c.item.sections.marker.as_ref())
                    .is_some_and(|m| m.marks == ew_schema::MarkTarget::Strip) =>
            {
                Some(c.id)
            }
            _ => None,
        })
        .expect("the sample's strip marker");
    project.settings.workshop.stock.retain(|r| r.copy != strips);
    let s = common::session_of(project, records, lib);
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let line = |file: &str| {
        contents
            .lines()
            .find(|l| l.contains(file))
            .unwrap_or_else(|| panic!("{file}: {contents}"))
            .to_owned()
    };
    let strips = line("SAMPLE-E V1.0 Strip markers");
    assert!(
        strips.ends_with(" 4 of its texts do not fit the marker part."),
        "{strips}"
    );
    let terminals = line("SAMPLE-E V1.0 Terminal markers");
    assert!(!terminals.contains("do not fit"), "{terminals}");
    let q = s.query();
    let rows = ew_reports::project_rows(&q, &ew_schema::ReportKind::Labels, None).expect("the labels list");
    let unfit = (0..rows.rows.len())
        .map(|i| ew_reports::csv::row_texts(&q, &rows, i))
        .filter(|r| r[0] == "Strip markers" && r.last().is_some_and(|n| n == "does not fit its marker part"))
        .count();
    assert_eq!(unfit, 4, "the rows' own remark");
}

/// Contents names every cabinet the package builds as a list, its sentence in the plural for two (doc 13-package
/// §8.2), and says of the devices of another location only that they are not fitted in it: a location of no cabinet of
/// the layout may be a cabinet not laid out as well as the field. The sample given a second layout space, for its
/// location +UP.
#[test]
fn contents_names_two_cabinets_as_a_list() {
    let (project, mut records, lib) = common::sample_records();
    let up: ew_ids::Id<ew_schema::StructureNode> =
        ew_ids::Id::from_uuid("019b76da-a803-7000-8000-000000000003".parse().unwrap());
    let mut second = records
        .iter()
        .find_map(|r| match r {
            Record::LayoutSpace(s) => Some(s.clone()),
            _ => None,
        })
        .expect("the sample's layout space");
    second.id = ew_ids::Id::from_uuid("019b76da-ffff-7000-8000-00000000ffff".parse().unwrap());
    second.location = up;
    second.name = None;
    records.push(Record::LayoutSpace(second));
    let s = common::session_of(project, records, lib);
    let (_, entries) = package(&s, &ask());
    let contents = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let line = contents
        .lines()
        .find(|l| l.starts_with("This package is for building "))
        .unwrap_or_else(|| panic!("{contents}"));
    assert!(
        line.starts_with("This package is for building +CAB and +UP. Not fitted in them, but included in the parts list and the label files: the devices of +FLD ("),
        "{line}"
    );
    assert!(!line.contains("to go with"), "{line}");
}

/// A revision open after a release: every page on the screen says it is a draft above its frame, in the words and the
/// place of the package's drawings ("Draft V2.0: not released"), on the screen-only layer, so that no export carries
/// it; before the first release, and with no revision open after it, no page does.
#[test]
fn the_screen_shows_the_draft_mark_of_a_revision_open_after_a_release() {
    let marks = |s: &Session| {
        let q = s.query();
        let order = q.get::<ew_derive::PageOrder>(());
        order
            .entries
            .iter()
            .map(|e| {
                ew_api::output::page_layer(&q, e.page, ew_dl::Layer::Highlights)
                    .list
                    .items
                    .iter()
                    .filter_map(|i| match &i.kind {
                        ew_dl::ItemKind::Glyphs(run) => Some(run.text.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<String>>()
    };
    assert!(
        marks(&common::sample()).iter().all(String::is_empty),
        "V1.0 open, nothing released"
    );
    assert!(
        marks(&released(|_, _| {}, false)).iter().all(String::is_empty),
        "V1.0 released, none open"
    );
    let reopened = released(
        |_, records| {
            let v1 = records
                .iter()
                .find_map(|r| match r {
                    Record::Revision(rev) => Some(rev.clone()),
                    _ => None,
                })
                .expect("V1.0");
            let mut v2 = serde_json::to_value(&v1).expect("JSON");
            v2["id"] = serde_json::json!(ew_ids::Uuid::from_u128(0x2000).to_string());
            v2["label"] = serde_json::json!("V2.0");
            v2["state"] = serde_json::json!("open");
            v2.as_object_mut().expect("an object").remove("date");
            v2.as_object_mut().expect("an object").remove("release");
            v2["$k"] = serde_json::json!("revision");
            records.push(serde_json::from_value(v2).expect("the revision V2.0"));
        },
        false,
    );
    let marks = marks(&reopened);
    assert!(!marks.is_empty());
    assert!(marks.iter().all(|m| m == "Draft V2.0: not released"), "{marks:?}");
}
