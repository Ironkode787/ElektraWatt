// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wire numbers: `wire_numbers()` (doc 08 §5, FR-NUM-019, FR-NUM-028).
//!
//! # What a wire prints
//!
//! A wire's number is stored on its carrier connection (doc 08 §5.1) and given once (the normaliser
//! `wire_numbering` of `ew-commands`, doc 08 §5.3): `NumberSpec::Assigned { counter }` prints `{page}.{counter}`,
//! the folio label of the wire's page (the page of its From end) and the counter; `NumberSpec::Frozen`, a number of
//! one's own, prints as written. Cable cores are identified by cable and core and are never numbered (FR-NUM-019);
//! bridges are not wires; a wire drawn on no page has no number.
//!
//! Under the scheme by potential (doc 08 §5.2), the project's `drawing.wire_numbering: per_potential`, every wire
//! prints its potential's code instead of its counter: the potential's name by steps 1 to 2c of doc 08 §3.5 (a
//! definition's name, an interruption point's name, a supply's name). A potential named only by its fallback
//! (`-K1:A1`), a protective earth (type PE or PEN) and a bond wire, which joins two potentials, have no code; a
//! number of one's own still prints. The counters stay stored underneath.
//!
//! # The two orders
//!
//! **The order of the wires** ([`WireNumbersV::wires`], doc 08 §5.2): the page of the From end (the page order of
//! the drawn pages), then the stored number in natural order (`102.9` before `102.10`); a wire without a number (a
//! core) after the numbered wires of its page, in the drawing order; a wire drawn on no page last.
//!
//! **The drawing order** (FR-NUM-028, [`drawing_order`]), in which Renumber wires gives counters and a project of an
//! earlier version is read ([`numbers_on_open`]); it decides no number at any other moment:
//!
//! 1. the page of the wire's From end (the page order of the drawn pages),
//! 2. the From end's frame cell, column then row,
//! 3. the To end's page, then the To end's frame cell, column then row (the To page compares first: a wire to
//!    another page sorts after the wires that stay on the From page),
//! 4. among wires equal in all of these, what a person sees: the From end's CP
//!    label, then the To end's CP label (natural order, as [`cp_label`] prints them), then the first route
//!    vertex of the From end's constituent read from the From end (y, then x; a wire without one after those
//!    with one),
//! 5. the wire ID, only for wires equal in all of them (the minted IDs are not monotonic, so they must not
//!    decide what a printed label can).
//!
//! The From end is the end [`orient_wire`] puts first (doc 08 §3.8). The cell of an end is the cell of the CP's
//! drawn point on the page of the constituent connection that ends there ([`cp_cell`]); an end that no
//! representation draws on that page has no cell and sorts after every cell.
//!
//! # Counters in use
//!
//! A counter is held once on its page: by a wire that stores it, or by a number of one's own written in the page's
//! form (`102.20` on page 102 holds 20, [`page_counter`]). [`counters_on_page`] reads them; the next free number of a
//! page is one above the highest.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{NaturalKey, natural_key};
use ew_schema::{Connection, Endpoint, NumberSpec, Page, PotentialType};

use crate::cp_point::cp_cell;
use crate::flow::PotentialFlow;
use crate::flow_distance::CpFlowDistanceOf;
use crate::joins::cp_label;
use crate::names::PotentialNameOf;
use crate::pages::DrawnPageOrder;
use crate::potentials::{NameSource, PotentialId};
use crate::query::{Policy, Query};
use crate::settings::DrawingSettingsQ;
use crate::wires::{PhysicalWire, PhysicalWiresOf, WireEnd};
use crate::{PageRef, PotentialPartition, Q, RepAnchorCell};

/// The number of one physical wire.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WireNumber {
    /// The page of the From end: the `{page}` token, printed as its folio label.
    pub page: Id<Page>,
    /// The stored counter; `None` for a number of one's own.
    pub counter: Option<u32>,
    /// The printed number: the number of one's own, else the scheme's (`102.5`, `D02`).
    pub label: String,
    /// Whether it is a number of one's own (`NumberSpec::Frozen`).
    pub frozen: bool,
}

/// One physical wire in the order of the wires.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NumberedWire {
    /// The wire ID (its carrier connection).
    pub wire: Id<Connection>,
    /// Its number; `None` for a cable core, for a wire that is drawn on no page or stores none, and for one the
    /// per-potential scheme gives no code and no number of its own names.
    pub number: Option<WireNumber>,
    /// The potentials of its ends: its numbering unit under the per-potential scheme.
    pub potentials: Vec<PotentialId>,
}

/// The value of [`WireNumbers`].
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WireNumbersV {
    /// Every physical wire of the project in the order of the wires (module documentation).
    pub wires: Vec<NumberedWire>,
    index: BTreeMap<Id<Connection>, usize>,
}

impl WireNumbersV {
    /// The entry of a wire.
    pub fn get(&self, wire: Id<Connection>) -> Option<&NumberedWire> {
        self.index.get(&wire).map(|i| &self.wires[*i])
    }

    /// The number of a wire.
    pub fn number(&self, wire: Id<Connection>) -> Option<&WireNumber> {
        self.get(wire).and_then(|w| w.number.as_ref())
    }

    /// The position of a wire in the order of the wires (0-based).
    pub fn position(&self, wire: Id<Connection>) -> Option<usize> {
        self.index.get(&wire).copied()
    }
}

/// `wire_numbers()`: the numbers of the physical wires (see the module documentation). Initial policy Memo.
#[derive(Debug)]
pub struct WireNumbers;

impl Query for WireNumbers {
    type Key = ();
    type Value = WireNumbersV;
    const FAMILY: &'static str = "wire_numbers";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<WireNumbersV> {
        Arc::new(number_wires(q))
    }
}

/// A frame cell as the sort key `(column, row)`; `(MAX, MAX)` when the end has none.
type CellKey = (u32, u32);

/// The first route vertex read from the From end as the sort key `(none, y, x)`: a wire without one after those
/// with one.
type VertexKey = (bool, i64, i64);

/// The sort key of the drawing order: From page position, From cell, To page position, To cell, then among equal
/// cells what a person sees: the From end's CP label and the To end's (natural order), the first route vertex (y,
/// then x), and only then the wire ID.
type Key = (
    usize,
    CellKey,
    usize,
    CellKey,
    NaturalKey,
    NaturalKey,
    VertexKey,
    Id<Connection>,
);

/// One physical wire in the drawing order ([`drawing_order`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DrawnWire {
    /// The wire ID (its carrier connection).
    pub wire: Id<Connection>,
    /// The page of its From end; `None` for a wire drawn on no page.
    pub page: Option<Id<Page>>,
    /// Whether it is a cable's core, which takes no number.
    pub core: bool,
    /// What its carrier stores.
    pub number: NumberSpec,
    /// The potentials of its ends.
    pub potentials: Vec<PotentialId>,
}

impl DrawnWire {
    /// The page whose numbers the wire takes part in: its page, for a wire that is no core.
    pub fn numbered_page(&self) -> Option<Id<Page>> {
        self.page.filter(|_| !self.core)
    }

    /// The counter the wire holds on its page: the stored one, or the one its number of its own names in the page's
    /// form ([`page_counter`]).
    pub fn counter(&self, q: &Q) -> Option<u32> {
        let page = self.numbered_page()?;
        match &self.number {
            NumberSpec::Assigned(a) => Some(a.counter),
            NumberSpec::Frozen(t) => page_counter(q, page, t.as_str()),
            _ => None,
        }
    }
}

/// Every physical wire of the project in the drawing order (module documentation).
pub fn drawing_order(q: &Q) -> Vec<DrawnWire> {
    let partition = q.get::<PotentialPartition>(());
    let mut by_id: BTreeMap<Id<Connection>, PhysicalWire> = BTreeMap::new();
    for p in partition.potentials() {
        for w in &q.get::<PhysicalWiresOf>(p.id).wires {
            by_id.entry(w.id).or_insert_with(|| w.clone());
        }
    }
    let wires: Vec<PhysicalWire> = by_id.into_values().collect();
    in_drawing_order(q, &wires)
}

/// The wires `wires` in the drawing order (module documentation).
pub fn in_drawing_order(q: &Q, wires: &[PhysicalWire]) -> Vec<DrawnWire> {
    let order = q.get::<DrawnPageOrder>(());
    let mut entries: Vec<(Key, DrawnWire)> = wires.iter().map(|w| entry(q, &order, w)).collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries.into_iter().map(|(_, w)| w).collect()
}

/// The page whose numbers a wire takes part in (doc 08 §5.1): the page of its From end; `None` for a core and a wire
/// drawn on no page.
pub fn wire_page(q: &Q, wire: &PhysicalWire) -> Option<Id<Page>> {
    let order = q.get::<DrawnPageOrder>(());
    entry(q, &order, wire).1.numbered_page()
}

/// The counter a number written in the form of `page` names: `102.20` on page 102 is 20; `None` for another text.
pub fn page_counter(q: &Q, page: Id<Page>, text: &str) -> Option<u32> {
    let folio = folio_of(&q.get::<DrawnPageOrder>(()), page);
    let n = text.strip_prefix(folio.as_str())?.strip_prefix('.')?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0'))
        .then(|| n.parse().ok())
        .flatten()
}

/// The printed number of counter `counter` on `page` (`102.9`).
pub fn counter_label(q: &Q, page: Id<Page>, counter: u32) -> String {
    format!("{}.{counter}", folio_of(&q.get::<DrawnPageOrder>(()), page))
}

/// The counters the wires of `page` hold (module documentation), by wire.
pub fn counters_on_page(q: &Q, page: Id<Page>) -> BTreeMap<Id<Connection>, u32> {
    let partition = q.get::<PotentialPartition>(());
    let mut potentials = BTreeSet::new();
    for c in q.idx().connections_by_page(page) {
        if let Some(conn) = q.connections().get(c) {
            for at in [&conn.a, &conn.b]
                .into_iter()
                .filter_map(ew_model::EndpointKey::of)
            {
                if let Some(p) = partition.potential_at(at) {
                    potentials.insert(p.id);
                }
            }
        }
    }
    let mut by_id: BTreeMap<Id<Connection>, PhysicalWire> = BTreeMap::new();
    for p in potentials {
        for w in &q.get::<PhysicalWiresOf>(p).wires {
            by_id.entry(w.id).or_insert_with(|| w.clone());
        }
    }
    let wires: Vec<PhysicalWire> = by_id.into_values().collect();
    in_drawing_order(q, &wires)
        .into_iter()
        .filter(|w| w.numbered_page() == Some(page))
        .filter_map(|w| Some((w.wire, w.counter(q)?)))
        .collect()
}

/// The counters a project of an earlier version stores when it is opened (doc 08 §5.7): on every page none of whose
/// wires holds a counter, each wire the number it printed, its place in the drawing order (a wire with a number of
/// its own holds its place and stores nothing); then every other wire without a number the next free counter of its
/// page, in the drawing order. Empty for a project whose every numbered wire stores its number.
pub fn numbers_on_open(q: &Q) -> Vec<(Id<Connection>, u32)> {
    let wires = drawing_order(q);
    let held: BTreeSet<Id<Page>> = wires
        .iter()
        .filter(|w| matches!(w.number, NumberSpec::Assigned(_)))
        .filter_map(DrawnWire::numbered_page)
        .collect();
    let mut out = Vec::new();
    let mut top: BTreeMap<Id<Page>, u32> = BTreeMap::new();
    let mut later = Vec::new();
    for w in &wires {
        let Some(page) = w.numbered_page() else { continue };
        let place = top.entry(page).or_insert(0);
        if held.contains(&page) {
            match (&w.number, w.counter(q)) {
                (_, Some(c)) => *place = (*place).max(c),
                (NumberSpec::Unassigned, None) => later.push((w.wire, page)),
                _ => {}
            }
            continue;
        }
        // A page as an earlier version printed it: every wire its place.
        *place += 1;
        if matches!(w.number, NumberSpec::Unassigned) {
            out.push((w.wire, *place));
        }
    }
    for (wire, page) in later {
        let place = top.entry(page).or_insert(0);
        *place += 1;
        out.push((wire, *place));
    }
    out
}

fn number_wires(q: &Q) -> WireNumbersV {
    let order = q.get::<DrawnPageOrder>(());
    let per_potential = q.get::<DrawingSettingsQ>(()).per_potential;
    let position = |page: Option<Id<Page>>| {
        page.and_then(|p| order.position(PageRef::Drawn(p)))
            .unwrap_or(usize::MAX)
    };
    // (page position, unnumbered, the stored number in natural order, the place in the drawing order)
    let mut rows: Vec<((usize, bool, NaturalKey, usize), NumberedWire)> = Vec::new();
    for (n, w) in drawing_order(q).into_iter().enumerate() {
        let number = w.numbered_page().and_then(|page| {
            let (counter, stored, frozen) = match &w.number {
                NumberSpec::Assigned(a) => (
                    Some(a.counter),
                    format!("{}.{}", folio_of(&order, page), a.counter),
                    false,
                ),
                NumberSpec::Frozen(t) => (None, t.as_str().to_owned(), true),
                _ => return None,
            };
            let label = if per_potential && !frozen {
                potential_code(q, &w.potentials)?
            } else {
                stored.clone()
            };
            Some((
                stored,
                WireNumber {
                    page,
                    counter,
                    label,
                    frozen,
                },
            ))
        });
        let key = (
            position(w.page),
            number.is_none(),
            natural_key(number.as_ref().map_or("", |(s, _)| s.as_str())),
            n,
        );
        rows.push((
            key,
            NumberedWire {
                wire: w.wire,
                number: number.map(|(_, n)| n),
                potentials: w.potentials,
            },
        ));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = WireNumbersV::default();
    for (n, (_, w)) in rows.into_iter().enumerate() {
        out.index.insert(w.wire, n);
        out.wires.push(w);
    }
    out
}

/// The code of the per-potential scheme for a wire whose ends lie on `potentials` (module documentation): the name of
/// its one potential on a wire ([`crate::PotentialNames::on_wire`]) where a definition, an interruption point or a
/// supply names it, and the potential is no protective earth.
fn potential_code(q: &Q, potentials: &[PotentialId]) -> Option<String> {
    let [p] = potentials else { return None };
    let earth = (*q.get::<PotentialFlow>(*p))
        .as_ref()
        .and_then(|f| f.ptype.as_ref())
        .is_some_and(|t| matches!(t.value, PotentialType::Pe | PotentialType::Pen));
    let name = &q.get::<PotentialNameOf>(*p).on_wire;
    (!earth && !matches!(name.source, NameSource::Fallback(_))).then(|| name.text.clone())
}

fn folio_of(order: &crate::pages::PageOrderV, page: Id<Page>) -> String {
    order
        .entry(PageRef::Drawn(page))
        .map(|e| e.folio.clone())
        .unwrap_or_default()
}

/// A wire's key in the drawing order, and the wire as [`drawing_order`] hands it out.
fn entry(q: &Q, order: &crate::pages::PageOrderV, wire: &PhysicalWire) -> (Key, DrawnWire) {
    let mut w = wire.clone();
    let swapped = orient_wire(q, &mut w);
    // The constituents run from the end they started at; the From end's constituent is the first one unless
    // the orientation swapped the ends.
    let (from_side, to_side) = if swapped {
        (w.constituents.last(), w.constituents.first())
    } else {
        (w.constituents.first(), w.constituents.last())
    };
    let page_of = |c: Option<&Id<Connection>>| c.and_then(|c| q.connections().get(*c)).and_then(|c| c.page);
    let (from_page, to_page) = (page_of(from_side), page_of(to_side));
    let cell = |end: &WireEnd, page: Option<Id<Page>>| -> CellKey {
        page.and_then(|p| cp_cell(q, end.cp.function, end.cp.idx, p))
            .map_or((u32::MAX, u32::MAX), |c| (c.column, c.row))
    };
    let position = |page: Option<Id<Page>>| {
        page.and_then(|p| order.position(PageRef::Drawn(p)))
            .unwrap_or(usize::MAX)
    };
    let pos = position(from_page);
    // The first vertex of the From end's constituent, read from the From end.
    let vertex = from_side
        .and_then(|c| q.connections().get(*c))
        .and_then(|c| {
            let from = &w.ends[0].cp;
            let reversed = matches!(c.b, Endpoint::Cp(f, i) if f == from.function && i == from.idx)
                && !matches!(c.a, Endpoint::Cp(f, i) if f == from.function && i == from.idx);
            if reversed { c.route.last() } else { c.route.first() }.copied()
        })
        .map_or((true, 0, 0), |p| (false, p.y.0, p.x.0));
    (
        (
            pos,
            cell(&w.ends[0], from_page),
            position(to_page),
            cell(&w.ends[1], to_page),
            natural_key(&cp_label(q, w.ends[0].cp)),
            natural_key(&cp_label(q, w.ends[1].cp)),
            vertex,
            w.id,
        ),
        DrawnWire {
            wire: w.id,
            page: from_page.filter(|_| pos != usize::MAX),
            core: w.core.is_some(),
            number: q
                .connections()
                .get(w.id)
                .map_or(NumberSpec::Unassigned, |c| c.number.clone()),
            potentials: w.potentials.clone(),
        },
    )
}

/// Puts the From end of a wire first (doc 08 §3.8 "Orientation (From/To)", FR-CON-040):
///
/// 1. on different pages, the end on the earlier page in the page order;
/// 2. on one page, the end with the smaller flow distance ([`CpFlowDistanceOf`]: hops over the potential's
///    wires, bridges and terminal shorts from the CPs where the potential enters), when both ends lie
///    in the wire's one potential and the walk reaches both with different distances;
/// 3. otherwise the end with the smaller anchor cell (row, then column; of several representations on the page the
///    smallest cell), then the smaller CP label in natural order ([`cp_label`]), then the places the function is drawn
///    at (page order, cell), then the smaller CP ID: what is printed decides, the minted IDs only last.
///
/// The page of an end is the page of the constituent that ends there. A function that no representation draws
/// on the page, a terminal drawn only by a strip segment, has no anchor: its cell is that of its CP in the
/// segment (doc 08 §6.7, [`cp_cell`]). A bond wire joins two potentials, so step 2 does not compare its ends.
/// Returns whether the ends were swapped.
pub fn orient_wire(q: &Q, w: &mut PhysicalWire) -> bool {
    let position = |page: Id<Page>| {
        q.get::<DrawnPageOrder>(())
            .position(PageRef::Drawn(page))
            .unwrap_or(usize::MAX)
    };
    let page_of = |c: Option<&Id<Connection>>| c.and_then(|c| q.connections().get(*c)).and_then(|c| c.page);
    let (pa, pb) = (page_of(w.constituents.first()), page_of(w.constituents.last()));
    let swap = match (pa, pb) {
        (Some(a), Some(b)) if a != b => position(b) < position(a),
        _ => match by_flow_distance(q, w) {
            Some(swap) => swap,
            None => {
                // The anchor cell of an end on the wire's page: the smallest cell of the function's
                // representations there (a printed value, not the cell of the smallest minted representation ID).
                let cell = |e: &WireEnd, page: Option<Id<Page>>| -> (u32, u32) {
                    let Some(page) = page else {
                        return (u32::MAX, u32::MAX);
                    };
                    q.idx()
                        .reps_of_function(e.cp.function)
                        .filter(|r| q.reps().get(*r).is_some_and(|r| r.page == page))
                        .filter_map(|r| q.get::<RepAnchorCell>(r).as_ref().clone())
                        .map(|c| (c.row, c.column))
                        .min()
                        .or_else(|| cp_cell(q, e.cp.function, e.cp.idx, page).map(|c| (c.row, c.column)))
                        .unwrap_or((u32::MAX, u32::MAX))
                };
                // All the places the function is drawn at, as the page order and the cell: what the tie falls
                // back on when the cells and the CP labels are equal.
                let places = |e: &WireEnd| -> Vec<(usize, u32, u32)> {
                    let mut v: Vec<_> = q
                        .idx()
                        .reps_of_function(e.cp.function)
                        .filter_map(|r| {
                            let page = q.reps().get(r)?.page;
                            let c = q.get::<RepAnchorCell>(r).as_ref().clone()?;
                            Some((position(page), c.row, c.column))
                        })
                        .collect();
                    v.sort_unstable();
                    v
                };
                let page = pa.or(pb);
                let key = |e: &WireEnd| (cell(e, page), natural_key(&cp_label(q, e.cp)), places(e), e.cp);
                key(&w.ends[1]) < key(&w.ends[0])
            }
        },
    };
    if swap {
        w.ends.swap(0, 1);
    }
    swap
}

/// Step 2 of the orientation: `Some(swap)` when both ends lie in the wire's one potential and have different
/// flow distances, else `None` (step 3 decides).
fn by_flow_distance(q: &Q, w: &PhysicalWire) -> Option<bool> {
    let [p] = w.potentials.as_slice() else {
        return None;
    };
    let d = q.get::<CpFlowDistanceOf>(*p);
    match (d.get(w.ends[0].cp), d.get(w.ends[1].cp)) {
        (Some(a), Some(b)) if a != b => Some(b < a),
        _ => None,
    }
}
