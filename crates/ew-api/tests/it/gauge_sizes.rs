// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cross-section in AWG is compared by its standard area (FT-2549): a person's own wire part of AWG 14, typed so on
//! its sheet, is kept as 2.081 mm²; a wire of the sample set to AWG 14 is cut from it and its ferrule ends take his
//! own ferrule for AWG 16 to AWG 14 by size, where an AWG wire took neither; EW-MFG-022 compares it with its part by
//! area. (The 4/0 core on a 2.5 mm² clamp is EW-POT-010's table in `ew-checks`; EW-POT-022 in AWG and kcmil is beside
//! its helpers in `csa_below_protection.rs`; the duct fill's default diameter is in `ew-derive`'s ways.)

use crate::common;

use ew_derive::{EndTreatment, WireRecordSet};
use ew_ids::Id;
use ew_schema::{Csa, LibDocument, Part};
use serde_json::{Value, json};

/// A ferrule part of a library of its own taking `min` to `max` mm², as a library document, its ID from `n`.
fn ferrule_part(n: u128, number: &str, min: &str, max: &str) -> (Id<Part>, Value) {
    let library = ew_ids::Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0001);
    let item = ew_ids::Uuid::from_u128(n);
    let id: Id<Part> = ew_ids::v5::lib_copy_id(library, item);
    let mut doc = json!({
        "$k": "part", "id": id.to_string(), "library_id": library.to_string(), "item_id": item.to_string(),
        "version": "1.0.0", "sha256": format!("sha256:{}", "0".repeat(64)),
        "kind": "ferrule", "part_number": number,
        "manufacturer": {"library": library.to_string(), "item": library.to_string(), "version_req": "*"},
        "sections": {"ferrule": {"csa_min": min, "csa_max": max}},
    });
    let parsed = LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (id, doc)
}

#[test]
fn an_awg_wire_takes_its_own_wire_part_and_ferrule_by_their_size() {
    let mut s = common::sample();
    // His wire part typed as a gauge on its sheet is kept as the gauge's area.
    let mut sheet = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "WIRE-AWG14"),
        ("kind", "wire"),
        ("sections.wire.csa", "AWG 14"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    let made = s.new_part_command(&sheet).expect("its command").command;
    assert!(
        made.params.to_string().contains(r#""csa":"2.081""#),
        "{}",
        made.params
    );
    // A wire of the sample, no cable's core, with a plain ferrule on an end.
    let (wire, colour) = {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let r = records
            .iter()
            .find(|r| {
                r.wire.core.is_none()
                    && r.colour.is_some()
                    && r.ends
                        .iter()
                        .any(|e| matches!(e.treatment, EndTreatment::Ferrule { .. }))
            })
            .expect("a wire with a ferrule end");
        (
            r.wire.id,
            serde_json::to_value(&r.colour.as_ref().expect("its colour").value).unwrap(),
        )
    };
    let (own_wire, wire_doc) = common::wire_part(0x7201, "WIRE-AWG14", "2.081", &colour);
    let (own_ferrule, ferrule_doc) = ferrule_part(0x7202, "FER-AWG16-14", "1.309", "2.081");
    common::run_cmd(
        &mut s,
        "workshop.stock",
        json!({
            "stock": [{"copy": own_wire.to_string()}, {"copy": own_ferrule.to_string()}],
            "copies": [wire_doc, ferrule_doc],
        }),
    );
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [wire.as_uuid().to_string()], "path": "overrides.csa", "value": {"awg": 14}}),
    );
    let q = s.query();
    let records = q.get::<WireRecordSet>(());
    let r = records.iter().find(|r| r.wire.id == wire).expect("its record");
    assert_eq!(r.csa.as_ref().map(|c| &c.value), Some(&Csa::Awg(14)));
    assert_eq!(r.wire_part.as_ref().map(|p| p.copy), Some(own_wire));
    let ferrules: Vec<Option<Id<Part>>> = r
        .ends
        .iter()
        .filter(|e| matches!(e.treatment, EndTreatment::Ferrule { .. }))
        .map(|e| e.part)
        .collect();
    assert!(!ferrules.is_empty(), "{:?}", r.ends);
    assert!(ferrules.iter().all(|p| *p == Some(own_ferrule)), "{ferrules:?}");
}

/// A part's size as a datasheet rounds it to the hundredth is the gauge's size (0.005 mm² apart at most): an AWG 14
/// wire (2.081 mm²) is cut from a wire part of 2.08 mm² and takes a ferrule for 1.31 to 2.08 mm², and EW-MFG-022 finds
/// no other size; a part of 2.07 mm² is another size.
#[test]
fn a_part_sized_as_a_datasheet_rounds_it_takes_its_gauge() {
    let mut s = common::sample();
    let (wire, colour) = {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let r = records
            .iter()
            .find(|r| {
                r.wire.core.is_none()
                    && r.colour.is_some()
                    && r.ends
                        .iter()
                        .any(|e| matches!(e.treatment, EndTreatment::Ferrule { .. }))
            })
            .expect("a wire with a ferrule end");
        (
            r.wire.id,
            serde_json::to_value(&r.colour.as_ref().expect("its colour").value).unwrap(),
        )
    };
    let (rounded, rounded_doc) = common::wire_part(0x7401, "WIRE-208", "2.08", &colour);
    let (other, other_doc) = common::wire_part(0x7402, "WIRE-207", "2.07", &colour);
    let (ferrule, ferrule_doc) = ferrule_part(0x7403, "FER-131-208", "1.31", "2.08");
    common::run_cmd(
        &mut s,
        "workshop.stock",
        json!({
            "stock": [{"copy": rounded.to_string()}, {"copy": ferrule.to_string()}, {"copy": other.to_string()}],
            "copies": [rounded_doc, ferrule_doc, other_doc],
        }),
    );
    let set = |s: &mut ew_api::Session, path: &str, value: Value| {
        common::run_cmd(
            s,
            "fields.set",
            json!({"kind": "connection", "targets": [wire.as_uuid().to_string()], "path": path, "value": value}),
        );
    };
    set(&mut s, "overrides.csa", json!({"awg": 14}));
    {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let r = records.iter().find(|r| r.wire.id == wire).expect("its record");
        assert_eq!(
            r.wire_part.as_ref().map(|p| p.copy),
            Some(rounded),
            "the stock's part of 2.08 mm²"
        );
        let ferrules: Vec<Option<Id<Part>>> = r
            .ends
            .iter()
            .filter(|e| matches!(e.treatment, EndTreatment::Ferrule { .. }))
            .map(|e| e.part)
            .collect();
        assert!(ferrules.iter().all(|p| *p == Some(ferrule)), "{ferrules:?}");
    }
    let mfg022 = |s: &ew_api::Session| -> usize {
        let q = s.query();
        ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-MFG-022" && f.targets.iter().any(|t| t.id == wire.cast()))
            .count()
    };
    set(
        &mut s,
        "overrides.wire_part",
        json!({"copy": rounded.to_string()}),
    );
    assert_eq!(mfg022(&s), 0, "2.08 mm² is AWG 14");
    set(&mut s, "overrides.wire_part", json!({"copy": other.to_string()}));
    assert_eq!(mfg022(&s), 1, "2.07 mm² is another size");
}

/// EW-MFG-022 compares a wire's size with its wire part's by area and prints the wire's size as given: a wire of AWG
/// 14 cut from a part of 2.081 mm² is silent; one of AWG 12 or 250 kcmil is a finding naming that size.
#[test]
fn a_gauge_wire_cut_from_a_part_of_another_size_is_mfg022_in_its_own_unit() {
    let mut s = common::sample();
    let (wire, colour) = {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        let r = records
            .iter()
            .find(|r| r.wire.core.is_none() && r.colour.is_some())
            .expect("a wire with a colour");
        (
            r.wire.id,
            serde_json::to_value(&r.colour.as_ref().expect("its colour").value).unwrap(),
        )
    };
    let (own_wire, wire_doc) = common::wire_part(0x7301, "WIRE-AWG14", "2.081", &colour);
    common::run_cmd(
        &mut s,
        "workshop.stock",
        json!({"stock": [{"copy": own_wire.to_string()}], "copies": [wire_doc]}),
    );
    let set = |s: &mut ew_api::Session, path: &str, value: Value| {
        common::run_cmd(
            s,
            "fields.set",
            json!({"kind": "connection", "targets": [wire.as_uuid().to_string()], "path": path, "value": value}),
        );
    };
    set(
        &mut s,
        "overrides.wire_part",
        json!({"copy": own_wire.to_string()}),
    );
    let found = |s: &ew_api::Session| -> Vec<String> {
        let q = s.query();
        ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-MFG-022" && f.targets.iter().any(|t| t.id == wire.cast()))
            .map(|f| f.message())
            .collect()
    };
    set(&mut s, "overrides.csa", json!({"awg": 14}));
    assert_eq!(found(&s), Vec::<String>::new(), "AWG 14 is the part's 2.081 mm²");
    for (size, text) in [
        (json!({"awg": 12}), "AWG12"),
        (json!({"kcmil": "250"}), "250 kcmil"),
    ] {
        set(&mut s, "overrides.csa", size);
        let found = found(&s);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert!(
            found[0].ends_with(&format!("whose size does not match the {text} of the wire")),
            "{}",
            found[0]
        );
    }
}

/// A wire given by its gauge prints in the lists' column headed mm² as given with its area to the hundredth
/// ("14 AWG (2.08)", FR-CON-032), and its ferrule end likewise; every export (CSV, XLSX) writes the gauge alone ("14 AWG"),
/// and the area sorts it among the sizes in mm², after 1.5 and before 2.5.
#[test]
fn a_gauge_prints_with_its_area_in_the_lists_and_sorts_by_it() {
    use ew_reports::{Cell, QtyUnit};
    let mut s = common::sample();
    let wire = {
        let q = s.query();
        let records = q.get::<WireRecordSet>(());
        records
            .iter()
            .find(|r| {
                r.wire.core.is_none()
                    && r.ends
                        .iter()
                        .any(|e| matches!(e.treatment, EndTreatment::Ferrule { .. }))
            })
            .expect("a wire with a ferrule end")
            .wire
            .id
    };
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "connection", "targets": [wire.as_uuid().to_string()], "path": "overrides.csa", "value": {"awg": 14}}),
    );
    let q = s.query();
    let def = ew_reports::Registry::builtin()
        .by_name("wire_list")
        .expect("the wire list");
    let rows = ew_reports::project_rows(&q, &def.kind(), None).expect("its rows");
    let (size, from, to) = ["cross_section", "from_end", "to_end"]
        .map(|k| rows.column(k).expect(k))
        .into();
    let at = rows
        .rows
        .iter()
        .position(|r| r.id.entities().any(|u| u == wire.as_uuid()))
        .expect("the wire's row");
    let row = &rows.rows[at];
    let printed = |c: &Cell| ew_reports::render::render(&q, c, &Default::default());
    assert_eq!(printed(&row.cells[size]), "14 AWG (2.08)");
    assert!(
        [from, to]
            .iter()
            .any(|i| printed(&row.cells[*i]).starts_with("ferrule 14 AWG (2.08)")),
        "{:?}",
        [printed(&row.cells[from]), printed(&row.cells[to])]
    );
    let table = ew_reports::table::Table::from_rowset(&q, &rows, "wire_list", "kind:wire_list", None);
    assert_eq!(table.rows[at].cells[size].text(), "14 AWG");
    assert_eq!(
        ew_reports::csv::row_texts(&q, &rows, at)[size],
        "14 AWG",
        "the `ew` CSV"
    );
    let key = |c: &Cell| ew_reports::arrange::cell_key(&q, c);
    let mm2 = |n: i64| Cell::Qty(ew_units::Dec3(n), QtyUnit::None);
    assert!(key(&mm2(1500)) < key(&row.cells[size]) && key(&row.cells[size]) < key(&mm2(2500)));
}
