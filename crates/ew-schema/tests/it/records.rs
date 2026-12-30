// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Canonical-line round trips: the doc 05 §3.5 examples byte for byte, one golden line per implemented
//! kind, unknown members and variants, `$v`, and the rejection rules.

use crate::common;

use common::fill;
use common::lines::{DOC05_LINES, DOC05_PART, GOLDEN, GOLDEN_LIB};
use ew_schema::{ColourCode, ConnectionKind, Csa, Kind, LibDocument, PageType, Record, SchemaError, Unit};
use serde_json::Value;

/// Parses a line, serialises it compactly and returns the result.
fn round_trip(line: &str) -> String {
    let record: Record = serde_json::from_str(line).unwrap_or_else(|e| panic!("parse failed: {e}\n{line}"));
    serde_json::to_string(&record).unwrap()
}

/// Asserts that `line` is canonical: parse → serialise gives the same bytes, and the typed value equals
/// the line as a JSON value.
fn assert_canonical(line: &str) -> Record {
    assert_eq!(round_trip(line), line, "not canonical");
    let record: Record = serde_json::from_str(line).unwrap();
    let expected: Value = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_value(&record).unwrap(), expected);
    record
}

fn assert_lib_canonical(doc: &str) -> LibDocument {
    let parsed: LibDocument =
        serde_json::from_str(doc).unwrap_or_else(|e| panic!("parse failed: {e}\n{doc}"));
    assert_eq!(serde_json::to_string(&parsed).unwrap(), doc, "not canonical");
    parsed
}

// ---------------------------------------------------------------------------------------------------------
// Doc 05 §3.5, verbatim

#[test]
fn doc05_example_lines_round_trip_byte_for_byte() {
    let kinds: Vec<Option<Kind>> = DOC05_LINES
        .iter()
        .map(|line| assert_canonical(line).kind())
        .collect();
    assert_eq!(
        kinds,
        [
            Some(Kind::Page),
            Some(Kind::Representation),
            Some(Kind::Connection),
            Some(Kind::Device),
            Some(Kind::Function),
            Some(Kind::Device),
        ]
    );
}

#[test]
fn doc05_example_values_are_typed() {
    let Record::Connection(w7) = serde_json::from_str(DOC05_LINES[2]).unwrap() else {
        panic!("W7 is a connection");
    };
    assert_eq!(w7.kind, ConnectionKind::Wire);
    assert_eq!(w7.overrides.csa, Some(Csa::Mm2(ew_units::Dec3(2_500))));
    assert!(w7.overrides.show_marker);
    let Record::Device(g1) = serde_json::from_str(DOC05_LINES[3]).unwrap() else {
        panic!("-102G1 is a device");
    };
    assert_eq!(g1.tag.letter.as_str(), "G");
    let ew_schema::TechVal::Quantity(q) = &g1.tech_data[0].value else {
        panic!("i_out is a quantity");
    };
    assert_eq!(q.unit, Unit::A);
}

/// The doc 05 §3.5 part copy, compacted, with the abbreviated IDs and hash filled in. Licence and sources
/// are members of the part's `meta` provenance object (doc 05 §3.4, doc 07 §2.1).
#[test]
fn doc05_part_copy_round_trips() {
    let doc = fill(DOC05_PART);
    let LibDocument::Part(copy) = assert_lib_canonical(&doc) else {
        panic!("a part");
    };
    assert_eq!(copy.version, "1.2.0");
    assert_eq!(copy.item.cp_pattern.len(), 7);
    assert_eq!(copy.item.meta.licence.as_deref(), Some("CC0-1.0"));
    assert_eq!(copy.item.meta.sources, ["golden tables"]);
    assert!(copy.item.extra.is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// Golden lines, one or more per implemented kind

#[test]
fn golden_lines_are_canonical() {
    for template in GOLDEN {
        assert_canonical(&fill(template));
    }
}

#[test]
fn every_implemented_record_kind_has_a_golden_line() {
    let seen: std::collections::BTreeSet<Kind> = GOLDEN
        .iter()
        .map(|t| serde_json::from_str::<Record>(&fill(t)).unwrap().kind().unwrap())
        .collect();
    for kind in Kind::ALL {
        if kind.status() == ew_schema::KindStatus::Implemented && !kind.is_library() {
            assert!(seen.contains(&kind), "{kind} has no golden line");
        }
    }
}

#[test]
fn golden_lineage_namespace_is_derived_from_its_anchor() {
    let ns = ew_ids::v5::lineage_namespace("csv", &ew_ids::v5::LineageAnchor::Fixed("golden")).unwrap();
    let line = fill(r#"{"$k":"import_lineage","id":"@LIN","importer":"csv","source_name":"tables","anchor":{"fixed":"golden"},"namespace":"NS"}"#)
        .replace("NS", &ns.to_string());
    let Record::ImportLineage(l) = assert_canonical(&line) else {
        panic!("a lineage");
    };
    assert_eq!(l.namespace.as_uuid(), ns);
}

#[test]
fn golden_library_documents_are_canonical() {
    let seen: std::collections::BTreeSet<Kind> = GOLDEN_LIB
        .iter()
        .filter_map(|t| assert_lib_canonical(&fill(t)).kind())
        .collect();
    let library = Kind::ALL
        .into_iter()
        .filter(|k| k.is_library() && k.status() == ew_schema::KindStatus::Implemented);
    assert_eq!(seen, library.collect(), "every library kind has a document");
}

#[test]
fn a_text_slot_style_is_optional_and_round_trips() {
    // The golden symbol has two slots without a style; the member is written only when present.
    let plain = fill(GOLDEN_LIB[1]);
    let LibDocument::Symbol(copy) = assert_lib_canonical(&plain) else {
        panic!("a symbol");
    };
    assert!(copy.item.text_slots.iter().all(|s| s.style.is_none()));
    assert!(!plain.contains("\"style\":\"xref.device\""));

    let styled = plain.replacen(
        r#""max_width":10000000}"#,
        r#""max_width":10000000,"style":"xref.device"}"#,
        1,
    );
    assert_ne!(styled, plain);
    let LibDocument::Symbol(copy) = assert_lib_canonical(&styled) else {
        panic!("a symbol");
    };
    let styles: Vec<Option<&str>> = copy
        .item
        .text_slots
        .iter()
        .map(|s| s.style.as_ref().map(|n| n.as_str()))
        .collect();
    assert_eq!(styles, [None, Some("xref.device")]);
}

#[test]
fn a_function_template_entry_is_optional_appended_and_round_trips() {
    // ADR-0011 amendment 1: `Function.template_entry` is optional, written only when present, after the
    // existing members and before unknown ones; a line without it (every file written before it) is unchanged.
    let plain = fill(
        r#"{"$k":"function","id":"@FN_S51","device":"@DEV_S51","def":"@FNDEF_MCB","role":"aux","source_ref":{"lineage":"@LIN","key":"k"}}"#,
    );
    let Record::Function(f) = assert_canonical(&plain) else {
        panic!("a function");
    };
    assert_eq!(f.template_entry, None);

    let with = plain.replacen(r#""key":"k"}}"#, r#""key":"k"},"template_entry":3}"#, 1);
    assert_ne!(with, plain);
    let Record::Function(f) = assert_canonical(&with) else {
        panic!("a function");
    };
    assert_eq!(f.template_entry, Some(3));

    // An unknown member of a newer minor stays after it.
    let newer = with.replacen(r#""template_entry":3}"#, r#""template_entry":3,"zz":1}"#, 1);
    assert_canonical(&newer);
    // A negative or non-integer index is not a function line of this format.
    for bad in [r#""template_entry":-1}"#, r#""template_entry":"3"}"#] {
        let line = with.replacen(r#""template_entry":3}"#, bad, 1);
        assert!(serde_json::from_str::<Record>(&line).is_err(), "{line}");
    }
}

/// A page's grid is read as at least 1 mm and at most 100 mm; a grid between them stays as it is stored, and what is no grid
/// is refused.
#[test]
fn a_page_grid_is_read_between_1_mm_and_100_mm() {
    let read = |grid: &str| {
        let line = fill(r#"{"$k":"page","id":"@P103","folio":{"number":3},"kind":"multi_line","grid":GRID}"#);
        serde_json::from_str::<Record>(&line.replace("GRID", grid)).map(|r| match r {
            Record::Page(p) => (p.grid.num(), p.grid.den()),
            r => panic!("{r:?}"),
        })
    };
    for (stored, taken) in [
        ((1, 1), (1_000_000, 1)),
        ((7, 1), (1_000_000, 1)),
        ((900_000, 1), (1_000_000, 1)),
        ((1_000_000, 1), (1_000_000, 1)),
        ((7_937_500, 3), (7_937_500, 3)),
        ((4_000_000, 1), (4_000_000, 1)),
        ((5_000_000, 1), (5_000_000, 1)),
        ((100_000_000, 1), (100_000_000, 1)),
        ((100_000_001, 1), (100_000_000, 1)),
        ((9_007_199_254_740_991_u64, 1), (100_000_000, 1)),
    ] {
        let grid = format!(r#"{{"num":{},"den":{}}}"#, stored.0, stored.1);
        assert_eq!(read(&grid).unwrap(), taken, "{grid}");
    }
    for bad in [r#"{"num":0,"den":1}"#, r#"{"num":"4 mm","den":1}"#, "null"] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// Unknown content

#[test]
fn unknown_members_are_kept_and_written_last_in_byte_order() {
    // Unknown members anywhere in the object, including nested ones and plugin keys.
    let input = fill(
        r#"{"$k":"page","alpha":{"b":1,"a":2},"id":"@P103","folio":{"zz":true,"number":3},"kind":"bus_topology","plugin.acme.note":"x","title":"Bus Topology - Profibus","Zeta":[1,2],"grid":{"num":7937500,"den":3}}"#,
    );
    let expected = fill(
        r#"{"$k":"page","id":"@P103","folio":{"number":3,"zz":true},"kind":"bus_topology","title":"Bus Topology - Profibus","grid":{"num":7937500,"den":3},"Zeta":[1,2],"alpha":{"a":2,"b":1},"plugin.acme.note":"x"}"#,
    );
    assert_eq!(round_trip(&input), expected);
    assert_canonical(&expected);
}

#[test]
fn unknown_device_aspects_follow_the_known_ones() {
    // `assembly` is typed; `bus_node` is not implemented yet and stays in `extra`, after the known
    // aspects.
    let line = fill(
        r#"{"$k":"device","id":"@DEV_G1","tag":{"letter":"U","counter":1},"cable":{},"assembly":{"bom_basis":"components"},"bus_node":{"role":"slave"}}"#,
    );
    let Record::Device(d) = assert_canonical(&line) else {
        panic!("a device");
    };
    assert!(d.aspects.cable.is_some());
    assert_eq!(
        d.aspects.assembly.as_ref().map(|a| &a.bom_basis),
        Some(&ew_schema::BomBasis::Components)
    );
    assert_eq!(d.extra.len(), 1);
}

#[test]
fn the_assembly_aspect_is_typed() {
    // Doc 03 §7: two order codes on -201U1, the second covering two children.
    let line = fill(
        r#"{"$k":"device","id":"@DEV_G1","tag":{"letter":"U","counter":1},"assembly":{"configs":[{"label":{"en-GB":"Order Code 1"},"order_code":"51E-F13GCQP-D+H2GG","part":{"copy":"@PART_NEBU"},"covers":["@DEV_G1"]},{"order_code":"32P-VGL-R-MAHAHAHAHAHAHUL3LAHU-28MS","covers":["@DEV_S51","@DEV_X1031"]}]}}"#,
    );
    let Record::Device(d) = assert_canonical(&line) else {
        panic!("a device");
    };
    let a = d.aspects.assembly.as_ref().expect("the assembly aspect");
    assert_eq!(a.configs.len(), 2);
    assert_eq!(a.configs[0].order_code.as_str(), "51E-F13GCQP-D+H2GG");
    assert!(a.configs[0].part.is_some());
    assert_eq!(a.configs[1].covers.len(), 2);
    assert_eq!(a.bom_basis, ew_schema::BomBasis::Assembly);
    assert!(d.extra.is_empty());
}

#[test]
fn the_assembly_aspect_is_written_before_the_plc_aspects() {
    // Doc 05 §3.1: strip, terminal, cable, assembly, plc_station, plc_module, then the later aspects.
    let line = fill(
        r#"{"$k":"device","id":"@DEV_G1","tag":{"letter":"U","counter":1},"assembly":{"bom_basis":"components"},"plc_station":{"config_project":"@PLC1","role":"valve_terminal"},"plc_module":{},"bus_node":{"role":"slave"}}"#,
    );
    assert_canonical(&line);
    let assembly = r#""assembly":{"bom_basis":"components"},"#;
    let shuffled = line
        .replace(assembly, "")
        .replace(r#""bus_node""#, &format!("{assembly}\"bus_node\""));
    assert_ne!(shuffled, line);
    assert_eq!(round_trip(&shuffled), line);
}

#[test]
fn unknown_enum_variants_are_kept() {
    let cases = [
        r#"{"$k":"page","id":"@P103","folio":{"number":3},"kind":"wiring_matrix","grid":{"num":7937500,"den":3}}"#,
        r#"{"$k":"connection","id":"@CON_W7","a":{"cp":["@FN_S51",0]},"b":{"port":["@FN_F1",4]},"kind":{"fluid":{"tube":{"od":8000000}}}}"#,
        r#"{"$k":"conductor","id":"@COND_BN","cable":"@DEV_W106_1","core":"X","colour":[{"foreign":"BR"},{"pantone":"7462"}],"csa":{"swg":12}}"#,
        r#"{"$k":"structure_node","id":"@FN_P01","aspect":"zone","code":"Z1"}"#,
        r#"{"$k":"page","id":"@P103","folio":{"number":3},"kind":"multi_line","structure":{"location":"later"},"grid":{"num":7937500,"den":3}}"#,
    ];
    for template in cases {
        assert_canonical(&fill(template));
    }
    let Record::Page(p) = serde_json::from_str(&fill(cases[0])).unwrap() else {
        panic!("a page");
    };
    assert!(matches!(p.kind, PageType::Unknown(_)));
    let Record::Conductor(c) = serde_json::from_str(&fill(cases[2])).unwrap() else {
        panic!("a conductor");
    };
    let codes = c.colour.unwrap();
    assert!(matches!(codes.codes()[0], ColourCode::Foreign(_)));
    assert!(matches!(codes.codes()[1], ColourCode::Unknown(_)));
    assert!(matches!(c.csa, Some(Csa::Unknown(_))));
}

/// Records of reserved and unknown kinds are kept as `Record::Unknown` with every member. Their members
/// re-emit in byte-wise key order; keeping an untouched line byte for byte is the format writer's
/// original-line rule (doc 05 §10.3).
#[test]
fn unknown_and_reserved_kinds_are_kept() {
    for line in [
        r#"{"$k":"comment","id":"0192f3a0-0000-7000-8000-000000000001","rule":"EW-CORE-047","text":"accepted"}"#,
        r#"{"$k":"hologram","beam":[1,2],"id":"0192f3a0-0000-7000-8000-000000000002"}"#,
    ] {
        let record: Record = serde_json::from_str(line).unwrap();
        assert!(matches!(record, Record::Unknown(_)));
        assert_eq!(record.kind(), None);
        assert!(record.kind_name().is_some());
        assert!(record.id().is_some());
        assert_eq!(record.anchor_ref(), ew_schema::AnchorRef::Unknown);
        assert_eq!(serde_json::to_string(&record).unwrap(), line);
    }
    let unsorted = r#"{"$k":"hologram","id":"0192f3a0-0000-7000-8000-000000000002","beam":[1,2]}"#;
    let record: Record = serde_json::from_str(unsorted).unwrap();
    let expected: Value = serde_json::from_str(unsorted).unwrap();
    assert_eq!(serde_json::to_value(&record).unwrap(), expected);
}

// ---------------------------------------------------------------------------------------------------------
// $v

#[test]
fn schema_version_is_omitted_when_one_and_read_when_present() {
    let with_v = fill(r#"{"$k":"section","id":"@SEC1","$v":1,"number":1,"folio_range":[100,199]}"#);
    let without = fill(r#"{"$k":"section","id":"@SEC1","number":1,"folio_range":[100,199]}"#);
    assert_eq!(round_trip(&with_v), without);
    let newer = fill(r#"{"$k":"section","id":"@SEC1","$v":2,"number":1,"folio_range":[100,199]}"#);
    let err = serde_json::from_str::<Record>(&newer).unwrap_err().to_string();
    assert!(err.contains("$v 2"), "{err}");
}

// ---------------------------------------------------------------------------------------------------------
// Rejections

#[test]
fn floats_are_rejected_everywhere() {
    for template in [
        // a typed integer
        r#"{"$k":"section","id":"@SEC1","number":1.0,"folio_range":[100,199]}"#,
        // a length in nm
        r#"{"$k":"junction","id":"@JN_J1","page":"@P101","at":[1e3,0],"style":"dot","sequence":[]}"#,
        // an unknown member
        r#"{"$k":"section","id":"@SEC1","number":1,"folio_range":[100,199],"x":0.5}"#,
        // inside an unknown enum value
        r#"{"$k":"page","id":"@P103","folio":{"number":3},"kind":{"future":1.5},"grid":{"num":7937500,"den":3}}"#,
        // an AWG size
        r#"{"$k":"conductor","id":"@COND_BN","cable":"@DEV_W106_1","core":"X","csa":{"awg":18.0}}"#,
    ] {
        let line = fill(template);
        assert!(serde_json::from_str::<Record>(&line).is_err(), "accepted: {line}");
    }
    assert_eq!(
        ew_schema::check_value(&serde_json::json!([1, {"a": 2.5}])),
        Err(SchemaError::Float)
    );
}

#[test]
fn unsafe_integers_and_bad_decimals_are_rejected() {
    for template in [
        r#"{"$k":"connection","id":"@CON_W7","a":{"cp":["@FN_S51",0]},"b":{"cp":["@FN_F1",0]},"x":9007199254740992}"#,
        r#"{"$k":"conductor","id":"@COND_BN","cable":"@DEV_W106_1","core":"X","csa":"2.50"}"#,
        r#"{"$k":"conductor","id":"@COND_BN","cable":"@DEV_W106_1","core":"X","colour":[]}"#,
        r#"{"$k":"conductor","id":"@COND_BN","cable":"@DEV_W106_1","core":"X","colour":["BK","BU","WH"]}"#,
    ] {
        let line = fill(template);
        assert!(serde_json::from_str::<Record>(&line).is_err(), "accepted: {line}");
    }
}

#[test]
fn reversed_rects_are_rejected() {
    let ok = fill(
        r#"{"$k":"report_block","id":"@RB_PD201","source":{"kind":"part_data"},"form":"@FORM_TOC","first_folio":201,"embedded":{"page":"@P201","rect":[[5,5],[5,5]]}}"#,
    );
    assert_canonical(&ok);
    let reversed = ok.replace("[[5,5],[5,5]]", "[[5,5],[4,6]]");
    let err = serde_json::from_str::<Record>(&reversed).unwrap_err().to_string();
    assert!(err.contains("reversed"), "{err}");
}

#[test]
fn library_kinds_are_not_records_and_vice_versa() {
    let doc = fill(GOLDEN_LIB[0]);
    assert!(serde_json::from_str::<Record>(&doc).is_err());
    let line = fill(GOLDEN[1]);
    assert!(serde_json::from_str::<LibDocument>(&line).is_err());
    assert!(serde_json::from_str::<Record>(r#"{"id":"x"}"#).is_err());
}

// ---------------------------------------------------------------------------------------------------------
// revision (doc 03 §18)

#[test]
fn a_revision_is_typed_and_lives_in_the_revisions_file() {
    let line = fill(
        r#"{"$k":"revision","id":"@REV_V2","label":"V2.0","date":"2025-04-14","author":"engineer","checker":"checker","description":{"en-GB":"Changes on 101 and 106"},"state":"open","page_notes":[{"page":"@P1"},{"page":"@P103","description":{"en-GB":"Supply moved"}}]}"#,
    );
    let record = assert_canonical(&line);
    assert_eq!(record.kind(), Some(Kind::Revision));
    assert_eq!(record.anchor_ref(), ew_schema::AnchorRef::Root);
    assert_eq!(
        record.file_rule(),
        Some(ew_schema::FileRule::RootFile("revisions.jsonl"))
    );
    let Record::Revision(r) = record else {
        panic!("a revision");
    };
    assert_eq!(r.label.as_str(), "V2.0");
    assert!(r.is_open());
    assert_eq!(r.date, Some(ew_schema::Date::new(2025, 4, 14).unwrap()));
    assert_eq!(r.author, Some(ew_schema::PartyRole::Engineer));
    assert_eq!(r.checker, Some(ew_schema::PartyRole::Checker));
    assert_eq!(r.page_notes.len(), 2);
    assert!(r.page_notes[0].description.is_empty());
    assert!(!r.page_notes[1].description.is_empty());
}

/// The historic released revision: no date is required, no release record, no archive.
#[test]
fn a_historic_released_revision_needs_only_label_and_state() {
    let line = fill(r#"{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"released"}"#);
    let Record::Revision(r) = assert_canonical(&line) else {
        panic!("a revision");
    };
    assert_eq!(r.state, ew_schema::RevisionState::Released);
    assert!(r.date.is_none() && r.author.is_none() && r.page_notes.is_empty() && r.extra.is_empty());
}

/// `reason`, `release` and `sign_off` are typed, appended after the earlier members in
/// byte order of their names; `purpose` (1.0) stays in `extra` and is written after them, nested unknown members of
/// a page note too; `withdraws` (the ID of the withdrawn revision) is typed.
#[test]
fn revision_members_of_part_1_are_typed() {
    let line = fill(
        r#"{"$k":"revision","id":"@REV_V2","label":"V2.0","state":"withdrawn","page_notes":[{"page":"@P1","cloud":true}],"withdraws":"@REV_V1","reason":{"en-GB":"wrong customer"},"release":{"changed_pages":["@P1"],"generation":3},"sign_off":{"checker":"checker"},"purpose":"approval"}"#,
    );
    let Record::Revision(r) = assert_canonical(&line) else {
        panic!("a revision");
    };
    let keys: Vec<&str> = r.extra.keys().map(String::as_str).collect();
    assert_eq!(keys, ["purpose"]);
    assert_eq!(r.reason.get(&"en-GB".parse().unwrap()), Some("wrong customer"));
    let release = r.release.as_ref().expect("the release record");
    assert_eq!(release.generation, Some(3));
    assert_eq!(
        release
            .changed_pages
            .as_ref()
            .map(|p| p.iter().map(ToString::to_string).collect::<Vec<_>>()),
        Some(vec![fill("@P1")])
    );
    assert!(release.archive.is_none() && release.page_digests.is_none() && release.extra.is_empty());
    assert_eq!(
        r.sign_off.as_ref().and_then(|s| s.checker.clone()),
        Some(ew_schema::PartyRole::Checker)
    );
    assert_eq!(r.withdraws.map(|w| w.to_string()), Some(fill("@REV_V1")));
    assert_eq!(
        r.page_notes[0].extra.keys().next().map(String::as_str),
        Some("cloud")
    );
    assert_eq!(r.state, ew_schema::RevisionState::Withdrawn);
}

/// A line written while the members were untyped (in `extra`, byte-wise order, nested objects too) loads into
/// the typed members, a partial sign-off and a partial release record included, and writes back byte for byte;
/// with `purpose` (still in `extra`, sorting before them) it loads with the same values and writes the canonical
/// order, `purpose` last.
#[test]
fn a_revision_line_from_before_the_typing_loads_into_the_typed_members() {
    let old = fill(
        r#"{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"released","reason":"wrong customer","release":{"changed_pages":[],"generation":3},"sign_off":{"checker":"checker"},"x-plugin":1}"#,
    );
    let Record::Revision(r) = assert_canonical(&old) else {
        panic!("a revision");
    };
    assert_eq!(r.reason.as_neutral(), Some("wrong customer"));
    assert_eq!(
        r.release.as_ref().and_then(|x| x.changed_pages.clone()),
        Some(vec![])
    );
    assert_eq!(r.sign_off.as_ref().map(|s| s.checker.is_some()), Some(true));
    assert_eq!(
        r.extra.keys().map(String::as_str).collect::<Vec<_>>(),
        ["x-plugin"]
    );

    let with_purpose = fill(
        r#"{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"released","purpose":"approval","release":{"generation":3},"sign_off":{"checker":"checker"}}"#,
    );
    let canonical = fill(
        r#"{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"released","release":{"generation":3},"sign_off":{"checker":"checker"},"purpose":"approval"}"#,
    );
    assert_eq!(round_trip(&with_purpose), canonical);
    assert_eq!(
        serde_json::to_value(serde_json::from_str::<Record>(&with_purpose).unwrap()).unwrap(),
        serde_json::from_str::<Value>(&with_purpose).unwrap(),
        "the same values"
    );
}

/// Every member of the sign-off and the release record, with a page digest map keyed by page ID, round-trips;
/// a member of the wrong type is a schema violation of the line (damage, not newer data), never silently dropped.
#[test]
fn a_complete_release_record_round_trips_and_a_malformed_member_is_refused() {
    let hash = |c: &str| format!("sha256:{}", c.repeat(64));
    let line = fill(&format!(
        concat!(
            r#"{{"$k":"revision","id":"@REV_V2","label":"V2.0","state":"released","release":{{"#,
            r#""approval":{{"checker":"checker","content_digest":"{h1}","date":"2025-04-20","packs":[{{"id":"EW-CORE","sha256":"{h2}","version":"1.0.0"}}],"scheme":"pre-delivery","waivers_ack":["@WAIVER_W1"]}},"#,
            r#""archive":{{"name":"V2.0.ewarchive","sha256":"{h3}"}},"changed_pages":["@P1","@P103"],"content_digest":"{h1}","#,
            r#""derivation_profile":"2027.1","generation":7,"git_tag":"ew/rev/V2.0","#,
            r#""page_digests":{{"@P1":"0123456789abcdef0123456789abcdef","@P103":"fedcba9876543210fedcba9876543210"}},"#,
            r#""released_on":"2025-04-21","rule_packs":[{{"id":"EW-CORE","version":"1.0.0"}}],"page_digest_recipe":2}}}}"#
        ),
        h1 = hash("a"),
        h2 = hash("b"),
        h3 = hash("c"),
    ));
    let Record::Revision(r) = assert_canonical(&line) else {
        panic!("a revision");
    };
    let release = r.release.expect("a release record");
    let digests = release.page_digests.expect("page digests");
    assert_eq!(digests.len(), 2);
    assert_eq!(
        digests.values().map(|d| d.0).collect::<Vec<_>>(),
        [
            0x0123_4567_89ab_cdef_0123_4567_89ab_cdef,
            0xfedc_ba98_7654_3210_fedc_ba98_7654_3210
        ]
    );
    let approval = release.approval.expect("the approval");
    assert_eq!(approval.waivers_ack.map(|w| w.len()), Some(1));
    assert_eq!(
        approval.scheme.map(|s| s.as_str().to_owned()).as_deref(),
        Some("pre-delivery")
    );
    assert!(
        release.wires.is_none(),
        "0.5.5 release without wires stays absent"
    );

    // 0.5.6 release record with wires (both assigned and frozen) and tubes (between two ports, and from a tee to
    // one) round-trips byte for byte.
    let with_wires = fill(concat!(
        r#"{"$k":"revision","id":"@REV_V2","label":"V2.0","state":"released","release":{"#,
        r#""generation":7,"released_on":"2025-04-21","page_digest_recipe":2,"wires":["#,
        r#"{"ends":[{"function":"@FN_F1","idx":0,"pin":"1"},{"function":"@FN_G1","idx":3,"pin":"+"}],"#,
        r#""number":{"assigned":{"counter":10}},"page":"@P102","wire":"@CON_W20"},"#,
        r#"{"ends":[{"function":"@FN_F2_102","idx":8,"pin":"8"},{"function":"@FN_IP24","idx":0,"pin":"0"}],"#,
        r#""number":{"frozen":"6A03"},"page":"@P102","wire":"@CON_W29"}],"#,
        r#""tubes":[{"number":{"assigned":{"counter":1}},"page":"@P102","#,
        r#""ports":[{"function":"@FN_F1","idx":0,"pin":"2"},{"function":"@FN_G1","idx":3,"pin":"4"}]},"#,
        r#"{"number":{"frozen":"X9"},"page":"@P102","ports":[{"function":"@FN_F1","idx":1,"pin":"4"}]}]}}"#,
    ));
    let Record::Revision(rw) = assert_canonical(&with_wires) else {
        panic!("a revision");
    };
    let release = rw.release.expect("release");
    let tubes = release.tubes.expect("tubes");
    assert_eq!(tubes.iter().map(|t| t.ports.len()).collect::<Vec<_>>(), [2, 1]);
    let wires = release.wires.expect("wires");
    assert_eq!(wires.len(), 2);
    assert_eq!(wires[0].ends[0].pin, "1");
    assert_eq!(wires[1].ends[1].pin, "0");

    for bad in [
        r#""sign_off":{"date":"2025-13-40"}"#,
        r#""sign_off":"approved""#,
        r#""release":{"changed_pages":["not a page"]}"#,
        r#""release":{"page_digests":{"@P1":"0123456789ABCDEF0123456789ABCDEF"}}"#,
        r#""release":{"generation":-1}"#,
        r#""release":{"wires":[{"ends":[],"number":{"assigned":{"counter":1}},"page":"@P102","wire":"@CON_W20"}]}"#,
    ] {
        let line = fill(&format!(
            r#"{{"$k":"revision","id":"@REV_V2","label":"V2.0","state":"released",{bad}}}"#
        ));
        assert!(serde_json::from_str::<Record>(&line).is_err(), "accepted {bad}");
    }
}

/// A state of a newer format is newer data, kept verbatim (ADR-0011 amendment 1); the stored form is
/// lower-case snake case, so `"Released"` is such a value too.
#[test]
fn a_revision_state_of_a_newer_format_is_kept_verbatim() {
    for state in ["superseded", "Released"] {
        let line = fill(&format!(
            r#"{{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"{state}"}}"#
        ));
        let Record::Revision(r) = assert_canonical(&line) else {
            panic!("a revision");
        };
        assert_eq!(
            r.state,
            ew_schema::RevisionState::Unknown(Value::String(state.into()))
        );
        assert!(!r.is_open());
    }
}

#[test]
fn a_revision_without_label_or_state_or_with_a_bare_page_id_is_rejected() {
    for line in [
        r#"{"$k":"revision","id":"@REV_V1","state":"open"}"#,
        r#"{"$k":"revision","id":"@REV_V1","label":"V1.0"}"#,
        r#"{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"open","page_notes":["@P1"]}"#,
        r#"{"$k":"revision","id":"@REV_V1","label":"V1.0","state":"open","date":"2025-02-30"}"#,
    ] {
        let line = fill(line);
        assert!(serde_json::from_str::<Record>(&line).is_err(), "accepted: {line}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// Page items and structure boxes (acceptance PI1)

/// Every typed page-item variant and every graphic shape round-trips byte for byte, defaults omitted; the
/// structure box with all its members too.
#[test]
fn every_page_item_variant_and_shape_round_trips_byte_for_byte() {
    use ew_schema::{GraphicShape, LineDash, PageItemKind};
    let shapes = [
        r#"{"line":{"a":[0,0],"b":[10000000,0]}}"#,
        r#"{"polyline":{"points":[[0,0],[1000000,0],[1000000,1000000]]}}"#,
        r#"{"rect":{"min":[0,0],"max":[2000000,1000000]}}"#,
        r#"{"circle":{"centre":[5000000,5000000],"r":2500000}}"#,
        r#"{"arc":{"centre":[5000000,5000000],"r":2500000,"sweep":90000}}"#,
        r#"{"polygon":{"points":[[0,0],[1000000,0],[0,1000000]]}}"#,
    ];
    for shape in shapes {
        let line = fill(&format!(
            r#"{{"$k":"page_item","id":"@PI_RECT","page":"@P101","kind":{{"graphic":{{"shape":{shape},"dash":"dotted"}}}}}}"#
        ));
        let Record::PageItem(item) = assert_canonical(&line) else {
            panic!("a page item: {line}");
        };
        let PageItemKind::Graphic(g) = &item.kind else {
            panic!("a graphic: {line}");
        };
        assert!(!matches!(g.shape, GraphicShape::Unknown(_)), "{line}");
        assert_eq!(g.dash, LineDash::Dotted);
        assert!(!g.fill && g.stroke.is_none());
    }
    // Defaults are not written: a solid dash, no fill, angle 0, an empty text.
    let verbose = fill(
        r#"{"$k":"page_item","id":"@PI_TEXT","page":"@P101","kind":{"free_text":{"text":"","bind":"page.folio","at":[0,0],"angle":0}}}"#,
    );
    assert_eq!(
        round_trip(&verbose),
        fill(
            r#"{"$k":"page_item","id":"@PI_TEXT","page":"@P101","kind":{"free_text":{"bind":"page.folio","at":[0,0]}}}"#
        )
    );
    let solid = fill(
        r#"{"$k":"page_item","id":"@PI_RECT","page":"@P101","kind":{"graphic":{"shape":{"line":{"a":[0,0],"b":[1,0]}},"dash":"solid","fill":false}}}"#,
    );
    assert_eq!(
        round_trip(&solid),
        fill(
            r#"{"$k":"page_item","id":"@PI_RECT","page":"@P101","kind":{"graphic":{"shape":{"line":{"a":[0,0],"b":[1,0]}}}}}"#
        )
    );
    let mut seen = 0;
    for template in GOLDEN
        .iter()
        .filter(|t| t.contains("\"page_item\"") || t.contains("\"structure_box\""))
    {
        let record = assert_canonical(&fill(template));
        assert!(matches!(record.kind(), Some(Kind::PageItem | Kind::StructureBox)));
        assert_eq!(record.file_rule(), Some(ew_schema::FileRule::PageFile));
        assert!(record.anchor().is_some(), "anchored on its page");
        seen += 1;
    }
    assert_eq!(seen, 6);
}

/// A variant this format does not type (`macro_box`, `model_view`, a newer format's) is kept verbatim as
/// `PageItemKind::Unknown` and written back byte for byte; so is an unknown shape, dash and box style (doc 05
/// §10.3).
#[test]
fn an_unknown_page_item_variant_is_kept_verbatim() {
    use ew_schema::{BoxStyle, GraphicShape, LineDash, PageItemKind};
    for (template, name) in [
        (
            r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"macro_box":{"key":"m1","outline":[[0,0],[1000000,0],[1000000,1000000]]}}}"#,
            "macro_box",
        ),
        (
            r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"model_view":{"asset":"@HASH","rect":[[0,0],[1000000,1000000]]}}}"#,
            "model_view",
        ),
        (
            r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":"divider"}"#,
            "divider",
        ),
    ] {
        let line = fill(template);
        let Record::PageItem(item) = serde_json::from_str::<Record>(&line).unwrap() else {
            panic!("a page item: {line}");
        };
        assert!(matches!(item.kind, PageItemKind::Unknown(_)), "{line}");
        assert_eq!(item.kind.name(), Some(name));
        assert_eq!(serde_json::to_string(&Record::PageItem(item)).unwrap(), line);
    }
    let shape = fill(
        r#"{"$k":"page_item","id":"@PI_RECT","page":"@P101","kind":{"graphic":{"shape":{"spline":{"points":[[0,0]]}},"dash":"zigzag"}}}"#,
    );
    let Record::PageItem(item) = assert_canonical(&shape) else {
        panic!("a page item");
    };
    let PageItemKind::Graphic(g) = &item.kind else {
        panic!("a graphic");
    };
    assert!(matches!(g.shape, GraphicShape::Unknown(_)));
    assert!(matches!(g.dash, LineDash::Unknown(_)));
    let boxed = fill(
        r#"{"$k":"structure_box","id":"@SBOX_206","page":"@P101","outline":[[0,0],[1,0],[1,1]],"style":"wavy","assigns":{}}"#,
    );
    let Record::StructureBox(b) = assert_canonical(&boxed) else {
        panic!("a structure box");
    };
    assert!(matches!(b.style, BoxStyle::Unknown(_)));
}

/// The `underlay` variant is typed: it round-trips byte for byte with its defaults omitted (page 1,
/// opacity 50), an unknown source format and an unknown member are kept, and a reversed rectangle is refused.
#[test]
fn the_underlay_page_item_variant_is_typed() {
    use ew_schema::{PageItemKind, UnderlayFormat};
    let line = fill(
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"underlay":{"asset":"@HASH","format":"pdf","name":"plan.pdf","page":2,"rect":[[0,0],[297000000,210000000]]}}}"#,
    );
    let Record::PageItem(item) = assert_canonical(&line) else {
        panic!("a page item: {line}");
    };
    let u = item.kind.underlay().expect("an underlay");
    assert_eq!(
        (u.format.clone(), u.page, u.opacity),
        (UnderlayFormat::Pdf, 2, 50)
    );
    let newer = fill(
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"underlay":{"asset":"@HASH","format":"svg","rect":[[0,0],[1,1]],"tint":"blue"}}}"#,
    );
    let Record::PageItem(item) = assert_canonical(&newer) else {
        panic!("a page item: {newer}");
    };
    let PageItemKind::Underlay(u) = &item.kind else {
        panic!("an underlay: {newer}");
    };
    assert!(matches!(u.format, UnderlayFormat::Unknown(_)));
    assert!(u.extra.contains_key("tint"));
    let reversed = fill(
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"underlay":{"asset":"@HASH","format":"dxf","rect":[[5,0],[1,1]]}}}"#,
    );
    assert!(serde_json::from_str::<Record>(&reversed).is_err());
}

/// The `image` variant is typed: it round-trips byte for byte, a reversed rectangle and a
/// malformed hash are refused by the strict reader, and an unknown member is kept.
#[test]
fn the_image_page_item_variant_is_typed() {
    use ew_schema::PageItemKind;
    let line = fill(
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"image":{"asset":"@HASH","rect":[[0,0],[40000000,10000000]]}}}"#,
    );
    let Record::PageItem(item) = assert_canonical(&line) else {
        panic!("a page item: {line}");
    };
    let PageItemKind::Image(img) = &item.kind else {
        panic!("an image: {line}");
    };
    assert_eq!(item.kind.name(), Some("image"));
    assert_eq!(img.rect.0.width().0, 40_000_000);
    let with_extra = fill(
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"image":{"asset":"@HASH","rect":[[0,0],[1,1]],"x-note":1}}}"#,
    );
    assert_canonical(&with_extra);
    for bad in [
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"image":{"asset":"@HASH","rect":[[5,5],[0,0]]}}}"#,
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"image":{"asset":"sha256:zz","rect":[[0,0],[1,1]]}}}"#,
        r#"{"$k":"page_item","id":"@PI_MACRO","page":"@P101","kind":{"image":{"rect":[[0,0],[1,1]]}}}"#,
    ] {
        let line = fill(bad);
        assert!(serde_json::from_str::<Record>(&line).is_err(), "accepted: {line}");
        let (record, found) = Record::load(ew_schema::parse_value(&line).unwrap()).unwrap();
        assert_eq!(found.len(), 1, "{line}");
        assert_eq!(serde_json::to_string(&record).unwrap(), line);
    }
}

/// A malformed known variant is refused by the strict reader and kept verbatim by the loader (EW-CORE-017), and a
/// missing required member is refused.
#[test]
fn malformed_page_items_and_boxes_are_refused() {
    let malformed = fill(
        r#"{"$k":"page_item","id":"@PI_MARKER","page":"@P102","kind":{"wire_marker":{"at":[0,0],"connections":"x","fields":[]}}}"#,
    );
    assert!(serde_json::from_str::<Record>(&malformed).is_err());
    let (record, found) = Record::load(ew_schema::parse_value(&malformed).unwrap()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(serde_json::to_string(&record).unwrap(), malformed);
    for template in [
        // no page
        r#"{"$k":"page_item","id":"@PI_RECT","kind":{"graphic":{"shape":{"line":{"a":[0,0],"b":[1,0]}}}}}"#,
        // no style
        r#"{"$k":"structure_box","id":"@SBOX_206","page":"@P101","outline":[[0,0],[1,0],[1,1]],"assigns":{}}"#,
        // no fields
        r#"{"$k":"page_item","id":"@PI_MARKER","page":"@P102","kind":{"wire_marker":{"connections":[],"at":[0,0]}}}"#,
    ] {
        let line = fill(template);
        assert!(serde_json::from_str::<Record>(&line).is_err(), "accepted: {line}");
    }
}
