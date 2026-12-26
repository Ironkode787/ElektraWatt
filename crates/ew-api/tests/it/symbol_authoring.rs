// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use ew_api::symbols::{self, SymbolDraft};
use serde_json::json;

#[test]
fn qet_element_keeps_grid_pins_and_foreign_provenance() {
    let bytes = include_bytes!("../../../ew-import-qet/tests/fixtures/contact_no.elmt");
    let d = symbols::import_qet(bytes, "contact.elmt", "example.contact").unwrap();
    assert_eq!(d.symbol.grid, symbols::units::Grid::QET_10PX);
    assert_eq!(d.symbol.cps.len(), 2);
    assert!(!d.symbol.meta.sources.is_empty());
    assert!(!d.symbol.graphics.is_empty());
    assert_eq!(
        d.function
            .cps
            .iter()
            .map(|p| p.designation.as_str())
            .collect::<Vec<_>>(),
        ["13", "14"]
    );
}

#[test]
fn nameless_embedded_qet_symbol_can_be_forked_by_copy_identity() {
    use ew_api::{AnyCommand, NewProjectKind, ProjectTemplate, Session, SessionOptions};
    let mut original = symbols::import_qet(
        include_bytes!("../../../ew-import-qet/tests/fixtures/contact_no.elmt"),
        "contact.elmt",
        "example.qet",
    )
    .unwrap();
    original.symbol.meta.licence = Some("CC-BY-SA-4.0".into());
    let mut copies = original
        .documents(symbols::DRAFT_LIBRARY, &mut ew_ids::SystemSource)
        .unwrap();
    let symbol = copies
        .iter_mut()
        .find(|d| matches!(d, symbols::schema::LibDocument::Symbol(_)))
        .unwrap();
    if let symbols::schema::LibDocument::Symbol(s) = symbol {
        s.item.meta.key = None;
    }
    let digest = ew_format::library_copy_hash(symbol).unwrap();
    let source = if let symbols::schema::LibDocument::Symbol(s) = symbol {
        s.sha256 = ew_schema::Sha256(digest);
        s.id.to_string()
    } else {
        unreachable!()
    };
    let mut session = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions::default(),
    )
    .unwrap();
    session
        .execute(&AnyCommand {
            name: "library.embed".into(),
            params: json!({"copies":copies}),
        })
        .unwrap();
    let fork = session.symbol_draft(&source, "example.copy").unwrap();
    assert_eq!(fork.symbol.grid, symbols::units::Grid::QET_10PX);
    assert_eq!(fork.symbol.graphics, original.symbol.graphics);
    assert_eq!(fork.function.cps, original.function.cps);
    assert_eq!(fork.symbol.meta.key.unwrap().as_str(), "example.copy");
    assert!(fork.function_ref.is_none());
}

#[test]
fn qet_conversion_details_survive_a_portable_round_trip() {
    let xml = include_str!("../../../ew-import-qet/tests/fixtures/contact_no.elmt").replacen(
        "end1=\"none\"",
        "end1=\"square\"",
        1,
    );
    let draft = symbols::import_qet(xml.as_bytes(), "contact.elmt", "example.contact").unwrap();
    let finding = draft
        .import_details
        .iter()
        .find(|d| d.code == "EW-IMP-004")
        .unwrap();
    // The draft keeps what the finding says, not a sentence: the reader's language words it.
    assert!(finding.message.is_empty());
    assert_eq!(
        finding.words("en-GB"),
        "line end “square” not supported, drawn without marker"
    );
    assert_eq!(
        finding.words("nl-NL"),
        "lijneinde “square” wordt niet ondersteund, getekend zonder markering"
    );
    assert!(finding.line.is_some());
    let reopened = SymbolDraft::parse(&serde_json::to_vec(&draft).unwrap()).unwrap();
    assert_eq!(reopened.import_details, draft.import_details);
}

/// A block's lines that a DXF import leaves out (on a frozen layer, of a type the reader does not take) are named among
/// its drawing's details, in the reader's language; a block with nothing else is a drawing too, so its loss is named.
#[test]
fn a_dxf_symbol_names_what_its_import_left_out() {
    let line = |layer: &str| format!("0\nLINE\n8\n{layer}\n10\n0\n20\n0\n11\n8\n21\n4\n");
    let block = |name: &str, content: &str| {
        format!("0\nBLOCK\n8\n0\n2\n{name}\n70\n0\n10\n0\n20\n0\n{content}0\nENDBLK\n8\n0\n")
    };
    let hidden = line("OLD").repeat(2);
    let solids = "0\n3DSOLID\n8\n0\n".repeat(3);
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
         0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nOLD\n70\n1\n62\n7\n0\nENDTAB\n0\nENDSEC\n\
         0\nSECTION\n2\nBLOCKS\n{}{}{}0\nENDSEC\n0\nEOF\n",
        block("LAMP", &hidden),
        block("PUMP", &line("0")),
        block("VALVE", &format!("{}{hidden}{solids}", line("0"))),
    );
    let dir = ew_testdir::Tmp::new("dxf-symbol-left-out");
    let path = dir.path("own.dxf");
    std::fs::write(&path, dxf).unwrap();
    let drafts = symbols::open(&path, "own").unwrap();
    let left_out = |name: &str, lang: &str| -> Vec<String> {
        let draft = drafts
            .iter()
            .find(|d| d.symbol.name.neutral_or_first() == Some(name))
            .unwrap_or_else(|| panic!("{name}"));
        draft
            .import_details
            .iter()
            .map(|d| d.words(lang))
            .filter(|w| !w.contains(name))
            .collect()
    };
    let layer = "2 items on the layer OLD, which is off or frozen, were not imported.";
    assert_eq!(left_out("LAMP", "en-GB"), [layer]);
    assert!(left_out("PUMP", "en-GB").is_empty());
    assert_eq!(
        left_out("VALVE", "en-GB"),
        [layer, "3 entities of the type 3DSOLID were not imported."]
    );
    assert_eq!(
        left_out("VALVE", "nl-NL"),
        [
            "2 items op de laag OLD, die uit of bevroren is, zijn niet geïmporteerd.",
            "3 objecten van het type 3DSOLID zijn niet geïmporteerd."
        ]
    );
}

/// A drawing an earlier version exported says of each path whether it is closed: the reader takes it, so the drawing can
/// be saved, a path that says it is open as a polyline and one that says it is closed as a polygon.
#[test]
fn a_path_that_says_whether_it_is_closed_is_read() {
    use ew_schema::Primitive;
    let draft = SymbolDraft::new("example.path", "Path").unwrap();
    let mut json = serde_json::to_value(&draft).unwrap();
    let path = |closed: bool| json!({"polyline": {"points": [[0, 0], [4_000_000, 0], [0, 4_000_000]], "closed": closed}});
    json["symbol"]["graphics"] = json!([path(false), path(true)]);
    let read = SymbolDraft::parse(&serde_json::to_vec(&json).unwrap()).unwrap();
    assert!(
        matches!(read.symbol.graphics.as_slice(), [Primitive::Polyline(open), Primitive::Polygon(shut)]
            if open.extra.is_empty() && shut.closed && shut.points == open.points)
    );
    assert!(read.validate().iter().all(|i| i.code != "symbol-unknown-member"));
}

/// A draft an older build saved holds the finding as a sentence: it opens, shows as it was saved in either language,
/// and is saved as it was.
#[test]
fn an_older_drafts_sentence_is_shown_as_saved() {
    let xml = include_str!("../../../ew-import-qet/tests/fixtures/contact_no.elmt");
    let draft = symbols::import_qet(xml.as_bytes(), "contact.elmt", "example.contact").unwrap();
    let mut json = serde_json::to_value(&draft).unwrap();
    json["import_details"] = json!([
        {"code": "EW-IMP-004", "message": "line end square not supported, drawn without marker", "line": 3}
    ]);
    let older = SymbolDraft::parse(&serde_json::to_vec(&json).unwrap()).unwrap();
    let detail = &older.import_details[0];
    assert!(detail.kind.is_none() && detail.args.is_empty());
    for lang in ["en-GB", "nl-NL"] {
        assert_eq!(
            detail.words(lang),
            "line end square not supported, drawn without marker"
        );
    }
    let saved = serde_json::to_value(&older).unwrap();
    assert_eq!(saved["import_details"], json["import_details"]);
}

/// A fresh library `symbols.ewlib` in its own directory, with its registry.
pub fn library(name: &str) -> (ew_testdir::Tmp, ew_api::library::Registry, ew_ids::Uuid) {
    let dir = ew_testdir::Tmp::new(name);
    let lib = dir.join("symbols.ewlib");
    let tiers = ew_api::library::LibraryTiers::under(&dir, &dir.join("cache"), vec![], vec![lib.clone()]);
    let mut registry = ew_api::library::Registry::open(&tiers).unwrap();
    let id = registry
        .create(&lib, "symbols", "Symbols", "CC-BY-SA-4.0")
        .unwrap();
    (dir, registry, id)
}

pub fn block() -> SymbolDraft {
    let mut d = serde_json::to_value(SymbolDraft::new("example.power", "Power block").unwrap()).unwrap();
    d["symbol"]["graphics"] =
        json!([{"rect":{"rect":[[500_000,0],[24_000_000,28_000_000]],"stroke":{"pen":"p026"}}}]);
    d["symbol"]["cps"] = json!(
        (1..=6)
            .map(|i| json!({"idx":i,"fn_cp":i,"pos":[0,i*4_000_000],"dir":"left"}))
            .collect::<Vec<_>>()
    );
    d["function"]["cps"] = json!(
        (1..=6)
            .map(|i| json!({"idx":i,"designation":if i==6{"FE".into()}else{i.to_string()}}))
            .collect::<Vec<_>>()
    );
    d["symbol"]["text_slots"] =
        json!([{"kind":"tag","pos":[0,-4_000_000],"align":"top_left","visible":true}]);
    SymbolDraft::parse(&serde_json::to_vec(&d).unwrap()).unwrap()
}

#[test]
fn six_pin_block_variants_roundtrip_and_canonical_publication() {
    let mut d = block();
    assert_eq!(d.validate(), vec![]);
    for v in 0..8 {
        let g = d.preview(v).unwrap();
        assert_eq!(
            g.cps.iter().map(|p| p.fn_cp).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5, 6]
        );
        assert!(g.texts[0].visible);
    }
    let docs = d
        .documents(symbols::DRAFT_LIBRARY, &mut ew_ids::SystemSource)
        .unwrap();
    assert_eq!(docs.len(), 2);
    assert_eq!(SymbolDraft::parse(&serde_json::to_vec(&d).unwrap()).unwrap(), d);
    let dir = ew_testdir::Tmp::new("symbol-publish");
    let lib = dir.join("symbols.ewlib");
    let tiers = ew_api::library::LibraryTiers::under(&dir, &dir.join("cache"), vec![], vec![lib.clone()]);
    let mut registry = ew_api::library::Registry::open(&tiers).unwrap();
    let id = registry
        .create(&lib, "symbols", "Symbols", "CC-BY-SA-4.0")
        .unwrap();
    d.publish(&mut registry, id, &mut ew_ids::SystemSource).unwrap();
    drop(registry);
    let registry = ew_api::library::Registry::open(&tiers).unwrap();
    let symbols = registry.documents(id, symbols::schema::Kind::Symbol);
    assert_eq!(symbols.len(), 1);
    let symbols::schema::LibDocument::Symbol(s) = &symbols[0] else {
        panic!("symbol")
    };
    assert_eq!(s.item.cps.len(), 6);
    assert!(registry.resolve(&s.item.fndef).is_ok());
    drop(registry);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn off_grid_is_retained_and_blocks_save_while_fine_graphics_are_valid() {
    let mut d = block();
    let mut value = serde_json::to_value(&d).unwrap();
    value["symbol"]["cps"][0]["pos"] = json!([4_500_000, 4_000_000]);
    d = SymbolDraft::parse(&serde_json::to_vec(&value).unwrap()).unwrap();
    let issues = d.validate();
    assert_eq!(
        issues,
        vec![symbols::Issue {
            code: "symbol-cp-off-grid",
            path: "/symbol/cps/0/pos".into(),
            detail: "1".into()
        }]
    );
    // The pointer names the moved pin's position in the draft, not its neighbour's.
    assert_eq!(
        serde_json::to_value(&d).unwrap().pointer(&issues[0].path),
        Some(&json!([4_500_000, 4_000_000]))
    );
    assert!(
        d.documents(symbols::DRAFT_LIBRARY, &mut ew_ids::SystemSource)
            .is_err()
    );
    assert!(d.preview(0).is_ok());
}

#[test]
fn authored_symbol_closure_is_carried_when_placing_a_part_without_a_template() {
    use ew_api::{AnyCommand, NewProjectKind, ProjectTemplate, Session, SessionOptions};
    let (_dir, mut registry, library) = library("symbol-part-closure");
    let mut draft = block();
    draft
        .publish(&mut registry, library, &mut ew_ids::SystemSource)
        .unwrap();
    let docs = draft.documents(library, &mut ew_ids::SystemSource).unwrap();
    let symbol = docs
        .iter()
        .find_map(|doc| match doc {
            symbols::schema::LibDocument::Symbol(s) => Some(s),
            _ => None,
        })
        .unwrap();
    let address = format!("library:{}:{}", symbol.library_id, symbol.item_id);
    let mut part: serde_json::Value =
        serde_json::from_str(include_str!("../expected/two_fndef_part.json")).unwrap();
    part["function_template"] = json!([]);
    let mut part = symbols::schema::LibDocument::from_value(part).unwrap();
    let hash = ew_format::library_copy_hash(&part).unwrap();
    let id = if let symbols::schema::LibDocument::Part(p) = &mut part {
        p.sha256 = ew_schema::Sha256(hash);
        p.id.as_uuid()
    } else {
        panic!("part fixture")
    };
    let mut session = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        SessionOptions::default(),
    )
    .unwrap();
    *session.libraries_mut() = registry;
    session
        .execute(&AnyCommand {
            name: "library.embed".into(),
            params: json!({"copies":[part]}),
        })
        .unwrap();
    let params = session
        .starter_embed_part(id, &address)
        .unwrap()
        .expect("authored symbol closure");
    session.execute(&params).unwrap();
    assert!(session.query().symbols().contains(symbol.id));
    assert!(session.starter_embed_part(id, &address).unwrap().is_none());
}

#[test]
fn eplan_draft_needs_terms_review_and_reliable_connections() {
    let data=br#"<EplanPxfRoot PxfVersion="1.23"><MacroVariant><O31 A531="0/0" A532="4/0"/><O17 A185="1"><S40x1201 A762="0/0"/></O17></MacroVariant></EplanPxfRoot>"#;
    let drafts = symbols::import_eplan(data, "example.ems", "example.import").unwrap();
    let d = &drafts[0];
    assert_eq!(
        d.validate().iter().map(|i| i.code).collect::<Vec<_>>(),
        [
            "symbol-provenance-required",
            "symbol-import-review",
            "symbol-cp-direction"
        ]
    );
    assert!(d.symbol.meta.foreign_terms);
    assert!(
        d.documents(symbols::DRAFT_LIBRARY, &mut ew_ids::SystemSource)
            .is_err()
    );
}

/// The pins of an EPLAN symbol are those its part gets from the same file: a function of a macro names each of its
/// points, those without a name none, at places of their own; of a part with two variants the first gives them.
#[test]
fn an_eplan_symbol_has_the_pins_of_its_part() {
    let pins = |data: &[u8], file: &str| -> (Vec<String>, usize) {
        let drafts = symbols::import_eplan(data, file, "example.import").unwrap();
        assert_eq!(drafts.len(), 1);
        let d = &drafts[0];
        let names = (d.function.cps.as_slice().iter())
            .map(|c| c.designation.to_string())
            .collect();
        let places: std::collections::BTreeSet<_> = d
            .symbol
            .cps
            .as_slice()
            .iter()
            .map(|c| (c.pos.x, c.pos.y))
            .collect();
        (names, places.len())
    };
    let names =
        |of: &[&str]| -> (Vec<String>, usize) { (of.iter().map(|n| (*n).to_owned()).collect(), of.len()) };
    let part = br#"<partsmanagement><part P_ARTICLE_PARTNR="Example"><variant P_ARTICLE_VARIANT="1"><functiontemplate connectionDesignation="1&#10;2"/></variant><variant P_ARTICLE_VARIANT="2"><functiontemplate connectionDesignation="1&#10;2&#10;3"/></variant></part></partsmanagement>"#;
    assert_eq!(pins(part, "parts.xml"), names(&["1", "2"]));
    let coil = br#"<EplanPxfRoot PxfVersion="1.23"><MacroVariant><O31 A531="0/0" A532="4/0"/><O17 A185="A1;A2"><S40x1201 A762="0/0"/></O17><O17 A185=";14"><S40x1201 A762="20/0"/></O17><O17 A185=";"><S40x1201 A762="40/0"/></O17></MacroVariant></EplanPxfRoot>"#;
    assert_eq!(pins(coil, "coil.ems"), names(&["A1", "A2", "14"]));
    // Two functions one step below one another: no two pins on one point.
    let near = br#"<EplanPxfRoot PxfVersion="1.23"><MacroVariant><O31 A531="0/0" A532="4/0"/><O17 A185="1;2"><S40x1201 A762="0/0"/></O17><O17 A185="3;4"><S40x1201 A762="0/-4"/></O17></MacroVariant></EplanPxfRoot>"#;
    assert_eq!(pins(near, "near.ems"), names(&["1", "2", "3", "4"]));
}

#[test]
fn duplicate_json_mapping_and_unsafe_geometry_refuse() {
    assert!(SymbolDraft::parse(br#"{"format":"ew.symbol/1","format":"ew.symbol/1"}"#).is_err());
    let mut value = serde_json::to_value(block()).unwrap();
    value["symbol"]["cps"][0]["pos"] = json!([1_000_000_000_001_i64, 0]);
    let d = SymbolDraft::parse(&serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(d.preview(0).is_err());
}

#[test]
fn unknown_electrical_semantics_are_inspectable_but_cannot_publish_or_place() {
    for pointer in [
        "/function/contact_kind",
        "/function/cps/0/discipline",
        "/function/cps/0/potential_role",
        "/function/cps/0/port_role",
        "/function/cps/0/side",
        "/symbol/cps/0/discipline",
    ] {
        let mut doc = serde_json::to_value(block()).unwrap();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        doc.pointer_mut(parent).unwrap()[key] = json!("unsupported-kind");
        let draft = SymbolDraft::parse(&serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(draft.preview(0).is_ok(), "{pointer}");
        assert!(
            draft
                .validate()
                .iter()
                .any(|i| i.code == "symbol-function-semantics"),
            "{pointer}"
        );
        assert!(
            draft
                .documents(symbols::DRAFT_LIBRARY, &mut ew_ids::SystemSource)
                .is_err(),
            "{pointer}"
        );
    }
}

#[test]
fn preview_uses_the_page_text_style_in_every_variant() {
    let mut draft = block();
    draft.symbol.text_slots[0].style = Some("tag.main".parse().unwrap());
    let defaults = ew_api::output::new_project_text_style_table();
    assert_eq!(
        defaults.get("cp.small").unwrap().em,
        ew_api::new_project_text_styles()["cp.small"].size
    );
    let styles = symbols::TextStyleTable::from_rows(defaults.rows().iter().map(|row| {
        (
            row.key.as_str(),
            if row.key == "tag.main" {
                symbols::units::Nm(6_000_000)
            } else {
                row.em
            },
            row.weight,
            row.family,
        )
    }));
    for variant in 0..8 {
        let g = draft.preview(variant).unwrap();
        let list = symbols::preview_display_list(&draft, &g, &styles, &|_| "Text".into());
        let runs: Vec<_> = list
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                ew_dl::ItemKind::Glyphs(run) => Some(run),
                _ => None,
            })
            .collect();
        assert!(!runs.is_empty());
        let expected = symbols::units::Nm(6_000_000);
        assert!(runs.iter().all(|run| run.size == expected));
    }
}

#[test]
// This opt-in test reads a private corpus path at the test boundary, never in production code.
#[allow(clippy::disallowed_methods)]
fn optional_native_slk_sample_opens_without_eplan() {
    let Some(path) = std::env::var_os("EW_EPLAN_SLK_SAMPLE") else {
        return;
    };
    let drafts = symbols::open(std::path::Path::new(&path), "sample.slk").unwrap();
    assert!(!drafts.is_empty());
    let sample = drafts
        .iter()
        .find(|d| serde_json::to_string(&d.symbol.name).unwrap().contains("QF-FU"))
        .unwrap();
    assert!(!sample.symbol.graphics.is_empty());
    assert!(sample.function.cps.len() >= 6);
    assert!(sample.import_notes.iter().any(|n| n == "eplan-slk-subset"));
}

const PARTS: &str =
    r#"<partsmanagement><part><functiontemplate connectionDesignation="1"/></part></partsmanagement>"#;
const DEPTH: &str = "input exceeds the XML depth limit of 64";
const COMPANION: &str = "Keep the SLK file beside its complete .sdb folder, then open it again. A required drawing table is missing.";
const FOLDER_NAME: &str = "The SLK file does not refer to its own database folder. This must be a folder beside the SLK file with a name ending in .sdb.";

/// The refusal of a database folder or table that is a link.
fn link_words(name: &str) -> String {
    format!("“{name}” is a link. The database of an SLK file cannot be read through a link.")
}

/// A stored ZIP of `count` copies of `data`, named `parts<n>.xml`.
fn stored_zip(data: &[u8], count: usize) -> Vec<u8> {
    let names: Vec<String> = (0..count).map(|i| format!("parts{i}.xml")).collect();
    let entries: Vec<_> = names
        .iter()
        .map(|n| (n.as_str(), ew_api::zip::Method::Stored, data))
        .collect();
    ew_api::zip::write(&entries).unwrap()
}

/// Every symbol import passes the front door under the element preset
/// and is refused in words: a 10,000-level XML, and an archive past the preset's 16 MiB that the reader alone would
/// read; a `.pxf` file opens through the EPLAN reader.
#[test]
fn symbol_imports_pass_the_front_door_and_refuse_in_words() {
    let deep = format!("{}{}", "<a>".repeat(10_000), "</a>".repeat(10_000));
    let e = symbols::import_eplan(deep.as_bytes(), "deep.xml", "k").unwrap_err();
    assert_eq!(e.to_string(), DEPTH);
    let member = PARTS.replace("</part>", &format!("</part>{}", " ".repeat(3_500_000)));
    let big = stored_zip(member.as_bytes(), 5);
    assert!(big.len() > 16 * 1024 * 1024);
    assert_eq!(
        symbols::import_eplan(&big, "big.edz", "k")
            .unwrap_err()
            .to_string(),
        "input exceeds the input size limit of 16\u{a0}MiB"
    );
    assert_eq!(
        symbols::import_eplan(&stored_zip(member.as_bytes(), 4), "a.edz", "k")
            .unwrap()
            .len(),
        4
    );
    let dir = ew_testdir::Tmp::new("symbol-import");
    let pxf = dir.join("macro.pxf");
    std::fs::write(
        &pxf,
        br#"<EplanPxfRoot PxfVersion="1.23" Name="M"><MacroVariant><O31 A531="0/0" A532="4/0"/></MacroVariant></EplanPxfRoot>"#,
    )
    .unwrap();
    assert_eq!(symbols::open(&pxf, "k").unwrap().len(), 1);
}

/// An EPLAN archive whose entry leads out of it names the entry and why; one that holds an entry twice says so, in a
/// sentence of its own; both in either language.
#[test]
fn an_eplan_archive_names_the_entry_it_refuses() {
    let patched = |names: &[&str], from: &str, to: &str| {
        let entries: Vec<_> = (names.iter())
            .map(|n| (*n, ew_api::zip::Method::Stored, PARTS.as_bytes()))
            .collect();
        let mut bytes = ew_api::zip::write(&entries).unwrap();
        let at: Vec<usize> = (0..bytes.len())
            .filter(|&i| bytes[i..].starts_with(from.as_bytes()))
            .collect();
        assert!(!at.is_empty(), "{from}");
        for i in at {
            bytes[i..i + to.len()].copy_from_slice(to.as_bytes());
        }
        bytes
    };
    let words = |bytes: &[u8]| match symbols::import_eplan(bytes, "a.edz", "k") {
        Err(symbols::Error::Refused(text)) => {
            ["en-GB", "nl-NL"].map(|l| ew_api::catalogue().text_or_english(&text, l))
        }
        other => panic!("{other:?}"),
    };
    let [en, nl] = words(&patched(&["aa/x.xml"], "aa/x.xml", "../x.xml"));
    assert!(
        en.ends_with("the archive entry name points outside the archive (“..”): “../x.xml”"),
        "{en}"
    );
    assert!(
        nl.ends_with(
            "de naam van het archiefonderdeel verwijst naar een plaats buiten het archief (“..”): “../x.xml”"
        ),
        "{nl}"
    );
    let [en, nl] = words(&patched(&["parts.xml", "partz.xml"], "partz.xml", "Parts.xml"));
    assert!(
        en.ends_with("the archive contains the entry “Parts.xml” twice"),
        "{en}"
    );
    assert!(
        nl.ends_with("het onderdeel “Parts.xml” staat twee keer in het archief"),
        "{nl}"
    );
}

/// A link at `at` to `target`, where the system lets a test make one: Windows asks a privilege for a symbolic link,
/// so a folder falls back to a junction, which it does not.
fn link(target: &std::path::Path, at: &std::path::Path, dir: bool) -> bool {
    #[cfg(windows)]
    let made = if dir {
        std::os::windows::fs::symlink_dir(target, at).or_else(|e| {
            let junction = std::process::Command::new("cmd")
                .arg("/C")
                .arg("mklink")
                .arg("/J")
                .arg(at)
                .arg(target)
                .output()?;
            if junction.status.success() { Ok(()) } else { Err(e) }
        })
    } else {
        std::os::windows::fs::symlink_file(target, at)
    };
    #[cfg(unix)]
    let made = {
        let _ = dir;
        std::os::unix::fs::symlink(target, at)
    };
    made.is_ok()
}

/// An SLK library reads only the tables of its `.sdb` folder beside it, and is refused in
/// words otherwise: a missing folder or table, a parent path, and a linked table or folder.
#[test]
fn slk_reads_only_its_own_tables_beside_it() {
    let dir = ew_testdir::Tmp::new("symbol-slk");
    let slk = dir.join("lib.slk");
    let words = |descriptor: &str| {
        std::fs::write(&slk, descriptor).unwrap();
        symbols::open(&slk, "k").unwrap_err().to_string()
    };
    assert_eq!(words("lib.sdb\n1.2\n"), COMPANION);
    let tables = dir.join("lib.sdb");
    std::fs::create_dir(&tables).unwrap();
    assert_eq!(words("lib.sdb\n1.2\n"), COMPANION);
    assert_eq!(words("../lib.sdb\n1.2\n"), FOLDER_NAME);
    for name in ew_import_eplan::slk::FILES {
        std::fs::write(tables.join(name), b"").unwrap();
    }
    let real = tables.join("real.eox");
    std::fs::write(&real, b"").unwrap();
    std::fs::remove_file(tables.join("Symbol.eox")).unwrap();
    // A link is named, the table by its folder.
    if link(&real, &tables.join("Symbol.eox"), false) {
        assert_eq!(words("lib.sdb\n1.2\n"), link_words("lib.sdb/Symbol.eox"));
    }
    if link(&tables, &dir.join("other.sdb"), true) {
        assert_eq!(words("other.sdb\n1.2\n"), link_words("other.sdb"));
    }
}

/// A user's own symbol with twelve text slots, the arrangements as they are stored: a set is kept in the order of its
/// JSON text ("10" before "2"), so the "full" arrangement of twelve slots reads `[0,1,10,11,2,...,9]`.
fn twelve_slots() -> serde_json::Value {
    let mut d = serde_json::to_value(block()).unwrap();
    let kinds = [
        json!("tag"),
        json!("function_text"),
        json!("tech_data"),
        json!("manufacturer"),
        json!("part_number"),
        json!("type_designation"),
        json!("process_tag"),
        json!("plc_address"),
        json!("order_code"),
        json!("bus_address"),
        json!({"cp_designation": 1}),
        json!({"cp_designation": 2}),
    ];
    d["symbol"]["text_slots"] = json!(
        kinds
            .iter()
            .enumerate()
            .map(
                |(i, kind)| json!({"kind": kind, "pos": [0, -4_000_000 - 3_000_000 * i as i64],
            "align": "top_left", "visible": true})
            )
            .collect::<Vec<_>>()
    );
    d["symbol"]["arrangements"] = json!([
        {"name": "full", "slots": [0, 1, 10, 11, 2, 3, 4, 5, 6, 7, 8, 9]},
        {"name": "some", "slots": [10, 2]},
        {"name": "tag", "slots": [0]},
    ]);
    d
}

/// A symbol of twelve text slots lists them all in its "full" arrangement, and the program reads an arrangement as the
/// set it is: a representation that names it shows exactly the slots it lists, whatever their order in the stored text.
#[test]
fn a_symbol_of_twelve_text_slots_lists_them_all_in_an_arrangement() {
    let d = SymbolDraft::parse(&serde_json::to_vec(&twelve_slots()).unwrap()).expect("twelve slots read");
    assert_eq!(d.validate(), vec![]);
    let saved = serde_json::to_value(&d).unwrap();
    assert_eq!(
        saved["symbol"]["arrangements"][0]["slots"],
        json!([0, 1, 10, 11, 2, 3, 4, 5, 6, 7, 8, 9]),
        "the stored order is the JSON text's"
    );
    assert_eq!(
        SymbolDraft::parse(&serde_json::to_vec(&saved).unwrap()).unwrap(),
        d
    );
    // A representation that names an arrangement shows the slots it lists, by index and not by their place in the set.
    let shown = |arrangement: &str| -> Vec<u16> {
        let rep = ew_schema::Representation {
            id: ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(1)),
            v: 1,
            functions: Vec::new(),
            page: ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(2)),
            symbol: ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(3)),
            variant: 0,
            pos: ew_units::Pt2::new(ew_units::Nm(0), ew_units::Nm(0)),
            orient: Default::default(),
            rep_type: ew_schema::RepType::Fluid,
            pin_map: Default::default(),
            text_slots: Default::default(),
            arrangement: Some(arrangement.parse().unwrap()),
            anchor: None,
            box_: None,
            source_ref: None,
            locked: false,
            kept_texts: Default::default(),
            extra: Default::default(),
        };
        (0..12)
            .filter(|i| ew_derive::slot_shown(&rep, &d.symbol, *i))
            .collect()
    };
    assert_eq!(shown("full"), (0..12).collect::<Vec<u16>>());
    assert_eq!(shown("some"), [2, 10]);
    assert_eq!(shown("tag"), [0]);
}

/// A hand-written arrangement whose slots are in their numeric order, not the stored one (the order of their text: 10
/// before 2), is accepted on every path that reads a symbol (the symbol editor's import, `ew symbol`, a library's file):
/// the slots are a set, held in the stored order, and the draft is the one the same file in order is. A slot listed twice
/// is a slip and is refused with the arrangement and the slot named, in either language; the command line prints the same
/// sentence in English.
#[test]
fn a_hand_written_arrangement_in_any_order_is_accepted_and_a_slot_twice_is_refused_in_words() {
    let parse = |draft: &serde_json::Value| SymbolDraft::parse(&serde_json::to_vec(draft).unwrap());
    let said = |draft: &serde_json::Value, lang: &str| match parse(draft) {
        Err(symbols::Error::Refused(text)) => ew_api::catalogue().text_or_english(&text, lang),
        other => panic!("{other:?}"),
    };
    let mut draft = twelve_slots();
    let in_order = parse(&draft).expect("the stored order");
    // The arrangement "some" lists 10 before 2 as stored; listed as a person counts, it reads to the same draft.
    draft["symbol"]["arrangements"][1]["slots"] = json!([2, 10]);
    let by_number = parse(&draft).expect("a set is read in any order");
    assert_eq!(by_number, in_order);
    assert_eq!(
        serde_json::to_value(&by_number).unwrap()["symbol"]["arrangements"][1]["slots"],
        json!([10, 2]),
        "what is written is the stored order"
    );
    // A slot twice names the arrangement and the slot, as the symbol editor says its own labels.
    draft["symbol"]["arrangements"][1]["slots"] = json!([2, 10, 2]);
    let en = said(&draft, "en-GB");
    assert_eq!(en, "slot 2 appears twice in text arrangement “some”");
    assert_eq!(
        said(&draft, "nl-NL"),
        "tekstvak 2 staat twee keer in tekstindeling “some”"
    );
    // What the command line prints.
    assert_eq!(parse(&draft).unwrap_err().to_string(), en);
    // A text that is not NFC is the cause of a type of ours, told in the words of the program in either language.
    let mut draft = twelve_slots();
    draft["symbol"]["name"] = json!("e\u{301}");
    assert!(said(&draft, "nl-NL").starts_with("de tekst is niet in Unicode-normalisatievorm C"));
}

/// The second read of a refused draft, which names a cause, keeps a variant of a newer format as the first read does and
/// never refuses a draft the first read took, nor replaces the first refusal by one of its own: a draft with such a
/// variant is taken; one that also lists a slot twice is refused for the slot, not for the variant; one that also has a
/// member no draft has is refused by the reader's error in words, which the second read names no cause for.
#[test]
fn the_second_read_of_a_draft_keeps_a_newer_variant_and_never_loses_the_first_refusal() {
    let parse = |draft: &serde_json::Value| SymbolDraft::parse(&serde_json::to_vec(draft).unwrap());
    let mut draft = twelve_slots();
    draft["symbol"]["anchor"] = json!({"a_variant_of_a_newer_format": 1});
    assert!(parse(&draft).is_ok(), "a variant of a newer format is kept");
    draft["symbol"]["arrangements"][1]["slots"] = json!([2, 10, 2]);
    match parse(&draft) {
        Err(symbols::Error::Refused(text)) => assert_eq!(
            ew_api::catalogue().text_or_english(&text, "en-GB"),
            "slot 2 appears twice in text arrangement “some”"
        ),
        other => panic!("{other:?}"),
    }
    draft["bogus"] = json!(1);
    match parse(&draft) {
        // The reader's error at its place in the file.
        Err(symbols::Error::Refused(text)) => {
            assert_eq!(text.key(), "refusal-serde-at");
            let ew_api::TextArg::Text(words) = &text.args()[0] else {
                panic!("{text:?}")
            };
            assert_eq!(words.key(), "refusal-serde-unknown-field");
            assert_eq!(words.args()[0].english(), "bogus");
        }
        other => panic!("{other:?}"),
    }
}

/// A symbol file one byte over its reader's limit, made in the test, is refused by the limit in the one form of a size
/// ("4 MiB"), never as a count of bytes: the authoring JSON, a QElectroTech element, a DXF symbol and an EPLAN macro.
/// A draft that is no JSON keeps its line and column, and one with more graphics than a symbol may have names the most.
#[test]
fn a_symbol_reader_names_its_limit_and_the_place_of_a_fault() {
    let dir = ew_testdir::Tmp::new("symbol-limits");
    let element = ew_api::import::Limits::element_definition().max_input_bytes;
    for (name, limit) in [
        ("big.symbol.json", symbols::MAX_BYTES),
        ("big.elmt", symbols::MAX_BYTES),
        ("big.dxf", element),
        ("big.ema", ew_import_eplan::MAX_INPUT),
    ] {
        let path = dir.join(name);
        std::fs::File::create(&path)
            .and_then(|f| f.set_len(limit + 1))
            .unwrap();
        let said = symbols::open(&path, "k").unwrap_err().to_string();
        let size = ew_l10n::render::size_words("en-GB", limit);
        assert!(said.contains(&size), "{name}: {size} in {said}");
        assert!(!said.contains(&limit.to_string()), "{name}: {said}");
    }
    let said = SymbolDraft::parse(b"{\n  \"format\": }").unwrap_err().to_string();
    assert!(said.contains("line 2"), "{said}");
    let mut draft = serde_json::to_value(SymbolDraft::new("k", "K").unwrap()).unwrap();
    let rect = json!({"rect":{"rect":[[0,0],[1_000_000,1_000_000]],"stroke":{"pen":"p026"}}});
    draft["symbol"]["graphics"] = json!(vec![rect; symbols::MAX_ITEMS + 1]);
    let said = SymbolDraft::parse(&serde_json::to_vec(&draft).unwrap())
        .unwrap_err()
        .to_string();
    assert!(
        said.contains(&ew_l10n::render::count_words(symbols::MAX_ITEMS as u64)),
        "{said}"
    );
}
