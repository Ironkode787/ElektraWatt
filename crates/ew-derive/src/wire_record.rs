// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `wire_record_set()`: every physical wire of the project once, as the workshop reads it (doc 13 §2.4).
//!
//! The wire list, the terminal diagrams, the cable and potential overviews, the SQL view and the checks read the
//! project's wires through this one query: each physical wire of [`PhysicalWiresOf`] once (a bond wire belongs to two
//! potentials), oriented From/To by [`orient_wire`] (doc 08 §3.8), the cores of one cable all the same way
//! ([`run_one_way`]), with its effective cross-section, colour and wire
//! part ([`WirePropsOf`], doc 08 §4), its printed number ([`WireNumbers`]), its length ([`wire_length`], doc 13 §3.3)
//! and which of its ends the shop does not make (a site end, doc 13 §2.1), and the treatment and part of each end
//! ([`crate::treatment`], doc 13 §4), in the numbering order of doc 08 §5.2: the order of `wire_numbers`, a wire it does
//! not list last, by ID.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_schema::{ColourSpec, Conductor, Connection, Csa, Device, Function, Part, PartRef, StructureNode};
use ew_units::Nm;

use crate::layout::{RouteStatus, SiteEnds, StaleWhy, route_status, routed_length};
use crate::marking::{MarkedBy, MarkerText, NotMarked, mark};
use crate::numbering::{WireNumbers, orient_wire};
use crate::potentials::PotentialPartition;
use crate::q::Q;
use crate::query::{Policy, Query};
use crate::tag::Naming;
use crate::treatment::{EndTreatment, TreatedBy, treat};
use crate::wire_props::{Prov, WirePropsOf, wire_part_of};
use crate::wires::{EndKind, PhysicalWire, PhysicalWiresOf, WireEnd};

/// A cable's core as every list, check and view names it (doc 08 §7.6): its cable, written by `name`, a space and the
/// core (`-106W1 BU`).
pub fn core_name(core: &Conductor, name: &Naming) -> String {
    format!("{} {}", name(core.cable, None), core.core.as_str())
}

/// One physical wire as the workshop reads it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WireRecord {
    /// The wire, oriented: `ends[0]` is the From end.
    pub wire: PhysicalWire,
    /// The effective cross-section with its source.
    pub csa: Option<Prov<Csa>>,
    /// The effective colour with its source.
    pub colour: Option<Prov<ColourSpec>>,
    /// The wire part the wire is cut from: the one its inheritance chain names, else the workshop stock's
    /// ([`wire_part_of`]); none for a cable's core, which is cut with its cable.
    pub wire_part: Option<PartRef>,
    /// The printed number (`101.1`); `None` for a cable core and a wire drawn on no page.
    pub number: Option<String>,
    /// Its length (doc 13 §3.3).
    pub length: WireLength,
    /// What the shop reads of the wire as a whole.
    pub flags: WireRecordFlags,
    /// Its ends: From, To.
    pub ends: [EndRecord; 2],
}

impl WireRecord {
    /// Where the wire keeps its own values (doc 13 §2.3, [`PhysicalWire::own`]): an edit of the wire alone writes on
    /// the first; an end stored on any of them is the wire's ([`EndRecord::hand_at`]). Empty for a wire every
    /// connection of which another wire shares.
    pub fn own(&self) -> &[Id<Connection>] {
        &self.wire.own
    }

    /// Whether the wire is laid: one that a device keeps from being laid ([`WireLength::NotLaid`]) is cut, bought,
    /// marked, made and routed by nobody, and the lists that keep it say so.
    pub fn laid(&self) -> bool {
        !matches!(self.length, WireLength::NotLaid(_))
    }
}

impl AsRef<PhysicalWire> for WireRecord {
    fn as_ref(&self) -> &PhysicalWire {
        &self.wire
    }
}

/// A wire's length (doc 13 §3.3, doc 12 §9), first match wins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireLength {
    /// Typed by hand: a constituent connection's `WireOverrides.length`, as the wire reads it ([`PhysicalWire::overrides`]).
    Typed(Nm),
    /// A cable's core: cut with its cable.
    WithCable(Id<Device>),
    /// Laid by Route along a stored way that holds: the length made from its run ([`crate::layout::routed_length`]).
    Routed {
        /// The length, rounded once.
        length: Nm,
        /// The way's run.
        run: Nm,
        /// Whether the way crosses into a door (its loop is in the length).
        door: bool,
    },
    /// A stored way that no longer holds: the length it gave, printed with "≈".
    Stale {
        /// The length, rounded once.
        length: Nm,
        /// The way's run.
        run: Nm,
        /// Whether the way crosses into a door.
        door: bool,
        /// Why it no longer holds.
        why: StaleWhy,
    },
    /// None of these.
    Missing,
    /// Not laid, whatever else its length would be: a device it needs is not fitted (doc 03), its cable or the one at
    /// its From end or at its To end.
    NotLaid(Id<Device>),
}

impl WireLength {
    /// Whether the length is the one the wire is cut to (doc 12-3d §9): a length along a way that no longer holds is
    /// not, and every list prints it, and a sum that holds it, after "≈"; a typed, routed or cable's length is, and so
    /// is no length at all. The one home of that question for the wire list, the cut list and the consumables.
    pub fn exact(self) -> bool {
        !matches!(self, WireLength::Stale { .. })
    }

    /// The length in nanometres, when there is one (a stale one too).
    pub fn value(self) -> Option<Nm> {
        match self {
            WireLength::Typed(n)
            | WireLength::Routed { length: n, .. }
            | WireLength::Stale { length: n, .. } => Some(n),
            WireLength::WithCable(_) | WireLength::Missing | WireLength::NotLaid(_) => None,
        }
    }
}

/// What the shop reads of a wire as a whole.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct WireRecordFlags {
    /// A field wire, made on site: an end of it is a site end ([`EndRecord::site`]), or its ends stand in two locations.
    pub field: bool,
}

/// One end of a wire as the shop reads it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EndRecord {
    /// What the fitter puts on it (doc 13 §4).
    pub treatment: EndTreatment,
    /// The ferrule's or the ring lug's part from the workshop stock (doc 13 §4.4); `None` where the stock holds none.
    pub part: Option<Id<Part>>,
    /// A site end, made on site, not in the shop (doc 13 §2.1): an external end, or an end outside the cabinet of the
    /// wire's other end ([`crate::layout::EndPlace::Outside`]).
    pub site: bool,
    /// Who decided the treatment.
    pub treated_by: TreatedBy,
    /// Whether the part was set by hand.
    pub part_by_hand: bool,
    /// Where the end is set by hand (doc 13 §2.3): the wire's first connection that no other wire stands for and whether
    /// in its `end_a` (the end reached through its endpoint `a`) or `end_b`; `None` for an end made outside the project
    /// and for a wire without a connection of its own.
    pub hand_at: Option<(Id<Connection>, bool)>,
    /// What its marker says (doc 13 §5.1), shortened to the wire markers' part (§5.2).
    pub marker: MarkerText,
    /// The texts its marker says, each whole ([`crate::marking::said`]); empty for one not marked.
    pub marker_said: Vec<String>,
    /// Whether those are tags, whose product sign the marker may drop ([`crate::marking::shorten`]).
    pub marker_tag: bool,
    /// Who decided the marker.
    pub marked_by: MarkedBy,
    /// Whether the marker's text fits its marker part (EW-MFG-004 where not).
    pub marker_fits: bool,
    /// A wire made on site that lands on this end's clamp and would have shared its twin ferrule: a twin is never
    /// crimped of a wire the shop makes and one made on site, so this end takes a ferrule of its own and the list says
    /// that the other wire joins the clamp on site (doc 13 §4.3). `None` for every other end.
    pub joined_on_site: Option<Id<Connection>>,
}

/// The device that keeps the wire `w` from being laid (doc 03): its core's cable, else the device at its From end, else
/// the one at its To end, whichever first is not fitted. An open end, a page link and a function without a device count
/// as fitted.
pub(crate) fn not_laid(q: &Q, w: &PhysicalWire) -> Option<Id<Device>> {
    let cable = w.core.and_then(|c| q.conductors().get(c)).map(|c| c.cable);
    let ends = (w.ends.iter())
        .filter(|e| e.kind == EndKind::Device)
        .filter_map(|e| q.functions().get(e.cp.function)?.device);
    cable.into_iter().chain(ends).find(|d| !crate::is_fitted(q, *d))
}

/// The length of a wire (doc 13 §3.3, doc 12 §9): none for a wire that is not laid, else typed, else a core's cable, else
/// its stored way's (routed, or stale where the way no longer holds), else missing. A typed length is never rounded; a
/// routed one is rounded once, here.
pub fn wire_length(q: &Q, w: &PhysicalWire) -> WireLength {
    if let Some(device) = not_laid(q, w) {
        return WireLength::NotLaid(device);
    }
    if let Some(n) = w.overrides.length {
        return WireLength::Typed(n);
    }
    if let Some(core) = w.core.and_then(|c| q.conductors().get(c)) {
        return WireLength::WithCable(core.cable);
    }
    match route_status(q, w) {
        RouteStatus::Holds { run, door } => WireLength::Routed {
            length: routed_length(q, run, door),
            run,
            door,
        },
        RouteStatus::Stale { run, door, why } => WireLength::Stale {
            length: routed_length(q, run, door),
            run,
            door,
            why,
        },
        RouteStatus::None => WireLength::Missing,
    }
}

/// The site ends of a wire's `ends`, and whether it is made on site (doc 13 §2.1, [`crate::layout::site_ends`]).
fn site_ends(q: &Q, ends: &[WireEnd; 2], spaces: &BTreeSet<Id<StructureNode>>) -> SiteEnds {
    let external = [0, 1].map(|i: usize| ends[i].kind == EndKind::External);
    let devices = [0, 1].map(|i: usize| {
        (ends[i].kind == EndKind::Device)
            .then(|| q.functions().get(ends[i].cp.function)?.device)
            .flatten()
    });
    crate::layout::site_ends(q, external, devices, spaces)
}

/// Which end of `wire` lies in a cabinet that the other end, a device of the project, stands outside of (doc 08 §7.7):
/// the wire then leaves that cabinet. Both ends of a wire between two cabinets; neither of a wire within one, of one
/// between two devices on the machine, and of one with an end that is no device's or has no place yet.
pub fn leaves_cabinet(q: &Q, wire: &PhysicalWire) -> [bool; 2] {
    use crate::layout::EndPlace;
    if wire.ends.iter().any(|e| e.kind != EndKind::Device) {
        return [false; 2];
    }
    let mut leaves = [false; 2];
    for loc in crate::layout::laid_locations(q) {
        let at = wire.ends.map(|e| crate::layout::end_place(q, &e, loc));
        for i in 0..2 {
            leaves[i] |= at[i] == EndPlace::Inside
                && matches!(at[1 - i], EndPlace::Outside(_) | EndPlace::OnMachine(_));
        }
    }
    leaves
}

/// Turns the wires over a cable's cores so that all run From the cable's one end To its other, a sensor's signal beside
/// its feed: from the ports of the bus line the cable carries, else as its first core's wire runs. A terminal counts as
/// its strip. The one direction of a cable, which the wire list, the cable overview and every other reader print.
fn run_one_way(q: &Q, records: &mut [WireRecord]) {
    let mut by_core: BTreeMap<Id<Conductor>, Vec<usize>> = BTreeMap::new();
    let mut cables: BTreeSet<Id<Device>> = BTreeSet::new();
    for (n, r) in records.iter().enumerate() {
        if let Some(core) = r.wire.core {
            by_core.entry(core).or_default().push(n);
            cables.extend(q.conductors().get(core).map(|c| c.cable));
        }
    }
    let device_of = |f: Id<Function>| {
        let d = q.functions().get(f)?.device?;
        let terminal = q
            .devices()
            .get(d)
            .and_then(|x| Some(x.aspects.terminal.as_ref()?.strip));
        Some(terminal.unwrap_or(d))
    };
    for cable in cables {
        let mut at: [BTreeSet<Id<Device>>; 2] = Default::default();
        if let Some(line) = crate::cable_bus_line(q, cable) {
            for (at, end) in at.iter_mut().zip([&line.a, &line.b]) {
                at.extend(end.function().and_then(device_of));
            }
        }
        for core in q.idx().conductors_of_cable(cable) {
            for n in by_core.get(&core).into_iter().flatten() {
                let r = &mut records[*n];
                let is_at = |i: usize, e: usize| {
                    device_of(r.wire.ends[e].cp.function).is_some_and(|d| at[i].contains(&d))
                };
                if is_at(0, 1) || is_at(1, 0) {
                    r.wire.ends.swap(0, 1);
                    r.ends.swap(0, 1);
                }
                for (at, end) in at.iter_mut().zip(&r.wire.ends) {
                    at.extend(device_of(end.cp.function));
                }
            }
        }
    }
}

/// `wire_record_set()`: see the module documentation. Policy Memo: one value for every reader in a state. The checks read
/// it once per potential and per device they check, and a family of policy Cold is computed again in every memoised
/// execution that reads it, so every such check computed the whole set again: each wire's treatment and markers once
/// per potential and per device of the project.
#[derive(Debug)]
pub struct WireRecordSet;

impl Query for WireRecordSet {
    type Key = ();
    type Value = Vec<WireRecord>;
    const FAMILY: &'static str = "wire_record_set";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _key: &()) -> Arc<Vec<WireRecord>> {
        let partition = q.get::<PotentialPartition>(());
        let numbers = q.get::<WireNumbers>(());
        let spaces = crate::layout::laid_locations(q);
        let mut by_id: BTreeMap<Id<Connection>, WireRecord> = BTreeMap::new();
        for p in partition.potentials() {
            let physical = q.get::<PhysicalWiresOf>(p.id);
            let props = q.get::<WirePropsOf>(p.id);
            for w in &physical.wires {
                by_id.entry(w.id).or_insert_with(|| {
                    let mut wire = w.clone();
                    orient_wire(q, &mut wire);
                    let props = props.wires.get(&w.id).cloned().unwrap_or_default();
                    // A cable's core is cut with its cable: no wire part of the stock is taken for it.
                    let wire_part = wire.core.is_none().then(|| wire_part_of(q, &props)).flatten();
                    let site = site_ends(q, &wire.ends, &spaces);
                    let ends = [0, 1].map(|i| EndRecord {
                        treatment: EndTreatment::External,
                        part: None,
                        site: site.ends[i],
                        treated_by: TreatedBy::Outside,
                        part_by_hand: false,
                        hand_at: None,
                        marker: MarkerText::NotMarked(NotMarked::Outside),
                        marker_said: Vec::new(),
                        marker_tag: false,
                        marked_by: MarkedBy::Setting,
                        marker_fits: true,
                        joined_on_site: None,
                    });
                    WireRecord {
                        length: WireLength::Missing,
                        flags: WireRecordFlags { field: site.made },
                        ends,
                        wire,
                        csa: props.csa,
                        colour: props.colour,
                        wire_part,
                        number: numbers.number(w.id).map(|n| n.label.clone()),
                    }
                });
            }
        }
        let mut keyed: Vec<((usize, Id<Connection>), WireRecord)> = by_id
            .into_values()
            .map(|r| ((numbers.position(r.wire.id).unwrap_or(usize::MAX), r.wire.id), r))
            .collect();
        keyed.sort_by_key(|e| e.0);
        let mut records: Vec<WireRecord> = keyed.into_iter().map(|(_, r)| r).collect();
        run_one_way(q, &mut records);
        for r in &mut records {
            r.length = wire_length(q, &r.wire);
        }
        treat(q, &mut records);
        mark(q, &mut records);
        Arc::new(records)
    }
}
