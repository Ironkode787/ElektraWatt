// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The return of a protected circuit takes the size of its feeder (doc 08 §4.2): the 0 V wire of a lamp behind a breaker
//! stood in the lists in the size of the profile beside a feeder in the breaker's. A source, breakers and a load of
//! one's own, made in Parts and wired on a page.

use crate::common;
use crate::infeeds::clamps;
use crate::own_sources::{SOURCES, field, found, make, place, project, save};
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

/// A supply of one's own (24 V DC would do as well as its 48), breakers of 6, 16 and 25 A, and loads on page 101: the
/// tags of what stands, the first circuit wired, and the clamp towards the supply of the terminal its return runs over.
struct Drawn {
    s: ShellModel,
    small: String,
    lamps: [String; 4],
    upper: String,
    lower: String,
}

fn drawn(tmp: &Tmp) -> Drawn {
    let mut s = project(tmp);
    make(&mut s, &SOURCES[0]);
    for (number, amps) in [("BIG", "25 A"), ("LESS", "6 A")] {
        own_open(&mut s, "EW-GEN-MCB-1", number);
        field(&mut s, "tech:rated_current", amps);
        save(&mut s);
    }
    while s.parts_place().is_some() {
        done(&mut s, "parts.back", json!({}));
    }
    let source = place(&mut s, "ONE", (30, 12));
    let small = place(&mut s, "EW-GEN-MCB-1", (12, 28));
    let lamps = [12, 22, 40, 50].map(|x| place(&mut s, "EW-GEN-LMP-1", (x, 40)));
    strip(&mut s, &["1"], (20, 54), (4, 0), 0);
    // The strip turns its field side to the first wire, and the clamps take each other's names.
    let ends = |s: &ShellModel| -> [String; 2] {
        let at = clamps(s, &terminals(s)[0]);
        [at[0].label.clone(), at[1].label.clone()]
    };
    let [_, first] = ends(&s);
    wire(&mut s, &[&first, &format!("{source}:-")]);
    let [upper, lower] = ends(&s);
    wire(&mut s, &[&format!("{source}:+"), &format!("{small}:1")]);
    wire(&mut s, &[&format!("{small}:2"), &format!("{}:X1", lamps[0])]);
    wire(&mut s, &[&format!("{}:X2", lamps[0]), &upper]);
    Drawn {
        s,
        small,
        lamps,
        upper,
        lower,
    }
}

/// What the notifications logged after the first `from` say.
fn since(s: &ShellModel, from: usize) -> Vec<String> {
    let log = s.notifications();
    log.entries()
        .take(log.len() - from)
        .map(|n| n.text.clone())
        .collect()
}

/// The return of a circuit behind a breaker of 16 A takes its feeder's size, back to the supply, and says whose circuit
/// it returns; so it does with a second load behind that breaker. One set by hand below it is reported as the feeder's.
#[test]
fn a_return_takes_the_size_of_its_feeder() {
    let tmp = Tmp::new("return-sizes");
    let Drawn {
        mut s,
        small,
        lamps,
        lower,
        ..
    } = drawn(&tmp);
    let fed = size(&mut s, &format!("{}:X1", lamps[0]));
    assert!(fed.0.starts_with("2.5"), "{fed:?}");
    wire(
        &mut s,
        &[&format!("{}:X1", lamps[0]), &format!("{}:X1", lamps[1])],
    );
    wire(
        &mut s,
        &[&format!("{}:X2", lamps[0]), &format!("{}:X2", lamps[1])],
    );
    for pin in [format!("{}:X2", lamps[1]), lower] {
        let back = size(&mut s, &pin);
        assert_eq!(back.0, fed.0, "{back:?}");
        assert!(
            back.1.contains(&format!("returns the circuit of {small}")),
            "{back:?}"
        );
    }
    done(&mut s, "props.set", json!({"row": SIZE, "value": "1.5"}));
    let said = found(&tmp, &mut s, "EW-POT-022");
    assert!(said.len() == 1 && said[0].contains(&small), "{said:?}");
    s.shutdown();
}

/// A return that several circuits share has the size of its largest feeder and says so: a second load behind a smaller
/// breaker changes no wire, one behind a larger breaker raises all of the return, and the step says that. The return
/// never says that nothing protects it.
#[test]
fn a_shared_return_takes_the_size_of_its_largest_feeder() {
    let tmp = Tmp::new("return-shared");
    let Drawn {
        mut s,
        small,
        lamps,
        lower,
        ..
    } = drawn(&tmp);
    let one = size(&mut s, &lower).0;
    let [less, big] = [("LESS", 22), ("BIG", 40)].map(|(n, x)| place(&mut s, n, (x, 28)));
    let add = |s: &mut ShellModel, breaker: &str, before: &str, lamp: usize| {
        wire(s, &[&format!("{before}:1"), &format!("{breaker}:1")]);
        wire(s, &[&format!("{breaker}:2"), &format!("{}:X1", lamps[lamp])]);
        let from = s.notifications().len();
        let pins = [lamp - 1, lamp].map(|i| format!("{}:X2", lamps[i]));
        wire(s, &[&pins[0], &pins[1]]);
        since(s, from)
    };
    let said = add(&mut s, &less, &small, 1);
    assert!(said.iter().all(|t| !t.contains("changed from")), "{said:?}");
    let shared = size(&mut s, &lower);
    assert_eq!(shared.0, one);
    let words = format!("size of the largest feeder, behind {small}, rated 16 A");
    assert!(
        shared.1.contains(&words) && shared.1.contains("their sum is not checked"),
        "{shared:?}"
    );

    let said = add(&mut s, &big, &less, 2);
    let words = format!("changed from {one} to 6 mm²");
    assert!(said.iter().any(|t| t.contains(&words)), "{said:?}");
    let raised = size(&mut s, &lower);
    assert_eq!(raised.0, "6 mm²");
    assert!(
        raised.1.contains(&format!("behind {big}, rated 25 A")),
        "{raised:?}"
    );

    // Whose current one wire of it carries is not known, so a size set by hand is not held against the largest.
    done(&mut s, "props.set", json!({"row": SIZE, "value": "1.5"}));
    let said = found(&tmp, &mut s, "EW-POT-022");
    assert!(said.is_empty(), "{said:?}");
    s.shutdown();
}

/// A lamp on an output of a PLC card, whose feeder has no breaker that is known, leaves the return it joins as it was.
/// A return whose own supply does not come in yet has its feeder's size and says nothing of a missing supply.
#[test]
fn a_load_without_a_known_breaker_leaves_the_return_as_it_was() {
    let tmp = Tmp::new("return-output");
    let Drawn {
        mut s,
        lamps,
        lower,
        upper,
        ..
    } = drawn(&tmp);
    let one = size(&mut s, &lower).0;
    let card = place(&mut s, "EW-GEN-DO-1", (54, 28));
    wire(&mut s, &[&format!("{card}:1"), &format!("{}:X1", lamps[3])]);
    let from = s.notifications().len();
    wire(
        &mut s,
        &[&format!("{}:X2", lamps[0]), &format!("{}:X2", lamps[3])],
    );
    let said = since(&s, from);
    assert!(said.iter().all(|t| !t.contains("changed from")), "{said:?}");
    for pin in [lower.clone(), format!("{}:X2", lamps[3])] {
        let back = size(&mut s, &pin);
        assert_eq!(back.0, one, "{pin}");
        assert!(back.1.contains("size of the largest feeder"), "{back:?}");
        assert!(!back.1.contains("no protect"), "{back:?}");
    }
    // Without its wire to the supply the return is the feeder's size still.
    size(&mut s, &lower);
    done(&mut s, "edit.delete_selection", json!({}));
    done(&mut s, "potential.show", json!({ "at": upper }));
    done(
        &mut s,
        "props.set",
        json!({"row": "potential_def/ptype", "value": "M"}),
    );
    let back = size(&mut s, &upper);
    assert_eq!(back.0, one);
    assert!(!back.1.contains("no supply"), "{back:?}");
    s.shutdown();
}
