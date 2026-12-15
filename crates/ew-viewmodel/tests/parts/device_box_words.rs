// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The device box says what it does with what a person typed: a pin's place between two steps of the pin
//! grid lands on a step and a note says where.

use crate::common::{Tmp, actual_size, done, own_open};
use ew_viewmodel::shell::ShellModel;
use ew_viewmodel::shell::symbol_document::DeviceBox;
use serde_json::json;

fn device_box(s: &ShellModel) -> &DeviceBox {
    s.symbol_editor()
        .expect("the editor")
        .device_box()
        .expect("the device box")
}

/// Whether a note of the session reads `text`.
fn noted(s: &ShellModel, text: &str) -> bool {
    s.notifications().entries().any(|n| n.text.contains(text))
}

#[test]
fn a_pin_typed_between_two_steps_says_where_it_stands() {
    let tmp = Tmp::new("device-box-pin-step");
    let mut s = actual_size(&tmp, "102");
    own_open(&mut s, "EW-GEN-PSU-1", "PSU-OWN");
    done(&mut s, "parts.draw", json!({"what": "box"}));
    let pin = device_box(&s).pin_table()[3].idx;
    // On a step: no word.
    done(&mut s, "part.pin", json!({"pin": pin, "side": "right", "at": 8}));
    assert!(!noted(&s, "The pin stands at"));
    // 5 mm lies between the steps 4 and 8 mm of the 4 mm grid: the pin goes to 4 mm, and the note says so.
    done(&mut s, "part.pin", json!({"pin": pin, "side": "right", "at": 5}));
    assert!(
        noted(
            &s,
            "The pin stands at 4 mm: a pin stands on a step of 4 mm, clear of the corners, and 5 mm is not one."
        ),
        "{:?}",
        s.notifications()
            .entries()
            .map(|n| n.text.clone())
            .collect::<Vec<_>>()
    );
}

/// A width typed narrower than the box's pins let it be: the box stops a step past the farthest pin of its top and
/// bottom edges, and a note names that pin; the same for a height. A box wider than every drawing area of the project's
/// schematic pages says so at Save.
#[test]
fn a_box_that_goes_no_smaller_or_is_too_wide_says_why() {
    let tmp = Tmp::new("device-box-floor");
    let mut s = actual_size(&tmp, "102");
    done(&mut s, "parts.new", json!({"start": "box"}));
    for (field, value) in [("part_number", "BOX-FLOOR"), ("manufacturer", "Example")] {
        done(&mut s, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["A", "B", "C"] {
        done(&mut s, "part.pin", json!({"add": true, "name": name}));
    }
    done(&mut s, "parts.draw", json!({"what": "box"}));
    done(&mut s, "part.box_size", json!({"width": 40, "height": 40}));
    let table = device_box(&s).pin_table();
    for (k, l) in table.iter().enumerate() {
        done(
            &mut s,
            "part.pin",
            json!({"pin": l.idx, "side": "top", "at": 8 * (k + 1)}),
        );
    }
    done(&mut s, "part.box_size", json!({"width": 8, "height": 40}));
    let names: Vec<String> = s.notifications().entries().map(|n| n.text.clone()).collect();
    assert!(
        names
            .iter()
            .any(|t| t.starts_with("The box goes no narrower than 28 mm: pin C stands")),
        "{names:#?}"
    );
    // A box wider than any page's drawing area.
    done(&mut s, "part.box_size", json!({"width": 2000, "height": 40}));
    // The first Save closes the box onto the sheet, the second saves the part.
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.save", json!({}));
    let names: Vec<String> = s.notifications().entries().map(|n| n.text.clone()).collect();
    let wide = (names.iter())
        .find(|t| t.starts_with("The box of BOX-FLOOR is 2000 mm wide, wider than the drawing area"))
        .unwrap_or_else(|| panic!("{names:#?}"));
    // The widest area as the window writes a length: two decimals at most (it said "269.875 mm").
    let widest = (wide.split(" (").nth(1))
        .and_then(|r| r.split(" mm at the widest").next())
        .expect("the widest area");
    assert!(
        widest.split('.').nth(1).is_none_or(|d| d.len() <= 2),
        "{wide}"
    );
}
