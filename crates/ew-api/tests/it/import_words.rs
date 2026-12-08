// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an import says it did, worded in the reader's language: a finding of a QElectroTech project, an EPLAN report, a
//! DXF drawing and a set of tables is stored in a run as its message kind and its arguments (never a sentence), and
//! the program words the stored form in English and in Dutch; a source value stays as the source has it. The kinds
//! and their texts are walked in `ew-checks`; these walks go through each importer's real output and the stored form.

use std::path::Path;

use ew_api::catalog::ImportInput;
use ew_api::dxf::{DxfOptions, Unit, convert_dxf};
use ew_api::eplan;
use ew_api::import::{
    ImportMode, ImportReport, ReportEntry, StarterLibrary, import_qet, import_tables, run_of,
};
use ew_ids::{Id, Uuid};

use crate::qet_lenient::{SIMPLE, el, folio, qet, uuid};

fn library() -> StarterLibrary {
    StarterLibrary::from_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content"))
        .expect("the starter content")
}

/// The entries as a run stores them and a project file keeps them (JSON), each as `(code, words in lang)`.
fn stored_words(entries: &[ReportEntry], lang: &str) -> Vec<(String, String)> {
    let mut report = ImportReport::new("walk", "1", ew_interop_api::SourceInfo::default());
    for e in entries {
        report.push(e.clone());
    }
    let run = run_of(&report, Id::from_uuid(Uuid::nil()), ImportMode::Lenient, None);
    run.entries
        .iter()
        .map(|e| {
            let json = serde_json::to_string(e).unwrap();
            let kept: ew_schema::RunEntry = serde_json::from_str(&json).unwrap();
            assert!(kept.message.is_empty(), "a new import stores no sentence: {json}");
            assert!(kept.kind.is_some(), "a new import stores the kind: {json}");
            let text = ew_api::checks::rules::imp::stored_text(kept.kind.as_deref(), "", &kept.args)
                .expect("a kind is worded");
            (kept.code, ew_api::checks::messages::text(&text, lang))
        })
        .collect()
}

/// A finding of `code` reads `en` in English and `nl` in Dutch, from what the run stored.
fn reads(entries: &[ReportEntry], code: &str, en: &str, nl: &str) {
    for (lang, want) in [("en-GB", en), ("nl-NL", nl)] {
        let all = stored_words(entries, lang);
        assert!(
            all.iter().any(|(c, words)| c == code && words == want),
            "{lang}: {code} should read `{want}` in {all:#?}"
        );
    }
}

#[test]
fn a_qet_project_says_what_it_left_out_in_both_languages() {
    let text = qet(
        r#"version="0.100""#,
        &[folio("1", "A", vec![el(SIMPLE, uuid(1), 100, 100)])],
    );
    let imported =
        import_qet("walk.qet", text.as_bytes().to_vec(), &library()).expect("an importable project");
    let entries = &imported.batch.report.entries;
    let own = stored_words(entries, "en-GB");
    let nl = stored_words(entries, "nl-NL");
    let (_, en122) = own
        .iter()
        .find(|(c, _)| c == "EW-IMP-122")
        .expect("the element without a label");
    let (_, nl122) = nl
        .iter()
        .find(|(c, _)| c == "EW-IMP-122")
        .expect("the element without a label");
    assert!(en122.starts_with("1 element without label: "), "{en122}");
    assert!(nl122.starts_with("1 element zonder label: "), "{nl122}");
    for (_, words) in own.iter().chain(&nl) {
        assert!(
            !words.starts_with("qet-") && !words.contains("{$"),
            "a kind or a placeholder shows: {words}"
        );
    }
    // The window reads the same entry from the project: the Messages words it in the language asked for.
    let session = imported.session.as_ref().expect("the project opens");
    let report = session.check(&ew_api::checks::MIGRATION, ew_api::checks::CheckMode::Release);
    let finding = report
        .findings
        .iter()
        .find(|f| f.rule == "EW-IMP-122")
        .unwrap_or_else(|| {
            let rules: Vec<_> = report.findings.iter().map(|f| f.rule).collect();
            panic!("the entry is a finding of the project: {rules:?}")
        });
    assert_eq!(ew_api::checks::messages::render(finding, "en-GB"), *en122);
    assert_eq!(ew_api::checks::messages::render(finding, "nl-NL"), *nl122);
}

/// A source value is shown as it is in both languages; a word of the program is worded: an EPLAN report that lists a
/// terminal twice and gives a level that is no number.
#[test]
fn an_eplan_report_says_what_it_left_out_in_both_languages() {
    let diagram = "Terminal strip;Terminal;Level;Part number\n-X1;1;1;P-1\n-X1;2;x;\n-X1;1;1;P-1\n";
    let map = eplan::report_presets()
        .remove("terminals-en")
        .expect("a shipped preset");
    let input = ImportInput::new("terminals.csv", diagram.as_bytes().to_vec()).unwrap();
    let batch = eplan::report_batch(&input, &map, "terminals-en").unwrap();
    let entries = &batch.report.entries;
    reads(
        entries,
        "EW-IMP-002",
        "the level `x` of `-X1:2` is no number: taken as 1",
        "het niveau `x` van `-X1:2` is geen getal: als 1 genomen",
    );
}

/// A DXF drawing without a unit read in the unit its user chose: the unit is a word of the program, the file's name is
/// not.
#[test]
fn a_dxf_drawing_says_which_unit_it_was_read_in_in_both_languages() {
    let dxf =
        "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n11\n10.0\n21\n0.0\n0\nENDSEC\n0\nEOF\n";
    let options = DxfOptions {
        unit: Some(Unit::Millimetre),
        ..DxfOptions::default()
    };
    let converted = convert_dxf("plan.dxf", dxf.as_bytes(), &options).expect("a drawing with a unit chosen");
    reads(
        &converted.entries,
        "EW-IMP-251",
        "The drawing names no unit; it was read in millimetres as chosen.",
        "De tekening noemt geen eenheid; ze is gelezen in millimeter, zoals gekozen.",
    );
    // A converted DWG names its file, as the file is called.
    let dwg = ew_api::dxf::dwg_converted("plan.dwg");
    reads(
        &[dwg],
        "EW-IMP-257",
        "plan.dwg was converted to DXF by the ODA File Converter before the import.",
        "plan.dwg is voor de import door de ODA File Converter naar DXF omgezet.",
    );
}

/// A set of tables: a row on a parent cycle is dropped, and the table is named in the reader's language.
#[test]
fn a_set_of_tables_says_which_rows_it_dropped_in_both_languages() {
    let csv = "key,letter,counter,parent\n-1F1,F,1,-1F2\n-1F2,F,2,-1F1\n";
    let project = "key,derivation_profile\nJ-E-2416,2027.1\n";
    let inputs = [
        ImportInput::new("project.csv", project.as_bytes().to_vec()).unwrap(),
        ImportInput::new("devices.csv", csv.as_bytes().to_vec()).unwrap(),
    ];
    let batch = import_tables(&inputs, &library(), ImportMode::Lenient).expect("the tables import");
    reads(
        &batch.report.entries,
        "EW-IMP-002",
        "row dropped: parent chain is a cycle (devices)",
        "rij overgeslagen: de keten van bovenliggende items loopt rond (apparaten)",
    );
}
