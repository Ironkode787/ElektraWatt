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
    ImportMode, ImportReport, ReportEntry, Said, StarterLibrary, import_qet, import_tables, run_of,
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
    assert!(en122.starts_with("1 element without label. "), "{en122}");
    assert!(nl122.starts_with("1 element zonder label. "), "{nl122}");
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
    let mut batch = eplan::report_batch(&input, &map, "terminals-en").unwrap();
    // Messages says in which row of the report a finding is.
    let session = ew_api::import::session_from_import(&batch, ImportMode::Lenient, Default::default())
        .expect("the report opens");
    let report = session.check(&ew_api::checks::MIGRATION, ew_api::checks::CheckMode::Release);
    let level = (report.findings.iter())
        .find(|f| f.rule == "EW-IMP-002")
        .expect("the level");
    for (lang, place) in [
        ("en-GB", "terminals.csv, row 3"),
        ("nl-NL", "terminals.csv, rij 3"),
    ] {
        let subject = level.subject_in(lang);
        assert_eq!(subject, place);
    }
    // A run of the importer's version 1 stored counts of rows, not lines: it shows no row.
    let version = std::mem::replace(&mut batch.report.importer_version, "1".to_owned());
    let old = ew_api::import::session_from_import(&batch, ImportMode::Lenient, Default::default())
        .expect("the report opens");
    let old = old.check(&ew_api::checks::MIGRATION, ew_api::checks::CheckMode::Release);
    let level = old
        .findings
        .iter()
        .find(|f| f.rule == "EW-IMP-002")
        .expect("the level");
    assert_eq!(level.subject_in("en-GB"), "terminals.csv");
    batch.report.importer_version = version;
    let entries = &batch.report.entries;
    reads(
        entries,
        "EW-IMP-002",
        "the level “x” of “-X1:2” is not a number. Level 1 is used.",
        "de etage “x” van “-X1:2” is geen getal. Etage 1 wordt gebruikt.",
    );
    let input = ImportInput::new("terminals.csv", b"Terminal strip;Terminal\n-X1;PEN\n".to_vec()).unwrap();
    let batch = eplan::report_batch(&input, &map, "terminals-en").unwrap();
    reads(
        &batch.report.entries,
        "EW-IMP-008",
        "“-X1:PEN” comes in as an ordinary terminal. Give its potential the type PEN.",
        "“-X1:PEN” komt binnen als gewone klem. Geef de potentiaal ervan het type PEN.",
    );
}

/// An EPLAN file with more findings than its report lists ends with how many are left out: a report, and a file of
/// parts, of which one's tube names a colour that is no code.
#[test]
fn an_eplan_file_says_how_many_findings_it_does_not_list() {
    let (en, nl) = (
        "5 further findings not listed (at most 1000 per file)",
        "5 verdere bevindingen niet vermeld (hoogstens 1000 per bestand)",
    );
    let rows: String = (1..=1004).map(|n| format!("-X1;{n};x\n")).collect();
    let map = eplan::report_presets()
        .remove("terminals-en")
        .expect("a shipped preset");
    let diagram = format!("Terminal strip;Terminal;Level\n{rows}");
    let input = ImportInput::new("terminals.csv", diagram.into_bytes()).unwrap();
    let batch = eplan::report_batch(&input, &map, "terminals-en").unwrap();
    reads(&batch.report.entries, "EW-IMP-001", en, nl);

    let tube = r#"<part P_ARTICLE_PARTNR="TUB-1" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_PRODUCTSUBGROUP="82">
        <functiontemplate connectionDesignation="BL" functiondefinition="4.1.15"/></part>"#;
    let parts: String = (1..=1004)
        .map(|n| {
            format!(
                r#"<part P_ARTICLE_PARTNR="P-{n}" P_ARTICLE_MANUFACTURER="Acme" P_ARTICLE_WIDTH="wide"/>"#
            )
        })
        .collect();
    let xml = format!("<partsmanagement>{tube}{parts}</partsmanagement>");
    let input = ImportInput::new("parts.xml", xml.into_bytes()).unwrap();
    let read = ew_import_eplan::read_parts(&input, &eplan::FndefMap::shipped(), &Default::default()).unwrap();
    reads(
        &read.entries,
        "EW-IMP-002",
        "the colour “BL” of the tube “TUB-1” is no colour code of ElektraWatt. Choose a colour on the part.",
        "de kleur “BL” van de slang “TUB-1” is geen kleurcode van ElektraWatt. Kies een kleur bij het artikel.",
    );
    reads(&read.entries, "EW-IMP-001", en, nl);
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
        "The drawing has no unit. It was read in millimetres, as chosen.",
        "De tekening heeft geen eenheid. Die is gelezen in millimeter, zoals gekozen.",
    );
    // A converted DWG names its file, as the file is called.
    let dwg = ew_api::dxf::dwg_converted("plan.dwg");
    reads(
        &[dwg],
        "EW-IMP-257",
        "plan.dwg was converted to DXF by the ODA File Converter before the import.",
        "plan.dwg is voor de import door de ODA File Converter naar DXF omgezet.",
    );
    // One dropped item, unsupported entity or pattern hatch reads singular; two read plural.
    let one = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
        0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nOLD\n70\n1\n62\n7\n0\nENDTAB\n0\nENDSEC\n\
        0\nSECTION\n2\nENTITIES\n\
        0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n\
        0\nLINE\n8\nOLD\n10\n0\n20\n1\n11\n10\n21\n1\n\
        0\n3DSOLID\n8\n0\n\
        0\nHATCH\n8\n0\n2\nANSI31\n70\n0\n71\n0\n91\n1\n92\n3\n72\n0\n73\n1\n93\n4\n\
        10\n0\n20\n0\n10\n5\n20\n0\n10\n5\n20\n5\n10\n0\n20\n5\n97\n0\n75\n0\n76\n1\n98\n0\n\
        0\nENDSEC\n0\nEOF\n";
    let converted = convert_dxf("one.dxf", one.as_bytes(), &DxfOptions::default()).unwrap();
    reads(
        &converted.entries,
        "EW-IMP-004",
        "1 item on the layer OLD, which is off or frozen, was not imported.",
        "1 item op de laag OLD, die uit of bevroren is, is niet geïmporteerd.",
    );
    reads(
        &converted.entries,
        "EW-IMP-253",
        "1 entity of the type 3DSOLID was not imported.",
        "1 object van het type 3DSOLID is niet geïmporteerd.",
    );
    reads(
        &converted.entries,
        "EW-IMP-255",
        "1 hatch in the pattern ANSI31 was reduced to its outline.",
        "1 arcering met het patroon ANSI31 is teruggebracht tot de omtrek.",
    );
    let two = one
        .replace(
            "0\nLINE\n8\nOLD\n10\n0\n20\n1\n11\n10\n21\n1\n",
            "0\nLINE\n8\nOLD\n10\n0\n20\n1\n11\n10\n21\n1\n0\nLINE\n8\nOLD\n10\n0\n20\n2\n11\n10\n21\n2\n",
        )
        .replace("0\n3DSOLID\n8\n0\n", "0\n3DSOLID\n8\n0\n0\n3DSOLID\n8\n0\n");
    let converted = convert_dxf("two.dxf", two.as_bytes(), &DxfOptions::default()).unwrap();
    reads(
        &converted.entries,
        "EW-IMP-004",
        "2 items on the layer OLD, which is off or frozen, were not imported.",
        "2 items op de laag OLD, die uit of bevroren is, zijn niet geïmporteerd.",
    );
    reads(
        &converted.entries,
        "EW-IMP-253",
        "2 entities of the type 3DSOLID were not imported.",
        "2 objecten van het type 3DSOLID zijn niet geïmporteerd.",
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
        "rij overgeslagen: de bovenliggende items verwijzen in een kring naar elkaar (apparaten)",
    );
}

/// A file an importer refuses as a whole is worded in English and in Dutch from its kind and arguments: a refusal of each
/// importer and of the host is walked (`refusal_said`), a word of the program (a limit) and a source value (a name) apart.
fn refused(e: &ew_api::import::ImportError, en: &str, nl: &str) {
    assert_eq!(ew_api::import::refusal_said(e, "en-GB"), en);
    assert_eq!(ew_api::import::refusal_said(e, "nl-NL"), nl);
}

#[test]
fn the_files_each_importer_refuses_are_refused_in_both_languages() {
    use ew_api::import::Refusal;
    // QElectroTech: a file that is no project.
    let Err(Refusal::Import(e)) = import_qet("x.qet", b"<html/>".to_vec(), &library()) else {
        panic!("a refusal")
    };
    refused(
        &e,
        "unsupported input: the root element is <html>, not <project>",
        "niet-ondersteunde invoer: het hoofdelement is <html>, niet <project>",
    );
    // The tables of the `ew` dialect: no project row.
    let devices = ImportInput::new("devices.csv", b"key,letter,counter\n-1F1,F,1\n".to_vec()).unwrap();
    let Err(ew_api::import::TablesError::Import(e)) =
        import_tables(&[devices], &library(), ImportMode::Lenient)
    else {
        panic!("a refusal")
    };
    refused(
        &e,
        "malformed input: project.csv with a project row is required",
        "onjuiste invoer: project.csv met een projectrij is vereist",
    );
    // A DXF file: a group code that is no number.
    let Err(ew_api::dxf::DxfError::Refused(Refusal::Import(e))) =
        convert_dxf("plan.dxf", b"x\nSECTION\n", &DxfOptions::default())
    else {
        panic!("a refusal")
    };
    refused(
        &e,
        "malformed input at line 1: a group code is not a number",
        "onjuiste invoer op regel 1: een groepscode is geen getal",
    );
    // An AutomationML file that is none.
    let e = ew_caex::read_aml(b"<html/>", &ew_api::import::Limits::default()).unwrap_err();
    refused(
        &e,
        "unsupported input: the root element is “html”, not `CAEXFile`. This is not an AutomationML file.",
        "niet-ondersteunde invoer: het hoofdelement is “html”, niet `CAEXFile`. Dit is geen AutomationML-bestand.",
    );
    // An AutomationML file the XML reader refuses: its words, framed as the reader's (review pass 1).
    let e = ew_caex::read_aml(
        b"<CAEXFile><a></b></CAEXFile>",
        &ew_api::import::Limits::default(),
    )
    .unwrap_err();
    let (en, nl) = (
        ew_api::import::refusal_said(&e, "en-GB"),
        ew_api::import::refusal_said(&e, "nl-NL"),
    );
    assert!(
        en.starts_with("malformed input: the XML cannot be read: "),
        "{en}"
    );
    assert!(
        nl.starts_with("onjuiste invoer: de XML kan niet worden gelezen: "),
        "{nl}"
    );
    // A workbook that is none, and a limit, whose word is the program's.
    let broken = ImportInput::new("list.xlsx", b"PK\x03\x04 not a workbook".to_vec()).unwrap();
    let e = ew_api::catalog::table_columns(
        &broken,
        None,
        ew_api::catalog::TableKind::List,
        &[],
        &ew_api::catalog::table_limits(),
    )
    .unwrap_err();
    refused(
        &e,
        "malformed input: not a readable XLSX workbook: no ZIP central directory",
        "onjuiste invoer: geen leesbare XLSX-werkmap: geen centrale ZIP-map",
    );
    refused(
        &ew_api::import::ImportError::limit(ew_api::import::LimitWhat::XmlDepth, 256),
        "input exceeds the XML depth limit of 256",
        "de invoer overschrijdt de grens voor de XML-diepte: 256",
    );
    // The host: a converter that did not finish, a row the set import refuses, a refused file name.
    let timed_out = ew_api::dxf::DwgError::TimedOut;
    assert_eq!(
        timed_out.said("en-GB"),
        "The ODA File Converter did not finish within 120 seconds and was stopped."
    );
    assert_eq!(
        timed_out.said("nl-NL"),
        "De ODA File Converter was niet klaar binnen 120 seconden en is gestopt."
    );
    let said = |say: ew_interop_api::CatalogSay, lang| ew_api::import::said(&say.into(), lang);
    let not_his = || ew_interop_api::CatalogSay::RejectNotHis {
        number: ew_interop_api::Datum::from_file("P-1"),
    };
    assert_eq!(
        said(not_his(), "en-GB"),
        "row rejected: “P-1” is not one of your own parts"
    );
    assert_eq!(
        said(not_his(), "nl-NL"),
        "rij geweigerd: “P-1” hoort niet bij uw eigen artikelen"
    );
    let e = ew_api::import::ImportError::unsupported(ew_interop_api::Say::from(
        ew_interop_api::InputNameError::NotAFileName,
    ));
    refused(
        &e,
        "unsupported input: not a file name (contains a path separator, ':' or NUL)",
        "niet-ondersteunde invoer: geen bestandsnaam (bevat een padscheiding, ':' of NUL)",
    );
}

/// An EPLAN report whose table lacks a column the map needs is refused in both languages, the column a value of the
/// source.
#[test]
fn an_eplan_report_without_a_column_the_map_needs_is_refused_in_both_languages() {
    let map = eplan::report_presets()
        .remove("terminals-en")
        .expect("a shipped preset");
    let input = ImportInput::new("terminals.csv", b"Other;Columns\n1;2\n".to_vec()).unwrap();
    let Err(ew_api::import::Refusal::Import(e)) = eplan::report_batch(&input, &map, "terminals-en") else {
        panic!("a refusal")
    };
    assert_eq!(e.say().kind, "refused-report-column-missing");
    refused(
        &e,
        "malformed input: the mapped column “Terminal” (Designation) is not in the table",
        "onjuiste invoer: de gekoppelde kolom “Terminal” (Aanduiding) staat niet in de tabel",
    );
    // A column the map names that stands twice is refused, as the parts import refuses it; another one may.
    let table = |text: &str| {
        let input = ImportInput::new("terminals.csv", text.as_bytes().to_vec()).unwrap();
        eplan::report_batch(&input, &map, "terminals-en")
    };
    assert!(table("Terminal strip;Terminal;Note;Note\n-X1;1;a;b\n").is_ok());
    let Err(ew_api::import::Refusal::Import(e)) = table("Terminal strip;Terminal;Terminal\n-X1;1;2\n") else {
        panic!("a refusal")
    };
    refused(
        &e,
        "malformed input: the column “Terminal” appears more than once",
        "onjuiste invoer: de kolom “Terminal” komt meer dan eens voor",
    );
}

/// The stop of an importer and a breach of the importer contract are worded in both languages, the breach a word of the
/// program and the file a name of the source.
#[test]
fn a_stopped_importer_and_a_broken_contract_are_worded_in_both_languages() {
    use ew_api::import::{ContractBreach, Refusal};
    let stopped = Refusal::Panicked {
        file: "plan.qet".to_owned(),
    };
    assert_eq!(
        stopped.said("en-GB"),
        "The importer stopped on an internal error while reading plan.qet. Nothing was imported."
    );
    assert_eq!(
        stopped.said("nl-NL"),
        "De importfunctie is gestopt door een interne fout bij het lezen van plan.qet. Er is niets geïmporteerd."
    );
    let broken = Refusal::Contract {
        file: "plan.qet".to_owned(),
        breach: ContractBreach::OutOfOrder,
    };
    assert_eq!(
        broken.said("en-GB"),
        "The import of plan.qet was stopped because the records are out of order. Nothing was imported."
    );
    assert_eq!(
        broken.said("nl-NL"),
        "De import van plan.qet is gestopt omdat de records in de verkeerde volgorde staan. Er is niets geïmporteerd."
    );
}

/// A refusal that another refusal explains (an element definition a project holds, an element of a collection) is
/// stored as its kind with the inner refusal's kind and arguments in it, never as a sentence, and reads in both
/// languages. The QElectroTech importer is the one that nests a refusal.
#[test]
fn a_refusal_inside_a_finding_is_stored_as_kind_and_arguments_and_reads_in_both_languages() {
    use ew_api::library::{LibraryTiers, Registry};
    use ew_api::qet_collection::{self, LICENCE};
    use ew_interop_api::Arg;

    // A project whose first definition is no element definition.
    let text = qet(
        r#"version="0.100""#,
        &[folio("1", "A", vec![el(SIMPLE, uuid(1), 100, 100)])],
    )
    .replacen(r#"<definition type="element""#, r#"<definition type="part""#, 1);
    let imported = import_qet("walk.qet", text.into_bytes(), &library()).expect("an importable project");
    let entries = &imported.batch.report.entries;
    let entry = entries
        .iter()
        .find(|e| e.say.kind == "qet-definition-refused")
        .expect("the definition is refused");
    let Some(Arg::Say(inner)) = entry.say.arg("reason") else {
        panic!("the inner refusal is data, not a sentence: {entry:?}")
    };
    assert_eq!(inner.kind, "refused-qet-root-not-definition");
    assert_eq!(
        inner.args.get("root"),
        Some(&ew_interop_api::RunLeaf::Text("definition".to_owned()))
    );
    reads(
        entries,
        &entry.code.to_string(),
        "element definition not imported: root element <definition> is not an element definition <definition type=\"element\">",
        "elementdefinitie niet geïmporteerd: het hoofdelement <definition> is geen elementdefinitie <definition type=\"element\">",
    );

    // An element of a collection that is no definition is listed with the refusal that explains it.
    let folder = crate::common::Dir(ew_testdir::fresh_dir("walk-collection"));
    std::fs::create_dir_all(folder.0.join("electric")).unwrap();
    std::fs::write(folder.0.join("electric").join("odd.elmt"), "<foo/>").unwrap();
    std::fs::write(folder.0.join("ELEMENTS.LICENSE"), "licence text").unwrap();
    let collection = qet_collection::read_collection(&folder.0).unwrap();
    let root = crate::common::Dir(ew_testdir::fresh_dir("walk-collection-library"));
    let tiers = LibraryTiers {
        company: vec![root.0.join("company")],
        ..crate::common::tiers(&root.0)
    };
    let mut reg = Registry::open(&tiers).unwrap();
    let lib = reg
        .create(&root.0.join("company").join("qet.ewlib"), "qet", "QET", LICENCE)
        .unwrap();
    let (done, _) = qet_collection::import_into_library(&mut reg, lib, &collection, false).unwrap();
    let (_, say) = done.refused.first().expect("the element is listed as refused");
    assert_eq!(say.kind, "qet-collection-not-converted");
    let Some(Arg::Say(inner)) = say.arg("reason") else {
        panic!("the inner refusal is data, not a sentence: {say:?}")
    };
    assert_eq!(inner.kind, "refused-qet-root-not-definition");
    for (lang, end) in [
        (
            "en-GB",
            "not converted: root element <foo> is not an element definition <definition type=\"element\">",
        ),
        (
            "nl-NL",
            "niet omgezet: het hoofdelement <foo> is geen elementdefinitie <definition type=\"element\">",
        ),
    ] {
        let words = ew_api::import::said(say, lang);
        assert!(words.ends_with(end), "{lang}: {words}");
    }
}

/// Every way a refusal reaches a person words it in the language asked for: the errors of the front doors say
/// themselves (`Said`), the keyed text of a drawing's error reads in the window's language; their `Display` is a log
/// line, never a sentence.
#[test]
fn every_way_a_refusal_reaches_a_person_words_it_in_dutch() {
    use ew_api::catalog::{CatalogError, MapError};
    use ew_api::dxf::DxfError;
    use ew_api::import::{PartsReadError, Refusal, ReimportError, TablesError};
    use ew_api::output::TableImportError;
    use ew_api::plc_exchange::PlcExchangeError;
    use ew_interop_api::{ImportError, LimitWhat};

    let limit = || ImportError::limit(LimitWhat::RowCount, 5);
    let (en, nl) = (
        "input exceeds the row count limit of 5",
        "de invoer overschrijdt de grens voor het aantal rijen: 5",
    );
    let ways: Vec<(&str, Box<dyn Said>, String, String)> = vec![
        ("a parts table", Box::new(CatalogError::Import(limit())), en.into(), nl.into()),
        ("its tables", Box::new(PartsReadError::Import(limit())), en.into(), nl.into()),
        ("a set of tables", Box::new(TablesError::Import(limit())), en.into(), nl.into()),
        (
            "a re-import",
            Box::new(ReimportError::Refused(Refusal::Import(limit()))),
            en.into(),
            nl.into(),
        ),
        (
            "an exchange file",
            Box::new(PlcExchangeError::Refused(limit())),
            format!("the file cannot be read: {en}"),
            format!("het bestand kan niet worden gelezen: {nl}"),
        ),
        (
            "a round trip's file",
            Box::new(TableImportError::Read(limit())),
            format!("the file cannot be read: {en}"),
            format!("het bestand kan niet worden gelezen: {nl}"),
        ),
        (
            "a stopped importer",
            Box::new(CatalogError::Refused(Refusal::Panicked { file: "x.csv".to_owned() })),
            "The importer stopped on an internal error while reading x.csv. Nothing was imported.".into(),
            "De importfunctie is gestopt door een interne fout bij het lezen van x.csv. Er is niets geïmporteerd."
                .into(),
        ),
        // The stop of every importer in its one set of words (review pass 2).
        (
            "a stopped exchange file",
            Box::new(PlcExchangeError::Panicked("tags.xlsx".to_owned())),
            "The importer stopped on an internal error while reading tags.xlsx. Nothing was imported.".into(),
            "De importfunctie is gestopt door een interne fout bij het lezen van tags.xlsx. Er is niets geïmporteerd."
                .into(),
        ),
        (
            "a stopped round trip",
            Box::new(TableImportError::Panicked("x.csv".to_owned())),
            "The importer stopped on an internal error while reading x.csv. Nothing was imported.".into(),
            "De importfunctie is gestopt door een interne fout bij het lezen van x.csv. Er is niets geïmporteerd."
                .into(),
        ),
        (
            "a column map",
            Box::new(CatalogError::Map(MapError::BadKey("free_props.a b".to_owned()))),
            "“free_props.a b”: the key is not an identifier".into(),
            "“free_props.a b”: de sleutel is geen geldige naam".into(),
        ),
    ];
    for (way, error, english, dutch) in &ways {
        assert_eq!(error.said_by_default(), *english, "{way}");
        assert_eq!(error.said("en-GB"), *english, "{way}");
        assert_eq!(error.said("nl-NL"), *dutch, "{way}");
    }
    // A drawing's error is a keyed text, which the window renders in its language.
    let drawing = DxfError::from(Refusal::Import(limit())).text();
    assert_eq!(ew_api::checks::messages::text(&drawing, "en-GB"), en);
    assert_eq!(ew_api::checks::messages::text(&drawing, "nl-NL"), nl);
    // The log line of a refusal is its kind, never a sentence.
    assert_eq!(
        CatalogError::Import(limit()).to_string(),
        "refused-limit: limit_what=row-count, limit=5"
    );
}

/// A member of a column map reads in an import's sentence as the mapping form shows it: one text per member, in the
/// reader's language (a part's member, an EPLAN report's member, a free value of the column's own).
#[test]
fn a_member_of_a_map_reads_in_an_import_sentence_as_the_mapping_names_it() {
    use ew_interop_api::{CatalogSay, PartMember};
    let said = |member: &str, lang| {
        ew_api::import::said(
            &CatalogSay::MapColumnMissing {
                header: ew_interop_api::Datum::from_file("EAN"),
                member: PartMember::of(&ew_api::catalog::Member::parse(member).expect("a member")),
            }
            .into(),
            lang,
        )
    };
    for (member, en, nl) in [
        ("gtin", "Identity \u{25b8} GTIN", "Identiteit \u{25b8} GTIN"),
        (
            "description.nl",
            "Identity \u{25b8} Description, Dutch",
            "Identiteit \u{25b8} Omschrijving, Nederlands",
        ),
        (
            "tech_data.nennstrom",
            "Technical data: nennstrom",
            "Technische gegevens: nennstrom",
        ),
    ] {
        assert_eq!(
            said(member, "en-GB"),
            format!("the mapped column “EAN” ({en}) is not in the table")
        );
        assert_eq!(
            said(member, "nl-NL"),
            format!("de gekoppelde kolom “EAN” ({nl}) staat niet in de tabel")
        );
    }
}

/// The errors of the program's own types (a decimal, a date, a colour, an image, a row of the symbol map) are words of the
/// program, never the error's English quoted: each reads in Dutch with no English in it, in full.
#[test]
fn the_program_s_own_errors_read_in_dutch_with_no_english_in_them() {
    use ew_interop_api::{ColourWhy, Datum, ImageWhy, NumberWhy, QetSay, RefuseSay, Say, TablesSay};
    let nl = |say: Say| ew_api::import::said(&say, "nl-NL");
    let from_file = Datum::from_file;
    assert_eq!(
        nl(TablesSay::CellNotDec {
            column: from_file("parts"),
            value: from_file("1.50"),
            number_why: NumberWhy::NotCanonical,
        }
        .into()),
        "rij overgeslagen: kolom “parts”: “1.50” is geen decimaal getal: het staat niet in de canonieke vorm (hoogstens 3 decimalen, geen nullen aan het eind, geen '+', geen '-0', geen voorloopnullen)"
    );
    assert_eq!(
        nl(TablesSay::CellNotDate {
            column: from_file("created"),
            value: from_file("31-12-2026"),
        }
        .into()),
        "rij overgeslagen: kolom “created”: “31-12-2026” is geen datum (JJJJ-MM-DD)"
    );
    assert_eq!(
        nl(TablesSay::CellColourInvalid {
            column: from_file("colour"),
            value: from_file("BKBNRD"),
            colour_why: ColourWhy::Count,
        }
        .into()),
        "rij overgeslagen: kolom “colour”: “BKBNRD”: een kleur heeft een of twee codes"
    );
    assert_eq!(
        nl(TablesSay::RectReversed {
            value: from_file("10;10;0;0")
        }
        .into()),
        "rij overgeslagen: kolom `embedded_rect`: “10;10;0;0” heeft een tweede hoek die kleiner is dan de eerste"
    );
    assert_eq!(
        nl(QetSay::ImageRefused {
            image_why: ImageWhy::TooManyPixels,
        }
        .into()),
        "afbeelding overgeslagen: de afbeelding heeft meer pixels dan in een tekening kunnen worden getoond. Verklein de afbeelding in het bronbestand en voeg die opnieuw toe."
    );
    assert_eq!(
        nl(RefuseSay::QetMapCpsCount {
            line: 2u32.into(),
            name: from_file("coil.elmt"),
            terminals: 2u32.into(),
            count: 1u32.into(),
        }
        .into()),
        "symbol-map.csv, regel 2: coil.elmt heeft 2 aansluitingen. De rij heeft 1 aansluitpunt."
    );
}

/// The three ways of a Dutch window that read English: a source key that is none (the map form), a drawing import that
/// the transaction refuses or the cache cannot keep, and the library's own error; each is worded by its error's own words.
#[test]
fn a_source_key_a_refused_drawing_and_a_parts_error_read_in_dutch() {
    use ew_api::catalog::{CatalogError, map_path};
    use ew_api::dxf::DxfError;
    use ew_api::import::{ApplyError, Said};
    let root = crate::common::Dir(ew_testdir::fresh_dir("walk-source-key"));
    let Err(e) = map_path(&root.0, "a b/c") else {
        panic!("a key that is no file name is refused")
    };
    assert!(matches!(e, CatalogError::SourceKey(_)));
    assert_eq!(
        e.said("nl-NL"),
        "“a b/c” is geen bronsleutel (1 tot 64 tekens: a-z, 0-9, `-`, `_`, `.`, maar geen `.` als eerste teken)"
    );
    assert_eq!(
        e.said("en-GB"),
        "“a b/c” is not a source key (1 to 64 characters: a-z, 0-9, `-`, `_`, `.`, but not `.` as the first character)"
    );
    assert_eq!(
        DxfError::Cache.said("nl-NL"),
        "Het bestand van de ondergrond kon niet in de ondergrondcache worden opgeslagen. Sluit het in plaats daarvan in."
    );
    let too_large = DxfError::Apply(ApplyError::TooLarge {
        file: "plan.dxf".to_owned(),
        records: 9,
    });
    assert_eq!(
        too_large.said("nl-NL"),
        "plan.dxf is te groot voor één import (maximaal 9 records). Er is niets geïmporteerd."
    );
    assert_eq!(
        DxfError::Apply(ApplyError::NoLineage).said("nl-NL"),
        "De importherkomst ontbreekt. Er is niets geïmporteerd."
    );
    assert_eq!(
        CatalogError::NeedsBump(vec![ew_api::Text::bare("A1 (1.0.0)")]).said("nl-NL"),
        "1 artikel is gewijzigd sinds de versie is gepubliceerd. Voer de import uit met `--bump` om het als de volgende patchversie op te slaan. Gewijzigd: A1 (1.0.0)"
    );
}

/// The types below the importers are worded by one function each: every variant of `InputError`, `TextError` and
/// `SchemaError` reads by a key with words in en-GB and in nl-NL, never as the type's English. A new variant of the
/// first or the last stops the build here; `TextError` is non-exhaustive, and its function words a reason it does not
/// know yet in general words.
#[test]
fn every_variant_below_the_importers_has_words_in_both_languages() {
    use ew_api::output::InputError;
    use ew_mltext::TextError;
    use ew_schema::{Cause, MalformedVariant, SchemaError, ValueCause};
    let input = [
        InputError::Invalid(ew_api::ident_error_text(&TextError::EmptyIdent)),
        InputError::UnknownPart("533356".into()),
        InputError::Ambiguous {
            choices: vec![
                ("1.5".into(), serde_json::json!("1.5")),
                ("1500".into(), serde_json::json!("1500")),
            ],
            words: None,
        },
        InputError::NotOneOf {
            typed: "hole".into(),
            options: vec!["round".into(), "square".into()],
        },
    ];
    let mut texts: Vec<ew_api::Text> = input
        .iter()
        .map(|e| match e {
            InputError::Invalid(_)
            | InputError::UnknownPart(_)
            | InputError::Ambiguous { .. }
            | InputError::NotOneOf { .. } => e.why("1,500"),
        })
        .collect();
    texts.extend(
        [
            TextError::InvalidLangTag,
            TextError::NonCanonicalLangTag,
            TextError::NotNfc,
            TextError::EmptyIdent,
            TextError::SurroundingWhitespace,
            TextError::ControlCharacter,
            TextError::EmptyLanguageText,
            TextError::NoLanguages,
            TextError::UnsortedLanguages,
        ]
        .iter()
        .map(ew_api::ident_error_text),
    );
    let path = || "/tech_data/0".to_owned();
    let schema = [
        SchemaError::Float,
        SchemaError::IntegerOutOfRange,
        SchemaError::ReversedRect,
        SchemaError::InvalidDate,
        SchemaError::InvalidHash,
        SchemaError::ColourCount,
        SchemaError::MissingKind,
        SchemaError::UnknownKind("gizmo".into()),
        SchemaError::WrongFamily("part".into()),
        SchemaError::UnsupportedVersion {
            kind: "device",
            found: 9,
            expected: 1,
        },
        SchemaError::Json {
            message: "expected value at line 1 column 7".into(),
        },
        SchemaError::Json {
            message: "EOF while parsing".into(),
        },
        SchemaError::DuplicateMember {
            path: path(),
            key: "key".into(),
        },
        SchemaError::UnsortedList { path: path() },
        SchemaError::DuplicateKey {
            path: path(),
            key: "in".into(),
        },
        SchemaError::SlotListedTwice {
            path: path(),
            arrangement: "full".into(),
            slot: 2,
        },
        SchemaError::MalformedVariant(MalformedVariant {
            path: path(),
            variant: "ident".into(),
            message: "m".into(),
            cause: None,
        }),
        SchemaError::MalformedVariant(MalformedVariant {
            path: path(),
            variant: "ident".into(),
            message: "m".into(),
            cause: Some(Cause::Text(TextError::NotNfc)),
        }),
        SchemaError::Invalid {
            path: path(),
            message: "m".into(),
        },
        SchemaError::Cause {
            path: path(),
            cause: Cause::Id(ew_ids::ParseIdError),
        },
        SchemaError::CompanyCodeIsIec("RD".into()),
    ];
    // Every typed cause of a type of ours that refuses a value inside its own `Deserialize`.
    use ew_units::UnitsError as U;
    texts.extend(
        [
            U::IntegerOutOfRange,
            U::ZeroGrid,
            U::GridTooFine,
            U::UnreducedGrid,
            U::NotUnitQuaternion,
            U::NotSignNormalized,
            U::InvalidDecimal,
            U::NonCanonicalDecimal,
            U::DecimalOverflow,
            U::DuplicateGridMember,
            U::DuplicatePoseMember,
        ]
        .into_iter()
        .map(Cause::Units)
        .chain([
            Cause::Text(TextError::NotNfc),
            Cause::Id(ew_ids::ParseIdError),
            Cause::Aspect(ew_rds::UnknownAspect),
            Cause::Rds(ew_rds::RdsError::InvalidLetterCode),
            Cause::Rds(ew_rds::RdsError::ReservedLetter),
            Cause::Value(ValueCause::Date),
            Cause::Value(ValueCause::Hash),
            Cause::Value(ValueCause::ColourCount),
            Cause::Value(ValueCause::ReversedRect),
            Cause::Value(ValueCause::Rgb("red".into())),
            Cause::Value(ValueCause::Digest("xyz".into())),
            Cause::Value(ValueCause::ConflictShape),
            Cause::Value(ValueCause::ProductAspect),
            Cause::Value(ValueCause::NotAVariant),
            Cause::Value(ValueCause::NotAMap),
            Cause::Value(ValueCause::NotAPinMap),
            Cause::Value(ValueCause::NotADocument),
            Cause::Schema(Box::new(SchemaError::UnsortedList { path: path() })),
        ])
        .map(|c| ew_api::cause_text(&c)),
    );
    texts.extend(schema.iter().map(|e| match e {
        SchemaError::Float
        | SchemaError::IntegerOutOfRange
        | SchemaError::ReversedRect
        | SchemaError::InvalidDate
        | SchemaError::InvalidHash
        | SchemaError::ColourCount
        | SchemaError::MissingKind
        | SchemaError::UnknownKind(_)
        | SchemaError::WrongFamily(_)
        | SchemaError::UnsupportedVersion { .. }
        | SchemaError::Json { .. }
        | SchemaError::DuplicateMember { .. }
        | SchemaError::UnsortedList { .. }
        | SchemaError::DuplicateKey { .. }
        | SchemaError::SlotListedTwice { .. }
        | SchemaError::MalformedVariant(_)
        | SchemaError::Invalid { .. }
        | SchemaError::Cause { .. }
        | SchemaError::CompanyCodeIsIec(_) => ew_api::schema_error_text(e),
    }));
    let missing: Vec<String> = texts
        .iter()
        .flat_map(|t| {
            ["en-GB", "nl-NL"].into_iter().filter_map(move |tag| {
                let has = t
                    .home()
                    .and_then(|home| home.language(tag))
                    .is_some_and(|l| !t.is_bare() && l.has_message(t.key()));
                (!has).then(|| format!("{tag}: `{}` ({t})", t.key(), t = t.english()))
            })
        })
        .collect();
    assert!(missing.is_empty(), "without words: {missing:#?}");
}

/// A tab in a cell the format stores as an identifier, and a number beyond the format's, are refused at the
/// catalogue's parts import with their typed reason in either language, not with the parser's English.
#[test]
fn a_tab_in_a_catalogue_cell_is_refused_with_its_reason_in_both_languages() {
    use ew_api::catalog::{CatalogTarget, ColumnMap, parse_parts};
    let map = ColumnMap::new(
        None,
        [
            ("manufacturer", "Maker"),
            ("part_number", "Article"),
            ("type_designation", "Type"),
            ("tech_data.curve", "Curve"),
            ("tech_data.in", "In"),
        ],
    )
    .expect("the map");
    let table = "Maker;Article;Type;Curve;In\nExample;T-1;;C\tD;\nExample;T-2;A\tB;;\nExample;\"T\t3\";;;\n\
                 Example;T-4;;;99999999999999999999 A\n";
    let input = ImportInput::new("parts.csv", table.as_bytes().to_vec()).expect("an input");
    let target = CatalogTarget::new(Uuid::from_u128(1));
    let import = parse_parts(
        &input,
        &map,
        &[],
        &target,
        &ew_api::part_store::Functions::default().lay(ew_api::part_store::Word::Table),
    )
    .expect("the import");
    let entries: Vec<ReportEntry> = import.report.entries.clone();
    let en: Vec<String> = stored_words(&entries, "en-GB")
        .into_iter()
        .map(|(_, w)| w)
        .collect();
    let nl: Vec<String> = stored_words(&entries, "nl-NL")
        .into_iter()
        .map(|(_, w)| w)
        .collect();
    for (en_words, nl_words) in [
        (
            "row rejected: column “Curve”: “C\tD” is not an identifier: the identifier contains a control character",
            "rij geweigerd: kolom “Curve”: “C\tD” is geen identificatie: de identificatie bevat een stuurteken",
        ),
        (
            "row rejected: column “Type”: “A\tB” is not an identifier: the identifier contains a control character",
            "rij geweigerd: kolom “Type”: “A\tB” is geen identificatie: de identificatie bevat een stuurteken",
        ),
        (
            "row rejected: the part number “T\t3” is not an identifier: the identifier contains a control character",
            "rij geweigerd: het artikelnummer “T\t3” is geen identificatie: de identificatie bevat een stuurteken",
        ),
        (
            "row rejected: column “In”: the number in “99999999999999999999 A” is not valid: it is out of range",
            "rij geweigerd: kolom “In”: het getal in “99999999999999999999 A” is ongeldig: het ligt buiten het bereik",
        ),
    ] {
        assert!(en.iter().any(|w| w == en_words), "{en_words} in {en:#?}");
        assert!(nl.iter().any(|w| w == nl_words), "{nl_words} in {nl:#?}");
    }
}

/// Every refusal of a table of the person's own that an import reads (the symbol map beside a QElectroTech file, the
/// EPLAN function-definition rows) is worded by keys in both languages: no backtick, no reader's English, the place in
/// the file in the reader's words. Every kind is walked; the match below fails the build on a kind added to either type
/// until it is walked too.
#[test]
fn every_refusal_of_a_map_file_reads_in_both_languages() {
    use ew_api::import::MapFileError;
    use ew_import_eplan::{FndefMapError, FndefMapWhy as F};
    use ew_import_qet::{BindKind, MapError, MapWhy as M};
    let rows = [
        M::NoElement,
        M::MappedAlready {
            element: "coil.elmt".into(),
            earlier: 2,
        },
        M::NoFunction,
        M::UnknownFunction {
            key: "ew.fn.x".into(),
        },
        M::NotBound {
            key: "ew.fn.lamp".into(),
        },
        M::NoCp {
            key: "ew.fn.coil".into(),
            cp: "X9".into(),
            has: vec!["A1".into(), "A2".into()],
        },
        M::CpTwice { cp: "A1".into() },
        M::NoText { cell: "a b".into() },
        M::NotTaken { kind: BindKind::Coil },
        M::NotTaken {
            kind: BindKind::Contact,
        },
        M::NotTaken {
            kind: BindKind::Terminal,
        },
        M::NotTaken { kind: BindKind::Ip },
    ];
    let fndefs = [
        F::NotToml,
        F::NotRows,
        F::RowIncomplete,
        F::UnknownFndef("ew.fn.x".into()),
    ];
    for w in &rows {
        match w {
            M::NoElement
            | M::MappedAlready { .. }
            | M::NoFunction
            | M::UnknownFunction { .. }
            | M::NotBound { .. }
            | M::NoCp { .. }
            | M::CpTwice { .. }
            | M::NoText { .. }
            | M::NotTaken { .. } => {}
        }
    }
    for w in &fndefs {
        match w {
            F::NotToml | F::NotRows | F::RowIncomplete | F::UnknownFndef(_) => {}
        }
    }
    let csv = ew_import_tables::csv::parse(b"element,function\n\"a\n", &Default::default()).unwrap_err();
    let mut all = vec![
        MapFileError::Unreadable {
            file: "symbol-map.csv".into(),
        },
        MapFileError::TooLarge {
            file: "fndef-map.toml".into(),
            limit: 1 << 20,
        },
        MapFileError::Table(ew_import_tables::csv_refusal("symbol-map.csv", &csv)),
        MapFileError::UnknownColumn {
            column: "kind".into(),
        },
        MapFileError::MissingColumn { column: "element" },
    ];
    all.extend(rows.into_iter().map(|why| {
        MapFileError::SymbolRow(MapError {
            line: 4,
            column: "tag",
            why,
        })
    }));
    all.extend(fndefs.into_iter().map(|why| MapFileError::FndefRows {
        file: "fndef-map.toml".into(),
        error: FndefMapError {
            line: 4,
            column: 3,
            why,
        },
    }));
    for e in &all {
        let (en, nl) = (e.said("en-GB"), e.said("nl-NL"));
        assert!(!en.contains('`') && !nl.contains('`'), "{en} / {nl}");
        assert_ne!(en, nl, "{e:?}");
        assert!(!nl.contains("line "), "{nl}");
        if matches!(e, MapFileError::SymbolRow(_) | MapFileError::FndefRows { .. }) {
            assert!(
                en.contains(", line 4, ") && nl.contains(", regel 4, "),
                "{en} / {nl}"
            );
        }
    }
}
