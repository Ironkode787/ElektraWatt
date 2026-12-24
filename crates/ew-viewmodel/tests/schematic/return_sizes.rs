// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The return of a protected circuit takes the size of its feeder (doc 08 §4.2): the 0 V wire of a lamp behind a breaker
//! stood in the lists in the size of the profile beside a feeder in the breaker's. A source, breakers and a load of
//! one's own, made in Parts and wired on a page.

use crate::common;
use crate::infeeds::clamps;
use crate::own_sources::{SOURCES, field, found, make, part, place, project, save};
use crate::supply_form::{strip, terminals, wire, wire_row};

use common::{Tmp, done, own_open};
use ew_viewmodel::properties::chip_text;
use ew_viewmodel::properties::find_row;
use ew_viewmodel::shell::ShellModel;
use serde_json::json;

const SIZE: &str = "connection/derived.csa";

/// The cross-section of the one wire at `pin`, and where its chip says it comes from.
fn size(s: &mut ShellModel, pin: &str) -> (String, String) {
    let (text, _) = wire_row(s, pin, SIZE);
    let (_, row) = find_row(s.property_grid().sheet().expect("the wire"), SIZE).expect("its size");
    (text, chip_text(&row.provenance))
}

/// The return of a circuit behind a breaker of 16 A takes its feeder's size, back to the supply, and says whose circuit it
/// returns. Once it collects a second circuit, behind a breaker of one's own of 25 A, all of it has the size of its class
/// again: the sum is no size this rule knows, and two sizes in one return would meet at a clamp for one conductor.
#[test]
fn a_return_takes_the_size_of_its_feeder() {
    let tmp = Tmp::new("return-sizes");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[0]);
    own_open(&mut s, "EW-GEN-MCB-1", "BIG");
    field(&mut s, "tech:rated_current", "25 A");
    save(&mut s);
    part(&mut s, "box", "HEATER");
    for pin in ["1", "2"] {
        done(&mut s, "part.pin", json!({"add": true, "name": pin}));
    }
    save(&mut s);
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let source = place(&mut s, "ONE", (30, 12));
    let small = place(&mut s, "EW-GEN-MCB-1", (12, 28));
    let big = place(&mut s, "BIG", (30, 28));
    let lamp = place(&mut s, "EW-GEN-LMP-1", (12, 40));
    let heater = place(&mut s, "HEATER", (30, 40));
    strip(&mut s, &["1"], (20, 54), (4, 0), 0);
    // The strip turns its field side to the first wire, and the clamps take each other's names.
    let ends = |s: &ShellModel| -> [String; 2] {
        let at = clamps(s, &terminals(s)[0]);
        [at[0].label.clone(), at[1].label.clone()]
    };
    let [_, first] = ends(&s);
    wire(&mut s, &[&first, &format!("{source}:-")]);
    let [upper, lower] = ends(&s);
    let before = size(&mut s, &lower).0;
    wire(&mut s, &[&format!("{source}:+"), &format!("{small}:1")]);
    wire(&mut s, &[&format!("{small}:2"), &format!("{lamp}:X1")]);
    wire(&mut s, &[&format!("{lamp}:X2"), &upper]);
    let fed = size(&mut s, &format!("{small}:2"));
    let back = size(&mut s, &format!("{lamp}:X2"));
    let common = size(&mut s, &lower);
    assert!(fed.0.starts_with("2.5"), "{fed:?}");
    assert_eq!((&back.0, &common.0), (&fed.0, &fed.0), "{back:?} {common:?}");
    assert!(
        back.1.contains(&format!("returns the circuit of {small}")),
        "{back:?}"
    );

    // One set by hand below its feeder's is reported as the feeder's would be.
    done(&mut s, "props.set", json!({"row": SIZE, "value": "1.5"}));
    let said = found(&tmp, &mut s, "EW-POT-022");
    assert!(said.len() == 1 && said[0].contains(&small), "{said:?}");
    done(&mut s, "edit.undo", json!({}));

    wire(&mut s, &[&format!("{small}:1"), &format!("{big}:1")]);
    wire(&mut s, &[&format!("{big}:2"), &format!("{heater}:1")]);
    wire(&mut s, &[&format!("{heater}:2"), &upper]);
    assert!(size(&mut s, &format!("{big}:2")).0.starts_with('6'));
    for pin in [format!("{heater}:2"), format!("{lamp}:X2"), lower] {
        assert_eq!(size(&mut s, &pin).0, before, "{pin}");
    }
    s.shutdown();
}
