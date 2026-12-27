// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The PLC exchange on the sample (doc 10 §4): the AML, tag table and PLCopen exports of the CPU station
//! -104A1 with its input module -104A1-A1 and output module -104A1-A2 and of the valve terminal -201K1, with the
//! symbol template `{target.process_tag}` and a process tag on the target of each used channel (set in the set-up,
//! [`exchange`]), the file that comes back with its three-way merge, ownership and the parking list, the drift rule
//! and the instrument list.

use std::collections::BTreeSet;

use crate::common;

use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::import::Said;
use ew_api::plc_exchange::{ApcVersion, PlcFormat, PlcImport, PlcOptions};
use ew_api::{AnyCommand, Origin, Session};
use ew_caex::{ExchangeImage, IoType, read_aml};
use ew_derive::{ChannelAddr, ChannelAddresses, PlcRows, Q};
use ew_ids::Id;
use ew_import_catalog::SourceFormat;
use ew_import_catalog::sheet::read_rows;
use ew_interop_api::Limits;
use ew_plc::{Choice, State};
use ew_schema::{Channel, ChannelState, Device, ExchangeDirection, ForeignId, PlcConfigProject};
use serde_json::{Value, json};

/// The station, the target of each used channel of the sample with the process tag and the function text the set-up
/// gives it: the four valves of -201K1 on Q0.0 … Q0.6 and the sensors plugged into its input module on I0.0 and I0.1;
/// the sensors on I1.1, I1.4 and I1.6 and the two lamps on Q1.1 and Q1.2 of -104A1.
const TARGETS: [(&str, &str, &str, &str); 11] = [
    ("-201K1", "-201K1-Q1", "CL-V-01", "Clamp close"),
    ("-201K1", "-201K1-Q2", "CL-V-02", "Clamp open"),
    ("-201K1", "-201K1-Q3", "CL-V-03", "Lift up"),
    ("-201K1", "-201K1-Q4", "CL-V-04", "Lift down"),
    ("-201K1", "-201B3", "CL-B-03", "Pusher back"),
    ("-201K1", "-201B4", "CL-B-04", "Pusher out"),
    ("-104A1", "-104B1", "CV-B-01", "Part present"),
    ("-104A1", "-201B1", "CL-B-01", "Clamp open"),
    ("-104A1", "-201B2", "CL-B-02", "Clamp closed"),
    ("-104A1", "-104E1", "CV-E-01", "Running"),
    ("-104A1", "-104E2", "CV-E-02", "Fault"),
];

/// The symbol the template makes of a process tag (doc 10 §3.4: an IEC identifier).
fn symbol(process_tag: &str) -> String {
    process_tag.replace('-', "_")
}

/// The symbols of the used channels of the stations `of` (doc 10 §9.2).
fn symbols(of: &[&str]) -> BTreeSet<String> {
    TARGETS
        .iter()
        .filter(|(st, _, _, _)| of.iter().any(|o| st.starts_with(o)))
        .map(|(_, _, p, _)| symbol(p))
        .collect()
}

/// The first valve's symbol, `CL_V_01`, on Q0.0 of -201K1.
const FIRST: &str = "CL_V_01";

fn run(s: &mut Session, name: &str, params: Value) {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"));
}

fn refused(s: &mut Session, name: &str, params: Value) -> String {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .expect_err(name)
    .to_string()
}

/// A Bulk command previewed and committed, as a front end commits it.
fn bulk(s: &mut Session, cmd: &dyn ew_api::DynCommand) -> ew_api::Receipt {
    let preview = s.preview(cmd).unwrap_or_else(|e| panic!("{}: {e}", cmd.name()));
    s.commit(preview)
        .unwrap_or_else(|e| panic!("{}: {e}", cmd.name()))
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(tag)
            .unwrap_or_else(|e| panic!("{tag}: {e}", e = e.english())),
    )
}

fn cfg(q: &Q) -> Id<PlcConfigProject> {
    q.table::<PlcConfigProject>().iter().next().expect("PLC1").0
}

/// The sample with the symbol template `{target.process_tag}` and the process tags and function texts of
/// [`TARGETS`].
fn exchange() -> Session {
    let mut s = common::sample();
    let c = cfg(&s.query());
    run(
        &mut s,
        "fields.set",
        json!({
            "kind": "plc_config_project",
            "targets": [c.to_string()],
            "path": "symbols",
            "value": {"template": "{target.process_tag}"},
        }),
    );
    for (_, tag, process_tag, text) in TARGETS {
        let target = device(&s, tag);
        for (path, value) in [
            ("process_tag", json!(process_tag)),
            ("function_text", json!(text)),
        ] {
            run(
                &mut s,
                "fields.set",
                json!({"kind": "device", "targets": [target.to_string()], "path": path, "value": value}),
            );
        }
    }
    s
}

/// The export of `format`, recorded in the project as the CLI records it.
fn export(s: &mut Session, format: PlcFormat) -> Vec<u8> {
    let e = s.plc_export(format, &PlcOptions::default()).expect("the export");
    if let Some(record) = &e.record {
        s.execute(record).expect("the export is recorded");
    }
    e.bytes
}

fn aml(s: &mut Session) -> String {
    String::from_utf8(export(s, PlcFormat::Aml(ApcVersion::V1_4_0))).expect("AML is UTF-8")
}

fn import(s: &Session, bytes: &[u8]) -> PlcImport {
    s.plc_import("plc.aml", bytes, &PlcOptions::default())
        .expect("the file is read")
}

fn image(text: &str) -> ExchangeImage {
    read_aml(text.as_bytes(), &Limits::default()).expect("the export is read back")
}

/// The channel whose determined symbol is `symbol`.
fn channel_of(s: &Session, symbol: &str) -> Id<Channel> {
    let q = s.query();
    ["-201K1", "-104A1"]
        .into_iter()
        .find_map(|station| {
            q.get::<PlcRows>(device(s, station))
                .iter()
                .find(|r| r.text.symbol.as_deref() == Some(symbol))
                .map(|r| r.channel)
        })
        .unwrap_or_else(|| panic!("no channel with the symbol {symbol}"))
}

fn printed(q: &Q, module: Id<Device>) -> Vec<String> {
    q.get::<ChannelAddresses>(module)
        .iter()
        .map(|e| match &e.address {
            ChannelAddr::At { text, .. } => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

fn findings(s: &Session, rule: &str) -> Vec<ew_api::checks::Finding> {
    s.check(&PRE_DELIVERY, CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.rule == rule)
        .collect()
}

/// FR-PLC-029, FR-PLC-056, FR-EXP-009: the AML export of station -104A1 is AR APC 1.4.0 on CAEX 2.15 with its
/// input module on I1 and its output module on Q1, 16 channels and the five tags linked to their channels; it
/// carries the project's own IDs and IEC designations and no person field; the same model gives the same bytes; 1.2.0
/// differs in its version.
#[test]
fn the_aml_export_of_a_station_is_ar_apc_on_caex_2_15() {
    let s = exchange();
    let station = device(&s, "-104A1");
    let options = PlcOptions {
        stations: vec!["-104A1".to_owned()],
        ..PlcOptions::default()
    };
    let export = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &options)
        .expect("the export");
    let text = String::from_utf8(export.bytes.clone()).unwrap();
    assert!(text.contains("SchemaVersion=\"2.15\""));
    assert!(text.contains("AutomationMLVersion=\"2.0\""));
    assert!(text.contains("<Document DocumentIdentifier=\"AR APC\" Version=\"1.4.0\"/>"));

    let image = image(&text);
    assert_eq!(image.project.name, "PLC1");
    assert_eq!(image.stations.len(), 1);
    let st = &image.stations[0];
    assert_eq!(st.id, station.to_string(), "the station's ID is its device's");
    assert_eq!(st.iec.designation.as_deref(), Some("-104A1"));
    assert_eq!(st.iec.location.as_deref(), Some("+CAB"));
    // Per module: its name, its position, its address ranges (start, bits, direction) and its channel count.
    type Module<'a> = (&'a str, u32, Vec<(u32, u32, IoType)>, usize);
    let items: Vec<Module> = st
        .items
        .iter()
        .map(|i| {
            let ranges = i.addresses.iter().map(|a| (a.start, a.bits, a.io)).collect();
            (i.name.as_str(), i.position, ranges, i.channels.len())
        })
        .collect();
    assert_eq!(
        items,
        [
            ("-104A1-A1", 1, vec![(1, 8, IoType::Input)], 8),
            ("-104A1-A2", 2, vec![(1, 8, IoType::Output)], 8),
        ]
    );
    assert_eq!(st.items[0].channels[1].name, "Channel_DI_1");
    let names: BTreeSet<String> = image.tags.iter().map(|t| t.name.clone()).collect();
    assert_eq!(names, symbols(&["-104"]));
    let ids: BTreeSet<&str> = st
        .items
        .iter()
        .flat_map(|i| &i.channels)
        .map(|c| c.id.as_str())
        .collect();
    for tag in &image.tags {
        assert!(
            tag.channel.as_deref().is_some_and(|c| ids.contains(c)),
            "{} is linked to a channel of the station",
            tag.name
        );
    }
    let sensor = image.tags.iter().find(|t| t.name == "CV_B_01").unwrap();
    assert_eq!(sensor.address.as_deref(), Some("1.1"));
    assert_eq!(sensor.io, Some(IoType::Input));
    assert_eq!(export.counts, [1, 2, 16, 5]);

    // no person field: none of the project's party texts is in the file
    let parties = serde_json::to_value(&s.query().project().parties).unwrap();
    let mut texts = Vec::new();
    let mut stack = vec![&parties];
    while let Some(v) = stack.pop() {
        match v {
            Value::String(t) if t.chars().count() > 3 => texts.push(t.clone()),
            Value::Array(a) => stack.extend(a),
            Value::Object(o) => stack.extend(o.values()),
            _ => {}
        }
    }
    assert!(!texts.is_empty(), "the sample names its parties");
    for t in texts {
        assert!(!text.contains(&t), "the file holds the party text `{t}`");
    }

    let again = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &options)
        .expect("the export");
    assert_eq!(again.bytes, export.bytes, "the same model gives the same bytes");
    let older = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_2_0), &options)
        .expect("the export");
    assert_eq!(
        String::from_utf8(older.bytes).unwrap(),
        text.replace("Version=\"1.4.0\"", "Version=\"1.2.0\"")
    );
}

/// FR-PLC-036, FR-PLC-037: the tag table has exactly the ten columns and one row per used channel with its
/// symbol and its TIA address; the PLCopen list has the same eleven variables with IEC addresses.
#[test]
fn the_tag_table_and_the_gvl_hold_the_used_channels() {
    let mut s = exchange();
    let table = s
        .plc_export(PlcFormat::TiaXlsx, &PlcOptions::default())
        .expect("the tag table");
    assert!(
        table.warnings.iter().any(|w| w
            .english()
            .contains("The start addresses of the modules have not been imported from the PLC software yet")),
        "{:?}",
        table.warnings
    );
    let rows = tag_sheet(&table.bytes);
    assert_eq!(rows[0][..10], ew_plc::tia::COLUMNS.map(str::to_owned));
    let names: BTreeSet<String> = rows[1..].iter().map(|r| r[0].clone()).collect();
    let all = symbols(&["-"]);
    assert_eq!(names, all);
    let row = rows.iter().find(|r| r[0] == FIRST).unwrap();
    assert_eq!(row[1], "EW_IO");
    assert_eq!(row[3], "%Q0.0");
    assert_eq!(row[4], "Clamp close", "the comment is the function text");
    assert_eq!(row[5..8], ["True", "True", "True"].map(str::to_owned));
    assert_eq!(row[10], channel_of(&s, FIRST).to_string(), "the hidden ID column");

    let gvl = String::from_utf8(export(&mut s, PlcFormat::Plcopen)).unwrap();
    assert!(gvl.contains("<project xmlns=\"http://www.plcopen.org/xml/tc6_0201\">"));
    assert!(gvl.contains("<globalVars name=\"IO_ElektraWatt\">"));
    assert_eq!(gvl.matches("<variable ").count(), all.len());
    for symbol in &all {
        assert!(gvl.contains(&format!("<variable name=\"{symbol}\"")), "{symbol}");
    }
    assert!(gvl.contains("<variable name=\"CL_V_01\" address=\"%QX0.0\">"));
    assert!(gvl.contains("<variable name=\"CV_B_01\" address=\"%IX1.1\">"));
    assert!(
        gvl.contains(">Clamp close · "),
        "the documentation starts with the function text"
    );
}

/// FR-PLC-047: a manual symbol that is no IEC identifier blocks the AML and PLCopen exports under the strict policy
/// (EW-PLC-005) and not the tag table.
#[test]
fn a_symbol_that_is_no_identifier_blocks_the_export() {
    let mut s = exchange();
    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "CL-V-01"}),
    );
    for format in [PlcFormat::Aml(ApcVersion::V1_4_0), PlcFormat::Plcopen] {
        let e = s.plc_export(format, &PlcOptions::default()).expect_err("blocked");
        assert!(e.said_by_default().contains("EW-PLC-005"), "{e}");
        assert!(e.said_by_default().contains("CL-V-01"), "{e}");
    }
    s.plc_export(PlcFormat::TiaXlsx, &PlcOptions::default())
        .expect("the tag table takes any symbol");
}

/// FR-PLC-032, FR-PLC-033: an unchanged export comes back as an empty diff. A symbol renamed in the PLC software
/// and a function text changed in the project merge without a conflict, as one undoable transaction with its
/// snapshot; the same symbol renamed on both sides is one conflict.
#[test]
fn a_file_that_comes_back_merges_three_ways() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let unchanged = import(&s, exported.as_bytes());
    assert!(unchanged.plan.changes.is_empty(), "{:?}", unchanged.plan.changes);
    assert!(unchanged.plan.parking.is_empty() && unchanged.plan.removed.is_empty());

    // the PLC programmer renames the tag; the engineer gives the valve a function text
    let theirs = exported.replace(FIRST, "CL_V_01A");
    let valve = device(&s, "-201K1-Q1");
    run(
        &mut s,
        "fields.set",
        json!({
            "kind": "device",
            "targets": [valve.to_string()],
            "path": "function_text",
            "value": {"en-GB": "Feed valve"},
        }),
    );
    let channel = channel_of(&s, FIRST);
    let merged = import(&s, theirs.as_bytes());
    let name = merged
        .plan
        .changes
        .iter()
        .find(|c| c.field == "name")
        .expect("the renamed symbol");
    assert_eq!((name.state, name.default), (State::Apply, Choice::Theirs));
    assert_eq!(name.theirs.as_deref(), Some("CL_V_01A"));
    assert!(
        merged.plan.changes.iter().all(|c| c.state != State::Conflict),
        "{:?}",
        merged.plan.changes
    );
    assert!(
        merged
            .plan
            .changes
            .iter()
            .any(|c| c.field.starts_with("comment") && c.state == State::Kept),
        "the project's new function text is kept: {:?}",
        merged.plan.changes
    );

    let receipt = bulk(&mut s, &merged.apply);
    assert!(
        receipt
            .outcome
            .notices
            .iter()
            .any(|n| n.english().contains("CL_V_01A") && n.english().contains("taken from the file")),
        "{:?}",
        receipt.outcome.notices
    );
    let q = s.query();
    let symbol = |q: &Q| {
        q.table::<Channel>()
            .get(channel)
            .unwrap()
            .symbol
            .as_ref()
            .map(ToString::to_string)
    };
    assert_eq!(symbol(&q).as_deref(), Some("CL_V_01A"));
    let stamp = |q: &Q| {
        q.table::<PlcConfigProject>()
            .get(cfg(q))
            .unwrap()
            .exchange
            .clone()
            .unwrap()
    };
    assert_eq!(stamp(&q).direction, ExchangeDirection::Import);
    // the snapshot is the file now: the same file again changes the name no more
    assert!(
        import(&s, theirs.as_bytes())
            .plan
            .changes
            .iter()
            .all(|c| c.field != "name")
    );
    s.undo(&Origin::Gui).expect("the import is one undo step");
    let q = s.query();
    assert_eq!(symbol(&q), None, "the symbol is the template's again");
    assert_eq!(
        stamp(&q).direction,
        ExchangeDirection::Export,
        "and the snapshot the export's"
    );

    // both sides rename the symbol
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "FEED_15"}),
    );
    let both = import(&s, theirs.as_bytes());
    let conflicts: Vec<_> = both
        .plan
        .changes
        .iter()
        .filter(|c| c.state == State::Conflict)
        .collect();
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].field, "name");
    assert_eq!(
        conflicts[0].default,
        Choice::Ours,
        "a shared field keeps the project's value"
    );
    // the choice `theirs` takes the file's name
    let options = PlcOptions {
        resolutions: [(conflicts[0].id.clone(), "theirs".to_owned())].into(),
        ..PlcOptions::default()
    };
    let taken = s
        .plc_import("plc.aml", theirs.as_bytes(), &options)
        .expect("the file is read");
    bulk(&mut s, &taken.apply);
    assert_eq!(symbol(&s.query()).as_deref(), Some("CL_V_01A"));
}

/// An applied change's notice names its field and its state by their keys, which the window renders in its
/// language; the command line reads their English ("symbol", "applied").
#[test]
fn an_exchange_notice_names_its_field_and_state_by_their_keys() {
    let mut s = exchange();
    let theirs = aml(&mut s).replace(FIRST, "CL_V_01A");
    let merged = import(&s, theirs.as_bytes());
    let receipt = bulk(&mut s, &merged.apply);
    let notice = receipt
        .outcome
        .notices
        .iter()
        .find(|n| n.key() == "notice-plc-exchange-change" && n.english().contains("CL_V_01A"))
        .expect("the renamed symbol's notice");
    let key = |arg: &ew_api::TextArg| match arg {
        ew_api::TextArg::Text(t) => t.key(),
        other => panic!("words written as they are: {other}", other = other.english()),
    };
    assert_eq!(key(&notice.args()[1]), "plc-field-tag-name");
    assert_eq!(key(&notice.args()[3]), "plc-import-state-apply");
    assert!(
        notice.english().contains(": symbol "),
        "{notice}",
        notice = notice.english()
    );
}

/// FR-PLC-056: a file whose IDs the PLC software replaced still matches every object by its IEC designation and
/// position; applying it keeps the foreign IDs, by which the next file matches.
#[test]
fn replaced_ids_match_by_designation() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let uuid = regex::Regex::new("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap();
    let foreign = uuid.replace_all(&exported, "tia-$0").into_owned();
    assert_ne!(foreign, exported);
    let back = import(&s, foreign.as_bytes());
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
    assert!(back.plan.parking.is_empty(), "{:?}", back.plan.parking);
    assert_eq!(
        back.plan
            .matched
            .iter()
            .filter(|m| m.object.name() == "module")
            .count(),
        modules_in(&exported),
        "every module of the file"
    );
    bulk(&mut s, &back.apply);
    let q = s.query();
    let kept = q
        .table::<ForeignId>()
        .iter()
        .filter(|(_, f)| f.foreign.starts_with("tia-"))
        .count();
    assert_eq!(
        kept,
        back.plan.matched.len(),
        "every matched object keeps its foreign ID"
    );
}

/// FR-PLC-032: a module of the file without an IEC designation at a position the station has not is parked, never
/// created silently; `create` creates it as an unplaced child of its station, and the next file finds it.
#[test]
fn a_module_the_project_lacks_is_parked_and_created_on_request() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let station = device(&s, "-104A1");
    let first = format!("<InternalElement ID=\"{}\"", device(&s, "-104A1-A1"));
    let module = "<InternalElement ID=\"foreign-module\" Name=\"AI 8xU\">\
        <Attribute Name=\"PositionNumber\"><Value>42</Value></Attribute>\
        <Attribute Name=\"TypeIdentifier\"><Value>OrderNumber:6ES7 531-7KF00-0AB0</Value></Attribute>\
        <SupportedRoleClass RefRoleClassPath=\"AutomationProjectConfigurationRoleClassLib/DeviceItem\"/>\
        </InternalElement>";
    assert!(exported.contains(&first));
    let theirs = exported.replacen(&first, &format!("{module}{first}"), 1);
    let devices = |s: &Session| s.query().devices().len();
    let before = devices(&s);

    let parked = import(&s, theirs.as_bytes());
    assert!(parked.plan.changes.is_empty(), "{:?}", parked.plan.changes);
    assert_eq!(parked.plan.parking.len(), 1);
    let entry = &parked.plan.parking[0];
    assert_eq!(
        (entry.id.as_str(), entry.name.as_str()),
        ("foreign-module", "AI 8xU")
    );
    assert!(entry.creatable && !entry.ambiguous);
    bulk(&mut s, &parked.apply);
    assert_eq!(devices(&s), before, "a parked module is not created");

    let options = PlcOptions {
        resolutions: [("foreign-module".to_owned(), "create".to_owned())].into(),
        ..PlcOptions::default()
    };
    let create = s
        .plc_import("plc.aml", theirs.as_bytes(), &options)
        .expect("the file is read");
    bulk(&mut s, &create.apply);
    let q = s.query();
    assert_eq!(q.devices().len(), before + 1);
    let created = q
        .devices()
        .iter()
        .find(|(_, d)| {
            d.aspects
                .plc_module
                .as_ref()
                .and_then(|m| m.type_ident.as_ref())
                .and_then(|t| t.order_number.as_ref())
                .is_some_and(|n| n.as_str() == "6ES7 531-7KF00-0AB0")
        })
        .expect("the created module");
    assert_eq!(created.1.parent, Some(station));
    assert!(
        q.idx().functions_of_device(created.0).next().is_none(),
        "it is unplaced"
    );
    let again = import(&s, theirs.as_bytes());
    assert!(again.plan.parking.is_empty(), "{:?}", again.plan.parking);
    assert!(again.plan.changes.is_empty(), "{:?}", again.plan.changes);
    let status = s.plc_status(None, None).expect("the status");
    assert!(status.drift.is_empty(), "{:?}", status.drift);
}

/// A station the project lacks, created unplaced: its tag is the designation the file gives, without its place, else its
/// whole name (also where the designation is all place); its letter that of the last level that has one, after the
/// page's digits.
#[test]
fn a_station_the_project_lacks_is_created_under_its_whole_name() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let first = format!("<InternalElement ID=\"{}\"", device(&s, "-201K1"));
    assert!(exported.contains(&first));
    let cases = [
        ("PLC-1", "", "-PLC-1", "PLC"),
        ("IM 155", "", "-IM 155", "IM"),
        ("Rack", "-A7-K1", "-A7-K1", "K"),
        ("Rack", "=A1+S1-K77", "-K77", "K"),
        ("Rack", "-77", "-77", "K"),
        ("Rack", "-101A1", "-101A1", "A"),
        ("Rack", "- 101A2", "-101A2", "A"),
        ("IM 155", "=A1+S1", "-IM 155", "IM"),
        ("", "", "-PLC", "PLC"),
    ];
    for (name, designation, tag, letter) in cases {
        let iec = if designation.is_empty() {
            String::new()
        } else {
            format!("<Attribute Name=\"ProductDesignation IEC\"><Value>{designation}</Value></Attribute>")
        };
        let station = format!(
            "<InternalElement ID=\"foreign-station\" Name=\"{name}\">{iec}\
             <SupportedRoleClass RefRoleClassPath=\"AutomationProjectConfigurationRoleClassLib/Device\"/>\
             </InternalElement>"
        );
        let theirs = exported.replacen(&first, &format!("{station}{first}"), 1);
        let options = PlcOptions {
            resolutions: [("foreign-station".to_owned(), "create".to_owned())].into(),
            ..PlcOptions::default()
        };
        let mut s = exchange();
        let create = s
            .plc_import("plc.aml", theirs.as_bytes(), &options)
            .expect("the file is read");
        let before: BTreeSet<Id<Device>> = s.query().devices().iter().map(|(d, _)| d).collect();
        bulk(&mut s, &create.apply);
        let q = s.query();
        let made: Vec<(String, String)> = (q.devices().iter())
            .filter(|(d, _)| !before.contains(d))
            .map(|(id, d)| (ew_derive::short_tag(&q, id), d.tag.letter.to_string()))
            .collect();
        assert_eq!(
            made,
            [(tag.to_owned(), letter.to_owned())],
            "{name} {designation}"
        );
        let status = s.plc_status(None, None).expect("the status");
        assert!(
            status.drift.is_empty(),
            "{name} {designation}: {:?}",
            status.drift
        );
        let again = import(&s, theirs.as_bytes());
        assert!(
            again.plan.changes.is_empty(),
            "{name} {designation}: {:?}",
            again.plan.changes
        );
        if name == "PLC-1" {
            let made_id = s
                .query()
                .devices()
                .iter()
                .find(|(d, _)| !before.contains(d))
                .expect("the created station")
                .0;
            run(
                &mut s,
                "fields.set",
                json!({"kind": "device", "targets": [made_id.to_string()], "path": "tag.frozen", "value": {"text": "PLC-2", "sign": "shown"}}),
            );
            let status = s.plc_status(None, None).expect("the status");
            assert_eq!(status.drift.len(), 1, "{:?}", status.drift);
            assert_eq!(status.drift[0].2, ["name".to_owned()]);
        }
    }
}

/// FR-PLC-033, doc 10 §3.9: a start the PLC software changed is applied as a manual start, and from that import on the
/// starts are the PLC's: an edit is refused in words until `plc.unlock` lifts the protection.
#[test]
fn an_imported_start_is_the_plcs_until_unlocked() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let (a2, a1) = (device(&s, "-104A1-A2"), device(&s, "-104A1-A1"));
    // -104A1-A2 moves from Q1 to Q10 in the PLC software
    let theirs = with_start(&exported, "-104A1-A2", 1, 10);
    let moved = import(&s, theirs.as_bytes());
    let start: Vec<_> = moved
        .plan
        .changes
        .iter()
        .filter(|c| c.field == "start.output")
        .collect();
    assert_eq!(start.len(), 1, "{:?}", moved.plan.changes);
    assert_eq!(start[0].state, State::Apply);
    assert_eq!(
        (start[0].ours.as_deref(), start[0].theirs.as_deref()),
        (Some("1"), Some("10"))
    );
    let set_start = |m: Id<Device>| json!({"modules": [m.to_string()], "dir": "input", "spec": "I20"});
    run(&mut s, "plc.set_start", set_start(a1));
    s.undo(&Origin::Gui)
        .expect("before an import a start is an ordinary edit");

    bulk(&mut s, &moved.apply);
    let want: Vec<String> = (0..8).map(|n| format!("Q10.{n}")).collect();
    assert_eq!(printed(&s.query(), a2), want);
    let c = cfg(&s.query());
    let refusal = refused(&mut s, "plc.set_start", set_start(a1));
    assert!(
        refusal
            .contains("-104A1-A1: the start address is owned by configuration project PLC1 (PLC import of "),
        "{refusal}"
    );
    let refusal = refused(
        &mut s,
        "fields.set",
        json!({
            "kind": "device",
            "targets": [a1.to_string()],
            "path": "plc_module.start",
            "value": {"input": "tbd"},
        }),
    );
    assert!(
        refusal.contains("owned by configuration project PLC1"),
        "{refusal}"
    );
    let refusal = s
        .preview(&AnyCommand {
            name: "plc.readdress".into(),
            params: json!({"config_project": c.to_string()}),
        })
        .expect_err("a re-address moves a PLC-owned start")
        .to_string();
    assert!(
        refusal.contains("owned by configuration project PLC1"),
        "{refusal}"
    );

    let unlock = json!({"config_project": c.to_string(), "group": "module_starts"});
    run(&mut s, "plc.unlock", unlock.clone());
    run(&mut s, "plc.set_start", set_start(a1));
    let refusal = refused(&mut s, "plc.unlock", unlock);
    assert!(
        refusal.contains("the start address is not protected"),
        "{refusal}"
    );
}

/// FR-PLC-035, EW-PLC-016: after an export the project is as exchanged; an edit of a symbol is reported as drift with
/// the export's date (the sample's model has none, so the export is given one, as the CLI gives `SOURCE_DATE_EPOCH`),
/// and `plc_status` names the object and tells the exchanged file from another.
#[test]
fn an_edit_after_an_export_is_drift() {
    let mut s = exchange();
    let options = PlcOptions {
        date: Some("2026-03-02".parse().expect("a date")),
        ..PlcOptions::default()
    };
    let e = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &options)
        .expect("the export");
    s.execute(e.record.as_ref().expect("a record")).expect("recorded");
    let exported = String::from_utf8(e.bytes).expect("AML is UTF-8");
    assert!(
        findings(&s, "EW-PLC-016").is_empty(),
        "the project is as exported"
    );
    let status = s.plc_status(None, Some(exported.as_bytes())).expect("the status");
    assert!(status.drift.is_empty());
    assert_eq!(status.same_file, Some(true));

    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "FEED_15"}),
    );
    let found = findings(&s, "EW-PLC-016");
    assert_eq!(found.len(), 1, "{found:?}");
    let date = s
        .query()
        .table::<PlcConfigProject>()
        .get(cfg(&s.query()))
        .unwrap()
        .exchange
        .clone()
        .unwrap()
        .date;
    assert!(
        found[0].message().starts_with(&format!(
            "configuration project PLC1 changed since the AML export of {date}. 1 object(s)"
        )),
        "{}",
        found[0].message()
    );
    let nl = ew_api::checks::render(&found[0], "nl-NL");
    assert!(
        nl.starts_with("configuratieproject PLC1 is gewijzigd sinds de AML-export van "),
        "{nl}"
    );
    let status = s.plc_status(None, Some(b"another file")).expect("the status");
    assert_eq!(status.drift.len(), 1);
    assert_eq!(status.drift[0].2, ["name".to_owned()]);
    assert_eq!(status.same_file, Some(false));
}

/// EW-PLC-016 never prints the placeholder date 1980-01-01 of a model without a date: an export of that date is
/// named without one, in en-GB and nl-NL.
#[test]
fn drift_after_an_undated_export_names_no_date() {
    let mut s = exchange();
    let options = PlcOptions {
        date: Some("1980-01-01".parse().expect("a date")),
        ..PlcOptions::default()
    };
    let e = s
        .plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &options)
        .expect("the export");
    s.execute(e.record.as_ref().expect("a record")).expect("recorded");
    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "FEED_15"}),
    );
    let found = findings(&s, "EW-PLC-016");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .message()
            .starts_with("configuration project PLC1 changed since the AML export. 1 object(s)"),
        "{}",
        found[0].message()
    );
    let nl = ew_api::checks::render(&found[0], "nl-NL");
    assert!(
        nl.starts_with("configuratieproject PLC1 is gewijzigd sinds de AML-export. 1 object"),
        "{nl}"
    );
}

/// FR-PLC-036: an unchanged tag table comes back as an empty diff; a renamed row without its ID column is found by
/// its address, and a row without a channel is listed and cannot be created.
#[test]
fn a_tag_table_comes_back() {
    let mut s = exchange();
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let unchanged = import(&s, &table);
    assert!(unchanged.plan.changes.is_empty(), "{:?}", unchanged.plan.changes);
    assert!(unchanged.plan.parking.is_empty());
    // A title above the header and the header printed again are no tags.
    let titled = edited_table(&table, |rows| {
        let header = rows[0].clone();
        rows.insert(0, vec!["Tags of -104A1".to_owned()]);
        rows.push(header);
    });
    let unchanged = import(&s, &titled).plan;
    assert!(unchanged.changes.is_empty(), "{:?}", unchanged.changes);
    assert!(unchanged.parking.is_empty(), "{:?}", unchanged.parking);

    let mut rows = tag_sheet(&table);
    for row in &mut rows {
        row.truncate(10);
    }
    let renamed = rows.iter_mut().find(|r| r[0] == FIRST).unwrap();
    renamed[0] = "FEED_15".to_owned();
    rows.push(["GHOST", "EW_IO", "Bool", "%Q99.0"].map(str::to_owned).to_vec());
    let date = ew_reports::xlsx::DateTime {
        year: 2026,
        month: 1,
        day: 2,
        hour: 0,
        minute: 0,
        second: 0,
    };
    let edited = ew_reports::xlsx::plain_xlsx(ew_plc::tia::SHEET, &rows, 10, date).unwrap();
    let back = import(&s, &edited);
    assert_eq!(back.plan.changes.len(), 1, "{:?}", back.plan.changes);
    let change = &back.plan.changes[0];
    assert_eq!((change.field.as_str(), change.state), ("name", State::Apply));
    assert_eq!(change.target, channel_of(&s, FIRST).cast());
    assert_eq!(back.plan.parking.len(), 1);
    assert_eq!(back.plan.parking[0].name, "GHOST");
    assert!(!back.plan.parking[0].creatable);
    bulk(&mut s, &back.apply);
    channel_of(&s, "FEED_15");
}

/// FR-PLC-050, EW-PRC-002: ten instrument rows with nine DO tags for -104A1 reserve the six spare channels of
/// -104A1-A2 (Q1.0 and Q1.3 … Q1.7) and the outputs of the two spare valves of -201K1; the DO tag left over and the AI
/// tag, which the station has no module for, are open items; applying the list again changes nothing.
#[test]
fn an_instrument_list_reserves_spare_channels() {
    let mut s = exchange();
    let mut list = String::from("Tag;Description;Signal type;Range;Field location;Preferred station\n");
    for n in 40..49 {
        list.push_str(&format!("CV-V-{n};Valve {n};DO;;Hall 1;-104A1\n"));
    }
    list.push_str("CV-L-01;Level;AI;4..20 mA;Hall 1;-104A1\n");
    let command = s
        .instrument_list(None, "list.csv", list.as_bytes())
        .expect("the list is read")
        .apply;
    let devices = s.query().devices().len();
    let receipt = bulk(&mut s, &command);
    let notices: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    assert_eq!(
        notices.iter().filter(|n| n.contains("reserved")).count(),
        8,
        "{notices:?}"
    );
    assert_eq!(
        notices.iter().filter(|n| n.contains("open item")).count(),
        2,
        "{notices:?}"
    );

    let q = s.query();
    assert_eq!(q.devices().len(), devices + 10, "one placeholder per row");
    let (a2, terminal) = (device(&s, "-104A1-A2"), device(&s, "-201K1"));
    let reserved: Vec<_> = q
        .table::<Channel>()
        .iter()
        .filter(|(_, c)| c.state == Some(ChannelState::Reserved))
        .map(|(_, c)| (c.module, c.symbol.as_ref().map(ToString::to_string)))
        .collect();
    let of = |module| reserved.iter().filter(|(m, _)| *m == module).count();
    assert_eq!((of(a2), of(terminal), reserved.len()), (6, 2, 8), "{reserved:?}");
    let symbols: BTreeSet<String> = reserved.into_iter().filter_map(|(_, s)| s).collect();
    assert_eq!(symbols, (40..48).map(|n| format!("CV_V_{n}")).collect());
    let placeholder = q
        .devices()
        .iter()
        .find(|(_, d)| d.process_tag.as_ref().is_some_and(|t| t.as_str() == "CV-V-40"))
        .expect("the placeholder of CV-V-40");
    assert_eq!(placeholder.1.function_text.as_neutral(), Some("Valve 40"));

    let open = findings(&s, "EW-PRC-002");
    let tags: BTreeSet<String> = open
        .iter()
        .map(|f| {
            f.text
                .named()
                .iter()
                .find(|(k, _)| *k == "tag")
                .unwrap()
                .1
                .english()
        })
        .collect();
    assert_eq!(tags, ["CV-L-01".to_owned(), "CV-V-48".to_owned()].into());
    assert!(
        open[0].message().contains("has no channel because no spare"),
        "{}",
        open[0].message()
    );

    let again = s
        .instrument_list(None, "list.csv", list.as_bytes())
        .expect("the list is read")
        .apply;
    let preview = s.preview(&again).expect("the preview");
    assert!(preview.diff().is_empty(), "the same list changes nothing");
}

/// The columns of an instrument list by their Dutch names as by the English ones; where two columns could be one, the
/// more exact name wins, whichever stands first.
#[test]
fn an_instrument_list_is_read_by_dutch_column_names_and_the_more_exact_one() {
    let s = exchange();
    let row = |list: &str| {
        let command = s
            .instrument_list(None, "list.csv", list.as_bytes())
            .expect("the list is read")
            .apply;
        let r = command.rows[0].clone();
        [
            r.description,
            r.signal.word().to_owned(),
            r.range,
            r.location,
            r.station,
        ]
    };
    // The value under Signal is no signal type, so the one under Type is read.
    for list in [
        "Tag;Omschrijving;Type\nCV-V-40;Klep 40;DO\n",
        "Tag;Beschrijving;Type;Signal\nCV-V-40;Klep 40;DO;24 V\n",
    ] {
        assert_eq!(row(list), ["Klep 40", "DO", "", "", ""]);
    }
    for list in [
        "Tag;Type;Signaaltype;Omschrijving;Bereik;Locatie;Veldlocatie;Voorkeursstation\n\
         CV-L-01;EX-100;AI;Niveau;4..20 mA;Kast;Hal 1;-104A1\n",
        "Tag;Type;Signal type;Description;Range;Location;Field location;Preferred station\n\
         CV-L-01;EX-100;AI;Niveau;4..20 mA;Kast;Hal 1;-104A1\n",
    ] {
        assert_eq!(row(list), ["Niveau", "AI", "4..20 mA", "Hal 1", "-104A1"]);
    }
}

/// Doc 14 §11: what is no exchange file is refused in words, and the model stays as it was.
#[test]
fn a_file_that_is_no_exchange_file_is_refused() {
    let s = exchange();
    for (bytes, want) in [
        (&b"<html/>"[..], "not an AutomationML file"),
        (b"<!DOCTYPE x><CAEXFile SchemaVersion=\"2.15\"/>", "DOCTYPE"),
        (b"PK\x03\x04 not a workbook", "the file cannot be read"),
    ] {
        let e = s
            .plc_import("plc.aml", bytes, &PlcOptions::default())
            .expect_err(want);
        assert!(e.said_by_default().contains(want), "{e}");
    }
    let e = s
        .instrument_list(None, "list.csv", b"name,kind\nA,B\n")
        .expect_err("no instrument list");
    assert!(e.said_by_default().contains("is missing"), "{e}");
    let e = s
        .instrument_list(None, "list.csv", b"tag,signal type\nCV-V-40,relay\n")
        .expect_err("no signal type");
    assert!(
        e.said_by_default()
            .contains("the signal type of CV-V-40 is “relay”"),
        "{e}"
    );
    // A title above the header is passed over, and the row is the line in the file, blank lines counted.
    let list = b"Instruments, hall 1\n\nTag;Signal type\n\nCV-V-40;relay\n";
    let e = s
        .instrument_list(None, "list.csv", list)
        .expect_err("no signal type");
    assert!(
        e.said_by_default().contains("row 5: the signal type of CV-V-40"),
        "{e}"
    );
}

/// What a Dutch window shows when a PLC file or a project does not allow the exchange: every reason in Dutch with no
/// English in it, and the command line's English beside it (the words come from the same kinds).
#[test]
fn the_reasons_a_plc_exchange_is_refused_read_in_dutch() {
    let s = exchange();
    let date = ew_reports::xlsx::DateTime {
        year: 2026,
        month: 1,
        day: 2,
        hour: 0,
        minute: 0,
        second: 0,
    };
    let sheet = vec![
        vec!["A".to_owned(), "B".to_owned()],
        vec!["1".to_owned(), "2".to_owned()],
    ];
    let book = ew_reports::xlsx::plain_xlsx(ew_plc::tia::SHEET, &sheet, 2, date).unwrap();
    let both = |e: &ew_api::plc_exchange::PlcExchangeError, en: &str, nl: &str| {
        assert_eq!(e.said("en-GB"), en);
        assert_eq!(e.said("nl-NL"), nl);
    };
    // A workbook without the columns of a tag table.
    let e = s
        .plc_import("plc.aml", &book, &PlcOptions::default())
        .expect_err("no tag table");
    both(
        &e,
        "the file cannot be read: the sheet is not a tag table. The column “Name” or the column “Logical Address” is missing.",
        "het bestand kan niet worden gelezen: het blad is geen PLC-kenmerkentabel. De kolom “Name” of de kolom “Logical Address” ontbreekt.",
    );
    // An instrument list without its columns, and one with a signal type that is none.
    let e = s
        .instrument_list(
            None,
            "list.csv",
            b"name,kind
A,B
",
        )
        .expect_err("no instrument list");
    both(
        &e,
        "the file cannot be read: the table is not an instrument list. The column “tag” or the column “signal type” is missing.",
        "het bestand kan niet worden gelezen: de tabel is geen instrumentenlijst. De kolom “tag” of de kolom “signal type” ontbreekt.",
    );
    let e = s
        .instrument_list(
            None,
            "list.csv",
            b"tag,signal type
CV-V-40,relay
",
        )
        .expect_err("no signal type");
    both(
        &e,
        "the file cannot be read: row 2: the signal type of CV-V-40 is “relay”. It must be DI, DO, AI or AO.",
        "het bestand kan niet worden gelezen: rij 2: het signaaltype van CV-V-40 is “relay”. Dit moet DI, DO, AI of AO zijn.",
    );
    // A project that has no PLC configuration project, and a name it does not have.
    let blank = common::new_project(7);
    let e = blank
        .plc_import("plc.aml", &book, &PlcOptions::default())
        .expect_err("no configuration");
    both(
        &e,
        "The project has no PLC configuration project, so there is nothing to exchange.",
        "Het project heeft geen PLC-configuratieproject, dus er is niets uit te wisselen.",
    );
    let named = PlcOptions {
        config: Some("Line 9".to_owned()),
        ..PlcOptions::default()
    };
    let e = blank
        .plc_import("plc.aml", &book, &named)
        .expect_err("no such configuration");
    both(
        &e,
        "PLC configuration project “Line 9” was not found. The project has no PLC configuration projects.",
        "PLC-configuratieproject “Line 9” is niet gevonden. Het project heeft geen PLC-configuratieprojecten.",
    );
}

/// The function of -201K1 that carries its bus port.
fn bus_function(s: &Session) -> Id<ew_schema::Function> {
    let q = s.query();
    q.idx()
        .functions_of_device(device(s, "-201K1"))
        .find(|f| q.functions().get(*f).is_some_and(|f| f.bus_port.is_some()))
        .expect("the DP port of -201K1")
}

/// [`exchange`] with the DP station address of -201K1 still to be decided, as before the PLC software sets it.
fn exchange_with_an_open_station_address() -> Session {
    let mut s = exchange();
    let port = bus_function(&s);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "function", "targets": [port.to_string()], "path": "bus_port.address", "value": "tbd"}),
    );
    s
}

/// The first node of an AML file (the DP node of -201K1, the first station) with what it holds.
fn first_node(aml: &str) -> &str {
    let at = aml.find("Name=\"Node\">").expect("a node");
    let end = aml[at..].find("</InternalElement>").expect("the node's end");
    &aml[at..at + end]
}

/// The modules of the stations of an AML file.
fn modules_in(aml: &str) -> usize {
    image(aml).stations.iter().map(|s| s.items.len()).sum()
}

/// FR-PLC-031, FR-PLC-033: the DP station address the PLC software sets is applied to the port, which closes its open
/// item, and from then on the address is the PLC's data.
#[test]
fn a_station_address_of_the_plc_is_applied_and_protected() {
    let mut s = exchange_with_an_open_station_address();
    let exported = aml(&mut s);
    let port = bus_function(&s);
    assert!(
        first_node(&exported).contains("<Value>Profibus</Value>"),
        "the DP node is in the file"
    );
    assert!(
        !first_node(&exported).contains("NetworkAddress"),
        "its address is still TBD"
    );
    let node = "Name=\"Node\">";
    let theirs = exported.replacen(
        node,
        &format!("{node}<Attribute Name=\"NetworkAddress\"><Value>3</Value></Attribute>"),
        1,
    );
    let set = import(&s, theirs.as_bytes());
    assert_eq!(set.plan.changes.len(), 1, "{:?}", set.plan.changes);
    let change = &set.plan.changes[0];
    assert_eq!((change.object.name(), change.field.as_str()), ("node", "address"));
    assert_eq!(
        (change.state, change.theirs.as_deref()),
        (State::Apply, Some("3"))
    );
    bulk(&mut s, &set.apply);
    let address = |s: &Session| {
        s.query()
            .functions()
            .get(port)
            .unwrap()
            .bus_port
            .clone()
            .unwrap()
            .address
    };
    assert_eq!(
        address(&s),
        ew_schema::AddrValue::Value(ew_schema::NetAddress::Profibus(3))
    );
    let refusal = refused(
        &mut s,
        "fields.set",
        json!({"kind": "function", "targets": [port.to_string()], "path": "bus_port.address", "value": "tbd"}),
    );
    assert!(
        refusal.contains(
            "-201K1: the PLC's data (firmware, bus address) is owned by configuration project PLC1"
        ),
        "{refusal}"
    );
    // a value that is no station address is refused with the value, and nothing is applied
    let bad = theirs.replacen(
        "NetworkAddress\"><Value>3</Value>",
        "NetworkAddress\"><Value>three</Value>",
        1,
    );
    let preview = import(&s, bad.as_bytes());
    let e = s
        .preview(&preview.apply)
        .expect_err("no station address")
        .to_string();
    assert!(
        e.contains("the value “three” from the file cannot be used for address of -201K1 DP"),
        "{e}"
    );
}

/// FR-PLC-031: a PROFINET station exported and read back keeps its IP address, mask, device name and port label; an
/// address the PLC software changes comes back into the port.
#[test]
fn a_profinet_station_keeps_its_ip_mask_and_port_labels() {
    let mut s = exchange();
    let port = bus_function(&s);
    run(
        &mut s,
        "fields.set",
        json!({
            "kind": "function",
            "targets": [port.to_string()],
            "path": "bus_port",
            "value": {
                "interface": "X1",
                "port_label": "P1R",
                "bus": "profinet",
                "role": "device",
                "address": {"value": {"profinet": {"name": "cpx-1", "ip": "192.168.0.11", "mask": "255.255.255.0"}}},
            },
        }),
    );
    let exported = aml(&mut s);
    let read = image(&exported);
    let station = read
        .stations
        .iter()
        .find(|st| st.iec.designation.as_deref() == Some("-201K1"))
        .expect("-201K1 in the file");
    let interface = &station.interfaces[0];
    assert_eq!(interface.label, "X1");
    assert_eq!(interface.ports[0].label, "P1R");
    let node = interface.node.as_ref().expect("the node");
    assert_eq!(node.bus.as_deref(), Some("Ethernet"));
    assert_eq!(node.address.as_deref(), Some("192.168.0.11"));
    assert_eq!(node.mask.as_deref(), Some("255.255.255.0"));
    assert_eq!(node.device_name.as_deref(), Some("cpx-1"));
    assert!(import(&s, exported.as_bytes()).plan.changes.is_empty());

    let theirs = exported.replace("192.168.0.11", "192.168.0.21");
    let moved = import(&s, theirs.as_bytes());
    assert_eq!(moved.plan.changes.len(), 1, "{:?}", moved.plan.changes);
    bulk(&mut s, &moved.apply);
    let q = s.query();
    let ew_schema::AddrValue::Value(ew_schema::NetAddress::Profinet(a)) =
        q.functions().get(port).unwrap().bus_port.clone().unwrap().address
    else {
        panic!("a PROFINET address");
    };
    assert_eq!(a.ip.map(|ip| ip.to_string()).as_deref(), Some("192.168.0.21"));
    assert_eq!(a.mask.map(|ip| ip.to_string()).as_deref(), Some("255.255.255.0"));
    assert_eq!(a.name.as_str(), "cpx-1");
}

/// FR-PLC-033, doc 10 §2.2: the owner of a group decides the merge. With the starts given to the schematic, a start
/// the PLC software changed is a rejected PLC change that can be accepted; a start the project changed after an
/// unlock is kept, export pending.
#[test]
fn the_owner_of_a_group_decides_its_merge() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let c = cfg(&s.query());
    let a2 = device(&s, "-104A1-A2");
    let theirs = with_start(&exported, "-104A1-A2", 1, 10);
    let owner = |s: &mut Session, value: Value| {
        run(
            s,
            "fields.set",
            json!({
                "kind": "plc_config_project",
                "targets": [c.to_string()],
                "path": "ownership.module_starts",
                "value": value,
            }),
        );
    };
    owner(&mut s, json!("ecad"));
    let rejected = import(&s, theirs.as_bytes());
    let start = rejected
        .plan
        .changes
        .iter()
        .find(|c| c.field == "start.output")
        .unwrap();
    assert_eq!((start.state, start.default), (State::Rejected, Choice::Ours));
    assert!(start.acceptable);
    bulk(&mut s, &rejected.apply);
    assert_eq!(
        printed(&s.query(), a2)[0],
        "Q1.0",
        "a rejected PLC change changes nothing"
    );
    let refusal = refused(
        &mut s,
        "fields.set",
        json!({
            "kind": "plc_config_project",
            "targets": [c.to_string()],
            "path": "ownership.module_starts",
            "value": "nobody",
        }),
    );
    assert!(
        refusal.contains("is not an owner. Use ecad, plc or shared"),
        "{refusal}"
    );

    // back to the PLC: the same file applies now, and the starts are protected
    owner(&mut s, Value::Null);
    let applied = import(&s, exported.as_bytes());
    bulk(&mut s, &applied.apply);
    run(
        &mut s,
        "plc.unlock",
        json!({"config_project": c.to_string(), "group": "module_starts"}),
    );
    run(
        &mut s,
        "plc.set_start",
        json!({"modules": [a2.to_string()], "dir": "output", "spec": "Q30"}),
    );
    let pending = import(&s, exported.as_bytes());
    let start = pending
        .plan
        .changes
        .iter()
        .find(|c| c.field == "start.output")
        .unwrap();
    assert_eq!((start.state, start.default), (State::Pending, Choice::Ours));
    assert_eq!(
        (start.ours.as_deref(), start.theirs.as_deref()),
        (Some("30"), Some("1"))
    );
    // the import protects the starts again
    bulk(&mut s, &pending.apply);
    let refusal = refused(
        &mut s,
        "plc.set_start",
        json!({"modules": [a2.to_string()], "dir": "output", "spec": "Q31"}),
    );
    assert!(
        refusal.contains("owned by configuration project PLC1"),
        "{refusal}"
    );
}

/// The stand-in of the fuzz targets while the fuzz workspace is cut (doc 14 §11): a damaged tag workbook and a
/// damaged instrument list are read or refused in words; the read never panics.
#[test]
fn a_damaged_workbook_or_list_never_panics() {
    let mut s = exchange();
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let panicked = |e: &ew_api::plc_exchange::PlcExchangeError| {
        matches!(e, ew_api::plc_exchange::PlcExchangeError::Panicked(_))
    };
    for cut in (0..table.len()).step_by(37) {
        if let Err(e) = s.plc_import("plc.aml", &table[..cut], &PlcOptions::default()) {
            assert!(!panicked(&e), "the workbook cut at {cut}");
        }
    }
    for (i, byte) in (0..table.len()).step_by(41).zip(b"\0\xffPK<>\"=".iter().cycle()) {
        let mut damaged = table.clone();
        damaged[i] = *byte;
        if let Err(e) = s.plc_import("plc.aml", &damaged, &PlcOptions::default()) {
            assert!(!panicked(&e), "the workbook with byte {i} replaced");
        }
        if let Err(e) = s.instrument_list(None, "list.csv", &damaged) {
            assert!(
                !panicked(&e),
                "the workbook as an instrument list, byte {i} replaced"
            );
        }
    }
    let list = b"tag;signal type;description\nCV-V-40;DO;\"Valve 40\"\n";
    for (i, byte) in (0..list.len()).zip(b"\0\xff\";\n,".iter().cycle()) {
        let mut damaged = list.to_vec();
        damaged[i] = *byte;
        if let Err(e) = s.instrument_list(None, "list.csv", &damaged) {
            assert!(!panicked(&e), "the list with byte {i} replaced");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// The merge of doc 10 §4.4: matching, the merge table, ownership and the snapshot

/// `exported` with the output start of `module` moved from byte `from` to byte `to`.
fn with_start(exported: &str, module: &str, from: u32, to: u32) -> String {
    let at = exported.find(&format!("Name=\"{module}\"")).expect("the module");
    let (head, tail) = exported.split_at(at);
    format!(
        "{head}{}",
        tail.replacen(
            &format!("<Value>{from}</Value>"),
            &format!("<Value>{to}</Value>"),
            1
        )
    )
}

/// Gives the module starts to `owner` (`ecad`, `plc`, `shared`).
fn starts_owner(s: &mut Session, owner: &str) {
    let c = cfg(&s.query());
    run(
        s,
        "fields.set",
        json!({
            "kind": "plc_config_project",
            "targets": [c.to_string()],
            "path": "ownership.module_starts",
            "value": owner,
        }),
    );
}

/// What the merge makes of a change: its state, its default and whether the file's value can be taken.
type Outcome = (State, Choice, bool);

/// The output start of -104A1-A2 in the merge of the recorded AML export: the project's start set to `project` (a
/// start spec), the file's moved from byte 1 to `file`; per owner of the starts, the state, the default and whether the
/// file's value can be taken, `None` for no change.
fn start_row(project: Option<&str>, file: Option<u32>) -> Vec<(&'static str, Option<Outcome>)> {
    let mut s = exchange();
    let exported = aml(&mut s);
    let a2 = device(&s, "-104A1-A2");
    if let Some(spec) = project {
        run(
            &mut s,
            "plc.set_start",
            json!({"modules": [a2.to_string()], "dir": "output", "spec": spec}),
        );
    }
    let theirs = file.map_or_else(
        || exported.clone(),
        |to| with_start(&exported, "-104A1-A2", 1, to),
    );
    ["ecad", "plc", "shared"]
        .into_iter()
        .map(|owner| {
            starts_owner(&mut s, owner);
            let plan = import(&s, theirs.as_bytes()).plan;
            let change = plan
                .changes
                .iter()
                .find(|c| c.field == "start.output" && c.target == a2.cast())
                .map(|c| (c.state, c.default, c.acceptable));
            (owner, change)
        })
        .collect()
}

/// Doc 10 §4.4, the merge table's first row: a change of the file alone is a rejected PLC change that can be accepted
/// when the schematic owns the field, and applied when the PLC or both own it.
#[test]
fn the_merge_table_a_change_of_the_file_alone() {
    assert_eq!(
        start_row(None, Some(10)),
        [
            ("ecad", Some((State::Rejected, Choice::Ours, true))),
            ("plc", Some((State::Apply, Choice::Theirs, true))),
            ("shared", Some((State::Apply, Choice::Theirs, true))),
        ]
    );
}

/// Doc 10 §4.4, the second row: a change of the project alone is kept, flagged export pending when the PLC owns it.
#[test]
fn the_merge_table_a_change_of_the_project_alone() {
    assert_eq!(
        start_row(Some("Q20"), None),
        [
            ("ecad", Some((State::Kept, Choice::Ours, true))),
            ("plc", Some((State::Pending, Choice::Ours, true))),
            ("shared", Some((State::Kept, Choice::Ours, true))),
        ]
    );
}

/// Doc 10 §4.4, the third row: a change of both sides is a conflict that keeps the project's value, unless the PLC
/// owns the field.
#[test]
fn the_merge_table_a_change_of_both_sides() {
    assert_eq!(
        start_row(Some("Q20"), Some(10)),
        [
            ("ecad", Some((State::Conflict, Choice::Ours, true))),
            ("plc", Some((State::Conflict, Choice::Theirs, true))),
            ("shared", Some((State::Conflict, Choice::Ours, true))),
        ]
    );
}

/// Doc 10 §4.4, the fourth row: both sides with the same value is no change, whoever owns the field.
#[test]
fn the_merge_table_the_same_change_on_both_sides() {
    assert_eq!(
        start_row(Some("Q10"), Some(10)),
        [("ecad", None), ("plc", None), ("shared", None)]
    );
}

/// Doc 10 §4.4: without a snapshot (an export that was never recorded) every difference of an owned field is a
/// conflict with the owner's default, also one the project has no value for.
#[test]
fn without_a_snapshot_a_difference_is_a_conflict_with_the_owners_default() {
    let s = exchange_with_an_open_station_address();
    let exported = String::from_utf8(
        s.plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &PlcOptions::default())
            .expect("the export")
            .bytes,
    )
    .unwrap();
    let node = "Name=\"Node\">";
    let theirs = exported.replacen(
        node,
        &format!("{node}<Attribute Name=\"NetworkAddress\"><Value>3</Value></Attribute>"),
        1,
    );
    let plan = import(&s, theirs.as_bytes()).plan;
    let change = plan
        .changes
        .iter()
        .find(|c| c.object.name() == "node" && c.field == "address")
        .expect("the station address");
    assert_eq!(change.ours, None, "the project's address is still TBD");
    assert_eq!((change.state, change.default), (State::Conflict, Choice::Theirs));
}

/// Doc 10 §4.4: a value the file leaves out is no deletion. It is listed as a
/// rejected PLC change that keeps the project's value, and only a resolution takes the file's side.
#[test]
fn a_value_the_file_leaves_out_is_kept() {
    let mut s = exchange();
    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "comment", "value": "Feed"}),
    );
    let exported = aml(&mut s);
    assert!(exported.contains("<Value>Feed</Value>"));
    let theirs = exported.replace("<Value>Feed</Value>", "<Value></Value>");
    let back = import(&s, theirs.as_bytes());
    let change = back
        .plan
        .changes
        .iter()
        .find(|c| c.field == "comment")
        .expect("the comment the file leaves out");
    assert_eq!(
        (change.state, change.default, change.theirs.as_deref()),
        (State::Rejected, Choice::Ours, None)
    );
    bulk(&mut s, &back.apply);
    let comment = |s: &Session| s.query().table::<Channel>().get(channel).unwrap().comment.clone();
    assert_eq!(comment(&s).as_neutral(), Some("Feed"));
}

/// FR-PLC-032, A6: matching runs in passes over the whole file. A module the PLC software inserted at -104A1-A1's
/// slot with -104A1-A1's order number, listed first, does not take -104A1-A1, whose own entry carries its ID; a module
/// whose designation names nothing in the project is parked, not paired by its slot.
#[test]
fn a_weaker_key_never_takes_the_object_of_a_later_entry() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let order = image(&exported)
        .stations
        .iter()
        .find(|st| st.iec.designation.as_deref() == Some("-104A1"))
        .expect("-104A1 in the file")
        .items[0]
        .order_number
        .clone()
        .expect("-104A1-A1's order number");
    let first = format!("<InternalElement ID=\"{}\"", device(&s, "-104A1-A1"));
    let module = |id: &str, iec: &str, slot: u32| {
        format!(
            "<InternalElement ID=\"{id}\" Name=\"DQ {slot}\">{iec}\
             <Attribute Name=\"PositionNumber\"><Value>{slot}</Value></Attribute>\
             <Attribute Name=\"TypeIdentifier\"><Value>OrderNumber:{order}</Value></Attribute>\
             <Attribute Name=\"Address\"><Attribute Name=\"1\">\
             <Attribute Name=\"StartAddress\"><Value>9</Value></Attribute>\
             <Attribute Name=\"Length\"><Value>8</Value></Attribute>\
             <Attribute Name=\"IoType\"><Value>Output</Value></Attribute></Attribute></Attribute>\
             <SupportedRoleClass RefRoleClassPath=\"AutomationProjectConfigurationRoleClassLib/DeviceItem\"/>\
             </InternalElement>"
        )
    };
    let inserted = format!(
        "{}{}{first}",
        module("tia-new", "", 1),
        module(
            "tia-k99",
            "<Attribute Name=\"ProductDesignation IEC\"><Value>-K99</Value></Attribute>",
            2
        )
    );
    let theirs = exported.replacen(&first, &inserted, 1);
    let back = import(&s, theirs.as_bytes());
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
    let parked: BTreeSet<&str> = back.plan.parking.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(parked, ["tia-k99", "tia-new"].into());
}

/// FR-PLC-056, A6: a file whose IDs the PLC software replaced and whose modules carry no IEC designation matches each
/// module by its slot and order number. Once applied, the foreign IDs match the next file, in which a renamed module
/// is a rejected change of the schematic's designation.
#[test]
fn modules_without_ids_or_designations_match_by_slot_and_order_number() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let uuid = regex::Regex::new("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap();
    let foreign = uuid.replace_all(&exported, "tia-$0").into_owned();
    let designation = regex::Regex::new(
        "<Attribute Name=\"ProductDesignation IEC\"[^>]*>\\s*<Value>-104A1-A[12]</Value>\\s*</Attribute>",
    )
    .unwrap();
    let bare = designation.replace_all(&foreign, "").into_owned();
    assert_ne!(bare, foreign, "the modules' designations are gone");
    let back = import(&s, bare.as_bytes());
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
    assert!(back.plan.parking.is_empty(), "{:?}", back.plan.parking);
    let modules = back
        .plan
        .matched
        .iter()
        .filter(|m| m.object.name() == "module")
        .count();
    assert_eq!(modules, modules_in(&exported), "every module of the file");
    bulk(&mut s, &back.apply);

    let renamed = foreign.replace("<Value>-104A1-A2</Value>", "<Value>-104A1-A2X</Value>");
    let next = import(&s, renamed.as_bytes());
    assert!(next.plan.parking.is_empty(), "{:?}", next.plan.parking);
    let name = next
        .plan
        .changes
        .iter()
        .find(|c| c.field == "name" && c.target == device(&s, "-104A1-A2").cast())
        .expect("the renamed designation");
    assert_eq!((name.state, name.acceptable), (State::Rejected, false));
}

/// Doc 10 §3.9, §4.4: an import under the PLC's ownership makes every start of the file a manual start, also one
/// equal to the project's, so that a module inserted in front of the others afterwards moves none of them; the same
/// file again writes nothing.
#[test]
fn an_import_freezes_the_starts_so_an_inserted_module_moves_nothing() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let back = import(&s, exported.as_bytes());
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
    bulk(&mut s, &back.apply);
    // The valve terminal's outputs, the input module's inputs and the output module's outputs.
    let modules = [("-201K1", false), ("-104A1-A1", true), ("-104A1-A2", false)]
        .map(|(t, input)| (device(&s, t), input));
    for (m, input) in modules {
        let q = s.query();
        let starts = q
            .devices()
            .get(m)
            .unwrap()
            .aspects
            .plc_module
            .clone()
            .unwrap()
            .start;
        let start = if input { starts.input } else { starts.output };
        assert!(matches!(start, ew_schema::AddrSpec::Manual(_)), "{start:?}");
    }
    let modules = modules.map(|(m, _)| m);
    let again = import(&s, exported.as_bytes());
    let preview = s.preview(&again.apply).expect("the preview");
    assert!(preview.diff().is_empty(), "the same file again writes nothing");

    let before: Vec<Vec<String>> = modules.iter().map(|m| printed(&s.query(), *m)).collect();
    // A second output module, of -104A1-A2's part, in front of the input module.
    let copy = s
        .query()
        .devices()
        .get(device(&s, "-104A1-A2"))
        .and_then(|d| d.parts.first().map(|u| u.part.copy.as_uuid()))
        .expect("the output module's part");
    let station = device(&s, "-104A1");
    run(
        &mut s,
        "plc.add_module",
        json!({"station": station.to_string(),
            "part": {"part": {"copy": copy.to_string()}, "qty": "1"}, "slot": 0}),
    );
    let after: Vec<Vec<String>> = modules.iter().map(|m| printed(&s.query(), *m)).collect();
    assert_eq!(after, before, "the inserted module moves no start");
}

/// Doc 10 §4.4: an export records only what its format carries. A PLCopen export, which never
/// comes back, records nothing, and a tag table records no start: a start changed in the project since the AML export
/// stays a change of the project when the PLC software's file comes back.
#[test]
fn an_export_records_only_what_its_format_carries() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "FEED_15"}),
    );
    let gvl = s
        .plc_export(PlcFormat::Plcopen, &PlcOptions::default())
        .expect("the PLCopen list");
    assert!(gvl.record.is_none(), "a PLCopen export is not recorded");
    let name = import(&s, exported.as_bytes())
        .plan
        .changes
        .into_iter()
        .find(|c| c.field == "name")
        .expect("the renamed symbol");
    assert_eq!((name.state, name.default), (State::Kept, Choice::Ours));

    let a2 = device(&s, "-104A1-A2");
    run(
        &mut s,
        "plc.set_start",
        json!({"modules": [a2.to_string()], "dir": "output", "spec": "Q20"}),
    );
    export(&mut s, PlcFormat::TiaXlsx);
    let start = import(&s, exported.as_bytes())
        .plan
        .changes
        .into_iter()
        .find(|c| c.field == "start.output")
        .expect("the moved start");
    assert_eq!(
        (start.state, start.default, start.base.as_deref()),
        (State::Pending, Choice::Ours, Some("1"))
    );
}

/// The texts of every row of a tag workbook's sheet.
fn tag_sheet(bytes: &[u8]) -> Vec<Vec<String>> {
    let limits = ew_import_catalog::table_limits();
    (read_rows(bytes, SourceFormat::Xlsx, Some(ew_plc::tia::SHEET), &limits).expect("the sheet PLC Tags"))
        .iter()
        .map(|r| r.texts())
        .collect()
}

/// The rows of a tag workbook, edited by `edit`, as a workbook again (the hidden ID column kept).
fn edited_table(table: &[u8], edit: impl FnOnce(&mut Vec<Vec<String>>)) -> Vec<u8> {
    let mut rows = tag_sheet(table);
    edit(&mut rows);
    let date = ew_reports::xlsx::DateTime {
        year: 2026,
        month: 1,
        day: 2,
        hour: 0,
        minute: 0,
        second: 0,
    };
    ew_reports::xlsx::plain_xlsx(ew_plc::tia::SHEET, &rows, 10, date).unwrap()
}

fn row_of<'a>(rows: &'a mut [Vec<String>], symbol: &str) -> &'a mut Vec<String> {
    rows.iter_mut().find(|r| r[0] == symbol).expect("the row")
}

/// Doc 10 §4.5: a comment of several languages is never replaced whole by one value. A table
/// is in the project's language where none is asked for. In a project without a language an edited comment is a
/// conflict that keeps the languages and cannot be taken; a table in a language
/// gives its comment to that language only (its own form of it, `nl-NL` for `nl`), and a cell that prints another
/// language's text for want of its own comes back as no change, also once that text changed in the project.
#[test]
fn a_comment_in_one_language_never_replaces_the_others() {
    let mut s = exchange();
    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({
            "kind": "channel",
            "targets": [channel.to_string()],
            "path": "comment",
            "value": {"en-GB": "Feed", "nl-NL": "Toevoer"},
        }),
    );
    let comment = |s: &Session| s.query().table::<Channel>().get(channel).unwrap().comment.clone();
    let table = export(&mut s, PlcFormat::TiaXlsx);
    assert_eq!(import(&s, &table).plan.changes, []);
    let edited = edited_table(&table, |rows| {
        let cell = &mut row_of(rows, FIRST)[4];
        assert_eq!(cell, "Feed", "the project's language, English");
        *cell = "Infeed".to_owned();
    });
    let applied = import(&s, &edited).apply;
    bulk(&mut s, &applied);
    assert_eq!(comment(&s).get(&"en-GB".parse().unwrap()), Some("Infeed"));
    assert_eq!(comment(&s).get(&"nl-NL".parse().unwrap()), Some("Toevoer"));
    s.undo(&Origin::Gui).expect("the import undone");

    let none = AnyCommand {
        name: "project.settings.set".into(),
        params: json!({"member": "languages", "value": null}),
    };
    bulk(&mut s, &none);
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let neutral = edited_table(&table, |rows| row_of(rows, FIRST)[4] = "Changed".to_owned());
    let back = import(&s, &neutral);
    let change = back
        .plan
        .changes
        .iter()
        .find(|c| c.field == "comment")
        .expect("the table's comment");
    assert_eq!(
        (change.state, change.default, change.acceptable),
        (State::Conflict, Choice::Ours, false)
    );
    let taken = PlcOptions {
        resolutions: [(change.id.clone(), "theirs".to_owned())].into(),
        ..PlcOptions::default()
    };
    let e = s
        .preview(&s.plc_import("plc.aml", &neutral, &taken).unwrap().apply)
        .expect_err("a comment without a language over languages")
        .to_string();
    assert!(e.contains("or the other"), "{e}");
    bulk(&mut s, &back.apply);
    assert_eq!(comment(&s).get(&"en-GB".parse().unwrap()), Some("Feed"));

    let german = PlcOptions {
        lang: Some("de-DE".to_owned()),
        ..PlcOptions::default()
    };
    let e = s
        .plc_export(PlcFormat::TiaXlsx, &german)
        .expect("the German table");
    s.execute(e.record.as_ref().unwrap()).unwrap();
    let comments = |s: &Session, table: &[u8]| {
        let plan = s.plc_import("plc.aml", table, &german).unwrap().plan;
        (plan.changes.into_iter())
            .filter(|c| c.field.starts_with("comment"))
            .collect::<Vec<_>>()
    };
    edited_table(&e.bytes, |rows| assert_eq!(row_of(rows, FIRST)[4], "Feed"));
    assert_eq!(comments(&s, &e.bytes), []);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "comment",
            "value": {"en-GB": "Feed line", "nl-NL": "Toevoer"}}),
    );
    assert_eq!(
        comments(&s, &e.bytes),
        [],
        "the English changed in the project alone"
    );
    // The export that prints the new English records it: that table too comes back as no change.
    let again = s
        .plc_export(PlcFormat::TiaXlsx, &german)
        .expect("the German table again");
    s.execute(again.record.as_ref().unwrap()).unwrap();
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "comment",
            "value": {"en-GB": "Feed", "nl-NL": "Toevoer"}}),
    );
    assert_eq!(comments(&s, &again.bytes), [], "what the last export printed");
    let edited = edited_table(&e.bytes, |rows| row_of(rows, FIRST)[4] = "Zufuhr".to_owned());
    let applied = s.plc_import("plc.aml", &edited, &german).unwrap().apply;
    bulk(&mut s, &applied);
    let c = comment(&s);
    for (lang, text) in [("en-GB", "Feed"), ("nl-NL", "Toevoer"), ("de-DE", "Zufuhr")] {
        assert_eq!(c.get(&lang.parse().unwrap()), Some(text), "{lang}");
    }

    let dutch = PlcOptions {
        lang: Some("nl".to_owned()),
        ..PlcOptions::default()
    };
    let e = s.plc_export(PlcFormat::TiaXlsx, &dutch).expect("the Dutch table");
    s.execute(e.record.as_ref().unwrap()).unwrap();
    let edited = edited_table(&e.bytes, |rows| row_of(rows, FIRST)[4] = "Voeding".to_owned());
    let applied = s.plc_import("plc.aml", &edited, &dutch).unwrap().apply;
    bulk(&mut s, &applied);
    let c = comment(&s);
    assert_eq!(c.get(&"nl-NL".parse().unwrap()), Some("Voeding"));
    assert_eq!(c.languages().count(), 3, "no second Dutch");
}

/// FR-PLC-036, doc 10 §4.4: a tag the table no longer has is listed as removed only when the table is complete, and
/// it is never deleted.
#[test]
fn a_tag_the_complete_table_lacks_is_removed_and_kept() {
    let mut s = exchange();
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let short = edited_table(&table, |rows| rows.retain(|r| r[0] != FIRST));
    assert!(import(&s, &short).plan.removed.is_empty());
    let complete = PlcOptions {
        complete: true,
        ..PlcOptions::default()
    };
    let back = s.plc_import("plc.aml", &short, &complete).unwrap();
    let removed: Vec<&str> = back.plan.removed.iter().map(|(_, _, n)| n.as_str()).collect();
    assert_eq!(removed, [FIRST]);
    bulk(&mut s, &back.apply);
    channel_of(&s, FIRST);
}

/// Doc 10 §3.9: when symbols are given to the PLC, an import protects them as it protects the
/// starts, until `plc.unlock` lifts the protection.
#[test]
fn symbols_given_to_the_plc_are_protected() {
    let mut s = exchange();
    let c = cfg(&s.query());
    run(
        &mut s,
        "fields.set",
        json!({"kind": "plc_config_project", "targets": [c.to_string()], "path": "ownership.symbols", "value": "plc"}),
    );
    let exported = aml(&mut s);
    let applied = import(&s, exported.as_bytes()).apply;
    bulk(&mut s, &applied);
    let channel = channel_of(&s, FIRST);
    let rename =
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "FEED_15"});
    let refusal = refused(&mut s, "fields.set", rename.clone());
    assert!(
        refusal.contains("-201K1: a channel's symbol or comment is owned by configuration project PLC1"),
        "{refusal}"
    );
    run(
        &mut s,
        "plc.unlock",
        json!({"config_project": c.to_string(), "group": "symbols"}),
    );
    run(&mut s, "fields.set", rename);
}

/// Doc 10 §2.2: only an import that gives a value of a PLC-owned group starts the protection; a
/// tag table carries symbols, which are shared, so the starts stay ordinary edits.
#[test]
fn a_tag_table_import_protects_no_start() {
    let mut s = exchange();
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let applied = import(&s, &table).apply;
    bulk(&mut s, &applied);
    let imported = s
        .query()
        .table::<PlcConfigProject>()
        .get(cfg(&s.query()))
        .unwrap()
        .ownership
        .as_ref()
        .and_then(|o| o.imported);
    assert_eq!(imported, None);
    let a2 = device(&s, "-104A1-A2");
    run(
        &mut s,
        "plc.set_start",
        json!({"modules": [a2.to_string()], "dir": "output", "spec": "Q20"}),
    );
}

/// FR-PLC-032: values that only differ in leading or trailing white space, which the readers drop, are no change.
#[test]
fn white_space_around_a_value_is_no_change() {
    let mut s = exchange();
    let channel = channel_of(&s, FIRST);
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "comment", "value": " Feed "}),
    );
    let stored = s.query().table::<Channel>().get(channel).unwrap().comment.clone();
    assert_eq!(
        stored.as_neutral(),
        Some(" Feed "),
        "the comment keeps its spaces"
    );
    let exported = aml(&mut s);
    let back = import(&s, exported.as_bytes());
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let back = import(&s, &table);
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
}

/// FR-PLC-036: a tag table from a German TIA Portal writes `%A0.0` for `%Q0.0` and `%E0.1` for `%I0.1`; it is no
/// change.
#[test]
fn german_mnemonics_are_the_international_addresses() {
    let mut s = exchange();
    let table = export(&mut s, PlcFormat::TiaXlsx);
    let german = edited_table(&table, |rows| {
        for row in rows.iter_mut().skip(1) {
            row[3] = row[3].replace("%Q", "%A").replace("%I", "%E");
        }
    });
    let back = import(&s, &german);
    assert!(back.plan.changes.is_empty(), "{:?}", back.plan.changes);
    assert!(back.plan.parking.is_empty(), "{:?}", back.plan.parking);
}

/// Doc 10 §4.4: a file's tag on a channel that has a symbol but no address (so no tag of its own) is compared with
/// that symbol: without a snapshot it is a conflict that keeps it, never a value the file silently replaces.
#[test]
fn a_tag_on_a_channel_without_an_address_meets_its_symbol() {
    let mut s = exchange();
    let exported = String::from_utf8(
        s.plc_export(PlcFormat::Aml(ApcVersion::V1_4_0), &PlcOptions::default())
            .expect("the export")
            .bytes,
    )
    .unwrap();
    let channel = channel_of(&s, FIRST);
    let k1 = device(&s, "-201K1");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "channel", "targets": [channel.to_string()], "path": "symbol", "value": "MINE"}),
    );
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [k1.to_string()], "path": "plc_module.start", "value": {"output": "tbd"}}),
    );
    let back = import(&s, exported.as_bytes());
    let name = back
        .plan
        .changes
        .iter()
        .find(|c| c.field == "name" && c.target == channel.cast())
        .expect("the symbol");
    assert_eq!(
        (name.ours.as_deref(), name.theirs.as_deref()),
        (Some("MINE"), Some(FIRST))
    );
    assert_eq!((name.state, name.default), (State::Conflict, Choice::Ours));
}

/// Doc 10 §3.9: after an import a bus port added to a function is no edit of an address the PLC set.
#[test]
fn a_bus_port_can_be_added_after_an_import() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let applied = import(&s, exported.as_bytes()).apply;
    bulk(&mut s, &applied);
    let q = s.query();
    let function = q
        .idx()
        .functions_of_device(device(&s, "-104A1-A1"))
        .find(|f| q.functions().get(*f).is_some_and(|f| f.bus_port.is_none()))
        .expect("a function of -104A1-A1 without a bus port");
    run(
        &mut s,
        "fields.set",
        json!({
            "kind": "function",
            "targets": [function.to_string()],
            "path": "bus_port",
            "value": {"interface": "X2", "bus": "profinet", "role": "device", "address": "tbd"},
        }),
    );
}

/// Doc 10 §4.2: the foreign ID of an object the file no longer has leaves the snapshot with its record.
#[test]
fn the_foreign_id_of_a_removed_object_goes() {
    let mut s = exchange();
    let exported = aml(&mut s);
    let uuid = regex::Regex::new("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap();
    let foreign = uuid.replace_all(&exported, "tia-$0").into_owned();
    let applied = import(&s, foreign.as_bytes()).apply;
    bulk(&mut s, &applied);
    let channel = channel_of(&s, FIRST);
    let named = |s: &Session| {
        s.query()
            .table::<ForeignId>()
            .iter()
            .any(|(_, f)| f.target == channel.cast() && f.object.name() == "tag")
    };
    assert!(named(&s), "the tag's foreign ID is kept");
    let interface =
        regex::Regex::new("(?s)<ExternalInterface ID=\"[^\"]*\" Name=\"CL_V_01\".*?</ExternalInterface>")
            .unwrap();
    let link = regex::Regex::new("<InternalLink [^>]*CL_V_01\"[^>]*/>").unwrap();
    let without = link
        .replace_all(&interface.replace_all(&foreign, ""), "")
        .into_owned();
    let back = import(&s, without.as_bytes());
    assert!(
        back.plan
            .removed
            .iter()
            .any(|(o, _, n)| o.name() == "tag" && n == FIRST),
        "{:?}",
        back.plan.removed
    );
    bulk(&mut s, &back.apply);
    assert!(!named(&s), "the removed tag's foreign ID is gone");
}

/// A PLC programmer's run: the tag export of a station with wired channels held only the two named ones. Every
/// connected channel is a tag in each of the three formats: by its symbol, else by its address in the suite's own form
/// (`Q1_1` for TIA Portal, `QX1_1` for CODESYS), and the export counts the tags named so.
#[test]
fn every_connected_channel_is_a_tag_named_by_its_symbol_else_its_address() {
    let mut s = common::sample();
    let used: BTreeSet<(Id<Channel>, String)> = {
        let q = s.query();
        ew_derive::stations(&q)
            .into_iter()
            .flat_map(|st| q.get::<PlcRows>(st).to_vec())
            .filter(|r| r.state == ew_derive::EffectiveState::Used && r.text.symbol.is_none())
            .filter_map(|r| match r.address {
                ChannelAddr::At { address, .. } => {
                    Some((r.channel, ew_plc::address_name(&address, ew_plc::TIA)))
                }
                _ => None,
            })
            .collect()
    };
    assert!(
        !used.is_empty(),
        "the sample has connected channels without a symbol"
    );
    let table = s
        .plc_export(PlcFormat::TiaXlsx, &PlcOptions::default())
        .expect("the tag table");
    assert_eq!(table.by_address, used.len());
    let rows = tag_sheet(&table.bytes);
    let named: BTreeSet<(String, String)> = rows[1..].iter().map(|r| (r[10].clone(), r[0].clone())).collect();
    for (channel, name) in &used {
        assert!(
            named.contains(&(channel.to_string(), name.clone())),
            "{name}: {named:?}"
        );
    }
    let aml = String::from_utf8(export(&mut s, PlcFormat::Aml(ApcVersion::V1_4_0))).unwrap();
    let image = read_aml(aml.as_bytes(), &Limits::default()).expect("the AML file");
    let tags: BTreeSet<&str> = image.tags.iter().map(|t| t.name.as_str()).collect();
    for (_, name) in &used {
        assert!(tags.contains(name.as_str()), "{name} in the AML file");
    }
    let gvl = String::from_utf8(export(&mut s, PlcFormat::Plcopen)).unwrap();
    for (_, name) in &used {
        let iec = format!("<variable name=\"{}X{}\"", &name[..1], &name[1..]);
        assert!(gvl.contains(&iec), "{iec} in the PLCopen file");
    }
}
