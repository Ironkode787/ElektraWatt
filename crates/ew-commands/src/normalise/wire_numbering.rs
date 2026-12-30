// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser #12, a wire's number is given once and stays (doc 08 §5.3, FR-NUM-019, FR-NUM-021).
//!
//! A wire's number is stored on its carrier connection (`Connection.number`, doc 08 §5.1). This normaliser runs when
//! the transaction changed the wiring or brought a connection to another page, reads the wires before and after
//! the command as `own_values` does (`wiring_change`, `ew_derive::wire_changes`), and stores each wire's number on its
//! carrier, whatever the command was:
//!
//! - a wire with the same two clamps as a wire before, a clamp the command moved with all that stands at it (Swap
//!   sides, a part whose pins stand at other indices) taken where it is now, keeps that wire's number;
//! - a wire made from wires before (cut in two, two joined, an end put on another pin) keeps a number of one's own
//!   if one of them had one, else the lowest number: each wire before gives its number to the wire that holds its
//!   From end, else to the wire that keeps its ID, else to the one that holds its To end;
//! - any other wire is new. Drawn again between the two connection points of a wire that the last released revision
//!   had and the project no longer has, it gets that wire's number back (`ew_derive::released_number`). Else it takes
//!   the next free counter of its page (`ew_derive::next_counter`: one above the highest in use there or in that
//!   revision), in the drawing order of the new wires, never by ID. A wire made only of wires drawn since that revision
//!   is new to it too: the first stretch drawn of a wire over a page link is a wire of its own, and the second, joining
//!   it, brings the released number back.
//!
//! A wire whose page changed (Move to page, a paste, a page renumbered or reordered that makes the other end of a wire
//! to another page its From end) gets its number of the last released revision back in the same way, else keeps its
//! counter where no other wire of the page holds it, now or in that revision, else takes the next free one; a wire
//! that stayed never changes for one that arrives. Every other constituent of a wire
//! holds no number, and neither a core nor a wire drawn on no page holds one the program gave; a fluid line is left alone
//! (`tube_tags` keeps the line tags). Idempotent: a second run finds every number in place.

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{
    DrawnWire, PhysicalWire, Q, counters_on_page, in_drawing_order, next_counter, orient_wire, page_counter,
    released_counters_on_page, released_number, released_wires, wire_changes, wire_page,
};
use ew_ids::Id;
use ew_model::{AnyKey, AnyRow, ApplyOptions, EndpointKey, Model, Op};
use ew_schema::{AssignedNumber, Connection, ConnectionKind, Kind, NumberSpec, Page};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::normalise::own_values::{Before, clamps, wiring_change};
use crate::tx::TxBuilder;

/// Normaliser #12.
#[derive(Clone, Copy, Debug, Default)]
pub struct WireNumbering;

impl Normaliser for WireNumbering {
    fn id(&self) -> &'static str {
        "wire_numbering"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        // A connection that came to another page changes its wire's page without changing the wiring; so does a page
        // that moved in the page order (renumbered, reordered) for a wire through interruption points to another page,
        // whose From end is the end on the earlier page.
        let mut moved = BTreeSet::new();
        for key in tx.changed_of(Kind::Connection) {
            if let (Some(AnyRow::Connection(b)), Some(AnyRow::Connection(a))) =
                (tx.base_row(&key), tx.row(&key))
                && b.page != a.page
            {
                moved.extend([&a.a, &a.b].into_iter().filter_map(EndpointKey::of));
            }
        }
        if !tx.changed_of(Kind::Page).is_empty() && page_order_changed(tx)? {
            for f in tx.iter::<ew_schema::Function>() {
                if matches!(f.kind, ew_schema::FunctionKind::Ip(_)) {
                    moved.extend([EndpointKey::Cp(f.id, 0), EndpointKey::Cp(f.id, 1)]);
                }
            }
        }
        let Some(plan) = wiring_change(tx, moved, plan)? else {
            return Ok(false);
        };
        let mut changed = false;
        for (c, number) in plan {
            if tx.get::<Connection>(c).is_some_and(|row| row.number != number) {
                tx.update::<Connection>(c, |row| row.number = number)?;
                changed = true;
            }
        }
        Ok(changed)
    }
}

/// Whether the transaction changed the order of the drawn pages it kept (a page renumbered or moved; a page added or
/// removed moves no other).
fn page_order_changed(tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
    let now = tx.planning_model()?.clone();
    let (base, after) = (Q::new(tx.base_model()), Q::new(&now));
    let order = |q: &Q, other: &Q| {
        let order = q.get::<ew_derive::DrawnPageOrder>(());
        let mut pages: Vec<(usize, Id<Page>)> = q
            .pages()
            .ids()
            .filter(|p| other.pages().get(*p).is_some())
            .filter_map(|p| Some((order.position(ew_derive::PageRef::Drawn(p))?, p)))
            .collect();
        pages.sort_unstable();
        pages.into_iter().map(|(_, p)| p).collect::<Vec<_>>()
    };
    Ok(order(&base, &after) != order(&after, &base))
}

/// The number a wire after the command brings: that of a wire before, or the one the command put on it; `None` for
/// a new wire. `moved`: it arrives on its page. `asks`: the last released revision is asked before a brought counter
/// is kept, as it arrives or is made only of wires that revision did not have.
struct Brought {
    number: Option<NumberSpec>,
    moved: bool,
    asks: bool,
}

/// The number each connection of the wires after the command should hold (see the module documentation).
fn plan(qb: &Q, before: &Before, qa: &Q, after: &[PhysicalWire]) -> Vec<(Id<Connection>, NumberSpec)> {
    let brought = brought(qb, before, qa, after);
    let scope: BTreeSet<Id<Connection>> = after.iter().map(|w| w.id).collect();
    let mut out: Vec<(Id<Connection>, NumberSpec)> = Vec::new();
    let mut pages: BTreeMap<Id<Page>, Vec<(Id<Connection>, Brought)>> = BTreeMap::new();
    for (d, b) in brought {
        match d.numbered_page() {
            Some(page) => pages.entry(page).or_default().push((d.wire, b)),
            // A wire on no page keeps only a number of its own; a core (a wire made a core included) is its cable's.
            None if matches!(d.number, NumberSpec::Assigned(_)) => {
                out.push((d.wire, NumberSpec::Unassigned));
            }
            None => {}
        }
    }
    let by_id: BTreeMap<Id<Connection>, &PhysicalWire> = after.iter().map(|w| (w.id, w)).collect();
    // Frozen texts held outside `scope` anywhere in the project (one printed number per wire).
    let mut taken_frozen: BTreeSet<String> = qa
        .connections()
        .iter()
        .filter(|(id, _)| !scope.contains(id))
        .filter_map(|(_, c)| match &c.number {
            NumberSpec::Frozen(t) => Some(t.as_str().to_owned()),
            _ => None,
        })
        .collect();
    for (page, wires) in pages {
        let mut in_use: BTreeSet<u32> = counters_on_page(qa, page)
            .into_iter()
            .filter(|(w, _)| !scope.contains(w))
            .map(|(_, c)| c)
            .collect();
        let released = released_counters_on_page(qa, page);
        let mut given: BTreeMap<Id<Connection>, NumberSpec> = BTreeMap::new();
        // 1. A number of one's own and the counter of a wire that stayed are kept.
        for (w, b) in &wires {
            match &b.number {
                Some(NumberSpec::Frozen(t)) => {
                    taken_frozen.insert(t.as_str().to_owned());
                    in_use.extend(page_counter(qa, page, t.as_str()));
                    given.insert(*w, NumberSpec::Frozen(t.clone()));
                }
                Some(NumberSpec::Assigned(a)) if !b.asks => {
                    in_use.insert(a.counter);
                    given.insert(*w, NumberSpec::Assigned(a.clone()));
                }
                _ => {}
            }
        }
        // 2. Ask the last released revision first for a new or arriving wire, in drawing order.
        for (w, _) in &wires {
            if given.contains_key(w) {
                continue;
            }
            let Some(phys) = by_id.get(w) else { continue };
            let Some(spec) = released_number(qa, phys, page) else {
                continue;
            };
            match spec {
                NumberSpec::Assigned(a) => {
                    if in_use.insert(a.counter) {
                        given.insert(*w, NumberSpec::Assigned(a));
                    }
                }
                NumberSpec::Frozen(t) => {
                    let counter = page_counter(qa, page, t.as_str());
                    if !taken_frozen.contains(t.as_str()) && counter.is_none_or(|c| !in_use.contains(&c)) {
                        taken_frozen.insert(t.as_str().to_owned());
                        in_use.extend(counter);
                        given.insert(*w, NumberSpec::Frozen(t));
                    }
                }
                _ => {}
            }
        }
        // 3. A wire the release gave nothing keeps the counter it brings where that is free, one that arrives where
        //    the last release does not reserve it either.
        for (w, b) in &wires {
            if given.contains_key(w) {
                continue;
            }
            if let Some(NumberSpec::Assigned(a)) = &b.number
                && !(b.moved && released.contains(&a.counter))
                && in_use.insert(a.counter)
            {
                given.insert(*w, NumberSpec::Assigned(a.clone()));
            }
        }
        // 4. The rest, in the drawing order: the next free counter above both in use and the last release.
        for (w, _) in &wires {
            if given.contains_key(w) {
                continue;
            }
            let next = next_counter(qa, page, &in_use);
            in_use.insert(next);
            given.insert(*w, NumberSpec::Assigned(AssignedNumber::new(next)));
        }
        out.extend(given);
    }
    // Every other constituent of a wire holds no number.
    for w in after {
        for c in w.constituents.iter().filter(|c| !scope.contains(c)) {
            if let Some(conn) = qa.connections().get(*c)
                && matches!(conn.kind, ConnectionKind::Wire)
                && !matches!(conn.number, NumberSpec::Unassigned)
            {
                out.push((*c, NumberSpec::Unassigned));
            }
        }
    }
    out
}

/// What each wire after the command brings (module documentation), in the drawing order.
fn brought(qb: &Q, before: &Before, qa: &Q, after: &[PhysicalWire]) -> Vec<(DrawnWire, Brought)> {
    let Before { was, now: before } = before;
    let at = |list: &[PhysicalWire], w: &PhysicalWire| list.iter().position(|x| x.id == w.id);
    let mut same: BTreeMap<usize, usize> = BTreeMap::new();
    let mut by_id: BTreeMap<usize, usize> = BTreeMap::new();
    for pair in wire_changes(before, after) {
        if let (Some(b), Some(a)) = (pair.before, pair.after)
            && let (Some(ib), Some(ia)) = (at(before, b), at(after, a))
        {
            if clamps(b) == clamps(a) {
                same.insert(ia, ib);
            } else {
                by_id.insert(ib, ia);
            }
        }
    }
    let kept: BTreeSet<usize> = same.values().copied().collect();
    let released = released_wires(qa);
    // Each wire before that is not kept whole gives its number to one wire after: the one that holds its From end,
    // else the one that keeps its ID, else the one that holds its To end.
    let mut given: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (ib, b) in before.iter().enumerate().filter(|(ib, _)| !kept.contains(ib)) {
        let [from, to] = if orient_wire(qb, &mut was[ib].clone()) {
            [1, 0]
        } else {
            [0, 1]
        };
        let candidates: Vec<usize> = (0..after.len())
            .filter(|ia| !same.contains_key(ia))
            .filter(|ia| {
                by_id.get(&ib) == Some(ia) || clamps(&after[*ia]).iter().any(|c| clamps(b).contains(c))
            })
            .collect();
        let holding = |cp| {
            candidates
                .iter()
                .copied()
                .find(|ia| clamps(&after[*ia]).contains(&cp))
        };
        let to = holding(b.ends[from].cp)
            .or_else(|| by_id.get(&ib).copied().filter(|ia| candidates.contains(ia)))
            .or_else(|| holding(b.ends[to].cp));
        if let Some(ia) = to {
            given.entry(ia).or_default().push(ib);
        }
    }
    let index: BTreeMap<Id<Connection>, usize> = after.iter().enumerate().map(|(i, w)| (w.id, i)).collect();
    in_drawing_order(qa, after)
        .into_iter()
        .filter_map(|d| {
            let ia = *index.get(&d.wire)?;
            let page = d.numbered_page();
            let from_before = |ib: usize| {
                let number = qb
                    .connections()
                    .get(before[ib].id)
                    .map_or(NumberSpec::Unassigned, |c| c.number.clone());
                (number, wire_page(qb, &was[ib]) != page)
            };
            let (number, moved, asks) = if let Some(&ib) = same.get(&ia) {
                let (number, moved) = from_before(ib);
                (number, moved, moved)
            } else if let Some(sources) = given.get(&ia) {
                // A number of one's own wins, else the lowest counter.
                let numbers: Vec<(NumberSpec, bool)> = sources.iter().map(|ib| from_before(*ib)).collect();
                let counter = |n: &NumberSpec| match n {
                    NumberSpec::Assigned(a) => a.counter,
                    _ => u32::MAX,
                };
                let (number, moved) = numbers
                    .iter()
                    .find(|(n, _)| matches!(n, NumberSpec::Frozen(_)))
                    .or_else(|| {
                        numbers
                            .iter()
                            .filter(|(n, _)| matches!(n, NumberSpec::Assigned(_)))
                            .min_by_key(|(n, _)| counter(n))
                    })
                    .cloned()
                    .unwrap_or((NumberSpec::Unassigned, false));
                let unreleased = sources.iter().all(|ib| !released.contains(&before[*ib].id));
                (number, moved, moved || unreleased)
            } else {
                // New to the wiring: what the command put on it (a paste's copy) arrives on its page.
                (d.number.clone(), true, true)
            };
            let number = matches!(number, NumberSpec::Assigned(_) | NumberSpec::Frozen(_)).then_some(number);
            Some((d, Brought { number, moved, asks }))
        })
        .collect()
}

/// A project of an earlier version numbered once (doc 08 §5.7): every wire stores the number it printed
/// ([`ew_derive::numbers_on_open`]), on the model itself, before any session shows it: no undo step, nothing marked
/// as changed. Returns the model and the keys of the connections that took a number, which the next save writes.
pub fn number_on_open(model: Model) -> (Model, Vec<AnyKey>) {
    let q = Q::new(&model);
    let numbers = ew_derive::numbers_on_open(&q);
    let ops: Vec<Op> = numbers
        .into_iter()
        .filter_map(|(id, counter)| {
            let before = q.connections().get(id)?.as_ref().clone();
            let mut after = before.clone();
            after.number = NumberSpec::Assigned(AssignedNumber::new(counter));
            Some(Op::update(AnyRow::of(before), AnyRow::of(after)))
        })
        .collect();
    if ops.is_empty() {
        return (model, Vec::new());
    }
    let keys = ops.iter().map(Op::key).collect();
    // Only the number of a wire's carrier changes: no invariant reads it, so the batch applies.
    match model.apply_with(&ops, model.rev().next(), &ApplyOptions::default()) {
        Ok(numbered) => (numbered, keys),
        Err(_) => (model, Vec::new()),
    }
}
