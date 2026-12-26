// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cylinder sensors in the window (doc 11 §3.4) on a writable copy of the sample's cylinder -201M1: Add sensors… from
//! the Fluid tab with its form and its line, the Sensors rows and their menus, Plug into an input…, Draw sensor… one
//! sensor after another with the HUD's count, Plug in instead… through a Bulk card, the Actuator table's row menu,
//! and Delete taking the marks along. Not here: the commands and their refusals (`ew-api`'s `cylinder_sensors.rs`).

use crate::common::{Tmp, at, done, form, refused, state, tables, toast};

use ew_viewmodel::command_bar::{hud, navigator_row_menu};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::properties::{RowMenuItem, RowValue, find_row};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};

/// A writable copy of the sample on 201 in `mode` without its cylinders' four sensors, so that -201M1 takes those of
/// the tests and their marks are the page's only ones.
fn sample(tmp: &Tmp, mode: Mode) -> ShellModel {
    let mut s = tmp.sample_in(mode, true, "201");
    let sensors = ["-201B1", "-201B2", "-201B3", "-201B4"].map(|t| select(&mut s, t));
    done(&mut s, "fluid.delete_sensor", json!({ "sensors": sensors }));
    done(&mut s, "select.set", json!({ "ids": [] }));
    s
}

/// The ID of the device tagged `tag`, selected as a navigator selects it.
fn select(s: &mut ShellModel, tag: &str) -> String {
    done(s, "select.set", json!({ "refs": [format!("tag:{tag}")] }));
    s.selection().items[0].0.to_string()
}

/// The text and the JSON value of row `key` of the sheet on show.
fn row(s: &ShellModel, key: &str) -> (String, Value) {
    let sheet = s.property_grid().sheet().expect("a sheet");
    match &find_row(sheet, key)
        .unwrap_or_else(|| panic!("the row {key}"))
        .1
        .value
    {
        RowValue::One { text, json } => (text.clone(), json.clone()),
        other => panic!("{key}: {other:?}"),
    }
}

/// The sensors of the actuator whose sheet is on show, from its Sensors rows: each row's text and its sensor's ID.
fn sensors(s: &ShellModel) -> Vec<(String, String)> {
    (0..)
        .map_while(|k| {
            let sheet = s.property_grid().sheet()?;
            let key = format!("device/derived.sensor[{k}]");
            find_row(sheet, &key)?;
            Some(row(s, &key))
        })
        .filter_map(|(text, json)| Some((text, json.as_str()?.to_owned())))
        .collect()
}

/// Puts the symbol on the pointer down at the first point of a 20 mm raster of the page on show where it stands on
/// nothing.
fn place_somewhere(s: &mut ShellModel) {
    let (w, h) = s.canvas().unwrap().sheet();
    for y in (40_000_000..h - 40_000_000).step_by(20_000_000) {
        for x in (40_000_000..w - 40_000_000).step_by(20_000_000) {
            if s.dispatch("canvas.press", &at((x, y), json!({}))) == Outcome::Done {
                done(s, "canvas.release", at((x, y), json!({})));
                return;
            }
        }
    }
    panic!("no free place on {:?}", s.current_folio());
}

/// The representations of device `device` on the page on show.
fn reps_of(s: &ShellModel, device: &str) -> usize {
    tables(s)
        .reps
        .iter()
        .filter(|r| r.device.is_some_and(|d| d.to_string() == device))
        .count()
}

/// Add sensors… is greyed in words until a cylinder is selected; its form ticks Retracted and Extended, offers the
/// starter's sensor part and says what it adds, following a tick; Add makes the two sensors, whose marks stand on the
/// cylinder's page, whose rows fill the cylinder's Sensors topic, and whose toast says how to connect them.
#[test]
fn add_sensors_opens_its_form_and_makes_the_two_sensors_of_a_cylinder() {
    let tmp = Tmp::new("sensors-add");
    let mut s = sample(&tmp, Mode::Gui);
    done(&mut s, "props.show", json!({ "on": true }));
    assert_eq!(
        refused(&mut s, "fluid.add_sensors", json!({})),
        "reason-sensor-select-actuator"
    );
    select(&mut s, "-201M1");
    assert!(sensors(&s).is_empty(), "no sensor yet");
    assert_eq!(row(&s, "device/derived.sensor[0]").0, "— add…");
    done(&mut s, "fluid.add_sensors", json!({}));
    let f = form(&s);
    assert_eq!(f.action, "fluid.add_sensors");
    let field = |name: &str| f.fields.iter().find(|x| x.name == name).expect(name).clone();
    assert_eq!(field("actuators").fixed(), Some("-201M1"));
    assert_eq!(
        ["retracted", "extended", "intermediate"].map(|n| field(n).value),
        ["true", "true", "false"]
    );
    let part = field("part");
    let chosen = part
        .options
        .iter()
        .find(|(v, _)| *v == part.value)
        .map(|(_, w)| w.as_str());
    assert!(
        chosen.is_some_and(|w| w.starts_with("EW-GEN-CYS-1 (")),
        "{:?}",
        part.options
    );
    let note = |s: &ShellModel| s.form_note(&form(s), "part").unwrap_or_default();
    let both = note(&s);
    assert!(
        both.starts_with("Adds ")
            && both.contains("(retracted) and ")
            && both.ends_with("(extended), part EW-GEN-CYS-1."),
        "{both}"
    );
    s.set_form_field("extended", "false");
    assert!(!note(&s).contains("(extended)"), "{}", note(&s));
    s.set_form_field("extended", "true");
    assert_eq!(note(&s), both);
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "the form closes");
    let made = sensors(&s);
    assert_eq!(made.len(), 2, "{made:?}");
    let tags: Vec<&str> = made
        .iter()
        .map(|(text, _)| text.split(" · ").next().unwrap_or_default())
        .collect();
    assert_eq!(
        both,
        format!(
            "Adds {} (retracted) and {} (extended), part EW-GEN-CYS-1.",
            tags[0], tags[1]
        )
    );
    assert!(
        made.iter().all(|(text, _)| text.ends_with(" · not connected")),
        "{made:?}"
    );
    assert!(
        toast(&s).starts_with(&format!(
            "Added {} (retracted) and {} (extended). Connect each",
            tags[0], tags[1]
        )),
        "{}",
        toast(&s)
    );
    for (_, id) in &made {
        assert_eq!(reps_of(&s, id), 1, "the mark on page 201");
    }
    s.shutdown();
}

/// A sensor plugged, then both drawn one after another (the plugged one unplugged first, the HUD counting), then the
/// first plugged in instead of its drawing through a Bulk card; the rows' menus offer what fits each state.
#[test]
fn sensors_are_plugged_drawn_one_after_another_and_plugged_in_instead() {
    let tmp = Tmp::new("sensors-connect");
    let mut s = sample(&tmp, Mode::Headless);
    done(&mut s, "props.show", json!({ "on": true }));
    let m1 = select(&mut s, "-201M1");
    done(&mut s, "fluid.add_sensors", json!({ "actuators": [m1] }));
    let ids: Vec<String> = sensors(&s).into_iter().map(|(_, id)| id).collect();
    let (b1, b2) = (ids[0].clone(), ids[1].clone());
    // The sensor's own Properties offer both ways in its menu's order: Electrical symbol above Input, each with its link.
    select(&mut s, "-201B1");
    let keys: Vec<String> = s
        .property_grid()
        .sheet()
        .expect("a sheet")
        .sections
        .iter()
        .flat_map(|x| x.rows.iter().map(|r| r.key.clone()))
        .collect();
    let at = |key: &str| {
        keys.iter()
            .position(|k| k == key)
            .unwrap_or_else(|| panic!("{key}: {keys:?}"))
    };
    assert!(at("device/derived.sensor_draw") < at("device/derived.sensor_input"));
    select(&mut s, "-201M1");
    // A sensor row's entries, Go to (where its input or its symbol is drawn) left out.
    let menu = |s: &ShellModel, k: usize| -> Vec<&'static str> {
        s.row_menu(&format!("device/derived.sensor[{k}]"))
            .into_iter()
            .filter_map(|i| match i {
                RowMenuItem::Sensor { action, .. } if action != "nav.goto" => Some(action),
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        menu(&s, 0),
        [
            "fluid.draw_sensor",
            "fluid.plug_sensor",
            "fluid.plug_terminal_sensors",
            "select.set",
            "fluid.delete_sensor"
        ]
    );

    done(&mut s, "fluid.plug_sensor", json!({ "sensors": [b2] }));
    assert!(toast(&s).starts_with("Plugged "), "{}", toast(&s));
    assert!(sensors(&s)[1].0.contains("(plugged into "), "{:?}", sensors(&s));
    assert_eq!(
        menu(&s, 1),
        [
            "fluid.plug_sensor",
            "fluid.draw_sensor",
            "fluid.unplug_sensor",
            "select.set",
            "fluid.delete_sensor"
        ]
    );

    // Both drawn: the plugged one is unplugged first, then the electrical page comes and the first is on the pointer.
    done(&mut s, "fluid.draw_sensor", json!({ "sensors": [b1, b2] }));
    assert_ne!(s.current_folio(), Some("201"), "an electrical page");
    assert!(
        toast(&s).starts_with("Unplugged "),
        "the unplug's toast stays: {}",
        toast(&s)
    );
    assert!(
        hud(&s).prompt.starts_with("sensor 1 of 2 · "),
        "{}",
        hud(&s).prompt
    );
    place_somewhere(&mut s);
    assert!(
        hud(&s).prompt.starts_with("sensor 2 of 2 · "),
        "{}",
        hud(&s).prompt
    );
    place_somewhere(&mut s);
    assert!(!hud(&s).prompt.starts_with("sensor "), "{}", hud(&s).prompt);
    assert_eq!((reps_of(&s, &b1), reps_of(&s, &b2)), (1, 1), "both drawn here");

    // Plug in instead…: a Bulk card previews the plug with the drawing deleted.
    done(&mut s, "tool.select", json!({}));
    done(&mut s, "fluid.plug_sensor", json!({ "sensors": [b1] }));
    assert_eq!(state(&s)["card"]["origin"], "bulk");
    done(&mut s, "preview.apply", json!({}));
    assert_eq!(reps_of(&s, &b1), 0, "its drawing deleted");
    s.shutdown();
}

/// The Actuator table's row of a cylinder offers Add sensors…, Plug into inputs of each station with free inputs and
/// Draw on an electrical page… for its sensors not connected; Delete of the cylinder's symbol takes their marks along.
#[test]
fn the_actuator_table_offers_its_sensors_and_delete_takes_the_marks() {
    let tmp = Tmp::new("sensors-table");
    let mut s = sample(&tmp, Mode::Headless);
    done(&mut s, "props.show", json!({ "on": true }));
    let m1 = select(&mut s, "-201M1");
    done(&mut s, "fluid.add_sensors", json!({ "actuators": [m1.clone()] }));
    let ids: Vec<String> = sensors(&s).into_iter().map(|(_, id)| id).collect();
    done(&mut s, "navigator.show", json!({ "kind": "actuators" }));
    let node = s
        .nav(NavKind::Actuators)
        .and_then(|n| n.table())
        .and_then(|t| t.nodes.iter().find(|n| n.label == "+FLD-201M1").cloned())
        .expect("the row of -201M1");
    let menu = navigator_row_menu(&s, NavKind::Actuators, &node);
    let ids_of: Vec<&str> = menu.iter().map(|i| i.id).collect();
    assert_eq!(ids_of[0], "fluid.add_sensors", "{ids_of:?}");
    let plug = menu
        .iter()
        .find(|i| i.id == "fluid.plug_sensor")
        .expect("Plug into inputs of a station");
    assert!(
        plug.label.starts_with("Plug into inputs of ") && plug.label.ends_with(" free)"),
        "{}",
        plug.label
    );
    assert_eq!(plug.params["sensors"], json!(ids));
    assert!(ids_of.contains(&"fluid.draw_sensor"), "{ids_of:?}");
    // Plug all sensors of the valve terminal that drives the cylinder: previewed, then applied in one step.
    let all = menu
        .iter()
        .find(|i| i.id == "fluid.plug_terminal_sensors")
        .expect("Plug all sensors of the valve terminal");
    done(&mut s, all.id, all.params.clone());
    assert_eq!(state(&s)["card"]["origin"], "bulk");
    done(&mut s, "preview.apply", json!({}));
    select(&mut s, "-201M1");
    assert!(
        sensors(&s)
            .iter()
            .all(|(words, _)| words.contains("(plugged into ")),
        "{:?}",
        sensors(&s)
    );
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "navigator.show", json!({ "kind": "actuators" }));

    // Delete of the cylinder's symbol takes its sensors' marks, and the sensors with them.
    done(&mut s, "page.goto", json!({ "folio": "201" }));
    let rep = tables(&s)
        .reps
        .iter()
        .find(|r| r.device.is_some_and(|d| d.to_string() == m1))
        .expect("the cylinder's symbol")
        .id;
    done(&mut s, "select.set", json!({ "ids": [rep.to_string()] }));
    done(&mut s, "edit.delete_selection", json!({}));
    for id in &ids {
        assert_eq!(reps_of(&s, id), 0, "its mark went with the cylinder");
    }
    s.shutdown();
}

/// Plug all sensors of the valve terminal on the sample with -201B1's signal wire taken away: the card names it as left
/// out, Apply plugs the two unplugged ones and says which took which input, and -201B1 keeps its symbol.
#[test]
fn plug_all_names_a_wired_sensor_it_leaves_out_and_says_the_pairs() {
    let tmp = Tmp::new("sensors-plug-all");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    let b1 = select(&mut s, "-201B1");
    done(
        &mut s,
        "select.set",
        json!({ "refs": ["wire:-201B1:BK -> -X1041:4/b"] }),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    done(
        &mut s,
        "fluid.unplug_sensor",
        json!({ "sensors": ["tag:-201B3", "tag:-201B4"] }),
    );
    let drawn = reps_of(&s, &b1);
    done(
        &mut s,
        "fluid.plug_terminal_sensors",
        json!({ "terminal": "tag:-201K1" }),
    );
    let notices: Vec<String> = s.preview_pane().notices().iter().map(|n| n.text()).collect();
    assert!(
        notices.iter().any(|n| n == "Not plugged, wired already: -201B1"),
        "{notices:?}"
    );
    done(&mut s, "preview.apply", json!({}));
    let said = toast(&s);
    assert!(
        said.starts_with("Plugged: -201B3 \u{2192} ")
            && said.contains(", -201B4 \u{2192} ")
            && !said.contains("-201B1"),
        "{said}"
    );
    assert_eq!(reps_of(&s, &b1), drawn, "its symbol stays");
    s.shutdown();
}

/// A sensor drawn but not wired to an input is plugged in **instead** of its drawing: its cylinder's row and its
/// Input row's link say so in the words of the refusal that sends a person there, in each language.
#[test]
fn a_drawn_sensor_without_an_input_is_plugged_in_instead() {
    let tmp = Tmp::new("sensors-half-wired");
    let mut s = tmp.sample_in(Mode::Headless, true, "104");
    done(&mut s, "props.show", json!({ "on": true }));
    select(&mut s, "-201B1");
    done(
        &mut s,
        "select.set",
        json!({ "refs": ["wire:-201B1:BK -> -X1041:4/b"] }),
    );
    done(&mut s, "edit.delete_selection", json!({}));
    for (lang, plug) in [("en", "Plug in instead…"), ("nl", "In plaats daarvan insteken…")] {
        assert!(ew_viewmodel::strings::set_locale(lang));
        select(&mut s, "-201M1");
        let menu: Vec<String> = (s.row_menu("device/derived.sensor[0]").into_iter())
            .filter_map(|i| match i {
                RowMenuItem::Sensor {
                    action: "fluid.plug_sensor",
                    label,
                    ..
                } => Some(ew_viewmodel::strings::text(label).to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(menu, [plug], "the menu of the cylinder's row");
        select(&mut s, "-201B1");
        let sheet = s.property_grid().sheet().expect("a sheet");
        let (_, input) = find_row(sheet, "device/derived.sensor_input").expect("the Input row");
        let link = (input.link.as_ref()).map(|l| ew_viewmodel::strings::render(&l.label));
        assert_eq!(link.as_deref(), Some(plug), "the Input row's link");
    }
    assert!(ew_viewmodel::strings::set_locale("en"));
    s.shutdown();
}

/// A cylinder selected by its tag turns as its symbol selected on the page does: its marks are not turned with it as a
/// group but go to the places N-FL-6 derives (doc 11 §3.4 rules 4 and 5: only Delete, Cut, Copy and Duplicate take
/// them along).
#[test]
fn a_cylinder_turned_by_its_tag_leaves_its_marks_to_their_derived_places() {
    let tmp = Tmp::new("sensors-turn");
    let mut s = sample(&tmp, Mode::Headless);
    let m1 = select(&mut s, "-201M1");
    done(&mut s, "fluid.add_sensors", json!({ "actuators": [m1.clone()] }));
    let marks = |s: &ShellModel| -> Vec<((i64, i64), u8)> {
        let t = tables(s);
        let mut out: Vec<_> = (t.reps.iter())
            .filter(|r| {
                r.device.is_some_and(|d| d.to_string() != m1) && r.symbol_key.contains("cylinder-sensor")
            })
            .map(|r| (r.pos, r.orient))
            .collect();
        out.sort_unstable();
        out
    };
    let rep = tables(&s)
        .reps
        .iter()
        .find(|r| r.device.is_some_and(|d| d.to_string() == m1))
        .expect("the cylinder's symbol")
        .id;
    done(&mut s, "select.set", json!({ "ids": [rep.to_string()] }));
    done(&mut s, "tool.rotate_cw", json!({}));
    let by_symbol = marks(&s);
    done(&mut s, "edit.undo", json!({}));
    select(&mut s, "-201M1");
    done(&mut s, "tool.rotate_cw", json!({}));
    assert_eq!(marks(&s).len(), 2, "both marks on the page");
    assert_eq!(marks(&s), by_symbol);
    s.shutdown();
}

/// A sensor part with a mark of his own, drawn on another grid than the page: its mark is not drawn beside the
/// cylinder, and placed from Devices it is his, as a copy on the page's grid.
#[test]
fn a_sensor_s_own_mark_is_the_one_placed_from_devices() {
    let tmp = Tmp::new("sensors-own-mark");
    let mut s = sample(&tmp, Mode::Gui);
    crate::common::own_open(&mut s, "EW-GEN-CYS-1", "OWN-CYS");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "change"}));
    let his = s.symbol_editor().expect("its drawing").draft.key.clone();
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "props.show", json!({ "on": true }));
    select(&mut s, "-201M1");
    done(&mut s, "fluid.add_sensors", json!({}));
    let part = (form(&s).fields.iter())
        .find(|f| f.name == "part")
        .and_then(|f| f.options.iter().find(|(_, w)| w.starts_with("OWN-CYS")))
        .map(|(v, _)| v.clone())
        .expect("his sensor is offered");
    s.set_form_field("part", &part);
    s.set_form_field("extended", "false");
    assert_eq!(s.submit_form(), Outcome::Done);
    let (_, sensor) = sensors(&s).remove(0);
    assert_eq!(reps_of(&s, &sensor), 0, "{}", toast(&s));
    assert!(
        toast(&s).contains("Place it on the page from Devices. Added "),
        "{}",
        toast(&s)
    );
    done(&mut s, "place.pick", json!({ "function": sensor }));
    place_somewhere(&mut s);
    let marks: Vec<String> = (tables(&s).reps.iter())
        .filter(|r| r.device.is_some_and(|d| d.to_string() == sensor))
        .map(|r| r.symbol_key.clone())
        .collect();
    assert!(
        matches!(&marks[..], [k] if k.starts_with(&his)),
        "{his}: {marks:?}"
    );
    s.shutdown();
}
