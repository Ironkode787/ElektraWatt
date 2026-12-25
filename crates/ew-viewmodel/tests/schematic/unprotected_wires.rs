// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What protects a wire that no breaker of the drawing stands before (doc 08 §4.2): behind a device drawn as a box, the
//! largest feeder of that device; before the first protective device, what the project states of its supply, and where it
//! states nothing the check names the wires (EW-POT-025). The box and the breakers are a person's own parts.

use crate::common;
use crate::infeeds::{clamps, float};
use crate::own_sources::{SOURCES, field, found, make, part, place, project, save};
use crate::supply_form::{strip, terminals, wire, wire_row};

use common::{Tmp, done, own_open, toast};
use ew_viewmodel::properties::{chip_text, find_row};
use ew_viewmodel::shell::{Outcome, ShellModel};
use serde_json::json;

const SIZE: &str = "connection/derived.csa";
const RATING: &str = "project/supply.origin.upstream_rating";

/// The cross-section of the one wire at `pin`, and where its chip says it comes from.
fn size(s: &mut ShellModel, pin: &str) -> (String, String) {
    let (text, _) = wire_row(s, pin, SIZE);
    let (_, row) = find_row(s.property_grid().sheet().expect("the wire"), SIZE).expect("its size");
    (text, chip_text(&row.provenance))
}

/// A box of one's own with the pins `pins`, each with what it carries.
fn own_box(s: &mut ShellModel, number: &str, pins: &[(&str, &str)]) {
    part(s, "box", number);
    for (idx, (name, role)) in pins.iter().enumerate() {
        done(s, "part.pin", json!({"add": true, "name": name}));
        if !role.is_empty() {
            done(s, "part.pin", json!({"pin": idx, "role": role}));
        }
    }
    save(s);
}

fn back_to_the_page(s: &mut ShellModel) {
    while s.parts_place().is_some() {
        done(s, "parts.back", json!({}));
    }
}

/// The wires behind a box that two breakers feed, one of 16 and one of 25 A, take the size of the larger feeder and say
/// so, over a second box behind the first too; the pin that carries a signal keeps its class's.
#[test]
fn a_wire_behind_a_box_takes_the_size_of_its_largest_feeder() {
    let tmp = Tmp::new("behind-a-box");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[0]);
    own_open(&mut s, "EW-GEN-MCB-1", "BIG");
    field(&mut s, "tech:rated_current", "25 A");
    save(&mut s);
    own_box(
        &mut s,
        "FILTER",
        &[("1", ""), ("2", ""), ("3", ""), ("4", ""), ("OK", "signal")],
    );
    back_to_the_page(&mut s);
    let source = place(&mut s, "ONE", (30, 12));
    let [small, big] = [("EW-GEN-MCB-1", 12), ("BIG", 26)].map(|(n, x)| place(&mut s, n, (x, 28)));
    let [first, second] = [40, 52].map(|y| place(&mut s, "FILTER", (20, y)));
    let lamps = [44, 50, 56].map(|x| place(&mut s, "EW-GEN-LMP-1", (x, 40)));
    wire(&mut s, &[&format!("{source}:+"), &format!("{small}:1")]);
    wire(&mut s, &[&format!("{small}:1"), &format!("{big}:1")]);
    wire(&mut s, &[&format!("{small}:2"), &format!("{first}:1")]);
    wire(&mut s, &[&format!("{big}:2"), &format!("{first}:2")]);
    wire(&mut s, &[&format!("{first}:3"), &format!("{second}:1")]);
    wire(&mut s, &[&format!("{first}:4"), &format!("{}:X1", lamps[0])]);
    wire(&mut s, &[&format!("{second}:3"), &format!("{}:X1", lamps[1])]);
    wire(&mut s, &[&format!("{first}:OK"), &format!("{}:X1", lamps[2])]);

    let words = format!("size of the largest feeder of the device before it, behind {big}, rated 25 A");
    for pin in [format!("{first}:3"), format!("{first}:4"), format!("{second}:3")] {
        let (mm2, from) = size(&mut s, &pin);
        assert_eq!(mm2, "6 mm²", "{pin}: {from}");
        assert!(from.contains(&words), "{pin}: {from}");
    }
    let signal = size(&mut s, &format!("{first}:OK"));
    assert!(!signal.1.contains(&big), "{signal:?}");
    // One set by hand below the feeder's rating is reported, as behind the breaker itself.
    size(&mut s, &format!("{first}:4"));
    done(&mut s, "props.set", json!({"row": SIZE, "value": "1.5"}));
    let said = found(&tmp, &mut s, "EW-POT-022");
    assert!(said.len() == 1 && said[0].contains(&big), "{said:?}");
    s.shutdown();
}

/// L1 of a supply from `origin`, named `conductor`, placed at the upper clamp of the terminal `at`.
fn comes_in(s: &mut ShellModel, at: &ew_api::output::TableRep, conductor: &str, origin: (&str, &str)) {
    let clamp = clamps(s, at)[0].at;
    let params = json!({
        "system": "supply_own",
        "conductors": [{"name": conductor, "conductor": "l1", "voltage": "230 V AC"}],
        "location": origin.0,
        "device": origin.1,
    });
    assert_eq!(float(s, params, clamp), Outcome::Done, "{}", toast(s));
}

/// The wires from the supply to the first breaker: the check names them until the project states the rating of the
/// protection before its supply, from which they then take their size. Raising the breaker's rating names them too. A
/// second supply, whose protection the project cannot state, stays named until a breaker stands before its wires.
#[test]
fn the_wires_before_the_first_breaker_answer_to_the_supply() {
    let tmp = Tmp::new("before-the-breaker");
    let mut s = project(&tmp);
    strip(&mut s, &["L1", "L2"], (20, 20), (20, 0), 0);
    let at = terminals(&s);
    comes_in(&mut s, &at[0], "L1", ("Supply", "-X0"));
    let breaker = place(&mut s, "EW-GEN-MCB-1", (20, 32));
    let lower = clamps(&s, &at[0])[1].label.clone();
    wire(&mut s, &[&lower, &format!("{breaker}:1")]);
    let lamp = place(&mut s, "EW-GEN-LMP-1", (20, 46));
    wire(&mut s, &[&format!("{breaker}:2"), &format!("{lamp}:X1")]);

    let before = format!("{breaker}:1");
    let class = size(&mut s, &before);
    assert!(class.1.contains("no protective device upstream"), "{class:?}");
    let number = {
        let (text, _) = wire_row(&mut s, &before, "connection/derived.number");
        text
    };
    let said = found(&tmp, &mut s, "EW-POT-025");
    assert!(
        said.len() == 1
            && said[0].contains(&number)
            && said[0].contains("+Supply / -X0")
            && said[0].contains("Upstream rating"),
        "{said:?}"
    );

    // The breaker takes a higher rating: the step names the wire before it.
    let from = s.notifications().len();
    done(&mut s, "select.set", json!({"refs": [format!("tag:{breaker}")]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/derived.tech.rated_current", "value": "63 A"}),
    );
    let log = s.notifications();
    let told: Vec<String> = (log.entries().take(log.len() - from))
        .map(|n| n.text.clone())
        .collect();
    assert!(
        told.iter()
            .any(|t| t.contains(&format!("the 63 A of {breaker}")) && t.contains(&number)),
        "{told:?}"
    );

    // The project states what stands before its supply.
    done(&mut s, "props.project", json!({}));
    done(&mut s, "props.set", json!({"row": RATING, "value": "63"}));
    let stated = size(&mut s, &before);
    assert_ne!(stated.0, class.0);
    assert!(
        stated
            .1
            .contains("protected by the supply +Supply / -X0, rated 63 A"),
        "{stated:?}"
    );
    assert_eq!(found(&tmp, &mut s, "EW-POT-025"), Vec::<String>::new());

    // A second supply, from elsewhere.
    comes_in(&mut s, &at[1], "L1.2", ("UPS", "-G9"));
    let other = place(&mut s, "EW-GEN-MCB-1", (40, 32));
    let lower = clamps(&s, &at[1])[1].label.clone();
    wire(&mut s, &[&lower, &format!("{other}:1")]);
    let said = found(&tmp, &mut s, "EW-POT-025");
    assert!(
        said.len() == 1 && said[0].contains("+UPS / -G9") && !said[0].contains("Upstream rating"),
        "{said:?}"
    );
    s.shutdown();
}
