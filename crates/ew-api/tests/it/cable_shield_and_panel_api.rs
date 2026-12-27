// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Regression tests for cable shield/pair conductors, panel/gland diagnostics, library update diffs,
//! multi-level terminals, custom devices with bus ports, and project company/notice properties.

use crate::common;

use ew_api::output::{EditRoute, LayoutEdit, NavKind, RowValue, field_catalogue};
use ew_api::part_box::PinRow;
use ew_api::part_pieces::LevelRow;
use ew_api::{AnyCommand, BusRow, PackageAsk, Session};
use ew_ids::{Id, Uuid};
use ew_schema::{ClampKey, LibDocument, PartyRole, Record, Side, SurfaceKind};
use ew_zip::ZipLimits;
use serde_json::{Value, json};

fn run(s: &mut Session, cmd: &AnyCommand) -> Result<ew_api::Receipt, ew_api::CmdError> {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(cmd).and_then(|p| s.commit(p)),
        other => other,
    }
}

fn copy_of(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("missing held part {number}"))
}

#[test]
fn switch_with_bus_ports_allows_editable_schematic_pins() {
    let s = common::sample();
    let mut d = s.new_part_draft().expect("new part draft");
    d.bus.push(BusRow {
        interface: "X1".into(),
        port_label: String::new(),
        bus: "profinet".into(),
        role: "switch".into(),
        ports: "4".into(),
        termination: String::new(),
    });
    assert_eq!(
        d.pins_from(),
        None,
        "network switch with bus ports should allow editing schematic pins (+24V, 0V, PE)"
    );
}

#[test]
fn multi_level_terminal_apply_pieces_assigns_sides_and_clamps_across_all_levels() {
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("new part draft");
    d.to_library = false;
    for (f, v) in [
        ("manufacturer", "Acme"),
        ("part_number", "OWN-2LVL-TRM"),
        ("kind", "terminal"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    d.pins = vec![
        PinRow {
            idx: 0,
            name: "1".into(),
            role: String::new(),
            gives: String::new(),
        },
        PinRow {
            idx: 1,
            name: "2".into(),
            role: String::new(),
            gives: String::new(),
        },
        PinRow {
            idx: 2,
            name: "3".into(),
            role: String::new(),
            gives: String::new(),
        },
        PinRow {
            idx: 3,
            name: "4".into(),
            role: String::new(),
            gives: String::new(),
        },
    ];
    d.levels = vec![
        LevelRow {
            left: "1".into(),
            right: "2".into(),
        },
        LevelRow {
            left: "3".into(),
            right: "4".into(),
        },
    ];
    let made = s.new_part_command(&d).expect("new terminal part command");
    run(&mut s, &made.command).expect("saved terminal part");
    let copy = copy_of(&s, "OWN-2LVL-TRM");
    let q = s.query();
    let part = q.parts().get(Id::from_uuid(copy)).expect("saved part");
    let by_name: std::collections::BTreeMap<&str, _> = part
        .item
        .cp_pattern
        .iter()
        .map(|c| (c.designation.as_str(), c))
        .collect();
    assert_eq!(by_name["1"].level, Some(1));
    assert_eq!(by_name["1"].side, Some(Side::Side1));
    assert_eq!(by_name["1"].clamp, Some(ClampKey::Clamp('a')));
    assert_eq!(by_name["2"].level, Some(1));
    assert_eq!(by_name["2"].side, Some(Side::Side2));
    assert_eq!(by_name["2"].clamp, Some(ClampKey::Clamp('b')));
    assert_eq!(by_name["3"].level, Some(2));
    assert_eq!(by_name["3"].side, Some(Side::Side1));
    assert_eq!(by_name["3"].clamp, Some(ClampKey::Clamp('a')));
    assert_eq!(by_name["4"].level, Some(2));
    assert_eq!(by_name["4"].side, Some(Side::Side2));
    assert_eq!(by_name["4"].clamp, Some(ClampKey::Clamp('b')));
}

fn stamp_lib_doc(mut v: Value) -> LibDocument {
    let doc = LibDocument::from_value(v.clone()).expect("lib doc");
    let hash = ew_format::library_copy_hash(&doc).expect("hash");
    v["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    LibDocument::from_value(v).expect("stamped lib doc")
}

#[test]
fn library_update_plan_exposes_clamp_max_conductors_summary_and_device_tags() {
    let s = common::sample();
    let trm_copy = copy_of(&s, "EW-GEN-TRM-1");
    let mut trm_doc: Value =
        serde_json::to_value(s.query().parts().get(Id::from_uuid(trm_copy)).unwrap()).unwrap();
    trm_doc["$k"] = json!("part");
    trm_doc["version"] = json!("1.0.1");
    trm_doc["cp_pattern"][0]["max_conductors"] = json!(2);
    let trm_lib = stamp_lib_doc(trm_doc);
    let plan = s.update_from_documents(&[trm_lib], &[]).expect("update plan");
    assert!(
        plan.copies[0]
            .summary
            .iter()
            .any(|l| l.key() == "library-diff-pin-field"),
        "{:?}",
        plan.copies[0].summary
    );
    let cat = ew_api::catalogue();
    let en: Vec<String> = plan.copies[0]
        .summary
        .iter()
        .map(|t| cat.text_or_english(t, "en-GB"))
        .collect();
    let nl: Vec<String> = plan.copies[0]
        .summary
        .iter()
        .map(|t| cat.text_or_english(t, "nl-NL"))
        .collect();
    assert!(
        en.iter()
            .any(|s| s.starts_with("Pin 1, wires per clamp: ") && s.ends_with(" → 2")),
        "{en:?}"
    );
    assert!(
        nl.iter()
            .any(|s| s.starts_with("Aansluiting 1, draden per klem: ") && s.ends_with(" → 2")),
        "{nl:?}"
    );
    assert!(
        en.iter()
            .all(|s| !s.contains("max_conductors") && !s.contains("Some(")),
        "{en:?}"
    );

    // Accessories (Strip.accessories on -X1011) must resolve into `plan.devices` and `plan.device_tags`.
    let eb_copy = copy_of(&s, "EW-GEN-EB-1");
    let mut eb_doc: Value =
        serde_json::to_value(s.query().parts().get(Id::from_uuid(eb_copy)).unwrap()).unwrap();
    eb_doc["$k"] = json!("part");
    eb_doc["version"] = json!("1.0.1");
    eb_doc["description"] = json!("Updated end clamp");
    let eb_lib = stamp_lib_doc(eb_doc);
    let eb_plan = s.update_from_documents(&[eb_lib], &[]).expect("end clamp plan");
    assert!(
        eb_plan.device_tags.iter().any(|t| t == "-X1011"),
        "expected -X1011 in affected device_tags: {:?}",
        eb_plan.device_tags
    );
}

#[test]
fn project_properties_expose_editable_notice_and_company_name() {
    let mut s = common::sample();
    let catalogue = field_catalogue("project").expect("project field catalogue");
    let notice_spec = catalogue
        .iter()
        .find(|f| f.path == "[ew.company].notice")
        .expect("notice in catalogue");
    assert_eq!(
        notice_spec.route,
        EditRoute::Command {
            command: "project.company.set".into()
        }
    );

    let project_id = s.query().project().id.as_uuid();
    let sheet = s.property_sheet(&[project_id]);
    let rows: Vec<_> = sheet.sections.iter().flat_map(|x| &x.rows).collect();
    let notice_row = rows
        .iter()
        .find(|r| r.key == "project/[ew.company].notice")
        .expect("notice row on project sheet");
    assert_eq!(
        notice_row.route,
        EditRoute::Command {
            command: "project.company.set".into()
        }
    );
    let company_row = rows
        .iter()
        .find(|r| r.key == "project/derived.company_name")
        .expect("company_name row on project sheet");
    assert_eq!(company_row.path, "party.panel_builder.name");
    assert_eq!(
        company_row.route,
        EditRoute::Command {
            command: "project.company.set".into()
        }
    );

    let notice_cmd = s
        .layout_edit(&LayoutEdit {
            kind: "project".into(),
            target: project_id,
            others: Vec::new(),
            row: "[ew.company].notice".into(),
            text: "All rights reserved".into(),
        })
        .expect("notice layout_edit");
    assert_eq!(notice_cmd.name, "project.company.set");
    run(&mut s, &notice_cmd).expect("commit notice");

    let company_cmd = s
        .layout_edit(&LayoutEdit {
            kind: "project".into(),
            target: project_id,
            others: Vec::new(),
            row: "party.panel_builder.name".into(),
            text: "ACME Panels BV".into(),
        })
        .expect("company layout_edit");
    assert_eq!(company_cmd.name, "project.company.set");
    run(&mut s, &company_cmd).expect("commit company name");

    let sheet_after = s.property_sheet(&[project_id]);
    let rows_after: Vec<_> = sheet_after.sections.iter().flat_map(|x| &x.rows).collect();
    let notice_after = rows_after
        .iter()
        .find(|r| r.key == "project/[ew.company].notice")
        .unwrap();
    assert!(
        matches!(&notice_after.value, RowValue::One { text, .. } if text == "All rights reserved"),
        "{:?}",
        notice_after.value
    );
    let company_after = rows_after
        .iter()
        .find(|r| r.key == "project/derived.company_name")
        .unwrap();
    assert!(
        matches!(&company_after.value, RowValue::One { text, .. } if text == "ACME Panels BV"),
        "{:?}",
        company_after.value
    );
    assert!(
        s.query()
            .project()
            .parties
            .iter()
            .any(|p| p.role == PartyRole::PanelBuilder),
        "panel_builder party saved"
    );
}

/// The Cable form reads back every type its one wording (`ew_derive::cable_type_text`) writes (FT-2544): a written type in
/// mm², AWG or kcmil, with a green-yellow core or without, gives cores that word as the text typed; a cable's own type
/// is its own cores, an AWG cross-section, a foreign colour and a shield kept, and Apply on the form as it opens
/// changes nothing.
#[test]
fn the_cable_form_reads_back_the_type_it_writes() {
    let (project, mut records, lib) = common::sample_records();
    let cable = records
        .iter()
        .find_map(|r| match r {
            Record::Conductor(c) => Some(c.cable),
            _ => None,
        })
        .expect("a cable in the sample");
    // The cable's cores in AWG 20, the first of them a foreign colour, and a shield.
    let foreign: ew_schema::ColourSpec = serde_json::from_value(json!([{"foreign": "BR"}])).unwrap();
    let mut first = true;
    for r in &mut records {
        if let Record::Conductor(c) = r
            && c.cable == cable
        {
            c.csa = Some(ew_schema::Csa::Awg(20));
            if std::mem::take(&mut first) {
                c.colour = Some(foreign.clone());
            }
        }
    }
    let shield: ew_schema::Conductor = serde_json::from_value(json!({
        "id": Uuid::from_u128(0x5_1E1D).to_string(),
        "cable": cable.to_string(),
        "core": "SH",
        "shield": true
    }))
    .unwrap();
    records.push(Record::Conductor(shield));
    let s = common::session_of(project, records, lib);
    let words = |cores: &[ew_api::window::TypeCore]| {
        let cores: Vec<_> = cores.iter().filter(|c| !c.shield).collect();
        ew_derive::cable_type_text(cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())), None)
    };
    for typed in [
        "3G1.5",
        "4X0.75",
        "7G2.5",
        "2X AWG20",
        "3G AWG2/0",
        "4G 250 kcmil",
    ] {
        let (cores, part) = s.cable_type(None, &[], typed).expect(typed);
        assert_eq!((words(&cores), part), (typed.to_owned(), None));
    }
    // The cable as the form opens it: its type in AWG, read back as its own cores.
    let cable = cable.as_uuid();
    let wires: Vec<Uuid> = s.cable_wires(cable).into_iter().map(|(w, _)| w).collect();
    let form = s.cable_form(&wires);
    assert!(form.type_text.ends_with(" AWG20"), "{}", form.type_text);
    assert_eq!(form.type_text, s.cable_type_text(cable));
    let (cores, _) = s
        .cable_type(Some(cable), &wires, &form.type_text)
        .expect("its own type");
    assert_eq!(words(&cores), form.type_text);
    assert!(
        cores.iter().any(|c| c.colour.as_ref() == Some(&foreign)),
        "{cores:?}"
    );
    assert!(cores.iter().any(|c| c.shield && c.core == "SH"), "{cores:?}");
    assert_eq!(form.rows, s.cable_wires(cable), "every wire keeps its core");
    let command = s
        .cable_apply(
            Some(cable),
            None,
            &form.type_text,
            &form.rows,
            None,
            Some(form.pre_assembled),
        )
        .expect("the form as it opens applies");
    assert!(command.is_none(), "nothing changes");
}

/// A cable's type changed in the Cable form: its wires take the new type's cores, the cores the type does not name go
/// and those no wire takes are added, so the cable reads as the type typed, not as old and new cores together; a core
/// the type does not name that would keep its wire is refused in words.
#[test]
fn a_new_type_in_the_cable_form_takes_the_cores_it_does_not_name_away() {
    let (project, mut records, lib) = common::sample_records();
    let cable = records
        .iter()
        .find_map(|r| match r {
            Record::Conductor(c) => Some(c.cable),
            _ => None,
        })
        .expect("a cable in the sample");
    // The cable's cores named apart from every core a written type names.
    let mut n = 0;
    for r in &mut records {
        if let Record::Conductor(c) = r
            && c.cable == cable
        {
            n += 1;
            c.core = serde_json::from_value(json!(format!("W{n}"))).unwrap();
        }
    }
    let mut s = common::session_of(project, records, lib);
    let cable = cable.as_uuid();
    let rows = s.cable_wires(cable);
    let typed = format!("{}X AWG2/0", rows.len().max(2));
    // Named for its wires, as the form names them: the cable may be a sensor's lead, its maker's colours.
    let wires: Vec<Uuid> = rows.iter().map(|(w, _)| *w).collect();
    let (cores, _) = s.cable_type(Some(cable), &wires, &typed).expect("a written type");
    let refused = s
        .cable_apply(Some(cable), None, &typed, &rows, None, None)
        .expect_err("a wire left on a core the type does not name");
    assert_eq!(refused.key, "error-cable-core-not-in-type");
    assert_eq!(refused.args[0], rows[0].1);
    // The rows as the form gives them for the new type.
    let rows = s.assign_cores(&cores, &rows);
    let cmd = (s.cable_apply(Some(cable), None, &typed, &rows, None, None))
        .expect("the new type applies")
        .expect("a step");
    s.execute(&cmd).expect("the step");
    assert_eq!(s.cable_type_text(cable), typed);
    let held: Vec<String> = (s.query().conductors().iter())
        .filter(|(_, c)| c.cable.as_uuid() == cable)
        .map(|(_, c)| c.core.to_string())
        .collect();
    assert_eq!(held.len(), cores.len(), "{held:?}");
    assert!(
        held.iter().all(|h| cores.iter().any(|c| c.core == *h)),
        "{held:?}"
    );
    // A wire the form left without a core (a PE on a type without green-yellow) leaves the cable.
    let mut wired = s.cable_wires(cable);
    let mut given: Vec<_> = rows.into_iter().filter(|(_, core)| !core.is_empty()).collect();
    wired.sort();
    given.sort();
    assert_eq!(wired, given, "every wire on the core the form gave it");
}

/// The cable `cable`, every conductor and every connection's kind, and the number of devices: what a Cable form's Apply
/// may change.
fn cable_state(s: &Session, cable: Id<ew_schema::Device>) -> Value {
    let q = s.query();
    let conductors: Vec<Value> = (q.conductors().iter())
        .map(|(_, c)| serde_json::to_value(c).unwrap())
        .collect();
    let kinds: Vec<Value> = (q.connections().iter())
        .map(|(_, c)| serde_json::to_value(&c.kind).unwrap())
        .collect();
    json!({"cable": serde_json::to_value(q.devices().get(cable)).unwrap(), "conductors": conductors,
        "kinds": kinds, "devices": q.devices().iter().count()})
}

/// One press of Apply in the Cable form is one `cable.apply`: a new type that adds a core, with a length, is one undo
/// step and one redo step.
#[test]
fn the_cable_forms_apply_is_one_step() {
    let mut s = common::sample();
    let cable: Id<ew_schema::Device> = Id::from_uuid(s.resolve_reference("tag:-104W1").expect("-104W1"));
    let before = cable_state(&s, cable);
    let typed = "5G0.75";
    let (cores, _) = s
        .cable_type(Some(cable.as_uuid()), &[], typed)
        .expect("a written type");
    let rows = s.assign_cores(&cores, &s.cable_wires(cable.as_uuid()));
    let cmd = (s.cable_apply(
        Some(cable.as_uuid()),
        None,
        typed,
        &rows,
        Some(json!({"manual": 12_000_000_000_i64})),
        None,
    ))
    .expect("the form applies")
    .expect("a step");
    assert_eq!(cmd.name, "cable.apply");
    s.execute(&cmd).expect("applied");
    let after = cable_state(&s, cable);
    assert_ne!(after, before);
    assert_eq!(s.cable_type_text(cable.as_uuid()), typed);
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(
        cable_state(&s, cable),
        before,
        "one undo takes the whole Apply back"
    );
    s.redo(&ew_api::Origin::Gui).expect("redo");
    assert_eq!(cable_state(&s, cable), after, "one redo brings it again");
}

/// A cable part's number typed as the type of a cable that has another part gives the cable that part, in the same one
/// step: its cores agree with its part, so the check says nothing of them.
#[test]
fn a_part_number_in_the_cable_form_replaces_the_cables_part() {
    let mut s = common::sample();
    let cable: Id<ew_schema::Device> = Id::from_uuid(s.resolve_reference("tag:-101W1").expect("-101W1"));
    let before = cable_state(&s, cable);
    let part = |s: &Session| -> String {
        let q = s.query();
        let copy = q.devices().get(cable).unwrap().own_part().unwrap().part.copy;
        q.parts().get(copy).unwrap().item.part_number.to_string()
    };
    let typed = "EW-GEN-CBL-19";
    assert_ne!(part(&s), typed);
    let rows = s.cable_wires(cable.as_uuid());
    let (cores, _) = s
        .cable_type(Some(cable.as_uuid()), &[], typed)
        .expect("a part's number");
    let rows = s.assign_cores(&cores, &rows);
    let cmd = (s.cable_apply(Some(cable.as_uuid()), None, typed, &rows, None, None))
        .expect("the form applies")
        .expect("a step");
    s.execute(&cmd).expect("applied");
    assert_eq!(part(&s), typed);
    let findings = s
        .check(&ew_api::checks::DRAFTING, ew_api::checks::CheckMode::Online)
        .findings;
    let tag = "-101W1";
    let differ: Vec<String> = (findings.iter())
        .filter(|f| f.is_open() && f.rule == "EW-CORE-032" && f.message().contains(tag))
        .map(|f| f.message().to_string())
        .collect();
    assert_eq!(differ, Vec::<String>::new());
    // Applied again there is nothing to do.
    let again = s.cable_apply(Some(cable.as_uuid()), None, typed, &rows, None, None);
    assert!(again.expect("applies").is_none());
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(cable_state(&s, cable), before, "one step");
}

/// EW-CORE-032's fix gives a cable that lacks a core's cross-section its part again, and the cable takes its cores.
#[test]
fn the_fix_of_a_cables_cores_gives_it_the_cores_of_its_part() {
    const RULE: &str = "EW-CORE-032";
    let mut s = common::sample();
    let cable: Id<ew_schema::Device> = Id::from_uuid(s.resolve_reference("tag:-101W1").expect("-101W1"));
    let (core, was) = (s.query().conductors().iter())
        .find(|(_, c)| c.cable == cable && c.csa.is_some())
        .map(|(id, c)| (id, serde_json::to_value(&c.csa).expect("a csa")))
        .expect("a core with a cross-section");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "conductor", "targets": [core.to_string()], "path": "csa", "value": null}),
    );
    assert_eq!(crate::field_devices::fix(&mut s, RULE), "part.assign");
    let now = serde_json::to_value(&s.query().conductors().get(core).expect("the core").csa).expect("a csa");
    assert_eq!(now, was);
    let left = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    assert!(!left.findings.iter().any(|f| f.rule == RULE));
}

/// A refusal at any step of `cable.apply` leaves the project as it was: the steps before it are not kept.
#[test]
fn a_refused_step_of_the_cable_forms_apply_keeps_the_cable_as_it_was() {
    let mut s = common::sample();
    let cable: Id<ew_schema::Device> = Id::from_uuid(s.resolve_reference("tag:-104W1").expect("-104W1"));
    let (conductor, core) = (s.query().conductors().iter())
        .find(|(_, c)| c.cable == cable)
        .map(|(id, c)| (id, c.core.to_string()))
        .expect("a core of -104W1");
    let before = cable_state(&s, cable);
    let add = json!([{"core": "NEW"}]);
    let edit =
        json!([{"kind": "conductor", "targets": [conductor.to_string()], "path": "csa", "value": "1.5"}]);
    let at = |cable: Value, add: Value, edits: Value, delete: Value, length: Value| AnyCommand {
        name: "cable.apply".into(),
        params: json!({"cable": cable, "add": add, "edits": edits, "delete": delete, "length": length}),
    };
    let here = json!({"existing": cable.to_string()});
    let gone = json!([{"kind": "conductor", "id": Uuid::from_u128(7).to_string()}]);
    let cases = [
        // A new cable whose length does not read: not made.
        at(
            json!({"new": {"conductors": [{"core": "1"}]}}),
            json!([]),
            json!([]),
            json!([]),
            json!({"manual": "long"}),
        ),
        // A core the cable has already.
        at(
            here.clone(),
            json!([{"core": core}]),
            json!([]),
            json!([]),
            Value::Null,
        ),
        // The core added, then a value that does not read.
        at(
            here.clone(),
            add.clone(),
            json!([{"kind": "conductor", "targets": [conductor.to_string()], "path": "no_such_member", "value": "1.5"}]),
            json!([]),
            Value::Null,
        ),
        // The core added and the field set, then a core that is not there.
        at(here.clone(), add.clone(), edit.clone(), gone, Value::Null),
        // All of them, then a length that does not read.
        at(
            here.clone(),
            add.clone(),
            edit.clone(),
            json!([]),
            json!({"manual": "long"}),
        ),
    ];
    for cmd in &cases {
        // Refused by the step, not by the reading of the command's own parameters.
        match s.execute(cmd) {
            Err(ew_api::CmdError::InvalidParams { command, .. }) if command == "cable.apply" => {
                panic!("{}: its parameters do not read", cmd.params)
            }
            Err(_) => {}
            Ok(_) => panic!("refused: {}", cmd.params),
        }
        assert_eq!(cable_state(&s, cable), before, "{}", cmd.params);
    }
    // The steps before the refused one apply.
    s.execute(&at(
        here,
        add,
        edit,
        json!([]),
        json!({"manual": 5_000_000_000_i64}),
    ))
    .expect("the steps apply");
}

#[test]
fn cable_apply_preserves_shield_and_pair_conductors_on_new_cable() {
    let (project, records, mut lib) = common::sample_records();
    let part_uuid = Uuid::from_u128(0xABCD_0001);
    let mfr_copy = lib
        .iter()
        .find_map(|d| match d {
            LibDocument::Manufacturer(m) => Some((m.library_id, m.item_id)),
            _ => None,
        })
        .expect("manufacturer");
    let shielded_part = LibDocument::from_value(json!({
        "$k": "part",
        "id": part_uuid.hyphenated().to_string(),
        "library_id": project.id.to_string(),
        "item_id": Uuid::from_u128(0xABCD_0002).hyphenated().to_string(),
        "version": "1.0.0",
        "sha256": format!("sha256:{}", "ab".repeat(32)),
        "meta": {},
        "kind": "cable",
        "part_number": "SHIELD-2X2X0.5",
        "description": "Shielded twisted pair cable",
        "unit": "metre",
        "manufacturer": {
            "library": mfr_copy.0.to_string(),
            "item": mfr_copy.1.to_string(),
            "version_req": "^1"
        },
        "sections": {
            "cable": {"outer_diameter": 7_500_000},
            "cable_cores": [
                {"core": "1", "colour": ["WH"], "csa": {"awg": 20}, "pair": 1},
                {"core": "2", "colour": [{"foreign": "BR"}], "csa": {"awg": 20}, "pair": 1},
                {"core": "SHIELD", "shield": true}
            ]
        }
    }))
    .expect("valid cable part");
    lib.push(shielded_part);
    let s = common::session_of(project, records, lib);

    let (cores, resolved_part) = s.cable_type(None, &[], "SHIELD-2X2X0.5").expect("cable_type");
    assert_eq!(resolved_part, Some(part_uuid));
    assert_eq!(
        cores.iter().filter(|c| !c.shield).count(),
        2,
        "two non-shield signal cores"
    );
    assert!(
        cores.iter().any(|c| c.shield && c.core == "SHIELD"),
        "shield conductor is retained in cable_type so existing cables keep it too"
    );
    assert_eq!(cores[0].pair, Some(1));
    assert_eq!(cores[1].pair, Some(1));
    // An AWG cross-section and a colour outside the project's colour table are kept as the part stores them (FT-2544).
    assert_eq!(cores[0].csa, Some(ew_schema::Csa::Awg(20)));
    assert_eq!(
        serde_json::to_value(&cores[1].colour).unwrap(),
        json!([{"foreign": "BR"}])
    );

    let wire = s.query().connections().ids().next().unwrap().as_uuid();
    // The form's type list offers it, its size in AWG.
    let offered: Vec<(String, String)> = s
        .cable_type_offers(&[wire])
        .into_iter()
        .filter(|o| !matches!(o.fit, ew_api::window::CableFit::Skip(_)))
        .map(|o| (o.number, o.words))
        .collect();
    assert!(
        offered.contains(&(
            "SHIELD-2X2X0.5".to_owned(),
            "SHIELD-2X2X0.5 \u{b7} 2X AWG20 \u{b7} 1 2".to_owned()
        )),
        "{offered:?}"
    );
    let cmd = s
        .cable_apply(None, None, "SHIELD-2X2X0.5", &[(wire, "1".into())], None, None)
        .expect("cable_apply commands")
        .expect("a step");
    assert_eq!(cmd.name, "cable.apply");
    let create = &cmd.params["cable"]["new"];
    let conductors = create["conductors"].as_array().expect("conductors");
    assert!(
        conductors.iter().any(|c| c["core"] == "1" && c["pair"] == 1),
        "expected pair preserved on core 1: {conductors:#?}"
    );
    assert!(
        conductors
            .iter()
            .any(|c| c["core"] == "SHIELD" && c["shield"] == true),
        "expected SHIELD conductor preserved on cable.create: {conductors:#?}"
    );
    assert!(
        conductors
            .iter()
            .any(|c| c["core"] == "1" && c["csa"] == json!({"awg": 20}) && c["colour"] == json!(["WH"])),
        "the AWG cross-section on cable.create: {conductors:#?}"
    );
    assert!(
        conductors
            .iter()
            .any(|c| c["core"] == "2" && c["colour"] == json!([{"foreign": "BR"}])),
        "the foreign colour on cable.create: {conductors:#?}"
    );
}

#[test]
fn package_resolves_nl_to_nl_nl_and_job_with_plan_matches_package_job() {
    // The sample with one device taken off its panel, so the check before export finds something to say.
    let session = |language: Option<&str>| {
        let (mut project, mut records, lib) = common::sample_records();
        let placed = records.iter().find_map(|r| match r {
            Record::Placement(p) => Some(p.device),
            _ => None,
        });
        records.retain(|r| !matches!(r, Record::Placement(p) if Some(p.device) == placed));
        if let Some(language) = language {
            project.languages =
                Some(serde_json::from_value(json!({"source": language, "others": []})).unwrap());
        }
        common::session_of(project, records, lib)
    };
    let s = session(Some("nl"));
    let ask = PackageAsk {
        date: Some(ew_api::output::PdfDate::ymd(2026, 11, 27)),
        ..PackageAsk::default()
    };
    let plan = s.package_plan(&ask);
    let from_plan = s
        .package_job_with_plan(&ask, plan)
        .expect("job with plan")
        .run(None)
        .expect("run");
    let direct = s.package_job(&ask).expect("direct job").run(None).expect("run");
    assert_eq!(from_plan.bytes, direct.bytes);

    // A project in "nl" writes its package in Dutch: Contents is Inhoud.txt, and the check's findings are its Dutch
    // messages, not the English ones.
    let manifest_of = |bytes: &[u8]| -> (Vec<String>, Value) {
        let entries = ew_zip::read(bytes, &ZipLimits::default()).expect("ZIP");
        let names = entries.iter().map(|e| e.name.clone()).collect();
        let manifest =
            serde_json::from_slice(&entries.iter().find(|e| e.name == "manifest.json").unwrap().data)
                .unwrap();
        (names, manifest)
    };
    let (names, manifest) = manifest_of(&from_plan.bytes);
    assert!(names.iter().any(|n| n == "Inhoud.txt"), "{names:?}");
    let english = session(None).package_job(&ask).unwrap().run(None).unwrap();
    let (_, en_manifest) = manifest_of(&english.bytes);
    let first = &manifest["findings"][0];
    assert!(first["rule"].is_string(), "{manifest:#}");
    assert_eq!(first["rule"], en_manifest["findings"][0]["rule"], "{manifest:#}");
    assert_ne!(
        first["message"], en_manifest["findings"][0]["message"],
        "expected nl -> nl-NL check messages rather than en-GB fallback"
    );
}

#[test]
fn unplaced_secondary_rows_name_their_part_and_gland_diagnostics_report_reasons() {
    let (project, mut records, lib) = common::sample_records();
    let probe = common::session_of(project.clone(), records.clone(), lib.clone());
    // A door coupling handle beside the breaker: a part use that goes in a cut-out is one to place.
    let aux_part = copy_of(&probe, "EW-GEN-HDL-1");
    let mut handle_dev = None;
    for r in &mut records {
        if let Record::Device(d) = r
            && ew_derive::short_tag(&probe.query(), d.id) == "-102F1"
        {
            d.parts
                .push(serde_json::from_value(json!({"part": {"copy": aux_part}, "qty": "1"})).unwrap());
            handle_dev = Some(d.id);
        }
    }
    let handle_dev = handle_dev.expect("-102F1");
    // Remove placements of -102F1 so both parts are unplaced.
    records.retain(|r| !matches!(r, Record::Placement(p) if p.device == handle_dev));
    let s = common::session_of(project, records, lib);

    let nav = s.navigator_table(NavKind::Unplaced);
    let dev_nodes: Vec<_> = nav
        .nodes
        .iter()
        .filter(|n| n.records.first() == Some(&handle_dev.as_uuid()))
        .collect();
    // The device's row stands for the device; the row of its second part use names that part, which Enter and a drag
    // place, as a record of its own kind, so the row selects the device alone.
    let rows: Vec<(Vec<_>, Vec<String>)> = dev_nodes
        .iter()
        .map(|n| (n.records.clone(), n.kinds.clone()))
        .collect();
    assert!(
        rows.contains(&(vec![handle_dev.as_uuid()], Vec::new())),
        "{rows:?}"
    );
    assert!(
        rows.contains(&(
            vec![handle_dev.as_uuid(), aux_part],
            vec!["device".to_owned(), "part".to_owned()]
        )),
        "{rows:?}"
    );

    // Gland diagnostics: plate gives wrong_surface_kind, bottom wall gives waiting matching waiting_glands.
    let q = s.query();
    let plate = q
        .table::<ew_schema::MountingSurface>()
        .iter()
        .find(|(_, m)| m.kind == SurfaceKind::Plate)
        .map(|(id, _)| id.as_uuid())
        .expect("plate surface");
    let bottom = q
        .table::<ew_schema::MountingSurface>()
        .iter()
        .find(|(_, m)| m.kind == SurfaceKind::Bottom)
        .map(|(id, _)| id.as_uuid());
    drop(q);
    let plate_diag = s.gland_diagnostics(plate);
    assert_eq!(plate_diag.wrong_surface_kind, Some(SurfaceKind::Plate));
    assert!(!plate_diag.no_cables_in_project);
    if let Some(bottom_id) = bottom {
        let diag = s.gland_diagnostics(bottom_id);
        assert_eq!(diag.wrong_surface_kind, None);
        assert_eq!(diag.waiting, s.waiting_glands(bottom_id));
    }
}

/// The Cable forms open with the length in the project's own decimal mark, so that OK on a form left as it opened reads
/// it one way: 1.275 m stands as `1,275` in a project with a decimal comma.
#[test]
fn the_cable_forms_show_a_length_in_the_projects_mark() {
    let mut s = common::sample();
    let comma = json!({"member": "languages", "value": {"source": "en-GB", "decimal_separator": "comma"}});
    common::run_cmd(&mut s, "project.settings.set", comma);
    let named = |s: &Session, r: &str| s.resolve_reference(r).unwrap_or_else(|e| panic!("{r}: {e:?}"));
    let (motor, bus) = (named(&s, "tag:-103W1"), named(&s, "tag:-105W1"));
    let on_bus = |c: &ew_schema::Connection| matches!(&c.kind, ew_schema::ConnectionKind::Bus(l) if l.cable.map(|c| c.as_uuid()) == Some(bus));
    let line = (s.query().connections().iter())
        .find(|(_, c)| on_bus(c))
        .map(|(id, _)| id.as_uuid())
        .expect("the bus line in its cable");
    for cable in [motor, bus] {
        let typed = s
            .parse_field_input("device", "cable.length", "1275 mm")
            .expect("a length");
        let set = json!({"kind": "device", "targets": [cable.to_string()], "path": "cable.length", "value": typed.value});
        common::run_cmd(&mut s, "fields.set", set);
    }
    let wires: Vec<Uuid> = s.cable_wires(motor).into_iter().map(|(w, _)| w).collect();
    for shown in [s.cable_form(&wires).length, s.bus_cable_form(&[line]).length] {
        assert_eq!(shown, "1,275");
        assert_eq!(ew_api::output::two_readings(&shown, s.decimal_comma()), None);
    }
}
