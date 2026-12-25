// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A sensor's lead in the Cable form (doc 08 §7.2): on the wires of a sensor's symbol it opens with the pins' cores and
//! the tick Pre-assembled the parts say, and on the next sensor of the same part Apply alone makes the lead. EW-CORE-034's
//! fix opens it on the wires the finding names (§7.7).

use crate::common;

use common::{Tmp, done, form, select_ids, tables};
use ew_viewmodel::ew_api::Session;
use ew_viewmodel::ew_api::output::Uuid;
use ew_viewmodel::shell::{FormDialog, Mode, ShellModel};
use serde_json::{Map, Value, json};

/// The wires of the page shown that end at the electrical symbol of the sensor `tag`, in no cable, selected.
fn select_lead(s: &mut ShellModel, tmp: &Tmp, tag: &str) -> Vec<String> {
    done(s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
    let wires: Vec<Uuid> = (tables(s).connections.iter())
        .map(|c| c.id)
        .filter(|w| {
            (session.connection_words("104", *w)).is_some_and(|t| t.english().contains(&format!("{tag}:")))
        })
        .collect();
    assert_eq!(wires.len(), 3, "{tag}");
    if let Some(cable) = session.cable_of_wire(wires[0]) {
        done(s, "cable.delete", json!({"cable": cable.to_string()}));
    }
    let wires: Vec<String> = wires.iter().map(Uuid::to_string).collect();
    select_ids(s, &wires);
    wires
}

fn value(f: &FormDialog, name: &str) -> String {
    let field = f.fields.iter().find(|x| x.name == name);
    field.unwrap_or_else(|| panic!("{name}")).value.clone()
}

/// Apply on the open form, as it stands.
fn apply(s: &mut ShellModel) {
    let f = form(s);
    let mut p: Map<String, Value> = (f.fields.iter())
        .map(|x| (x.name.to_string(), json!(x.value)))
        .collect();
    let cores: Vec<String> = (f.table.expect("the cores").rows.into_iter())
        .map(|r| r.cells[0].clone())
        .collect();
    p.insert("cores".to_owned(), json!(cores));
    done(s, f.action, Value::Object(p));
}

#[test]
fn the_form_opens_on_a_sensors_lead_and_apply_alone_makes_the_next() {
    let tmp = Tmp::new("sensor-lead-form");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    // Both sensors' wires in no cable.
    for tag in ["-201B2", "-201B1"] {
        select_lead(&mut s, &tmp, tag);
    }
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    // The starter sensor cable (matching the pins' colours) is proposed, never a power cable.
    assert_eq!(value(&f, "part"), "EW-GEN-CBL-29");
    // Nothing says that a maker made its ends: a person does.
    assert_eq!(value(&f, "pre_assembled"), "false");
    s.set_form_field("pre_assembled", "true");
    s.set_form_field("type", "3x0.25");
    s.set_form_field("length", "2");
    assert_eq!(
        value(&form(&s), "pre_assembled"),
        "true",
        "a tick set by hand stays"
    );
    let mut cores: Vec<String> = (form(&s).table.expect("the cores").rows.into_iter())
        .map(|r| r.cells[0].clone())
        .collect();
    cores.sort();
    assert_eq!(cores, ["BK", "BN", "BU"]);
    apply(&mut s);
    select_lead(&mut s, &tmp, "-201B2");
    done(&mut s, "cable.from_wires", json!({}));
    let f = form(&s);
    assert_eq!(
        ["type", "length", "pre_assembled"].map(|n| value(&f, n)),
        ["3X0.25", "2", "true"]
    );
    apply(&mut s);
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
    let q = session.query();
    let leads: Vec<Value> = (q.devices().iter())
        .filter_map(|(_, d)| d.aspects.cable.as_ref())
        .filter(|c| c.pre_assembled)
        .map(|c| serde_json::to_value(&c.length).expect("a length"))
        .collect();
    assert_eq!(leads, vec![json!({"manual": 2_000_000_000_i64}); 2]);
}

/// Doc 08 §7.3: the tick follows the cable type chosen, a cable sold by the metre off, one whose part says Pre-assembled
/// on; one set by hand stays whatever type follows. A type made with New cable type… comes back with what was said of it
/// in Parts.
#[test]
fn the_tick_follows_what_the_cables_part_says() {
    let tmp = Tmp::new("sensor-lead-follows");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    select_lead(&mut s, &tmp, "-201B2");
    let lead = select_lead(&mut s, &tmp, "-201B1");
    done(&mut s, "cable.from_wires", json!({}));
    let tick = |s: &ShellModel| value(&form(s), "pre_assembled");
    s.set_form_field("part", "<new cable type>");
    for (field, text) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-LEAD-3"),
        ("unit", "piece"),
        ("cable.pe", "false"),
        ("cable.csa", "0.25"),
        ("sections.cable.pre_assembled", "true"),
    ] {
        done(&mut s, "parts.field", json!({"field": field, "value": text}));
    }
    done(&mut s, "parts.save", json!({}));
    assert_eq!(
        (value(&form(&s), "type"), tick(&s)),
        ("OWN-LEAD-3".to_owned(), "true".to_owned())
    );
    s.set_form_field("type", "EW-GEN-CBL-29");
    assert_eq!(tick(&s), "false");
    s.set_form_field("type", "OWN-LEAD-3");
    assert_eq!(tick(&s), "true");
    s.set_form_field("pre_assembled", "false");
    s.set_form_field("type", "3x0.25");
    s.set_form_field("type", "OWN-LEAD-3");
    assert_eq!(tick(&s), "false", "taken off by hand");
    done(&mut s, "ui.dismiss", json!({}));
    // A script without the tick gets what the type it names says.
    select_ids(&mut s, &lead);
    done(
        &mut s,
        "cable.from_wires",
        json!({"type": "OWN-LEAD-3", "length": "2"}),
    );
    select_ids(&mut s, &lead);
    done(&mut s, "cable.from_wires", json!({}));
    assert_eq!(tick(&s), "true");
}

/// Untouched, a selection that is no device's lead has the tick off, and unticking a lead's makes a cable from the reel.
#[test]
fn the_tick_is_off_on_other_wires_and_can_be_taken_off() {
    let tmp = Tmp::new("sensor-lead-tick");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let lead = select_lead(&mut s, &tmp, "-201B1");
    done(&mut s, "cable.from_wires", json!({}));
    s.set_form_field("type", "3x0.25");
    s.set_form_field("pre_assembled", "true");
    s.set_form_field("pre_assembled", "false");
    apply(&mut s);
    select_ids(&mut s, &lead);
    done(&mut s, "cable.from_wires", json!({}));
    assert_eq!(value(&form(&s), "pre_assembled"), "false");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "page.goto", json!({"folio": "101"}));
    let other: Vec<String> = (tables(&s).connections.iter())
        .filter(|c| c.kind == "wire")
        .take(2)
        .map(|c| c.id.to_string())
        .collect();
    select_ids(&mut s, &other);
    done(&mut s, "cable.from_wires", json!({}));
    assert_eq!(value(&form(&s), "pre_assembled"), "false");
}

/// Doc 08 §7.7: Make a cable of them… of a sensor's loose wires, on another page, shows their page with them selected and
/// the Cable form on them; Apply makes the lead, and the finding is gone.
#[test]
fn the_fix_of_a_sensors_loose_wires_opens_the_form_on_them() {
    let tmp = Tmp::new("sensor-lead-fix");
    let mut s = tmp.sample_in(Mode::Gui, true, "104");
    let mut wires = select_lead(&mut s, &tmp, "-201B1");
    let finding = |s: &mut ShellModel| {
        done(s, "file.save", json!({}));
        let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
        let report = session.check(
            session.online_scheme(),
            ew_viewmodel::ew_api::checks::CheckMode::Online,
        );
        (report.findings.iter())
            .find(|f| f.rule == "EW-CORE-034" && f.message().contains("-201B1"))
            .map(|f| f.fingerprint.to_string())
    };
    let print = finding(&mut s).expect("the loose wires are named");
    done(&mut s, "page.goto", json!({"folio": "101"}));
    done(&mut s, "messages.fix", json!({"finding": print}));
    let f = form(&s);
    assert_eq!(f.action, "cable.from_wires");
    assert_eq!(f.table.expect("the cores").rows.len(), 3);
    let mut selected: Vec<String> = (s.selection().items.iter()).map(|e| e.0.to_string()).collect();
    selected.sort();
    wires.sort();
    assert_eq!(selected, wires);
    s.set_form_field("type", "3x0.25");
    apply(&mut s);
    assert_eq!(finding(&mut s), None);
}

/// Wires given to the form that lie on two pages are all its rows and all cores after Apply; the form opened on the
/// selection afterwards is about the selection.
#[test]
fn the_form_takes_the_wires_of_a_finding_on_two_pages() {
    let tmp = Tmp::new("sensor-lead-pages");
    let mut s = tmp.sample_in(Mode::Gui, true, "101");
    let far = (tables(&s).connections.iter())
        .find(|c| c.kind == "wire")
        .map(|c| c.id.to_string())
        .expect("a wire");
    done(&mut s, "page.goto", json!({"folio": "104"}));
    let near = select_lead(&mut s, &tmp, "-201B1");
    let given = [near[0].clone(), far.clone()];
    done(&mut s, "cable.from_wires", json!({"wires": given}));
    assert_eq!(form(&s).table.expect("the cores").rows.len(), 2);
    s.set_form_field("type", "2x0.75");
    apply(&mut s);
    done(&mut s, "file.save", json!({}));
    let (session, _) = Session::open_read_only(&tmp.sample_copy(), "test").expect("the saved copy");
    let cables = given.map(|w| session.cable_of_wire(Uuid::parse_str(&w).expect("an ID")));
    assert!(cables[0].is_some() && cables[0] == cables[1], "{cables:?}");
    select_ids(&mut s, &near[1..]);
    done(&mut s, "cable.from_wires", json!({}));
    assert_eq!(form(&s).table.expect("the cores").rows.len(), 2);
    done(&mut s, "ui.dismiss", json!({}));
}
