// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An actuator's duty, force and air in the window's tables and Properties (doc 11 §5.7) on the sample's cylinders
//! once a medium reaches them: the typed duty, its refusals in words, its undo, the load share warned above the
//! project's share (EW-FL-018) and the share of Fluid settings… that clears it.

use std::collections::{BTreeMap, BTreeSet};

use ew_api::output::{InputError, NavKind, NavNode, NavTable, PropertySheet, RowValue, page_layer};
use ew_api::{AnyCommand, Origin, Session};
use ew_derive::PageOrder;
use ew_dl::{Item, ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_scene::page::PageFinding;
use ew_scene::table::TableFinding;
use ew_schema::Device;
use serde_json::{Value, json};

use crate::common;

/// Runs a command, through its preview where it takes one (`project.settings.set`).
fn run(s: &mut Session, name: &str, params: Value) {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&cmd).and_then(|p| s.commit(p)).map(drop),
        other => other.map(drop),
    }
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

fn refusal(s: &mut Session, name: &str, params: Value) -> String {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .expect_err("refused")
    .to_string()
}

fn device(s: &Session, tag: &str) -> Id<Device> {
    Id::from_uuid(
        s.resolve_reference(&format!("tag:{tag}"))
            .unwrap_or_else(|e| panic!("{tag}: {e:?}")),
    )
}

/// In a project with a decimal comma `1.500` can mean 1500 to the person who typed it: a cylinder's Load is not
/// taken as 1.5 N, and the refusal asks for the number to be typed so that it reads one way.
#[test]
fn a_load_with_the_other_mark_before_three_digits_is_not_guessed() {
    let mut s = common::sample();
    let comma = json!({"member": "languages", "value": {"source": "en-GB", "decimal_separator": "comma"}});
    run(&mut s, "project.settings.set", comma);
    let read = s.parse_field_input("device", "duty.load", "1.500");
    let why = read.expect_err("1.500 reads two ways").why("1.500").english();
    assert!(why.contains("1500") && why.contains("1,5"), "{why}");
}

/// A Load or a pressure typed in another unit is refused as it is without the thousands: no reading of `1.500 kN` in
/// newtons is offered. In its own unit the readings carry it, and so do a length's.
#[test]
fn the_readings_offered_are_in_the_unit_typed() {
    let mut s = common::sample();
    let comma = json!({"member": "languages", "value": {"source": "en-GB", "decimal_separator": "comma"}});
    run(&mut s, "project.settings.set", comma);
    let read = |kind: &str, path: &str, typed: &str| s.parse_field_input(kind, path, typed).expect_err(typed);
    for (kind, path, typed) in [
        ("device", "duty.load", "1.500 kN"),
        ("medium", "p_nom", "1.500 MPa"),
    ] {
        assert!(
            matches!(read(kind, path, typed), InputError::Invalid(_)),
            "{typed}"
        );
    }
    for (kind, path, typed) in [
        ("device", "duty.load", "1.500 N"),
        ("medium", "p_nom", "1.500 bar"),
        ("device", "cable.length", "1.500 m"),
    ] {
        let unit = typed.split_once(' ').expect("a unit").1;
        let why = read(kind, path, typed).why(typed).english();
        assert!(why.contains(&format!("1500 {unit} or 1,5 {unit}")), "{why}");
    }
}

/// The sample before its machine took its air: its medium deleted, its cylinders' cycles and loads cleared.
fn sample() -> Session {
    let mut s = common::sample();
    let media: Vec<String> = (s.query().table::<ew_schema::Medium>().iter())
        .map(|(id, _)| id.to_string())
        .collect();
    for medium in media {
        run(&mut s, "fluid.medium.edit", json!({"medium": medium}));
    }
    let cylinders = [device(&s, "-201M1").to_string(), device(&s, "-201M2").to_string()];
    for path in ["duty.cycles", "duty.load"] {
        run(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": cylinders, "path": path, "value": null}),
        );
    }
    s
}

/// The sample's air supply -201X1 gives "Compressed air" at 6 bar from its port, in one step.
fn give_medium(s: &mut Session) {
    let supply = device(s, "-201X1");
    let function = s
        .query()
        .functions()
        .iter()
        .find(|(_, f)| f.device == Some(supply))
        .map(|(id, _)| id)
        .expect("the supply's function");
    run(
        s,
        "fluid.medium.edit",
        json!({"set": {"name": "Compressed air", "p_nom": "6"}, "at": [{"function": function.to_string(), "idx": 0}]}),
    );
}

/// The row of `table` that is labelled `tag`, with its location where the table prints it.
fn row<'a>(table: &'a NavTable, tag: &str) -> &'a NavNode {
    table
        .nodes
        .iter()
        .find(|n| n.table_row && n.label.trim_start_matches("+FLD") == tag)
        .unwrap_or_else(|| panic!("no row {tag}"))
}

/// The text of `node`'s cell in the column `key`.
fn cell(table: &NavTable, node: &NavNode, key: &str) -> String {
    let c = table
        .columns
        .iter()
        .position(|c| c.key == key)
        .expect("the column");
    node.cells[c].clone()
}

/// The text of the row `key` (`device/duty.load`) of the sheet, if it has one.
fn sheet_text(sheet: &PropertySheet, key: &str) -> Option<String> {
    let row = sheet
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .find(|r| r.key == key)?;
    Some(match &row.value {
        RowValue::One { text, .. } => text.clone(),
        _ => String::new(),
    })
}

/// The EW-FL-018 findings of the check, in English.
fn load_warnings(s: &Session) -> Vec<String> {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-FL-018")
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect()
}

#[test]
fn the_samples_cylinders_read_force_and_air_once_a_medium_reaches_them_and_their_load_is_warned() {
    let mut s = sample();
    let m1 = device(&s, "-201M1");
    let m2 = device(&s, "-201M2");
    // No medium: the cylinder says why it has no force, in its Properties and in the cell's tooltip.
    let sheet = s.property_sheet(&[m1.as_uuid()]);
    assert_eq!(
        sheet_text(&sheet, "device/derived.air.why").as_deref(),
        Some(
            "No medium reaches -201M1's ports: give its air supply the medium (the supply's Properties, Medium); \
             without one, draw an air supply on a fluid page"
        )
    );
    let table = s.navigator_table(NavKind::Actuators);
    let before = row(&table, "-201M1");
    let force = table
        .columns
        .iter()
        .position(|c| c.key == "force_adv")
        .expect("Force adv.");
    assert_eq!(cell(&table, before, "force_adv"), "—");
    assert_eq!(
        ew_api::output::table_edit::cell_reason_key(&table, before, force),
        Some("table-reason-air-no-medium")
    );

    give_medium(&mut s);
    // The starter's 32 mm piston at 6 bar: 0.6 N/mm² × π × 16² mm² = 482.5 N, printed whole.
    let table = s.navigator_table(NavKind::Actuators);
    assert_eq!(cell(&table, row(&table, "-201M2"), "force_adv"), "483");
    assert_eq!(cell(&table, row(&table, "-201M2"), "pressure"), "6");

    // A load typed with its unit; a load below nothing and a duty on another device are refused in words.
    let typed = s
        .parse_field_input("device", "duty.load", "400 N")
        .expect("a force");
    assert_eq!(typed.value, json!("400"));
    let below = s.parse_field_input("device", "duty.load", "-5");
    assert!(
        matches!(&below, Err(ew_api::output::InputError::Invalid(t)) if t.english() == "The load must be 0 N or more, such as 400."),
        "{below:?}"
    );
    let supply = device(&s, "-201X1");
    assert_eq!(
        refusal(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [supply.to_string()], "path": "duty.cycles", "value": "12"})
        ),
        "fields.set: -201X1 is not an actuator. Cycles, load and speed can only be entered for a cylinder, a gripper or a drive."
    );
    assert_eq!(
        sheet_text(&s.property_sheet(&[supply.as_uuid()]), "device/duty.cycles"),
        None
    );

    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [m2.to_string()], "path": "duty.load", "value": typed.value}),
    );
    // 400 N of 482.5 N: 82.9 %, printed 83 %, above the project's 70 %.
    let table = s.navigator_table(NavKind::Actuators);
    let warned = row(&table, "-201M2");
    assert_eq!(cell(&table, warned, "load_share"), "83 %");
    assert!(
        warned.badges.iter().any(|b| b == "load_above"),
        "{:?}",
        warned.badges
    );
    let sheet = s.property_sheet(&[m2.as_uuid()]);
    assert_eq!(sheet_text(&sheet, "device/duty.load").as_deref(), Some("400"));
    assert_eq!(
        sheet_text(&sheet, "device/derived.air.load_share").as_deref(),
        Some("83 %")
    );
    assert_eq!(
        load_warnings(&s),
        [
            "-201M2 moves 400 N. This is 83 % of its 483 N when advancing at 6 bar, above the project limit of 70 %. Choose a larger piston or a higher pressure."
        ]
    );

    // A warning share of 90 % clears it; undone, the warning is back.
    let mut fluid = s.query().project().settings.fluid.clone();
    fluid.load_warning = Some(ew_units::Dec3(90_000));
    run(
        &mut s,
        "project.settings.set",
        json!({"member": "fluid", "value": serde_json::to_value(&fluid).expect("the settings")}),
    );
    assert!(load_warnings(&s).is_empty());
    let table = s.navigator_table(NavKind::Actuators);
    assert!(!row(&table, "-201M2").badges.iter().any(|b| b == "load_above"));
    s.undo(&Origin::Gui).expect("undo the share");
    assert_eq!(load_warnings(&s).len(), 1);
    s.undo(&Origin::Gui).expect("undo the load");
    assert!(load_warnings(&s).is_empty());
    assert_eq!(
        sheet_text(&s.property_sheet(&[m2.as_uuid()]), "device/duty.load").as_deref(),
        Some("")
    );
}

#[test]
fn the_air_consumption_lists_a_supply_its_cylinders_and_its_leakage_in_the_reports_order() {
    let mut s = sample();
    give_medium(&mut s);
    let table = s.navigator_table(NavKind::Air);
    let rows: Vec<&NavNode> = table.nodes.iter().filter(|n| n.table_row).collect();
    let at = |label: &str| {
        rows.iter()
            .position(|n| n.label.trim_start_matches("+FLD") == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    };
    // The supply's row heads its cylinders, then its leakage.
    let supply = at("Compressed air");
    assert!(rows[supply].badges.iter().any(|b| b == "supply"));
    assert!(supply < at("-201M1") && at("-201M1") < at("-201M2"));
    let leakage = rows
        .iter()
        .position(|n| n.badges.iter().any(|b| b == "leakage"))
        .expect("the leakage row");
    assert!(at("-201M2") < leakage);
    // The machine's total is the last row, with one supply too: its own total stands in its head, out of sight below a
    // long supply.
    assert_eq!(rows.last().map(|n| n.label.as_str()), Some("All supplies"));
    assert_eq!(
        cell(&table, rows[rows.len() - 1], "air_min"),
        cell(&table, rows[supply], "air_min")
    );
    // The supply's row stands for its medium, so a click highlights its zones as the Medium table's row does.
    let medium: Vec<Uuid> = s
        .query()
        .table::<ew_schema::Medium>()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .collect();
    assert_eq!(rows[supply].records, medium);
    assert!(!s.table_notes(ew_api::output::NavKind::Air).is_empty());
}

/// Doc 11 §5.7 "The window": while a supply counts no actuator (no cycles are typed), its total, its leakage and its
/// unit's flow read "—", as the Medium table's Consumption does, and the unit gives no share; once a cylinder is counted
/// they are figures.
#[test]
fn a_supply_that_counts_nothing_reads_a_dash_as_the_medium_table_does() {
    let mut s = sample();
    give_medium(&mut s);
    let figures = |s: &Session| {
        let air = s.navigator_table(NavKind::Air);
        let leakage = air
            .nodes
            .iter()
            .find(|n| n.table_row && n.badges.iter().any(|b| b == "leakage"))
            .expect("the leakage row");
        let media = s.navigator_table(NavKind::Media);
        [
            cell(&air, row(&air, "Compressed air"), "air_min"),
            cell(&air, leakage, "air_min"),
            cell(&air, row(&air, "-201X1"), "air_min"),
            cell(&air, row(&air, "-201X1"), "note"),
            cell(&media, row(&media, "Compressed air"), "consumption"),
        ]
    };
    assert_eq!(figures(&s), ["—", "—", "—", "", "—"]);
    let m1 = device(&s, "-201M1");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [m1.to_string()], "path": "duty.cycles", "value": "12"}),
    );
    // EW-GEN-CYL-1 at 6 bar: 1.482 Nl a cycle, 17.8 Nl/min at 12 cycles, 10 % leakage.
    assert_eq!(figures(&s), ["19.6", "1.8", "19.6", "1 %", "19.6"]);
}

/// Doc 11 §5.7 rule 15: a figure is rounded where it is printed, Nl/min to one decimal, and prints that decimal when it
/// is 0, so one column prints one number of decimals in the window, on the page and in the CSV (one renderer).
#[test]
fn a_figure_rounded_to_a_whole_prints_its_decimal_as_its_column_does() {
    let mut s = sample();
    give_medium(&mut s);
    let m1 = device(&s, "-201M1");
    // 1.482 Nl a cycle at 27 cycles: 40.01 Nl/min, 4.00 of leakage, 44.02 in all.
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [m1.to_string()], "path": "duty.cycles", "value": "27"}),
    );
    let air = s.navigator_table(NavKind::Air);
    let actuators = s.navigator_table(NavKind::Actuators);
    let media = s.navigator_table(NavKind::Media);
    assert_eq!(cell(&air, row(&air, "-201M1"), "air_min"), "40.0");
    assert_eq!(cell(&actuators, row(&actuators, "-201M1"), "air_min"), "40.0");
    assert_eq!(cell(&air, row(&air, "Compressed air"), "air_min"), "44.0");
    assert_eq!(cell(&media, row(&media, "Compressed air"), "consumption"), "44.0");
    assert_eq!(
        sheet_text(&s.property_sheet(&[m1.as_uuid()]), "device/derived.air.minute").as_deref(),
        Some("40.0 Nl/min")
    );
}

/// The EW-FL-020 findings of the online check the window's Problems show (the rule runs online only), in English.
fn flow_findings(s: &Session) -> Vec<String> {
    s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Online)
        .findings
        .iter()
        .filter(|f| f.rule == "EW-FL-020")
        .map(|f| ew_checks::render(f, "en-GB"))
        .collect()
}

/// Types -201M1's speed in mm/s as its Actuator table cell does, and reads back its Valve flow cell and whether the
/// cell is marked short.
fn speed_and_valve_flow(s: &mut Session, speed: &str) -> (String, bool) {
    let m1 = device(s, "-201M1");
    run(
        s,
        "fields.set",
        json!({"kind": "device", "targets": [m1.to_string()], "path": "duty.speed", "value": speed}),
    );
    let t = s.navigator_table(NavKind::Actuators);
    let n = row(&t, "-201M1");
    (
        cell(&t, n, "valve_flow"),
        n.badges.iter().any(|b| b == "flow_short"),
    )
}

/// Doc 11 §5.7 rule 12 and EW-FL-020 through the window's path, on a valve of a valve terminal and on a stand-alone
/// valve. The sample's -201M1 (32 mm piston, 804.2 mm²) is driven by -201K1-Q1, an EW-GEN-VLV-3 of 400 l/min on the
/// terminal -201K1, whose push-in base names no flow. At 6 bar, 1 300 mm/s needs 804.2 mm² × 1.3 m/s × 60 s ×
/// 7.013 / 1.013 ≈ 434 Nl/min, above 400: the cell is marked and EW-FL-020 names the valve; 1 000 mm/s needs ≈ 334 and
/// both clear. The same valve taken off the terminal and fed at its own port 1 reads its own 400 alike.
#[test]
fn a_valve_flow_below_the_speeds_need_is_told_on_a_terminals_valve_and_on_a_stand_alone_one() {
    let mut on_terminal = common::sample();
    give_medium(&mut on_terminal);
    let (stand_alone_project, mut records, lib) = common::sample_records();
    let q1 = device(&on_terminal, "-201K1-Q1");
    for r in &mut records {
        if let ew_schema::Record::Device(d) = r
            && d.id == q1
        {
            d.parent = None;
            d.position = None;
        }
    }
    let mut stand_alone = common::session_of(stand_alone_project, records, lib);
    give_medium(&mut stand_alone);
    // The stand-alone valve takes the medium at its own port 1, as a valve on a supply plate of its own does.
    let body = stand_alone
        .query()
        .idx()
        .functions_of_device(q1)
        .find(|f| {
            stand_alone
                .query()
                .get::<ew_derive::FunctionCps>(*f)
                .iter()
                .any(|c| c.designation == "1")
        })
        .expect("the valve body");
    let port_1 = stand_alone
        .query()
        .get::<ew_derive::FunctionCps>(body)
        .iter()
        .find(|c| c.designation == "1")
        .map(|c| c.idx)
        .expect("port 1");
    let medium = stand_alone
        .query()
        .table::<ew_schema::Medium>()
        .iter()
        .map(|(id, _)| id)
        .next()
        .expect("the medium");
    run(
        &mut stand_alone,
        "fluid.medium.define",
        json!({"function": body.to_string(), "idx": port_1, "medium": medium.to_string()}),
    );
    for (s, what) in [
        (&mut on_terminal, "on the terminal"),
        (&mut stand_alone, "stand-alone"),
    ] {
        assert_eq!(
            speed_and_valve_flow(s, "1300"),
            ("400".to_owned(), true),
            "{what}"
        );
        // Taken off the terminal the valve's tag no longer starts with the terminal's.
        let told = flow_findings(s);
        assert!(
            told.len() == 1 && told[0].contains("Q1 has a nominal flow of 400"),
            "{what}: {told:?}"
        );
        assert_eq!(
            speed_and_valve_flow(s, "1000"),
            ("400".to_owned(), false),
            "{what}"
        );
        assert!(flow_findings(s).is_empty(), "{what}");
    }
}

/// The glyph runs of a display list as (size, text), nested groups included.
fn runs(items: &[Item]) -> Vec<(i64, String)> {
    let mut out = Vec::new();
    for item in items {
        match &item.kind {
            ItemKind::Glyphs(run) => out.push((run.size.0, run.text.to_string())),
            ItemKind::Group(g) => out.extend(runs(&g.items)),
            _ => {}
        }
    }
    out
}

/// Doc 11 §8.2 and doc 09 §3.8: on the sample with a medium, a second supply that nothing uses and the cylinders'
/// duties typed but -201M2's cycles (its Note says why it is not counted), the Air consumption and the Actuator list
/// made as blocks on folio 910's house table cut no text and print every heading, cell and note of a list at one size
/// (doc 09 §7 item 5), in English and in Dutch; the Air consumption prints each supply as a heading across the table.
#[test]
fn the_printed_air_lists_cut_no_text_and_print_at_one_size() {
    let mut s = sample();
    give_medium(&mut s);
    run(
        &mut s,
        "fluid.medium.edit",
        json!({"set": {"name": "Compressed air, station 2", "p_nom": "4"}}),
    );
    for (tag, duty) in [
        (
            "-201M1",
            [
                ("duty.cycles", json!("12")),
                ("duty.load", json!("250")),
                ("duty.speed", json!("500")),
            ],
        ),
        (
            "-201M2",
            [
                ("duty.load", json!("400")),
                ("duty.speed", json!("500")),
                ("function_text", json!({"en": "Push the part out"})),
            ],
        ),
    ] {
        let d = device(&s, tag);
        for (path, value) in duty {
            run(
                &mut s,
                "fields.set",
                json!({"kind": "device", "targets": [d.to_string()], "path": path, "value": value}),
            );
        }
    }
    let (form, section) = {
        let q = s.query();
        q.report_blocks()
            .iter()
            .find(|(_, b)| b.first_folio == Some(910))
            .map(|(_, b)| (json!(b.form), json!(b.section)))
            .expect("folio 910's list")
    };
    // The Actuator list prints the columns it printed before the duty and air columns (they are offered).
    let lists = [
        (ew_schema::ReportKind::AirConsumption, 960, "Air consumption {n}"),
        (ew_schema::ReportKind::ActuatorList, 961, "Actuator list {n}"),
    ];
    for (kind, folio, title) in &lists {
        run(
            &mut s,
            "report_block.create",
            json!({"source": {"kind": kind.name()}, "form": form, "section": section, "first_folio": folio,
                "title": title}),
        );
    }
    for (dutch, tag) in [(false, "en-GB"), (true, "nl-NL")] {
        if dutch {
            run(
                &mut s,
                "project.settings.set",
                json!({"member": "languages", "value": {"source": "nl-NL", "date": "dd_mm_yyyy",
                    "decimal_separator": "comma"}}),
            );
        }
        let q = s.query();
        let order = q.get::<PageOrder>(());
        for (_, folio, _) in &lists {
            let mut sizes: BTreeMap<i64, String> = BTreeMap::new();
            let first = folio.to_string();
            let pages: Vec<_> = order
                .entries
                .iter()
                .filter(|e| e.folio == first || e.folio.starts_with(&format!("{first}.")))
                .collect();
            assert!(!pages.is_empty(), "{first} prints");
            for e in pages {
                let layer = page_layer(&q, e.page, Layer::Tables);
                let cut: Vec<&PageFinding> = layer
                    .findings
                    .iter()
                    .filter(|f| matches!(f, PageFinding::Table(TableFinding::Overflow { .. })))
                    .collect();
                assert!(cut.is_empty(), "folio {} ({tag}): {cut:?}", e.folio);
                sizes.extend(runs(&layer.list.items));
            }
            assert_eq!(sizes.len(), 1, "folio {first} ({tag}): {sizes:?}");
        }
    }
    // A supply prints as its group's header across the table.
    let q = s.query();
    let block = q
        .report_blocks()
        .iter()
        .find(|(_, b)| b.first_folio == Some(960))
        .map(|(_, b)| b.id)
        .expect("the Air consumption's block");
    let set = q.get::<ew_reports::BlockRows>(block);
    let head = set
        .rows
        .iter()
        .position(|r| r.id.0.first() == Some(&ew_reports::RowKey::Name(ew_reports::air::SUPPLY.to_owned())))
        .expect("a supply");
    assert_eq!(set.rows[head].kind, ew_reports::RowKind::Heading);
    // List columns… of the Actuator list offers the duty, force and air columns unticked, the others ticked.
    let actuators = q
        .report_blocks()
        .iter()
        .find(|(_, b)| b.first_folio == Some(961))
        .map(|(_, b)| b.id.as_uuid())
        .expect("the Actuator list's block");
    let look = s.block_look(actuators, "en-GB").expect("its look");
    let columns = ew_reports::Registry::builtin()
        .get(&ew_schema::ReportKind::ActuatorList)
        .expect("the kind")
        .columns();
    let offered: BTreeSet<&str> = columns
        .iter()
        .filter(|c| c.offered)
        .map(|c| c.key.as_str())
        .collect();
    for c in &look.columns {
        assert_eq!(c.shown, !offered.contains(c.key.as_str()), "{}", c.key);
    }
    assert!(offered.contains("air_min") && !offered.contains("tubes"));
    assert_eq!(
        ew_reports::csv::row_texts(&q, &set, head)[0],
        "Compressed air · 6 bar · 19,6 Nl/min · vanaf +CAB-201X1:1"
    );
}

/// Doc 11 §5.7: the cushioned cylinder with a magnetic piston counts as the plain double-acting one of the same bore, rod
/// and stroke: the same rows in the Actuator table and in the air consumption, with cycles typed and a medium that
/// reaches it.
#[test]
fn a_cushioned_magnetic_cylinder_counts_as_the_plain_double_acting_one() {
    let tables = |key: &str| {
        let (project, records, mut lib) = common::sample_records();
        let starter = ew_schema::starter::LIBRARY;
        let item = ew_ids::v5::library_item_id(starter, key).to_string();
        let of = json!({"library": starter.to_string(), "item": item, "version_req": "*"});
        let of = (common::sample().libraries()).resolve(&serde_json::from_value(of).expect("a reference"));
        let Ok(ew_schema::LibDocument::Fndef(of)) = of else {
            panic!("{key}: a function definition");
        };
        for d in &mut lib {
            if let ew_schema::LibDocument::Fndef(c) = d
                && (c.item.meta.key.as_ref())
                    .is_some_and(|k| k.as_str() == "ew.fn.cylinder-double-acting-magnetic")
            {
                c.item = of.item.clone();
            }
        }
        let s = common::session_of(project, records, lib);
        [NavKind::Actuators, NavKind::Air].map(|k| {
            let table = s.navigator_table(k);
            (table.nodes.iter().filter(|n| n.table_row))
                .map(|n| (n.label.clone(), n.cells.clone()))
                .collect::<Vec<_>>()
        })
    };
    let plain = tables("ew.fn.cylinder-double-acting");
    let counted = |label: &str| {
        let rows = plain[1].iter().find(|(l, _)| l.ends_with(label));
        rows.expect("in the air consumption")
            .1
            .iter()
            .filter(|c| c.parse::<f64>().is_ok_and(|n| n > 0.0))
            .count()
    };
    assert!(
        counted("-201M1") > 0 && counted("-201M2") > 0,
        "both use air: {:?}",
        plain[1]
    );
    assert_eq!(tables("ew.fn.cylinder-double-acting-cushioned-magnetic"), plain);
}

/// R2-23: Air consumption and force prints Load N by default (on the Air tab, on its page and in CSV).
#[test]
fn air_consumption_prints_the_typed_load_by_default() {
    let mut s = sample();
    give_medium(&mut s);
    let m1 = device(&s, "-201M1");
    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [m1.to_string()], "path": "duty.load", "value": "120"}),
    );
    let table = s.navigator_table(NavKind::Air);
    assert_eq!(cell(&table, row(&table, "-201M1"), "load"), "120");
    assert_eq!(cell(&table, row(&table, "-201M2"), "load"), "");

    let columns = ew_reports::Registry::builtin()
        .get(&ew_schema::ReportKind::AirConsumption)
        .expect("air_consumption")
        .columns();
    let load = columns
        .iter()
        .find(|c| c.key == "load")
        .expect("Load column present");
    assert!(
        !load.offered,
        "Load prints by default on Air consumption and force"
    );

    // On the sample's page 932, the Load N heading and the sample's typed loads (250, 300) print by default.
    let sample = crate::common::sample();
    let q = sample.query();
    let p932 = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "932")
        .expect("folio 932")
        .page;
    let printed: Vec<String> = runs(&page_layer(&q, p932, Layer::Tables).list.items)
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    assert!(
        printed.iter().any(|t| t == "Load N"),
        "heading on 932: {printed:?}"
    );
    assert!(printed.iter().any(|t| t == "250"), "250 N on 932: {printed:?}");
    assert!(printed.iter().any(|t| t == "300"), "300 N on 932: {printed:?}");
}
