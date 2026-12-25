// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a part use prints, in every list (doc 07 §2.5 "Variants"): a device that names a variant of its part prints the
//! variant's own number in the I/O list, the PLC overview, the valve terminal list, the enclosure legend, the SQL
//! view's PLC channels and the PLC exchange file, each read through `ew_derive::printed_part`.

use crate::common;

use ew_api::Session;
use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::output::{RowExport, row_export};
use ew_api::sql::Profile;
use ew_ids::Id;
use ew_schema::Device;
use serde_json::json;

/// The sample, its parts a colleague's, with the part of the device `tag` given a variant `bu` of the number
/// `<number>-BU`, which the device takes; and that number.
fn with_variant(tag: &str) -> (Session, String) {
    let mut s = common::colleague_sample();
    let device = s.resolve_reference(&format!("tag:{tag}")).expect("the device");
    let copy = s
        .query()
        .devices()
        .get(Id::<Device>::from_uuid(device))
        .and_then(|d| d.parts.first().map(|u| u.part.copy.as_uuid()))
        .expect("its part");
    let mut d = s.part_draft(copy).expect("its draft");
    let number = format!("{}-BU", d.text("part_number"));
    assert!(d.add_table_row("variants"));
    s.set_draft_field(&mut d, "variants[0].key", "bu").expect("a key");
    s.set_draft_field(&mut d, "variants[0].name", "Blue")
        .expect("a name");
    s.set_draft_field(&mut d, "variants[0].part_number", &number)
        .expect("its number");
    let plan = s.part_edit_plan(&d).expect("the part with its variant");
    let preview = s.preview(&plan.command).expect("its preview");
    s.commit(preview).expect("corrected");
    let mut uses = serde_json::to_value(
        &s.query()
            .devices()
            .get(Id::<Device>::from_uuid(device))
            .expect("the device")
            .parts,
    )
    .expect("its uses");
    uses[0]["part"]["variant"] = json!("bu");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [device.to_string()], "path": "parts", "value": uses}),
    );
    (s, number)
}

/// The CSV of the report kind `kind` over the whole project.
fn list(s: &Session, kind: &str) -> String {
    row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None)
        .unwrap_or_else(|e| panic!("{kind}: {e}"))
        .csv
}

#[test]
fn the_io_list_and_the_plc_overview_print_a_cards_variant() {
    let (s, number) = with_variant("-104A1-A1");
    for kind in ["io_list", "plc_overview"] {
        assert!(list(&s, kind).contains(&number), "{kind} prints {number}");
    }
}

#[test]
fn the_valve_terminal_list_prints_a_valve_terminals_variant() {
    let (s, number) = with_variant("-201K1");
    assert!(list(&s, "valve_terminal_config").contains(&number));
}

/// Air consumption prints a cylinder's and an air supply's variant, as the Actuator list prints the cylinder's; and the
/// Actuator table a sensor's.
#[test]
fn the_air_consumption_and_the_actuator_table_print_a_fluid_devices_variant() {
    let (s, cylinder) = with_variant("-201M1");
    for kind in ["actuator_list", "air_consumption"] {
        assert!(list(&s, kind).contains(&cylinder), "{kind} prints {cylinder}");
    }
    let (s, supply) = with_variant("-201X1");
    let air = list(&s, "air_consumption");
    assert!(air.contains(&supply), "{air}");
    let (s, sensor) = with_variant("-201B1");
    let table = s.navigator_table(ew_api::output::NavKind::Actuators);
    let shown = |n: &ew_api::output::NavNode| n.cells.iter().any(|c| c.to_string().contains(&sensor));
    assert!(
        table.nodes.iter().any(shown),
        "the Actuator table prints {sensor}"
    );
}

#[test]
fn the_enclosure_legend_prints_a_placed_devices_variant() {
    let (s, number) = with_variant("-102F1");
    let legend = list(&s, "enclosure_legend");
    assert!(legend.contains(&number), "{legend}");
}

#[test]
fn the_sql_views_plc_channels_print_a_cards_variant() {
    let (s, number) = with_variant("-104A1-A1");
    let report = s.check(&PRE_DELIVERY, CheckMode::Release);
    let p = s.sql_projection(Some(&report)).expect("the projection");
    let set = p
        .reader(Profile::EW_SQL)
        .unwrap()
        .query("SELECT DISTINCT part_number FROM api_v1_plc_channel WHERE module = '-104A1-A1'")
        .unwrap();
    assert_eq!(set.rows.len(), 1);
    assert_eq!(set.rows[0][0].text(), number);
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

/// The exchange file names a station by its variant's number, as it names its modules (doc 10 §4.3).
#[test]
fn the_plc_exchange_file_names_a_stations_variant() {
    use ew_api::plc_exchange::{ApcVersion, PlcFormat, PlcOptions};
    let (s, number) = with_variant("-104A1");
    let file = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &PlcOptions::default())
        .expect("the export");
    let text = String::from_utf8(file.bytes).expect("AML is UTF-8");
    assert!(text.contains(&format!("OrderNumber:{number}<")), "{number}");
}
