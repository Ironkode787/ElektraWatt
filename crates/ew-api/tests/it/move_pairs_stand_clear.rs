// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The interruption points a move to another page makes stand where they read: each wire at one prints its number, each
//! name stands at its arrow, and no text of one lies on a wire, a symbol or another text
//! (docs/design/06-commands-connecting.md §3.4).

use crate::common;
use crate::landing_fences::onto;
use ew_api::Session;
use ew_drafting::{LabelKind, Owner, TextRef};
use ew_ids::{Id, Uuid};
use ew_schema::{Endpoint, Representation};
use std::collections::{BTreeMap, BTreeSet};

fn symbols(s: &Session) -> BTreeSet<Id<Representation>> {
    s.query().reps().iter().map(|(id, _)| id).collect()
}

/// How far `a` and `b` stand apart, across and down together; 0 where they touch.
fn gap(a: ew_drafting::Rect, b: ew_drafting::Rect) -> i32 {
    (a.x0 - b.x1).max(b.x0 - a.x1).max(0) + (a.y0 - b.y1).max(b.y0 - a.y1).max(0)
}

/// Moves the symbol of `tag` from 102 to 104 and checks the points made on both pages.
fn moved_clear(tag: &str) {
    let mut s = common::sample();
    let device = Id::from_uuid(s.resolve_reference(tag).expect("the device"));
    let rep: Id<Representation> =
        (*s.query().get::<ew_derive::MainRep>(device)).expect("the device's symbol");
    let (before, faults) = (symbols(&s), |s: &Session, folio: &str| {
        s.layout_report(Some(folio)).expect("the page")[0].faults
    });
    let was = ["102", "104"].map(|f| faults(&s, f));
    let (cmd, landing) = onto(&mut s, rep, "104").expect("a place on page 104");
    assert!(landing.clear, "{tag}");
    s.execute(&cmd).expect("the move");
    let points: BTreeSet<Uuid> = (symbols(&s).difference(&before)).map(|r| r.as_uuid()).collect();
    assert!(points.len() >= 4, "{tag}: a pair for each wire");
    for (folio, was) in ["102", "104"].into_iter().zip(was) {
        let page = s.page_draft(folio).expect("the page");
        let found = ew_drafting::measure(&page).findings;
        let of_point = |t: &TextRef| match t {
            TextRef::Label(l) => points.contains(&l.owner),
            TextRef::Fixed(owner, _) => points.contains(owner),
        };
        let on_wires: Vec<_> = found
            .across_texts
            .iter()
            .filter(|(_, t, _)| of_point(t))
            .collect();
        assert!(on_wires.is_empty(), "{tag} on {folio}: {on_wires:?}");
        let on_symbols: Vec<_> = (found.texts_on_parts.iter())
            .filter(|(l, _)| points.contains(&l.owner))
            .collect();
        assert!(on_symbols.is_empty(), "{tag} on {folio}: {on_symbols:?}");
        let on_texts: Vec<_> = (found.texts_on_texts.iter())
            .filter(|(l, t)| points.contains(&l.owner) || of_point(t))
            .collect();
        assert!(on_texts.is_empty(), "{tag} on {folio}: {on_texts:?}");
        assert_eq!(faults(&s, folio), was, "{tag} on {folio}");

        let bodies: BTreeMap<Uuid, _> = page.parts.iter().map(|p| (p.id.0, p.bounds())).collect();
        let placed: BTreeMap<_, _> = (ew_drafting::settle_labels(&page).into_iter())
            .map(|l| (l.id, l.rect))
            .collect();
        for l in page.labels.iter().filter(|l| l.kind == LabelKind::MarkName) {
            if let Owner::Part(p) = l.owner
                && points.contains(&p.0)
            {
                let (name, arrow) = (placed[&l.id], bodies[&p.0]);
                assert!(gap(name, arrow) <= 6, "{tag} on {folio}: {name:?} at {arrow:?}");
            }
        }

        let numbered: BTreeSet<Uuid> = (page.labels.iter())
            .filter(|l| l.kind == LabelKind::WireNumber)
            .filter_map(|l| match l.owner {
                Owner::Wire(w) => Some(w.0),
                _ => None,
            })
            .collect();
        let q = s.query();
        let here = s.page_tables(folio).expect("the page").page;
        let functions: BTreeSet<_> = (q.reps().iter())
            .filter(|(id, _)| points.contains(&id.as_uuid()))
            .flat_map(|(_, r)| r.functions.clone())
            .collect();
        let at_point = |e: &Endpoint| matches!(e, Endpoint::Cp(f, _) if functions.contains(f));
        let mut wires = 0;
        for (id, c) in q.connections().iter() {
            let ours = c.page.is_some_and(|p| p.as_uuid() == here) && (at_point(&c.a) || at_point(&c.b));
            if ours && ew_derive::connection_number(&q, id).is_some() {
                wires += 1;
                assert!(
                    numbered.contains(&id.as_uuid()),
                    "{tag} on {folio}: {:?} prints no number",
                    c.route
                );
            }
        }
        assert!(wires >= 2, "{tag} on {folio}");
    }
}

#[test]
fn a_moved_lamps_points_stand_clear_and_its_wires_print_their_numbers() {
    moved_clear("tag:-102E1");
}

/// Two wires at one pin: the second parts from the first before the first one's point, so neither runs through the
/// other's.
#[test]
fn two_wires_of_one_moved_pin_end_at_points_apart() {
    moved_clear("tag:-102Q1");
}
