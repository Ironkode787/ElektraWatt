// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pressure regulator sets the pressure of what is behind it (doc 11 §2.5): the sample's machine fed through a
//! regulator of a part a person made himself, which says nothing about a pressure, reads the set pressure typed in the
//! regulator's Properties in its lists, its figures and its checks. A port is known by its role, whatever a maker names
//! it: the machine renamed throughout, and a supply plate whose maker names its ports P, EA and EB.

use ew_api::Session;
use ew_api::output::{NavKind, PropertySheet, RowValue};
use ew_ids::{Id, Uuid};
use ew_schema::{Endpoint, Kind, LibDocument, Part};
use serde_json::{Value, json};

use crate::common::{library_part, sample};
use crate::valve_count::run as try_run;

fn run(s: &mut Session, name: &str, params: Value) -> ew_api::Receipt {
    try_run(s, name, params).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

/// The fluid function of a device.
pub(crate) fn function(s: &Session, device: Uuid) -> Uuid {
    let q = s.query();
    let fluid =
        |f: &Id<_>| (q.get::<ew_derive::FunctionCps>(*f).iter()).any(|c| ew_derive::is_fluid(&c.discipline));
    let mut of = q.idx().functions_of_device(Id::from_uuid(device));
    of.find(fluid).expect("a fluid function").as_uuid()
}

/// A regulator part of a person's own, made from the starter's function and symbol: its number and nothing on pressure.
fn own_regulator(s: &Session) -> (Uuid, Value) {
    let starter = library_part(s, "EW-GEN-REG-1");
    let held = (s.library_parts().into_iter()).find(|c| c.id.as_uuid() == starter);
    let mut doc = serde_json::to_value(LibDocument::Part(held.expect("the starter part"))).unwrap();
    let (library, item) = (Uuid::from_u128(0x0e01), Uuid::from_u128(0x0e02));
    let id: Id<Part> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(id.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!("OWN-REG");
    assert_eq!(doc.pointer("/sections/fluid/transform"), None);
    let parsed = LibDocument::from_value(doc.clone()).expect("a part");
    let hash = ew_format::library_copy_hash(&parsed).unwrap();
    doc["sha256"] = json!(ew_schema::Sha256(hash).to_string());
    (id.as_uuid(), doc)
}

/// The sample with a regulator of a person's own between its air supply -201X1 and what that fed.
pub(crate) fn regulated_sample() -> (Session, Uuid) {
    let mut s = sample();
    let regulator = regulate(&mut s);
    (s, regulator)
}

/// Puts the regulator of [`regulated_sample`] into `s`, a session over the sample.
pub(crate) fn regulate(s: &mut Session) -> Uuid {
    let page = s.page_tables("201").expect("the fluid page").page;
    let key = "ew.iso.regulator@qet10";
    let symbol = s.starter_symbol_copy(key).expect("the symbol");
    let mut copies = s.starter_embed(key).map_or_else(Vec::new, |e| e.copies);
    let (part, doc) = own_regulator(s);
    copies.push(doc);
    let at = s
        .slot_box(page, (300_000_000, 200_000_000), 1)
        .expect("a point")
        .0;
    let placed = run(
        s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [at.0, at.1],
            "target": {"from_part": {"letter": "Q", "part": part.to_string(), "template": 0}}, "copies": copies}),
    );
    let regulator = (placed.created.iter()).find(|k| k.0 == Kind::Device);
    let regulator = regulator.expect("the regulator").1.as_uuid();
    let supply = function(s, device(s, "-201X1"));
    let (line, far) = {
        let q = s.query();
        let at_supply = |e: &Endpoint| matches!(e, Endpoint::Cp(f, _) if f.as_uuid() == supply);
        let mut lines = q.connections().iter();
        let (id, c) = (lines.find(|(_, c)| at_supply(&c.a) || at_supply(&c.b))).expect("the supply's line");
        let far = if at_supply(&c.a) { &c.b } else { &c.a };
        (id.to_string(), serde_json::to_value(far).unwrap())
    };
    run(s, "connection.delete", json!({ "connections": [line] }));
    let port = |f: Uuid, idx: u16| json!({"cp": {"function": f.to_string(), "idx": idx}});
    let reg = function(s, regulator);
    for (a, b) in [(port(supply, 0), port(reg, 0)), (port(reg, 1), far)] {
        run(
            s,
            "connection.draw",
            json!({"a": a, "b": b, "kind": {"fluid": {}}}),
        );
    }
    regulator
}

pub(crate) fn set_pressure(s: &mut Session, device: Uuid, value: &Value) -> Result<(), String> {
    let params = json!({"kind": "device", "targets": [device.to_string()], "path": "duty.set_pressure", "value": value});
    try_run(s, "fields.set", params).map(drop)
}

/// The text of a cell of the table `kind` in the row labelled `tag`, with its location where the table prints it.
pub(crate) fn cell(s: &Session, kind: NavKind, tag: &str, column: &str) -> String {
    let table = s.navigator_table(kind);
    let row = (table.nodes.iter())
        .find(|n| n.table_row && n.label.trim_start_matches("+FLD") == tag)
        .expect(tag);
    let at = (table.columns.iter())
        .position(|c| c.key == column)
        .expect(column);
    row.cells[at].clone()
}

fn row(sheet: &PropertySheet, key: &str) -> Option<String> {
    let mut rows = sheet.sections.iter().flat_map(|s| &s.rows);
    rows.find(|r| r.key == key).map(|r| match &r.value {
        RowValue::One { text, .. } => text.clone(),
        _ => String::new(),
    })
}

pub(crate) fn findings(s: &Session, rule: &str) -> Vec<String> {
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let of = check.findings.iter().filter(|f| f.rule == rule);
    of.map(|f| ew_checks::render(f, "en-GB")).collect()
}

#[test]
fn a_regulator_s_typed_set_pressure_is_the_pressure_behind_it() {
    let (mut s, regulator) = regulated_sample();
    let cylinder = device(&s, "-201M2");
    let pressure = |s: &Session| cell(s, NavKind::Actuators, "-201M2", "pressure");
    // Nobody has set it: the supply's pressure counts, and the check says so.
    assert_eq!(pressure(&s), "6");
    let unset = findings(&s, "EW-FL-025");
    assert_eq!(unset.len(), 1, "{unset:?}");
    assert!(
        unset[0].contains("has no set pressure") && unset[0].contains("6 bar"),
        "{unset:?}"
    );

    // Its Properties have the row, a cylinder's have not; and the regulator has no row of a cylinder's duty.
    let sheet = s.property_sheet(&[regulator]);
    assert_eq!(row(&sheet, "device/duty.set_pressure").as_deref(), Some(""));
    assert_eq!(row(&sheet, "device/duty.cycles"), None);
    let of_cylinder = s.property_sheet(&[cylinder]);
    assert_eq!(row(&of_cylinder, "device/duty.set_pressure"), None);
    assert!(row(&of_cylinder, "device/duty.cycles").is_some());

    let typed = s
        .parse_field_input("device", "duty.set_pressure", "4 bar")
        .expect("a pressure");
    let full: i32 = cell(&s, NavKind::Actuators, "-201M2", "force_adv")
        .parse()
        .expect("newtons");
    set_pressure(&mut s, regulator, &typed.value).expect("typed");
    assert_eq!(pressure(&s), "4");
    // Two thirds of the pressure, two thirds of the force (each printed whole).
    let force: i32 = cell(&s, NavKind::Actuators, "-201M2", "force_adv")
        .parse()
        .expect("newtons");
    assert!((force * 3 - full * 2).abs() <= 3, "{force} of {full}");
    assert_eq!(findings(&s, "EW-FL-025"), Vec::<String>::new());
    let sheet = s.property_sheet(&[regulator]);
    assert_eq!(row(&sheet, "device/duty.set_pressure").as_deref(), Some("4"));

    // A regulator cannot raise the pressure.
    set_pressure(&mut s, regulator, &json!("8")).expect("typed");
    assert_eq!(pressure(&s), "6");

    // Set at the pressure that reaches it, it passes that pressure on, and says nothing.
    set_pressure(&mut s, regulator, &json!("6")).expect("typed");
    assert_eq!(findings(&s, "EW-FL-026"), Vec::<String>::new());

    // What it does not take is refused in words, and so is a set pressure of a cylinder.
    let none = s.parse_field_input("device", "duty.set_pressure", "0");
    assert!(
        matches!(&none, Err(ew_api::output::InputError::Invalid(t)) if t.english() == "The set pressure must be greater than 0 bar, such as 4."),
        "{none:?}"
    );
    let refused = set_pressure(&mut s, cylinder, &json!("4")).expect_err("a cylinder");
    assert!(
        refused.contains("-201M2 is not a pressure regulator"),
        "{refused}"
    );
}

/// A medium given to the regulator's outlet replaces what the regulator makes there: one medium behind it, not a mix of
/// two.
#[test]
fn a_medium_defined_at_the_outlet_replaces_the_supply_s() {
    let (mut s, regulator) = regulated_sample();
    let outlet = json!([{"function": function(&s, regulator).to_string(), "idx": 1}]);
    let set = json!({"name": "Clamping air", "p_nom": "3"});
    run(&mut s, "fluid.medium.edit", json!({"set": set, "at": outlet}));
    assert_eq!(cell(&s, NavKind::Actuators, "-201M2", "pressure"), "3");
    assert_eq!(findings(&s, "EW-FL-025"), Vec::<String>::new());
    assert_eq!(findings(&s, "EW-FL-005"), Vec::<String>::new());
}

/// The supply in front of a regulator with a medium at its outlet passes air that the other medium counts: its group in
/// the Air consumption names that air and where it is counted, as much as its unit passes, and no air counts twice.
#[test]
fn a_supply_names_the_air_that_another_medium_counts() {
    let (mut s, regulator) = regulated_sample();
    let outlet = json!([{"function": function(&s, regulator).to_string(), "idx": 1}]);
    let set = json!({"name": "Clamping air", "p_nom": "3"});
    let made = run(&mut s, "fluid.medium.edit", json!({"set": set, "at": outlet}));
    let clamping = made
        .created
        .iter()
        .find(|k| k.0 == Kind::Medium)
        .expect("the medium")
        .1;
    let cylinders = ["-201M1", "-201M2"].map(|t| device(&s, t).to_string());
    let cycles = json!({"kind": "device", "targets": cylinders, "path": "duty.cycles", "value": "10"});
    run(&mut s, "fields.set", cycles);
    let rows = |s: &Session| -> Vec<(String, String)> {
        let table = s.navigator_table(NavKind::Air);
        let at = (table.columns.iter()).position(|c| c.key == "air_min");
        let at = at.expect("the column");
        let rows = table.nodes.iter().filter(|n| n.table_row);
        rows.map(|n| (n.label.clone(), n.cells[at].clone())).collect()
    };
    let air = rows(&s);
    let figure = |label: &str| {
        let row = air.iter().find(|(l, _)| l == label);
        row.unwrap_or_else(|| panic!("{label}: {air:?}")).1.clone()
    };
    // It counts no cylinder itself, and says where the air that its unit passes is counted.
    assert_eq!(figure("Compressed air"), "\u{2014}");
    assert_ne!(figure("-201X1"), "\u{2014}");
    assert_eq!(figure("Counted in Clamping air"), figure("-201X1"));
    assert_eq!(figure("Clamping air"), figure("-201X1"));
    assert_eq!(figure("All supplies"), figure("Clamping air"));
    // The Medium table says it in the same words where its total would stand.
    let table = |s: &Session| cell(s, NavKind::Media, "Compressed air", "consumption");
    assert_eq!(table(&s), "Counted in Clamping air");
    assert_eq!(
        cell(&s, NavKind::Media, "Clamping air", "consumption"),
        figure("Clamping air")
    );
    let of = |label: &str| air.iter().position(|(l, _)| l == label).expect("a row");
    assert!(of("Compressed air") < of("Counted in Clamping air"));
    assert!(of("Counted in Clamping air") < of("-201X1"));
    // Without the medium at the outlet the supply counts them itself, and has no such row.
    run(
        &mut s,
        "fluid.medium.edit",
        json!({"medium": clamping.to_string()}),
    );
    let own = rows(&s).into_iter().find(|(l, _)| l == "Compressed air");
    assert_eq!(table(&s), own.expect("its group").1);
    assert!(table(&s).parse::<f64>().is_ok(), "{}", table(&s));
    assert!(
        rows(&s).iter().all(|(l, _)| !l.starts_with("Counted in")),
        "{:?}",
        rows(&s)
    );
}

/// A set pressure that changes nothing is named, with what counts instead: a pressure above the one that reaches the
/// regulator, whose air reads as what it is and not as "6 bar → 6 bar"; and one beside a medium given at its outlet.
#[test]
fn a_set_pressure_without_effect_is_named() {
    let (mut s, regulator) = regulated_sample();
    set_pressure(&mut s, regulator, &json!("8")).expect("typed");
    let found = findings(&s, "EW-FL-026");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("is set to 8 bar") && found[0].contains("the inlet pressure is only 6 bar"),
        "{found:?}"
    );
    let behind: Vec<String> = ports(&s, device(&s, "-201M2"))
        .into_iter()
        .map(|(_, m)| m)
        .collect();
    assert_eq!(behind, ["Compressed air, 6 bar", "Compressed air, 6 bar"]);

    set_pressure(&mut s, regulator, &json!("2.5")).expect("typed");
    assert_eq!(findings(&s, "EW-FL-026"), Vec::<String>::new());
    let outlet = json!([{"function": function(&s, regulator).to_string(), "idx": 1}]);
    let set = json!({"name": "Clamping air", "p_nom": "3"});
    run(&mut s, "fluid.medium.edit", json!({"set": set, "at": outlet}));
    assert_eq!(cell(&s, NavKind::Actuators, "-201M2", "pressure"), "3");
    let found = findings(&s, "EW-FL-026");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .contains("is set to 2.5 bar, but the pressure of medium Clamping air, 3 bar is used behind it"),
        "{found:?}"
    );
}

/// A regulator and a cylinder selected together have no duty in common: their sheet has no row Duty that nothing can
/// be typed into. Each kind alone keeps its rows.
#[test]
fn a_regulator_and_a_cylinder_together_have_no_duty_row() {
    let (s, regulator) = regulated_sample();
    let [one, two] = ["-201M1", "-201M2"].map(|t| device(&s, t));
    let duty = |devices: &[Uuid]| -> Vec<String> {
        let sheet = s.property_sheet(devices);
        let rows = sheet.sections.iter().flat_map(|x| &x.rows);
        let of = |k: &str| k == "device/duty" || k.starts_with("device/duty.");
        rows.filter(|r| of(&r.key)).map(|r| r.key.clone()).collect()
    };
    assert_eq!(duty(&[regulator, one]), Vec::<String>::new());
    assert!(duty(&[regulator]).contains(&"device/duty.set_pressure".to_owned()));
    assert!(duty(&[one, two]).contains(&"device/duty.cycles".to_owned()));
}

/// A medium made for one supply alone from the one it gave (New medium) has its name with the next free number, the same
/// in each language, and its other values.
#[test]
fn a_medium_of_its_own_has_the_old_name_with_the_next_free_number() {
    let mut s = sample();
    let supply = device(&s, "-201X1");
    let at = json!([{"function": function(&s, supply).to_string(), "idx": 0}]);
    let mut own = |name: Value| {
        let set = json!({"name": name, "p_nom": "6", "colour": ["BU"]});
        run(&mut s, "fluid.medium.edit", json!({"set": set, "at": at}));
        let made = s.own_medium(supply, None).expect("a supply with a medium");
        let made = made.set.expect("its values");
        assert_eq!(made.p_nom.to_string(), "6");
        assert!(made.colour.is_some());
        serde_json::to_value(made.name).unwrap()
    };
    assert_eq!(
        own(json!({"en-GB": "Machine air", "nl-NL": "Machinelucht"})),
        json!({"en-GB": "Machine air 2", "nl-NL": "Machinelucht 2"})
    );
    // 2 is free in English alone.
    own(json!("Machinelucht 2"));
    assert_eq!(
        own(json!({"en-GB": "Machine air", "nl-NL": "Machinelucht"})),
        json!({"en-GB": "Machine air 3", "nl-NL": "Machinelucht 3"})
    );
    // A name that ends in a number counts on from it.
    assert_eq!(own(json!("Machine air 3")), json!("Machine air 4"));
}

/// An air supply without a medium is named once, and no longer once it has one.
#[test]
fn an_air_supply_without_a_medium_is_named() {
    let mut s = sample();
    assert_eq!(findings(&s, "EW-FL-023"), Vec::<String>::new());
    let port = json!({"function": function(&s, device(&s, "-201X1")).to_string(), "idx": 0});
    run(&mut s, "fluid.medium.define", port);
    let found = findings(&s, "EW-FL-023");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("-201X1 has no medium"), "{found:?}");
}

/// The media its Properties print for each port of a device, by the port's designation.
fn ports(s: &Session, device: Uuid) -> Vec<(String, String)> {
    let sheet = s.property_sheet(&[device]);
    let rows = sheet.sections.iter().flat_map(|x| &x.rows);
    rows.filter(|r| r.key.starts_with("device/derived.port["))
        .map(|r| match &r.value {
            RowValue::One { json, text } => (json["designation"].as_str().unwrap().to_owned(), text.clone()),
            other => panic!("{other:?}"),
        })
        .collect()
}

/// The fluid line at port `idx` of a device's fluid function.
fn line_at(s: &Session, device: Uuid, idx: u16) -> Uuid {
    let f = function(s, device);
    let q = s.query();
    let at = |e: &Endpoint| matches!(e, Endpoint::Cp(g, i) if g.as_uuid() == f && *i == idx);
    let line = q.connections().iter().find(|(_, c)| at(&c.a) || at(&c.b));
    line.expect("a line at the port").0.as_uuid()
}

/// One answer for what a port carries: a device's Properties, its menu, a tube's Properties and the lists say the same
/// of the air behind a regulator, of what a valve vents and of a mix.
#[test]
fn properties_menus_and_lists_say_the_same_of_a_port() {
    let (mut s, regulator) = regulated_sample();
    set_pressure(&mut s, regulator, &json!("4")).expect("typed");
    let behind = "Compressed air, 6 bar → 4 bar";
    let own = |p: &str, m: &str| (p.to_owned(), m.to_owned());
    assert_eq!(
        ports(&s, regulator),
        [
            own("1", "Compressed air, 6 bar"),
            own("2", behind),
            own("3", "exhaust")
        ]
    );
    let cylinder = device(&s, "-201M2");
    assert_eq!(ports(&s, cylinder), [own("A", behind), own("B", behind)]);
    let menu = s.device_media(cylinder).expect("a fluid device").carried;
    let menu: Vec<_> = menu.iter().flatten().map(ew_api::Text::english).collect();
    assert_eq!(menu, [behind]);
    let tube = line_at(&s, cylinder, 0);
    assert_eq!(
        row(&s.property_sheet(&[tube]), "connection/derived.medium").as_deref(),
        Some(behind)
    );
    assert_eq!(
        s.line_medium(tube),
        None,
        "the tube carries no medium as it is defined"
    );
    // What the valve terminal vents.
    let terminal = ports(&s, device(&s, "-201K1"));
    assert!(terminal.contains(&own("3", "exhaust")), "{terminal:?}");

    // A tube with a medium of its own behind the regulator is defined again; two media in one net are a mix.
    let other = json!({"name": "Clamping air", "p_nom": "3"});
    let at = |i: u16| json!([{"function": function(&s, cylinder).to_string(), "idx": i}]);
    let at = at(0);
    run(&mut s, "fluid.medium.edit", json!({"set": other, "at": at}));
    let sheet = s.property_sheet(&[tube]);
    assert_eq!(row(&sheet, "connection/derived.medium").as_deref(), Some("mixed"));
    assert_eq!(ports(&s, cylinder)[0], own("A", "mixed"));
}

/// The supply's line joined to the regulator's outlet: 6 bar meets the 4 bar made there, which EW-FL-005 reports.
#[test]
fn the_supply_s_own_medium_at_the_outlet_is_a_conflict() {
    let (mut s, regulator) = regulated_sample();
    set_pressure(&mut s, regulator, &json!("4")).expect("typed");
    assert_eq!(findings(&s, "EW-FL-005"), Vec::<String>::new());
    let supply = device(&s, "-201X1");
    let port = |f: Uuid, idx: u16| json!({"cp": {"function": f.to_string(), "idx": idx}});
    let (a, b) = (port(function(&s, supply), 0), port(function(&s, regulator), 1));
    run(
        &mut s,
        "connection.draw",
        json!({"a": a, "b": b, "kind": {"fluid": {}}}),
    );
    let met = findings(&s, "EW-FL-005");
    assert_eq!(met.len(), 1, "{met:?}");
}

/// A pressure in a medium's words has the decimal mark of the language that is read, as the Pressure rows have: at a
/// port, in the tube list and in the checks, "2.5 bar" in English and "2,5 bar" in Dutch.
#[test]
fn a_medium_s_words_write_its_pressure_in_the_language_read() {
    let (mut s, regulator) = regulated_sample();
    set_pressure(&mut s, regulator, &json!("2.5")).expect("typed");
    let cylinder = device(&s, "-201M2");
    let carried = |s: &Session, lang: &str| -> String {
        let media = s.device_media(cylinder).expect("a fluid device").carried;
        let first = media.into_iter().flatten().next().expect("a medium");
        ew_api::catalogue().text_or_english(&first, lang)
    };
    assert_eq!(carried(&s, "en-GB"), "Compressed air, 6 bar → 2.5 bar");
    assert_eq!(carried(&s, "nl-NL"), "Perslucht, 6 bar → 2,5 bar");
    let listed = |s: &Session, lang: &str| -> String {
        let q = s.query();
        let port = ew_model::EndpointKey::Cp(Id::from_uuid(function(s, cylinder)), 0);
        let net = ew_derive::node_net(&q, port);
        let text = ew_derive::medium_text(&q, net);
        text.text_in(Some(&lang.parse().unwrap())).to_owned()
    };
    assert_eq!(listed(&s, "en-GB"), "Compressed air, 2.5 bar");
    assert_eq!(listed(&s, "nl-NL"), "Perslucht, 2,5 bar");

    // A name that ends in its pressure says it once, whichever mark it was typed with.
    let outlet = json!([{"function": function(&s, regulator).to_string(), "idx": 1}]);
    let set = json!({"name": "Klemlucht 3,5 bar", "p_nom": "3.5"});
    let made = run(&mut s, "fluid.medium.edit", json!({"set": set, "at": outlet}));
    let clamping = made
        .created
        .iter()
        .find(|k| k.0 == Kind::Medium)
        .expect("the medium")
        .1;
    assert_eq!(carried(&s, "nl-NL"), "Klemlucht 3,5 bar");
    let named =
        json!({"kind": "medium", "targets": [clamping.to_string()], "path": "name", "value": "Klemlucht"});
    run(&mut s, "fields.set", named);
    assert_eq!(carried(&s, "en-GB"), "Klemlucht, 3.5 bar");
    assert_eq!(carried(&s, "nl-NL"), "Klemlucht, 3,5 bar");
    let check = s.check(&ew_api::checks::PRE_DELIVERY, ew_api::checks::CheckMode::Release);
    let idle = (check.findings.iter())
        .find(|f| f.rule == "EW-FL-026")
        .expect("the finding");
    let said = ew_checks::render(idle, "nl-NL");
    // A finding writes every pressure with the mark the project sets, here the point, in every language.
    assert!(
        said.contains("2.5 bar") && said.contains("Klemlucht, 3.5 bar"),
        "{said}"
    );
}

/// The cells of a table's rows, as printed.
fn cells(s: &Session, kind: NavKind) -> Vec<Vec<String>> {
    let table = s.navigator_table(kind);
    (table.nodes.iter())
        .filter(|n| n.table_row)
        .map(|n| n.cells.clone())
        .collect()
}

/// A port is known by what it is, not by the name printed at it: with every port of the machine named otherwise, as the
/// maker of a cylinder names his 1 and 2, its forces, its air, its regulator and its units read the same.
#[test]
fn the_names_of_the_ports_change_no_figure() {
    let (mut s, regulator) = regulated_sample();
    set_pressure(&mut s, regulator, &json!("4")).expect("typed");
    for tag in ["-201M1", "-201M2"] {
        let params = json!({"kind": "device", "targets": [device(&s, tag).to_string()], "path": "duty.cycles", "value": "12"});
        run(&mut s, "fields.set", params);
    }
    // The supply's row names the port it feeds from, which is the one text that may follow the name.
    let read = |s: &Session| -> Vec<String> {
        let of = [NavKind::Actuators, NavKind::Air]
            .into_iter()
            .flat_map(|k| cells(s, k))
            .flatten();
        of.map(|c| c.replace("-201X1:P0", "-201X1:1")).collect()
    };
    let before = read(&s);
    assert_eq!(cell(&s, NavKind::Actuators, "-201M2", "pressure"), "4");

    let ports: Vec<(Uuid, Vec<u16>)> = {
        let q = s.query();
        let functions = q.functions().ids();
        functions
            .map(|f| {
                let cps = q.get::<ew_derive::FunctionCps>(f);
                let fluid = cps.iter().filter(|c| ew_derive::is_fluid(&c.discipline));
                (f.as_uuid(), fluid.map(|c| c.idx).collect())
            })
            .filter(|(_, ports): &(_, Vec<u16>)| !ports.is_empty())
            .collect()
    };
    for (f, ports) in ports {
        let names: Vec<_> = ports
            .iter()
            .map(|i| json!({"idx": i, "designation": format!("P{i}")}))
            .collect();
        let params =
            json!({"kind": "function", "targets": [f.to_string()], "path": "cp_overrides", "value": names});
        run(&mut s, "fields.set", params);
    }
    assert_eq!(ports_named(&s, "-201M2"), ["P0", "P1"]);
    assert_eq!(read(&s), before);
}

/// The starter part `starter` begun again as a person's own ("Another like it") under the number `number`, with `fields` typed.
pub(crate) fn like(s: &mut Session, starter: &str, number: &str, fields: &[(&str, &str)]) -> Uuid {
    let copy = library_part(s, starter);
    let held = (s.library_parts().into_iter()).find(|c| c.id.as_uuid() == copy);
    let held = held.expect(starter);
    let of = s.library_part_draft(held.library_id.as_uuid(), held.item_id.as_uuid());
    let mut sheet = s
        .new_part_draft_copying(&of.expect("its sheet"))
        .expect("a sheet like it");
    let own = [("manufacturer", "Example"), ("part_number", number)];
    for (field, text) in own.iter().chain(fields) {
        s.set_draft_field(&mut sheet, field, text)
            .unwrap_or_else(|e| panic!("{field}: {e:?}"));
    }
    let new = s.new_part_command(&sheet).expect("it saves").command;
    run(s, &new.name, new.params);
    let q = s.query();
    let mut parts = q.parts().iter();
    let own = parts.find(|(_, c)| c.item.part_number.as_str() == number);
    own.expect("the project holds it").0.as_uuid()
}

/// A regulator part that says what it sets keeps doing so when its ports are named as its maker prints them.
#[test]
fn a_regulator_part_with_port_names_of_its_own_sets_its_pressure() {
    let (mut s, regulator) = regulated_sample();
    let part = like(
        &mut s,
        "EW-GEN-REG-1",
        "OWN-REG-2",
        &[("pieces[0].pins", "IN, OUT, R")],
    );
    // As a library says it, by the port's usual name; Parts shows it and does not ask for it.
    let copy = {
        let q = s.query();
        let mut copy = (**q.parts().get(Id::from_uuid(part)).unwrap()).clone();
        let sets = json!({"regulator": {"outlet": "2", "p_set": "4"}});
        let mut fluid = copy.item.sections.fluid.clone().unwrap_or_default();
        fluid.transform = Some(serde_json::from_value(sets).unwrap());
        copy.item.sections.fluid = Some(fluid);
        let (library, item) = (Uuid::from_u128(0x0e01), Uuid::from_u128(0x0e03));
        copy.library_id = Id::from_uuid(library);
        copy.item_id = Id::from_uuid(item);
        copy.id = ew_ids::v5::lib_copy_id(library, item);
        let hash = ew_format::library_copy_hash(&LibDocument::Part(copy.clone())).unwrap();
        copy.sha256 = ew_schema::Sha256(hash);
        copy
    };
    let old = {
        let q = s.query();
        let device = q.devices().get(Id::from_uuid(regulator)).unwrap().clone();
        device.parts[0].part.copy.to_string()
    };
    let params = json!({"devices": [regulator.to_string()], "part": copy.id.to_string(),
        "copies": [serde_json::to_value(LibDocument::Part(copy)).unwrap()], "mode": "replace", "from": old});
    run(&mut s, "part.assign", params);
    let named: Vec<_> = ports(&s, regulator).into_iter().map(|(name, _)| name).collect();
    assert_eq!(named, ["IN", "OUT", "R"]);
    assert_eq!(cell(&s, NavKind::Actuators, "-201M2", "pressure"), "4");
}

/// A supply plate feeds the valves of its terminal through its port 1, whatever the maker names that port: the
/// machine's cylinders read the pressure, the force and the air they read when the terminal itself was fed. What a
/// person typed at the plate's ports stays with them.
#[test]
fn a_supply_plate_with_port_names_of_its_own_feeds_the_terminal() {
    let mut s = sample();
    let read = |s: &Session| cells(s, NavKind::Actuators);
    let before = read(&s);
    assert_eq!(cell(&s, NavKind::Actuators, "-201M2", "pressure"), "6");

    let part = like(
        &mut s,
        "EW-GEN-VTS-1",
        "OWN-PLATE",
        &[("pieces[0].pins", "P, EA, EB")],
    );
    let ports = {
        let q = s.query();
        let fluid = &q.parts().get(Id::from_uuid(part)).unwrap().item.sections.fluid;
        serde_json::to_value(&fluid.as_ref().expect("fluid data").ports).unwrap()
    };
    let named: Vec<_> = (ports.as_array().unwrap().iter())
        .map(|p| (p["designation"].as_str().unwrap(), p["thread"].as_str().unwrap()))
        .collect();
    assert_eq!(named, [("P", "G1/4"), ("EA", "G1/4"), ("EB", "G1/4")]);

    let page = s.page_tables("201").expect("the fluid page").page;
    let symbol = s
        .starter_symbol_copy("ew.iso.valve-supply-plate@qet10")
        .expect("the symbol");
    let copies = (s.starter_embed("ew.iso.valve-supply-plate@qet10")).map_or_else(Vec::new, |e| e.copies);
    let at = s
        .slot_box(page, (300_000_000, 200_000_000), 1)
        .expect("a point")
        .0;
    let placed = run(
        &mut s,
        "device.place",
        json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [at.0, at.1],
            "target": {"from_part": {"letter": "Q", "part": part.to_string(), "template": 0}}, "copies": copies}),
    );
    let plate = (placed.created.iter()).find(|k| k.0 == Kind::Device);
    let plate = plate.expect("the plate").1.as_uuid();
    let terminal = device(&s, "-201K1");
    run(
        &mut s,
        "assembly.attach",
        json!({"parent": terminal.to_string(), "children": [{"device": plate.to_string()}]}),
    );
    let supply = function(&s, device(&s, "-201X1"));
    let line = line_at(&s, device(&s, "-201X1"), 0);
    run(
        &mut s,
        "connection.delete",
        json!({ "connections": [line.to_string()] }),
    );
    assert_ne!(read(&s), before, "nothing is fed");
    let port = |f: Uuid| json!({"cp": {"function": f.to_string(), "idx": 0}});
    let (a, b) = (port(supply), port(function(&s, plate)));
    run(
        &mut s,
        "connection.draw",
        json!({"a": a, "b": b, "kind": {"fluid": {}}}),
    );
    assert_eq!(read(&s), before);
}

pub(crate) fn ports_named(s: &Session, tag: &str) -> Vec<String> {
    ports(s, device(s, tag))
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}
