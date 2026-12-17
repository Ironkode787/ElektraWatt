// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An actuator's duty, force and air in the window's tables and Properties (doc 11 §5.7) on the sample's cylinders
//! once a medium reaches them: the typed duty, its refusals in words, its undo, the load share warned above the
//! project's share (EW-FL-018) and the share of Fluid settings… that clears it.

use ew_api::output::{NavKind, NavNode, NavTable, PropertySheet, RowValue};
use ew_api::{AnyCommand, Origin, Session};
use ew_ids::{Id, Uuid};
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

/// The row of `table` whose label is `tag`.
fn row<'a>(table: &'a NavTable, tag: &str) -> &'a NavNode {
    table
        .nodes
        .iter()
        .find(|n| n.table_row && n.label == tag)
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
    let mut s = common::sample();
    let m1 = device(&s, "-201M1");
    let m2 = device(&s, "-201M2");
    // No medium: the cylinder says why it has no force, in its Properties and in the cell's tooltip.
    let sheet = s.property_sheet(&[m1.as_uuid()]);
    assert_eq!(
        sheet_text(&sheet, "device/derived.air.why").as_deref(),
        Some("No medium reaches -201M1's ports: give the air supply its medium (its Properties, Medium)")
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
        matches!(&below, Err(ew_api::output::InputError::Invalid(t)) if t.english() == "A load is a force of 0 N or more, such as 400."),
        "{below:?}"
    );
    let supply = device(&s, "-201X1");
    assert_eq!(
        refusal(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [supply.to_string()], "path": "duty.cycles", "value": "12"})
        ),
        "fields.set: -201X1 is no actuator: cycles, load and speed belong to a cylinder, a gripper or a drive"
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
            "-201M2 moves 400 N, 83 % of its 483 N advancing at 6 bar, above the project's 70 %: choose a larger piston or a higher pressure"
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
    let mut s = common::sample();
    give_medium(&mut s);
    let table = s.navigator_table(NavKind::Air);
    let rows: Vec<&NavNode> = table.nodes.iter().filter(|n| n.table_row).collect();
    let at = |label: &str| {
        rows.iter()
            .position(|n| n.label == label)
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
    // The supply's row stands for its medium, so a click highlights its zones as the Medium table's row does.
    let medium: Vec<Uuid> = s
        .query()
        .table::<ew_schema::Medium>()
        .iter()
        .map(|(id, _)| id.as_uuid())
        .collect();
    assert_eq!(rows[supply].records, medium);
    assert!(!s.air_notes().is_empty());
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
    for (s, what) in [(&mut on_terminal, "on the terminal"), (&mut stand_alone, "stand-alone")] {
        assert_eq!(
            speed_and_valve_flow(s, "1300"),
            ("400".to_owned(), true),
            "{what}"
        );
        // Taken off the terminal the valve's tag no longer starts with the terminal's.
        let told = flow_findings(s);
        assert!(
            told.len() == 1 && told[0].contains("Q1 gives 400"),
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
