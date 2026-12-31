// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a list that keeps a device set Not fitted prints of it (doc 03 §4.2), on the sample: "not fitted" where its part
//! or its state goes, whether the device itself is set or what holds it, and no part of it among those that are there.

use crate::names_in_lists::{Records, device, model, printed, record, sample};

use ew_derive::Q;
use ew_reports::Registry;
use ew_reports::render::RenderOptions;
use ew_schema::ReportBlock;
use serde_json::json;

/// Per list the device set Not fitted, the column that says it, the words and how many rows say them.
const CASES: [(&str, &str, &str, &str, usize); 38] = [
    // Its wires stay in the list and are not made: of a terminal strip the bridges too, and a core of a fitted cable is
    // left unconnected.
    ("wire_list", "-101F1", "length", "not laid", 4),
    ("wire_list", "-101F1", "length_source", "+CAB-101F1 not fitted", 4),
    ("wire_list", "-X1021", "length", "not fitted", 2),
    ("wire_list", "-103M1", "length", "not connected", 5),
    (
        "terminal_diagram",
        "-101F1",
        "side1",
        "+CAB-101F1:3 (not laid)",
        1,
    ),
    ("cable_overview_diagrams", "-103M1", "length", "not connected", 5),
    ("plc_card_list", "-104A1-A2", "not_fitted", "8", 1),
    ("device_list", "-101F1", "parts", "not fitted", 1),
    ("structure_overview", "-101F1", "part", "not fitted", 1),
    ("cable_overview_diagrams", "-103W1", "part", "not fitted", 1),
    // A sensor plugged in, whose row stands for its cable.
    ("cable_overview_diagrams", "-201B3", "part", "not fitted", 1),
    ("bus_cable_list", "-105W1", "part", "not fitted", 1),
    // A bus line whose cable is not fitted has no plugs: its ends are its ports alone, its ports lose the
    // termination of their plugs, and the overview says of the cable what the cable list does.
    ("bus_cable_list", "-105W1", "from", "+CAB-104A1:DP", 1),
    ("bus_cable_list", "-105W1", "to", "+CAB-201K1:DP", 1),
    ("bus_overview", "-105W1", "termination", "", 2),
    ("bus_overview", "-105W1", "length", "not fitted", 1),
    // A station keeps its row, which says it after the tag, and has no termination, its plug's neither.
    ("bus_overview", "-201K1", "station", "+CAB-201K1 (not fitted)", 1),
    ("bus_overview", "-104A1", "termination", "", 1),
    ("network_address_list", "-201K1", "device_type", "not fitted", 1),
    ("part_data", "-101F1", "part_number", "not fitted", 1),
    ("assembly_list", "-X1031:U", "note", "not fitted", 1),
    // One terminal of a strip, and the strip with its five.
    ("terminal_diagram", "-X1031:U", "state", "not fitted", 1),
    ("terminal_diagram", "-X1031", "state", "not fitted", 5),
    ("terminal_overview", "-X1031", "parts", "not fitted", 1),
    ("terminal_overview", "-X1031", "other", "5", 1),
    // The one terminal of its part.
    (
        "enclosure_legend",
        "-X1011:N",
        "part_number",
        "EW-GEN-TRM-1, EW-GEN-TRM-2",
        1,
    ),
    (
        "enclosure_legend",
        "-X1011:N",
        "description",
        "Terminal strip, 4 terminals",
        1,
    ),
    // A valve, and the terminal that holds it with three more.
    (
        "valve_terminal_config",
        "-201K1-Q1",
        "valve_part",
        "not fitted",
        1,
    ),
    (
        "valve_terminal_config",
        "-201K1",
        "occupancy",
        "valve, not fitted",
        4,
    ),
    (
        "valve_terminal_config",
        "-201K1-K1",
        "module_part",
        "not fitted",
        1,
    ),
    ("actuator_list", "-201M1", "part", "not fitted", 1),
    ("air_consumption", "-201X1", "part", "not fitted", 1),
    // A PLC module, a valve terminal with its input module, and a single valve on a fitted terminal.
    ("plc_overview", "-104A1-A2", "state", "not fitted", 8),
    ("io_list", "-104A1-A2", "state", "not fitted", 8),
    ("plc_overview", "-201K1", "state", "not fitted", 16),
    ("io_list", "-201K1", "state", "not fitted", 16),
    ("plc_overview", "-201K1-Q1", "state", "not fitted", 1),
    ("io_list", "-201K1-Q1", "state", "not fitted", 1),
];

#[test]
fn a_list_that_keeps_a_device_not_fitted_says_so() {
    let mut wrong = Vec::new();
    for (kind, tag, column, says, rows) in CASES {
        let mut records = sample();
        let id = device(&model(&records), tag);
        let mut count = |state: &str| {
            record(&mut records, &id)["state"] = json!(state);
            let m = model(&records);
            let q = Q::new(&m);
            let block: ReportBlock = serde_json::from_value(json!({"id": ew_ids::Uuid::from_u128(0x50),
                "source": {"kind": kind}, "form": ew_ids::Uuid::from_u128(0x51), "manual": {"include": [id]}}))
            .expect("a block");
            let set = (Registry::builtin().by_name(kind).expect("a list")).rows(&q, &block);
            (printed(&q, &set, &RenderOptions::default()).into_iter())
                .flat_map(|(_, cells)| cells)
                .filter(|(c, text)| c == column && text == says)
                .count()
        };
        // A row of another device may say the same: what counts is what the state adds.
        let used = count("used");
        for (state, want) in [("reserved", 0), ("not_fitted", rows)] {
            let more = count(state) - used;
            if more != want {
                wrong.push(format!("{kind} of {tag}, {state}: {more} rows say {says:?}"));
            }
        }
    }
    // The head line on wires that are not to be made stands only where there is such a wire.
    for (state, want) in [("used", false), ("not_fitted", true)] {
        let mut records = sample();
        let id = device(&model(&records), "-101F1");
        record(&mut records, &id)["state"] = json!(state);
        let m = model(&records);
        let q = Q::new(&m);
        let notes = ew_reports::kinds::reading_notes(&q, false, &ew_derive::short_names(&q));
        if notes.iter().any(|t| t.english().contains("not laid")) != want {
            wrong.push(format!("the wire list's head, -101F1 {state}: {notes:?}"));
        }
    }
    // A cable set Not fitted prints no "length missing" in either cable list.
    for (kind, tag) in [
        ("cable_overview_diagrams", "-103W1"),
        ("bus_cable_list", "-105W1"),
    ] {
        let mut records = sample();
        let id = device(&model(&records), tag);
        let rec = record(&mut records, &id);
        rec["state"] = json!("not_fitted");
        rec["cable"]["length"] = json!("missing");
        let m = model(&records);
        let q = Q::new(&m);
        let block: ReportBlock = serde_json::from_value(json!({"id": ew_ids::Uuid::from_u128(0x50),
            "source": {"kind": kind}, "form": ew_ids::Uuid::from_u128(0x51)}))
        .expect("a block");
        let set = (Registry::builtin().by_name(kind).expect("a list")).rows(&q, &block);
        let missing = (printed(&q, &set, &RenderOptions::default()).into_iter())
            .flat_map(|(_, cells)| cells)
            .filter(|(c, text)| c == "length" && text == "length missing")
            .count();
        if missing != 0 {
            wrong.push(format!(
                "{kind} of {tag}, not_fitted: {missing} rows say length missing"
            ));
        }
    }
    // A station set Not fitted whose port has its own termination switch (and whose cable is not fitted either)
    // prints no termination in the bus overview.
    for (state, want) in [("used", 1usize), ("reserved", 1), ("not_fitted", 0)] {
        let mut records = sample();
        let cable = device(&model(&records), "-105W1");
        let station = device(&model(&records), "-104A1");
        record(&mut records, &cable)["state"] = json!("not_fitted");
        record(&mut records, &station)["state"] = json!(state);
        for rec in &mut records.1 {
            if rec.get("$k").and_then(|v| v.as_str()) == Some("function")
                && rec.get("device").and_then(|v| v.as_str()) == Some(station.as_str())
                && rec
                    .get("bus_port")
                    .and_then(|b| b.get("bus"))
                    .and_then(|v| v.as_str())
                    == Some("profibus_dp")
            {
                rec["bus_port"]["termination"] = json!("on");
            }
        }
        let m = model(&records);
        let q = Q::new(&m);
        let block: ReportBlock = serde_json::from_value(json!({"id": ew_ids::Uuid::from_u128(0x50),
            "source": {"kind": "bus_overview"}, "form": ew_ids::Uuid::from_u128(0x51)}))
        .expect("a block");
        let set = (Registry::builtin().by_name("bus_overview").expect("bus_overview")).rows(&q, &block);
        let on = (printed(&q, &set, &RenderOptions::default()).into_iter())
            .flat_map(|(_, cells)| cells)
            .filter(|(c, text)| c == "termination" && text == "on")
            .count();
        if on != want {
            wrong.push(format!(
                "bus_overview of -104A1 own termination, {state}: {on} rows say on (want {want})"
            ));
        }
    }
    // Q3-2: A device set Not fitted on a mounting plate adds a reading line to that plate's legend (and not to a
    // surface without one) and names what the rail's Gap row in the assembly list is kept for, in English and Dutch.
    let nl: ew_mltext::LangTag = "nl-NL".parse().unwrap();
    let nl_opts = RenderOptions {
        lang: Some(nl),
        ..RenderOptions::default()
    };
    for (state, want) in [("used", false), ("not_fitted", true)] {
        let mut records = sample();
        let id = device(&model(&records), "-101F1");
        record(&mut records, &id)["state"] = json!(state);
        let m = model(&records);
        let q = Q::new(&m);
        let plate_page = q
            .pages()
            .iter()
            .find(|(_, p)| p.folio.number == 902)
            .map(|(p, _)| p)
            .expect("page 902");
        let door_page = q
            .pages()
            .iter()
            .find(|(_, p)| p.folio.number == 904)
            .map(|(p, _)| p)
            .expect("page 904");
        let legend_block = |page: ew_ids::Id<ew_schema::Page>| -> ReportBlock {
            serde_json::from_value(json!({
                "id": ew_ids::Uuid::from_u128(0x52),
                "source": {"kind": "enclosure_legend"},
                "form": ew_ids::Uuid::from_u128(0x51),
                "layout_page": page.as_uuid(),
            }))
            .expect("legend block")
        };
        let legend_def = Registry::builtin().by_name("enclosure_legend").expect("legend");
        let plate_set = legend_def.rows(&q, &legend_block(plate_page));
        let door_set = legend_def.rows(&q, &legend_block(door_page));
        let has_line = |set: &ew_reports::RowSet, opts: &RenderOptions, needle: &str| {
            printed(&q, set, opts)
                .into_iter()
                .flat_map(|(_, cells)| cells)
                .any(|(_, text)| text.contains(needle))
        };
        if has_line(&plate_set, &RenderOptions::default(), "dashed device") != want {
            wrong.push(format!(
                "plate legend EN head line for -101F1 {state}: want {want}"
            ));
        }
        if has_line(&plate_set, &nl_opts, "gestreept apparaat") != want {
            wrong.push(format!(
                "plate legend NL head line for -101F1 {state}: want {want}"
            ));
        }
        if has_line(&door_set, &RenderOptions::default(), "dashed device") {
            wrong.push(format!(
                "door legend must not have not-fitted head line when only plate device -101F1 is {state}"
            ));
        }
        let assembly_block: ReportBlock = serde_json::from_value(json!({
            "id": ew_ids::Uuid::from_u128(0x53),
            "source": {"kind": "assembly_list"},
            "form": ew_ids::Uuid::from_u128(0x51),
        }))
        .expect("assembly block");
        let assembly_set = Registry::builtin()
            .by_name("assembly_list")
            .expect("assembly_list")
            .rows(&q, &assembly_block);
        if has_line(
            &assembly_set,
            &RenderOptions::default(),
            "kept for +CAB-101F1 (not fitted)",
        ) != want
        {
            wrong.push(format!(
                "assembly_list EN gap note for -101F1 {state}: want {want}"
            ));
        }
        if has_line(
            &assembly_set,
            &nl_opts,
            "vrijgehouden voor +CAB-101F1 (niet geplaatst)",
        ) != want
        {
            wrong.push(format!(
                "assembly_list NL gap note for -101F1 {state}: want {want}"
            ));
        }
    }
    // Q3-6: A fitted terminal whose wires on every side are not laid (because the devices at the far ends are not
    // fitted) is "unused" (NL "ongebruikt"), not "used", in both the terminal diagram and the terminal overview.
    {
        let mut records = sample();
        let m0 = model(&records);
        let q1 = device(&m0, "-102Q1");
        let w1 = device(&m0, "-103W1");
        let x1031 = device(&m0, "-X1031");
        record(&mut records, &q1)["state"] = json!("not_fitted");
        record(&mut records, &w1)["state"] = json!("not_fitted");
        let m = model(&records);
        let q = Q::new(&m);
        let block = |kind: &str| -> ReportBlock {
            serde_json::from_value(json!({
                "id": ew_ids::Uuid::from_u128(0x54),
                "source": {"kind": kind},
                "form": ew_ids::Uuid::from_u128(0x51),
                "manual": {"include": [x1031]},
            }))
            .expect("block")
        };
        let diag = Registry::builtin()
            .by_name("terminal_diagram")
            .expect("terminal_diagram")
            .rows(&q, &block("terminal_diagram"));
        let states: Vec<(String, String)> = printed(&q, &diag, &RenderOptions::default())
            .into_iter()
            .map(|(_, cells)| {
                let get = |k: &str| {
                    cells
                        .iter()
                        .find(|(c, _)| c == k)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default()
                };
                (get("terminal"), get("state"))
            })
            .collect();
        for term in ["U", "V", "W"] {
            if !states.iter().any(|(t, s)| t == term && s == "unused") {
                wrong.push(format!(
                    "terminal_diagram -X1031:{term} should be unused: {states:?}"
                ));
            }
        }
        if !states.iter().any(|(t, s)| t == "PE" && s == "used") {
            wrong.push(format!(
                "terminal_diagram -X1031:PE (laid side 1) should stay used: {states:?}"
            ));
        }
        let overview = Registry::builtin()
            .by_name("terminal_overview")
            .expect("terminal_overview")
            .rows(&q, &block("terminal_overview"));
        let ov_cells = printed(&q, &overview, &RenderOptions::default());
        let ov_used = ov_cells
            .iter()
            .flat_map(|(_, c)| c)
            .find(|(k, _)| k == "used")
            .map(|(_, v)| v.as_str());
        if ov_used != Some("2") {
            wrong.push(format!(
                "terminal_overview -X1031 used should be 2 (PE and SH), got {ov_used:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The gaps of a rail beside a device not fitted: one of another device that stands in the middle of the kept space
/// leaves a gap on each side, each a row of its own, and a device without a width, whose square on the page is a
/// placeholder, gives no measure.
#[test]
fn a_gap_is_kept_for_a_device_not_fitted_by_its_width() {
    let gaps = |change: &dyn Fn(&mut Records, &str)| {
        let mut records = sample();
        let id = device(&model(&records), "-101F1");
        record(&mut records, &id)["state"] = json!("not_fitted");
        change(&mut records, &id);
        let m = model(&records);
        let q = Q::new(&m);
        let block: ReportBlock = serde_json::from_value(json!({
            "id": ew_ids::Uuid::from_u128(0x55),
            "source": {"kind": "assembly_list"},
            "form": ew_ids::Uuid::from_u128(0x51),
        }))
        .expect("assembly block");
        let set = (Registry::builtin()
            .by_name("assembly_list")
            .expect("assembly_list"))
        .rows(&q, &block);
        let ids: std::collections::BTreeSet<String> =
            set.rows.iter().map(|r| format!("{:?}", r.id)).collect();
        assert_eq!(ids.len(), set.rows.len(), "every row has an ID of its own");
        printed(&q, &set, &RenderOptions::default())
            .into_iter()
            .flat_map(|(_, cells)| cells)
            .filter(|(_, text)| text.contains("kept for +CAB-101F1"))
            .count()
    };
    let placed = |records: &[serde_json::Value], device: &str| {
        (records.iter())
            .position(|r| r["$k"] == "placement" && r["device"] == device)
            .expect("its placement")
    };
    assert_eq!(gaps(&|_, _| ()), 1);
    let between = |records: &mut Records, id: &str| {
        let other = device(&model(records), "-102F1");
        let (kept, fitted) = (placed(&records.1, id), placed(&records.1, &other));
        records.1[fitted]["carrier"] = records.1[kept]["carrier"].clone();
        records.1[fitted]["pose"] = records.1[kept]["pose"].clone();
    };
    assert_eq!(gaps(&between), 2);
    let without_width = |records: &mut Records, id: &str| {
        record(records, id)["parts"] = json!([]);
        let kept = placed(&records.1, id);
        records.1[kept].as_object_mut().expect("a record").remove("part");
    };
    assert_eq!(gaps(&without_width), 0);
}
