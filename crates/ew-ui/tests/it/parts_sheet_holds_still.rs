// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet of Parts holds still (doc 07 §5.4): what the program says comes and goes without moving a field. A
//! warning is a mark in its field, a table's and a form's on the one line at their foot that is always there, and a
//! picture stands in a box of a fixed height. A person who types from a data sheet looks at the paper; a value typed
//! into a field that has moved is lost. Each case is a part of the person's own, made in the window.

use crate::own_parts::new_project;
use crate::support::Tmp;

use ew_ui::visual::{Driver, Input};
use ew_viewmodel::shell::Outcome;
use serde_json::json;

/// Sends `action` with `params` to the shell and paints the frame after it.
fn done(d: &mut Driver, action: &str, params: serde_json::Value) {
    assert_eq!(
        d.shell_mut().dispatch(action, &params),
        Outcome::Done,
        "{action} {params}"
    );
    d.input(&Input::Hover { at: (4, 4) });
    d.settle();
}

/// The heights of the widgets named `names`, each the last of its name (the sheet's, not the contents list's).
fn heights(d: &Driver, names: &[&str]) -> Vec<(String, Option<i64>)> {
    let labels = d.labels();
    names
        .iter()
        .map(|n| {
            let y = labels.iter().rfind(|(l, _)| l == n).map(|(_, at)| at.1);
            ((*n).to_owned(), y)
        })
        .collect()
}

/// A new part of `start` with a maker and a number, open in Parts.
fn new_part(d: &mut Driver, start: &str) {
    d.enable_accesskit();
    done(d, "parts.new", json!({ "start": start }));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "OWN-1")] {
        done(d, "parts.field", json!({ "field": field, "value": value }));
    }
}

/// The fields of In the cabinet, which follow Connection points.
const CABINET: [&str; 3] = ["Width", "Height", "Depth"];

#[test]
fn the_fields_after_connection_points_stand_while_a_terminals_clamps_are_given() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    new_part(&mut d, "terminal");
    let before = heights(&d, &CABINET);
    assert!(before.iter().all(|(_, y)| y.is_some()), "{before:?}");
    let rows = d
        .shell_mut()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .and_then(|e| e.sheet.table("cp_pattern"))
        .map_or(0, |t| t.rows.len());
    assert!(rows > 0, "a terminal has clamps");
    for i in 0..rows {
        for (member, value) in [
            ("clamp_type", "push_in"),
            ("csa_min", "0.14"),
            ("csa_max", "1.5"),
            ("max_conductors", "1"),
        ] {
            done(
                &mut d,
                "parts.field",
                json!({ "field": format!("cp_pattern[{i}].{member}"), "value": value }),
            );
        }
    }
    assert_eq!(
        heights(&d, &CABINET),
        before,
        "nothing moved as the clamps' warning went"
    );
    d.shell_mut().shutdown();
}

#[test]
fn the_fields_after_on_the_schematic_stand_while_a_boxs_pin_gets_what_it_carries() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    new_part(&mut d, "box");
    for name in ["1", "2"] {
        done(&mut d, "part.pin", json!({ "add": true, "name": name }));
    }
    let before = heights(&d, &CABINET);
    assert!(before.iter().all(|(_, y)| y.is_some()), "{before:?}");
    let pins: Vec<_> = d
        .shell_mut()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .map(|e| e.sheet.pins.iter().map(|p| p.idx).collect())
        .unwrap_or_default();
    let role = ew_viewmodel::ew_api::part_box::pin_roles()
        .into_iter()
        .next()
        .expect("a role");
    for pin in pins {
        done(&mut d, "part.pin", json!({ "pin": pin, "role": role }));
    }
    assert_eq!(
        heights(&d, &CABINET),
        before,
        "nothing moved as the pins' warning went"
    );
    d.shell_mut().shutdown();
}

/// The top of the last widget labelled `label`, in points.
fn top(h: &egui_kittest::Harness<'_, ew_ui::app::App>, label: &str) -> f32 {
    crate::support::off_chrome(h, label)
        .unwrap_or_else(|| panic!("no {label}"))
        .rect()
        .top()
}

/// Add a piece clicked: the pieces above stand where they stood (the sheet slid up a row to keep the button still), and
/// the new piece takes the keys.
#[test]
fn add_a_piece_leaves_the_pieces_where_they_stand_and_gives_the_new_one_the_keys() {
    use crate::support::{Scripted, dispatch, harness, settle};
    use egui_kittest::kittest::NodeT as _;
    let tmp = Tmp::new();
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "device"}));
    for (i, what, pins) in [(0, "ew.fn.coil", "A1, A2"), (1, "ew.fn.contact-no", "1/L1, 2/T1")] {
        dispatch(&mut h, "parts.row", json!({"table": "pieces"}));
        for (field, value) in [("what", what), ("pins", pins)] {
            dispatch(
                &mut h,
                "parts.field",
                json!({"field": format!("pieces[{i}].{field}"), "value": value}),
            );
        }
    }
    settle(&mut h);
    let rows = ["Function of piece 1", "Function of piece 2"];
    let before: Vec<f32> = rows.iter().map(|r| top(&h, r)).collect();
    crate::support::off_chrome(&h, "+ Add a piece")
        .expect("Add a piece")
        .click();
    settle(&mut h);
    let after: Vec<f32> = rows.iter().map(|r| top(&h, r)).collect();
    assert_eq!(after, before, "the pieces stand where they stood");
    let new = crate::support::off_chrome(&h, "Function of piece 3").expect("the new piece");
    assert!(new.accesskit_node().is_focused(), "the new piece has the keys");
}

/// A voltage that a return cannot give is refused on the form's line, under fields that stand where they stood; the
/// banner over the place would move them all.
#[test]
fn the_fields_stand_while_a_pin_refuses_what_it_gives() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    new_part(&mut d, "box");
    done(&mut d, "part.pin", json!({ "add": true, "name": "0V" }));
    done(&mut d, "part.pin", json!({ "pin": 0, "role": "m" }));
    let shown = ["Name of pin 0V", "Width", "Height", "Depth"];
    let before = heights(&d, &shown);
    assert!(before.iter().all(|(_, y)| y.is_some()), "{before:?}");
    let out = d
        .shell_mut()
        .dispatch("part.pin", &json!({ "pin": 0, "gives": "5 V DC" }));
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    d.input(&Input::Hover { at: (4, 4) });
    d.settle();
    assert_eq!(heights(&d, &shown), before, "nothing moved");
    let said = "0V carries M, which is a return at 0 V.";
    assert!(d.texts().iter().any(|t| t.contains(said)), "{:?}", d.texts());
    d.shell_mut().shutdown();
}

/// The fields of a pin show what is typed in them whole: a name of the data sheet and the voltage the pin gives. In a
/// grid a field takes the width its column had, which started at that of an icon.
#[test]
fn a_pins_fields_show_a_name_and_a_voltage_whole() {
    use crate::support::{Scripted, dispatch, harness, settle};
    let tmp = Tmp::new();
    let mut h = harness(&tmp, Scripted::default(), None);
    settle(&mut h);
    dispatch(
        &mut h,
        "file.new",
        json!({"dir": tmp.0.join("p.ew"), "template": "builtin"}),
    );
    dispatch(&mut h, "parts.open", json!({}));
    dispatch(&mut h, "parts.new", json!({"start": "box"}));
    dispatch(&mut h, "part.pin", json!({"add": true, "name": "+24V"}));
    settle(&mut h);
    for label in ["Name of pin +24V", "Output voltage of pin +24V"] {
        let field = crate::support::off_chrome(&h, label).unwrap_or_else(|| panic!("no {label}"));
        let width = field.rect().width();
        assert!(width >= 100.0, "{label}: {width} points");
    }
}

#[test]
fn ready_for_stands_while_the_front_picture_comes() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    new_part(&mut d, "device");
    let first = "Ready for";
    let before = heights(&d, &[first]);
    assert!(before[0].1.is_some(), "Ready for: {:?}", d.texts());
    for (field, value) in [("mech.width", "45"), ("mech.height", "85")] {
        done(&mut d, "parts.field", json!({ "field": field, "value": value }));
    }
    assert_eq!(heights(&d, &[first]), before, "the front came in its box");
    d.shell_mut().shutdown();
}

/// Ctrl+S with the cursor in a field of the sheet saves the part, the text typed in it with it (doc 07 §5.4). It did
/// nothing until the person clicked outside the field.
#[test]
fn ctrl_s_in_a_field_saves_the_part() {
    let tmp = Tmp::new();
    let mut d = new_project(&tmp);
    new_part(&mut d, "device");
    let at = d.find("Description").expect("the Description field");
    d.input(&Input::Click {
        at,
        button: egui::PointerButton::Primary,
        mods: egui::Modifiers::NONE,
    });
    d.input(&Input::Type {
        text: "Relay".to_owned(),
    });
    d.input(&Input::Key {
        key: Some(egui::Key::S),
        mods: egui::Modifiers {
            ctrl: true,
            command: true,
            ..egui::Modifiers::NONE
        },
        repeat: 1,
    });
    d.settle();
    let open = d
        .shell_mut()
        .parts_place()
        .and_then(|p| p.sheet.as_ref())
        .map(|o| (o.changed, o.sheet.text("description").to_owned()));
    assert_eq!(
        open,
        Some((false, "Relay".to_owned())),
        "saved with what was typed"
    );
    d.shell_mut().shutdown();
}
