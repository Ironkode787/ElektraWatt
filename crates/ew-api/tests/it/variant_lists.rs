// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a part use prints (doc 07 §2.5 "Variants"): a device that names a variant of its part prints the variant's own
//! number wherever a text names the part it uses, and in Dutch the variant's name and the station's part in Dutch.

use crate::common;
use crate::valve_count;

use ew_api::Session;
use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::output::{RowExport, row_export};
use ew_api::plc_exchange::{ApcVersion, PlcFormat, PlcOptions};
use ew_api::sql::Profile;
use ew_api::window::{FindField, FindQuery};
use ew_ids::{Id, Uuid};
use ew_schema::Device;
use serde_json::{Value, json};

/// Gives the device `tag` the variant `key` of its part, made where the part has none, named `name`, its number the
/// part's with `suffix` after it (none: it has no number of its own), with the part's fields `more`; the device and the
/// number the variant prints.
fn give(
    s: &mut Session,
    tag: &str,
    (key, name, suffix): (&str, &str, Option<&str>),
    more: &[(&str, &str)],
) -> (Uuid, String) {
    let device = s.resolve_reference(&format!("tag:{tag}")).expect("the device");
    let copy = s
        .query()
        .devices()
        .get(Id::<Device>::from_uuid(device))
        .and_then(|d| d.own_part().map(|u| u.part.copy.as_uuid()))
        .expect("its part");
    let mut d = s.part_draft(copy).expect("its draft");
    let number = format!("{}{}", d.text("part_number"), suffix.unwrap_or_default());
    let part = s
        .query()
        .parts()
        .get(Id::from_uuid(copy))
        .expect("the part")
        .clone();
    if part.item.variant(key).is_none() {
        assert!(d.add_table_row("variants"));
        let row = part.item.variants.len();
        let mut fields = vec![("key", key), ("name", name)];
        fields.extend(suffix.map(|_| ("part_number", number.as_str())));
        for (member, value) in fields {
            s.set_draft_field(&mut d, &format!("variants[{row}].{member}"), value)
                .expect("the variant");
        }
        for (field, value) in more {
            s.set_draft_field(&mut d, field, value).expect("the field");
        }
        let plan = s.part_edit_plan(&d).expect("the part with its variant");
        let preview = s.preview(&plan.command).expect("its preview");
        s.commit(preview).expect("corrected");
    }
    let mut uses = serde_json::to_value(
        &s.query()
            .devices()
            .get(Id::<Device>::from_uuid(device))
            .expect("the device")
            .parts,
    )
    .expect("its uses");
    uses[0]["part"]["variant"] = json!(key);
    common::run_cmd(
        s,
        "fields.set",
        json!({"kind": "device", "targets": [device.to_string()], "path": "parts", "value": uses}),
    );
    (device, number)
}

/// The CSV of the report kind `kind` over the whole project.
fn list(s: &Session, kind: &str) -> String {
    row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None)
        .unwrap_or_else(|e| panic!("{kind}: {e}"))
        .csv
}

/// The part document `doc` with the variant `bu` of the number `<number>-BU`: a part to place, which is not the
/// person's to edit once placed.
fn with_blue(mut doc: Value) -> Value {
    let number = format!("{}-BU", doc["part_number"].as_str().expect("its number"));
    doc["variants"] = json!([{"key": "bu", "name": {"en": "Blue"}, "part_number": number}]);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    doc
}

/// A multipin terminal and one of the person's own made in 4 to 16 positions, drawn on a fluid page of their own.
fn terminals(s: &mut Session) -> (Uuid, Uuid) {
    common::run_cmd(s, "page.create", json!({"kind": "fluid", "number": 990}));
    let page = s.page_tables("990").expect("the fluid page").page;
    let devices =
        |s: &Session| -> Vec<Uuid> { s.query().devices().iter().map(|(id, _)| id.as_uuid()).collect() };
    let before = devices(s);
    let part = common::library_part(s, "EW-GEN-VTP-1");
    let key = "ew.gen.blackbox";
    let copies: Vec<Value> = (s.starter_embed_part(part, key).expect("closure"))
        .map_or_else(Vec::new, |e| e.copies)
        .into_iter()
        .map(|c| {
            if c["id"] == json!(part.to_string()) {
                with_blue(c)
            } else {
                c
            }
        })
        .collect();
    let symbol = s.starter_symbol_copy(key).expect("the black box");
    let positions = s.part_positions(part).expect("its positions");
    let (pos, area) = s
        .slot_box(page, (60_000_000, 60_000_000), positions)
        .expect("a box");
    common::run_cmd(
        s,
        "box.black",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [pos.0, pos.1], "box": area,
            "target": {"from_part": {"part": part.to_string(), "template": 0, "letter": "K"}}, "copies": copies}),
    );
    let multipin = devices(s)
        .into_iter()
        .find(|d| !before.contains(d))
        .expect("the multipin terminal");
    let (_, doc) = valve_count::own_terminal(s, "OWN-VT", Some((4, 16)), 4);
    let ranged = valve_count::place_on(s, page, &with_blue(doc), Some(4), (60_000_000, 150_000_000), None)
        .expect("placed");
    (multipin, ranged)
}

#[test]
fn every_place_prints_the_variant_a_device_names() {
    let mut s = common::colleague_sample();
    let blue = ("bu", "Blue", Some("-BU"));
    let (_, card) = give(&mut s, "-104A1-A1", blue, &[]);
    let (_, terminal) = give(&mut s, "-201K1", blue, &[]);
    let (cylinder_device, cylinder) = give(&mut s, "-201M1", blue, &[]);
    let (_, supply) = give(&mut s, "-201X1", blue, &[]);
    let (_, sensor) = give(&mut s, "-201B1", blue, &[]);
    let (_, placed) = give(&mut s, "-102F1", blue, &[]);
    let (station, cpu) = give(&mut s, "-104A1", blue, &[]);
    let (_, valve) = give(&mut s, "-201K1-Q1", blue, &[]);
    give(&mut s, "-201K1-Q2", ("bk", "Black", None), &[]);
    let (multipin, ranged) = terminals(&mut s);
    let tag_of = |s: &Session, d: Uuid| s.rack_view(d).expect("its view").tag;
    let (multipin_tag, ranged_tag) = (tag_of(&s, multipin), tag_of(&s, ranged));
    let (_, plug) = give(&mut s, &multipin_tag, blue, &[]);
    let (_, range) = give(&mut s, &ranged_tag, blue, &[]);

    let valves = s.resolve_reference("tag:-201K1").expect("the valve terminal");
    let positions = s.rack_view(valves).expect("its rack").cells;
    let report = s.check(&PRE_DELIVERY, CheckMode::Release);
    let sql = s
        .sql_projection(Some(&report))
        .expect("the projection")
        .reader(Profile::EW_SQL)
        .unwrap()
        .query("SELECT DISTINCT part_number FROM api_v1_plc_channel WHERE module = '-104A1-A1'")
        .unwrap();
    let exchange = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &PlcOptions::default())
        .expect("the export");
    let exchange = String::from_utf8(exchange.bytes).expect("AML is UTF-8");
    let actuators = s.navigator_table(ew_api::output::NavKind::Actuators);
    let actuators: Vec<String> = (actuators.nodes.iter())
        .flat_map(|n| n.cells.iter().map(ToString::to_string))
        .collect();
    let found = s.find(&FindQuery {
        text: cylinder.clone(),
        fields: vec![FindField::PartNumber],
        ..FindQuery::default()
    });
    let found: Vec<&str> = found.hits.iter().map(|h| h.before.as_str()).collect();
    let in_menu = s.device_copy_numbered(cylinder_device, &cylinder);
    let count = valve_count::run(
        &mut s,
        "valve_terminal.set_count",
        json!({"terminal": ranged.to_string(), "count": 20}),
    )
    .expect_err("a count outside the range");
    // Rails of another profile: EW-LAY-010 names each part that no longer fits.
    let rails: Vec<String> = (s.query().table::<ew_schema::Carrier>().iter())
        .filter(|(_, c)| c.kind == ew_schema::CarrierKind::Rail)
        .map(|(id, _)| id.to_string())
        .collect();
    for rail in rails {
        common::run_cmd(
            &mut s,
            "layout.carrier.edit",
            json!({"carrier": rail, "part": null, "params": {"rail": {"profile": "ts15"}}}),
        );
    }
    let checked = ew_checks::run(&s.query(), &ew_checks::FULL, ew_checks::CheckMode::Online);
    let carriers: Vec<String> = (checked.findings.iter())
        .filter(|f| f.rule == "EW-LAY-010")
        .map(ew_checks::Finding::message)
        .collect();

    let io_list = list(&s, "io_list");
    let air = list(&s, "air_consumption");
    let printed: Vec<(&str, String, &str)> = vec![
        ("I/O list", io_list, &card),
        ("PLC overview", list(&s, "plc_overview"), &card),
        (
            "valve terminal list",
            list(&s, "valve_terminal_config"),
            &terminal,
        ),
        ("actuator list", list(&s, "actuator_list"), &cylinder),
        ("air consumption, the cylinder", air.clone(), &cylinder),
        ("air consumption, the supply", air, &supply),
        ("Actuator table", actuators.join("\n"), &sensor),
        ("enclosure legend", list(&s, "enclosure_legend"), &placed),
        ("SQL view", sql.rows[0][0].text(), &card),
        ("exchange file", exchange, &cpu),
        (
            "station header",
            s.rack_view(station).expect("its rack").part_number,
            &cpu,
        ),
        (
            "multipin header",
            s.rack_view(multipin).expect("its view").part_number,
            &plug,
        ),
        ("position", positions[0].at.part_number.clone(), &valve),
        ("Find", found.join("\n"), &cylinder),
        ("the count's refusal", count, &range),
        ("EW-LAY-010", carriers.join("\n"), &placed),
    ];
    for (place, text, number) in &printed {
        assert!(text.contains(number), "{place} prints {number}: {text}");
    }
    assert!(
        printed[9].1.contains(&format!("OrderNumber:{card}<")),
        "the exchange file's card"
    );
    assert!(
        in_menu.is_some(),
        "the Parts panel's row of {cylinder} is this device's part"
    );
    // A variant without a number: the part's own, described by the part's words and the variant's name.
    let unnumbered = &positions[1].at.part;
    assert!(unnumbered.ends_with(", Black"), "{unnumbered}");
}

/// In a project whose pages print Dutch, the Variant row of Properties names the variant in Dutch ("Blauw ·
/// EW-GEN-TRM-1-BU") and offers it so, and the rack editor describes the station's part in Dutch, as the lists do.
#[test]
fn a_dutch_project_names_a_variant_and_a_racks_part_in_dutch() {
    let mut s = common::sample();
    common::run_cmd(
        &mut s,
        "project.settings.set",
        json!({ "member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"} }),
    );
    let terminal = s.resolve_reference("tag:-X1011:N").expect("the blue terminal");
    let sheet = s.property_sheet(&[terminal]);
    let row = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .find(|r| r.key.ends_with("derived.variant"))
        .expect("the Variant row");
    let ew_api::output::RowValue::One { text, .. } = &row.value else {
        panic!("one value: {:?}", row.value)
    };
    assert_eq!(text, "Blauw \u{b7} EW-GEN-TRM-1-BU");
    let station = s.resolve_reference("tag:-104A1").expect("the CPU");
    let view = s.rack_view(station).expect("its rack");
    let q = s.query();
    let part = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == view.part_number)
        .map(|(_, c)| c.item.description.clone())
        .expect("its part");
    let in_lang = |tag: &str| ew_derive::text_in(&part, Some(&tag.parse().expect("a tag"))).to_owned();
    let dutch = in_lang("nl-NL");
    assert_ne!(dutch, in_lang("en-GB"), "a Dutch text of its own");
    assert_eq!(view.part_description, dutch);
}
