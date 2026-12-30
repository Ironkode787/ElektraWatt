// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the program says in words of a device set Not fitted (doc 03 §4.2), on the sample: the package's contents, the
//! plugs to propose, the notes under the tube list, why a cable has no gland, and the SQL views.

use ew_api::Session;
use ew_api::checks::{CheckMode, PRE_DELIVERY};
use ew_api::output::{NavKind, page_layer};
use ew_api::sql::Profile;
use ew_commands::Origin;
use ew_derive::{PageOrder, WireRecordSet};
use ew_dl::{ItemKind, Layer};
use ew_ids::{Id, Uuid};
use ew_schema::LibDocument;
use ew_units::{Pt2, Rect};
use serde_json::json;

use crate::common::{chip, run_cmd as run, sample, sample_records, session_of};
use crate::package::{ask, entry, package};
use crate::regulator::function;

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

/// A plug without a part in port 2 of the spare valve -201K1-Q3.
fn plug(s: &mut Session) {
    let valve = function(s, device(s, "-201K1-Q3"));
    let params = json!({"function": valve.to_string(), "idx": 1, "closure": {"kind": "plug"}});
    run(s, "fluid.port.close", params);
}

/// The silencer -201X2 screwed into its port, without its tube.
fn screw_in(s: &mut Session) {
    let silencer = Id::from_uuid(function(s, device(s, "-201X2")));
    let line = {
        let q = s.query();
        let at = |(cp, _): &(ew_derive::CpRef, _)| cp.function == silencer;
        let mut lines = q.connections().iter();
        let line =
            lines.find(|(_, c)| ew_derive::port_to_port(&q, c).is_some_and(|ends| ends.iter().any(at)));
        line.expect("its tube").0.to_string()
    };
    run(s, "fluid.tube.screw_in", json!({"lines": [line]}));
}

fn nothing(_: &mut Session) {}

/// No part says how deep it is, so the closed-door check judges none of the devices.
fn no_depths(s: &mut Session) {
    let (project, records, mut lib) = sample_records();
    for doc in &mut lib {
        if let LibDocument::Part(p) = doc
            && let Some(mech) = p.item.mech.as_mut()
        {
            mech.depth = None;
        }
    }
    *s = session_of(project, records, lib);
}

/// The lamp -102E1 among the devices the closed-door check does not judge.
fn not_judged(s: &Session) -> String {
    let judged = s.door_judgements();
    let mut tags = judged
        .iter()
        .flat_map(|j| &j.unjudged)
        .map(|(_, tag)| tag.as_str());
    tags.find(|t| t.ends_with("-102E1"))
        .map(|_| "-102E1".to_owned())
        .unwrap_or_default()
}

/// The motor cable `-103W1` and its part carry no core cross-section.
fn unsized_motor_cable(s: &mut Session) {
    let (project, mut records, mut lib) = sample_records();
    let cable = device(s, "-103W1");
    for doc in &mut lib {
        if let LibDocument::Part(p) = doc
            && p.item.part_number.as_str() == "EW-GEN-CBL-25"
        {
            for core in &mut p.item.sections.cable_cores {
                core.csa = None;
            }
        }
    }
    for rec in &mut records {
        if let ew_schema::Record::Conductor(c) = rec
            && c.cable.as_uuid() == cable
            && !c.shield
        {
            c.csa = None;
        }
    }
    *s = session_of(project, records, lib);
}

/// Whether the wire list's lacks name `-103W1`'s part for lacking core cross-sections.
fn unsized_cable_lack(s: &Session) -> String {
    s.package_plan(&ew_api::PackageAsk::default())
        .members
        .into_iter()
        .find(|m| m.member == ew_api::PackageMember::List("wire_list"))
        .into_iter()
        .flat_map(|m| m.lacks)
        .map(|l| l.text.english())
        .find(|t| t.starts_with("EW-GEN-CBL-25:"))
        .map(|_| "EW-GEN-CBL-25".to_owned())
        .unwrap_or_default()
}

/// What Contents says of the list `file`.
fn contents_of(s: &Session, file: &str) -> String {
    let (_, entries) = package(s, &ask());
    let text = String::from_utf8(entry(&entries, |n| n == "Contents.txt").data.clone()).expect("UTF-8");
    let line = text.lines().find_map(|l| l.split_once(file));
    line.map(|(_, says)| says.trim().to_owned()).unwrap_or_default()
}

/// What Contents says of the assembly lists' devices.
fn contents(s: &Session) -> String {
    let says = contents_of(s, "Assembly lists.xlsx");
    let goes = says.split_once("goes: ");
    goes.map(|(_, goes)| goes.to_owned()).unwrap_or_default()
}

/// How many wires of the project Contents leaves out of the wire list's count.
fn wires_not_counted(s: &Session) -> String {
    let all = s.query().get::<WireRecordSet>(()).len();
    let line = contents_of(s, "Wire list.xlsx");
    let made: usize = line.split(' ').next().and_then(|n| n.parse().ok()).expect(&line);
    (all - made).to_string()
}

/// What Properties says of the ends of a wire of -101F1 where nobody makes them.
fn ends_not_made(s: &Session) -> String {
    let f1 = Id::from_uuid(device(s, "-101F1"));
    let wire = {
        let q = s.query();
        let on = |e: &ew_derive::WireEnd| q.functions().get(e.cp.function).and_then(|f| f.device) == Some(f1);
        let records = q.get::<WireRecordSet>(());
        let record = records.iter().find(|r| r.wire.ends.iter().any(on));
        record.expect("a wire of -101F1").wire.id
    };
    let sheet = s.property_sheet(&[wire.as_uuid()]);
    let mut said: Vec<String> = (sheet.sections.iter().flat_map(|x| x.rows.iter()))
        .filter(|r| ["connection/derived.from_end", "connection/derived.to_end"].contains(&r.key.as_str()))
        .map(|r| chip(&r.provenance).1)
        .filter(|words| words.starts_with("not made"))
        .collect();
    said.dedup();
    said.join(" ")
}

/// The tag the cabinet's panel page draws at -101F1.
fn tag_on_the_panel_page(s: &Session) -> String {
    let f1 = device(s, "-101F1");
    let panel = s.panel_tables("902").expect("902's panel");
    let placement = panel.placements.iter().find(|p| p.device == f1);
    placement.expect("-101F1 on 902").label.clone()
}

/// Whether the Rail 1 mounting hole under `-102F1` on page 902 is drawn hidden (dashed, no entity) or shown.
fn hole_under_f102(s: &Session) -> String {
    let f102 = device(s, "-102F1");
    let panel = s.panel_tables("902").expect("902's panel");
    let p = panel
        .placements
        .iter()
        .find(|p| p.device == f102)
        .expect("-102F1 on 902");
    let box_page = panel
        .projection
        .rect(p.footprint)
        .expect("-102F1's page rect");
    let q = s.query();
    let page = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "902")
        .expect("folio 902")
        .page;
    let features = page_layer(&q, page, Layer::Features).list.clone();
    let hit = features.items.iter().find(|item| {
        let ItemKind::Path(path) = &item.kind else {
            return false;
        };
        let Some(bounds) = path.path.bounds() else {
            return false;
        };
        // A round hole's circle has non-zero width and height; its centre lines are flat.
        bounds.width().0 > 0
            && bounds.height().0 > 0
            && box_page.contains(Pt2::new(
                ew_units::Nm((bounds.min().x.0 + bounds.max().x.0) / 2),
                ew_units::Nm((bounds.min().y.0 + bounds.max().y.0) / 2),
            ))
    });
    let item = hit.expect("Rail 1 hole under -102F1");
    let ItemKind::Path(path) = &item.kind else {
        unreachable!()
    };
    let dashed = path.stroke.as_ref().is_some_and(|st| st.dash.is_some());
    if dashed && item.entity.is_none() {
        "hidden".to_owned()
    } else if !dashed && item.entity.is_some() {
        "shown".to_owned()
    } else {
        format!("dashed={dashed},entity={:?}", item.entity)
    }
}

/// Whether `-101G1` on the mounting plate projects a behind-door outline onto the door page 904.
fn behind_door_g101(s: &Session) -> String {
    let g101 = device(s, "-101G1");
    let plate_tables = s.panel_tables("902").expect("902's panel");
    let door_tables = s.panel_tables("904").expect("904's panel");
    let placement = plate_tables
        .placements
        .iter()
        .find(|p| p.device == g101)
        .expect("-101G1 on 902");
    let q = s.query();
    let plate = Id::from_uuid(plate_tables.surface);
    let door = q
        .table::<ew_schema::MountingSurface>()
        .get(Id::from_uuid(door_tables.surface))
        .expect("door surface");
    let shift = |pt: Pt2| {
        let e = ew_derive::layout::to_enclosure(&q, plate, pt).expect("to_enclosure");
        Pt2::new(
            ew_units::Nm(e.x.0 - door.frame.t[0].0),
            ew_units::Nm(e.y.0 - door.frame.t[1].0),
        )
    };
    let want = door_tables
        .projection
        .rect(Rect::from_points(
            shift(placement.footprint.min()),
            shift(placement.footprint.max()),
        ))
        .expect("projected behind-door rect");
    let page = q
        .get::<PageOrder>(())
        .entries
        .iter()
        .find(|e| e.folio == "904")
        .expect("folio 904")
        .page;
    let highlights = page_layer(&q, page, Layer::Highlights).list.clone();
    let found = highlights.items.iter().any(|item| match &item.kind {
        ItemKind::Path(path) => path.path.bounds() == Some(want),
        _ => false,
    });
    if found {
        "drawn".to_owned()
    } else {
        String::new()
    }
}

fn wires_not_laid_sql(s: &Session) -> String {
    sql(
        s,
        "SELECT COUNT(*) FROM api_v1_wire WHERE length_source = 'not laid'",
    )
}

fn proposed_plugs(s: &Session) -> String {
    let proposal = s.propose_fittings(&[]);
    proposal
        .plugs
        .iter()
        .map(|g| g.ports.len())
        .sum::<usize>()
        .to_string()
}

/// The notes under the tube list on plugs without a part and on what is screwed in.
fn tube_notes(s: &Session) -> String {
    let notes = s.table_notes(NavKind::Tubes);
    let of = |n: &String| n.contains("no part") || n.contains("no tube");
    (notes.iter().map(ew_api::Text::english).filter(of)).collect()
}

fn no_gland(s: &Session) -> String {
    let why = s.cable_no_gland_why(device(s, "-103W1"));
    why.map(|t| t.english()).unwrap_or_default()
}

fn sql(s: &Session, query: &str) -> String {
    let report = s.check(&PRE_DELIVERY, CheckMode::Release);
    let views = s.sql_projection(Some(&report)).expect("the projection builds");
    let set = views
        .reader(Profile::EW_SQL)
        .expect("a reader")
        .query(query)
        .expect("rows");
    let words: Vec<String> = set.rows[0].iter().map(|v| v.text()).collect();
    words.join(" ")
}

fn spare_terminal(s: &mut Session) {
    let id = device(s, "-X1031:U").to_string();
    let params = json!({"kind": "device", "targets": [id], "path": "state", "value": "spare"});
    run(s, "fields.set", params);
}

fn sql_col(s: &Session, query: &str) -> String {
    let report = s.check(&PRE_DELIVERY, CheckMode::Release);
    let views = s.sql_projection(Some(&report)).expect("the projection builds");
    let set = views
        .reader(Profile::EW_SQL)
        .expect("a reader")
        .query(query)
        .expect("rows");
    set.rows
        .iter()
        .map(|r| r[0].text())
        .collect::<Vec<_>>()
        .join(", ")
}

fn plc_module_sql(s: &Session) -> String {
    sql_col(
        s,
        "SELECT DISTINCT state FROM api_v1_plc_channel WHERE module = '-104A1-A2' ORDER BY state",
    )
}

fn plc_station_sql(s: &Session) -> String {
    sql_col(
        s,
        "SELECT DISTINCT state FROM api_v1_plc_channel WHERE station = '-201K1' ORDER BY state",
    )
}

fn plc_navigator(s: &Session) -> String {
    let table = s.navigator_table(NavKind::Plc);
    let nl = s
        .navigator_texts(NavKind::Plc)
        .render(|t| ew_api::catalogue().text_or_english(t, "nl-NL"));
    let station_col = table
        .columns
        .iter()
        .position(|c| c.key == "station")
        .expect("station");
    let state_col = table
        .columns
        .iter()
        .position(|c| c.key == "state")
        .expect("state");
    let of_201k1 = |n: &&ew_api::output::NavNode| n.table_row && n.cells[station_col].ends_with("-201K1");
    let en_nf = table
        .nodes
        .iter()
        .filter(of_201k1)
        .filter(|n| n.cells[state_col] == "not fitted")
        .count();
    let nl_nf = nl
        .nodes
        .iter()
        .filter(of_201k1)
        .filter(|n| n.cells[state_col] == "niet geplaatst")
        .count();
    let facet_nf = table
        .nodes
        .iter()
        .filter(of_201k1)
        .filter(|n| n.facets.iter().any(|(k, v)| k == "state" && v == "not_fitted"))
        .count();
    let spare_badges = table
        .nodes
        .iter()
        .filter(of_201k1)
        .filter(|n| n.badges.iter().any(|b| b == "spare"))
        .count();
    format!("{en_nf}/{nl_nf}/{facet_nf}/{spare_badges}")
}

fn strips_navigator(s: &Session) -> String {
    let table = s.navigator_table(NavKind::Strips);
    let strip_id = device(s, "-X1031");
    let term_id = device(s, "-X1031:U");
    let strip = table
        .nodes
        .iter()
        .find(|n| n.records == [strip_id])
        .expect("strip row");
    let term = table
        .nodes
        .iter()
        .find(|n| n.records == [term_id])
        .expect("terminal row");
    let strip_spare = strip
        .badges
        .iter()
        .find(|b| b.contains("spare"))
        .cloned()
        .unwrap_or_default();
    let term_spare = term
        .badges
        .iter()
        .find(|b| *b == "spare")
        .cloned()
        .unwrap_or_default();
    let facet = term
        .facets
        .iter()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.as_str())
        .unwrap_or_default();
    format!("{strip_spare}|{term_spare}|{facet}")
}

fn devices_navigator(s: &Session) -> String {
    let table = s.navigator_table(NavKind::Devices);
    let valve_id = device(s, "-201K1-Q3");
    let valve = table
        .nodes
        .iter()
        .find(|n| n.records == [valve_id])
        .expect("valve row");
    let spare = valve
        .badges
        .iter()
        .find(|b| *b == "spare")
        .cloned()
        .unwrap_or_default();
    let facet = valve
        .facets
        .iter()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.as_str())
        .unwrap_or_default();
    format!("{spare}|{facet}")
}

fn valve_auto_text(s: &Session) -> String {
    let q = s.query();
    let text = ew_derive::auto_function_text(&q, Id::from_uuid(device(s, "-201K1-Q3")));
    text.neutral_or_first().unwrap_or_default().to_owned()
}

fn terminal(s: &Session) -> String {
    sql(
        s,
        "SELECT state, part_number FROM api_v1_terminal WHERE tag = '-X1031:U'",
    )
}

fn valve(s: &Session) -> String {
    sql(
        s,
        "SELECT state, valve_part FROM api_v1_valve_position WHERE valve_tag = '-201K1-Q1'",
    )
}

struct Case {
    /// The case in words, which a failure names.
    case: &'static str,
    change: fn(&mut Session),
    device: &'static str,
    says: fn(&Session) -> String,
    fitted: &'static str,
    not_fitted: &'static str,
}

const CASES: &[Case] = &[
    Case {
        case: "Contents counts the strips of the assembly lists",
        change: nothing,
        device: "-X1031",
        says: contents,
        fitted: "2 rails, 4 strips.",
        not_fitted: "2 rails, 3 strips.",
    },
    Case {
        case: "Contents counts the wires that are made",
        change: nothing,
        device: "-101F1",
        says: wires_not_counted,
        fitted: "0",
        not_fitted: "4",
    },
    Case {
        case: "wire list lacks omit an unsized cable that is not fitted",
        change: unsized_motor_cable,
        device: "-103W1",
        says: unsized_cable_lack,
        fitted: "EW-GEN-CBL-25",
        not_fitted: "",
    },
    Case {
        case: "wire list lacks omit an unsized cable whose cores are not laid",
        change: unsized_motor_cable,
        device: "-103M1",
        says: unsized_cable_lack,
        fitted: "EW-GEN-CBL-25",
        not_fitted: "",
    },
    Case {
        case: "why Properties makes no end of its wire",
        change: nothing,
        device: "-101F1",
        says: ends_not_made,
        fitted: "",
        not_fitted: "not made: -101F1 is not fitted",
    },
    Case {
        case: "its tag on the panel page",
        change: nothing,
        device: "-101F1",
        says: tag_on_the_panel_page,
        fitted: "-101F1",
        not_fitted: "(-101F1)",
    },
    Case {
        case: "a ghost on the plate hides no rail hole underneath it",
        change: nothing,
        device: "-102F1",
        says: hole_under_f102,
        fitted: "hidden",
        not_fitted: "shown",
    },
    Case {
        case: "a ghost on the plate throws no behind-door outline onto the door page",
        change: nothing,
        device: "-101G1",
        says: behind_door_g101,
        fitted: "drawn",
        not_fitted: "",
    },
    Case {
        case: "the SQL view of its wires",
        change: nothing,
        device: "-101F1",
        says: wires_not_laid_sql,
        fitted: "0",
        not_fitted: "4",
    },
    Case {
        case: "Propose fittings: a plug in a valve of the terminal",
        change: plug,
        device: "-201K1",
        says: proposed_plugs,
        fitted: "1",
        not_fitted: "0",
    },
    Case {
        case: "the tube list's note on the plug in that valve",
        change: plug,
        device: "-201K1",
        says: tube_notes,
        fitted: "Closed with a plug, no part: -201K1-Q3:2.",
        not_fitted: "",
    },
    Case {
        case: "the tube list's note on a silencer screwed in",
        change: screw_in,
        device: "-201X2",
        says: tube_notes,
        fitted: "Screwed into the port, no tube: -201X2 in -201K1:3.",
        not_fitted: "",
    },
    Case {
        case: "the same note, by the terminal the silencer stands in",
        change: screw_in,
        device: "-201K1",
        says: tube_notes,
        fitted: "Screwed into the port, no tube: -201X2 in -201K1:3.",
        not_fitted: "",
    },
    Case {
        case: "why a cable that leaves the cabinet has no gland",
        change: nothing,
        device: "-103W1",
        says: no_gland,
        fitted: "",
        not_fitted: "",
    },
    Case {
        case: "the devices the closed-door check does not judge",
        change: no_depths,
        device: "-102E1",
        says: not_judged,
        fitted: "-102E1",
        not_fitted: "",
    },
    Case {
        case: "the SQL view of a strip's terminal",
        change: nothing,
        device: "-X1031",
        says: terminal,
        fitted: "used EW-GEN-TRM-1",
        not_fitted: "not fitted ",
    },
    Case {
        case: "the SQL view of a terminal's valve",
        change: nothing,
        device: "-201K1",
        says: valve,
        fitted: "used EW-GEN-VLV-3",
        not_fitted: "not_fitted ",
    },
    Case {
        case: "the SQL view of a PLC module's channels",
        change: nothing,
        device: "-104A1-A2",
        says: plc_module_sql,
        fitted: "spare, used",
        not_fitted: "not fitted",
    },
    Case {
        case: "the SQL view of a valve terminal's and its input module's channels",
        change: nothing,
        device: "-201K1",
        says: plc_station_sql,
        fitted: "deactivated, spare, used",
        not_fitted: "not fitted",
    },
    Case {
        case: "the PLC navigator's State column, state: filter and spare badge",
        change: nothing,
        device: "-201K1",
        says: plc_navigator,
        fitted: "0/0/0/8",
        not_fitted: "16/16/16/0",
    },
    Case {
        case: "the Terminal strips navigator's spare badges and state: filter",
        change: spare_terminal,
        device: "-X1031",
        says: strips_navigator,
        fitted: "1 spare|spare|spare",
        not_fitted: "||not_fitted",
    },
    Case {
        case: "the Devices navigator's spare badge and state: filter",
        change: nothing,
        device: "-201K1",
        says: devices_navigator,
        fitted: "spare|spare",
        not_fitted: "|not_fitted",
    },
    Case {
        case: "the automatic Spare function text of a valve on a valve terminal",
        change: nothing,
        device: "-201K1",
        says: valve_auto_text,
        fitted: "Spare",
        not_fitted: "",
    },
];

#[test]
fn a_device_not_fitted_is_told_as_one_that_is_not_there() {
    let mut wrong = Vec::new();
    for c in CASES {
        let mut s = sample();
        (c.change)(&mut s);
        let id = device(&s, c.device).to_string();
        for (state, want) in [
            ("used", c.fitted),
            ("reserved", c.fitted),
            ("not_fitted", c.not_fitted),
        ] {
            let params = json!({"kind": "device", "targets": [id], "path": "state", "value": state});
            run(&mut s, "fields.set", params);
            let says = (c.says)(&s);
            if says != want {
                wrong.push(format!("{}, {state}: {says:?}", c.case));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Setting the valve terminal `-201K1` to Not fitted keeps every fitted row of the I/O list (and prints its 16
/// channels as `not fitted` / `niet geplaatst`); setting it back to fitted makes every PLC list read what it read
/// before; undo returns to Not fitted.
#[test]
fn io_list_keeps_a_not_fitted_valve_terminal_and_undo_restores_every_list() {
    use ew_reports::Registry;
    use ew_reports::render::RenderOptions;
    use ew_schema::ReportBlock;

    let mut s = sample();
    let vt = device(&s, "-201K1").to_string();
    let render_kind = |s: &Session, kind: &str, lang: Option<&str>| -> Vec<Vec<(String, String)>> {
        let q = s.query();
        let block: ReportBlock = serde_json::from_value(json!({
            "id": Uuid::from_u128(0x52),
            "source": {"kind": kind},
            "form": Uuid::from_u128(0x53),
        }))
        .expect("a block");
        let set = Registry::builtin().by_name(kind).expect(kind).rows(&q, &block);
        let opts = RenderOptions {
            lang: lang.map(|t| t.parse().expect("lang")),
            ..RenderOptions::default()
        };
        (set.rows.iter())
            .filter(|r| r.kind == ew_reports::RowKind::Data)
            .map(|r| {
                set.columns
                    .iter()
                    .zip(&r.cells)
                    .map(|(col, cell)| (col.key.clone(), ew_reports::render::render(&q, cell, &opts)))
                    .collect()
            })
            .collect()
    };
    let snapshot = |s: &Session| {
        [
            "plc_overview",
            "io_list",
            "plc_card_list",
            "valve_terminal_config",
        ]
        .map(|k| render_kind(s, k, None))
    };
    let cell = |row: &[(String, String)], key: &str| -> String {
        row.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };

    let before = snapshot(&s);
    let fitted_addrs: Vec<String> = before[1].iter().map(|r| cell(r, "address")).collect();
    assert!(!fitted_addrs.is_empty());

    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [vt], "path": "state", "value": "not_fitted"}),
    );
    let not_fitted = snapshot(&s);
    let nf_addrs: Vec<String> = not_fitted[1].iter().map(|r| cell(r, "address")).collect();
    for addr in &fitted_addrs {
        assert!(
            nf_addrs.contains(addr),
            "io_list dropped {addr} when -201K1 was set not_fitted"
        );
    }
    let en_nf = not_fitted[1]
        .iter()
        .filter(|r| cell(r, "state") == "not fitted")
        .count();
    let nl_nf = render_kind(&s, "io_list", Some("nl-NL"))
        .iter()
        .filter(|r| cell(r, "state") == "niet geplaatst")
        .count();
    assert_eq!(en_nf, 16);
    assert_eq!(nl_nf, 16);

    run(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [vt], "path": "state", "value": "used"}),
    );
    assert_eq!(snapshot(&s), before, "setting back to fitted restores every list");

    s.undo(&Origin::Gui).expect("undo");
    assert_eq!(snapshot(&s), not_fitted, "undo returns every list to not_fitted");
}
