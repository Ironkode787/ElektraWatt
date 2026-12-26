// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `terminal.face_card` (docs/design/06a-drafting.md §4.8, doc 10 §3.6): a terminal between a card and its
//! field device takes the card's wire on its pin that faces the card, the field's on the other, for the terminals of a
//! card or of a strip, in one undo step.

use crate::common;
use crate::pins_of_a_part::made;

use ew_api::output::{PageTables, TableCp};
use ew_api::{AnyCommand, CmdError, Origin, Session};
use ew_ids::Uuid;
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) -> Result<(), CmdError> {
    s.execute(&AnyCommand {
        name: name.into(),
        params,
    })
    .map(|_| ())
}

/// The CP labelled `label` on folio 104.
fn cp<'a>(t: &'a PageTables, label: &str) -> &'a TableCp {
    t.cps
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("{label} on 104"))
}

/// The sample's folio 104 with terminal 71 of strip -X1031 between the output card -104A1-A2 and the lamp -104E1 it
/// drives, wired the wrong way round: the card's channel pin 2, which faces down, to the terminal's lower pin, and the
/// terminal's upper pin to the lamp below it. With the terminal's function.
fn wired_wrong() -> (Session, Uuid) {
    let mut s = common::sample();
    let t = s.page_tables("104").expect("folio 104");
    let page = t.page.to_string();
    let (card, lamp) = (cp(&t, "-104A1-A2:2").clone(), cp(&t, "-104E1:X1").clone());
    let wire = card
        .connections
        .iter()
        .find(|c| lamp.connections.contains(c))
        .expect("the lamp wired to the card");
    run(
        &mut s,
        "connection.delete",
        json!({"connections": [wire.to_string()]}),
    )
    .expect("deleted");
    if let Some(embed) = s.starter_embed("ew.iec.terminal@qet10") {
        run(&mut s, "library.embed", json!(embed)).expect("embedded");
    }
    let symbol = s
        .starter_symbol_copy("ew.iec.terminal@qet10")
        .expect("the starter terminal");
    let strip = s.resolve_reference("tag:-X1031").expect("strip -X1031");
    let before: Vec<Uuid> = s.query().functions().ids().map(|f| f.as_uuid()).collect();
    // Between the card's channel pin and the lamp's upper pin, in their column (row 20 of the QET grid).
    let row20 = (20 * 7_937_500 + 1) / 3;
    run(
        &mut s,
        "device.place",
        json!({"page": page, "symbol": symbol.to_string(), "pos": [card.at.0, row20],
            "target": {"new_terminal": {"strip": strip.to_string(), "designation": "71"}}}),
    )
    .expect("placed");
    let terminal = s
        .query()
        .functions()
        .ids()
        .map(|f| f.as_uuid())
        .find(|f| !before.contains(f))
        .expect("the terminal's function");
    let (upper, lower) = pins(&s, terminal);
    let end = |c: &TableCp| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
    for (a, b) in [(end(&card), end(&lower)), (end(&upper), end(&lamp))] {
        run(&mut s, "connection.draw", json!({"a": a, "b": b, "page": page})).expect("drawn");
    }
    (s, terminal)
}

/// The terminal's upper and lower pin on 104.
fn pins(s: &Session, terminal: Uuid) -> (TableCp, TableCp) {
    let t = s.page_tables("104").expect("folio 104");
    let mut cps: Vec<TableCp> = t.cps.iter().filter(|c| c.function == terminal).cloned().collect();
    cps.sort_by_key(|c| c.at.1);
    assert_eq!(cps.len(), 2, "a terminal of two pins");
    (cps[0].clone(), cps[1].clone())
}

/// Whether the card's channel pin 2 is wired to the terminal's upper pin and the lamp to its lower pin.
fn faces(s: &Session, terminal: Uuid) -> bool {
    let t = s.page_tables("104").expect("folio 104");
    let (upper, lower) = pins(s, terminal);
    let joined = |a: &TableCp, b: &TableCp| a.connections.iter().any(|c| b.connections.contains(c));
    joined(cp(&t, "-104A1-A2:2"), &upper) && joined(cp(&t, "-104E1:X1"), &lower)
}

/// A bond at a clamp goes with the clamp's wire, so it still joins the same two potentials.
#[test]
fn a_bond_at_the_clamp_goes_with_its_wire() {
    let (mut s, terminal) = wired_wrong();
    let (upper, lower) = pins(&s, terminal);
    let t = s.page_tables("104").expect("folio 104");
    let card = cp(&t, "-104A1-A2:2").clone();
    let wire = (card.connections.iter())
        .find(|c| lower.connections.contains(c))
        .expect("the card's wire")
        .to_string();
    let end = |c: &TableCp| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
    run(
        &mut s,
        "bond.create",
        json!({"a": end(&lower), "b": end(&card), "kind": "equipotential", "via": wire}),
    )
    .expect("a bond on the card's wire");
    let clamp = |idx: u16| ew_schema::Endpoint::Cp(ew_ids::Id::from_uuid(terminal), idx);
    let bonded = |s: &Session, idx: u16| s.query().bonds().iter().any(|(_, b)| b.a == clamp(idx));
    assert!(bonded(&s, lower.idx));
    let card = s.resolve_reference("tag:-104A1-A2").expect("the card");
    run(&mut s, "terminal.face_card", json!({ "card": card.to_string() })).expect("faced");
    assert!(faces(&s, terminal));
    assert!(
        bonded(&s, upper.idx) && !bonded(&s, lower.idx),
        "with the card's wire"
    );
    s.undo(&Origin::Gui).expect("undone");
    assert!(bonded(&s, lower.idx), "one undo takes the bond back too");
}

/// A wire between the terminal's own two pins stays as it is, each end set by hand at its clamp.
#[test]
fn a_wire_between_the_two_pins_stays_as_it_is() {
    let (mut s, terminal) = wired_wrong();
    let (upper, lower) = pins(&s, terminal);
    let page = s.page_tables("104").expect("folio 104").page.to_string();
    let end = |c: &TableCp| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
    let draw = json!({"a": end(&upper), "b": end(&lower), "page": page});
    let drawn = common::run_cmd(&mut s, "connection.draw", draw);
    let wire = drawn.outcome.primary.expect("the wire").1.to_string();
    for (path, treatment) in [("overrides.end_a", "bare"), ("overrides.end_b", "ring_lug")] {
        let set =
            json!({"kind": "connection", "targets": [wire], "path": path, "value": {"treatment": treatment}});
        run(&mut s, "fields.set", set).expect("set by hand");
    }
    let ends = |s: &Session| made(s, wire.parse().expect("an ID"));
    let was = ends(&s);
    let card = s.resolve_reference("tag:-104A1-A2").expect("the card");
    run(&mut s, "terminal.face_card", json!({ "card": card.to_string() })).expect("faced");
    assert!(faces(&s, terminal));
    assert_eq!(ends(&s), was);
}

/// The definition of a potential at a clamp goes with the clamp's wire, so the wire keeps its potential.
#[test]
fn a_potential_defined_at_the_clamp_goes_with_its_wire() {
    let (mut s, terminal) = wired_wrong();
    // The lower pin, where the card's wire is.
    let (upper, lower) = pins(&s, terminal);
    run(
        &mut s,
        "potential.define",
        json!({"at": {"cp": {"function": terminal.to_string(), "idx": lower.idx}}, "name": "LAMP"}),
    )
    .expect("defined");
    let at = |s: &Session| {
        (s.query().potential_defs().iter())
            .find(|(_, d)| d.name.as_str() == "LAMP")
            .map(|(_, d)| d.at.clone())
    };
    let clamp = |idx: u16| Some(ew_schema::Endpoint::Cp(ew_ids::Id::from_uuid(terminal), idx));
    assert_eq!(at(&s), clamp(lower.idx));
    let card = s.resolve_reference("tag:-104A1-A2").expect("the card");
    run(&mut s, "terminal.face_card", json!({ "card": card.to_string() })).expect("faced");
    assert!(faces(&s, terminal));
    assert_eq!(at(&s), clamp(upper.idx), "with the card's wire");
}

/// Another page that draws the terminal looks as before: its symbol there is turned with the wires that change pins, so
/// each of them keeps its line and its route.
#[test]
fn another_page_that_draws_the_terminal_looks_as_before() {
    let (mut s, terminal) = wired_wrong();
    let folio = "103";
    let page = s.page_tables(folio).expect("folio 105").page.to_string();
    let symbol = s
        .starter_symbol_copy("ew.iec.terminal@qet10")
        .expect("the terminal");
    let strip = s.resolve_reference("tag:-X1031").expect("strip -X1031");
    let row = |k: i64| (k * 7_937_500 + 1) / 3;
    let before = s.page_tables(folio).expect("folio 105").cps;
    for (k, target) in [
        (
            30,
            json!({"existing_function": {"function": terminal.to_string()}}),
        ),
        (
            36,
            json!({"new_terminal": {"strip": strip.to_string(), "designation": "72"}}),
        ),
    ] {
        run(
            &mut s,
            "device.place",
            json!({"page": page, "symbol": symbol.to_string(), "pos": [row(60), row(k)], "target": target}),
        )
        .expect("placed");
    }
    let t = s.page_tables(folio).expect("folio 105");
    let mut new: Vec<TableCp> = (t.cps.iter())
        .filter(|c| before.iter().all(|b| b.id != c.id))
        .cloned()
        .collect();
    new.sort_by_key(|c| c.at.1);
    let end = |c: &TableCp| json!({"cp": {"function": c.function.to_string(), "idx": c.idx}});
    let [_, lower, upper, _] = new.as_slice() else {
        panic!("two terminals of two pins: {new:?}")
    };
    let route = json!([lower.at, upper.at].map(|(x, y)| [x, y]));
    run(
        &mut s,
        "connection.draw",
        json!({"a": end(lower), "b": end(upper), "page": page, "route": route}),
    )
    .expect("drawn");
    let looks = |s: &Session| {
        let t = s.page_tables(folio).expect("folio 105");
        let mut lines: Vec<_> = (t.connections.iter())
            .map(|c| (c.id, c.polyline.clone(), c.stored_route))
            .collect();
        lines.sort();
        let mut pins: Vec<_> = t.cps.iter().map(|c| (c.at, c.connections.clone())).collect();
        pins.sort();
        (lines, pins)
    };
    let seen = looks(&s);
    let card = s.resolve_reference("tag:-104A1-A2").expect("the card");
    run(&mut s, "terminal.face_card", json!({ "card": card.to_string() })).expect("faced");
    assert!(faces(&s, terminal));
    assert_eq!(looks(&s), seen);
}

#[test]
fn the_card_s_wire_goes_to_the_terminal_s_pin_that_faces_the_card() {
    for target in ["card", "strip"] {
        let (mut s, terminal) = wired_wrong();
        assert!(!faces(&s, terminal), "wired the wrong way round");
        let device = match target {
            "card" => s.resolve_reference("tag:-104A1-A2"),
            _ => s.resolve_reference("tag:-X1031"),
        }
        .expect("the device");
        let params = json!({ target: device.to_string() });
        run(&mut s, "terminal.face_card", params.clone()).expect("faced");
        assert!(faces(&s, terminal), "by the {target}");
        // Nothing left to change: refused in words.
        let again = run(&mut s, "terminal.face_card", params).expect_err("nothing to do");
        assert!(again.to_string().contains("faces the card already"), "{again}");
        // One undo step.
        s.undo(&Origin::Gui).expect("undo");
        assert!(!faces(&s, terminal));
    }
}
