// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed ports of a valve and what gives them a plug (doc 11 §8.4 rules 7 to 12 and 23), with plugs and cylinders
//! of a person's own; what the check says of a plug, a blanking plate, a cylinder without a magnet and a sensor wired
//! out of the project.

use ew_api::output::{NavKind, PropRow, RowExport, RowValue, row_export};
use ew_api::plugs::as_fix;
use ew_api::{AssignMode, PartOfferQuery, PartPick, PartTarget, Session};
use ew_ids::{Id, Uuid};
use ew_schema::{Connection, ConnectionKind, Endpoint, LibDocument, Record};
use serde_json::{Value, json};

use crate::common::{run_cmd as run, sample, sample_records, session_of};
use crate::drive_cylinder::{drive, own_part, own_part_with};
use crate::regulator::{findings, function};

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

/// `text` in Dutch.
fn dutch(text: &ew_api::Text) -> String {
    ew_api::catalogue().text_or_english(text, "nl-NL")
}

/// The port row of the port `port` in the Properties of `device`, and its value in words.
fn port_row(s: &Session, device: Uuid, port: &str) -> (PropRow, String) {
    let sheet = s.property_sheet(&[device]);
    let row = (sheet.sections.into_iter().flat_map(|x| x.rows))
        .find(|r| {
            r.key.starts_with("device/derived.port[")
                && matches!(&r.value, RowValue::One { json, .. } if json["designation"] == port)
        })
        .unwrap_or_else(|| panic!("port {port}"));
    let words = (row.words.iter().map(ew_api::Text::english)).collect::<Vec<_>>();
    let words = words.join(PropRow::BETWEEN_WORDS);
    (row, words)
}

fn close(s: &mut Session, function: Uuid, idx: u16, closure: Option<&str>) {
    let mut params = json!({"function": function.to_string(), "idx": idx});
    if let Some(kind) = closure {
        params["closure"] = json!({"kind": kind});
    }
    run(s, "fluid.port.close", params);
}

/// The plugs that close the ports 2 and 4 of `valve`, by their numbers; `None` for a port that is open.
fn plugged(s: &Session, function: Uuid) -> Vec<Option<String>> {
    let q = s.query();
    [1, 3]
        .map(|idx| {
            let closed = s.closed_port(function, idx)?;
            let part = closed.part.and_then(|p| q.parts().get(p.copy).cloned());
            Some(part.map_or_else(String::new, |p| p.item.part_number.as_str().to_owned()))
        })
        .to_vec()
}

/// Rule 7 and 8: the ports closed together take the plug that fits their push-in size, the person's own before the
/// starter's; where none fits, or the port's part names no size, they are closed without one, and the words say why.
#[test]
fn a_closed_port_gets_the_plug_that_fits_or_says_why_not() {
    let mut s = sample();
    let f = function(&s, device(&s, "-201K1-Q3"));
    let ports = [(f, 1), (f, 3)];
    let closed_with = |s: &mut Session| {
        let closes = s.close_ports(&ports);
        let all = json!({"fixes": closes.iter().map(as_fix).collect::<Vec<_>>()});
        run(s, "check.fix_all", all);
        let words: Vec<String> = s
            .closed_words(&closes)
            .iter()
            .map(ew_api::Text::english)
            .collect();
        words.join(" ")
    };
    for idx in [1, 3] {
        close(&mut s, f, idx, None);
    }
    assert_eq!(
        closed_with(&mut s),
        "Plugged ports 2 and 4 of -201K1-Q3 with EW-GEN-STP-2."
    );
    let own = own_part(&mut s, "EW-GEN-STP-2", "AAA-PLUG", 21);
    assert_eq!(
        closed_with(&mut s),
        "Plugged ports 2 and 4 of -201K1-Q3 with AAA-PLUG."
    );
    assert!(s.query().parts().get(own).is_some());
    assert_eq!(
        plugged(&s, f),
        [Some("AAA-PLUG".to_owned()), Some("AAA-PLUG".to_owned())]
    );
    // Terminals with push-in ports of 7 mm, for which nobody has a plug, and with ports that name no size.
    for (od, said) in [
        (
            Some(ew_units::Nm(7_000_000)),
            "Plugged ports 2 and 4 of -201K1-Q3. No plug part fits a push-in port of 7 mm. Make one in Parts, then use Propose fittings… to assign it.",
        ),
        (
            None,
            "Plugged ports 2 and 4 of -201K1-Q3. The part has no thread or push-in size for these ports. Enter one in Parts.",
        ),
    ] {
        let (project, records, mut lib) = sample_records();
        for doc in &mut lib {
            if let LibDocument::Part(c) = doc
                && c.item.part_number.as_str().starts_with("EX-")
                && let Some(fluid) = &mut c.item.sections.fluid
            {
                for p in &mut fluid.ports {
                    (p.thread, p.push_in_od) = (None, od);
                }
            }
        }
        // The plugs keep their own sizes in the starter library, which the session searches too.
        let mut s = session_of(project, records, lib);
        let f = function(&s, device(&s, "-201K1-Q3"));
        for idx in [1, 3] {
            close(&mut s, f, idx, None);
        }
        assert_eq!(closed_with(&mut s), said);
        assert_eq!(plugged(&s, f), [Some(String::new()), Some(String::new())]);
    }
}

/// Rule 10: Properties say what closes a port and what stands behind it, also without a part; Choose plug… offers the
/// plugs alone, says which do not fit and gives the port the one chosen, a plug of one's own that does not fit too.
#[test]
fn a_closed_port_s_row_names_its_plug_and_takes_another() {
    let mut s = sample();
    let valve = device(&s, "-201K1-Q3");
    let f = function(&s, valve);
    let (row, words) = port_row(&s, valve, "2");
    assert_eq!(
        words,
        "closed with plug EW-GEN-STP-2 · behind it Compressed air, 6 bar"
    );
    let RowValue::One { json, .. } = &row.value else {
        panic!("{row:?}");
    };
    assert_eq!(
        json["closed"],
        json!({"function": f.to_string(), "idx": 1, "plug": true})
    );
    close(&mut s, f, 1, Some("plug"));
    assert_eq!(
        port_row(&s, valve, "2").1,
        "closed with a plug, no part · behind it Compressed air, 6 bar"
    );
    close(&mut s, f, 1, Some("silencer"));
    assert_eq!(
        port_row(&s, valve, "2").1,
        "closed with a silencer, no part · behind it Compressed air, 6 bar"
    );
    close(&mut s, f, 1, None);
    let (row, words) = port_row(&s, valve, "2");
    assert_eq!(words, "Compressed air, 6 bar");
    assert!(matches!(&row.value, RowValue::One { json, .. } if json.get("closed").is_none()));

    close(&mut s, f, 1, Some("plug"));
    let own = own_part_with(&mut s, "EW-GEN-STP-1", "OWN-PLUG-M5", 24, |doc| {
        doc["sections"]["fluid"]["ports"][0]["thread"] = json!("M5");
    });
    let target = PartTarget::Port { function: f, idx: 1 };
    let offers = s.part_offers(&PartOfferQuery {
        plugs: true,
        ..PartOfferQuery::default()
    });
    let mut numbers: Vec<&str> = offers.iter().map(|o| o.part_number.as_str()).collect();
    numbers.sort_unstable();
    assert_eq!(numbers, ["EW-GEN-STP-1", "EW-GEN-STP-2", "OWN-PLUG-M5"]);
    let why = |number: &str| {
        let offer = offers.iter().find(|o| o.part_number == number).expect(number);
        s.plug_misfit_text(&target, &offer.pick).map(|t| t.english())
    };
    assert_eq!(why("EW-GEN-STP-2"), None);
    assert_eq!(
        why("OWN-PLUG-M5").as_deref(),
        Some("It is a plug for port thread M5, but this is a push-in port of 6 mm.")
    );
    let choose = s
        .part_pick_command(&target, &PartPick::Held(own.as_uuid()))
        .expect("the choice");
    run(&mut s, &choose.name, choose.params);
    assert_eq!(
        port_row(&s, valve, "2").1,
        "closed with plug OWN-PLUG-M5 · behind it Compressed air, 6 bar"
    );
    let cylinder = own_part(&mut s, "EW-GEN-CYL-1", "OWN-CYL-21", 25);
    assert!(
        s.part_pick_command(&target, &PartPick::Held(cylinder.as_uuid()))
            .is_err(),
        "a cylinder closes no port"
    );
}

/// Rule 11: a tube drawn to a closed port opens it in the same step and says so, whatever closed it; Undo brings both
/// back, and the finding on the open port never comes in between.
#[test]
fn a_tube_drawn_to_a_closed_port_opens_it() {
    let mut s = sample();
    let (q3, q4) = (device(&s, "-201K1-Q3"), device(&s, "-201K1-Q4"));
    let (a, b) = (function(&s, q3), function(&s, q4));
    close(&mut s, b, 3, Some("silencer"));
    let draw = json!({"a": {"cp": {"function": a.to_string(), "idx": 1}},
        "b": {"cp": {"function": b.to_string(), "idx": 3}}, "kind": {"fluid": {"line_kind": "working"}}});
    let before = s.history().cursor();
    let receipt = run(&mut s, "connection.draw", draw);
    let said: Vec<String> = receipt
        .outcome
        .notices
        .iter()
        .map(ew_api::Text::english)
        .collect();
    for sentence in [
        "The plug in port 2 of -201K1-Q3 is removed because a tube now starts there",
        "The silencer in port 4 of -201K1-Q4 is removed because a tube now starts there",
    ] {
        assert!(
            said.iter().any(|t| t.trim_end_matches('.') == sentence),
            "{sentence} in {said:?}"
        );
    }
    assert!(s.closed_port(a, 1).is_none() && s.closed_port(b, 3).is_none());
    assert!(s.closed_port(a, 3).is_some(), "the port beside it stays closed");
    assert_eq!(s.history().cursor(), before + 1, "one undo step");
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert!(s.closed_port(a, 1).is_some() && s.closed_port(b, 3).is_some());
}

/// Rule 7: Drive a cylinder with a single-acting one of a person's own closes the valve's second port with the plug
/// that fits.
#[test]
fn drive_closes_the_second_port_with_the_plug_that_fits() {
    let mut s = sample();
    let q3 = device(&s, "-201K1-Q3");
    let f = function(&s, q3);
    for idx in [1, 3] {
        close(&mut s, f, idx, None);
    }
    let cylinder = own_part(&mut s, "EW-GEN-CYL-2", "OWN-CYL-22", 26);
    let cmd = s
        .drive_command(drive(Id::from_uuid(q3), Some(cylinder)))
        .expect("composed");
    run(&mut s, &cmd.name, cmd.params);
    assert_eq!(
        plugged(&s, f),
        [Some("EW-GEN-STP-2".to_owned()), None],
        "4 has the tube"
    );
    // The plug that stands in the port already stays, whatever a person chose there.
    s.undo(&ew_api::Origin::Gui).expect("undo");
    let own = own_part_with(&mut s, "EW-GEN-STP-1", "OWN-PLUG-M5", 32, |_| {});
    let closure = json!({"kind": "plug", "part": own.to_string()});
    let params = json!({"function": f.to_string(), "idx": 1, "closure": closure});
    run(&mut s, "fluid.port.close", params);
    let cmd = s
        .drive_command(drive(Id::from_uuid(q3), Some(cylinder)))
        .expect("composed");
    run(&mut s, &cmd.name, cmd.params);
    assert_eq!(plugged(&s, f), [Some("OWN-PLUG-M5".to_owned()), None]);
}

/// Rule 12: plugs without a part are named once for the device, a blanking plate without one as any device is; the
/// parts take both findings away.
#[test]
fn what_closes_something_and_has_no_part_is_named() {
    let mut s = sample();
    let f = function(&s, device(&s, "-201K1-Q3"));
    assert_eq!(findings(&s, "EW-FL-027"), Vec::<String>::new());
    close(&mut s, f, 1, Some("plug"));
    assert_eq!(
        findings(&s, "EW-FL-027"),
        [
            "-201K1-Q3: the plug in port 2 has no part and is not on a parts list. Use Propose fittings… to choose a part."
        ]
    );
    close(&mut s, f, 3, Some("plug"));
    assert_eq!(
        findings(&s, "EW-FL-027"),
        [
            "-201K1-Q3: the plugs in ports 2 and 4 have no part and are not on a parts list. Use Propose fittings… to choose their parts."
        ]
    );
    let closes = s.close_ports(&[(f, 1), (f, 3)]);
    run(
        &mut s,
        "check.fix_all",
        json!({"fixes": closes.iter().map(as_fix).collect::<Vec<_>>()}),
    );
    assert_eq!(findings(&s, "EW-FL-027"), Vec::<String>::new());

    let without = findings(&s, "EW-CORE-041").len();
    let terminal = device(&s, "-201K1");
    let occupancy =
        |occupancy: Value| json!({"module": terminal.to_string(), "position": 4, "occupancy": occupancy});
    run(&mut s, "valve.set_occupancy", occupancy(json!("empty")));
    run(&mut s, "valve.set_occupancy", occupancy(json!({"blank": {}})));
    let said = findings(&s, "EW-CORE-041");
    assert_eq!(said.len(), without + 1, "{said:?}");
    assert!(
        said.iter()
            .any(|t| t.contains("-201K1-Q4 has no part, so it cannot be ordered from the parts list")),
        "{said:?}"
    );
}

/// A blanking plate takes a part that can be one: a cylinder, a ferrule and a cable cannot stand there, and
/// `part.assign` refuses them in the dialog's words; a part of a person's own without a function can.
#[test]
fn a_blanking_plate_is_offered_what_can_be_one() {
    let mut s = sample();
    let terminal = device(&s, "-201K1");
    let occupancy =
        |occupancy: Value| json!({"module": terminal.to_string(), "position": 4, "occupancy": occupancy});
    run(&mut s, "valve.set_occupancy", occupancy(json!("empty")));
    run(&mut s, "valve.set_occupancy", occupancy(json!({"blank": {}})));
    let plate = device(&s, "-201K1-Q4");
    let own = own_part_with(&mut s, "EW-GEN-HDL-1", "OWN-PLATE", 27, |_| {});
    let target = PartTarget::Devices {
        devices: vec![plate],
        mode: AssignMode::Own,
    };
    let offers = s.part_offers(&PartOfferQuery {
        devices: vec![plate],
        ..PartOfferQuery::default()
    });
    let why = |number: &str| {
        let offer = offers.iter().find(|o| o.part_number == number).expect(number);
        s.own_kind_text(&target, &offer.pick).map(|t| t.english())
    };
    for number in [
        "EW-GEN-CYL-3",
        "EW-GEN-FER-0.5",
        "EW-GEN-STP-2",
        "EW-GEN-FIT-6",
        "EW-GEN-TUB-6",
    ] {
        assert_eq!(
            why(number).as_deref(),
            Some("A part of another kind: -201K1-Q4 is a blanking plate"),
            "{number}"
        );
    }
    assert_eq!(why("OWN-PLATE"), None);
    let assign =
        |part: Uuid| json!({"devices": [plate.to_string()], "part": part.to_string(), "mode": "replace_all"});
    let held = {
        let q = s.query();
        let mut parts = q.parts().iter();
        parts
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-CYL-3")
            .expect("held")
            .0
            .as_uuid()
    };
    let refused = s.execute(&ew_api::AnyCommand {
        name: "part.assign".into(),
        params: assign(held),
    });
    let refused = refused.expect_err("a cylinder is no plate").to_string();
    assert!(refused.contains("-201K1-Q4 is a blanking plate"), "{refused}");
    run(&mut s, "part.assign", assign(own.as_uuid()));
    assert!(
        !findings(&s, "EW-CORE-041")
            .iter()
            .any(|t| t.contains("-201K1-Q4"))
    );
}

/// Rule 20: a sensor on a plain double-acting cylinder is named, an information; of a magnetic one, and of a
/// single-acting one, of which the program knows nothing, it says nothing.
#[test]
fn a_sensor_on_a_cylinder_drawn_without_a_magnet_is_named() {
    let mut s = sample();
    assert_eq!(
        findings(&s, "EW-FL-028"),
        Vec::<String>::new(),
        "the sample's cylinders are magnetic"
    );
    let q3 = Id::from_uuid(device(&s, "-201K1-Q3"));
    let sensor = own_part(&mut s, "EW-GEN-CYS-1", "OWN-CYS-28", 28);
    for (n, starter, number, named) in [
        (29, "EW-GEN-CYL-1", "OWN-CYL-29", true),
        (30, "EW-GEN-CYL-2", "OWN-CYL-30", false),
        (31, "EW-GEN-CYL-3", "OWN-CYL-31", false),
    ] {
        let cylinder = own_part(&mut s, starter, number, n);
        let mut cmd = drive(q3, Some(cylinder));
        cmd.sensors = vec![ew_schema::SensorPosition::Retracted];
        cmd.sensor_part = Some(sensor);
        let cmd = s.drive_command(cmd).expect("composed");
        run(&mut s, &cmd.name, cmd.params);
        let said = findings(&s, "EW-FL-028");
        if named {
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(
                said[0].ends_with(
                    ", which is drawn without a magnetic piston. A magnetic sensor does not switch there."
                ),
                "{said:?}"
            );
        } else {
            assert_eq!(said, Vec::<String>::new(), "{starter}");
        }
        s.undo(&ew_api::Origin::Gui).expect("undo");
    }
}

/// A cylinder sensor wired to terminals that lead to nothing in this project is not "not connected": the check says
/// where its signal leaves the project, an information without a fix that would give it a second way, and the actuator
/// list and Properties name the terminals. With its signal wire gone as well it reaches nothing.
#[test]
fn a_sensor_wired_out_of_the_project_says_where_it_leaves() {
    let mut s = sample();
    let m1 = device(&s, "-201M1");
    let sensor = crate::cylinder_sensors::mounted(&s.query(), Id::from_uuid(m1))[0].1;
    let tag = ew_derive::short_tag(&s.query(), sensor);
    // The wire on the far side of the terminal the sensor's signal comes to.
    let wire = |s: &Session| -> Uuid {
        let q = s.query();
        let on = |e: &Endpoint, tag: &str| match e {
            Endpoint::Cp(f, _) => (q.functions().get(*f).and_then(|f| f.device))
                .is_some_and(|d| ew_derive::short_tag(&q, d).starts_with(tag)),
            _ => false,
        };
        let card = |e: &Endpoint| !on(e, "-X1041");
        let far = |c: &Connection| {
            matches!(c.kind, ConnectionKind::Wire)
                && ((on(&c.a, "-X1041:4") && card(&c.b)) || (on(&c.b, "-X1041:4") && card(&c.a)))
        };
        (q.connections().iter())
            .find(|(_, c)| far(c))
            .expect("the wire to the card")
            .0
            .as_uuid()
    };
    let cut = wire(&s);
    run(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "connection", "id": cut.to_string()}]}),
    );
    assert_eq!(ew_derive::sensor_input(&s.query(), sensor), None);
    let said = findings(&s, "EW-FL-017");
    assert_eq!(
        said,
        [format!(
            "{tag} (retracted on -201M1) is wired to -X1041:4, but from there it is not connected to an input in this project. \
             Wire those terminals to an input, unless another control reads the sensor."
        )]
    );
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let found = check
        .findings
        .iter()
        .find(|f| f.rule == "EW-FL-017")
        .expect("the finding");
    assert!(found.fix.is_none(), "{:?}", found.fix);
    assert_eq!(found.severity, ew_api::checks::Severity::Info);
    let list = row_export(&s.query(), &RowExport::Kind("actuator_list".to_owned()), None).expect("the list");
    assert!(list.csv.contains(",to +CAB-X1041:4,"), "{}", list.csv);
    assert!(!list.csv.contains("not connected"), "{}", list.csv);

    // Its supply leaves the project too: nothing here says that those pins are no signal. Its signal wire forgotten
    // is then no signal that leaves, but a sensor without an input.
    let cut = |s: &mut Session, all: bool| {
        let doomed: Vec<Value> = {
            let q = s.query();
            let of = |e: &Endpoint| match e {
                Endpoint::Cp(f, _) => q.functions().get(*f).and_then(|f| f.device),
                _ => None,
            };
            let name = |e: &Endpoint| of(e).map_or_else(String::new, |d| ew_derive::short_tag(&q, d));
            let doomed = |c: &Connection| {
                let ends = [(&c.a, &c.b), (&c.b, &c.a)];
                (ends.iter()).any(|(at, other)| {
                    if all {
                        ["-X1041:3", "-X1041:4", "-X1041:5"].contains(&name(at).as_str())
                            && of(other) != Some(sensor)
                    } else {
                        name(at) == "-X1041:4" && of(other) == Some(sensor)
                    }
                })
            };
            (q.connections().iter())
                .filter(|(_, c)| doomed(c))
                .map(|(id, _)| json!({"kind": "connection", "id": id.to_string()}))
                .collect()
        };
        assert!(!doomed.is_empty());
        run(s, "edit.delete", json!({"targets": doomed}));
    };
    cut(&mut s, true);
    let said = findings(&s, "EW-FL-017");
    assert!(said[0].contains("is wired to -X1041:3,4,5, but"), "{said:?}");
    cut(&mut s, false);
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let found = check
        .findings
        .iter()
        .find(|f| f.rule == "EW-FL-017")
        .expect("the finding");
    assert_eq!(
        found.severity,
        ew_api::checks::Severity::Warning,
        "{:?}",
        found.message()
    );
    assert!(
        found.message().contains("is not connected to an input"),
        "{:?}",
        found.message()
    );
}

/// Rule 13 of §7.1: what Drive a cylinder took away, the plugs of the valve's ports, is said before what a person does
/// next with its sensors.
#[test]
fn drive_says_that_the_plugs_go_before_what_to_do_with_the_sensors() {
    let mut s = sample();
    let q3 = Id::from_uuid(device(&s, "-201K1-Q3"));
    let sensor = own_part(&mut s, "EW-GEN-CYS-1", "OWN-CYS-41", 41);
    let cylinder = own_part(&mut s, "EW-GEN-CYL-3", "OWN-CYL-42", 42);
    let mut cmd = drive(q3, Some(cylinder));
    cmd.sensors = vec![
        ew_schema::SensorPosition::Retracted,
        ew_schema::SensorPosition::Extended,
    ];
    cmd.sensor_part = Some(sensor);
    let cmd = s.drive_command(cmd).expect("composed");
    let receipt = run(&mut s, &cmd.name, cmd.params);
    let said: Vec<String> = (receipt.outcome.notices.iter())
        .map(ew_api::Text::english)
        .collect();
    let at = |words: &str| {
        let at = said.iter().position(|t| t.contains(words));
        at.unwrap_or_else(|| panic!("{words} in {said:?}"))
    };
    assert!(
        at("The plugs in ports") < at("Connect each to an input"),
        "{said:?}"
    );
}

/// A fluid port is a "poort" wherever Dutch names one: in Properties as in the menus and the messages.
#[test]
fn a_fluid_port_has_one_dutch_word() {
    let s = sample();
    let (row, _) = port_row(&s, device(&s, "-201K1-Q3"), "2");
    let label = row.label.text().expect("a word of the program's");
    assert_eq!(
        (label.english(), dutch(label)),
        ("Port 2".to_owned(), "Poort 2".to_owned())
    );
}

/// Rule 23: the line to a fitting screwed into a port is headed "Screwed in" with where it stands, and its empty Tube
/// number says what makes it a tube; a length typed there makes it one. Rule 22: the Tube table's notes name it.
#[test]
fn a_fitting_screwed_into_a_port_is_called_no_tube() {
    // The sample's silencers stand on tubes of their own: without those they are screwed into their ports.
    let (project, mut records, lib) = sample_records();
    for r in &mut records {
        if let Record::Connection(c) = r
            && let ConnectionKind::Fluid(line) = &mut c.kind
        {
            line.tube = Default::default();
            line.length = ew_schema::LengthSource::Missing;
        }
    }
    let mut s = session_of(project, records, lib);
    let (line, fitting, port) = {
        let q = s.query();
        let mut lines = q.connections().iter();
        let found = lines.find_map(|(id, c)| Some((id.as_uuid(), ew_derive::port_mounted(&q, c)?)));
        let (line, joint) = found.expect("the sample's silencers");
        (
            line,
            ew_derive::short_tag(&q, ew_derive::port_device(&q, joint.end).expect("a silencer")),
            ew_derive::cp_label(&q, joint.port),
        )
    };
    let sheet = s.property_sheet(&[line]);
    let (title, place) = sheet.header.thing.clone().expect("what it is");
    assert_eq!(title.english(), "Screwed in");
    let (of, name) = port.rsplit_once(':').expect("a port");
    assert_eq!(place.english(), format!("{fitting} in port {name} of {of}"));
    let number = |s: &Session| {
        let sheet = s.property_sheet(&[line]);
        let row = sheet
            .sections
            .into_iter()
            .flat_map(|x| x.rows)
            .find(|r| r.key == "connection/derived.number");
        (row.expect("Tube number").words.first()).map(ew_api::Text::english)
    };
    assert_eq!(
        number(&s).as_deref(),
        Some(
            "none, because the device is mounted directly in the port. Add a tube part or a length to make it a tube."
        )
    );
    let notes = |s: &Session| -> Vec<String> {
        s.table_notes(NavKind::Tubes)
            .iter()
            .map(ew_api::Text::english)
            .collect()
    };
    let screwed = format!("{fitting} in {port}");
    let names = |s: &Session| {
        let notes = notes(s);
        notes
            .iter()
            .any(|n| n.starts_with("Screwed into the port, no tube: ") && n.contains(&screwed))
    };
    assert!(names(&s), "{:?}", notes(&s));
    assert!(s.table_notes(NavKind::Media).is_empty());
    run(
        &mut s,
        "fluid.length.set",
        json!({"lines": [line.to_string()], "length": 1_200_000_000}),
    );
    assert_eq!(number(&s), None, "a tube has a number of its own");
    assert_eq!(s.property_sheet(&[line]).header.thing, None);
    assert!(!names(&s), "{:?}", notes(&s));
}

/// The hole table names the cabinet of each surface once the holes of two stand in it, so that two mounting plates do
/// not have one name; with one cabinet it has the surface's word alone.
#[test]
fn the_hole_table_of_two_cabinets_names_them() {
    let surfaces = |s: &Session| -> std::collections::BTreeSet<String> {
        let csv = (row_export(&s.query(), &RowExport::Kind("hole_table".to_owned()), None))
            .expect("the hole table")
            .csv;
        csv.lines()
            .filter_map(|l| l.strip_prefix("data,"))
            .filter_map(|l| l.split(',').next().map(str::to_owned))
            .collect()
    };
    let one = surfaces(&sample());
    assert!(
        !one.is_empty() && one.iter().all(|w| !w.contains("-UC1")),
        "{one:?}"
    );
    // The door on a cabinet of its own.
    let (project, mut records, lib) = sample_records();
    let mut second = (records.iter())
        .find_map(|r| match r {
            Record::Enclosure(e) => Some(e.clone()),
            _ => None,
        })
        .expect("the cabinet");
    second.id = Id::from_uuid(Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0e01));
    for r in &mut records {
        if let Record::MountingSurface(m) = r
            && m.kind == ew_schema::SurfaceKind::Door
        {
            m.enclosure = second.id;
        }
    }
    records.push(Record::Enclosure(second));
    let two = surfaces(&session_of(project, records, lib));
    assert_eq!(two.len(), one.len(), "{two:?}");
    assert!(two.iter().all(|w| w.starts_with("-UC1 ")), "{two:?}");
}

/// The cut list's order length of a tube is what the parts list orders of it, the tubes cut on site with it, and says
/// how many those are.
#[test]
fn a_tube_s_order_length_counts_the_tubes_cut_on_site() {
    let s = sample();
    let csv = |kind: &str| {
        (row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None))
            .expect("the list")
            .csv
    };
    let cut = csv("tube_cut_list");
    let order = cut
        .lines()
        .find(|l| l.contains("Order length"))
        .expect("the order row");
    let metres = order.rsplit(',').next().expect("Order m");
    assert!(order.contains("cut on site, counted here"), "{order}");
    let parts = csv("parts_summary");
    assert!(
        parts
            .lines()
            .any(|l| l.contains("EW-GEN-TUB-6") && l.contains(&format!(",{metres},m,"))),
        "{metres} in {parts}"
    );
    let pieces: f64 = (cut.lines())
        .filter(|l| l.contains("EW-GEN-TUB-6") && !l.contains("Order length"))
        .filter_map(|l| l.split(',').rev().nth(1)?.parse::<f64>().ok())
        .sum();
    assert!(
        pieces + 1.0 < metres.parse::<f64>().expect("metres"),
        "the site's tubes are the longer part"
    );
}

/// The ports 1, 3 and 5 of a valve in a terminal, which its galleries join, are no open ends; its working ports and
/// the ports of a flow control are.
#[test]
fn a_port_on_a_gallery_is_no_open_end() {
    let s = sample();
    let tables = s.page_tables("201").expect("the fluid page");
    let gallery = |label: &str| {
        let cp = tables.cps.iter().find(|c| c.label.ends_with(label));
        cp.unwrap_or_else(|| panic!("{label}")).gallery
    };
    for (port, on) in [("1", true), ("3", true), ("5", true), ("2", false), ("4", false)] {
        assert_eq!(gallery(&format!("-201K1-Q1:{port}")), on, "{port}");
    }
    assert!(!gallery("-201M1:A"));
}
