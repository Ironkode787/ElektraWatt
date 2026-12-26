// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What protects a wire that no breaker of the drawing stands before (doc 08 §4.2.1): behind a device drawn as a box, the
//! largest feeder at any depth; before the first protective device, what the supply states of itself, the project's in
//! Project properties and a power supply or a battery at its Output current. Where it states nothing the check names the
//! wires (EW-POT-025). The boxes, the breakers and the battery are a person's own parts.

use crate::common;
use crate::infeeds::{clamps, float, shown};
use crate::own_sources::{SOURCES, back_to_the_page, field, found, make, own_box, place, project, save};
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
            .any(|t| t.contains(&format!("before {breaker} are too thin for 63 A")) && t.contains(&number)),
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

/// A breaker of one's own for `amperes`.
fn own_breaker(s: &mut ShellModel, number: &str, amperes: &str) {
    own_open(s, "EW-GEN-MCB-1", number);
    field(s, "tech:rated_current", &format!("{amperes} A"));
    save(s);
}

/// The number of the wire at `pin`.
fn number(s: &mut ShellModel, pin: &str) -> String {
    wire_row(s, pin, "connection/derived.number").0
}

/// A drive behind a mains filter, with a control feeder of its own: the motor's wires take the 25 A of the mains, two
/// devices away, and not the 2 A that is nearer; the control wire keeps its size.
#[test]
fn a_smaller_feeder_nearer_by_thins_nothing() {
    let tmp = Tmp::new("behind-two-boxes");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[0]);
    own_breaker(&mut s, "MAINS", "25");
    own_breaker(&mut s, "CONTROL", "2");
    own_box(&mut s, "FILTER", &[("1", ""), ("2", "")]);
    own_box(&mut s, "DRIVE", &[("L", ""), ("24V", ""), ("U", "")]);
    back_to_the_page(&mut s);
    let source = place(&mut s, "ONE", (30, 12));
    let mains = place(&mut s, "MAINS", (12, 28));
    let control = place(&mut s, "CONTROL", (40, 28));
    let filter = place(&mut s, "FILTER", (12, 40));
    let drive = place(&mut s, "DRIVE", (20, 52));
    let motor = place(&mut s, "EW-GEN-LMP-1", (44, 48));
    wire(&mut s, &[&format!("{source}:+"), &format!("{mains}:1")]);
    wire(&mut s, &[&format!("{mains}:1"), &format!("{control}:1")]);
    wire(&mut s, &[&format!("{mains}:2"), &format!("{filter}:1")]);
    wire(&mut s, &[&format!("{filter}:2"), &format!("{drive}:L")]);
    wire(&mut s, &[&format!("{drive}:U"), &format!("{motor}:X1")]);
    let before = size(&mut s, &format!("{drive}:U"));
    assert_eq!(before.0, "6 mm²", "{before:?}");
    wire(&mut s, &[&format!("{control}:2"), &format!("{drive}:24V")]);
    let words = format!("behind {mains}, rated 25 A");
    for pin in [format!("{filter}:2"), format!("{drive}:U")] {
        let (mm2, from) = size(&mut s, &pin);
        assert_eq!(mm2, "6 mm²", "{pin}: {from}");
        assert!(from.contains(&words), "{pin}: {from}");
    }
    assert_eq!(size(&mut s, &format!("{control}:2")).0, "0.75 mm²");
    s.shutdown();
}

/// A box with one feeder that nothing protects and one behind 10 A: the wires behind it take the 10 A, and the check names
/// them with those before the box, once, under the supply that states nothing.
#[test]
fn an_unprotected_feeder_beside_a_protected_one_is_named() {
    let tmp = Tmp::new("mixed-feeders");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[0]);
    own_breaker(&mut s, "TEN", "10");
    own_box(&mut s, "MIX", &[("1", ""), ("2", ""), ("3", "")]);
    back_to_the_page(&mut s);
    let source = place(&mut s, "ONE", (30, 12));
    let ten = place(&mut s, "TEN", (12, 28));
    let mix = place(&mut s, "MIX", (24, 44));
    let lamp = place(&mut s, "EW-GEN-LMP-1", (44, 48));
    wire(&mut s, &[&format!("{source}:+"), &format!("{ten}:1")]);
    wire(&mut s, &[&format!("{ten}:2"), &format!("{mix}:1")]);
    wire(&mut s, &[&format!("{ten}:1"), &format!("{mix}:2")]);
    wire(&mut s, &[&format!("{mix}:3"), &format!("{lamp}:X1")]);
    let behind = size(&mut s, &format!("{mix}:3"));
    assert!(
        behind.1.contains(&format!("behind {ten}, rated 10 A")),
        "{behind:?}"
    );
    let named = [format!("{mix}:3"), format!("{mix}:2")].map(|pin| number(&mut s, &pin));
    let said = found(&tmp, &mut s, "EW-POT-025");
    assert!(
        said.len() == 1 && said[0].contains(&source) && named.iter().all(|n| said[0].contains(n)),
        "{named:?}: {said:?}"
    );
    s.shutdown();
}

/// A project whose only supply is 24 V DC: the rating of its protection typed first starts the settings from what is
/// drawn, sizes the wires to the first breaker and answers the check.
#[test]
fn a_project_of_24_v_dc_alone_states_its_protection() {
    let tmp = Tmp::new("dc-only");
    let mut s = project(&tmp);
    strip(&mut s, &["24V", "0V"], (20, 20), (20, 0), 0);
    let at = terminals(&s);
    let clamp = clamps(&s, &at[0])[0].at;
    let params = json!({
        "system": "supply_own",
        "conductors": [{"name": "24V", "conductor": "l_plus", "voltage": "24 V DC"}],
        "location": "Supply",
        "device": "-X0",
    });
    assert_eq!(float(&mut s, params, clamp), Outcome::Done, "{}", toast(&s));
    let breaker = place(&mut s, "EW-GEN-MCB-1", (20, 32));
    let lower = clamps(&s, &at[0])[1].label.clone();
    wire(&mut s, &[&lower, &format!("{breaker}:1")]);
    let said = found(&tmp, &mut s, "EW-POT-025");
    assert!(said.len() == 1 && said[0].contains("Upstream rating"), "{said:?}");

    done(&mut s, "props.project", json!({}));
    done(&mut s, "props.set", json!({"row": RATING, "value": "63"}));
    let rows = ["u_nom", "frequency", "neutral"].map(|m| shown(&s, &format!("project/supply.{m}")));
    assert!(rows[0].starts_with("24") && rows[1].starts_with('0'), "{rows:?}");
    let (mm2, from) = size(&mut s, &format!("{breaker}:1"));
    assert_eq!(mm2, "25 mm²", "{from}");
    assert_eq!(found(&tmp, &mut s, "EW-POT-025"), Vec::<String>::new());
    s.shutdown();
}

/// A battery of one's own before a breaker: the check names the wires from it, its fix opens its Output current, and so
/// does the step that raises the breaker. Typed there it counts for that battery, typed in Parts for each.
#[test]
fn the_wires_from_a_battery_answer_to_its_output_current() {
    let tmp = Tmp::new("own-battery");
    let mut s = project(&tmp);
    make(&mut s, &SOURCES[5]);
    back_to_the_page(&mut s);
    let battery = place(&mut s, "BATTERY", (30, 12));
    let breaker = place(&mut s, "EW-GEN-MCB-1", (14, 32));
    let lamp = place(&mut s, "EW-GEN-LMP-1", (14, 46));
    wire(&mut s, &[&format!("{battery}:+"), &format!("{breaker}:1")]);
    wire(&mut s, &[&format!("{breaker}:2"), &format!("{lamp}:X1")]);
    let pin = format!("{breaker}:1");
    let wire_number = number(&mut s, &pin);
    let said = found(&tmp, &mut s, "EW-POT-025");
    assert!(
        said.len() == 1
            && said[0].contains(&wire_number)
            && said[0].contains(&battery)
            && said[0].contains("Output current"),
        "{said:?}"
    );

    let from = s.notifications().len();
    done(&mut s, "select.set", json!({"refs": [format!("tag:{breaker}")]}));
    done(
        &mut s,
        "props.set",
        json!({"row": "device/derived.tech.rated_current", "value": "63 A"}),
    );
    let log = s.notifications();
    assert!(
        (log.entries().take(log.len() - from)).any(|n| n
            .text
            .contains(&format!("before {breaker} are too thin for 63 A"))
            && n.text.contains(&wire_number)),
        "the wire before it is named"
    );

    // The finding's fix opens the row, where the value is typed.
    const OUTPUT: &str = "device/derived.tech.output_current";
    let finding = {
        let session = crate::supply_form::saved(&tmp, &mut s);
        let report = session.check(session.online_scheme(), ew_api::checks::CheckMode::Online);
        let open = report
            .findings
            .iter()
            .find(|f| f.is_open() && f.rule == "EW-POT-025");
        open.expect("the finding").fingerprint.to_string()
    };
    done(&mut s, "messages.fix", json!({ "finding": finding }));
    assert_eq!(s.property_grid().edit().map(|e| e.row.as_str()), Some(OUTPUT));
    done(&mut s, "props.input", json!({"text": "63 A"}));
    done(&mut s, "props.commit", json!({}));
    let (mm2, words) = size(&mut s, &pin);
    assert_eq!(mm2, "25 mm²", "{words}");
    assert!(
        words.contains(&format!("protected by the supply {battery}, rated 63 A")),
        "{words}"
    );
    assert_eq!(found(&tmp, &mut s, "EW-POT-025"), Vec::<String>::new());

    // Taken back there and typed in Parts.
    done(&mut s, "select.set", json!({"refs": [format!("tag:{battery}")]}));
    done(&mut s, "props.set", json!({"row": OUTPUT, "value": ""}));
    assert_eq!(found(&tmp, &mut s, "EW-POT-025").len(), 1);
    done(&mut s, "parts.open", json!({"part": "BATTERY"}));
    field(&mut s, "tech:output_current", "63 A");
    save(&mut s);
    back_to_the_page(&mut s);
    assert_eq!(size(&mut s, &pin).0, "25 mm²");
    assert_eq!(found(&tmp, &mut s, "EW-POT-025"), Vec::<String>::new());
    s.shutdown();
}

/// A power supply whose part states its output current: nothing is said, and Protected by names it with that current.
#[test]
fn a_power_supply_that_states_its_output_current_protects_its_wires() {
    let tmp = Tmp::new("stated-supply");
    let mut s = project(&tmp);
    let supply = place(&mut s, "EW-GEN-PSU-1", (30, 12));
    let breaker = place(&mut s, "EW-GEN-MCB-1", (14, 32));
    let pin = format!("{breaker}:1");
    wire(&mut s, &[&format!("{supply}:+1"), &pin]);
    assert_eq!(found(&tmp, &mut s, "EW-POT-025"), Vec::<String>::new());
    assert_eq!(size(&mut s, &pin).0, "0.75 mm²");
    done(&mut s, "potential.show", json!({"at": pin}));
    assert_eq!(
        shown(&s, "potential_def/derived.protected_by"),
        format!("the supply {supply}, 5 A")
    );
    s.shutdown();
}

/// A breaker of one's own whose part states no rated current, behind a supply that states its own: the check names it with
/// the wires behind it, behind a box too, and Protected by says it beside the tag; the fix opens its Rated current. Typed
/// at the part the wires take their size from it and the finding goes.
#[test]
fn a_breaker_without_a_rated_current_is_named_until_it_has_one() {
    let tmp = Tmp::new("silent-breaker");
    let mut s = project(&tmp);
    own_open(&mut s, "EW-GEN-MCB-1", "SILENT");
    field(&mut s, "tech:rated_current", "");
    save(&mut s);
    own_box(&mut s, "FILTER", &[("1", ""), ("2", "")]);
    back_to_the_page(&mut s);
    let supply = place(&mut s, "EW-GEN-PSU-1", (30, 12));
    let breaker = place(&mut s, "SILENT", (14, 32));
    let filter = place(&mut s, "FILTER", (14, 46));
    let lamp = place(&mut s, "EW-GEN-LMP-1", (30, 46));
    let pins = [
        format!("{breaker}:1"),
        format!("{breaker}:2"),
        format!("{filter}:2"),
    ];
    wire(&mut s, &[&format!("{supply}:+1"), &pins[0]]);
    wire(&mut s, &[&pins[1], &format!("{filter}:1")]);
    wire(&mut s, &[&pins[2], &format!("{lamp}:X1")]);
    let [before, behind, through] = pins.clone().map(|pin| number(&mut s, &pin));
    let thin = size(&mut s, &pins[1]);
    assert!(
        thin.1.contains(&format!("{breaker} has no rated current")),
        "{thin:?}"
    );
    let thin_through = size(&mut s, &pins[2]);
    assert!(
        thin_through
            .1
            .contains(&format!("{breaker} has no rated current")),
        "{thin_through:?}"
    );
    let thin = thin.0;

    let said = found(&tmp, &mut s, "EW-POT-025");
    assert!(
        said.len() == 1
            && said[0].starts_with(&format!("{breaker} has no rated current"))
            && [&behind, &through].iter().all(|n| said[0].contains(*n))
            && !said[0].contains(&before)
            && said[0].contains("in Parts"),
        "{said:?}"
    );
    let by = |s: &mut ShellModel| {
        done(s, "potential.show", json!({"at": pins[1]}));
        shown(s, "potential_def/derived.protected_by")
    };
    assert_eq!(by(&mut s), format!("{breaker}, no rated current"));

    let finding = {
        let session = crate::supply_form::saved(&tmp, &mut s);
        let report = session.check(session.online_scheme(), ew_api::checks::CheckMode::Online);
        let open = (report.findings.iter()).find(|f| f.is_open() && f.rule == "EW-POT-025");
        open.expect("the finding").fingerprint.to_string()
    };
    done(&mut s, "messages.fix", json!({ "finding": finding }));
    assert_eq!(
        s.property_grid().edit().map(|e| e.row.as_str()),
        Some("device/derived.tech.rated_current")
    );
    done(&mut s, "ui.dismiss", json!({}));

    done(&mut s, "parts.open", json!({"part": "SILENT"}));
    field(&mut s, "tech:rated_current", "63 A");
    save(&mut s);
    back_to_the_page(&mut s);
    assert_ne!(thin, "25 mm²");
    for pin in &pins[1..] {
        assert_eq!(size(&mut s, pin).0, "25 mm²", "{pin}");
    }
    assert_eq!(by(&mut s), breaker);
    assert_eq!(found(&tmp, &mut s, "EW-POT-025"), Vec::<String>::new());
    s.shutdown();
}
