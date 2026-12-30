// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bill of materials: `device_part_lines(dev)` → `bom_rows(mode)` (ARCH §6.4, FR-REP-004 … FR-REP-006,
//! D-04, D-36).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_ids::Id;
use ew_mltext::{Ident, MlText, NaturalKey, natural_key};
use ew_schema::{
    AccessoryKind, AccessoryPer, BomBasis, Carrier, ConnectionKind, Device, Enclosure, LengthSource, LibRef,
    MountingSurface, OrderUnit, Page, PageType, Part, PartKind, PartRef, RepType, Representation,
    SurfaceFeature,
};
use ew_units::Dec3;

use crate::Q;
use crate::accessories::{BracketFrom, PartAccessories, placed_brackets, strip_bracket};
use crate::cell::RepAnchorCell;
use crate::layout::{carrier_length, carriers_in_order, metres_of_nm, page_surface};
use crate::pages::{DrawnPageOrder, PageOrderV, PageRef};
use crate::query::{Policy, Query};
use crate::strip_bridges::StripBridges;
use crate::tag::{DeviceTag, MainFunction, MainRep};

/// The two BOM modes (FR-REP-005).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BomMode {
    /// Every component part; configured products are left out.
    Component,
    /// Configured products (the order codes of the assembly aspects) as one row each, replacing the part
    /// lines of the devices they cover.
    Assembly,
}

/// Where a part line comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LineSource {
    /// A part use of the device (`Device.parts`).
    Device,
    /// A strip accessory (`Strip.accessories[].part`), one piece each.
    StripAccessory,
    /// A bridge group of the strip with a part (the carrier's `overrides.wire_part`), one piece
    /// each.
    Bridge,
    /// An order code of the device's assembly aspect (`Assembly.configs[].part`), one set each; assembly
    /// mode only.
    AssemblyConfig,
    /// The carriers (rails, ducts) with one part copy on the surfaces of an enclosure whose device owns the line,
    /// by their summed path length in metres (FR-LAY-004, FR-LAY-005, FR-LAY-008).
    Carrier,
    /// The end brackets of a placed strip that holds its end bracket as a part use (a project made before
    /// accessories, FR-LAY-060): the line of that part use, with the number of brackets the rails attribute to it
    /// ([`crate::placed_brackets`]) instead of the authored quantity.
    GroupAccessory,
    /// An accessory a part of the device brings with it ([`crate::PartAccessories`], doc 07 §2.5); `rail_group`: a
    /// strip's end brackets, which print the panel pages of their rails, as [`LineSource::GroupAccessory`] does.
    Accessory {
        /// The strip's end brackets.
        rail_group: bool,
    },
    /// The plug or silencer part of a closed fluid port of the device (`CpOverride.closure.part`), one piece each
    /// (FR-FLU-028).
    Closure,
    /// The tube part of a physical tube ([`TubePartLines`]), by its cut length in metres, not rounded (FR-FLU-014, doc 11
    /// §8.2; an estimate marked, a tube without a length counts none, its line's length missing).
    Tube,
    /// The fitting part at a tube end and the part of a tee ([`TubePartLines`]), one piece each (FR-FLU-031).
    Fitting,
    /// The plug at a bus line's end on a port of the device (`BusLine.plug_a`, `plug_b`; doc 10 §2.7), one piece each.
    Plug,
    /// A cable's gland where it enters a cabinet ([`crate::layout::CableGlands`], doc 12 §3.9), one piece per cabinet,
    /// placed or not.
    Gland,
}

/// What a part line's quantity is counted from (doc 13 §3.7 "Counted from"): a fact the lists word.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Counted {
    /// Pieces of the device that names the part: a part use, an order code, a strip's accessory added by hand, a
    /// closure, a fitting at a port of it.
    PerDevice,
    /// What parts bring with them: the parts it comes with, per what, and what the rule counted (the pieces or metres of
    /// the part, the strip, the strip's end brackets).
    Brought {
        /// The parts it comes with.
        with: Vec<Id<Part>>,
        /// Per what.
        per: AccessoryPer,
        /// What the rule counted.
        units: Dec3,
    },
    /// A strip's end brackets of the part chosen for it (its choice of the bracket its terminals declare, or its own
    /// bracket entry), per rail group: how many the rail gives it.
    Chosen {
        /// The end brackets.
        units: Dec3,
    },
    /// Rails (`rails`) or ducts of one part, their lengths summed: how many.
    Carriers {
        /// Rails, else ducts.
        rails: bool,
        /// How many.
        n: usize,
    },
    /// The length of the device, a cable.
    CableLength,
    /// The length of a tube.
    Tube,
    /// A fitting at a tube end that is no port of a device: at a tee, at an interruption point.
    TubeEnd,
    /// A tee of tubes.
    Tee,
    /// A cable's gland where it enters the cabinet of this layout space.
    Gland(Id<ew_schema::LayoutSpace>),
    /// A bridge of the strip.
    Bridge,
    /// A plug at an end of this bus cable (`None`: a bus line without a cable).
    Plug(Option<Id<Device>>),
}

/// One part line of one device, or of a tube, a fitting or a tee that no device stands at ([`TubePartLines`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PartLine {
    /// The device that owns the line.
    pub device: Option<Id<Device>>,
    /// The part copy.
    pub part: Id<Part>,
    /// The variant key.
    pub variant: Option<Ident>,
    /// The quantity in the part's order unit.
    pub qty: Dec3,
    /// Where it comes from.
    pub source: LineSource,
    /// Whether the part is a configured product (`PartKind::Configured`).
    pub configured: bool,
    /// The line counts metres of a piece whose length is not known (a cable without a length, a tube without one): its
    /// quantity holds none of it, and the lists say "length missing" for it, as the cut list does.
    pub length_missing: bool,
    /// The line counts a length that is an estimate (a tube's, doc 11 §2.4 rule 5): the lists print its quantity after
    /// "≈".
    pub estimate: bool,
    /// What its quantity is counted from.
    pub counted: Counted,
}

impl PartLine {
    /// Whether the line is a part use of the device itself ([`LineSource::Device`]): the device's own part, which a
    /// list that names one part per device prints (its first such line). A strip's end plates, end brackets, own
    /// accessories and bridges, an enclosure's carriers, a device's tubes, fittings, closures and plugs are not.
    pub fn is_own(&self) -> bool {
        matches!(self.source, LineSource::Device)
    }

    /// `f` of the line's part as its variant is listed (`Part::with_variant`): every list prints a variant's numbers
    /// and description where it gives them, else the part's; `None` when the copy is missing.
    pub fn with_part<R>(&self, q: &Q, f: impl FnOnce(&Part) -> R) -> Option<R> {
        let mut part = PartRef::new(self.part);
        part.variant = self.variant.clone();
        Some(f(&crate::printed_part(q, &part)?.item))
    }

    /// The part number the line prints (its variant's, else its part's); `None` when the copy is missing.
    pub fn part_number(&self, q: &Q) -> Option<String> {
        self.with_part(q, |p| p.part_number.as_str().to_owned())
    }
}

/// `device_part_lines(dev)`: the part lines of one device, in model order.
///
/// A missing device has no lines, and a device that is not fitted those of the tubes at it alone ([`TubePartLines`]),
/// which are cut all the same. Otherwise one line per part use of the
/// device (`Device.parts` order; a cable with a length entered manually counts its first part use, when that part is
/// sold by the metre, by that length in metres exact to the millimetre; for a strip placed on a rail, the end-bracket
/// part use of a project made before accessories ([`crate::strip_bracket`]) gives a
/// [`LineSource::GroupAccessory`] line whose quantity is the number of brackets attributed to the strip; a
/// strip without a bracket on any rail keeps the authored quantity), then, for a strip device, one line of
/// quantity 1 per strip accessory (mounting order), then one line of quantity 1 per bridge group of the
/// strip that has a part ([`StripBridges`], group order), then, for the device of an enclosure, one
/// **carrier line** per part ([`LineSource::Carrier`]): the carriers with a part on the enclosure's mounting
/// surfaces that share a part copy (and variant) give one line, whose quantity is the sum of their path
/// lengths in metres exact to the millimetre (summed in nanometres, rounded once, half up). A carrier
/// without a derivable length (an invalid path, a kind of a newer format; only loaded data has one,
/// EW-LAY-010 reports it) adds nothing, and a line all of whose carriers lack a length stays with quantity
/// 0. The carrier lines come in the legend order of their first carrier (surfaces by ID, then rails before
/// ducts, each top to bottom then left to right; [`crate::layout::carrier_order`]), after the device's own
/// lines, so a reader of the first line keeps the device's own part. Then the fluid lines (doc 11 §8.2, FR-FLU-014):
/// the closure parts of its ports ([`LineSource::Closure`]), then its lines of [`TubePartLines`], the tubes before the
/// fittings and the tees. Then the plugs at the ends of the bus lines on its ports ([`LineSource::Plug`], by function, CP and line);
/// a plug at an end without a device (an interruption point, a port of no device yet) is its line's cable's, else the
/// device's at the other end, so that every plug is in the lists once. Last the accessories its parts bring with them
/// ([`LineSource::Accessory`], `part_accessories`: a part's, its carriers', a strip's end plates and end brackets). A
/// line whose part copy is missing is
/// dropped.
#[derive(Debug)]
pub struct DevicePartLines;

impl Query for DevicePartLines {
    type Key = Id<Device>;
    type Value = Vec<PartLine>;
    const FAMILY: &'static str = "device_part_lines";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &Self::Key) -> Arc<Vec<PartLine>> {
        let Some(dev) = q.devices().get(*key) else {
            return Arc::new(Vec::new());
        };
        if !crate::is_fitted(q, *key) {
            return Arc::new(tube_lines_of(q, *key));
        }
        let parts = q.parts();
        // A cell, so that the tubes' lines go in between those `push` makes.
        let lines = std::cell::RefCell::new(Vec::new());
        let push = |part: &PartRef, qty: Dec3, source: LineSource, length_missing: bool, counted: Counted| {
            if let Some(copy) = parts.get(part.copy) {
                lines.borrow_mut().push(PartLine {
                    device: Some(*key),
                    part: part.copy,
                    variant: part.variant.clone(),
                    qty,
                    source,
                    configured: copy.item.kind == PartKind::Configured,
                    length_missing,
                    estimate: false,
                    counted,
                });
            }
        };
        // An end bracket held as a part use counts the brackets the rails attribute to the strip on its line.
        let brackets = strip_bracket(q, dev).and_then(|b| match b.from {
            BracketFrom::PartUse(i) => placed_brackets(q, *key).map(|(n, _)| (i, n)),
            _ => None,
        });
        // A cable with a length entered counts its part sold by the metre by that length (a bus cable of 12.5 m
        // was one metre in the parts list); a cable without a length yet (`LengthSource::Missing`) counts none and
        // says its length is missing, instead of falling back to `PartUse.qty` (`1 m`).
        let cable_metres = match dev.aspects.cable.as_ref().map(|c| &c.length) {
            Some(LengthSource::Manual(n)) => Some((metres_of_nm(i128::from(n.0)), false)),
            Some(LengthSource::Missing) => Some((Dec3::ZERO, true)),
            _ => None,
        };
        let part_accessories = q.get::<PartAccessories>(*key);
        // The strip's end bracket, counted by the rails as `part_accessories`' rail-group line (`bracket_count`).
        let bracket = strip_bracket(q, dev);
        let promoted_bracket_part = (bracket.as_ref())
            .filter(|b| !matches!(b.from, BracketFrom::PartUse(_)))
            .map(|b| b.part.copy);
        // Chosen for the strip (its choice of the declared bracket, or its own entry): counted as chosen for it, as the
        // strips table says, not as brought by the part that declares another.
        let chosen_bracket = (bracket.as_ref())
            .is_some_and(|b| matches!(b.from, BracketFrom::Choice | BracketFrom::StripAccessory(_)));
        for (i, u) in dev.parts.iter().enumerate() {
            let by_metre = parts
                .get(u.part.copy)
                .is_some_and(|c| c.item.unit == OrderUnit::Metre);
            match (&brackets, cable_metres) {
                (Some((at, count)), _) if *at == i => {
                    let n = i64::try_from(*count).unwrap_or(i64::MAX);
                    let qty = Dec3::from_int(n).unwrap_or(Dec3(i64::MAX));
                    let counted = Counted::Brought {
                        with: Vec::new(),
                        per: AccessoryPer::RailGroup,
                        units: qty,
                    };
                    push(&u.part, qty, LineSource::GroupAccessory, false, counted);
                }
                (_, Some((metres, missing))) if i == 0 && by_metre => {
                    push(&u.part, metres, LineSource::Device, missing, Counted::CableLength);
                }
                _ => push(&u.part, u.qty, LineSource::Device, false, Counted::PerDevice),
            }
        }
        // A cable's glands, one where it enters each cabinet.
        if dev.aspects.cable.is_some() {
            let mut spaces: Vec<Id<ew_schema::LayoutSpace>> =
                q.table::<ew_schema::LayoutSpace>().ids().collect();
            spaces.sort();
            for s in spaces {
                for g in q
                    .get::<crate::layout::CableGlands>(s)
                    .iter()
                    .filter(|g| g.cable == *key)
                {
                    if let Ok(part) = &g.part {
                        push(part, Dec3::ONE, LineSource::Gland, false, Counted::Gland(s));
                    }
                }
            }
        }
        if let Some(strip) = &dev.aspects.strip {
            for a in &strip.accessories {
                let is_end_clamp = a.kind == AccessoryKind::EndClamp
                    || parts
                        .get(a.part.copy)
                        .is_some_and(|c| c.item.kind == PartKind::EndBracket);
                // An end clamp of the strip's bracket part is counted by the rails (`RailGroup`), not once per entry.
                if is_end_clamp && promoted_bracket_part == Some(a.part.copy) {
                    continue;
                }
                push(
                    &a.part,
                    Dec3::ONE,
                    LineSource::StripAccessory,
                    false,
                    Counted::PerDevice,
                );
            }
            for g in q.get::<StripBridges>(*key).iter() {
                if let Some(part) = &g.part {
                    push(part, Dec3::ONE, LineSource::Bridge, false, Counted::Bridge);
                }
            }
        }
        for g in carrier_groups(q, *key) {
            let counted = Counted::Carriers {
                rails: g.rails,
                n: g.n,
            };
            push(&g.part, metres_of_nm(g.nm), LineSource::Carrier, false, counted);
        }
        let mut functions: Vec<Id<ew_schema::Function>> = q.idx().functions_of_device(*key).collect();
        functions.sort();
        for f in functions.clone() {
            for closed in crate::closed_ports(q, f) {
                if let Some(part) = &closed.part {
                    push(part, Dec3::ONE, LineSource::Closure, false, Counted::PerDevice);
                }
            }
        }
        lines.borrow_mut().extend(tube_lines_of(q, *key));
        for f in functions {
            for (idx, mut conns) in q.idx().connected_cps_of_function(f) {
                conns.sort();
                for c in conns {
                    let Some(conn) = q.connections().get(c) else {
                        continue;
                    };
                    let ew_schema::ConnectionKind::Bus(line) = &conn.kind else {
                        continue;
                    };
                    for (end, plug) in [(&conn.a, &line.plug_a), (&conn.b, &line.plug_b)] {
                        let here = matches!(end, ew_schema::Endpoint::Cp(ef, ei) if (*ef, *ei) == (f, idx));
                        // An end without a device of its own gives its plug to the device at the other end.
                        if let Some(p) = plug
                            && (here || end_device(q, end).is_none())
                            && plug_owner(q, conn, end) == Some(*key)
                        {
                            push(
                                &p.part,
                                Dec3::ONE,
                                LineSource::Plug,
                                false,
                                Counted::Plug(line.cable),
                            );
                        }
                    }
                }
            }
        }
        // A cable carries the plugs of its bus lines' ends that no device counts ([`plug_owner`]): an interruption point,
        // a port of no device yet, a device that is not fitted.
        if dev.aspects.cable.is_some() {
            let mut carried: Vec<_> = q
                .connections()
                .iter()
                .filter(
                    |(_, c)| matches!(&c.kind, ew_schema::ConnectionKind::Bus(l) if l.cable == Some(*key)),
                )
                .map(|(_, c)| Arc::clone(c))
                .collect();
            carried.sort_by_key(|c| c.id);
            for conn in carried {
                let ew_schema::ConnectionKind::Bus(line) = &conn.kind else {
                    continue;
                };
                for (end, plug) in [(&conn.a, &line.plug_a), (&conn.b, &line.plug_b)] {
                    if let Some(p) = plug
                        && plug_owner(q, &conn, end) == Some(*key)
                    {
                        push(
                            &p.part,
                            Dec3::ONE,
                            LineSource::Plug,
                            false,
                            Counted::Plug(line.cable),
                        );
                    }
                }
            }
        }
        for a in part_accessories.iter() {
            let rail_group = a.per == AccessoryPer::RailGroup;
            let counted = if rail_group && chosen_bracket {
                Counted::Chosen { units: a.units }
            } else {
                Counted::Brought {
                    with: a.with.clone(),
                    per: a.per.clone(),
                    units: a.units,
                }
            };
            push(
                &a.part,
                a.qty,
                LineSource::Accessory { rail_group },
                false,
                counted,
            );
        }
        Arc::new(lines.into_inner())
    }
}

/// The device of a connection's end: the device of the function whose CP it is; `None` for a function without one
/// (an interruption point, a port of no device yet) and for a junction.
fn end_device(q: &Q, end: &ew_schema::Endpoint) -> Option<Id<Device>> {
    q.functions().get(end.function()?)?.device
}

/// Which plugs of the bus line `conn` are there, a's then b's: `None` where its cable is not fitted, which takes the line
/// out with both plugs. Without a cable of its own, a plug goes with the device at its end, at an end without one with
/// the device at the other end, and is not there where that device is not fitted. The parts list, the bus lists, the
/// rework list and the settings it names ask here.
pub fn plugs_there(q: &Q, conn: &ew_schema::Connection) -> Option<[bool; 2]> {
    let ew_schema::ConnectionKind::Bus(line) = &conn.kind else {
        return None;
    };
    if line.cable.is_some_and(|c| !crate::is_fitted(q, c)) {
        return None;
    }
    let there = |end, other| {
        line.cable.is_some()
            || (end_device(q, end).or_else(|| end_device(q, other))).is_none_or(|d| crate::is_fitted(q, d))
    };
    Some([there(&conn.a, &conn.b), there(&conn.b, &conn.a)])
}

/// The device whose part lines count the plug at end `end` of the bus line `conn` (a plug at an end without a
/// device was in no list): the device at that end, else the line's cable, else the device at the other end. A device
/// that is not fitted gives its plug to the line's cable, which is made with it. `None` for a plug that is not there
/// ([`plugs_there`]).
fn plug_owner(q: &Q, conn: &ew_schema::Connection, end: &ew_schema::Endpoint) -> Option<Id<Device>> {
    let ew_schema::ConnectionKind::Bus(line) = &conn.kind else {
        return None;
    };
    let at = usize::from(!std::ptr::eq(end, &conn.a));
    if !plugs_there(q, conn)?[at] {
        return None;
    }
    let other = if at == 0 { &conn.b } else { &conn.a };
    match end_device(q, end) {
        Some(d) if crate::is_fitted(q, d) => Some(d),
        Some(_) => line.cable,
        None => line.cable.or_else(|| end_device(q, other)),
    }
}

/// The device a tube's part is listed under: the device of its from end, else of its to end (a tube from a tee);
/// `None` for a tube between two tees.
fn tube_owner(r: &crate::TubeRow) -> Option<Id<Device>> {
    r.from.device.or(r.to.device)
}

/// One tube, fitting or tee the lists count ([`TubePartLines`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TubePart {
    /// The tube it is, or whose end it stands at.
    pub tube: Id<ew_schema::Connection>,
    /// The page it is drawn on: the tube's, a tee's own.
    pub page: Option<Id<Page>>,
    /// Its part line.
    pub line: PartLine,
}

/// `tube_part_lines()`: what the lists count of the tubes, their fittings and the tees (doc 11 §8.4 rule 24): every tube
/// of [`crate::TubeRows`] with a part by its cut length ([`LineSource::Tube`]), every fitting set at an end of one and
/// every tee's part once ([`LineSource::Fitting`]), in the order of the tubes. The device of a line says where it is
/// printed, never whether it is counted: a tube's is the device of its from end, else of its to end; a fitting's that of
/// its end; a tee's that of the lowest tube at it that has one. A line whose part copy is missing is dropped.
#[derive(Debug)]
pub struct TubePartLines;

impl Query for TubePartLines {
    type Key = ();
    type Value = Vec<TubePart>;
    const FAMILY: &'static str = "tube_part_lines";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<TubePart>> {
        let parts = q.parts();
        let tubes = q.get::<crate::TubeRows>(());
        let mut out: Vec<TubePart> = Vec::new();
        for r in tubes.iter() {
            let line = |device, part: &PartRef, source, counted| {
                let copy = parts.get(part.copy)?;
                Some(PartLine {
                    device,
                    part: part.copy,
                    variant: part.variant.clone(),
                    qty: Dec3::ONE,
                    source,
                    configured: copy.item.kind == PartKind::Configured,
                    length_missing: false,
                    estimate: false,
                    counted,
                })
            };
            let mut push = |page, line: Option<PartLine>| {
                out.extend(line.map(|line| TubePart {
                    tube: r.id,
                    page,
                    line,
                }));
            };
            if let Some(part) = &r.props.part {
                // Its cut length, the allowance at both ends in it, not rounded (doc 11 §8.2).
                let metres = r.cut_length.map(|n| metres_of_nm(i128::from(n.0)));
                let tube = line(
                    tube_owner(r),
                    &PartRef::new(part.value),
                    LineSource::Tube,
                    Counted::Tube,
                );
                push(
                    r.page,
                    tube.map(|l| PartLine {
                        qty: metres.unwrap_or(Dec3::ZERO),
                        length_missing: metres.is_none(),
                        estimate: !r.length.exact(),
                        ..l
                    }),
                );
            }
            for end in [&r.from, &r.to] {
                if let Some(f) = end.fitting {
                    let counted = end.device.map_or(Counted::TubeEnd, |_| Counted::PerDevice);
                    push(
                        r.page,
                        line(end.device, &PartRef::new(f), LineSource::Fitting, counted),
                    );
                }
            }
            for end in [&r.from, &r.to] {
                // A tee stands at the lowest tube at it that has a device, else at the lowest.
                let ew_model::EndpointKey::Junction(j) = end.at else {
                    continue;
                };
                let first = (tubes.iter())
                    .filter(|t| t.from.at == end.at || t.to.at == end.at)
                    .min_by_key(|t| (tube_owner(t).is_none(), t.id));
                if first.is_some_and(|t| t.id == r.id)
                    && let Some(tee) = q.junctions().get(j)
                    && let Some(part) = &tee.fitting
                {
                    push(
                        Some(tee.page),
                        line(tube_owner(r), part, LineSource::Fitting, Counted::Tee),
                    );
                }
            }
        }
        Arc::new(out)
    }
}

/// The lines of [`TubePartLines`] that `device` owns, the tubes before the fittings and the tees.
fn tube_lines_of(q: &Q, device: Id<Device>) -> Vec<PartLine> {
    let all = q.get::<TubePartLines>(());
    let of = |tubes: bool| {
        (all.iter())
            .map(|t| &t.line)
            .filter(move |l| l.device == Some(device) && (l.source == LineSource::Tube) == tubes)
            .cloned()
    };
    of(true).chain(of(false)).collect()
}

/// Whether a line counts a strip's end brackets (its own end-bracket part use or the brackets its terminals' parts
/// declare): it prints the panel pages of the rails holding them and none of the strip's representation pages.
fn is_bracket_line(source: LineSource) -> bool {
    matches!(
        source,
        LineSource::GroupAccessory | LineSource::Accessory { rail_group: true }
    )
}

/// The carriers with a part on the surfaces of the enclosures whose device is `device`, surface by surface in legend
/// order: what the device's carrier lines and the accessories of its carriers count.
pub(crate) fn enclosure_carriers(q: &Q, device: Id<Device>) -> Vec<Id<Carrier>> {
    let carriers = q.table::<Carrier>();
    enclosure_surfaces(q, device)
        .into_iter()
        .flat_map(|s| carriers_in_order(q, s))
        .filter(|c| carriers.get(*c).is_some_and(|rec| rec.part.is_some()))
        .collect()
}

/// The carriers of one part copy (and variant) on the surfaces of a device's enclosures: one carrier line.
struct CarrierGroup {
    /// The part (the first carrier's reference).
    part: PartRef,
    /// The summed path length in nanometres (a carrier without a length adds nothing).
    nm: i128,
    /// The surfaces those carriers are on.
    surfaces: BTreeSet<Id<MountingSurface>>,
    /// Whether they are rails (else ducts), and how many.
    rails: bool,
    n: usize,
}

/// The mounting surfaces of the enclosures whose device is `device`, in ID order.
fn enclosure_surfaces(q: &Q, device: Id<Device>) -> Vec<Id<MountingSurface>> {
    let enclosures: BTreeSet<Id<Enclosure>> = q
        .table::<Enclosure>()
        .iter()
        .filter(|(_, e)| e.device == device)
        .map(|(id, _)| id)
        .collect();
    if enclosures.is_empty() {
        return Vec::new();
    }
    // The plate's legend lists the enclosure; a door's or a wall's does not (doc 12 §5.4).
    q.table::<MountingSurface>()
        .iter()
        .filter(|(_, s)| enclosures.contains(&s.enclosure) && s.kind == ew_schema::SurfaceKind::Plate)
        .map(|(id, _)| id)
        .collect()
}

/// The carrier lines of `device` (see [`DevicePartLines`]): the carriers with a part on its enclosures' surfaces,
/// grouped by part copy and variant, in the legend order of each group's first carrier.
fn carrier_groups(q: &Q, device: Id<Device>) -> Vec<CarrierGroup> {
    let carriers = q.table::<Carrier>();
    let mut groups: Vec<CarrierGroup> = Vec::new();
    for surface in enclosure_surfaces(q, device) {
        for c in carriers_in_order(q, surface) {
            let Some(rec) = carriers.get(c) else { continue };
            let Some(part) = rec.part.clone() else {
                continue;
            };
            let nm = carrier_length(q, c).unwrap_or(0);
            match groups
                .iter_mut()
                .find(|g| g.part.copy == part.copy && g.part.variant == part.variant)
            {
                Some(g) => {
                    g.nm = g.nm.saturating_add(nm);
                    g.surfaces.insert(surface);
                    g.n += 1;
                }
                None => groups.push(CarrierGroup {
                    part,
                    nm,
                    surfaces: BTreeSet::from([surface]),
                    rails: rec.kind == ew_schema::CarrierKind::Rail,
                    n: 1,
                }),
            }
        }
    }
    groups
}

/// The surfaces a part line of a layout object shows: a carrier line's carriers' surfaces; an
/// end-bracket line, the surfaces of the rails holding its brackets; any other line of the device of an
/// enclosure, its enclosures' plates; a line of the device of a surface (the plate), that surface. Empty for every
/// other line.
fn line_surfaces(q: &Q, line: &PartLine) -> BTreeSet<Id<MountingSurface>> {
    let Some(device) = line.device else {
        return BTreeSet::new();
    };
    if is_bracket_line(line.source) {
        return placed_brackets(q, device)
            .map(|(_, surfaces)| surfaces)
            .unwrap_or_default();
    }
    if line.source == LineSource::Carrier {
        return carrier_groups(q, device)
            .into_iter()
            .find(|g| g.part.copy == line.part && g.part.variant == line.variant)
            .map(|g| g.surfaces)
            .unwrap_or_default();
    }
    if line.source == LineSource::Gland {
        let features = q.table::<SurfaceFeature>();
        let mut out = BTreeSet::new();
        for s in q.table::<ew_schema::LayoutSpace>().ids() {
            for g in q.get::<crate::layout::CableGlands>(s).iter() {
                if g.cable == device
                    && g.part
                        .as_ref()
                        .is_ok_and(|p| p.copy == line.part && p.variant == line.variant)
                    && let Some(fid) = g.placed
                    && let Some(f) = features.get(fid)
                {
                    out.insert(f.surface);
                }
            }
        }
        return out;
    }
    let mut out: BTreeSet<Id<MountingSurface>> = enclosure_surfaces(q, device).into_iter().collect();
    out.extend(
        q.table::<MountingSurface>()
            .iter()
            .filter(|(_, s)| s.device == Some(device))
            .map(|(id, _)| id),
    );
    out
}

/// The lines whose pages `line` prints in the Folios cell: for an accessory a part brings ([`LineSource::Accessory`],
/// not a strip's end brackets), the device's lines of the parts it comes with, so that an accessory carries the pages of
/// the piece it belongs to (a gland's locknut those of its gland); every other line, and an accessory whose piece is no
/// line of the device (a strip's end plate, named by its terminals' parts), itself.
fn page_lines(q: &Q, line: &PartLine) -> Vec<PartLine> {
    let Some(device) = (line.device).filter(|_| line.source == LineSource::Accessory { rail_group: false })
    else {
        return vec![line.clone()];
    };
    let with: BTreeSet<Id<Part>> = q
        .get::<PartAccessories>(device)
        .iter()
        .filter(|a| {
            a.per != AccessoryPer::RailGroup && a.part.copy == line.part && a.part.variant == line.variant
        })
        .flat_map(|a| a.with.iter().copied())
        .collect();
    let pieces: Vec<PartLine> = q
        .get::<DevicePartLines>(device)
        .iter()
        .filter(|l| with.contains(&l.part) && !matches!(l.source, LineSource::Accessory { .. }))
        .cloned()
        .collect();
    if pieces.is_empty() {
        vec![line.clone()]
    } else {
        pieces
    }
}

/// The panel-layout pages showing each surface ([`page_surface`]), as drawn pages.
fn surface_views(q: &Q) -> BTreeMap<Id<MountingSurface>, Vec<PageRef>> {
    let panel: Vec<Id<Page>> = q
        .pages()
        .iter()
        .filter(|(_, p)| p.kind == PageType::PanelLayout)
        .map(|(id, _)| id)
        .collect();
    let mut out: BTreeMap<Id<MountingSurface>, Vec<PageRef>> = BTreeMap::new();
    for page in panel {
        if let Some(s) = page_surface(q, page) {
            out.entry(s).or_default().push(PageRef::Drawn(page));
        }
    }
    out
}

/// The stable identity of a BOM row: the part copy and its variant.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BomRowKey {
    /// The part copy.
    pub part: Id<Part>,
    /// The variant key.
    pub variant: Option<Ident>,
}

/// One BOM row: one part (and variant), aggregated over every device that uses it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BomRow {
    /// The identity.
    pub key: BomRowKey,
    /// The 1-based position within its group (component rows, or configured-product rows).
    pub pos: u32,
    /// Whether the row is a configured product (printed "A1", "A2" … by the report layer).
    pub configured: bool,
    /// The summed quantity.
    pub qty: Dec3,
    /// How many of its lines count a piece whose length is not known ([`PartLine::length_missing`]): the quantity
    /// holds none of them.
    pub length_missing: u32,
    /// Whether one of its lines counts an estimate ([`PartLine::estimate`]): the quantity prints after "≈".
    pub estimate: bool,
    /// The order unit.
    pub unit: OrderUnit,
    /// The manufacturer reference.
    pub manufacturer: LibRef,
    /// The part number (the order code for a configured product).
    pub part_number: String,
    /// The devices whose part lines a configured product replaces (`AssemblyConfig.covers`, the union over
    /// the configs of the row), in tag natural order; empty for every other row.
    pub covers: Vec<Id<Device>>,
    /// The type designation.
    pub type_designation: Option<String>,
    /// The part description (never ratings, D-35).
    pub description: MlText,
    /// The devices with this part, in tag natural order.
    pub devices: Vec<Id<Device>>,
    /// The pages of the main representations of the devices with a line other than an end-bracket line and, for a part
    /// line of a layout object (the device of an enclosure or of a surface, a carrier line, an end-bracket line), the
    /// panel-layout pages whose surface view shows its surface, in page order,
    /// without repeats. An accessory a part brings prints the pages of the line of that part ([`page_lines`]).
    pub pages: Vec<PageRef>,
    /// What its quantity is counted from, one fact per way its lines are counted, in the order they first come
    /// (doc 13 §3.7).
    pub counted: Vec<CountedFrom>,
}

/// What a row's quantity is counted from (doc 13 §3.7 "Counted from"): its lines' [`Counted`] facts summed per way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CountedFrom {
    /// One or more per device that names the part: the devices, and the pieces each where they agree and are not one.
    Tags {
        /// How many devices.
        tags: usize,
        /// The pieces each.
        each: Option<Dec3>,
    },
    /// What parts bring with them: the parts, per what, what the rule counted summed, and the devices (strips) counted.
    Brought {
        /// The parts it comes with.
        with: Vec<Id<Part>>,
        /// Per what.
        per: AccessoryPer,
        /// What the rule counted, summed: pieces or metres, strips, end brackets.
        units: Dec3,
        /// The devices of the lines (a rail group's strips).
        devices: usize,
    },
    /// End brackets of the part chosen for these strips, per rail group ([`Counted::Chosen`]), summed.
    Chosen {
        /// The strips.
        strips: Vec<Id<Device>>,
        /// The end brackets.
        units: Dec3,
    },
    /// Rails or ducts of one part, lengths summed.
    Carriers {
        /// Rails, else ducts.
        rails: bool,
        /// How many.
        n: usize,
    },
    /// The lengths of these cables.
    CableLength {
        /// The cables.
        cables: Vec<Id<Device>>,
    },
    /// Tubes, lengths summed.
    Tubes {
        /// How many.
        n: usize,
    },
    /// Fittings at tube ends that are no port of a device ([`Counted::TubeEnd`]).
    TubeEnds {
        /// How many.
        n: usize,
    },
    /// Tees of tubes.
    Tees {
        /// How many.
        n: usize,
    },
    /// A gland for each cable that leaves a cabinet.
    Glands {
        /// How many cables.
        cables: usize,
        /// The layout spaces of the cabinets they leave.
        spaces: Vec<Id<ew_schema::LayoutSpace>>,
    },
    /// Bridges of strips.
    Bridges {
        /// How many.
        n: usize,
        /// The strips.
        strips: Vec<Id<Device>>,
    },
    /// Plugs at bus cable ends.
    Plugs {
        /// How many ends.
        n: usize,
        /// The bus cables.
        cables: Vec<Id<Device>>,
    },
}

/// Sums a line's [`Counted`] fact into a row's facts.
fn count_into(out: &mut Vec<(CountedFrom, BTreeSet<Id<Device>>)>, line: &PartLine) {
    let same = |f: &CountedFrom| match (f, &line.counted) {
        (CountedFrom::Tags { .. }, Counted::PerDevice)
        | (CountedFrom::CableLength { .. }, Counted::CableLength)
        | (CountedFrom::Tubes { .. }, Counted::Tube)
        | (CountedFrom::TubeEnds { .. }, Counted::TubeEnd)
        | (CountedFrom::Tees { .. }, Counted::Tee)
        | (CountedFrom::Glands { .. }, Counted::Gland(_))
        | (CountedFrom::Bridges { .. }, Counted::Bridge)
        | (CountedFrom::Chosen { .. }, Counted::Chosen { .. })
        | (CountedFrom::Plugs { .. }, Counted::Plug(_)) => true,
        // One rule of one kind is one phrase, whatever part brings it (a strip's end plate named by two terminals).
        (CountedFrom::Brought { per, .. }, Counted::Brought { per: p, .. }) => per == p,
        (CountedFrom::Carriers { rails, .. }, Counted::Carriers { rails: r, .. }) => rails == r,
        _ => false,
    };
    let at = match out.iter().position(|(f, _)| same(f)) {
        Some(i) => i,
        None => {
            let first = match &line.counted {
                Counted::PerDevice => CountedFrom::Tags {
                    tags: 0,
                    each: Some(line.qty),
                },
                Counted::Brought { per, .. } => CountedFrom::Brought {
                    with: Vec::new(),
                    per: per.clone(),
                    units: Dec3::ZERO,
                    devices: 0,
                },
                Counted::Carriers { rails, .. } => CountedFrom::Carriers { rails: *rails, n: 0 },
                Counted::CableLength => CountedFrom::CableLength { cables: Vec::new() },
                Counted::Tube => CountedFrom::Tubes { n: 0 },
                Counted::TubeEnd => CountedFrom::TubeEnds { n: 0 },
                Counted::Tee => CountedFrom::Tees { n: 0 },
                Counted::Gland(_) => CountedFrom::Glands {
                    cables: 0,
                    spaces: Vec::new(),
                },
                Counted::Bridge => CountedFrom::Bridges {
                    n: 0,
                    strips: Vec::new(),
                },
                Counted::Chosen { .. } => CountedFrom::Chosen {
                    strips: Vec::new(),
                    units: Dec3::ZERO,
                },
                Counted::Plug(_) => CountedFrom::Plugs {
                    n: 0,
                    cables: Vec::new(),
                },
            };
            out.push((first, BTreeSet::new()));
            out.len() - 1
        }
    };
    let (fact, devices) = &mut out[at];
    let new_device = line.device.filter(|d| devices.insert(*d));
    match (fact, &line.counted) {
        (CountedFrom::Tags { tags, each }, _) => {
            if new_device.is_some() {
                *tags += 1;
            }
            if *each != Some(line.qty) {
                *each = None;
            }
        }
        (
            CountedFrom::Brought {
                with,
                units,
                devices: n,
                ..
            },
            Counted::Brought {
                with: w, units: u, ..
            },
        ) => {
            for p in w {
                if !with.contains(p) {
                    with.push(*p);
                }
            }
            *units = Dec3(units.0.saturating_add(u.0));
            if new_device.is_some() {
                *n += 1;
            }
        }
        (CountedFrom::Carriers { n, .. }, Counted::Carriers { n: m, .. }) => *n += m,
        (CountedFrom::CableLength { cables }, _) => {
            cables.extend(new_device);
        }
        (CountedFrom::Tubes { n } | CountedFrom::TubeEnds { n } | CountedFrom::Tees { n }, _) => *n += 1,
        (CountedFrom::Glands { cables, spaces }, Counted::Gland(s)) => {
            *cables += 1;
            if !spaces.contains(s) {
                spaces.push(*s);
            }
        }
        (CountedFrom::Plugs { n, cables }, Counted::Plug(c)) => {
            *n += 1;
            if let Some(c) = c
                && !cables.contains(c)
            {
                cables.push(*c);
            }
        }
        (CountedFrom::Bridges { n, strips }, _) => {
            *n += 1;
            strips.extend(new_device);
        }
        (CountedFrom::Chosen { strips, units }, Counted::Chosen { units: u }) => {
            *units = Dec3(units.0.saturating_add(u.0));
            strips.extend(new_device);
        }
        _ => {}
    }
}

/// `bom_rows(mode)`: the bill of materials.
///
/// 1. **Lines:** the `device_part_lines` of every device, in ID order, without its tubes, fittings and tees, then every
///    line of [`TubePartLines`].
/// 2. **Mode filter.** Component mode drops configured lines (a part use of a part of kind `configured`).
///    Assembly mode (D-36): every device with an `assembly` aspect whose `bom_basis` is
///    `assembly` (the *head*) contributes one line of quantity 1 per config whose `part` copy exists
///    ([`LineSource::AssemblyConfig`], configured), and the devices that config `covers` lose all their
///    own lines (part uses and strip accessories; never a tube, a fitting or a tee, which no product replaces). Covers are explicit, not transitive: a child the configs
///    do not name keeps its lines. A config without a part, or whose copy is missing, prints nothing and
///    covers nothing, so no part disappears silently; a `components` basis keeps the components. A cover
///    outside the head's subtree (neither the head nor a descendant by `Device.parent`, cycle-safe) is
///    ignored, so a config never drops an unrelated device's parts (reported by a check, not here). A head
///    that a config of another head covers prints no config rows and covers nothing: the outer assembly
///    replaces it. Other lines, configured part uses included, stay.
/// 3. **Aggregation** by [`BomRowKey`] and the configured flag: quantities add up (an overflowing sum
///    saturates at the `Dec3` limit); part data comes from the part copy; the devices are sorted by their
///    short tag, full tag and ID (natural order); the pages are those of the main representations of the devices
///    with a line other than an end-bracket line ([`LineSource::GroupAccessory`]) together with, for a line of a
///    layout object (the device of an enclosure or of a mounting surface, a carrier line, an end-bracket line), the
///    panel-layout pages whose surface view shows its surface, and for a plug at a bus line's end of no device, that
///    line's page, for a tube, a fitting or a tee of no device the page it is drawn on (-UC1's rows print folio 902;
///    An end-bracket line prints the panel pages of its rails and none of its strip's representation
///    pages, so row 26 prints 902), in page order. That is the Folios cell only: the order below
///    reads the representations alone. The covers of a configured row are the union of its configs' covers.
/// 4. **Order:** rows with a placed device first, by the least (page-order position, column, row) of their
///    devices' main representations (a terminal without one takes its strip's first segment; a missing
///    cell counts as `u32::MAX`), then by the head rank, then by
///    part number; rows without a placed device after them, by the legend rank of the part kind
///    (enclosure, mounting plate, rail, duct, other), part number and description. A row of a
///    layout-only accessory ([`PartKind::EndBracket`], [`PartKind::Accessory`]) is always in the second
///    group, whatever the placement of its devices: the accessories of a strip belong to the layout legend
///    (doc 12 §5.4), not to the schematic position of the strip. Its pages
///    are those of step 3. The key breaks every remaining tie. The *head rank* is 0 for every row that is not a configured product. Configured
///    products of one head device tie on the cell, and the head's own order of its configured parts breaks
///    that tie before the part number does (order code 1 is A1, order code 2 is A2): the head
///    of a configured row is the device of the row whose main representation gives the row's least
///    placement (the smallest device ID if several tie), and the rank is the index of the config of the
///    head's `assembly` aspect (`DeviceAspects.assembly`, its `configs`, doc 03 §7) whose `part` names the part
///    copy, else, after every named part, the index of the part in the head's `Device.parts`.
/// 5. **Positions:** 1, 2, … over the component rows and, separately, over the configured rows, so in
///    assembly mode the component rows after the replaced ones renumber.
#[derive(Debug)]
pub struct BomRows;

impl Query for BomRows {
    type Key = BomMode;
    type Value = Vec<BomRow>;
    const FAMILY: &'static str = "bom_rows";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, key: &BomMode) -> Arc<Vec<BomRow>> {
        let lines = filtered_lines(q, *key);
        // The drawn-page order, not `page_order`: BOM report pages feed `page_order`, and the two agree on
        // the relative order of drawn pages.
        let order = q.get::<DrawnPageOrder>(());
        let parts = q.parts();
        let views = surface_views(q);
        let devices = q.devices();
        let cable_pages = std::cell::OnceCell::new();

        // Aggregate.
        let mut acc: BTreeMap<(bool, BomRowKey), Acc> = BTreeMap::new();
        for l in &lines {
            let k = BomRowKey {
                part: l.line.part,
                variant: l.line.variant.clone(),
            };
            let e = acc.entry((l.line.configured, k)).or_default();
            e.qty = Dec3(e.qty.0.saturating_add(l.line.qty.0));
            e.length_missing = e.length_missing.saturating_add(u32::from(l.line.length_missing));
            e.estimate |= l.line.estimate;
            e.devices.extend(l.line.device);
            e.line_pages.extend(l.page);
            for piece in page_lines(q, &l.line) {
                if !is_bracket_line(piece.source) && piece.source != LineSource::Gland {
                    e.drawn.extend(l.line.device);
                }
                if !views.is_empty() {
                    e.surfaces.extend(line_surfaces(q, &piece));
                }
            }
            e.covers.extend(l.covers.iter().copied());
            count_into(&mut e.counted, &l.line);
            let Some(device) = l.line.device else { continue };
            if l.line.source == LineSource::Plug {
                e.line_pages.extend(plug_pages(q, device, l.line.part));
            }
            if l.line.source == LineSource::Device
                && devices.get(device).is_some_and(|d| d.aspects.cable.is_some())
                && let Some(ps) = cable_pages.get_or_init(|| cable_pages_map(q)).get(&device)
            {
                e.line_pages.extend(ps.iter().copied());
            }
        }

        let mut rows: Vec<(RowOrder, BomRow)> = Vec::new();
        for (
            (configured, k),
            Acc {
                qty,
                length_missing,
                estimate,
                devices,
                drawn,
                covers,
                surfaces,
                line_pages,
                counted,
            },
        ) in acc
        {
            let Some(copy) = parts.get(k.part) else {
                continue;
            };
            let part = copy.item.with_variant(k.variant.as_ref().map(Ident::as_str));
            let placements: Vec<(Id<Device>, Placement)> = devices
                .iter()
                .filter_map(|d| placement(q, &order, *d).map(|p| (*d, p)))
                .collect();
            let mut pages: Vec<PageRef> = placements
                .iter()
                .filter(|(d, _)| drawn.contains(d))
                .map(|(_, p)| p.page)
                .collect();
            pages.extend(surfaces.iter().filter_map(|s| views.get(s)).flatten().copied());
            pages.extend(line_pages.into_iter().map(PageRef::Drawn));
            pages.sort_by_key(|p| (order.position(*p).unwrap_or(usize::MAX), *p));
            pages.dedup();
            let mut devices: Vec<Id<Device>> = devices.into_iter().collect();
            devices.sort_by_cached_key(|d| tag_order(q, *d));
            let mut covers: Vec<Id<Device>> = covers.into_iter().collect();
            covers.sort_by_cached_key(|d| tag_order(q, *d));
            let part_number = part.part_number.as_str().to_owned();
            let layout_only = matches!(part.kind, PartKind::EndBracket | PartKind::Accessory);
            let sort = match placements.iter().map(|(d, p)| (p.order, *d)).min() {
                Some(((pos, column, row), head)) if !layout_only => {
                    let rank = if configured { head_rank(q, head, k.part) } else { 0 };
                    RowOrder::Placed(pos, column, row, rank, natural_key(&part_number), k.clone())
                }
                _ => RowOrder::Unplaced(
                    legend_rank(&part.kind),
                    natural_key(&part_number),
                    natural_key(&description_text(&part.description)),
                    k.clone(),
                ),
            };
            rows.push((
                sort,
                BomRow {
                    pos: 0,
                    configured,
                    qty,
                    length_missing,
                    estimate,
                    unit: part.unit.clone(),
                    manufacturer: part.manufacturer.clone(),
                    part_number,
                    covers,
                    type_designation: part.type_designation.as_ref().map(|t| t.as_str().to_owned()),
                    description: part.description.clone(),
                    devices,
                    pages,
                    key: k,
                    counted: counted
                        .into_iter()
                        .map(|(mut f, _)| {
                            if let CountedFrom::Tags { each, .. } = &mut f
                                && *each == Some(Dec3::ONE)
                            {
                                *each = None;
                            }
                            f
                        })
                        .collect(),
                },
            ));
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0));

        let (mut next_component, mut next_configured) = (1u32, 1u32);
        let rows = rows
            .into_iter()
            .map(|(_, mut row)| {
                let next = if row.configured {
                    &mut next_configured
                } else {
                    &mut next_component
                };
                row.pos = *next;
                *next += 1;
                row
            })
            .collect();
        Arc::new(rows)
    }
}

/// The aggregate of one row (step 3).
#[derive(Default)]
struct Acc {
    qty: Dec3,
    length_missing: u32,
    estimate: bool,
    devices: BTreeSet<Id<Device>>,
    /// The devices with a line other than an end-bracket line: their representations' pages print in the Folios cell.
    drawn: BTreeSet<Id<Device>>,
    covers: BTreeSet<Id<Device>>,
    /// The surfaces the row's layout-object lines show (their panel pages print in the Folios cell).
    surfaces: BTreeSet<Id<MountingSurface>>,
    /// The pages of the bus lines whose plugs at an end of no device the row counts, and of the tubes, fittings and tees of
    /// no device: their place.
    line_pages: BTreeSet<Id<Page>>,
    /// What the quantity is counted from, with the devices each fact counted.
    counted: Vec<(CountedFrom, BTreeSet<Id<Device>>)>,
}

/// The pages of the bus lines with a plug of part `part` that `device` counts for an end that is not its own
/// ([`plug_owner`]): the place of such a plug in the Folios cell.
fn plug_pages(q: &Q, device: Id<Device>, part: Id<Part>) -> Vec<Id<Page>> {
    q.connections()
        .iter()
        .filter_map(|(_, c)| {
            let ew_schema::ConnectionKind::Bus(line) = &c.kind else {
                return None;
            };
            let here = [(&c.a, &line.plug_a), (&c.b, &line.plug_b)]
                .into_iter()
                .any(|(end, plug)| {
                    plug.as_ref().is_some_and(|p| p.part.copy == part)
                        && end_device(q, end) != Some(device)
                        && plug_owner(q, c, end) == Some(device)
                });
            here.then_some(c.page).flatten()
        })
        .collect()
}

/// The drawn pages where each cable's cores, bus lines, or cable markers appear, for the BOM `Folios` cell.
fn cable_pages_map(q: &Q) -> BTreeMap<Id<Device>, BTreeSet<Id<Page>>> {
    let conductors = q.conductors();
    let mut out: BTreeMap<Id<Device>, BTreeSet<Id<Page>>> = BTreeMap::new();
    for (_, c) in q.connections().iter() {
        let Some(page) = c.page else {
            continue;
        };
        match &c.kind {
            ConnectionKind::Core(k) => {
                if let Some(cond) = conductors.get(*k) {
                    out.entry(cond.cable).or_default().insert(page);
                }
            }
            ConnectionKind::Bus(line) => {
                if let Some(cable) = line.cable {
                    out.entry(cable).or_default().insert(page);
                }
            }
            _ => {}
        }
    }
    for (_, item) in q.page_items().iter() {
        if item.kind.wire_marker().is_none() {
            continue;
        }
        for c in crate::items::live_connections(q, item) {
            match &c.kind {
                ConnectionKind::Core(k) => {
                    if let Some(cond) = conductors.get(*k) {
                        out.entry(cond.cable).or_default().insert(item.page);
                    }
                }
                ConnectionKind::Bus(line) => {
                    if let Some(cable) = line.cable {
                        out.entry(cable).or_default().insert(item.page);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// A part line after the mode filter, with the devices it covers (a config line) or none, and the page of a tube's part
/// that no device stands at.
struct Line {
    line: PartLine,
    page: Option<Id<Page>>,
    covers: Vec<Id<Device>>,
}

/// The sort key of a row (step 4): placed rows first, then unplaced ones.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum RowOrder {
    /// Least (page-order position, column, row) of the devices, head rank (0 unless configured), part
    /// number, key.
    Placed(usize, u32, u32, usize, NaturalKey, BomRowKey),
    /// Legend rank, part number, description, key.
    Unplaced(u8, NaturalKey, NaturalKey, BomRowKey),
}

/// Where a placed device's main representation is.
struct Placement {
    page: PageRef,
    /// (page-order position, column, row).
    order: (usize, u32, u32),
}

/// Where a device's row is placed: its main representation's drawn page and anchor cell; `None` for an
/// unplaced device.
///
/// A terminal is drawn through its strip (the strip's segments are the representations, the terminal
/// devices have none), so a device with a terminal aspect and no main representation of its own takes its
/// strip's **first** segment: the least (page-order position, column, row) over the representations of the
/// strip's main function, contact images excluded. Not the strip's `main_rep`, which is the smallest ID and
/// for a strip drawn in several segments need not be the first one (-X1031 is drawn at 103 A3 and A10): the
/// PT 2.5-TWIN rows sit on folio 103 with -X1031 before -X1032.
fn placement(q: &Q, order: &PageOrderV, device: Id<Device>) -> Option<Placement> {
    if let Some(rep) = *q.get::<MainRep>(device) {
        return rep_placement(q, order, rep);
    }
    let strip = q.devices().get(device)?.aspects.terminal.as_ref()?.strip;
    if strip == device {
        return None;
    }
    let f = (*q.get::<MainFunction>(strip))?;
    let reps = q.reps();
    q.idx()
        .reps_of_function(f)
        .filter(|r| reps.get(*r).is_some_and(|r| r.rep_type != RepType::ContactImage))
        .filter_map(|r| rep_placement(q, order, r))
        .min_by_key(|p| (p.order, p.page))
}

/// The drawn page and anchor cell of one representation.
fn rep_placement(q: &Q, order: &PageOrderV, rep_id: Id<Representation>) -> Option<Placement> {
    let rep = q.reps().get(rep_id)?;
    let page = PageRef::Drawn(rep.page);
    let (column, row) = match q.get::<RepAnchorCell>(rep_id).as_ref() {
        Some(c) => (c.column, c.row),
        None => (u32::MAX, u32::MAX),
    };
    Some(Placement {
        page,
        order: (order.position(page).unwrap_or(usize::MAX), column, row),
    })
}

/// The rank of the configured part `part` among the configured parts of `head` (step 4): the index of the
/// config of the head's `assembly` member whose `part` names the copy; a part no config names ranks after
/// every config, by its index in `Device.parts`; a part the head does not use ranks last.
fn head_rank(q: &Q, head: Id<Device>, part: Id<Part>) -> usize {
    let Some(dev) = q.devices().get(head) else {
        return usize::MAX;
    };
    let configs: Vec<Option<Id<Part>>> = dev
        .aspects
        .assembly
        .as_ref()
        .map(|a| {
            a.configs
                .iter()
                .map(|c| c.part.as_ref().map(|p| p.copy))
                .collect()
        })
        .unwrap_or_default();
    if let Some(i) = configs.iter().position(|c| *c == Some(part)) {
        return i;
    }
    let by_use = dev
        .parts
        .iter()
        .position(|u| u.part.copy == part)
        .unwrap_or(usize::MAX - configs.len());
    configs.len() + by_use
}

/// The sort key of a device inside a row: short tag, full tag (natural order), then the ID.
fn tag_order(q: &Q, device: Id<Device>) -> (NaturalKey, NaturalKey, Id<Device>) {
    let tag = q.get::<DeviceTag>(device);
    let (short, full) = match tag.as_ref() {
        Some(t) => (t.short(), t.full.clone()),
        None => (String::new(), String::new()),
    };
    (natural_key(&short), natural_key(&full), device)
}

/// The rank of a part kind among the rows without a placed device (layout legend, doc 12 §5.4).
fn legend_rank(kind: &PartKind) -> u8 {
    match kind {
        PartKind::Enclosure => 0,
        PartKind::MountingPlate => 1,
        PartKind::Rail => 2,
        PartKind::Duct => 3,
        _ => 4,
    }
}

/// The neutral text of a description, else the text of its first language, else empty.
fn description_text(text: &MlText) -> String {
    if let Some(n) = text.as_neutral() {
        return n.to_owned();
    }
    text.languages()
        .next()
        .and_then(|l| text.get(l))
        .unwrap_or_default()
        .to_owned()
}

/// Steps 1 and 2: the part lines of every device, filtered for the mode, and those of the tubes.
fn filtered_lines(q: &Q, mode: BomMode) -> Vec<Line> {
    let per_device: Vec<(Id<Device>, Arc<Vec<PartLine>>)> = q
        .devices()
        .ids()
        .map(|d| (d, q.get::<DevicePartLines>(d)))
        .collect();
    let plain = |line: &PartLine| Line {
        line: line.clone(),
        page: None,
        covers: Vec::new(),
    };
    let own = |l: &&PartLine| !matches!(l.source, LineSource::Tube | LineSource::Fitting);
    let tubes = q.get::<TubePartLines>(());
    let of_tubes = tubes.iter().map(|t| Line {
        page: t.page.filter(|_| t.line.device.is_none()),
        ..plain(&t.line)
    });
    match mode {
        BomMode::Component => per_device
            .iter()
            .flat_map(|(_, lines)| lines.iter())
            .filter(own)
            .map(plain)
            .chain(of_tubes)
            .filter(|l| !l.line.configured)
            .collect(),
        BomMode::Assembly => {
            let (configs, covered) = assembly_lines(q);
            let mut out: Vec<Line> = per_device
                .iter()
                .filter(|(d, _)| !covered.contains(d))
                .flat_map(|(_, lines)| lines.iter())
                .filter(own)
                .map(plain)
                .chain(of_tubes)
                .collect();
            out.extend(configs);
            out
        }
    }
}

/// A printable config of a head: its configured part and its covers inside the head's subtree.
type HeadConfig = (PartRef, Vec<Id<Device>>);

/// The config lines of every assembly head (step 2) and the devices they cover.
fn assembly_lines(q: &Q) -> (Vec<Line>, BTreeSet<Id<Device>>) {
    let parts = q.parts();
    // Every head's printable configs with the covers inside its subtree.
    let mut heads: Vec<(Id<Device>, Vec<HeadConfig>)> = Vec::new();
    for (head, dev) in q.devices().iter() {
        let Some(assembly) = &dev.aspects.assembly else {
            continue;
        };
        if assembly.bom_basis != BomBasis::Assembly || !crate::is_fitted(q, head) {
            continue;
        }
        let configs: Vec<HeadConfig> = assembly
            .configs
            .iter()
            .filter_map(|config| {
                let part = config.part.as_ref().filter(|p| parts.contains(p.copy))?;
                let covers = config
                    .covers
                    .iter()
                    .copied()
                    .filter(|d| in_subtree(q, head, *d))
                    .collect();
                Some((part.clone(), covers))
            })
            .collect();
        heads.push((head, configs));
    }
    // A head that another head's config covers is replaced by the outer assembly.
    let covered_by_other = |h: Id<Device>| {
        heads
            .iter()
            .any(|(other, configs)| *other != h && configs.iter().any(|(_, c)| c.contains(&h)))
    };
    let mut lines = Vec::new();
    let mut covered = BTreeSet::new();
    for (head, configs) in &heads {
        if covered_by_other(*head) {
            continue;
        }
        for (part, covers) in configs {
            covered.extend(covers.iter().copied());
            lines.push(Line {
                page: None,
                line: PartLine {
                    device: Some(*head),
                    part: part.copy,
                    variant: part.variant.clone(),
                    qty: Dec3::ONE,
                    source: LineSource::AssemblyConfig,
                    configured: true,
                    length_missing: false,
                    estimate: false,
                    counted: Counted::PerDevice,
                },
                covers: covers.clone(),
            });
        }
    }
    (lines, covered)
}

/// Whether `device` is `head` or one of its descendants (`Device.parent`, followed upwards, cycle-safe).
fn in_subtree(q: &Q, head: Id<Device>, device: Id<Device>) -> bool {
    let devices = q.devices();
    let mut seen = BTreeSet::new();
    let mut at = Some(device);
    while let Some(d) = at {
        if d == head {
            return true;
        }
        if !seen.insert(d) {
            return false;
        }
        at = devices.get(d).and_then(|dev| dev.parent);
    }
    false
}
