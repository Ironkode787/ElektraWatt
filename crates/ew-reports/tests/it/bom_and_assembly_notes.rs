// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Regression tests for wire-list side notes, multi-level deck reading notes, assembly-list mounting-order notes,
//! branched cable overview cores, and enclosure-legend strip summaries.

use ew_derive::Q;
use ew_ids::Uuid;
use ew_mltext::LangTag;
use ew_model::Model;
use ew_reports::csv::row_texts;
use ew_reports::{Cell, Registry, page_head, words};
use ew_schema::{LibDocument, Project, Record, ReportBlock, ReportKind};
use serde_json::{Value, json};

const MM: i64 = 1_000_000;
const LIBRARY: u128 = 0x7000;
const PAGE_SCH: u128 = 0x10;
const PAGE_PANEL: u128 = 0x11;
const DEF_PLAIN: u128 = 0x20;
const DEF_TERM_1: u128 = 0x21;
const DEF_TERM_2: u128 = 0x22;
const DEF_IP: u128 = 0x23;
const PART_ENC: u128 = 0x30;
const PART_RAIL: u128 = 0x31;
const PART_TERM: u128 = 0x32;
const LOC: u128 = 0x40;
const SPACE: u128 = 0x41;
const SURFACE: u128 = 0x42;
const RAIL: u128 = 0x43;

fn uid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

fn lib_item(k: &str, n: u128, item: Value) -> LibDocument {
    let mut doc = json!({
        "$k": k, "id": uid(n), "library_id": uid(LIBRARY), "item_id": uid(n + 0x1_0000),
        "version": "1.0.0", "sha256": format!("sha256:{}", "ab".repeat(32)),
    });
    for (key, v) in item.as_object().expect("item object") {
        doc[key] = v.clone();
    }
    serde_json::from_value(doc).unwrap_or_else(|e| panic!("{k} {n:#x}: {e}"))
}

fn plain_def(n: u128, cps: &[&str]) -> LibDocument {
    let cps: Vec<Value> = cps
        .iter()
        .enumerate()
        .map(|(i, d)| json!({"idx": i, "designation": d}))
        .collect();
    lib_item(
        "fndef",
        n,
        json!({"meta": {}, "category": ["Misc", "Misc", "Plain"], "contact_kind": "black_box", "cps": cps}),
    )
}

fn terminal_def(n: u128, levels: u8) -> LibDocument {
    let mut cps = Vec::new();
    for lvl in 1..=levels {
        let base = u32::from((lvl - 1) * 2);
        cps.push(json!({"idx": base, "designation": format!("{lvl}"), "level": lvl, "side": "side1", "clamp": {"clamp": "a"}}));
        cps.push(json!({"idx": base + 1, "designation": format!("{lvl}"), "level": lvl, "side": "side2", "clamp": {"clamp": "b"}}));
    }
    lib_item(
        "fndef",
        n,
        json!({
            "meta": {}, "category": ["Connection", "Terminal", "Single"], "contact_kind": "terminal",
            "cps": cps
        }),
    )
}

fn terminal_part(n: u128, part_number: &str, levels: u8) -> LibDocument {
    let mut cps = Vec::new();
    for lvl in 1..=levels {
        let idx_a = u32::from((lvl - 1) * 2);
        let idx_b = idx_a + 1;
        cps.push(json!({"idx": idx_a, "designation": format!("{lvl}a"), "side": "side1", "clamp": {"clamp": "a"}, "level": lvl}));
        cps.push(json!({"idx": idx_b, "designation": format!("{lvl}b"), "side": "side2", "clamp": {"clamp": "b"}, "level": lvl}));
    }
    lib_item(
        "part",
        n,
        json!({
            "meta": {}, "kind": "terminal", "part_number": part_number, "description": part_number,
            "unit": "piece", "cp_pattern": cps,
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        }),
    )
}

fn simple_part(n: u128, kind: &str, number: &str) -> LibDocument {
    lib_item(
        "part",
        n,
        json!({
            "meta": {}, "kind": kind, "part_number": number, "description": number,
            "unit": "piece",
            "manufacturer": {"library": uid(LIBRARY), "item": uid(0x9000), "version_req": "^1"},
        }),
    )
}

fn build_model(records: Vec<Value>, lib: Vec<LibDocument>) -> Model {
    let project: Project =
        serde_json::from_value(json!({"id": uid(1), "derivation_profile": "2027.1"})).expect("project");
    let records: Vec<Record> = records
        .into_iter()
        .map(|r| serde_json::from_value(r.clone()).unwrap_or_else(|e| panic!("{r}: {e}")))
        .collect();
    Model::from_records(project, records, lib).expect("valid model")
}

fn block_of(kind: &str) -> ReportBlock {
    serde_json::from_value(json!({"id": uid(0x50), "source": {"kind": kind}, "form": uid(0x51)}))
        .expect("block")
}

fn texts_in_en(texts: &[ew_l10n::Text]) -> Vec<String> {
    let en: LangTag = "en-GB".parse().unwrap();
    texts.iter().map(|t| words::text(t, Some(&en))).collect()
}

#[test]
fn wire_list_side_notes_distinguish_internal_field_and_open_and_explain_decks() {
    let lib = vec![
        plain_def(DEF_PLAIN, &["1", "2"]),
        terminal_def(DEF_TERM_1, 1),
        terminal_def(DEF_TERM_2, 2),
        terminal_part(PART_TERM, "DK4", 2),
    ];
    let mut records = vec![
        json!({"$k": "structure_node", "id": uid(LOC), "aspect": "location", "code": "CAB"}),
        json!({"$k": "structure_node", "id": uid(LOC + 1), "aspect": "location", "code": "FLD"}),
        json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC)}),
        json!({"$k": "page", "id": uid(PAGE_SCH), "folio": {"number": 1}, "kind": "multi_line",
               "title": {"en": "Sch"}, "grid": {"num": 4_000_000, "den": 1}}),
    ];

    // Internal cabinet relay -K1 and field sensor -B1.
    for (id, letter, loc) in [(0x100, "K", LOC), (0x110, "B", LOC + 1)] {
        records.push(
            json!({"$k": "device", "id": uid(id), "tag": {"letter": letter, "counter": 1},
                            "structure": {"location": uid(loc)}}),
        );
        records.push(json!({"$k": "function", "id": uid(id + 1), "device": uid(id), "def": uid(DEF_PLAIN)}));
    }

    // Strip -X1: internal on Side 1, field on Side 2; 2-level terminal so deck note triggers.
    records.push(
        json!({"$k": "device", "id": uid(0x200), "tag": {"letter": "X", "counter": 1},
                        "structure": {"location": uid(LOC)}, "strip": {"field_side": "side2"}}),
    );
    records.push(json!({"$k": "device", "id": uid(0x201), "tag": {"letter": "X"},
                        "structure": {"location": uid(LOC)},
                        "parts": [{"part": {"copy": uid(PART_TERM)}, "qty": "1"}],
                        "terminal": {"strip": uid(0x200), "seq": 1, "designation": "1"}}));
    records.push(json!({"$k": "function", "id": uid(0x202), "device": uid(0x201), "def": uid(DEF_TERM_2)}));

    // Strip -X2: internal on Side 1, OPEN on Side 2 (must say "has no wire", NOT "is the field").
    records.push(
        json!({"$k": "device", "id": uid(0x210), "tag": {"letter": "X", "counter": 2},
                        "structure": {"location": uid(LOC)}, "strip": {"field_side": "side2"}}),
    );
    records.push(json!({"$k": "device", "id": uid(0x211), "tag": {"letter": "X"},
                        "structure": {"location": uid(LOC)},
                        "terminal": {"strip": uid(0x210), "seq": 1, "designation": "1"}}));
    records.push(json!({"$k": "function", "id": uid(0x212), "device": uid(0x211), "def": uid(DEF_TERM_1)}));

    // Wires:
    // -K1:1 -> -X1:1(a) (internal on Side 1)
    records.push(
        json!({"$k": "connection", "id": uid(0x300), "page": uid(PAGE_SCH),
                        "a": {"cp": [uid(0x101), 0]}, "b": {"cp": [uid(0x202), 0]}}),
    );
    // -X1:1(b) -> -B1:1 (field on Side 2)
    records.push(
        json!({"$k": "connection", "id": uid(0x301), "page": uid(PAGE_SCH),
                        "a": {"cp": [uid(0x202), 1]}, "b": {"cp": [uid(0x111), 0]}}),
    );
    // -K1:2 -> -X2:1(a) (internal on Side 1; Side 2 on -X2 is open!)
    records.push(
        json!({"$k": "connection", "id": uid(0x302), "page": uid(PAGE_SCH),
                        "a": {"cp": [uid(0x101), 1]}, "b": {"cp": [uid(0x212), 0]}}),
    );

    let m = build_model(records, lib);
    let q = Q::new(&m);

    // Check wire_list reading_notes.
    let texts = texts_in_en(&ew_reports::kinds::reading_notes(
        &q,
        true,
        &ew_derive::short_names(&q),
    ));
    assert!(
        texts.iter().any(|s| s
            .contains("Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) the field.")
            && s.contains("X1")),
        "expected -X1 cabinet/field note: {texts:#?}"
    );
    assert!(
        texts.iter().any(|s| s
            .contains("Side 1 (clamp a) is the cabinet's wiring and Side 2 (clamp b) has no wire.")
            && s.contains("X2")),
        "expected -X2 open Side 2 note (not field!): {texts:#?}"
    );
    assert!(
        texts
            .iter()
            .any(|s| s.contains("Multi-level terminals: Level 1 is upper deck")),
        "expected multi-level deck reading note on wire_list: {texts:#?}"
    );

    // Check terminal_diagram head emits the multi-level deck note too.
    let term_texts = texts_in_en(&page_head(&q, &block_of("terminal_diagram")));
    assert!(
        term_texts
            .iter()
            .any(|s| s.contains("Multi-level terminals: Level 1 is upper deck")),
        "expected multi-level deck note on terminal_diagram::head: {term_texts:#?}"
    );
    // In Dutch with the window's words for a level (Parts' Levels grid: "bovenste etage", "lagere etage") and for the
    // terminal ("etageklem"), one name per thing; it read "bovendek" and "onderdek".
    let nl: LangTag = "nl-NL".parse().unwrap();
    let dutch: Vec<String> = (page_head(&q, &block_of("terminal_diagram")).iter())
        .map(|t| words::text(t, Some(&nl)))
        .collect();
    assert!(
        dutch
            .iter()
            .any(|s| s == "Etageklemmen: Etage 1 is de bovenste etage, Etage 2 de lagere etage."),
        "{dutch:#?}"
    );
}

#[test]
fn assembly_list_head_has_mounting_order_only_when_rails_or_ducts_exist() {
    let identity = json!({"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]});
    let lib = vec![
        simple_part(PART_ENC, "enclosure", "ENC"),
        simple_part(PART_RAIL, "rail", "RAIL"),
    ];
    let base_records = vec![
        json!({"$k": "structure_node", "id": uid(LOC), "aspect": "location", "code": "A"}),
        json!({"$k": "page", "id": uid(PAGE_PANEL), "folio": {"number": 902}, "kind": "panel_layout",
               "title": {"en": "Panel"}, "grid": {"num": 4_000_000, "den": 1}}),
        json!({"$k": "device", "id": uid(0x100), "tag": {"letter": "U", "counter": 1},
               "structure": {"location": uid(LOC)}, "parts": [{"part": {"copy": uid(PART_ENC)}, "qty": "1"}]}),
        json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC)}),
        json!({"$k": "enclosure", "id": uid(0x101), "space": uid(SPACE), "device": uid(0x100), "pose": identity}),
        json!({"$k": "mounting_surface", "id": uid(SURFACE), "enclosure": uid(0x101), "kind": "plate", "frame": identity}),
        json!({"$k": "page_item", "id": uid(0x400), "page": uid(PAGE_PANEL),
               "kind": {"surface_view": {"surface": uid(SURFACE), "datum_at": [25 * MM, 167 * MM]}}}),
    ];

    let without_rail = build_model(base_records.clone(), lib.clone());
    let q_without = Q::new(&without_rail);
    assert!(
        page_head(&q_without, &block_of("assembly_list")).is_empty(),
        "no mounting-order head note when plate has no rails or ducts"
    );

    let mut with_rail_records = base_records;
    with_rail_records.push(json!({
        "$k": "carrier", "id": uid(RAIL), "surface": uid(SURFACE), "kind": "rail",
        "part": {"copy": uid(PART_RAIL)}, "path": [[0, 0], [300 * MM, 0]],
        "params": {"rail": {"profile": "ts35x7_5"}}
    }));
    let with_rail = build_model(with_rail_records, lib);
    let q_with = Q::new(&with_rail);
    let head_en = texts_in_en(&page_head(&q_with, &block_of("assembly_list")));
    assert!(
        head_en
            .iter()
            .any(|s| s.contains("Bolt rails and wiring ducts to the plate before clipping devices on.")),
        "{head_en:#?}"
    );
}

#[test]
fn an_unknown_length_strip_prints_from_not_centre_in_assembly_list_and_labels() {
    let identity = json!({"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]});
    let lib = vec![
        simple_part(PART_ENC, "enclosure", "ENC"),
        simple_part(PART_RAIL, "rail", "RAIL"),
        lib_item(
            "part",
            0x90a,
            json!({
                "kind": "end_bracket",
                "part_number": "BRK-6",
                "mech": {"width": 6 * MM, "height": 50 * MM},
                "manufacturer": {"library": uid(LIBRARY), "item": uid(0x7001), "version_req": "^1"},
            }),
        ),
        simple_part(0x90b, "device", "OWN-NOSIZE"),
    ];
    let records = vec![
        json!({"$k": "structure_node", "id": uid(LOC), "aspect": "location", "code": "A"}),
        json!({"$k": "page", "id": uid(PAGE_PANEL), "folio": {"number": 902}, "kind": "panel_layout",
               "title": {"en": "Panel"}, "grid": {"num": 4_000_000, "den": 1}}),
        json!({"$k": "device", "id": uid(0x100), "tag": {"letter": "U", "counter": 1},
               "structure": {"location": uid(LOC)}, "parts": [{"part": {"copy": uid(PART_ENC)}, "qty": "1"}]}),
        json!({"$k": "device", "id": uid(0x110), "tag": {"letter": "X", "counter": 1},
               "structure": {"location": uid(LOC)},
               "strip": {"accessories": [{"part": {"copy": uid(0x90a)}, "after_seq": 10, "kind": "end_clamp"}]}}),
        json!({"$k": "device", "id": uid(0x111), "tag": {"letter": "X"},
               "structure": {"location": uid(LOC)},
               "terminal": {"strip": uid(0x110), "seq": 10, "designation": "1"}}),
        json!({"$k": "device", "id": uid(0x120), "tag": {"letter": "F", "counter": 1},
               "structure": {"location": uid(LOC)},
               "parts": [{"part": {"copy": uid(0x90b)}, "qty": "1"}]}),
        json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC)}),
        json!({"$k": "enclosure", "id": uid(0x101), "space": uid(SPACE), "device": uid(0x100), "pose": identity}),
        json!({"$k": "mounting_surface", "id": uid(SURFACE), "enclosure": uid(0x101), "kind": "plate", "frame": identity}),
        json!({"$k": "page_item", "id": uid(0x400), "page": uid(PAGE_PANEL),
               "kind": {"surface_view": {"surface": uid(SURFACE), "datum_at": [25 * MM, 167 * MM]}}}),
        json!({"$k": "carrier", "id": uid(RAIL), "surface": uid(SURFACE), "kind": "rail",
               "part": {"copy": uid(PART_RAIL)}, "path": [[0, 0], [300 * MM, 0]],
               "params": {"rail": {"profile": "ts35x7_5"}}}),
        json!({"$k": "placement", "id": uid(0x501), "device": uid(0x110),
               "carrier": {"carrier": uid(RAIL)},
               "pose": {"t": [100 * MM, 0, 0], "q": [1_000_000_000, 0, 0, 0]}}),
        json!({"$k": "placement", "id": uid(0x502), "device": uid(0x120),
               "carrier": {"carrier": uid(RAIL)},
               "pose": {"t": [200 * MM, 0, 0], "q": [1_000_000_000, 0, 0, 0]}}),
    ];
    let model = build_model(records, lib);
    let q = Q::new(&model);
    let block = block_of("assembly_list");
    let set = ew_reports::Registry::builtin()
        .by_name("assembly_list")
        .unwrap()
        .rows(&q, &block);
    let pos_col = set
        .columns
        .iter()
        .position(|c| c.key == "position")
        .expect("position col");
    let dev_col = set
        .columns
        .iter()
        .position(|c| c.key == "device")
        .expect("device col");
    let pos_of = |dev: u128, lang: &str| -> String {
        let tag: LangTag = lang.parse().expect("lang");
        let id = ew_ids::Id::from_uuid(ew_ids::Uuid::from_u128(dev));
        let row = set
            .rows
            .iter()
            .find(|r| matches!(r.cells[dev_col], Cell::Tag(d) if d == id))
            .expect("row");
        match &row.cells[pos_col] {
            Cell::Text(t) => ew_derive::text_in(t, Some(&tag)).to_owned(),
            other => panic!("expected text cell: {other:?}"),
        }
    };
    assert_eq!(pos_of(0x110, "en-GB"), "from 100");
    assert_eq!(pos_of(0x110, "nl-NL"), "vanaf 100");
    assert_eq!(pos_of(0x120, "en-GB"), "centre at 200");
    assert_eq!(pos_of(0x120, "nl-NL"), "midden op 200");

    // Device labels print "centre at 200 mm" / "midden op 200 mm" for the unsized device, and label_place +
    // device_place prints "starts 100 mm" / "begint 100 mm" for the unknown-length strip.
    let label_set = Registry::builtin()
        .by_name("labels")
        .unwrap()
        .rows(&q, &block_of("labels"));
    let set_col = label_set
        .columns
        .iter()
        .position(|c| c.key == "set")
        .expect("set col");
    let for_col = label_set
        .columns
        .iter()
        .position(|c| c.key == "for")
        .expect("for col");
    let device_label_for = |dev: u128, lang: &str| -> String {
        let tag: LangTag = lang.parse().expect("lang");
        let en: LangTag = "en-GB".parse().expect("en");
        let id = ew_ids::Id::<ew_schema::Device>::from_uuid(ew_ids::Uuid::from_u128(dev));
        let row = label_set
            .rows
            .iter()
            .find(|r| {
                r.sources.contains(&id.cast())
                    && matches!(&r.cells[set_col], Cell::Text(t) if ew_derive::text_in(t, Some(&en)) == "Device labels")
            })
            .expect("device label row");
        ew_reports::render::render(
            &q,
            &row.cells[for_col],
            &ew_reports::render::RenderOptions {
                lang: Some(tag),
                ..Default::default()
            },
        )
    };
    assert!(
        device_label_for(0x120, "en-GB").contains("centre at 200 mm from its left end"),
        "{}",
        device_label_for(0x120, "en-GB")
    );
    assert!(
        device_label_for(0x120, "nl-NL").contains("midden op 200 mm vanaf het linkeruiteinde"),
        "{}",
        device_label_for(0x120, "nl-NL")
    );
    let strip_id = ew_ids::Id::<ew_schema::Device>::from_uuid(ew_ids::Uuid::from_u128(0x110));
    let strip_place = ew_derive::layout::label_place(&q, strip_id).expect("strip label_place");
    let strip_text = ew_derive::text::device_place(&q, &strip_place, &|_, _| String::new());
    assert!(
        strip_text.english().contains("starts 100 mm from its left end"),
        "{}",
        strip_text.english()
    );
    assert!(
        ew_derive::text_in(
            &ew_derive::text::in_languages(&strip_text),
            Some(&"nl-NL".parse().expect("nl"))
        )
        .contains("begint 100 mm vanaf het linkeruiteinde")
    );
}

#[test]
fn cable_overview_preserves_branched_wires_for_same_core() {
    let lib = vec![plain_def(DEF_PLAIN, &["1", "2"])];
    let records = vec![
        json!({"$k": "page", "id": uid(PAGE_SCH), "folio": {"number": 1}, "kind": "multi_line",
               "title": {"en": "Sch"}, "grid": {"num": 4_000_000, "den": 1}}),
        json!({"$k": "device", "id": uid(0x100), "tag": {"letter": "K", "counter": 1}}),
        json!({"$k": "function", "id": uid(0x101), "device": uid(0x100), "def": uid(DEF_PLAIN)}),
        json!({"$k": "device", "id": uid(0x110), "tag": {"letter": "M", "counter": 1}}),
        json!({"$k": "function", "id": uid(0x111), "device": uid(0x110), "def": uid(DEF_PLAIN)}),
        json!({"$k": "device", "id": uid(0x120), "tag": {"letter": "M", "counter": 2}}),
        json!({"$k": "function", "id": uid(0x121), "device": uid(0x120), "def": uid(DEF_PLAIN)}),
        json!({"$k": "device", "id": uid(0x200), "tag": {"letter": "W", "counter": 1}, "cable": {}}),
        json!({"$k": "conductor", "id": uid(0x201), "cable": uid(0x200), "index": 0, "core": "1"}),
        // Branch 1 on core 1: -K1:1 -> -M1:1
        json!({"$k": "connection", "id": uid(0x300), "page": uid(PAGE_SCH),
               "a": {"cp": [uid(0x101), 0]}, "b": {"cp": [uid(0x111), 0]},
               "kind": {"core": uid(0x201)}}),
        // Branch 2 on the SAME core 1: -K1:2 -> -M2:2
        json!({"$k": "connection", "id": uid(0x301), "page": uid(PAGE_SCH),
               "a": {"cp": [uid(0x101), 1]}, "b": {"cp": [uid(0x121), 1]},
               "kind": {"core": uid(0x201)}}),
    ];
    let m = build_model(records, lib);
    let q = Q::new(&m);
    let set = Registry::builtin()
        .by_name("cable_overview_diagrams")
        .unwrap()
        .rows(&q, &block_of("cable_overview_diagrams"));
    let all_texts: Vec<Vec<String>> = (0..set.rows.len()).map(|i| row_texts(&q, &set, i)).collect();
    let flat: Vec<String> = all_texts.iter().flatten().cloned().collect();
    assert!(
        flat.iter().any(|s| s.contains("M1:1")),
        "missing branch 1 target M1:1: {all_texts:#?}"
    );
    assert!(
        flat.iter().any(|s| s.contains("M2:2")),
        "missing branch 2 target M2:2: {all_texts:#?}"
    );
}

#[test]
fn enclosure_legend_populates_strip_summary_when_strip_has_no_part() {
    let identity = json!({"t": [0, 0, 0], "q": [1_000_000_000, 0, 0, 0]});
    let lib = vec![
        simple_part(PART_ENC, "enclosure", "ENC"),
        simple_part(PART_RAIL, "rail", "RAIL"),
        terminal_part(PART_TERM, "DK4", 1),
    ];
    let records = vec![
        json!({"$k": "structure_node", "id": uid(LOC), "aspect": "location", "code": "A"}),
        json!({"$k": "page", "id": uid(PAGE_PANEL), "folio": {"number": 902}, "kind": "panel_layout",
               "title": {"en": "Panel"}, "grid": {"num": 4_000_000, "den": 1}}),
        json!({"$k": "device", "id": uid(0x100), "tag": {"letter": "U", "counter": 1},
               "structure": {"location": uid(LOC)}, "parts": [{"part": {"copy": uid(PART_ENC)}, "qty": "1"}]}),
        // Strip -X1 with two terminals; its own `parts` is empty so `row.part` is None.
        json!({"$k": "device", "id": uid(0x200), "tag": {"letter": "X", "counter": 1},
               "structure": {"location": uid(LOC)}, "strip": {}}),
        json!({"$k": "device", "id": uid(0x201), "tag": {"letter": "X"},
               "structure": {"location": uid(LOC)},
               "terminal": {"strip": uid(0x200), "seq": 1, "designation": "1"}}),
        json!({"$k": "device", "id": uid(0x202), "tag": {"letter": "X"},
               "structure": {"location": uid(LOC)},
               "terminal": {"strip": uid(0x200), "seq": 2, "designation": "2"}}),
        json!({"$k": "layout_space", "id": uid(SPACE), "location": uid(LOC)}),
        json!({"$k": "enclosure", "id": uid(0x101), "space": uid(SPACE), "device": uid(0x100), "pose": identity}),
        json!({"$k": "mounting_surface", "id": uid(SURFACE), "enclosure": uid(0x101), "kind": "plate", "frame": identity}),
        json!({"$k": "carrier", "id": uid(RAIL), "surface": uid(SURFACE), "kind": "rail",
               "part": {"copy": uid(PART_RAIL)}, "path": [[0, 200 * MM], [400 * MM, 200 * MM]],
               "params": {"rail": {"profile": "ts35x7_5"}}}),
        json!({"$k": "placement", "id": uid(0x210), "device": uid(0x200),
               "carrier": {"carrier": uid(RAIL)},
               "pose": {"t": [100 * MM, 0, 0], "q": [1_000_000_000, 0, 0, 0]}}),
        json!({"$k": "page_item", "id": uid(0x400), "page": uid(PAGE_PANEL),
               "kind": {"surface_view": {"surface": uid(SURFACE), "datum_at": [25 * MM, 167 * MM]}}}),
    ];
    let m = build_model(records, lib);
    let q = Q::new(&m);
    let block: ReportBlock = serde_json::from_value(json!({
        "id": uid(0x50), "source": {"kind": "enclosure_legend"}, "form": uid(0x51),
        "embedded": {"page": uid(PAGE_PANEL), "rect": [[0, 0], [100 * MM, 100 * MM]]}
    }))
    .unwrap();
    let set = Registry::builtin()
        .get(&ReportKind::EnclosureLegend)
        .unwrap()
        .rows(&q, &block);
    let desig = set.column("tag").unwrap();
    let pn = set.column("part_number").unwrap();
    let desc = set.column("description").unwrap();
    let strip_row = set
        .rows
        .iter()
        .find(|r| {
            matches!(&r.cells[desig], Cell::Tag(_))
                && ew_reports::render::render(&q, &r.cells[desig], &Default::default()).contains("X1")
        })
        .expect("-X1 row in enclosure_legend");
    let pn_text = ew_reports::render::render(&q, &strip_row.cells[pn], &Default::default());
    let desc_en = ew_reports::render::render(
        &q,
        &strip_row.cells[desc],
        &ew_reports::render::RenderOptions {
            lang: Some("en-GB".parse().unwrap()),
            ..Default::default()
        },
    );
    let desc_nl = ew_reports::render::render(
        &q,
        &strip_row.cells[desc],
        &ew_reports::render::RenderOptions {
            lang: Some("nl-NL".parse().unwrap()),
            ..Default::default()
        },
    );
    assert_eq!(pn_text, "Terminal strip");
    assert_eq!(desc_en, "Terminal strip, 2 terminals");
    assert_eq!(desc_nl, "Klemmenstrook, 2 klemmen");
}

#[test]
fn conn_end_mltext_localizes_external_and_open_in_english_and_dutch() {
    let lib = vec![
        terminal_def(DEF_TERM_1, 1),
        lib_item(
            "fndef",
            DEF_IP,
            json!({
                "meta": {}, "category": ["Connection", "Interruption", "Point"], "contact_kind": "ip",
                "cps": [{"idx": 0, "designation": "1"}]
            }),
        ),
        lib_item(
            "symbol",
            0x24,
            json!({
                "meta": {}, "name": "ip_sym",
                "fndef": {"library": uid(LIBRARY), "item": uid(DEF_IP + 0x1_0000), "version_req": "^1"},
                "grid": {"num": 4_000_000, "den": 1},
                "cps": [{"idx": 0, "fn_cp": 0, "pos": [0, 0], "dir": "up"}],
                "anchor": "origin",
            }),
        ),
    ];
    let records = vec![
        json!({"$k": "structure_node", "id": uid(LOC), "aspect": "location", "code": "CAB"}),
        json!({"$k": "structure_node", "id": uid(LOC + 1), "aspect": "location", "code": "FLD"}),
        json!({"$k": "page", "id": uid(PAGE_SCH), "folio": {"number": 1}, "kind": "multi_line",
               "title": {"en": "Sch"}, "grid": {"num": 4_000_000, "den": 1}}),
        json!({"$k": "device", "id": uid(0x200), "tag": {"letter": "X", "counter": 1},
               "structure": {"location": uid(LOC)}, "strip": {}}),
        json!({"$k": "device", "id": uid(0x201), "tag": {"letter": "X"},
               "structure": {"location": uid(LOC)},
               "terminal": {"strip": uid(0x200), "seq": 1, "designation": "1"}}),
        json!({"$k": "function", "id": uid(0x202), "device": uid(0x201), "def": uid(DEF_TERM_1)}),
        // External IP "24V" connected to Side 1 (a) -> EndKind::External.
        json!({"$k": "external_ref", "id": uid(0x60), "location": uid(LOC + 1), "device": "N1", "connection": "L"}),
        json!({"$k": "function", "id": uid(0x300), "def": uid(DEF_IP),
               "kind": {"ip": {"name": "24V", "direction": "source", "external": uid(0x60)}}}),
        json!({"$k": "representation", "id": uid(0x310), "functions": [uid(0x300)], "page": uid(PAGE_SCH),
               "symbol": uid(0x24), "pos": [0, 0]}),
        // Unpaired IP "SPARE" connected to Side 2 (b) -> EndKind::Open.
        json!({"$k": "function", "id": uid(0x301), "def": uid(DEF_IP),
               "kind": {"ip": {"name": "SPARE", "direction": "target"}}}),
        json!({"$k": "representation", "id": uid(0x311), "functions": [uid(0x301)], "page": uid(PAGE_SCH),
               "symbol": uid(0x24), "pos": [0, 4_000_000]}),
        json!({"$k": "connection", "id": uid(0x400), "page": uid(PAGE_SCH),
               "a": {"cp": [uid(0x202), 0]}, "b": {"cp": [uid(0x300), 0]}}),
        json!({"$k": "connection", "id": uid(0x401), "page": uid(PAGE_SCH),
               "a": {"cp": [uid(0x202), 1]}, "b": {"cp": [uid(0x301), 0]}}),
    ];
    let m = build_model(records, lib);
    let q = Q::new(&m);
    let set = Registry::builtin()
        .get(&ReportKind::TerminalDiagram)
        .unwrap()
        .rows(&q, &block_of("terminal_diagram"));
    let row = set.rows.first().expect("terminal_diagram row");
    let en = ew_reports::render::RenderOptions {
        lang: Some("en-GB".parse().unwrap()),
        ..Default::default()
    };
    let nl = ew_reports::render::RenderOptions {
        lang: Some("nl-NL".parse().unwrap()),
        ..Default::default()
    };
    let en_cells: Vec<String> = row
        .cells
        .iter()
        .map(|c| ew_reports::render::render(&q, c, &en))
        .collect();
    let nl_cells: Vec<String> = row
        .cells
        .iter()
        .map(|c| ew_reports::render::render(&q, c, &nl))
        .collect();
    assert!(
        en_cells.iter().any(|s| s.starts_with("ext. 24V")),
        "{en_cells:#?}"
    );
    assert!(
        nl_cells.iter().any(|s| s.starts_with("extern 24V")),
        "{nl_cells:#?}"
    );
    assert!(
        en_cells.iter().any(|s| s.starts_with("open SPARE")),
        "{en_cells:#?}"
    );
    assert!(
        nl_cells.iter().any(|s| s.starts_with("open SPARE")),
        "{nl_cells:#?}"
    );
}
