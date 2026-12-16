// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wire's number is given once and stays (doc 08 §5.3, §5.5): the mini project opened as the session opens it
//! (`number_on_open`), then edited by commands.

use std::collections::BTreeMap;

use crate::common;

use common::*;
use ew_commands::commands::{Connect, CreateBond, DeleteConnections, EndpointParam, KindName};
use ew_commands::{CmdError, Engine};
use ew_ids::Id;
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{AssignedNumber, BondKind, Connection, ConnectionKind, NumberSpec};
use serde_json::json;

/// The mini project as the session opens it: every wire stores the number it printed.
fn opened() -> Model {
    ew_commands::normalise::number_on_open(mini_model()).0
}

/// Every connection's stored number.
fn numbers(e: &Engine) -> BTreeMap<Id<Connection>, NumberSpec> {
    rows::<Connection>(e)
        .into_iter()
        .map(|c| (c.id, c.number))
        .collect()
}

/// The highest counter a connection of page 102 stores.
fn highest_on_102(e: &Engine) -> u32 {
    rows::<Connection>(e)
        .into_iter()
        .filter(|c| c.page == Some(PAGE_102))
        .filter_map(|c| match c.number {
            NumberSpec::Assigned(a) => Some(a.counter),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// Draws a wire on page 102 between two connection points of -102F2; its ID.
fn draw(e: &mut Engine, a: u16, b: u16) -> Id<Connection> {
    let r = e
        .execute(&Connect {
            a: EndpointParam::Cp {
                function: FN_102F2,
                idx: a,
            },
            b: EndpointParam::Cp {
                function: FN_102F2,
                idx: b,
            },
            page: Some(PAGE_102),
            route: vec![],
            kind: ConnectionKind::Wire,
            computed: false,
            dot: false,
            copies: Vec::new(),
        })
        .expect("connection.draw");
    typed(r.outcome.primary.expect("the wire"))
}

fn counter(e: &Engine, wire: Id<Connection>) -> u32 {
    match &row(e, wire).number {
        NumberSpec::Assigned(a) => a.counter,
        other => panic!("no counter: {other:?}"),
    }
}

fn delete(e: &mut Engine, wire: Id<Connection>) {
    e.execute(&DeleteConnections {
        connections: vec![wire],
    })
    .expect("connection.delete");
}

/// A new wire takes one above the highest counter of its page, and every other wire keeps its number; undo takes the
/// new wire and its number back.
#[test]
fn a_new_wire_takes_the_next_free_number_and_no_other_number_changes() {
    let mut e = engine(opened());
    let before = numbers(&e);
    let lines_before = lines(e.model());
    let top = highest_on_102(&e);
    let w = draw(&mut e, 4, 5);
    assert_eq!(counter(&e, w), top + 1);
    let mut after = numbers(&e);
    after.remove(&w);
    assert_eq!(after, before, "no other wire changed its number");
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), lines_before);
}

/// A bond's wire is in the numbering whatever its ends meet (doc 08 §3.7, §5.3): W, drawn last on page 102 between two
/// pins that have nothing else and made the wire of a bond, keeps the page's highest number, and the next wire drawn
/// takes the one above it, not W's.
#[test]
fn a_bond_s_wire_keeps_its_number_from_the_next_wire() {
    let mut e = engine(opened());
    let w = draw(&mut e, 4, 5);
    let top = counter(&e, w);
    e.execute(&CreateBond {
        a: EndpointParam::Cp {
            function: FN_102F2,
            idx: 4,
        },
        b: EndpointParam::Cp {
            function: FN_102F2,
            idx: 5,
        },
        kind: BondKind::Equipotential,
        via: Some(w),
    })
    .expect("the bond");
    let next = draw(&mut e, 10, 11);
    assert_eq!(counter(&e, w), top, "the bond's wire keeps its number");
    assert_eq!(counter(&e, next), top + 1, "the next wire takes the one above it");
}

/// A deleted wire's number is not given again while a higher one is in use (a gap is never filled); the page's
/// highest, once deleted, is free again.
#[test]
fn a_gap_is_never_filled() {
    let mut e = engine(opened());
    let top = highest_on_102(&e);
    let a = draw(&mut e, 4, 5);
    let b = draw(&mut e, 10, 11);
    assert_eq!((counter(&e, a), counter(&e, b)), (top + 1, top + 2));
    delete(&mut e, a);
    let c = draw(&mut e, 10, 12);
    assert_eq!(counter(&e, c), top + 3, "the gap at {} stays", top + 1);
    assert_eq!(counter(&e, b), top + 2, "the wire that stayed keeps its number");
    delete(&mut e, c);
    let d = draw(&mut e, 4, 5);
    assert_eq!(counter(&e, d), top + 3, "one above the highest in use");
}

/// A number typed over a wire's (doc 08 §5.5): nothing gives the next free one; a number in the page's form with a
/// free counter is that counter; another text is the wire's own; a number another wire holds is refused with the
/// next free one named.
#[test]
fn a_typed_number_is_a_counter_a_number_of_its_own_or_refused() {
    let mut e = engine(opened());
    let a = draw(&mut e, 4, 5);
    let b = draw(&mut e, 10, 11);
    let set = |e: &mut Engine, value| e.execute(&set_fields(KindName::Connection, a.cast(), "number", value));
    set(&mut e, json!({"frozen": "102.40"})).expect("a free counter in the page's form");
    assert_eq!(row(&e, a).number, NumberSpec::Assigned(AssignedNumber::new(40)));
    set(&mut e, json!({"frozen": "6A03"})).expect("a number of its own");
    assert_eq!(row(&e, a).number, NumberSpec::Frozen("6A03".parse().unwrap()));
    set(&mut e, serde_json::Value::Null).expect("empty");
    let next = counter(&e, b) + 1;
    assert_eq!(row(&e, a).number, NumberSpec::Assigned(AssignedNumber::new(next)));
    let held = format!("102.{}", counter(&e, b));
    match set(&mut e, json!({ "frozen": held })) {
        Err(CmdError::Rejected { text, .. }) => assert_eq!(
            text.english(),
            format!(
                "{held} is the number of another wire; type 102.{}, the next free number of its page, or leave \
                 the field empty",
                next
            )
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// The counters of the wires numbered on page 102, sorted, and the numbers of their own there.
fn page_102(e: &Engine) -> (Vec<u32>, Vec<String>) {
    let model = e.model().clone();
    let q = ew_derive::Q::new(&model);
    let (mut counters, mut own) = (Vec::new(), Vec::new());
    for w in ew_derive::drawing_order(&q) {
        if w.numbered_page() != Some(PAGE_102) {
            continue;
        }
        match w.number {
            NumberSpec::Assigned(a) => counters.push(a.counter),
            NumberSpec::Frozen(t) => own.push(t.to_string()),
            _ => {}
        }
    }
    counters.sort_unstable();
    (counters, own)
}

/// Runs `numbering.renumber_wires` as the window does a bulk command: preview, then commit.
fn renumber(e: &mut Engine, scope: ew_commands::commands::WireScope, include_frozen: bool) {
    let preview = e
        .preview(&ew_commands::commands::RenumberWires {
            scope,
            include_frozen,
        })
        .expect("the preview");
    e.commit(preview).expect("numbering.renumber_wires");
}

/// Renumber wires (doc 08 §5.4): on a page the wires take 1, 2, 3 … in drawing order and every gap closes; a number
/// of one's own stays unless it is asked for, and then becomes the program's; a second run changes nothing; a
/// selection keeps clear of the counters the other wires hold.
#[test]
fn renumber_wires_closes_the_gaps_and_leaves_a_number_of_ones_own() {
    use ew_commands::commands::WireScope;
    let mut e = engine(opened());
    let a = draw(&mut e, 4, 5);
    let b = draw(&mut e, 10, 11);
    let c = draw(&mut e, 10, 12);
    delete(&mut e, a);
    e.execute(&set_fields(
        KindName::Connection,
        c.cast(),
        "number",
        json!({"frozen": "6A03"}),
    ))
    .expect("a number of its own");
    // Only `b`: the lowest counter no other wire of the page holds, the gap `a` left.
    let gap = counter(&e, b) - 1;
    renumber(&mut e, WireScope::Selection(vec![b]), false);
    assert_eq!(counter(&e, b), gap);
    // The page: 1 … n without a gap, the number of its own as it was.
    renumber(&mut e, WireScope::Pages(vec![PAGE_102]), false);
    let (counters, own) = page_102(&e);
    assert_eq!(counters, (1..=counters.len() as u32).collect::<Vec<_>>());
    assert_eq!(own, ["6A03"]);
    let lines_once = lines(e.model());
    renumber(&mut e, WireScope::Pages(vec![PAGE_102]), false);
    assert_eq!(lines(e.model()), lines_once, "a second run changes nothing");
    // Asked for, the number of its own is numbered with the others.
    renumber(&mut e, WireScope::Project, true);
    let (all, own) = page_102(&e);
    assert!(own.is_empty());
    assert_eq!(all, (1..=counters.len() as u32 + 1).collect::<Vec<_>>());
}
