// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a pneumatics page and its lists print (doc 11 §8.4): the value of a fluid device, the closed ports, the spare
//! valve, the modules and the sockets of a valve terminal, the notes of the tube list.

use ew_api::Session;
use ew_api::output::{NavKind, PageSlotsOf, RowExport, page_closed_ports, row_export};
use ew_ids::{Id, Uuid};
use ew_schema::Device;
use serde_json::{Value, json};

use crate::common::{library_part, run_cmd as run, sample};
use crate::cylinder_sensors::mounted;
use crate::regulator::{cell, function, regulated_sample, set_pressure};

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

fn set(s: &mut Session, device: Uuid, path: &str, value: Value) {
    let params = json!({"kind": "device", "targets": [device.to_string()], "path": path, "value": value});
    run(s, "fields.set", params);
}

fn in_dutch(s: &mut Session) {
    let value = json!({"source": "nl-NL", "date": "dd_mm_yyyy", "decimal_separator": "comma"});
    run(
        s,
        "project.settings.set",
        json!({"member": "languages", "value": value}),
    );
}

/// The slot texts of `device` on the page of `folio`.
fn printed(s: &Session, folio: &str, device: Uuid) -> Vec<String> {
    let q = s.query();
    let page = s.resolve_reference(&format!("folio:{folio}")).expect("the page");
    let slots = q.get::<PageSlotsOf>(Id::from_uuid(page));
    (slots.iter())
        .filter(|(rep, ..)| {
            (q.reps().get(*rep).into_iter().flat_map(|r| r.functions.iter()))
                .any(|f| q.functions().get(*f).and_then(|f| f.device) == Some(Id::from_uuid(device)))
        })
        .flat_map(|(_, slots, _)| slots.iter().map(|t| t.text.clone()))
        .collect()
}

fn csv(s: &Session, kind: &str) -> String {
    (row_export(&s.query(), &RowExport::Kind(kind.to_owned()), None))
        .expect("the list")
        .csv
}

/// Rules 1 to 5: a supply prints the pressure of its medium, a regulator of a person's own part the pressure it is set
/// to and a cylinder its sizes, under the person's function text, in both languages; Properties and the device list's
/// Function text keep the text alone, its Technical data prints the value; a changed setting changes page and list.
#[test]
fn a_fluid_device_prints_its_value_under_its_function_text() {
    let (mut s, regulator) = regulated_sample();
    let (supply, cylinder) = (device(&s, "-201X1"), device(&s, "-201M1"));
    let has = |s: &Session, d: Uuid, text: &str| {
        let all = printed(s, "201", d);
        assert!(all.iter().any(|t| t == text), "{text:?} in {all:?}");
    };
    // Nobody set it: no guess.
    let unset = printed(&s, "201", regulator);
    assert!(!unset.iter().any(|t| t.contains("bar")), "{unset:?}");
    set_pressure(&mut s, regulator, &json!("4")).expect("typed");
    has(&s, regulator, "set 4 bar");
    set(&mut s, regulator, "function_text", json!("Clamping air"));
    set(&mut s, supply, "function_text", json!("Inlet"));
    has(&s, regulator, "Clamping air\nset 4 bar");
    has(&s, supply, "Inlet\nCompressed air, 6 bar");
    has(&s, cylinder, "Clamp\n32/12 × 100 mm");
    set_pressure(&mut s, regulator, &json!("2.5")).expect("typed");
    has(&s, regulator, "Clamping air\nset 2.5 bar");
    let row = |s: &Session| {
        let list = csv(s, "device_list");
        let tag = s.device_tag(regulator).expect("a tag");
        (list.lines().find(|l| l.contains(&format!("{tag},Clamping air,"))))
            .unwrap_or_else(|| panic!("{tag} in {list}"))
            .to_owned()
    };
    assert!(row(&s).contains("set 2.5 bar"), "{}", row(&s));
    assert!(!row(&s).contains("Clamping air\nset"), "{}", row(&s));
    in_dutch(&mut s);
    has(&s, regulator, "Clamping air\ningesteld 2,5 bar");
    let cells = crate::list_words_dutch::cells(&s, "device_list");
    assert!(cells.iter().any(|c| c == "ingesteld 2,5 bar"), "{cells:?}");
}

/// Rule 24: the value goes with Hide text on its field, for the symbol whose text is hidden, and comes back with it; the
/// marks of the closed ports stay.
#[test]
fn a_hidden_function_text_takes_the_value_with_it() {
    let mut s = sample();
    let page = Id::from_uuid(s.resolve_reference("folio:201").expect("the page"));
    let marks = |s: &Session| page_closed_ports(&s.query(), page).len();
    let (value, closed) = ("Compressed air, 6 bar", marks(&s));
    let slot = {
        let q = s.query();
        let slots = q.get::<PageSlotsOf>(page);
        (slots.iter())
            .find_map(|(rep, slots, _)| Some((*rep, slots.iter().find(|t| t.text == value)?.slot)))
            .expect("the supply prints it")
    };
    let shows = |s: &Session| {
        let drawn = crate::strip_tags::texts(s, 201);
        (drawn.get(&slot.0.as_uuid())).is_some_and(|texts| texts.iter().any(|t| t == value))
    };
    let hide = |visible: bool| json!({"rep": slot.0.to_string(), "slot": slot.1, "visible": visible});
    assert!(shows(&s));
    run(&mut s, "rep.text_set", hide(false));
    assert!(!shows(&s));
    assert_eq!(marks(&s), closed);
    run(&mut s, "rep.text_set", hide(true));
    assert!(shows(&s));
}

/// Rule 6: a closed port is drawn closed, out of its port; opened, or with a tube, it is not.
#[test]
fn a_closed_port_is_drawn_closed_until_it_is_opened() {
    let mut s = sample();
    let page = Id::from_uuid(s.resolve_reference("folio:201").expect("the page"));
    let valve = device(&s, "-201K1-Q3");
    let f = function(&s, valve);
    let marks = |s: &Session| {
        let q = s.query();
        let of = |rep: Id<_>| {
            q.reps()
                .get(rep)
                .is_some_and(|r| r.functions.contains(&Id::from_uuid(f)))
        };
        (page_closed_ports(&q, page).into_iter())
            .filter(|p| of(p.rep))
            .map(|p| (p.at, p.out, p.silencer))
            .collect::<Vec<_>>()
    };
    let drawn = marks(&s);
    assert_eq!(drawn.len(), 2, "{drawn:?}");
    for (at, out, silencer) in &drawn {
        let q = s.query();
        let end = (0..5).find_map(|i| ew_derive::cp_point(&q, Id::from_uuid(f), i, page).filter(|p| p == at));
        assert!(end.is_some() && *out == (0, -1) && !silencer, "{drawn:?}");
    }
    let port = json!({"function": f.to_string(), "idx": 1});
    run(&mut s, "fluid.port.close", port);
    assert_eq!(marks(&s).len(), 1, "the opened port has no mark");
    let port = json!({"function": f.to_string(), "idx": 1, "closure": {"kind": "silencer"}});
    run(&mut s, "fluid.port.close", port);
    assert!(marks(&s).iter().any(|m| m.2), "a silencer of its own");
}

/// Rule 6: the numbers of the closed ports stand beside their stubs, clear of the valve's outline, past the bars.
#[test]
fn a_closed_port_s_number_stands_beside_its_stub() {
    let s = sample();
    let page = Id::from_uuid(s.resolve_reference("folio:201").expect("the page"));
    let texts = s.page_slot_texts("201");
    let ports = page_closed_ports(&s.query(), page);
    assert!(!ports.is_empty());
    for port in ports {
        let near = |t: &&ew_scene::page::SlotTextBox| {
            let r = t.rect;
            t.pin
                && t.rep == port.rep.as_uuid()
                && r.min().x.0 >= port.at.x.0
                && r.min().x.0 - port.at.x.0 < 3_000_000
        };
        let number = texts
            .iter()
            .filter(near)
            .min_by_key(|t| ((t.rect.min().y.0 + t.rect.max().y.0) / 2 - port.at.y.0).abs());
        let r = number.expect("its number").rect;
        assert_eq!(
            port.out,
            (0, -1),
            "the working ports of the sample's valves face up"
        );
        // (A text's box is a line high: its figures end above it.)
        let inside = r.max().y.0 - port.at.y.0;
        assert!(
            inside * 4 < r.max().y.0 - r.min().y.0,
            "{r:?} at the port {:?}",
            port.at
        );
    }
}

/// The starter's input module in the sample's terminal, drawn on no page.
fn undrawn_input_module(s: &mut Session) -> Id<Device> {
    let starter = library_part(s, "EW-GEN-VTI-1");
    let copy = (s.library_parts().into_iter()).find(|c| c.id.as_uuid() == starter);
    let doc = serde_json::to_value(ew_schema::LibDocument::Part(copy.expect("the part"))).expect("JSON");
    let station = device(s, "-201K1").to_string();
    let part = json!({"part": {"copy": starter.to_string()}, "qty": "1"});
    let r = run(
        s,
        "plc.add_module",
        json!({"station": station, "part": part, "copies": [doc]}),
    );
    Id::from_uuid(r.outcome.primary.expect("the module").1.as_uuid())
}

/// Rules 15 to 17: a module of the terminal that no page draws stands under the terminal's part number with its
/// addresses; a sensor plugged into it prints its socket, and Properties' words, the actuator list and the cable
/// overview give that one name.
#[test]
fn a_module_drawn_nowhere_and_its_plugged_sensor_are_named() {
    let mut s = sample();
    let (terminal, cylinder) = (device(&s, "-201K1"), device(&s, "-201M2"));
    let before = printed(&s, "201", terminal);
    let module = undrawn_input_module(&mut s);
    let tag = s.device_tag(module.as_uuid()).expect("a tag");
    assert!(!before.iter().any(|t| t.contains(&tag)), "{before:?}");
    let lines = printed(&s, "201", terminal);
    assert!(
        lines
            .iter()
            .any(|t| t.ends_with(&format!("\n{tag}: I1.0 … I1.7"))),
        "{lines:?}"
    );
    let (sensor, input) = {
        let q = s.query();
        let c = Id::from_uuid(cylinder);
        let free = ew_derive::free_inputs(&q, ew_derive::driving_station(&q, c));
        let on = |c: &ew_derive::FreeInput| {
            q.table::<ew_schema::Channel>()
                .get(c.channel)
                .is_some_and(|c| c.module == module)
        };
        (
            mounted(&q, c)[0].1,
            free.iter().find(|c| on(c)).expect("a free input").channel,
        )
    };
    let plug = json!({"sensors": [{"sensor": sensor.to_string(), "input": input.to_string()}]});
    run(&mut s, "sensor.connect", plug);
    let through = cell(&s, NavKind::Actuators, "-201M2", "retracted_through");
    let socket = (through.strip_prefix("plugged into ").expect("its socket")).to_owned();
    assert!(socket.contains("-201K1-K") && socket.contains(":X"), "{socket}");
    let mark = printed(&s, "201", sensor.as_uuid());
    assert!(mark.iter().any(|t| t.ends_with(&socket)), "{mark:?}");
    let cables = csv(&s, "cable_overview_diagrams");
    let held = s.device_tag(sensor.as_uuid()).expect("a tag");
    let row = cables.lines().find(|l| l.contains(&held)).expect("its row");
    assert!(
        row.contains("\"plugged in, its part names no cable\"") && row.contains(&socket),
        "{row}"
    );
}

/// Rule 14: a valve in state spare says so on the page and in the lists; a text of the person's own wins, and set used
/// it takes the word away.
#[test]
fn a_spare_valve_says_so_until_it_is_used() {
    let mut s = sample();
    let (terminal, valve) = (device(&s, "-201K1"), device(&s, "-201K1-Q3"));
    let occupy = |s: &mut Session, state: &str| {
        let q = s.query();
        let part = q.devices().get(Id::from_uuid(valve)).expect("the valve").parts[0]
            .part
            .copy;
        drop(q);
        let occupancy = json!({"valve": {"state": state, "part": part.to_string()}});
        let params = json!({"module": terminal.to_string(), "position": 3, "occupancy": occupancy});
        run(s, "valve.set_occupancy", params);
    };
    set(&mut s, valve, "function_text", Value::Null);
    occupy(&mut s, "used");
    let word = |s: &Session, w: &str| printed(s, "201", valve).iter().any(|t| t == w);
    assert!(!word(&s, "Spare"));
    occupy(&mut s, "spare");
    assert!(word(&s, "Spare"));
    assert!(csv(&s, "plc_overview").contains("Spare"));
    set(&mut s, valve, "function_text", json!({"en": "Kept for later"}));
    assert!(word(&s, "Kept for later") && !word(&s, "Spare"));
    set(&mut s, valve, "function_text", Value::Null);
    in_dutch(&mut s);
    assert!(word(&s, "Reserve"));
    occupy(&mut s, "used");
    assert!(!word(&s, "Reserve"));
}

/// The printed tube list has the room for its texts at one size: the roles, the line kind and the length's source are
/// columns a person ticks in List columns…, and its file keeps them: `ew export report`'s and Export list…'s. The
/// package holds the list as a page of its PDF only.
#[test]
fn the_tube_list_prints_its_rows_at_one_size() {
    let s = sample();
    let q = s.query();
    let page = (q.get::<ew_derive::PageOrder>(()).entries.iter())
        .find(|e| e.folio == "930")
        .map(|e| e.page)
        .expect("the tube list's page");
    let layer = ew_api::output::page_layer(&q, page, ew_dl::Layer::Tables);
    let sizes: std::collections::BTreeMap<i64, Vec<String>> =
        (layer.list.items.iter()).fold(Default::default(), |mut by, i| {
            if let ew_dl::ItemKind::Glyphs(run) = &i.kind {
                by.entry(run.size.0)
                    .or_insert_with(Vec::new)
                    .push(run.text.clone());
            }
            by
        });
    assert_eq!(sizes.len(), 1, "{sizes:#?}");
    let list = csv(&s, "tube_list");
    let format = ew_api::output::ListFormat::Csv(Default::default());
    let file = ew_api::output::list_output(&q, &RowExport::Kind("tube_list".to_owned()), None, &format);
    let ew_api::output::RowsOutput::Csv(for_people) = file.expect("Export list…").output else {
        panic!("a CSV");
    };
    for file in [list, for_people] {
        let header = file.lines().next().unwrap_or_default();
        for word in ["Role at From", "Role at To", "Line", "Source"] {
            assert!(header.split(',').any(|h| h == word), "{word} in {header}");
        }
    }
}

/// Rules 21 and 22: the tube list's Medium cell is the medium and the pressure in the tube, and the list ends with the
/// closed ports, by what closes them.
#[test]
fn the_tube_list_ends_with_what_is_no_tube() {
    let mut s = sample();
    let f = function(&s, device(&s, "-201K1-Q3"));
    let part = library_part(&s, "EW-GEN-STP-1");
    let plug = (s.plug_offers().into_iter())
        .find(|o| o.part == part)
        .expect("the plug");
    for idx in [1, 3] {
        let close = plug.closes(f, idx);
        s.execute(&close).expect("closed");
    }
    // The spare valve beside it: one plug of the sample's, one without a part.
    let q4 = function(&s, device(&s, "-201K1-Q4"));
    let bare = json!({"function": q4.to_string(), "idx": 3, "closure": {"kind": "plug"}});
    run(&mut s, "fluid.port.close", bare);
    let list = csv(&s, "tube_list");
    let has = |text: &str| assert!(list.contains(text), "{text} in {list}");
    has("Closed with plug EW-GEN-STP-1: +CAB-201K1-Q3:2, +CAB-201K1-Q3:4.");
    has("Closed with plug EW-GEN-STP-2: +CAB-201K1-Q4:2.");
    has("Closed with a plug, no part: +CAB-201K1-Q4:4.");
    has("\"Compressed air, 6 bar\"");
    assert!(!list.contains("Compressed air →"), "{list}");
}
